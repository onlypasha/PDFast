use super::*;
use serde_json::json;

// Signed with the official Minisign CLI using a disposable Ed25519 key.
const TEST_KEY: &str = include_str!("../../../../../tools/release/test-data/test.pub");
const SIG: &[u8] = include_bytes!("../../../../../tools/release/test-data/manifest.minisig");
const HASH: &str = "89a25234b2cb091c658a241c6b65be5cc76d01c6840bfa126f2dbfc97ee71e83";

fn release(tag: &str) -> serde_json::Value {
    let assets=[BINARY,MANIFEST,SIGNATURE].map(|name| json!({
        "name":name,"state":"uploaded","size": if name==BINARY {1024} else {130},
        "digest":format!("sha256:{HASH}"),
        "browser_download_url":format!("https://github.com/onlypasha/PDFast/releases/download/{tag}/{name}")
    }));
    json!({"draft":false,"prerelease":false,"tag_name":tag,"assets":assets})
}
fn parse(value: &serde_json::Value) -> Result<Option<Candidate>> {
    select(value.to_string().as_bytes(), "0.9.2")
}

#[test]
fn installer_and_checksum_do_not_change_the_portable_candidate() {
    let mut metadata = release("v0.3.1");
    let assets = metadata["assets"].as_array_mut().unwrap();
    for name in [
        "PDFast-0.3.1-Windows-x64-Setup.exe",
        "PDFast-0.3.1-Windows-x64-Setup.exe.sha256",
    ] {
        assets.insert(0, json!({
            "name": name, "state": "uploaded", "size": 100,
            "browser_download_url": format!("https://github.com/onlypasha/PDFast/releases/download/v0.3.1/{name}")
        }));
    }
    let bytes = serde_json::to_vec(&metadata).unwrap();
    let candidate = select(&bytes, "0.3.0").unwrap().unwrap();
    assert_eq!(candidate.size, 1024);
    assert_eq!(candidate.hash, HASH);
    assert_eq!(candidate.version.to_string(), "0.3.1");
    assert!(select(&bytes, "0.3.1").unwrap().is_none());
}

#[test]
fn offers_only_new_stable_versions() {
    for tag in ["v0.9.2", "v0.8.2", "v1.0.0-beta.2", "v1.1.0+local"] {
        assert!(parse(&release(tag)).unwrap().is_none());
    }
    assert_eq!(
        parse(&release("v0.10.0"))
            .unwrap()
            .unwrap()
            .version
            .to_string(),
        "0.10.0"
    );
    for flag in ["draft", "prerelease"] {
        let mut value = release("v1.0.0");
        value[flag] = json!(true);
        assert!(parse(&value).unwrap().is_none());
    }
    assert!(parse(&release("v../oops")).is_err());
}

#[test]
fn rejects_untrusted_urls_missing_hashes_and_oversized_downloads() {
    for (key, val) in [
        (
            "browser_download_url",
            json!("https://example.com/pdfast.exe"),
        ),
        ("name", json!("other.exe")),
        ("state", json!("starter")),
        ("size", json!(MAX_BYTES + 1)),
        ("digest", json!(null)),
        ("digest", json!("sha256:abc")),
    ] {
        let mut value = release("v1.0.0");
        value["assets"][0][key] = val;
        assert!(parse(&value).is_err());
    }
}

fn candidate(bytes: &[u8]) -> Candidate {
    Candidate {
        size: bytes.len() as u64,
        hash: format!("{:x}", Sha256::digest(bytes)),
        version: Version::new(1, 0, 0),
    }
}
#[test]
fn wrong_length_hash_or_cancel_never_accepted() {
    let expected = candidate(b"verified");
    let progress = Progress::default();
    for bad in [b"verif".as_slice(), b"verifier", b"verified+more"] {
        assert_eq!(receive(bad, io::sink(), &expected, &progress), Err(CORRUPT));
    }
    progress.cancelled.store(true, Ordering::Relaxed);
    assert!(receive(&b"verified"[..], io::sink(), &expected, &progress).is_err());
}

fn sample(directory: &Path) -> Package {
    let mut bytes = [0; 128];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60] = 64;
    bytes[64..70].copy_from_slice(b"PE\0\0\x64\x86");
    let mut file = NamedTempFile::new_in(directory).unwrap();
    file.write_all(&bytes).unwrap();
    Package {
        path: file.into_temp_path(),
        candidate: Verified(candidate(&bytes)),
    }
}

#[test]
fn tampering_and_launch_failure_preserve_previous_binary() {
    let folder = tempfile::tempdir().unwrap();
    let exe = folder.path().join("existing.exe");
    fs::write(&exe, b"original").unwrap();
    let package = sample(folder.path());
    fs::write(&package.path, b"modified").unwrap();
    assert_eq!(
        install(package, &exe, |_| panic!("unverified launch")),
        Err(CORRUPT)
    );
    assert_eq!(fs::read(&exe).unwrap(), b"original");
    let mut attempted = false;
    assert!(
        install(sample(folder.path()), &exe, |_| {
            attempted = true;
            Err(io::ErrorKind::PermissionDenied.into())
        })
        .is_err()
    );
    assert!(attempted);
    assert_eq!(fs::read(&exe).unwrap(), b"original");
}

#[test]
fn replaces_running_image_in_temporary_folder() {
    let original = std::env::current_exe().unwrap();
    // Run this test inside a disposable copy. Never rename the build artifact.
    if original.file_name().unwrap() == "pdfast-update-test.exe"
        && original
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("pdfast-selftest-")
    {
        let folder = original.parent().unwrap();
        let mut source = File::open(&original).unwrap();
        let mut staged = NamedTempFile::new_in(folder).unwrap();
        let size = io::copy(&mut source, &mut staged).unwrap();
        drop(source);
        let mut hash = Sha256::new();
        staged.rewind().unwrap();
        io::copy(&mut staged, &mut hash).unwrap();
        let candidate = Candidate {
            version: Version::new(1, 0, 0),
            size,
            hash: format!("{:x}", hash.finalize()),
        };
        let package = Package {
            candidate: Verified(candidate),
            path: staged.into_temp_path(),
        };
        install(package, &original, |path| {
            let status = Command::new(path)
                .args([
                    "--exact",
                    "app::update::tests::offers_only_new_stable_versions",
                ])
                .status()?;
            assert!(status.success());
            Ok(())
        })
        .unwrap();
        return;
    }
    let folder = tempfile::Builder::new()
        .prefix("pdfast-selftest-")
        .tempdir()
        .unwrap();
    let copy = folder.path().join("pdfast-update-test.exe");
    fs::copy(&original, &copy).unwrap();
    let result = Command::new(&copy)
        .args([
            "--exact",
            "app::update::tests::replaces_running_image_in_temporary_folder",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(copy.is_file());
    assert!(
        fs::read_dir(folder.path())
            .unwrap()
            .flatten()
            .any(|e| e.path().join("pdfast.exe").is_file())
    );
}

#[test]
#[ignore = "Requires a published stable release and network access. Does not install it."]
fn verify_published_release() {
    let release = check("0.0.0").unwrap().expect("published release");
    assert_eq!(release.0.version.to_string(), VERSION);
    assert!(check(VERSION).unwrap().is_none());
    let package = download(release, &Progress::default()).unwrap();
    verify(&package).unwrap();
    println!(
        "Downloaded and verified {} bytes, SHA-256 {}",
        package.candidate.0.size, package.candidate.0.hash
    );
}
#[test]
fn signed_release_is_bound_to_metadata_and_disk_bytes() {
    let candidate = parse(&release("v0.10.0")).unwrap().unwrap();
    let key = public_key(TEST_KEY).unwrap();
    let msg = candidate.manifest();
    let auth = authenticate(candidate.clone(), msg.as_bytes(), SIG, &key).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut package = sample(temp.path());
    let mut bytes = fs::read(&package.path).unwrap();
    bytes.resize(1024, 0);
    fs::write(&package.path, &bytes).unwrap();
    package.candidate = auth;
    verify(&package).unwrap();
    bytes[200] = 1;
    fs::write(&package.path, &bytes).unwrap();
    assert_eq!(verify(&package), Err(CORRUPT));
    let other = public_key("RWSWpLGkpPx+gnROSXQErSkdUdiEhcDIwXoikf0ikh1xGeIvu/D9pGQ0").unwrap();
    assert!(authenticate(candidate.clone(), msg.as_bytes(), SIG, &other).is_err());
    for pos in [0, 75, SIG.len() - 6] {
        let mut bad = SIG.to_vec();
        bad[pos] ^= 1;
        assert!(authenticate(candidate.clone(), msg.as_bytes(), &bad, &key).is_err());
    }
    for bad in [&b""[..], &SIG[..60], &[0; 1025]] {
        assert!(authenticate(candidate.clone(), msg.as_bytes(), bad, &key).is_err());
    }
    for field in 0..3 {
        let mut modified = candidate.clone();
        match field {
            0 => modified.version.patch += 1,
            1 => modified.size += 1,
            _ => modified.hash = "b".repeat(64),
        }
        assert!(authenticate(modified.clone(), msg.as_bytes(), SIG, &key).is_err());
        assert!(authenticate(modified.clone(), modified.manifest().as_bytes(), SIG, &key).is_err());
    }
}

#[test]
fn missing_pin_disables_checks_and_legacy_assets_are_rejected() {
    assert!(public_key("").is_err());
    assert!(public_key("not a public key").is_err());
    assert_ne!(PIN.trim(), TEST_KEY.trim());
    if public_key(PIN).is_err() {
        assert!(Updater::new(crossbeam_channel::bounded(1).0).is_none());
        assert!(matches!(check(VERSION), Err(DISABLED)));
    }
    for index in 0..3 {
        let mut value = release("v0.10.0");
        let assets = value["assets"].as_array_mut().unwrap();
        assets.push(assets[index].clone());
        assert!(parse(&value).is_err());
        value["assets"].as_array_mut().unwrap().truncate(3);
        value["assets"][index]["browser_download_url"] = json!("https://example.org/");
        assert!(parse(&value).is_err());
        value["assets"].as_array_mut().unwrap().remove(index);
        assert!(parse(&value).is_err());
    }
    let mut legacy = release("v0.10.0");
    let mut old = legacy["assets"][0].clone();
    old["name"] = json!("pdfast.exe");
    legacy["assets"].as_array_mut().unwrap().push(old);
    assert!(parse(&legacy).is_err());
    assert!(
        select(&serde_json::to_vec(&release("v0.2.2")).unwrap(), VERSION)
            .unwrap()
            .is_none()
    );
}

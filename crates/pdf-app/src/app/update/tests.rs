use super::*;
use serde_json::json;

fn release(tag: &str) -> serde_json::Value {
    json!({"draft":false,"prerelease":false,"tag_name":tag,"assets":[{
        "name":"pdfast.exe","state":"uploaded","size":1024,
        "digest":format!("sha256:{}","a".repeat(64)),
        "browser_download_url":format!("https://github.com/onlypasha/PDFast/releases/download/{tag}/pdfast.exe")
    }]})
}
fn parse(value: &serde_json::Value) -> Result<Option<Candidate>> {
    select(value.to_string().as_bytes(), "0.9.2")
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
        candidate: candidate(&bytes),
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
            candidate,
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
    assert_eq!(release.version.to_string(), VERSION);
    assert!(check(VERSION).unwrap().is_none());
    let package = download(release, &Progress::default()).unwrap();
    verify(&package).unwrap();
    println!(
        "Downloaded and verified {} bytes, SHA-256 {}",
        package.candidate.size, package.candidate.hash
    );
}

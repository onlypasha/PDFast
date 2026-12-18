use std::{env, fs, path::PathBuf, process::Command};

// Cargo does not always run inside a Visual Studio developer shell.
fn resource_compiler() -> PathBuf {
    if let Some(rc) = env::var_os("RC") {
        return rc.into();
    }
    if let Some(root) = env::var_os("ProgramFiles(x86)") {
        let bin = PathBuf::from(root).join(r"Windows Kits\10\bin");
        if let Ok(entries) = fs::read_dir(bin) {
            let rc = entries
                .flatten()
                .map(|e| e.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .max();
            if let Some(path) = rc {
                return path;
            }
        }
    }
    "rc.exe".into()
}

fn main() {
    println!("cargo:rerun-if-changed=PDFast.ico");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let script = out.join("pdfast.rc");
    let version = env!("CARGO_PKG_VERSION");
    let fields = version.replace('.', ",");
    fs::write(
        &script,
        format!(
            r#"1 ICON "PDFast.ico"
1 VERSIONINFO
FILEVERSION {fields},0
PRODUCTVERSION {fields},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "PDFast PDF Reader"
      VALUE "FileVersion", "{version}"
      VALUE "ProductName", "PDFast"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
        ),
    )
    .unwrap();
    let mut res = out.join("pdfast.res");
    let status = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        Command::new(resource_compiler())
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg(&script)
            .status()
    } else {
        res.set_extension("o");
        Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()))
            .args(["-O", "coff", "-i"])
            .arg(&script)
            .arg("-o")
            .arg(&res)
            .status()
    };
    assert!(
        status
            .expect("Install the Windows SDK or set RC to rc.exe")
            .success(),
        "Could not compile PDFast Windows resources"
    );
    println!("cargo:rustc-link-arg-bin=pdfast={}", res.display());
}

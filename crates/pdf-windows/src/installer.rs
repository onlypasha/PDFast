//! Update only the per-user Installed Apps record owned by our Inno installer.
use super::wide;
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::OsStringExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::System::Registry::*;

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PDFast_is1";

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: This is the one handle returned by a successful open below.
        unsafe { RegCloseKey(self.0) };
    }
}

impl Key {
    fn open_existing() -> Option<Self> {
        let mut key = null_mut();
        // SAFETY: The key name is NUL terminated; the output handle is only used on success.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                wide(UNINSTALL_KEY).as_ptr(),
                0,
                KEY_QUERY_VALUE | KEY_SET_VALUE | KEY_WOW64_64KEY,
                &mut key,
            )
        };
        if status == 0 { Some(Self(key)) } else { None }
    }

    fn string(&self, name: &str) -> Option<OsString> {
        let name = wide(name);
        let mut bytes = 0;
        // SAFETY: Query the byte count of a REG_SZ on a live key.
        let read = |buf, size| unsafe {
            RegGetValueW(
                self.0,
                null(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                buf,
                size,
            )
        };
        if read(null_mut(), &mut bytes) != 0 || bytes == 0 || bytes > 65536 {
            return None;
        }
        let mut data = vec![0u16; (bytes as usize).div_ceil(2)];
        // RegGetValueW returns an error if the value outgrows the supplied buffer.
        if read(data.as_mut_ptr().cast(), &mut bytes) != 0 || !bytes.is_multiple_of(2) {
            return None;
        }
        let text = data.get(..bytes as usize / 2)?.strip_suffix(&[0])?;
        (!text.contains(&0)).then(|| OsString::from_wide(text))
    }
}

// Inno and GetModuleFileNameW may disagree on the drive letter's case or the
// local verbatim prefix. Preserve case in all directory names (NTFS directories
// can be case-sensitive). Never resolve or access a path read from the registry.
fn same_local_directory(a: &Path, b: &Path) -> bool {
    fn parts(path: &Path) -> Option<(u8, &str)> {
        let path = path.to_str()?;
        let path = path.strip_prefix(r"\\?\").unwrap_or(path);
        let drive = *path.as_bytes().first()?;
        if !drive.is_ascii_alphabetic() || path.as_bytes().get(1..3)? != b":\\" {
            return None;
        }
        let rest = path[3..].trim_end_matches('\\');
        // Ambiguous DOS/verbatim spellings are not a positive identity match.
        if rest.contains('/') || rest.split('\\').any(|p| p.ends_with(['.', ' '])) {
            return None;
        }
        Some((drive.to_ascii_uppercase(), rest))
    }
    matches!((parts(a), parts(b)), (Some(a), Some(b)) if a == b)
}

// Compare the containing directories, not just filenames or the resolved identity
// of a single EXE: a portable copy or hard link elsewhere is not an installation.
fn matches_install(exe: &Path, dir: &Path, uninstall: &OsStr) -> bool {
    let Some(parent) = exe.parent() else {
        return false;
    };
    if exe.file_name() != Some(OsStr::new("pdfast.exe")) || !same_local_directory(parent, dir) {
        return false;
    }
    let Some(command) = uninstall.to_str() else {
        return false;
    };
    let command = command
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(command);
    let uninstaller = Path::new(command);
    let Some(name) = uninstaller.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    let Some(digits) = name
        .strip_prefix("unins")
        .and_then(|s| s.strip_suffix(".exe"))
    else {
        return false;
    };
    if digits.len() != 3
        || !digits.bytes().all(|c| c.is_ascii_digit())
        || !uninstaller
            .parent()
            .is_some_and(|p| same_local_directory(parent, p))
    {
        return false;
    }
    parent.join(name).is_file()
}

/// Best effort, after verified update launch or from an attached primary UI.
/// Never create a registration for standalone portable copies.
pub fn sync_display_version(exe: &Path, version: &str) {
    let Some(key) = Key::open_existing() else {
        return;
    };
    let Some(previous) = key.string("DisplayVersion") else {
        return;
    };
    if previous == OsStr::new(version)
        || key.string("DisplayName").as_deref() != Some(OsStr::new("PDFast"))
    {
        return;
    }
    let (Some(dir), Some(command)) = (key.string("InstallLocation"), key.string("UninstallString"))
    else {
        return;
    };
    if !matches_install(exe, Path::new(&dir), &command) {
        return;
    }
    let data = wide(version);
    // SAFETY: The key is still open. Both strings are terminated; length includes the terminator.
    unsafe {
        RegSetValueExW(
            key.0,
            wide("DisplayVersion").as_ptr(),
            0,
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directory_comparison_never_follows_network_or_ambiguous_paths() {
        let same = |a: &str, b: &str| same_local_directory(Path::new(a), Path::new(b));
        assert!(same(r"C:\Apps\PDFast", r"\\?\c:\Apps\PDFast\"));
        assert!(!same(r"C:\Apps\PDFast", r"C:\Apps\pdfast"));
        assert!(!same(r"C:\Apps\PDFast", r"D:\Apps\PDFast"));
        for path in [
            r"\\server\share",
            r"\\?\UNC\server\share",
            r"C:relative",
            r"C:\a\..\b",
            r"C:\a.",
        ] {
            assert!(!same(path, path));
        }
    }
    #[test]
    fn installed_path_and_inno_uninstaller_are_both_required() {
        // No writes to the live registry. Create a disposable, unique installation stub.
        let root = std::env::temp_dir().join(format!("pdfast-arp-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let exe = root.join("pdfast.exe");
        let uninstall = root.join("unins001.exe");
        let quoted = OsString::from(format!("\"{}\"", uninstall.display()));
        assert!(!matches_install(&exe, &root, &quoted));
        std::fs::write(&uninstall, []).unwrap();
        assert!(matches_install(&exe, &root, &quoted));
        assert!(!matches_install(&root.join("renamed.exe"), &root, &quoted));
        assert!(!matches_install(
            &std::env::temp_dir().join("pdfast.exe"),
            &root,
            &quoted
        ));
        assert!(!matches_install(
            &exe,
            &root,
            root.join("Uninstall.exe").as_os_str()
        ));
        std::fs::remove_file(uninstall).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}

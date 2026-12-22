//! Native desktop boundary. No PDF parsing, paths from documents or UI logic here.
#![cfg(windows)]
pub mod installer;
pub mod sandbox;
use std::{
    io,
    mem::size_of,
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::GlobalFree,
    Graphics::Gdi::*,
    Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage},
    System::Registry::*,
    UI::{
        Controls::Dialogs::*,
        Input::KeyboardAndMouse::GetActiveWindow,
        WindowsAndMessaging::{AllowSetForegroundWindow, GetSystemMetrics, SM_REMOTESESSION},
    },
};

/// The parent owns this handle. Attach before sending any file or password.
/// A worker cannot create child processes, and exits if the viewer disappears.
fn contain_worker(
    child: &impl std::os::windows::io::AsRawHandle,
    bytes: usize,
) -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = bytes;
    // SAFETY: Job is unnamed and non-inheritable, ownership transfers once.
    // Both handles and the typed input buffer live through these synchronous calls.
    unsafe {
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let guard = OwnedHandle::from_raw_handle(raw);
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(guard)
    }
}

pub fn is_remote_session() -> bool {
    // SAFETY: GetSystemMetrics takes only a scalar index and reads session state.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

pub fn allow_focus(pid: u32) {
    if pid != 0 && pid != u32::MAX {
        // SAFETY: Takes only a process ID, no borrowed pointers.
        unsafe {
            AllowSetForegroundWindow(pid);
        }
    }
}

pub struct Owner(usize);
pub fn active_window() -> Owner {
    // SAFETY: Obtain the calling thread's current HWND. Windows validates
    // this opaque handle when the dialog is created.
    Owner(unsafe { GetActiveWindow() } as usize)
}

pub struct Printer {
    dc: HDC,
    started: bool,
}

impl Drop for Printer {
    fn drop(&mut self) {
        // SAFETY: This object exclusively owns the dialog's non-null DC.
        unsafe {
            if self.started {
                AbortDoc(self.dc);
            }
            DeleteDC(self.dc);
        }
    }
}

pub type Result<T> = std::result::Result<T, &'static str>;
pub type Selection = (Printer, std::ops::Range<usize>);

pub fn choose(owner: Owner, pages: usize, current: usize) -> Result<Option<Selection>> {
    let max = u16::try_from(pages).map_err(|_| "Too many pages.")?;
    let mut dlg = PRINTDLGW {
        lStructSize: size_of::<PRINTDLGW>() as u32,
        hwndOwner: owner.0 as _,
        Flags: PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE | PD_HIDEPRINTTOFILE,
        nMinPage: 1,
        nMaxPage: max,
        nCopies: 1,
        nFromPage: (current + 1) as u16,
        nToPage: (current + 1) as u16,
        ..Default::default()
    };
    // SAFETY: Initialized dialog lives throughout the synchronous call.
    // No hooks or caller-owned printer memory. Free both returned handles.
    let (ok, error) = unsafe {
        let ok = PrintDlgW(&mut dlg) != 0;
        let error = if ok { 0 } else { CommDlgExtendedError() };
        if !dlg.hDevMode.is_null() {
            GlobalFree(dlg.hDevMode);
        }
        if !dlg.hDevNames.is_null() {
            GlobalFree(dlg.hDevNames);
        }
        (ok, error)
    };
    let printer = (!dlg.hDC.is_null()).then(|| Printer {
        dc: dlg.hDC,
        started: false,
    });
    if !ok && error == 0 {
        return Ok(None);
    }
    if !ok {
        return Err("Could not open the print dialog. Check your printer settings.");
    }
    let range = if dlg.Flags & PD_PAGENUMS != 0 {
        if dlg.nFromPage == 0 || dlg.nToPage > max || dlg.nFromPage > dlg.nToPage {
            return Err("Invalid page range.");
        }
        dlg.nFromPage as usize - 1..dlg.nToPage as usize
    } else {
        0..pages
    };
    Ok(Some((printer.ok_or("No printer selected.")?, range)))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn check(n: i32) -> Result<()> {
    if n <= 0 {
        Err("Printing stopped. Check the print queue.")
    } else {
        Ok(())
    }
}

impl Printer {
    pub fn start(&mut self, name: &str) -> Result<()> {
        let name = wide(name);
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as _,
            lpszDocName: name.as_ptr(),
            ..Default::default()
        };
        // SAFETY: Valid DC and null-terminated UTF-16 title live through StartDoc.
        check(unsafe { StartDocW(self.dc, &info) })?;
        self.started = true;
        Ok(())
    }
    pub fn begin_page(&mut self) -> Result<()> {
        // SAFETY: All GDI calls use the exclusively owned DC on this thread.
        check(unsafe { StartPage(self.dc) })
    }
    /// Top-down opaque 32-bit BGRX strip. Map shared strip edges identically.
    pub fn band(&mut self, full: [u32; 2], y: u32, rows: u32, data: &[u8]) -> Result<()> {
        let [w, h] = full;
        if !(1..=4096).contains(&w)
            || !(1..=4096).contains(&h)
            || y >= h
            || rows == 0
            || rows > h - y
            || data.len() != (w * rows * 4) as usize
        {
            return Err("Invalid print bitmap.");
        }
        // SAFETY: Query scalar device capabilities of the owned printer DC.
        let cap = |key| unsafe { GetDeviceCaps(self.dc, key as i32) };
        let area = [cap(HORZRES), cap(VERTRES), cap(LOGPIXELSX), cap(LOGPIXELSY)];
        let [left, top, width, height] = placement(area, full, y, rows)?;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: w as i32,
                biHeight: -(rows as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: For BI_RGB at 32 bpp each row has exactly 4*w bytes,
        // already DWORD aligned. The complete source slice was checked above.
        check(unsafe {
            StretchDIBits(
                self.dc,
                left,
                top,
                width,
                height,
                0,
                0,
                w as i32,
                rows as i32,
                data.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            )
        })
    }
    pub fn end_page(&mut self) -> Result<()> {
        // SAFETY: DC remains owned through EndPage.
        check(unsafe { EndPage(self.dc) })
    }
    pub fn finish(mut self) -> Result<()> {
        // SAFETY: EndDoc consumes the job. Drop releases the DC on both paths.
        check(unsafe { EndDoc(self.dc) })?;
        self.started = false;
        Ok(())
    }
}

fn placement(area: [i32; 4], full: [u32; 2], y: u32, rows: u32) -> Result<[i32; 4]> {
    if area.iter().any(|v| *v <= 0) {
        return Err("Invalid printable area.");
    }
    let [xmax, ymax, dx, dy] = area;
    let [w, h] = full.map(f64::from);
    let scale = (xmax as f64 / dx as f64 / w).min(ymax as f64 / dy as f64 / h);
    let width = (scale * w * dx as f64).round() as i32;
    let height = (scale * h * dy as f64).round() as i32;
    let edge = |row| (row as f64 * height as f64 / h).round() as i32;
    Ok([
        (xmax - width) / 2,
        (ymax - height) / 2 + edge(y),
        width,
        edge(y + rows) - edge(y),
    ])
}

fn set(path: &str, name: &str, value: &[u16]) -> io::Result<()> {
    let mut key = null_mut();
    let (path, name) = (wide(path), wide(name));
    // SAFETY: Strings have terminators, value byte count includes the
    // terminator. RegCreateKeyExW initializes key on success only.
    unsafe {
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        );
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let status = RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            std::mem::size_of_val(value) as u32,
        );
        RegCloseKey(key);
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
    }
    Ok(())
}

/// Opt-in Windows Settings registration only. Windows owns UserChoice.
pub fn register_reader() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut command = vec![34];
    command.extend(exe.as_os_str().encode_wide());
    command.extend(wide("\" \"%1\""));
    set(
        r"Software\Classes\PDFast.Document",
        "",
        &wide("PDFast PDF Document"),
    )?;
    set(
        r"Software\Classes\PDFast.Document\shell\open\command",
        "",
        &command,
    )?;
    let cap = r"Software\PDFast\Capabilities";
    set(cap, "ApplicationName", &wide("PDFast"))?;
    set(
        cap,
        "ApplicationDescription",
        &wide("Read PDF documents offline."),
    )?;
    set(
        r"Software\PDFast\Capabilities\FileAssociations",
        ".pdf",
        &wide("PDFast.Document"),
    )?;
    set(r"Software\RegisteredApplications", "PDFast", &wide(cap))?;
    let system = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    std::process::Command::new(std::path::PathBuf::from(system).join("explorer.exe"))
        .arg("ms-settings:defaultapps?registeredAppUser=PDFast")
        .spawn()?;
    Ok(())
}

#[test]
fn gdi_memory_dc_checks_bgr_orientation_and_strip_bounds() {
    // SAFETY: A memory-only DC. Restore the old bitmap before releasing
    // the selected test bitmap. No printer or spooler calls in this test.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        let mut printer = Printer { dc, started: false };
        let w = GetDeviceCaps(dc, HORZRES as i32);
        let h = GetDeviceCaps(dc, VERTRES as i32);
        let bitmap = CreateBitmap(w, h, 1, 32, null());
        assert!(!bitmap.is_null());
        let old = SelectObject(dc, bitmap);
        assert!(!old.is_null());
        let data = [
            0, 0, 255, 255, 0, 0, 255, 255, 255, 0, 0, 255, 255, 0, 0, 255,
        ];
        assert!(printer.band([2, 2], 0, 2, &data[..15]).is_err());
        assert!(printer.band([2, 2], 1, 2, &data).is_err());
        printer.band([2, 2], 0, 2, &data).unwrap();
        let top = GetPixel(dc, w / 2, h / 2 - h.min(w) / 4);
        let bottom = GetPixel(dc, w / 2, h / 2 + h.min(w) / 4);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        assert_eq!(top, 0x0000ff);
        assert_eq!(bottom, 0xff0000);
    }
}

#[test]
fn fit_center_and_join_bands_with_unequal_dpi() {
    let area = [2400, 6000, 300, 600];
    let first = placement(area, [1200, 1600], 0, 256).unwrap();
    let last = placement(area, [1200, 1600], 256, 1344).unwrap();
    assert_eq!(first, [75, 0, 2250, 960]);
    assert_eq!(first[1] + first[3], last[1]);
    assert_eq!(last[1] + last[3], 6000);
}

#[test]
fn worker_commit_ceiling_is_enforced_by_windows() {
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
    };
    const MARKER: &str = "PDFAST_TEST_LIMIT";
    if std::env::var_os(MARKER).is_some() {
        let mut ready = [0];
        std::io::stdin().read_exact(&mut ready).unwrap();
        let mut data = Vec::<u8>::new();
        assert!(data.try_reserve_exact(64 * 1024 * 1024).is_err());
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "worker_commit_ceiling_is_enforced_by_windows"])
        .env(MARKER, "1")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let _guard = contain_worker(&child, 32 * 1024 * 1024).unwrap();
    child.stdin.take().unwrap().write_all(&[1]).unwrap();
    assert!(child.wait().unwrap().success());
}

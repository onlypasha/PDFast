//! Launch the parser suspended with a temporary AppContainer profile,
//! no capabilities and an explicit standard-handle list.
use std::{
    ffi::OsStr,
    fs::File,
    hash::{BuildHasher, RandomState},
    io,
    mem::size_of,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation},
    Security::{Isolation::*, *},
    System::{
        Pipes::CreatePipe,
        SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW},
        Threading::*,
    },
};

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}
fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn denied() -> io::Error {
    io::ErrorKind::PermissionDenied.into()
}

struct Profile(Vec<u16>);
impl Drop for Profile {
    fn drop(&mut self) {
        // SAFETY: the name belongs to the newly created profile only.
        unsafe {
            DeleteAppContainerProfile(self.0.as_ptr());
        }
    }
}
struct Sid(PSID);
impl Drop for Sid {
    fn drop(&mut self) {
        // SAFETY: CreateAppContainerProfile transfers one SID.
        unsafe {
            FreeSid(self.0);
        }
    }
}
struct Attributes(Vec<usize>);
impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: constructed only on successful initialization, never resized.
        unsafe {
            DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast());
        }
    }
}

fn pipe() -> io::Result<(File, File)> {
    let (mut read, mut write) = (null_mut(), null_mut());
    // SAFETY: on success both distinct synchronous handles become owned files.
    unsafe {
        check(CreatePipe(&mut read, &mut write, null(), 65536))?;
        Ok((File::from_raw_handle(read), File::from_raw_handle(write)))
    }
}

fn check_token(process: HANDLE, expected: PSID) -> io::Result<()> {
    // SAFETY: aligned buffer for token information, SID pointer consumed
    // synchronously before reusing storage. Any failed query denies launch.
    unsafe {
        let mut raw = null_mut();
        check(OpenProcessToken(process, TOKEN_QUERY, &mut raw))?;
        let token = OwnedHandle::from_raw_handle(raw);
        let mut data = [0usize; 128];
        let mut n = 0;
        for class in [TokenIsAppContainer, TokenAppContainerSid, TokenCapabilities] {
            check(GetTokenInformation(
                token.as_raw_handle(),
                class,
                data.as_mut_ptr().cast(),
                size_of_val(&data) as u32,
                &mut n,
            ))?;
            if class == TokenAppContainerSid {
                let actual =
                    (*data.as_ptr().cast::<TOKEN_APPCONTAINER_INFORMATION>()).TokenAppContainer;
                if actual.is_null() || (!expected.is_null() && EqualSid(actual, expected) == 0) {
                    return Err(denied());
                }
            } else if data[0] as u32 != u32::from(class == TokenIsAppContainer) {
                return Err(denied());
            }
        }
    }
    Ok(())
}

/// Refuse direct invocation of the worker outside a capability-free container.
pub fn is_isolated() -> bool {
    // SAFETY: pseudo handle remains valid for the current process.
    check_token(unsafe { GetCurrentProcess() }, null_mut()).is_ok()
}

pub struct Worker {
    pub stdin: Option<File>,
    pub stdout: Option<File>,
    process: OwnedHandle,
    _job: OwnedHandle,
    pid: u32,
    _profile: Profile,
}
impl Worker {
    pub fn id(&self) -> u32 {
        self.pid
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        // SAFETY: process handle is live. Closing the job also kills the worker.
        unsafe {
            TerminateProcess(self.process.as_raw_handle(), 1);
            WaitForSingleObject(self.process.as_raw_handle(), 2000);
        }
    }
}

pub fn spawn(exe: &Path, budget: usize) -> io::Result<Worker> {
    launch(exe, budget, "--pdfast-worker")
}

fn launch(exe: &Path, budget: usize, args: &str) -> io::Result<Worker> {
    let image = wide(exe.as_os_str());
    if !exe.is_absolute() || image[..image.len() - 1].contains(&0) {
        return Err(denied());
    }
    let mut command = wide(OsStr::new(&format!("pdfast.exe {args}")));
    let name = wide(OsStr::new(&format!(
        "PDFast.Worker.{:016x}",
        RandomState::new().hash_one(())
    )));
    let (input, writer) = pipe()?;
    let (reader, output) = pipe()?;
    let error = File::options().write(true).open("NUL")?;
    let handles = [
        input.as_raw_handle(),
        output.as_raw_handle(),
        error.as_raw_handle(),
    ];
    // SAFETY: all pointed-to storage and inheritable handles stay live through
    // CreateProcessW. The attribute list restricts inheritance to these handles.
    unsafe {
        let mut root = [0u16; 512];
        let mut cwd = [0u16; 512];
        let count = GetWindowsDirectoryW(root.as_mut_ptr(), root.len() as u32) as usize;
        let len = GetSystemDirectoryW(cwd.as_mut_ptr(), cwd.len() as u32) as usize;
        if count == 0 || count >= root.len() || len == 0 || len >= cwd.len() {
            return Err(denied());
        }
        let env: Vec<u16> = "SystemRoot="
            .encode_utf16()
            .chain(root[..count].iter().copied())
            .chain([0])
            .chain("LOCALAPPDATA=".encode_utf16())
            .chain(
                std::env::var_os("LOCALAPPDATA")
                    .ok_or_else(denied)?
                    .encode_wide(),
            )
            .chain([0, 0])
            .collect();
        let mut raw = null_mut();
        let hr = CreateAppContainerProfile(
            name.as_ptr(),
            name.as_ptr(),
            name.as_ptr(),
            null(),
            0,
            &mut raw,
        );
        if hr < 0 || raw.is_null() {
            return Err(io::Error::from_raw_os_error(hr));
        }
        let profile = Profile(name);
        let sid = Sid(raw);
        let caps = SECURITY_CAPABILITIES {
            AppContainerSid: sid.0,
            ..Default::default()
        };
        let mut bytes = 0;
        InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut bytes);
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        let list = storage.as_mut_ptr().cast();
        check(InitializeProcThreadAttributeList(list, 2, 0, &mut bytes))?;
        let _attributes = Attributes(storage);
        check(UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            (&raw const caps).cast(),
            size_of_val(&caps),
            null_mut(),
            null(),
        ))?;
        check(UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            handles.as_ptr().cast(),
            size_of_val(&handles),
            null_mut(),
            null(),
        ))?;
        let mut info = STARTUPINFOEXW::default();
        info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        info.StartupInfo.hStdInput = handles[0];
        info.StartupInfo.hStdOutput = handles[1];
        info.StartupInfo.hStdError = handles[2];
        info.lpAttributeList = list;
        let mut pi = PROCESS_INFORMATION::default();
        for handle in handles {
            check(SetHandleInformation(
                handle,
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            ))?;
        }
        check(CreateProcessW(
            image.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT
                | CREATE_NO_WINDOW
                | CREATE_SUSPENDED
                | CREATE_UNICODE_ENVIRONMENT,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &info.StartupInfo,
            &mut pi,
        ))?;
        drop((input, output, error));
        let process = OwnedHandle::from_raw_handle(pi.hProcess);
        let thread = OwnedHandle::from_raw_handle(pi.hThread);
        let setup =
            check_token(pi.hProcess, sid.0).and_then(|_| super::contain_worker(&process, budget));
        let job = match setup {
            Ok(j) => j,
            Err(e) => {
                TerminateProcess(pi.hProcess, 1);
                return Err(e);
            }
        };
        let worker = Worker {
            stdin: Some(writer),
            stdout: Some(reader),
            process,
            _job: job,
            pid: pi.dwProcessId,
            _profile: profile,
        };
        if ResumeThread(thread.as_raw_handle()) == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(worker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
    use std::time::Duration;

    #[test]
    #[ignore = "executed only as a child of the AppContainer test"]
    fn child_probe() {
        assert!(is_isolated());
        assert!(std::env::var_os("PATH").is_none());
        let mut input = std::io::stdin().lock();
        let mut port = [0; 2];
        input.read_exact(&mut port).unwrap();
        let mut udp_port = [0; 2];
        input.read_exact(&mut udp_port).unwrap();
        let mut path = String::new();
        input.read_to_string(&mut path).unwrap();
        assert_eq!(
            File::open(path).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        // Only contact the test listener on this host. A timeout alone
        // provides no evidence that Windows denied access.
        let addr = (Ipv4Addr::LOCALHOST, u16::from_le_bytes(port)).into();
        let udp_addr = (Ipv4Addr::LOCALHOST, u16::from_le_bytes(udp_port));
        let sent = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|socket| socket.send_to(b"worker", udp_addr));
        // A successful send may still be filtered before delivery.
        println!("UDP send: {sent:?}");
        if let Err(e) = sent {
            assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        }
        let denied = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap_err();
        println!("loopback result: {denied:?}");
        assert!(matches!(
            denied.kind(),
            io::ErrorKind::PermissionDenied | io::ErrorKind::TimedOut
        ));
        println!("probe passed");
    }

    #[test]
    fn private_file_and_loopback_are_denied() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let receiver = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        receiver
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let udp_addr = receiver.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let check_listener = || {
            let control = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).unwrap();
            assert_eq!(listener.accept().unwrap().1, control.local_addr().unwrap());
            sender.send_to(b"control", udp_addr).unwrap();
            let mut buf = [0; 16];
            let (n, source) = receiver.recv_from(&mut buf).unwrap();
            assert_eq!(source, sender.local_addr().unwrap());
            assert_eq!(&buf[..n], b"control");
        };
        check_listener();
        let path = std::env::temp_dir().join(format!(
            "pdfast-{:016x}.tmp",
            RandomState::new().hash_one(())
        ));
        let file = File::create_new(&path).unwrap();
        File::open(&path).unwrap();
        let mut child = launch(
            &std::env::current_exe().unwrap(),
            96 << 20,
            "--exact sandbox::tests::child_probe --ignored --nocapture",
        )
        .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(&addr.port().to_le_bytes()).unwrap();
        input.write_all(&udp_addr.port().to_le_bytes()).unwrap();
        input.write_all(path.to_str().unwrap().as_bytes()).unwrap();
        drop(input);
        // SAFETY: owned process handle lives until the worker is dropped.
        let finished = unsafe { WaitForSingleObject(child.process.as_raw_handle(), 10000) };
        drop(file);
        std::fs::remove_file(path).unwrap();
        assert_eq!(finished, 0);
        let mut output = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut output)
            .unwrap();
        println!("{output}");
        assert!(output.contains("probe passed"));
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        check_listener();
        let err = receiver.recv_from(&mut [0; 16]).unwrap_err();
        assert!(matches!(
            err.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        ));
    }
}

//! Per-user launch forwarding. The OS releases the lock even after a crash.
//! The inbox contains only absolute paths. No sockets, shell or command parsing.
use crate::app::profile::{Connection, Event, Profile};
use crossbeam_channel::{RecvTimeoutError, unbounded};
use eframe::egui::Context;
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub struct Instance {
    lock: File,
    dir: PathBuf,
}

pub fn directory() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("PDFAST_PROFILE_DIR").filter(|p| !p.is_empty()) {
        return std::path::absolute(path);
    }
    let root = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|p| p.join(".local/state")))
    };
    Ok(root.ok_or(io::ErrorKind::NotFound)?.join("PDFast"))
}
fn read(path: &Path) -> io::Result<String> {
    let mut data = String::new();
    let count = File::open(path)?
        .take(1024 * 1024 + 1)
        .read_to_string(&mut data)?;
    if count > 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}
fn replace(path: &Path, data: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}
impl Instance {
    pub fn acquire(dir: PathBuf, paths: &[PathBuf]) -> io::Result<Option<Self>> {
        let inbox = dir.join("inbox");
        fs::create_dir_all(&inbox)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("instance.lock"))?;
        let pid = std::process::id().to_string();
        let request = inbox.join(format!("{pid}.open"));
        let start = Instant::now();
        let mut sent = false;
        loop {
            match lock.try_lock() {
                Ok(()) => {
                    if sent {
                        let _ = fs::remove_file(request);
                    }
                    replace(&dir.join("pid"), &pid)?;
                    return Ok(Some(Self { lock, dir }));
                }
                Err(fs::TryLockError::Error(e)) => return Err(e),
                Err(fs::TryLockError::WouldBlock) => {}
            }
            if !sent {
                #[cfg(windows)]
                if let Some(pid) = read(&dir.join("pid")).ok().and_then(|s| s.parse().ok()) {
                    pdf_windows::allow_focus(pid);
                }
                let mut body = String::new();
                for path in paths {
                    let path = std::path::absolute(path)?;
                    let path = path
                        .to_str()
                        .filter(|p| !p.contains(['\r', '\n']))
                        .ok_or(io::ErrorKind::InvalidInput)?;
                    body.push_str(path);
                    body.push('\n');
                }
                replace(&request, &body)?;
                sent = true;
            }
            if !request.try_exists()? {
                return Ok(None);
            }
            if start.elapsed() > Duration::from_secs(8) {
                let _ = fs::remove_file(request);
                return Err(io::ErrorKind::TimedOut.into());
            }
            thread::sleep(Duration::from_millis(30));
        }
    }
    fn collect(&self, mut send: impl FnMut(Vec<PathBuf>) -> bool) {
        let Ok(items) = fs::read_dir(self.dir.join("inbox")) else {
            return;
        };
        for item in items.flatten().take(64) {
            let path = item.path();
            if path.extension().is_none_or(|ext| ext != "open")
                || !item.file_type().is_ok_and(|ty| ty.is_file())
            {
                continue;
            }
            let Ok(data) = read(&path) else { continue };
            let paths = data
                .lines()
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .collect();
            if send(paths) {
                let _ = fs::remove_file(path);
            }
        }
    }
    pub fn attach(self, ctx: &Context) -> io::Result<(Profile, JoinHandle<()>)> {
        let settings = self.dir.join("history.tsv");
        let mut profile = Profile::load(&read(&settings).unwrap_or_default());
        let (tx, incoming) = unbounded();
        let (save, writes) = unbounded::<String>();
        profile.connection = Some(Connection { incoming, save });
        let ctx = ctx.clone();
        let task = thread::Builder::new()
            .name("desktop".into())
            .spawn(move || {
                let _guard = &self.lock;
                loop {
                    match writes.recv_timeout(Duration::from_millis(200)) {
                        Ok(data) => {
                            if replace(&settings, &data).is_err() {
                                let _ = tx.send(Event::SaveError);
                                ctx.request_repaint();
                            }
                        }
                        Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    self.collect(|paths| {
                        let sent = tx.send(Event::Launch(paths)).is_ok();
                        if sent {
                            ctx.request_repaint();
                        }
                        sent
                    });
                }
            })?;
        Ok((profile, task))
    }
}

#[test]
fn forwards_one_batch_and_releases_lock_on_shutdown() {
    let dir = std::env::temp_dir().join(format!(
        "pdfast-test-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let primary = Instance::acquire(dir.clone(), &[]).unwrap().unwrap();
    let (mut p, join) = primary.attach(&Context::default()).unwrap();
    let paths = [dir.join("1 文.pdf"), dir.join("2.pdf")];
    assert!(Instance::acquire(dir.clone(), &paths).unwrap().is_none());
    let rx = &p.connection.as_ref().unwrap().incoming;
    assert!(matches!(rx.try_recv(),Ok(Event::Launch(v)) if v==paths));
    assert!(rx.is_empty());
    p.opened(&paths[0]);
    p.flush();
    drop(p);
    join.join().unwrap();
    let next = Instance::acquire(dir.clone(), &[]).unwrap().unwrap();
    assert_eq!(
        Profile::load(&read(&dir.join("history.tsv")).unwrap()).recent[0].0,
        paths[0]
    );
    drop(next);
    for name in ["history.tsv", "pid", "instance.lock"] {
        fs::remove_file(dir.join(name)).unwrap();
    }
    fs::remove_dir(dir.join("inbox")).unwrap();
    fs::remove_dir(dir).unwrap();
}

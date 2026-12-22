//! One disposable PDF process per document. No PDF parser runs in the UI process.
//! Requests are serialized per document. Pixels travel directly into the
//! caller's output buffer, never as JSON or a second full bitmap in the UI.
use crossbeam_channel::{Sender, unbounded};
use pdf_core::{
    Bookmark, Document as Engine, OpenError, PageText, Position, SearchResults, Tile, security::*,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
#[cfg(windows)]
use std::fs::File as ChildStdin;
#[cfg(windows)]
use std::fs::File as ChildStdout;
#[cfg(not(windows))]
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

const MIB: usize = 1024 * 1024;
const WORKSPACE: usize = 96 * MIB;
const TOTAL: usize = 896 * MIB;
const MAX_REPLY: usize = 8 * MIB;
const MAX_REQUEST: usize = 256 * 1024;
const DEADLINE: Duration = Duration::from_secs(12);
pub const FAILURE: &str =
    "PDF processing stopped. A resource limit was reached or the document is invalid.";
const FLAG: &str = "--pdfast-worker";
static RESERVED: AtomicUsize = AtomicUsize::new(0);

struct Permit(usize);
impl Permit {
    fn reserve(size: u64) -> Result<Self, OpenError> {
        if size > MAX_FILE {
            return Err(OpenError::Failed("This file exceeds the 512 MiB limit."));
        }
        let budget = WORKSPACE + size as usize;
        RESERVED
            .try_update(Ordering::AcqRel, Ordering::Acquire, |used| {
                (used + budget <= TOTAL).then_some(used + budget)
            })
            .map_err(|_| OpenError::Failed("Close another PDF before opening this document."))?;
        Ok(Self(budget))
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        RESERVED.fetch_sub(self.0, Ordering::AcqRel);
    }
}

#[derive(Serialize, Deserialize)]
struct Open {
    password: String,
    size: u64,
}
#[derive(Serialize, Deserialize)]
enum Metadata {
    Ready(Vec<Option<[f32; 2]>>, Vec<bool>),
    Locked,
    Invalid,
    TooManyPages,
}
#[derive(Serialize, Deserialize)]
enum Request {
    Render(Tile),
    Display(Tile),
    PrintPage {
        page: usize,
        turns: u8,
        full: [u32; 2],
        band_rows: u32,
    },
    Text(usize),
    Outline,
    Search(String, usize),
    Copy(Position, Position),
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
fn send(out: &mut impl Write, value: &impl Serialize, limit: usize) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > limit {
        return Err(invalid());
    }
    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
    out.write_all(&bytes)?;
    out.flush()
}
fn recv<T: DeserializeOwned>(input: &mut impl Read, limit: usize) -> io::Result<T> {
    let mut prefix = [0; 4];
    input.read_exact(&mut prefix)?;
    let n = u32::from_le_bytes(prefix) as usize;
    if n == 0 || n > limit {
        return Err(invalid());
    }
    let mut buf = vec![0; n];
    input.read_exact(&mut buf)?;
    Ok(serde_json::from_slice(&buf)?)
}

// Set policy in the dedicated child only, before creating the parser thread
// or reading any IPC (including the password). These are not filesystem or
// network access controls. Do not continue with a partially configured child.
#[cfg(unix)]
fn harden_unix_worker() -> io::Result<()> {
    rlimit::Resource::CORE.set(0, 0)?;
    rlimit::Resource::FSIZE.set(0, 0)?;
    #[cfg(target_os = "linux")]
    {
        rustix::thread::set_no_new_privs(true)?;
        // Linux ignores RLIMIT_CORE when core_pattern pipes to a helper.
        use rustix::process::{DumpableBehavior, set_dumpable_behavior};
        set_dumpable_behavior(DumpableBehavior::NotDumpable)?;
    }
    Ok(())
}

pub fn enter_worker() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(FLAG)) {
        return false;
    }
    #[cfg(windows)]
    if !pdf_windows::sandbox::is_isolated() {
        return true;
    }
    #[cfg(unix)]
    if harden_unix_worker().is_err() {
        // The broker gets EOF, never a Ready response or an unrestricted parser.
        return true;
    }
    // The child's stdout is exclusively the protocol stream. Keep the larger
    // parsing stack on this thread and never initialize eframe or the updater.
    let _ = std::thread::Builder::new()
        .stack_size(8 * MIB)
        .spawn(serve)
        .map(|t| t.join());
    true
}

fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let open: Open = recv(&mut input, MAX_REQUEST)?;
    if open.size > MAX_FILE {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        let limit = open.size + (WORKSPACE + 128 * MIB) as u64;
        rlimit::Resource::AS.set(limit, limit)?;
    }
    // Only the broker opens the source. Never give the parser a file path,
    // directory handle, or another copy of the document in the viewer.
    let mut data = Vec::new();
    data.try_reserve_exact(open.size as usize)
        .map_err(|_| invalid())?;
    data.resize(open.size as usize, 0);
    input.read_exact(&mut data)?;
    let doc = match Engine::parse(data, &open.password) {
        Ok(doc) => doc,
        Err(OpenError::Locked) => return send(&mut output, &Metadata::Locked, MAX_REPLY),
        Err(OpenError::Failed(reason)) => {
            let failure = if reason == TOO_MANY_PAGES {
                Metadata::TooManyPages
            } else {
                Metadata::Invalid
            };
            return send(&mut output, &failure, MAX_REPLY);
        }
    };
    drop(open);
    let graphics = (0..doc.sizes.len())
        .map(|page| doc.has_external_graphics(page))
        .collect();
    send(
        &mut output,
        &Metadata::Ready(doc.sizes.clone(), graphics),
        MAX_REPLY,
    )?;
    let mut pixels = Vec::new();
    let mut scratch = pdf_core::pixels::Scratch::default();
    loop {
        let request: Request = recv(&mut input, MAX_REQUEST)?;
        match request {
            Request::Render(tile) | Request::Display(tile) => {
                if !tile.valid() || !doc.permitted(tile.page) {
                    output.write_all(&[0])?;
                } else {
                    let bytes = (tile.size[0] * tile.size[1] * 4) as usize;
                    if pixels.capacity() > MIB && bytes <= MIB {
                        pixels = Vec::new();
                    }
                    if bytes > pixels.capacity() {
                        pixels = Vec::with_capacity(bytes);
                    }
                    pixels.resize(bytes, 0);
                    if doc.render_into(tile, &mut pixels).is_some() {
                        output.write_all(&[1])?;
                        if matches!(request, Request::Display(_)) {
                            let encoding = pdf_core::pixels::compact_with(
                                &mut scratch,
                                &mut pixels,
                                tile.size,
                            );
                            output.write_all(&encoding.tag().to_le_bytes())?;
                            let bytes = encoding.bytes(tile.size).ok_or_else(invalid)?;
                            output.write_all(&pixels[..bytes])?;
                        } else {
                            output.write_all(&pixels)?;
                        }
                    } else {
                        output.write_all(&[0])?;
                    }
                }
                output.flush()?;
                // Don't retain a large print batch or high-DPI preview for
                // the entire time the user reads a page.
                if pixels.capacity() > MIB {
                    pixels = Vec::new();
                }
            }
            Request::PrintPage {
                page,
                turns,
                full,
                band_rows,
            } => {
                let mut sent_any = false;
                let mut io_err = None;
                let result = doc.render_print_bands(page, turns, full, band_rows, |_, band| {
                    sent_any = true;
                    if let Err(err) = output
                        .write_all(&[1])
                        .and_then(|()| output.write_all(band))
                        .and_then(|()| output.flush())
                    {
                        io_err = Some(err);
                        return false;
                    }
                    let mut ack = [0];
                    match input.read_exact(&mut ack) {
                        Ok(()) => ack[0] == 1,
                        Err(err) => {
                            io_err = Some(err);
                            false
                        }
                    }
                });
                if let Some(err) = io_err {
                    return Err(err);
                }
                if result.is_none() && !sent_any {
                    output.write_all(&[0])?;
                    output.flush()?;
                }
            }
            Request::Text(page) => send(&mut output, &doc.unindexed_text(page), MAX_REPLY)?,
            Request::Outline => send(&mut output, &doc.outline(), MAX_REPLY)?,
            Request::Search(query, start) => send(
                &mut output,
                &doc.search_pages(&query, start..start.saturating_add(8), || false),
                MAX_REPLY,
            )?,
            Request::Copy(first, last) => {
                send(&mut output, &doc.selection(first, last), MAX_REPLY)?
            }
        }
    }
}

struct Session {
    input: ChildStdout,
    output: ChildStdin,
    timer: Sender<bool>,
    watcher: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Session {
    fn drop(&mut self) {
        // Close the timer channel before joining, even during a pending request.
        // Ensure job and temporary AppContainer profile teardown on normal close.
        drop(std::mem::replace(&mut self.timer, unbounded().0));
        if let Some(watcher) = self.watcher.take() {
            let _ = watcher.join();
        }
    }
}
impl Session {
    fn launch(exe: &Path, permit: Permit) -> io::Result<Self> {
        #[cfg(windows)]
        let mut child = pdf_windows::sandbox::spawn(exe, permit.0)?;
        #[cfg(not(windows))]
        let mut child = Command::new(exe)
            .env_clear()
            .arg(FLAG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if std::env::args_os()
            .nth(1)
            .is_some_and(|v| v == "--benchmark")
            || std::env::var_os("PDFAST_PROFILE_WORKERS").is_some()
        {
            println!("worker,{}", child.id());
        }
        let (timer, signals) = unbounded();
        let mut session = Self {
            input: child.stdout.take().unwrap(),
            output: child.stdin.take().unwrap(),
            timer,
            watcher: None,
        };
        session.watcher = Some(
            std::thread::Builder::new()
                .name("PDF watchdog".into())
                .spawn(move || {
                    while let Ok(true) = signals.recv() {
                        if !matches!(signals.recv_timeout(DEADLINE), Ok(false)) {
                            break;
                        }
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    drop(child);
                    drop(permit);
                })?,
        );
        Ok(session)
    }
    fn open(&mut self, open: &Open, mut file: fs::File) -> io::Result<Metadata> {
        self.timer.send(true).map_err(|_| invalid())?;
        send(&mut self.output, open, MAX_REQUEST)?;
        if io::copy(
            &mut Read::by_ref(&mut file).take(open.size),
            &mut self.output,
        )? != open.size
            || file.read(&mut [0])? != 0
        {
            return Err(invalid());
        }
        drop(file);
        let reply = recv(&mut self.input, MIB)?;
        self.timer.send(false).map_err(|_| invalid())?;
        Ok(reply)
    }
    fn call<T>(
        &mut self,
        req: &impl Serialize,
        reply: impl FnOnce(&mut ChildStdout) -> io::Result<T>,
    ) -> io::Result<T> {
        self.timer.send(true).map_err(|_| invalid())?;
        send(&mut self.output, req, MAX_REQUEST)?;
        let result = reply(&mut self.input)?;
        self.timer.send(false).map_err(|_| invalid())?;
        Ok(result)
    }
}

pub struct Document {
    pub sizes: Vec<Option<[f32; 2]>>,
    graphics: Vec<bool>,
    session: Mutex<Option<Session>>,
    stopped: AtomicBool,
}
impl Document {
    pub fn open(path: &Path, password: &str) -> Result<Self, OpenError> {
        let exe = std::env::current_exe().map_err(|_| OpenError::Failed(FAILURE))?;
        Self::open_in(&exe, path, password)
    }
    pub(crate) fn open_in(exe: &Path, path: &Path, password: &str) -> Result<Self, OpenError> {
        if fs::metadata(path).is_ok_and(|m| !m.is_file()) {
            return Err(OpenError::Failed("Choose a PDF file."));
        }
        let file = fs::File::open(path)
            .map_err(|_| OpenError::Failed("Check the file location and access permissions."))?;
        let meta = file
            .metadata()
            .map_err(|_| OpenError::Failed("Check the file location and access permissions."))?;
        if !meta.is_file() {
            return Err(OpenError::Failed("Choose a PDF file."));
        }
        let permit = Permit::reserve(meta.len())?;
        let mut session = Session::launch(exe, permit)
            .map_err(|_| OpenError::Failed("Could not start an isolated PDF worker."))?;
        let open = Open {
            password: password.to_owned(),
            size: meta.len(),
        };
        match session
            .open(&open, file)
            .map_err(|_| OpenError::Failed(FAILURE))?
        {
            Metadata::Locked => Err(OpenError::Locked),
            Metadata::Invalid => Err(OpenError::Failed("This file is damaged or is not a PDF.")),
            Metadata::TooManyPages => Err(OpenError::Failed(TOO_MANY_PAGES)),
            Metadata::Ready(sizes, graphics) => {
                if sizes.is_empty()
                    || sizes.len() > MAX_PAGES
                    || sizes.len() != graphics.len()
                    || sizes
                        .iter()
                        .flatten()
                        .flatten()
                        .any(|n| !(1.0..=MAX_PAGE_SIDE).contains(n))
                {
                    return Err(OpenError::Failed(FAILURE));
                }
                Ok(Self {
                    sizes,
                    graphics,
                    session: Mutex::new(Some(session)),
                    stopped: AtomicBool::new(false),
                })
            }
        }
    }
    pub fn failed(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }
    pub fn has_external_graphics(&self, page: usize) -> bool {
        self.graphics.get(page).copied().unwrap_or(false)
    }
    fn call<T>(
        &self,
        req: Request,
        read: impl FnOnce(&mut ChildStdout) -> io::Result<T>,
    ) -> Option<T> {
        let mut session = self.session.lock().ok()?;
        match session.as_mut()?.call(&req, read) {
            Ok(reply) => Some(reply),
            Err(_) => {
                self.stopped.store(true, Ordering::Release);
                *session = None;
                None
            }
        }
    }
    pub fn display(&self, tile: Tile) -> Option<(pdf_core::pixels::Encoding, Vec<u8>)> {
        if !tile.valid() || tile.page >= self.sizes.len() {
            return None;
        }
        self.call(Request::Display(tile), |input| {
            let mut status = [0];
            input.read_exact(&mut status)?;
            match status[0] {
                0 => return Ok(None),
                1 => {}
                _ => return Err(invalid()),
            }
            let mut tag = [0; 2];
            input.read_exact(&mut tag)?;
            let encoding = pdf_core::pixels::Encoding::from_tag(u16::from_le_bytes(tag))
                .ok_or_else(invalid)?;
            let n = encoding.bytes(tile.size).ok_or_else(invalid)?;
            let mut data = vec![0; n];
            input.read_exact(&mut data)?;
            Ok(Some((encoding, data)))
        })?
    }
    pub fn render_into(&self, tile: Tile, pixels: &mut [u8]) -> Option<()> {
        if !tile.valid()
            || tile.page >= self.sizes.len()
            || pixels.len() != (tile.size[0] * tile.size[1] * 4) as usize
        {
            return None;
        }
        self.call(Request::Render(tile), |input| {
            let mut ok = [0];
            input.read_exact(&mut ok)?;
            match ok[0] {
                0 => Ok(None),
                1 => {
                    input.read_exact(pixels)?;
                    Ok(Some(()))
                }
                _ => Err(invalid()),
            }
        })?
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn print_bands(
        &self,
        page: usize,
        turns: u8,
        full: [u32; 2],
        band_rows: u32,
        mut on_band: impl FnMut(u32, &mut [u8]) -> bool,
    ) -> Option<()> {
        if page >= self.sizes.len()
            || turns >= 4
            || !(1..=MAX_BITMAP_SIDE).contains(&full[0])
            || !(1..=MAX_BITMAP_SIDE).contains(&full[1])
            || band_rows == 0
            || !fits_bitmap([full[0], band_rows.min(full[1])])
        {
            return None;
        }
        let mut guard = self.session.lock().ok()?;
        let session = guard.as_mut()?;
        let result = (|| -> io::Result<Option<()>> {
            let req = Request::PrintPage {
                page,
                turns,
                full,
                band_rows,
            };
            session.timer.send(true).map_err(|_| invalid())?;
            send(&mut session.output, &req, MAX_REQUEST)?;
            let stride = full[0] as usize * 4;
            let mut buf = vec![0u8; stride * band_rows.min(full[1]) as usize];
            let mut first = true;
            for y in (0..full[1]).step_by(band_rows as usize) {
                if !first {
                    session.timer.send(true).map_err(|_| invalid())?;
                }
                let mut status = [0];
                session.input.read_exact(&mut status)?;
                if status[0] == 0 {
                    session.timer.send(false).map_err(|_| invalid())?;
                    return if first { Ok(None) } else { Err(invalid()) };
                }
                if status[0] != 1 {
                    return Err(invalid());
                }
                first = false;
                let rows = band_rows.min(full[1] - y);
                let len = stride * rows as usize;
                session.input.read_exact(&mut buf[..len])?;
                // Disarm watchdog while invoking slow printer callback.
                session.timer.send(false).map_err(|_| invalid())?;
                let cont = on_band(y, &mut buf[..len]);
                session.output.write_all(&[u8::from(cont)])?;
                session.output.flush()?;
                if !cont {
                    return Ok(Some(()));
                }
            }
            if first {
                session.timer.send(false).map_err(|_| invalid())?;
            }
            Ok(Some(()))
        })();
        match result {
            Ok(reply) => reply,
            Err(_) => {
                self.stopped.store(true, Ordering::Release);
                *guard = None;
                None
            }
        }
    }
    pub fn page_text(&self, page: usize) -> PageText {
        let mut text: PageText = self
            .call(Request::Text(page), |r| recv(r, 2 * MIB))
            .unwrap_or_default();
        text.rebuild_index();
        text
    }
    pub fn outline(&self) -> Vec<Bookmark> {
        self.call(Request::Outline, |r| recv(r, 4 * MIB))
            .unwrap_or_default()
    }
    pub fn selection(&self, first: Position, last: Position) -> Option<String> {
        self.call(Request::Copy(first, last), |r| recv(r, MAX_REPLY))?
    }
    pub fn search(&self, query: &str, cancelled: impl Fn() -> bool) -> SearchResults {
        let mut out = SearchResults::default();
        for start in (0..self.sizes.len()).step_by(8) {
            if cancelled() {
                break;
            }
            let Some(batch): Option<SearchResults> =
                self.call(Request::Search(query.into(), start), |r| recv(r, 2 * MIB))
            else {
                out.incomplete = true;
                break;
            };
            let space = MAX_HITS - out.hits.len();
            out.has_text |= batch.has_text;
            out.incomplete |= batch.incomplete || batch.hits.len() > space;
            out.hits.extend(batch.hits.into_iter().take(space));
            if out.hits.len() == MAX_HITS {
                out.incomplete = true;
                break;
            }
        }
        out
    }
}

// Compiled by the integration test target, which also builds the actual viewer.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_oversized_input_and_protocol_frames_before_allocating() {
        assert!(Permit::reserve(MAX_FILE + 1).is_err());
        for n in [0, MAX_REQUEST as u32 + 1, u32::MAX] {
            let bytes = n.to_le_bytes();
            let err = recv::<String>(&mut &bytes[..], MAX_REQUEST).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        }
    }

    #[test]
    fn watchdog_closes_unresponsive_worker_pipe() {
        let exe = Path::new(env!("CARGO_BIN_EXE_pdfast"));
        let mut session = Session::launch(exe, Permit::reserve(0).unwrap()).unwrap();
        // Leave the child waiting for its first request rather than making it
        // parse a difficult PDF. The watchdog must release a blocked reader.
        session.timer.send(true).unwrap();
        let start = std::time::Instant::now();
        let mut byte = [0];
        assert!(session.input.read_exact(&mut byte).is_err());
        assert!(start.elapsed() >= DEADLINE.saturating_sub(Duration::from_secs(1)));
        assert!(start.elapsed() < DEADLINE + Duration::from_secs(10));
    }
}

// tests/worker.rs includes this module and already exercises the production
// child through the IPC protocol with real (synthetic) fixture PDFs.
#[cfg(all(unix, test))]
mod unix_policy_tests {
    use super::*;

    #[test]
    fn worker_policy_is_inherited_by_parser_thread() {
        const HELPER: &str = "PDFAST_TEST_UNIX_POLICY_HELPER";
        const SUCCESS: &str = "worker-policy-checked";
        if std::env::var_os(HELPER).is_some() {
            harden_unix_worker().unwrap();
            std::thread::spawn(|| {
                assert_eq!(rlimit::Resource::CORE.get().unwrap(), (0, 0));
                assert_eq!(rlimit::Resource::FSIZE.get().unwrap(), (0, 0));
                #[cfg(target_os = "linux")]
                {
                    use rustix::process::{DumpableBehavior, dumpable_behavior};
                    assert_eq!(dumpable_behavior().unwrap(), DumpableBehavior::NotDumpable);
                    assert!(rustix::thread::no_new_privs().unwrap());
                }
            })
            .join()
            .unwrap();
            println!("{SUCCESS}");
            return;
        }
        // Never change limits for the shared test runner. Re-enter exactly
        // this test in a disposable child and ensure the filter really ran it.
        let current = std::thread::current();
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", current.name().unwrap(), "--nocapture"])
            .env(HELPER, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains(SUCCESS));
    }
}

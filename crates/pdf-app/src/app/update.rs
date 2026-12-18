//! Windows x64 portable releases. Only the primary desktop window enables this.
#[cfg(test)]
mod tests;
use super::{State, Tab};
use crossbeam_channel::Sender;
use eframe::egui::{self, Context, ViewportCommand};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use tempfile::{NamedTempFile, TempPath};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/onlypasha/PDFast/releases/latest";
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const BINARY: &str = "pdfast-windows-x86_64.exe";
const MANIFEST: &str = "pdfast-update.txt";
const SIGNATURE: &str = "pdfast-update.txt.minisig";
const PIN: &str = include_str!("update/release.pub");
const UNTRUSTED: &str = "The update signature could not be verified. Your version was kept.";
const DISABLED: &str = "This build has no trusted update key.";

// Only the public Ed25519 key is compiled in. No runtime configuration,
// network response or adjacent file can replace it.
fn public_key(pin: &str) -> Result<PublicKey> {
    let pin = pin.trim();
    if pin.len() != 56 || !pin.starts_with("RW") {
        return Err(DISABLED);
    }
    PublicKey::from_base64(pin).map_err(|_| DISABLED)
}
const INVALID: &str = "The release is missing a valid Windows update.";
const OFFLINE: &str = "Could not reach GitHub. Try again later.";
const DISK: &str = "Cannot save the update. Check free space and folder permissions.";
const CORRUPT: &str = "Update verification failed. Your version was kept.";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}
#[derive(Debug, Clone)]
struct Candidate {
    version: Version,
    size: u64,
    hash: String,
}
impl Candidate {
    fn url(&self, name: &str) -> String {
        format!(
            "https://github.com/onlypasha/PDFast/releases/download/v{}/{name}",
            self.version
        )
    }
    fn manifest(&self) -> String {
        format!(
            "PDFast v{}\nwindows-x86_64\n{BINARY}\n{}\n{}\n",
            self.version, self.size, self.hash
        )
    }
}

// Only a signed candidate can reach the offer or download states.
#[derive(Clone)]
struct Verified(Candidate);

fn authenticate(
    candidate: Candidate,
    manifest: &[u8],
    signature: &[u8],
    key: &PublicKey,
) -> Result<Verified> {
    if manifest != candidate.manifest().as_bytes() || signature.len() > 1024 {
        return Err(UNTRUSTED);
    }
    let text = std::str::from_utf8(signature).map_err(|_| UNTRUSTED)?;
    if text.lines().count() != 4 || !text.starts_with("untrusted comment: ") {
        return Err(UNTRUSTED);
    }
    let sig = Signature::decode(text).map_err(|_| UNTRUSTED)?;
    key.verify(manifest, &sig, false).map_err(|_| UNTRUSTED)?;
    Ok(Verified(candidate))
}

fn select(data: &[u8], current: &str) -> Result<Option<Candidate>> {
    let release: Release = serde_json::from_slice(data).map_err(|_| INVALID)?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let version =
        Version::parse(release.tag_name.strip_prefix('v').ok_or(INVALID)?).map_err(|_| INVALID)?;
    if !version.pre.is_empty()
        || !version.build.is_empty()
        || version <= Version::parse(current).map_err(|_| INVALID)?
    {
        return Ok(None);
    }
    // The old v0.2.2 updater must never see a compatible unsigned asset.
    if release.assets.iter().any(|a| a.name == "pdfast.exe") {
        return Err(INVALID);
    }
    let unique = |name: &str, limit: u64| {
        let mut assets = release.assets.iter().filter(|a| a.name == name);
        let asset = assets.next().ok_or(INVALID)?;
        if assets.next().is_some()
            || asset.state != "uploaded"
            || !(1..=limit).contains(&asset.size)
        {
            return Err(INVALID);
        }
        Ok(asset)
    };
    let asset = unique(BINARY, MAX_BYTES)?;
    let digest = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .ok_or(INVALID)?;
    if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(INVALID);
    }
    let candidate = Candidate {
        version,
        size: asset.size,
        hash: digest.to_ascii_lowercase(),
    };
    if candidate.url(BINARY) != asset.browser_download_url
        || candidate.url(MANIFEST) != unique(MANIFEST, 512)?.browser_download_url
        || candidate.url(SIGNATURE) != unique(SIGNATURE, 1024)?.browser_download_url
    {
        return Err(INVALID);
    }
    Ok(Some(candidate))
}

fn client(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(concat!("PDFast/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .https_only(true)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .timeout_connect(Some(Duration::from_secs(8)))
        .build()
        .new_agent()
}
fn check(current: &str) -> Result<Option<Verified>> {
    let key = public_key(PIN)?;
    let mut response = match client(15)
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(ureq::Error::StatusCode(403 | 429)) => {
            return Err("GitHub limited update checks. Try again later.");
        }
        Ok(r) if r.status() == 200 => r,
        _ => return Err(OFFLINE),
    };
    let bytes = response
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_vec()
        .map_err(|_| INVALID)?;
    let Some(candidate) = select(&bytes, current)? else {
        return Ok(None);
    };
    let agent = client(15);
    let manifest = asset_response(&agent, candidate.url(MANIFEST))?
        .body_mut()
        .with_config()
        .limit(512)
        .read_to_vec()
        .map_err(|_| INVALID)?;
    let signature = asset_response(&agent, candidate.url(SIGNATURE))?
        .body_mut()
        .with_config()
        .limit(1024)
        .read_to_vec()
        .map_err(|_| INVALID)?;
    authenticate(candidate, &manifest, &signature, &key).map(Some)
}

#[derive(Default)]
struct Progress {
    bytes: AtomicU64,
    cancelled: AtomicBool,
}
struct Package {
    path: TempPath,
    candidate: Verified,
}

fn asset_response(agent: &ureq::Agent, url: String) -> Result<ureq::http::Response<ureq::Body>> {
    let mut response = agent.get(url).call().map_err(|_| OFFLINE)?;
    if response.status().is_redirection() {
        let url = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .ok_or(INVALID)?;
        if !url.starts_with("https://release-assets.githubusercontent.com/")
            && !url.starts_with("https://objects.githubusercontent.com/")
        {
            return Err(INVALID);
        }
        response = agent.get(url).call().map_err(|_| OFFLINE)?;
    }
    if response.status() != 200 {
        return Err(OFFLINE);
    }
    Ok(response)
}

fn download(verified: Verified, progress: &Progress) -> Result<Package> {
    let candidate = &verified.0;
    let executable = std::env::current_exe().map_err(|_| DISK)?;
    let folder = executable.parent().ok_or(DISK)?;
    let mut file = NamedTempFile::new_in(folder).map_err(|_| DISK)?;
    let mut response = asset_response(&client(150), candidate.url(BINARY))?;
    receive(
        response.body_mut().as_reader(),
        file.as_file_mut(),
        candidate,
        progress,
    )?;
    file.as_file().sync_all().map_err(|_| DISK)?;
    let package = Package {
        path: file.into_temp_path(),
        candidate: verified,
    };
    verify(&package)?;
    Ok(package)
}

fn receive(
    mut input: impl Read,
    mut output: impl Write,
    candidate: &Candidate,
    progress: &Progress,
) -> Result<()> {
    let mut buffer = [0; 32768];
    let mut hash = Sha256::new();
    let mut total = 0;
    loop {
        if progress.cancelled.load(Ordering::Relaxed) {
            return Err("Update cancelled.");
        }
        let n = input.read(&mut buffer).map_err(|_| OFFLINE)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > candidate.size {
            return Err(CORRUPT);
        }
        hash.update(&buffer[..n]);
        output.write_all(&buffer[..n]).map_err(|_| DISK)?;
        progress.bytes.store(total, Ordering::Relaxed);
    }
    if total != candidate.size || format!("{:x}", hash.finalize()) != candidate.hash {
        return Err(CORRUPT);
    }
    Ok(())
}

// Recheck the bytes on disk before moving anything. Only accept Windows x64 PE.
fn verify(package: &Package) -> Result<()> {
    verified_file(&package.path, &package.candidate).map(drop)
}

fn verified_file(path: &Path, verified: &Verified) -> Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_SHARE_READ only. Prevent replacement or writes through launch.
    let mut source = File::options()
        .read(true)
        .share_mode(1)
        .open(path)
        .map_err(|_| DISK)?;
    receive(&mut source, io::sink(), &verified.0, &Progress::default())?;
    source.rewind().map_err(|_| DISK)?;
    let mut head = [0; 64];
    source.read_exact(&mut head).map_err(|_| CORRUPT)?;
    if &head[..2] != b"MZ" {
        return Err(CORRUPT);
    }
    let offset = u32::from_le_bytes(head[60..].try_into().unwrap());
    source
        .seek(io::SeekFrom::Start(offset as u64))
        .map_err(|_| CORRUPT)?;
    source.read_exact(&mut head[..6]).map_err(|_| CORRUPT)?;
    if &head[..6] != b"PE\0\0\x64\x86" {
        return Err(CORRUPT);
    }
    Ok(source)
}

pub struct Restart {
    package: Package,
    paths: Vec<PathBuf>,
}

// The old image can be renamed on Windows while it is still running. Keep a
// rollback copy on the same volume. Never overwrite an existing backup.
fn install(
    package: Package,
    exe: &Path,
    launch: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<Version> {
    verify(&package)?;
    let backup = tempfile::Builder::new()
        .prefix(&format!("PDFast-backup-v{VERSION}-"))
        .tempdir_in(exe.parent().ok_or(DISK)?)
        .map_err(|_| DISK)?;
    let previous = backup.path().join("pdfast.exe");
    fs::rename(exe, &previous).map_err(|_| DISK)?;
    // From this point the directory contains the only copy of the old binary.
    let directory = backup.keep();
    let rollback = || -> Result<()> {
        fs::rename(&previous, exe)
            .map_err(|_| "Restore pdfast.exe from the PDFast-backup folder.")?;
        let _ = fs::remove_dir(&directory);
        Ok(())
    };
    if package.path.persist_noclobber(exe).is_err() {
        rollback()?;
        return Err(DISK);
    }
    let result = verified_file(exe, &package.candidate).and_then(|_guard| {
        launch(exe).map_err(|_| "Could not start the new version. Your version was restored.")
    });
    if let Err(error) = result {
        rollback()?;
        return Err(error);
    }
    Ok(package.candidate.0.version)
}

impl Restart {
    pub fn run(self) {
        let result = std::env::current_exe().map_err(|_| DISK).and_then(|exe| {
            let version = install(self.package, &exe, |path| {
                Command::new(path).args(&self.paths).spawn().map(|_| ())
            })?;
            // ARP is installer metadata, not part of the update transaction.
            // A missing registration or denied write must not undo a successful launch.
            pdf_windows::installer::sync_display_version(&exe, &version.to_string());
            Ok(())
        });
        if let Err(message) = result {
            rfd::MessageDialog::new()
                .set_title("PDFast update failed")
                .set_level(rfd::MessageLevel::Error)
                .set_description(message)
                .show();
        }
    }
}

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Checking(JoinHandle<Result<Option<Verified>>>, bool),
    Offer(Verified),
    Downloading(JoinHandle<Result<Package>>, Arc<Progress>, u64),
    Message(&'static str),
    Restarting,
}
pub struct Updater {
    phase: Phase,
    next: Option<Instant>,
    restart: Sender<Restart>,
}
impl Updater {
    pub fn new(restart: Sender<Restart>) -> Option<Self> {
        public_key(PIN).ok()?;
        let next = std::env::var_os("PDFAST_NO_UPDATE_CHECK")
            .is_none()
            .then(|| Instant::now() + Duration::from_secs(3));
        Some(Self {
            phase: Phase::Idle,
            next,
            restart,
        })
    }
    pub fn busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking(..) | Phase::Downloading(..) | Phase::Restarting
        )
    }
    pub fn start(&mut self, manual: bool) {
        if self.busy() {
            return;
        }
        if self.next.is_some() {
            self.next = Some(Instant::now() + Duration::from_secs(86400));
        }
        self.phase = match std::thread::Builder::new()
            .name("release-check".into())
            .spawn(|| check(VERSION))
        {
            Ok(job) => Phase::Checking(job, manual),
            Err(_) => Phase::Message("Could not start update check."),
        };
    }
    fn fetch(&mut self, candidate: Verified) {
        let progress = Arc::<Progress>::default();
        let worker = progress.clone();
        let size = candidate.0.size;
        self.phase = match std::thread::Builder::new()
            .name("release-download".into())
            .spawn(move || download(candidate, &worker))
        {
            Ok(job) => Phase::Downloading(job, progress, size),
            Err(_) => Phase::Message("Could not start the download."),
        };
    }
    fn poll(&mut self, ctx: &Context, tabs: &[Tab], active: usize) {
        if let Some(next) = self.next
            && matches!(self.phase, Phase::Idle)
            && Instant::now() >= next
        {
            self.start(false);
        }
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Checking(job, manual) if job.is_finished() => {
                match job.join().unwrap_or(Err(OFFLINE)) {
                    Ok(Some(candidate)) => Phase::Offer(candidate),
                    Ok(None) if manual => Phase::Message(concat!(
                        "PDFast ",
                        env!("CARGO_PKG_VERSION"),
                        " is up to date."
                    )),
                    Err(message) if manual => Phase::Message(message),
                    _ => Phase::Idle,
                }
            }
            Phase::Downloading(job, progress, _) if job.is_finished() => {
                let result = job.join().unwrap_or(Err(OFFLINE));
                if progress.cancelled.load(Ordering::Relaxed) {
                    Phase::Idle
                } else {
                    match result {
                        Ok(package) => {
                            let mut visible = tabs
                                .iter()
                                .enumerate()
                                .filter(|(_, t)| !matches!(t.state, State::Error(_)))
                                .collect::<Vec<_>>();
                            visible.sort_by_key(|(index, _)| *index == active);
                            let paths = visible.into_iter().map(|(_, t)| t.path.clone()).collect();
                            if self.restart.send(Restart { package, paths }).is_ok() {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                                Phase::Restarting
                            } else {
                                Phase::Message("Could not schedule the update.")
                            }
                        }
                        Err(message) => Phase::Message(message),
                    }
                }
            }
            other => other,
        };
        if self.busy() {
            ctx.request_repaint_after_secs(0.15);
        }
        if matches!(self.phase, Phase::Idle)
            && let Some(next) = self.next
        {
            ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
        }
    }
    pub fn show(&mut self, ctx: &Context, tabs: &[Tab], active: usize, p: crate::ui::Palette) {
        self.poll(ctx, tabs, active);
        if matches!(
            self.phase,
            Phase::Idle | Phase::Checking(_, false) | Phase::Restarting
        ) {
            return;
        }
        let mut fetch = None;
        let mut dismiss = false;
        egui::TopBottomPanel::bottom("updates")
            .frame(egui::Frame::NONE.fill(p.base).inner_margin(10)).show(ctx,|ui| {
                ui.horizontal_wrapped(|ui|match &self.phase {
                    Phase::Checking(..)=>{ui.spinner();ui.label("Checking for updates…");}
                    Phase::Offer(c)=>{
                        ui.strong(format!("PDFast {} is available",c.0.version));
                        ui.label(format!("{:.1} MB",c.0.size as f64/1e6));
                        if ui.button("Update & Restart").on_hover_text("Download from GitHub and reopen your documents. Locked files will need their passwords.").clicked(){
                            fetch=Some(c.clone());
                        }
                        dismiss=ui.button("Later").clicked();
                    }
                    Phase::Downloading(_,progress,total)=>{
                        let done=progress.bytes.load(Ordering::Relaxed);
                        ui.label("Downloading update");
                        ui.add(egui::ProgressBar::new(done as f32 / *total as f32).desired_width(160.).show_percentage());
                        if ui.add_enabled(!progress.cancelled.load(Ordering::Relaxed),egui::Button::new("Cancel")).clicked(){
                            progress.cancelled.store(true,Ordering::Relaxed);
                        }
                    }
                    Phase::Message(message)=>{ui.label(*message);dismiss=ui.button("Dismiss").clicked();}
                    _=>{}
                });
            });
        if dismiss {
            self.phase = Phase::Idle;
            ctx.request_repaint();
        }
        if let Some(c) = fetch {
            self.fetch(c);
            ctx.request_repaint();
        }
    }
}

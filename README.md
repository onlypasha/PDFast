# PDFast

Offline PDF reader for Windows x64, built in Rust.

**Read up to eight PDFs in one window.** Zoom in on a table in an appendix, switch back to the report, and pick up at the exact scroll offset and zoom level you left. On Windows, each loaded PDF runs in its own AppContainer worker process with no extra capabilities.

**[Download & verify portable v0.3.2 (recommended)](#portable-version)** · [Release notes](https://github.com/onlypasha/PDFast/releases/tag/v0.3.2) · [Test results](#test-results-and-recent-main-updates) · [Build from source](#build-from-source)

## Portable version

[Download PDFast v0.3.2 for Windows x64](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/pdfast-windows-x86_64.exe) · [Manifest](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/pdfast-update.txt) · [Minisign signature](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/pdfast-update.txt.minisig)

Authenticate the portable executable before you run it. No installation is required.

1. Save all three files above in an empty folder.
2. Confirm the version and the full Ed25519 public key with the publisher through a trusted channel outside GitHub.
3. Follow the [PowerShell 7 verification guide (in Indonesian)](docs/SIGNED_UPDATES.md). Use `'0.3.2'` for `$v`. Verify the manifest signature, then confirm the executable matches the signed size and SHA-256. Stop if either check fails.
4. Run the verified executable from any folder you choose.

**Upgrading from v0.2.2 or the v0.3.0 preview requires a one-time manual migration.** Close PDFast and back up the old executable. Skip the old update button and keep the same profile folder to preserve your reading positions.

## Optional Windows installer (unsigned)

The [v0.3.2 Setup EXE](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/PDFast-0.3.2-Windows-x64-Setup.exe) has **no Authenticode signature** and is **not** covered by the portable release's Minisign manifest. Its [SHA-256 checksum](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/PDFast-0.3.2-Windows-x64-Setup.exe.sha256) detects file corruption, yet cannot independently verify the publisher. If you need publisher authentication before running software, use the portable release above.

Setup is for users who want a Start Menu shortcut and an entry in **Settings → Apps**. It installs offline into `%LOCALAPPDATA%\Programs\PDFast` without administrator access and leaves your default PDF reader unchanged. Close PDFast before installing. Do not rerun the published v0.3.2 installer over a newer version of the app. Uninstalling leaves your profile and reading history on disk.

## Reading and printing

Drop several PDFs onto the window or select **File → Open PDF…**. Press `F4` to browse thumbnails in **Pages** or jump to a section in **Contents**. Use `Ctrl+F` to search phrases that wrap across two lines on the same page. Image-only scans require OCR in another app before search can index them.

Each tab stores its own zoom, rotation, and color filter. On Windows, PDFast prints in the document's original colors and preserves tab rotation. **Sepia** and **Dark** filters and search highlights remain on screen only.

Choose **File → Recent Files** to reopen any of your last 10 documents where you left off. On Windows, PDFast writes file history and reading positions to `%LOCALAPPDATA%\PDFast\history.tsv` by default. Choose **Clear Recent Files** in that menu to delete both. Document passwords are never written to disk.

## Privacy, isolation, and updates

PDFast processes documents locally and sends no application telemetry. On Windows, a separate process parses and renders each PDF inside an AppContainer sandbox. The main UI process retains your user account permissions. Review [security limits and vulnerability reporting](SECURITY.md) before opening untrusted attachments.

On Unix (`main`), workers set the core dump size limit to zero before reading IPC, and Linux workers also enable `PR_SET_DUMPABLE=0` and `no_new_privs`. Unix workers still run with your user account permissions and do not yet restrict filesystem or network access.

On Windows x64, builds compiled with an embedded public key check GitHub at startup and every 24 hours. Those requests exclude file paths, reading history, and PDF contents. PDFast verifies the Minisign signature on the manifest before offering **Update & Restart**. Set `PDFAST_NO_UPDATE_CHECK=1` before launch to disable automatic checks. Manual checks remain available under **File → Check for Updates**.

## Test results and recent `main` updates

### Measured Windows results for v0.3.0

In a [local Windows benchmark](docs/PERFORMANCE_030.md) (Intel Iris Xe, DX12, Remote Display 32 Hz), v0.3.0 opened 109 public PDFs and rendered every sampled page in 108 of them. One scan (the 1930 IRS Form 1040, 3,592 × 6,130 px) exceeded the previous 16 MP image limit. Across eight tabs of synthetic documents, combined private memory peaked at **43.12 MB for text** and **59.50 MB for scans** (1 MB = 1,000,000 bytes). Remote Display tests did not establish a steady 60 FPS. Print tests covered rasterization only.

### Changes on `main` after v0.3.2

The current `main` branch includes the following unreleased improvements:

- **Streaming 1-bit CCITT decode up to 48 MP.** Decodes bilevel scans row by row without allocating a full `src_w × src_h` buffer and stops once past the requested output tile. In local public corpus testing, PDFast now passes **109/109** PDFs, including the 1930 IRS Form 1040 (~22 MP).
- **Streaming print (`Request::PrintPage`).** Streams print pages through the worker protocol instead of buffering the full page payload up front.
- **DX12 GPU upload and memory updates.** Adds a shared dynamic uniform buffer, bucketed texture reuse, reduced Windows font duplication, and tighter worker scratch buffers. Memory and frame-rate benchmarks have **not** been re-measured on `main` yet, so the v0.3.0 numbers above remain the latest published measurements.
- **Unix worker hardening.** Disables core dumps on Unix workers and enforces `PR_SET_DUMPABLE=0` and `no_new_privs` on Linux before parsing begins.

[Shortcuts and menus](#shortcuts-and-menus) · [Build from source](#build-from-source) · [Contributing](CONTRIBUTING.md) · [Apache License 2.0](LICENSE)

## Shortcuts and menus

| Action | Keys or menu |
| --- | --- |
| Open PDFs | `Ctrl+O` |
| Close tab | `Ctrl+W` |
| Next / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Reorder tabs | Drag the tab title |
| Find text | `Ctrl+F` |
| Next / previous match | `F3` / `Shift+F3` |
| Copy selected text | `Ctrl+C` |
| Close search or clear selection | `Esc` |
| Toggle the sidebar | `F4` |
| Previous / next page | `Page Up` / `Page Down` |
| First / last page | `Home` / `End` |
| Go to page | `Ctrl+G` → number → `Enter` |
| Zoom in / out | `Ctrl++` / `Ctrl+-` |
| Actual size | `Ctrl+0` |
| Fit width or page | **View → Fit to width** / **Fit to page** |
| Rotate clockwise | `Ctrl+R` |
| Page filter per tab | Half-filled circle → **Original**, **Sepia**, **Dark** |
| Dark theme | **View → Dark theme** |
| Toggle full screen | `F11` |
| Print on Windows | `Ctrl+P` |
| Set the default Windows reader | **File → Set as default reader…** |

On macOS, use `Command` for document shortcuts.

## Build from source

Use stable Rust and a linker for your platform. On Windows, install MSVC and Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. Linux and macOS support is experimental.

```powershell
cargo build --release --locked --bin pdfast
.\target\release\pdfast.exe "C:\Documents\Report.pdf" "C:\Documents\Appendix.pdf"
```

Linux / macOS · `./target/release/pdfast`

Set `PDFAST_PROFILE_DIR` to keep a test profile separate from your reading history.

### Local checks

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

### Code and benchmarks

| Crate | Responsibilities |
| --- | --- |
| [`pdf-app`](crates/pdf-app) | egui interface, tabs, search, and GPU cache |
| [`pdf-core`](crates/pdf-core) | PDF parsing with Hayro, text extraction, and rendering |
| [`pdf-windows`](crates/pdf-windows) | Process isolation and Win32 printing |

[Windows installer packaging](docs/WINDOWS_INSTALLER.md) · [Architecture](docs/ARCHITECTURE.md) · [Benchmark](docs/BENCHMARK.md) · [Memory profile](docs/MEMORY_PROFILE.md) · [DX12](docs/DX12_EVALUATION.md) · [CI](.github/workflows/ci.yml)

<details>
<summary>More technical documentation</summary>

- [Product requirements](docs/PRD.md)
- [Desktop features](docs/PHASE25.md)
- [Resource limits](docs/PHASE3.md)
- [Daily use tests](docs/DAILY_USE.md)
- [Performance v0.2.2](docs/PERFORMANCE_022.md) · [v0.2.1](docs/PERFORMANCE_021.md)

</details>

## License

PDFast uses the [Apache License 2.0](LICENSE). Dependencies and bundled fonts retain [their own licenses](docs/AUDIT_023.md).

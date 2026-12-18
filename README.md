# PDFast

**Read up to eight PDFs offline in one window.** Zoom in on a table in an appendix, then switch back to the report. Each tab keeps its own reading position and zoom level.

**[Download the PDFast v0.3.2 installer for Windows x64 (8.67 MB)](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/PDFast-0.3.2-Windows-x64-Setup.exe)**

[Installer SHA-256](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/PDFast-0.3.2-Windows-x64-Setup.exe.sha256) · [Portable version](#portable-version) · [Release notes](https://github.com/onlypasha/PDFast/releases/tag/v0.3.2)

## Install on Windows x64

Setup installs PDFast for your account in `%LOCALAPPDATA%\Programs\PDFast`. It adds a Start Menu shortcut and an entry in **Settings → Apps**. You can install offline without administrator access. Your default PDF reader stays the same.

The installer has **no Windows Authenticode signature**. Run this command in PowerShell from your download folder. Compare the full hash with the installer checksum above. If they differ, stop.

```powershell
Get-FileHash .\PDFast-0.3.2-Windows-x64-Setup.exe -Algorithm SHA256
```

Close PDFast before running Setup. Open **PDFast** from the Start Menu, then drag a PDF into the window. Uninstalling leaves your profile and reading history in place.

## Portable version

[Download the portable EXE for Windows x64](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/pdfast-windows-x86_64.exe) · [Manifest](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/pdfast-update.txt) · [Minisign signature](https://github.com/onlypasha/PDFast/releases/download/v0.3.2/pdfast-update.txt.minisig)

The portable EXE is identical to the one Setup installs. After verification, you can run it directly from a folder of your choice.

1. Save all three files above in an empty folder.
2. Confirm the version and the full Ed25519 public key with the publisher through a trusted channel outside GitHub.
3. Follow the [PowerShell 7 verification guide (in Indonesian)](docs/SIGNED_UPDATES.md) before running the EXE. Set `$v` to `'0.3.2'` in the PowerShell example. Verify the manifest’s Minisign signature and check the EXE’s size and SHA-256 against the manifest.

Minisign covers the portable EXE through the signed manifest. It does not authenticate the installer.

**Upgrading from v0.2.2 or the v0.3.0 preview requires a one-time manual migration.** Close PDFast and back up the old EXE. Skip the old update button and keep the same profile to preserve your reading positions.

## Reading and printing

Drop several PDFs into the window or choose **File → Open PDF…**. Press `F4` to browse thumbnails in **Pages** or jump to a chapter in **Contents**. Use `Ctrl+F` to find a phrase even when it spans two lines on the same page. Image-only scans need OCR in another application before you can search them.

Each tab has its own zoom, rotation, and color filter. On Windows, PDFast prints in the document’s original colors and respects the tab’s rotation. **Sepia** and **Dark** filters and search highlights stay on screen.

Choose **File → Recent Files** to pick up where you left off in any of your last 10 documents. On Windows, PDFast stores file history and reading positions in `%LOCALAPPDATA%\PDFast\history.tsv` by default. Choose **Clear Recent Files** in that menu to remove both. PDFast never saves document passwords to disk.

## Privacy and updates

PDFast processes documents on your computer and sends no application telemetry. On Windows, a separate process parses and renders PDFs inside an AppContainer. The main process retains your user permissions. Read about [security limits and vulnerability reporting](SECURITY.md).

On Windows x64, builds with an embedded public key check GitHub at startup and every 24 hours. These requests exclude file paths, reading history, and PDF contents. PDFast verifies the manifest signature before offering **Update & Restart**. Set `PDFAST_NO_UPDATE_CHECK=1` before launch to disable automatic checks. You can still use **File → Check for Updates**.

## Windows test results for v0.3.0

In a [local test](docs/PERFORMANCE_030.md), PDFast opened 109 public PDFs and rendered every sampled page in 108 of them. One scan exceeded the pixel limit. With eight tabs of synthetic documents, combined private memory peaked at **43.12 MB for text** and **59.50 MB for scans**. The Remote Display tests did not establish a steady 60 FPS. Print tests covered rasterization only.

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

Use stable Rust and a linker for your platform. On Windows, use MSVC and Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. Linux and macOS support is experimental.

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

# PDFast v0.3.1 Windows x64 setup

The setup installs the same verified portable EXE under `%LOCALAPPDATA%\Programs\PDFast\pdfast.exe`. It creates a per-user Start Menu shortcut and an entry in **Settings > Apps**. Close PDFast before installing, reinstalling or uninstalling. Use `/S` for unattended installation or removal. The installer does not fetch dependencies or change PDF associations. Uninstall preserves the separate profile, reading history and any updater backups.

The installer has **no Authenticode signature**. The Minisign signature authenticates the portable payload via its manifest. The adjacent SHA-256 file checks the installer download for corruption and does not independently establish its publisher.

[Download setup](https://github.com/onlypasha/PDFast/releases/download/v0.3.1/PDFast-0.3.1-Windows-x64-Setup.exe) · [Checksum](https://github.com/onlypasha/PDFast/releases/download/v0.3.1/PDFast-0.3.1-Windows-x64-Setup.exe.sha256) · [Publication and download checks](https://github.com/onlypasha/PDFast/actions/runs/50095710354)

```text
10dcbb64f2406332508819a5b6f56cf34c92674f2e7dc4239679ce205d2e17ac  PDFast-0.3.1-Windows-x64-Setup.exe
```

## Build on Windows x64

Use PowerShell 7 and NSIS 3.13. Run from the repository root on a networked build machine. Choose a new output directory.

```powershell
./tools/release/windows/Build-Setup.ps1 -Directory "$env:TEMP\pdfast-setup-v031" -MakeNSIS C:\msys64\mingw64\bin\makensis.exe
```

The script downloads all three original release assets, checks their fixed hashes and payload size, checks the ED header, then runs the repository verifier with the pinned Minisign 2.0.1 CLI and public key. It never builds the PDF reader. The two files under `dist` are the setup and its checksum. Rebuilding with another compiler package or at another time can change the installer digest. Publish the exact tested artifact.

## Test and publish

[Windows installer CI](../.github/workflows/windows-installer.yml) provisions the compiler and uses a temporary standard account on a disposable Windows runner. It checks the installed bytes, shortcut, uninstall registry values and PDF association. A responsive PDFast window and a new history record for `navigation.pdf` demonstrate that the app opened the fixture. The smoke test does not compare pixels or navigate the Settings UI.

The [Windows setup run](https://github.com/onlypasha/PDFast/actions/runs/50095414642) passed installation, GUI opening, reinstallation and removal with the same history hash. The [Windows updater regression](https://github.com/onlypasha/PDFast/actions/runs/50093869760) checked that the extra filenames leave portable update selection unchanged.

The packaging job has read-only repository permissions. The general repository CI also builds Rust code independently. Its outputs are never used for setup. Publication is a separate, version-specific operation. Never re-upload the original three files or introduce an asset called `pdfast.exe`. For a future version, review the new signed release and refresh every version-specific pin and test expectation before packaging.

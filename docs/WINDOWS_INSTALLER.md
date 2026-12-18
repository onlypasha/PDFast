# Windows x64 installer

PDFast 0.3.2 uses Inno Setup 7.1.1. It installs the portable EXE in `%LOCALAPPDATA%\Programs\PDFast`, adds a Start Menu shortcut, and registers a per-user uninstaller. Setup works offline and leaves the default PDF association alone. Uninstall keeps the separate profile, history and updater backups.

The Windows SDK resource compiler embeds [PDFast.ico](../crates/pdf-app/PDFast.ico) and the package version in the application at link time. Set `RC` to the full path of `rc.exe` if the SDK is outside the standard location. The app icon includes ten sizes from 16 to 256 pixels. Setup uses the same file for its shell icon and the wizard artwork.

## Stage and test before signing

1. On a reviewed release branch named `release/vX.Y.Z`, build once using [release CI](../.github/workflows/ci.yml). The version comes from `[workspace.package].version` in Cargo.toml. Check the successful run’s commit, file size and full SHA-256.
2. Dispatch the read-only [Windows installer workflow](../.github/workflows/windows-installer.yml) on that exact branch with the successful CI run ID (`run`) and full SHA (`commit`). CI retrieves the original portable artifact and prepares an unsigned manifest. It uses a digest-pinned Inno compiler and an explicit `-CandidateOnly` build **solely for testing**.
3. On a fresh standard-user profile, the job drives the interactive wizard, checks shell integration and installed EXE bytes, opens the navigation fixture, exercises reinstall, refuses a newer on-disk executable despite a stale uninstall entry, uninstalls, and migrates the v0.3.1 NSIS install. It does not compare rendered pixels. The test installer is not uploaded.
4. Download only `pdfast-vX.Y.Z-offline-signing` (EXE and unsigned manifest). Recheck the build record, public-key pin and canonical manifest; follow the [offline signing procedure](SIGNED_UPDATES.md). The signing key and passphrase never belong on the build machine or runner.

## Build the installer for distribution on Windows

Use PowerShell 7, the **reviewed packaging checkout for this same version**, and a trusted Minisign installation (2.0.1). Confirm the checkout’s `crates/pdf-app/src/app/update/release.pub` matches the public key you already trust. In a private folder place the unchanged `pdfast-windows-x86_64.exe`, `pdfast-update.txt` and `pdfast-update.txt.minisig` together. From the checkout root:

```powershell
$hash = Read-Host 'Full SHA-256 from the reviewed release CI run'
./tools/release/windows/Build-Setup.ps1 `
    -Payload C:\staging\pdfast-windows-x86_64.exe `
    -ExpectedHash $hash -Directory .\target\verified-setup `
    -Compiler 'C:\Program Files\Inno Setup 7\ISCC.exe' `
    -Minisign 'C:\tools\minisign.exe'
```

Use fresh output directories and trusted compiler/verifier paths. The script authenticates the manifest with the pinned public key, checks the payload bytes, Windows x64 PE and version resource, and passes the workspace version to Inno. A missing signature is an error, not a fallback to hash-only mode. **Never publish a pre-sign test candidate.** Recheck the final setup’s hash and run the same standard-user smoke suite against the exact final `dist` EXE (including install, refusal to downgrade, reinstall, migration and uninstall). The test harness takes `-Expected <portable SHA-256> -Version X.Y.Z` and needs the files staged by the workflow’s standard-user step. Rebuilding may change installer bytes, so a test of an earlier build is not a substitute.

The checksum in `dist` detects corruption. Verifying the payload during packaging does **not** sign the installer or authenticate it to recipients. Keep the verified portable release as the recommended download until the installer itself can be independently authenticated. Neither this script nor the staging workflow publishes assets or changes a Git tag or an existing release.

For unattended installation or removal use `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`. Close PDFast first. Setups built from this checkout compare the installed file version (not **Settings → Apps**) before modifying anything. The original signed v0.3.1 payload is explicitly recognized even without version resources. An unknown, unversioned image is not overwritten. A normal launch of the patched app also repairs a stale **Settings → Apps** version when it matches its existing per-user Inno installation; a portable copy does not register itself. Previously published installers do not acquire these safeguards: do not run an old setup over a newer executable.

## Previous release

[PDFast 0.3.1](https://github.com/onlypasha/PDFast/releases/tag/v0.3.1) uses NSIS and the old `/S` switch. See its [archived packaging and test instructions](https://github.com/onlypasha/PDFast/blob/a8a87a3d486772fce0a6268b90dd3066a340e640/docs/WINDOWS_INSTALLER.md).

# Windows x64 installer

PDFast 0.3.2 uses Inno Setup 7.1.1. It installs the portable EXE in `%LOCALAPPDATA%\Programs\PDFast`, adds a Start Menu shortcut, and registers a per-user uninstaller. Setup works offline and leaves the default PDF association alone. Uninstall keeps the separate profile, history and updater backups.

The Windows SDK resource compiler embeds [PDFast.ico](../crates/pdf-app/PDFast.ico) and the package version in the application at link time. Set `RC` to the full path of `rc.exe` if the SDK is outside the standard location. The app icon includes ten sizes from 16 to 256 pixels. Setup uses the same file for its shell icon and the wizard artwork.

## Stage and test before signing

1. Build once from the reviewed `release/v0.3.2` commit using [release CI](../.github/workflows/ci.yml). Check the CI results, commit, file size and full SHA-256. The Windows upload contains an unsigned EXE.
2. Run the [installer workflow](../.github/workflows/windows-installer.yml) against that successful run and full commit SHA. It retrieves the exact artifact, checks the version, PE architecture and embedded icons, and prepares a canonical unsigned manifest. The installer compiler is pinned by SHA-256. The installer job never invokes Cargo.
3. On a disposable Windows x64 runner the smoke test uses a fresh standard account. It drives the interactive wizard, checks the Start Menu shortcut, uninstall registration, PDF association and installed EXE digest, then opens the navigation fixture in PDFast. A responsive window and a new history entry confirm the app opened the document. The test also exercises reinstall, uninstall and migration from the published v0.3.1 NSIS installer. It does not compare rendered pixels.
4. Download `pdfast-v0.3.2-offline-signing` on a separate networked computer. Transfer the EXE and unsigned manifest to the offline device. Recheck the public key and compare the EXE with the trusted build record. Independently reconstruct and compare all five manifest lines including the final LF before signing. Follow the [offline signing procedure](SIGNED_UPDATES.md). Never put signing secrets on a runner.
5. Keep `pdfast-setup-tested` separate. After signing, verify the original EXE, manifest and signature together using [Verify-Pdfast.ps1](../tools/release/Verify-Pdfast.ps1) with the trusted key. Only pair this installer with that exact tested payload. The manifest does not sign the installer. The installer checksum is for integrity and provides no Authenticode signature.

Neither staging nor packaging publishes assets, changes a Git tag or modifies an existing release. Update the README download links only after publication.

## Repeat packaging on a Windows build machine

Use PowerShell 7, the staged EXE and the SHA-256 recorded by release CI. Choose a new output folder.

```powershell
$hash = Read-Host 'Full release CI SHA-256'
./tools/release/windows/Build-Setup.ps1 -Payload .\pdfast-windows-x86_64.exe -ExpectedHash $hash -Directory .\target\setup-032 -Compiler 'C:\Program Files\Inno Setup 7\ISCC.exe'
```

The installer and its checksum appear in `dist`. A new build can have a different digest and needs its own tests. For unattended installation or removal use `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`. Close PDFast first.

## Previous release

[PDFast 0.3.1](https://github.com/onlypasha/PDFast/releases/tag/v0.3.1) uses NSIS and the old `/S` switch. See its [archived packaging and test instructions](https://github.com/onlypasha/PDFast/blob/a8a87a3d486772fce0a6268b90dd3066a340e640/docs/WINDOWS_INSTALLER.md).

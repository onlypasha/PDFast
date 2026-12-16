# Offline interoperability test. Uses a synthetic PE header, never runs it.
param([string]$Minisign='minisign.exe')
$ErrorActionPreference='Stop'
$dir = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
$verify = Join-Path $PSScriptRoot 'Verify-Pdfast.ps1'
$configuration = @{
    Directory = $dir.FullName
    Version = '0.10.0'
    PublicKey = (Get-Content -Raw -LiteralPath "$PSScriptRoot/test-data/test.pub").Trim()
    Minisign = $Minisign
}
$file = Join-Path $dir.FullName 'pdfast-windows-x86_64.exe'
$manifest = Join-Path $dir.FullName 'pdfast-update.txt'
$signature = "$manifest.minisig"
function Assert-PdfastRejection {
    try { & $verify @configuration } catch { return }
    throw 'Invalid package accepted'
}
try {
    $bytes = [byte[]]::new(1024)
    $bytes[0]=77
    $bytes[1]=90
    $bytes[60]=64
    $bytes[64]=80
    $bytes[65]=69
    $bytes[68]=100
    $bytes[69]=134
    [IO.File]::WriteAllBytes($file,$bytes)
    & $verify @configuration -PrepareOffline
    Assert-PdfastRejection
    Copy-Item -LiteralPath "$PSScriptRoot/test-data/manifest.minisig" -Destination $signature
    & $verify @configuration
    $configuration.Version='0.11.0'
    Assert-PdfastRejection
    $configuration.Version='0.10.0'
    $bytes[300]=7
    [IO.File]::WriteAllBytes($file,$bytes)
    Assert-PdfastRejection
    Write-Output 'Verification tests passed.'
} finally {
    foreach ($path in @($file,$manifest,$signature)) {
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
    }
    [IO.Directory]::Delete($dir.FullName)
}

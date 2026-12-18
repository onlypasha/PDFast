# PowerShell 7. Use a reviewed copy of this script and an independently trusted pin.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$PublicKey,
    [string]$Minisign = 'minisign.exe',
    [switch]$PrepareOffline
)
$ErrorActionPreference = 'Stop'
if ($Version -cnotmatch '\A(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\z') {
    throw 'Expected a stable version such as 0.2.4.'
}
if ($PublicKey -cnotmatch '\ARW[A-Za-z0-9+/]{54}\z') { throw 'Expected an Ed25519 public key.' }
$root = (Get-Item -LiteralPath $Directory).FullName
$name = 'pdfast-windows-x86_64.exe'
$file = Get-Item -LiteralPath (Join-Path $root $name)
if ($file.Length -lt 70 -or $file.Length -gt 64MB) { throw 'Invalid executable size.' }
if (Test-Path -LiteralPath (Join-Path $root 'pdfast.exe')) { throw 'Remove the legacy asset from the staging directory.' }
$manifest = Join-Path $root 'pdfast-update.txt'
$signature = "$manifest.minisig"
$stream = [IO.File]::OpenRead($file.FullName)
try {
    $reader = [IO.BinaryReader]::new($stream)
    if ($reader.ReadUInt16() -ne 0x5A4D) { throw 'Invalid DOS header.' }
    $stream.Position = 60
    $stream.Position = $reader.ReadUInt32()
    if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
        throw 'Expected Windows x86_64 PE.'
    }
    $stream.Position = 0
    $hash = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash.ToLowerInvariant()
    $expected = "PDFast v$Version`nwindows-x86_64`n$name`n$($file.Length)`n$hash`n"
    if ($PrepareOffline) {
        if (Test-Path -LiteralPath $signature) { throw 'Directory already contains a signature.' }
        $output = [IO.File]::Open($manifest, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
        try {
            $bytes = [Text.Encoding]::ASCII.GetBytes($expected)
            $output.Write($bytes, 0, $bytes.Length)
        } finally { $output.Dispose() }
        Write-Output "UNSIGNED manifest prepared. Review version $Version and SHA-256 $hash offline."
        return
    }
    if ((Get-Item -LiteralPath $manifest).Length -gt 512 -or
        (Get-Item -LiteralPath $signature).Length -gt 1024) { throw 'Unexpected metadata size.' }
    # The updater accepts only four-line prehashed ED signatures; older CLIs
    # may accept a legacy Ed packet despite -H. Check the packet, not the key.
    $sigGuard = [IO.File]::OpenRead($signature)
    try {
        $lines = [IO.File]::ReadAllLines($signature)
        if ($lines.Count -ne 4 -or !$lines[0].StartsWith('untrusted comment: ')) {
            throw 'Expected four-line prehashed Minisign signature.'
        }
        $packet = [Convert]::FromBase64String($lines[1])
        if ($packet.Length -ne 74 -or $packet[0] -ne 69 -or $packet[1] -ne 68) {
            throw 'Expected prehashed ED signature.'
        }
        $inputFile = [IO.File]::OpenRead($manifest)
        try {
            $data = [IO.BinaryReader]::new($inputFile).ReadBytes(513)
            if ([Convert]::ToBase64String($data) -cne [Convert]::ToBase64String([Text.Encoding]::ASCII.GetBytes($expected))) {
                throw 'Mismatch in version, target, filename, length or digest.'
            }
            $cli = (Get-Command -Name $Minisign -CommandType Application -ErrorAction Stop).Source
            & $cli -V -H -P $PublicKey -m $manifest -x $signature -q
            if ($LASTEXITCODE -ne 0) { throw 'Minisign verification failed.' }
        } finally { $inputFile.Dispose() }
    } finally { $sigGuard.Dispose() }
    Write-Output "Verified PDFast v$Version for Windows x64. SHA-256 $hash"
} finally { $stream.Dispose() }

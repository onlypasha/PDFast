#requires -Version 7.0
# The default (distribution) path accepts only a payload named by its signed
# manifest. -CandidateOnly is a deliberate exception for disposable CI smoke tests.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Payload,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedHash,
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][string]$Compiler,
    [string]$Minisign = 'minisign.exe',
    [switch]$CandidateOnly
)
$ErrorActionPreference = 'Stop'
$version = & "$PSScriptRoot/Get-ReleaseVersion.ps1"
$exe = Get-Item -LiteralPath $Payload
if ($exe.PSIsContainer -or $exe.Name -cne 'pdfast-windows-x86_64.exe') { throw 'Wrong portable filename' }
if (Test-Path -LiteralPath $Directory) { throw 'Use a new, private build directory.' }

function New-Setup {
    $root = (New-Item -ItemType Directory -Path $Directory).FullName
    $dist = (New-Item -ItemType Directory -Path "$root\dist").FullName

    # Use the 256px mark from the same icon resource as Explorer. Keep the
    # welcome panel transparent so Inno can adapt it to the user's Windows theme.
    Add-Type -AssemblyName System.Drawing
    $ico = (Resolve-Path "$PSScriptRoot\..\..\..\crates\pdf-app\PDFast.ico").Path
    # System.Drawing.Icon can select 128px even when asked for 256px.
    $bytes = [IO.File]::ReadAllBytes($ico)
    $entry = 6 + 16 * ([BitConverter]::ToUInt16($bytes,4) - 1)
    if ($bytes[$entry] -ne 0 -or $bytes[$entry+1] -ne 0) { throw 'Expected a 256px PNG' }
    $offset = [BitConverter]::ToInt32($bytes, $entry+12)
    $size = [BitConverter]::ToInt32($bytes, $entry+8)
    $stream = [IO.MemoryStream]::new($bytes, $offset, $size)
    $mark = [Drawing.Bitmap]::new($stream)
    if ($mark.Width -ne 256 -or $mark.Height -ne 256) { throw 'Invalid wizard logo' }
    $panel = [Drawing.Bitmap]::new(492,942)
    $graphics = [Drawing.Graphics]::FromImage($panel)
    try {
        $mark.Save("$root\mark.png", [Drawing.Imaging.ImageFormat]::Png)
        $graphics.DrawImage($mark, 118, 343, 256, 256)
        $panel.Save("$root\welcome.png", [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose()
        $panel.Dispose()
        $mark.Dispose()
        $stream.Dispose()
    }

    & $Compiler "/DVersion=$version" "/DPayload=$($exe.FullName)" "/DArt=$root" "/O$dist" "$PSScriptRoot\PDFast.iss"
    if ($LASTEXITCODE) { throw 'Inno Setup compilation failed' }
    $name = "PDFast-$version-Windows-x64-Setup.exe"
    $hash = (Get-FileHash -LiteralPath "$dist\$name").Hash.ToLowerInvariant()
    "$hash  $name" | Set-Content -LiteralPath "$dist\$name.sha256" -Encoding ascii
    Write-Output "Installer SHA-256 $hash"
}

# On Windows this denies writes/deletion between verification and the Inno
# compiler's subsequent read. Only the reviewed checkout supplies the pin.
$guard = [IO.File]::Open($exe.FullName, 'Open', 'Read', 'Read')
try {
    if ((Get-FileHash -InputStream $guard -Algorithm SHA256).Hash -ine $ExpectedHash) {
        throw 'Wrong payload SHA-256'
    }
    if (!$CandidateOnly) {
        $pin = (Get-Content -Raw -LiteralPath "$PSScriptRoot/../../../crates/pdf-app/src/app/update/release.pub").Trim()
        & "$PSScriptRoot/../Verify-Pdfast.ps1" -Directory $exe.DirectoryName -Version $version -PublicKey $pin -Minisign $Minisign
    } else {
        Write-Warning 'Building a test candidate without authenticating its manifest. Do not distribute this installer.'
    }
    $info = $exe.VersionInfo
    $fileVersion = "$($info.FileMajorPart).$($info.FileMinorPart).$($info.FileBuildPart).$($info.FilePrivatePart)"
    if ($info.ProductVersion -cne $version -or $fileVersion -cne "$version.0") { throw 'Wrong PE version' }
    New-Setup
} finally { $guard.Dispose() }

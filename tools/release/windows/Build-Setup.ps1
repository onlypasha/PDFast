#requires -Version 7.0
# Packaging only. The caller must supply the SHA-256 from the reviewed release build.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Payload,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedHash,
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][string]$Compiler
)
$ErrorActionPreference = 'Stop'
$exe = Get-Item -LiteralPath $Payload
if ((Get-FileHash -LiteralPath $exe.FullName).Hash -ine $ExpectedHash -or
    $exe.VersionInfo.ProductVersion -cne '0.3.2') { throw 'Wrong payload or version' }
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

& $Compiler "/DPayload=$($exe.FullName)" "/DArt=$root" "/O$dist" "$PSScriptRoot\PDFast.iss"
if ($LASTEXITCODE) { throw 'Inno Setup compilation failed' }
$name = 'PDFast-0.3.2-Windows-x64-Setup.exe'
$hash = (Get-FileHash -LiteralPath "$dist\$name").Hash.ToLowerInvariant()
"$hash  $name" | Set-Content -LiteralPath "$dist\$name.sha256" -Encoding ascii
Write-Output "Installer SHA-256 $hash"

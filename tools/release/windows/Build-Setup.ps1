#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Directory,
    [string]$MakeNSIS = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
)
$ErrorActionPreference = 'Stop'
$root = (New-Item -ItemType Directory -Path $Directory).FullName
$payload = "$root\payload"
& "$PSScriptRoot\Get-Payload.ps1" -Directory $payload
$version = & $MakeNSIS /VERSION
if ($LASTEXITCODE -or $version -notmatch '^v3\.11(\D|$)') { throw "Expected NSIS 3.11, found $version" }
$out = (New-Item -ItemType Directory -Path "$root\dist").FullName
$name = 'PDFast-0.3.1-Windows-x64-Setup.exe'
& $MakeNSIS /WX "/DPAYLOAD=$payload\pdfast-windows-x86_64.exe" "/DOUTPUT=$out\$name" "$PSScriptRoot\PDFast.nsi"
if ($LASTEXITCODE) { throw 'makensis failed' }
$hash = (Get-FileHash -LiteralPath "$out\$name").Hash.ToLowerInvariant()
"$hash  $name" | Set-Content -LiteralPath "$out\$name.sha256" -Encoding ascii
Write-Output "Installer SHA-256 $hash"

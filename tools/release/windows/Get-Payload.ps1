#requires -Version 7.0
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = 'Stop'
$dir = (New-Item -ItemType Directory -Path $Directory).FullName
$pin = 'RWRHDwXUksEosrOhelZXGNzLcLOnzmHke5D5zVxd1u9QwGnmRLNvPL3t'
if ((Get-Content -Raw -LiteralPath "$PSScriptRoot/../../../crates/pdf-app/src/app/update/release.pub").Trim() -cne $pin) {
    throw 'Unexpected updater public key'
}
$hashes = [ordered]@{
    'pdfast-update.txt' = '1998946192ce9338ad6f83e0224d3a56adbdc3b15c910013c308dc0356df423d'
    'pdfast-update.txt.minisig' = '53fb80680e18b2cbfd427fef7b6ce854cdaa5fe18e3bb7d5ade11c6003a0dedd'
    'pdfast-windows-x86_64.exe' = 'e156a2abd8214f1c3a6378fbbd133a5dc421eec2e8cb990b565b802923614445'
}
$base = 'https://github.com/onlypasha/PDFast/releases/download/v0.3.1'
foreach ($name in $hashes.Keys) {
    Invoke-WebRequest "$base/$name" -OutFile "$dir/$name" -MaximumRetryCount 3
    if ((Get-FileHash -LiteralPath "$dir/$name").Hash -ine $hashes[$name]) { throw "Wrong digest for $name" }
}
if ((Get-Item -LiteralPath "$dir/pdfast-windows-x86_64.exe").Length -ne 17567232) { throw 'Wrong payload size' }
$header = [Convert]::FromBase64String([IO.File]::ReadAllLines("$dir/pdfast-update.txt.minisig")[1])
if ($header[0] -ne 0x45 -or $header[1] -ne 0x44) { throw 'Expected ED signature' }
$zip = "$dir/minisign.zip"
Invoke-WebRequest 'https://github.com/jedisct1/minisign/releases/download/2.0.1/minisign-2.0.1-win64.zip' -OutFile $zip -MaximumRetryCount 3
if ((Get-FileHash -LiteralPath $zip).Hash -ine 'c96dba875b7b8ad9c0e5f1341182ee1854f03f8b0315dfd7faa39a9770297bf9') {
    throw 'Minisign ZIP mismatch'
}
Expand-Archive -LiteralPath $zip -DestinationPath "$dir/tool"
& "$PSScriptRoot/../Verify-Pdfast.ps1" -Directory $dir -Version 0.3.1 -PublicKey $pin -Minisign "$dir/tool/minisign-win64/x86_64/minisign.exe"

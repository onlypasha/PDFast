#requires -Version 7.0
# Build an inert resource-only PE. The downgrade test reads it as metadata;
# it never loads or executes the file.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory)][string]$Output
)
$ErrorActionPreference = 'Stop'
$Output = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
$tools = [Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
$rc = if ($env:RC) { $env:RC } else {
    Get-ChildItem -LiteralPath "$tools\Windows Kits\10\bin" -Directory |
        Sort-Object Name -Descending |
        ForEach-Object { Join-Path $_.FullName 'x64\rc.exe' } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
        Select-Object -First 1
}
$vswhere = "$tools\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or !$vs) { throw 'Could not find MSVC Build Tools for the test fixture' }
$vc = Join-Path $vs 'VC\Tools\MSVC'
$link = Get-ChildItem -LiteralPath $vc -Directory |
    Sort-Object Name -Descending |
    ForEach-Object { Join-Path $_.FullName 'bin\Hostx64\x64\link.exe' } |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Select-Object -First 1
if (!$rc -or !$link) { throw 'Could not find x64 rc.exe and link.exe for the test fixture' }
$tmp = (New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ('pdfast-rc-' + [guid]::NewGuid()))).FullName
try {
    $fields = ($Version -replace '\.', ',') + ',1'
    @"
1 VERSIONINFO
FILEVERSION $fields
PRODUCTVERSION $fields
FILEOS 0x40004
FILETYPE 2
BEGIN
END
"@ | Set-Content -LiteralPath "$tmp\newer.rc" -Encoding ascii
    & $rc /nologo /fo "$tmp\newer.res" "$tmp\newer.rc"
    if ($LASTEXITCODE -ne 0) { throw 'Could not compile VERSIONINFO fixture' }
    & $link /NOLOGO /DLL /NOENTRY /MACHINE:X64 "/OUT:$Output" "$tmp\newer.res"
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $Output -PathType Leaf)) { throw 'Could not link VERSIONINFO fixture' }
} finally { [IO.Directory]::Delete($tmp, $true) }

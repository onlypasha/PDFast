#requires -Version 7.0
# Packaging has no Cargo dependency. Accept only the supported stable form from
# the workspace table; never fall back to a stale installer version.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot '../../../Cargo.toml'
$section = ''
$versions = @(foreach ($line in [IO.File]::ReadAllLines($manifest)) {
    if ($line -cmatch '^\s*\[([^\]]+)\]\s*(?:#.*)?$') {
        $section = $Matches[1]
    } elseif ($line -cmatch '^\s*\[') {
        $section = ''
    } elseif ($section -ceq 'workspace.package' -and $line -cmatch '^\s*version\s*=') {
        if ($line -cnotmatch '^\s*version\s*=\s*"(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})"\s*(?:#.*)?$') {
            throw 'Installer requires a stable numeric workspace.package.version.'
        }
        $parts = $Matches[1],$Matches[2],$Matches[3]
        foreach ($part in $parts) {
            if ([int]$part -gt 65535) { throw 'Version exceeds Windows resource field width.' }
        }
        $parts -join '.'
    }
})
if ($versions.Count -ne 1) { throw 'Expected one workspace.package.version.' }
$versions[0]

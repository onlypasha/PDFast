#requires -Version 7.0
# Negative tests use a private copy and never run the candidate or compiler.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Payload,
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$ExpectedHash
)
$ErrorActionPreference = 'Stop'
$test = (New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ('pdfast-gate-' + [guid]::NewGuid()))).FullName
$exe = Join-Path $test 'pdfast-windows-x86_64.exe'
$work = Join-Path $test 'output'
$build = "$PSScriptRoot/Build-Setup.ps1"
$buildArgs = @{ Payload = $exe; Directory = $work; Compiler = 'must-not-be-called.exe' }
function Confirm-Rejected([scriptblock]$Action, [string]$Reason) {
    try { & $Action } catch {
        if ($_.Exception.Message -notmatch $Reason) { throw }
        if (Test-Path -LiteralPath $work) { throw 'Created output before verification.' }
        return
    }
    throw 'Packaging accepted an unverified input.'
}
try {
    Copy-Item -LiteralPath $Payload -Destination $exe
    # Reconstruct the canonical manifest but deliberately supply no signature.
    $pin = (Get-Content -Raw -LiteralPath "$PSScriptRoot/../../../crates/pdf-app/src/app/update/release.pub").Trim()
    & "$PSScriptRoot/../Verify-Pdfast.ps1" -Directory $test -Version (& "$PSScriptRoot/Get-ReleaseVersion.ps1") -PublicKey $pin -PrepareOffline
    Confirm-Rejected { & $build @buildArgs -ExpectedHash $ExpectedHash } 'pdfast-update\.txt\.minisig'
    [IO.File]::WriteAllText((Join-Path $test 'pdfast-update.txt.minisig'), 'incomplete')
    Confirm-Rejected { & $build @buildArgs -ExpectedHash $ExpectedHash } 'four-line prehashed Minisign signature'
    $wrong = $(if ($ExpectedHash[0] -eq '0') { '1' } else { '0' }) + $ExpectedHash.Substring(1)
    Confirm-Rejected { & $build @buildArgs -ExpectedHash $wrong -CandidateOnly } 'Wrong payload SHA-256'
    Write-Output 'PASS: missing/malformed signatures and an incorrect candidate hash stop packaging before compilation.'
} finally { [IO.Directory]::Delete($test, $true) }

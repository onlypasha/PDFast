# Run on the build machine. This step never reads a secret key or uploads files.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PublicKey
)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    $pin = (Get-Content -Raw -LiteralPath 'crates/pdf-app/src/app/update/release.pub').Trim()
    if ($PublicKey -cnotmatch '\ARW[A-Za-z0-9+/]{54}\z' -or $pin -cne $PublicKey) {
        throw 'Provision and independently confirm the pinned public key before staging.'
    }
    $changes = git status --porcelain
    if ($LASTEXITCODE -or $changes) { throw 'Stage from a clean reviewed commit.' }
    $metadata = cargo metadata --locked --format-version 1 --no-deps | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata.' }
    $version = ($metadata.packages | Where-Object name -eq 'pdf-app').version
    if ($version -notmatch '\A\d+\.\d+\.\d+\z') { throw 'Expected a stable version.' }
    cargo test --locked -p pdf-app --bin pdfast app::update::tests
    if ($LASTEXITCODE) { throw 'Updater tests failed.' }
    cargo build --release --locked --bin pdfast --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'Build failed.' }
    $binary = Join-Path $metadata.target_directory 'x86_64-pc-windows-msvc/release/pdfast.exe'
    $folder = Join-Path $metadata.target_directory "staging/v$version"
    if (Test-Path -LiteralPath $folder) { throw 'Staging directory already exists.' }
    New-Item -ItemType Directory -Path $folder | Out-Null
    $dest = Join-Path $folder 'pdfast-windows-x86_64.exe'
    Copy-Item -LiteralPath $binary -Destination $dest
    Write-Output "Unsigned PDFast v$version. Transfer this file to the offline signing device."
    Get-FileHash -LiteralPath $dest -Algorithm SHA256
} finally {
    Pop-Location
}

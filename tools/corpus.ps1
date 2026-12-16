# Run from the repository root after cargo build --release --bin pdfast.
param([switch]$Download)
$ErrorActionPreference = 'Stop'
$dir = New-Item -ItemType Directory -Force target/real
$rows = Import-Csv docs/profiling/corpus-030.csv
if ($rows.Count -lt 100) { throw 'Incomplete corpus manifest' }
foreach ($row in $rows) {
    if ($row.file -notmatch '^[a-z0-9-]+\.pdf$' -or
        $row.url -notmatch '^https://(www\.irs\.gov/pub/irs-prior|www\.rfc-editor\.org/rfc)/[a-z0-9-]+\.pdf$') {
        throw "Invalid corpus manifest entry $($row.file)"
    }
    $path = Join-Path $dir.FullName $row.file
    if ($Download -and !(Test-Path -LiteralPath $path)) {
        Invoke-WebRequest -Uri $row.url -OutFile $path -TimeoutSec 60
        Start-Sleep -Milliseconds 500
    }
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $row.sha256) {
        throw "Unexpected PDF content at $path"
    }
}
cargo test --locked -p pdf-app --test worker public_corpus -- --ignored --nocapture
if ($LASTEXITCODE) { throw 'Corpus failed. Inspect target/corpus-results.csv' }

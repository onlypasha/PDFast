#requires -Version 7.0
# Only for a disposable standard account on a fresh Windows x64 runner.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$Expected,
    [Parameter(Mandatory)][ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+$')][string]$Version
)
$ErrorActionPreference = 'Stop'
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = [Security.Principal.WindowsPrincipal]::new($identity)
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) -or
    $identity.Groups.Value -contains 'S-1-5-32-544' -or
    [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Expected a Windows x64 standard user'
}
$local = [Environment]::GetFolderPath('LocalApplicationData')
$env:LOCALAPPDATA = $local
$env:TEMP = $env:TMP = "$local\Temp"
[IO.Directory]::CreateDirectory($env:TEMP) | Out-Null
$env:PDFAST_NO_UPDATE_CHECK = '1'
$env:PDFAST_PROFILE_DIR = $null
$root = "$local\Programs\PDFast"
$exe = "$root\pdfast.exe"
$uninstall = "$root\unins000.exe"
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'PDFast.lnk'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PDFast_is1'
$legacyKey = $key.Replace('PDFast_is1','PDFast')
$history = "$local\PDFast\history.tsv"
$setup = "$PSScriptRoot\PDFast-$Version-Windows-x64-Setup.exe"
$sample = "$PSScriptRoot\navigation.pdf"
$legacySetup = "$PSScriptRoot\v031.exe"

function Get-PdfChoice {
    $user = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.pdf\UserChoice'
    $choice = Get-ItemPropertyValue $user ProgId -ErrorAction SilentlyContinue
    $extension = Get-Item 'HKCU:\Software\Classes\.pdf' -ErrorAction SilentlyContinue
    "$choice|$(${extension}?.GetValue(''))"
}
function Invoke-Setup([string]$File, [string]$Options = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART') {
    $proc = Start-Process -FilePath $File -ArgumentList $Options -WindowStyle Hidden -PassThru -Wait
    if ($proc.ExitCode -ne 0) { throw "$File exited with $($proc.ExitCode)" }
}
function Assert-ShellIcon([string]$File) {
    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Icon]::ExtractAssociatedIcon($File)
    $image = $icon.ToBitmap()
    try {
        # Sample the upper white bar and the red field beneath it. A generic
        # Windows document icon would still give us a non-null bitmap.
        $white = $image.GetPixel([int]($image.Width * 0.5), [int]($image.Height * 0.27))
        $red = $image.GetPixel([int]($image.Width * 0.5), [int]($image.Height * 0.72))
        if ($white.R -lt 200 -or $white.G -lt 200 -or $white.B -lt 200 -or
            $red.R -lt 200 -or $red.G -gt 120 -or $red.B -gt 120) {
            throw "Unexpected shell icon on $File ($white, $red)"
        }
        Write-Output "PASS: PDFast shell icon on $File"
    } finally {
        $image.Dispose()
        $icon.Dispose()
    }
}
function Assert-Installed {
    if ((Get-FileHash -LiteralPath $exe).Hash -ine $expected) { throw 'Installed EXE differs' }
    if (!(Test-Path -LiteralPath $link)) { throw 'Missing Start Menu shortcut' }
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    if ($shortcut.TargetPath -ine $exe -or $shortcut.Arguments) { throw 'Bad Start Menu shortcut' }
    if ($shortcut.IconLocation -and $shortcut.IconLocation -ne ',0' -and
        $shortcut.IconLocation.Replace(' ','') -ine "$exe,0".Replace(' ','')) { throw "Shortcut icon: $($shortcut.IconLocation)" }
    if ((Test-Path $legacyKey) -or (Test-Path "$root\Uninstall.exe")) { throw 'Stale NSIS registration' }
    $entry = Get-ItemProperty -LiteralPath $key
    if ($entry.DisplayName -cne 'PDFast' -or $entry.DisplayVersion -cne $Version -or
        $entry.InstallLocation.TrimEnd('\') -ine $root -or $entry.UninstallString.Trim('"') -ine $uninstall -or
        $entry.DisplayIcon.Replace('"','') -ine "$exe,0" -or !(Test-Path $uninstall)) {
        throw "Bad uninstall registration: $($entry | ConvertTo-Json -Compress)"
    }
    if ((Get-PdfChoice) -cne $before) { throw 'PDF association changed' }
    Write-Output "PASS: $exe SHA-256 $expected, Start Menu target, HKCU uninstall, PDF association"
}
function Assert-NoDowngrade {
    # Use only in the disposable profile checked below. This generated benign
    # assembly has the same release version, plus one in the fourth PE field.
    # It is used as file metadata, never launched.
    $tmp = (New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ('pdfast-version-' + [guid]::NewGuid()))).FullName
    $fixture = Join-Path $tmp 'newer.dll'
    $backup = Join-Path $tmp 'old.exe'
    try {
        Add-Type -OutputAssembly $fixture -TypeDefinition @"
[assembly: System.Reflection.AssemblyFileVersion("$Version.1")]
public class PdfastVersionMarker {}
"@
        $info = (Get-Item -LiteralPath $fixture).VersionInfo
        if ($info.FileVersion -cne "$Version.1") { throw 'Bad test version resource' }
        Copy-Item -LiteralPath $exe -Destination $backup
        try {
            Copy-Item -LiteralPath $fixture -Destination $exe -Force
            $log = Join-Path $tmp 'setup.log'
            $options = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="' + $log + '"'
            $proc = Start-Process -FilePath $setup -ArgumentList $options -Wait -PassThru
            if ($proc.ExitCode -ne 7 -or !(Select-String -LiteralPath $log -SimpleMatch 'A newer PDFast executable is already installed.')) {
                throw "Expected downgrade rejection at PrepareToInstall; exit $($proc.ExitCode)."
            }
            if ((Get-FileHash $exe).Hash -cne (Get-FileHash $fixture).Hash -or
                (Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -cne $Version -or
                (Get-FileHash $history).Hash -cne $saved) { throw 'Downgrade rejection mutated installed state' }
            Write-Output 'PASS: a stale uninstall entry did not allow replacing a newer executable'
        } finally { Copy-Item -LiteralPath $backup -Destination $exe -Force }
    } finally { [IO.Directory]::Delete($tmp, $true) }
}
try {
    Write-Output "Standard user $($identity.Name), local app data $local"
    if (!$local -or $local -notlike "*\$($identity.Name.Split('\')[-1])\AppData\Local") { throw 'Wrong profile' }
    foreach ($p in $root,$link,$key,"$local\PDFast") {
        if (Test-Path -LiteralPath $p) { throw "Expected clean profile, found $p" }
    }
    $before = Get-PdfChoice
    Assert-ShellIcon $setup
    & "$PSScriptRoot\Test-Wizard.ps1" -Setup $setup
    Assert-Installed
    Assert-ShellIcon $exe
    Assert-ShellIcon $uninstall
    # Simulate an update performed by a legacy client that did not refresh ARP.
    Set-ItemProperty -LiteralPath $key -Name DisplayVersion -Value '0.0.0'
    $app = Start-Process -FilePath $exe -ArgumentList ('"' + $sample + '"') -PassThru
    try {
        $limit = [DateTime]::UtcNow.AddSeconds(75)
        do {
            Start-Sleep -Milliseconds 500
            $app.Refresh()
            if ($app.HasExited) { throw "PDFast exited early: $($app.ExitCode)" }
            $docs = @(Get-Content -LiteralPath $history -ErrorAction SilentlyContinue |
                Where-Object { $_.StartsWith("doc`t") -and $_.EndsWith("`t$sample") })
            $ready = $app.MainWindowHandle -ne 0 -and $app.Responding -and $docs.Count -eq 1
        } until ($ready -or [DateTime]::UtcNow -ge $limit)
        if (!$ready) { throw "PDF open timed out: hwnd=$($app.MainWindowHandle), history matches=$($docs.Count)" }
        if ((Get-ItemPropertyValue -LiteralPath $key -Name DisplayVersion) -cne $Version) {
            throw 'Normal launch failed to repair the stale Installed Apps version.'
        }
        Write-Output 'PASS: installed app repaired stale DisplayVersion on normal launch'
        Write-Output "PASS: responsive GUI hwnd=$($app.MainWindowHandle), opened navigation.pdf, recorded history"
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(20000) -or $app.ExitCode -ne 0) { throw 'GUI did not close cleanly' }
    } finally {
        if (!$app.HasExited) { $app.Kill() }
    }
    $saved = (Get-FileHash $history).Hash
    Invoke-Setup $setup
    Assert-Installed
    if ((Get-FileHash $history).Hash -ne $saved) { throw 'Reinstall changed history' }
    Write-Output 'PASS: reinstall preserved history'
    Assert-NoDowngrade
    Assert-Installed
    Invoke-Setup $uninstall
    foreach ($p in $root,$link,$key) {
        if (Test-Path -LiteralPath $p) { throw "Uninstall left $p" }
    }
    if ((Get-FileHash $history).Hash -ne $saved -or (Get-PdfChoice) -cne $before) {
        throw 'Uninstall changed profile or PDF association'
    }
    Invoke-Setup $legacySetup '/S'
    if (!(Test-Path $legacyKey) -or !(Test-Path "$root\Uninstall.exe")) { throw 'No baseline NSIS installation' }
    Invoke-Setup $setup
    Assert-Installed
    Invoke-Setup $uninstall
    foreach ($p in $root,$link,$key,$legacyKey) {
        if (Test-Path -LiteralPath $p) { throw "Migration left $p. Remaining files: $((Get-ChildItem -LiteralPath $root -Force -ErrorAction SilentlyContinue).Name)" }
    }
    if ((Get-FileHash $history).Hash -ne $saved -or (Get-PdfChoice) -cne $before) {
        throw 'Migration changed history or PDF association'
    }
    Write-Output 'PASS: v0.3.1 NSIS upgrade and cleanup'
    Write-Output "PASS: uninstall removed application, shortcut and registration. History SHA-256 $saved unchanged."
} catch {
    Write-Error "$_ at $($_.ScriptStackTrace)" -ErrorAction Continue
    exit 1
}

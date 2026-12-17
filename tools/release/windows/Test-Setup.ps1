#requires -Version 7.0
# Only for a disposable standard account on a fresh Windows x64 runner.
[CmdletBinding()]
param()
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
$uninstall = "$root\Uninstall.exe"
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'PDFast.lnk'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PDFast'
$history = "$local\PDFast\history.tsv"
$setup = "$PSScriptRoot\PDFast-0.3.1-Windows-x64-Setup.exe"
$sample = "$PSScriptRoot\navigation.pdf"
$expected = 'e156a2abd8214f1c3a6378fbbd133a5dc421eec2e8cb990b565b802923614445'

function Get-PdfChoice {
    $user = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.pdf\UserChoice'
    $choice = Get-ItemPropertyValue $user ProgId -ErrorAction SilentlyContinue
    $extension = Get-Item 'HKCU:\Software\Classes\.pdf' -ErrorAction SilentlyContinue
    "$choice|$(${extension}?.GetValue(''))"
}
function Invoke-Setup([string]$File) {
    $proc = Start-Process -FilePath $File -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
    if ($proc.ExitCode -ne 0) { throw "$File exited with $($proc.ExitCode)" }
}
function Assert-Installed {
    if ((Get-FileHash -LiteralPath $exe).Hash -ine $expected) { throw 'Installed EXE differs' }
    if (!(Test-Path -LiteralPath $link)) { throw 'Missing Start Menu shortcut' }
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    if ($shortcut.TargetPath -ine $exe -or $shortcut.Arguments) { throw 'Bad Start Menu shortcut' }
    $entry = Get-ItemProperty -LiteralPath $key
    if ($entry.DisplayName -cne 'PDFast' -or $entry.DisplayVersion -cne '0.3.1' -or
        $entry.InstallLocation -ine $root -or $entry.UninstallString -ine ('"' + $uninstall + '"') -or
        $entry.QuietUninstallString -ine ('"' + $uninstall + '" /S') -or !(Test-Path $uninstall)) {
        throw 'Bad uninstall registration'
    }
    if ((Get-PdfChoice) -cne $before) { throw 'PDF association changed' }
    Write-Output "PASS: $exe SHA-256 $expected, Start Menu target, HKCU uninstall, PDF association"
}
try {
    Write-Output "Standard user $($identity.Name), local app data $local"
    if (!$local -or $local -notlike "*\$($identity.Name.Split('\')[-1])\AppData\Local") { throw 'Wrong profile' }
    foreach ($p in $root,$link,$key,"$local\PDFast") {
        if (Test-Path -LiteralPath $p) { throw "Expected clean profile, found $p" }
    }
    $before = Get-PdfChoice
    Invoke-Setup $setup
    Assert-Installed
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
    Invoke-Setup $uninstall
    foreach ($p in $root,$link,$key) {
        if (Test-Path -LiteralPath $p) { throw "Uninstall left $p" }
    }
    if ((Get-FileHash $history).Hash -ne $saved -or (Get-PdfChoice) -cne $before) {
        throw 'Uninstall changed profile or PDF association'
    }
    Write-Output "PASS: uninstall removed application, shortcut and registration. History SHA-256 $saved unchanged."
} catch {
    Write-Error "$_ at $($_.ScriptStackTrace)" -ErrorAction Continue
    exit 1
}

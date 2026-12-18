# Interactive test on a disposable Windows runner. Target only the Inno
# wizard running as the current test user, never send desktop keystrokes.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class SetupWindow {
    delegate bool Visitor(IntPtr window, IntPtr unused);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr window, Visitor visit, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern int GetClassName(IntPtr window, StringBuilder text, int size);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr SendMessageTimeout(IntPtr window, int msg, int size, StringBuilder text, int flags, int ms, out IntPtr result);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, int msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindow(string className, string title);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr window, out int id);
    public static IntPtr Wizard(int[] ids) {
        var form = FindWindow("TWizardForm", null);
        if (form == IntPtr.Zero || !IsWindowVisible(form)) return IntPtr.Zero;
        GetWindowThreadProcessId(form, out int owner);
        return Array.IndexOf(ids,owner) >= 0 ? form : IntPtr.Zero;
    }
    public static string Click(IntPtr form, bool finish) {
        var text = new StringBuilder(256);
        GetClassName(form,text,256);
        if (text.ToString() != "TWizardForm") return "";
        string clicked = "";
        EnumChildWindows(form, (button, unused) => {
            if (!IsWindowVisible(button) || !IsWindowEnabled(button)) return true;
            GetClassName(button,text,256);
            if (!text.ToString().EndsWith("Button")) return true;
            if (SendMessageTimeout(button,13,256,text,2,1000,out _) == IntPtr.Zero) return true;
            string caption = text.ToString().Replace("&","").TrimEnd(' ', '>');
            if (finish ? caption != "Finish" : caption != "Install" && caption != "Next") return true;
            if (!PostMessage(button,0xF5,IntPtr.Zero,IntPtr.Zero)) return true;
            clicked = caption;
            return false;
        },IntPtr.Zero);
        return clicked;
    }
}
'@
$proc = Start-Process -FilePath $Setup -ArgumentList '/NORESTART' -PassThru
$limit = [DateTime]::UtcNow.AddSeconds(60)
$finish = $false
$procId = $proc.Id
do {
    Start-Sleep -Milliseconds 500
    $children = @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $procId" | Select-Object -ExpandProperty ProcessId)
    $form = [SetupWindow]::Wizard(@($procId) + $children)
    if ($form -ne [IntPtr]::Zero) {
        $result = [SetupWindow]::Click($form,$finish)
        if ($result) {
            Write-Output "Wizard: TWizardForm clicked $result"
            $finish = $true
            if ($result -eq 'Finish' -and $proc.WaitForExit(15000) -and $proc.ExitCode -eq 0) {
                Write-Output 'PASS: interactive Inno wizard installed PDFast'
                return
            }
        }
    }
} until ($proc.HasExited -or [DateTime]::UtcNow -ge $limit)
if (!$proc.HasExited) { $proc.Kill($true) }
throw 'Interactive installer did not complete'

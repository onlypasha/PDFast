#requires -Version 7.0
param([Parameter(Mandatory)][string]$Path)
$ErrorActionPreference = 'Stop'
# Inspect the linked resource table. ExtractAssociatedIcon alone may silently
# return a generic system icon when an EXE has no RT_GROUP_ICON.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class PdfastResources {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr LoadLibraryEx(string path, IntPtr file, uint flags);
    [DllImport("kernel32.dll")]
    static extern bool FreeLibrary(IntPtr module);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr FindResource(IntPtr module, IntPtr name, IntPtr type);
    [DllImport("kernel32.dll")]
    static extern IntPtr LoadResource(IntPtr module, IntPtr info);
    [DllImport("kernel32.dll")]
    static extern IntPtr LockResource(IntPtr data);
    [DllImport("kernel32.dll")]
    static extern int SizeofResource(IntPtr module, IntPtr info);
    static byte[] Read(IntPtr module, int type, int id) {
        var info = FindResource(module, (IntPtr)id, (IntPtr)type);
        if (info == IntPtr.Zero) throw new Exception("Missing icon resource");
        var data = LockResource(LoadResource(module, info));
        var bytes = new byte[SizeofResource(module, info)];
        Marshal.Copy(data, bytes, 0, bytes.Length);
        return bytes;
    }
    public static void Verify(string path, byte[] ico) {
        var module = LoadLibraryEx(path, IntPtr.Zero, 0x22); // data and image only
        if (module == IntPtr.Zero) throw new Exception("Could not map image");
        try {
            var group = Read(module, 14, 1);
            int count = BitConverter.ToUInt16(group,4);
            if (count != 10 || count != BitConverter.ToUInt16(ico,4)) throw new Exception("Icon count");
            for (int i=0; i<count; i++) {
                int src = 6+i*16, dst = 6+i*14;
                int offset = BitConverter.ToInt32(ico,src+12);
                int length = BitConverter.ToInt32(ico,src+8);
                var icon = Read(module,3,BitConverter.ToUInt16(group,dst+12));
                if (group[dst]!=ico[src] || group[dst+1]!=ico[src+1] ||
                    !ico.AsSpan(offset,length).SequenceEqual(icon)) throw new Exception("Wrong icon at index "+i);
            }
        } finally { FreeLibrary(module); }
    }
}
'@
$ico = [IO.File]::ReadAllBytes("$PSScriptRoot\..\..\..\crates\pdf-app\PDFast.ico")
[PdfastResources]::Verify((Get-Item -LiteralPath $Path).FullName, $ico)
Write-Output 'PASS: all ten embedded icon images match PDFast.ico'

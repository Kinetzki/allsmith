# Runs a program on a desktop of its own, where nobody sees its windows, until this script's input ends.
param([Parameter(Mandatory)][string]$Program)

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

public static class OutOfSight
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo
    {
        public int Size;
        public string Reserved, Desktop, Title;
        public int X, Y, Width, Height, Columns, Rows, Fill, Flags;
        public short Show, ReservedSize;
        public IntPtr ReservedBytes, Input, Output, Error;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct Started
    {
        public IntPtr Process, Thread;
        public int Id, ThreadId;
    }

    const uint GenericAll = 0x10000000;

    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr security);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateProcessW(string program, StringBuilder line, IntPtr process, IntPtr thread, bool inherits,
        int flags, IntPtr environment, string folder, ref StartupInfo start, out Started started);

    /// The desktop stays as long as this process or the program uses it.
    public static int Start(string program)
    {
        string name = "allsmith-test-" + System.Diagnostics.Process.GetCurrentProcess().Id;
        if (CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, GenericAll, IntPtr.Zero) == IntPtr.Zero) throw new Win32Exception();
        var start = new StartupInfo { Size = Marshal.SizeOf(typeof(StartupInfo)), Desktop = name };
        Started started;
        if (!CreateProcessW(program, null, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref start, out started))
            throw new Win32Exception();
        return started.Id;
    }
}
'@

$app = Get-Process -Id ([OutOfSight]::Start($Program))
try {
    [void][Console]::In.ReadToEnd()
} finally {
    if (-not $app.HasExited) { $app.Kill() }
    $app.WaitForExit()
}

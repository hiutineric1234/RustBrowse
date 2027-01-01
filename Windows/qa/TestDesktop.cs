// Only used by DesktopTest.ps1 -Isolated. Create an inactive desktop in this
// session and keep it alive across restart probes. Never switch input desktops.
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

namespace Sable.Probes
{
    public sealed partial class TestDesktop : IDisposable
    {
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct StartupInfo
        {
            public uint Size;
            public string Reserved, Desktop, Title;
            public uint X, Y, Width, Height, XChars, YChars, Fill, Flags;
            public short Show, ReservedBytes;
            public IntPtr ReservedPtr, StdIn, StdOut, StdErr;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct Child
        {
            public IntPtr Process, Thread;
            public uint Id, ThreadId;
        }

        [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode,
            uint flags, uint access, IntPtr security);
        [DllImport("user32.dll")]
        private static extern bool CloseDesktop(IntPtr handle);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool CreateProcessW(string application, StringBuilder command,
            IntPtr processSecurity, IntPtr threadSecurity, bool inherit, uint flags,
            IntPtr environment, string directory, ref StartupInfo startup, out Child child);
        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern uint WaitForSingleObject(IntPtr handle, uint timeout);
        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetExitCodeProcess(IntPtr handle, out uint code);
        [DllImport("kernel32.dll")]
        private static extern bool CloseHandle(IntPtr handle);

        private readonly string name = "SableProbe" + Guid.NewGuid().ToString("N");
        private IntPtr desktop;

        public TestDesktop()
        {
            const uint desktopRights = 0x01ff;
            desktop = CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, desktopRights, IntPtr.Zero);
            if (desktop == IntPtr.Zero) throw new Win32Exception();
        }

        // The caller passes only known Sable switches and numeric fixture IDs.
        public int Run(string exe, string arguments, string directory)
        {
            if (desktop == IntPtr.Zero) throw new ObjectDisposedException("TestDesktop");
            var info = new StartupInfo { Size = (uint)Marshal.SizeOf(typeof(StartupInfo)), Desktop = name };
            var command = new StringBuilder("\"" + exe + "\" " + arguments);
            Child child;
            if (!CreateProcessW(exe, command, IntPtr.Zero, IntPtr.Zero, false, 0,
                                IntPtr.Zero, directory, ref info, out child))
                throw new Win32Exception();
            try
            {
                const uint timeout = 258;
                uint wait = WaitForSingleObject(child.Process, 600000);
                if (wait == timeout) throw new TimeoutException("Sable desktop probe exceeded ten minutes");
                if (wait != 0) throw new Win32Exception();
                uint code;
                if (!GetExitCodeProcess(child.Process, out code)) throw new Win32Exception();
                return (int)code;
            }
            finally
            {
                CloseHandle(child.Process);
                CloseHandle(child.Thread);
            }
        }

        public void Dispose()
        {
            FinishApplication();
            if (desktop != IntPtr.Zero) CloseDesktop(desktop);
            desktop = IntPtr.Zero;
        }
        partial void FinishApplication();
    }
}

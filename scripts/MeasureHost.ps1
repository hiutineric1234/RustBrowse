# Shared by the release measurements. A process can own multiple top-level
# windows. Match by both class and PID, also when running on a test desktop.
if (-not ('SableMeasureWindow' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SableMeasureWindow {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string name, IntPtr title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr h, int mode);
    public static bool Reveal(IntPtr h, uint process) {
        uint pid;
        return GetWindowThreadProcessId(h, out pid) != 0 && pid == process &&
            (IsWindowVisible(h) || ShowWindowAsync(h, 4)); // SW_SHOWNOACTIVATE
    }
    public static IntPtr Find(string name, uint process) {
        IntPtr h = IntPtr.Zero;
        while ((h = FindWindowEx(IntPtr.Zero, h, name, IntPtr.Zero)) != IntPtr.Zero) {
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (pid == process) return h;
        }
        return IntPtr.Zero;
    }
    public static bool Close(IntPtr h, uint process) {
        uint pid;
        return GetWindowThreadProcessId(h, out pid) != 0 && pid == process &&
            PostMessage(h, 0x0010, IntPtr.Zero, IntPtr.Zero);
    }
}
'@
}

function Invoke-SableMeasurement {
    param(
        [Parameter(Mandatory)][string]$Binary,
        [Parameter(Mandatory)][string]$TemporaryRoot,
        [Parameter(Mandatory)][scriptblock]$Sample,
        [switch]$Play,
        [switch]$ShowWindow
    )
    $mutex = $null
    $lockName = if ($Play) { 'Local\Sable.Play.v1' } else { 'Local\Sable.Windows.v1' }
    if ([Threading.Mutex]::TryOpenExisting($lockName, [ref]$mutex)) {
        $mutex.Dispose()
        throw 'Sable is in use. No measurements were taken from it.'
    }
    $className = if ($Play) { 'Sable.Play' } else { 'Sable.Window' }
    $startArgs = @{FilePath=$Binary; WorkingDirectory=$TemporaryRoot; PassThru=$true}
    if ($Play) { $startArgs.ArgumentList = @('--play') }
    $original = $env:LOCALAPPDATA
    try {
        $env:LOCALAPPDATA = $TemporaryRoot
        $browser = Start-Process @startArgs -WindowStyle Hidden
    } finally {
        $env:LOCALAPPDATA = $original
    }
    $window = [IntPtr]::Zero
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(15)
        while ([DateTime]::UtcNow -lt $deadline) {
            if ($browser.HasExited) { throw 'Test instance exited during startup' }
            $window = [SableMeasureWindow]::Find($className, $browser.Id)
            if ($window -ne [IntPtr]::Zero) { break }
            Start-Sleep -Milliseconds 80
        }
        if ($window -eq [IntPtr]::Zero) { throw 'Missing test window' }
        if (!$browser.WaitForInputIdle(15000)) { throw 'Startup timeout' }
        if ($ShowWindow) {
            if (![SableMeasureWindow]::Reveal($window, $browser.Id)) { throw 'Cannot show test window' }
            $deadline = [DateTime]::UtcNow.AddSeconds(5)
            while (![SableMeasureWindow]::IsWindowVisible($window)) {
                if ($browser.HasExited -or [DateTime]::UtcNow -gt $deadline) { throw 'Test window stayed hidden' }
                Start-Sleep -Milliseconds 50
            }
        }
        $result = & $Sample $browser $window
        if ($browser.HasExited) { throw 'Test instance exited before sampling finished' }
    } finally {
        try {
            if (!$browser.HasExited -and $window -ne [IntPtr]::Zero) {
                if (![SableMeasureWindow]::Close($window, $browser.Id)) { throw 'Could not close test window' }
                if (!$browser.WaitForExit(10000)) { throw 'Test window did not exit' }
                if ($browser.ExitCode -ne 0) { throw 'Package exited unexpectedly' }
            }
        } finally {
            $browser.Dispose()
        }
    }
    return $result
}

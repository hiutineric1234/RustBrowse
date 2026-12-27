# Smoke test the packaged host in a new private profile. Only message
# the Rich Edit child of the exact process started by this script.
param([switch]$Stage)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$previous=$env:LOCALAPPDATA
$null=New-Item -ItemType Directory -Force -Path 'test-results'
$logPath=Join-Path $PWD 'test-results/portable.log'
try {
    $running=$null
    if([Threading.Mutex]::TryOpenExisting('Local\Sable.Incognito.v1', [ref]$running)) {
        $running.Dispose()
        throw "The Incognito profile is in use. Try again after closing your private window."
    }
    $folder=if($Stage){'target/packaging'}else{'dist'}
    $bin=(Resolve-Path -LiteralPath "$folder/Sable-Windows/Sable.exe").Path
    $start=New-Item -ItemType Directory -Path (Join-Path $PWD ('test-results/portable-'+[guid]::NewGuid().ToString('N')))
    $env:LOCALAPPDATA=$start.FullName
    Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class SablePortableField {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr n, string c, IntPtr t);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll", EntryPoint="SendMessageW", CharSet=CharSet.Unicode)] public static extern IntPtr Read(IntPtr h, uint m, IntPtr w, StringBuilder text);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
}
'@
    $p=Start-Process -FilePath $bin -ArgumentList @('--incognito') -WorkingDirectory $start.FullName -WindowStyle Hidden -PassThru
    $ctl=[IntPtr]::Zero
    $id=[uint32]0
    $window=[IntPtr]::Zero
    for($i=0;$i -lt 150;$i++){
        if ($p.HasExited){throw "Test instance exited before becoming ready."}
        $candidate=[SablePortableField]::FindWindow("Sable.Incognito",0)
        if ($candidate -ne [IntPtr]::Zero){
            $null=[SablePortableField]::GetWindowThreadProcessId($candidate,[ref]$id)
            if ($id -eq $p.Id){
                $window=$candidate
                $ctl=[SablePortableField]::FindWindowEx($window,0,'RICHEDIT50W',0)
                if ($ctl -ne [IntPtr]::Zero -and [SablePortableField]::IsWindowVisible($ctl)){break}
            }
        }
        Start-Sleep -Milliseconds 80
    }
    if($ctl -eq [IntPtr]::Zero -or $id -ne $p.Id){throw "No fresh RichEdit50W field"}
    if(([SablePortableField]::SendMessage($ctl,1229,0,0).ToInt64() -band 65536) -eq 0){throw "SES_USECTF is off"}
    $s=''
    foreach($c in 'google.com'.ToCharArray()){
        $null=[SablePortableField]::SendMessage($ctl,0x0102,[IntPtr][int]$c,1)
        $s+=$c
        $buf=[Text.StringBuilder]::new(40)
        $null=[SablePortableField]::Read($ctl,13,40,$buf)
        $sel=[SablePortableField]::SendMessage($ctl,176,0,0).ToInt64()
        if($buf.ToString() -cne $s -or $sel -ne $s.Length*65537){throw "Failed caret position $($s.Length)"}
    }
    $null=[SablePortableField]::PostMessage($window,16,0,0)
    if(!$p.WaitForExit(10000)){throw "Test cleanup timed out"}
    if (Get-ChildItem $start.FullName -Recurse -Directory -Filter 'incognito-*'){throw "Temporary private folder remains"}
    @("SHA256 $((Get-FileHash $bin).Hash)","PASS portable RichEdit50W SES_USECTF, native google.com and all ten caret offsets, private cleanup")|Set-Content -LiteralPath $logPath
} catch {
    ($_|Out-String)|Set-Content -LiteralPath $logPath
    throw
} finally {
    $env:LOCALAPPDATA=$previous
    if($null -ne $p -and !$p.HasExited -and $id -eq $p.Id -and $window -ne [IntPtr]::Zero){$null=[SablePortableField]::PostMessage($window,16,0,0)}
}
Get-Content -LiteralPath $logPath

param([switch]$Software)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$base=$PWD.Path
. ./scripts/Rust.ps1
$env:ANDROID_HOME=if($env:ANDROID_HOME){$env:ANDROID_HOME}else{"$HOME\AppData\Local\Android\Sdk"}
$sdk=$env:ANDROID_HOME
$env:ANDROID_SDK_ROOT=$sdk
$adb="$sdk\platform-tools\adb.exe"
$emu="$sdk\emulator\emulator.exe"
$test="$base\test-results"
$port=5582
$serial="emulator-$port"
$env:ANDROID_ADB_SERVER_PORT='5057'
$env:ADB_SERVER_SOCKET="tcp:localhost:5057"
$env:ANDROID_USER_HOME="$base\target\emu\.android"
$env:ANDROID_EMULATOR_HOME=$env:ANDROID_USER_HOME
$env:ANDROID_AVD_HOME="$env:ANDROID_USER_HOME\avd"
$env:ANDROID_SDK_HOME="$base\target\emu"
$dir="$env:ANDROID_AVD_HOME\SableTest.avd"
New-Item -ItemType Directory -Path $dir,$test -Force | Out-Null
if(Get-NetTCPConnection -State Listen -LocalPort $port,($port+1),5057 -ErrorAction SilentlyContinue){throw "The isolated test ports are in use"}
@"
avd.ini.encoding=UTF-8
path=$dir
target=android-36.1
"@ | Set-Content -LiteralPath "$env:ANDROID_AVD_HOME\SableTest.ini" -Encoding ascii
@"
AvdId=SableTest
PlayStore.enabled=true
abi.type=x86_64
avd.ini.displayname=SableTest
disk.dataPartition.size=4G
fastboot.forceColdBoot=yes
hw.cpu.arch=x86_64
hw.cpu.ncore=4
hw.ramSize=3072
hw.gpu.enabled=yes
hw.gpu.mode=auto
hw.keyboard=yes
hw.lcd.density=320
hw.lcd.height=1600
hw.lcd.width=720
hw.camera.back=none
hw.camera.front=none
hw.sdCard=no
hw.sensors.orientation=yes
image.sysdir.1=system-images\android-36.1\google_apis_playstore\x86_64\
runtime.network.latency=none
runtime.network.speed=full
showDeviceFrame=no
tag.display=Google Play
tag.id=google_apis_playstore
vm.heapSize=384
"@ | Set-Content -LiteralPath "$dir\config.ini" -Encoding ascii
function Invoke-SableDevice { & $adb -P 5057 -s $serial @args }
function Save-SablePhoneScreen([string]$name) {
    Start-Sleep -Milliseconds 950
    & $adb -P 5057 -s $serial exec-out screencap -p > "$test\$name.png"
}
$env:PATH="$(Get-Item .tools/cargo/registry/src/*/webview2-com-sys-0.39.1/x64 | Select-Object -First 1 -ExpandProperty FullName);$env:PATH"
cargo test --locked --offline --no-run --message-format short
if($LASTEXITCODE){throw 'Test build failed'}
& $adb -P 5057 start-server
$avd=$null;$bridge=$null
try {
    $options=@('-avd','SableTest','-port',$port,'-no-window','-no-snapshot','-no-boot-anim','-no-audio','-no-metrics','-gpu','swiftshader','-camera-back','none','-camera-front','none')
    if($Software){$options+=@('-accel','off')}
    $avd=Start-Process -FilePath $emu -ArgumentList $options -WindowStyle Hidden -PassThru -RedirectStandardOutput "$test\emu.out" -RedirectStandardError "$test\emu.err"
    $ready=$false
    for($i=0;$i -lt 150;$i++){
        Start-Sleep -Seconds 2
        if($avd.HasExited){
            Get-Content "$test\emu.out","$test\emu.err" -Tail 18
            throw 'Isolated emulator exited'
        }
        if ((Invoke-SableDevice shell getprop sys.boot_completed 2>$null) -match '^1'){$ready=$true;break}
    }
    if(!$ready){Get-Content "$test\emu.out","$test\emu.err" -Tail 15;throw 'Android boot timed out'}
    "SableTest booted"
    $got=Invoke-SableDevice emu avd name
    if($got -notcontains "SableTest"){throw 'Unexpected Android device'}
    Invoke-SableDevice shell input keyevent 82
    Invoke-SableDevice shell svc wifi enable
    Invoke-SableDevice shell svc data enable
    for($i=0;$i -lt 30;$i++){
        $ips=Invoke-SableDevice shell ip -4 route show table all
        if($ips -match "default via 10.0.2."){break}
        Start-Sleep -Seconds 1
    }
    $ips | Set-Content "$test/routes.log"
    Start-Sleep -Seconds 3
    Invoke-SableDevice install -r "$base\target\mobile\Sable-Test.apk"
    if($LASTEXITCODE){throw 'Test install failed'}
    Invoke-SableDevice logcat -c
    $begin=[DateTime]::Now
    $bridge=Start-Process -FilePath (Get-Command cargo.exe).Source -ArgumentList @('test','--locked','--offline','android_bridge','--','--ignored','--nocapture') -WindowStyle Hidden -PassThru -RedirectStandardOutput "$test\bridge.out" -RedirectStandardError "$test\bridge.err"
    for($i=0;$i -lt 60;$i++){
        if((Test-Path -LiteralPath "$test\pair-fixture.txt") -and (Get-Item "$test\pair-fixture.txt").LastWriteTime -ge $begin){break}
        if($bridge.HasExited){Get-Content "$test\bridge.err" -Tail 16;throw 'Bridge exited'}
        Start-Sleep -Milliseconds 200
    }
    $matrix=Get-Content "$test\pair-fixture.txt" -Raw
    if($matrix -notmatch '^[10]+$'){throw 'Missing local QR fixture'}
    Invoke-SableDevice shell am start -W -n app.sable.companion/.Probe --es matrix $matrix | Select-String 'Status|Error'
    $log=''
    for($i=0;$i -lt 36;$i++){
        Start-Sleep -Milliseconds 550
        $log=Invoke-SableDevice logcat -d -s SableTest:I AndroidRuntime:E
        if($log -match 'PASS|FAIL|FATAL EXCEPTION'){break}
    }
    $log | Tee-Object -FilePath "$test\phone.log"
    if(!($log -match 'PASS')){Get-Content "$test\bridge.err" -Tail 8;throw 'Android sync test failed'}
    if(!$bridge.WaitForExit(6000) -or $bridge.ExitCode -ne 0){Get-Content "$test\bridge.out","$test\bridge.err" -Tail 8;throw 'Windows sync test failed'}
    Get-Content "$test\bridge.out" -Tail 6
    # Replace the test-only build on this emulator with the exact signed APK to be delivered.
    Invoke-SableDevice install -r "$base\dist\Sable-Android.apk"
    if($LASTEXITCODE){throw 'Release install failed'}
    Invoke-SableDevice shell am start -W -n app.sable.companion/.BrowserActivity
    Save-SablePhoneScreen 'phone-start'
    Invoke-SableDevice shell input tap 476 1540
    Save-SablePhoneScreen 'phone-tabs'
    function Get-SablePhoneUI {
        Invoke-SableDevice shell uiautomator dump /sdcard/sable-ui.xml | Out-Null
        return (Invoke-SableDevice shell cat /sdcard/sable-ui.xml) -join ' '
    }
    function Invoke-SablePhoneControl([string]$xml,[string]$label) {
        $node=([xml]$xml).SelectSingleNode("//node[@text='$label' or @content-desc='$label']")
        if(!$node -or $node.bounds -notmatch '^\[(\d+),(\d+)\]\[(\d+),(\d+)\]$'){throw "Missing control $label"}
        $x=[int](([int]$Matches[1]+[int]$Matches[3])/2)
        $y=[int](([int]$Matches[2]+[int]$Matches[4])/2)
        Invoke-SableDevice shell input tap $x $y
        Start-Sleep -Milliseconds 700
    }
    $tabs=Get-SablePhoneUI
    if($tabs -notmatch 'Tabs &amp; groups' -or $tabs -notmatch 'Both' -or $tabs -notmatch 'Sable demo'){throw 'Missing tab groups in installed APK'}
    Invoke-SableDevice shell input keyevent 4
    Start-Sleep -Milliseconds 950
    Invoke-SableDevice shell input tap 630 1540
    Save-SablePhoneScreen 'phone-library'
    if((Get-SablePhoneUI) -notmatch 'Scan to sync'){throw 'Library was not opened'}
    Invoke-SableDevice shell input tap 446 132
    Save-SablePhoneScreen 'phone-imports'
    $imports=Get-SablePhoneUI
    if ($imports -notmatch 'Colour studies' -or $imports -notmatch 'Science' -or $imports -notmatch 'Choose file'){throw 'Android transfer results missing'}
    Invoke-SableDevice shell input keyevent 4
    Start-Sleep -Milliseconds 950
    Invoke-SableDevice shell input keyevent 4
    Start-Sleep -Milliseconds 950
    Invoke-SableDevice shell input tap 192 106
    Start-Sleep -Milliseconds 700
    Invoke-SableDevice shell input text example.org
    Start-Sleep -Milliseconds 250
    Invoke-SableDevice shell input keyevent 66
    Start-Sleep -Seconds 4
    Save-SablePhoneScreen 'phone-web'
    $web=Get-SablePhoneUI
    $web | Set-Content "$test/phone-browser.xml"
    if($web -notmatch 'https://example.org/' -or $web -notmatch 'android.webkit.WebView'){throw 'Missing address or WebView'}
    Invoke-SablePhoneControl $web 'Page options'
    Invoke-SablePhoneControl (Get-SablePhoneUI) 'Full screen'
    Start-Sleep -Seconds 2
    Save-SablePhoneScreen 'phone-full'
    $full=Get-SablePhoneUI
    $full | Set-Content "$test/phone-full.xml"
    if($full -match 'Page options|Library and sync' -or $full -notmatch 'android.webkit.WebView'){throw 'Mobile full screen still shows toolbar or lost WebView'}
    Invoke-SableDevice shell input keyevent 4
    Start-Sleep -Milliseconds 950
    $returned=Get-SablePhoneUI
    if($returned -notmatch 'Page options' -or $returned -notmatch 'https://example.org/' -or $returned -notmatch 'Library and sync'){throw 'Back did not restore the current page and controls'}
    'PASS Full screen shows just the WebView and Back restores current page and controls'
    Invoke-SableDevice shell am force-stop app.sable.companion
    Invoke-SableDevice shell am start -W -n app.sable.companion/.BrowserActivity
    Save-SablePhoneScreen 'phone-reopened'
    $again=Get-SablePhoneUI
    if($again -notmatch 'https://example.org/' -or $again -notmatch 'android.webkit.WebView'){throw 'Missing active tab after reopening'}
    Invoke-SableDevice shell input tap 476 1540
    Save-SablePhoneScreen 'phone-restored-tabs'
    $tabs=Get-SablePhoneUI
    if($tabs -notmatch 'Sable demo' -or $tabs -notmatch 'Both'){throw 'Missing open or saved groups after restart'}
    "PASS Signed APK, groups, library, URL entry, active WebView and group restore after cold restart"
    if ($again -match 'Example Domain') { 'PASS HTTPS page rendered' }
    $errors=Invoke-SableDevice logcat -d -s AndroidRuntime:E
    $errors | Set-Content "$test/android-runtime.log"
    $crash=Invoke-SableDevice logcat -d -b crash
    $crash | Set-Content "$test/android-crash.log"
    if(($errors -match 'FATAL EXCEPTION') -or ($crash -match 'Fatal signal')){
        $errors | Select-Object -First 9
        $crash | Select-String 'Process:|Fatal signal' | Select-Object -First 10
        throw "Android reported a crash. Check the runtime logs."
    }
} finally {
    if($null -ne $avd -and !$avd.HasExited){
        if((Invoke-SableDevice emu avd name 2>$null) -contains 'SableTest'){
            Invoke-SableDevice logcat -d -s AndroidRuntime:E | Set-Content "$test/android-runtime.log"
            Invoke-SableDevice logcat -d -b crash | Set-Content "$test/android-crash.log"
            Invoke-SableDevice emu kill
        }
        if(!$avd.WaitForExit(8000)){$avd.Kill($true)}
    }
    if($null -ne $bridge -and !$bridge.HasExited){$bridge.Kill($true)}
    & $adb -P 5057 kill-server
}

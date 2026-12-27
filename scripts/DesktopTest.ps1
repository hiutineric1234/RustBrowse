$ErrorActionPreference="Stop"
Set-Location (Split-Path $PSScriptRoot)
. ./scripts/Rust.ps1
cargo build --offline --locked --message-format short
if($LASTEXITCODE){throw 'Compile failed'}
$loader=Get-ChildItem -Path .tools/cargo/registry/src/*/webview2-com-sys-0.39.1/x64/WebView2Loader.dll | Select-Object -First 1
Copy-Item -LiteralPath $loader.FullName -Destination target/debug -Force
New-Item -ItemType Directory -Path test-results -Force | Out-Null
$start=[DateTime]::Now
# Run the interactive browser itself in the foreground to inspect the live render.
& ./target/debug/sable.exe --sable-probe --incognito | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/incognito.log).LastWriteTime -lt $start -or (Get-Content test-results/incognito.log -Tail 1) -notlike '* PASS'){throw 'Incognito test failed'}
Get-Content test-results/incognito.log
$incognito=Get-Content test-results/test-profile.txt -Raw
$incognito=[uint64]$incognito
if (Get-ChildItem -Path "test-results/profile-$incognito/incognito-*" -Directory){throw 'Private directory was not released'}
& ./target/debug/sable.exe --sable-probe --windows-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/windows.log).LastWriteTime -lt $start -or (Get-Content test-results/windows.log -Tail 1) -notlike '* PASS'){Get-Content test-results/windows.log; throw 'Browser popup or long redirect test failed'}
Get-Content test-results/windows.log
& ./target/debug/sable.exe --sable-probe --usage-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/usage.log).LastWriteTime -lt $start -or (Get-Content test-results/usage.log -Tail 1) -notlike '* PASS'){Get-Content test-results/usage.log; throw 'Inline game usage failed'}
Get-Content test-results/usage.log
& ./target/debug/sable.exe --sable-probe --finder-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/finder.log).LastWriteTime -lt $start -or (Get-Content test-results/finder.log -Tail 1) -notlike '* PASS'){Get-Content test-results/finder.log; throw 'Tab search or close recovery failed'}
Get-Content test-results/finder.log
& ./target/debug/sable.exe --sable-probe --groups-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/groups.log).LastWriteTime -lt $start -or (Get-Content test-results/groups.log -Tail 1) -notlike '* PASS'){Get-Content test-results/groups.log; throw 'Tab grouping or drag failed'}
Get-Content test-results/groups.log
Copy-Item -LiteralPath test-results/groups.log -Destination test-results/groups-actions.log -Force
$groupProfile=[uint64](Get-Content test-results/test-profile.txt -Raw)
$groupReopen=[DateTime]::Now
& ./target/debug/sable.exe "--sable-resume=$groupProfile" --groups-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/groups.log).LastWriteTime -lt $groupReopen -or (Get-Content test-results/groups.log -Tail 1) -notlike '* PASS'){Get-Content test-results/groups.log; throw 'Group restart failed'}
Get-Content test-results/groups.log
& ./target/debug/sable.exe --sable-probe --panes-only --save-panes | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/panes.log).LastWriteTime -lt $start -or (Get-Content test-results/panes.log -Tail 1) -notlike '* PASS'){Get-Content test-results/panes.log; throw 'Split setup failed'}
Get-Content test-results/panes.log
$paneProfile=[uint64](Get-Content test-results/test-profile.txt -Raw)
$paneReopen=[DateTime]::Now
& ./target/debug/sable.exe "--sable-resume=$paneProfile" --panes-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/panes.log).LastWriteTime -lt $paneReopen -or (Get-Content test-results/panes.log -Tail 1) -notlike '* PASS'){Get-Content test-results/panes.log; throw 'Reopening four live panes failed'}
Get-Content test-results/panes.log
& ./target/debug/sable.exe --sable-probe --game-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/game.log).LastWriteTime -lt $start -or (Get-Content test-results/game.log -Tail 1) -notlike '* PASS'){Get-Content test-results/game.log; throw 'Mixed Play and browser split failed'}
Get-Content test-results/game.log
$gameProfile=[uint64](Get-Content test-results/test-profile.txt -Raw)
$lastGame=(Get-Content test-results/game.log -Tail 2)[0]
if ($lastGame -notmatch '^Closing the test browser while game (\d+) is docked$' -or
    (Get-Content "test-results/profile-$gameProfile/Play/detached.txt" -Raw) -ne $Matches[1]){throw 'Play did not pop out on browser exit'}
& ./target/debug/sable.exe --sable-probe --features-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/features.log).LastWriteTime -lt $start -or (Get-Content test-results/features.log -Tail 1) -notlike '* PASS'){Get-Content test-results/features.log; throw 'Local transfer, inline Play or audio test failed'}
Get-Content test-results/features.log
& ./target/debug/sable.exe --sable-probe --play --timer-only | Out-Null
if ($LASTEXITCODE -ne 0 -or (Get-Item test-results/timer.log).LastWriteTime -lt $start -or (Get-Content test-results/timer.log -Tail 1) -notlike '* PASS'){Get-Content test-results/timer.log; throw 'AFK timer test failed'}
Get-Content test-results/timer.log
& ./target/debug/sable.exe --sable-probe --play | Out-Null
$playExit=$LASTEXITCODE
Get-Content test-results/play.log
if($playExit -ne 0 -or (Get-Item test-results/play.log).LastWriteTime -lt $start -or (Get-Content test-results/play.log -Tail 1) -notlike '* PASS'){throw "Play test failed, exit $playExit"}
& ./target/debug/sable.exe --sable-probe | Out-Null
$exit=$LASTEXITCODE
if($exit -eq 0 -and (Get-Item test-results/desktop.log).LastWriteTime -ge $start -and (Get-Content test-results/desktop.log -Tail 1) -like '* PASS'){
    if ((Get-Item test-results/test-profile.txt).LastWriteTime -lt $start) {throw 'No fresh browser test profile'}
    $restartId=[UInt64](Get-Content test-results/test-profile.txt -Raw)
    & ./target/debug/sable.exe "--sable-resume=$restartId" | Out-Null
    $exit=$LASTEXITCODE
    if (!(Test-Path test-results/reopen.log) -or (Get-Item test-results/reopen.log).LastWriteTime -lt $start){throw "The reopened window failed to start"}
    Get-Content test-results/reopen.log
    if((Get-Content test-results/reopen.log -Tail 1) -notlike '* PASS'){throw 'Restore / memory saver test failed'}
}
Add-Type -AssemblyName System.Drawing
foreach($bmp in Get-ChildItem -LiteralPath test-results -Filter '*.bmp' | Where-Object LastWriteTime -GE $start){
    $frame=[System.Drawing.Image]::FromFile($bmp.FullName)
    try { $frame.Save([IO.Path]::ChangeExtension($bmp.FullName,'.png'),[System.Drawing.Imaging.ImageFormat]::Png) }
    finally { $frame.Dispose() }
}
Get-Content test-results/desktop.log
if ($exit -ne 0 -or (Get-Item test-results/desktop.log).LastWriteTime -lt $start -or (Get-Content test-results/desktop.log -Tail 1) -notlike '* PASS'){throw "Sable UI test failed, exit $($exit)"}

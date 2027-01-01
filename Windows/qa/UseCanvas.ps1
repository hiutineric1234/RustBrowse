# Only run in a fresh pwsh process. Keep user windows, input and profiles untouched.
param([switch]$Packed,[switch]$StackOnly,[switch]$PlayerOnly,[string]$UpdateFrom,[string]$PreviousZipHash,[string]$PreviousBinaryHash)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
Set-Location -LiteralPath $root
$personalLocal=[IO.Path]::GetFullPath($env:LOCALAPPDATA)
$hostDir=Join-Path $root ('target/use-'+[guid]::NewGuid().ToString('N'))
$state="$hostDir/Local/SableCanvas"
$regular="$hostDir/Local/Sable"
$report="$root/test-results"
$label=if($UpdateFrom){'update'}elseif($PlayerOnly){'player-only'}elseif($StackOnly){'stack-only'}elseif($Packed){'package'}else{'candidate'}
$log="$report/$label.log"
New-Item -ItemType Directory -Path $report,"$hostDir/Local","$hostDir/Roaming","$hostDir/Temp",$regular -Force|Out-Null
'Do not touch' | Set-Content -LiteralPath "$regular/sentinel"
$env:LOCALAPPDATA="$hostDir/Local"
$env:APPDATA="$hostDir/Roaming"
$env:TEMP="$hostDir/Temp"
$env:TMP=$env:TEMP
$env:WEBVIEW2_USER_DATA_FOLDER=$null
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=$null
$env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER=$null
$env:WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER=$null
$stage=(Get-Content -LiteralPath "$root/target/candidate.txt" -Raw).Trim()
if((Split-Path $stage) -ne "$root\target" -or (Split-Path $stage -Leaf) -notmatch '^kit-[a-f0-9]{32}$'){throw 'Expected locally staged app'}
if($Packed){
    $expectedManifest=(Get-FileHash -LiteralPath "$stage/Sable Canvas/SHA256SUMS.txt").Hash
    $archive=Join-Path $stage 'Sable-Canvas-Windows-x64.zip'
    [IO.Compression.ZipFile]::ExtractToDirectory($archive,"$hostDir/Unpacked")
    $stage="$hostDir/Unpacked"
    if((Get-FileHash -LiteralPath "$stage/Sable Canvas/SHA256SUMS.txt").Hash -ne $expectedManifest){throw 'Packed manifest differs from the tested stage'}
}
$appDir=[IO.Path]::GetFullPath("$stage/Sable Canvas")
$exe=Join-Path $appDir 'Sable Canvas.exe'
$hash=(Get-FileHash -LiteralPath $exe).Hash
if($hash -ne (Get-FileHash -LiteralPath 'target/release/sable.exe').Hash){throw 'Expected the exact compiled release'}
"Using $label $hash in $hostDir" |Set-Content -LiteralPath $log
function Confirm-Result([bool]$Success,[string]$Label) {
    if(!$Success){throw $Label}
    "PASS $Label" | Tee-Object -FilePath $log -Append | Write-Host
}
function Confirm-Files{
    $lines=Get-Content -LiteralPath "$appDir/SHA256SUMS.txt"
    $all=@(Get-ChildItem -LiteralPath $appDir -File -Recurse -Force)
    if($lines.Count -ne 150 -or $all.Count -ne $lines.Count+1){throw 'Unexpected package payload'}
    $seen=@{}
    foreach($line in $lines) {
        $sha,$rel=$line -split '  ',2
        if(!$rel -or $rel -match '(^|/)\.\.(/|$)|:|^[/\\]' -or $seen[$rel]){throw 'Bad manifest path'}
        if((Get-FileHash -LiteralPath (Join-Path $appDir $rel)).Hash -ne $sha){throw "Modified file $rel"}
        $seen[$rel]=$true
    }
    Confirm-Result $true "$($lines.Count) payload hashes match"
}
function Read-Session{
    if(Test-Path -LiteralPath "$state/Session.json"){
        # Polling should never hold up the browser's atomic file replacement.
        $share=[IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete
        $file=[IO.File]::Open("$state/Session.json",[IO.FileMode]::Open,[IO.FileAccess]::Read,$share)
        try{
            $reader=[IO.StreamReader]::new($file)
            try{$json=$reader.ReadToEnd()}finally{$reader.Dispose()}
        }finally{$file.Dispose()}
        return ($json|ConvertFrom-Json -AsHashtable)
    }
    return $null
}
function Wait-Condition([string]$Name,[scriptblock]$Check,[int]$Seconds=10) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do{
        if(& $Check){Confirm-Result $true $Name;return}
        Start-Sleep -Milliseconds 100
    }while($clock.Elapsed.TotalSeconds -lt $Seconds)
    $seen=($pages.Seen() -join ',')
    $s=Read-Session
    if($pages.InputPage) {
        foreach($id in 87,88,89) {
            $metrics=foreach($event in 'down','pointerup','pointercancel','lostpointercapture','docmouseup','outside','click','mouseleave','dragstart','dragend','typed') {
                "$event=$($pages.Signal("$id-$event"))"
            }
            Write-Host "Fixture $id $metrics"
        }
    }
    Save-Client 'Last'
    throw "$Name / requests=$seen tabs=$($s.open.Count) active=$($s.active) layout=$($s.canvas | ConvertTo-Json -Compress) stacks=$($s.stacks|ConvertTo-Json -Depth 6 -Compress)"
}
function Start-Candidate([string]$Flags=''){
    $local=(Resolve-Path -LiteralPath $env:LOCALAPPDATA).ProviderPath
    if($local -eq $personalLocal -or $local -ne "$hostDir\Local" -or
        (Split-Path $hostDir) -ne "$root\target" -or (Split-Path $hostDir -Leaf) -notmatch '^use-[a-f0-9]{32}$'){
        throw 'Expected an independent, disposable application data folder'
    }
    foreach($dir in "$root\target",$hostDir,$local,$state){
        if((Test-Path -LiteralPath $dir) -and ((Get-Item -LiteralPath $dir -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)){
            throw 'Test data must stay in the staging directory'
        }
    }
    $lab.OpenApp($exe,$hostDir,$Flags)
    if($lab.Width -lt 740*$lab.Zoom){throw 'Dual-page check needs a wide inactive desktop'}
    Start-Sleep -Milliseconds 450
}
function Save-Client([string]$Name){
    $bitmap=[Drawing.Bitmap]::new($lab.Width,$lab.Height)
    $g=[Drawing.Graphics]::FromImage($bitmap)
    try{
        $dc=$g.GetHdc()
        try{$ok=$lab.CaptureClient($dc)}finally{$g.ReleaseHdc($dc)}
        if($ok){ $bitmap.Save("$report/$label-$Name.png",[Drawing.Imaging.ImageFormat]::Png) }
    }finally{$g.Dispose();$bitmap.Dispose()}
}
function Write-Fixture([int]$Count,[int]$Selected,[int]$Left){
    $open=@(1..$Count|ForEach-Object {@{space=0;group='Main';title="Test $_";url="$($pages.Origin)page-$_"}})
    $data=@{open=$open;active=$Selected;saved=@();canvas=@{'0'=@{enabled=$true;pair=($Left -ge 0)}}}
    if($Left -ge 0){$data.canvas['0'].left=$Left}
    $data|ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
}

. "$PSScriptRoot/StackTest.ps1"
Confirm-Files
Add-Type -AssemblyName System.Drawing
Add-Type -Path .\qa\TestDesktop.cs,.\qa\CanvasDesktop.cs
$lab=[Sable.Probes.TestDesktop]::new()
$pages=[Sable.Probes.Pages]::new()
try{
    if($PlayerOnly){Test-Player;return}
    if($StackOnly){Test-Stack;return}
    if($UpdateFrom){
        . "$PSScriptRoot/UpdateTest.ps1"
        Test-LocalUpdate $UpdateFrom $PreviousZipHash
        Confirm-Result $true 'update end-to-end'
        return
    }
    Start-Candidate
    Wait-Condition 'Blank native home, one empty tab and Canvas enabled by default' {
        $s=Read-Session
        $s -and $s.open.Count -eq 1 -and $s.active -eq 0 -and $s.open[0].url -eq '' -and $s.canvas['0'].enabled
    }
    Save-Client 'Home'
    Confirm-Result (!(Test-Path "$state/WebView2") -and !(Test-Path "$state/Servo") -and $pages.Seen().Count -eq 0) 'No WebView2 or Servo data created on first blank launch'
    $proc=[Diagnostics.Process]::GetProcessById($lab.Id)
    try{
        $before=$proc.TotalProcessorTime
        $clock=[Diagnostics.Stopwatch]::StartNew()
        Start-Sleep -Milliseconds 2000
        $proc.Refresh()
        $time=$clock.Elapsed.TotalSeconds
        $cpu=($proc.TotalProcessorTime-$before).TotalMilliseconds
        "Native home host only, inactive desktop / private bytes $($proc.PrivateMemorySize64) / working set $($proc.WorkingSet64) / CPU ms $cpu over $([math]::Round($time,2))s"|Tee-Object -FilePath $log -Append|Write-Host
    }finally{$proc.Dispose()}
    # Start from an empty profile. Only type drafts and Tab, never navigate
    # to a public site. Exercise both the native popup and its top result.
    Confirm-Result (!$lab.HasSuggestions() -and !(Test-Path "$state/AddressHistory.json")) 'No popular list or history file before typing'
    $lab.TypeAddress('fb')
    Wait-Condition 'A new profile matches the fb alias' {$lab.Draft() -eq 'fb' -and $lab.HasSuggestions()}
    Start-Sleep -Milliseconds 210
    Save-Client 'Facebook'
    $lab.DismissSuggestions()
    Wait-Condition 'Escape leaves fb unsubmitted' {!$lab.HasSuggestions() -and $lab.Draft() -eq 'fb'}
    $lab.TypeAddress('fac')
    Wait-Condition 'The Facebook domain prefix opens the menu' {$lab.Draft() -eq 'fac' -and $lab.HasSuggestions()}
    $lab.CompleteAddress()
    Wait-Condition 'Tab completes facebook.com without navigation' {$lab.Draft() -eq 'facebook.com' -and !$lab.HasSuggestions()}
    $lab.TypeAddress('x')
    Wait-Condition 'A single x opens suggestions without any visits' {$lab.Draft() -eq 'x' -and $lab.HasSuggestions()}
    Start-Sleep -Milliseconds 210
    Save-Client 'X'
    $lab.CompleteAddress()
    Wait-Condition 'Tab completes x.com without navigation' {$lab.Draft() -eq 'x.com' -and !$lab.HasSuggestions()}
    $lab.TypeAddress('Twitter')
    Wait-Condition 'The former name of X matches without a visit' {$lab.Draft() -eq 'Twitter' -and $lab.HasSuggestions()}
    $lab.TypeAddress('面書')
    Wait-Condition 'A local Chinese alias matches without a visit' {$lab.Draft() -eq '面書' -and $lab.HasSuggestions()}
    $lab.TypeAddress('facebook.com.example.test')
    Wait-Condition 'A different host clears the previous popular match' {$lab.Draft() -eq 'facebook.com.example.test' -and !$lab.HasSuggestions()}
    $lab.CloseApp()
    Confirm-Result (!(Test-Path "$state/AddressHistory.json") -and !(Test-Path "$state/WebView2") -and !(Test-Path "$state/Servo") -and $pages.Seen().Count -eq 0 -and (Read-Session).open[0].url -eq '') 'Popular drafts create no visits or renderer data'
    Start-Candidate
    $lab.TapDock(124)
    Wait-Condition 'Open second tab using the Canvas home button' {$s=Read-Session;$s.open.Count -eq 2 -and $s.active -eq 1}
    Start-Sleep -Milliseconds 300
    Save-Client 'New'
    $lab.TapDock(120)
    Wait-Condition 'Choose two pages and remember the left tab' {$v=(Read-Session).canvas['0'];$v.pair -and $v.left -eq 0}
    Start-Sleep -Milliseconds 300
    Save-Client 'Pair'
    $lab.DragGrip($true,132)
    Wait-Condition 'Resize blank pair freely and commit only its split ratio' {
        $s=Read-Session
        $s.active -eq 1 -and $s.canvas['0'].sizes.split -gt 5800 -and !$s.canvas['0'].sizes.paired
    }
    $ratio=(Read-Session).canvas['0'].sizes.split
    $lab.TapBody(.2,$false)
    Wait-Condition 'Click inactive blank body to switch to page one' {(Read-Session).active -eq 0}
    $lab.TapBody(.85,$false)
    Wait-Condition 'Click the right blank body to switch back, keeping the preferred width' {
        $s=Read-Session
        $s.active -eq 1 -and $s.canvas['0'].sizes.split -eq $ratio
    }
    Save-Client 'Custom'
    $lab.CloseApp()
    Start-Candidate
    $lab.TapBody(.54,$false)
    Wait-Condition 'After restart a point past the old midpoint still selects the enlarged left pane' {
        $s=Read-Session
        $s.active -eq 0 -and $s.canvas['0'].sizes.split -eq $ratio
    }
    $lab.TapBody(.88,$false)
    Wait-Condition 'Select second blank tab after restart' {(Read-Session).active -eq 1}
    $lab.TapDock(68)
    Wait-Condition 'After restart a third tab joins the restored dual layout' {$s=Read-Session;$s.open.Count -eq 3 -and $s.active -eq 2 -and $s.canvas['0'].pair -and $s.canvas['0'].left -eq 1}
    Start-Sleep -Milliseconds 350
    $lab.CloseRightTab()
    Wait-Condition 'Close on the active title returns to its source without leaving Canvas' {$s=Read-Session;$s.open.Count -eq 2 -and $s.active -eq 1 -and $s.canvas['0'].enabled}
    $lab.CloseApp()

    Write-Fixture 8 0 7
    Start-Candidate
    Wait-Condition 'Dual restore loads pages 7 8 1 2, including adjacent edges' {($pages.Seen() -join ',') -eq 'page-1,page-2,page-7,page-8'} 25
    Start-Sleep -Milliseconds 700
    $s=Read-Session
    Confirm-Result ($s.active -eq 0 -and $s.canvas['0'].left -eq 7 -and $pages.Seen().Count -eq 4) 'Selected right page survives a wrapped spread, four of eight URLs requested'
    $wide=$lab.Width
    $loads=$pages.TotalLoads()
    $lab.TapBody(.23,$true)
    Wait-Condition 'Live left body activates page 8, without panning the wrapped pair' {
        $s=Read-Session
        $s.active -eq 7 -and $s.canvas['0'].left -eq 7
    }
    $lab.DragGrip($true,-112)
    Wait-Condition 'Resize two independent live pages to an asymmetric split' {
        $s=Read-Session
        $s.active -eq 7 -and $s.canvas['0'].sizes.split -lt 4400 -and $s.canvas['0'].sizes.split -gt 0
    }
    $liveRatio=(Read-Session).canvas['0'].sizes.split
    $lab.TapBody(.78,$true)
    Wait-Condition 'Click the other WebView and keep the first in place' {
        $s=Read-Session
        $s.active -eq 0 -and $s.canvas['0'].left -eq 7
    }
    Confirm-Result ($pages.TotalLoads() -eq $loads) 'No extra page requests during resizing and body activation'
    $lab.ResizeClient([int](724*$lab.Zoom))
    Confirm-Result ($lab.Width -lt 740*$lab.Zoom) 'Narrow window below the dual-page threshold'
    Start-Sleep -Milliseconds 380
    $lab.ResizeClient($wide)
    Start-Sleep -Milliseconds 500
    Confirm-Result ($lab.Width -eq $wide -and $pages.Seen().Count -eq 4) 'Widening back restores the pair without requesting another page'
    Confirm-Result ((Read-Session).canvas['0'].sizes.split -eq $liveRatio) 'Preferred split ratio survives narrow to wide transition'
    $lab.Forward()
    Wait-Condition 'F6 selects page 2 and requests one new edge' {$s=Read-Session;$s.active -eq 1 -and $s.canvas['0'].left -eq 0 -and ($pages.Seen() -join ',') -eq 'page-1,page-2,page-3,page-7,page-8'}
    Start-Sleep -Milliseconds 470
    $lab.TapBody(.025,$true)
    Wait-Condition 'The left preview body wraps around to page eight' {
        $s=Read-Session
        $s.active -eq 7 -and $s.canvas['0'].left -eq 7 -and $s.canvas['0'].sizes.split -eq $liveRatio
    }
    $lab.CloseApp()
    $pages.Dispose()
    $pages=[Sable.Probes.Pages]::new()
    $multi=@{
        spaces=@(@{id=0;name='Personal'},@{id=5;name='Notes'})
        saved=@();active=3
        open=@(1..6|ForEach-Object {@{group='Main';title="Card $_";url="$($pages.Origin)page-$_";space=$(if($_ -le 3){0}else{5})}})
        canvas=@{'0'=@{enabled=$true;pair=$true;left=0};'5'=@{enabled=$false;pair=$false}}
    }
    $multi | ConvertTo-Json -Depth 10 |Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    Start-Candidate
    Wait-Condition 'Notes space opens with ordinary tabs while Personal stays asleep' {($pages.Seen() -join ',') -eq 'page-4'} 20
    Start-Sleep -Milliseconds 400
    $lab.CloseApp()
    $multi=Read-Session
    Confirm-Result ($pages.Seen().Count -eq 1 -and !$multi.canvas['5'].enabled -and $multi.canvas['0'].pair) 'Remembered layouts are distinct per space'
    $multi.active=0
    $multi | ConvertTo-Json -Depth 10 |Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    Start-Candidate
    Wait-Condition 'Personal restores its own pair, no requests for remaining Notes tabs' {($pages.Seen() -join ',') -eq 'page-1,page-2,page-3,page-4'} 20
    $lab.CloseApp()
    $pages.Dispose()
    $pages=[Sable.Probes.Pages]::new()
    Write-Fixture 8 0 -1
    Start-Candidate
    Wait-Condition 'Single restore loads only pages 8 1 2' {($pages.Seen() -join ',') -eq 'page-1,page-2,page-8'} 20
    Start-Sleep -Milliseconds 500
    Confirm-Result ($pages.Seen().Count -eq 3) 'Three of eight URLs requested at rest'
    $lab.DragGrip($false,-57)
    Wait-Condition 'Single-page edges resize, no centre divider or extra renderer' {
        $s=Read-Session
        $s.canvas['0'].sizes.single -gt 0 -and !$s.canvas['0'].sizes.split -and $pages.Seen().Count -eq 3
    }
    $lab.TapBody(.975,$true)
    Wait-Condition 'Click the right preview body to switch to page two' {(Read-Session).active -eq 1}
    Start-Sleep -Milliseconds 440
    $lab.TapBody(.025,$true)
    Wait-Condition 'Click the left body to return to page one' {(Read-Session).active -eq 0}
    Start-Sleep -Milliseconds 360
    $lab.TapDock(26)
    Wait-Condition 'Exit preserves all tabs and records regular layout' {$s=Read-Session;$s.open.Count -eq 8 -and !$s.canvas['0'].enabled}
    $lab.CloseApp()
    $pages.Dispose()
    $pages=[Sable.Probes.Pages]::new()
    $s=Read-Session
    for ($i=0;$i -lt 8;$i++){$s.open[$i].url="$($pages.Origin)page-$($i+1)"}
    $s|ConvertTo-Json -Depth 12|Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    Start-Candidate
    Wait-Condition 'Ordinary tabs reopen on the first page' {($pages.Seen() -join ',') -eq 'page-1'} 20
    Start-Sleep -Milliseconds 800
    Confirm-Result ($pages.Seen().Count -eq 1 -and !(Read-Session).canvas['0'].enabled) 'Explicit exit survives restart'
    $lab.CloseApp()
    $prior=(Get-FileHash "$state/Session.json").Hash
    Start-Candidate '--incognito'
    $lab.CloseApp()
    Confirm-Result ($prior -eq (Get-FileHash "$state/Session.json").Hash) 'Incognito leaves the regular Canvas session intact'

    Start-Candidate "--open-url $($pages.Origin)page-10"
    Wait-Condition 'A normal command-line HTTP link opens a ninth tab' {$s=Read-Session;$s.open.Count -eq 9 -and $s.open[$s.active].url -eq "$($pages.Origin)page-10" -and $pages.Seen() -contains 'page-10'} 20
    $lab.CloseApp()
    $data=@{active=1;open=@(@{title='First';group='Main';url=''},@{title='Second';group='Main';url=''});saved=@()}
    $data|ConvertTo-Json -Depth 8|Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    @{sites=@(@{title='Lab card';url="$($pages.Origin)page-11"})}|ConvertTo-Json -Depth 6|Set-Content -LiteralPath "$state/Preferences.json" -Encoding utf8NoBOM
    Start-Candidate
    $lab.OpenFixtureTile()
    Wait-Condition 'A custom local shortcut opens only in the selected pane' {
        $s=Read-Session
        $s.open.Count -eq 2 -and $s.open[0].url -eq '' -and $s.open[1].url -eq "$($pages.Origin)page-11" -and $pages.Seen() -contains 'page-11'
    } 20
    $lab.CloseApp()
    $pages.Dispose()
    $pages=[Sable.Probes.Pages]::new()
    Write-Fixture 1 0 -1
    '{"pinned":["Play"],"tool_names":false}'|Set-Content -LiteralPath "$state/Preferences.json" -Encoding utf8NoBOM
    Start-Candidate
    Wait-Condition 'A fresh Canvas page is ready to launch Play' {
        $pages.TotalLoads() -eq 1 -and (Read-Session).canvas['0'].enabled
    } 20
    Start-Sleep -Milliseconds 550
    $lab.LaunchPlay()
    Wait-Condition 'Canvas hands the loaded page to a separate Play process' {
        $pages.TotalLoads() -ge 2 -and (Read-Session).open.Count -eq 2 -and (Test-Path "$state/Play")
    } 25
    Start-Sleep -Milliseconds 650
    Confirm-Result ($lab.PlayFrame($false)) 'Default Play stays windowed after navigation'
    Confirm-Result ($lab.ResizePlay()) 'The standalone Play window really resizes'
    $lab.PlayF11()
    Wait-Condition 'Manual F11 enters full screen' {$lab.PlayFrame($true)}
    $lab.PlayF11()
    Wait-Condition 'F11 returns to a resizable Play window' {$lab.PlayFrame($false)}
    $lab.CloseApp()
    # Reopen with the same temporary Play profile. Manually using F11 must not
    # turn it into a startup preference. Only an explicit choice should do so.
    foreach($autoFull in $false,$true){
        if($autoFull){
            '{"fullscreen_on_start":true}'|Set-Content -LiteralPath "$state/Play/Play.json" -Encoding utf8NoBOM
        }
        $pages.Dispose()
        $pages=[Sable.Probes.Pages]::new()
        Write-Fixture 1 0 -1
        Start-Candidate
        Wait-Condition 'Canvas reopens for another local Play handoff' {$pages.TotalLoads() -eq 1} 20
        Start-Sleep -Milliseconds 450
        $lab.LaunchPlay()
        Wait-Condition 'The new Play process completes navigation' {
            $pages.TotalLoads() -ge 2 -and (Read-Session).open.Count -eq 2
        } 25
        Start-Sleep -Milliseconds 600
        $mode=if($autoFull){'An explicit full-screen startup choice takes effect'}else{'Manual F11 leaves the next Play launch windowed'}
        Confirm-Result ($lab.PlayFrame($autoFull)) $mode
        $lab.CloseApp()
    }
    $pages.Dispose()
    $pages=[Sable.Probes.Pages]::new()
    Write-Fixture 1 0 -1
    '{"mode":"Lite","oled":true}'|Set-Content -LiteralPath "$state/Preferences.json" -Encoding utf8NoBOM
    Start-Candidate
    Wait-Condition 'Chromium off, bundled Servo opens a local page' {$pages.Seen() -contains 'page-1'} 30
    Start-Sleep -Milliseconds 1100
    Confirm-Result (Test-Path -LiteralPath "$state/Servo") 'Isolated Servo data path'
    $lab.CloseApp()
    Confirm-Result (!(Test-Path -LiteralPath "$state/Play/AddressHistory.json")) 'Play has no address history'
    $pages.Dispose()
    $pages=[Sable.Probes.Pages]::new()
    Write-Fixture 1 0 -1
    '{"mode":"Auto","oled":true}'|Set-Content -LiteralPath "$state/Preferences.json" -Encoding utf8NoBOM
    $history="$state/AddressHistory.json"
    '{"version":1,"disabled":false,"recent":[],"hidden":[]}'|Set-Content -LiteralPath $history -Encoding utf8NoBOM
    $prefix="$($pages.Origin)page-4"
    $address="$($prefix)2"
    $archive=@{format='sable-transfer';version=1;items=@(@{kind='history';url=$address;title='香港圖書館'})}
    $archive|ConvertTo-Json -Depth 5|Set-Content -LiteralPath "$state/Imported.json" -Encoding utf8NoBOM
    $archiveHash=(Get-FileHash -LiteralPath "$state/Imported.json").Hash
    Start-Candidate
    Wait-Condition 'Restored page before typing' {$pages.TotalLoads() -eq 1} 20
    Start-Sleep -Milliseconds 1050
    Confirm-Result (((Get-Content -LiteralPath $history -Raw|ConvertFrom-Json).recent.Count -eq 0) -and !$lab.HasSuggestions()) 'Passive restore leaves local visits empty and the menu closed'
    $lab.FocusAddress()
    Confirm-Result $lab.OwnsCompletions() 'Top address field advertises its own completions'
    $lab.TypeAddress('fac')
    Wait-Condition 'The top address field also offers built-in sites' {$lab.Draft() -eq 'fac' -and $lab.HasSuggestions()}
    Start-Sleep -Milliseconds 190
    Save-Client 'Facebook-top'
    $lab.CompleteAddress()
    Wait-Condition 'Top field completes Facebook over a live page' {$lab.Draft() -eq 'facebook.com' -and $pages.TotalLoads() -eq 1}
    $lab.TypeAddress('g')
    Wait-Condition 'First literal character reaches the native address control' {$lab.Draft() -eq 'g' -and $lab.HasSuggestions()}
    $lab.AppendAddress('o')
    Wait-Condition 'Second letter is visible before any acceptance' {$lab.Draft() -eq 'go' -and $lab.HasSuggestions()}
    $lab.AppendAddress('o')
    Wait-Condition 'goo matches an address with no visits' {$lab.Draft() -eq 'goo' -and $lab.HasSuggestions()}
    Save-Client 'English-goo'
    $lab.CompleteAddress()
    Wait-Condition 'Tab completes google.com without a space or navigation' {$lab.Draft() -eq 'google.com' -and $pages.TotalLoads() -eq 1}
    $lab.TypeAddress('bin')
    Wait-Condition 'Other search engines also match' {$lab.Draft() -eq 'bin' -and $lab.HasSuggestions()}
    $lab.CompleteAddress()
    Wait-Condition 'Second provider uses the same Tab logic' {$lab.Draft() -eq 'bing.com' -and $pages.TotalLoads() -eq 1}
    Confirm-Result ((Get-Content -LiteralPath $history -Raw|ConvertFrom-Json).recent.Count -eq 0) 'Unsubmitted completions do not add visits'
    $lab.FocusAddress()
    $lab.TypeAddress('香港')
    Wait-Condition 'Chinese title shows an imported result without Enter' {$lab.Draft() -eq '香港' -and $lab.HasSuggestions()}
    $lab.DismissSuggestions()
    Wait-Condition 'Escape keeps the draft and makes no page request' {!$lab.HasSuggestions() -and $lab.Draft() -eq '香港' -and $pages.TotalLoads() -eq 1}
    $lab.FocusAddress()
    Wait-Condition 'Clicking the field reopens matching local suggestions' {$lab.HasSuggestions()}
    $lab.PickFirstSuggestion()
    Wait-Condition 'A mouse selection loads the imported page once' {($pages.Seen() -contains 'page-42') -and $pages.TotalLoads() -eq 2 -and !$lab.HasSuggestions()}
    Wait-Condition 'A successful selection saves the visit and its page title' {
        $v=(Get-Content -LiteralPath $history -Raw|ConvertFrom-Json).recent
        $v.Count -eq 1 -and $v[0].url -eq $address -and $v[0].title -eq 'Test page-42'
    }
    $lab.CloseApp()
    Confirm-Result ((Get-FileHash -LiteralPath "$state/Imported.json").Hash -eq $archiveHash) 'Selection preserves the source archive'
    # Remove the synthetic import as a source, so only the saved visit can match.
    '{"format":"sable-transfer","version":1,"items":[]}'|Set-Content -LiteralPath "$state/Imported.json" -Encoding utf8NoBOM
    Write-Fixture 1 0 -1
    Start-Candidate
    Wait-Condition 'Test session restores without the imported record' {$pages.TotalLoads() -eq 3} 20
    Start-Sleep -Milliseconds 450
    $lab.FocusAddress()
    $lab.TypeAddress($prefix)
    Wait-Condition 'Saved history is searchable after a restart' {$lab.Draft() -eq $prefix -and $lab.HasSuggestions()}
    $beforePreview=(Get-FileHash -LiteralPath $history).Hash
    $lab.MarkComposition($true)
    Start-Sleep -Milliseconds 260
    Confirm-Result ($lab.HasSuggestions() -and $lab.Draft() -eq $prefix) 'Starting composition preserves the existing URL matches'
    $lab.SubmitLocal($prefix,$true)
    Start-Sleep -Milliseconds 440
    Confirm-Result ($lab.HasSuggestions() -and $pages.TotalLoads() -eq 3 -and $lab.Draft() -eq $prefix) 'IME Down and Enter do not navigate before confirmation'
    $lab.MarkComposition($false)
    Start-Sleep -Milliseconds 320
    Confirm-Result ($lab.HasSuggestions() -and (Get-FileHash -LiteralPath $history).Hash -eq $beforePreview) 'Ending composition alone does not create a visit'
    $lab.SubmitLocal($prefix,$true)
    Wait-Condition 'Down and Enter select history over a different typed URL' {
        $pages.TotalLoads() -eq 4 -and $pages.Seen() -notcontains 'page-4' -and (Read-Session).open[0].url -eq $address
    }
    Start-Sleep -Milliseconds 300
    $lab.FocusAddress()
    $lab.TypeAddress($prefix)
    Wait-Condition 'A matching draft does not automatically select a result' {$lab.Draft() -eq $prefix -and $lab.HasSuggestions()}
    $lab.SubmitLocal($prefix,$false)
    Wait-Condition 'Plain Enter opens the typed URL' {($pages.Seen() -contains 'page-4') -and $pages.TotalLoads() -eq 5}
    Start-Sleep -Milliseconds 350
    $lab.CloseApp()
    $records=(Get-Content -LiteralPath $history -Raw|ConvertFrom-Json).recent
    Confirm-Result ($records.Count -eq 2 -and $records[0].url -eq $prefix -and $records[1].visits -eq 2) 'Shutdown flushes a pending visit and keeps unique URL counts'
    $saved=(Get-FileHash -LiteralPath $history).Hash
    Start-Candidate '--incognito'
    $lab.FocusAddress()
    $lab.TypeAddress('fb')
    Start-Sleep -Milliseconds 300
    Confirm-Result (!$lab.HasSuggestions() -and $lab.Draft() -eq 'fb') 'Incognito omits popular sites'
    $lab.TypeAddress($prefix)
    Start-Sleep -Milliseconds 600
    Confirm-Result (!$lab.HasSuggestions() -and $lab.Draft() -eq $prefix) 'Incognito shows no regular suggestions'
    $lab.MarkComposition($true)
    Start-Sleep -Milliseconds 240
    Confirm-Result (!$lab.HasSuggestions()) 'Private composition cannot expose regular history'
    $lab.MarkComposition($false)
    $private="$($pages.Origin)page-55"
    $lab.TypeAddress($private)
    Wait-Condition 'Incognito still accepts a regular local address' {$lab.Draft() -eq $private}
    $lab.SubmitLocal($private,$false)
    Wait-Condition 'Private navigation works without address suggestions' {$pages.Seen() -contains 'page-55'} 20
    Start-Sleep -Milliseconds 400
    $lab.CloseApp()
    Confirm-Result ((Get-FileHash -LiteralPath $history).Hash -eq $saved) 'Incognito keeps regular history byte-for-byte unchanged'
    $linkPage="$($pages.Origin)page-60"
    $fixture=@{open=@(@{space=0;group='Main';title='Links';url=$linkPage});active=0;saved=@();canvas=@{'0'=@{enabled=$true;pair=$false}}}
    $fixture | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    Start-Candidate
    Wait-Condition 'Loopback document with a real link is ready' {$pages.Seen() -contains 'page-60'} 20
    Start-Sleep -Milliseconds 600
    $lab.TapBody(.5,$true)
    Wait-Condition 'Following an ordinary in-page link records one successful visit' {
        $v=(Get-Content -LiteralPath $history -Raw|ConvertFrom-Json).recent
        $pages.Seen() -contains 'page-61' -and $v.Count -eq 3 -and $v[0].url -eq "$($pages.Origin)page-61"
    }
    $saved=(Get-FileHash -LiteralPath $history).Hash
    $lab.TapBody(.5,$true)
    Wait-Condition 'The sign-in fixture redirects to a clean final address' {
        ($pages.Seen() -contains 'page-62') -and (Read-Session).open[0].url -eq "$($pages.Origin)page-62"
    }
    Start-Sleep -Milliseconds 950
    $lab.CloseApp()
    Confirm-Result ((Get-FileHash -LiteralPath $history).Hash -eq $saved) 'Sensitive redirect chains leave recent addresses unchanged'
    $pages.Dispose()
    $pages=[Sable.Probes.Pages]::new()
    Write-Fixture 3 0 0
    Start-Candidate
    Wait-Condition 'Three real Canvas pages are ready' {$pages.TotalLoads() -eq 3} 20
    Start-Sleep -Milliseconds 550
    $lab.FocusAddress()
    $lab.TypeAddress('page-2')
    Wait-Condition 'A loaded Canvas neighbour is selectable from the bar' {$lab.HasSuggestions() -and $lab.Draft() -eq 'page-2'}
    $lab.PickFirstSuggestion()
    Wait-Condition 'Suggestion switches Canvas tabs without reloading the page' {
        $s=Read-Session
        $s.active -eq 1 -and $s.open.Count -eq 3 -and $s.canvas['0'].pair -and $pages.TotalLoads() -eq 3 -and !$lab.HasSuggestions()
    }
    $lab.CloseApp()
    Confirm-Result ((Get-FileHash -LiteralPath $history).Hash -eq $saved) 'Canvas preview and switch create no visits'
    $prefs=Get-Content -LiteralPath $history -Raw|ConvertFrom-Json
    $prefs.disabled=$true
    $prefs|ConvertTo-Json -Depth 6|Set-Content -LiteralPath $history -Encoding utf8NoBOM
    $disabled=(Get-FileHash -LiteralPath $history).Hash
    Write-Fixture 1 0 -1
    Start-Candidate
    Wait-Condition 'Disabled suggestions restore a local page' {$pages.TotalLoads() -eq 4} 20
    Start-Sleep -Milliseconds 450
    $lab.FocusAddress()
    $lab.TypeAddress($prefix)
    Start-Sleep -Milliseconds 450
    Confirm-Result (!$lab.HasSuggestions() -and $lab.Draft() -eq $prefix) 'Disabled suggestions stay hidden after restart'
    $lab.TypeAddress('x')
    Start-Sleep -Milliseconds 280
    Confirm-Result (!$lab.HasSuggestions() -and $lab.Draft() -eq 'x') 'Disabled suggestions suppress X'
    $lab.MarkComposition($true)
    Start-Sleep -Milliseconds 240
    Confirm-Result (!$lab.HasSuggestions()) 'Disabled suggestions also suppress IME previews'
    $lab.MarkComposition($false)
    $next="$($pages.Origin)page-8"
    $lab.TypeAddress($next)
    Wait-Condition 'Disabled suggestions still allow typing' {$lab.Draft() -eq $next}
    $lab.SubmitLocal($next,$false)
    Wait-Condition 'Disabled suggestions still allow ordinary navigation' {$pages.Seen() -contains 'page-8'}
    Start-Sleep -Milliseconds 400
    $lab.CloseApp()
    Confirm-Result ((Get-FileHash -LiteralPath $history).Hash -eq $disabled) 'Disabled suggestions create no visits'
    # Illustrate the real home search control with generated records only.
    # None of these rows are submitted. The home screen needs no renderer.
    $homeFixture=@{open=@(@{space=0;group='Main';title='';url=''});active=0;saved=@();canvas=@{'0'=@{enabled=$true;pair=$false}}}
    $homeFixture | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$state/Session.json" -Encoding utf8NoBOM
    $sample=@{version=1;disabled=$false;hidden=@();recent=@(
        @{url=('https://www.google.com.hk/search?q='+[uri]::EscapeDataString('香港週末好去處'));title='';stamp=40;visits=2},
        @{url='https://library.example/reading';title='香港圖書館　·　閱讀清單';stamp=30;visits=1},
        @{url='https://ferry.example/timetable';title='香港渡輪時間表';stamp=20;visits=2},
        @{url='https://trails.example/harbour';title='香港海濱步道';stamp=10;visits=1}
    )}
    $sample | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $history -Encoding utf8NoBOM
    $homeHash=(Get-FileHash -LiteralPath $history).Hash
    $homeRequests=$pages.TotalLoads()
    Start-Candidate
    $lab.MarkComposition($true)
    $lab.TypeAddress('香港')
    Wait-Condition 'Chinese preedit shows local matches before a commit' {$lab.Draft() -eq '香港' -and $lab.HasSuggestions()}
    Start-Sleep -Milliseconds 220
    Save-Client 'IME'
    $lab.TypeAddress('香港渡輪')
    Wait-Condition 'The matching list updates during the same composition' {$lab.Draft() -eq '香港渡輪' -and $lab.HasSuggestions()}
    Start-Sleep -Milliseconds 260
    Save-Client 'IME-ferry'
    $lab.TypeAddress('香港渡輪未確認文字')
    Wait-Condition 'Unmatched preedit clears stale suggestions before commit' {$lab.Draft() -eq '香港渡輪未確認文字' -and !$lab.HasSuggestions()}
    $lab.MarkComposition($false)
    Start-Sleep -Milliseconds 180
    $lab.TypeAddress('香港')
    Wait-Condition 'Typing on Canvas home opens local results without clicking first' {$lab.Draft() -eq '香港' -and $lab.HasSuggestions()}
    Start-Sleep -Milliseconds 240
    Save-Client 'Suggestions'
    $lab.TypeAddress('香港週末')
    Wait-Condition 'A previous search matches decoded Chinese query text' {$lab.Draft() -eq '香港週末' -and $lab.HasSuggestions()}
    Start-Sleep -Milliseconds 240
    Save-Client 'Previous-search'
    $lab.TypeAddress('香港週末 · 未提交')
    Wait-Condition 'An unmatched edit closes the home dropdown' {$lab.Draft() -eq '香港週末 · 未提交' -and !$lab.HasSuggestions()}
    $lab.CloseApp()
    Confirm-Result ($homeHash -eq (Get-FileHash -LiteralPath $history).Hash -and $homeRequests -eq $pages.TotalLoads()) 'Unsubmitted home drafts leave address history unchanged'
    $sample.hide_popular=$true
    $sample | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $history -Encoding utf8NoBOM
    $offHash=(Get-FileHash -LiteralPath $history).Hash
    Start-Candidate
    $lab.TypeAddress('fb')
    Start-Sleep -Milliseconds 320
    Confirm-Result (!$lab.HasSuggestions() -and $lab.Draft() -eq 'fb') 'Popular sites opt-out persists across startup'
    $lab.TypeAddress('香港渡輪')
    Wait-Condition 'Personal suggestions still work with popular sites off' {$lab.Draft() -eq '香港渡輪' -and $lab.HasSuggestions()}
    $lab.CloseApp()
    Confirm-Result ($offHash -eq (Get-FileHash -LiteralPath $history).Hash -and $homeRequests -eq $pages.TotalLoads()) 'The separate opt-out preserves the original visit list'
    Test-Stack
    Test-Player
    Test-Input
    Confirm-Result (@(Get-ChildItem -Path $regular -Force).Count -eq 1 -and (Get-Content "$regular/sentinel") -eq 'Do not touch') 'Simulated old profile unchanged'
    Confirm-Result (!(Test-Path -LiteralPath "$appDir/test-results")) 'No probe or demo profile in package'
    Confirm-Files
    "PASS $label end-to-end" |Tee-Object -FilePath $log -Append| Write-Host
}finally{
    try{$lab.Dispose()}finally{$pages.Dispose()}
}

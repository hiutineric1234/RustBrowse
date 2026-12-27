# Measure a foreground release build on identical static pages. No user profiles,
# global memory counters, browser flags, registry changes or external network.
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$base="$PWD/test-results"
if(Get-Process -Name 'Sable','Sable Play' -ErrorAction SilentlyContinue){throw 'Close other Sable windows before measuring.'}
$previous=$env:LOCALAPPDATA
$results=@()
foreach($mode in 'Empty','Chromium','Lite','Play'){
    $program=if($mode -eq 'Play'){'Sable Play.exe'}else{'Sable.exe'}
    $exe=(Resolve-Path -LiteralPath "dist/Sable-Windows/$program").Path
    $instance=Join-Path $base ("measure-"+[Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path "$instance/Sable" -Force | Out-Null
    $listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
    $listener.Start()
    $port=$listener.LocalEndpoint.Port
    $rows=@(1..12 | ForEach-Object { @{group='Main';title="Test $_";url="http://127.0.0.1:$port/page/$_"} })
    if ($mode -eq 'Play'){
        New-Item -ItemType Directory -Path "$instance/Sable/Play" | Out-Null
        @{open=@($rows[5]);active=0;saved=@()} | ConvertTo-Json -Depth 8 -Compress | Set-Content -LiteralPath "$instance/Sable/Play/Session.json" -Encoding utf8NoBOM
    } elseif ($mode -ne 'Empty'){
        @{open=$rows;active=5;saved=@()} | ConvertTo-Json -Depth 8 -Compress | Set-Content -LiteralPath "$instance/Sable/Session.json" -Encoding utf8NoBOM
        @{mode=$mode;saver=$true;oled=$true;rules=@{}} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$instance/Sable/Preferences.json" -Encoding utf8NoBOM
    }
    $web=Start-ThreadJob -ArgumentList $listener -ScriptBlock {
        param($server)
        $ErrorActionPreference='Stop'
        $until=[DateTime]::UtcNow.AddSeconds(35)
        while([DateTime]::UtcNow -lt $until){
            try {
                if(!$server.Pending()){Start-Sleep -Milliseconds 25;continue}
                $client=$server.AcceptTcpClient()
                try{
                    $io=$client.GetStream()
                    $io.ReadTimeout=500
                    $request=[IO.StreamReader]::new($io).ReadLine()
                    if(!$request){continue}
                    if($request -match '^GET /page/(\d+) '){$Matches[1]}
                    $body='<!doctype html><meta charset=utf-8><title>Local page</title><body style="margin:8%;background:#101818;color:#acdec5;font:20px system-ui"><h1>Sable</h1><p>Local page for measuring memory.</p>'
                    $response="HTTP/1.1 200 OK"+[Environment]::NewLine+"Content-Type: text/html"+[Environment]::NewLine+"Content-Length: "+$body.Length+[Environment]::NewLine+"Connection: close"+[Environment]::NewLine+[Environment]::NewLine+$body
                    $bytes=[Text.Encoding]::ASCII.GetBytes($response)
                    $io.Write($bytes,0,$bytes.Length)
                } catch [IO.IOException] {} finally { $client.Dispose() }
            } catch [InvalidOperationException] { break }
        }
    }
    $check=Start-ThreadJob -ArgumentList $PID,$exe,$mode -ScriptBlock {
        param($launcher,$path,$name)
        $ErrorActionPreference='Stop'
        $browser=$null
        $filename=[IO.Path]::GetFileName($path)
        try {
            for($i=0;$i -lt 70;$i++) {
                $info=Get-CimInstance Win32_Process -Filter "Name='$filename' AND ParentProcessId=$launcher" | Where-Object ExecutablePath -EQ $path | Select-Object -First 1
                if($info){$browser=Get-Process -Id $info.ProcessId;break}
                Start-Sleep -Milliseconds 100
            }
            if(!$browser){throw 'The package did not launch.'}
            Start-Sleep -Seconds 5
            $browser.Refresh()
            if($browser.HasExited -or !$browser.MainWindowHandle){throw 'Missing foreground window.'}
            $all=Get-CimInstance Win32_Process -Property Name,ProcessId,ParentProcessId
            $ids=@($browser.Id)
            do{
                $next=@($all | Where-Object {$ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId} | ForEach-Object ProcessId)
                $ids+=$next
            }while($next.Count -gt 0)
            $filter=($ids | ForEach-Object {"IDProcess=$_"}) -join ' OR '
            $counters=Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter $filter
            $bytes=($counters | Measure-Object -Property WorkingSetPrivate -Sum).Sum
            if (!$bytes){throw 'Private working set counters unavailable.'}
            $names=@($all | Where-Object {$ids -contains $_.ProcessId} | ForEach-Object Name)
            $sample=[pscustomobject]@{
                Mode=$name;SableProcesses=$ids.Count;WebView2=@($names -eq 'msedgewebview2.exe').Count
                Servo=@($names -eq 'servoshell.exe').Count;PrivateWorkingSetMiB=[Math]::Round($bytes/1MB,1)
                IdleCPUms=0;SampleSeconds=0
            }
            $procs=@(Get-Process -Id $ids -ErrorAction SilentlyContinue)
            $before=($procs | Measure-Object CPU -Sum).Sum
            $clock=[Diagnostics.Stopwatch]::StartNew()
            Start-Sleep -Seconds 4
            foreach($p in $procs){$p.Refresh()}
            $after=($procs | Measure-Object CPU -Sum).Sum
            $sample.SampleSeconds=[Math]::Round($clock.Elapsed.TotalSeconds,2)
            $sample.IdleCPUms=[Math]::Round(($after-$before)*1000,1)
            $sample
        } finally {
            # Only close this specific release process launched by this PowerShell.
            if($browser -and !$browser.HasExited){$null=$browser.CloseMainWindow()}
        }
    }
    try{
        $env:LOCALAPPDATA=$instance
        & $exe | Out-Null
        if($LASTEXITCODE){throw 'Package exited unexpectedly.'}
        $sample=Receive-Job $check -Wait
        $requested=@(Receive-Job $web | Sort-Object -Unique)
        if ($mode -eq 'Empty'){
            if($requested.Count -ne 0 -or $sample.WebView2 -or $sample.Servo){throw 'A renderer started on the blank tab.'}
        } else {
            if($requested.Count -ne 1 -or $requested[0] -ne '6'){throw "Lazy load failed for $mode. Actual pages $requested"}
            if($mode -eq 'Lite' -and ($sample.WebView2 -or !$sample.Servo)){throw 'Unexpected Chromium in Lite'}
            if($mode -in 'Chromium','Play' -and (!$sample.WebView2 -or $sample.Servo)){throw 'Unexpected renderer in Chromium'}
            if($mode -eq 'Play' -and (!(Test-Path -LiteralPath "$instance/Sable/Play/WebView2") -or (Test-Path -LiteralPath "$instance/Sable/WebView2"))){throw 'Incorrect Play data directory'}
        }
        $sample | Add-Member -NotePropertyName PagesRequested -NotePropertyValue $requested.Count
        $results+=$sample
        $sample | Format-List
    } finally {
        $env:LOCALAPPDATA=$previous
        $listener.Stop()
        Stop-Job -Job $web,$check
        Remove-Job -Job $web,$check
    }
}
$results | ConvertTo-Json | Set-Content -LiteralPath "$base/measurements.json" -Encoding utf8NoBOM

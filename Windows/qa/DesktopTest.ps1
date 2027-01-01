# Run one or all debug scenarios with disposable profiles. -Isolated keeps
# browser windows on an inactive desktop in the current interactive session.
param(
    [ValidateSet('all','motion','canvas','overlay','address','incognito','windows','usage','finder','tabs','appearance',
                 'glass','play-glass','groups','panes','six','game','features','timer','play','desktop')]
    [string]$Scenario = 'motion',
    [switch]$Isolated = $true
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
. ./Lab.ps1
cargo build --offline --locked --message-format short
if ($LASTEXITCODE) { throw 'Compile failed' }
$loader = Get-SableWebViewLoader
Copy-Item -LiteralPath $loader.FullName -Destination target/debug -Force
New-Item -ItemType Directory -Path test-results -Force | Out-Null
$executable = (Resolve-Path -LiteralPath target/debug/sable.exe).Path

function Invoke-SableDesktopProbe {
    param([string]$Name, [string[]]$Flags)
    $log = "test-results/$Name.log"
    $start = [DateTime]::UtcNow
    if ($null -ne $testDesktop) {
        $code = $testDesktop.Run($executable, ($Flags -join ' '), $PWD.Path)
    } else {
        & $executable @Flags | Out-Null
        $code = $LASTEXITCODE
    }
    if (!(Test-Path -LiteralPath $log) -or (Get-Item -LiteralPath $log).LastWriteTimeUtc -lt $start) {
        throw "No fresh $Name log, exit $code"
    }
    $lines = @(Get-Content -LiteralPath $log)
    $lines
    if ($code -ne 0 -or $lines.Count -eq 0 -or $lines[-1] -notlike '* PASS') {
        throw "Sable $Name probe failed, exit $code"
    }
}

function Get-SableProbeProfile {
    param([DateTime]$Since)
    $marker = Get-Item -LiteralPath 'test-results/test-profile.txt'
    if ($marker.LastWriteTimeUtc -lt $Since) { throw 'No fresh browser test profile' }
    return [uint64](Get-Content -LiteralPath $marker.FullName -Raw)
}

function Test-SableDesktopScenario {
    param([string]$Name)
    $flags = @('--sable-probe')
    switch ($Name) {
        'incognito'  { $flags += '--incognito' }
        'play-glass' { $flags += '--glass-only','--play' }
        'panes'      { $flags += '--panes-only','--save-panes' }
        'timer'      { $flags += '--play','--timer-only' }
        'play'       { $flags += '--play' }
        'desktop'    { }
        default      { $flags += "--$Name-only" }
    }

    $start = [DateTime]::UtcNow
    Invoke-SableDesktopProbe -Name $Name -Flags $flags
    switch ($Name) {
        'incognito' {
            $id = Get-SableProbeProfile $start
            if (Get-ChildItem -Path "test-results/profile-$id/incognito-*" -Directory) {
                throw 'Private directory was not released'
            }
        }
        { $_ -in 'groups','panes','six' } {
            $id = Get-SableProbeProfile $start
            Copy-Item -LiteralPath "test-results/$Name.log" -Destination "test-results/$Name-actions.log" -Force
            Invoke-SableDesktopProbe -Name $Name -Flags @("--sable-resume=$id", "--$Name-only")
        }
        'game' {
            $id = Get-SableProbeProfile $start
            $lastGame = (Get-Content -LiteralPath test-results/game.log -Tail 2)[0]
            if ($lastGame -notmatch '^Closing the test browser while game (\d+) is docked$' -or
                (Get-Content -LiteralPath "test-results/profile-$id/Play/detached.txt" -Raw) -ne $Matches[1]) {
                throw 'Play did not pop out on browser exit'
            }
        }
        'desktop' {
            $id = Get-SableProbeProfile $start
            Invoke-SableDesktopProbe -Name 'reopen' -Flags @("--sable-resume=$id")
        }
    }
}

function Save-SableProbeImages {
    param([DateTime]$Since)
    Add-Type -AssemblyName System.Drawing
    foreach ($bmp in Get-ChildItem -LiteralPath test-results -Filter '*.bmp' | Where-Object LastWriteTimeUtc -GE $Since) {
        $frame = [System.Drawing.Image]::FromFile($bmp.FullName)
        try {
            $frame.Save([IO.Path]::ChangeExtension($bmp.FullName, '.png'), [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $frame.Dispose()
        }
    }
}

$testDesktop = $null
if (!$Isolated) { throw 'This copy always runs on an inactive desktop' } if ($Isolated) {
    if (-not ('Sable.Probes.TestDesktop' -as [type])) {
        Add-Type -Path (Join-Path $PSScriptRoot 'TestDesktop.cs')
    }
    $testDesktop = [Sable.Probes.TestDesktop]::new()
}
$started = [DateTime]::UtcNow
try {
    foreach ($name in 'motion','canvas','overlay','address','incognito','windows','usage','finder','tabs','appearance','glass','play-glass',
             'groups','panes','six','game','features','timer','play','desktop') {
        if ($Scenario -in 'all',$name) { Test-SableDesktopScenario $name }
    }
} finally {
    if ($null -ne $testDesktop) { $testDesktop.Dispose() }
    Save-SableProbeImages $started
}

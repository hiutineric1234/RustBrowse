# Measure only the native shell with one blank tab. Populate each run from
# scratch without opening a renderer, an existing profile or a remote site.
param(
    [switch]$CompareStage,
    [ValidateRange(1, 400)][int]$Groups = 100,
    [ValidateRange(1, 9)][int]$Runs = 3
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$root = (New-Item -ItemType Directory -Path 'test-results' -Force).FullName
$log = Join-Path $root 'group-memory.log'
$packages = @('dist')
if ($CompareStage) { $packages += 'target/packaging' }
. "$PSScriptRoot/MeasureHost.ps1"
function Measure-SableSavedGroups([string]$Package, [string]$Fixture, [int]$Count, [int]$Run) {
    $bin = (Resolve-Path -LiteralPath "$Package/Sable-Windows/Sable.exe").Path
    $dir = (New-Item -ItemType Directory -Path (Join-Path $root ('measure-groups-' + [Guid]::NewGuid().ToString('N')))).FullName
    $profile = (New-Item -ItemType Directory -Path (Join-Path $dir 'Sable')).FullName
    $file = Join-Path $profile 'Session.json'
    [IO.File]::WriteAllText($file, $Fixture)
    $row = Invoke-SableMeasurement -Binary $bin -TemporaryRoot $dir -Sample {
        param($browser)
        Start-Sleep -Milliseconds 1500
        $browser.Refresh()
        if ($browser.HasExited) {throw 'Browser exited before sample'}
        $counter = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($browser.Id)"
        if (!$counter.WorkingSetPrivate) { throw 'Private working set counter unavailable' }
        [pscustomobject]@{
            Package=$Package
            SHA256=(Get-FileHash -LiteralPath $bin).Hash
            Run=$Run
            SavedLinks=$Count
            PrivateWorkingSetMiB=[math]::Round([double]$counter.WorkingSetPrivate / 1MB,2)
            PrivateBytesMiB=[math]::Round($browser.PrivateMemorySize64 / 1MB,2)
        }
    }
    $after = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json -AsHashtable -Depth 12
    $links = 0
    foreach ($group in $after.saved) { $links += $group.tabs.Count }
    if ($links -ne $Count -or $after.open.Count -ne 1 -or $after.open[0].url) {throw 'Fixture changed unexpectedly'}
    return $row
}
try {
    $state = @{open=@(@{title='New tab';group='Main';url='';last_in_space=$true});active=0;saved=@()}
    $empty = ConvertTo-Json $state -Depth 8 -Compress
    $state.saved = @(foreach ($g in 1..$Groups) {
        $name = "Collection $g"
        $tabs = @(foreach ($i in 1..250) {
            @{title="Local test item $i";group=$name;url="https://example.org/collection/$g/item/$i"}
        })
        @{name=$name;tabs=$tabs;active=0}
    })
    $populated = ConvertTo-Json $state -Depth 8 -Compress
    $samples = @(foreach ($run in 1..$Runs) {
        foreach ($pkg in $packages) {
            Measure-SableSavedGroups $pkg $empty 0 $run
            Measure-SableSavedGroups $pkg $populated ($Groups*250) $run
        }
        [array]::Reverse($packages)
    })
    $samples | Export-Csv -LiteralPath (Join-Path $root 'group-memory.csv') -NoTypeInformation
    $table = $samples | Select-Object Package,Run,SavedLinks,PrivateWorkingSetMiB,PrivateBytesMiB | Format-Table | Out-String
    @($table, 'PASS saved library sample') | Set-Content -LiteralPath $log
    Get-Content -LiteralPath $log
} catch {
    ($_ | Out-String) | Set-Content -LiteralPath $log
    throw
}

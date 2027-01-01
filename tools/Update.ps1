# Install an already tested local build. No service, downloads, profile
# access, window messages or process termination. The EXE is committed last.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Stage,
    [Parameter(Mandatory)][string]$InstallRoot,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$CurrentHash,
    [switch]$CheckOnly
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$binary='Sable Canvas.exe'
$manifest='SHA256SUMS.txt'
$artifacts='Artifact-checksums.txt'
$packages=@('Sable-Canvas-Windows-x64.zip','Sable-Canvas-Source.zip')
function Get-FileDigest([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Get-PlainItem([string]$Path,[bool]$Folder=$false) {
    $item=Get-Item -LiteralPath $Path -Force
    if($item.PSIsContainer -ne $Folder -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected file type or link at $Path"
    }
    $item.FullName
}
function Get-SafeFile([string]$Dir,[string]$Relative) {
    # Never use a manifest row as an unvalidated filesystem path.
    $parts=$Relative.Split('/')
    foreach($part in $parts){
        if($part -notmatch '^[a-zA-Z0-9_+(). -]+$' -or $part -match '^[. ]|[. ]$|^(con|aux|nul|prn|com\d|lpt\d)(\.|$)') {
            throw "Unsafe package member $Relative"
        }
    }
    for($i=0;$i -lt $parts.Count-1;$i++) {
        $Dir=Get-PlainItem (Join-Path $Dir $parts[$i]) $true
    }
    Get-PlainItem (Join-Path $Dir $parts[-1])
}
function Read-IntegrityFile([string]$Dir,[string]$Name) {
    $rows=[ordered]@{}
    foreach($line in [IO.File]::ReadLines((Get-SafeFile $Dir $Name))) {
        if($line -notmatch '^([a-f0-9]{64})  (.+)$') {throw "Invalid $Name"}
        $key=$Matches[2]
        $digest=$Matches[1].ToLowerInvariant()
        if($rows.Contains($key) -or $key -eq $Name){throw "Duplicate or recursive entry $key"}
        $rows[$key]=$digest
    }
    return $rows
}
function Get-Payload([string]$Dir) {
    $rows=Read-IntegrityFile $Dir $manifest
    foreach($required in $binary,'WebView2Loader.dll','servo/servoshell.exe'){
        if(!$rows.Contains($required)){throw "Missing $required"}
    }
    foreach($rel in $rows.Keys){
        if((Get-FileDigest (Get-SafeFile $Dir $rel)) -ne $rows[$rel]) {throw "Payload hash mismatch: $rel"}
    }
    $rows[$manifest]=Get-FileDigest (Get-SafeFile $Dir $manifest)
    return $rows
}
function Get-CanvasVersion([string]$Directory){
    $info=[Diagnostics.FileVersionInfo]::GetVersionInfo((Get-SafeFile $Directory $binary))
    if($info.ProductName -ne 'Sable Canvas' -or $info.ProductVersion -notmatch '^(\d+\.\d+\.\d+)\+canvas\.(\d+)$'){
        throw "Unrecognized browser in $Directory"
    }
    [version]("$($Matches[1]).$($Matches[2])")
}
$root=Get-PlainItem $InstallRoot $true
$stageDir=Get-PlainItem $Stage $true
$target=Get-PlainItem (Join-Path $root 'App') $true
$source=Get-PlainItem (Join-Path $stageDir 'Sable Canvas') $true
if($stageDir -eq $root -or $source -eq $target){throw 'The stage and install must be separate'}
$backupRoot=Join-Path $root '.canvas-backups'
$lock=$null
# A preflight is read-only. A real installation acquires the lock first
# and repeats every check under that lock before touching a package file.
if((Test-Path -LiteralPath $backupRoot) -or !$CheckOnly) {
    if(!(Test-Path -LiteralPath $backupRoot)){[void][IO.Directory]::CreateDirectory($backupRoot)}
    $backupRoot=Get-PlainItem $backupRoot $true
    $lockPath=Join-Path $backupRoot 'update.lock'
    if(Test-Path -LiteralPath $lockPath){$null=Get-PlainItem $lockPath}
    if(!$CheckOnly){$lock=[IO.File]::Open($lockPath,'OpenOrCreate','ReadWrite','None')}
}
try {
    $old=Get-Payload $target
    $next=Get-Payload $source
    if($old[$binary] -ne $CurrentHash){throw 'The selected installation has changed since it was bound'}
    if($old.Count -ne $next.Count -or (Compare-Object @($old.Keys) @($next.Keys))){
        throw 'The runtime layout changed. A migration is required before updating this installation.'
    }
    $from=Get-CanvasVersion $target
    $to=Get-CanvasVersion $source
    if($to -lt $from){throw 'Refusing to downgrade the active installation'}
    if($to -eq $from -and $old[$manifest] -ne $next[$manifest]) {throw 'Different payload at the same version'}
    $changes=[Collections.Generic.List[object]]::new()
    function Add-Change([string]$Name,[string]$SourcePath,[string]$Expected,[string]$NextHash){
        if($Expected -eq $NextHash){return}
        $changes.Add([pscustomobject]@{Name=$Name; Source=$SourcePath; Before=$Expected; After=$NextHash})
    }
    foreach($key in $next.Keys){
        if($key -eq $binary -or $key -eq $manifest){continue}
        Add-Change "App/$key" (Join-Path $source $key) $old[$key] $next[$key]
    }
    # Bundles also contain the previously published archives. Leave unrelated
    # files (including old demos) where they are. Don't create a second App.
    $index=$null
    if(Test-Path -LiteralPath (Join-Path $root $artifacts)) {
        $index=Read-IntegrityFile $root $artifacts
        foreach($name in @("App/$binary",'App/WebView2Loader.dll')+$packages){
            if(!$index.Contains($name) -or $index[$name] -ne (Get-FileDigest (Get-SafeFile $root $name))) {
                throw "Published artifact changed: $name"
            }
        }
        foreach($name in $packages) {
            $inputFile=Get-SafeFile $stageDir $name
            $hash=Get-FileDigest $inputFile
            Add-Change $name $inputFile $index[$name] $hash
            $index[$name]=$hash
        }
        $index["App/$binary"]=$next[$binary]
        $index['App/WebView2Loader.dll']=$next['WebView2Loader.dll']
    }
    if($to -eq $from){
        Write-Output "Already installed $to at $target"
        return
    }
    Add-Change "App/$manifest" (Join-Path $source $manifest) $old[$manifest] $next[$manifest]
    if($CheckOnly) {
        $count=$changes.Count+1+[int]($null -ne $index)
        Write-Output "Verified $from to $to, $count changes"
        return
    }
    if($null -ne $index) {
        $newIndex=Join-Path $stageDir ('index-'+[guid]::NewGuid().ToString('N')+'.txt')
        $index.Keys | ForEach-Object {"$($index[$_])  $_"} | Set-Content -LiteralPath $newIndex -Encoding ascii
        Add-Change $artifacts $newIndex (Get-FileDigest (Join-Path $root $artifacts)) (Get-FileDigest $newIndex)
    }
    Add-Change "App/$binary" (Join-Path $source $binary) $old[$binary] $next[$binary]

    $job=Join-Path $backupRoot ([DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N'))
    $incoming=Join-Path $job 'incoming'
    $prior=Join-Path $job 'previous'
    foreach($dir in $incoming,$prior) {[void][IO.Directory]::CreateDirectory($dir)}
    $changes | Select-Object Name,Before,After | ConvertTo-Json -AsArray |
        Set-Content -LiteralPath (Join-Path $job 'changes.json') -Encoding utf8NoBOM
    foreach($entry in $changes){
        $pending=Join-Path $incoming ($entry.Name+'.next')
        $previous=Join-Path $prior ($entry.Name+'.bak')
        foreach($path in $pending,$previous) {[void][IO.Directory]::CreateDirectory((Split-Path -LiteralPath $path))}
        [IO.File]::Copy($entry.Source,$pending,$false)
        if((Get-FileDigest $pending) -ne $entry.After){throw "Staging copy failed: $($entry.Name)"}
    }
    $committed=[Collections.Generic.Stack[object]]::new()
    try{
        foreach($entry in $changes){
            $live=Get-SafeFile $root $entry.Name
            $pending=Join-Path $incoming ($entry.Name+'.next')
            $previous=Join-Path $prior ($entry.Name+'.bak')
            if((Get-FileDigest $live) -ne $entry.Before){throw "Installation changed: $($entry.Name)"}
            [IO.File]::Replace($pending,$live,$previous)
            $committed.Push($entry)
            if((Get-FileDigest $previous) -ne $entry.Before -or (Get-FileDigest $live) -ne $entry.After){
                throw "Replacement failed verification: $($entry.Name)"
            }
        }
        $installed=Get-Payload $target
        if($installed[$manifest] -ne $next[$manifest]){throw 'Final manifest mismatch'}
        Set-Content -LiteralPath (Join-Path $job 'complete.txt') -Value "$from -> $to" -Encoding ascii
    }catch{
        $reason=$_.Exception.Message
        $faults=@()
        while($committed.Count -gt 0){
            $entry=$committed.Pop()
            try{
                $live=Get-SafeFile $root $entry.Name
                $previous=Join-Path $prior ($entry.Name+'.bak')
                $rejected=Join-Path $incoming ($entry.Name+'.rejected')
                if((Get-FileDigest $live) -ne $entry.After -or (Get-FileDigest $previous) -ne $entry.Before) {
                    throw "Concurrent modification: $($entry.Name)"
                }
                [IO.File]::Replace($previous,$live,$rejected)
                if((Get-FileDigest $live) -ne $entry.Before){throw "Could not restore $($entry.Name)"}
            }catch{$faults+=$_.Exception.Message}
        }
        if($faults.Count){throw "Recovery required in $job. $reason. $faults"}
        throw "Update rolled back. $reason"
    }
    Write-Output "Installed $to at $target. Backup $prior"
} finally {
    if($null -ne $lock){$lock.Dispose()}
}

# Called by UseCanvas.ps1. Only read a trusted previous package ZIP. Every
# executable, profile and failure injection uses the isolated test directory.
function Test-LocalUpdate([string]$Package,[string]$Expected) {
    if($Expected -notmatch '^[a-f0-9]{64}$' -or (Get-FileHash -LiteralPath $Package).Hash -ne $Expected) {
        throw 'Supply the expected SHA-256 for the previous Windows ZIP'
    }
    $updateTool=(Resolve-Path "$root/../tools/Update.ps1").ProviderPath
    $scratch=Join-Path $hostDir 'Install'
    [IO.Compression.ZipFile]::ExtractToDirectory($Package,$scratch)
    $appDir=Join-Path $scratch 'App'
    [IO.Directory]::Move("$scratch/Sable Canvas",$appDir)
    $exe=Join-Path $appDir 'Sable Canvas.exe'
    Confirm-Files
    $previous=(Get-FileHash -LiteralPath $exe).Hash
    if($PreviousBinaryHash -and $previous -ne $PreviousBinaryHash){throw 'The previous archive contains a different executable'}
    Confirm-Result ($previous -ne $hash) "previous binary $previous"
    $before=(Get-FileHash -LiteralPath "$appDir/SHA256SUMS.txt").Hash
    $options=@{InstallRoot=$scratch;CurrentHash=$previous;Stage=$stage}
    & $updateTool @options -CheckOnly
    Confirm-Result (!(Test-Path -LiteralPath "$scratch/.canvas-backups")) 'Preflight leaves the destination unchanged'
    $rejected=$false
    try{& $updateTool -InstallRoot $scratch -CurrentHash $hash -Stage $stage -CheckOnly}
    catch{if($_.Exception.Message -notlike '*changed since it was bound*'){throw};$rejected=$true}
    Confirm-Result $rejected 'Preflight rejects a stale local binding'
    $readme=Join-Path $appDir 'README.txt'
    $contents=[IO.File]::ReadAllBytes($readme)
    try{
        [IO.File]::AppendAllText($readme,'corrupt test data')
        $rejected=$false
        try{& $updateTool @options}catch{if($_.Exception.Message -notlike '*Payload hash mismatch*'){throw};$rejected=$true}
        Confirm-Result ($rejected -and (Get-FileHash $exe).Hash -eq $previous) 'The installer rejects tampering before touching the executable'
    }finally{[IO.File]::WriteAllBytes($readme,$contents)}

    # Permit hashing, deny replacing only the final file. The preceding
    # metadata writes must all be undone by the transaction.
    $handle=[IO.File]::Open($exe,'Open','Read','Read')
    try{
        $rejected=$false
        try{& $updateTool @options}catch{if($_.Exception.Message -notlike 'Update rolled back.*'){throw};$rejected=$true}
        Confirm-Result $rejected 'A locked final replacement triggers rollback'
    }finally{$handle.Dispose()}
    Confirm-Files
    Confirm-Result ((Get-FileHash "$appDir/SHA256SUMS.txt").Hash -eq $before -and
        (Get-FileHash $exe).Hash -eq $previous) 'Rollback restores the previous package byte for byte'

    $pages.InputPage=[IO.File]::ReadAllText("$root/tests/input.html")
    Set-TestPages @(87)
    Open-TestCanvas
    Wait-Condition 'The previous browser is running on the test desktop' {$pages.Signal('87-ready') -eq 1} 20
    $processId=$lab.Id
    & $updateTool @options
    $lab.TapBody(.5,$true)
    Wait-Condition 'The same running process accepts clicks after replacing its executable' {
        $lab.Id -eq $processId -and $pages.Signal('87-click') -eq 1
    }
    $lab.CloseApp()
    $saved=@(Get-ChildItem -LiteralPath "$scratch/.canvas-backups" -File -Recurse -Filter 'Sable Canvas.exe.bak')
    Confirm-Result ($saved.Count -eq 1 -and (Get-FileHash $saved[0].FullName).Hash -eq $previous) 'Backup matches the original executable'
    Confirm-Files
    Confirm-Result ((Get-FileHash -LiteralPath $exe).Hash -eq $hash) 'The original path now contains the tested release'
    Open-TestCanvas
    Wait-Condition 'Reopening the same path restores the synthetic previous session' {$pages.Signal('87-ready') -eq 2} 20
    $lab.PageEscape(.5)
    Wait-Condition 'The reopened browser handles Escape inside the web modal' {$pages.Signal('87-closed') -eq 1}
    $lab.CloseApp()
    $options.CurrentHash=$hash
    & $updateTool @options
    Confirm-Result (@(Get-ChildItem -LiteralPath "$scratch/.canvas-backups" -File -Recurse -Filter 'complete.txt').Count -eq 1) 'Reinstalling the identical release is a no-op'
    Confirm-Result (@(Get-ChildItem -LiteralPath $regular -Force).Count -eq 1 -and (Get-Content "$regular/sentinel") -eq 'Do not touch') 'Updating preserves the separate classic profile'
}

# One local build. A fresh checkout only produces a kit. Kit.ps1 remembers
# a selected destination only after a successful in-place installation.
[CmdletBinding()]
param([switch]$StageOnly,[string]$InstallRoot,[string]$CurrentHash,[switch]$Remember)
$ErrorActionPreference='Stop'
if($StageOnly -and ($InstallRoot -or $CurrentHash -or $Remember)){throw 'StageOnly cannot install or bind'}
$win=Join-Path (Split-Path $PSScriptRoot) 'Windows'
function Invoke-ReleaseStep([string]$Program,[string[]]$Arguments) {
    & $Program @Arguments
    if($LASTEXITCODE){throw "$Program failed with exit code $LASTEXITCODE"}
}
Push-Location -LiteralPath $win
try {
    . .\Lab.ps1
    Invoke-ReleaseStep cargo @('fmt','--all','--','--check')
    Invoke-ReleaseStep cargo @('clippy','--workspace','--all-targets','--locked','--offline','--','-D','warnings')
    Invoke-ReleaseStep node @('--test','tests/game-audio.cjs','tests/volume.cjs','tests/transfer.cjs')
    Invoke-ReleaseStep cargo @('build','--release','--locked','--offline','-p','sable')
    Invoke-ReleaseStep pwsh @('-NoProfile','-File',"$PSScriptRoot/Stage.ps1")
    $stage=(Get-Content -LiteralPath 'target/candidate.txt' -Raw).Trim()
    if((Split-Path $stage) -ne "$win\target" -or (Split-Path $stage -Leaf) -notmatch '^kit-[a-f0-9]{32}$'){throw 'Unexpected release stage'}
    $runtime=Join-Path $stage 'Sable Canvas/servo'
    if(!(Test-Path -LiteralPath 'target/debug/servo')){
        [void][IO.Directory]::CreateDirectory("$win/target/debug")
        Copy-Item -LiteralPath $runtime -Destination 'target/debug/servo' -Recurse
    }
    foreach($line in Get-Content -LiteralPath "$stage/Sable Canvas/SHA256SUMS.txt"){
        $sha,$rel=$line -split '  ',2
        if($rel.StartsWith('servo/') -and (Get-FileHash -LiteralPath (Join-Path 'target/debug' $rel)).Hash -ne $sha){
            throw "The debug engine differs from the package at $rel"
        }
    }
    Invoke-ReleaseStep pwsh @('-NoProfile','-File','qa/MotionTest.ps1','All')
    foreach($name in 'game','play','panes','incognito','windows','finder','groups','overlay','glass','play-glass'){
        Invoke-ReleaseStep pwsh @('-NoProfile','-File','qa/DesktopTest.ps1','-Scenario',$name,'-Isolated')
    }
    Invoke-ReleaseStep pwsh @('-NoProfile','-File','qa/UseCanvas.ps1')
    & "$PSScriptRoot/Kit.ps1" -StageOnly:$StageOnly -InstallRoot $InstallRoot -CurrentHash $CurrentHash -Remember:$Remember
} finally {
    Pop-Location
}

param([ValidateSet('Unit','Six','Motion','Tabs','Canvas','Address','All')][string]$Group='All')
$ErrorActionPreference='Stop'
Set-Location -LiteralPath (Split-Path $PSScriptRoot)
. .\Lab.ps1
if ($Group -in 'All','Unit') {
    cargo test --workspace --offline --locked *>target\unit-local.log
    $code=$LASTEXITCODE
    Select-String -LiteralPath target\unit-local.log -Pattern 'test result:|FAILED|panicked|error\[' |Select-Object -ExpandProperty Line
    if($code){throw "Unit suite failed $code"}
}
foreach($scenario in 'six','tabs','motion','canvas','address'){
    if($Group -in 'All',$scenario) {
        & .\qa\DesktopTest.ps1 -Scenario $scenario -Isolated
    }
}

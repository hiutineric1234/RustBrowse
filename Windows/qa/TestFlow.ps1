# Run from a new pwsh after loading Lab.ps1. Uses only test-owned text fields.
[CmdletBinding()]
param([switch]$Child)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root
$log = Join-Path $root 'test-results\flow.log'
if ($Child) {
    if ($env:SABLE_FLOW_DESKTOP -ne 'isolated') { throw 'Use the isolated launcher.' }
    cargo test --release --locked --offline --package sable --bin sable -- --exact state::suggest::tests::flow::installed_flow_english --ignored --test-threads=1 --nocapture *> $log
    exit $LASTEXITCODE
}
$settings = Get-ItemProperty -LiteralPath 'HKCU:\Software\CangjieFlow'
if (([int]$settings.Mode -band 1) -eq 0) { throw 'This optional check needs English already active.' }
$keyboard = Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\CangjieFlow'
$env:SABLE_TEST_FLOW_DLL = (Get-Item -LiteralPath (Join-Path $keyboard.InstallLocation 'Flow64.dll')).FullName
$profileDir = Join-Path $root ('target\flow-test-'+[guid]::NewGuid().ToString('N'))
$env:LOCALAPPDATA = Join-Path $profileDir 'Local'
$env:APPDATA = Join-Path $profileDir 'Roaming'
New-Item -ItemType Directory -Force -Path $env:LOCALAPPDATA,$env:APPDATA,"$root\test-results" | Out-Null
Add-Type -Path .\qa\TestDesktop.cs
$desktop = [Sable.Probes.TestDesktop]::new()
try {
    $env:SABLE_FLOW_DESKTOP = 'isolated'
    $code = $desktop.Run((Get-Command pwsh -CommandType Application | Select-Object -First 1).Source,'-NoProfile -NonInteractive -File ".\qa\TestFlow.ps1" -Child',$root)
    Get-Content -LiteralPath $log
    if ($code -ne 0 -or !(Select-String -LiteralPath $log -SimpleMatch 'test result: ok. 1 passed' -Quiet)) {
        throw "Flow integration check failed ($code)"
    }
} finally {
    $desktop.Dispose()
}

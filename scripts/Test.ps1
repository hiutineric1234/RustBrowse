param([string]$ProfilePath)
$ErrorActionPreference='Stop'
if ($ProfilePath) { $ProfilePath=(Resolve-Path -LiteralPath $ProfilePath).Path }
Set-Location (Split-Path $PSScriptRoot)
. ./scripts/Rust.ps1
$env:PATH = "$(Get-Item .tools/cargo/registry/src/*/webview2-com-sys-0.39.1/x64 | Select-Object -First 1 -ExpandProperty FullName);$env:PATH"
if ($ProfilePath) {
    $previous=$env:SABLE_CHECK_PROFILE
    try {
        $env:SABLE_CHECK_PROFILE=$ProfilePath
        cargo test --offline --locked profile_check::read_existing_profile -- --exact --ignored --nocapture
        if ($LASTEXITCODE){throw 'Profile check failed'}
    } finally {
        $env:SABLE_CHECK_PROFILE=$previous
    }
    return
}
cargo test --offline --locked
if ($LASTEXITCODE){throw 'Rust test suite failed'}

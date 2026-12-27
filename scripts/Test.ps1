$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
. ./scripts/Rust.ps1
$env:PATH = "$(Get-Item .tools/cargo/registry/src/*/webview2-com-sys-0.39.1/x64 | Select-Object -First 1 -ExpandProperty FullName);$env:PATH"
cargo test --offline --locked
if ($LASTEXITCODE){throw 'Rust test suite failed'}

# Load a read-only toolchain and keep all writable caches in this workspace.
param([string]$Tools = $env:SABLE_BUILD_TOOLS)
$ErrorActionPreference='Stop'
if(!$Tools){$Tools=Join-Path (Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $PSScriptRoot))) 'window toolbar\Sable\.tools'}
$env:SABLE_BUILD_TOOLS=[IO.Path]::GetFullPath($Tools)
$Tools=$env:SABLE_BUILD_TOOLS
$portable=Join-Path $Tools 'rust'
$rustbin="$portable\lib\rustlib\x86_64-pc-windows-gnu\bin"
if(!(Test-Path -LiteralPath "$portable\bin\cargo.exe")){throw 'Set -Tools to a local Rust/LLVM toolchain.'}
$env:PATH="$portable\bin;$Tools\llvm\bin;$rustbin\self-contained;$rustbin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$Tools\llvm\bin\x86_64-w64-mingw32-gcc.exe"
$env:CC_x86_64_pc_windows_gnu="x86_64-w64-mingw32-clang"
$env:CARGO_HOME="$PSScriptRoot\target\private-cargo"
$env:CARGO_NET_OFFLINE='true'
$env:CARGO_TARGET_DIR="$PSScriptRoot\target"
$env:CARGO_BUILD_JOBS='4'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
$env:TEMP="$PSScriptRoot\target\temp"
$env:TMP=$env:TEMP
New-Item -ItemType Directory -Force -Path $env:TEMP | Out-Null
function Get-SableWindowsMetadata {
    $metadata = cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-gnu | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read locked Windows dependencies' }
    return $metadata
}

function Get-SableWebViewLoader {
    param($Metadata = (Get-SableWindowsMetadata))
    $packages = @($Metadata.packages | Where-Object name -EQ 'webview2-com-sys')
    if ($packages.Count -ne 1) { throw 'Expected one locked WebView2 sys package' }
    $packageRoot = Split-Path -LiteralPath $packages[0].manifest_path
    $loader = Get-Item -LiteralPath (Join-Path $packageRoot 'x64/WebView2Loader.dll')
    $expected = '86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5'
    if ((Get-FileHash -LiteralPath $loader.FullName -Algorithm SHA256).Hash -ne $expected) {
        throw 'WebView2 loader checksum mismatch'
    }
    return $loader
}

param([switch]$Fetch)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$tools = Join-Path $root '.tools'
$portable = Join-Path $tools 'rust'
if ($Fetch) {
    $packages = [ordered]@{
        rustc = 'c6014908d7ac053a3255c2dc84b2e5ca610f025e2e2fde61ee355d207847a790'
        'rust-std' = '5ea6ae34ad54afa4a0c1a754777b1158672b4dba4e6f903f50c8e4d4616b306d'
        'rust-mingw' = 'e7c3d3faa0fe5a80b1b8014e9b27ec1a91af83793c10e0320833164939bd989a'
        cargo = 'df31a4240697a3b3adb281080b880a2077d35de599e3f8810130a07efcae01e3'
        rustfmt = '06fc2dde1b28879d52dd55adeddbf12acff1ea814cfce153a56b43846ec45d3a'
    }
    New-Item -ItemType Directory -Force -Path $portable,"$tools/downloads" | Out-Null
    foreach ($part in $packages.Keys) {
        $filename = "$part-1.101.0-x86_64-pc-windows-gnu.tar.xz"
        $file = "$tools/downloads/$filename"
        if (!(Test-Path -LiteralPath $file)) {
            curl.exe -fsSL --retry 3 "https://static.rust-lang.org/dist/2026-12-24/$filename" -o $file
            if ($LASTEXITCODE) { throw "Download failed for $part" }
        }
        if ((Get-FileHash -LiteralPath $file).Hash -ne $packages[$part]) { throw "Checksum error for $part" }
        tar.exe -xf $file -C $portable --strip-components 2 --exclude '*/manifest.in'
        if ($LASTEXITCODE) { throw "Extraction failed for $part" }
    }
}
if ($Fetch) {
    $archive="$tools/downloads/mingw.zip"
    if (!(Test-Path -LiteralPath $archive)) {
        curl.exe -fsSL --retry 3 "https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-msvcrt-x86_64.zip" -o $archive
    }
    if ((Get-FileHash -LiteralPath $archive).Hash -ne "e390be04258b2d8b18d9c62b4cbdca0e91cc590201f4a3ecf0572a14d5c14278"){throw "LLVM checksum error"}
    New-Item -ItemType Directory -Force -Path "$tools/llvm" | Out-Null
    tar.exe -xf $archive -C "$tools/llvm" --strip-components 1
    if ($LASTEXITCODE) {throw 'LLVM extraction failed'}
    Copy-Item -Path "$portable/lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained/libgcc*.a" -Destination "$tools/llvm/x86_64-w64-mingw32/lib"
}
if (Test-Path -LiteralPath "$portable/bin/rustc.exe") {
    $rustbin = "$portable/lib/rustlib/x86_64-pc-windows-gnu/bin"
    $env:PATH = "$portable/bin;$tools/llvm/bin;$rustbin/self-contained;$rustbin;$env:PATH"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$tools/llvm/bin/x86_64-w64-mingw32-gcc.exe"
    $env:CC_x86_64_pc_windows_gnu = "x86_64-w64-mingw32-clang"
    $env:CARGO_HOME = "$tools/cargo"
}

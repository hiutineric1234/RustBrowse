# Build Sable x64 and bundle the unmodified official Servo distribution.
param([switch]$Fetch,[switch]$Stage)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$download = $Fetch.IsPresent
. ./scripts/Rust.ps1 -Fetch:$download
$zip="$root/.tools/downloads/servo.zip"
if ($download) {
    if (!(Test-Path -LiteralPath $zip)) {
        curl.exe -fsSL --retry 3 'https://github.com/servo/servo/releases/download/v0.9.0/servo-x86_64-windows-msvc.zip' -o $zip
        if ($LASTEXITCODE) {throw 'Servo download failed'}
    }
    cargo fetch --locked --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE) {throw 'Cargo fetch failed'}
}
if (!(Test-Path -LiteralPath $zip)) {throw 'Run scripts/Build.ps1 -Fetch first'}
if ((Get-FileHash -LiteralPath $zip).Hash -ne '138a9150ede0c7a0fd14c0fb2ba51742c02939d1a14600763a4fe58046722c57') {throw 'Servo checksum mismatch'}
cargo build --offline --locked --release
if ($LASTEXITCODE) {throw 'Windows build failed'}
$loader=Get-ChildItem -Path "$env:CARGO_HOME/registry/src/*/webview2-com-sys-0.39.1/x64/WebView2Loader.dll" | Select-Object -First 1
if ((Get-FileHash -LiteralPath $loader.FullName).Hash -ne '86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5') {throw 'WebView2 loader checksum mismatch'}
$bundle=if($Stage){"$root/target/packaging/Sable-Windows"}else{"$root/dist/Sable-Windows"}
New-Item -ItemType Directory -Force -Path $bundle,"$bundle/notices" | Out-Null
tar.exe -xf $zip -C $bundle
if ($LASTEXITCODE) { throw 'Servo extraction failed' }
if (!(Test-Path "$bundle/servo/servoshell.exe")) {throw 'Missing Servo executable'}
if (!(Test-Path "$root/.tools/servo/servoshell.exe")) {
    tar.exe -xf $zip -C "$root/.tools"
    if ($LASTEXITCODE) {throw 'Debug runtime extraction failed'}
}
Copy-Item -LiteralPath "$root/assets/sable-dark.css" -Destination "$root/.tools/servo"
Copy-Item -LiteralPath "$root/assets/sable-dark.css" -Destination "$bundle/servo"
Copy-Item -LiteralPath "$root/target/release/sable.exe" -Destination "$bundle/Sable.exe" -Force
if(!(Test-Path -LiteralPath "$bundle/WebView2Loader.dll") -or (Get-FileHash -LiteralPath "$bundle/WebView2Loader.dll").Hash -ne (Get-FileHash -LiteralPath $loader.FullName).Hash){
    Copy-Item -LiteralPath $loader.FullName -Destination $bundle -Force
}
Copy-Item -LiteralPath "$root/Getting Started.txt","$root/Transfer guide.html" -Destination $bundle
Copy-Item -LiteralPath "$root/THIRD-PARTY.md" -Destination $bundle
Copy-Item -LiteralPath "$root/third-party/Microsoft-WebView2.txt","$root/third-party/webview2-rs.txt","$root/third-party/Apache-2.0.txt" -Destination "$bundle/notices"
$transfer=@('manifest.json','collect.js','open.js','transfer.html','transfer.css','transfer.js')
New-Item -ItemType Directory -Force -Path "$bundle/Sable Transfer" | Out-Null
foreach ($asset in $transfer) {
    Copy-Item -LiteralPath "$root/transfer/$asset" -Destination "$bundle/Sable Transfer"
}
# Build a license inventory from the locked, locally cached package sources.
$metadata = cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-gnu | ConvertFrom-Json
if ($LASTEXITCODE) {throw 'Cannot read Rust dependency information'}
$notices=[System.Text.StringBuilder]::new()
$licenseTexts=@{}
foreach ($pkg in ($metadata.packages | Where-Object name -NE 'sable' | Sort-Object name,version)) {
    $dir=Split-Path $pkg.manifest_path
    $null=$notices.AppendLine("$($pkg.name) $($pkg.version)    $($pkg.license)    $($pkg.repository)")
    foreach ($f in (Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(LICEN[CS]E|COPYRIGHT|NOTICE|COPYING)')) {
        $hash=(Get-FileHash -LiteralPath $f.FullName).Hash
        if (!$licenseTexts.ContainsKey($hash)) {$licenseTexts[$hash]=@{content=[IO.File]::ReadAllText($f.FullName);packages=@()}}
        $licenseTexts[$hash].packages+="$($pkg.name) $($pkg.version) $($f.Name)"
    }
}
foreach ($key in ($licenseTexts.Keys | Sort-Object)){
    $null=$notices.AppendLine().AppendLine('--------------------------------------------------')
    $null=$notices.AppendLine(($licenseTexts[$key].packages -join ', ')).AppendLine().AppendLine($licenseTexts[$key].content)
}
[IO.File]::WriteAllText("$bundle/notices/Rust-packages.txt",$notices.ToString())
# Only package our known build outputs and the exact paths in the verified archive.
# Never include user profiles or other files that may have been placed in dist.
$files=@('Sable.exe','Transfer guide.html','WebView2Loader.dll','Getting Started.txt','THIRD-PARTY.md','notices/Microsoft-WebView2.txt','notices/webview2-rs.txt','notices/Apache-2.0.txt','notices/Rust-packages.txt','servo/sable-dark.css')
$files+=@($transfer | ForEach-Object {"Sable Transfer/$_"})
$upstream=[IO.Compression.ZipFile]::OpenRead($zip)
try {
    $files+=@($upstream.Entries | Where-Object { $_.Name -and $_.FullName.StartsWith('servo/') } | ForEach-Object FullName)
} finally { $upstream.Dispose() }
$final=if($Stage){"$root/target/packaging/Sable-Windows-x64.zip"}else{"$root/dist/Sable-Windows-x64.zip"}
$stream=[IO.File]::Create("$final.build")
try {
    $output=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create,$true)
    try {
        foreach($path in $files) {
            $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($output,"$bundle/$path","Sable-Windows/$path",[IO.Compression.CompressionLevel]::Optimal)
        }
    } finally { $output.Dispose() }
} finally { $stream.Dispose() }
[IO.File]::Move("$final.build",$final,$true)
Get-Item "$bundle/Sable.exe",$final | Format-Table Name,Length
Get-FileHash -LiteralPath $final | Format-List Hash

# Stage a fresh, isolated Windows folder. Take only pinned runtime files from
# an existing offline package. No profiles or original app binary are copied.
param([string]$RuntimeArchive=$env:SABLE_RUNTIME_ZIP)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$win=Join-Path $root 'Windows'
Set-Location -LiteralPath $win
. .\Lab.ps1
if(!$RuntimeArchive){$RuntimeArchive=Join-Path (Split-Path (Split-Path $root)) 'window toolbar/Sable/dist/Sable-Windows-x64.zip'}
if((Get-FileHash -LiteralPath $RuntimeArchive).Hash -ne '9C1E5F7DE34C5A17A5DB20AD7355E179EB9DF71DB40341B9FFD97739F5595E8A'){throw 'Expected the pinned v0.6.5 runtime archive'}
$build=Get-Item -LiteralPath "$win/target/release/sable.exe"
$meta=Get-SableWindowsMetadata
$version=($meta.packages | Where-Object { $_.name -eq 'sable' -and !$_.source }).version
if($build.VersionInfo.ProductVersion -ne $version -or $version -notmatch '^\d+\.\d+\.\d+\+canvas\.\d+$' -or $build.VersionInfo.ProductName -ne 'Sable Canvas'){throw 'Build the matching Canvas release target first'}
$stage=Join-Path $win ('target/kit-'+[guid]::NewGuid().ToString('N'))
$app=Join-Path $stage 'Sable Canvas'
New-Item -ItemType Directory -Path "$app/notices/source" -Force|Out-Null
$zip=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $RuntimeArchive).Path)
try{
    foreach($entry in $zip.Entries){
        if(!$entry.Name -or $entry.FullName -notmatch '^Sable-Windows/(servo/.*|Sable Transfer/.*|Transfer guide\.html|notices/(Microsoft-WebView2|webview2-rs|Apache-2\.0|Rust-packages)\.txt)$'){continue}
        $to=[IO.Path]::GetFullPath((Join-Path $app $Matches[1]))
        if(!$to.StartsWith($app+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Invalid path'}
        New-Item -ItemType Directory -Path (Split-Path $to) -Force|Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$to,$false)
    }
}finally{$zip.Dispose()}
if(!(Test-Path -LiteralPath "$app/servo/servoshell.exe") -or !(Test-Path -LiteralPath "$app/servo/resources/resource_protocol/license.html.gz")){throw 'Incomplete Servo runtime'}
Copy-Item -LiteralPath $build.FullName -Destination "$app/Sable Canvas.exe"
Copy-Item -LiteralPath (Get-SableWebViewLoader $meta).FullName -Destination $app
foreach($file in Get-ChildItem -LiteralPath 'transfer' -File) {
    $shipped=Join-Path "$app/Sable Transfer" $file.Name
    if((Get-FileHash -LiteralPath $file.FullName).Hash -ne (Get-FileHash -LiteralPath $shipped).Hash){throw "Transfer source differs from runtime: $($file.Name)"}
}
Copy-Item -LiteralPath 'assets/sable-dark.css' -Destination "$app/servo/sable-dark.css" -Force
Copy-Item -LiteralPath 'qa/Start-Here.txt' -Destination "$app/README.txt"
Copy-Item -LiteralPath 'Cargo.lock' -Destination "$app/notices"
$notes=(Get-Content THIRD-PARTY.md -Raw) -split '## Android' | Select-Object -First 1
$notes.Trim().Replace('Both clips are stored in '+[char]96+'assets/sounds'+[char]96+'.','')| Set-Content -LiteralPath "$app/THIRD-PARTY.md" -Encoding utf8NoBOM
$locks=@{}
foreach($section in ((Get-Content Cargo.lock -Raw) -split '\[\[package\]\]')){
    if($section -match '(?ms)^\s*name = "([^"]+)"\s+version = "([^"]+)"\s+source = "[^"]+"\s+checksum = "([0-9a-f]{64})"'){
        $locks[($Matches[1]+'-'+$Matches[2])]=$Matches[3]
    }
}
foreach($crate in @($meta.packages|Where-Object {$_.source -like 'registry*' -and $_.license -eq 'MPL-2.0'})){
    $key="$($crate.name)-$($crate.version)"
    $archive=Get-ChildItem -Path "target/private-cargo/registry/cache/*/$key.crate" -File | Select-Object -First 1
    if(!$archive -or (Get-FileHash -LiteralPath $archive.FullName).Hash -ne $locks[$key]){throw "Missing or mismatched source $key"}
    Copy-Item -LiteralPath $archive.FullName -Destination "$app/notices/source"
}
$payload=@(Get-ChildItem -LiteralPath $app -File -Recurse|Sort-Object FullName)
$lines=foreach($f in $payload){
    $rel=[IO.Path]::GetRelativePath($app,$f.FullName).Replace('\','/')
    if($rel -match '(^|/)(?:test-results|WebView2|target|Session\.json|Preferences\.json|Library\.json|AddressHistory\.json|Imported\.json|profile-.*|pairing.*)(?:/|$)|\.(db|sqlite|log|tmp|p12|jks|apk|lnk)$'){throw "Unexpected artifact $rel"}
    "$((Get-FileHash -LiteralPath $f.FullName).Hash.ToLowerInvariant())  $rel"
}
$lines|Set-Content -LiteralPath "$app/SHA256SUMS.txt" -Encoding ascii
$stage|Set-Content -LiteralPath "$win/target/candidate.txt"
"Staged $($payload.Count) files in $stage"

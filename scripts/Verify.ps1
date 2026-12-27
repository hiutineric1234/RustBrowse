# Compare the portable ZIP against the built files and inspect the signed APK.
param([switch]$Stage, [switch]$WindowsOnly)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$bundle=if($Stage){'target/packaging'}else{'dist'}
$zipPath=Join-Path $bundle 'Sable-Windows-x64.zip'
$apkPath=if($Stage){'target/mobile/staged/Sable-Android.apk'}else{'dist/Sable-Android.apk'}
$archive=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $zipPath).Path)
try{
  foreach($file in @('Sable.exe','Transfer guide.html','Sable Transfer/manifest.json','WebView2Loader.dll','servo/servoshell.exe','Getting Started.txt','notices/Rust-packages.txt')){
      if(!$archive.GetEntry("Sable-Windows/$file")){throw "Missing $file"}
  }
  $paths=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
  foreach($entry in $archive.Entries){
      if(!$paths.Add($entry.FullName)){throw "Duplicate ZIP path $($entry.FullName)"}
      if($entry.FullName -match '(?i)(Sable Play\.exe|\\|:|/\.git/|/test-results/)'){throw "Unexpected file $($entry.FullName)"}
      if($entry.FullName -match '(?i)(\.\.|local-password|\.jks|\.keystore|Session.json|Library.json|Preferences.json|History.json|Imported.json|WebView2/|\.pfx)' -or !$entry.FullName.StartsWith('Sable-Windows/')){throw "Invalid path $($entry.FullName)"}
      $s=$entry.Open()
      try{$hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($s))}finally{$s.Dispose()}
      if($hash -ne (Get-FileHash -LiteralPath "$bundle/$($entry.FullName)").Hash){throw "Mismatch $($entry.FullName)"}
  }
  "Verified $($archive.Entries.Count) ZIP entries"
}finally{$archive.Dispose()}
if($WindowsOnly){
    $line = (Get-FileHash -LiteralPath $zipPath).Hash.ToLower() + '  Sable-Windows-x64.zip'
    $line | Set-Content -Encoding ascii -LiteralPath "$zipPath.sha256"
    $line
    return
}
$java=if ($env:JAVA_HOME) {$env:JAVA_HOME} else {"$env:ProgramFiles/Android/Android Studio/jbr"}
$sdk=if ($env:ANDROID_HOME) {$env:ANDROID_HOME} else {"$HOME/AppData/Local/Android/Sdk"}
$bt=(Get-ChildItem -Directory -LiteralPath "$sdk/build-tools" | Where-Object Name -Like '36*' | Sort-Object Name -Descending | Select-Object -First 1).FullName
$artifacts = @($zipPath, $apkPath)
$sidecar = "$apkPath.idsig"
$hasSidecar = Test-Path -LiteralPath $sidecar -PathType Leaf
if ($Stage -and !$hasSidecar) {
    throw 'Missing Android stage. Run scripts/Android.ps1 -Stage or use -WindowsOnly.'
}
$verifyArgs = @('verify', '--verbose')
if ($hasSidecar) {
    $verifyArgs += @('--v4-signature-file', $sidecar)
    $artifacts += $sidecar
}
$signature=& "$java/bin/java.exe" -jar "$bt/lib/apksigner.jar" @verifyArgs $apkPath
$signature
if ($LASTEXITCODE -or !($signature -match 'Verified using v2 .*true') -or
    !($signature -match 'Verified using v3 .*true') -or
    ($hasSidecar -and !($signature -match 'Verified using v4 .*true'))) {
    throw 'APK signature verification failed'
}
$manifest=& "$bt/aapt.exe" dump xmltree $apkPath AndroidManifest.xml
if($LASTEXITCODE -or ($manifest -match 'Probe|debuggable') -or !($manifest -match 'BrowserActivity')){throw 'APK test leaked or missing browser'}
$manifest | Select-String 'BrowserActivity|ImportActivity|ScanActivity'
$android=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $apkPath).Path)
try {
    if($android.GetEntry('assets/transfer-sample.json') -or !$android.GetEntry('assets/volume.js')){
        throw 'Unexpected Android assets'
    }
    $dex=@($android.Entries | Where-Object FullName -Match '^classes\d*\.dex$')
    if(!$dex.Count){throw 'Missing code in APK'}
    foreach ($compiled in $dex) {
        $reader=[IO.StreamReader]::new($compiled.Open(), [Text.Encoding]::Latin1)
        try { $content=$reader.ReadToEnd() } finally { $reader.Dispose() }
        if($content -match 'Lapp/sable/companion/(Popup)?Probe[;$]'){
            throw 'Test classes leaked into signed APK'
        }
    }
} finally { $android.Dispose() }
$checksums=Join-Path $bundle 'SHA256SUMS.txt'
Get-FileHash -LiteralPath $artifacts | ForEach-Object { "$($_.Hash.ToLower())  $([IO.Path]::GetFileName($_.Path))" } | Set-Content -Encoding ascii -LiteralPath $checksums
Get-Content -LiteralPath $checksums

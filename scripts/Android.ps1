param([switch]$Fetch,[switch]$TestBuild,[switch]$Stage)
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
$root=$PWD.Path
$java=if ($env:JAVA_HOME) {$env:JAVA_HOME} else {"$env:ProgramFiles/Android/Android Studio/jbr"}
$sdk=if ($env:ANDROID_HOME) {$env:ANDROID_HOME} else {"$HOME/AppData/Local/Android/Sdk"}
$env:JAVA_HOME=$java
$env:PATH="$java/bin;$env:PATH"
$bt=(Get-ChildItem -Directory -LiteralPath "$sdk/build-tools" | Where-Object Name -Like '36*' | Sort-Object Name -Descending | Select-Object -First 1).FullName
$platform=(Get-ChildItem -Directory -LiteralPath "$sdk/platforms" | Where-Object Name -Like 'android-36*' | Sort-Object Name -Descending | Select-Object -First 1).FullName
$android="$platform/android.jar"
if(!(Test-Path -LiteralPath $android) -or !(Test-Path -LiteralPath "$java/bin/javac.exe")) { throw "Install API 36, build-tools 36.x and a recent JDK" }
$zxing="$root/.tools/downloads/zxing.jar"
$mobile="$root/target/mobile"
# -Stage exercises the same publisher without replacing either normal output.
$dest=if($Stage){"$mobile/staged"}elseif($TestBuild){$mobile}else{"$root/dist"}
$apk=if($TestBuild){"$dest/Sable-Test.apk"}else{"$dest/Sable-Android.apk"}
New-Item -ItemType Directory -Force -Path $mobile | Out-Null
# One staging tree per build keeps retired classes, test code and assets out of the APK.
$stageName="stage-$([Guid]::NewGuid().ToString('N'))"
$out=(New-Item -ItemType Directory -Path (Join-Path $mobile $stageName)).FullName
try {
$app="$root/android/app/src/main"
$keys="$root/.tools/signing"
New-Item -ItemType Directory -Force -Path "$out/classes","$out/gen","$out/dex",$keys,$dest,"$root/.tools/downloads" | Out-Null
if ($Fetch -and !(Test-Path -LiteralPath $zxing)){
    curl.exe -fsSL --retry 3 'https://repo.maven.apache.org/maven2/com/google/zxing/core/3.5.3/core-3.5.3.jar' -o $zxing
}
if((Get-FileHash -LiteralPath $zxing).Hash -ne '8D8064C1636FDAEF7189DD9055C7D59950A8940A12F2293956446EC3C109FD82'){throw 'ZXing checksum error'}
function Assert-SableAndroidStep([string]$step) { if($LASTEXITCODE -ne 0){throw "Android step failed - $step"} }
function Assert-SableAndroidPair([string]$path) {
    if (!(Test-Path -LiteralPath "$path.idsig" -PathType Leaf)) { throw "Missing $path.idsig" }
    $report = & "$java/bin/java.exe" -jar "$bt/lib/apksigner.jar" verify --verbose --v4-signature-file "$path.idsig" $path
    Assert-SableAndroidStep Verify
    # apksigner can exit zero when the APK verifies but the sidecar does not.
    foreach ($scheme in 'v2','v3','v4') {
        if (!($report -match "^Verified using $scheme scheme .*: true\s*$")) {
            throw "Android $scheme signature verification failed for $path"
        }
    }
    $report
}
function Publish-SableAndroidPair([string]$signed,[string]$destination,[string]$previous) {
    Assert-SableAndroidPair $signed | Out-Null
    $lock = [IO.FileStream]::new("$destination.publish.lock", [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None, 4096, [IO.FileOptions]::DeleteOnClose)
    try {
        # Withdraw the old sidecar first and expose the new one last. Keep the
        # previous files outside the disposable build tree until both verify.
        $steps = @(
            if ([IO.File]::Exists("$destination.idsig")) { @{ From="$destination.idsig"; To="$previous.idsig" } }
            if ([IO.File]::Exists($destination)) { @{ From=$destination; To=$previous } }
            @{ From=$signed; To=$destination }
            @{ From="$signed.idsig"; To="$destination.idsig" }
        )
        $undo = [Collections.Generic.Stack[object]]::new()
        try {
            foreach ($step in $steps) {
                [IO.File]::Move($step.From, $step.To)
                $undo.Push($step)
            }
            Assert-SableAndroidPair $destination
        } catch {
            $failure = $_
            try {
                while ($undo.Count) {
                    $step = $undo.Pop()
                    [IO.File]::Move($step.To, $step.From)
                }
            } catch {
                throw "Publish failed ($failure). Rollback failed ($_). Check $previous and $previous.idsig."
            }
            throw
        }
        foreach ($backup in $previous,"$previous.idsig") {
            if ([IO.File]::Exists($backup)) { Remove-Item -LiteralPath $backup -ErrorAction Continue }
        }
    } finally { $lock.Dispose() }
}
& "$bt/aapt2.exe" compile --dir "$app/res" -o "$out/res.zip"
Assert-SableAndroidStep Compile
$manifest="$app/AndroidManifest.xml"
$assets=if($TestBuild){"$out/test-assets"}else{"$out/release-assets"}
New-Item -ItemType Directory -Path $assets -Force | Out-Null
Copy-Item -LiteralPath "$root/third-party/Apache-2.0.txt" -Destination "$assets/ZXing-Apache-2.0.txt"
Copy-Item -LiteralPath "$root/assets/audio/volume.js" -Destination "$assets/volume.js"
if($TestBuild) {
    Copy-Item -LiteralPath "$root/tests/transfer-sample.json" -Destination $assets
    $manifest="$out/test-manifest.xml"
    (Get-Content -Raw "$app/AndroidManifest.xml").Replace('<application ','<application android:debuggable="true" ').Replace('</application>','<activity android:name=".Probe" android:exported="true"/><activity android:name=".PopupProbe" android:exported="true"/></application>') | Set-Content $manifest
}
& "$bt/aapt2.exe" link -I $android -A $assets -o "$out/base.apk" --java "$out/gen" --manifest $manifest "$out/res.zip"
Assert-SableAndroidStep Link
$files=Get-ChildItem -Path "$app/java","$out/gen" -Recurse -Filter '*.java' | Select-Object -ExpandProperty FullName
if($TestBuild){$files+=@("$root/tests/Probe.java","$root/tests/PopupProbe.java")}
$classes=if($TestBuild){"$out/probe-classes"}else{"$out/classes"}
New-Item -ItemType Directory -Path $classes -Force | Out-Null
& "$java/bin/javac.exe" -encoding UTF-8 -source 8 -target 8 -Xlint:-options -bootclasspath $android -classpath "$zxing;$bt/core-lambda-stubs.jar" -d $classes @files
Assert-SableAndroidStep Java
& "$java/bin/jar.exe" "-J-Djava.io.tmpdir=$out" cf "$out/app.jar" -C $classes .
Assert-SableAndroidStep Jar
& "$java/bin/java.exe" -cp "$bt/lib/d8.jar" com.android.tools.r8.D8 --min-api 26 --release --lib $android --output "$out/dex" "$out/app.jar" $zxing
Assert-SableAndroidStep Dex
& "$java/bin/jar.exe" "-J-Djava.io.tmpdir=$out" uf "$out/base.apk" -C "$out/dex" classes.dex
Assert-SableAndroidStep Pack
& "$bt/zipalign.exe" -f -p 4 "$out/base.apk" "$out/aligned.apk"
Assert-SableAndroidStep Align
$store="$keys/sable.jks"
if(!(Test-Path -LiteralPath $store)){
    $bytes=[byte[]]::new(32)
    [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
    [Convert]::ToBase64String($bytes) | Set-Content -LiteralPath "$keys/local-password" -NoNewline
    & "$java/bin/keytool.exe" -genkeypair -noprompt -keystore $store -alias sable -dname 'CN=Sable Local Build' -keyalg RSA -keysize 3072 -validity 10000 -storepass:file "$keys/local-password" -keypass:file "$keys/local-password"
    Assert-SableAndroidStep Key
}
& "$java/bin/java.exe" -jar "$bt/lib/apksigner.jar" sign --ks $store --ks-key-alias sable --ks-pass "file:$keys/local-password" --v2-signing-enabled true --v3-signing-enabled true --v4-signing-enabled true --out "$out/signed.apk" "$out/aligned.apk"
Assert-SableAndroidStep Sign
& "$bt/aapt.exe" dump badging "$out/signed.apk" | Select-String "package:|sdkVersion|launchable-activity|uses-permission"
Assert-SableAndroidStep Badging
Publish-SableAndroidPair "$out/signed.apk" $apk "$out.previous.apk"
Get-Item -LiteralPath $apk,"$apk.idsig" | Format-Table Name,Length
} finally {
    $stageDir = Get-Item -LiteralPath $out -Force
    $parent = (Resolve-Path -LiteralPath $mobile).Path
    if ($stageDir.Parent.FullName -eq $parent -and $stageDir.Name -eq $stageName -and
        -not ($stageDir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        Remove-Item -LiteralPath $stageDir.FullName -Force -Recurse
    }
}

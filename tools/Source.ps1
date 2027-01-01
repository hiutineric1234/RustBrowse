# Archive only reviewed source categories. Include no browser or device data.
param([string]$OutputDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
if(!$OutputDirectory){$OutputDirectory=$root}
$target=Join-Path $OutputDirectory 'Sable-Canvas-Source.zip'
$stage=Join-Path $root ('Windows/target/src-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage -Force|Out-Null
$files=@('README.md','BUILD.md','QA.md','.gitattributes','.gitignore','Windows/.gitignore','Windows/THIRD-PARTY.md','Windows/Cargo.toml','Windows/Cargo.lock','Windows/Lab.ps1','Windows/build.rs',
 'Windows/qa/CanvasDesktop.cs','Windows/qa/TestDesktop.cs','Windows/qa/Start-Here.txt','Windows/qa/UseCanvas.ps1','Windows/qa/StackTest.ps1','Windows/qa/DesktopTest.ps1','Windows/qa/MotionTest.ps1','Windows/qa/TestFlow.ps1',
 'Windows/qa/UpdateTest.ps1','tools/Kit.ps1','tools/Update.ps1','tools/Release.ps1','tools/Stage.ps1','tools/Source.ps1')
$groups=@{'src'=@('.rs');'crates'=@('.toml','.rs');'assets'=@('.manifest','.css','.wav','.js');'tests'=@('.html','.json','.cjs','.java');'third-party'=@('.txt');'transfer'=@('.js','.html','.css','.json')}
foreach($dir in $groups.Keys){
    foreach($file in (Get-ChildItem -LiteralPath "$root/Windows/$dir" -File -Recurse -Force)){
        $path=[IO.Path]::GetRelativePath($root,$file.FullName).Replace('\','/')
        if($file.Extension -notin $groups[$dir] -or $path -match '(^|/)(target|\.git|node_modules|\.idea|\.vs|test-results)(/|$)'){continue}
        $files+=$path
    }
}
$archive=Join-Path $stage 'src.zip'
$zip=[IO.Compression.ZipFile]::Open($archive,[IO.Compression.ZipArchiveMode]::Create)
$checks=@{}
try{
    foreach($rel in ($files|Sort-Object)){
        $item=Get-Item -LiteralPath (Join-Path $root $rel) -Force
        if(($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $item.Length -gt 2MB){throw "Unexpected file $rel"}
        if($item.Extension -ne '.wav'){
            $s=[IO.File]::ReadAllText($item.FullName)
            if($s -match '-----BEGIN [A-Z ]*PRIVATE KEY-----|[A-Z]:[\\/]Users[\\/][^\\/\s]+[\\/]|drive\.google\.com/(drive|file)/'){throw "Review before packaging $rel"}
            if($item.Extension -eq '.ps1'){
                $errors=$null;$tokens=$null
                [void][System.Management.Automation.Language.Parser]::ParseInput($s,[ref]$tokens,[ref]$errors)
                if($errors.Count){throw "Parse errors in $rel"}
            }
        }
        $name="Sable-Canvas/$rel"
        if($checks.ContainsKey($name)){throw "Duplicate input $rel"}
        $checks[$name]=(Get-FileHash -LiteralPath $item.FullName).Hash
        $null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$item.FullName,$name,[IO.Compression.CompressionLevel]::Optimal)
    }
}finally{$zip.Dispose()}
$zip=[IO.Compression.ZipFile]::OpenRead($archive)
try{
    foreach($entry in $zip.Entries){
        $stream=$entry.Open()
        try{$actual=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))}finally{$stream.Dispose()}
        if($actual -ne $checks[$entry.FullName]){throw "Source mismatch $($entry.FullName)"}
        $checks.Remove($entry.FullName)
    }
    if($checks.Count){throw 'Incomplete source archive'}
}finally{$zip.Dispose()}
Copy-Item -LiteralPath $archive -Destination $target -Force
if((Get-FileHash $archive).Hash -ne (Get-FileHash $target).Hash){throw 'Copy check failed'}
"PASS $($files.Count) source inputs"

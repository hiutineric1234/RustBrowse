# Test the real extension APIs against an isolated, headless browser with a fresh
# user-data-dir. Never point the collector at the user's installed profile.
param([string]$Browser="$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe")
$ErrorActionPreference='Stop'
Set-Location (Split-Path $PSScriptRoot)
if (!(Test-Path -LiteralPath $Browser)) {throw 'Pass a Chromium build with support for loading unpacked extensions.'}
$dir=Join-Path $PWD ("test-results/transfer-"+[Guid]::NewGuid().ToString('N'))
$ext=Join-Path $dir 'extension'
$profile=Join-Path $dir 'profile'
New-Item -ItemType Directory -Path $ext,$profile -Force | Out-Null
$manifest=Get-Content transfer/manifest.json -Raw | ConvertFrom-Json

$manifest | Add-Member -NotePropertyName permissions -NotePropertyValue $manifest.optional_permissions
$manifest.PSObject.Properties.Remove('optional_permissions')
$manifest | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$ext/manifest.json" -Encoding utf8NoBOM
Copy-Item -Path transfer/*.js,transfer/*.html,transfer/*.css -Destination $ext
$server=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
$server.Start()
$port=$server.LocalEndpoint.Port
$testSource=@'
importScripts('collect.js');
chrome.runtime.onInstalled.addListener(async () => {
  const origin='http://127.0.0.1:TEST_PORT';
  const url=origin+'/example';
  let status='fail';
  try {
    await chrome.bookmarks.create({url,title:'Synthetic bookmark'});
    await chrome.history.addUrl({url});
    const tab=await chrome.tabs.create({url});
    const groupId=await chrome.tabs.group({tabIds:[tab.id]});
    await chrome.tabGroups.update(groupId,{title:'Synthetic group'});
    await new Promise(r=>setTimeout(r,1100));
    const result=await SableTransfer.collect(chrome,Object.keys(SableTransfer.scopes));
    const fixture=result.data.items.filter(r=>r.url===url);
    const ok=fixture.some(r=>r.kind==='bookmark'&&r.title==='Synthetic bookmark') &&
      fixture.some(r=>r.kind==='history') &&
      fixture.some(r=>r.kind==='open'&&r.group.endsWith('Synthetic group'));
    status=ok?'pass':'missing';
  } catch { status='error'; }
  // Report only a fixed status to the local test. No address or title leaves the extension.
  await chrome.tabs.create({url:origin+'/'+status});
});
'@
$testSource.Replace('TEST_PORT',[string]$port) | Set-Content "$ext/open.js" -Encoding utf8NoBOM
$argsList=@('--headless=new','--disable-sync','--disable-background-networking','--no-first-run','--no-default-browser-check',
    "--user-data-dir=""$profile""","--load-extension=""$ext""","--disable-extensions-except=""$ext""",'about:blank')
$p=$null
try {
    $p=Start-Process -FilePath $Browser -ArgumentList $argsList -PassThru -WindowStyle Hidden -RedirectStandardOutput "$dir/console.txt" -RedirectStandardError "$dir/browser.log"
    $deadline=[DateTime]::UtcNow.AddSeconds(30)
    $status='timeout'
    while([DateTime]::UtcNow -lt $deadline -and !$p.HasExited){
        if(!$server.Pending()){Start-Sleep -Milliseconds 50;continue}
        $client=$server.AcceptTcpClient()
        try{
            $io=$client.GetStream()
            $io.ReadTimeout=500
            $request=[IO.StreamReader]::new($io).ReadLine()
            if(!$request){continue}
            $response=@('HTTP/1.1 200 OK','Content-Type: text/plain','Content-Length: 2','Connection: close','','OK') -join [Environment]::NewLine
            $bytes=[Text.Encoding]::ASCII.GetBytes($response)
            $io.Write($bytes,0,$bytes.Length)
            if($request -match '^GET /(pass|missing|fail|error) '){$status=$Matches[1];break}
        }catch [IO.IOException]{}finally{$client.Dispose()}
    }
    if ($status -ne 'pass'){Get-Content "$dir/browser.log" -Tail 5;throw "Browser extension test did not pass ($status)"}
    'PASS Chromium APIs for bookmarks, tab groups and history in an isolated profile'
} finally {
    $server.Stop()
    if ($null -ne $p -and !$p.HasExited){$p.Kill($true);$null=$p.WaitForExit(5000)}
}

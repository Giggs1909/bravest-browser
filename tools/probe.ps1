$l = New-Object System.Net.HttpListener
$l.Prefixes.Add("http://127.0.0.1:8792/")
$l.Start()
while ($l.IsListening) {
  try { $c = $l.GetContext() } catch { break }
  $r = $c.Response
  $p = $c.Request.Url.AbsolutePath
  if ($p -eq "/shot") {
    $html = '<html><body style="background:#0b3d91;color:#ffe08a;font:40px sans-serif"><h1>SCREENSHOT PAGE</h1><p>Content below the chrome strip</p><p id="x">0</p><script>let n=0;setInterval(()=>{n++;document.getElementById("x").textContent=n;},250);setTimeout(()=>{document.title="B"+JSON.stringify({cmd:"screenshot"});},1500);</script></body></html>'
  } elseif ($p -eq "/ts") {
    $html = '<html><body style="background:#222;color:#eee;font:28px sans-serif"><h1>Tab Search Test Page</h1><script>setTimeout(()=>{document.title="B"+JSON.stringify({cmd:"tab_search"});},1500);</script></body></html>'
  } elseif ($p -eq "/omni") {
    $html = '<html><body style="background:#1b2838;color:#eee;font:28px sans-serif"><h1>Omnibox Test Page</h1><p>Seeded history drives the dropdown.</p><script>setTimeout(()=>{document.title="B"+JSON.stringify({cmd:"focus_omnibox",q:"shot"});},1500);</script></body></html>'
  } elseif ($p -eq "/hit") {
    $script:hits = 1 + [int]$script:hits
    $k = $c.Request.QueryString['k']
    if ($k -eq 'z') { $k = 'probe' }
    $hf = Join-Path $env:TEMP ("bravest-hit-" + ($k -replace '[^a-z0-9]', '_') + ".txt")
    Add-Content -Path $hf -Value ((Get-Date -Format 'HH:mm:ss.fff') + " " + $c.Request.RawUrl)
    $n = @(Get-Content $hf).Count
    $html = '<html><body style="background:#143c14;color:#efe;font:40px sans-serif"><h1>HIT ' + $k + ' #' + $n + '</h1></body></html>'
  } elseif ($p -eq "/cosm") {
    $html = '<html><head><style>body{margin:0;background:#101010;color:#eee;font:26px sans-serif;padding:24px}.ad{background:#d81b1b;color:#fff;font:30px sans-serif;padding:16px;margin:10px 0;border:3px solid #fff}.ok{background:#1b6b2a;color:#fff;font:30px sans-serif;padding:16px;margin:10px 0;border:3px solid #fff}</style></head><body><h1>COSMETIC SHIELDS TEST</h1><div class="ad ad-banner">AD-BANNER (hide)</div><div class="ad ad-container">AD-CONTAINER (hide)</div><div class="ad sponsored-content">SPONSORED (hide)</div><div class="ad ad-slot-x">AD-SLOT-X (hide)</div><div class="ad" data-ad="1">DATA-AD (hide)</div><div class="ad" aria-label="Sponsored">ARIA-SPONSORED (hide)</div><div class="ok" id="normal">NORMAL-CONTENT (stay)</div><script>setTimeout(()=>{const d=document.createElement("div");d.className="ad ad-wrapper";d.textContent="LATE-AD-WRAPPER (hide)";document.body.appendChild(d);const n=document.createElement("div");n.className="ok late-normal";n.textContent="LATE-NORMAL (stay)";document.body.appendChild(n);},900);setTimeout(()=>{document.title="B"+JSON.stringify({cmd:"toggle_shields",n:1});},3500);setTimeout(()=>{document.title="B"+JSON.stringify({cmd:"toggle_shields",n:2});},7000);fetch("https://doubleclick.net/pixel.gif").catch(()=>{});</script></body></html>'
  } elseif ($p -eq "/cmd") {
    $j = $c.Request.QueryString['j']
    if (-not $j) { $j = '{"cmd":"sync"}' }
    $lit = ConvertTo-Json $j -Compress
    $d = $c.Request.QueryString['d']
    if (-not $d) { $d = 1700 }
    $html = '<html><body style="background:#222;color:#eee;font:28px sans-serif"><h1>CMD PAGE</h1><code id="c"></code><script>document.getElementById("c").textContent=' + $lit + ';setTimeout(()=>{document.title=''B''+' + $lit + ';},' + $d + ');</script></body></html>'
  } elseif ($p -eq "/page") {
    $html = '<html><head><script>window.__early=("adsEnabled" in window)?String(window.adsEnabled):"missing";</script></head><body style="background:#1c1c1c;color:#eee;font:28px sans-serif"><h1>SCRIPTLET TEST</h1><p id="out">waiting</p><div class="probe-ad" data-ad="1">PROBE-AD</div><script>setTimeout(function(){var early=window.__early;var now=("adsEnabled" in window)?String(window.adsEnabled):"missing";var da=document.querySelector(".probe-ad");var attr=da?da.getAttribute("data-ad"):"gone";document.getElementById("out").textContent="early="+early+" now="+now+" data-ad="+attr;fetch("/hit?k=scriptlet&v="+encodeURIComponent(early+"|"+now+"|"+attr)).catch(function(){});},900);</script></body></html>'
  } elseif ($p -eq "/redir") {
    $html = '<html><body style="background:#222;color:#eee;font:28px sans-serif"><h1>REDIRECT TEST</h1><p id="out">waiting</p><script>function report(v){setTimeout(function(){fetch("/hit?k=redir&v="+encodeURIComponent(v)).catch(function(){});},120);}var s=document.createElement("script");s.src="https://doubleclick.net/ads.js";s.onload=function(){document.getElementById("out").textContent="REDIRECT-ONLOAD";report("onload");};s.onerror=function(){document.getElementById("out").textContent="REDIRECT-ERROR";report("onerror");};document.head.appendChild(s);</script></body></html>'
  } elseif ($p -eq "/rewrite") {
    $html = '<html><body style="background:#222;color:#eee;font:28px sans-serif"><h1>REMOVEPARAM TEST</h1><p id="out">waiting</p><script>fetch("/lock?utm_source=news&keep=1").then(function(r){return r.text().then(function(t){return {s:r.status,u:r.url,t:t};});}).then(function(o){document.getElementById("out").textContent="rewrite "+o.s+" "+o.u;fetch("/hit?k=rewriteclient&v="+encodeURIComponent(o.s+"|"+o.u+"|"+o.t)).catch(function(){});}).catch(function(e){fetch("/hit?k=rewriteclient&v="+encodeURIComponent("err:"+e)).catch(function(){});});</script></body></html>'
  } elseif ($p -eq "/lock") {
    $hf = Join-Path $env:TEMP "bravest-hit-rewrite.txt"
    Add-Content -Path $hf -Value ((Get-Date -Format 'HH:mm:ss.fff') + " " + $c.Request.RawUrl)
    $html = '<html><body><h1>LOCK ' + [System.Net.WebUtility]::HtmlEncode($c.Request.RawUrl) + '</h1></body></html>'
  } else {
    $html = '<html><body style="background:#111;color:#eee;font:32px sans-serif"><h1>Probe Halaman</h1><script>fetch("https://doubleclick.net/pixel.gif").catch(()=>{});fetch("https://www.googletagmanager.com/gtag/js").catch(()=>{});fetch("https://doubleclick.net/ads.js").catch(()=>{});</script></body></html>'
  }
  $b = [Text.Encoding]::UTF8.GetBytes($html)
  $r.ContentType = "text/html"
  $r.ContentLength64 = $b.Length
  $r.OutputStream.Write($b, 0, $b.Length)
  $r.Close()
}

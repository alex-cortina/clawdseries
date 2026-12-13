# Makes header layout mockups from the real app page (arctis\src\ui.html). The app is not changed.
# Each mockup = the real page + fake "connected, ~71%" data + a small layout change in the header.
$dir  = 'C:\dev\clawdseries\art\mockups'
$page = [IO.File]::ReadAllText('C:\dev\clawdseries\arctis\src\ui.html', [Text.Encoding]::UTF8)

$common = @'
<script>(() => {
  // Mockup only: fake data so the page shows "connected, ~71%".
  document.body.style.transition = "none"; document.body.style.opacity = 1; document.body.style.transform = "none";
  setBattery({ online: true, bars: 3, pct: 71, learning: true, spare: 4 });
  // Move the battery and the status out of the top bar, into a row under/next to the title.
  const status = document.createElement("div"); status.className = "status";  // local name, inside the wrapper
  // CONNECTED first, then the battery.
  status.append(document.getElementById("pill"), document.getElementById("batt"));
'@

$variants = @{
  'a-centered-row' = @{
    note = 'A: Clawd stays centered. Under him, one row: headset + arctis.pro on the left, battery + CONNECTED on the right.'
    css  = @'
<style>
  .hero h1 { margin-top: 2px; }
  .titlerow { display: flex; align-items: center; justify-content: space-between; width: 100%; padding: 0 4px; }
  .status { display: flex; align-items: center; gap: 12px; font-family: var(--mono); font-size: 12.5px; }
  .status #pill { gap: 6px; }
</style>
'@
    js   = @'
  const h1 = document.querySelector(".hero h1");
  const row = document.createElement("div"); row.className = "titlerow";
  h1.replaceWith(row); row.append(h1, status);
})();</script>
'@
  }
  'b-clawd-left' = @{
    note = 'B: Clawd moves left. On his right: headset + arctis.pro, and under it battery + CONNECTED.'
    css  = @'
<style>
  .hero { flex-direction: row; align-items: center; justify-content: center; gap: 10px; padding-top: 10px; min-width: 0; }
  .hero svg#stage { width: 140px; height: 135px; flex: none; }
  .side { display: flex; flex-direction: column; align-items: flex-start; gap: 10px; }
  .status { display: flex; align-items: center; gap: 12px; font-family: var(--mono); font-size: 12.5px; padding-left: 2px; }
</style>
'@
    js   = @'
  const h1 = document.querySelector(".hero h1");
  const side = document.createElement("div"); side.className = "side";
  h1.replaceWith(side); side.append(h1, status);
})();</script>
'@
  }
}

foreach ($k in $variants.Keys) {
  $v = $variants[$k]
  $html = $page.Replace('</head>', $v.css + '</head>').Replace('</body>', $common + $v.js + '</body>')
  [IO.File]::WriteAllText((Join-Path $dir "header-$k.html"), $html, (New-Object Text.UTF8Encoding $false))
}

# Side-by-side view: the top of each mockup at the app's real width (440 px).
$cards = foreach ($k in ($variants.Keys | Sort-Object)) {
  "<figure><iframe src=`"header-$k.html`" width=`"440`" height=`"420`" scrolling=`"no`"></iframe><figcaption>$($variants[$k].note)</figcaption></figure>"
}
$index = @"
<!DOCTYPE html><html><head><meta charset="utf-8"><title>Header mockups</title><style>
body{background:#111;color:#e8e6dc;font:14px 'Segoe UI',sans-serif;margin:20px;display:flex;gap:28px;flex-wrap:wrap;justify-content:center}
figure{margin:0;width:440px} iframe{border:1px solid #333;border-radius:8px;display:block;background:#1a1a1a}
figcaption{color:#b0aea5;margin-top:8px;font-size:13px}
</style></head><body>
$($cards -join "`n")
</body></html>
"@
[IO.File]::WriteAllText((Join-Path $dir 'index.html'), $index, (New-Object Text.UTF8Encoding $false))
Get-ChildItem $dir -Name

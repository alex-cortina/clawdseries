param([string]$Dir)
New-Item -ItemType Directory -Force $Dir | Out-Null
function Pal([string]$s){ $d = New-Object 'System.Collections.Generic.Dictionary[string,string]' ([StringComparer]::Ordinal); foreach($kv in $s.Split(';')){ $k,$v = $kv.Split('='); $d[$k.Trim()] = $v.Trim() }; return ,$d }

$P1dark = Pal 'S=#5c5b56;s=#45443f;B=#33322f;P=#3a3936;H=#d6d3ca;M=#8f8d86;C=#262624;D=#2a2a28;R=#e5484d'
$P1bright = Pal 'S=#8a8780;s=#6b6963;B=#4f4d49;P=#5a5853;H=#f0eee6;M=#b3b0a7;C=#3b3a37;D=#45443f;R=#ff5a5f'
$P2 = Pal 'b=#3e3d39;x=#5e5c56;k=#2a2a28;p=#4a4843;q=#64625c;C=#55534e;c=#302f2c;e=#262522;K=#151514;H=#eceae2;M=#bdbab1;m=#878580;Y=#9a978f;y=#6a6862;r=#ff5a5f;d=#3a3936'
$P3a = Pal 'R=#a9a69e;r=#55534e;b=#3a3936;x=#55534e;k=#232321;L=#4a4844;l=#5e5c57;n=#6f6d68;K=#1c1c1a;Y=#8a8780;y=#5a5853;S=#6f6d68;s=#3a3936;G=#a9a69e;g=#706e69;e=#1e1e1c;C=#4a4945;c=#2d2c2a;o=#c0703f;O=#e08a52'
$P3c = Pal 'R=#a9a69e;r=#4a4945;b=#363532;x=#4f4e4a;k=#232321;L=#45443f;l=#5e5c57;K=#1c1c1a;Y=#8a8780;y=#4f4e4a;H=#6f6d68;h=#3e3d3a;S=#3a3936;s=#2a2a28;g=#64625d;e=#1c1c1a;C=#403f3b;c=#2b2a28;o=#b8693a;O=#e08a52'
$P3b = Pal 'R=#a9a69e;r=#4a4945;b=#363532;x=#4f4e4a;k=#232321;L=#45443f;l=#5e5c57;K=#1c1c1a;Y=#8a8780;y=#4f4e4a;H=#6f6d68;h=#3e3d3a;S=#3a3936;s=#2a2a28;g=#7d7b75;e=#1c1c1a;C=#403f3b;c=#2b2a28;o=#b8693a;O=#e08a52'

$v1a = '.....................|...........SSS.......|.........SSBBBSS.....|........SBB...BBS....|.......SB.......BS...|......SB.MM......BS..|......B..MM.......B..|.....SPPPP........BS.|....PPMMMMPP.....MMS.|...PMMCCCCMMP...MMMM.|...PMCCCCCCMP...MDDM.|..PMCCCCCCCCMP..MDDM.|..PMCCCCCCCCMP..DDDD.|..PMCCCCCCCCMP..MDDM.|..PMCCCCCCCCMP..MDDM.|...PMCCCCCCMP...MMMM.|...RMMCCCCMMP....MM..|....PPMMMMPP.........|......PPPP...........'
$v1b = '.....................|..........sSsSs......|........SsSBBBSsS....|.......SsBBB.BBBsS...|......SsB.......BsS..|......sB.........Bs..|.....sBB.........BBs.|.....SPPPP........BS.|....PPHHMMPP.....MMs.|...PHHCCCCMMP...MMMM.|...PHCCCCCCMP...MDDM.|..PHCCCCCCCCMP..MDDM.|..PHCCCCCCCCMP..MDDM.|..PMCCCCCCCCMP..MDDM.|..PMCCCCCCCCMP..MDDM.|...PMCCCCCCMP...MMMM.|...RMMCCCCMMP....MM..|....PPMMMMPP.........|......PPPP...........'
$v2a = '..............................|............bbbbbbb...........|..........bbxbxbxbxbb.........|........bbbxkkkkkkkxbbb.......|.......bxbkk.......kkbxb......|......bxbk...........kbxb.....|.....bxbk.............qppb....|.....bbk............pppCCee...|....bbk............pqpCcccce..|....bxk......C.....ppqcccccce.|...bxk...CCCChCCCCKKpCcccccce.|...bbk..CChhcddhdCCKKCccccccc.|...YyK.ChhccccdddddeKKccccccc.|...YyKChhccccccdddddeKccccccc.|...YyKChccccccccddddeKKccccce.|...YyChccccccccccddddeKccccce.|...YyChcccccccccccdddeyYccceq.|...YyChccccccccccccddeyyCcee..|...YyCccccccccccccccdeKpCeqp..|...YyCccccccccccccccceKqppp...|....Yyeccccccccccccce.Kpq.....|....Yyeccccccccccccce.........|.....Yyeccccccccccce..........|.......reecccccccee...........|.........eeeeceeee............|.............e................'
$v2b = '..............................|............bbbbbbb...........|..........bbxbxbxbxbb.........|........bbbxkkkkkkkxbbb.......|.......bxbkk.......kkbxb......|......bxbk...........kbxb.....|.....bxbk.............qppb....|.....bbk............pppCCee...|....bbk............pqpCcccce..|....bxk......C.....ppqcccccce.|...bxk...CCCCcCCCCKKpCcccccce.|...bbk..CChhcccccCCKKCccccccc.|...YyK.ChhccccccccceKKccccccc.|...YyKChhccccccccccceKccccccc.|...YyKChcccccccccccceKKccccce.|...YyChhccccccccccccceKccccce.|...YyCccccccccccccccceyYccceq.|...YyCccccccccccccccdeyyCcee..|...YyCcccccccccccccddeKpCeqp..|...YyCccccccccccccdddeKqppp...|....Yyeccccccccccddde.Kpq.....|....Yyecccccccccdddde.........|.....Yyecccccccdddde..........|.......reeccccdddee...........|.........eeeedeeee............|.............e................'
$v2c = '..............................|............bbbbbbb.......Yy..|..........bbxbxbxbxbb.....YY..|........bbbxkkkkkkkxbbb....y..|.......bxbkk.......kkbxb...y..|......bxbk...........kbxb..y..|.....bxbk.............qppby...|.....bbk............pppCCey...|....bbk............pqpCcccye..|....bxk......H.....ppqcccccce.|...bxk...HMMMMMMMHKKpCcccccce.|...bbk..MMMMMMMMMMMKKCccccccc.|...YyK.MMMKKCccKKMMMKKccccccc.|...YyKHMMKCCCccccKMMmKccccccc.|...YyKMMKCCcccccccKMMKKccccce.|...YyHMMCCcccccccccMMmKccccce.|...YyMMKCccccccccccKmmyYccceq.|...YyMMKcccccccccccKmyyyCcee..|...YyMMKcccccccccccKmmKpCeqp..|...YyHMMcccccccccccmmmKqppp...|....YyMMKcccccccccKmm.Kpq.....|....YymMMKcccccccKmmm.........|.....YyMMMKKcccKKmmm..........|.......rMMMMMmmmmmm...........|.........mMMmmmmmm............|.............m................'
$v2d = '..............................|............bbbbbbb.......Yy..|..........bbxbxbxbxbb.....YY..|........bbbxkkkkkkkxbbb....y..|.......bxbkk.......kkbxb...y..|......bxbk...........kbxb..y..|.....bxbk.............qppby...|.....bbk............pppCCey...|....bbk............pqpCcccye..|....bxk......H.....ppqcccccce.|...bxk...HMMMMMMMHKKpCcccccce.|...bbk..MMKKKcKKKMMKKCccccccc.|...YyK.MMKCCCccccKMMKKccccccc.|...YyKHMKCCcccccccKMmKccccccc.|...YyKMKCCcccccccccKMKKccccce.|...YyHMCCcccccccccccMmKccccce.|...YyMKCCcccccccccccKmyYccceq.|...YyMKcccccccccccccKyyyCcee..|...YyMKcccccccccccccKmKpCeqp..|...YyHMcccccccccccccmmKqppp...|....YyMKcccccccccccKm.Kpq.....|....YymMKcccccccccKmm.........|.....YyMMKcccccccKmm..........|.......rMMKKKcKKKmm...........|.........mMMmmmmmm............|.............m................'
# v2e = v2d with the two stray pixels (row 9 and row 25, col 13) removed: the version in the app now
$r = $v2d.Split('|'); foreach($i in 9,25){ $a=$r[$i].ToCharArray(); $a[13]='.'; $r[$i]=-join $a }; $v2e = $r -join '|'
$v3a = '......Rbbbxb......|.....Rrbxbbbk.....|.....Rrbbbbxk.....|.....Rrbbxbbk.....|.....Rrxbbbbk.....|.....Rrbbbxbk.....|.....Rrbxbbbk.....|.....Rrbbbbxk.....|.....Rrlllllk.....|.....RrlLLLLk.....|.....RrlLnLLk.....|.....RrlLLLLk.....|.....RrlLLLLk.....|.....RKKKKKKk.....|.....RrKKKKKK.....|......Yyy.........|......Yyy.........|.......YySSSSS....|......GGsyyssss...|...GGGGGGGGsssss..|..GGGGeeeceeess...|.GGGGecccccccess..|.GGeccCCcccccces..|GGGecCCcccccccces.|GGeccccccccccccco.|GGecccccccccccccO.|GGeccccccccccccco.|.GGcccccccccccce..|.Ggeccccccccccce..|..ggeccccccccce...|...ggeeccccces....|......ggsss.kk....'
$v3b = '........Rbbbxbb.......|.......Rrbbxbbbk......|.......Rrbxbbbxk......|.......Rrxbbbxbk......|.......Rrbbbxbbk......|.......Rrbbxbbbk......|.......Rrllllllk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RKKKKKKKK......|.......rKKKKKKKK......|.......Yyy............|.......YyyyHHHHHHHh...|.....ssSYyyyhhhhhhhh..|....sSSSSeeeeeSSSs.h..|...ggggeCCcccccceSs.h.|..gggeCCCcccccccceSs..|.gggeCCccccccccccceSs.|.gggeCccccccccccccceso|.ggeCCcccccccccccccesO|.ggeccccccccccccccceso|.gggccccccccccccccces.|..ggecccccccccccccce..|...ggecccccccccccce...|....ggecccccccccee....|.....gggeeccceees.....|.......gssssssskk.....'
$v3c = '........Rbbbxbb.......|.......Rrbbxbbbk......|.......Rrbxbbbxk......|.......Rrxbbbxbk......|.......Rrbbbxbbk......|.......Rrbbxbbbk......|.......Rrllllllk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RrlLLLLLk......|.......RKKKKKKKK......|.......rKKKKKKKK......|.......Yyy............|.......YyyyHHHHHHHh...|.....ssSYyyyhhhhhhhh..|....sSSSSeeeeeSSSsh...|...ggggeCCcccccceSs...|..gggeCCCcccccccceSs..|.gggeCCccccccccccceSs.|.gggeCccccccccccccceso|.ggeCCcccccccccccccesO|.ggeccccccccccccccceso|.gggccccccccccccccces.|..ggecccccccccccccce..|...ggecccccccccccce...|....ggecccccccccee....|.....gggeeccceees.....|.......gssssssskk.....'

# v13 = v09 with the logo on the leather tab (rows 6..12): ring, center dot, bump on top, dot on the left
$r = $v3a.Split('|')
$r[6]  = '.....Rrlllllk.....'
$r[7]  = '.....RrLLnLLk.....'
$r[8]  = '.....RnLnnnLk.....'
$r[9]  = '.....RrnLLLnk.....'
$r[10] = '.....RrnLnLnk.....'
$r[11] = '.....RrnLLLnk.....'
$r[12] = '.....RrLnnnLk.....'
$v13 = $r -join '|'
$P13 = Pal 'R=#a9a69e;r=#55534e;b=#3a3936;x=#55534e;k=#232321;L=#45443f;l=#5e5c57;n=#8d8a83;K=#1c1c1a;Y=#8a8780;y=#5a5853;S=#6f6d68;s=#3a3936;G=#a9a69e;g=#706e69;e=#1e1e1c;C=#4a4945;c=#2d2c2a;o=#c0703f;O=#e08a52'

# v14 = v13 with a smaller, softer logo (3 px ring, bump on top, dot upper-left)
$r = $v3a.Split('|')
$r[6]  = '.....Rrlllllk.....'
$r[7]  = '.....RrLLLLLk.....'
$r[8]  = '.....RrnLnLLk.....'
$r[9]  = '.....RrLnnnLk.....'
$r[10] = '.....RrLnLnLk.....'
$r[11] = '.....RrLnnnLk.....'
$r[12] = '.....RrLLLLLk.....'
$v14 = $r -join '|'
$P14 = Pal 'R=#a9a69e;r=#55534e;b=#3a3936;x=#55534e;k=#232321;L=#45443f;l=#5e5c57;n=#77756f;K=#1c1c1a;Y=#8a8780;y=#5a5853;S=#6f6d68;s=#3a3936;G=#a9a69e;g=#706e69;e=#1e1e1c;C=#4a4945;c=#2d2c2a;o=#c0703f;O=#e08a52'

$versions = @(
  @('v01-34-first-draft',            $v1a, $P1dark,   '3/4 view, 21x19, first draft (never shown).'),
  @('v02-34-textured-dark',          $v1b, $P1dark,   '3/4 view, 21x19, band texture and cup shine. First one in the app.'),
  @('v03-34-textured-bright',        $v1b, $P1bright, '3/4 view, 21x19, brighter greys so it shows on the dark page.'),
  @('v04-34-detailed-draft',         $v2a, $P2,       '3/4 view, 30x26, first detailed draft (never shown).'),
  @('v05-34-detailed-shading',       $v2b, $P2,       '3/4 view, 30x26, shine and shade fixed (never shown).'),
  @('v06-34-silver-ring-mic',        $v2c, $P2,       '3/4 view, 30x26, thick silver ring and the mic.'),
  @('v07-34-thin-ring',              $v2d, $P2,       '3/4 view, 30x26, thinner ring, bigger plate.'),
  @('v08-34-final-in-app',           $v2e, $P2,       '3/4 view, 30x26, two stray pixels removed. In the app now, after the title.'),
  @('v09-side-frying-pan',           $v3a, $P3a,      'Side view, 18x32, first try (band too thin).'),
  @('v10-side-wider-band',           $v3b, $P3b,      'Side view, 22x30, wider band, tab, yoke, hinge cover.'),
  @('v11-side-hinge-fixed',          $v3c, $P3b,      'Side view, 22x30, hinge cover cleaned up.'),
  @('v12-side-softer-edge',          $v3c, $P3c,      'Side view, 22x30, softer grey edge on the cup. Was in the app for a moment.'),
  @('v13-side-logo-tab',              $v13, $P13,      'Side view, 18x32 (from v09), logo on the leather tab (5 px, a bit too big).'),
  @('v14-side-small-logo',            $v14, $P14,      'Side view, 18x32, smaller and softer logo (3 px). Put in the app.')
)

$cards = @()
foreach($v in $versions){
  $name,$art,$pal,$note = $v
  $rows = $art.Split('|'); $W = $rows[0].Length; $H = $rows.Count
  $paths = New-Object 'System.Collections.Generic.Dictionary[string,string]' ([StringComparer]::Ordinal)
  for($y=0;$y -lt $H;$y++){ for($x=0;$x -lt $W;$x++){ $ch=[string]$rows[$y][$x]; if($pal.ContainsKey($ch)){ if(-not $paths.ContainsKey($ch)){ $paths[$ch]="" }; $paths[$ch] += "M$x ${y}h1v1h-1z" } } }
  $inner = ($paths.Keys | ForEach-Object { "<path d=`"$($paths[$_])`" fill=`"$($pal[$_])`"/>" }) -join ''
  $svg = "<svg xmlns=`"http://www.w3.org/2000/svg`" viewBox=`"0 0 $W $H`" width=`"$($W*10)`" height=`"$($H*10)`" shape-rendering=`"crispEdges`">$inner</svg>"
  [IO.File]::WriteAllText((Join-Path $Dir "$name.svg"), $svg, (New-Object Text.UTF8Encoding $false))
  $palJson = ($pal.Keys | ForEach-Object { "`"$_`":`"$($pal[$_])`"" }) -join ','
  [IO.File]::WriteAllText((Join-Path $Dir "$name.txt"), "$note`n`npixels (one row per line, . = empty):`n$($rows -join "`n")`n`ncolors: {$palJson}`n", (New-Object Text.UTF8Encoding $false))
  $svgBig = $svg -replace 'width="\d+" height="\d+"', ''
  $sw = [math]::Round($W*1.5); $sh = [math]::Round($H*1.5)
  $svgSmall = $svg -replace 'width="\d+" height="\d+"', ('style="width:' + $sw + 'px;height:' + $sh + 'px;margin-left:10px"')
  $cards += '<figure><div class="big">' + $svgBig + '</div><div class="small">arctis<span>.</span>pro' + $svgSmall + '</div><figcaption><b>' + $name + '</b><br>' + $note + '</figcaption></figure>'
}
$html = @"
<!DOCTYPE html><html><head><meta charset="utf-8"><title>Headset pixel art versions</title><style>
body{background:#1a1a1a;color:#e8e6dc;font:14px 'Segoe UI',sans-serif;margin:24px}
h1{font:400 20px Consolas,monospace}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:20px}
figure{margin:0;background:#222220;border:1px solid #33322f;border-radius:8px;padding:14px}
.big svg{width:100%;height:240px}
.small{font:400 27px Consolas,monospace;display:flex;align-items:center;justify-content:center;margin:10px 0}
.small span{color:#d97757}
figcaption{color:#b0aea5;font-size:12.5px}
</style></head><body><h1>Headset pixel art: every version</h1><div class="grid">
$($cards -join "`n")
</div></body></html>
"@
[IO.File]::WriteAllText((Join-Path $Dir "index.html"), $html, (New-Object Text.UTF8Encoding $false))
Get-ChildItem $Dir | Select-Object Name, Length | Format-Table -AutoSize | Out-String

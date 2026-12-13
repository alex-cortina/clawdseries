# Burn-in test for the base station screen (128x48). Uses only the verified screen commands from oled-test.ps1.
#   -Pattern white : every pixel on. Burned-in pixels look dimmer (a "ghost" of the old screen).
#   -Pattern grid  : white with a black line every 16 px, plus small labels, to say WHERE a dim area is.
# Usage: .\burnin-test.ps1 -Pattern white -Seconds 60
param([ValidateSet('white','grid')][string]$Pattern = 'white', [int]$Seconds = 60)

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class Oled {
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string n, uint a, uint s, IntPtr sa, uint c, uint f, IntPtr t);
  [DllImport("hid.dll", SetLastError=true)] static extern bool HidD_SetFeature(SafeFileHandle h, byte[] b, int n);
  [DllImport("hid.dll", SetLastError=true)] static extern bool HidD_SetOutputReport(SafeFileHandle h, byte[] b, int n);
  static SafeFileHandle h;
  public static void Open(string path) {
    h = CreateFile(path, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
    if (h.IsInvalid) throw new Exception("open failed, error " + Marshal.GetLastWin32Error());
  }
  public static void Close() { if (h != null) h.Dispose(); }
  public static void Cmd(params byte[] c) {
    var b = new byte[33]; Array.Copy(c, 0, b, 1, c.Length);
    if (!HidD_SetOutputReport(h, b, b.Length)) throw new Exception("output report failed, error " + Marshal.GetLastWin32Error());
  }
  public static void Frame(bool[,] px) {
    var b = new byte[1025]; b[1] = 0xD2; b[2] = 0x00;
    for (int y = 0; y < 48; y++) for (int x = 0; x < 128; x++)
      if (px[x, y]) b[3 + (y / 8) * 128 + x] |= (byte)(1 << (y % 8));
    if (!HidD_SetFeature(h, b, b.Length)) throw new Exception("feature report failed, error " + Marshal.GetLastWin32Error());
  }
}
'@

$dev = Get-PnpDevice -Class HIDClass -PresentOnly | Where-Object { $_.InstanceId -like 'HID\VID_1038&PID_1290&MI_00*' -and $_.Status -eq 'OK' } | Select-Object -First 1
if (-not $dev) { throw 'Base station screen interface not found.' }
$path = '\\?\' + ($dev.InstanceId -replace '\\','#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'

$px = New-Object 'bool[,]' 128,48
for ($x = 0; $x -lt 128; $x++) { for ($y = 0; $y -lt 48; $y++) { $px[$x,$y] = $true } }
if ($Pattern -eq 'grid') {
  # Black lines at x = 16, 32, ... 112 and y = 16, 32. Columns are A-H (left to right), rows 1-3 (top to bottom).
  for ($x = 16; $x -lt 128; $x += 16) { for ($y = 0; $y -lt 48; $y++) { $px[$x,$y] = $false } }
  for ($y = 16; $y -lt 48; $y += 16) { for ($x = 0; $x -lt 128; $x++) { $px[$x,$y] = $false } }
  # Tiny 3x5 labels in each box: letter column + row number.
  $font = @{
    'A'='010101111101101'; 'B'='110101110101110'; 'C'='011100100100011'; 'D'='110101101101110'
    'E'='111100110100111'; 'F'='111100110100100'; 'G'='011100101101011'; 'H'='101101111101101'
    '1'='010110010010111'; '2'='110001010100111'; '3'='110001010001110'
  }
  $cols = 'ABCDEFGH'
  for ($c = 0; $c -lt 8; $c++) { for ($r = 0; $r -lt 3; $r++) {
    $label = "$($cols[$c])$($r + 1)"; $ox = $c * 16 + 3; $oy = $r * 16 + 5
    for ($k = 0; $k -lt 2; $k++) { $g = $font["$($label[$k])"]
      for ($i = 0; $i -lt 15; $i++) { if ($g[$i] -eq '1') { $px[($ox + $k * 4 + $i % 3), ($oy + [math]::Floor($i / 3))] = $false } } }
  } }
}

[Oled]::Open($path)
try {
  "Showing '$Pattern' for $Seconds s. Look for areas that are dimmer than the rest."
  $end = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $end) {
    [Oled]::Cmd(0xD0, 0x01, 0x0F); Start-Sleep -Milliseconds 250
    [Oled]::Cmd(0xD1, 0x00, 0x10); Start-Sleep -Milliseconds 50
    [Oled]::Frame($px)
    Start-Sleep -Seconds 5
  }
} finally {
  try { [Oled]::Cmd(0xD0, 0x00, 0x00); 'Screen given back to the base station.' } catch { "give-back failed: $_" }
  [Oled]::Close()
}

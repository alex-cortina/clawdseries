# Draws a test picture on the Arctis Pro Wireless base station screen (128x48), straight over USB. No GG.
# Protocol (from loteran/Arctis-Sound-Manager, verified on hardware):
#   Output report, 33 bytes:  D0 01 0F  = take the screen    D1 00 10 = set write offset    D0 00 00 = give it back
#   Feature report, 1025 bytes: [00] D2 00 <768 bytes of pixels>   pixels: byte (y/8)*128+x, bit y%8, bit 0 = top
# Usage: .\oled-test.ps1 [-Seconds 60]
param([int]$Seconds = 60)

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

# Test picture: a border, a filled 8x8 square in the TOP-LEFT corner, and a diagonal line.
$px = New-Object 'bool[,]' 128,48
for ($x = 0; $x -lt 128; $x++) { $px[$x,0] = $true; $px[$x,47] = $true }
for ($y = 0; $y -lt 48;  $y++) { $px[0,$y] = $true; $px[127,$y] = $true }
for ($x = 2; $x -lt 10; $x++) { for ($y = 2; $y -lt 10; $y++) { $px[$x,$y] = $true } }
for ($i = 0; $i -lt 44; $i++) { $px[(20 + 2*$i), (2 + $i)] = $true }

[Oled]::Open($path)
try {
  $end = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $end) {
    [Oled]::Cmd(0xD0, 0x01, 0x0F); Start-Sleep -Milliseconds 250
    [Oled]::Cmd(0xD1, 0x00, 0x10); Start-Sleep -Milliseconds 50
    [Oled]::Frame($px)
    "frame sent $(Get-Date -Format HH:mm:ss)"
    Start-Sleep -Seconds 5
  }
} finally {
  try { [Oled]::Cmd(0xD0, 0x00, 0x00); 'screen given back' } catch { "give-back failed: $_" }
  [Oled]::Close()
}

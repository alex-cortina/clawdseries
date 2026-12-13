# Sends one equalizer preset number to the Arctis Pro Wireless base station (2E AA <n>), without saving.
# Used to learn which number is which preset in the base station menu.
# Usage: .\eq-test.ps1 -Preset 1
param([Parameter(Mandatory)][ValidateRange(0, 9)][int]$Preset)

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class Base {
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string n, uint a, uint s, IntPtr sa, uint c, uint f, IntPtr t);
  [DllImport("hid.dll", SetLastError=true)] static extern bool HidD_SetOutputReport(SafeFileHandle h, byte[] b, int n);
  public static void Send(string path, params byte[] c) {
    using (var h = CreateFile(path, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero)) {
      if (h.IsInvalid) throw new Exception("open failed, error " + Marshal.GetLastWin32Error());
      var b = new byte[33]; Array.Copy(c, 0, b, 1, c.Length);
      if (!HidD_SetOutputReport(h, b, b.Length)) throw new Exception("send failed, error " + Marshal.GetLastWin32Error());
    }
  }
}
'@

$dev = Get-PnpDevice -Class HIDClass -PresentOnly | Where-Object { $_.InstanceId -like 'HID\VID_1038&PID_1290&MI_00*' -and $_.Status -eq 'OK' } | Select-Object -First 1
if (-not $dev) { throw 'Base station not found.' }
$path = '\\?\' + ($dev.InstanceId -replace '\\','#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'
[Base]::Send($path, 0x2E, 0xAA, [byte]$Preset)
"sent equalizer preset $Preset"

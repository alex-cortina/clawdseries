# Reads headset status (41 AA) and battery (40 AA) from the base station's MI_00 interface.
# These are read commands from HeadsetControl; they change no settings.
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class Bat {
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string n, uint a, uint s, IntPtr sa, uint c, uint f, IntPtr t);
  [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr p);
  [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr p);
  [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr p, short[] caps);
  public static string Probe(string path) {
    var h = CreateFile(path, 0xC0000000, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
    if (h.IsInvalid) return "open failed " + Marshal.GetLastWin32Error();
    IntPtr pp; HidD_GetPreparsedData(h, out pp); var caps = new short[32]; HidP_GetCaps(pp, caps); HidD_FreePreparsedData(pp);
    int inLen = caps[2], outLen = caps[3];
    string log = "input len " + inLen + ", output len " + outLen + "\n";
    using (var fs = new FileStream(h, FileAccess.ReadWrite, 4096, true)) {
      foreach (var cmd in new byte[] { 0x41, 0x40, 0x42 }) {
        var w = new byte[outLen]; w[1] = cmd; w[2] = 0xAA;
        fs.Write(w, 0, w.Length); fs.Flush();
        if (inLen == 0) { log += cmd.ToString("X2") + ": no input reports\n"; continue; }
        var r = new byte[inLen];
        var ar = fs.BeginRead(r, 0, r.Length, null, null);
        if (ar.AsyncWaitHandle.WaitOne(800)) { int n = fs.EndRead(ar); log += cmd.ToString("X2") + " -> " + BitConverter.ToString(r, 0, Math.Min(n, 8)) + "\n"; }
        else { log += cmd.ToString("X2") + " -> timeout\n"; return log; }
        System.Threading.Thread.Sleep(40);
      }
    }
    return log;
  }
}
'@
$dev = Get-PnpDevice -Class HIDClass -PresentOnly | Where-Object { $_.InstanceId -like 'HID\VID_1038&PID_1290&MI_00*' -and $_.Status -eq 'OK' } | Select-Object -First 1
$path = '\\?\' + ($dev.InstanceId -replace '\\','#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'
[Bat]::Probe($path)

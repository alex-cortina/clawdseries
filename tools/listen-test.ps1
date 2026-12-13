# Listen test: shows every input report the base station (USB 1038:1290) sends to the PC.
# READ ONLY. It opens each HID interface for reading and never writes anything to the device.
param([int]$Seconds = 45, [string]$Task = "CLICK the headset wheel down, slowly, 5 times. Then SCROLL it up and down a bit.")
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class Listen {
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string n, uint a, uint s, IntPtr sa, uint c, uint f, IntPtr t);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool ReadFile(SafeFileHandle h, IntPtr buf, int len, IntPtr read, IntPtr ov);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool GetOverlappedResult(SafeFileHandle h, IntPtr ov, out int n, bool wait);
  [DllImport("kernel32.dll")] static extern IntPtr CreateEvent(IntPtr sa, bool manual, bool init, IntPtr name);
  [DllImport("kernel32.dll")] static extern bool ResetEvent(IntPtr e);
  [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr p);
  [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr p);
  [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr p, short[] caps);
  public class Src { public string Name; public SafeFileHandle H; public IntPtr Buf, Ov, Ev; public int Len; public bool Dead; }
  static void Start(Src s) {
    for (int i = 0; i < 32; i++) Marshal.WriteByte(s.Ov, i, 0);
    ResetEvent(s.Ev); Marshal.WriteIntPtr(s.Ov, IntPtr.Size * 2 + 8, s.Ev);   // OVERLAPPED.hEvent
    if (!ReadFile(s.H, s.Buf, s.Len, IntPtr.Zero, s.Ov) && Marshal.GetLastWin32Error() != 997) s.Dead = true;
  }
  public static List<Src> Open(string[] paths, string[] names, List<string> log) {
    var list = new List<Src>();
    for (int i = 0; i < paths.Length; i++) {
      // GENERIC_READ only, shared, overlapped. Nothing is ever written.
      var h = CreateFile(paths[i], 0x80000000, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
      if (h.IsInvalid) { log.Add(names[i] + ": cannot open (Windows owns it, error " + Marshal.GetLastWin32Error() + ")"); continue; }
      IntPtr pp; HidD_GetPreparsedData(h, out pp); var caps = new short[32]; HidP_GetCaps(pp, caps); HidD_FreePreparsedData(pp);
      string nm = names[i] + " (usage page 0x" + ((ushort)caps[1]).ToString("X4") + ", usage 0x" + ((ushort)caps[0]).ToString("X2") + ")";
      if (caps[2] <= 0) { log.Add(nm + ": sends no input reports"); h.Dispose(); continue; }
      var s = new Src { Name = nm, H = h, Len = caps[2], Buf = Marshal.AllocHGlobal(caps[2]), Ov = Marshal.AllocHGlobal(64), Ev = CreateEvent(IntPtr.Zero, true, false, IntPtr.Zero) };
      Start(s); list.Add(s); log.Add(nm + (s.Dead ? ": read failed" : ": listening"));
    }
    return list;
  }
  public static List<string> Poll(List<Src> list) {
    var got = new List<string>();
    foreach (var s in list) {
      int n;
      while (!s.Dead && GetOverlappedResult(s.H, s.Ov, out n, false)) {
        var b = new byte[n]; Marshal.Copy(s.Buf, b, 0, n);
        int last = n; while (last > 1 && b[last - 1] == 0) last--;
        got.Add(s.Name + ": " + BitConverter.ToString(b, 0, Math.Max(1, last)));
        Start(s);
      }
    }
    return got;
  }
}
'@
$devs = Get-PnpDevice -Class HIDClass -PresentOnly | Where-Object { $_.InstanceId -like 'HID\VID_1038&PID_1290*' -and $_.Status -eq 'OK' }
$paths = @($devs | ForEach-Object { '\\?\' + ($_.InstanceId -replace '\\','#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}' })
$names = @($devs | ForEach-Object { ($_.InstanceId -split '\\')[1] + ' ' + $_.FriendlyName })
$log = New-Object 'System.Collections.Generic.List[string]'
$src = [Listen]::Open($paths, $names, $log)
$log | ForEach-Object { "  $_" }
""
"Listening for $Seconds seconds. Do this now:"
"  1. First 10 s: touch nothing (baseline)."
"  2. Then: $Task"
""
$t0 = Get-Date; $count = 0; $lastSec = -1
while (((Get-Date) - $t0).TotalSeconds -lt $Seconds) {
  $sec = [int][math]::Floor(((Get-Date) - $t0).TotalSeconds)
  if ($sec -ne $lastSec -and $sec % 5 -eq 0) { "--- {0,2} s ---" -f $sec; $lastSec = $sec }
  foreach ($r in [Listen]::Poll($src)) { $count++; "  [{0,5:N1} s] {1}" -f ((Get-Date) - $t0).TotalSeconds, $r }
  Start-Sleep -Milliseconds 20
}
""
"Done. Reports seen: $count"

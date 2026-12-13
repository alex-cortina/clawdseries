# Turns Windows "Audio enhancements" off or on for the Arctis Game output.
# Off bypasses the DTS Headphone:X effect that GG installed, for clean, unprocessed sound.
# Same as Sound settings > Headphones (Arctis Pro Wireless Game) > Audio enhancements.
# Usage: .\enhancements.ps1 off   |   .\enhancements.ps1 on
param([ValidateSet('off','on')][string]$Mode = 'off')

$game = '{0.0.0.00000000}.{DB099035-E650-42B6-B70E-734176D090EE}'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[StructLayout(LayoutKind.Sequential)] public struct PropKey { public Guid fmtid; public uint pid; }
[StructLayout(LayoutKind.Explicit, Size = 24)] public struct PropVar { [FieldOffset(0)] public ushort vt; [FieldOffset(8)] public uint ulVal; }

[Guid("f8679f50-850a-41cf-9c72-430f290290c8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IPolicyConfig3 {
  int GetMixFormat(); int GetDeviceFormat(); int ResetDeviceFormat(); int SetDeviceFormat();
  int GetProcessingPeriod(); int SetProcessingPeriod(); int GetShareMode(); int SetShareMode();
  [PreserveSig] int GetPropertyValue([MarshalAs(UnmanagedType.LPWStr)] string id, int fxStore, ref PropKey key, out PropVar val);
  [PreserveSig] int SetPropertyValue([MarshalAs(UnmanagedType.LPWStr)] string id, int fxStore, ref PropKey key, ref PropVar val);
}
[ComImport, Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9")] class CPolicyConfigClient3 {}

public static class Fx {
  // PKEY_AudioEndpoint_Disable_SysFx {1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5 : 1 = enhancements off
  static PropKey Key() { return new PropKey { fmtid = new Guid("1da5d803-d492-4edd-8c23-e0c0ffee7f0e"), pid = 5 }; }
  public static int Set(string id, bool disable) {
    var k = Key(); var v = new PropVar { vt = 19, ulVal = disable ? 1u : 0u }; // VT_UI4
    return ((IPolicyConfig3)new CPolicyConfigClient3()).SetPropertyValue(id, 1, ref k, ref v);
  }
  public static string Get(string id) {
    var k = Key(); PropVar v;
    int hr = ((IPolicyConfig3)new CPolicyConfigClient3()).GetPropertyValue(id, 1, ref k, out v);
    return hr != 0 ? "hr=0x" + hr.ToString("X") : (v.vt == 0 ? "not set (enhancements on)" : "value=" + v.ulVal + (v.ulVal == 1 ? " (enhancements off)" : " (enhancements on)"));
  }
}
'@

"before: " + [Fx]::Get($game)
$hr = [Fx]::Set($game, $Mode -eq 'off')
"set $Mode hr=0x{0:X}" -f $hr
"after:  " + [Fx]::Get($game)

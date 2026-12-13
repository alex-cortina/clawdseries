# Sets the Windows default output device.
# Usage: .\set-default.ps1 -Main game -Calls chat
param(
  [ValidateSet('game','chat')][string]$Main  = 'game',
  [ValidateSet('game','chat')][string]$Calls = 'chat'
)

$ids = @{
  game = '{0.0.0.00000000}.{DB099035-E650-42B6-B70E-734176D090EE}'  # Headphones (Arctis Pro Wireless Game)
  chat = '{0.0.0.00000000}.{B7BAC9DE-DE27-463B-83A5-D3C544E88FEB}'  # Headset Earphone (Arctis Pro Wireless Chat)
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[Guid("f8679f50-850a-41cf-9c72-430f290290c8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IPolicyConfig {
  int GetMixFormat(); int GetDeviceFormat(); int ResetDeviceFormat(); int SetDeviceFormat();
  int GetProcessingPeriod(); int SetProcessingPeriod(); int GetShareMode(); int SetShareMode();
  int GetPropertyValue(); int SetPropertyValue();
  [PreserveSig] int SetDefaultEndpoint([MarshalAs(UnmanagedType.LPWStr)] string id, int role);
  int SetEndpointVisibility();
}

[ComImport, Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9")]
class CPolicyConfigClient {}

public static class AudioDefault {
  // role: 0 = console, 1 = multimedia, 2 = communications
  public static int Set(string id, int role) {
    var pc = (IPolicyConfig)new CPolicyConfigClient();
    return pc.SetDefaultEndpoint(id, role);
  }
}
'@

foreach ($role in 0,1) { $hr = [AudioDefault]::Set($ids[$Main], $role);  "main  role $role -> $Main  hr=$hr" }
$hr = [AudioDefault]::Set($ids[$Calls], 2); "calls role 2 -> $Calls hr=$hr"

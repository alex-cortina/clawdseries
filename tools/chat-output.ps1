# Hides or shows the Arctis Chat OUTPUT (the same as Disable/Enable in the Sound control panel).
# The Arctis mic is a separate device and is not touched.
# Usage: .\chat-output.ps1 off   |   .\chat-output.ps1 on
param([ValidateSet('off','on')][string]$Mode = 'off')

$game = '{0.0.0.00000000}.{DB099035-E650-42B6-B70E-734176D090EE}'  # Headphones (Arctis Pro Wireless Game)
$chat = '{0.0.0.00000000}.{B7BAC9DE-DE27-463B-83A5-D3C544E88FEB}'  # Headset Earphone (Arctis Pro Wireless Chat)

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[Guid("f8679f50-850a-41cf-9c72-430f290290c8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IPolicyConfig2 {
  int GetMixFormat(); int GetDeviceFormat(); int ResetDeviceFormat(); int SetDeviceFormat();
  int GetProcessingPeriod(); int SetProcessingPeriod(); int GetShareMode(); int SetShareMode();
  int GetPropertyValue(); int SetPropertyValue();
  [PreserveSig] int SetDefaultEndpoint([MarshalAs(UnmanagedType.LPWStr)] string id, int role);
  [PreserveSig] int SetEndpointVisibility([MarshalAs(UnmanagedType.LPWStr)] string id, int visible);
}

[ComImport, Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9")]
class CPolicyConfigClient2 {}

public static class Endpoint {
  public static int Visible(string id, bool on) { return ((IPolicyConfig2)new CPolicyConfigClient2()).SetEndpointVisibility(id, on ? 1 : 0); }
  public static int Default(string id, int role) { return ((IPolicyConfig2)new CPolicyConfigClient2()).SetDefaultEndpoint(id, role); }
}
'@

if ($Mode -eq 'off') {
  # Make Game the default for every role first, so nothing falls back to Chat.
  foreach ($role in 0,1,2) { "default role $role -> game hr=$([Endpoint]::Default($game, $role))" }
  "chat output off hr=$([Endpoint]::Visible($chat, $false))"
} else {
  "chat output on hr=$([Endpoint]::Visible($chat, $true))"
}

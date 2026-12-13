# Turns non-Arctis sound outputs off or back on.
# Usage (run as admin):  .\devices.ps1 off   |   .\devices.ps1 on
param([ValidateSet('off','on')][string]$Mode = 'off')

# Endpoints (single outputs) and whole virtual devices that are not the Arctis.
# Parent devices first: disabling a single endpoint does not hide it from Windows audio.
$targets = @(
  @{ Name = 'NVIDIA High Definition Audio (monitor sound)'; Id = 'HDAUDIO\FUNC_01&VEN_10DE&DEV_0091&SUBSYS_1043866A&REV_1001\5&142E230E&0&0001' }
  @{ Name = 'Realtek(R) Audio (motherboard sound)';        Id = 'HDAUDIO\FUNC_01&VEN_10EC&DEV_1168&SUBSYS_104387C5&REV_1001\5&FA2E408&0&0001' }
  @{ Name = 'Sonic Studio Virtual Mixer (device)';         Id = 'SWD\DRIVERENUM\{1B98EF90-CA0E-11E7-8F1A-0800200C9A66}#AVOLUTESS3VAD&6&4DB1A44&0' }
  @{ Name = 'Odyssey G50A (monitor speakers)';  Id = 'SWD\MMDEVAPI\{0.0.0.00000000}.{AE4F842A-0D5C-46CF-90D2-755E1E3D8657}' }
  @{ Name = 'Realtek Digital Output';           Id = 'SWD\MMDEVAPI\{0.0.0.00000000}.{2BF9C31C-F10B-4775-B66C-25522981BFDF}' }
  @{ Name = 'Sonic Studio Virtual Mixer';       Id = 'SWD\MMDEVAPI\{0.0.0.00000000}.{F9B06448-55A8-4FB5-A083-D7EA744AAF70}' }
  @{ Name = 'Steam Streaming Speakers';         Id = 'ROOT\STEAMSTREAMINGSPEAKERS\0000' }
  @{ Name = 'Steam Streaming Microphone';       Id = 'ROOT\STEAMSTREAMINGMICROPHONE\0000' }
  @{ Name = 'Oculus Virtual Audio Device';      Id = 'ROOT\MEDIA\0000' }
)

$log = Join-Path $PSScriptRoot 'devices.log'
"=== $(Get-Date -Format s) mode=$Mode ===" | Out-File $log -Append -Encoding utf8
foreach ($t in $targets) {
  try {
    $dev = Get-PnpDevice -InstanceId $t.Id -ErrorAction Stop
    if ($Mode -eq 'off') { Disable-PnpDevice -InstanceId $t.Id -Confirm:$false -ErrorAction Stop }
    else                 { Enable-PnpDevice  -InstanceId $t.Id -Confirm:$false -ErrorAction Stop }
    "OK    $($t.Name)" | Tee-Object -FilePath $log -Append
  } catch {
    "FAIL  $($t.Name): $($_.Exception.Message)" | Tee-Object -FilePath $log -Append
  }
}

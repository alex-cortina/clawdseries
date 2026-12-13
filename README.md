# clawdseries

A small Windows tray app for the Arctis Pro Wireless headset and base station, written in Rust.
It is a personal hobby project, used in place of the vendor software.

It does these things:
- Changes headset settings: EQ presets, DTS Headphone:X, volume limiter, sidetone, auto-off, mic LED, Bluetooth options.
- Shows the headset and spare battery levels (the headset % is an estimate).
- Draws an animated pixel Clawd on the base station OLED screen.
- Starts with Windows in the tray.

Not affiliated with or endorsed by SteelSeries. "Arctis" is a SteelSeries trademark.

## Build

```powershell
cd arctis
cargo build --release
```

The exe is `arctis\target\release\arctis.exe`. Run it with `--tray` to start hidden in the tray, or `--quit` to close a running copy cleanly.

## Folders

- `arctis/` – the app source.
- `tools/` – PowerShell scripts used while testing the hardware.
- `art/` – pixel art versions, the logo and layout mockups.

# clawdseries

<img src="screenshot.png" alt="clawdseries settings window" width="300">

**Arctis Pro Wireless Â· Windows tray app Â· Rust Â· Version 0.1.0**

A small Windows tray app for the Arctis Pro Wireless headset and its base station.
It is a personal hobby project, used in place of the vendor software.
It changes the headset settings, shows the battery, and draws an animated pixel Clawd on the base station screen.

Not affiliated with or endorsed by SteelSeries. "Arctis" is a SteelSeries trademark.

## Features

- Changes headset settings: EQ presets, DTS Headphone:X, volume limiter, sidetone, auto-off, mic LED, Bluetooth options, and the base station screen.
- Saves four preset tabs (Clawd, Game, Music, Cinema), each with its own settings.
- Shows the headset battery. The percent is an estimate that learns how long each of the base station's 4 bars lasts.
- Draws an animated pixel Clawd on the base station screen.
  He sleeps when no sound plays, and keeps the screen's burned-in areas dark.
- Starts with Windows in the tray.

## Requirements

- Windows 10 or 11, with the WebView2 runtime (Windows 11 has it already).
- An Arctis Pro Wireless headset and base station, connected by USB.
- [Rust](https://rustup.rs) to build the app.

## Install

1. Get the code and build the app:
   ```powershell
   git clone https://github.com/alex-cortina/clawdseries.git
   cd clawdseries\arctis
   cargo build --release
   cargo test --release
   ```
2. Copy `target\release\arctis.exe` to any folder.
   You can give it any name, such as `clawdseries.exe`.
3. Run it. Use `--tray` to start hidden in the tray.

All command-line options are listed at the top of `arctis/src/main.rs`.

## Uninstall

1. Turn off "Start with Windows" in the tray menu.
2. Close the app with `clawdseries.exe --quit`.
3. Delete the exe and its data files next to it:
   `arctis-settings.txt`, `arctis-profiles.json`, `arctis-battery.txt` and `arctis-oled.txt`.

## How it works

The app talks to the base station over USB HID.
The USB commands come from [HeadsetControl](https://github.com/Sapd/HeadsetControl) and
[Arctis-Sound-Manager](https://github.com/loteran/Arctis-Sound-Manager), and were checked on the real base station.
A test in `settings.rs` pins the exact bytes, so a change to them cannot slip in by mistake.

The base station screen is 128 x 48 pixels.
The app takes the screen, sends a full frame of Clawd, and gives the screen back.
It moves the picture by 1 pixel every 2 minutes, and keeps burned-in areas dark.

| File | What it does |
| --- | --- |
| `arctis/src/main.rs` | Command-line options, one-copy-at-a-time check, the data files next to the exe |
| `arctis/src/ui.rs` | The window (WebView2), the tray icon and menu, and the messages between the page and Rust |
| `arctis/src/ui.html` | The settings page and the animated Clawd in the window |
| `arctis/src/settings.rs` | The settings, their file, and the USB commands that send them |
| `arctis/src/battery.rs` | Battery reads and the learning percent estimate |
| `arctis/src/oled.rs` | Clawd on the base station screen |
| `arctis/src/hid.rs` | USB HID access to the base station |
| `arctis/src/audio.rs` | DTS Headphone:X switch and the sound meters |
| `arctis/src/startup.rs` | "Start with Windows" |
| `arctis/src/logo.rs` | The app icon, drawn in code (also used by `build.rs` for the exe icon) |
| `arctis/src/win.rs` | Small shared Windows helpers |
| `tools/` | PowerShell scripts used while testing the hardware |

## Credits

Made by Alex ([github.com/alex-cortina](https://github.com/alex-cortina)).\
AI (Claude) assisted with reverse engineering and code.\
I designed, tested, and reviewed every line.

If this app helped you, you can [buy me a coffee](https://buymeacoffee.com/alexcortina).

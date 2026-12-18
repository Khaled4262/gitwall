# gitwall

A small, free live wallpaper player for Windows 10 and 11. It plays shaders, animated scenes, web pages, videos and pictures behind your desktop icons, one per monitor. It's a download of about 2 MB with no installer, and it pauses itself when you don't need it.

![Koi Pond](wallpapers/koi-pond/preview.jpg)

Three wallpapers come built in:

- **Koi Pond**: koi in clear blue water that swim away from your mouse. Double-click a lily pad to flip it over to a quote or a fact.
- **Inside the Machine**: the motherboard of a flagship PC. Its fans speed up and data races faster as your CPU, graphics card, memory and network work harder.
- **Vinyl**: a record player that spins while music plays in any app, with the song's cover, title and artist on the label. Its knob sets the PC's volume, once you allow it.

## Features

- Plays WGSL shaders, scenes, HTML wallpapers, videos, pictures and websites, and Lively Wallpaper `.zip` files with their settings
- Music-reactive: gitwall hears what your PC plays, never the microphone
- Private: wallpapers run offline, and one you add gets the internet or live data, such as the playing song, only once you allow it
- A different wallpaper on each monitor, or a new one every 1, 3 or 24 hours
- A control panel in the tray with light and dark themes. **Ctrl K** opens a command box that runs everything in it from the keyboard
- Pauses behind full-screen apps, on battery and while the screen is locked, and frees memory while paused
- Portable: settings are saved next to the exe

## Install

1. Download `gitwall-<version>.zip` from [Releases](https://github.com/Khaled4262/gitwall/releases) and extract it.
2. Run `gitwall.exe`. If Windows SmartScreen appears, click **More info**, then **Run anyway** (the app is not code-signed).
3. The control panel opens. Open it again from the Start menu or the tray icon.

To check that GitHub built a zip from the released code, run `gh attestation verify gitwall-<version>.zip --repo Khaled4262/gitwall`. To update, run the new `gitwall.exe`: it replaces the running copy. gitwall needs the Microsoft Edge WebView2 Runtime, which Windows 10 and 11 already include.

## Using it

- **All displays** shows the wallpaper on every monitor. **Display 1**, **Display 2** and so on show it on that display alone, and clicking a wallpaper then changes that display.
- Drop files on the panel, or click **Add files**, to add your own. Closing the panel leaves the wallpaper running.
- **Hold to quit** at the bottom of the panel stops it (your desktop shortcut stays). The tray icon's **Quit** does the same.
- If a wallpaper doesn't fill a screen, attach `gitwall-log.txt` from the gitwall folder to an [issue](https://github.com/Khaled4262/gitwall/issues). It holds your monitors' sizes and scaling and any problem gitwall found, with your user name left out.

## Uninstall

In the panel, open **More** and hold **Hold to delete** until it fills. gitwall puts your Windows wallpaper back, quits, and removes its shortcuts, its start with Windows and its data in `%LOCALAPPDATA%\gitwall`. Then delete the gitwall folder, which holds the exe, your settings and the wallpapers you added.

## Making wallpapers

A wallpaper is a file or a folder inside `wallpapers/`: a WGSL shader, a `scene.json`, a web page, a video, a picture or a website (a `.url` shortcut). [docs/format.md](docs/format.md) describes every format, and [docs/cookbook.md](docs/cookbook.md) has short recipes.

The clock and calendar are drawn by gitwall over any wallpaper, so wallpapers never see your events. The calendar reads `calendar.json` next to the exe:

```json
{ "events": [
  { "title": "Dentist", "start": "2026-12-11T15:00", "end": "2026-12-11T16:00" },
  { "title": "Holiday", "start": "2026-12-25", "allDay": true }
] }
```

## Building

gitwall is written in Rust. On Windows, with the MSVC toolchain, run `cargo build --release`. [CONTRIBUTING.md](CONTRIBUTING.md) covers testing, the layout of the code, packaging and releases, and [TESTING.md](TESTING.md) lists the checks before a release.

## More

[SECURITY.md](SECURITY.md) · [PRIVACY.md](PRIVACY.md) · [CHANGELOG.md](CHANGELOG.md) · MIT [license](LICENSE)

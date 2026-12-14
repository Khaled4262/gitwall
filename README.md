# gitwall

A small, free live wallpaper player for Windows 10 and 11. It plays web pages, videos and pictures behind your desktop icons, one per monitor, and stays out of the way: a download under 1 MB, no installer, and it pauses itself when you don't need it.

![Koi Pond](wallpapers/koi-pond/preview.jpg)

Two wallpapers come built in:

- **Koi Pond**: koi in clear blue water. They swim away from your mouse, and double-clicking a lily pad flips it over to show a quote or a fact.
- **Inside the Machine**: a working motherboard with spinning fans, RGB lighting and data racing between the CPU, memory, SSD and graphics card. Hover over a part to see what it does.

## Features

- Plays HTML wallpapers, videos (`.mp4`, `.webm`), pictures (`.jpg`, `.png`, `.gif`, `.webp`) and websites
- Works with [Lively Wallpaper](https://github.com/rocksdanister/lively) `.zip` wallpapers, including their settings
- A different wallpaper on each monitor
- Control panel in the tray: frame rate, brightness, desktop icons on or off, clock, calendar, and mouse interaction
- Pauses behind full-screen or maximized apps and on battery, and frees memory while paused
- Portable: settings are saved next to the exe, so you can copy the folder to another PC

## Install

1. Download `gitwall-<version>.zip` from [Releases](https://github.com/Khaled4262/gitwall/releases) and extract it.
2. Run `gitwall.exe`. If Windows SmartScreen appears, click **More info**, then **Run anyway** (the app is not code-signed).
3. The control panel opens. gitwall adds itself to the Start menu, and **More > Shortcut on the desktop** adds a desktop icon.

Open gitwall from the Start menu, the desktop shortcut or the tray icon to get back to the panel. Choose a display at the top (if you have more than one), then click a wallpaper to switch to it. Closing the panel leaves the wallpaper running. To stop gitwall, right-click the tray icon and choose **Quit**.

To update, run the new `gitwall.exe`. It replaces the running copy by itself.

If a wallpaper doesn't fill a screen, attach `gitwall-log.txt` from the gitwall folder to an [issue](https://github.com/Khaled4262/gitwall/issues). It lists each monitor and where gitwall placed its window.

gitwall needs the Microsoft Edge WebView2 Runtime, which Windows 10 and 11 already include.

## Making wallpapers

A wallpaper is a file or a folder inside `wallpapers/`:

| What | How |
| --- | --- |
| Web page | a folder with `index.html` |
| Video or picture | the file itself |
| Website | a Windows `.url` shortcut (or use **+ Website** in the panel) |

A folder can also include:

- `LivelyInfo.json` with `Title`, `FileName` and `Thumbnail`
- `LivelyProperties.json`, which describes settings (`slider`, `checkbox`, `dropdown`, `color`, `textbox`, `button`) that the panel shows
- `preview.jpg`, used as the thumbnail

When a setting changes, gitwall calls `window.livelyPropertyListener(name, value)` in the page. It also calls it once on load for every setting. Mouse moves and left clicks on the desktop reach the page as normal pointer events.

## Calendar

The calendar reads `calendar.json` next to the exe:

```json
{ "events": [ { "title": "Dentist", "start": "2026-12-11T15:00", "end": "2026-12-11T16:00", "allDay": false } ] }
```

Other sources, such as Google Calendar, can be added by implementing `calendar::Source`.

## Building

gitwall is written in Rust using [wry](https://github.com/tauri-apps/wry) (WebView2), [tao](https://github.com/tauri-apps/tao) and [tray-icon](https://github.com/tauri-apps/tray-icon).

On Windows, with the MSVC toolchain:

```
cargo build --release
```

`cargo test` runs the unit tests. Before a release, follow [TESTING.md](TESTING.md): an automatic check of the running app, then a short manual list.

From Linux, cross-compile and package with mingw-w64:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64 zip
./scripts/package.sh
```

The package script builds `dist/gitwall-<version>.zip` with `gitwall.exe`, the `WebView2Loader.dll` it needs (from the `webview2-com-sys` crate) and a short `README.txt`. The version comes from `Cargo.toml`, and the script keeps local folder paths out of the exe, so publish releases built with it.

### Layout

```
src/
  main.rs       startup, tray icon, event loop
  app.rs        wallpapers per monitor, control panel, settings
  desktop.rs    placing windows behind the desktop icons; monitors; full-screen detection
  input.rs      forwards desktop mouse input to wallpapers
  library.rs    the wallpapers folder, built-in wallpapers, importing
  config.rs     saved settings
  calendar.rs   calendar event sources
  system.rs     single running copy, start with Windows, battery
web/            control panel, media player and the overlay injected into wallpapers
wallpapers/     built-in wallpapers (embedded into the exe)
assets/         icon and Windows manifest
scripts/        release packaging and the app check
```

## License

MIT. See [LICENSE](LICENSE).

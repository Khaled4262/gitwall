# gitwall

A small, free live wallpaper player for Windows 10 and 11. It plays shaders, animated scenes, web pages, videos and pictures behind your desktop icons, one per monitor, and stays out of the way: a download of about 2 MB, no installer, and it pauses itself when you don't need it.

![Koi Pond](wallpapers/koi-pond/preview.jpg)

Seven wallpapers come built in:

- **Koi Pond**: koi in clear blue water. They swim away from your mouse, and double-clicking a lily pad flips it over to show a quote or a fact.
- **Inside the Machine**: a working motherboard that shows how busy your own PC is. The fans speed up and data races faster as your CPU, graphics card, memory and network work harder, and hovering over a part shows its name and live reading.
- **Vinyl**: a record player that spins while music plays in any app, such as Spotify, a browser or Media Player. The song's cover, title and artist are on the label.
- **Aurora**: northern lights over a still lake.
- **Tide**: slow layers of colour that roll past and part around your mouse.
- **Fireflies**: a summer night over the hills. The fireflies scatter from your mouse, and the hills shift as it moves.
- **Spectrum**: bars that dance to whatever your PC is playing, over a sun that swells with the bass.

Aurora, Tide and Spectrum are shaders and Fireflies is a scene: gitwall draws these on the graphics card itself, with about a third of the memory of a web wallpaper and a few percent of one processor core. Still pictures are lighter still: gitwall shows them as a single bitmap that uses almost no processor time and about 15 MB.

## Features

- Plays WGSL shaders, scenes, HTML wallpapers, videos (`.mp4`, `.webm`), pictures (`.jpg`, `.png`, `.gif`, `.webp`) and websites
- Music-reactive wallpapers: gitwall hears what your PC plays (it never uses the microphone)
- Wallpapers run offline, and a wallpaper you add gets the internet or live data, such as the playing song, only once you allow it
- Works with [Lively Wallpaper](https://github.com/rocksdanister/lively) `.zip` wallpapers, including their settings
- A different wallpaper on each monitor, or a new one every 15 minutes, hour or day
- Control panel in the tray: frame rate, brightness, desktop icons on or off, clock, calendar, and mouse interaction. It follows Windows' light or dark mode, works by keyboard, and stays still when Windows' animation effects are off
- Pauses behind full-screen or maximized apps, on battery, while the screen is locked and over Remote Desktop, and frees memory while paused
- Reloads a web wallpaper by itself if its page crashes or stops responding, and leaves out a wallpaper that keeps crashing until you choose it again
- Portable: settings are saved next to the exe, so you can copy the folder to another PC

## Install

1. Download `gitwall-<version>.zip` from [Releases](https://github.com/Khaled4262/gitwall/releases) and extract it.
2. Run `gitwall.exe`. If Windows SmartScreen appears, click **More info**, then **Run anyway** (the app is not code-signed).
3. The control panel opens. gitwall adds itself to the Start menu (again only if that shortcut is gone or opens another copy), and **More > Shortcut on the desktop** adds a desktop icon.

To check that a zip was built by gitwall's own release workflow from the released code, run `gh attestation verify gitwall-<version>.zip --repo Khaled4262/gitwall` with the [GitHub CLI](https://cli.github.com).

Open gitwall from the Start menu, the desktop shortcut or the tray icon to get back to the panel. Choose a display at the top (if you have more than one), then click a wallpaper to switch to it. To add your own, drop the files on the panel or click **Add files**. Closing the panel leaves the wallpaper running. To stop gitwall, right-click the tray icon and choose **Quit**.

To update, run the new `gitwall.exe`. It replaces the running copy by itself, or says so if that copy doesn't close.

If a wallpaper doesn't fill a screen, attach `gitwall-log.txt` from the gitwall folder to an [issue](https://github.com/Khaled4262/gitwall/issues). It holds gitwall's version, which kind of desktop Windows has, each monitor's name, size, position and scaling and where gitwall placed its window, and any problem, such as a wallpaper it left out and why: one that crashed or froze gitwall while loading isn't loaded at the next start, and one whose page stopped working three times in a minute isn't loaded again, until you choose it in the panel. Paths in it start at the gitwall folder (`.\`) or your user folder (`%USERPROFILE%`), so it doesn't show your Windows user name. If `gitwall-settings.json` can't be read, gitwall starts with its default settings and keeps the old file as `gitwall-settings.json.bad`.

gitwall needs the Microsoft Edge WebView2 Runtime, which Windows 10 and 11 already include.

## Uninstall

In the panel, open **More** and press and hold **Hold to remove** until it fills. gitwall puts your Windows wallpaper back and quits, and removes its Start menu and desktop shortcuts, its start with Windows, and its data in `%LOCALAPPDATA%\gitwall`: its pages, the browser profiles its wallpapers ran in, and the names of wallpapers it was loading. Then delete the gitwall folder, which holds `gitwall.exe`, your settings and the wallpapers you added. gitwall writes nowhere else.

## Making wallpapers

A wallpaper is a file or a folder inside `wallpapers/`: a WGSL shader, a `scene.json` with layers and particles, a web page, a video, a picture or a website. Folders can carry Lively's `LivelyInfo.json` and `LivelyProperties.json`, so their settings show in the panel, web pages can follow the CPU, the playing song and the music, and shaders and scenes the music too. [docs/format.md](docs/format.md) describes every format, and [docs/cookbook.md](docs/cookbook.md) has short shader and scene recipes to start from.

## Calendar

The calendar reads `calendar.json` next to the exe:

```json
{ "events": [
  { "title": "Dentist", "start": "2026-12-11T15:00", "end": "2026-12-11T16:00" },
  { "title": "Holiday", "start": "2026-12-25", "allDay": true }
] }
```

Times are local. An all-day event needs only its date. gitwall reads the file only while the calendar is on, and draws the clock and calendar itself over any wallpaper, so wallpapers and websites never see your events.

Other sources, such as Google Calendar, can be added by implementing `calendar::Source`.

## Building

gitwall is written in Rust using [wry](https://github.com/tauri-apps/wry) (WebView2), [tao](https://github.com/tauri-apps/tao), [tray-icon](https://github.com/tauri-apps/tray-icon) and [wgpu](https://wgpu.rs) (Direct3D 12).

On Windows, with the MSVC toolchain:

```
cargo build --release
```

`cargo test` runs the unit tests. Before a release, follow [TESTING.md](TESTING.md): an automatic check of the running app, a measurement of every built-in wallpaper, then a short manual list.

To make the release zip on Windows, from a checkout with no uncommitted changes (add `-AllowDirty` to package them anyway, for a test):

```
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

From Linux, cross-compile and package with mingw-w64:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64 zip
./scripts/package.sh
```

Both scripts build `dist/gitwall-<version>.zip` with `gitwall.exe`, an empty `calendar.json` and a short `README.txt`. The Linux build also needs `WebView2Loader.dll` next to the exe, so it adds that too, and it lacks the Windows build's hardening: the C runtime built in, Control Flow Guard, shadow stacks, and DLLs from System32 only, which `package.ps1` checks the exe for. The version comes from `Cargo.toml`, and the scripts keep local folder paths out of the exe, so publish releases built with them, preferably with `package.ps1`, as the release job does.

### Layout

```
crates/
  gitwall-host/     the app, gitwall.exe
    src/
      main.rs       startup, tray icon, event loop
      app.rs        wallpapers per monitor, control panel, settings
      native.rs     runs shader and scene wallpapers, one drawing thread per monitor
      picture.rs    shows still pictures without a page or the graphics card
      desktop.rs    placing windows behind the desktop icons; monitors; full-screen detection
      input.rs      forwards desktop mouse input to wallpapers
      library.rs    the wallpapers folder, built-in wallpapers, importing
      feeds.rs      live system readings, the playing song and audio levels
      audio.rs      hears what the PC plays and splits it into 128 levels
      clock.rs      the clock and calendar over shader and scene wallpapers
      config.rs     saved settings
      calendar.rs   calendar event sources
      system.rs     single running copy, start with Windows, battery
      bench.rs      --bench: measures every built-in wallpaper
    web/            control panel, media player and the overlay injected into wallpapers
    assets/         icon and Windows manifest
  gitwall-render/   GPU drawing with wgpu: shaders and sprites
  gitwall-scene/    scene files: layers, keyframes, parallax and particles; no GPU code
wallpapers/         built-in wallpapers (embedded into the exe)
docs/               the wallpaper formats
scripts/            release packaging and the app check
```

## Security and privacy

See [SECURITY.md](SECURITY.md) for what gitwall guards against and how to report a security problem privately, and [PRIVACY.md](PRIVACY.md) for what gitwall keeps and what wallpapers see.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to build, test and propose changes, and [CHANGELOG.md](CHANGELOG.md) for what changed in each release.

## License

MIT. See [LICENSE](LICENSE).

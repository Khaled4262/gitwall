# gitwall

[![CI](https://github.com/Khaled4262/gitwall/actions/workflows/ci.yml/badge.svg)](https://github.com/Khaled4262/gitwall/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Khaled4262/gitwall)](https://github.com/Khaled4262/gitwall/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A small, free live wallpaper player for Windows 10 and 11.

![Koi Pond, one of the three built-in wallpapers](wallpapers/koi-pond/preview.jpg)
*Figure: Koi Pond playing behind the desktop icons.*

## What is this?

gitwall plays shaders, animated scenes, web pages, videos and pictures behind your desktop icons, one per monitor. It is a 2 MB portable download with no installer, and it pauses itself behind full-screen apps, on battery and while the screen is locked. Web wallpapers run offline, and get the internet or live data only once you allow it.

## Quick start

1. Download `gitwall-<version>.zip` from [Releases](https://github.com/Khaled4262/gitwall/releases) and extract it.
2. Run `gitwall.exe`. If SmartScreen appears, click **More info**, then **Run anyway** (the app is not code-signed).
3. The control panel opens. Reopen it from the tray icon or the Start menu.

Requires the Microsoft Edge WebView2 Runtime, which Windows 10 and 11 include. To update, run the new `gitwall.exe`: it replaces the running copy. To verify a download, run `gh attestation verify gitwall-<version>.zip --repo Khaled4262/gitwall`.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/panel-light.png">
  <img alt="The control panel: a model of two displays lighting the wall around them, the wallpapers below and the settings beside" src="docs/screenshots/panel-dark.png">
</picture>

*Figure: the control panel. The model shows your own displays, lit by the wallpaper on each.*

- The first time you start gitwall, a guided tour shows you around, and you can try each control as it comes up. Press **Esc** to leave, and start it again from **App > Guided tour**.
- Click a wallpaper to play it on every display. To give one display its own, click that display in the model first, or drag a wallpaper onto it. **Only on Display 1** turns the others off, and **All displays** selects them all again.
- Drop files on the panel, or click **Add wallpaper**, to add your own: `.wgsl`, `scene.json`, web pages, videos, pictures, `.url` shortcuts and Lively Wallpaper `.zip` files.
- **Ctrl K** searches every wallpaper, setting and action, all from the keyboard.

![Search open over the panel, listing wallpapers and actions](docs/screenshots/search.png)
*Figure: Ctrl K. Type to narrow the list, and press Enter to run the choice.*

- Closing the panel leaves your wallpapers playing. **App > Quit gitwall** stops them. **App > Hold to uninstall** removes gitwall's shortcuts, start with Windows and data (`%LOCALAPPDATA%\gitwall`), then you delete the folder.

Built in: **Koi Pond** (fish that swim away from your mouse), **Inside the Machine** (a PC motherboard that reacts to your CPU, graphics card, memory and network use) and **Vinyl** (a record player that shows the song playing in any app, with a knob for the PC's volume).

## How it works

```mermaid
flowchart LR
    Tray["Tray icon and control panel"] --> App["App: settings and wallpapers per monitor"]
    App --> Desktop["Windows behind the desktop icons"]
    App --> Native["Shaders and scenes, drawn with wgpu"]
    App --> Web["Web pages and videos, in WebView2"]
    App --> Pic["Pictures"]
    Feeds["Live data: system use, song, sound levels"] --> Consent{"Web page allowed by the user?"}
    Consent -- yes --> Web
    Feeds -- "sound levels only, never leave gitwall" --> Native
```
*Figure: one app places a window per monitor and fills it with the kind of wallpaper chosen. Live data reaches a web page only through the permission check; the built-in ones come allowed.*

```mermaid
sequenceDiagram
    participant W as Wallpaper
    participant A as gitwall
    participant U as User
    W->>A: Is shown, asks for live data in LivelyInfo.json
    A->>U: Shows a question, Don't allow is the default
    U-->>A: Allow
    A->>W: Reloads it, now with the data it asked for
    loop While shown and not paused
        A->>W: Sends readings, the song, sound levels
    end
```
*Figure: a wallpaper gets live data only after the user allows it, and again after any of its files change.*

The code is a Cargo workspace: `gitwall-host` (the app), `gitwall-render` (GPU drawing with wgpu) and `gitwall-scene` (layers, keyframes and particles). [CONTRIBUTING.md](CONTRIBUTING.md) has the file-by-file layout.

## Configuration

There are no environment variables. Settings are in the panel and saved to `gitwall-settings.json` next to the exe, so the folder is portable.

| Setting | Default |
| --- | --- |
| Frame rate (30, 60, 120 or Max) | 30 |
| Brightness | 100% |
| Desktop icons | on |
| Clock, Calendar | off |
| Mouse interaction | on |
| Rotate wallpapers (Off, Hourly, 3 hours or Daily) | Off |
| Pause when covered, Pause on battery | on |
| Theme (System, Light or Dark) | System |

The calendar reads `calendar.json` next to the exe. gitwall draws the events itself, so wallpapers never see them:

```json
{ "events": [
  { "title": "Dentist", "start": "2026-12-11T15:00", "end": "2026-12-11T16:00" },
  { "title": "Holiday", "start": "2026-12-25", "allDay": true }
] }
```

`gitwall.exe --bench [seconds]` shows each built-in wallpaper in turn and writes its CPU, graphics card and memory use to `gitwall-bench.txt`. If a wallpaper doesn't fill a screen, attach `gitwall-log.txt` to an [issue](https://github.com/Khaled4262/gitwall/issues).

## Making wallpapers

A wallpaper is a file or folder in `wallpapers/`. [docs/format.md](docs/format.md) describes every format and the live data a page can ask for, and [docs/cookbook.md](docs/cookbook.md) has short shader and scene recipes. The smallest shader, saved as `wallpapers/wash.wgsl`:

```wgsl
fn wallpaper(pixel: vec2f) -> vec3f {
    let uv = pixel / globals.resolution;
    return 0.5 + 0.4 * cos(globals.time * 0.1 + uv.xyx * 2.0 + vec3f(0.0, 2.0, 4.0));
}
```

## Development

Needs Windows 10 or 11 and Rust with the MSVC toolchain (`rust-toolchain.toml` pins the version).

```
cargo build --release
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release
powershell -ExecutionPolicy Bypass -File scripts\check.ps1   # runs the app on your desktop, ~2 minutes
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 # builds dist\gitwall-<version>.zip
```

CI runs the first four plus a dependency check. [TESTING.md](TESTING.md) lists the checks before a release.

## Contributing

Work on a branch, keep commits small, and open a pull request against `main`. [CONTRIBUTING.md](CONTRIBUTING.md) has the details. Report security problems privately, as [SECURITY.md](SECURITY.md) describes. See also [PRIVACY.md](PRIVACY.md), [TERMS.md](TERMS.md), [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) (rebuild it with `scripts\licenses.ps1` after changing a dependency) and [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE). The panel's **App** tab shows the privacy policy, terms, this license and the dependencies' licenses from inside the exe, with no internet.

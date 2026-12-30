# Changelog

All notable changes to gitwall are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Security

- A permission you turn off stays off after a restart even if gitwall couldn't save its settings. The panel says when a choice isn't saved and lets you try again.
- gitwall starts no offline page unless the setting that keeps it offline is in place, and shows no page if the WebView2 Runtime is too old to stop links from opening other apps. It says what to do instead.
- If files from last time can't be deleted at the start, such as crash reports, gitwall says so, uses new folders and deletes the old ones later. It opens the panel only once all of the panel's files are written.

### Fixed

- gitwall says when it can't save its settings, show a page or open its panel, instead of doing nothing.

## [0.1.4] - 2026-12-24

### Added

- The control panel shows a working model of your displays, to scale and where they stand. The clock, calendar, desktop icons, brightness and pause show on it as they do on your desktop, and the panel takes its light and color from the wallpapers playing on it.
- Drag a wallpaper onto a display in the model to play it there.
- A dot below the frame rate moves at the rate you choose, so you can see the difference before you keep it.

### Security

- A website wallpaper loads only once you allow its address, including one added with an earlier version, and a changed address asks again. After **Don't allow**, choose the website again to be asked again.
- gitwall refuses website wallpapers at addresses for this PC or the local network, and keeps websites and web wallpapers with **Internet** on off both.
- Website tiles say which website they are, and each website has an **Internet** switch.
- A zip unpacks only the files a wallpaper is made of, and marks its scripts as downloaded.
- Settings, shader and scene files have size limits, so a crafted one can't stall gitwall.
- After Windows restarts the graphics card, gitwall starts its wallpapers again, or turns off the one that may have caused it.
- What you allow wallpapers is now saved for your Windows account only. After this update, added wallpapers ask once again for live data, and you turn **Internet** on again for them.
- Wallpapers can't open message boxes, a page whose files change starts over, and **Open folder** always opens Windows' own Explorer.
- gitwall no longer deletes the folders of built-in wallpapers from earlier versions.

### Changed

- The control panel is new: wider, with its own title bar, and with settings under **Wallpaper**, **Desktop**, **Power** and **App**.
- Controls, messages, the tray menu and the guided tour have clearer names and words. For example, **Add files** is now **Add wallpaper**, **Change wallpaper** is **Rotate wallpapers**, and **Hold to delete** is **Hold to uninstall**.
- **Quit gitwall** takes one click instead of a hold. Uninstalling still takes a hold.
- The app icon is new: a display lighting up a dark wall.
- Problems with a wallpaper show inside the panel instead of in a message box.
- The question about live data names each kind the way the panel's switches do.
- The control panel and the built-in wallpapers ask less of the graphics card, so the panel is smoother beside them.
- Inside the Machine is drawn with WebGL 2, in less than half the processor time and with less memory. Where no graphics card can do that, it shows a still picture.

### Fixed

- Choosing a display in the panel no longer turns the other displays off, so each display can have a wallpaper of its own.
- Choosing a built-in wallpaper for the first time no longer freezes the panel for up to half a second.
- The mouse no longer waits for gitwall while gitwall is busy, such as while it copies a large video you add.
- Dragging the brightness slider saves the settings once, when it stops, instead of at every step.
- Vinyl draws its record again after the graphics driver restarts.

## [0.1.3] - 2026-12-21

### Changed

- The interactive tour highlights controls as you try them and adapts to your monitor setup. Choose **Take a tour** to replay it.
- Koi Pond, Vinyl and Inside the Machine have more detailed visuals and updated previews.

### Fixed

- Inside the Machine now highlights the component under the pointer as the camera moves, including on displays with Windows scaling enabled.
- Importing a wallpaper ZIP preserves neighboring folders with similar names.
- If gitwall cannot read all of a wallpaper's files, it no longer reuses the wallpaper's saved permissions.

## [0.1.2] - 2026-12-21

### Added

- **Privacy and terms** in **More** shows the privacy policy, the new terms of use (`TERMS.md`), the MIT license and the licenses of gitwall's dependencies. They are built into the exe, so they open offline. `scripts\licenses.ps1` rebuilds the dependency list.
- A short tour the first time gitwall starts, in the same style as the control panel. It is shown once and remembered in `gitwall-settings.json`.

### Changed

- Inside the Machine has a cinematic finish: lit from the top left with soft shadows and brushed metal, light from the RGB parts spilling onto the board, haze from the key light, glow around what shines, soft focus toward the edges, a slow camera drift, drifting dust, a warm and cool grade, a vignette and film grain. **Cinematic finish** in its settings turns the glow, focus and grain off.
- A Koi Pond lily pad flips back once its message has had time to be read, and clicking it flips it back at once. The message follows the pad.
- The panel's spacing follows one scale of 4, 8, 12 and 16 px.

## [0.1.1] - 2026-12-18

### Added

- **Hold to quit** in the control panel, which keeps your desktop shortcut, closes gitwall, and also makes sure it ends if a browser process won't stop. Hold **Delete gitwall from this PC** to remove it for good.
- **Ctrl K** opens a command box that runs everything in the panel from the keyboard.
- A theme button and a pause button of icons that fold into each other, at the top of the panel. The panel's colors are black (#0F1115), white (#FAFAFA) and blue (#2563EB).
- A color picker for Inside the Machine's lights.
- Vinyl's knob sets the PC's volume, once you allow **Your PC's volume** (a new permission, asked like the others). Pages ask for it with `--volume`.
- A light and a dark theme that follow Windows until you press the theme button.
- The frame rate is a slider with marks at 30, 60, 120 and Max, and its dot clings to them. Brightness is a slider of the same kind.
- Switches can be dragged as well as clicked, and settle with a small bounce. The panel's page stretches a little past its ends and springs back.

### Changed

- **Wallpaper permissions** moved into **More**, and **Screen** into **Wallpaper settings**. **Change wallpaper** offers Off, 1 hour, 3 hours and 24 hours. The dotted background is gone.
- **Remove gitwall from this PC** is now **Delete gitwall from this PC**.
- Inside the Machine's lights are a color picker (or a rainbow), and its settings for frame rate, live readings, data activity and fan speed are gone: the one frame-rate slider at the top of the panel covers every wallpaper.
- **Display 1**, **Display 2** and so on in the panel show the wallpaper on that display alone, and **All displays** shows it on all of them.
- Inside the Machine shows a flagship build: a 24-core CPU, 192 GB of DDR5, a PCIe 5.0 SSD under a heatsink and a 32 GB graphics card.

### Removed

- The Aurora, Fireflies, Spectrum and Tide wallpapers. gitwall deletes their folders from `wallpapers/` at its next start, unless you changed them. Shaders and scenes still work, and the cookbook has recipes.
- **+ Website** in the panel. A `.url` shortcut in `wallpapers/` still adds a website.
- The panel's separate frame-rate setting for Koi Pond.

## [0.1.0] - 2026-12-14

The first release.

### Added

- Seven built-in wallpapers: Koi Pond, Inside the Machine (your PC's own CPU, graphics, memory and network use), Vinyl (shows the song playing in any app), Aurora, Tide, Fireflies and Spectrum (follows the music your PC plays).
- Shaders (WGSL) and scenes (`scene.json` with layers, keyframes, parallax and particles) drawn by gitwall with Direct3D 12, using a few percent of one CPU core.
- Web pages, videos, pictures, websites and Lively Wallpaper `.zip` files as wallpapers, with their settings.
- Music-reactive wallpapers from the sound the PC plays: Lively's `--audio`, `audio(band)` in shaders and `music` in scene layers.
- A different wallpaper on each monitor, or a new one every 15 minutes, hour or day.
- A control panel in the tray for the frame rate, brightness, desktop icons, clock, calendar and mouse interaction. Files dropped on it are added like **Add files**. It follows Windows' light or dark mode, works by keyboard, and stays still when Windows' animation effects are off.
- Pausing behind full-screen and maximized apps, on battery, while the screen is locked and over Remote Desktop. A shader or scene hidden for 30 seconds stops using the graphics card.
- Web wallpapers that crash or stop responding load again by themselves.
- Portable settings, saved next to `gitwall.exe`.
- `--bench`, which measures the CPU, graphics card and memory each built-in wallpaper uses.
- [The wallpaper formats](docs/format.md) and [a cookbook](docs/cookbook.md) for making wallpapers.
- **More > Hold to remove** in the panel removes gitwall's shortcuts, its start with Windows and its data in `%LOCALAPPDATA%\gitwall`, and quits; the README's Uninstall section says what else to delete.

### Security

- The control panel takes orders only from its own page, and can't be sent to another one.
- Websites are https only. **+ Website** adds nothing else, and gitwall leaves out a `.url` shortcut or `LivelyInfo.json` that points anywhere else, saying why.
- The control panel and the media player run only their own scripts and styles, and show pictures and videos only from the wallpapers folder.
- Only the panel window can load the control panel's page. The media player that shows videos and pictures has a host of its own.
- A wallpaper's `LivelyInfo.json` can name only files inside the wallpaper's own folder. gitwall leaves out one that names another file on the PC or a network share, and says why in `gitwall-log.txt` or when it is added.
- A scene shows only pictures from its own folder. One that names any other file doesn't load, and gitwall says why.
- gitwall reads `calendar.json` only while the calendar is on, and draws the clock and calendar over web wallpapers in a window of its own instead of inside the page, so wallpapers and websites never see the events.
- Websites get no live data and no mouse input, whatever their `LivelyInfo.json` asks for.
- A web wallpaper gets live data (the PC's readings, the playing song, sound levels) only after the user allows it. gitwall asks when the wallpaper is added or first shown and again after any of its files change, and **Wallpaper permissions** in the panel has a switch for each. The built-in wallpapers come allowed what they ask for, and nothing can be added under a built-in wallpaper's name.
- Each web wallpaper is served from an address of its own and can load only the files in its own folder, so it can't read other wallpapers, the videos and pictures in the library, or their cache.
- Pages can't download files, use the camera, microphone, location or other devices, open other apps through links, fill in forms with what was typed before, or go anywhere but their own address (websites anywhere on https). Wallpapers run InPrivate, without a right-click menu.
- Web wallpapers run offline: they can't reach the internet, servers on the PC or the local network, or anyone over WebRTC until the user turns on **The internet** for them under **Wallpaper permissions**, which turns off again when their files change. The panel and the media player run offline too.
- A `scene.json` with huge numbers, such as a particle that lives for ever or an emitter with no limit, no longer makes gitwall hang or run out of memory: a scene keeps at most 20,000 particles and starts within a moment.
- A scene picture larger than 8192 pixels on a side gets a message instead of taking all the memory.
- An added zip may unpack to at most 2 GB and 10,000 files, a zip bomb gets a message instead of filling the disk, and links in a zip are left out.
- A shader or scene that takes more than ten seconds to start gets a message instead of freezing gitwall.
- A wallpaper that crashed or froze gitwall while loading is left out at the next start, and a web wallpaper whose page stops working three times in a minute is no longer reloaded, until chosen again in the panel; `gitwall-log.txt` says why.
- A new version no longer runs beside an old copy that doesn't close within ten seconds: it says so and exits.
- Settings that can't be read are kept as `gitwall-settings.json.bad` instead of being written over with the defaults, and `gitwall-log.txt` says why.
- Music-reactive wallpapers read the sound card's samples by their real format, 16- or 32-bit whole numbers or 32-bit floats, and stay still on any other format instead of reading past the sound buffer.
- `gitwall.exe` has the C runtime built in, so it runs without the Visual C++ Redistributable and never loads a `vcruntime140.dll` placed beside it.
- `gitwall.exe` is built with Control Flow Guard and marked for hardware shadow stacks, so Windows stops more attempts to take over a running gitwall.
- gitwall loads Windows DLLs from System32 only, never from its own folder, so a DLL saved next to `gitwall.exe` in Downloads can't run inside it. Shaders are compiled with Windows' own compiler, so gitwall no longer looks for DXC's `dxcompiler.dll`.
- The release zip stores its paths with forward slashes, so it unpacks into a `gitwall` folder with any unzip tool.
- Each release zip has a signed attestation that GitHub built it from the released code; check it with `gh attestation verify`.
- `gitwall-log.txt` writes paths from the gitwall folder (`.\`) or the user's folder (`%USERPROFILE%`), so a log attached to an issue doesn't show the Windows user name.
- gitwall makes its Start menu shortcut only when it's missing or opens another copy, instead of rewriting it at every start over any change made to it.
- Every built-in web wallpaper has a Content Security Policy, as Koi Pond had: it runs only its own script files and loads nothing from anywhere, apart from the cover Vinyl gets with the song.
- Inside the Machine shows the names Windows gives the PC's parts as text, so a name with markup in it can't change the page.
- WebView2 keeps the crash reports of web wallpapers and websites, which hold what the page had in memory, in gitwall's browser profiles, which gitwall empties at every start, instead of sending them to Microsoft.
- **Don't allow** is the default answer when a wallpaper asks for live data, so pressing Enter, like Esc or closing the question, allows nothing.

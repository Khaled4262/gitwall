# Testing

`cargo test` checks the plain logic: wallpaper file types and addresses, file names that would leave a wallpaper's folder, importing zips and the limits on what they unpack to, settings and keeping a broken settings file aside, keeping user folders out of the log, mouse coordinates, screen rectangles, live readings and the sound formats they read, scene files (layers, keyframes, parallax and particles, and that any numbers in them are safe), the size limit on a scene's pictures, leaving out wallpapers that crashed gitwall or keep crashing, not running beside a copy that won't quit, writing a shortcut only when it's missing or opens another program, removing only gitwall's own data, never using a browser profile that couldn't be emptied or panel files that weren't written whole, starting no offline page without its offline setting or before links to other apps are stopped, keeping a permission off after a failed save, shader error messages, and that every recipe in the cookbook compiles. The shader test needs a graphics card.

Two tests need a desktop, which CI may not have, so `cargo test` leaves them out (they are marked `#[ignore]`) and the app check below runs them: that WebView2 keeps crash dumps in gitwall's browser profile, and that only a click on **Allow** allows a wallpaper live data (Enter and Esc answer **Don't allow**). To run them on their own: `cargo test --release -- --ignored`.

Before each release, quit gitwall and any other wallpaper app (such as Lively Wallpaper), minimize or restore any maximized windows (gitwall pauses the wallpaper behind them, which the checks would take for a fault), then run:

```
cargo build --release
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
```

It runs the unit tests that need a desktop, then runs the build from a fresh folder for about two minutes and checks that it starts, fills every monitor exactly, runs only once, keeps the panel on its own page, passes the mouse on, pauses behind a maximized window, plays a video, a picture, a web wallpaper, a shader, a scene and a website (only once allowed), loads a web wallpaper again after its page crashes and keeps the crash dump on the PC until gitwall starts again, draws the calendar over it without the page seeing the events (from a test `calendar.json`), checks that a paused shader stops drawing, sends live system readings and the playing song to the wallpapers that ask for them (with a silent test song) but to an added wallpaper only once allowed, keeps an added wallpaper offline (no internet, no server on the PC, no WebRTC) until its **Internet** switch is on, keeps it and a website off servers on the PC even then, shows no script dialogs, notices losing its graphics device, frees the graphics card behind a maximized window and draws again after, keeps its settings after a restart, leaves out a wallpaper it was still loading when it stopped until it is chosen again, quits cleanly, and removes its shortcuts, its start with Windows and its data when asked. The website check needs internet. Run it while signed in: with the screen locked or the screen saver on, gitwall pauses everything, so the script checks that instead and skips what plays. The build it checks keeps its data, shortcuts and start with Windows in `%TEMP%\gitwall-check` and the registry key `HKCU\Software\gitwall-check`, through the environment variable `GITWALL_TEST_ROOT`, so an installed gitwall stays as it is, and a run stopped halfway leaves only those, which the next run clears. The script refuses a build that doesn't know that variable (0.1.4 and earlier).

Then measure the built-in wallpapers, on mains power and with nothing else busy:

```
target\release\gitwall.exe --bench
```

It shows each one for 30 seconds (or as many as you give after `--bench`), writes the CPU, graphics card and memory each used to `gitwall-bench.txt` next to the exe, and quits without changing your settings. Compare it with the last release: a wallpaper that got much heavier needs a look. Then go through the list below, which covers what a script can't see.

## Start and quit

- [ ] Run `gitwall.exe`. The panel opens, and Koi Pond plays behind the desktop icons.
- [ ] The desktop icons stay visible and clickable on top of the wallpaper.
- [ ] Tray icon > **Quit gitwall**, and **Quit gitwall** in the panel's **App** tab. The normal Windows wallpaper comes back, with no frozen frame left, and `gitwall.exe` is gone from Task Manager within 5 seconds.

## Displays

- [ ] The panel's model shows every monitor where it stands in Windows' display settings, to scale.
- [ ] Click Display 2 in the model, then a different wallpaper. Only Display 2 changes, in the model and on the desktop. Dragging a wallpaper onto Display 1 changes only that one.
- [ ] Press **Only on Display 2**. Display 1 shows the normal Windows wallpaper. **All displays**, then a wallpaper, brings it back on both.
- [ ] Change the scale (Settings > Display > Scale) on one monitor. The wallpaper refits within a few seconds.
- [ ] Unplug or disable a monitor, then bring it back. Each wallpaper returns to the right screen.
- [ ] Restart Explorer from Task Manager. The wallpaper comes back within a few seconds.

## Mouse

- [ ] Koi Pond: the fish swim away from the mouse, and double-clicking a lily pad flips it.
- [ ] Inside the Machine: at 125% or 150% Windows scaling, move across the CPU, memory and graphics card edges. The highlight should follow the visible component, even with camera drift on. Hold still over the CPU and check that its load updates.
- [ ] Turn off **Mouse interaction**. The wallpaper stops reacting, and desktop icons still work.

## Live data

- [ ] Inside the Machine: open a heavy app or game. The CPU and GPU readings go up and the fans speed up, roughly matching Task Manager.
- [ ] Vinyl: play a song in Spotify or a browser. The record spins up, and the label shows the cover, title and artist. Pausing the song stops the record; stopping it lifts the arm.

## Pausing

- [ ] A full-screen video or game pauses the wallpaper behind it, a shader included (its graphics card use in Task Manager drops to zero).
- [ ] On a laptop, unplug the charger. The wallpaper pauses.
- [ ] Tray icon > **Pause wallpapers** and the panel's pause button stay in step. While paused, the model and its light are dim, and the button's two bars fold into a triangle.

## Panel

- [ ] Start **App > Guided tour**, try the control under the spotlight, go back, and leave with Esc. Replay it and finish. The step about choosing a display appears only with several monitors, and reopening the panel doesn't restart the tour.
- [ ] The panel moves by its top edge, and its buttons minimize and close it. Closing it leaves the wallpapers playing. Its corners are round on Windows 11.
- [ ] Choose each wallpaper in turn. Its picture flies onto the model, and the light on the panel's wall takes its colors. A white picture and a black one leave every word readable, in both themes.
- [ ] The frame-rate slider clings to 30, 60, 120 and Max, the readout above it follows, and the dot below it moves at that rate for a few seconds. Switches can be dragged and clicked.
- [ ] **App > Theme** switches the panel between light and dark at once.
- [ ] **Ctrl K** opens the search: typing narrows the list, the arrows move, Enter runs the choice and Esc closes it. Try pause, the theme, a wallpaper, a frame rate and **Quit gitwall**. Nothing in it uninstalls gitwall.
- [ ] Vinyl, with **Volume control** on under **Permissions**: dragging the knob up and down changes Windows' volume, and the readout follows.
- [ ] Frame rate, brightness, desktop icons, clock and calendar each take effect right away, on the desktop and on the model. Check the clock and calendar on Koi Pond, a shader and a picture: gitwall draws them itself over each kind.
- [ ] **Rotate wallpapers** set to **Hourly** moves each display on to the next wallpaper after an hour (websites are skipped), and the panel shows the new one.
- [ ] **Add wallpaper**: add a `.wgsl` file with a mistake in it and choose it. A message in the panel names the line and the problem.
- [ ] Change a Koi Pond setting in the **Wallpaper** tab, then **Reset**.
- [ ] **Add wallpaper**: add a Lively `.zip` whose `LivelyInfo.json` has `"Arguments": "--system-information"`. gitwall asks whether to allow it PC activity, with **Don't allow** as the default: after pressing Enter its readings stay empty. Turn on **PC activity** under **Permissions** and they show. Edit a file in its folder and choose it again: gitwall asks again.
- [ ] Make a folder called `gitwall-settings.json.tmp` next to `gitwall.exe`, then turn a permission off. It stops at once, and the panel says it isn't saved. Quit and start gitwall: the permission is still off. Delete the folder and press **Try again**: the note goes away.
- [ ] **Internet**: add a web wallpaper that loads something from the internet, such as a weather or news wallpaper. It shows nothing from the internet until you turn on **Internet** under **Permissions**, and after you edit one of its files the switch is off again.
- [ ] **Add wallpaper**: add a video, a picture and a Lively `.zip`. Each one shows in the list, a page without a preview in colors of its own.
- [ ] Drag a picture from File Explorer onto the panel. It shows in the list. A `.txt` file dropped the same way gets a message instead.
- [ ] A `.url` shortcut to an `https://` address, put in `wallpapers/`, shows in the list and opens the site.
- [ ] The panel follows Windows' light and dark mode (Settings > Personalization > Colors), and fits a small screen: 1280 x 720 at 175% scaling. With Settings > Accessibility > Visual effects > **Animation effects** off, nothing in it moves. Tab reaches every control, and Enter or Space works each one.
- [ ] Calendar: put an all-day event for today in `calendar.json`. It shows as "Today" on today's date.
- [ ] **Start with Windows**: sign out and back in. gitwall starts without opening the panel.
- [ ] **App > Desktop shortcut** adds a working icon.

## Security

The unit tests and the app check cover what a script can reach of [SECURITY.md](SECURITY.md). Check the rest by hand:

- [ ] `scripts\package.ps1` stops in a checkout with uncommitted changes. In a clean one, it finishes only if `gitwall.exe` has the C runtime built in, Control Flow Guard, shadow stacks and DLLs from System32 only.
- [ ] Copy any DLL into the gitwall folder twice, as `dwmapi.dll` and as `dxcompiler.dll`, then start gitwall. It runs as usual, and in PowerShell `(Get-Process gitwall).Modules.FileName` lists neither copy.
- [ ] **App > Hold to uninstall**: a click does nothing, and holding it (or Enter) for under a second does nothing. Held to the end, gitwall quits, and nothing of it is left in the Start menu, on the desktop, in Task Manager's **Startup apps** or in `%LOCALAPPDATA%`. The gitwall folder is as it was.
- [ ] Download the zip from the draft release. `gh attestation verify gitwall-<version>.zip --repo Khaled4262/gitwall` passes, and `Get-FileHash` gives the SHA-256 in the release notes.
- [ ] With the commit hooks on (see [CONTRIBUTING.md](CONTRIBUTING.md)), a commit that adds a file with your email address in it is stopped.

## Update

- [ ] With an older version running, run the new `gitwall.exe`. The old copy quits, and the new one takes over.

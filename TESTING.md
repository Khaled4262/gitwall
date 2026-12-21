# Testing

`cargo test` checks the plain logic: wallpaper file types and addresses, file names that would leave a wallpaper's folder, importing zips and the limits on what they unpack to, settings and keeping a broken settings file aside, keeping user folders out of the log, mouse coordinates, screen rectangles, live readings and the sound formats they read, scene files (layers, keyframes, parallax and particles, and that any numbers in them are safe), the size limit on a scene's pictures, leaving out wallpapers that crashed gitwall or keep crashing, not running beside a copy that won't quit, writing a shortcut only when it's missing or opens another program, removing only gitwall's own data, shader error messages, and that every recipe in the cookbook compiles. The shader test needs a graphics card.

Two tests need a desktop, which CI may not have, so `cargo test` leaves them out (they are marked `#[ignore]`) and the app check below runs them: that WebView2 keeps crash dumps in gitwall's browser profile, and that only a click on **Allow** allows a wallpaper live data (Enter and Esc answer **Don't allow**). To run them on their own: `cargo test --release -- --ignored`.

Before each release, quit gitwall and any other wallpaper app (such as Lively Wallpaper), minimize or restore any maximized windows (gitwall pauses the wallpaper behind them, which the checks would take for a fault), then run:

```
cargo build --release
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
```

It runs the unit tests that need a desktop, then runs the build from a fresh folder for about two minutes and checks that it starts, fills every monitor exactly, runs only once, keeps the panel on its own page, passes the mouse on, pauses behind a maximized window, plays a video, a picture, a web wallpaper, a shader, a scene and a website, loads a web wallpaper again after its page crashes and keeps the crash dump on the PC until gitwall starts again, draws the calendar over it without the page seeing the events (from a test `calendar.json`), checks that a paused shader stops drawing, sends live system readings and the playing song to the wallpapers that ask for them (with a silent test song) but to an added wallpaper only once allowed, keeps an added wallpaper offline (no internet, no server on the PC, no WebRTC) until its **The internet** switch is on, frees the graphics card behind a maximized window and draws again after, keeps its settings after a restart, leaves out a wallpaper it was still loading when it stopped until it is chosen again, quits cleanly, and removes its shortcuts, its start with Windows and its data when asked. The website check needs internet. Run it while signed in: with the screen locked or the screen saver on, gitwall pauses everything, so the script checks that instead and skips what plays. It puts the shortcuts and the start with Windows back as they were.

Then measure the built-in wallpapers, on mains power and with nothing else busy:

```
target\release\gitwall.exe --bench
```

It shows each one for 30 seconds (or as many as you give after `--bench`), writes the CPU, graphics card and memory each used to `gitwall-bench.txt` next to the exe, and quits without changing your settings. Compare it with the last release: a wallpaper that got much heavier needs a look. Then go through the list below, which covers what a script can't see.

## Start and quit

- [ ] Run `gitwall.exe`. The panel opens, and Koi Pond plays behind the desktop icons.
- [ ] The desktop icons stay visible and clickable on top of the wallpaper.
- [ ] Tray icon > **Quit**, and the panel's **Hold to quit** button (held for a second). The normal Windows wallpaper comes back, with no frozen frame left, and `gitwall.exe` is gone from Task Manager within 5 seconds.

## Displays

- [ ] Pick a different wallpaper for **Display 2** only. Display 1 doesn't change.
- [ ] Press **Display 2** in the panel. The wallpaper shows on Display 2 alone and Display 1 shows the normal Windows wallpaper. **All displays** brings it back on both.
- [ ] Change the scale (Settings > Display > Scale) on one monitor. The wallpaper refits within a few seconds.
- [ ] Unplug or disable a monitor, then bring it back. Each wallpaper returns to the right screen.
- [ ] Restart Explorer from Task Manager. The wallpaper comes back within a few seconds.

## Mouse

- [ ] Koi Pond: the fish swim away from the mouse, and double-clicking a lily pad flips it.
- [ ] Inside the Machine: at 125% or 150% Windows scaling, move across the CPU, memory and graphics card edges. The highlight should follow the visible component, even with camera drift on. Hold still over the CPU and check that its load updates.
- [ ] Turn off **Wallpaper reacts to the mouse**. The wallpaper stops reacting, and desktop icons still work.

## Live data

- [ ] Inside the Machine: open a heavy app or game. The CPU and GPU readings go up and the fans speed up, roughly matching Task Manager.
- [ ] Vinyl: play a song in Spotify or a browser. The record spins up, and the label shows the cover, title and artist. Pausing the song stops the record; stopping it lifts the arm.

## Pausing

- [ ] A full-screen video or game pauses the wallpaper behind it, a shader included (its graphics card use in Task Manager drops to zero).
- [ ] On a laptop, unplug the charger. The wallpaper pauses.
- [ ] Tray icon > **Pause** and the panel's **Pause** button stay in step: while paused, the button reads **Resume**.

## Panel

- [ ] Choose **Take a tour**, try the highlighted controls, go back, and exit with Esc. Replay it and finish. Check that the display step appears only with multiple monitors and that reopening the panel does not restart the tour.
- [ ] The frame-rate slider's dot clings to 30, 60, 120 and Max, and the readout above it follows. Switches can be dragged and tapped, and the page bounces at its top and bottom when scrolled past the end with the mouse wheel.
- [ ] The sun/moon button beside pause switches the panel between dark and light at once, and the pause button folds its two bars into a triangle and back as you click it.
- [ ] **Ctrl K** opens the command box: typing narrows the list, the arrows move, Enter runs a command and Esc closes it. Try pause, the theme, a wallpaper, a frame rate and **Quit gitwall**. Nothing in it deletes gitwall.
- [ ] Vinyl, with **Your PC's volume** allowed under **More**: dragging the knob up and down changes Windows' volume, and the readout follows.
- [ ] Frame rate, brightness, desktop icons, clock and calendar each take effect right away. Check the clock and calendar on Koi Pond, a shader and a picture: gitwall draws them itself over each kind.
- [ ] **Change wallpaper** set to 1 hour moves each display on to the next wallpaper after an hour (websites are skipped), and the panel shows the new one.
- [ ] **Add files**: add a `.wgsl` file with a mistake in it and choose it. A message names the line and the problem.
- [ ] Wallpaper settings: change a Koi Pond setting, then **Reset to defaults**.
- [ ] **Add files**: add a Lively `.zip` whose `LivelyInfo.json` has `"Arguments": "--system-information"`. gitwall asks whether it may see how busy the PC is, with **Don't allow** as the default: after pressing Enter its readings stay empty. Turn it on under **Wallpaper permissions** and they show. Edit a file in its folder and choose it again: gitwall asks again.
- [ ] **Internet**: add a web wallpaper that loads something from the internet, such as a weather or news wallpaper. It shows nothing from the internet until you turn on **The internet** under **Wallpaper permissions**, and after you edit one of its files the switch is off again.
- [ ] **Add files**: add a video, a picture and a Lively `.zip`. Each one shows in the list.
- [ ] Drag a picture from File Explorer onto the panel. It shows in the list. A `.txt` file dropped the same way gets a message instead.
- [ ] A `.url` shortcut to an `https://` address, put in `wallpapers/`, shows in the list and opens the site.
- [ ] The panel follows Windows' light and dark mode (Settings > Personalization > Colors), and fits when made 320 px wide. With Settings > Accessibility > Visual effects > **Animation effects** off, nothing in it moves. Tab reaches every control, and Enter or Space works each one.
- [ ] Calendar: put an all-day event for today in `calendar.json`. It shows as "Today" on today's date.
- [ ] **Start with Windows**: sign out and back in. gitwall starts without opening the panel.
- [ ] **Shortcut on the desktop** adds a working icon.

## Security

The unit tests and the app check cover what a script can reach of [SECURITY.md](SECURITY.md). Check the rest by hand:

- [ ] `scripts\package.ps1` stops in a checkout with uncommitted changes. In a clean one, it finishes only if `gitwall.exe` has the C runtime built in, Control Flow Guard, shadow stacks and DLLs from System32 only.
- [ ] Copy any DLL into the gitwall folder twice, as `dwmapi.dll` and as `dxcompiler.dll`, then start gitwall. It runs as usual, and in PowerShell `(Get-Process gitwall).Modules.FileName` lists neither copy.
- [ ] **More > Hold to delete**: a click does nothing, and holding it (or Enter) for under a second does nothing. Held to the end, gitwall quits, and nothing of it is left in the Start menu, on the desktop, in Task Manager's **Startup apps** or in `%LOCALAPPDATA%`. The gitwall folder is as it was.
- [ ] Download the zip from the draft release. `gh attestation verify gitwall-<version>.zip --repo Khaled4262/gitwall` passes, and `Get-FileHash` gives the SHA-256 in the release notes.
- [ ] With the commit hooks on (see [CONTRIBUTING.md](CONTRIBUTING.md)), a commit that adds a file with your email address in it is stopped.

## Update

- [ ] With an older version running, run the new `gitwall.exe`. The old copy quits, and the new one takes over.

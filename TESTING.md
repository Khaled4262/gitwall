# Testing

`cargo test` checks the plain logic: wallpaper file types and addresses, settings, and screen rectangles.

Before each release, quit gitwall and any other wallpaper app (such as Lively Wallpaper), then run:

```
cargo build --release
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
```

It runs the build from a fresh folder for about 30 seconds and checks that it starts, fills every monitor exactly, runs only once, passes the mouse on, pauses behind a maximized window and quits cleanly. It puts the Start menu shortcut back as it was. Then go through the list below, which covers what a script can't see.

## Start and quit

- [ ] Run `gitwall.exe`. The panel opens, and Koi Pond plays behind the desktop icons.
- [ ] The desktop icons stay visible and clickable on top of the wallpaper.
- [ ] Tray icon > **Quit**. The normal Windows wallpaper comes back, with no frozen frame left.

## Displays

- [ ] Pick a different wallpaper for **Display 2** only. Display 1 doesn't change.
- [ ] Change the scale (Settings > Display > Scale) on one monitor. The wallpaper refits within a few seconds.
- [ ] Unplug or disable a monitor, then bring it back. Each wallpaper returns to the right screen.
- [ ] Restart Explorer from Task Manager. The wallpaper comes back within a few seconds.

## Mouse

- [ ] Koi Pond: the fish swim away from the mouse, and double-clicking a lily pad flips it.
- [ ] Inside the Machine: hovering over a part shows its label.
- [ ] Turn off **Wallpaper reacts to the mouse**. The wallpaper stops reacting, and desktop icons still work.

## Pausing

- [ ] A full-screen video or game pauses the wallpaper behind it.
- [ ] On a laptop, unplug the charger. The wallpaper pauses.
- [ ] Tray icon > **Pause** and the panel's **Paused** switch stay in step.

## Panel

- [ ] Frame rate, brightness, desktop icons, clock and calendar each take effect right away and are still set after a restart.
- [ ] Wallpaper settings: change a Koi Pond setting, then **Reset to defaults**.
- [ ] **Add files**: add a video, a picture and a Lively `.zip`. Each one plays.
- [ ] **+ Website**: add `example.com`. It loads.
- [ ] Calendar: put an all-day event for today in `calendar.json`. It shows as "Today" on today's date.
- [ ] **Start with Windows**: sign out and back in. gitwall starts without opening the panel.
- [ ] **Shortcut on the desktop** adds a working icon.

## Update

- [ ] With an older version running, run the new `gitwall.exe`. The old copy quits, and the new one takes over.

# Privacy

gitwall has no account, collects nothing about you and has no server: it sends nothing anywhere itself. Websites you add as wallpapers and web wallpapers you allow the internet reach the internet, as pages in a browser do.

Web wallpapers and websites run in Microsoft's WebView2 runtime, which is part of Windows. Like the rest of Windows, it sends Microsoft the diagnostic data that **Settings > Privacy & security > Diagnostics & feedback** allows. The reports of its crashes, which hold what a page had in memory, stay on this PC instead: gitwall has WebView2 keep them in its browser profiles, which it empties at every start (see below). gitwall also turns off WebView2's SmartScreen checks, which would send Microsoft the address of each page. If `gitwall.exe` itself crashes, Windows Error Reporting handles it under the same diagnostics setting.

## What gitwall keeps, and where

- **The gitwall folder**, where `gitwall.exe` is: your settings in `gitwall-settings.json`, including what each wallpaper may have; the wallpapers you added; `gitwall-log.txt`; and `gitwall-bench.txt` after `--bench`.
- **`%LOCALAPPDATA%\gitwall`**: gitwall's own pages, the browser profiles that web wallpapers and websites run in, with the reports of any crashes of their pages, the names of the wallpapers it is loading, and a note of each wallpaper whose permissions you changed until that is saved in your settings. The browser profiles are emptied at every start, so a website's cookies and cache, and crash reports, last only until gitwall starts again. If another program still holds some of those files, gitwall says so in the panel and the log, starts with a new, empty profile, and deletes the old one at a later start.
- **A shortcut** in the Start menu, and on the desktop if you add one, and an entry in your sign-in apps while **Start with Windows** is on.

**App > Uninstall gitwall** removes all of it except the gitwall folder, which you then delete (see the README's Uninstall section).

## What wallpapers see

- **Live data** reaches a web wallpaper only once you allow it: how busy the PC is, how much memory it has and the names of its processor, graphics card and network card; the song playing in any app, with its cover; sound levels from what the PC plays (never the microphone); and the PC's volume, which an allowed page can also change. The built-in wallpapers come allowed what they ask for. Shaders and scenes may react to the sound levels without asking: gitwall draws them itself, so the levels never leave it. A website gets none.
- **The internet**: a web wallpaper can't reach the internet, the local network or this PC until you turn on **Internet** for it. Even then, and on a website, Windows' browser engine is told to keep the page off this PC and the local network.
- **The mouse**: wallpapers see where it is and its left-button clicks on the desktop while **Mouse interaction** is on. Websites don't.
- **Your calendar**: gitwall reads `calendar.json` only while the calendar is on, and draws the events itself, so no wallpaper or website sees them.
- **Websites** you add load only once you allow their address. They are the live web: like any site, they see your IP address. They run in gitwall's own browser profile, apart from your browser's cookies and sign-ins.

Switches for each wallpaper are under **Wallpaper > Permissions** in the panel, and they turn off again when a wallpaper's files change.

## The log

`gitwall-log.txt` holds gitwall's version, which kind of desktop Windows has, each monitor's name, size, position and scaling, and any problem, such as a wallpaper it left out and why. Paths in it start at the gitwall folder (`.\`) or your user folder (`%USERPROFILE%`), so it doesn't show your Windows user name if you attach it to an issue.

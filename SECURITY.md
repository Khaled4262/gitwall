# Security

## Reporting a problem

Report a security problem privately, with **Report a vulnerability** on this repository's [Security tab](https://github.com/Khaled4262/gitwall/security), not in a public issue. Say what an attacker could do and how: a wallpaper, zip or website that shows it is the quickest way to a fix. Fixes come out in a new release, which credits the report unless you'd rather it didn't.

Only the latest release gets fixes.

## What gitwall guards against

gitwall treats every wallpaper it didn't ship as untrusted. A zip from the internet, a web page, a shader or a website could try to read your files, watch what you do, or take over gitwall. gitwall keeps them to:

- **Their own folder.** Each web wallpaper is served from an address of its own and can load only the files in its folder. A `LivelyInfo.json` or scene can't name a file outside it, and a zip can't unpack outside it, past 2 GB or past 10,000 files, unpack links, or leave programs, shortcuts or other files that are no part of a wallpaper; scripts and pages it unpacks are marked as downloaded.
- **No internet and no live data until you allow them.** A web wallpaper reaches nothing on the internet, on the local network or on this PC until you turn on **Internet** for it, and gets no live data (how busy the PC is, the song playing, sound levels) until you allow that. If gitwall can't set up the browser profile that keeps pages offline, it doesn't start them. Turned on, the internet still doesn't include this PC or the local network, which Chromium's local network checks refuse; a name that changes what it points to, or WebRTC, may get past them. Both switches turn off again when its files change, and what you allowed is saved in a way only your Windows account can make. What you turn off ends at once, and stays off after a restart even if the settings couldn't be saved. A website loads only once you allow its address, addresses for this PC or the local network are refused, and websites get no live data and no mouse input.
- **No reach into gitwall or the PC.** Only the control panel's own page can give gitwall orders. No page can download files, use the camera, microphone, location or other devices, open other apps through links, or go anywhere but its own address (websites anywhere on https). Where the WebView2 Runtime is too old to stop those links, gitwall shows no pages and says to update it. gitwall draws the calendar itself, over the page, so pages never see your events. Script dialogs are off. The built-in web wallpapers run only their own scripts, under a Content Security Policy.
- **Limits.** A scene keeps at most 20,000 particles and pictures up to 8192 pixels on a side, and a shader or scene that takes more than ten seconds to start gets a message instead of freezing gitwall. Settings files are read up to 1 MB, and shaders and scenes up to 2 MB. If Windows restarts the graphics card, gitwall starts its wallpapers again, or turns off the one that may have caused it. A wallpaper that keeps crashing is left out until you choose it again.

`gitwall.exe` has the C runtime built in, runs with Control Flow Guard and shadow stacks, and loads DLLs from System32 only, so a DLL saved next to it in Downloads can't run inside it. Releases are built on GitHub from the tagged code, with the Rust release, every GitHub Action and every dependency pinned and the dependencies checked against security advisories, and each zip has a signed attestation: the README's Install section says how to check a download.

## What it doesn't

- A website you add as a wallpaper is the live web: it sees your IP address and can show anything, as in a browser. SmartScreen's reputation checks are off for pages, to keep their addresses from being sent to Microsoft.
- A faulty shader can still freeze the graphics card for a moment, for every app, before Windows restarts it.
- A wallpaper you allow the internet and live data could send what it gets anywhere. Allow them only to wallpapers you trust.
- gitwall isn't code-signed yet, so Windows SmartScreen warns the first time you run it.

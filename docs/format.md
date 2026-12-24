# Making wallpapers

For ready-made shader and scene recipes, see the [cookbook](cookbook.md).

A wallpaper is a file or a folder inside `wallpapers/`:

| What | How |
| --- | --- |
| Shader | a folder with `shader.wgsl`, or a `.wgsl` file |
| Scene | a folder with `scene.json` and its pictures |
| Web page | a folder with `index.html` |
| Video or picture | the file itself. gitwall shows JPEG, PNG and BMP pictures itself; GIF, WebP and AVIF go through a page so that they can move |
| Website | a Windows `.url` shortcut to an `https://` address  |

**Add wallpaper** in the panel copies a file into `wallpapers/`, and unpacks a `.zip` into a folder of its own. A zip can hold up to 2 GB in 10,000 files. Links are left out, and so is any file that is no part of a wallpaper, such as a program or a shortcut: gitwall keeps pages, scripts, styles, data, shaders, models, pictures, sound, video and fonts. `LivelyInfo.json`, `LivelyProperties.json` and `.url` files can be up to 1 MB, and shaders and scenes up to 2 MB.

A folder can also include:

- `LivelyInfo.json` with `Title`, `FileName` and `Thumbnail`
- `LivelyProperties.json`, which describes settings (`slider`, `checkbox`, `dropdown`, `color`, `textbox`, `button`) that the panel shows
- `preview.jpg`, used as the thumbnail

`FileName`, `Thumbnail` and `Preview` name files inside the wallpaper's own folder, such as `index.html` or `images/preview.png`, and `FileName` can instead be a website's `https://` address. gitwall leaves out a wallpaper that names anything else, such as `../other/index.html`, a drive, a network share or an `http://` address, and `gitwall-log.txt` says why.

A page is served from an `https://` address of its own and can load the files in its own folder, but not other wallpapers' files or the rest of the PC's. A page that sits in `wallpapers/` on its own gets only itself. Pages run InPrivate, so what they store is gone when they close, and they can't download files, use the camera, microphone, location or other devices, open other apps through links, or go to another address (websites can go anywhere on `https://`).

When a setting changes, gitwall calls `window.livelyPropertyListener(name, value)` in the page. It also calls it once on load for every setting. Mouse moves and left clicks on the desktop reach the page as normal pointer events. Websites get neither the mouse nor the live data below.

A page runs offline: it can't reach the internet, servers on the PC or the local network, or anyone over WebRTC. A page that needs the internet, such as a weather wallpaper, works once the user turns on **Internet** for it under **Wallpaper > Permissions** in the panel. Like live data, it turns off again when any of the wallpaper's files change.

## Live data

A page can ask for live data with `Arguments` in `LivelyInfo.json`, as in Lively:

- `--system-information`: `window.livelySystemInformation(json)` is called every second. The JSON has `CurrentCpu` and `CurrentGpu3D` in percent, `TotalRam` and `CurrentRamAvail` in MB, `CurrentNetDown` and `CurrentNetUp` in bytes per second, and `NameCpu`, `NameGpu` and `NameNetCard`.
- `--system-nowplaying`: `window.livelyCurrentTrack(json)` is called when the song changes, with `Title`, `Artist`, `AlbumTitle`, `AlbumArtist` and `Thumbnail` (the cover, in base64), or `null` when nothing plays. gitwall also sends `IsPlaying`, which is false while the song is paused.
- `--volume`: `window.gitwallVolume(level)` is called once the page has loaded with the PC's volume, from 0 to 1, and `window.__gw.setVolume(level)` sets it. The Vinyl wallpaper's knob uses it.
- `--audio`: `window.livelyAudioListener(levels)` is called about 30 times a second while sound plays. `levels` has 128 numbers, from the lowest pitch to the highest, mostly between 0 (silent) and 1 (as loud as the PC can play). It comes from what goes to the speakers, never the microphone.

gitwall asks the user before a page gets any of these, when the wallpaper is added or first shown, and again after any of its files change. The page runs without them until the user allows it. **Wallpaper > Permissions** in the panel has a switch for each, and the built-in wallpapers come allowed what they ask for. gitwall only measures these while a showing wallpaper has them.

## Shaders

A shader wallpaper is a [WGSL](https://www.w3.org/TR/WGSL/) function that gives the colour of each pixel:

```wgsl
fn wallpaper(pixel: vec2f) -> vec3f {
    let uv = pixel / globals.resolution;
    return vec3f(uv, 0.5 + 0.5 * sin(globals.time));
}
```

`pixel` counts from the top-left corner of the monitor. `globals.time` is in seconds and stops while the wallpaper is paused. `globals.resolution` and `globals.mouse` are in pixels; `globals.mouse` is negative when mouse interaction is off. `audio(band)` gives the level of the sound the PC is playing, as with `--audio` above: `band` is 0 to 127 and the level is mostly 0 to 1. The [cookbook](cookbook.md) has a recipe that follows the music. A `LivelyProperties.json` next to `shader.wgsl` gives the shader its own settings in the panel, read as `settings.<name>`: a slider is an `f32`, a checkbox is 0.0 or 1.0, a dropdown is the chosen item's number as an `f32`, and a colour is a `vec3f`. They change while the wallpaper runs. The panel's settings (frame rate, brightness, pausing, clock and calendar) apply as they do to any wallpaper. If the shader has a mistake, gitwall shows the line and the error when you choose it, and writes them to `gitwall-log.txt` at startup.

## Scenes

A scene stacks pictures in layers, moves them with keyframes, shifts them as the mouse moves, and adds particles. `scene.json` describes it; [the cookbook](cookbook.md) has more examples.

```json
{
  "size": [1920, 1080],
  "images": { "hills": "hills.png" },
  "layers": [
    { "gradient": ["#040817", "#243659"], "x": 960, "y": 540, "width": 1920, "height": 1080 },
    { "image": "glow", "x": 1450, "y": 230, "width": 500, "height": 500, "blend": "add",
      "animate": { "opacity": [[0, 0.3], [5, 0.6], [10, 0.3]] } },
    { "image": "hills", "x": 960, "y": 900, "parallax": 0.03 },
    { "emitter": { "image": "glow", "rate": 3, "life": [6, 12], "area": [0, 700, 1920, 300],
                   "size": [16, 26], "wander": 12, "pulse": [0.2, 0.6], "fade": 2, "avoid": 140,
                   "color": "#d8ff6a" }, "blend": "add" }
  ]
}
```

- Positions and sizes are pixels on the scene's canvas (`size`), which is scaled to cover each monitor. `x` and `y` are a layer's centre.
- A layer shows an `image` (a name from `images`, or the built-in `glow` and `circle`), a `gradient` of colours from top to bottom, or an `emitter` of particles. Without `width` and `height`, a picture keeps its own size. Pictures can be up to 8192 pixels wide and high.
- Layers can also have `rotation` and `spin` (degrees, and degrees per second), `opacity`, `color` (which tints the picture), `blend` (`normal` or `add`) and `parallax` (how far the layer moves against the mouse, such as 0.03).
- `animate` gives keyframes for `x`, `y`, `scale`, `rotation` and `opacity` as `[seconds, value]` pairs. They ease between keys and repeat after the last one.
- An emitter needs `image`, `rate` (per second), `life` and `size` (each a `[min, max]` range) and `area` (`[x, y, width, height]`). It can also have `max`, `direction` (degrees, 0 is right and 90 is down), `speed`, `spin`, `gravity`, `wander` (random drifting), `pulse` (twinkles per second), `fade` (seconds), `avoid` (pixels around the mouse that particles keep clear of) and `color`. `max` is how many particles it keeps at once, 100 by default; a scene keeps at most 20,000 in all, so an emitter that would go past that gets what is left.
- `music` makes a layer follow the sound the PC plays, such as `"music": { "bands": [0, 24], "scale": 0.3, "opacity": 1 }`. `bands` picks which of the 128 levels to follow (the loudest counts; the default, 0 to 24, is the bass). At full volume the layer or its particles grow by `scale` (0.3 is 30% bigger) and get brighter by `opacity` (1 is twice as bright), and an emitter adds `rate` more particles per second. Quiet music does a little of each.
- Colours are `"#rrggbb"` or `"#rrggbbaa"`. Pictures can be PNG, JPEG or any other format Windows reads, and are files in the scene's own folder, such as `hills.png` or `art/hills.png`.

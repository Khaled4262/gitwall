# Cookbook

Short recipes for shader and scene wallpapers. Each one is a whole wallpaper: put it in a folder inside `wallpapers/` as `shader.wgsl` or `scene.json`, then choose it in the panel. [format.md](format.md) describes everything these use. The tests compile every recipe on this page, so they stay correct.

## Shaders

A shader gives the colour of one pixel; the graphics card runs it for every pixel, every frame. Keep it short: a wallpaper runs all day, so a few lines of maths is better than many loops.

### A slow colour wash

The simplest moving wallpaper: colours that drift with time.

```wgsl
fn wallpaper(pixel: vec2f) -> vec3f {
    let uv = pixel / globals.resolution;
    let t = globals.time * 0.1;
    return 0.5 + 0.4 * cos(t + uv.xyx * 2.0 + vec3f(0.0, 2.0, 4.0));
}
```

### A light that follows the mouse

`globals.mouse` is negative when mouse interaction is off, so check it first.

```wgsl
fn wallpaper(pixel: vec2f) -> vec3f {
    let base = vec3f(0.02, 0.03, 0.08);
    if (globals.mouse.x < 0.0) {
        return base;
    }
    let d = length(pixel - globals.mouse) / globals.resolution.y;
    return base + vec3f(0.3, 0.5, 1.0) * exp(-d * 8.0);
}
```

### Soft noise, such as clouds or smoke

Value noise: random numbers on a grid, smoothly blended between. Adding a few sizes of it gives a cloudy texture.

```wgsl
fn hash(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x),
               mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

fn wallpaper(pixel: vec2f) -> vec3f {
    var p = pixel / globals.resolution.y * 3.0 + vec2f(globals.time * 0.05, 0.0);
    var cloud = 0.0;
    var weight = 0.5;
    for (var i = 0; i < 4; i++) {
        cloud += noise(p) * weight;
        p *= 2.0;
        weight *= 0.5;
    }
    return mix(vec3f(0.15, 0.3, 0.6), vec3f(0.9, 0.92, 1.0), cloud);
}
```

### Settings in the panel

Add a `LivelyProperties.json` next to the shader and read the values as `settings.<name>`. This one has a slider and a colour:

```json
{
  "speed": { "type": "slider", "text": "Speed", "value": 1, "min": 0, "max": 3, "step": 0.1 },
  "tint": { "type": "color", "text": "Colour", "value": "#3080ff" }
}
```

```wgsl
fn wallpaper(pixel: vec2f) -> vec3f {
    let uv = pixel / globals.resolution;
    let wave = 0.5 + 0.5 * sin(uv.x * 12.0 + globals.time * settings.speed);
    return settings.tint * mix(0.3, 1.0, wave * (1.0 - uv.y));
}
```

### Following the music

`audio(band)` is the level of the sound the PC plays, 0 for the lowest pitch to 127 for the highest, mostly between 0 and 1. A shader that uses it gets the levels by itself. Here the screen pulses with the bass and the treble adds sparkle:

```wgsl
fn wallpaper(pixel: vec2f) -> vec3f {
    let uv = pixel / globals.resolution;
    var bass = 0.0;
    for (var b = 0; b < 24; b++) {
        bass = max(bass, audio(b));
    }
    let treble = audio(90);
    let glow = exp(-length(uv - 0.5) * (6.0 - 3.0 * bass));
    return vec3f(0.8, 0.2, 0.5) * glow + vec3f(treble * 0.2);
}
```

## Scenes

A scene stacks layers; later layers draw over earlier ones. Sizes are pixels on a 1920 by 1080 canvas, scaled to cover each monitor.

### Depth with the mouse

Layers with more `parallax` move further as the mouse moves, so they look closer. Use PNG pictures with transparent skies, named in `images`.

```json
{
  "images": { "far": "far.png", "near": "near.png" },
  "layers": [
    { "gradient": ["#0b1a3a", "#e08a5a"], "x": 960, "y": 540, "width": 1920, "height": 1080 },
    { "image": "far", "x": 960, "y": 760, "parallax": 0.01 },
    { "image": "near", "x": 960, "y": 900, "parallax": 0.04 }
  ]
}
```

### Falling snow

An emitter above the top edge, with particles that fall, drift and fade.

```json
{
  "background": "#101826",
  "layers": [
    { "emitter": { "image": "circle", "rate": 40, "max": 400, "life": [12, 18],
                   "area": [-100, -40, 2120, 20], "direction": [80, 100], "speed": [40, 90],
                   "size": [3, 8], "wander": 25, "fade": 2, "color": "#ffffffcc" } }
  ]
}
```

### A glow that breathes

Keyframes ease between values and repeat after the last one.

```json
{
  "layers": [
    { "image": "glow", "x": 960, "y": 540, "width": 900, "height": 900, "blend": "add", "color": "#ffb060",
      "animate": { "opacity": [[0, 0.2], [4, 0.6], [8, 0.2]], "scale": [[0, 0.9], [4, 1.1], [8, 0.9]] } }
  ]
}
```

### Lights that follow the music

`music` makes a layer grow and brighten with the sound the PC plays, and an emitter add particles. This adds sparks on the beat:

```json
{
  "layers": [
    { "image": "glow", "x": 960, "y": 540, "width": 600, "height": 600, "opacity": 0.3, "blend": "add",
      "color": "#ff4fa0", "music": { "scale": 0.4, "opacity": 1.5 } },
    { "emitter": { "image": "glow", "rate": 2, "life": [1, 2], "area": [760, 340, 400, 400],
                   "speed": [100, 300], "size": [10, 30], "fade": 0.5, "color": "#ffd0f0" },
      "blend": "add", "music": { "rate": 60 } }
  ]
}
```

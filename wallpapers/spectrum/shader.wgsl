// Bars that dance to whatever the PC is playing, over a sun that swells with the bass. With no
// sound, the bars breathe slowly.

// A bar's height from 0 to 1: the louder of the music and a slow idle wave.
fn level(bar: i32, bars: i32, t: f32) -> f32 {
    // Bars run from the middle outwards, lowest pitches in the middle. Upper bands are quieter,
    // so they get a little lift.
    let band = i32(pow(f32(bar) / f32(bars), 1.4) * 110.0);
    let heard = audio(band) * (0.8 + 0.6 * f32(bar) / f32(bars));
    let idle = 0.06 + 0.04 * sin(t * 1.3 + f32(bar) * 0.35);
    return clamp(max(heard, idle), 0.0, 1.0);
}

fn wallpaper(pixel: vec2f) -> vec3f {
    let res = globals.resolution;
    let t = globals.time;
    let p = (pixel - vec2f(res.x * 0.5, res.y * 0.62)) / res.y; // origin on the baseline, y down
    // Bass: the loudest band below about 120 Hz.
    var bass = 0.0;
    for (var b = 0; b < 24; b++) {
        bass = max(bass, audio(b));
    }
    bass = clamp(bass, 0.0, 1.0);

    // Night sky with a warm glow near the horizon.
    var col = mix(vec3f(0.10, 0.04, 0.16), vec3f(0.01, 0.01, 0.04), clamp(-p.y * 1.6, 0.0, 1.0));
    col += vec3f(0.5, 0.12, 0.25) * exp(-abs(p.y) * 6.0) * 0.35;

    // The sun, cut by stripes near its foot.
    let sun_r = 0.22 + 0.03 * bass;
    let d = length(p - vec2f(0.0, -0.14));
    if (p.y < 0.0) {
        let stripes = step(0.5, fract((p.y + 0.14) * 28.0 + 0.5)) * step(-0.12, p.y) + step(p.y, -0.12);
        let sun = mix(vec3f(1.0, 0.85, 0.35), vec3f(1.0, 0.25, 0.45), clamp((p.y + 0.36) / 0.36, 0.0, 1.0));
        col = mix(col, sun, smoothstep(sun_r, sun_r - 0.004, d) * stripes);
    }
    col += vec3f(1.0, 0.35, 0.45) * exp(-max(d - sun_r, 0.0) * 9.0) * (0.25 + 0.35 * bass);

    // Bars, mirrored about the middle, with their reflection on the ground below.
    let bars = 48;
    let width = 0.85 / f32(bars);
    let x = abs(p.x) / width;
    let bar = i32(floor(x));
    if (bar < bars) {
        let h = level(bar, bars, t) * 0.42;
        let inside = smoothstep(0.5, 0.38, abs(fract(x) - 0.5));
        let tint = mix(vec3f(0.15, 0.9, 1.0), vec3f(1.0, 0.25, 0.75), f32(bar) / f32(bars));
        if (p.y <= 0.0 && -p.y < h) {
            col = mix(col, tint * (0.6 + 0.6 * (-p.y / max(h, 0.001))), inside);
        } else if (p.y > 0.0 && p.y < h * 0.6) {
            col += tint * inside * 0.25 * (1.0 - p.y / (h * 0.6));
        }
        // A soft glow above each bar.
        col += tint * inside * 0.12 * exp(-abs(-p.y - h) * 40.0);
    }

    // Ground: a dark floor with a faint perspective grid.
    if (p.y > 0.0) {
        let z = 0.25 / p.y;
        let grid = max(smoothstep(0.96, 1.0, abs(fract(p.x * z * 2.0) * 2.0 - 1.0)),
                       smoothstep(0.92, 1.0, abs(fract(z * 2.0 - t * 0.5) * 2.0 - 1.0)));
        col = col * 0.55 + vec3f(0.6, 0.15, 0.55) * grid * clamp(p.y * 3.0, 0.0, 1.0) * (0.25 + 0.5 * bass);
    }
    return col;
}

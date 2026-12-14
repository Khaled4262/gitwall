// Slow layers of colour that roll past like a tide, with fine lines where they meet. Move
// the mouse to stir them.

fn wave(p: vec2f, t: f32) -> f32 {
    var q = p;
    var v = 0.0;
    var a = 1.0;
    for (var i = 0; i < 4; i++) {
        q += vec2f(sin(q.y * 1.3 + t * 0.21), cos(q.x * 1.1 - t * 0.17)) * 0.45;
        v += a * sin(q.x * 0.9 + q.y * 0.7 + t * 0.1);
        q *= 1.45;
        a *= 0.5;
    }
    return v;
}

// A colour for each height of the tide, from the chosen palette: a base colour, how far it
// swings, and where each of red, green and blue starts its swing.
fn palette(v: f32) -> vec3f {
    var a = vec3f(0.33, 0.30, 0.38); // dusk: deep blue, slate and sand
    var b = vec3f(0.30, 0.25, 0.22);
    var d = vec3f(0.55, 0.62, 0.72);
    if (settings.colours == 1.0) { // ocean: navy, teal and foam
        a = vec3f(0.16, 0.36, 0.46);
        b = vec3f(0.16, 0.26, 0.26);
        d = vec3f(0.50, 0.55, 0.60);
    } else if (settings.colours == 2.0) { // ember: plum, red and amber
        a = vec3f(0.45, 0.20, 0.17);
        b = vec3f(0.40, 0.20, 0.12);
        d = vec3f(0.00, 0.10, 0.25);
    } else if (settings.colours == 3.0) { // forest: pine, moss and fern
        a = vec3f(0.20, 0.32, 0.22);
        b = vec3f(0.15, 0.22, 0.12);
        d = vec3f(0.45, 0.50, 0.60);
    }
    return a + b * cos(6.2832 * (vec3f(0.9, 0.8, 0.7) * v + d));
}

fn wallpaper(pixel: vec2f) -> vec3f {
    let res = globals.resolution;
    let t = globals.time * settings.speed;
    var p = (pixel - res * 0.5) / res.y * 2.2;
    if (globals.mouse.x >= 0.0) {
        let d = p - (globals.mouse - res * 0.5) / res.y * 2.2;
        p += d * 0.35 * exp(-dot(d, d) * 3.0);
    }
    let v = wave(p, t) * 0.5;
    let steps = settings.layers;
    let level = floor(v * steps) / steps;
    let f = fract(v * steps);
    // Flat layers with soft shading and a thin pale line on each edge.
    var col = palette(level) * (0.85 + 0.15 * f);
    let w = fwidth(v * steps);
    col += vec3f(0.9, 0.85, 0.8) * (1.0 - smoothstep(0.0, w * 1.5, min(f, 1.0 - f))) * 0.12 * settings.lines;
    let q = pixel / res - 0.5;
    return col * (1.0 - dot(q, q) * 1.1);
}

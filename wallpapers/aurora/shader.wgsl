// Northern lights over a still lake. The mouse shifts the view a little.

fn hash(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

fn hash1(x: f32) -> f32 {
    return fract(sin(x * 127.1) * 43758.5453);
}

// Smooth noise along one line: everything in the curtains depends only on x and the time.
fn noise1(x: f32) -> f32 {
    let i = floor(x);
    let f = fract(x);
    return mix(hash1(i), hash1(i + 1.0), f * f * (3.0 - 2.0 * f));
}

fn fbm1(x: f32) -> f32 {
    return 0.5 * noise1(x) + 0.3 * noise1(x * 2.1 + 3.7) + 0.2 * noise1(x * 4.3 + 8.1);
}

// The sky above the horizon, `uv` from 0 (horizon) upwards, x across.
fn sky(uv: vec2f, t: f32) -> vec3f {
    var col = mix(vec3f(0.02, 0.05, 0.10), vec3f(0.0, 0.01, 0.03), clamp(uv.y * 1.6, 0.0, 1.0));
    // Stars that twinkle slowly.
    let cell = floor(uv * vec2f(180.0, 180.0));
    let h = hash(cell);
    if (h > 0.985 && settings.stars > 0.5) {
        let d = length(fract(uv * 180.0) - 0.5);
        col += vec3f(0.8, 0.85, 1.0) * smoothstep(0.25, 0.0, d) * (0.5 + 0.5 * sin(t * (0.5 + h * 2.0) + h * 40.0));
    }
    // Curtains of light: folded ribbons with a bright lower edge and rays that fade upwards,
    // green below and violet higher up.
    for (var k = 0; k < 3; k++) {
        let kf = f32(k);
        let x = uv.x + kf * 2.3;
        let fold = x + 0.25 * sin(x * 1.7 + t * 0.07 + kf) + 0.1 * sin(x * 4.3 - t * 0.11);
        let base = 0.16 + 0.07 * kf + 0.06 * sin(fold * 2.2 + t * 0.05) + 0.05 * noise1(fold * 2.0 + t * 0.04 + kf * 9.0);
        let above = uv.y - base;
        let rays = 0.4 + 0.6 * fbm1(fold * 14.0 + t * 0.06 + kf * 5.0);
        let edge = smoothstep(-0.015, 0.01, above) * exp(-max(above, 0.0) * (4.0 + kf * 1.5));
        let strength = smoothstep(0.25, 0.65, noise1(fold * 0.9 + t * 0.02 + kf * 3.0));
        let tint = mix(settings.low, settings.high, smoothstep(0.02, 0.25, above));
        col += tint * edge * rays * strength * (0.75 - kf * 0.18) * settings.intensity;
    }
    return col;
}

fn wallpaper(pixel: vec2f) -> vec3f {
    let res = globals.resolution;
    let t = globals.time * settings.speed;
    var shift = vec2f(0.0);
    if (globals.mouse.x >= 0.0) {
        shift = (globals.mouse / res - 0.5) * vec2f(0.04, 0.02);
    }
    let horizon = 0.68;
    let p = vec2f(pixel.x / res.y, (res.y - pixel.y) / res.y) + shift;
    let h = 1.0 - horizon;
    // Distant hills, then the sky or its reflection.
    let ridge = h + 0.03 + 0.04 * fbm1(p.x * 3.0) + 0.02 * noise1(p.x * 14.0 + 4.0);
    if (p.y > h) {
        if (p.y < ridge) {
            return vec3f(0.005, 0.01, 0.02);
        }
        return sky(vec2f(p.x, p.y - h), t);
    }
    let depth = h - p.y;
    let ripple = 0.003 * sin(depth * 220.0 / (depth + 0.05) - t * 1.4) * smoothstep(0.0, 0.1, depth);
    let mirrored = vec2f(p.x + ripple, depth + ripple);
    var col = sky(mirrored, t) * 0.45;
    if (depth < ridge - h) {
        col = vec3f(0.004, 0.008, 0.015);
    }
    return col + vec3f(0.0, 0.01, 0.02) * depth;
}

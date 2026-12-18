//! Scene wallpapers: pictures in layers that move on keyframes, shift with the mouse, and
//! emit particles. A scene is described in `scene.json` and knows nothing about the GPU: each
//! frame, [`Scene::step`] turns it into a list of [`Quad`]s for the renderer. Layers can also
//! follow the music the PC plays, given as 128 levels from low to high pitch.
//!
//! Positions and sizes are pixels on the scene's own canvas (`size`, 1920x1080 by default),
//! which the app scales to cover each monitor. Angles are degrees, clockwise.
mod json;

pub use json::PARTICLES;

use json::{Blend, EmitterDef, LayerDef, MusicDef, SceneDef};
use std::f32::consts::TAU;

/// A picture a scene draws with.
#[derive(Clone, Debug, PartialEq)]
pub enum Image {
    /// A file in the scene's folder.
    File(String),
    /// A soft round light, brightest in the middle.
    Glow,
    /// A disc with a smooth edge.
    Circle,
    /// A top-to-bottom gradient through these colours.
    Gradient(Vec<[f32; 4]>),
}

impl Image {
    /// The pixels of a built-in image: (width, height, RGBA bytes). `None` for files.
    pub fn pixels(&self) -> Option<(u32, u32, Vec<u8>)> {
        let round = |edge: fn(f32) -> f32| {
            let n = 64u32;
            let mut px = Vec::with_capacity((n * n * 4) as usize);
            for y in 0..n {
                for x in 0..n {
                    let d = ((x as f32 + 0.5) / n as f32 * 2.0 - 1.0).hypot((y as f32 + 0.5) / n as f32 * 2.0 - 1.0);
                    px.extend_from_slice(&[255, 255, 255, (edge(d).clamp(0.0, 1.0) * 255.0) as u8]);
                }
            }
            (n, n, px)
        };
        match self {
            Image::File(_) => None,
            Image::Glow => Some(round(|d| (1.0 - d).max(0.0).powf(2.2))),
            Image::Circle => Some(round(|d| (1.0 - d) * 32.0)),
            Image::Gradient(stops) => {
                let n = 256u32;
                let mut px = Vec::with_capacity((n * 4) as usize);
                for y in 0..n {
                    let c = gradient(stops, y as f32 / (n - 1) as f32);
                    px.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
                }
                Some((1, n, px))
            }
        }
    }
}

fn gradient(stops: &[[f32; 4]], t: f32) -> [f32; 4] {
    match stops.len() {
        0 => [0.0; 4],
        1 => stops[0],
        n => {
            let at = t.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (at as usize).min(n - 2);
            let f = at - i as f32;
            std::array::from_fn(|k| stops[i][k] + (stops[i + 1][k] - stops[i][k]) * f)
        }
    }
}

/// One textured rectangle to draw, in scene pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// Index into [`Scene::images`].
    pub image: usize,
    pub center: [f32; 2],
    pub size: [f32; 2],
    /// Radians, clockwise.
    pub rotation: f32,
    pub color: [f32; 4],
    pub additive: bool,
}

pub struct Scene {
    pub size: [f32; 2],
    pub background: [f32; 4],
    images: Vec<Image>,
    image_sizes: Vec<Option<[f32; 2]>>,
    layers: Vec<Layer>,
    time: f32,
    /// Where the mouse is, eased, relative to the middle of the scene; drives parallax.
    look: [f32; 2],
}

struct Layer {
    def: LayerDef,
    image: usize,
    particles: Vec<Particle>,
    /// Particles owed to the next frame, so slow emitters still emit.
    due: f32,
    rng: u32,
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    pos: [f32; 2],
    vel: [f32; 2],
    age: f32,
    life: f32,
    size: f32,
    rotation: f32,
    spin: f32,
    pulse: f32,
    phase: f32,
}

impl Scene {
    /// Read `scene.json`. A mistake comes back as a message saying where it is.
    pub fn from_json(text: &str) -> Result<Scene, String> {
        let mut def: SceneDef = serde_json::from_str(text).map_err(|e| e.to_string())?;
        def.clamp();
        let mut images: Vec<Image> = Vec::new();
        let mut index = |image: Image| match images.iter().position(|i| *i == image) {
            Some(i) => i,
            None => {
                images.push(image);
                images.len() - 1
            }
        };
        let mut layers = Vec::new();
        for (n, layer) in def.layers.into_iter().enumerate() {
            let image = match (&layer.image, &layer.gradient, &layer.emitter) {
                (_, Some(stops), _) => Image::Gradient(stops.iter().map(|c| c.0).collect()),
                (Some(name), _, _) => named(name, &def.images),
                (None, None, Some(e)) => named(&e.image, &def.images),
                (None, None, None) => return Err(format!("layer {}: needs an image, a gradient or an emitter", n + 1)),
            };
            let image = index(image);
            layers.push(Layer {
                def: layer,
                image,
                particles: Vec::new(),
                due: 0.0,
                rng: 0x9E37_79B9 ^ (n as u32 + 1),
            });
        }
        let image_sizes = vec![None; images.len()];
        let mut scene = Scene {
            size: def.size,
            background: def.background.0,
            images,
            image_sizes,
            layers,
            time: 0.0,
            look: [0.0; 2],
        };
        // Start with the particles already spread out, as if the scene had been running, for at
        // most half a minute so that long-lived particles don't keep it from starting.
        let warm = scene.layers.iter().filter_map(|l| l.def.emitter.as_ref()).map(|e| e.life[1]).fold(0.0, f32::max);
        let warm = warm.min(30.0);
        for _ in 0..(warm * 10.0) as u32 {
            scene.particles(0.1, None, &[]);
        }
        Ok(scene)
    }

    /// The pictures the scene uses; [`Quad::image`] indexes this list.
    pub fn images(&self) -> &[Image] {
        &self.images
    }

    /// Tell the scene how big an image file is, for layers that don't give a size.
    pub fn set_image_size(&mut self, image: usize, width: f32, height: f32) {
        self.image_sizes[image] = Some([width, height]);
    }

    /// Move the scene on by `dt` seconds and list what to draw, back to front. `mouse` is in
    /// scene pixels, or `None` when the mouse doesn't interact.
    pub fn step(&mut self, dt: f32, mouse: Option<[f32; 2]>, audio: &[f32]) -> Vec<Quad> {
        self.time += dt;
        let target = mouse.map_or([0.0; 2], |m| [m[0] - self.size[0] / 2.0, m[1] - self.size[1] / 2.0]);
        let ease = 1.0 - (-dt * 3.0).exp();
        self.look = [0, 1].map(|i| self.look[i] + (target[i] - self.look[i]) * ease);
        self.particles(dt, mouse, audio);
        let mut quads = Vec::new();
        for layer in &self.layers {
            let d = &layer.def;
            let level = loudness(d.music.as_ref(), audio);
            let music = |f: fn(&MusicDef) -> f32| d.music.as_ref().map_or(0.0, |m| f(m) * level);
            let grow = 1.0 + music(|m| m.scale);
            let glow = 1.0 + music(|m| m.opacity);
            let shift = [-self.look[0] * d.parallax, -self.look[1] * d.parallax];
            let additive = d.blend == Blend::Add;
            if let Some(e) = &d.emitter {
                let color = e.color.0;
                for p in &layer.particles {
                    let fade = if e.fade > 0.0 {
                        (p.age / e.fade).min((p.life - p.age) / e.fade).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let pulse =
                        if p.pulse > 0.0 { 0.55 + 0.45 * (p.phase + self.time * p.pulse * TAU).sin() } else { 1.0 };
                    quads.push(Quad {
                        image: layer.image,
                        center: [p.pos[0] + shift[0], p.pos[1] + shift[1]],
                        size: [p.size * grow; 2],
                        rotation: p.rotation.to_radians(),
                        color: [color[0], color[1], color[2], (color[3] * d.opacity * glow).min(1.0) * fade * pulse],
                        additive,
                    });
                }
                continue;
            }
            let key = |name: &str, base: f32| d.animate.get(name).map_or(base, |k| keyframe(k, self.time));
            let scale = key("scale", 1.0);
            let [w, h] = match (d.width, d.height, self.image_sizes[layer.image]) {
                (Some(w), Some(h), _) => [w, h],
                (Some(w), None, Some([iw, ih])) => [w, w * ih / iw],
                (None, Some(h), Some([iw, ih])) => [h * iw / ih, h],
                (None, None, Some(s)) => s,
                _ => self.size,
            };
            let color = d.color.0;
            quads.push(Quad {
                image: layer.image,
                center: [key("x", d.x) + shift[0], key("y", d.y) + shift[1]],
                size: [w * scale * grow, h * scale * grow],
                rotation: (key("rotation", d.rotation) + d.spin * self.time).to_radians(),
                color: [color[0], color[1], color[2], (color[3] * key("opacity", d.opacity) * glow).min(1.0)],
                additive,
            });
        }
        quads
    }

    fn particles(&mut self, dt: f32, mouse: Option<[f32; 2]>, audio: &[f32]) {
        let time = self.time;
        for layer in &mut self.layers {
            let Some(e) = &layer.def.emitter else { continue };
            for p in &mut layer.particles {
                p.age += dt;
                let wander = [(p.phase + time * 0.7).sin(), (p.phase * 1.3 + time * 0.53).cos()];
                let mut push = [0.0; 2];
                if let (Some(m), true) = (mouse, e.avoid > 0.0) {
                    let d = [p.pos[0] - m[0], p.pos[1] - m[1]];
                    let len = d[0].hypot(d[1]).max(1.0);
                    let strength = (1.0 - len / e.avoid).max(0.0) * e.avoid * 4.0;
                    push = [d[0] / len * strength, d[1] / len * strength];
                }
                for i in 0..2 {
                    p.vel[i] += e.gravity[i] * dt;
                    p.pos[i] += (p.vel[i] + wander[i] * e.wander + push[i]) * dt;
                }
                p.rotation += p.spin * dt;
            }
            layer.particles.retain(|p| p.age < p.life);
            let music = layer.def.music.as_ref();
            layer.due += (e.rate + music.map_or(0.0, |m| m.rate) * loudness(music, audio)) * dt;
            // Particles past `max` are let go rather than owed, however fast the emitter.
            let born = (layer.due as usize).min(e.max.saturating_sub(layer.particles.len()));
            layer.due = layer.due.fract();
            for _ in 0..born {
                let p = spawn(e, &mut layer.rng);
                layer.particles.push(p);
            }
        }
    }
}

fn spawn(e: &EmitterDef, rng: &mut u32) -> Particle {
    let mut r = |range: [f32; 2]| range[0] + (range[1] - range[0]) * random(rng);
    let angle = r(e.direction).to_radians();
    let speed = r(e.speed);
    Particle {
        pos: [r([e.area[0], e.area[0] + e.area[2]]), r([e.area[1], e.area[1] + e.area[3]])],
        vel: [angle.cos() * speed, angle.sin() * speed],
        age: 0.0,
        life: r(e.life),
        size: r(e.size),
        rotation: r([0.0, 360.0]),
        spin: r(e.spin),
        pulse: r(e.pulse),
        phase: r([0.0, TAU]),
    }
}

/// How loud the bands a layer follows are, from 0 to 1.
fn loudness(music: Option<&MusicDef>, audio: &[f32]) -> f32 {
    let Some(m) = music else { return 0.0 };
    let (from, to) = (m.bands[0].min(m.bands[1]), m.bands[0].max(m.bands[1]));
    audio.iter().take(to.saturating_add(1)).skip(from).fold(0.0f32, |a, &l| a.max(l)).clamp(0.0, 1.0)
}

/// 0 to 1, from a small fast generator, so a scene plays the same way every time.
fn random(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 8) as f32 / (1u32 << 24) as f32
}

/// A property's value at `time` from `[seconds, value]` keys, eased in and out between keys,
/// and repeating from the start after the last key.
fn keyframe(keys: &[[f32; 2]], time: f32) -> f32 {
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return 0.0 };
    let t = if last[0] > 0.0 { time % last[0] } else { 0.0 };
    if t <= first[0] {
        return first[1];
    }
    for pair in keys.windows(2) {
        let ([t0, v0], [t1, v1]) = (pair[0], pair[1]);
        if t <= t1 {
            let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
            return v0 + (v1 - v0) * (0.5 - 0.5 * (f * std::f32::consts::PI).cos());
        }
    }
    last[1]
}

fn named(name: &str, files: &std::collections::HashMap<String, String>) -> Image {
    match (files.get(name), name) {
        (Some(file), _) => Image::File(file.clone()),
        (None, "glow") => Image::Glow,
        (None, "circle") => Image::Circle,
        (None, file) => Image::File(file.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r##"{
        "size": [1000, 500],
        "background": "#102030",
        "images": { "moon": "moon.png" },
        "layers": [
            { "gradient": ["#000000", "#ffffff"], "x": 500, "y": 250, "width": 1000, "height": 500 },
            { "image": "moon", "x": 800, "y": 100, "parallax": 0.1, "animate": { "opacity": [[0, 0], [2, 1], [4, 0]] } },
            { "emitter": { "image": "glow", "rate": 10, "max": 15, "life": [2, 2], "area": [0, 0, 1000, 500],
                           "size": [4, 8], "color": "#ffcc00", "fade": 0.5, "avoid": 100 }, "blend": "add" }
        ]
    }"##;

    #[test]
    fn reads_layers_and_images() {
        let scene = Scene::from_json(SCENE).unwrap();
        assert_eq!(scene.size, [1000.0, 500.0]);
        assert_eq!(scene.background, [16.0 / 255.0, 32.0 / 255.0, 48.0 / 255.0, 1.0]);
        assert!(matches!(&scene.images()[0], Image::Gradient(s) if s.len() == 2));
        assert_eq!(scene.images()[1], Image::File("moon.png".into()));
        assert_eq!(scene.images()[2], Image::Glow);
    }

    #[test]
    fn mistakes_are_reported() {
        assert!(Scene::from_json(r#"{ "layers": [ { "x": 1 } ] }"#).err().unwrap().contains("layer 1"));
        assert!(Scene::from_json(r#"{ "background": "blue" }"#).is_err());
    }

    #[test]
    fn keyframes_ease_and_repeat() {
        let keys = [[0.0, 0.0], [2.0, 1.0], [4.0, 0.0]];
        assert_eq!(keyframe(&keys, 0.0), 0.0);
        assert!((keyframe(&keys, 1.0) - 0.5).abs() < 1e-6);
        assert!((keyframe(&keys, 2.0) - 1.0).abs() < 1e-6);
        assert!((keyframe(&keys, 5.0) - 0.5).abs() < 1e-6, "repeats after the last key");
    }

    #[test]
    fn layers_use_the_image_size_parallax_and_animation() {
        let mut scene = Scene::from_json(SCENE).unwrap();
        scene.set_image_size(1, 200.0, 100.0);
        let quads = scene.step(1.0, None, &[]);
        let moon = quads.iter().find(|q| q.image == 1).unwrap();
        assert_eq!(moon.size, [200.0, 100.0]);
        assert!((moon.color[3] - 0.5).abs() < 0.01, "half-way through fading in");
        // The mouse to the right moves a parallax layer to the left, a little more each frame.
        let x =
            |s: &mut Scene| s.step(0.1, Some([1000.0, 250.0]), &[]).iter().find(|q| q.image == 1).unwrap().center[0];
        let (a, b) = (x(&mut scene), x(&mut scene));
        assert!(a < 800.0 && b < a && b > 800.0 - 50.0);
    }

    #[test]
    fn emitters_keep_to_their_limit_and_fade() {
        let mut scene = Scene::from_json(SCENE).unwrap();
        for _ in 0..100 {
            let sparks: Vec<_> = scene.step(0.05, None, &[]).into_iter().filter(|q| q.image == 2).collect();
            assert!(!sparks.is_empty() && sparks.len() <= 15);
            assert!(sparks.iter().all(|q| q.additive && q.color[3] <= 1.0 && (4.0..=8.0).contains(&q.size[0])));
        }
    }

    #[test]
    fn particles_move_away_from_the_mouse() {
        let near = |mouse| {
            let swarm = r#"{ "layers": [ { "emitter": { "image": "glow", "rate": 50, "life": [2, 2],
                "area": [450, 200, 100, 100], "size": [4, 4], "avoid": 100 } } ] }"#;
            let mut scene = Scene::from_json(swarm).unwrap();
            let count = |q: &&Quad| (q.center[0] - 500.0).hypot(q.center[1] - 250.0) < 50.0;
            (0..40).map(|_| scene.step(0.05, mouse, &[]).iter().filter(count).count()).sum::<usize>()
        };
        let (with, without) = (near(Some([500.0, 250.0])), near(None));
        assert!(with < without / 2, "{with} near the mouse, {without} without it");
    }

    #[test]
    fn any_numbers_are_safe() {
        let wild = r#"{ "size": [0, 1e39], "layers": [
            { "image": "glow", "x": 1e39, "y": -1e39, "width": 1e39, "spin": 1e39, "opacity": 1e39,
              "animate": { "x": [[0, 1e39], [1e39, -1e39]] },
              "music": { "bands": [18446744073709551615, 5], "scale": 1e39, "opacity": 1e39 } },
            { "emitter": { "image": "glow", "rate": 1e39, "max": 18446744073709551615, "life": [1e39, 1e39],
              "area": [0, 0, 1e39, 1e39], "size": [1e39, 1e39], "speed": [1e39, 1e39], "gravity": [1e39, 1e39],
              "spin": [1e39, 1e39], "pulse": [1e39, 1e39], "wander": 1e39, "avoid": 1e39 },
              "music": { "bands": [0, 18446744073709551615], "rate": 1e39 } },
            { "emitter": { "image": "circle", "rate": 1e39, "max": 18446744073709551615, "life": [1, 1],
              "area": [0, 0, 1, 1], "size": [1, 1] } } ] }"#;
        let started = std::time::Instant::now();
        let mut scene = Scene::from_json(wild).unwrap();
        assert!(scene.size.iter().all(|v| (1.0..=16384.0).contains(v)));
        for _ in 0..20 {
            let quads = scene.step(0.1, Some([1e30, -1e30]), &[1.0; 128]);
            assert!(quads.len() <= PARTICLES + 1);
            let numbers = |q: &Quad| {
                [q.center, q.size].into_iter().flatten().chain(q.color).chain([q.rotation]).collect::<Vec<_>>()
            };
            assert!(quads.iter().flat_map(numbers).all(f32::is_finite));
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "took {:?}", started.elapsed());
    }

    #[test]
    fn built_in_images_have_pixels() {
        let (w, h, px) = Image::Glow.pixels().unwrap();
        assert_eq!(px.len() as u32, w * h * 4);
        let middle = ((h / 2 * w + w / 2) * 4 + 3) as usize;
        assert!(px[middle] > 200 && px[3] == 0, "bright middle, clear corner");
        let (_, _, g) = Image::Gradient(vec![[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]]).pixels().unwrap();
        assert_eq!((g[0], g[g.len() - 4]), (0, 255));
        assert!(Image::File("a.png".into()).pixels().is_none());
    }

    #[test]
    fn the_cookbook_scenes_read() {
        let book = include_str!("../../../docs/cookbook.md");
        let scenes: Vec<&str> = book
            .split("```json")
            .skip(1)
            .filter_map(|r| r.split("```").next())
            .filter(|r| r.contains("\"layers\""))
            .collect();
        assert!(scenes.len() >= 4);
        for text in scenes {
            if let Err(e) = Scene::from_json(text) {
                panic!("{e} in\n{text}");
            }
        }
    }

    #[test]
    fn layers_follow_the_music() {
        let scene = r#"{ "layers": [
            { "image": "glow", "x": 0, "y": 0, "width": 100, "height": 100, "opacity": 0.4,
              "music": { "bands": [0, 3], "scale": 0.5, "opacity": 1 } },
            { "emitter": { "image": "glow", "rate": 0, "life": [9, 9], "area": [0, 0, 10, 10], "size": [5, 5] },
              "music": { "rate": 20 } } ] }"#;
        let mut quiet = Scene::from_json(scene).unwrap();
        let mut loud = Scene::from_json(scene).unwrap();
        let mut levels = [0.0; 128];
        levels[2] = 1.0;
        let (mut q, mut l) = (vec![], vec![]);
        for _ in 0..10 {
            q = quiet.step(0.1, None, &[0.0; 128]);
            l = loud.step(0.1, None, &levels);
        }
        assert_eq!((q[0].size[0], q[0].color[3]), (100.0, 0.4));
        assert_eq!((l[0].size[0], l[0].color[3]), (150.0, 0.8));
        // Twenty particles a second for a second.
        assert_eq!((q.len(), l.len()), (1, 21));
    }
}

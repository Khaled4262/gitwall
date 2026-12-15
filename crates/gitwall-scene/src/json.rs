//! The `scene.json` format, with a default for every field that can have one.
use serde::{Deserialize, Deserializer};
use std::collections::HashMap;

/// The most particles a scene keeps at once, over all its emitters.
pub const PARTICLES: usize = 20_000;
/// Far beyond any real scene in pixels, seconds or degrees, yet small enough that sums and products
/// of a few never reach infinity.
const FAR: f32 = 1e6;

impl SceneDef {
    /// Bring every number into a range a scene can use. JSON can't say NaN, but a number too large
    /// for an `f32` reads as infinity, and a huge count could take all the memory.
    pub fn clamp(&mut self) {
        let far = |v: &mut f32| *v = v.clamp(-FAR, FAR);
        self.size = self.size.map(|v| v.clamp(1.0, 16384.0));
        let mut budget = PARTICLES;
        for layer in &mut self.layers {
            for v in [&mut layer.x, &mut layer.y, &mut layer.rotation, &mut layer.spin, &mut layer.opacity] {
                far(v);
            }
            far(&mut layer.parallax);
            layer.width.iter_mut().chain(&mut layer.height).for_each(|v| *v = v.clamp(0.0, FAR));
            layer.animate.values_mut().flatten().flatten().for_each(far);
            if let Some(m) = &mut layer.music {
                [&mut m.scale, &mut m.opacity, &mut m.rate].into_iter().for_each(far);
            }
            if let Some(e) = &mut layer.emitter {
                e.rate = e.rate.clamp(0.0, FAR);
                e.max = e.max.min(budget);
                budget -= e.max;
                let pairs = [&mut e.life, &mut e.direction, &mut e.speed, &mut e.size, &mut e.spin, &mut e.gravity];
                pairs.into_iter().flatten().chain(&mut e.area).chain(&mut e.pulse).for_each(far);
                [&mut e.wander, &mut e.fade, &mut e.avoid].into_iter().for_each(far);
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneDef {
    #[serde(default = "canvas")]
    pub size: [f32; 2],
    #[serde(default = "black")]
    pub background: Color,
    /// Names for image files in the scene's folder.
    #[serde(default)]
    pub images: HashMap<String, String>,
    #[serde(default)]
    pub layers: Vec<LayerDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerDef {
    pub image: Option<String>,
    pub gradient: Option<Vec<Color>>,
    pub emitter: Option<EmitterDef>,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    #[serde(default)]
    pub rotation: f32,
    /// Degrees per second.
    #[serde(default)]
    pub spin: f32,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default = "white")]
    pub color: Color,
    #[serde(default)]
    pub blend: Blend,
    /// How far the layer moves against the mouse: 0 stays put, 0.05 moves 5% of the way.
    #[serde(default)]
    pub parallax: f32,
    /// Keyframes for `x`, `y`, `scale`, `rotation` and `opacity`: `[[seconds, value], ...]`.
    #[serde(default)]
    pub animate: HashMap<String, Vec<[f32; 2]>>,
    /// How the layer follows the music the PC plays.
    pub music: Option<MusicDef>,
}

/// A layer's response to the music, at full volume; it scales down with the level.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicDef {
    /// Which of the 128 levels to follow, lowest to highest pitch: the loudest one counts.
    /// 0 to 24 is the bass.
    #[serde(default = "bass")]
    pub bands: [usize; 2],
    /// How much bigger the layer or its particles get: 0.2 is 20% bigger.
    #[serde(default)]
    pub scale: f32,
    /// How much brighter: 1 is twice as bright, up to fully opaque.
    #[serde(default)]
    pub opacity: f32,
    /// For an emitter: more particles per second.
    #[serde(default)]
    pub rate: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmitterDef {
    pub image: String,
    /// New particles per second, up to `max` at once.
    pub rate: f32,
    #[serde(default = "hundred")]
    pub max: usize,
    /// Seconds each particle lives, between the two values.
    pub life: [f32; 2],
    /// Where particles appear: `[x, y, width, height]`.
    pub area: [f32; 4],
    /// Degrees: 0 is to the right, 90 is down.
    #[serde(default = "all_round")]
    pub direction: [f32; 2],
    /// Pixels per second.
    #[serde(default)]
    pub speed: [f32; 2],
    pub size: [f32; 2],
    /// Degrees per second.
    #[serde(default)]
    pub spin: [f32; 2],
    /// Pixels per second, per second.
    #[serde(default)]
    pub gravity: [f32; 2],
    /// Pixels per second of slow, random drifting.
    #[serde(default)]
    pub wander: f32,
    /// Twinkles per second; 0 for a steady light.
    #[serde(default)]
    pub pulse: [f32; 2],
    /// Seconds to fade in at the start and out at the end.
    #[serde(default)]
    pub fade: f32,
    /// Particles closer than this many pixels to the mouse are pushed away.
    #[serde(default)]
    pub avoid: f32,
    #[serde(default = "white")]
    pub color: Color,
}

#[derive(Deserialize, Default, PartialEq, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    #[default]
    Normal,
    /// Adds light: for glows and sparks.
    Add,
}

/// `"#rrggbb"` or `"#rrggbbaa"`, as RGBA from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [f32; 4]);

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
        let text = String::deserialize(d)?;
        let hex = text.strip_prefix('#').filter(|h| (h.len() == 6 || h.len() == 8) && h.is_ascii());
        let byte = |i: usize| hex.and_then(|h| u8::from_str_radix(h.get(i..i + 2)?, 16).ok()).map(|b| b as f32 / 255.0);
        match (byte(0), byte(2), byte(4)) {
            (Some(r), Some(g), Some(b)) => {
                Ok(Color([r, g, b, if text.len() == 9 { byte(6).unwrap_or(1.0) } else { 1.0 }]))
            }
            _ => Err(serde::de::Error::custom(format!("`{text}` is not a colour like \"#ffcc00\""))),
        }
    }
}

fn canvas() -> [f32; 2] {
    [1920.0, 1080.0]
}
fn black() -> Color {
    Color([0.0, 0.0, 0.0, 1.0])
}
fn white() -> Color {
    Color([1.0; 4])
}
fn one() -> f32 {
    1.0
}
fn hundred() -> usize {
    100
}
fn bass() -> [usize; 2] {
    [0, 24]
}
fn all_round() -> [f32; 2] {
    [0.0, 360.0]
}

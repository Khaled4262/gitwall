//! Wallpapers gitwall draws itself on the GPU instead of in a WebView: WGSL shaders and
//! scenes. Each monitor's wallpaper draws on its own thread at the chosen frame rate, and draws
//! nothing at all while paused.
use crate::clock::{self, Cards};
use crate::desktop::Rect;
use crate::feeds::Wants;
use crate::library::{Loading, SOURCE_BYTES, read_text};
use gitwall_render::{Canvas, Globals, Gpu, RenderPass, Setting, Shader, Sprite, Sprites, Texture, TextureFormat};
use gitwall_scene::{Image, Scene};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_INVALIDARG, POINT};
use windows::Win32::Graphics::Imaging::GUID_WICPixelFormat32bppRGBA;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// What to draw: a shader's file and its settings, or a scene's `scene.json`.
pub enum Painting {
    Shader(PathBuf, Vec<(String, Setting)>),
    Scene(PathBuf),
}

/// A change the app sends to a running wallpaper.
enum Change {
    Options(Options),
    Settings(Vec<(String, Setting)>),
    Cards(Option<Cards>),
}

/// Settings the app changes while a wallpaper runs.
#[derive(Clone, Copy)]
pub struct Options {
    pub fps: u32,
    pub brightness: f32,
    pub mouse: bool,
    pub paused: bool,
}

pub struct Native {
    send: Sender<Change>,
    thread: Option<JoinHandle<()>>,
}

impl Native {
    /// Start drawing `painting` into `hwnd`, which covers `rect`. Returns what is wrong if the
    /// wallpaper can't be drawn, such as a mistake in a shader. `loading` is kept until it is built,
    /// even if that takes longer than `start` waits, and until the card has drawn a few frames.
    pub fn start(
        gpu: Arc<Gpu>,
        hwnd: isize,
        rect: Rect,
        painting: Painting,
        options: Options,
        feeds: Arc<Wants>,
        loading: Loading,
    ) -> Result<Native, String> {
        let (send, receive) = channel();
        let (report, result) = channel();
        let thread = std::thread::spawn(move || {
            // Pictures and the clock are made with COM objects.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            // SAFETY: the window outlives this thread: `Native` is dropped, and joins it, first. If
            // `start` stops waiting, the window is the screen's, kept until the displays change,
            // while the thread finishes and drops its canvas without drawing.
            let made = unsafe { Canvas::new(gpu.clone(), hwnd, rect.w as u32, rect.h as u32) }
                .and_then(|canvas| Drawing::new(&gpu, canvas.format(), &painting).map(|d| (canvas, d)));
            match made {
                Ok((canvas, drawing)) => {
                    if report.send(Ok(())).is_ok() {
                        run(canvas, drawing, rect, options, receive, &feeds, loading);
                    }
                }
                Err(e) => {
                    let _ = report.send(Err(e));
                }
            }
        });
        // The panel and every other screen wait meanwhile, so a wallpaper gets ten seconds.
        match result.recv_timeout(Duration::from_secs(10)) {
            Ok(made) => made?,
            Err(_) => return Err("it took too long to start".into()),
        }
        Ok(Native { send, thread: Some(thread) })
    }

    pub fn set(&self, options: Options) {
        let _ = self.send.send(Change::Options(options));
    }

    /// Change the wallpaper's own settings (only shaders have them).
    pub fn settings(&self, settings: Vec<(String, Setting)>) {
        let _ = self.send.send(Change::Settings(settings));
    }

    /// Show the clock and calendar over the wallpaper, or `None` for neither.
    pub fn cards(&self, cards: Option<Cards>) {
        let _ = self.send.send(Change::Cards(cards));
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        let (send, _) = channel();
        self.send = send; // closing the channel ends the thread
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

enum Drawing {
    Shader(Shader),
    Scene { scene: Scene, sprites: Sprites, textures: Vec<Texture> },
}

impl Drawing {
    fn new(gpu: &Arc<Gpu>, format: TextureFormat, painting: &Painting) -> Result<Drawing, String> {
        let read = |path: &Path| read_text(path, SOURCE_BYTES).map_err(|e| format!("{}: {e}", path.display()));
        match painting {
            Painting::Shader(path, settings) => Ok(Drawing::Shader(Shader::new(gpu, format, &read(path)?, settings)?)),
            Painting::Scene(path) => {
                let mut scene = Scene::from_json(&read(path)?)?;
                let mut sprites = Sprites::new(gpu, format);
                let folder = path.parent().unwrap_or(Path::new("."));
                let mut textures = Vec::new();
                for (i, image) in scene.images().to_vec().iter().enumerate() {
                    let (w, h, px) = match image {
                        Image::File(file) => {
                            let path = crate::library::inside(folder, file)
                                .ok_or_else(|| format!("{file} isn't a file in the scene's folder"))?;
                            let (w, h, px) = decode(&path).map_err(|e| format!("{file}: {e}"))?;
                            scene.set_image_size(i, w as f32, h as f32);
                            (w, h, px)
                        }
                        built_in => built_in.pixels().unwrap_or_default(),
                    };
                    textures.push(sprites.texture(w, h, &px));
                }
                Ok(Drawing::Scene { scene, sprites, textures })
            }
        }
    }

    /// Draw one frame, `dt` seconds after the last, with `cards` on top; `mouse` is in monitor
    /// pixels.
    fn draw(&mut self, canvas: &mut Canvas, globals: &Globals, dt: f32, mouse: Option<[f32; 2]>, cards: &mut Overlay) {
        match self {
            Drawing::Shader(shader) => canvas.draw([0.0; 3], |pass| {
                shader.draw(pass, globals);
                cards.draw(pass, globals);
            }),
            Drawing::Scene { scene, sprites, textures } => {
                // The scene's canvas covers the monitor, centred and cropped if the shapes differ.
                let [w, h] = globals.resolution;
                let scale = (w / scene.size[0]).max(h / scene.size[1]);
                let offset = [(w - scene.size[0] * scale) / 2.0, (h - scene.size[1] * scale) / 2.0];
                let mouse = mouse.map(|m| [(m[0] - offset[0]) / scale, (m[1] - offset[1]) / scale]);
                let list: Vec<Sprite> = scene
                    .step(dt, mouse, globals.audio.as_flattened())
                    .into_iter()
                    .map(|q| Sprite {
                        texture: textures[q.image],
                        center: [offset[0] + q.center[0] * scale, offset[1] + q.center[1] * scale],
                        size: [q.size[0] * scale, q.size[1] * scale],
                        rotation: q.rotation,
                        color: q.color,
                        additive: q.additive,
                    })
                    .collect();
                let background = std::array::from_fn(|i| scene.background[i] * globals.brightness);
                canvas.draw(background, |pass| {
                    sprites.draw(pass, globals, &list);
                    cards.draw(pass, globals);
                });
            }
        }
    }
}

/// The clock and calendar cards, painted again when what they show changes.
struct Overlay {
    sprites: Sprites,
    texture: Option<Texture>,
    cards: Option<Cards>,
    /// The cards' size in pixels, and the minute they show.
    painted: Option<([f32; 2], clock::Stamp)>,
}

impl Overlay {
    fn draw(&mut self, pass: &mut RenderPass<'_>, globals: &Globals) {
        let Some(cards) = &self.cards else { return };
        let minute = clock::minute();
        if self.painted.is_none_or(|(_, m)| m != minute) {
            self.painted = None;
            if let Ok(Some((w, h, px))) = clock::paint(cards) {
                match self.texture {
                    Some(t) => self.sprites.replace(t, w, h, &px),
                    None => self.texture = Some(self.sprites.texture(w, h, &px)),
                }
                self.painted = Some(([w as f32, h as f32], minute));
            }
        }
        let (Some(texture), Some(([w, h], _))) = (self.texture, self.painted) else { return };
        let sprite = Sprite {
            texture,
            center: [globals.resolution[0] - clock::RIGHT * cards.scale - w / 2.0, clock::TOP * cards.scale + h / 2.0],
            size: [w, h],
            rotation: 0.0,
            color: [1.0; 4],
            additive: false,
        };
        // The panel's brightness dims the wallpaper, not the cards.
        self.sprites.draw(pass, &Globals { brightness: 1.0, ..*globals }, &[sprite]);
    }
}

fn run(
    mut canvas: Canvas,
    mut drawing: Drawing,
    rect: Rect,
    mut options: Options,
    changes: Receiver<Change>,
    feeds: &Wants,
    loading: Loading,
) {
    // A shader that freezes the card may take the PC with it before gitwall can act, so the
    // wallpaper stays noted until its first frames are done.
    let (mut loading, mut frames) = (Some(loading), 0);
    // The clock only runs while the wallpaper plays, so it continues where it paused.
    let (mut clock, mut last) = (0.0f32, Instant::now());
    let mut overlay =
        Overlay { sprites: Sprites::new(canvas.gpu(), canvas.format()), texture: None, cards: None, painted: None };
    loop {
        // No frame-rate cap means as fast as the screen refreshes, which presenting waits for.
        let fps = if options.fps == 0 { 240 } else { options.fps };
        let wait = if options.paused { Duration::MAX } else { Duration::from_secs_f64(1.0 / fps as f64) };
        let started = Instant::now();
        // Wait out the frame, taking any setting changes that arrive meanwhile.
        loop {
            match changes.recv_timeout(wait.saturating_sub(started.elapsed())) {
                Ok(Change::Cards(cards)) => {
                    if overlay.cards != cards {
                        overlay.cards = cards;
                        overlay.painted = None;
                    }
                }
                Ok(Change::Settings(settings)) => {
                    if let Drawing::Shader(shader) = &drawing {
                        shader.set(&settings);
                    }
                }
                Ok(Change::Options(o)) => {
                    let resumed = options.paused && !o.paused;
                    let paused = !options.paused && o.paused;
                    options = o;
                    if resumed {
                        last = Instant::now();
                    }
                    if resumed || paused {
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if canvas.gpu().lost() {
            // The app makes a new `Gpu` and starts over.
            return;
        }
        if options.paused {
            // Quitting or shutting down while paused is not the wallpaper's fault.
            if let Some(l) = &loading {
                l.release();
            }
            continue;
        }
        if let Some(l) = &loading {
            l.mark();
        }
        let dt = last.elapsed().as_secs_f32();
        clock += dt;
        last = Instant::now();
        let mouse = options.mouse.then(|| mouse(rect));
        let mut globals = Globals {
            resolution: [rect.w as f32, rect.h as f32],
            mouse: mouse.unwrap_or([-1.0, -1.0]),
            time: clock,
            brightness: options.brightness,
            ..Default::default()
        };
        for (i, level) in feeds.levels.lock().unwrap_or_else(|e| e.into_inner()).iter().take(128).enumerate() {
            globals.audio[i / 4][i % 4] = *level;
        }
        drawing.draw(&mut canvas, &globals, dt, mouse, &mut overlay);
        if loading.is_some() {
            frames += 1;
            if frames == 3 && canvas.gpu().finished() {
                loading = None;
            }
        }
    }
}

/// The cursor, from the top-left corner of the monitor.
fn mouse(rect: Rect) -> [f32; 2] {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    [(p.x - rect.x) as f32, (p.y - rect.y) as f32]
}

/// The widest and highest picture a scene can use: graphics cards hold no larger, and its pixels
/// already take 256 MB.
const PICTURE_SIDE: u32 = 8192;

/// Read a picture file (PNG, JPEG and the other formats Windows knows) as RGBA pixels.
fn decode(path: &Path) -> windows::core::Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let (_, converter) = crate::wic::open(path, &GUID_WICPixelFormat32bppRGBA)?;
        let (mut w, mut h) = (0, 0);
        converter.GetSize(&mut w, &mut h)?;
        if w > PICTURE_SIDE || h > PICTURE_SIDE {
            let why =
                format!("it is {w} by {h} pixels, and a scene's pictures can be at most {PICTURE_SIDE} on a side");
            return Err(windows::core::Error::new(E_INVALIDARG, why));
        }
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        converter.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        Ok((w, h, pixels))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 24-bit BMP file of `w` by `h` black pixels.
    fn bmp(w: u32, h: u32) -> Vec<u8> {
        let size = 54 + (w * 3).div_ceil(4) * 4 * h;
        let mut file = b"BM".to_vec();
        for field in [size, 0, 54, 40, w, h] {
            file.extend(field.to_le_bytes());
        }
        file.extend([1, 0, 24, 0]);
        file.resize(size as usize, 0);
        file
    }

    #[test]
    fn scene_pictures_larger_than_a_graphics_card_holds_are_refused() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let dir = std::env::temp_dir().join("gitwall-test-decode");
        std::fs::create_dir_all(&dir).unwrap();
        let (fits, wide) = (dir.join("fits.bmp"), dir.join("wide.bmp"));
        std::fs::write(&fits, bmp(PICTURE_SIDE, 2)).unwrap();
        std::fs::write(&wide, bmp(PICTURE_SIDE + 1, 2)).unwrap();
        let (w, h, pixels) = decode(&fits).unwrap();
        assert_eq!((w, h, pixels.len()), (PICTURE_SIDE, 2, PICTURE_SIDE as usize * 2 * 4));
        assert!(decode(&wide).unwrap_err().message().contains("8193 by 2"));
    }
}

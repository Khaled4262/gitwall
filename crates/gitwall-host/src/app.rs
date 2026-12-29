//! Application state: one wallpaper per monitor, the control panel and the settings that tie them together.
use crate::audio;
use crate::browser::{self, BROWSER, OFFLINE, OfflineProfile, environment, guarded, lock, map_hosts};
use crate::clock::Cards;
use crate::config::Config;
use crate::consent::{self, Grant};
use crate::data::{Fresh, LOADING, RealDisk};
use crate::desktop::{self, Desktop, Host, Monitor};
use crate::feeds::{Feed, Wants};
use crate::hash;
use crate::layer::CardLayer;
use crate::library::{self, Feeds, Kind, Loading, Wallpaper};
use crate::native::{self, Native, Painting};
use crate::picture::Picture;
use crate::{calendar, input, system};
use gitwall_render::Setting;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
use tao::window::{Icon, Theme, Window, WindowBuilder, WindowId};
use tray_icon::menu::{CheckMenuItem, MenuId};
use wry::{DragDropEvent, MemoryUsageLevel, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How long a shader or scene stays hidden before it frees the graphics card's memory.
const SLEEP_AFTER: Duration = Duration::from_secs(30);
/// The control panel: the only page gitwall takes orders from, and the only one its window shows.
const PANEL: &str = "https://app.example/panel.html";

/// Events delivered to the main loop.
pub enum Event {
    Ipc(String),
    Menu(MenuId),
    TrayClick,
    Signal(system::Signal),
    Feed(Feed),
    /// The page on this wallpaper window crashed, hung, or lost its browser.
    ViewFailed(isize),
    /// Files dropped on the control panel.
    Dropped(Vec<PathBuf>),
    /// The user's answer to whether a wallpaper may have the live data it asks for (see `App::ask`).
    Decided {
        id: String,
        files: String,
        allowed: Feeds,
        /// For a website: whether it may load at all.
        internet: bool,
    },
}

pub type Target = EventLoopWindowTarget<Event>;

/// Whether a message came from the control panel's own page, and not from anything it was made to
/// show instead.
fn from_panel(uri: &str) -> bool {
    uri == PANEL
}

/// Where a wallpaper's page may go: a website anywhere on https, any other page only around its own
/// host.
fn reach(w: &Wallpaper) -> String {
    if w.kind == Kind::Url { "https://".into() } else { w.url.split_inclusive('/').take(3).collect() }
}

/// Say what keeps the control panel from opening, in a window of its own on its own thread, so the
/// wallpapers play on.
fn alert(problem: String) {
    std::thread::spawn(move || {
        rfd::MessageDialog::new()
            .set_title("gitwall")
            .set_description(problem)
            .set_level(rfd::MessageLevel::Error)
            .show();
    });
}

/// Tell the main loop when the page's renderer or browser process exits or stops responding.
/// The graphics process is left out: the browser restarts it, and pages redraw.
fn watch_failures(view: &WebView, host: isize, proxy: EventLoopProxy<Event>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    let handler = webview2_com::ProcessFailedEventHandler::create(Box::new(move |_, args| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_UNKNOWN_PROCESS_EXITED;
        if let Some(args) = args {
            unsafe { args.ProcessFailedKind(&mut kind)? };
        }
        if [
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
        ]
        .contains(&kind)
        {
            let _ = proxy.send_event(Event::ViewFailed(host));
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe {
        let _ = view.webview().add_ProcessFailed(&handler, &mut token);
    }
}

/// Note that a page failed at `now`. True once that is the third time within a minute, when
/// loading it again would only fail again.
fn failing(crashes: &mut Vec<Instant>, now: Instant) -> bool {
    crashes.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
    crashes.push(now);
    crashes.len() >= 3
}

/// `text` with the gitwall folder written as `.` and the user's folder as `%USERPROFILE%`, so that
/// a log attached to an issue doesn't show the user's name or where they keep things.
fn without_user_folders(text: &str, gitwall: &Path, profile: Option<&Path>) -> String {
    let mut text = text.to_string();
    for (folder, name) in [(Some(gitwall), "."), (profile, "%USERPROFILE%")] {
        let folder = folder.map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if folder.is_empty() {
            continue;
        }
        // Windows ignores case in paths. ASCII lowercase keeps every character's position.
        let mut found = text.to_ascii_lowercase().match_indices(&folder).map(|(at, _)| at).collect::<Vec<_>>();
        while let Some(at) = found.pop() {
            text.replace_range(at..at + folder.len(), name);
        }
    }
    text
}

/// Of the shaders and scenes on show (id, whether built in), those to leave out after the graphics
/// card was lost: the added ones, as the built-in ones are known to run; else all of them.
fn suspects(shown: &[(String, bool)]) -> Vec<String> {
    let added = shown.iter().any(|(_, built_in)| !built_in);
    shown.iter().filter(|(_, built_in)| !added || !built_in).map(|(id, _)| id.clone()).collect()
}

struct Screen {
    monitor: Monitor,
    // The page or the GPU drawing that shows the wallpaper. Declared before `host` so they are
    // dropped before their window.
    view: Option<WebView>,
    native: Option<Native>,
    picture: Option<Picture>,
    /// The clock and calendar over a page.
    layer: Option<CardLayer>,
    host: Host,
    wallpaper: String,
    paused: bool,
    /// Since when no one can see the screen: it is covered, locked or used remotely.
    hidden_since: Option<Instant>,
    /// When its shader or scene started, to tell one that takes the graphics card with it.
    started: Instant,
    /// A shader or scene put away while hidden for long, to free the graphics card's memory.
    asleep: bool,
    /// Live data the wallpaper wants.
    feeds: Feeds,
    /// The fingerprint of a web page's files when it loaded (see `consent`).
    files: String,
    /// Their names, sizes and times then.
    stamp: String,
    /// Its page failed: it is loaded again at the next tick.
    failed: bool,
    /// When its page last failed, to tell a page that keeps failing.
    crashes: Vec<Instant>,
}

impl Screen {
    fn loaded(&self) -> bool {
        self.view.is_some() || self.native.is_some() || self.picture.is_some()
    }

    fn unload(&mut self) {
        self.layer = None;
        self.view = None;
        self.native = None;
        self.picture = None;
    }
}

pub struct App {
    cfg: Config,
    lib: Vec<Wallpaper>,
    /// Wallpapers in the library that can't be shown, by id, with the reason.
    skipped: Vec<(String, String)>,
    /// Wallpapers not shown until chosen again, as they crashed gitwall or kept crashing.
    left_out: BTreeMap<String, &'static str>,
    /// Where each wallpaper is noted while it loads (see `Loading`).
    loading: PathBuf,
    desktop: Option<Desktop>,
    screens: Vec<Screen>,
    panel: Option<(Window, WebView)>,
    /// The folder of the browser profile for pages that may use the internet: websites, and
    /// wallpapers allowed it. Or why there is none, as for the next two.
    online: Result<PathBuf, String>,
    /// The browser profile for every other page, with the `OFFLINE` flags. A profile's browser
    /// keeps the flags it started with, so the two can't share one.
    offline: Result<OfflineProfile, String>,
    /// gitwall's own pages.
    web_dir: Result<PathBuf, String>,
    /// What went wrong as gitwall started, for the log, and for the panel until it has shown it.
    startup: Vec<String>,
    untold: Vec<String>,
    /// Why the wallpapers that should show now don't.
    failures: Vec<String>,
    proxy: EventLoopProxy<Event>,
    pause_item: CheckMenuItem,
    /// The calendar's events, read only while the calendar is on.
    events: Vec<Value>,
    ticks: u32,
    wants: Arc<Wants>,
    /// The last `livelyCurrentTrack` argument, for wallpapers that start or resume later.
    track: Value,
    /// The graphics card, opened when the first shader wallpaper starts.
    gpu: Option<Arc<gitwall_render::Gpu>>,
    /// When the graphics card was last lost.
    gpu_lost: Option<Instant>,
    /// Set by `--bench`, which measures wallpapers as they play.
    never_pause: bool,
    /// When the wallpapers last changed by themselves (see `Config::rotate`).
    rotated: Instant,
    /// Wallpapers whose question about live data is on screen, so each is asked once.
    asking: HashSet<String>,
}

impl App {
    pub fn new(
        mut cfg: Config,
        data_dir: &Path,
        fresh: Fresh,
        proxy: EventLoopProxy<Event>,
        pause_item: CheckMenuItem,
        wants: Arc<Wants>,
    ) -> App {
        input::enable(cfg.mouse);
        let (lib, skipped) = library::scan();
        let mut startup = fresh.problems;
        if !cfg.unsaved.is_empty() {
            startup.push(format!(
                "What you last chose under Permissions couldn't be saved, so nothing is allowed for: {}.",
                cfg.unsaved.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        if consent::approve_bundled(&mut cfg.grants, &lib, Wallpaper::fingerprint) || !cfg.unsaved.is_empty() {
            startup.extend(cfg.save().err());
        }
        let events = if cfg.calendar { calendar::events() } else { Vec::new() };
        let loading = data_dir.join(LOADING);
        let why = "gitwall stopped while loading it last time; choose it in the panel to try again";
        let left_out = Loading::unfinished(&loading)
            .into_iter()
            .map(|id| {
                // Noted again, so it stays left out until it loads once more.
                std::mem::forget(Loading::new(&loading, &id));
                (id, why)
            })
            .collect();
        App {
            cfg,
            lib,
            skipped,
            left_out,
            loading,
            desktop: None,
            screens: Vec::new(),
            panel: None,
            online: fresh.online,
            offline: fresh.offline.map(OfflineProfile::new),
            web_dir: fresh.web,
            untold: startup.clone(),
            startup,
            failures: Vec::new(),
            proxy,
            pause_item,
            events,
            ticks: 0,
            wants,
            track: Value::Null,
            gpu: None,
            gpu_lost: None,
            never_pause: false,
            rotated: Instant::now(),
            asking: HashSet::new(),
        }
    }

    /// Show `id` on every monitor without saving it, and never pause from now on: for `--bench`,
    /// which may run while the screen is locked.
    pub fn show_everywhere(&mut self, id: &str) {
        for s in &self.screens {
            self.cfg.displays.insert(s.monitor.name.clone(), id.to_string());
        }
        self.never_pause = true;
        self.load_and_log();
    }

    /// What `--bench` measured on: the frame rate and the monitors.
    pub fn describe(&self) -> String {
        let monitors: Vec<String> =
            self.screens.iter().map(|s| format!("{}x{}", s.monitor.rect.w, s.monitor.rect.h)).collect();
        format!("gitwall {VERSION} bench, {} FPS, monitors {}", self.cfg.fps, monitors.join(" + "))
    }

    pub fn has_wallpapers(&self) -> bool {
        !self.lib.is_empty()
    }

    pub fn is_paused(&self) -> bool {
        self.cfg.paused
    }

    /// (Re)create one wallpaper window per monitor, behind the desktop icons.
    pub fn build_screens(&mut self) {
        self.screens.clear();
        self.desktop = Desktop::find();
        if let Some(d) = &self.desktop {
            d.show_icons(self.cfg.icons);
        }
        for monitor in desktop::monitors() {
            let host = Host::new(monitor.rect);
            if let Some(d) = &self.desktop {
                d.attach(&host, monitor.rect);
            }
            self.screens.push(Screen {
                monitor,
                view: None,
                native: None,
                picture: None,
                layer: None,
                host,
                wallpaper: String::new(),
                paused: false,
                hidden_since: None,
                started: Instant::now(),
                asleep: false,
                feeds: Feeds::default(),
                files: String::new(),
                stamp: String::new(),
                failed: false,
                crashes: Vec::new(),
            });
        }
        let problems = self.load_wallpapers();
        self.write_log(&problems);
    }

    /// `gitwall-log.txt` next to the exe: what gitwall found, to help with display problems.
    fn write_log(&self, problems: &[String]) {
        let mut log = format!("gitwall {VERSION}\n");
        log += &self.desktop.as_ref().map_or("desktop: not found".into(), Desktop::describe);
        for s in &self.screens {
            let (m, got) = (s.monitor.rect, s.host.screen_rect());
            log += &format!(
                "\n{}{}: monitor {}x{} at {},{}; wallpaper window {}x{} at {},{}; dpi {}",
                s.monitor.name,
                if s.monitor.primary { " (primary)" } else { "" },
                m.w,
                m.h,
                m.x,
                m.y,
                got.w,
                got.h,
                got.x,
                got.y,
                s.host.dpi()
            );
        }
        for (id, why) in &self.skipped {
            log += &format!("\nproblem: {id} is left out: {why}");
        }
        for (id, why) in &self.left_out {
            log += &format!("\nproblem: {id} is left out: {why}");
        }
        if let Some(why) = &self.cfg.unreadable {
            log += &format!("\nproblem: {why}");
        }
        for p in self.startup.iter().chain(problems) {
            log += &format!("\nproblem: {p}");
        }
        let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let log = without_user_folders(&log, &library::root(), profile.as_deref());
        let _ = std::fs::write(library::root().join("gitwall-log.txt"), log + "\n");
    }

    /// Load the chosen wallpaper on every screen whose choice changed. Returns what went wrong,
    /// such as a mistake in a shader.
    fn load_wallpapers(&mut self) -> Vec<String> {
        let fallback = self.lib.first().map(|w| w.id.clone()).unwrap_or_default();
        let mut screens = std::mem::take(&mut self.screens);
        let mut problems = Vec::new();
        for s in &mut screens {
            let want = self.cfg.displays.get(&s.monitor.name).cloned().unwrap_or_else(|| fallback.clone());
            if (s.loaded() || s.asleep) && s.wallpaper == want {
                continue;
            }
            s.asleep = false;
            s.unload();
            s.host.clear();
            s.paused = false;
            if s.wallpaper != want {
                s.crashes.clear();
            }
            s.wallpaper = want;
            s.feeds = Feeds::default();
            let shown = self.lib.iter().find(|w| w.id == s.wallpaper && !self.left_out.contains_key(&w.id));
            if let Some(mut w) = shown.cloned() {
                let loading = Loading::new(&self.loading, &w.id);
                if w.kind == Kind::Web {
                    s.stamp = hash::stamp(&library::walls_dir().join(&w.id));
                }
                s.files = w.fingerprint();
                w.feeds = self.permitted(&w, &s.files);
                if matches!(w.kind, Kind::Shader | Kind::Scene) {
                    match self.native_view(s, &w, loading) {
                        Ok(n) => {
                            n.cards(self.cards(s));
                            s.started = Instant::now();
                            s.native = Some(n);
                        }
                        Err(e) => problems.push(format!("{}: {e}", w.title)),
                    }
                } else if w.kind == Kind::Picture {
                    let r = s.monitor.rect;
                    match Picture::show(s.host.0, r.w, r.h, Path::new(&w.url), self.cfg.brightness as f32) {
                        Ok(mut p) => {
                            p.set(self.cfg.brightness as f32, self.cards(s));
                            s.picture = Some(p);
                        }
                        Err(e) => problems.push(format!("{}: {e}", w.title)),
                    }
                } else {
                    let online = consent::online(&w, self.cfg.grants.get(&w.id), &s.files);
                    s.view = self.wallpaper_view(&s.host, &w, online).unwrap_or_else(|e| {
                        problems.push(format!("{}: {e}", w.title));
                        None
                    });
                    let cards = self.cards(s);
                    // Made after the page's window, so it shows above it.
                    s.layer = s.view.as_ref().and_then(|_| CardLayer::new(s.host.0)).map(|mut l| {
                        l.set(cards);
                        l
                    });
                }
                s.feeds = w.feeds;
            }
            s.host.show(s.loaded());
        }
        self.screens = screens;
        // The graphics driver holds tens of megabytes, so let it go when no shader shows.
        if !self.screens.iter().any(|s| s.native.is_some()) {
            self.gpu = None;
        }
        self.failures = problems.clone();
        self.update_input_targets();
        self.apply_pause();
        problems
    }

    /// The same, with what went wrong also in the log.
    fn load_and_log(&mut self) -> Vec<String> {
        let problems = self.load_wallpapers();
        if !problems.is_empty() {
            self.write_log(&problems);
        }
        problems
    }

    fn native_view(&mut self, s: &Screen, w: &Wallpaper, loading: Loading) -> Result<Native, String> {
        let gpu = match &self.gpu {
            Some(g) => g.clone(),
            None => self.gpu.insert(gitwall_render::Gpu::new()?).clone(),
        };
        let file = PathBuf::from(&w.url);
        let painting = if w.kind == Kind::Scene {
            Painting::Scene(file)
        } else {
            Painting::Shader(file, shader_settings(&self.cfg, w))
        };
        Native::start(
            gpu,
            s.host.0.0 as isize,
            s.monitor.rect,
            painting,
            native_options(&self.cfg, false),
            self.wants.clone(),
            loading,
        )
    }

    /// A guarded page in the profile for pages that may, or may not, use the internet, or why that
    /// profile can't be used.
    fn builder(&mut self, online: bool) -> Result<WebViewBuilder<'static>, String> {
        let environment = if online {
            environment(self.online.as_ref()?, BROWSER)?
        } else {
            let start = |folder: &Path| environment(folder, &format!("{BROWSER} {OFFLINE}"));
            self.offline.as_mut().map_err(|e| e.clone())?.start(&RealDisk, start)?
        };
        Ok(guarded(environment))
    }

    /// The page that shows `w`: none for a website the user hasn't allowed.
    fn wallpaper_view(&mut self, host: &Host, w: &Wallpaper, online: bool) -> Result<Option<WebView>, String> {
        // A website loads only once the user said yes to its address.
        if w.kind == Kind::Url && !online {
            return Ok(None);
        }
        let overlay = include_str!("../web/overlay.js").replace("__GW_INIT__", &page_settings(&self.cfg).to_string());
        let settings = js_text(&Value::Object(self.cfg.values(w)));
        let track = if w.feeds.music {
            format!("window.livelyCurrentTrack && livelyCurrentTrack({});", js_text(&self.track))
        } else {
            String::new()
        };
        let level = if w.feeds.volume { audio::volume() } else { None };
        let level = level.map_or(String::new(), |v| format!("window.gitwallVolume && gitwallVolume({v});"));
        let apply_settings = format!(
            "addEventListener('load', () => {{ const p = JSON.parse({settings}); \
             if (window.livelyPropertyListener) for (const k of Object.keys(p)) livelyPropertyListener(k, p[k]); {track} {level} }})"
        );
        let reach = reach(w);
        let (volume, origin) = (w.feeds.volume, reach.clone());
        let view = self
            .builder(online)?
            .with_initialization_script_for_main_only(overlay, true)
            .with_initialization_script_for_main_only(apply_settings, true)
            .with_autoplay(true)
            .with_background_color((0, 0, 0, 255))
            .with_incognito(true)
            .with_default_context_menus(false)
            .with_navigation_handler(move |url| url.starts_with(&reach))
            // A page the user allowed to may set the PC's volume, with {"volume": 0 to 1}.
            .with_ipc_handler(move |r| {
                let level = serde_json::from_str::<Value>(r.body()).ok().and_then(|m| m["volume"].as_f64());
                if let Some(level) = level.filter(|_| volume && r.uri().to_string().starts_with(&origin)) {
                    audio::set_volume(level as f32);
                }
            })
            .build(host)
            .map_err(|e| e.to_string())?;
        lock(&view);
        match w.kind {
            Kind::Web => map_hosts(&view, &[(&library::site(&w.id), &self.site_folder(w)?)]),
            Kind::Video | Kind::Image => map_hosts(
                &view,
                &[("gw.example", &library::walls_dir()), ("player.example", &self.web_dir.as_ref()?.join("player"))],
            ),
            _ => {}
        }
        watch_failures(&view, host.0.0 as isize, self.proxy.clone());
        browser::open(&view, &w.url)?;
        Ok(Some(view))
    }

    /// The folder a web wallpaper's host serves: its own, or for a page that sits in the library on
    /// its own, a copy of that page alone.
    fn site_folder(&self, w: &Wallpaper) -> Result<PathBuf, String> {
        let path = library::walls_dir().join(&w.id);
        if path.is_dir() {
            return Ok(path);
        }
        let folder = self.web_dir.as_ref()?.join("pages").join(library::site(&w.id));
        let _ = std::fs::create_dir_all(&folder);
        let _ = std::fs::copy(&path, folder.join(&w.id));
        Ok(folder)
    }

    /// Send the mouse to the pages on show, websites aside: what a person does on their desktop is
    /// none of a website's business.
    fn update_input_targets(&self) {
        let local = |s: &Screen| self.lib.iter().any(|w| w.id == s.wallpaper && w.kind != Kind::Url);
        let targets: Vec<_> = self
            .screens
            .iter()
            .filter(|s| s.view.is_some() && !s.paused && local(s))
            .map(|s| (s.monitor.rect, s.host.0))
            .collect();
        input::set_targets(&targets);
    }

    /// The clock and calendar over a wallpaper: on the main display only.
    fn cards(&self, s: &Screen) -> Option<Cards> {
        let c = &self.cfg;
        (s.monitor.primary && (c.clock || c.calendar)).then(|| Cards {
            clock: c.clock,
            calendar: c.calendar,
            events: self.events.clone(),
            scale: s.host.dpi() as f32 / 96.0,
        })
    }

    fn push_overlay(&mut self) {
        let settings = page_settings(&self.cfg);
        for s in &self.screens {
            if let Some(v) = &s.view {
                let _ = v.evaluate_script(&format!("window.__gw && __gw.set({settings})"));
            }
            if let Some(n) = &s.native {
                n.set(native_options(&self.cfg, s.paused));
                n.cards(self.cards(s));
            }
        }
        let brightness = self.cfg.brightness as f32;
        for i in 0..self.screens.len() {
            let cards = self.cards(&self.screens[i]);
            let s = &mut self.screens[i];
            if let Some(p) = &mut s.picture {
                p.set(brightness, cards);
            } else if let Some(l) = &mut s.layer {
                l.set(cards);
            }
        }
    }

    /// Pause (hide and free memory) wallpapers when asked, on battery, behind a full-screen app,
    /// or while no one can see them.
    fn apply_pause(&mut self) {
        let away = !self.never_pause && system::away();
        let all = !self.never_pause && (away || self.cfg.paused || (self.cfg.pause_on_battery && system::on_battery()));
        let covered = if self.cfg.pause_on_cover && !self.never_pause { desktop::covered_monitor() } else { None };
        let (mut changed, mut wake) = (false, false);
        for s in &mut self.screens {
            let r = s.monitor.rect;
            let hidden = away || covered.is_some_and(|c| c.contains(r.x + r.w / 2, r.y + r.h / 2));
            s.hidden_since = if hidden { s.hidden_since.or_else(|| Some(Instant::now())) } else { None };
            if s.asleep && !hidden {
                s.asleep = false;
                wake = true;
                continue;
            }
            let pause = all || hidden;
            if pause == s.paused {
                continue;
            }
            if let Some(n) = &s.native {
                n.set(native_options(&self.cfg, pause));
                s.paused = pause;
                continue;
            }
            let Some(v) = &s.view else { continue };
            let _ = v.set_visible(!pause);
            if let Some(l) = &mut s.layer {
                l.hide(pause);
            }
            let _ = v.set_memory_usage_level(if pause { MemoryUsageLevel::Low } else { MemoryUsageLevel::Normal });
            let media = if pause { "pause()" } else { "play()" };
            let _ = v.evaluate_script(&format!("document.querySelectorAll('video').forEach(v => v.{media})"));
            if !pause && s.feeds.music {
                let _ = v.evaluate_script(&format!(
                    "window.livelyCurrentTrack && livelyCurrentTrack({})",
                    js_text(&self.track)
                ));
            }
            s.paused = pause;
            changed = true;
        }
        if changed {
            self.update_input_targets();
        }
        if wake {
            self.load_and_log(); // which calls this again
            return;
        }
        let showing = || self.screens.iter().filter(|s| s.loaded() && !s.paused);
        self.wants.system.store(showing().any(|s| s.feeds.system), Relaxed);
        self.wants.music.store(showing().any(|s| s.feeds.music), Relaxed);
        self.wants.audio.store(showing().any(|s| s.feeds.audio), Relaxed);
    }

    /// Pass a new reading to the showing wallpapers that asked for it.
    pub fn handle_feed(&mut self, feed: Feed) {
        let (want, js): (fn(&Screen) -> bool, String) = match feed {
            Feed::System(data) => (
                |s| s.feeds.system,
                format!("window.livelySystemInformation && livelySystemInformation({})", js_text(&data)),
            ),
            Feed::Track(data) => {
                let mut track: Value = serde_json::from_str(&data).unwrap_or_default();
                // The cover is only sent with a new song.
                if let (Some(t), Some(cover)) = (track.as_object_mut(), self.track.get("Thumbnail"))
                    && !t.contains_key("Thumbnail")
                {
                    t.insert("Thumbnail".into(), cover.clone());
                }
                self.track = track;
                (
                    |s| s.feeds.music,
                    format!("window.livelyCurrentTrack && livelyCurrentTrack({})", js_text(&self.track)),
                )
            }
            Feed::Audio(levels) => {
                (|s| s.feeds.audio, format!("window.livelyAudioListener && livelyAudioListener({levels})"))
            }
        };
        for s in self.screens.iter().filter(|s| !s.paused && want(s)) {
            if let Some(v) = &s.view {
                let _ = v.evaluate_script(&js);
            }
        }
    }

    /// A wallpaper page failed (see `watch_failures`): load it again at the next tick, which
    /// also keeps a page that fails at once from reloading without pause.
    pub fn view_failed(&mut self, host: isize) {
        for s in self.screens.iter_mut().filter(|s| s.host.0.0 as isize == host && s.view.is_some()) {
            s.failed = true;
        }
    }

    /// Runs every 1.5 s: follows monitor changes, Explorer restarts and full-screen apps.
    pub fn tick(&mut self) {
        if self.screens.iter().any(|s| s.failed) {
            let now = Instant::now();
            for s in self.screens.iter_mut().filter(|s| s.failed) {
                s.failed = false;
                s.unload();
                if failing(&mut s.crashes, now) {
                    s.crashes.clear();
                    let why = "its page stopped working three times in a minute; choose it in the panel to try again";
                    self.left_out.insert(s.wallpaper.clone(), why);
                }
            }
            let problems = self.load_wallpapers();
            self.write_log(&problems);
        }
        for p in self.screens.iter_mut().filter_map(|s| s.picture.as_mut()) {
            p.tick();
        }
        for l in self.screens.iter_mut().filter_map(|s| s.layer.as_mut()) {
            l.tick();
        }
        self.recover_gpu();
        let monitors = desktop::monitors();
        let current: Vec<_> = self.screens.iter().map(|s| s.monitor.clone()).collect();
        if monitors != current || self.desktop.as_ref().is_some_and(|d| !d.alive()) {
            self.build_screens();
        }
        // Re-fit any wallpaper that no longer covers its whole screen.
        if let Some(d) = &self.desktop {
            for s in self.screens.iter().filter(|s| s.host.screen_rect() != s.monitor.rect) {
                d.attach(&s.host, s.monitor.rect);
            }
        }
        // A shader or scene hidden for a while gives up the graphics card; it starts again once
        // it can be seen.
        let mut slept = false;
        for s in self.screens.iter_mut().filter(|s| s.native.is_some()) {
            if s.hidden_since.is_some_and(|t| t.elapsed() > SLEEP_AFTER) {
                s.native = None;
                s.asleep = true;
                slept = true;
            }
        }
        if slept && !self.screens.iter().any(|s| s.native.is_some()) {
            self.gpu = None;
        }
        self.rotate();
        self.ticks += 1;
        if self.ticks.is_multiple_of(10) {
            self.recheck_files();
            // `--bench` shows wallpapers that must not be saved as the user's.
            if !self.cfg.unsaved.is_empty() && !self.never_pause && self.cfg.save().is_ok() {
                self.push_state();
            }
        }
        if self.ticks.is_multiple_of(40) {
            self.update_input_targets();
            if self.cfg.calendar {
                self.events = calendar::events();
                self.push_overlay();
            }
        }
        self.apply_pause();
    }

    /// Move every display on to its next wallpaper when it is time. Waits while nothing shows,
    /// so a fresh one appears when you come back.
    fn rotate(&mut self) {
        let every = Duration::from_secs(self.cfg.rotate as u64 * 60);
        if every.is_zero() || self.rotated.elapsed() < every || self.screens.iter().all(|s| s.paused) {
            return;
        }
        self.rotated = Instant::now();
        // Websites are left out: they need the internet and can be anything.
        let ids: Vec<&str> = self.lib.iter().filter(|w| w.kind != Kind::Url).map(|w| w.id.as_str()).collect();
        for s in self.screens.iter().filter(|s| !s.wallpaper.is_empty()) {
            if let Some(next) = next_in(&ids, &s.wallpaper) {
                self.cfg.displays.insert(s.monitor.name.clone(), next.to_string());
            }
        }
        let mut problems: Vec<_> = self.cfg.save().err().into_iter().collect();
        problems.extend(self.load_and_log());
        self.tell(&problems);
        self.push_state();
    }

    pub fn panel_id(&self) -> Option<WindowId> {
        self.panel.as_ref().map(|(w, _)| w.id())
    }

    pub fn close_panel(&mut self) {
        self.panel = None;
    }

    /// The control panel, placed bottom-right by the tray icon.
    pub fn open_panel(&mut self, target: &Target, toggle: bool) {
        if let Some((w, _)) = &self.panel {
            if toggle {
                self.panel = None;
            } else {
                w.set_minimized(false);
                w.set_focus();
            }
            return;
        }
        if let Err(e) = self.show_panel(target) {
            alert(format!("gitwall can't show its control panel. {e}"));
        }
    }

    fn show_panel(&mut self, target: &Target) -> Result<(), String> {
        let pages = self.web_dir.as_ref()?.join("panel");
        // The page draws its own title bar, so that the light of the wallpapers reaches the edges.
        let (mut w, mut h) = (960.0, 640.0);
        let mut builder = WindowBuilder::new()
            .with_title("gitwall")
            .with_resizable(false)
            .with_maximizable(false)
            .with_decorations(false)
            .with_undecorated_shadow(true)
            .with_window_icon(Icon::from_resource(1, None).ok());
        if let Some(m) = target.primary_monitor() {
            let (sf, pos, size) = (m.scale_factor(), m.position(), m.size());
            (w, h) = (f64::min(w, size.width as f64 / sf - 48.0), f64::min(h, size.height as f64 / sf - 90.0));
            let x = pos.x as f64 + size.width as f64 - (w + 24.0) * sf;
            let y = pos.y as f64 + size.height as f64 - (h + 72.0) * sf;
            builder = builder.with_position(PhysicalPosition::new(x, y));
        }
        let window = builder.with_inner_size(LogicalSize::new(w, h)).build(target).map_err(|e| e.to_string())?;
        let dark = self.cfg.theme == "dark" || (self.cfg.theme == "auto" && window.theme() == Theme::Dark);
        let builder = self.builder(false)?;
        let (messages, drops) = (self.proxy.clone(), self.proxy.clone());
        let view = builder
            .with_background_color(if dark { (11, 12, 14, 255) } else { (230, 232, 235, 255) })
            .with_navigation_handler(|url| url == PANEL)
            // A file dropped on the panel is added to the library, instead of being opened in its place.
            .with_drag_drop_handler(move |e| {
                if let DragDropEvent::Drop { paths, .. } = e {
                    let _ = drops.send_event(Event::Dropped(paths));
                }
                true
            })
            .with_ipc_handler(move |r| {
                if from_panel(&r.uri().to_string()) {
                    let _ = messages.send_event(Event::Ipc(r.into_body()));
                }
            })
            .build(&window)
            .map_err(|e| e.to_string())?;
        lock(&view);
        map_hosts(&view, &[("app.example", &pages), ("gw.example", &library::walls_dir())]);
        browser::open(&view, PANEL)?;
        self.panel = Some((window, view));
        Ok(())
    }

    /// Say in the panel what went wrong, if anything did.
    fn tell(&self, problems: &[String]) {
        if let Some((_, panel)) = self.panel.as_ref().filter(|_| !problems.is_empty()) {
            let _ = panel.evaluate_script(&format!("notify({})", json!(problems.join("\n\n"))));
        }
    }

    /// Save the settings, or say in the panel why they aren't.
    fn save(&mut self) {
        let unsaved = self.cfg.save().err();
        self.tell(unsaved.as_slice());
    }

    /// Send the current state to the control panel.
    fn push_state(&self) {
        let Some((_, panel)) = &self.panel else { return };
        let displays: Vec<_> = self
            .screens
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let r = s.monitor.rect;
                json!({
                    "name": s.monitor.name, "label": format!("Display {}", i + 1), "wallpaper": s.wallpaper,
                    "x": r.x, "y": r.y, "w": r.w, "h": r.h, "primary": s.monitor.primary,
                })
            })
            .collect();
        let values: Map<String, Value> =
            self.lib.iter().map(|w| (w.id.clone(), Value::Object(self.cfg.values(w)))).collect();
        let c = &self.cfg;
        let state = json!({
            "version": VERSION, "displays": displays, "wallpapers": self.lib, "values": values,
            "paused": c.paused, "pauseOnCover": c.pause_on_cover, "pauseOnBattery": c.pause_on_battery,
            "autostart": system::autostart(), "fps": c.fps, "brightness": c.brightness,
            "icons": c.icons, "clock": c.clock, "calendar": c.calendar, "mouse": c.mouse, "rotate": c.rotate,
            "theme": c.theme, "tourSeen": c.tour_seen,
            "permissions": self.permissions(), "unsaved": c.unsaved,
        });
        let _ = panel.evaluate_script(&format!("render(JSON.parse({}))", js_text(&state)));
    }

    /// For each web page or website on show, what it may ask for (the internet, and the live data it asks
    /// for) and what it has.
    fn permissions(&self) -> Map<String, Value> {
        let mut shown = Map::new();
        for s in &self.screens {
            if let Some(w) = self.lib.iter().find(|w| w.id == s.wallpaper && matches!(w.kind, Kind::Web | Kind::Url)) {
                let grant = self.cfg.grants.get(&w.id);
                let (mut asks, mut has) = (json!(w.feeds), json!(consent::allowed(w, grant, &s.files)));
                asks["internet"] = true.into();
                has["internet"] = consent::online(w, grant, &s.files).into();
                shown.insert(w.id.clone(), json!({ "asks": asks, "has": has }));
            }
        }
        shown
    }

    /// The live data `w` may have, with `files` the fingerprint of its files now. A web page gets
    /// none while the user hasn't decided for those files, and they are asked.
    fn permitted(&mut self, w: &Wallpaper, files: &str) -> Feeds {
        if consent::undecided(w, self.cfg.grants.get(&w.id), files) {
            self.ask(w, files.to_string());
        }
        consent::allowed(w, self.cfg.grants.get(&w.id), files)
    }

    /// Ask whether `w` may have the live data it asks for, for the files it has now. The question
    /// waits on a thread of its own, so the wallpapers play on; the answer comes as
    /// `Event::Decided`.
    fn ask(&mut self, w: &Wallpaper, files: String) {
        if !self.asking.insert(w.id.clone()) {
            return;
        }
        // A title is the wallpaper author's: keep it to one short line.
        let title: String = w.title.chars().filter(|c| !c.is_control()).take(60).collect();
        let site = w.kind == Kind::Url;
        let text = if site {
            format!(
                "The wallpaper \"{title}\" is a website:\n\n{}\n\nIt uses the internet, sees your IP address, \
                 and its owner can change what it shows at any time.",
                w.url.chars().take(200).collect::<String>()
            )
        } else {
            format!(
                "\"{title}\" asks for:\n\n{}\n\nYou can change this later in gitwall, under Wallpaper > Permissions.",
                consent::describe(w.feeds)
            )
        };
        let (proxy, id, asks) = (self.proxy.clone(), w.id.clone(), w.feeds);
        std::thread::spawn(move || {
            let question =
                if site { "Show this website as your wallpaper?" } else { "Allow this wallpaper to use live data?" };
            let yes = consent::ask(question, &text);
            let allowed = if yes && !site { asks } else { Feeds::default() };
            let _ = proxy.send_event(Event::Decided { id, files, allowed, internet: yes && site });
        });
    }

    /// Keep the user's answer to `ask`. A wallpaper waits for it without live data, so it starts
    /// over only to get some.
    pub fn decided(&mut self, id: String, files: String, allowed: Feeds, website: bool) {
        self.asking.remove(&id);
        if !self.lib.iter().any(|w| w.id == id && w.fingerprint() == files) {
            let problems = self.restart(&id);
            self.tell(&problems);
            self.push_state();
            return;
        }
        let internet = website || self.cfg.grants.get(&id).is_some_and(|g| g.files == files && g.internet);
        let mut problems: Vec<_> = self.cfg.decide(&id, Grant { files, allowed, internet }).err().into_iter().collect();
        if allowed != Feeds::default() || website {
            problems.extend(self.restart(&id));
        }
        self.tell(&problems);
        self.push_state();
    }

    /// Turn the internet or one kind of live data on or off for a web wallpaper, from its switch in
    /// the panel.
    fn set_grant(&mut self, id: &str, key: &str, on: bool) {
        self.rescan();
        let has_switch = |w: &&Wallpaper| w.kind == Kind::Web || (w.kind == Kind::Url && key == "internet");
        let Some(w) = self.lib.iter().find(|w| w.id == id).filter(has_switch) else { return };
        let files = w.fingerprint();
        let changed = files.is_empty() || self.screens.iter().any(|s| s.wallpaper == id && s.files != files);
        let saved = self.cfg.grants.get(id);
        let mut problems = Vec::new();
        let mut grant = if changed {
            problems.push(
                "This wallpaper's files changed or couldn't be read, so its permissions are off. Check them again."
                    .to_string(),
            );
            // What was allowed for the files it had counts again if they come back.
            saved.cloned().unwrap_or_default()
        } else {
            Grant { allowed: consent::allowed(w, saved, &files), internet: consent::online(w, saved, &files), files }
        };
        if !grant.switch(key, on) {
            return;
        }
        // Stopped before anything else, so that what is turned off ends at once.
        self.stop(id);
        if !changed || !on {
            problems.extend(self.cfg.decide(id, grant).err());
        }
        problems.extend(self.restart(id));
        self.tell(&problems);
    }

    /// Take `id` off the screens that show it.
    fn stop(&mut self, id: &str) {
        for s in self.screens.iter_mut().filter(|s| s.wallpaper == id) {
            s.unload();
        }
    }

    /// Start `id` over where it shows, with its files and permissions as they are now. Returns what
    /// went wrong, which is also in the log.
    fn restart(&mut self, id: &str) -> Vec<String> {
        self.stop(id);
        self.load_and_log()
    }

    /// Messages from the control panel.
    pub fn handle_ipc(&mut self, msg: &str) {
        let m: Value = serde_json::from_str(msg).unwrap_or_default();
        let text = |k: &str| m[k].as_str().unwrap_or_default().to_string();
        let once = m["once"].as_bool().unwrap_or(false);
        match m["cmd"].as_str().unwrap_or_default() {
            "ready" => {
                self.rescan();
                let mut problems = std::mem::take(&mut self.untold);
                problems.extend(self.failures.iter().cloned());
                self.tell(&problems);
            }
            "save" => self.save(),
            "set" => self.set_wallpaper(&text("display"), &text("id"), false),
            "show" => self.set_wallpaper(&text("display"), &text("id"), true),
            "prop" => self.set_prop(&text("id"), &text("key"), &m["value"], once),
            "reset" => {
                let id = text("id");
                self.cfg.props.remove(&id);
                let mut problems: Vec<_> = self.cfg.save().err().into_iter().collect();
                problems.extend(self.restart(&id));
                self.tell(&problems);
            }
            "legal" => return self.show_legal(&text("doc")),
            "add" => return self.add_files(),
            "folder" => {
                let windows = std::env::var_os("SystemRoot").map_or_else(|| "C:\\Windows".into(), PathBuf::from);
                let _ = std::process::Command::new(windows.join("explorer.exe")).arg(library::walls_dir()).spawn();
            }
            "opt" => return self.set_option(&text("key"), &m["value"], once),
            "grant" => self.set_grant(&text("id"), &text("key"), m["value"].as_bool().unwrap_or(false)),
            "desktopShortcut" => {
                let _ = system::create_shortcut(system::Place::Desktop);
            }
            "minimize" => {
                if let Some((w, _)) = &self.panel {
                    w.set_minimized(true);
                }
                return;
            }
            "close" => return self.close_panel(),
            "quit" => {
                let _ = self.proxy.send_event(Event::Signal(system::Signal::Quit));
                return;
            }
            "remove" => {
                system::remove_shortcuts();
                // A copy of its own deletes gitwall's data once gitwall has quit and let go of it.
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe)
                        .args([system::REMOVE_FLAG, &std::process::id().to_string()])
                        .spawn();
                }
                let _ = self.proxy.send_event(Event::Signal(system::Signal::Quit));
                return;
            }
            _ => {}
        }
        self.push_state();
    }

    /// Show `id` on `display` (`*` for all of them). With `only`, the other displays show nothing.
    fn set_wallpaper(&mut self, display: &str, id: &str, only: bool) {
        self.left_out.remove(id);
        // Choosing a website again after "Don't allow" asks again.
        if self.lib.iter().any(|w| w.id == id && w.kind == Kind::Url)
            && self.cfg.grants.get(id).is_some_and(|g| !g.internet)
        {
            self.cfg.grants.remove(id);
        }
        assign(&mut self.cfg.displays, self.screens.iter().map(|s| s.monitor.name.as_str()), display, id, only);
        let mut problems: Vec<_> = self.cfg.save().err().into_iter().collect();
        problems.extend(self.load_and_log());
        self.tell(&problems);
    }

    /// Windows took the graphics card away: start the shaders and scenes over with a new one, or
    /// leave out the ones that may have caused it (see `suspects`).
    fn recover_gpu(&mut self) {
        if !self.gpu.as_ref().is_some_and(|g| g.lost()) {
            return;
        }
        let now = Instant::now();
        let shown: Vec<_> = self
            .screens
            .iter()
            .filter(|s| s.native.is_some())
            .map(|s| (s.wallpaper.clone(), library::is_bundled(&s.wallpaper)))
            .collect();
        let soon = self.screens.iter().any(|s| s.native.is_some() && now - s.started < Duration::from_secs(15));
        let again = self.gpu_lost.replace(now).is_some_and(|t| now - t < Duration::from_secs(60));
        for s in &mut self.screens {
            if s.native.is_some() {
                s.unload();
            }
        }
        self.gpu = None;
        let mut problems = Vec::new();
        if soon || again {
            let why = "the graphics card stopped responding while it was on show; choose it in the panel to try again";
            for id in suspects(&shown) {
                // Noted as if it were still loading, so the next start leaves it out too.
                std::mem::forget(Loading::new(&self.loading, &id));
                self.left_out.insert(id, why);
            }
        } else {
            problems.push("Windows restarted the graphics card, so gitwall started its wallpapers again.".into());
        }
        problems.extend(self.load_wallpapers());
        self.write_log(&problems);
        if soon || again {
            problems.push("A wallpaper may have frozen the graphics card, so it was turned off.".into());
        }
        self.tell(&problems);
        self.push_state();
    }

    /// WebView2 reads a page's files as they are now, so one that was allowed something and has
    /// changed since it loaded starts over, and the user is asked again.
    fn recheck_files(&mut self) {
        let changed: Vec<_> = self
            .screens
            .iter()
            .filter(|s| s.view.is_some())
            .filter(|s| self.cfg.grants.get(&s.wallpaper).is_some_and(|g| g.internet || g.allowed != Feeds::default()))
            .filter(|s| self.lib.iter().any(|w| w.id == s.wallpaper && w.kind == Kind::Web))
            .filter(|s| hash::stamp(&library::walls_dir().join(&s.wallpaper)) != s.stamp)
            .map(|s| s.wallpaper.clone())
            .collect();
        for id in changed {
            let problems = self.restart(&id);
            self.tell(&problems);
        }
    }

    /// Change one of a wallpaper's own settings and apply it live.
    fn set_prop(&mut self, id: &str, key: &str, value: &Value, once: bool) {
        if !once {
            self.cfg.props.entry(id.to_string()).or_default().insert(key.to_string(), value.clone());
            self.save();
        }
        let js = format!("window.livelyPropertyListener && livelyPropertyListener({}, {value})", json!(key));
        let wallpaper = self.lib.iter().find(|w| w.id == id);
        for s in self.screens.iter().filter(|s| s.wallpaper == id) {
            if let Some(v) = &s.view {
                let _ = v.evaluate_script(&js);
            }
            if let (Some(n), Some(w)) = (&s.native, wallpaper) {
                n.settings(shader_settings(&self.cfg, w));
            }
        }
    }

    fn add_files(&mut self) {
        let mut dialog =
            rfd::FileDialog::new().set_title("Add wallpapers").add_filter("Wallpapers", &library::importable());
        if let Some((w, _)) = &self.panel {
            dialog = dialog.set_parent(w);
        }
        self.import(&dialog.pick_files().unwrap_or_default());
    }

    /// Add files to the library, picked in the panel or dropped on it, and show them in the panel.
    pub fn import(&mut self, files: &[PathBuf]) {
        let (mut problems, mut added) = (Vec::new(), Vec::new());
        for file in files {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            if !file.is_file() || !library::importable().contains(&library::ext(&name).as_str()) {
                problems.push(format!(
                    "{name} can't be a wallpaper. Add a video, picture, web page, shader or Lively zip."
                ));
            } else {
                match library::import(file) {
                    Ok((id, left_out)) => {
                        if left_out > 0 {
                            problems.push(format!(
                                "{name}: left out {left_out} file(s) that are no part of a wallpaper, such as programs."
                            ));
                        }
                        added.push(id);
                    }
                    Err(e) => problems.push(format!("Couldn't add {name}: {e}")),
                }
            }
        }
        self.rescan();
        for (id, why) in self.skipped.iter().filter(|(id, _)| added.contains(id)) {
            problems.push(format!("Couldn't add {id}: {why}"));
        }
        if self.lib.iter().any(|w| added.contains(&w.id) && matches!(w.kind, Kind::Shader)) {
            problems.push(
                "A shader runs on your graphics card, and a faulty one can freeze it for a moment. Add only shaders you trust."
                    .into(),
            );
        }
        for id in &added {
            if let Some(w) = self.lib.iter().find(|w| &w.id == id && (consent::asks(w) || w.kind == Kind::Url)).cloned()
            {
                let files = w.fingerprint();
                if consent::undecided(&w, self.cfg.grants.get(id), &files) {
                    self.ask(&w, files);
                }
            }
            // A wallpaper added again shows its new files.
            self.stop(id);
        }
        problems.extend(self.load_and_log());
        self.tell(&problems);
        self.push_state();
    }

    /// Show a document built into the exe in the control panel, which works with no internet.
    fn show_legal(&self, doc: &str) {
        let (title, text) = match doc {
            "privacy" => ("Privacy", include_str!("../../../PRIVACY.md")),
            "terms" => ("Terms of use", include_str!("../../../TERMS.md")),
            "license" => ("MIT license", include_str!("../../../LICENSE")),
            "third-party" => ("Third-party licenses", include_str!("../../../THIRD-PARTY-LICENSES.txt")),
            _ => return,
        };
        if let Some((_, panel)) = &self.panel {
            let _ = panel.evaluate_script(&format!("showDoc({}, {})", json!(title), json!(text)));
        }
    }

    /// Read the library again, for wallpapers added or changed since.
    fn rescan(&mut self) {
        (self.lib, self.skipped) = library::scan();
    }

    /// Change one of gitwall's own settings. With `once`, as while its slider moves, the wallpapers
    /// show it but it isn't saved yet.
    pub fn set_option(&mut self, key: &str, value: &Value, once: bool) {
        let on = value.as_bool().unwrap_or(false);
        let c = &mut self.cfg;
        match key {
            "paused" => {
                c.paused = on;
                self.pause_item.set_checked(on);
            }
            "pauseOnCover" => c.pause_on_cover = on,
            "pauseOnBattery" => c.pause_on_battery = on,
            "autostart" => system::set_autostart(on),
            "fps" => c.fps = value.as_u64().unwrap_or(0) as u32,
            "brightness" => c.brightness = value.as_f64().unwrap_or(1.0).clamp(0.1, 1.0),
            "rotate" => {
                c.rotate = value.as_u64().unwrap_or(0) as u32;
                self.rotated = Instant::now();
            }
            "clock" => c.clock = on,
            "calendar" => {
                c.calendar = on;
                self.events = if on { calendar::events() } else { Vec::new() };
            }
            "icons" => {
                c.icons = on;
                if let Some(d) = &self.desktop {
                    d.show_icons(on);
                }
            }
            "tourSeen" => c.tour_seen = on,
            "mouse" => {
                c.mouse = on;
                input::enable(on);
            }
            "theme" => match value.as_str() {
                Some(theme @ ("auto" | "dark" | "light")) => c.theme = theme.into(),
                _ => return,
            },
            _ => return,
        }
        self.push_overlay();
        if once {
            return;
        }
        self.save();
        self.apply_pause();
        self.push_state();
    }

    pub fn reload(&mut self) {
        self.rescan();
        self.build_screens();
        self.push_state();
    }

    /// Put the desktop back the way it was.
    pub fn shutdown(&mut self) {
        input::enable(false);
        self.panel = None;
        self.screens.clear();
        if let Some(d) = &self.desktop {
            d.show_icons(true);
            d.restore_wallpaper();
        }
        // A browser process that won't stop must not keep gitwall running: it ends after 5 seconds.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(5));
            std::process::exit(0);
        });
    }
}

/// A shader's settings from its `LivelyProperties.json`, with the values the panel saved.
fn shader_settings(cfg: &Config, w: &Wallpaper) -> Vec<(String, Setting)> {
    let values = cfg.values(w);
    let Some(props) = w.props.as_ref().and_then(Value::as_object) else { return Vec::new() };
    props
        .iter()
        .filter_map(|(name, p)| {
            let v = values.get(name)?;
            let setting = match p["type"].as_str()? {
                "slider" | "dropdown" => Setting::Number(v.as_f64()? as f32),
                "checkbox" => Setting::Number(if v.as_bool()? { 1.0 } else { 0.0 }),
                "color" => {
                    let hex = u32::from_str_radix(v.as_str()?.strip_prefix('#').filter(|h| h.len() == 6)?, 16).ok()?;
                    Setting::Color([16, 8, 0].map(|shift| ((hex >> shift) & 0xff) as f32 / 255.0))
                }
                _ => return None,
            };
            Some((name.clone(), setting))
        })
        .collect()
}

/// Choose `id` for `display` (`*` for every monitor in `monitors`). With `only`, the other monitors
/// are left with no wallpaper.
fn assign<'a>(
    displays: &mut HashMap<String, String>,
    monitors: impl Iterator<Item = &'a str>,
    display: &str,
    id: &str,
    only: bool,
) {
    for name in monitors {
        if display == "*" || display == name {
            displays.insert(name.to_string(), id.to_string());
        } else if only {
            displays.insert(name.to_string(), String::new());
        }
    }
}

/// The wallpaper after `current` in `ids`, going round; the first one if `current` isn't there.
fn next_in<'a>(ids: &[&'a str], current: &str) -> Option<&'a str> {
    let at = ids.iter().position(|id| *id == current).map_or(0, |i| i + 1);
    ids.get(at % ids.len().max(1)).copied()
}

/// The app's settings that a native wallpaper follows.
fn native_options(c: &Config, paused: bool) -> native::Options {
    native::Options { fps: c.fps, brightness: c.brightness as f32, mouse: c.mouse, paused }
}

/// What a wallpaper page is told about gitwall's settings: the frame-rate cap and brightness. The
/// clock and calendar are drawn over the page instead, so it learns nothing of the user's day.
fn page_settings(cfg: &Config) -> Value {
    json!({ "fps": cfg.fps, "brightness": cfg.brightness })
}

/// Lively passes live data as JSON text: `value` as a JavaScript string literal.
fn js_text(value: &impl std::fmt::Display) -> String {
    Value::String(value.to_string()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_graphics_card_is_blamed_on_added_wallpapers_first() {
        let shown = [("mine".to_string(), false), ("built-in".to_string(), true)];
        assert_eq!(suspects(&shown), ["mine"]);
        assert_eq!(suspects(&shown[1..]), ["built-in"]);
    }

    #[test]
    fn a_page_that_keeps_failing_is_left_out() {
        let (mut crashes, start) = (Vec::new(), Instant::now());
        let at = |secs| start + Duration::from_secs(secs);
        assert!(!failing(&mut crashes, at(0)));
        assert!(!failing(&mut crashes, at(30)));
        assert!(!failing(&mut crashes, at(61)), "the first failure is over a minute old");
        assert!(failing(&mut crashes, at(80)));
    }

    #[test]
    fn the_log_shows_no_user_folder() {
        let (gitwall, profile) = (Path::new(r"D:\Profiles\Kim\Downloads\gitwall"), Path::new(r"D:\Profiles\Kim"));
        let log = r"problem: D:\Profiles\Kim\Downloads\gitwall\wallpapers\sea\sea.wgsl: no such file; d:\profiles\KIM\AppData";
        assert_eq!(
            without_user_folders(log, gitwall, Some(profile)),
            r"problem: .\wallpapers\sea\sea.wgsl: no such file; %USERPROFILE%\AppData"
        );
        assert_eq!(without_user_folders(log, Path::new(""), None), log, "nothing to hide");
    }

    #[test]
    #[ignore = "needs WebView2 and a desktop"]
    fn forwarded_mouse_hits_the_same_fraction_of_the_page() {
        use windows::Win32::Foundation::{POINT, WPARAM};
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        use windows::Win32::UI::WindowsAndMessaging::*;
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let host = Host::new(desktop::Rect { x: 50, y: 80, w: 800, h: 600 });
        let profile = std::env::temp_dir().join("gitwall-test-mouse");
        let env = environment(&profile, BROWSER).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let _view = guarded(env)
            .with_html(r#"<script>
                onpointermove = e => ipc.postMessage(JSON.stringify([e.clientX/innerWidth, e.clientY/innerHeight, devicePixelRatio]));
                onload = () => ipc.postMessage('ready');
            </script>"#)
            .with_ipc_handler(move |r| { let _ = tx.send(r.body().clone()); })
            .build(&host).unwrap();
        let start = Instant::now();
        let mut ready = false;
        while start.elapsed() < Duration::from_secs(8) {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if let Ok(reply) = rx.try_recv() {
                if reply == "ready" {
                    ready = true;
                } else {
                    let [x, y, dpr]: [f64; 3] = serde_json::from_str(&reply).unwrap();
                    println!("mouse at {x}, {y} on a page scaled by {dpr}");
                    assert!((x - 0.75).abs() < 0.005 && (y - 0.5).abs() < 0.005);
                    return;
                }
            }
            if ready && let Some(page) = input::page_window(host.0) {
                let pos = input::mouse_position(POINT { x: 600, y: 300 });
                unsafe { PostMessageW(Some(page), WM_MOUSEMOVE, WPARAM(0), pos) }.unwrap();
                ready = false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no mouse event received");
    }

    #[test]
    fn pages_stay_on_their_own_host() {
        let page = |kind, url: &str| Wallpaper {
            id: "pond".into(),
            title: "Pond".into(),
            kind,
            url: url.into(),
            thumb: None,
            props: None,
            feeds: Feeds::default(),
        };
        let pond = reach(&page(Kind::Web, "https://pond-0123.example/index.html"));
        assert!("https://pond-0123.example/next.html".starts_with(&pond));
        for away in ["https://pond-0123.example.evil.com/", "https://other.example/", "http://pond-0123.example/"] {
            assert!(!away.starts_with(&pond), "{away}");
        }
        let video = reach(&page(Kind::Video, "https://player.example/player.html?src=x"));
        assert_eq!(video, "https://player.example/");
        let site = reach(&page(Kind::Url, "https://example.com/"));
        assert!("https://news.example.org/".starts_with(&site) && !"http://example.com/".starts_with(&site));
    }

    #[test]
    fn only_the_panel_page_gives_orders() {
        assert!(from_panel("https://app.example/panel.html"));
        for other in [
            "https://app.example/panel.html?x",
            "https://app.example/other.html",
            "https://gw.example/panel.html",
            "https://player.example/player.html?src=x",
            "https://example.com/",
            "file:///C:/panel.html",
            "",
        ] {
            assert!(!from_panel(other), "{other}");
        }
    }

    #[test]
    fn pages_learn_only_the_frame_rate_and_brightness() {
        let cfg = Config { clock: true, calendar: true, ..Config::default() };
        let settings = page_settings(&cfg);
        let mut keys: Vec<&String> = settings.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["brightness", "fps"]);
    }

    #[test]
    fn a_display_can_be_chosen_alone() {
        let mut displays = HashMap::new();
        let monitors = ["A", "B"];
        assign(&mut displays, monitors.into_iter(), "*", "koi", false);
        assert_eq!((displays["A"].as_str(), displays["B"].as_str()), ("koi", "koi"));
        assign(&mut displays, monitors.into_iter(), "B", "vinyl", false);
        assert_eq!((displays["A"].as_str(), displays["B"].as_str()), ("koi", "vinyl"));
        assign(&mut displays, monitors.into_iter(), "A", "koi", true);
        assert_eq!((displays["A"].as_str(), displays["B"].as_str()), ("koi", ""));
    }

    #[test]
    fn rotation_goes_round() {
        let ids = ["koi-pond", "machine", "vinyl"];
        assert_eq!(next_in(&ids, "koi-pond"), Some("machine"));
        assert_eq!(next_in(&ids, "vinyl"), Some("koi-pond"));
        assert_eq!(next_in(&ids, "gone"), Some("koi-pond"));
        assert_eq!(next_in(&[], "koi-pond"), None);
    }
}

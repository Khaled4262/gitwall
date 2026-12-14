//! Application state: one wallpaper per monitor, the control panel and the settings that tie them together.
use crate::config::Config;
use crate::desktop::{self, Desktop, Host, Monitor};
use crate::library::{self, Wallpaper};
use crate::{calendar, input, system};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::IconExtWindows;
use tao::window::{Icon, Window, WindowBuilder, WindowId};
use tray_icon::menu::{CheckMenuItem, MenuId};
use wry::{MemoryUsageLevel, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Events delivered to the main loop.
pub enum Event {
    Ipc(String),
    Menu(MenuId),
    TrayClick,
    Signal(system::Signal),
}

pub type Target = EventLoopWindowTarget<Event>;

/// Wallpapers are reached at https://gw.example/, our own pages at https://app.example/.
fn map_hosts(view: &WebView, web_dir: &Path) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::{HSTRING, Interface};
    let allow = COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW;
    unsafe {
        if let Ok(view) = view.webview().cast::<ICoreWebView2_3>() {
            let _ = view.SetVirtualHostNameToFolderMapping(
                &HSTRING::from("gw.example"),
                &HSTRING::from(library::walls_dir().as_os_str()),
                allow,
            );
            let _ = view.SetVirtualHostNameToFolderMapping(
                &HSTRING::from("app.example"),
                &HSTRING::from(web_dir.as_os_str()),
                allow,
            );
        }
    }
}

struct Screen {
    monitor: Monitor,
    view: Option<WebView>, // declared before `host` so it is dropped first
    host: Host,
    wallpaper: String,
    paused: bool,
}

pub struct App {
    cfg: Config,
    lib: Vec<Wallpaper>,
    desktop: Option<Desktop>,
    screens: Vec<Screen>,
    panel: Option<(Window, WebView)>,
    ctx: WebContext,
    web_dir: PathBuf,
    proxy: EventLoopProxy<Event>,
    pause_item: CheckMenuItem,
    events: Vec<Value>,
    ticks: u32,
}

impl App {
    pub fn new(
        cfg: Config,
        data_dir: &Path,
        web_dir: PathBuf,
        proxy: EventLoopProxy<Event>,
        pause_item: CheckMenuItem,
    ) -> App {
        input::enable(cfg.mouse);
        App {
            cfg,
            lib: library::scan(),
            desktop: None,
            screens: Vec::new(),
            panel: None,
            ctx: WebContext::new(Some(data_dir.join("WebView2"))),
            web_dir,
            proxy,
            pause_item,
            events: calendar::events(),
            ticks: 0,
        }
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
            self.screens.push(Screen { monitor, view: None, host, wallpaper: String::new(), paused: false });
        }
        self.load_wallpapers();
        self.write_log();
    }

    /// `gitwall-log.txt` next to the exe: what gitwall found, to help with display problems.
    fn write_log(&self) {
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
        let _ = std::fs::write(library::root().join("gitwall-log.txt"), log + "\n");
    }

    /// Load the chosen wallpaper on every screen whose choice changed.
    fn load_wallpapers(&mut self) {
        let fallback = self.lib.first().map(|w| w.id.clone()).unwrap_or_default();
        let mut screens = std::mem::take(&mut self.screens);
        for s in &mut screens {
            let want = self.cfg.displays.get(&s.monitor.name).cloned().unwrap_or_else(|| fallback.clone());
            if s.view.is_some() && s.wallpaper == want {
                continue;
            }
            s.view = None;
            s.paused = false;
            s.wallpaper = want;
            if let Some(w) = self.lib.iter().find(|w| w.id == s.wallpaper).cloned() {
                s.view = self.wallpaper_view(&s.host, &w, s.monitor.primary);
            }
            s.host.show(s.view.is_some());
        }
        self.screens = screens;
        self.update_input_targets();
        self.apply_pause();
    }

    fn wallpaper_view(&mut self, host: &Host, w: &Wallpaper, primary: bool) -> Option<WebView> {
        let overlay = include_str!("../web/overlay.js").replace("__GW_INIT__", &self.overlay(primary).to_string());
        let settings = Value::Object(self.cfg.values(w));
        let apply_settings = format!(
            "addEventListener('load', () => {{ const p = {settings}; \
             if (window.livelyPropertyListener) for (const k in p) livelyPropertyListener(k, p[k]); }})"
        );
        let view = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_initialization_script_for_main_only(overlay, true)
            .with_initialization_script_for_main_only(apply_settings, true)
            .with_autoplay(true)
            .with_background_color((0, 0, 0, 255))
            .build(host)
            .ok()?;
        map_hosts(&view, &self.web_dir);
        let _ = view.load_url(&w.url);
        Some(view)
    }

    fn update_input_targets(&self) {
        let targets: Vec<_> =
            self.screens.iter().filter(|s| s.view.is_some() && !s.paused).map(|s| (s.monitor.rect, s.host.0)).collect();
        input::set_targets(&targets);
    }

    /// Settings for the frame-rate cap, brightness, clock and calendar layer.
    fn overlay(&self, primary: bool) -> Value {
        let c = &self.cfg;
        json!({ "fps": c.fps, "brightness": c.brightness, "clock": c.clock, "calendar": c.calendar,
                "events": self.events, "primary": primary })
    }

    fn push_overlay(&self) {
        for s in &self.screens {
            if let Some(v) = &s.view {
                let _ = v.evaluate_script(&format!("window.__gw && __gw.set({})", self.overlay(s.monitor.primary)));
            }
        }
    }

    /// Pause (hide and free memory) wallpapers when asked, on battery, or behind a full-screen app.
    fn apply_pause(&mut self) {
        let all = self.cfg.paused || (self.cfg.pause_on_battery && system::on_battery());
        let covered = if self.cfg.pause_on_cover { desktop::covered_monitor() } else { None };
        let mut changed = false;
        for s in &mut self.screens {
            let r = s.monitor.rect;
            let pause = all || covered.is_some_and(|c| c.contains(r.x + r.w / 2, r.y + r.h / 2));
            let Some(v) = s.view.as_ref().filter(|_| pause != s.paused) else { continue };
            let _ = v.set_visible(!pause);
            let _ = v.set_memory_usage_level(if pause { MemoryUsageLevel::Low } else { MemoryUsageLevel::Normal });
            let media = if pause { "pause()" } else { "play()" };
            let _ = v.evaluate_script(&format!("document.querySelectorAll('video').forEach(v => v.{media})"));
            s.paused = pause;
            changed = true;
        }
        if changed {
            self.update_input_targets();
        }
    }

    /// Runs every 1.5 s: follows monitor changes, Explorer restarts and full-screen apps.
    pub fn tick(&mut self) {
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
        self.ticks += 1;
        if self.ticks.is_multiple_of(40) {
            self.update_input_targets();
            if self.cfg.calendar {
                self.events = calendar::events();
                self.push_overlay();
            }
        }
        self.apply_pause();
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
        let (w, h) = (400.0, 660.0);
        let mut builder = WindowBuilder::new()
            .with_title("gitwall")
            .with_resizable(false)
            .with_inner_size(LogicalSize::new(w, h))
            .with_window_icon(Icon::from_resource(1, None).ok());
        if let Some(m) = target.primary_monitor() {
            let (sf, pos, size) = (m.scale_factor(), m.position(), m.size());
            let x = pos.x as f64 + size.width as f64 - (w + 24.0) * sf;
            let y = (pos.y as f64 + size.height as f64 - (h + 90.0) * sf).max(pos.y as f64);
            builder = builder.with_position(PhysicalPosition::new(x, y));
        }
        let Ok(window) = builder.build(target) else { return };
        let proxy = self.proxy.clone();
        let view = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_background_color((22, 24, 29, 255))
            .with_ipc_handler(move |r| {
                let _ = proxy.send_event(Event::Ipc(r.into_body()));
            })
            .build(&window);
        if let Ok(view) = view {
            map_hosts(&view, &self.web_dir);
            let _ = view.load_url("https://app.example/panel.html");
            self.panel = Some((window, view));
        }
    }

    /// Send the current state to the control panel.
    fn push_state(&self) {
        let Some((_, panel)) = &self.panel else { return };
        let displays: Vec<_> = self
            .screens
            .iter()
            .enumerate()
            .map(|(i, s)| json!({ "name": s.monitor.name, "label": format!("Display {}", i + 1), "wallpaper": s.wallpaper }))
            .collect();
        let values: Map<String, Value> =
            self.lib.iter().map(|w| (w.id.clone(), Value::Object(self.cfg.values(w)))).collect();
        let c = &self.cfg;
        let state = json!({
            "version": VERSION, "displays": displays, "wallpapers": self.lib, "values": values,
            "paused": c.paused, "pauseOnCover": c.pause_on_cover, "pauseOnBattery": c.pause_on_battery,
            "autostart": system::autostart(), "fps": c.fps, "brightness": c.brightness,
            "icons": c.icons, "clock": c.clock, "calendar": c.calendar, "mouse": c.mouse,
        });
        let _ = panel.evaluate_script(&format!("render({state})"));
    }

    /// Messages from the control panel.
    pub fn handle_ipc(&mut self, msg: &str) {
        let m: Value = serde_json::from_str(msg).unwrap_or_default();
        let text = |k: &str| m[k].as_str().unwrap_or_default().to_string();
        match m["cmd"].as_str().unwrap_or_default() {
            "ready" => self.lib = library::scan(),
            "set" => self.set_wallpaper(&text("display"), &text("id")),
            "prop" => self.set_prop(&text("id"), &text("key"), &m["value"], m["once"].as_bool().unwrap_or(false)),
            "reset" => {
                let id = text("id");
                self.cfg.props.remove(&id);
                self.cfg.save();
                self.screens.iter_mut().filter(|s| s.wallpaper == id).for_each(|s| s.view = None);
                self.load_wallpapers();
            }
            "add" => self.add_files(),
            "addUrl" => {
                let url = text("url");
                library::add_url(&if url.contains("://") { url } else { format!("https://{url}") });
                self.lib = library::scan();
            }
            "folder" => {
                let _ = std::process::Command::new("explorer").arg(library::walls_dir()).spawn();
            }
            "opt" => self.set_option(&text("key"), &m["value"]),
            "desktopShortcut" => {
                let _ = system::create_shortcut(system::Place::Desktop);
            }
            _ => {}
        }
        self.push_state();
    }

    fn set_wallpaper(&mut self, display: &str, id: &str) {
        for s in &self.screens {
            if display == "*" || display == s.monitor.name {
                self.cfg.displays.insert(s.monitor.name.clone(), id.to_string());
            }
        }
        self.cfg.save();
        self.load_wallpapers();
    }

    /// Change one of a wallpaper's own settings and apply it live.
    fn set_prop(&mut self, id: &str, key: &str, value: &Value, once: bool) {
        if !once {
            self.cfg.props.entry(id.to_string()).or_default().insert(key.to_string(), value.clone());
            self.cfg.save();
        }
        let js = format!("window.livelyPropertyListener && livelyPropertyListener({}, {value})", json!(key));
        for s in self.screens.iter().filter(|s| s.wallpaper == id) {
            if let Some(v) = &s.view {
                let _ = v.evaluate_script(&js);
            }
        }
    }

    fn add_files(&mut self) {
        let mut dialog = rfd::FileDialog::new().add_filter("Wallpapers", &library::importable());
        if let Some((w, _)) = &self.panel {
            dialog = dialog.set_parent(w);
        }
        for file in dialog.pick_files().unwrap_or_default() {
            if let Err(e) = library::import(&file) {
                rfd::MessageDialog::new()
                    .set_title("gitwall")
                    .set_description(format!("Couldn't add {}: {e}", file.display()))
                    .show();
            }
        }
        self.lib = library::scan();
    }

    pub fn set_option(&mut self, key: &str, value: &Value) {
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
            "clock" => c.clock = on,
            "calendar" => {
                c.calendar = on;
                self.events = calendar::events();
            }
            "icons" => {
                c.icons = on;
                if let Some(d) = &self.desktop {
                    d.show_icons(on);
                }
            }
            "mouse" => {
                c.mouse = on;
                input::enable(on);
            }
            _ => return,
        }
        self.cfg.save();
        self.push_overlay();
        self.apply_pause();
        self.push_state();
    }

    pub fn reload(&mut self) {
        self.lib = library::scan();
        self.build_screens();
        self.push_state();
    }

    /// Put the desktop back the way it was.
    pub fn shutdown(&mut self) {
        input::enable(false);
        if let Some(d) = &self.desktop {
            d.show_icons(true);
        }
        self.panel = None;
        self.screens.clear();
        desktop::restore_wallpaper();
    }
}

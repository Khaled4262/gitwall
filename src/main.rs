#![windows_subsystem = "windows"]
//! GitWall: a small live wallpaper player for Windows.
mod app;
mod calendar;
mod config;
mod desktop;
mod input;
mod library;
mod system;

use app::{App, Event, VERSION};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use system::Signal;
use tao::event::{Event as TaoEvent, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

const TICK: Duration = Duration::from_millis(1500);

fn main() {
    if !system::claim_single_instance() {
        return;
    }
    let background = std::env::args().any(|a| a == system::BACKGROUND_FLAG);

    // Our own pages and the WebView2 profile live in %LOCALAPPDATA%\GitWall. The profile is
    // cleared on start so an updated wallpaper is never served from an old cache.
    let data_dir =
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("GitWall");
    let web_dir = data_dir.join("web");
    let _ = std::fs::remove_dir_all(data_dir.join("WebView2"));
    let _ = std::fs::create_dir_all(&web_dir);
    let _ = std::fs::write(web_dir.join("panel.html"), include_str!("../web/panel.html"));
    let _ = std::fs::write(web_dir.join("player.html"), include_str!("../web/player.html"));
    library::install_bundled();
    let _ = system::create_shortcut(system::Place::StartMenu);
    if system::autostart() {
        system::set_autostart(true); // keep the sign-in entry pointing at this exe
    }

    let event_loop = EventLoopBuilder::<Event>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let p = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let _ = p.send_event(Event::Menu(e.id));
    })));
    let p = proxy.clone();
    system::listen(move |signal| {
        let _ = p.send_event(Event::Signal(signal));
    });
    let p = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e| {
        if matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) {
            let _ = p.send_event(Event::TrayClick);
        }
    }));

    let cfg = config::Config::load();
    let open = MenuItem::new("Open GitWall", true, None);
    let pause = CheckMenuItem::new("Pause", true, cfg.paused, None);
    let reload = MenuItem::new("Reload wallpapers", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::with_items(&[&open, &pause, &reload, &PredefinedMenuItem::separator(), &quit]).expect("tray menu");
    let mut tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(format!("GitWall {VERSION}"))
        .with_icon(Icon::from_resource(1, Some((32, 32))).expect("app icon"))
        .build()
        .ok();

    let mut app = App::new(cfg, &data_dir, web_dir, proxy, pause.clone());
    app.build_screens();
    if !background || !app.has_wallpapers() {
        app.open_panel(&event_loop, false);
    }
    let mut next_tick = Instant::now() + TICK;

    event_loop.run(move |event, target, flow| {
        if Instant::now() >= next_tick {
            next_tick = Instant::now() + TICK;
            app.tick();
        }
        *flow = ControlFlow::WaitUntil(next_tick);
        match event {
            TaoEvent::UserEvent(Event::Ipc(msg)) => app.handle_ipc(&msg),
            TaoEvent::UserEvent(Event::TrayClick) => app.open_panel(target, true),
            TaoEvent::UserEvent(Event::Signal(Signal::Open)) => app.open_panel(target, false),
            TaoEvent::UserEvent(Event::Signal(Signal::Quit)) => {
                app.shutdown();
                tray.take();
                *flow = ControlFlow::Exit;
            }
            TaoEvent::UserEvent(Event::Menu(id)) => {
                if id == *open.id() {
                    app.open_panel(target, false);
                } else if id == *pause.id() {
                    app.set_option("paused", &serde_json::Value::Bool(!app.is_paused()));
                } else if id == *reload.id() {
                    app.reload();
                } else if id == *quit.id() {
                    app.shutdown();
                    tray.take();
                    *flow = ControlFlow::Exit;
                }
            }
            TaoEvent::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. }
                if Some(window_id) == app.panel_id() =>
            {
                app.close_panel();
            }
            _ => {}
        }
    });
}

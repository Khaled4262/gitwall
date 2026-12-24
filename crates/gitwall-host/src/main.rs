#![windows_subsystem = "windows"]
//! gitwall: a small live wallpaper player for Windows.
mod app;
mod audio;
mod bench;
mod browser;
mod calendar;
mod clock;
mod config;
mod consent;
mod desktop;
mod feeds;
mod hash;
mod input;
mod layer;
mod library;
mod native;
mod picture;
mod system;
mod unzip;
mod wic;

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
    system::load_dlls_from_windows_only();
    let args: Vec<String> = std::env::args().collect();
    if let Some(pid) = args.iter().position(|a| a == system::REMOVE_FLAG).and_then(|i| args.get(i + 1)?.parse().ok()) {
        system::remove_data(pid, &data_dir());
        return;
    }
    let problem = match system::claim_single_instance() {
        Ok(true) => system::missing_requirement(),
        Ok(false) => return,
        Err(why) => Some(why.into()),
    };
    if let Some(problem) = problem {
        rfd::MessageDialog::new()
            .set_title("gitwall")
            .set_description(problem)
            .set_level(rfd::MessageLevel::Error)
            .show();
        return;
    }
    let bench_secs =
        args.iter().position(|a| a == bench::FLAG).map(|i| args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(30));
    let background = bench_secs.is_some() || args.iter().any(|a| a == system::BACKGROUND_FLAG);

    // The WebView2 profiles are cleared on start so an updated wallpaper is never served from an old
    // cache. The panel and the media player each get a folder, as each is served on its own host.
    let data_dir = data_dir();
    let web_dir = data_dir.join("web");
    let _ = std::fs::remove_dir_all(data_dir.join("WebView2"));
    let _ = std::fs::remove_dir_all(data_dir.join("WebView2-offline"));
    let _ = std::fs::remove_dir_all(&web_dir);
    for (file, text) in [
        ("panel/panel.html", include_str!("../web/panel.html")),
        ("panel/panel.css", include_str!("../web/panel.css")),
        ("panel/panel.js", include_str!("../web/panel.js")),
        ("player/player.html", include_str!("../web/player.html")),
        ("player/player.css", include_str!("../web/player.css")),
        ("player/player.js", include_str!("../web/player.js")),
    ] {
        let path = web_dir.join(file);
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&web_dir));
        let _ = std::fs::write(path, text);
    }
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
    let wants = feeds::start(move |feed| {
        let _ = p.send_event(Event::Feed(feed));
    });
    let p = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e| {
        if matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) {
            let _ = p.send_event(Event::TrayClick);
        }
    }));

    let cfg = config::Config::load();
    let open = MenuItem::new("Open gitwall", true, None);
    let pause = CheckMenuItem::new("Pause wallpapers", true, cfg.paused, None);
    let reload = MenuItem::new("Reload wallpapers", true, None);
    let quit = MenuItem::new("Quit gitwall", true, None);
    let menu = Menu::with_items(&[&open, &pause, &reload, &PredefinedMenuItem::separator(), &quit]).expect("tray menu");
    let mut tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(format!("gitwall {VERSION}"))
        .with_icon(Icon::from_resource(1, Some((32, 32))).expect("app icon"))
        .build()
        .ok();

    let mut app = App::new(cfg, &data_dir, web_dir, proxy, pause.clone(), wants);
    app.build_screens();
    if !background || !app.has_wallpapers() {
        app.open_panel(&event_loop, false);
    }
    let mut bench = bench_secs.map(|secs| bench::Bench::new(library::bundled(), secs, app.describe()));
    let mut next_tick = Instant::now() + TICK;

    event_loop.run(move |event, target, flow| {
        if Instant::now() >= next_tick {
            next_tick = Instant::now() + TICK;
            app.tick();
            match bench.as_mut().map(bench::Bench::tick) {
                Some(bench::Step::Show(id)) => app.show_everywhere(&id),
                Some(bench::Step::Done(report)) => {
                    let _ = std::fs::write(library::root().join("gitwall-bench.txt"), report);
                    app.shutdown();
                    tray.take();
                    *flow = ControlFlow::Exit;
                    return;
                }
                _ => {}
            }
        }
        *flow = ControlFlow::WaitUntil(next_tick);
        match event {
            TaoEvent::UserEvent(Event::Ipc(msg)) => app.handle_ipc(&msg),
            TaoEvent::UserEvent(Event::Feed(feed)) => app.handle_feed(feed),
            TaoEvent::UserEvent(Event::ViewFailed(host)) => app.view_failed(host),
            TaoEvent::UserEvent(Event::Dropped(files)) => app.import(&files),
            TaoEvent::UserEvent(Event::Decided { id, files, allowed, internet }) => {
                app.decided(id, files, allowed, internet)
            }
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
                    app.set_option("paused", &serde_json::Value::Bool(!app.is_paused()), false);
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

/// Where gitwall keeps its own pages, the WebView2 profiles and the names of the wallpapers it is
/// loading: %LOCALAPPDATA%\gitwall.
fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("gitwall")
}

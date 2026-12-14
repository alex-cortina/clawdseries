//! The settings window: a WebView2 page (src/ui.html) inside a window with no Windows title bar.
//! The app lives in the tray: closing the window hides it; the tray menu's Quit ends the app.
//!
//! Page -> Rust (window.ipc.postMessage):
//!   "load"           the page is up: send it the settings (setState) and a battery reading
//!   "ready"          the page has drawn its settings and battery: show the window
//!   "height|<px>"    the page's content height: the window takes it
//!   "drag" "min" "close"   the page's own title bar
//!   "apply|k=v;..."  settings changed: save and send them (answered with applyDone)
//!   "profiles|<json>"  the preset tabs changed: save them
//!   "clawd|hop,wave" a click on Clawd or a setting change: the base station Clawd plays it
//! Rust -> page (JavaScript calls): setState, applyDone, setBattery, clawdRemote, reveal.

use crate::battery::{self, Reading};
use crate::settings::Settings;
use crate::{hid, logo, oled, startup, win};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::{WebContext, WebView, WebViewBuilder};

const PAGE: &str = include_str!("ui.html");

/// Named events: a second launch sets one, the running app reacts.
const SHOW_EVENT: &str = "clawdseries-show";
const QUIT_EVENT: &str = "clawdseries-quit";

const WINDOW_WIDTH: f64 = 440.0;
/// Room left for the taskbar when the screen is short.
const TASKBAR_ROOM: f64 = 72.0;

enum Msg {
    Load,
    Drag,
    Minimize,
    Close,
    Applied {
        ok: bool,
        msg: String,
    },
    Battery(Reading),
    /// Tray or second launch: open the window.
    Show,
    Quit,
    ToggleStartup,
    ToggleOled,
    /// A while after the window hides: drop the page to free its memory.
    Unload,
    /// One frame of the base station Clawd (JSON), for the page's Clawd to copy.
    Clawd(String),
    /// The page has its settings and battery: show the window now (or after a time limit).
    Ready,
    /// The page's content height (logical px): the window takes it, capped at the screen.
    Height(f64),
}

/// Called by a second launch: asks the running copy to open its window.
pub fn signal_show() {
    win::signal(SHOW_EVENT);
}

/// `--quit`: asks the running copy to quit cleanly (it gives the base station screen back).
pub fn signal_quit() {
    win::signal(QUIT_EVENT);
}

/// The tray tooltip.
fn tooltip(r: &Reading) -> String {
    match r.pct {
        _ if !r.base_found => "clawdseries · base station not found".into(),
        Some(p) => format!("clawdseries · headset {}{p}%", if r.learning { "~" } else { "" }),
        None => "clawdseries · headset off".into(),
    }
}

fn base_connected() -> bool {
    hid::open_base().is_ok()
}

/// The preset tabs file (JSON written by the page; Rust only keeps it).
fn profiles_path() -> std::path::PathBuf {
    crate::data_file("arctis-profiles.json")
}

/// A JavaScript string literal.
fn js_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Sends `msg` after `delay`, from a background thread.
fn send_later(proxy: &EventLoopProxy<Msg>, delay: Duration, msg: Msg) {
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let _ = proxy.send_event(msg);
    });
}

/// Runs the app until Quit. `start_hidden`: start in the tray only (used at Windows sign-in).
pub fn run(start_hidden: bool) {
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // With display scaling (125 %, 150 %) the screen has fewer logical pixels: the window never
    // gets taller than the screen minus room for the taskbar.
    let screen_h = event_loop.primary_monitor().map(|m| m.size().to_logical::<f64>(m.scale_factor()).height).unwrap_or(1080.0);
    let max_height = screen_h - TASKBAR_ROOM;
    // A first guess; the page then sends its real height (Msg::Height).
    let height = 840.0_f64.min(max_height);

    let window = WindowBuilder::new()
        .with_title("clawdseries")
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, height))
        .with_resizable(false)
        .with_maximizable(false) // no maximize (also not with Win+Up)
        // No Windows title bar: the page draws its own (drag area, minimize, close).
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_window_icon(Icon::from_rgba(logo::rgba(96), 96, 96).ok())
        .with_visible(false) // shown when the page is ready (Msg::Ready), so it never flashes
        .build(&event_loop)
        .expect("window");

    // Battery and headset on/off: read now, then every second, on a background thread.
    let battery_proxy = proxy.clone();
    std::thread::spawn(move || loop {
        if battery_proxy.send_event(Msg::Battery(battery::poll())).is_err() {
            break; // the app has ended
        }
        std::thread::sleep(Duration::from_secs(1));
    });

    // A second launch opens the window; `--quit` quits the same way as the tray menu's Quit.
    let show_proxy = proxy.clone();
    win::on_signal(SHOW_EVENT, move || show_proxy.send_event(Msg::Show).is_ok());
    let quit_proxy = proxy.clone();
    win::on_signal(QUIT_EVENT, move || {
        let _ = quit_proxy.send_event(Msg::Quit);
        false
    });

    // Tray icon: left click opens the window; right click shows the menu.
    let open_item = MenuItem::new("Open clawdseries", true, None);
    let startup_item = CheckMenuItem::new("Start with Windows", true, startup::enabled(), None);
    let oled_item = CheckMenuItem::new("Clawd on base station screen", true, oled::enabled(), None);
    let quit_item = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&open_item, &startup_item, &oled_item, &PredefinedMenuItem::separator(), &quit_item]);
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("clawdseries")
        .with_icon(tray_icon::Icon::from_rgba(logo::rgba(32), 32, 32).expect("tray icon"))
        .build()
        .expect("tray");
    let menu_ids: [(MenuId, fn() -> Msg); 4] = [
        (open_item.id().clone(), || Msg::Show),
        (startup_item.id().clone(), || Msg::ToggleStartup),
        (oled_item.id().clone(), || Msg::ToggleOled),
        (quit_item.id().clone(), || Msg::Quit),
    ];
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        if let Some((_, msg)) = menu_ids.iter().find(|(id, _)| *id == e.id) {
            let _ = menu_proxy.send_event(msg());
        }
    })));
    let click_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            let _ = click_proxy.send_event(Msg::Show);
        }
    }));

    // The base station screen: animated Clawd and the battery (oled.rs). The page's Clawd copies it.
    let clawd_proxy = proxy.clone();
    oled::set_sink(move |pose| {
        let _ = clawd_proxy.send_event(Msg::Clawd(pose));
    });
    oled::set_view_open(!start_hidden);
    oled::start();

    // What the base station has now (the saved file); each change is sent as a difference to it.
    let last_sent = Arc::new(Mutex::new(Some(Settings::load())));

    // The page (and its ~6 WebView2 helper processes) exists only while the window is shown:
    // in the tray, only this .exe runs. WebView2 keeps its cache in the temp folder.
    let mut ctx = WebContext::new(Some(std::env::temp_dir().join("clawdseries-webview")));
    let mut webview = if start_hidden { None } else { Some(make_webview(&window, &mut ctx, proxy.clone(), last_sent.clone())) };
    // True while the page is built but the window waits for Msg::Ready. If the page is slow,
    // the window shows anyway after 1.5 s.
    let mut pending_show = !start_hidden;
    if pending_show {
        send_later(&proxy, Duration::from_millis(1500), Msg::Ready);
    }

    event_loop.run(move |event, _, control_flow| {
        let _keep_alive = &tray;
        *control_flow = ControlFlow::Wait;
        let eval = |js: &str| {
            if let Some(w) = &webview {
                let _ = w.evaluate_script(js);
            }
        };
        let show_now = || {
            window.set_visible(true);
            window.set_minimized(false);
            bring_on_screen(&window);
            window.set_focus();
        };
        match event {
            Event::UserEvent(Msg::Load) => {
                let profiles = std::fs::read_to_string(profiles_path()).unwrap_or_default();
                eval(&format!("setState({}, {}, {})", Settings::load().to_json(), base_connected(), js_str(&profiles)));
                let p = proxy.clone();
                std::thread::spawn(move || {
                    let _ = p.send_event(Msg::Battery(battery::poll()));
                });
            }
            Event::UserEvent(Msg::Applied { ok, msg }) => {
                eval(&format!("applyDone({ok}, {}, {})", js_str(&msg), ok || base_connected()));
            }
            Event::UserEvent(Msg::Battery(reading)) => {
                eval(&format!("window.setBattery && setBattery({})", reading.to_json()));
                let _ = tray.set_tooltip(Some(tooltip(&reading)));
                oled::set_battery(reading);
            }
            Event::UserEvent(Msg::Drag) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(Msg::Minimize) => window.set_minimized(true),
            // Close hides to the tray. The page goes away a moment later, after any last change is sent.
            Event::UserEvent(Msg::Close) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                send_later(&proxy, Duration::from_millis(1500), Msg::Unload);
            }
            Event::UserEvent(Msg::Unload) => {
                if !window.is_visible() {
                    webview = None; // closes the WebView2 processes
                    oled::set_view_open(false);
                }
            }
            Event::UserEvent(Msg::Show) => {
                if webview.is_none() {
                    // Build the page hidden; Msg::Ready shows the window when it is drawn.
                    webview = Some(make_webview(&window, &mut ctx, proxy.clone(), last_sent.clone()));
                    oled::set_view_open(true);
                    pending_show = true;
                    send_later(&proxy, Duration::from_millis(1500), Msg::Ready);
                } else if !pending_show {
                    let was_hidden = !window.is_visible();
                    show_now();
                    if was_hidden {
                        eval("window.reveal && reveal()");
                    }
                }
            }
            Event::UserEvent(Msg::Ready) => {
                if pending_show {
                    pending_show = false;
                    show_now();
                    eval("window.reveal && reveal()");
                }
            }
            Event::UserEvent(Msg::Height(h)) => {
                let h = h.clamp(400.0, max_height);
                let now = window.inner_size().to_logical::<f64>(window.scale_factor()).height;
                if (now - h).abs() > 1.0 {
                    window.set_inner_size(LogicalSize::new(WINDOW_WIDTH, h));
                }
            }
            Event::UserEvent(Msg::Clawd(pose)) => eval(&format!("window.clawdRemote && clawdRemote({pose})")),
            Event::UserEvent(Msg::ToggleStartup) => {
                startup::set(!startup::enabled());
                startup_item.set_checked(startup::enabled());
            }
            Event::UserEvent(Msg::ToggleOled) => {
                let on = !oled::enabled();
                oled::set_enabled(on);
                oled_item.set_checked(on);
            }
            Event::UserEvent(Msg::Quit) => {
                oled::stop(); // give the screen back to the base station
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

/// Moves the window to the middle of the main screen when its title bar is on no screen. Windows parks a
/// minimized window at -32000, and a hide while minimized can leave it there after a restore.
fn bring_on_screen(window: &Window) {
    let Ok(pos) = window.outer_position() else { return };
    let w = window.outer_size().width as i32;
    let seen = window.available_monitors().any(|m| {
        let (mp, ms) = (m.position(), m.size());
        pos.y >= mp.y && pos.y < mp.y + ms.height as i32 && pos.x + w > mp.x && pos.x < mp.x + ms.width as i32
    });
    if seen {
        return;
    }
    if let Some(m) = window.primary_monitor().or_else(|| window.available_monitors().next()) {
        let (mp, ms, ws) = (m.position(), m.size(), window.outer_size());
        let x = mp.x + (ms.width as i32 - ws.width as i32) / 2;
        let y = mp.y + ((ms.height as i32 - ws.height as i32) / 2).max(0);
        window.set_outer_position(PhysicalPosition::new(x, y));
    }
}

/// The settings page inside the window. Its messages go to the event loop as `Msg`s.
fn make_webview(window: &Window, ctx: &mut WebContext, proxy: EventLoopProxy<Msg>, last_sent: Arc<Mutex<Option<Settings>>>) -> WebView {
    WebViewBuilder::new_with_web_context(ctx)
        .with_html(PAGE)
        .with_background_color((26, 26, 26, 255))
        .with_devtools(false)
        .with_ipc_handler(move |req| {
            let body = req.body();
            let (kind, data) = body.split_once('|').unwrap_or((body.as_str(), ""));
            let msg = match kind {
                "load" => Msg::Load,
                "ready" => Msg::Ready,
                "drag" => Msg::Drag,
                "min" => Msg::Minimize,
                "close" => Msg::Close,
                "height" => match data.parse() {
                    Ok(h) => Msg::Height(h),
                    Err(_) => return,
                },
                "clawd" => return oled::request(data),
                "profiles" => {
                    let _ = std::fs::write(profiles_path(), data);
                    return;
                }
                "apply" => return apply_in_background(Settings::parse(data), proxy.clone(), last_sent.clone()),
                _ => return,
            };
            let _ = proxy.send_event(msg);
        })
        .build(window)
        .expect("webview")
}

/// Saves the settings and sends what changed since the last send, off the UI thread so the window
/// stays smooth. The lock keeps sends in order. Answers with Msg::Applied.
fn apply_in_background(s: Settings, proxy: EventLoopProxy<Msg>, last_sent: Arc<Mutex<Option<Settings>>>) {
    std::thread::spawn(move || {
        let mut last = last_sent.lock().unwrap_or_else(|e| e.into_inner());
        let saved = s.save();
        let result = s.apply_changes(last.as_ref());
        // After a failure nothing is known about the base station, so the next send sends everything.
        *last = if result.is_ok() { Some(s) } else { None };
        let (ok, msg) = match (result, saved) {
            (Ok(_), Ok(())) => (true, "saved".to_string()),
            (Ok(_), Err(e)) => (false, format!("Sent, but the settings file failed: {e}")),
            (Err(e), _) => (false, e.lines().next().unwrap_or("Failed").to_string()),
        };
        let _ = proxy.send_event(Msg::Applied { ok, msg });
    });
}

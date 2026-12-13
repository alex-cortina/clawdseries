//! The settings window: a WebView2 page (src/ui.html) with sharp Windows text.
//! The page sends "load" or "apply|key=value;..." and Rust answers by calling setState / applyDone.
//! The window has no Windows title bar; the page's own top bar sends "drag", "min" and "close".
//! The app lives in the tray: closing the window hides it; the tray menu's Quit ends the app.

use crate::hid;
use crate::logo;
use crate::settings::Settings;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use std::sync::{Arc, Mutex};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::{WebContext, WebView, WebViewBuilder};

const PAGE: &str = include_str!("ui.html");

enum Msg {
    Load,
    Drag,
    Minimize,
    Close,
    Applied { ok: bool, msg: String },
    /// JSON for the page's setBattery(): null when the base station is unplugged.
    Battery(String),
    /// Tray: open the window, or end the app.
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

/// The tray tooltip, from the battery JSON ("pct" field).
fn tooltip(json: &str) -> String {
    let pct = json.split("\"pct\":").nth(1).and_then(|r| r.split([',', '}']).next()).filter(|v| *v != "null");
    let learning = json.contains("\"learning\":true");
    match pct {
        Some(p) => format!("clawdseries · headset {}{p}%", if learning { "~" } else { "" }),
        None if json == "null" => "clawdseries · base station not found".into(),
        None => "clawdseries · headset off".into(),
    }
}

fn base_connected() -> bool {
    hid::Device::open(0x1038, 0x1290, 0).is_ok()
}

/// Battery reading plus the learned percent estimate (see battery.rs).
fn battery_json() -> String {
    crate::battery::poll_json()
}

/// The profiles file (JSON written by the page) next to the .exe.
fn profiles_path() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("arctis-profiles.json")))
        .unwrap_or_else(|| "arctis-profiles.json".into())
}

// "Show yourself": a named Windows event. A second launch sets it; the running app opens its window.
#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(sa: *const std::ffi::c_void, manual: i32, initial: i32, name: *const u16) -> H;
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> H;
    fn SetEvent(h: H) -> i32;
    fn CloseHandle(h: H) -> i32;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
}
type H = *mut std::ffi::c_void;
const SHOW_EVENT: &str = "clawdseries-show";
const QUIT_EVENT: &str = "clawdseries-quit";
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// Called by a second launch: asks the running copy to open its window.
pub fn signal_show() {
    unsafe {
        let h = OpenEventW(0x0002, 0, wide(SHOW_EVENT).as_ptr()); // EVENT_MODIFY_STATE
        if !h.is_null() { SetEvent(h); CloseHandle(h); }
    }
}

/// `--quit`: asks the running copy to quit cleanly (it finishes its screen picture and gives the screen back).
pub fn signal_quit() {
    unsafe {
        let h = OpenEventW(0x0002, 0, wide(QUIT_EVENT).as_ptr());
        if !h.is_null() { SetEvent(h); CloseHandle(h); }
    }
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

/// start_hidden: start in the tray only (used at Windows sign-in).
pub fn run(start_hidden: bool) {
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // The page wants ~900 px of height. With display scaling (125 %, 150 %) the screen has fewer
    // logical pixels, so never ask for more than the screen minus room for the taskbar.
    let screen_h = event_loop
        .primary_monitor()
        .map(|m| m.size().to_logical::<f64>(m.scale_factor()).height)
        .unwrap_or(1080.0);
    let height = 840.0_f64.min(screen_h - 72.0); // first guess; the page then sends its real height (Msg::Height)

    let window = WindowBuilder::new()
        .with_title("clawdseries")
        .with_inner_size(LogicalSize::new(440.0, height))
        .with_resizable(false)
        .with_maximizable(false) // no maximize (also not with Win+Up)
        // No Windows title bar: the page draws its own (drag area, minimize, close).
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_window_icon(Icon::from_rgba(logo::rgba(96), 96, 96).ok())
        .with_visible(false) // shown when the page is ready (Msg::Ready), so it never flashes
        .build(&event_loop)
        .expect("window");

    // Battery and headset on/off: read now, then every second, on a background thread. Also read again when the page loads.
    let battery_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    std::thread::spawn(move || loop {
        if battery_proxy.send_event(Msg::Battery(battery_json())).is_err() {
            break; // window closed
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    });

    // A second launch sets the named event; open the window then.
    let show_proxy = proxy.clone();
    std::thread::spawn(move || unsafe {
        let h = CreateEventW(std::ptr::null(), 0, 0, wide(SHOW_EVENT).as_ptr());
        if h.is_null() { return; }
        while WaitForSingleObject(h, 0xFFFF_FFFF) == 0 {
            if show_proxy.send_event(Msg::Show).is_err() { break; }
        }
    });

    // `--quit` from another launch: quit the same way as the tray menu's Quit.
    let quit_proxy = proxy.clone();
    std::thread::spawn(move || unsafe {
        let h = CreateEventW(std::ptr::null(), 0, 0, wide(QUIT_EVENT).as_ptr());
        if h.is_null() { return; }
        if WaitForSingleObject(h, 0xFFFF_FFFF) == 0 {
            let _ = quit_proxy.send_event(Msg::Quit);
        }
    });

    // Tray icon: left click opens the window; right click shows the menu.
    let open_item = MenuItem::new("Open clawdseries", true, None);
    let startup_item = CheckMenuItem::new("Start with Windows", true, crate::startup::enabled(), None);
    let oled_item = CheckMenuItem::new("Clawd on base station screen", true, crate::oled::enabled(), None);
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
    let (open_id, startup_id, quit_id, oled_id) = (open_item.id().clone(), startup_item.id().clone(), quit_item.id().clone(), oled_item.id().clone());
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let msg = if e.id == open_id { Msg::Show } else if e.id == startup_id { Msg::ToggleStartup } else if e.id == quit_id { Msg::Quit } else if e.id == oled_id { Msg::ToggleOled } else { return };
        let _ = menu_proxy.send_event(msg);
    })));
    let click_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            let _ = click_proxy.send_event(Msg::Show);
        }
    }));

    // The base station screen: animated Clawd, profile, battery, DTS (oled.rs).
    let clawd_proxy = proxy.clone();
    crate::oled::set_sink(move |pose| { let _ = clawd_proxy.send_event(Msg::Clawd(pose)); });
    crate::oled::set_view_open(!start_hidden);
    crate::oled::start();

    // What the base station has now (the saved file); each change is sent as a difference to it.
    let last = Arc::new(Mutex::new(Some(Settings::load())));

    // WebView2 keeps its cache here instead of next to the .exe.
    // The page (and its ~6 WebView2 helper processes) exists only while the window is shown:
    // in the tray, only arctis.exe runs. Clicking Clawd builds the page again.
    let mut ctx = WebContext::new(Some(std::env::temp_dir().join("clawdseries-webview")));
    let mut webview = if start_hidden { None } else { Some(make_webview(&window, &mut ctx, proxy.clone(), last.clone())) };
    let mut pending_show = !start_hidden;
    let ready_later = |p: EventLoopProxy<Msg>| {
        // If the page is slow, show the window anyway after 1.5 s.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let _ = p.send_event(Msg::Ready);
        });
    };
    if pending_show {
        ready_later(proxy.clone());
    }

    event_loop.run(move |event, _, control_flow| {
        let _keep_alive = &tray;
        *control_flow = ControlFlow::Wait;
        let eval = |js: &str| if let Some(w) = &webview { let _ = w.evaluate_script(js); };
        match event {
            Event::UserEvent(Msg::Load) => {
                let profiles = std::fs::read_to_string(profiles_path()).unwrap_or_default();
                eval(&format!("setState({}, {}, {})", Settings::load().to_json(), base_connected(), js_str(&profiles)));
                let p = load_proxy.clone();
                std::thread::spawn(move || { let _ = p.send_event(Msg::Battery(battery_json())); });
            }
            Event::UserEvent(Msg::Applied { ok, msg }) => {
                eval(&format!("applyDone({ok}, {}, {})", js_str(&msg), ok || base_connected()));
            }
            Event::UserEvent(Msg::Battery(json)) => {
                eval(&format!("window.setBattery && setBattery({json})"));
                let _ = tray.set_tooltip(Some(tooltip(&json)));
                crate::oled::set_battery(&json);
            }
            Event::UserEvent(Msg::Drag) => { let _ = window.drag_window(); }
            Event::UserEvent(Msg::Minimize) => window.set_minimized(true),
            // Close hides to the tray. The page goes away a moment later, after any last change is sent.
            Event::UserEvent(Msg::Close) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                let p = proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    let _ = p.send_event(Msg::Unload);
                });
            }
            Event::UserEvent(Msg::Unload) => {
                if !window.is_visible() {
                    webview = None; // closes the WebView2 processes
                    crate::oled::set_view_open(false);
                }
            }
            Event::UserEvent(Msg::Show) => {
                if webview.is_none() {
                    // Build the page hidden; Msg::Ready shows the window when it is drawn.
                    webview = Some(make_webview(&window, &mut ctx, proxy.clone(), last.clone()));
                    crate::oled::set_view_open(true);
                    pending_show = true;
                    ready_later(proxy.clone());
                } else if !pending_show {
                    if !window.is_visible() {
                        window.set_visible(true);
                        eval("window.reveal && reveal()");
                    }
                    window.set_minimized(false);
                    window.set_focus();
                }
            }
            Event::UserEvent(Msg::Height(h)) => {
                let h = h.clamp(400.0, screen_h - 72.0);
                let now = window.inner_size().to_logical::<f64>(window.scale_factor()).height;
                if (now - h).abs() > 1.0 {
                    window.set_inner_size(LogicalSize::new(440.0, h));
                }
            }
            Event::UserEvent(Msg::Ready) => {
                if pending_show {
                    pending_show = false;
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                    eval("window.reveal && reveal()");
                }
            }
            Event::UserEvent(Msg::Clawd(pose)) => eval(&format!("window.clawdRemote && clawdRemote({pose})")),
            Event::UserEvent(Msg::ToggleStartup) => {
                let want = !crate::startup::enabled();
                crate::startup::set(want);
                startup_item.set_checked(crate::startup::enabled());
            }
            Event::UserEvent(Msg::ToggleOled) => {
                let want = !crate::oled::enabled();
                crate::oled::set_enabled(want);
                oled_item.set_checked(want);
            }
            Event::UserEvent(Msg::Quit) => {
                crate::oled::stop(); // give the screen back to the base station
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

/// The settings page inside the window. Its messages go to the event loop as `Msg`s.
fn make_webview(window: &Window, ctx: &mut WebContext, proxy: EventLoopProxy<Msg>, last: Arc<Mutex<Option<Settings>>>) -> WebView {
    WebViewBuilder::new_with_web_context(ctx)
        .with_html(PAGE)
        .with_background_color((26, 26, 26, 255))
        .with_devtools(false)
        .with_ipc_handler(move |req| {
            let body = req.body();
            match body.as_str() {
                "load" => { let _ = proxy.send_event(Msg::Load); return; }
                "drag" => { let _ = proxy.send_event(Msg::Drag); return; }
                "min" => { let _ = proxy.send_event(Msg::Minimize); return; }
                "close" => { let _ = proxy.send_event(Msg::Close); return; }
                "ready" => { let _ = proxy.send_event(Msg::Ready); return; }
                _ if body.starts_with("height|") => {
                    if let Ok(h) = body[7..].parse::<f64>() { let _ = proxy.send_event(Msg::Height(h)); }
                    return;
                }
                _ => {}
            }
            // A click on Clawd or a setting change: the base station Clawd leads, the page copies him.
            if let Some(names) = body.strip_prefix("clawd|") {
                crate::oled::request(names);
                return;
            }
            // Profiles: the page owns the format; Rust only keeps the file.
            if let Some(json) = body.strip_prefix("profiles|") {
                let _ = std::fs::write(profiles_path(), json);
                return;
            }
            if let Some(pairs) = body.strip_prefix("apply|") {
                let s = Settings::parse(pairs);
                let proxy = proxy.clone();
                let last = last.clone();
                // Off the UI thread, so the window stays smooth. The lock keeps applies in order.
                std::thread::spawn(move || {
                    let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
                    let saved = s.save();
                    // Auto-apply: only the settings that changed since the last send.
                    let result = s.apply_changes(last.as_ref());
                    *last = if result.is_ok() { Some(s) } else { None };
                    let (ok, msg) = match (result, saved) {
                        (Ok(_), Ok(())) => (true, "saved".to_string()),
                        (Ok(_), Err(e)) => (false, format!("Sent, but the settings file failed: {e}")),
                        (Err(e), _) => (false, e.lines().next().unwrap_or("Failed").to_string()),
                    };
                    let _ = proxy.send_event(Msg::Applied { ok, msg });
                });
            }
        })
        .build(window)
        .expect("webview")
}
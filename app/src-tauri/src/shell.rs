//! Tray icon, tray panel and window. Both windows are destroyed on closing, never hidden:
//! an open one costs 200 MB or more, a closed one nothing.
use crate::{gauge::Look, icon, taskbar, App};
use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt;
use whoomed_core::now;

const PANEL_WIDTH: f64 = 358.0; // the panel and room for its shadow

pub struct Tray {
    look: Mutex<Option<Look>>,
    /// The app shown in the gap and its icon, read once and kept while RAM is low.
    culprit: Mutex<Option<(String, Option<Arc<Vec<u8>>>)>>,
    tip: Mutex<String>,
    panel_closed: Mutex<Option<Instant>>,
    quiet: CheckMenuItem<Wry>,
    autostart: CheckMenuItem<Wry>,
}

pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Whoomed", true, None::<&str>)?;
    let quiet_item = CheckMenuItem::with_id(app, "quiet", "Quiet for 1 hour", true, false, None::<&str>)?;
    let on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart = CheckMenuItem::with_id(app, "autostart", "Start with Windows", true, on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &quiet_item, &autostart, &line, &quit])?;
    app.manage(Tray { look: Mutex::new(None), culprit: Mutex::new(None), tip: Mutex::default(), panel_closed: Mutex::new(None), quiet: quiet_item, autostart });

    TrayIconBuilder::with_id("tray")
        .icon(Image::new_owned(Look { face: Look::apps(1.0, 1.0, &[], false), alert: false, light_taskbar: light_taskbar(), size: 32, app: None }.draw(32, 0, 0), 32, 32))
        .tooltip("Whoomed")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| {
            let (app, id) = (app.clone(), e.id().0.clone());
            std::thread::spawn(move || match id.as_str() {
                "open" => drop(open_window(&app, None)),
                "quiet" => {
                    let is_quiet = app.state::<App>().engine().quiet(now()).is_some();
                    quiet(&app, if is_quiet { 0 } else { 60 });
                }
                "autostart" => drop(set_autostart(&app, !app.autolaunch().is_enabled().unwrap_or(false))),
                "quit" => app.exit(0),
                _ => {}
            });
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let app = tray.app_handle().clone();
                std::thread::spawn(move || toggle_panel(&app));
            }
        })
        .build(app)?;
    Ok(())
}

/// Redraws the icon, its tip and the menu's checks, each only when it changed.
pub fn refresh_tray(app: &AppHandle) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    let (face, alert, biggest, line, is_quiet) = {
        let state = app.state::<App>();
        let e = state.engine();
        let Some(s) = e.latest("memory") else { return };
        let (free, total) = (s["free"].as_f64().unwrap_or(0.0), s["total"].as_f64().unwrap_or(1.0).max(1.0));
        let sums = e.summaries();
        let line = sums.iter().map(|s| format!("{}: {}", s.title, s.value)).collect::<Vec<_>>().join("\n");
        let alert = sums.iter().any(|s| s.alert);
        // The notice names the app holding the most of what ran out, so the icon goes by the same.
        let by = if alert && free >= e.setting("memory", "under_mb").as_f64().unwrap_or(0.0) { "reserved" } else { "ram" };
        let (list, name) = if by == "ram" { ("open", "exe") } else { ("apps", "name") };
        let mut top: Vec<(&str, f64)> = s[list].as_array().into_iter().flatten().filter_map(|a| Some((a[name].as_str()?, a[by].as_f64()?))).collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1));
        let number = e.setting("memory", "icon") == "number";
        let sizes: Vec<f64> = top.iter().take(3).map(|a| a.1).collect();
        let face = if number { Look::number(free) } else { Look::apps(free, total, &sizes, alert) };
        (face, alert, top.first().filter(|_| alert && !number).map(|a| a.0.to_string()), line, e.quiet(now()).is_some())
    };
    let _ = tray.quiet.set_checked(is_quiet);
    let Some(icon) = app.tray_by_id("tray") else { return };
    let tip = format!("Whoomed\n{line}");
    {
        let mut last = tray.tip.lock().unwrap_or_else(|e| e.into_inner());
        if *last != tip {
            let _ = icon.set_tooltip(Some(&tip));
            *last = tip;
        }
    }
    let size = app.primary_monitor().ok().flatten().map_or(32, |m| (16.0 * m.scale_factor()).round().clamp(16.0, 64.0) as u32);
    let app_icon = {
        let mut kept = tray.culprit.lock().unwrap_or_else(|e| e.into_inner());
        if kept.as_ref().map(|k| &k.0) != biggest.as_ref() {
            *kept = biggest.map(|name| { let px = icon::of(&name).map(Arc::new); (name, px) });
        }
        kept.as_ref().and_then(|k| k.1.clone())
    };
    let look = Look { face, alert, light_taskbar: light_taskbar(), size, app: app_icon };
    let mut last = tray.look.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref() == Some(&look) {
        return;
    }
    let set = |lift, above| icon.set_icon(Some(Image::new_owned(look.draw(size, lift, above), size, size)));
    if alert && last.as_ref().is_some_and(|l| !l.alert) && animations_on() {
        // The app's icon drops into the gap. Without one to show, the whole picture hops.
        let falls = look.app.is_some();
        let steps: &[i32] = if falls { &[32, 28, 22, 15, 7, 0, 3, 4, 3, 0] } else { &[3, 6, 8, 8, 6, 3, 0, 2, 3, 2] };
        for step in steps {
            let by = step * size as i32 / 32;
            let _ = if falls { set(0, by) } else { set(by, 0) };
            std::thread::sleep(Duration::from_millis(32));
        }
    }
    let _ = set(0, 0);
    *last = Some(look);
    drop(last);
    show_on_window(app);
}

/// The open window's taskbar button gets the same picture as the tray.
fn show_on_window(app: &AppHandle) {
    let look = app.try_state::<Tray>().and_then(|t| t.look.lock().unwrap_or_else(|e| e.into_inner()).clone());
    if let (Some(w), Some(look)) = (app.get_webview_window("main"), look) {
        let _ = w.clone().run_on_main_thread(move || taskbar::show(&w, look));
    }
}

pub fn quiet(app: &AppHandle, minutes: i64) {
    app.state::<App>().engine().set_quiet(now(), minutes);
    refresh_tray(app);
}

pub fn set_autostart(app: &AppHandle, on: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    let done = if on { auto.enable() } else { auto.disable() };
    let _ = app.state::<Tray>().autostart.set_checked(auto.is_enabled().unwrap_or(false));
    done.map_err(|e| e.to_string())
}

/// What a click on the tray icon does. `whoomed --panel` does it too, for tests and shortcuts.
pub fn toggle_panel(app: &AppHandle) {
    if let Some(p) = app.get_webview_window("panel") {
        let _ = p.destroy();
        return;
    }
    // The click that lands on the icon first takes focus from the panel, which closes it.
    let just_closed = app.state::<Tray>().panel_closed.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    if just_closed {
        return;
    }
    let made = WebviewWindowBuilder::new(app, "panel", WebviewUrl::App("panel.html".into()))
        .title("Whoomed")
        .inner_size(PANEL_WIDTH, 340.0)
        .visible(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .build();
    if let Ok(w) = made {
        let app = app.clone();
        w.clone().on_window_event(move |e| match e {
            // Focus passes from the window to its page while it opens, which looks like leaving.
            // It has left only if focus is still gone a moment later.
            WindowEvent::Focused(false) => {
                let w = w.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(150));
                    if !w.is_focused().unwrap_or(false) {
                        let _ = w.destroy();
                    }
                });
            }
            WindowEvent::Destroyed => *app.state::<Tray>().panel_closed.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now()),
            _ => {}
        });
    }
}

/// Opens on `page`, or brings the open window to it.
pub fn open_window(app: &AppHandle, page: Option<&str>) -> tauri::Result<()> {
    let page = page.filter(|p| ["memory", "data", "apps"].contains(p));
    if let Some(p) = app.get_webview_window("panel") {
        let _ = p.destroy();
    }
    if let Some(w) = app.get_webview_window("main") {
        if let Some(p) = page {
            w.eval(format!("location.hash = '{p}'"))?;
        }
        w.unminimize()?;
        w.show()?;
        return w.set_focus();
    }
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(format!("index.html#{}", page.unwrap_or("memory")).into()))
        .title("Whoomed")
        .inner_size(900.0, 720.0)
        .min_inner_size(400.0, 440.0)
        .center()
        .visible(false)
        .decorations(false)
        .build()?;
    let win = w.clone();
    let _ = w.run_on_main_thread(move || taskbar::own_button(&win, true));
    let win = w.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::CloseRequested { .. } = e { taskbar::own_button(&win, false); }
    });
    show_on_window(app);
    Ok(())
}

pub fn show(w: &WebviewWindow, height: Option<f64>) -> tauri::Result<()> {
    if w.label() == "panel" {
        if let Some(h) = height {
            w.set_size(LogicalSize::new(PANEL_WIDTH, h.clamp(120.0, 700.0)))?;
        }
        if let Some(m) = w.primary_monitor()? {
            let (area, size) = (m.work_area(), w.outer_size()?);
            let x = area.position.x + area.size.width as i32 - size.width as i32;
            let y = area.position.y + area.size.height as i32 - size.height as i32;
            w.set_position(PhysicalPosition::new(x, y))?;
        }
    }
    w.show()?;
    w.set_focus()
}

fn light_taskbar() -> bool {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(key).and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme")).is_ok_and(|v| v == 1)
}

/// Windows' own "Animation effects" switch.
fn animations_on() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut i32, flags: u32) -> i32;
    }
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut on = 1i32;
    // SAFETY: this action writes one BOOL to `out`.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on, 0) };
    on != 0
}

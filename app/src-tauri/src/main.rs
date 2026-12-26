// No console window behind the app, not even in debug builds run from Explorer.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gauge;
mod icon;
mod notify;
mod shell;
mod taskbar;

use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::Duration,
};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use whoomed_core::{now, Engine};

pub const APP_ID: &str = "com.drdpr.whoomed";
/// The app was first called Wholware.
const OLD_APP_ID: &str = "com.drdpr.wholware";

pub struct App(Mutex<Engine>);
impl App {
    /// A panic elsewhere must not stop the watching, so a poisoned lock is still used.
    pub fn engine(&self) -> MutexGuard<'_, Engine> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Real readings live beside the browser files the uninstaller offers to delete. Debug builds use sandbox/.
fn data_dir(app: &AppHandle) -> PathBuf {
    if let Some(p) = std::env::var_os("WHOOMED_DATA") {
        return p.into();
    }
    if cfg!(debug_assertions) {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sandbox");
    }
    let dir = app.path().app_local_data_dir().unwrap_or_else(|_| std::env::temp_dir().join(APP_ID));
    if let Some(local) = dir.parent() {
        let _ = bring_over(&local.join(OLD_APP_ID).join("data"), &dir.join("data"));
    }
    dir.join("data")
}

/// Copies the readings and settings saved under the old name, once. The old ones stay where they are.
fn bring_over(old: &Path, new: &Path) -> std::io::Result<()> {
    if new.exists() || !old.is_dir() {
        return Ok(());
    }
    // Copied beside it first, so a copy cut short is started again and never taken for the whole.
    let part = new.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    copy_dir(old, &part)?;
    std::fs::rename(part, new)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let to = to.join(e.file_name());
        if e.file_type()?.is_dir() { copy_dir(&e.path(), &to)? } else { std::fs::copy(e.path(), to).map(|_| ())? }
    }
    Ok(())
}

// Commands are async so that none runs on the main thread, where making a window would deadlock.

#[tauri::command]
async fn view(app: AppHandle, state: State<'_, App>) -> Result<Value, String> {
    let v = {
        let mut e = state.engine();
        e.refresh(now());
        json!({
            "watchers": e.summaries(),
            "memory": e.page("memory"),
            "data": e.page("data"),
            "apps": e.page("apps"),
            "quiet_until": e.quiet(now()).map(whoomed_core::stamp),
            "starts_with_windows": app.autolaunch().is_enabled().unwrap_or(false),
        })
    };
    shell::refresh_tray(&app);
    Ok(v)
}

#[tauri::command]
async fn history(state: State<'_, App>, id: String) -> Result<Value, String> {
    let e = state.engine();
    e.history(&id, now()).ok_or(format!("no watcher {id}"))
}

#[tauri::command]
async fn set(app: AppHandle, state: State<'_, App>, id: String, key: String, value: Value) -> Result<(), String> {
    state.engine().set(&id, &key, value)?;
    shell::refresh_tray(&app);
    Ok(())
}

#[tauri::command]
async fn start_with_windows(app: AppHandle, on: bool) -> Result<(), String> {
    shell::set_autostart(&app, on)
}

#[tauri::command]
async fn quiet(app: AppHandle, minutes: i64) -> Result<(), String> {
    shell::quiet(&app, minutes.clamp(0, 24 * 60));
    Ok(())
}

#[tauri::command]
async fn open_window(app: AppHandle, page: Option<String>) -> Result<(), String> {
    shell::open_window(&app, page.as_deref()).map_err(|e| e.to_string())
}

/// An app's icon as raw pixels, or nothing.
#[tauri::command]
async fn icon(name: String) -> tauri::ipc::Response {
    tauri::ipc::Response::new(icon::of(&name).unwrap_or_default())
}

/// Opens the Windows page where an app can be kept from starting. Explorer opens it, so Windows asks for permission itself if it needs any.
#[tauri::command]
async fn open_startup(services: bool) -> Result<(), String> {
    let windows = PathBuf::from(std::env::var_os("SystemRoot").ok_or("no Windows folder")?);
    let page = if services { windows.join(r"System32\services.msc").into_os_string() } else { "ms-settings:startupapps".into() };
    std::process::Command::new(windows.join("explorer.exe")).arg(page).spawn().map(drop).map_err(|e| e.to_string())
}

/// The page has drawn itself. Showing the window only now avoids a white flash.
#[tauri::command]
async fn ready(window: WebviewWindow, height: Option<f64>) -> Result<(), String> {
    shell::show(&window, height).map_err(|e| e.to_string())
}

#[tauri::command]
async fn close(window: WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        let w = window.clone();
        let _ = window.run_on_main_thread(move || taskbar::own_button(&w, false));
    }
    window.destroy().map_err(|e| e.to_string())
}

#[tauri::command]
async fn minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

/// Where an installed copy keeps its readings. The MCP runs without the app, so it can't ask Tauri.
fn installed_data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(APP_ID).join("data")
}

fn main() {
    if std::env::args().any(|a| a == "--mcp") {
        let root = std::env::var_os("WHOOMED_DATA").map_or_else(installed_data_dir, PathBuf::from);
        return whoomed_mcp::serve(root, std::io::stdin().lock(), std::io::stdout().lock());
    }
    let in_tray = |args: &[String]| args.iter().any(|a| a == "--tray");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(move |app, args, _| {
            let app = app.clone();
            if args.iter().any(|a| a == "--panel") {
                std::thread::spawn(move || shell::toggle_panel(&app));
            } else if !in_tray(&args) {
                std::thread::spawn(move || shell::open_window(&app, None));
            }
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--tray"])))
        .invoke_handler(tauri::generate_handler![view, history, set, start_with_windows, quiet, open_window, open_startup, icon, ready, close, minimize])
        .setup(move |app| {
            let h = app.handle().clone();
            let memory = whoomed_memory::Memory::new()?;
            app.manage(App(Mutex::new(Engine::new(data_dir(&h), vec![Box::new(memory), Box::new(whoomed_data::Data::new()), Box::new(whoomed_apps::Apps::new())]))));
            shell::build_tray(&h)?;
            let watch = h.clone();
            std::thread::spawn(move || loop {
                let notices = watch.state::<App>().engine().tick(now());
                shell::refresh_tray(&watch);
                for n in notices {
                    notify::show(&watch, n);
                }
                std::thread::sleep(Duration::from_secs(5));
            });
            if !in_tray(&std::env::args().collect::<Vec<_>>()) {
                std::thread::spawn(move || shell::open_window(&h, None));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Whoomed could not start")
        .run(|_, e| {
            // Closing the last window leaves the tray running. Only Quit passes a code.
            if let RunEvent::ExitRequested { api, code: None, .. } = e {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn readings_from_the_old_name_come_along_once() {
        let root = std::env::temp_dir().join(format!("whoomed-old-{}", std::process::id()));
        let (old, new) = (root.join("old/data"), root.join("new/data"));
        bring_over(&old, &new).unwrap();
        assert!(!new.exists(), "nothing to bring");
        fs::create_dir_all(old.join("memory")).unwrap();
        fs::write(old.join("settings.json"), "a").unwrap();
        fs::write(old.join("memory/2026-12-24.jsonl"), "b").unwrap();
        fs::create_dir_all(root.join("new/data.part/half")).unwrap();
        bring_over(&old, &new).unwrap();
        assert_eq!(fs::read_to_string(new.join("memory/2026-12-24.jsonl")).unwrap(), "b");
        assert!(old.join("settings.json").exists() && !new.join("half").exists());
        fs::write(new.join("settings.json"), "changed").unwrap();
        bring_over(&old, &new).unwrap();
        assert_eq!(fs::read_to_string(new.join("settings.json")).unwrap(), "changed", "never again once it has its own");
        fs::remove_dir_all(root).unwrap();
    }
}

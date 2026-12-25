//! The Windows notice, with its two buttons.
use crate::{shell, APP_ID};
use tauri::AppHandle;
use tauri_winrt_notification::Toast;
use whoomed_core::Notice;

/// Windows only shows notices from an app it knows, which the installer sees to.
/// A build run from the target folder borrows PowerShell's name.
fn sender() -> &'static str {
    let from_target = std::env::current_exe().is_ok_and(|p| p.components().any(|c| c.as_os_str() == "target"));
    if from_target { Toast::POWERSHELL_APP_ID } else { APP_ID }
}

pub fn show(app: &AppHandle, n: Notice) {
    let app = app.clone();
    let page = n.watcher.clone();
    let see = if page == "data" { "See what used it" } else { "See all apps" };
    let sent = Toast::new(sender())
        .title(&n.title)
        .text1(&n.body)
        .add_button(see, "see")
        .add_button("Quiet for 1 hour", "quiet")
        .on_activated(move |which| {
            let (app, page) = (app.clone(), page.clone());
            std::thread::spawn(move || match which.as_deref() {
                Some("quiet") => shell::quiet(&app, 60),
                _ => { let _ = shell::open_window(&app, Some(&page)); }
            });
            Ok(())
        })
        .show();
    if let Err(e) = sent {
        eprintln!("the notice could not be shown: {e}");
    }
}

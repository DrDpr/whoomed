//! Makes the open window's taskbar button follow the live icon.
use crate::gauge::Look;
use std::sync::Mutex;
use tauri::{Manager, WebviewWindow};
use windows::{
    core::Result,
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource},
        System::Com::StructuredStorage::PROPVARIANT,
        UI::{
            Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            WindowsAndMessaging::{CreateIcon, DestroyIcon, SendMessageW, HICON, ICON_BIG, WM_SETICON},
        },
    },
};

/// The picture the window has now. It may only be freed once the window has another, or is gone.
static LAST: Mutex<isize> = Mutex::new(0);

/// The button shows the window's big icon; Tauri only sets the small one. On the main thread.
pub fn show(w: &WebviewWindow, look: Look) {
    let Ok(hwnd) = w.hwnd() else { return };
    let s = (24.0 * w.scale_factor().unwrap_or(1.0)).round().clamp(24.0, 96.0) as u32;
    let mut px = look.draw(s, 0, 0);
    px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2)); // RGBA to BGRA
    let mask = vec![0u8; (s.div_ceil(16) * 2 * s) as usize]; // unused with a 32-bit picture: its alpha decides
    // SAFETY: both buffers are the size CreateIcon is told, and it copies them. The window is our own.
    unsafe {
        let Ok(icon) = CreateIcon(None, s as i32, s as i32, 1, 32, mask.as_ptr(), px.as_ptr()) else { return };
        SendMessageW(HWND(hwnd.0), WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon.0 as isize)));
        let old = std::mem::replace(&mut *LAST.lock().unwrap_or_else(|e| e.into_inner()), icon.0 as isize);
        if old != 0 { let _ = DestroyIcon(HICON(old as *mut _)); }
    }
}

/// Windows matches a window to the Start menu shortcut and shows the shortcut's fixed icon. An id no shortcut has makes it use
/// the window's own. The other two are what a pin made from the button starts. Never set RelaunchIconResource: the open
/// window's button then shows that and stops following. `on` false takes them off, which Windows asks for before closing.
pub fn own_button(w: &WebviewWindow, on: bool) {
    let (Ok(hwnd), Ok(exe)) = (w.hwnd(), std::env::current_exe()) else { return };
    let values = [
        (PKEY_AppUserModel_RelaunchCommand, format!("\"{}\"", exe.display())),
        (PKEY_AppUserModel_RelaunchDisplayNameResource, "Whoomed".to_string()),
        (PKEY_AppUserModel_ID, format!("{}.window", w.app_handle().config().identifier)),
    ];
    // SAFETY: our own live window, on the main thread; the store copies each value.
    let set = || -> Result<()> {
        let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(HWND(hwnd.0)) }?;
        for (key, text) in &values {
            let v = if on { PROPVARIANT::from(text.as_str()) } else { PROPVARIANT::default() };
            unsafe { store.SetValue(key, &v) }?;
        }
        Ok(())
    };
    if let Err(e) = set() { eprintln!("the taskbar button keeps its fixed icon: {e}"); }
}

//! Lightweight mode coordinator delegating window visibility to Pure Go Gouri v0.3.0.
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

static LIGHTWEIGHT: AtomicBool = AtomicBool::new(false);

pub fn is_lightweight_mode() -> bool {
    LIGHTWEIGHT.load(Ordering::SeqCst)
}

pub fn enter_lightweight_mode(app: &AppHandle) -> Result<(), String> {
    LIGHTWEIGHT.store(true, Ordering::SeqCst);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    crate::tray::refresh_tray_menu(app);
    Ok(())
}

pub fn exit_lightweight_mode(app: &AppHandle) -> Result<(), String> {
    LIGHTWEIGHT.store(false, Ordering::SeqCst);
    crate::tray::show_main_window(app);
    crate::tray::refresh_tray_menu(app);
    Ok(())
}

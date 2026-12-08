//! Zero-objc2 macOS tray window visibility helper delegating to Go Gouri v0.4.0.
#![allow(dead_code)]

use tauri::{Emitter, Manager, WebviewWindow, Window};

pub fn close_to_tray(_window: &Window) -> bool {
    false
}

pub fn show(window: &WebviewWindow) {
    let handle = window.clone();
    let _ = window.run_on_main_thread(move || {
        #[cfg(target_os = "macos")]
        crate::tray::apply_tray_policy(handle.app_handle(), true);
        let _ = handle.unminimize();
        #[cfg(not(target_os = "linux"))]
        crate::window_fit::fit_to_work_area(&handle);
        let _ = handle.show();
        let _ = handle.set_focus();
        let _ = handle.emit("main-window-visibility-changed", ());
    });
}

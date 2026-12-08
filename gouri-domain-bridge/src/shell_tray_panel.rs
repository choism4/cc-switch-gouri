//! Go-delegated tray panel commands (zero objc2 / zero AppKit in Rust cdylib).
#![allow(dead_code, unused_variables)]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::store::AppState;

pub const PANEL_LABEL: &str = "tray-panel";

pub fn uses_native_menu() -> bool {
    true
}

pub fn release_if_lightweight(_app: &AppHandle) {}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelPlacement {
    pub seq: u64,
    pub platform: &'static str,
    pub scale_factor: f64,
    pub side: &'static str,
    pub edge: &'static str,
    pub bounds_top: f64,
    pub bounds_bottom: f64,
    pub main_width: f64,
    pub sub_width: f64,
    pub gap: f64,
    pub radius: f64,
    pub layout_mode: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelLayout {
    pub seq: u64,
    pub width: f64,
    pub height: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    #[serde(default)]
    pub cards: Vec<CardRect>,
    pub dark: Option<bool>,
}

#[tauri::command]
pub async fn tray_panel_state(app: AppHandle) -> Result<Value, String> {
    Ok(crate::tray::build_tray_snapshot(&app))
}

#[tauri::command]
pub fn tray_panel_placement(_app: AppHandle) -> Option<PanelPlacement> {
    None
}

#[tauri::command]
pub fn tray_panel_layout(_app: AppHandle, _layout: PanelLayout) {}

#[tauri::command]
pub fn tray_panel_hide(app: AppHandle) {
    if let Some(win) = app.get_webview_window(PANEL_LABEL) {
        let _ = win.hide();
    }
}

#[tauri::command]
pub async fn tray_panel_action(app: AppHandle, id: String) {
    if id == "show_main" {
        crate::tray::show_main_window(&app);
    } else if id == "quit" {
        app.exit(0);
    } else if let Some((app_str, provider_id)) = id.strip_prefix("switch:").and_then(|s| s.split_once(':')) {
        if let Some(state) = app.try_state::<AppState>() {
            if let Ok(app_type) = app_str.parse::<crate::app_config::AppType>() {
                let _ = crate::services::ProviderService::switch(state.inner(), app_type, provider_id);
                crate::tray::refresh_tray_menu(&app);
            }
        }
    }
}

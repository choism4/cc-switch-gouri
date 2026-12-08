//! Go-delegated tray bridge replacing Tauri's tray-icon/muda shell layer.
//! All native macOS NSStatusItem / NSMenu rendering lives in Pure Go Gouri v0.3.0.
#![allow(dead_code, unused_variables)]

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::app_config::AppType;
use crate::store::AppState;
use crate::sync_utils::MutexExt;

pub const TRAY_ID: &str = "main";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayNavigation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
}

static PENDING_NAVIGATION: Mutex<Option<TrayNavigation>> = Mutex::new(None);

pub(crate) fn detect_system_tray_language() -> &'static str {
    let locale = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    if locale.starts_with("zh") {
        "zh"
    } else if locale.starts_with("ja") {
        "ja"
    } else if locale.starts_with("ko") {
        "ko"
    } else {
        "en"
    }
}

pub(crate) fn tray_language() -> String {
    let settings = crate::settings::get_settings();
    if let Some(lang) = settings.language.as_deref() {
        let trimmed = lang.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    detect_system_tray_language().to_string()
}

pub(crate) fn routing_in_use(app_state: &AppState) -> bool {
    let apps = [
        AppType::Claude,
        AppType::Codex,
        AppType::Gemini,
        AppType::OpenCode,
    ];
    apps.iter().any(|app| {
        tauri::async_runtime::block_on(app_state.db.get_proxy_config_for_app(app))
            .map(|cfg| cfg.enabled)
            .unwrap_or(false)
    })
}

pub(crate) fn provider_needs_routing(app: &AppType, provider: &crate::provider::Provider) -> bool {
    if provider.category.as_deref() == Some("official") {
        return false;
    }
    let meta = provider.meta.as_ref();
    let managed_oauth = crate::provider_kind::ProviderKind::declared(provider).is_some();
    let full_url = meta.and_then(|m| m.is_full_url) == Some(true);
    let api_format = meta
        .and_then(|m| m.api_format.as_deref())
        .filter(|fmt| !fmt.is_empty());
    match app {
        AppType::ClaudeDesktop => {
            managed_oauth
                || meta
                    .and_then(|m| m.claude_desktop_mode.as_ref())
                    .is_some_and(|mode| *mode == crate::provider::ClaudeDesktopMode::Proxy)
        }
        AppType::Claude => {
            managed_oauth || full_url || api_format.is_some_and(|f| f != "anthropic")
        }
        AppType::Codex | AppType::GrokBuild => {
            managed_oauth
                || full_url
                || matches!(api_format, Some("openai_chat" | "anthropic"))
        }
        _ => false,
    }
}

pub(crate) fn refresh_tray_menu(app: &AppHandle) {
    let snapshot = build_tray_snapshot(app);
    tauri::emit_to_host("*", "__gouri_tray_refresh", &snapshot.to_string());
    let _ = app.emit("tray-panel-updated", ());
}

pub(crate) fn schedule_tray_refresh(app: &AppHandle) {
    refresh_tray_menu(app);
}

pub(crate) fn schedule_tray_status_check(app: &AppHandle) {
    refresh_tray_menu(app);
}

pub(crate) fn apply_tray_style(app: &AppHandle) {
    refresh_tray_menu(app);
}

pub(crate) fn apply_tray_policy(_app: &AppHandle, _visible: bool) {}

pub(crate) fn mark_startup_settled(app: &AppHandle) {
    refresh_tray_menu(app);
}

pub(crate) fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.emit("main-window-visibility-changed", ());
    }
}

pub(crate) fn reveal_main_window(window: &tauri::WebviewWindow, _reason: &str) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit("main-window-visibility-changed", ());
}

pub(crate) fn hide_main_to_tray(window: &tauri::WebviewWindow) -> bool {
    let _ = window.hide();
    let _ = window.emit("main-window-visibility-changed", ());
    true
}

#[tauri::command]
pub fn take_tray_navigation() -> Option<TrayNavigation> {
    PENDING_NAVIGATION.lock_recover().take()
}

#[tauri::command]
pub fn tray_app_page_seen(app: AppHandle, _app_type: String) {
    refresh_tray_menu(&app);
}

pub fn build_tray_snapshot(app: &AppHandle) -> serde_json::Value {
    let mut apps_out = Vec::new();
    if let Some(state) = app.try_state::<AppState>() {
        for app_type in [
            AppType::Claude,
            AppType::Codex,
            AppType::Gemini,
            AppType::OpenCode,
        ] {
            let current = state
                .db
                .get_current_provider(&app_type)
                .ok()
                .flatten();
            let providers = state
                .db
                .get_all_providers(&app_type)
                .unwrap_or_default();
            let items: Vec<_> = providers
                .values()
                .map(|p| {
                    json!({
                        "id": p.id,
                        "name": p.name,
                        "isCurrent": current.as_deref() == Some(p.id.as_str()),
                    })
                })
                .collect();
            apps_out.push(json!({
                "app": app_type.as_str(),
                "currentId": current,
                "providers": items,
            }));
        }
    }
    json!({
        "language": tray_language(),
        "apps": apps_out,
    })
}

//! Go-delegated tray panel popover (zero objc2 / zero AppKit in Rust cdylib).
//! Mirrors upstream `src-tauri/src/tray_panel.rs` placement, localization, lifecycle,
//! and commands while delegating native NSWindow/vibrancy operations to Pure Go Gouri v0.4.0.
#![allow(dead_code, unused_variables)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::sync_utils::MutexExt;

pub const PANEL_LABEL: &str = "tray-panel";
pub const OPEN_PANEL_ID: &str = "panel:open";

pub fn uses_native_menu() -> bool {
    cfg!(target_os = "linux") || crate::settings::get_settings().native_tray_menu
}

const SHOW_EVENT: &str = "tray-panel-show";
const HIDE_EVENT: &str = "tray-panel-hide";
const CHANGED_EVENT: &str = "tray-panel-changed";

const MAIN_WIDTH: f64 = 320.0;
const SUB_WIDTH: f64 = 300.0;
const ICON_GAP: f64 = 6.0;
const SCREEN_MARGIN: f64 = 8.0;
const REVEAL_FALLBACK: Duration = Duration::from_millis(600);
const BLUR_CLICK_GRACE: Duration = Duration::from_millis(300);

#[cfg(target_os = "macos")]
mod style {
    pub const LAYOUT: &str = "floating";
    pub const GLASS: &str = "native";
    pub const CARD_GAP: f64 = 8.0;
    pub const RADIUS: f64 = 14.0;
}
#[cfg(target_os = "windows")]
mod style {
    pub const LAYOUT: &str = "joined";
    pub const GLASS: &str = "frosted";
    pub const CARD_GAP: f64 = 0.0;
    pub const RADIUS: f64 = 8.0;
}
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod style {
    pub const LAYOUT: &str = "joined";
    pub const GLASS: &str = "frosted";
    pub const CARD_GAP: f64 = 0.0;
    pub const RADIUS: f64 = 12.0;
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelTexts {
    pub switch_provider: &'static str,
    pub search_placeholder: &'static str,
    pub in_use: &'static str,
    pub no_match: &'static str,
    pub open_main: &'static str,
    pub quit: &'static str,
    pub settings: &'static str,
    pub lightweight_mode: &'static str,
    pub open_panel: &'static str,
    pub config_tab: &'static str,
    pub usage_tab: &'static str,
    pub resets_in: &'static str,
    pub duration_days: &'static str,
    pub duration_hours: &'static str,
    pub duration_minutes: &'static str,
    pub duration_sep: &'static str,
    pub reset_credits: &'static str,
}

impl PanelTexts {
    pub fn from_language(language: &str) -> Self {
        match language {
            "en" => Self {
                switch_provider: "Switch provider",
                search_placeholder: "Search providers…",
                in_use: "In use",
                no_match: "No matching providers",
                open_main: "Open main window",
                quit: "Quit",
                settings: "Settings",
                lightweight_mode: "Lightweight mode",
                open_panel: "Open quick panel",
                config_tab: "Configuration",
                usage_tab: "Usage",
                resets_in: "Resets in {when}",
                duration_days: "{n}d",
                duration_hours: "{n}h",
                duration_minutes: "{n}m",
                duration_sep: " ",
                reset_credits: "{count} resets available",
            },
            "tr" => Self {
                switch_provider: "Sağlayıcı değiştir",
                search_placeholder: "Sağlayıcı ara…",
                in_use: "Kullanımda",
                no_match: "Eşleşen sağlayıcı yok",
                open_main: "Ana pencereyi aç",
                quit: "Çık",
                settings: "Ayarlar",
                lightweight_mode: "Hafif mod",
                open_panel: "Hızlı paneli aç",
                config_tab: "Yapılandırma",
                usage_tab: "Kullanım",
                resets_in: "{when} içinde sıfırlanır",
                duration_days: "{n} g",
                duration_hours: "{n} sa",
                duration_minutes: "{n} dk",
                duration_sep: " ",
                reset_credits: "{count} sıfırlama hakkı var",
            },
            "de" => Self {
                switch_provider: "Anbieter wechseln",
                search_placeholder: "Anbieter suchen…",
                in_use: "Aktiv",
                no_match: "Keine passenden Anbieter",
                open_main: "Hauptfenster öffnen",
                quit: "Beenden",
                settings: "Optionen",
                lightweight_mode: "Lightweight-Modus",
                open_panel: "Schnellpanel öffnen",
                config_tab: "Konfiguration",
                usage_tab: "Nutzung",
                resets_in: "Zurückgesetzt in {when}",
                duration_days: "{n} T.",
                duration_hours: "{n} Std.",
                duration_minutes: "{n} Min.",
                duration_sep: " ",
                reset_credits: "{count} Zurücksetzungen verfügbar",
            },
            "ru" => Self {
                switch_provider: "Сменить провайдера",
                search_placeholder: "Поиск провайдеров…",
                in_use: "Используется",
                no_match: "Нет подходящих провайдеров",
                open_main: "Открыть главное окно",
                quit: "Выйти",
                settings: "Настройки",
                lightweight_mode: "Облегчённый режим",
                open_panel: "Открыть быструю панель",
                config_tab: "Конфигурация",
                usage_tab: "Использование",
                resets_in: "Сброс через {when}",
                duration_days: "{n} д",
                duration_hours: "{n} ч",
                duration_minutes: "{n} мин",
                duration_sep: " ",
                reset_credits: "Доступно сбросов: {count}",
            },
            "ko" => Self {
                switch_provider: "공급자 전환",
                search_placeholder: "공급자 검색…",
                in_use: "사용 중",
                no_match: "일치하는 공급자 없음",
                open_main: "메인 창 열기",
                quit: "종료",
                settings: "설정",
                lightweight_mode: "경량 모드",
                open_panel: "빠른 패널 열기",
                config_tab: "설정",
                usage_tab: "사용량",
                resets_in: "{when} 후 초기화",
                duration_days: "{n}일",
                duration_hours: "{n}시간",
                duration_minutes: "{n}분",
                duration_sep: " ",
                reset_credits: "초기화 {count}회 가능",
            },
            "ja" => Self {
                switch_provider: "プロバイダーを切り替え",
                search_placeholder: "プロバイダーを検索…",
                in_use: "使用中",
                no_match: "一致するプロバイダーはありません",
                open_main: "メインウィンドウを開く",
                quit: "終了",
                settings: "設定",
                lightweight_mode: "軽量モード",
                open_panel: "クイックパネルを開く",
                config_tab: "構成",
                usage_tab: "使用量",
                resets_in: "{when}後にリセット",
                duration_days: "{n}日",
                duration_hours: "{n}時間",
                duration_minutes: "{n}分",
                duration_sep: "",
                reset_credits: "リセット可能 {count} 回",
            },
            "zh-TW" => Self {
                switch_provider: "切換供應商",
                search_placeholder: "搜尋供應商…",
                in_use: "使用中",
                no_match: "沒有符合的供應商",
                open_main: "開啟主視窗",
                quit: "結束",
                settings: "設定",
                lightweight_mode: "輕量模式",
                open_panel: "開啟快捷面板",
                config_tab: "配置",
                usage_tab: "用量",
                resets_in: "{when}後重置",
                duration_days: "{n}天",
                duration_hours: "{n}小時",
                duration_minutes: "{n}分",
                duration_sep: "",
                reset_credits: "可重置 {count} 次",
            },
            _ => Self {
                switch_provider: "切换供应商",
                search_placeholder: "搜索供应商…",
                in_use: "使用中",
                no_match: "没有匹配的供应商",
                open_main: "打开主窗口",
                quit: "退出",
                settings: "设置",
                lightweight_mode: "轻量模式",
                open_panel: "打开快捷面板",
                config_tab: "配置",
                usage_tab: "用量",
                resets_in: "{when}后重置",
                duration_days: "{n}天",
                duration_hours: "{n}小时",
                duration_minutes: "{n}分",
                duration_sep: "",
                reset_credits: "可重置 {count} 次",
            },
        }
    }

    pub fn current() -> Self {
        Self::from_language(&crate::tray::tray_language())
    }
}

#[derive(Debug, Clone, Serialize)]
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
    pub layout: &'static str,
    pub glass: &'static str,
    pub texts: PanelTexts,
}

#[derive(Debug, Clone)]
struct Anchor {
    x: f64,
    y: f64,
    scale: f64,
    placement: PanelPlacement,
}

#[derive(Debug, Clone, Copy)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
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

static ANCHOR: Mutex<Option<Anchor>> = Mutex::new(None);
static SEQ: AtomicU64 = AtomicU64::new(0);
static PENDING_REVEAL: AtomicBool = AtomicBool::new(false);
static LAST_BLUR_HIDE: Mutex<Option<Instant>> = Mutex::new(None);
static APPLIED_FRAME: Mutex<Option<Frame>> = Mutex::new(None);
static CHANGED_STATE: Mutex<(Option<Instant>, bool)> = Mutex::new((None, false));
const CHANGED_THROTTLE: Duration = Duration::from_millis(250);

fn place(
    icon: (f64, f64, f64, f64),
    work: Area,
    seq: u64,
    scale_factor: f64,
    texts: PanelTexts,
) -> (f64, f64, PanelPlacement) {
    let (ix, iy, iw, ih) = icon;
    let gap = style::CARD_GAP;
    let available_width = (work.right - work.left - SCREEN_MARGIN * 2.0 - gap).max(1.0);
    let width_scale = (available_width / (MAIN_WIDTH + SUB_WIDTH)).min(1.0);
    let main_width = MAIN_WIDTH * width_scale;
    let sub_width = SUB_WIDTH * width_scale;
    let min_x = work.left + SCREEN_MARGIN;
    let max_x = (work.right - SCREEN_MARGIN - main_width).max(min_x);
    let mut x = (ix + iw / 2.0 - main_width / 2.0).clamp(min_x, max_x);

    let upward = iy + ih / 2.0 > (work.top + work.bottom) / 2.0;
    let (edge, y) = if upward {
        ("bottom", (iy - ICON_GAP).min(work.bottom))
    } else {
        ("top", (iy + ih + ICON_GAP).max(work.top))
    };

    let room_right = work.right - SCREEN_MARGIN - (x + main_width + gap);
    let room_left = x - gap - (work.left + SCREEN_MARGIN);
    let side = if room_right >= sub_width || room_right >= room_left {
        "right"
    } else {
        "left"
    };

    x = if side == "left" {
        x.max(min_x + sub_width + gap)
    } else {
        x.min(work.right - SCREEN_MARGIN - main_width - gap - sub_width)
    };

    let placement = PanelPlacement {
        seq,
        platform: std::env::consts::OS,
        scale_factor,
        side,
        edge,
        bounds_top: work.top + SCREEN_MARGIN - y,
        bounds_bottom: work.bottom - SCREEN_MARGIN - y,
        main_width,
        sub_width,
        gap,
        radius: style::RADIUS,
        layout: style::LAYOUT,
        glass: style::GLASS,
        texts,
    };
    (x, y, placement)
}

fn panel_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(PANEL_LABEL)
}

fn ensure_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(window) = panel_window(app) {
        return Some(window);
    }
    let transparent = !cfg!(target_os = "linux");
    match WebviewWindowBuilder::new(app, PANEL_LABEL, WebviewUrl::App("tray-panel.html".into()))
        .title("CC Switch")
        .inner_size(MAIN_WIDTH, 420.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(transparent)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .vibrancy("popover")
        .visible(false)
        .focused(false)
        .build()
    {
        Ok(window) => Some(window),
        Err(e) => {
            log::error!("[TrayPanel] 创建面板窗口失败: {e}");
            None
        }
    }
}

fn hide_window(window: &WebviewWindow) {
    PENDING_REVEAL.store(false, Ordering::Release);
    let _ = window.hide();
    let _ = window.emit_to(PANEL_LABEL, HIDE_EVENT, ());
    crate::tray::mark_feedback_seen();
    release_if_lightweight(window.app_handle());
}

pub fn handle_focus_change(app: &AppHandle, label: &str, focused: bool) {
    if label != PANEL_LABEL || focused {
        return;
    }
    if let Some(window) = panel_window(app) {
        if window.is_visible().unwrap_or(false) {
            *LAST_BLUR_HIDE.lock_recover() = Some(Instant::now());
            hide_window(&window);
        }
    }
}

pub fn release_if_lightweight(app: &AppHandle) {
    if !crate::lightweight::is_lightweight_mode() || panel_window(app).is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(window) = panel_window(&handle) else {
                return;
            };
            if !crate::lightweight::is_lightweight_mode()
                || PENDING_REVEAL.load(Ordering::Acquire)
                || window.is_visible().unwrap_or(false)
            {
                return;
            }
            if let Err(e) = window.destroy() {
                log::warn!("[TrayPanel] 轻量模式下销毁面板窗口失败: {e}");
            }
        });
    });
}

pub fn hide_panel(app: &AppHandle) {
    if let Some(window) = panel_window(app) {
        hide_window(&window);
    }
}

fn reveal(window: &WebviewWindow) {
    if !PENDING_REVEAL.swap(false, Ordering::AcqRel) {
        return;
    }
    let _ = window.show();
    let _ = window.set_focus();
}

fn host_anchor_info() -> ((f64, f64, f64, f64), Area, f64) {
    if let Ok(info) = tauri::call_host("tray_anchor_info", &json!({})) {
        let scale = info.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0).max(1.0);
        let ix = info.get("iconX").and_then(|v| v.as_f64()).unwrap_or(900.0);
        let iy = info.get("iconY").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let iw = info.get("iconW").and_then(|v| v.as_f64()).unwrap_or(24.0);
        let ih = info.get("iconH").and_then(|v| v.as_f64()).unwrap_or(24.0);
        let wx = info.get("workX").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let wy = info.get("workY").and_then(|v| v.as_f64()).unwrap_or(25.0);
        let ww = info.get("workW").and_then(|v| v.as_f64()).unwrap_or(1440.0);
        let wh = info.get("workH").and_then(|v| v.as_f64()).unwrap_or(875.0);
        return (
            (ix, iy, iw, ih),
            Area {
                left: wx,
                top: wy,
                right: wx + ww,
                bottom: wy + wh,
            },
            scale,
        );
    }
    (
        (900.0, 0.0, 24.0, 24.0),
        Area {
            left: 0.0,
            top: 25.0,
            right: 1440.0,
            bottom: 900.0,
        },
        2.0,
    )
}

fn show_at(app: &AppHandle, window: &WebviewWindow, rect_override: Option<(f64, f64, f64, f64)>) {
    let (default_icon, work, scale) = host_anchor_info();
    let icon = match rect_override {
        Some((px, py, pw, ph)) if pw > 0.0 && ph > 0.0 => (px / scale, py / scale, pw / scale, ph / scale),
        _ => default_icon,
    };

    let seq = SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    let (x, y, placement) = place(icon, work, seq, scale, PanelTexts::current());
    *ANCHOR.lock_recover() = Some(Anchor {
        x,
        y,
        scale,
        placement: placement.clone(),
    });
    PENDING_REVEAL.store(true, Ordering::Release);
    *APPLIED_FRAME.lock_recover() = None;
    let _ = window.emit_to(PANEL_LABEL, SHOW_EVENT, placement);

    let fallback = window.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(REVEAL_FALLBACK).await;
        if SEQ.load(Ordering::Acquire) == seq && PENDING_REVEAL.load(Ordering::Acquire) {
            reveal(&fallback);
        }
    });

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        crate::tray::refresh_all_usage_in_tray(&app).await;
        crate::tray::refresh_panel_provider_usage(&app).await;
    });
}

pub fn toggle(app: &AppHandle, rect: &Rect) {
    if let Some(window) = panel_window(app) {
        if window.is_visible().unwrap_or(false) {
            hide_window(&window);
            return;
        }
    }
    let just_blurred = LAST_BLUR_HIDE
        .lock_recover()
        .take()
        .is_some_and(|at| at.elapsed() < BLUR_CLICK_GRACE);
    if just_blurred {
        return;
    }
    let Some(window) = ensure_window(app) else {
        return;
    };
    let pos = rect.position.to_physical::<f64>(1.0);
    let size = rect.size.to_physical(1.0);
    let override_rect = if size.width > 0.0 && size.height > 0.0 {
        Some((pos.x, pos.y, size.width, size.height))
    } else {
        None
    };
    show_at(app, &window, override_rect);
}

pub fn show_at_cursor(app: &AppHandle) {
    let Some(window) = ensure_window(app) else {
        return;
    };
    show_at(app, &window, None);
}

fn is_panel_active(app: &AppHandle) -> bool {
    let Some(window) = panel_window(app) else {
        return false;
    };
    PENDING_REVEAL.load(Ordering::Acquire) || window.is_visible().unwrap_or(false)
}

pub fn notify_changed(app: &AppHandle) {
    if !is_panel_active(app) {
        return;
    }
    let wait = {
        let mut state = CHANGED_STATE.lock_recover();
        if state.1 {
            return;
        }
        let now = Instant::now();
        match state.0.map(|last| now.duration_since(last)) {
            Some(elapsed) if elapsed < CHANGED_THROTTLE => {
                state.1 = true;
                CHANGED_THROTTLE - elapsed
            }
            _ => {
                state.0 = Some(now);
                Duration::ZERO
            }
        }
    };
    if wait.is_zero() {
        let _ = app.emit_to(PANEL_LABEL, CHANGED_EVENT, ());
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        *CHANGED_STATE.lock_recover() = (Some(Instant::now()), false);
        if is_panel_active(&app) {
            let _ = app.emit_to(PANEL_LABEL, CHANGED_EVENT, ());
        }
    });
}

#[tauri::command]
pub async fn tray_panel_state(state: tauri::State<'_, crate::store::AppState>) -> Result<Value, String> {
    let model = crate::tray::collect_panel_model(state.inner()).map_err(|e| e.to_string())?;
    serde_json::to_value(model).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn tray_panel_placement() -> Option<PanelPlacement> {
    ANCHOR
        .lock_recover()
        .as_ref()
        .map(|anchor| anchor.placement.clone())
}

#[tauri::command]
pub fn tray_panel_layout(app: AppHandle, layout: PanelLayout) {
    let Some(window) = panel_window(&app) else {
        return;
    };
    let anchor = ANCHOR.lock_recover().clone();
    let Some(anchor) = anchor else {
        return;
    };
    if layout.seq != anchor.placement.seq {
        return;
    }

    let width = layout.width.max(MAIN_WIDTH);
    let height = layout.height.max(120.0);
    let next_frame = Frame {
        x: anchor.x - layout.offset_x,
        y: anchor.y + layout.offset_y,
        width,
        height,
    };

    let frame_changed = {
        let mut applied = APPLIED_FRAME.lock_recover();
        let changed = *applied != Some(next_frame);
        if changed {
            *applied = Some(next_frame);
        }
        changed
    };

    if frame_changed {
        let _ = window.set_size(LogicalSize::new(next_frame.width, next_frame.height));
        let _ = window.set_position(LogicalPosition::new(next_frame.x, next_frame.y));
    }

    if tauri::has_host_callback() {
        let _ = tauri::call_host(
            "tray_panel_apply",
            &json!({
                "label": PANEL_LABEL,
                "x": next_frame.x,
                "y": next_frame.y,
                "width": next_frame.width,
                "height": next_frame.height,
                "dark": layout.dark,
                "cards": layout.cards,
            }),
        );
    }

    reveal(&window);
}

#[tauri::command]
pub fn tray_panel_hide(app: AppHandle) {
    if let Some(win) = panel_window(&app) {
        hide_window(&win);
    }
}

#[tauri::command]
pub async fn tray_panel_action(app: AppHandle, id: String) {
    if id == "show_main" || id == "quit" || id == "open_website" || id.starts_with("nav:") {
        hide_panel(&app);
    }
    crate::tray::handle_tray_menu_event(&app, &id);
}

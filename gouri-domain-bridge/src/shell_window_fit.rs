//! Work-area fitting helper delegating monitor/work-area bounds to Go Gouri v0.4.0.
#![allow(dead_code)]

use tauri::{LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

pub fn fit_to_work_area(window: &WebviewWindow) {
    let Ok(info) = tauri::call_host("tray_anchor_info", &serde_json::json!({})) else {
        return;
    };
    let scale = info.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0).max(1.0);
    let work_x = info.get("workX").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let work_y = info.get("workY").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let work_w = info.get("workW").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let work_h = info.get("workH").and_then(|v| v.as_f64()).unwrap_or(0.0);
    if work_w <= 0.0 || work_h <= 0.0 {
        return;
    }

    let Ok(cur_size) = window.outer_size() else {
        return;
    };
    let Ok(cur_pos) = window.outer_position() else {
        return;
    };

    let (min_w, min_h, def_w, def_h) = window
        .app_handle()
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == window.label())
        .map(|cfg| {
            (
                (cfg.min_width.unwrap_or(0.0) * scale) as u32,
                (cfg.min_height.unwrap_or(0.0) * scale) as u32,
                (cfg.width.max(1000.0) * scale) as u32,
                (cfg.height.max(650.0) * scale) as u32,
            )
        })
        .unwrap_or((0, 0, (1000.0 * scale) as u32, (650.0 * scale) as u32));

    let avail_w = (work_w * scale).round().max(1.0) as u32;
    let avail_h = (work_h * scale).round().max(1.0) as u32;
    let wx = (work_x * scale).round() as i32;
    let wy = (work_y * scale).round() as i32;

    let fit_dim = |cur: u32, min_d: u32, def_d: u32, avail: u32| -> u32 {
        if cur < min_d.min(avail) {
            def_d.max(min_d).min(avail)
        } else {
            cur.min(avail)
        }
    };

    let new_w = fit_dim(cur_size.width, min_w, def_w, avail_w);
    let new_h = fit_dim(cur_size.height, min_h, def_h, avail_h);
    let max_x = wx.saturating_add((avail_w - new_w) as i32);
    let max_y = wy.saturating_add((avail_h - new_h) as i32);
    let new_x = cur_pos.x.clamp(wx, max_x);
    let new_y = cur_pos.y.clamp(wy, max_y);

    if new_w != cur_size.width || new_h != cur_size.height {
        let _ = window.set_size(PhysicalSize::new(new_w, new_h));
    }
    if new_x != cur_pos.x || new_y != cur_pos.y {
        let _ = window.set_position(PhysicalPosition::new(new_x, new_y));
    }
    let _ = LogicalSize::new(0.0, 0.0);
}

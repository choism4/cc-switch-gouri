use serde_json::json;
use tauri::{AppHandle, Runtime};

pub fn destroy<R: Runtime>(_app: &AppHandle<R>) {
    let _ = tauri::call_host("single_instance_destroy", &json!({}));
}

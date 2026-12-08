use serde_json::json;
use std::path::Path;
use tauri::{AppHandle, Runtime};

pub struct Opener;

impl Opener {
    pub fn open_url<U: AsRef<str>, W: AsRef<str>>(
        &self,
        url: U,
        with: Option<W>,
    ) -> Result<(), String> {
        tauri::call_host(
            "opener_open_url",
            &json!({
                "url": url.as_ref(),
                "with": with.as_ref().map(|w| w.as_ref()),
            }),
        )
        .map(|_| ())
    }

    pub fn open_path<P: AsRef<str>, W: AsRef<str>>(
        &self,
        path: P,
        with: Option<W>,
    ) -> Result<(), String> {
        tauri::call_host(
            "opener_open_path",
            &json!({
                "path": path.as_ref(),
                "with": with.as_ref().map(|w| w.as_ref()),
            }),
        )
        .map(|_| ())
    }
}

pub trait OpenerExt<R: Runtime> {
    fn opener(&self) -> Opener;
}

impl<R: Runtime> OpenerExt<R> for AppHandle<R> {
    fn opener(&self) -> Opener {
        Opener
    }
}

pub fn reveal_item_in_dir<P: AsRef<Path>>(path: P) -> Result<(), String> {
    let p = path.as_ref().to_string_lossy().to_string();
    tauri::call_host("opener_reveal", &json!({ "path": p })).map(|_| ())
}

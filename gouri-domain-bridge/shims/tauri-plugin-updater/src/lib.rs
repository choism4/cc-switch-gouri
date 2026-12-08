use serde_json::json;
use tauri::{AppHandle, Runtime};

#[derive(Debug, Clone)]
pub struct Update {
    pub rid: u64,
    pub version: String,
    pub body: Option<String>,
    pub raw_json: serde_json::Value,
}

impl Update {
    pub async fn download<C, D>(&self, mut on_chunk: C, on_finish: D) -> Result<Vec<u8>, String>
    where
        C: FnMut(usize, Option<u64>),
        D: FnOnce(),
    {
        if self.rid == 0 {
            return Err("updater download requires positive rid from check()".to_string());
        }
        let val = tauri::call_host(
            "updater_download",
            &json!({ "rid": self.rid, "version": self.version }),
        )?;
        let path = val
            .get("path")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty());
        let bytes = match path {
            Some(p) => std::fs::read(&p).map_err(|e| format!("read downloaded update {p}: {e}"))?,
            None => Vec::new(),
        };
        if !bytes.is_empty() {
            on_chunk(bytes.len(), Some(bytes.len() as u64));
        }
        on_finish();
        Ok(bytes)
    }

    pub fn install(&self, _bytes: Vec<u8>) -> Result<(), String> {
        if self.rid == 0 {
            return Err("updater install requires positive rid from check()".to_string());
        }
        tauri::call_host(
            "updater_install",
            &json!({ "rid": self.rid, "version": self.version }),
        )
        .map(|_| ())
    }

    pub async fn download_and_install<C, D>(&self, on_chunk: C, on_finish: D) -> Result<(), String>
    where
        C: FnMut(usize, Option<u64>),
        D: FnOnce(),
    {
        let bytes = self.download(on_chunk, on_finish).await?;
        self.install(bytes)
    }
}

pub struct Updater;

impl Updater {
    pub async fn check(&self) -> Result<Option<Update>, String> {
        let val = tauri::call_host("updater_check", &json!({}))?;
        if val.is_null() {
            return Ok(None);
        }
        let available = val
            .get("available")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        if !available {
            return Ok(None);
        }
        let rid = val.get("rid").and_then(|v| v.as_u64()).unwrap_or(0);
        let version = val
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if version.is_empty() || rid == 0 {
            return Ok(None);
        }
        let body = val.get("body").and_then(|v| v.as_str()).map(|s| s.to_string());
        Ok(Some(Update {
            rid,
            version,
            body,
            raw_json: val,
        }))
    }
}

pub struct UpdaterBuilder;

impl UpdaterBuilder {
    pub fn installer_arg(self, _arg: impl Into<String>) -> Self {
        self
    }

    pub fn build(self) -> Result<Updater, String> {
        Ok(Updater)
    }
}

pub trait UpdaterExt<R: Runtime> {
    fn updater_builder(&self) -> UpdaterBuilder;
    fn updater(&self) -> Result<Updater, String> {
        Ok(Updater)
    }
}

impl<R: Runtime> UpdaterExt<R> for AppHandle<R> {
    fn updater_builder(&self) -> UpdaterBuilder {
        UpdaterBuilder
    }
}

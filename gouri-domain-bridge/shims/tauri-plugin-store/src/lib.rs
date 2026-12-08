use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Runtime};

pub struct Store {
    path: PathBuf,
    data: Mutex<Map<String, Value>>,
}

impl Store {
    fn load(path: PathBuf) -> Self {
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Map<String, Value>>(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    pub fn get(&self, key: impl AsRef<str>) -> Option<Value> {
        self.data.lock().ok()?.get(key.as_ref()).cloned()
    }

    pub fn set(&self, key: impl Into<String>, value: Value) {
        if let Ok(mut g) = self.data.lock() {
            g.insert(key.into(), value);
        }
    }

    pub fn delete(&self, key: impl AsRef<str>) -> bool {
        self.data
            .lock()
            .ok()
            .and_then(|mut g| g.remove(key.as_ref()))
            .is_some()
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let g = self.data.lock().map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(&*g).map_err(|e| e.to_string())?;
        std::fs::write(&self.path, text).map_err(|e| e.to_string())
    }
}

pub struct StoreBuilder {
    path: PathBuf,
}

impl StoreBuilder {
    pub fn build(self) -> Result<Arc<Store>, String> {
        Ok(Arc::new(Store::load(self.path)))
    }
}

pub trait StoreExt<R: Runtime> {
    fn store_builder(&self, path: impl Into<PathBuf>) -> StoreBuilder;
}

impl<R: Runtime> StoreExt<R> for AppHandle<R> {
    fn store_builder(&self, path: impl Into<PathBuf>) -> StoreBuilder {
        let p = path.into();
        let resolved = if p.is_absolute() {
            p
        } else {
            self.path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("/tmp"))
                .join(p)
        };
        StoreBuilder { path: resolved }
    }
}

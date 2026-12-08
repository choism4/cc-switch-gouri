use serde_json::json;
use std::path::PathBuf;
use tauri::{AppHandle, Runtime};

#[derive(Debug, Clone)]
pub enum FilePath {
    Path(PathBuf),
}

impl FilePath {
    pub fn into_path(self) -> Result<PathBuf, String> {
        match self {
            FilePath::Path(p) => Ok(p),
        }
    }

    pub fn as_path(&self) -> Option<&std::path::Path> {
        match self {
            FilePath::Path(p) => Some(p.as_path()),
        }
    }

    pub fn simplified(self) -> Self {
        self
    }
}

impl std::fmt::Display for FilePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FilePath::Path(p) => write!(f, "{}", p.display()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileDialogBuilder {
    filters: Vec<(String, Vec<String>)>,
    file_name: Option<String>,
    directory: Option<PathBuf>,
    title: Option<String>,
}

impl FileDialogBuilder {
    pub fn add_filter<S: Into<String>>(mut self, name: S, extensions: &[&str]) -> Self {
        self.filters.push((
            name.into(),
            extensions.iter().map(|s| (*s).to_string()).collect(),
        ));
        self
    }

    pub fn set_file_name<S: Into<String>>(mut self, name: S) -> Self {
        self.file_name = Some(name.into());
        self
    }

    pub fn set_directory<P: Into<PathBuf>>(mut self, dir: P) -> Self {
        self.directory = Some(dir.into());
        self
    }

    pub fn set_title<S: Into<String>>(mut self, title: S) -> Self {
        self.title = Some(title.into());
        self
    }

    fn payload(&self) -> serde_json::Value {
        let filters: Vec<_> = self
            .filters
            .iter()
            .map(|(n, exts)| json!({ "name": n, "extensions": exts }))
            .collect();
        json!({
            "filters": filters,
            "defaultPath": self.directory.as_ref().map(|p| p.to_string_lossy().to_string()),
            "fileName": self.file_name,
            "title": self.title,
        })
    }

    pub fn blocking_save_file(self) -> Option<FilePath> {
        let res = tauri::call_host("dialog_save_file", &self.payload()).ok()?;
        res.as_str().filter(|s| !s.is_empty()).map(|s| FilePath::Path(PathBuf::from(s)))
    }

    pub fn blocking_pick_file(self) -> Option<FilePath> {
        let res = tauri::call_host("dialog_open_file", &self.payload()).ok()?;
        res.as_str().filter(|s| !s.is_empty()).map(|s| FilePath::Path(PathBuf::from(s)))
    }

    pub fn blocking_pick_folder(self) -> Option<FilePath> {
        let res = tauri::call_host("dialog_open_folder", &self.payload()).ok()?;
        res.as_str().filter(|s| !s.is_empty()).map(|s| FilePath::Path(PathBuf::from(s)))
    }
}

pub struct Dialog;

impl Dialog {
    pub fn file(&self) -> FileDialogBuilder {
        FileDialogBuilder {
            filters: Vec::new(),
            file_name: None,
            directory: None,
            title: None,
        }
    }
}

pub trait DialogExt<R: Runtime> {
    fn dialog(&self) -> Dialog;
}

impl<R: Runtime> DialogExt<R> for AppHandle<R> {
    fn dialog(&self) -> Dialog {
        Dialog
    }
}

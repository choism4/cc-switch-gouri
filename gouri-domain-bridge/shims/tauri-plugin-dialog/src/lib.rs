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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageDialogKind {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub enum MessageDialogButtons {
    Ok,
    OkCancel,
    YesNo,
    OkCustom(String),
    OkCancelCustom(String, String),
}

#[derive(Debug, Clone)]
pub struct MessageDialogBuilder {
    message: String,
    title: Option<String>,
    kind: MessageDialogKind,
    buttons: MessageDialogButtons,
}

impl MessageDialogBuilder {
    pub fn title<S: Into<String>>(mut self, title: S) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn kind(mut self, kind: MessageDialogKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn buttons(mut self, buttons: MessageDialogButtons) -> Self {
        self.buttons = buttons;
        self
    }

    pub fn blocking_show(self) -> bool {
        let kind_str = match self.kind {
            MessageDialogKind::Info => "info",
            MessageDialogKind::Warning => "warning",
            MessageDialogKind::Error => "error",
        };
        let (ok_label, cancel_label) = match &self.buttons {
            MessageDialogButtons::Ok => ("OK".to_string(), String::new()),
            MessageDialogButtons::OkCancel => ("OK".to_string(), "Cancel".to_string()),
            MessageDialogButtons::YesNo => ("Yes".to_string(), "No".to_string()),
            MessageDialogButtons::OkCustom(ok) => (ok.clone(), String::new()),
            MessageDialogButtons::OkCancelCustom(ok, cancel) => (ok.clone(), cancel.clone()),
        };
        let res = tauri::call_host(
            "dialog_message",
            &json!({
                "message": self.message,
                "title": self.title,
                "kind": kind_str,
                "okLabel": ok_label,
                "cancelLabel": cancel_label,
            }),
        );
        match res {
            Ok(v) => v.as_bool().unwrap_or(false),
            Err(_) => false,
        }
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

    pub fn message<S: Into<String>>(&self, message: S) -> MessageDialogBuilder {
        MessageDialogBuilder {
            message: message.into(),
            title: None,
            kind: MessageDialogKind::Info,
            buttons: MessageDialogButtons::Ok,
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

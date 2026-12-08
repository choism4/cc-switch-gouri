//! Pure-Rust, zero-WebView, zero-TAO, zero-WRY Tauri v2 domain shim for Gouri Rung 2 bridges.
//! Delegates all desktop shell / OS UI actions (events, channels, windows, dialogs, opener,
//! tray, updater, process) back into the Pure Go Gouri v0.3.0 host via C-ABI callbacks.
#![allow(dead_code, unused_variables, unused_imports)]

pub use gouri_tauri_macros::{command, generate_handler};

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::ops::Deref;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use base64::Engine as _;
use serde::Serialize;
use serde_json::{json, Value};

// ============================================================
// C-ABI Host Callbacks into Pure Go Gouri v0.3.0
// ============================================================

pub type EmitCallback = extern "C" fn(target: *const c_char, event: *const c_char, payload: *const c_char);
pub type HostCallback = extern "C" fn(op: *const c_char, payload: *const c_char) -> *mut c_char;
pub type HostFreeCallback = extern "C" fn(ptr: *mut c_char);

static EMIT_CB: RwLock<Option<EmitCallback>> = RwLock::new(None);
static HOST_CB: RwLock<Option<HostCallback>> = RwLock::new(None);
static HOST_FREE_CB: RwLock<Option<HostFreeCallback>> = RwLock::new(None);

pub fn set_emit_callback(cb: Option<EmitCallback>) {
    if let Ok(mut g) = EMIT_CB.write() {
        *g = cb;
    }
}

pub fn set_host_callbacks(cb: Option<HostCallback>, free_cb: Option<HostFreeCallback>) {
    if let Ok(mut g) = HOST_CB.write() {
        *g = cb;
    }
    if let Ok(mut g) = HOST_FREE_CB.write() {
        *g = free_cb;
    }
}

pub fn emit_to_host(target: &str, event: &str, payload_json: &str) {
    let cb = EMIT_CB.read().ok().and_then(|g| *g);
    if let Some(cb) = cb {
        if let (Ok(ct), Ok(ce), Ok(cp)) = (
            CString::new(target),
            CString::new(event),
            CString::new(payload_json),
        ) {
            cb(ct.as_ptr(), ce.as_ptr(), cp.as_ptr());
        }
    }
}

pub fn call_host(op: &str, payload: &Value) -> std::result::Result<Value, String> {
    let cb = HOST_CB.read().ok().and_then(|g| *g);
    let free_cb = HOST_FREE_CB.read().ok().and_then(|g| *g);
    let Some(cb) = cb else {
        return Ok(Value::Null);
    };
    let c_op = CString::new(op).map_err(|e| e.to_string())?;
    let payload_str = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
    let c_payload = CString::new(payload_str).map_err(|e| e.to_string())?;
    let raw_ptr = cb(c_op.as_ptr(), c_payload.as_ptr());
    if raw_ptr.is_null() {
        return Ok(Value::Null);
    }
    let text = unsafe { CStr::from_ptr(raw_ptr) }.to_string_lossy().into_owned();
    if let Some(free) = free_cb {
        free(raw_ptr);
    }
    let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if parsed.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        let err = parsed
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("host operation failed")
            .to_string();
        return Err(err);
    }
    Ok(parsed.get("data").cloned().unwrap_or(Value::Null))
}

// ============================================================
// Tokio Async Runtime
// ============================================================

pub mod async_runtime {
    use std::future::Future;
    use std::sync::OnceLock;

    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

    pub fn runtime() -> &'static tokio::runtime::Runtime {
        RUNTIME.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .thread_name("cc-switch-domain")
                .build()
                .expect("failed to build tokio runtime")
        })
    }

    pub fn handle() -> tokio::runtime::Handle {
        runtime().handle().clone()
    }

    pub fn spawn<F>(future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        runtime().spawn(future)
    }

    pub fn spawn_blocking<F, R>(func: F) -> tokio::task::JoinHandle<R>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        runtime().spawn_blocking(func)
    }

    pub fn block_on<F: Future>(future: F) -> F::Output {
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::block_in_place(|| runtime().block_on(future))
        } else {
            runtime().block_on(future)
        }
    }
}

// ============================================================
// Error & Runtime Marker Types
// ============================================================

#[derive(Debug, Clone)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<String> for Error {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self(e.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub trait Runtime: Send + Sync + Clone + 'static {}

#[derive(Debug, Clone, Copy, Default)]
pub struct Wry;
impl Runtime for Wry {}

// ============================================================
// Geometry, Theme, Config, ActivationPolicy
// ============================================================

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct PhysicalPosition<P> {
    pub x: P,
    pub y: P,
}

impl<P> PhysicalPosition<P> {
    pub const fn new(x: P, y: P) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct PhysicalSize<P> {
    pub width: P,
    pub height: P,
}

impl<P> PhysicalSize<P> {
    pub const fn new(width: P, height: P) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct LogicalSize<P> {
    pub width: P,
    pub height: P,
}

impl<P> LogicalSize<P> {
    pub const fn new(width: P, height: P) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Position {
    #[default]
    PhysicalDefault,
    Physical(PhysicalPosition<i32>),
    Logical(PhysicalPosition<f64>),
}

impl From<PhysicalPosition<i32>> for Position {
    fn from(p: PhysicalPosition<i32>) -> Self {
        Self::Physical(p)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Size {
    #[default]
    PhysicalDefault,
    Physical(PhysicalSize<u32>),
    Logical(LogicalSize<f64>),
}

impl From<PhysicalSize<u32>> for Size {
    fn from(s: PhysicalSize<u32>) -> Self {
        Self::Physical(s)
    }
}

impl From<LogicalSize<f64>> for Size {
    fn from(s: LogicalSize<f64>) -> Self {
        Self::Logical(s)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    pub position: Position,
    pub size: Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationPolicy {
    Regular,
    Accessory,
    Prohibited,
}

#[derive(Debug, Clone)]
pub enum WebviewUrl {
    App(PathBuf),
    External(url::Url),
}

#[derive(Debug, Clone)]
pub enum RunEvent {
    Exit,
    ExitRequested { code: Option<i32> },
    Reopen { has_visible_windows: bool },
}

pub mod utils {
    pub mod config {
        #[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
        pub struct WindowConfig {
            #[serde(default)]
            pub label: String,
            #[serde(default)]
            pub title: String,
            #[serde(default)]
            pub width: f64,
            #[serde(default)]
            pub height: f64,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub identifier: String,
    pub product_name: Option<String>,
    pub version: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            identifier: "com.ccswitch.desktop".to_string(),
            product_name: Some("CC Switch".to_string()),
            version: Some("4.0.50".to_string()),
        }
    }
}

// ============================================================
// Managed State & AppHandle
// ============================================================

struct StateEntry {
    ptr: *const (dyn Any + Send + Sync),
}

// SAFETY: Managed state is Send + Sync and never freed for the lifetime of the AppHandle.
unsafe impl Send for StateEntry {}
unsafe impl Sync for StateEntry {}

pub struct State<'r, T: Send + Sync + 'static>(&'r T);

impl<'r, T: Send + Sync + 'static> State<'r, T> {
    pub fn inner(&self) -> &'r T {
        self.0
    }
}

impl<T: Send + Sync + 'static> Deref for State<'_, T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        self.0
    }
}

impl<T: Send + Sync + 'static> Clone for State<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + Sync + 'static> Copy for State<'_, T> {}

struct AppInner {
    config: AppConfig,
    states: RwLock<HashMap<TypeId, StateEntry>>,
    listeners: Mutex<HashMap<String, Vec<Arc<dyn Fn(&str) + Send + Sync>>>>,
}

pub struct AppHandle<R: Runtime = Wry> {
    inner: Arc<AppInner>,
    _marker: PhantomData<R>,
}

impl<R: Runtime> Clone for AppHandle<R> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            _marker: PhantomData,
        }
    }
}

impl<R: Runtime> fmt::Debug for AppHandle<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppHandle")
            .field("identifier", &self.inner.config.identifier)
            .finish()
    }
}

impl AppHandle<Wry> {
    pub fn new(config: AppConfig) -> Self {
        Self {
            inner: Arc::new(AppInner {
                config,
                states: RwLock::new(HashMap::new()),
                listeners: Mutex::new(HashMap::new()),
            }),
            _marker: PhantomData,
        }
    }
}

impl<R: Runtime> AppHandle<R> {
    pub fn config(&self) -> &AppConfig {
        &self.inner.config
    }

    pub fn path(&self) -> PathResolver {
        PathResolver {
            identifier: self.inner.config.identifier.clone(),
        }
    }

    pub fn exit(&self, code: i32) {
        let _ = call_host("process_exit", &json!({ "code": code }));
    }

    pub fn restart(&self) -> ! {
        let _ = call_host("process_restart", &json!({}));
        std::process::exit(0);
    }

    pub fn set_activation_policy(&self, policy: ActivationPolicy) -> Result<()> {
        let policy_str = match policy {
            ActivationPolicy::Regular => "regular",
            ActivationPolicy::Accessory => "accessory",
            ActivationPolicy::Prohibited => "prohibited",
        };
        let _ = call_host("set_activation_policy", &json!({ "policy": policy_str }));
        Ok(())
    }

    pub fn tray_by_id(&self, id: &str) -> Option<tray::TrayIcon<R>> {
        Some(tray::TrayIcon {
            id: id.to_string(),
            _marker: PhantomData,
        })
    }

    pub fn run_on_main_thread<F: FnOnce() + Send + 'static>(&self, f: F) -> Result<()> {
        f();
        Ok(())
    }
}

pub trait Manager<R: Runtime = Wry> {
    fn app_handle(&self) -> &AppHandle<R>;

    fn manage<T: Send + Sync + 'static>(&self, state: T) -> bool {
        let tid = TypeId::of::<T>();
        let mut map = self.app_handle().inner.states.write().unwrap();
        if map.contains_key(&tid) {
            return false;
        }
        let boxed: Box<dyn Any + Send + Sync> = Box::new(state);
        let ptr = Box::into_raw(boxed);
        map.insert(tid, StateEntry { ptr });
        true
    }

    fn try_state<T: Send + Sync + 'static>(&self) -> Option<State<'_, T>> {
        let tid = TypeId::of::<T>();
        let map = self.app_handle().inner.states.read().ok()?;
        let entry = map.get(&tid)?;
        // SAFETY: Entry was created with Box::into_raw(Box::new(state)) of type T and never freed.
        let any_ref: &(dyn Any + Send + Sync) = unsafe { &*entry.ptr };
        let typed_ref: &T = any_ref.downcast_ref::<T>()?;
        // Extend lifetime to &self via pointer cast (valid for lifetime of AppInner).
        let ptr_t: *const T = typed_ref;
        Some(State(unsafe { &*ptr_t }))
    }

    fn state<T: Send + Sync + 'static>(&self) -> State<'_, T> {
        self.try_state::<T>()
            .unwrap_or_else(|| panic!("state not managed for {}", std::any::type_name::<T>()))
    }

    fn get_webview_window(&self, label: &str) -> Option<WebviewWindow<R>> {
        Some(WebviewWindow {
            label: label.to_string(),
            app: self.app_handle().clone(),
        })
    }

    fn webview_windows(&self) -> HashMap<String, WebviewWindow<R>> {
        let mut m = HashMap::new();
        m.insert(
            "main".to_string(),
            WebviewWindow {
                label: "main".to_string(),
                app: self.app_handle().clone(),
            },
        );
        m
    }

    fn path(&self) -> PathResolver {
        self.app_handle().path()
    }
}

impl<R: Runtime> Manager<R> for AppHandle<R> {
    fn app_handle(&self) -> &AppHandle<R> {
        self
    }
}

pub trait Emitter<R: Runtime = Wry> {
    fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<()>;
    fn emit_to<S: Serialize + Clone>(&self, target: impl Into<String>, event: &str, payload: S) -> Result<()>;
}

impl<R: Runtime> Emitter<R> for AppHandle<R> {
    fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<()> {
        let json_str = serde_json::to_string(&payload).unwrap_or_else(|_| "null".to_string());
        emit_to_host("*", event, &json_str);
        Ok(())
    }

    fn emit_to<S: Serialize + Clone>(&self, target: impl Into<String>, event: &str, payload: S) -> Result<()> {
        let json_str = serde_json::to_string(&payload).unwrap_or_else(|_| "null".to_string());
        emit_to_host(&target.into(), event, &json_str);
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Event {
    payload: String,
}

impl Event {
    pub fn payload(&self) -> &str {
        &self.payload
    }
}

pub trait Listener<R: Runtime = Wry> {
    fn listen<F: Fn(Event) + Send + Sync + 'static>(&self, event: impl Into<String>, handler: F) -> u32;
}

impl<R: Runtime> Listener<R> for AppHandle<R> {
    fn listen<F: Fn(Event) + Send + Sync + 'static>(&self, event: impl Into<String>, handler: F) -> u32 {
        if let Ok(mut map) = self.inner.listeners.lock() {
            map.entry(event.into()).or_default().push(Arc::new(move |p| {
                handler(Event {
                    payload: p.to_string(),
                })
            }));
        }
        1
    }
}

// ============================================================
// Window & WebviewWindow (delegates to Pure Go Gouri v0.3.0)
// ============================================================

pub struct WebviewWindow<R: Runtime = Wry> {
    label: String,
    app: AppHandle<R>,
}

pub type Window<R = Wry> = WebviewWindow<R>;

impl<R: Runtime> Clone for WebviewWindow<R> {
    fn clone(&self) -> Self {
        Self {
            label: self.label.clone(),
            app: self.app.clone(),
        }
    }
}

impl<R: Runtime> Manager<R> for WebviewWindow<R> {
    fn app_handle(&self) -> &AppHandle<R> {
        &self.app
    }
}

impl<R: Runtime> Emitter<R> for WebviewWindow<R> {
    fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<()> {
        let json_str = serde_json::to_string(&payload).unwrap_or_else(|_| "null".to_string());
        emit_to_host(&self.label, event, &json_str);
        Ok(())
    }

    fn emit_to<S: Serialize + Clone>(&self, target: impl Into<String>, event: &str, payload: S) -> Result<()> {
        let json_str = serde_json::to_string(&payload).unwrap_or_else(|_| "null".to_string());
        emit_to_host(&target.into(), event, &json_str);
        Ok(())
    }
}

impl<R: Runtime> WebviewWindow<R> {
    pub fn new(label: impl Into<String>, app: AppHandle<R>) -> Self {
        Self {
            label: label.into(),
            app,
        }
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn show(&self) -> Result<()> {
        emit_to_host("*", "__gouri_window_op", &json!({"op":"show","label":self.label}).to_string());
        Ok(())
    }

    pub fn hide(&self) -> Result<()> {
        emit_to_host("*", "__gouri_window_op", &json!({"op":"hide","label":self.label}).to_string());
        Ok(())
    }

    pub fn close(&self) -> Result<()> {
        emit_to_host("*", "__gouri_window_op", &json!({"op":"close","label":self.label}).to_string());
        Ok(())
    }

    pub fn destroy(&self) -> Result<()> {
        self.close()
    }

    pub fn set_focus(&self) -> Result<()> {
        emit_to_host("*", "__gouri_window_op", &json!({"op":"focus","label":self.label}).to_string());
        Ok(())
    }

    pub fn unminimize(&self) -> Result<()> {
        emit_to_host("*", "__gouri_window_op", &json!({"op":"unminimize","label":self.label}).to_string());
        Ok(())
    }

    pub fn is_visible(&self) -> Result<bool> {
        Ok(true)
    }

    pub fn is_minimized(&self) -> Result<bool> {
        Ok(false)
    }

    pub fn set_theme(&self, theme: Option<Theme>) -> Result<()> {
        let t = match theme {
            Some(Theme::Dark) => "dark",
            Some(Theme::Light) => "light",
            None => "system",
        };
        emit_to_host("*", "__gouri_window_op", &json!({"op":"set_theme","label":self.label,"theme":t}).to_string());
        Ok(())
    }

    pub fn set_decorations(&self, decorations: bool) -> Result<()> {
        emit_to_host("*", "__gouri_window_op", &json!({"op":"set_decorations","label":self.label,"decorations":decorations}).to_string());
        Ok(())
    }

    pub fn set_skip_taskbar(&self, _skip: bool) -> Result<()> {
        Ok(())
    }

    pub fn set_size(&self, _size: impl Into<Size>) -> Result<()> {
        Ok(())
    }

    pub fn set_position(&self, _pos: impl Into<Position>) -> Result<()> {
        Ok(())
    }

    pub fn scale_factor(&self) -> Result<f64> {
        Ok(2.0)
    }

    pub fn outer_size(&self) -> Result<PhysicalSize<u32>> {
        Ok(PhysicalSize::new(2000, 1300))
    }

    pub fn outer_position(&self) -> Result<PhysicalPosition<i32>> {
        Ok(PhysicalPosition::new(100, 100))
    }

    pub fn set_title(&self, title: &str) -> Result<()> {
        emit_to_host("*", "__gouri_window_op", &json!({"op":"set_title","label":self.label,"title":title}).to_string());
        Ok(())
    }
}

pub struct WebviewWindowBuilder<'a, R: Runtime = Wry> {
    app: &'a AppHandle<R>,
    label: String,
}

impl<'a, R: Runtime> WebviewWindowBuilder<'a, R> {
    pub fn new(app: &'a AppHandle<R>, label: impl Into<String>, _url: WebviewUrl) -> Self {
        Self {
            app,
            label: label.into(),
        }
    }

    pub fn from_config(app: &'a AppHandle<R>, cfg: &utils::config::WindowConfig) -> Result<Self> {
        Ok(Self {
            app,
            label: if cfg.label.is_empty() { "main".to_string() } else { cfg.label.clone() },
        })
    }

    pub fn title(self, _t: impl Into<String>) -> Self { self }
    pub fn inner_size(self, _w: f64, _h: f64) -> Self { self }
    pub fn min_inner_size(self, _w: f64, _h: f64) -> Self { self }
    pub fn visible(self, _v: bool) -> Self { self }
    pub fn resizable(self, _r: bool) -> Self { self }
    pub fn decorations(self, _d: bool) -> Self { self }
    pub fn transparent(self, _t: bool) -> Self { self }
    pub fn always_on_top(self, _a: bool) -> Self { self }
    pub fn skip_taskbar(self, _s: bool) -> Self { self }
    pub fn shadow(self, _s: bool) -> Self { self }
    pub fn focused(self, _f: bool) -> Self { self }
    pub fn build(self) -> Result<WebviewWindow<R>> {
        Ok(WebviewWindow::new(self.label, self.app.clone()))
    }
}

// ============================================================
// PathResolver (strictly honors $HOME for privacy isolation)
// ============================================================

pub struct PathResolver {
    identifier: String,
}

impl PathResolver {
    fn home() -> PathBuf {
        if let Some(h) = std::env::var_os("HOME") {
            if !h.is_empty() {
                return PathBuf::from(h);
            }
        }
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"))
    }

    pub fn home_dir(&self) -> Result<PathBuf> {
        Ok(Self::home())
    }

    pub fn app_config_dir(&self) -> Result<PathBuf> {
        Ok(Self::home().join("Library/Application Support").join(&self.identifier))
    }

    pub fn app_data_dir(&self) -> Result<PathBuf> {
        self.app_config_dir()
    }

    pub fn app_cache_dir(&self) -> Result<PathBuf> {
        Ok(Self::home().join("Library/Caches").join(&self.identifier))
    }

    pub fn app_log_dir(&self) -> Result<PathBuf> {
        Ok(Self::home().join("Library/Logs").join(&self.identifier))
    }

    pub fn data_dir(&self) -> Result<PathBuf> {
        Ok(Self::home().join("Library/Application Support"))
    }

    pub fn config_dir(&self) -> Result<PathBuf> {
        Ok(Self::home().join("Library/Application Support"))
    }
}

// ============================================================
// IPC: Channel, Response, InvokeResponseBody, IpcResponse, InvokeError
// ============================================================

pub mod ipc {
    use super::*;

    #[derive(Debug, Clone)]
    pub struct InvokeError(pub Value);

    impl<T: fmt::Display> From<T> for InvokeError {
        fn from(value: T) -> Self {
            Self(Value::String(value.to_string()))
        }
    }

    #[derive(Debug, Clone)]
    pub enum InvokeResponseBody {
        Json(String),
        Raw(Vec<u8>),
    }

    #[derive(Debug, Clone)]
    pub struct Response(InvokeResponseBody);

    impl Response {
        pub fn new(body: impl Into<InvokeResponseBody>) -> Self {
            Self(body.into())
        }

        pub fn body(&self) -> &InvokeResponseBody {
            &self.0
        }
    }

    impl From<Vec<u8>> for InvokeResponseBody {
        fn from(v: Vec<u8>) -> Self {
            Self::Raw(v)
        }
    }

    impl From<String> for InvokeResponseBody {
        fn from(s: String) -> Self {
            Self::Json(s)
        }
    }

    impl From<InvokeResponseBody> for Response {
        fn from(b: InvokeResponseBody) -> Self {
            Self(b)
        }
    }

    pub trait IpcResponse {
        fn body(self) -> Result<InvokeResponseBody>;
    }

    impl<T: Serialize> IpcResponse for T {
        fn body(self) -> Result<InvokeResponseBody> {
            let s = serde_json::to_string(&self).map_err(|e| Error(e.to_string()))?;
            Ok(InvokeResponseBody::Json(s))
        }
    }

    pub struct Channel<T = InvokeResponseBody> {
        id: u64,
        app: Option<AppHandle<Wry>>,
        on_event: Option<Arc<dyn Fn(InvokeResponseBody) -> Result<()> + Send + Sync>>,
        _marker: PhantomData<fn(T)>,
    }

    impl<T> Clone for Channel<T> {
        fn clone(&self) -> Self {
            Self {
                id: self.id,
                app: self.app.clone(),
                on_event: self.on_event.clone(),
                _marker: PhantomData,
            }
        }
    }

    impl<T> Channel<T> {
        pub fn new<F>(on_event: F) -> Self
        where
            F: Fn(InvokeResponseBody) -> Result<()> + Send + Sync + 'static,
        {
            Self {
                id: 0,
                app: None,
                on_event: Some(Arc::new(on_event)),
                _marker: PhantomData,
            }
        }

        pub fn from_id(id: u64, app: AppHandle<Wry>) -> Self {
            Self {
                id,
                app: Some(app),
                on_event: None,
                _marker: PhantomData,
            }
        }

        pub fn id(&self) -> u64 {
            self.id
        }
    }

    impl Channel<InvokeResponseBody> {
        pub fn send(&self, data: InvokeResponseBody) -> Result<()> {
            if let Some(cb) = &self.on_event {
                return cb(data);
            }
            let val = internal::body_to_value(&data)?;
            emit_to_host(
                "*",
                "__gouri_channel",
                &json!({ "id": self.id, "data": val }).to_string(),
            );
            Ok(())
        }
    }

    impl<T: Serialize> Channel<T> {
        pub fn send(&self, data: T) -> Result<()> {
            let val = serde_json::to_value(&data).map_err(|e| Error(e.to_string()))?;
            if let Some(cb) = &self.on_event {
                return cb(InvokeResponseBody::Json(val.to_string()));
            }
            emit_to_host(
                "*",
                "__gouri_channel",
                &json!({ "id": self.id, "data": val }).to_string(),
            );
            Ok(())
        }
    }
}

// ============================================================
// Minimal Image / Menu / Tray Shim Types (UI handled by Go Gouri)
// ============================================================

pub mod image {
    #[derive(Debug, Clone)]
    pub struct Image<'a> {
        pub rgba: std::borrow::Cow<'a, [u8]>,
        pub width: u32,
        pub height: u32,
    }

    impl<'a> Image<'a> {
        pub fn new(rgba: &'a [u8], width: u32, height: u32) -> Self {
            Self {
                rgba: std::borrow::Cow::Borrowed(rgba),
                width,
                height,
            }
        }

        pub fn new_owned(rgba: Vec<u8>, width: u32, height: u32) -> Image<'static> {
            Image {
                rgba: std::borrow::Cow::Owned(rgba),
                width,
                height,
            }
        }

        pub fn from_bytes(_bytes: &[u8]) -> super::Result<Image<'static>> {
            Ok(Image::new_owned(Vec::new(), 0, 0))
        }
    }
}

pub mod menu {
    use super::{Result, Runtime, Wry};
    use std::marker::PhantomData;

    #[derive(Debug, Clone, Default)]
    pub struct MenuId(pub String);

    pub trait ContextMenu {}

    #[derive(Debug, Clone)]
    pub struct Menu<R: Runtime = Wry>(PhantomData<R>);
    impl<R: Runtime> ContextMenu for Menu<R> {}

    impl<R: Runtime> Menu<R> {
        pub fn new(_app: &super::AppHandle<R>) -> Result<Self> {
            Ok(Self(PhantomData))
        }
        pub fn with_items(_app: &super::AppHandle<R>, _items: &[&dyn IsMenuItem<R>]) -> Result<Self> {
            Ok(Self(PhantomData))
        }
    }

    pub trait IsMenuItem<R: Runtime = Wry> {}

    #[derive(Debug, Clone)]
    pub struct MenuItem<R: Runtime = Wry>(PhantomData<R>);
    impl<R: Runtime> IsMenuItem<R> for MenuItem<R> {}

    #[derive(Debug, Clone)]
    pub struct CheckMenuItem<R: Runtime = Wry>(PhantomData<R>);
    impl<R: Runtime> IsMenuItem<R> for CheckMenuItem<R> {}

    #[derive(Debug, Clone)]
    pub struct PredefinedMenuItem<R: Runtime = Wry>(PhantomData<R>);
    impl<R: Runtime> IsMenuItem<R> for PredefinedMenuItem<R> {}

    #[derive(Debug, Clone)]
    pub struct Submenu<R: Runtime = Wry>(PhantomData<R>);
    impl<R: Runtime> IsMenuItem<R> for Submenu<R> {}
}

pub mod tray {
    use super::{image::Image, menu::ContextMenu, Result, Runtime, Wry};
    use std::marker::PhantomData;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MouseButton {
        Left,
        Right,
        Middle,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MouseButtonState {
        Up,
        Down,
    }

    #[derive(Debug, Clone)]
    pub enum TrayIconEvent {
        Click {
            button: MouseButton,
            button_state: MouseButtonState,
        },
        Other,
    }

    #[derive(Debug, Clone)]
    pub struct TrayIcon<R: Runtime = Wry> {
        pub id: String,
        pub _marker: PhantomData<R>,
    }

    impl<R: Runtime> TrayIcon<R> {
        pub fn set_menu<M: ContextMenu>(&self, _menu: Option<M>) -> Result<()> {
            Ok(())
        }
        pub fn set_icon(&self, _icon: Option<Image<'_>>) -> Result<()> {
            Ok(())
        }
        pub fn set_tooltip(&self, _tooltip: Option<&str>) -> Result<()> {
            Ok(())
        }
        pub fn set_show_menu_on_left_click(&self, _enable: bool) -> Result<()> {
            Ok(())
        }
    }
}

// ============================================================
// Command Registry & Internal Macro Helpers
// ============================================================

pub type BoxFutureResult = Pin<Box<dyn Future<Output = std::result::Result<Value, String>> + Send>>;
pub type DispatchFn = fn(AppHandle<Wry>, Window<Wry>, &str, Value) -> Option<BoxFutureResult>;

pub struct CommandRegistry {
    names: &'static [&'static str],
    dispatch: DispatchFn,
}

impl CommandRegistry {
    pub const fn new(names: &'static [&'static str], dispatch: DispatchFn) -> Self {
        Self { names, dispatch }
    }

    pub fn list_commands(&self) -> &'static [&'static str] {
        self.names
    }

    pub fn dispatch(
        &self,
        app: AppHandle<Wry>,
        window: Window<Wry>,
        cmd: &str,
        args: Value,
    ) -> Option<BoxFutureResult> {
        (self.dispatch)(app, window, cmd, args)
    }
}

pub mod internal {
    use super::*;

    pub fn parse_channel_id(raw: Option<&Value>) -> Option<u64> {
        let v = raw?;
        if let Some(n) = v.as_u64() {
            return Some(n);
        }
        if let Some(s) = v.as_str() {
            if let Some(rest) = s.strip_prefix("__CHANNEL__:") {
                return rest.parse::<u64>().ok();
            }
            return s.parse::<u64>().ok();
        }
        if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
            return Some(id);
        }
        None
    }

    pub fn body_to_value(body: &ipc::InvokeResponseBody) -> Result<Value> {
        match body {
            ipc::InvokeResponseBody::Json(s) => {
                serde_json::from_str(s).map_err(|e| Error(e.to_string()))
            }
            ipc::InvokeResponseBody::Raw(bytes) => {
                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                Ok(json!({ "__gouri_binary_b64__": b64 }))
            }
        }
    }

    pub fn format_cmd_error<E: Serialize>(err: E) -> String {
        match serde_json::to_value(&err) {
            Ok(Value::String(s)) => s,
            Ok(v) => v.to_string(),
            Err(e) => e.to_string(),
        }
    }

    pub struct RespTag<T>(pub T);

    impl RespTag<ipc::InvokeResponseBody> {
        pub fn into_gouri_value(&self) -> std::result::Result<Value, String> {
            body_to_value(&self.0).map_err(|e| e.to_string())
        }
    }

    impl RespTag<ipc::Response> {
        pub fn into_gouri_value(&self) -> std::result::Result<Value, String> {
            body_to_value(self.0.body()).map_err(|e| e.to_string())
        }
    }

    pub trait IntoGouriValueFallback {
        fn into_gouri_value(&self) -> std::result::Result<Value, String>;
    }

    impl<T: Serialize> IntoGouriValueFallback for &RespTag<T> {
        fn into_gouri_value(&self) -> std::result::Result<Value, String> {
            serde_json::to_value(&self.0).map_err(|e| e.to_string())
        }
    }
}

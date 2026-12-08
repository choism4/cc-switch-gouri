//! Pure-Rust, zero-WebView, zero-TAO, zero-WRY Tauri v2 domain shim for Gouri Rung 2 bridges.
//! Delegates all desktop shell / OS UI actions (events, channels, windows, dialogs, opener,
//! tray, updater, process, main-thread dispatch) back into the Pure Go Gouri v0.4.0 host via C-ABI callbacks.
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
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use base64::Engine as _;
use serde::Serialize;
use serde_json::{json, Value};

// ============================================================
// C-ABI Host Callbacks into Pure Go Gouri v0.4.0
// ============================================================

pub type EmitCallback =
    extern "C" fn(target: *const c_char, event: *const c_char, payload: *const c_char);
pub type HostCallback = extern "C" fn(op: *const c_char, payload: *const c_char) -> *mut c_char;
pub type HostFreeCallback = extern "C" fn(ptr: *mut c_char);

static EMIT_CB: RwLock<Option<EmitCallback>> = RwLock::new(None);
static HOST_CB: RwLock<Option<HostCallback>> = RwLock::new(None);
static HOST_FREE_CB: RwLock<Option<HostFreeCallback>> = RwLock::new(None);

static NEXT_MAIN_TASK_ID: AtomicU64 = AtomicU64::new(1);
static MAIN_TASKS: OnceLock<Mutex<HashMap<u64, Box<dyn FnOnce() + Send>>>> = OnceLock::new();

fn main_tasks() -> &'static Mutex<HashMap<u64, Box<dyn FnOnce() + Send>>> {
    MAIN_TASKS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn execute_main_task(task_id: u64) -> bool {
    let task = main_tasks()
        .lock()
        .ok()
        .and_then(|mut map| map.remove(&task_id));
    if let Some(f) = task {
        f();
        true
    } else {
        false
    }
}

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

pub fn has_host_callback() -> bool {
    HOST_CB.read().ok().and_then(|g| *g).is_some()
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
        return Err(format!("host callback not registered for op {op:?}"));
    };
    let c_op = CString::new(op).map_err(|e| e.to_string())?;
    let payload_str = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
    let c_payload = CString::new(payload_str).map_err(|e| e.to_string())?;
    let raw_ptr = cb(c_op.as_ptr(), c_payload.as_ptr());
    if raw_ptr.is_null() {
        return Ok(Value::Null);
    }
    let text = unsafe { CStr::from_ptr(raw_ptr) }
        .to_string_lossy()
        .into_owned();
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

pub const RESTART_EXIT_CODE: i32 = 42;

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
pub struct LogicalPosition<P> {
    pub x: P,
    pub y: P,
}

impl<P> LogicalPosition<P> {
    pub const fn new(x: P, y: P) -> Self {
        Self { x, y }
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
    Logical(LogicalPosition<f64>),
}

impl Position {
    pub fn to_physical<P: From<i32> + Copy>(&self, scale: f64) -> PhysicalPosition<f64> {
        match *self {
            Position::PhysicalDefault => PhysicalPosition::new(0.0, 0.0),
            Position::Physical(p) => PhysicalPosition::new(p.x as f64, p.y as f64),
            Position::Logical(p) => PhysicalPosition::new(p.x * scale, p.y * scale),
        }
    }
}

impl From<PhysicalPosition<i32>> for Position {
    fn from(p: PhysicalPosition<i32>) -> Self {
        Self::Physical(p)
    }
}

impl From<LogicalPosition<f64>> for Position {
    fn from(p: LogicalPosition<f64>) -> Self {
        Self::Logical(p)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Size {
    #[default]
    PhysicalDefault,
    Physical(PhysicalSize<u32>),
    Logical(LogicalSize<f64>),
}

impl Size {
    pub fn to_physical(&self, scale: f64) -> PhysicalSize<f64> {
        match *self {
            Size::PhysicalDefault => PhysicalSize::new(0.0, 0.0),
            Size::Physical(s) => PhysicalSize::new(s.width as f64, s.height as f64),
            Size::Logical(s) => PhysicalSize::new(s.width * scale, s.height * scale),
        }
    }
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

impl WebviewUrl {
    fn as_url_string(&self) -> String {
        match self {
            WebviewUrl::App(p) => p.to_string_lossy().to_string(),
            WebviewUrl::External(u) => u.to_string(),
        }
    }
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
        #[serde(rename_all = "camelCase")]
        pub struct WindowConfig {
            #[serde(default)]
            pub label: String,
            #[serde(default)]
            pub title: String,
            #[serde(default)]
            pub width: f64,
            #[serde(default)]
            pub height: f64,
            #[serde(default)]
            pub min_width: Option<f64>,
            #[serde(default)]
            pub min_height: Option<f64>,
            #[serde(default)]
            pub resizable: bool,
            #[serde(default)]
            pub visible: bool,
            #[serde(default)]
            pub center: bool,
            #[serde(default)]
            pub url: Option<String>,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AppWindowConfig {
    pub windows: Vec<utils::config::WindowConfig>,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub identifier: String,
    pub product_name: Option<String>,
    pub version: Option<String>,
    pub app: AppWindowConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            identifier: "com.ccswitch.desktop".to_string(),
            product_name: Some("CC Switch".to_string()),
            version: Some("4.0.50".to_string()),
            app: AppWindowConfig {
                windows: vec![utils::config::WindowConfig {
                    label: "main".to_string(),
                    title: "CC Switch".to_string(),
                    width: 1000.0,
                    height: 650.0,
                    min_width: Some(900.0),
                    min_height: Some(600.0),
                    resizable: true,
                    visible: false,
                    center: true,
                    url: None,
                }],
            },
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
    default_icon: OnceLock<Option<image::Image<'static>>>,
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
                default_icon: OnceLock::new(),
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

    pub fn default_window_icon(&self) -> Option<&image::Image<'static>> {
        self.inner
            .default_icon
            .get_or_init(|| {
                const ICON_PNG: &[u8] = include_bytes!("../../../../src-tauri/icons/32x32.png");
                image::Image::from_bytes(ICON_PNG).ok()
            })
            .as_ref()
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
        call_host("set_activation_policy", &json!({ "policy": policy_str })).map_err(Error)?;
        Ok(())
    }

    pub fn set_dock_visibility(&self, visible: bool) -> Result<()> {
        if has_host_callback() {
            call_host("set_dock_visibility", &json!({ "visible": visible })).map_err(Error)?;
        }
        Ok(())
    }

    pub fn tray_by_id(&self, id: &str) -> Option<tray::TrayIcon<R>> {
        Some(tray::TrayIcon {
            id: id.to_string(),
            app: self.clone(),
        })
    }

    pub fn run_on_main_thread<F: FnOnce() + Send + 'static>(&self, f: F) -> Result<()> {
        if !has_host_callback() {
            f();
            return Ok(());
        }
        let task_id = NEXT_MAIN_TASK_ID.fetch_add(1, Ordering::Relaxed);
        {
            let mut map = main_tasks()
                .lock()
                .map_err(|_| Error("main task lock poisoned".to_string()))?;
            map.insert(task_id, Box::new(f));
        }
        if let Err(err) = call_host("run_on_main_thread", &json!({ "taskId": task_id })) {
            if let Ok(mut map) = main_tasks().lock() {
                if let Some(unrun) = map.remove(&task_id) {
                    drop(map);
                    unrun();
                    return Ok(());
                }
            }
            return Err(Error(err));
        }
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
        let ptr_t: *const T = typed_ref;
        Some(State(unsafe { &*ptr_t }))
    }

    fn state<T: Send + Sync + 'static>(&self) -> State<'_, T> {
        self.try_state::<T>()
            .unwrap_or_else(|| panic!("state not managed for {}", std::any::type_name::<T>()))
    }

    fn get_webview_window(&self, label: &str) -> Option<WebviewWindow<R>> {
        if has_host_callback() {
            match call_host("window_exists", &json!({ "label": label })) {
                Ok(val) if val.as_bool() == Some(true) => {}
                Ok(_) => return None,
                Err(_) => return None,
            }
        }
        Some(WebviewWindow {
            label: label.to_string(),
            app: self.app_handle().clone(),
        })
    }

    fn webview_windows(&self) -> HashMap<String, WebviewWindow<R>> {
        let mut m = HashMap::new();
        if has_host_callback() {
            if let Ok(val) = call_host("window_list", &json!({})) {
                if let Some(arr) = val.as_array() {
                    for item in arr {
                        if let Some(label) = item.as_str() {
                            m.insert(
                                label.to_string(),
                                WebviewWindow {
                                    label: label.to_string(),
                                    app: self.app_handle().clone(),
                                },
                            );
                        }
                    }
                    return m;
                }
            }
        }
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
    fn emit_to<S: Serialize + Clone>(
        &self,
        target: impl Into<String>,
        event: &str,
        payload: S,
    ) -> Result<()>;
}

impl<R: Runtime> Emitter<R> for AppHandle<R> {
    fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) -> Result<()> {
        let json_str = serde_json::to_string(&payload).unwrap_or_else(|_| "null".to_string());
        emit_to_host("*", event, &json_str);
        Ok(())
    }

    fn emit_to<S: Serialize + Clone>(
        &self,
        target: impl Into<String>,
        event: &str,
        payload: S,
    ) -> Result<()> {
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
    fn listen<F: Fn(Event) + Send + Sync + 'static>(
        &self,
        event: impl Into<String>,
        handler: F,
    ) -> u32;
}

impl<R: Runtime> Listener<R> for AppHandle<R> {
    fn listen<F: Fn(Event) + Send + Sync + 'static>(
        &self,
        event: impl Into<String>,
        handler: F,
    ) -> u32 {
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
// Window & WebviewWindow (delegates to Pure Go Gouri v0.4.0)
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

    fn emit_to<S: Serialize + Clone>(
        &self,
        target: impl Into<String>,
        event: &str,
        payload: S,
    ) -> Result<()> {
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

    pub fn run_on_main_thread<F: FnOnce() + Send + 'static>(&self, f: F) -> Result<()> {
        self.app.run_on_main_thread(f)
    }

    pub fn show(&self) -> Result<()> {
        if has_host_callback() {
            call_host("window_show", &json!({ "label": self.label })).map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"show","label":self.label}).to_string(),
            );
        }
        Ok(())
    }

    pub fn hide(&self) -> Result<()> {
        if has_host_callback() {
            call_host("window_hide", &json!({ "label": self.label })).map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"hide","label":self.label}).to_string(),
            );
        }
        Ok(())
    }

    pub fn close(&self) -> Result<()> {
        if has_host_callback() {
            call_host("window_close", &json!({ "label": self.label })).map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"close","label":self.label}).to_string(),
            );
        }
        Ok(())
    }

    pub fn destroy(&self) -> Result<()> {
        if has_host_callback() {
            call_host("window_destroy", &json!({ "label": self.label })).map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"destroy","label":self.label}).to_string(),
            );
        }
        Ok(())
    }

    pub fn set_focus(&self) -> Result<()> {
        if has_host_callback() {
            call_host("window_set_focus", &json!({ "label": self.label })).map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"focus","label":self.label}).to_string(),
            );
        }
        Ok(())
    }

    pub fn unminimize(&self) -> Result<()> {
        if has_host_callback() {
            call_host("window_unminimize", &json!({ "label": self.label })).map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"unminimize","label":self.label}).to_string(),
            );
        }
        Ok(())
    }

    pub fn is_visible(&self) -> Result<bool> {
        let val = call_host("window_is_visible", &json!({ "label": self.label })).map_err(Error)?;
        val.as_bool()
            .ok_or_else(|| Error("window_is_visible returned non-bool".to_string()))
    }

    pub fn is_minimized(&self) -> Result<bool> {
        let val =
            call_host("window_is_minimized", &json!({ "label": self.label })).map_err(Error)?;
        val.as_bool()
            .ok_or_else(|| Error("window_is_minimized returned non-bool".to_string()))
    }

    pub fn is_fullscreen(&self) -> Result<bool> {
        let val =
            call_host("window_is_fullscreen", &json!({ "label": self.label })).map_err(Error)?;
        val.as_bool()
            .ok_or_else(|| Error("window_is_fullscreen returned non-bool".to_string()))
    }

    pub fn set_fullscreen(&self, fullscreen: bool) -> Result<()> {
        call_host(
            "window_set_fullscreen",
            &json!({ "label": self.label, "fullscreen": fullscreen }),
        )
        .map_err(Error)?;
        Ok(())
    }

    pub fn set_theme(&self, theme: Option<Theme>) -> Result<()> {
        let t = match theme {
            Some(Theme::Dark) => "dark",
            Some(Theme::Light) => "light",
            None => "system",
        };
        if has_host_callback() {
            call_host("window_set_theme", &json!({ "label": self.label, "theme": t }))
                .map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"set_theme","label":self.label,"theme":t}).to_string(),
            );
        }
        Ok(())
    }

    pub fn set_decorations(&self, decorations: bool) -> Result<()> {
        if has_host_callback() {
            call_host(
                "window_set_decorations",
                &json!({ "label": self.label, "decorations": decorations }),
            )
            .map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"set_decorations","label":self.label,"decorations":decorations})
                    .to_string(),
            );
        }
        Ok(())
    }

    pub fn set_skip_taskbar(&self, skip: bool) -> Result<()> {
        if has_host_callback() {
            call_host(
                "window_set_skip_taskbar",
                &json!({ "label": self.label, "skip": skip }),
            )
            .map_err(Error)?;
        }
        Ok(())
    }

    pub fn set_always_on_top(&self, always: bool) -> Result<()> {
        call_host(
            "window_set_always_on_top",
            &json!({ "label": self.label, "alwaysOnTop": always }),
        )
        .map_err(Error)?;
        Ok(())
    }

    pub fn set_shadow(&self, _shadow: bool) -> Result<()> {
        Ok(())
    }

    pub fn set_size(&self, size: impl Into<Size>) -> Result<()> {
        let sz = size.into();
        let (width, height, logical) = match sz {
            Size::Physical(s) => (s.width as f64, s.height as f64, false),
            Size::Logical(s) => (s.width, s.height, true),
            Size::PhysicalDefault => return Ok(()),
        };
        call_host(
            "window_set_size",
            &json!({
                "label": self.label,
                "width": width,
                "height": height,
                "logical": logical,
            }),
        )
        .map_err(Error)?;
        Ok(())
    }

    pub fn set_position(&self, pos: impl Into<Position>) -> Result<()> {
        let p = pos.into();
        let (x, y, logical) = match p {
            Position::Physical(pt) => (pt.x as f64, pt.y as f64, false),
            Position::Logical(pt) => (pt.x, pt.y, true),
            Position::PhysicalDefault => return Ok(()),
        };
        call_host(
            "window_set_position",
            &json!({
                "label": self.label,
                "x": x,
                "y": y,
                "logical": logical,
            }),
        )
        .map_err(Error)?;
        Ok(())
    }

    pub fn scale_factor(&self) -> Result<f64> {
        let val =
            call_host("window_scale_factor", &json!({ "label": self.label })).map_err(Error)?;
        val.as_f64()
            .filter(|&v| v > 0.0)
            .ok_or_else(|| Error("window_scale_factor returned invalid number".to_string()))
    }

    pub fn outer_size(&self) -> Result<PhysicalSize<u32>> {
        let val = call_host("window_outer_size", &json!({ "label": self.label })).map_err(Error)?;
        let w = val
            .get("width")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| Error("window_outer_size missing width".to_string()))?;
        let h = val
            .get("height")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| Error("window_outer_size missing height".to_string()))?;
        Ok(PhysicalSize::new(w.round().max(0.0) as u32, h.round().max(0.0) as u32))
    }

    pub fn outer_position(&self) -> Result<PhysicalPosition<i32>> {
        let val =
            call_host("window_outer_position", &json!({ "label": self.label })).map_err(Error)?;
        let x = val
            .get("x")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| Error("window_outer_position missing x".to_string()))?;
        let y = val
            .get("y")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| Error("window_outer_position missing y".to_string()))?;
        Ok(PhysicalPosition::new(x.round() as i32, y.round() as i32))
    }

    pub fn set_title(&self, title: &str) -> Result<()> {
        if has_host_callback() {
            call_host(
                "window_set_title",
                &json!({ "label": self.label, "title": title }),
            )
            .map_err(Error)?;
        } else {
            emit_to_host(
                "*",
                "__gouri_window_op",
                &json!({"op":"set_title","label":self.label,"title":title}).to_string(),
            );
        }
        Ok(())
    }
}

pub struct WebviewWindowBuilder<'a, R: Runtime = Wry> {
    app: &'a AppHandle<R>,
    label: String,
    url: String,
    title: String,
    width: f64,
    height: f64,
    min_width: f64,
    min_height: f64,
    visible: bool,
    resizable: bool,
    decorations: bool,
    transparent: bool,
    always_on_top: bool,
    skip_taskbar: bool,
    shadow: bool,
    maximizable: bool,
    minimizable: bool,
    focused: bool,
    vibrancy: String,
}

impl<'a, R: Runtime> WebviewWindowBuilder<'a, R> {
    pub fn new(app: &'a AppHandle<R>, label: impl Into<String>, url: WebviewUrl) -> Self {
        Self {
            app,
            label: label.into(),
            url: url.as_url_string(),
            title: "CC Switch".to_string(),
            width: 1000.0,
            height: 650.0,
            min_width: 0.0,
            min_height: 0.0,
            visible: true,
            resizable: true,
            decorations: true,
            transparent: false,
            always_on_top: false,
            skip_taskbar: false,
            shadow: true,
            maximizable: true,
            minimizable: true,
            focused: true,
            vibrancy: String::new(),
        }
    }

    pub fn from_config(
        app: &'a AppHandle<R>,
        cfg: &utils::config::WindowConfig,
    ) -> Result<Self> {
        let label = if cfg.label.is_empty() {
            "main".to_string()
        } else {
            cfg.label.clone()
        };
        Ok(Self {
            app,
            label,
            url: cfg.url.clone().unwrap_or_default(),
            title: cfg.title.clone(),
            width: if cfg.width > 0.0 { cfg.width } else { 1000.0 },
            height: if cfg.height > 0.0 { cfg.height } else { 650.0 },
            min_width: cfg.min_width.unwrap_or(0.0),
            min_height: cfg.min_height.unwrap_or(0.0),
            visible: cfg.visible,
            resizable: cfg.resizable,
            decorations: true,
            transparent: false,
            always_on_top: false,
            skip_taskbar: false,
            shadow: true,
            maximizable: true,
            minimizable: true,
            focused: true,
            vibrancy: String::new(),
        })
    }

    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = t.into();
        self
    }
    pub fn inner_size(mut self, w: f64, h: f64) -> Self {
        self.width = w;
        self.height = h;
        self
    }
    pub fn min_inner_size(mut self, w: f64, h: f64) -> Self {
        self.min_width = w;
        self.min_height = h;
        self
    }
    pub fn visible(mut self, v: bool) -> Self {
        self.visible = v;
        self
    }
    pub fn resizable(mut self, r: bool) -> Self {
        self.resizable = r;
        self
    }
    pub fn maximizable(mut self, m: bool) -> Self {
        self.maximizable = m;
        self
    }
    pub fn minimizable(mut self, m: bool) -> Self {
        self.minimizable = m;
        self
    }
    pub fn decorations(mut self, d: bool) -> Self {
        self.decorations = d;
        self
    }
    pub fn transparent(mut self, t: bool) -> Self {
        self.transparent = t;
        self
    }
    pub fn always_on_top(mut self, a: bool) -> Self {
        self.always_on_top = a;
        self
    }
    pub fn skip_taskbar(mut self, s: bool) -> Self {
        self.skip_taskbar = s;
        self
    }
    pub fn shadow(mut self, s: bool) -> Self {
        self.shadow = s;
        self
    }
    pub fn focused(mut self, f: bool) -> Self {
        self.focused = f;
        self
    }
    pub fn vibrancy(mut self, v: impl Into<String>) -> Self {
        self.vibrancy = v.into();
        self
    }
    pub fn visible_on_all_workspaces(self, _v: bool) -> Self {
        self
    }
    pub fn build(self) -> Result<WebviewWindow<R>> {
        if has_host_callback() {
            call_host(
                "window_create",
                &json!({
                    "label": self.label,
                    "url": self.url,
                    "title": self.title,
                    "width": self.width.round() as i32,
                    "height": self.height.round() as i32,
                    "minWidth": self.min_width.round() as i32,
                    "minHeight": self.min_height.round() as i32,
                    "visible": self.visible,
                    "resizable": self.resizable,
                    "decorations": self.decorations,
                    "transparent": self.transparent,
                    "alwaysOnTop": self.always_on_top,
                    "skipTaskbar": self.skip_taskbar,
                    "shadow": self.shadow,
                    "maximizable": self.maximizable,
                    "minimizable": self.minimizable,
                    "vibrancy": self.vibrancy,
                }),
            )
            .map_err(Error)?;
        }
        Ok(WebviewWindow::new(self.label, self.app.clone()))
    }
}

// ============================================================
// PathResolver (cross-OS + strictly honors $HOME for privacy isolation)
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
        #[cfg(target_os = "windows")]
        if let Some(h) = std::env::var_os("USERPROFILE") {
            if !h.is_empty() {
                return PathBuf::from(h);
            }
        }
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"))
    }

    pub fn home_dir(&self) -> Result<PathBuf> {
        Ok(Self::home())
    }

    pub fn data_dir(&self) -> Result<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            Ok(Self::home().join("Library/Application Support"))
        }
        #[cfg(target_os = "windows")]
        {
            Ok(std::env::var_os("APPDATA")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .or_else(dirs::config_dir)
                .unwrap_or_else(|| Self::home().join("AppData/Roaming")))
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Ok(std::env::var_os("XDG_DATA_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| Self::home().join(".local/share")))
        }
    }

    pub fn config_dir(&self) -> Result<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            Ok(Self::home().join("Library/Application Support"))
        }
        #[cfg(target_os = "windows")]
        {
            self.data_dir()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Ok(std::env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| Self::home().join(".config")))
        }
    }

    pub fn cache_dir(&self) -> Result<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            Ok(Self::home().join("Library/Caches"))
        }
        #[cfg(target_os = "windows")]
        {
            Ok(std::env::var_os("LOCALAPPDATA")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .or_else(dirs::cache_dir)
                .unwrap_or_else(|| Self::home().join("AppData/Local")))
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Ok(std::env::var_os("XDG_CACHE_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| Self::home().join(".cache")))
        }
    }

    pub fn app_config_dir(&self) -> Result<PathBuf> {
        Ok(self.config_dir()?.join(&self.identifier))
    }

    pub fn app_data_dir(&self) -> Result<PathBuf> {
        Ok(self.data_dir()?.join(&self.identifier))
    }

    pub fn app_cache_dir(&self) -> Result<PathBuf> {
        Ok(self.cache_dir()?.join(&self.identifier))
    }

    pub fn app_log_dir(&self) -> Result<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            Ok(Self::home().join("Library/Logs").join(&self.identifier))
        }
        #[cfg(not(target_os = "macos"))]
        {
            Ok(self.app_data_dir()?.join("logs"))
        }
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
        window_label: String,
        app: Option<AppHandle<Wry>>,
        on_event: Option<Arc<dyn Fn(InvokeResponseBody) -> Result<()> + Send + Sync>>,
        _marker: PhantomData<fn(T)>,
    }

    impl<T> Clone for Channel<T> {
        fn clone(&self) -> Self {
            Self {
                id: self.id,
                window_label: self.window_label.clone(),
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
                window_label: "main".to_string(),
                app: None,
                on_event: Some(Arc::new(on_event)),
                _marker: PhantomData,
            }
        }

        pub fn from_id(id: u64, app: AppHandle<Wry>) -> Self {
            Self::from_id_with_window(id, app, "main")
        }

        pub fn from_id_with_window(
            id: u64,
            app: AppHandle<Wry>,
            window_label: impl Into<String>,
        ) -> Self {
            let label = window_label.into();
            Self {
                id,
                window_label: if label.trim().is_empty() {
                    "main".to_string()
                } else {
                    label
                },
                app: Some(app),
                on_event: None,
                _marker: PhantomData,
            }
        }

        pub fn id(&self) -> u64 {
            self.id
        }

        pub fn window_label(&self) -> &str {
            &self.window_label
        }
    }

    impl Channel<InvokeResponseBody> {
        pub fn send(&self, data: InvokeResponseBody) -> Result<()> {
            if let Some(cb) = &self.on_event {
                return cb(data);
            }
            let val = internal::body_to_value(&data)?;
            emit_to_host(
                &self.window_label,
                "__gouri_channel",
                &json!({ "id": self.id, "windowLabel": self.window_label, "data": val })
                    .to_string(),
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
                &self.window_label,
                "__gouri_channel",
                &json!({ "id": self.id, "windowLabel": self.window_label, "data": val })
                    .to_string(),
            );
            Ok(())
        }
    }
}

// ============================================================
// Image / Menu / Tray Shim Types (serialized to Go Gouri v0.4.0)
// ============================================================

pub mod image {
    use std::io::Cursor;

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

        pub fn width(&self) -> u32 {
            self.width
        }

        pub fn height(&self) -> u32 {
            self.height
        }

        pub fn rgba(&self) -> &[u8] {
            self.rgba.as_ref()
        }

        pub fn to_owned(&self) -> Image<'static> {
            Image {
                rgba: std::borrow::Cow::Owned(self.rgba.as_ref().to_vec()),
                width: self.width,
                height: self.height,
            }
        }

        pub fn from_bytes(bytes: &[u8]) -> super::Result<Image<'static>> {
            let decoder = png::Decoder::new(Cursor::new(bytes));
            let mut reader = decoder
                .read_info()
                .map_err(|e| super::Error(format!("decode png info: {e}")))?;
            let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
            let info = reader
                .next_frame(&mut buf)
                .map_err(|e| super::Error(format!("decode png frame: {e}")))?;
            let raw = &buf[..info.buffer_size()];
            let rgba = match info.color_type {
                png::ColorType::Rgba => raw.to_vec(),
                png::ColorType::Rgb => {
                    let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                    for px in raw.chunks_exact(3) {
                        out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                    out
                }
                png::ColorType::GrayscaleAlpha => {
                    let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                    for px in raw.chunks_exact(2) {
                        out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
                    }
                    out
                }
                png::ColorType::Grayscale => {
                    let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                    for &g in raw {
                        out.extend_from_slice(&[g, g, g, 255]);
                    }
                    out
                }
                _ => raw.to_vec(),
            };
            Ok(Image::new_owned(rgba, info.width, info.height))
        }

        pub(crate) fn encode_png(&self) -> super::Result<Vec<u8>> {
            if self.width == 0 || self.height == 0 {
                return Ok(Vec::new());
            }
            let mut out = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder
                    .write_header()
                    .map_err(|e| super::Error(format!("encode png header: {e}")))?;
                writer
                    .write_image_data(self.rgba.as_ref())
                    .map_err(|e| super::Error(format!("encode png data: {e}")))?;
            }
            Ok(out)
        }
    }
}

pub mod menu {
    use super::{emit_to_host, AppHandle, Result, Runtime, Wry};
    use serde::Serialize;
    use serde_json::json;
    use std::marker::PhantomData;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, Default, Serialize)]
    pub struct MenuId(pub String);

    #[derive(Debug, Clone, Serialize)]
    #[serde(tag = "kind", rename_all = "camelCase")]
    pub enum SerializedMenuItem {
        Separator,
        Item {
            id: String,
            text: String,
            enabled: bool,
        },
        Check {
            id: String,
            text: String,
            enabled: bool,
            checked: bool,
        },
        Submenu {
            id: String,
            text: String,
            items: Vec<SerializedMenuItem>,
        },
    }

    pub trait ContextMenu {
        fn serialized_items(&self) -> Vec<SerializedMenuItem>;
    }

    #[derive(Debug, Clone)]
    pub struct Menu<R: Runtime = Wry> {
        pub(crate) items: Vec<SerializedMenuItem>,
        _marker: PhantomData<R>,
    }

    impl<R: Runtime> ContextMenu for Menu<R> {
        fn serialized_items(&self) -> Vec<SerializedMenuItem> {
            self.items.clone()
        }
    }

    impl<R: Runtime> Menu<R> {
        pub fn new(_app: &AppHandle<R>) -> Result<Self> {
            Ok(Self {
                items: Vec::new(),
                _marker: PhantomData,
            })
        }

        pub fn with_items(_app: &AppHandle<R>, items: &[&dyn IsMenuItem<R>]) -> Result<Self> {
            Ok(Self {
                items: items.iter().map(|i| i.to_serialized()).collect(),
                _marker: PhantomData,
            })
        }
    }

    pub trait IsMenuItem<R: Runtime = Wry> {
        fn to_serialized(&self) -> SerializedMenuItem;
    }

    #[derive(Debug, Clone)]
    pub struct MenuItem<R: Runtime = Wry> {
        id: String,
        text: String,
        enabled: bool,
        _marker: PhantomData<R>,
    }

    impl<R: Runtime> MenuItem<R> {
        pub fn with_id<S: AsRef<str>>(
            _app: &AppHandle<R>,
            id: &str,
            text: S,
            enabled: bool,
            _accelerator: Option<&str>,
        ) -> Result<Self> {
            Ok(Self {
                id: id.to_string(),
                text: text.as_ref().to_string(),
                enabled,
                _marker: PhantomData,
            })
        }
    }

    impl<R: Runtime> IsMenuItem<R> for MenuItem<R> {
        fn to_serialized(&self) -> SerializedMenuItem {
            SerializedMenuItem::Item {
                id: self.id.clone(),
                text: self.text.clone(),
                enabled: self.enabled,
            }
        }
    }

    #[derive(Debug, Clone)]
    pub struct CheckMenuItem<R: Runtime = Wry> {
        id: String,
        text: String,
        enabled: bool,
        checked: bool,
        _marker: PhantomData<R>,
    }

    impl<R: Runtime> CheckMenuItem<R> {
        pub fn with_id<S: AsRef<str>>(
            _app: &AppHandle<R>,
            id: &str,
            text: S,
            enabled: bool,
            checked: bool,
            _accelerator: Option<&str>,
        ) -> Result<Self> {
            Ok(Self {
                id: id.to_string(),
                text: text.as_ref().to_string(),
                enabled,
                checked,
                _marker: PhantomData,
            })
        }
    }

    impl<R: Runtime> IsMenuItem<R> for CheckMenuItem<R> {
        fn to_serialized(&self) -> SerializedMenuItem {
            SerializedMenuItem::Check {
                id: self.id.clone(),
                text: self.text.clone(),
                enabled: self.enabled,
                checked: self.checked,
            }
        }
    }

    #[derive(Debug, Clone)]
    pub struct PredefinedMenuItem<R: Runtime = Wry>(PhantomData<R>);

    impl<R: Runtime> IsMenuItem<R> for PredefinedMenuItem<R> {
        fn to_serialized(&self) -> SerializedMenuItem {
            SerializedMenuItem::Separator
        }
    }

    #[derive(Debug, Clone)]
    pub struct Submenu<R: Runtime = Wry> {
        id: String,
        text: Arc<Mutex<String>>,
        items: Vec<SerializedMenuItem>,
        _marker: PhantomData<R>,
    }

    impl<R: Runtime> Submenu<R> {
        pub fn set_text<S: AsRef<str>>(&self, text: S) -> Result<()> {
            let next = text.as_ref().to_string();
            if let Ok(mut g) = self.text.lock() {
                *g = next.clone();
            }
            emit_to_host(
                "*",
                "__gouri_tray_submenu_text",
                &json!({ "id": self.id, "text": next }).to_string(),
            );
            Ok(())
        }
    }

    impl<R: Runtime> IsMenuItem<R> for Submenu<R> {
        fn to_serialized(&self) -> SerializedMenuItem {
            let txt = self.text.lock().map(|g| g.clone()).unwrap_or_default();
            SerializedMenuItem::Submenu {
                id: self.id.clone(),
                text: txt,
                items: self.items.clone(),
            }
        }
    }

    #[derive(Debug, Clone)]
    pub enum MenuItemKind<R: Runtime = Wry> {
        MenuItem(MenuItem<R>),
        Check(CheckMenuItem<R>),
        Submenu(Submenu<R>),
        Predefined(PredefinedMenuItem<R>),
    }

    impl<R: Runtime> IsMenuItem<R> for MenuItemKind<R> {
        fn to_serialized(&self) -> SerializedMenuItem {
            match self {
                MenuItemKind::MenuItem(i) => i.to_serialized(),
                MenuItemKind::Check(i) => i.to_serialized(),
                MenuItemKind::Submenu(i) => i.to_serialized(),
                MenuItemKind::Predefined(i) => i.to_serialized(),
            }
        }
    }

    pub struct MenuBuilder<'a, R: Runtime = Wry> {
        _app: &'a AppHandle<R>,
        items: Vec<SerializedMenuItem>,
    }

    impl<'a, R: Runtime> MenuBuilder<'a, R> {
        pub fn new(app: &'a AppHandle<R>) -> Self {
            Self {
                _app: app,
                items: Vec::new(),
            }
        }

        pub fn item(mut self, item: &dyn IsMenuItem<R>) -> Self {
            self.items.push(item.to_serialized());
            self
        }

        pub fn separator(mut self) -> Self {
            self.items.push(SerializedMenuItem::Separator);
            self
        }

        pub fn build(self) -> Result<Menu<R>> {
            Ok(Menu {
                items: self.items,
                _marker: PhantomData,
            })
        }
    }

    pub struct SubmenuBuilder<'a, R: Runtime = Wry> {
        _app: &'a AppHandle<R>,
        id: String,
        text: String,
        items: Vec<SerializedMenuItem>,
    }

    impl<'a, R: Runtime> SubmenuBuilder<'a, R> {
        pub fn with_id<S: AsRef<str>>(app: &'a AppHandle<R>, id: &str, text: S) -> Self {
            Self {
                _app: app,
                id: id.to_string(),
                text: text.as_ref().to_string(),
                items: Vec::new(),
            }
        }

        pub fn item(mut self, item: &dyn IsMenuItem<R>) -> Self {
            self.items.push(item.to_serialized());
            self
        }

        pub fn separator(mut self) -> Self {
            self.items.push(SerializedMenuItem::Separator);
            self
        }

        pub fn build(self) -> Result<Submenu<R>> {
            Ok(Submenu {
                id: self.id,
                text: Arc::new(Mutex::new(self.text)),
                items: self.items,
                _marker: PhantomData,
            })
        }
    }
}

pub mod tray {
    use super::{
        emit_to_host, image::Image, menu::ContextMenu, AppHandle, Rect, Result, Runtime, Wry,
    };
    use base64::Engine as _;
    use serde_json::json;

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
            rect: Rect,
        },
        Enter {
            rect: Rect,
        },
        Other,
    }

    #[derive(Debug, Clone)]
    pub struct TrayIcon<R: Runtime = Wry> {
        pub id: String,
        pub app: AppHandle<R>,
    }

    impl<R: Runtime> TrayIcon<R> {
        pub fn app_handle(&self) -> &AppHandle<R> {
            &self.app
        }

        pub fn set_menu<M: ContextMenu>(&self, menu: Option<M>) -> Result<()> {
            let items = menu.map(|m| m.serialized_items());
            let payload = json!({
                "id": self.id,
                "items": items,
            });
            emit_to_host("*", "__gouri_tray_menu", &payload.to_string());
            Ok(())
        }

        pub fn set_icon(&self, icon: Option<Image<'_>>) -> Result<()> {
            let b64 = match icon {
                Some(img) => {
                    let png = img.encode_png()?;
                    Some(base64::engine::general_purpose::STANDARD.encode(png))
                }
                None => None,
            };
            emit_to_host(
                "*",
                "__gouri_tray_icon",
                &json!({ "id": self.id, "pngBase64": b64 }).to_string(),
            );
            Ok(())
        }

        pub fn set_icon_as_template(&self, template: bool) -> Result<()> {
            emit_to_host(
                "*",
                "__gouri_tray_template",
                &json!({ "id": self.id, "template": template }).to_string(),
            );
            Ok(())
        }

        pub fn set_tooltip(&self, tooltip: Option<&str>) -> Result<()> {
            emit_to_host(
                "*",
                "__gouri_tray_tooltip",
                &json!({ "id": self.id, "tooltip": tooltip }).to_string(),
            );
            Ok(())
        }

        pub fn set_show_menu_on_left_click(&self, enable: bool) -> Result<()> {
            emit_to_host(
                "*",
                "__gouri_tray_left_click",
                &json!({ "id": self.id, "enable": enable }).to_string(),
            );
            Ok(())
        }
    }
}

// ============================================================
// Command Registry & Internal Macro Helpers
// ============================================================

pub type BoxFutureResult =
    Pin<Box<dyn Future<Output = std::result::Result<Value, String>> + Send>>;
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

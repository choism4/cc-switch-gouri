use tauri::{AppHandle, Runtime, WebviewWindow};

#[derive(Debug, Clone, Copy)]
pub struct StateFlags(u32);

impl StateFlags {
    pub const SIZE: Self = Self(1);
    pub const POSITION: Self = Self(2);
    pub const MAXIMIZED: Self = Self(4);
    pub const VISIBLE: Self = Self(8);
    pub const DECORATIONS: Self = Self(16);
    pub const FULLSCREEN: Self = Self(32);

    pub fn all() -> Self {
        Self(0x3F)
    }
    pub fn empty() -> Self {
        Self(0)
    }
    pub fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

pub trait AppHandleExt<R: Runtime> {
    fn save_window_state(&self, flags: StateFlags) -> Result<(), String> {
        let _ = flags;
        Ok(())
    }
}

impl<R: Runtime> AppHandleExt<R> for AppHandle<R> {}

pub trait WindowExt<R: Runtime> {
    fn restore_state(&self, flags: StateFlags) -> Result<(), String> {
        let _ = flags;
        Ok(())
    }
}

impl<R: Runtime> WindowExt<R> for WebviewWindow<R> {}

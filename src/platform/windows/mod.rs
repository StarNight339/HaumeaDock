//! Win32 backend. All `unsafe` and `windows` crate usage lives under this module.

pub mod activate;
pub mod autostart;
pub mod console;
pub mod dock_window;
pub mod enumerate;
pub mod events;
pub mod handles;
pub mod icon_extract;
pub mod icon_thread;
pub mod monitor;
pub mod process;
pub mod single_instance;
pub mod uwp;

use std::path::Path;

use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::{Platform, PlatformError, RawWindow, Rect, WindowId};
use process::ProcessCache;

#[derive(Default)]
pub struct WinPlatform {
    processes: ProcessCache,
}

impl WinPlatform {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Platform for WinPlatform {
    fn list_windows(&self) -> Vec<RawWindow> {
        enumerate::list_windows(&self.processes)
    }

    fn foreground_window(&self) -> Option<WindowId> {
        // SAFETY: no arguments; returns a possibly-null HWND.
        let hwnd = unsafe { GetForegroundWindow() };
        (!hwnd.is_invalid()).then(|| enumerate::window_id(hwnd))
    }

    // Phase 4 (activate.rs) implements these.
    fn activate(&self, _id: WindowId) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported)
    }

    fn minimize(&self, _id: WindowId) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported)
    }

    fn close(&self, _id: WindowId) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported)
    }

    fn launch(&self, _exe: &Path) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported)
    }

    fn work_area(&self) -> Rect {
        monitor::work_area().unwrap_or_default()
    }

    fn is_fullscreen_app_active(&self) -> bool {
        false
    }
}

//! Win32 backend. All `unsafe` and `windows` crate usage lives under this module.
//!
//! Phase 0: a stub so the Windows build compiles; real work starts in phase 2.

pub mod activate;
pub mod autostart;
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

use super::{Platform, PlatformError, RawWindow, Rect, WindowId};

#[derive(Debug, Default)]
pub struct WinPlatform {}

impl WinPlatform {
    pub fn new() -> Self {
        Self {}
    }
}

impl Platform for WinPlatform {
    fn list_windows(&self) -> Vec<RawWindow> {
        Vec::new()
    }

    fn foreground_window(&self) -> Option<WindowId> {
        None
    }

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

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

    fn activate(&self, id: WindowId) -> Result<(), PlatformError> {
        activate::activate(id)
    }

    fn minimize(&self, id: WindowId) -> Result<(), PlatformError> {
        activate::minimize(id)
    }

    fn close(&self, id: WindowId) -> Result<(), PlatformError> {
        activate::close(id)
    }

    fn launch(&self, exe: &Path) -> Result<(), PlatformError> {
        activate::launch(exe)
    }

    fn launch_store(&self, aumid: &str) -> Result<(), PlatformError> {
        activate::launch_store(aumid)
    }

    fn work_area(&self) -> Rect {
        monitor::work_area().unwrap_or_default()
    }

    fn is_fullscreen_app_active(&self) -> bool {
        monitor::is_fullscreen_app_active()
    }

    fn autostart_enabled(&self) -> bool {
        autostart::is_enabled()
    }

    fn set_autostart(&self, enabled: bool) -> Result<(), PlatformError> {
        autostart::set_enabled(enabled)
    }
}

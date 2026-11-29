//! The `Platform` trait separates core/UI from Win32 (plan.md §3.2).

use std::path::Path;

pub use crate::core::model::{RawWindow, Rect, WindowId};

pub mod fake;
#[cfg(windows)]
pub mod windows;

pub trait Platform {
    /// All top-level windows with raw data (not filtered yet).
    fn list_windows(&self) -> Vec<RawWindow>;
    fn foreground_window(&self) -> Option<WindowId>;
    fn activate(&self, id: WindowId) -> Result<(), PlatformError>;
    fn minimize(&self, id: WindowId) -> Result<(), PlatformError>;
    fn close(&self, id: WindowId) -> Result<(), PlatformError>;
    fn launch(&self, exe: &Path) -> Result<(), PlatformError>;
    /// Work area of the primary monitor, in physical pixels.
    fn work_area(&self) -> Rect;
    fn is_fullscreen_app_active(&self) -> bool;
}

/// Events sent from platform threads to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformEvent {
    /// Something about the window list changed; re-enumerate.
    Dirty,
}

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("access denied")]
    AccessDenied,
    #[error("window or file not found")]
    NotFound,
    #[error("not supported on this platform yet")]
    Unsupported,
    #[cfg(windows)]
    #[error("Win32 error: {0}")]
    Win32(#[from] ::windows::core::Error),
}

/// Picks the backend: the fake one when asked (or off Windows), otherwise Win32.
pub fn create(fake: bool) -> Box<dyn Platform> {
    #[cfg(windows)]
    if !fake {
        log::info!("using Win32 platform");
        return Box::new(windows::WinPlatform::new());
    }
    if fake {
        log::info!("using fake platform");
    } else {
        log::warn!("Win32 platform not available on this OS; using fake platform");
    }
    #[allow(unused_mut)]
    let mut platform = fake::FakePlatform::new();
    // Fake windows, but a real screen: keeps the dock correctly placed with --fake.
    #[cfg(windows)]
    if let Some(area) = windows::monitor::work_area() {
        platform = platform.with_work_area(area);
    }
    Box::new(platform)
}

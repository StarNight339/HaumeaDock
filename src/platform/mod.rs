//! The `Platform` trait separates core/UI from Win32 (plan.md §3.2).

use std::path::{Path, PathBuf};

use crossbeam_channel::{Receiver, Sender};

pub use crate::core::model::{AppKey, RawWindow, Rect, WindowId};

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

/// What to load an icon from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconRequest {
    pub key: AppKey,
    /// Exe to take the icon from (preferred).
    pub exe: Option<PathBuf>,
    /// Window to ask for its icon when there is no exe (e.g. elevated apps).
    pub window: Option<WindowId>,
    /// Edge length in physical pixels.
    pub size: u32,
}

/// Square RGBA image with premultiplied alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconImage {
    pub size: u32,
    pub rgba_premultiplied: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconReady {
    pub key: AppKey,
    /// `None` when no icon could be found: the UI keeps the letter fallback.
    pub image: Option<IconImage>,
}

/// Channels to the background icon loader thread.
pub struct IconLoader {
    pub requests: Sender<IconRequest>,
    pub results: Receiver<IconReady>,
}

/// Starts the icon loader thread. `repaint` is called after each result so the
/// UI wakes up. Returns `None` where icons aren't supported (non-Windows).
pub fn spawn_icon_loader(repaint: Box<dyn Fn() + Send>) -> Option<IconLoader> {
    #[cfg(windows)]
    {
        windows::icon_thread::spawn(repaint)
    }
    #[cfg(not(windows))]
    {
        drop(repaint);
        None
    }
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

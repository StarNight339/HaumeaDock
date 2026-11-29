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
    /// Opens an exe, or any file with its associated app.
    fn launch(&self, exe: &Path) -> Result<(), PlatformError>;
    /// Starts a Store app by AppUserModelID.
    fn launch_store(&self, aumid: &str) -> Result<(), PlatformError>;
    /// Work area of the primary monitor, in physical pixels.
    fn work_area(&self) -> Rect;
    fn is_fullscreen_app_active(&self) -> bool;
    /// Whether the dock starts with the OS session.
    fn autostart_enabled(&self) -> bool {
        false
    }
    fn set_autostart(&self, enabled: bool) -> Result<(), PlatformError> {
        let _ = enabled;
        Err(PlatformError::Unsupported)
    }
}

/// Held for the process lifetime when this is the only running dock.
pub struct InstanceGuard {
    #[cfg(windows)]
    _inner: windows::single_instance::InstanceGuard,
}

/// `None` if another dock is already running for this user.
pub fn acquire_single_instance() -> Option<InstanceGuard> {
    #[cfg(windows)]
    {
        windows::single_instance::acquire().map(|inner| InstanceGuard { _inner: inner })
    }
    #[cfg(not(windows))]
    {
        Some(InstanceGuard {})
    }
}

/// Events sent from platform threads to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformEvent {
    /// Something about the window list changed; re-enumerate.
    Dirty,
    /// The foreground window changed (also implies `Dirty`).
    Foreground,
}

/// Receives [`PlatformEvent`]s from the OS; stops the watcher when dropped.
pub struct EventWatcher {
    pub events: Receiver<PlatformEvent>,
    #[cfg(windows)]
    _inner: windows::events::EventWatcher,
}

/// Starts watching window events. `None` where unsupported (the UI then relies
/// on polling alone).
pub fn spawn_event_watcher(repaint: Box<dyn Fn() + Send + Sync>) -> Option<EventWatcher> {
    #[cfg(windows)]
    {
        let inner = windows::events::spawn(repaint)?;
        Some(EventWatcher {
            events: inner.events.clone(),
            _inner: inner,
        })
    }
    #[cfg(not(windows))]
    {
        drop(repaint);
        None
    }
}

/// The dock's own OS window: styles, click-through region, z-order.
/// A no-op shell on platforms without an implementation.
#[derive(Debug, Clone, Copy)]
pub struct DockWindow {
    #[cfg(windows)]
    inner: windows::dock_window::DockWindow,
}

impl DockWindow {
    pub fn from_raw(handle: raw_window_handle::RawWindowHandle) -> Option<Self> {
        #[cfg(windows)]
        {
            windows::dock_window::DockWindow::from_raw(handle).map(|inner| Self { inner })
        }
        #[cfg(not(windows))]
        {
            let _ = handle;
            None
        }
    }

    pub fn ensure_styles(&self) {
        #[cfg(windows)]
        if !self.inner.has_dock_styles() {
            self.inner.apply_styles();
        }
    }

    pub fn set_capsule_region(&self, width_px: i32, height_px: i32) {
        #[cfg(windows)]
        self.inner.set_capsule_region(width_px, height_px);
        #[cfg(not(windows))]
        let _ = (width_px, height_px);
    }

    pub fn clear_region(&self) {
        #[cfg(windows)]
        self.inner.clear_region();
    }

    pub fn keep_on_top(&self) {
        #[cfg(windows)]
        self.inner.keep_on_top();
    }

    pub fn set_visible(&self, visible: bool) {
        #[cfg(windows)]
        self.inner.set_visible(visible);
        #[cfg(not(windows))]
        let _ = visible;
    }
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
    /// Store/UWP app id: icon from the shell's Apps folder (tried first).
    pub aumid: Option<String>,
    /// Exe to take the icon from.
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

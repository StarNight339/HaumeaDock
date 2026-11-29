//! Core data types (plan.md §5.1).

use std::path::PathBuf;

/// A top-level window handle. Newtype over `isize` because `HWND` is not `Send`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub isize);

/// A rectangle in physical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Raw window data from the platform, before filtering.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawWindow {
    pub id: WindowId,
    pub title: String,
    pub class_name: String,
    pub pid: u32,
    /// `None` when the process can't be opened (e.g. an elevated app).
    pub exe_path: Option<PathBuf>,
    /// Friendly app name (e.g. the exe's FileDescription), when the platform knows it.
    pub app_name: Option<String>,
    /// AppUserModelID for Store/UWP apps (all hosted by ApplicationFrameHost.exe);
    /// when set, it groups windows instead of the exe.
    pub aumid: Option<String>,
    pub visible: bool,
    pub has_owner: bool,
    pub ex_style: u32,
    pub cloaked: bool,
    pub minimized: bool,
}

/// Key used to group windows into one dock button.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppKey {
    /// Normal apps: lowercase `.exe` path with `\` separators.
    Exe(PathBuf),
    /// UWP / Store apps: AppUserModelID.
    Aumid(String),
    /// Exe could not be determined → one button per window.
    Unknown(WindowId),
}

/// An app pinned in `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedApp {
    pub path: PathBuf,
    pub name: Option<String>,
}

/// One button on the dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockItem {
    pub key: AppKey,
    pub name: String,
    pub pinned: bool,
    /// Ordered by z-order, front-most first.
    pub windows: Vec<WindowId>,
    /// True when one of `windows` is the foreground window.
    pub is_active: bool,
}

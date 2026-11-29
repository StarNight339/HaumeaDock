//! Decides which windows appear on the dock (plan.md §6.1).
//!
//! Same rules Alt+Tab / the taskbar use, and it returns the reason a window was
//! hidden so `--dump-windows` and the debug panel can explain it.

use super::model::{RawWindow, WindowId};

// Win32 extended styles, declared here so core does not depend on the `windows` crate.
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

/// Window classes that are never apps (desktop, taskbars, shell host windows).
pub const IGNORED_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterResult {
    Show,
    Hide(&'static str),
}

impl FilterResult {
    pub fn is_shown(self) -> bool {
        self == FilterResult::Show
    }
}

pub fn should_show(w: &RawWindow, self_id: Option<WindowId>) -> FilterResult {
    use FilterResult::{Hide, Show};

    if Some(w.id) == self_id {
        return Hide("self");
    }
    if !w.visible {
        return Hide("invisible");
    }
    if w.cloaked {
        return Hide("cloaked");
    }
    if w.ex_style & WS_EX_APPWINDOW != 0 {
        return Show; // explicitly opted in to the taskbar
    }
    if w.has_owner {
        return Hide("has owner");
    }
    if w.ex_style & WS_EX_TOOLWINDOW != 0 {
        return Hide("tool window");
    }
    if w.ex_style & WS_EX_NOACTIVATE != 0 {
        return Hide("noactivate");
    }
    if w.title.is_empty() {
        return Hide("no title");
    }
    if IGNORED_CLASSES.contains(&w.class_name.as_str()) {
        return Hide("ignored class");
    }
    Show
}

/// Keeps only the windows that should appear, preserving order.
pub fn visible_windows(windows: &[RawWindow], self_id: Option<WindowId>) -> Vec<RawWindow> {
    windows
        .iter()
        .filter(|w| should_show(w, self_id).is_shown())
        .cloned()
        .collect()
}

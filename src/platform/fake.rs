//! `FakePlatform`: canned window data for tests and for UI work without Windows.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{Platform, PlatformError, RawWindow, Rect, WindowId};
use crate::core::model::PinnedApp;

/// Mirrors `WS_EX_TOOLWINDOW` so the fake list contains a window the filter should hide.
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

const EXPLORER: &str = r"c:\windows\explorer.exe";
const CHROME: &str = r"c:\program files\google\chrome\application\chrome.exe";
const NOTEPAD: &str = r"c:\windows\system32\notepad.exe";
const PALETTE: &str = r"c:\tools\palette.exe";

const CALCULATOR: &str = r"c:\windows\system32\calc.exe";

pub struct FakePlatform {
    windows: Mutex<Vec<RawWindow>>,
    foreground: Mutex<Option<WindowId>>,
    work_area: Rect,
}

/// Sample pinned apps until `config.toml` exists (phase 5): one running, one not.
pub fn sample_pinned() -> Vec<PinnedApp> {
    vec![
        PinnedApp {
            name: Some("ไฟล์".into()),
            ..PinnedApp::exe(EXPLORER)
        },
        PinnedApp::exe(CALCULATOR),
    ]
}

fn window(id: isize, title: &str, class: &str, pid: u32, exe: &str) -> RawWindow {
    RawWindow {
        id: WindowId(id),
        title: title.into(),
        class_name: class.into(),
        pid,
        exe_path: Some(PathBuf::from(exe)),
        visible: true,
        ..Default::default()
    }
}

impl FakePlatform {
    pub fn new() -> Self {
        let windows = vec![
            window(0x1001, "Documents", "CabinetWClass", 100, EXPLORER),
            window(
                0x1002,
                "New Tab - Google Chrome",
                "Chrome_WidgetWin_1",
                200,
                CHROME,
            ),
            window(
                0x1003,
                "plan.md - Google Chrome",
                "Chrome_WidgetWin_1",
                200,
                CHROME,
            ),
            window(0x1004, "Untitled - Notepad", "Notepad", 300, NOTEPAD),
            RawWindow {
                ex_style: WS_EX_TOOLWINDOW,
                ..window(0x1005, "Floating palette", "ToolPalette", 400, PALETTE)
            },
        ];
        let foreground = Some(windows[1].id);
        Self {
            windows: Mutex::new(windows),
            foreground: Mutex::new(foreground),
            work_area: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
        }
    }

    /// Uses a real work area (so `--fake` still places the dock correctly on screen).
    pub fn with_work_area(mut self, work_area: Rect) -> Self {
        self.work_area = work_area;
        self
    }

    fn with_window<R>(
        &self,
        id: WindowId,
        f: impl FnOnce(&mut RawWindow) -> R,
    ) -> Result<R, PlatformError> {
        let mut windows = self.windows.lock().unwrap_or_else(|e| e.into_inner());
        windows
            .iter_mut()
            .find(|w| w.id == id)
            .map(f)
            .ok_or(PlatformError::NotFound)
    }

    fn set_foreground(&self, id: Option<WindowId>) {
        *self.foreground.lock().unwrap_or_else(|e| e.into_inner()) = id;
    }
}

impl Default for FakePlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for FakePlatform {
    fn list_windows(&self) -> Vec<RawWindow> {
        self.windows
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn foreground_window(&self) -> Option<WindowId> {
        *self.foreground.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn activate(&self, id: WindowId) -> Result<(), PlatformError> {
        self.with_window(id, |w| w.minimized = false)?;
        self.set_foreground(Some(id));
        Ok(())
    }

    fn minimize(&self, id: WindowId) -> Result<(), PlatformError> {
        self.with_window(id, |w| w.minimized = true)?;
        if self.foreground_window() == Some(id) {
            self.set_foreground(None);
        }
        Ok(())
    }

    fn close(&self, id: WindowId) -> Result<(), PlatformError> {
        {
            let mut windows = self.windows.lock().unwrap_or_else(|e| e.into_inner());
            let before = windows.len();
            windows.retain(|w| w.id != id);
            if windows.len() == before {
                return Err(PlatformError::NotFound);
            }
        }
        if self.foreground_window() == Some(id) {
            self.set_foreground(None);
        }
        Ok(())
    }

    fn launch(&self, exe: &Path) -> Result<(), PlatformError> {
        log::info!("fake launch: {}", exe.display());
        Ok(())
    }

    fn launch_store(&self, aumid: &str) -> Result<(), PlatformError> {
        log::info!("fake launch of store app: {aumid}");
        Ok(())
    }

    fn work_area(&self) -> Rect {
        self.work_area
    }

    fn is_fullscreen_app_active(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_windows() {
        assert_eq!(FakePlatform::new().list_windows().len(), 5);
    }

    #[test]
    fn activate_changes_foreground_and_restores() {
        let p = FakePlatform::new();
        let id = WindowId(0x1004);
        p.minimize(id).unwrap();
        p.activate(id).unwrap();
        assert_eq!(p.foreground_window(), Some(id));
        let w = p.list_windows().into_iter().find(|w| w.id == id).unwrap();
        assert!(!w.minimized);
    }

    #[test]
    fn minimize_foreground_clears_it() {
        let p = FakePlatform::new();
        let fg = p.foreground_window().unwrap();
        p.minimize(fg).unwrap();
        assert_eq!(p.foreground_window(), None);
    }

    #[test]
    fn close_removes_window() {
        let p = FakePlatform::new();
        p.close(WindowId(0x1001)).unwrap();
        assert_eq!(p.list_windows().len(), 4);
        assert!(matches!(
            p.close(WindowId(0x1001)),
            Err(PlatformError::NotFound)
        ));
    }

    #[test]
    fn unknown_window_is_not_found() {
        let p = FakePlatform::new();
        assert!(matches!(
            p.activate(WindowId(1)),
            Err(PlatformError::NotFound)
        ));
    }
}

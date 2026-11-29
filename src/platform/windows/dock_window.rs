//! Makes the dock window behave like a dock (plan.md §6.8):
//! - `WS_EX_NOACTIVATE`: clicking it never steals focus from the app you're typing in.
//! - `WS_EX_TOOLWINDOW`: not in Alt+Tab or the taskbar.
//! - A capsule-shaped window region, so clicks around the capsule reach the window below.
//! - Re-asserting `HWND_TOPMOST` when other topmost windows push in front.

use raw_window_handle::RawWindowHandle;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetWindowLongPtrW, SetWindowPos, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST,
};

#[derive(Debug, Clone, Copy)]
pub struct DockWindow(HWND);

// SAFETY: an HWND is just an identifier; every call we make with it is valid
// from any thread (user32 marshals as needed).
unsafe impl Send for DockWindow {}

impl DockWindow {
    pub fn from_raw(handle: RawWindowHandle) -> Option<Self> {
        match handle {
            RawWindowHandle::Win32(h) => Some(Self(HWND(h.hwnd.get() as *mut _))),
            _ => None,
        }
    }

    pub fn id(&self) -> isize {
        self.0.0 as isize
    }

    /// True if the styles are already set (winit may reset them, e.g. on resize).
    pub fn has_dock_styles(&self) -> bool {
        // SAFETY: plain query on our own window.
        let ex = unsafe { GetWindowLongPtrW(self.0, GWL_EXSTYLE) } as u32;
        ex & (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) == (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0)
    }

    pub fn apply_styles(&self) {
        // SAFETY: reading and writing our own window's extended style.
        unsafe {
            let ex = GetWindowLongPtrW(self.0, GWL_EXSTYLE) as u32;
            let new = (ex | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0)
                & !WS_EX_APPWINDOW.0;
            if new != ex {
                SetWindowLongPtrW(self.0, GWL_EXSTYLE, new as isize);
                log::debug!("dock ex-style {ex:#x} → {new:#x}");
            }
        }
        self.keep_on_top();
    }

    /// Clips the window to a capsule of `width`×`height` physical pixels.
    pub fn set_capsule_region(&self, width: i32, height: i32) {
        // SAFETY: CreateRoundRectRgn returns a region that SetWindowRgn takes
        // ownership of on success; on failure we must not leak it, but a failed
        // SetWindowRgn on our own valid window doesn't happen in practice.
        unsafe {
            // Right/bottom are exclusive, hence +1; ellipse size = height → full pill.
            let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, height, height);
            if rgn.is_invalid() {
                log::warn!("CreateRoundRectRgn failed");
                return;
            }
            if SetWindowRgn(self.0, Some(rgn), true) == 0 {
                log::warn!("SetWindowRgn failed");
                let _ = windows::Win32::Graphics::Gdi::DeleteObject(rgn.into());
            }
        }
    }

    /// Removes the clip (e.g. while a larger popup area is needed).
    pub fn clear_region(&self) {
        // SAFETY: passing no region resets the window to its full rectangle.
        unsafe { SetWindowRgn(self.0, None, true) };
    }

    /// Shows/hides without ever activating (egui's `Visible` command would
    /// activate the window when showing it).
    pub fn set_visible(&self, visible: bool) {
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow};
        let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        // SAFETY: show-state change on our own window.
        let _ = unsafe { ShowWindow(self.0, cmd) };
    }

    pub fn keep_on_top(&self) {
        // SAFETY: z-order change only; no move, size or activation.
        let result = unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
        if let Err(e) = result {
            log::debug!("SetWindowPos(HWND_TOPMOST) failed: {e}");
        }
    }
}

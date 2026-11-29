//! RAII wrappers for Win32 handles (plan.md §7 rule 2).
//!
//! Every handle we own goes through one of these so it is released exactly once.
//! Handles we do *not* own (e.g. icons from `WM_GETICON`) must be copied first
//! (`CopyIcon`) before wrapping.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Graphics::Gdi::{DeleteDC, DeleteObject, HBITMAP, HDC};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

/// A kernel handle (process, mutex, …) closed with `CloseHandle`.
#[derive(Debug)]
pub struct OwnedHandle(pub HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: we own this handle and drop runs once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// An icon we created or copied, destroyed with `DestroyIcon`.
#[derive(Debug)]
pub struct OwnedIcon(pub HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: we own this icon and drop runs once.
            unsafe {
                let _ = DestroyIcon(self.0);
            }
        }
    }
}

/// A GDI bitmap, deleted with `DeleteObject`. Must not be selected into a DC when dropped.
#[derive(Debug)]
pub struct OwnedBitmap(pub HBITMAP);

impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: we own this bitmap and drop runs once.
            unsafe {
                let _ = DeleteObject(self.0.into());
            }
        }
    }
}

/// A memory DC from `CreateCompatibleDC`, deleted with `DeleteDC`.
#[derive(Debug)]
pub struct OwnedDC(pub HDC);

impl Drop for OwnedDC {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: we own this DC and drop runs once.
            unsafe {
                let _ = DeleteDC(self.0);
            }
        }
    }
}

/// GDI and USER object counts of this process (`GetGuiResources`). A count that
/// keeps growing means a handle leak (plan.md §9.2).
pub fn gui_resource_counts() -> (u32, u32) {
    use windows::Win32::System::Threading::{
        GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources,
    };
    // SAFETY: GetCurrentProcess returns a pseudo-handle that needs no closing.
    unsafe {
        let process = GetCurrentProcess();
        (
            GetGuiResources(process, GR_GDIOBJECTS),
            GetGuiResources(process, GR_USEROBJECTS),
        )
    }
}

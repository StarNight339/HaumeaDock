//! `EnumWindows` → `Vec<RawWindow>` (plan.md §6.2).
//!
//! The callback only collects HWNDs; all other queries happen afterwards in
//! normal Rust code, so nothing that could panic runs inside the FFI callback.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};
use windows::core::BOOL;

use super::process::ProcessCache;
use crate::core::model::{RawWindow, WindowId};

pub fn hwnd(id: WindowId) -> HWND {
    HWND(id.0 as *mut _)
}

pub fn window_id(hwnd: HWND) -> WindowId {
    WindowId(hwnd.0 as isize)
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `&mut Vec<HWND>` passed by `top_level_windows`,
    // valid for the whole EnumWindows call. `try_reserve` avoids an abort-on-OOM
    // panic path inside the callback.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    if list.try_reserve(1).is_ok() {
        list.push(hwnd);
    }
    BOOL(1)
}

/// All top-level windows in z-order (front-most first).
pub fn top_level_windows() -> Vec<HWND> {
    let mut list: Vec<HWND> = Vec::with_capacity(256);
    // SAFETY: `collect` only touches the Vec behind `lparam`, which outlives the call.
    let result = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut list as isize)) };
    if let Err(e) = result {
        log::warn!("EnumWindows failed: {e}");
    }
    list
}

fn title(hwnd: HWND) -> String {
    // SAFETY: plain query on a window handle; a stale handle just returns 0.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    // SAFETY: `buf` has room for `len` characters plus the terminator.
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: `buf` is a valid writable slice; the call writes at most its length.
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: DWMWA_CLOAKED writes one u32 into `cloaked`, whose size we pass.
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };
    result.is_ok() && cloaked != 0
}

/// Reads everything `RawWindow` needs. Exe path and name are only looked up for
/// visible windows; hidden ones vastly outnumber them and never reach the dock.
pub fn describe(hwnd: HWND, cache: &ProcessCache) -> RawWindow {
    let mut pid = 0u32;
    // SAFETY: plain queries on a window handle; a window that has just been
    // destroyed makes them return 0/false/error, which we treat as defaults.
    let (visible, has_owner, ex_style, minimized) = unsafe {
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
        (
            IsWindowVisible(hwnd).as_bool(),
            GetWindow(hwnd, GW_OWNER).is_ok_and(|h| !h.is_invalid()),
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32,
            IsIconic(hwnd).as_bool(),
        )
    };

    let exe_path = if visible { cache.exe(pid) } else { None };
    let mut app_name = exe_path.as_deref().and_then(|p| cache.name(p));
    let mut aumid = None;
    if let Some(exe) = exe_path.as_deref()
        && visible
        && super::uwp::is_frame_host(exe)
    {
        aumid = super::uwp::aumid(hwnd);
        // The host's own name ("Application Frame Host") is useless; reconcile
        // uses the window title ("Calculator", "Settings") instead.
        app_name = None;
    }

    RawWindow {
        id: window_id(hwnd),
        title: title(hwnd),
        class_name: class_name(hwnd),
        pid,
        exe_path,
        app_name,
        aumid,
        visible,
        has_owner,
        ex_style,
        cloaked: visible && is_cloaked(hwnd),
        minimized,
    }
}

pub fn list_windows(cache: &ProcessCache) -> Vec<RawWindow> {
    top_level_windows()
        .into_iter()
        .map(|h| describe(h, cache))
        .collect()
}

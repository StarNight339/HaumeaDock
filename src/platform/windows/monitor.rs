//! Work area, DPI, fullscreen detection (plan.md §6.9).

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

use crate::core::model::Rect;

/// Work area of the primary monitor in physical pixels (the process is
/// PerMonitorV2-aware, so these are not DPI-virtualised).
pub fn work_area() -> Option<Rect> {
    let mut rc = RECT::default();
    // SAFETY: SPI_GETWORKAREA writes exactly one RECT into the buffer we pass,
    // which lives for the duration of the call.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(std::ptr::from_mut(&mut rc).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    match result {
        Ok(()) => Some(Rect {
            left: rc.left,
            top: rc.top,
            right: rc.right,
            bottom: rc.bottom,
        }),
        Err(e) => {
            log::warn!("SystemParametersInfoW(SPI_GETWORKAREA) failed: {e}");
            None
        }
    }
}

/// True when the foreground window covers the whole primary monitor (a game,
/// video or presentation in fullscreen). The desktop itself doesn't count.
pub fn is_fullscreen_app_active() -> bool {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, MONITORINFOF_PRIMARY,
    };

    // SAFETY: plain queries on the foreground window and its monitor; `rect`
    // and `info` are valid out-parameters of the sizes the APIs expect.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&raw mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut class = [0u16; 32];
        let n = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(fg, &mut class);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        if class == "Progman" || class == "WorkerW" {
            return false;
        }

        let mut rect = RECT::default();
        if GetWindowRect(fg, &raw mut rect).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &raw mut info).as_bool() {
            return false;
        }
        // The dock only lives on the primary monitor (v1).
        if info.dwFlags & MONITORINFOF_PRIMARY == 0 {
            return false;
        }
        let m = info.rcMonitor;
        rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom
    }
}

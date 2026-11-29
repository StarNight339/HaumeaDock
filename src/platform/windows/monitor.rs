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

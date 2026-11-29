//! Switch to, minimise, close and launch apps (plan.md §6.7).
//!
//! `SetForegroundWindow` works because the dock has just received the user's
//! click, which makes it the process allowed to change the foreground window.

use std::path::Path;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VK_MENU,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    IsIconic, IsWindow, PostMessageW, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow,
    ShowWindowAsync, WM_CLOSE,
};
use windows::core::{PCWSTR, w};

use super::enumerate::hwnd;
use crate::core::model::WindowId;
use crate::platform::PlatformError;

fn ensure_window(id: WindowId) -> Result<windows::Win32::Foundation::HWND, PlatformError> {
    let h = hwnd(id);
    // SAFETY: IsWindow accepts any value and just reports whether it's a window.
    if unsafe { IsWindow(Some(h)) }.as_bool() {
        Ok(h)
    } else {
        Err(PlatformError::NotFound)
    }
}

/// Simulated Alt tap: Windows treats it as fresh user input, which lifts the
/// foreground lock when `SetForegroundWindow` was refused.
fn tap_alt() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_MENU,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: `inputs` is a valid array of INPUT structs of the size we pass.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

pub fn activate(id: WindowId) -> Result<(), PlatformError> {
    let h = ensure_window(id)?;
    // SAFETY: plain calls on a window handle we just checked. ShowWindowAsync
    // never blocks on a hung target.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        if SetForegroundWindow(h).as_bool() {
            return Ok(());
        }
        log::debug!("SetForegroundWindow refused for {id:?}; retrying after Alt tap");
        tap_alt();
        if SetForegroundWindow(h).as_bool() {
            return Ok(());
        }
    }
    // Most common cause: the target runs elevated and we don't (UIPI).
    log::warn!("could not activate window {id:?} (elevated app?)");
    Err(PlatformError::AccessDenied)
}

pub fn minimize(id: WindowId) -> Result<(), PlatformError> {
    let h = ensure_window(id)?;
    // SAFETY: asynchronous show command on a valid window; never blocks.
    unsafe {
        let _ = ShowWindowAsync(h, SW_MINIMIZE);
    }
    Ok(())
}

/// Asks the window to close (same as clicking its X); the app may still prompt.
pub fn close(id: WindowId) -> Result<(), PlatformError> {
    let h = ensure_window(id)?;
    // SAFETY: WM_CLOSE carries no pointers; PostMessage doesn't wait for the target.
    unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }?;
    Ok(())
}

pub fn launch(exe: &Path) -> Result<(), PlatformError> {
    use std::os::windows::ffi::OsStrExt;
    let file: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    let dir: Option<Vec<u16>> = exe
        .parent()
        .map(|d| d.as_os_str().encode_wide().chain([0]).collect());
    // SAFETY: all strings are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value > 32 on success.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        log::warn!(
            "launching {} failed (code {})",
            exe.display(),
            result.0 as isize
        );
        Err(PlatformError::NotFound)
    }
}

/// Starts a Store/UWP app through its Apps-folder shell item.
pub fn launch_store(aumid: &str) -> Result<(), PlatformError> {
    let target: Vec<u16> = format!(r"shell:AppsFolder\{aumid}")
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: `target` is NUL-terminated and outlives the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize > 32 {
        Ok(())
    } else {
        log::warn!(
            "launching store app {aumid} failed (code {})",
            result.0 as isize
        );
        Err(PlatformError::NotFound)
    }
}

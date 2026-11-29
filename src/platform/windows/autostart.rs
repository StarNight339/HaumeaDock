//! Start with Windows via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! (plan.md §6.15). Per-user, no admin rights needed.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SAM_FLAGS, REG_SZ, RegCloseKey,
    RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::core::{PCWSTR, w};

use crate::platform::PlatformError;

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const VALUE_NAME: PCWSTR = w!("HaumeaDock");

struct OwnedKey(HKEY);

impl Drop for OwnedKey {
    fn drop(&mut self) {
        // SAFETY: we opened this key and close it once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn check(err: WIN32_ERROR) -> Result<(), PlatformError> {
    if err == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(PlatformError::Win32(err.into()))
    }
}

fn open(access: REG_SAM_FLAGS) -> Result<OwnedKey, PlatformError> {
    let mut key = HKEY::default();
    // SAFETY: valid predefined root, constant sub-key, out-pointer to a local.
    check(unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, access, &raw mut key) })?;
    Ok(OwnedKey(key))
}

/// The value we write: the current exe path in quotes.
fn command_line() -> Result<String, PlatformError> {
    let exe = std::env::current_exe().map_err(|_| PlatformError::NotFound)?;
    Ok(format!("\"{}\"", exe.display()))
}

/// The registered command, if any.
fn registered() -> Option<String> {
    let key = open(KEY_QUERY_VALUE).ok()?;
    let mut bytes = 0u32;
    // SAFETY: size query (no data buffer).
    let err =
        unsafe { RegQueryValueExW(key.0, VALUE_NAME, None, None, None, Some(&raw mut bytes)) };
    if err != ERROR_SUCCESS || bytes == 0 {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    // SAFETY: `buf` holds at least `bytes` bytes.
    let err = unsafe {
        RegQueryValueExW(
            key.0,
            VALUE_NAME,
            None,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&raw mut bytes),
        )
    };
    if err != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// True if registered **for this exe** (an entry pointing elsewhere counts as off,
/// so moving the exe and toggling on fixes the path).
pub fn is_enabled() -> bool {
    match (registered(), command_line()) {
        (Some(current), Ok(ours)) => current.eq_ignore_ascii_case(&ours),
        _ => false,
    }
}

pub fn set_enabled(enabled: bool) -> Result<(), PlatformError> {
    let key = open(KEY_SET_VALUE)?;
    if enabled {
        let value = command_line()?;
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        // SAFETY: REG_SZ data is the NUL-terminated UTF-16 string as bytes.
        let bytes =
            unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
        // SAFETY: open key with KEY_SET_VALUE; constant value name.
        check(unsafe { RegSetValueExW(key.0, VALUE_NAME, None, REG_SZ, Some(bytes)) })?;
        log::info!("start with Windows: on ({value})");
    } else {
        // SAFETY: open key with KEY_SET_VALUE; constant value name.
        let err = unsafe { RegDeleteValueW(key.0, VALUE_NAME) };
        if err != ERROR_FILE_NOT_FOUND {
            check(err)?;
        }
        log::info!("start with Windows: off");
    }
    Ok(())
}

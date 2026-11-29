//! HWND → pid → exe path and app name (plan.md §6.3).

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{PCWSTR, PWSTR};

use super::handles::OwnedHandle;
use crate::platform::PlatformError;

/// How long pid → exe results are trusted (pids get reused).
const PID_CACHE_TTL: Duration = Duration::from_secs(30);

pub fn exe_path(pid: u32) -> Result<PathBuf, PlatformError> {
    // SAFETY: plain FFI call; the returned handle is immediately wrapped for cleanup.
    let handle =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map_err(|e| {
            if e.code() == E_ACCESSDENIED {
                PlatformError::AccessDenied
            } else {
                PlatformError::Win32(e)
            }
        })?;
    let handle = OwnedHandle(handle);

    let mut buf = vec![0u16; 32 * 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` is valid for `len` u16s; the call writes at most that many and
    // updates `len` to the number written (without the terminator).
    unsafe {
        QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )?;
    }
    buf.truncate(len as usize);
    Ok(PathBuf::from(OsString::from_wide(&buf)))
}

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// `FileDescription` from the exe's version resource, e.g. "Google Chrome".
pub fn file_description(path: &Path) -> Option<String> {
    let path_w = wide(path);
    // SAFETY: `path_w` is a NUL-terminated UTF-16 string that outlives the call.
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path_w.as_ptr()), None) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    // SAFETY: `data` is exactly `size` bytes, as requested by the size query above.
    unsafe {
        GetFileVersionInfoW(
            PCWSTR(path_w.as_ptr()),
            None,
            size,
            data.as_mut_ptr().cast(),
        )
        .ok()?;
    }

    let query = |sub: &str, unit_bytes: usize| -> Option<&[u8]> {
        let sub_w = wide(sub);
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        // SAFETY: `data` holds a version block filled by GetFileVersionInfoW; on
        // success `ptr` points inside `data` and `len` is in units of the value type.
        let ok = unsafe {
            VerQueryValueW(
                data.as_ptr().cast(),
                PCWSTR(sub_w.as_ptr()),
                &mut ptr,
                &mut len,
            )
        };
        if !ok.as_bool() || ptr.is_null() {
            return None;
        }
        let start = (ptr as usize).checked_sub(data.as_ptr() as usize)?;
        data.get(start..)
            .map(|rest| &rest[..rest.len().min(len as usize * unit_bytes)])
    };

    // Language/codepage pairs the file declares, then common English fallbacks.
    // Translation's length is in bytes.
    let mut langs: Vec<(u16, u16)> = query(r"\VarFileInfo\Translation", 1)
        .map(|bytes| {
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| {
                    (
                        u16::from_le_bytes([c[0], c[1]]),
                        u16::from_le_bytes([c[2], c[3]]),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    langs.extend([(0x0409, 0x04B0), (0x0409, 0x04E4)]);

    langs.into_iter().find_map(|(lang, cp)| {
        // String values' length is in UTF-16 units.
        let bytes = query(
            &format!(r"\StringFileInfo\{lang:04x}{cp:04x}\FileDescription"),
            2,
        )?;
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|&u| u != 0)
            .collect();
        let s = String::from_utf16_lossy(&units).trim().to_string();
        (!s.is_empty()).then_some(s)
    })
}

/// Caches pid → exe (expires every 30 s) and exe → name (kept).
#[derive(Default)]
pub struct ProcessCache {
    inner: Mutex<CacheInner>,
}

#[derive(Default)]
struct CacheInner {
    exes: HashMap<u32, Option<PathBuf>>,
    names: HashMap<PathBuf, Option<String>>,
    cleared_at: Option<Instant>,
}

impl ProcessCache {
    /// Exe path for `pid`, or `None` if the process can't be opened (e.g. elevated).
    pub fn exe(&self, pid: u32) -> Option<PathBuf> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if inner
            .cleared_at
            .is_none_or(|t| now.duration_since(t) >= PID_CACHE_TTL)
        {
            inner.exes.clear();
            inner.cleared_at = Some(now);
        }
        inner
            .exes
            .entry(pid)
            .or_insert_with(|| match exe_path(pid) {
                Ok(p) => Some(p),
                Err(e) => {
                    log::debug!("pid {pid}: no exe path ({e})");
                    None
                }
            })
            .clone()
    }

    pub fn name(&self, exe: &Path) -> Option<String> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .names
            .entry(exe.to_path_buf())
            .or_insert_with(|| file_description(exe))
            .clone()
    }
}

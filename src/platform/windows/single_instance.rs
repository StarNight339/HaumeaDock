//! Only one dock per user session (plan.md §6.15): a named mutex.

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

use super::handles::OwnedHandle;

/// Holds the mutex for the process lifetime; drop it to release.
pub struct InstanceGuard(#[allow(dead_code)] OwnedHandle);

/// `Some` if we're the first instance, `None` if another dock is already running.
pub fn acquire() -> Option<InstanceGuard> {
    // SAFETY: creates/opens a named mutex; the handle is wrapped for cleanup and
    // GetLastError is read immediately after the call that set it.
    unsafe {
        match CreateMutexW(None, true, w!("Local\\HaumeaDock.SingleInstance")) {
            Ok(handle) => {
                let already = GetLastError() == ERROR_ALREADY_EXISTS;
                let guard = InstanceGuard(OwnedHandle(handle));
                (!already).then_some(guard)
            }
            Err(e) => {
                // Can't tell; better to run than to refuse to start.
                log::warn!("CreateMutexW failed ({e}); not enforcing single instance");
                Some(InstanceGuard(OwnedHandle(Default::default())))
            }
        }
    }
}

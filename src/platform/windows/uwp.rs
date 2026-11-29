//! Store/UWP apps (plan.md §6.4).
//!
//! Every UWP window (Calculator, Settings, …) is owned by
//! `ApplicationFrameHost.exe`, so grouping by exe would merge them all into one
//! button. For those windows we:
//! 1. read the window's AppUserModelID → `AppKey::Aumid` (stable even while the
//!    app is suspended/minimised),
//! 2. name the button from the window title ("Calculator", "Settings").
//!    The icon comes from the window (`WM_GETICON`) since UWP exes often have none.

use std::path::Path;

use windows::Win32::Foundation::{HWND, PROPERTYKEY};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};

use windows::core::GUID;

/// `PKEY_AppUserModel_ID` = {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}, 5.
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
    pid: 5,
};

pub fn is_frame_host(exe: &Path) -> bool {
    exe.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("ApplicationFrameHost.exe"))
}

fn ensure_com() {
    thread_local! {
        static INIT: () = {
            // SAFETY: initialises COM for this thread once. If the thread is
            // already initialised (e.g. by winit with OLE), this returns S_FALSE or
            // RPC_E_CHANGED_MODE, both fine for our use. We never uninitialise:
            // the thread lives as long as the process.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        };
    }
    INIT.with(|_| {});
}

/// The window's explicit AppUserModelID, if it has one.
pub fn aumid(hwnd: HWND) -> Option<String> {
    ensure_com();
    // SAFETY: COM is initialised on this thread; the property store and the
    // PROPVARIANT are released (Drop / PropVariantClear), and the string
    // allocated by PropVariantToStringAlloc is freed with CoTaskMemFree.
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let mut value = store.GetValue(&PKEY_APP_USER_MODEL_ID).ok()?;
        let text = PropVariantToStringAlloc(&raw const value).ok();
        let _ = PropVariantClear(&raw mut value);
        let text = text?;
        let s = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        s.filter(|s| !s.is_empty())
    }
}

//! Background icon-loading thread (plan.md §3.3). Extracting an icon can take
//! 10–50 ms, so it never runs on the UI thread.

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

use super::icon_extract;
use crate::platform::{IconLoader, IconReady, IconRequest};

/// Keeps COM initialised for the thread's lifetime (needed by shell icon APIs).
struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        // SAFETY: called once at thread start; balanced by Drop.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_err() {
            log::warn!("CoInitializeEx failed on icon thread: {hr:?}");
        }
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful CoInitializeEx on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

pub fn spawn(repaint: Box<dyn Fn() + Send>) -> Option<IconLoader> {
    let (req_tx, req_rx) = crossbeam_channel::unbounded::<IconRequest>();
    let (res_tx, res_rx) = crossbeam_channel::unbounded::<IconReady>();

    let spawned = std::thread::Builder::new()
        .name("icon-loader".into())
        .spawn(move || {
            let _com = ComGuard::init();
            // Ends when the UI drops its sender (app shutdown).
            for req in req_rx {
                let image = icon_extract::extract(&req);
                if image.is_none() {
                    log::debug!("no icon for {:?}", req.key);
                }
                if res_tx
                    .send(IconReady {
                        key: req.key,
                        image,
                    })
                    .is_err()
                {
                    break;
                }
                repaint();
            }
            log::debug!("icon loader stopped");
        });

    match spawned {
        Ok(_) => Some(IconLoader {
            requests: req_tx,
            results: res_rx,
        }),
        Err(e) => {
            log::warn!("could not start icon thread: {e}");
            None
        }
    }
}

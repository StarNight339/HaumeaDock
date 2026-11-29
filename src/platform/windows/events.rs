//! WinEvent hook thread (plan.md §6.10): tells the UI immediately when windows
//! appear, disappear, change title, (un)minimise, (un)cloak or take focus.
//!
//! The hook only says *that* something changed; the UI then re-enumerates
//! everything (debounced), which keeps state handling trivial.

use std::sync::OnceLock;

use crossbeam_channel::{Receiver, Sender, TrySendError};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GetMessageW, MSG, OBJID_WINDOW,
    PostThreadMessageW, TranslateMessage, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_QUIT,
};

use crate::platform::PlatformEvent;

struct Sink {
    tx: Sender<PlatformEvent>,
    repaint: Box<dyn Fn() + Send + Sync>,
}

/// WinEvent callbacks carry no user data, so the sink lives in a static.
static SINK: OnceLock<Sink> = OnceLock::new();

/// Stops the hook thread when dropped.
pub struct EventWatcher {
    pub events: Receiver<PlatformEvent>,
    thread_id: u32,
}

impl Drop for EventWatcher {
    fn drop(&mut self) {
        // SAFETY: posting WM_QUIT to our own hook thread; harmless if it already exited.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only top-level window objects; ignore every control inside every app.
    if hwnd.is_invalid() || id_object != OBJID_WINDOW.0 || id_child != CHILDID_SELF as i32 {
        return;
    }
    let Some(sink) = SINK.get() else { return };
    let ev = if event == EVENT_SYSTEM_FOREGROUND {
        PlatformEvent::Foreground
    } else {
        PlatformEvent::Dirty
    };
    // Bounded channel: if it's full, the UI already knows something changed.
    match sink.tx.try_send(ev) {
        Ok(()) | Err(TrySendError::Full(_)) => (sink.repaint)(),
        Err(TrySendError::Disconnected(_)) => {}
    }
}

/// Starts the hook thread. Only one watcher can exist per process.
pub fn spawn(repaint: Box<dyn Fn() + Send + Sync>) -> Option<EventWatcher> {
    let (tx, rx) = crossbeam_channel::bounded(16);
    if SINK.set(Sink { tx, repaint }).is_err() {
        log::warn!("event watcher already started");
        return None;
    }
    let (id_tx, id_rx) = crossbeam_channel::bounded(1);

    let spawned = std::thread::Builder::new()
        .name("win-events".into())
        .spawn(move || {
            // SAFETY: SetWinEventHook with OUTOFCONTEXT needs this thread to pump
            // messages, which the loop below does until WM_QUIT. Hooks are
            // removed on the same thread before it exits.
            unsafe {
                let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
                let ranges = [
                    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                    (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE), // create/destroy/show/hide
                    (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
                    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
                ];
                let hooks: Vec<HWINEVENTHOOK> = ranges
                    .iter()
                    .map(|&(min, max)| SetWinEventHook(min, max, None, Some(on_event), 0, 0, flags))
                    .filter(|h| {
                        if h.is_invalid() {
                            log::warn!("SetWinEventHook failed");
                        }
                        !h.is_invalid()
                    })
                    .collect();
                log::debug!("{} WinEvent hooks installed", hooks.len());
                let _ = id_tx.send(GetCurrentThreadId());

                let mut msg = MSG::default();
                while GetMessageW(&raw mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&raw const msg);
                    DispatchMessageW(&raw const msg);
                }
                for h in hooks {
                    let _ = UnhookWinEvent(h);
                }
            }
            log::debug!("event thread stopped");
        });

    if let Err(e) = spawned {
        log::warn!("could not start event thread: {e}");
        return None;
    }
    let thread_id = id_rx.recv().ok()?;
    Some(EventWatcher {
        events: rx,
        thread_id,
    })
}

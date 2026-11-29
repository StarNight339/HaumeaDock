//! Console attach for CLI output from the release build (which has no console).

use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

/// Attaches to the console of the parent process (the terminal the user typed
/// the command in), so `println!` output is visible. Harmless if one is
/// already attached or there is no parent console.
pub fn attach_parent() {
    // SAFETY: plain FFI call with a constant argument.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

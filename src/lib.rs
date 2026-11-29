//! HaumeaDock — a floating dock for Windows 10/11.
//!
//! Layering (see `plan.md` §3):
//! - [`ui`]: draws the dock with egui and emits commands.
//! - [`core`]: pure Rust logic (no Win32), testable on any OS.
//! - [`platform`]: the `Platform` trait, a fake backend, and the Win32 backend.

pub mod app;
pub mod cli;
pub mod core;
pub mod dump;
pub mod icon_art;
pub mod logging;
pub mod platform;
#[cfg(windows)]
pub mod tray;
pub mod ui;

//! Core logic: pure Rust, no Win32. Must build and test on Linux (plan.md §3.1).

pub mod command;
pub mod config;
pub mod filter;
pub mod layout;
pub mod model;
pub mod reconcile;

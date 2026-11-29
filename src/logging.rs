//! Logging setup (plan.md §9.1).
//!
//! - Debug builds log to the console.
//! - Release builds (no console) log to `%APPDATA%\HaumeaDock\logs\haumeadock.log`,
//!   rotated at startup when larger than 1 MB, keeping 3 files.
//! - Level comes from `RUST_LOG` (`debug` or `haumea_dock=debug`), default `info`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use log::LevelFilter;
use simplelog::{ConfigBuilder, ThreadLogMode};

const LOG_FILE: &str = "haumeadock.log";
const MAX_LOG_BYTES: u64 = 1024 * 1024;
/// Total number of log files kept, including the current one.
const KEEP_FILES: usize = 3;

static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Marks process start; call first thing in `main`.
pub fn mark_start() {
    STARTED.get_or_init(std::time::Instant::now);
}

/// Time since [`mark_start`], for startup timing logs.
pub fn since_start() -> std::time::Duration {
    STARTED.get_or_init(std::time::Instant::now).elapsed()
}

/// `%APPDATA%\HaumeaDock` (or the platform equivalent).
pub fn data_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("HaumeaDock"))
}

pub fn log_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join("logs"))
}

/// Parses `RUST_LOG`-style values: `debug`, or `haumea_dock=debug[,other=..]`.
pub fn level_from_env(value: Option<&str>) -> LevelFilter {
    let Some(value) = value else {
        return LevelFilter::Info;
    };
    for part in value.split(',') {
        let part = part.trim();
        let level = match part.split_once('=') {
            Some(("haumea_dock", level)) => level,
            Some(_) => continue,
            None => part,
        };
        if let Ok(level) = level.parse() {
            return level;
        }
    }
    LevelFilter::Info
}

fn config() -> simplelog::Config {
    let mut b = ConfigBuilder::new();
    b.set_thread_level(LevelFilter::Error) // show thread on every line
        .set_thread_mode(ThreadLogMode::Both)
        .set_target_level(LevelFilter::Error);
    // Local time is best-effort; fall back to UTC if the offset is unknown.
    let _ = b.set_time_offset_to_local();
    b.build()
}

pub fn init() -> anyhow::Result<()> {
    let level = level_from_env(std::env::var("RUST_LOG").ok().as_deref());

    if cfg!(debug_assertions) {
        simplelog::TermLogger::init(
            level,
            config(),
            simplelog::TerminalMode::Stderr, // keep stdout clean for --dump-windows
            simplelog::ColorChoice::Auto,
        )
        .context("installing console logger")?;
    } else {
        let dir = log_dir().context("no config directory")?;
        fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let path = dir.join(LOG_FILE);
        rotate(&path, MAX_LOG_BYTES, KEEP_FILES);
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .with_context(|| format!("opening {}", path.display()))?;
        simplelog::WriteLogger::init(level, config(), file).context("installing file logger")?;
    }
    Ok(())
}

/// If `path` is larger than `max_bytes`, shifts `path` → `path.1` → `path.2` …,
/// keeping `keep` files in total. Errors are ignored (logging must never stop startup).
pub fn rotate(path: &Path, max_bytes: u64, keep: usize) {
    let too_big = fs::metadata(path).is_ok_and(|m| m.len() > max_bytes);
    if !too_big || keep == 0 {
        return;
    }
    let numbered = |n: usize| {
        let mut s = path.as_os_str().to_owned();
        s.push(format!(".{n}"));
        PathBuf::from(s)
    };
    if keep == 1 {
        let _ = fs::remove_file(path);
        return;
    }
    let _ = fs::remove_file(numbered(keep - 1));
    for n in (1..keep - 1).rev() {
        let _ = fs::rename(numbered(n), numbered(n + 1));
    }
    let _ = fs::rename(path, numbered(1));
}

/// Logs panics (message, location, backtrace) before the process exits.
/// Release builds have no console, so without this a panic would vanish.
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("<unnamed>");
        let backtrace = std::backtrace::Backtrace::force_capture();
        log::error!("panic on thread '{name}': {info}\n{backtrace}");
        log::logger().flush();
        default_hook(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_parsing() {
        assert_eq!(level_from_env(None), LevelFilter::Info);
        assert_eq!(level_from_env(Some("debug")), LevelFilter::Debug);
        assert_eq!(
            level_from_env(Some("wgpu=warn,haumea_dock=trace")),
            LevelFilter::Trace
        );
        assert_eq!(level_from_env(Some("wgpu=warn")), LevelFilter::Info);
        assert_eq!(level_from_env(Some("nonsense")), LevelFilter::Info);
    }

    #[test]
    fn rotation_keeps_three_files() {
        let dir = std::env::temp_dir().join(format!("haumea-rotate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let log = dir.join("x.log");

        for generation in 0..5 {
            fs::write(&log, format!("gen{generation}-------")).unwrap();
            rotate(&log, 4, 3);
        }
        let read = |name: &str| fs::read_to_string(dir.join(name)).ok();
        assert_eq!(read("x.log"), None);
        assert_eq!(read("x.log.1").as_deref(), Some("gen4-------"));
        assert_eq!(read("x.log.2").as_deref(), Some("gen3-------"));
        assert_eq!(read("x.log.3"), None);
        let _ = fs::remove_dir_all(&dir);
    }
}

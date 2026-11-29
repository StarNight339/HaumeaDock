//! `config.toml`: loading, validation and atomic saving (plan.md §6.13).
//!
//! - Every field has a default (`#[serde(default)]`), so a file missing keys still loads.
//! - Invalid values are replaced by defaults with a warning, never a crash.
//! - A file that doesn't parse is **not overwritten**: it's renamed to
//!   `config.toml.broken` and defaults are used.
//! - Saving writes `config.toml.tmp` and renames it over the original, so a
//!   crash or power cut can't leave a half-written file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::model::PinnedApp;

pub const CURRENT_VERSION: u32 = 1;
pub const DEFAULT_ACCENT: &str = "#f5b54a";
pub const DEFAULT_CLOCK_FORMAT: &str = "%H:%M";
pub const DEFAULT_BOTTOM_MARGIN: u32 = 12;
pub const MAX_BOTTOM_MARGIN: u32 = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    /// Accent colour, `#rrggbb`.
    pub accent: String,
    pub show_clock: bool,
    /// chrono `strftime` format.
    pub clock_format: String,
    /// Gap above the work area's bottom edge, in points (0–200).
    pub bottom_margin: u32,
    pub hide_on_fullscreen: bool,
    pub start_with_windows: bool,
    pub pinned: Vec<PinnedApp>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            accent: DEFAULT_ACCENT.into(),
            show_clock: true,
            clock_format: DEFAULT_CLOCK_FORMAT.into(),
            bottom_margin: DEFAULT_BOTTOM_MARGIN,
            hide_on_fullscreen: true,
            start_with_windows: false,
            pinned: vec![PinnedApp {
                name: Some("ไฟล์".into()),
                ..PinnedApp::exe(r"C:\Windows\explorer.exe")
            }],
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("reading {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("writing {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("serialising config: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// `#rrggbb` → `[r, g, b]`.
pub fn parse_hex_color(s: &str) -> Option<[u8; 3]> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// True if chrono can format with `fmt` (an invalid spec would panic at display time).
pub fn is_valid_clock_format(fmt: &str) -> bool {
    use chrono::format::{Item, StrftimeItems};
    !fmt.is_empty() && !StrftimeItems::new(fmt).any(|i| matches!(i, Item::Error))
}

impl Config {
    /// Replaces invalid values with defaults. Returns human-readable warnings.
    pub fn validate(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        if self.version > CURRENT_VERSION {
            warnings.push(format!(
                "config version {} is newer than this build supports ({CURRENT_VERSION})",
                self.version
            ));
        }
        if parse_hex_color(&self.accent).is_none() {
            warnings.push(format!(
                "accent {:?} is not #rrggbb; using {DEFAULT_ACCENT}",
                self.accent
            ));
            self.accent = DEFAULT_ACCENT.into();
        }
        if !is_valid_clock_format(&self.clock_format) {
            warnings.push(format!(
                "clock_format {:?} is invalid; using {DEFAULT_CLOCK_FORMAT}",
                self.clock_format
            ));
            self.clock_format = DEFAULT_CLOCK_FORMAT.into();
        }
        if self.bottom_margin > MAX_BOTTOM_MARGIN {
            warnings.push(format!(
                "bottom_margin {} is above {MAX_BOTTOM_MARGIN}; clamped",
                self.bottom_margin
            ));
            self.bottom_margin = MAX_BOTTOM_MARGIN;
        }
        for (i, p) in self.pinned.iter().enumerate() {
            match (&p.path, &p.aumid) {
                (None, None) => warnings.push(format!(
                    "pinned #{}: needs `path` or `aumid`; ignored",
                    i + 1
                )),
                (Some(path), None) if !path.exists() => {
                    warnings.push(format!(
                        "pinned #{}: {} does not exist",
                        i + 1,
                        path.display()
                    ));
                }
                _ => {}
            }
        }
        warnings
    }

    pub fn accent_rgb(&self) -> [u8; 3] {
        parse_hex_color(&self.accent)
            .or_else(|| parse_hex_color(DEFAULT_ACCENT))
            .unwrap_or([0xf5, 0xb5, 0x4a])
    }
}

/// `%APPDATA%\HaumeaDock\config.toml`.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("HaumeaDock").join("config.toml"))
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

pub fn broken_path(path: &Path) -> PathBuf {
    sibling(path, ".broken")
}

const HEADER: &str = "\
# HaumeaDock settings. Changes are picked up automatically while the dock runs.
#
# [[pinned]] entries take either `path` (an .exe) or `aumid` (a Store app id),
# plus an optional `name`.

";

/// Writes `config` atomically (temp file + rename).
pub fn save(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let text = format!("{HEADER}{}", toml::to_string_pretty(config)?);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|source| ConfigError::Write {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    let tmp = sibling(path, ".tmp");
    fs::write(&tmp, text).map_err(|source| ConfigError::Write {
        path: tmp.clone(),
        source,
    })?;
    // On Windows, std's rename replaces an existing file (MOVEFILE_REPLACE_EXISTING).
    fs::rename(&tmp, path).map_err(|source| ConfigError::Write {
        path: path.to_path_buf(),
        source,
    })
}

#[derive(Debug)]
pub enum LoadOutcome {
    /// Parsed; `warnings` lists values that were replaced by defaults.
    Loaded {
        config: Config,
        warnings: Vec<String>,
    },
    /// No file existed; defaults were written.
    Created(Config),
    /// The file didn't parse; it was moved to `broken` and defaults are used.
    Recovered {
        config: Config,
        broken: PathBuf,
        error: String,
    },
}

impl LoadOutcome {
    pub fn config(&self) -> &Config {
        match self {
            LoadOutcome::Loaded { config, .. }
            | LoadOutcome::Created(config)
            | LoadOutcome::Recovered { config, .. } => config,
        }
    }

    pub fn into_config(self) -> Config {
        match self {
            LoadOutcome::Loaded { config, .. }
            | LoadOutcome::Created(config)
            | LoadOutcome::Recovered { config, .. } => config,
        }
    }
}

pub fn load_or_create(path: &Path) -> Result<LoadOutcome, ConfigError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let config = Config::default();
            save(path, &config)?;
            return Ok(LoadOutcome::Created(config));
        }
        Err(source) => {
            return Err(ConfigError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    match toml::from_str::<Config>(&text) {
        Ok(mut config) => {
            let warnings = config.validate();
            Ok(LoadOutcome::Loaded { config, warnings })
        }
        Err(e) => {
            let broken = broken_path(path);
            fs::rename(path, &broken).map_err(|source| ConfigError::Write {
                path: broken.clone(),
                source,
            })?;
            let config = Config::default();
            save(path, &config)?;
            Ok(LoadOutcome::Recovered {
                config,
                broken,
                error: e.to_string(),
            })
        }
    }
}

/// Last-modified time, for hot reload. `None` if the file is missing.
pub fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

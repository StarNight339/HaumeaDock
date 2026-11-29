use std::fs;
use std::path::PathBuf;

use haumea_dock::core::config::{
    Config, LoadOutcome, broken_path, is_valid_clock_format, load_or_create, parse_hex_color, save,
};
use haumea_dock::core::model::PinnedApp;

/// A fresh temp directory per test.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("haumea-config-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn missing_file_is_created_with_defaults() {
    let path = temp_dir("create").join("sub").join("config.toml");
    let outcome = load_or_create(&path).unwrap();
    assert!(matches!(outcome, LoadOutcome::Created(_)));
    assert_eq!(outcome.config(), &Config::default());
    assert!(path.exists());
    // And it loads back identically.
    assert_eq!(
        load_or_create(&path).unwrap().into_config(),
        Config::default()
    );
}

#[test]
fn normal_file_loads() {
    let path = temp_dir("normal").join("config.toml");
    fs::write(
        &path,
        r##"
version = 1
accent = "#112233"
show_clock = false
clock_format = "%I:%M %p"
bottom_margin = 20
hide_on_fullscreen = false
start_with_windows = true

[[pinned]]
path = 'C:\Windows\explorer.exe'
name = "ไฟล์"

[[pinned]]
aumid = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
"##,
    )
    .unwrap();
    let LoadOutcome::Loaded { config, warnings } = load_or_create(&path).unwrap() else {
        panic!("expected Loaded");
    };
    assert_eq!(config.accent, "#112233");
    assert!(!config.show_clock);
    assert_eq!(config.bottom_margin, 20);
    assert!(config.start_with_windows);
    assert_eq!(config.pinned.len(), 2);
    assert_eq!(
        config.pinned[1].aumid.as_deref(),
        Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")
    );
    // explorer.exe only exists on Windows; on Linux there's one "does not exist" warning.
    assert!(warnings.len() <= 1, "{warnings:?}");
}

#[test]
fn missing_keys_use_defaults() {
    let path = temp_dir("partial").join("config.toml");
    fs::write(&path, "show_clock = false\n").unwrap();
    let config = load_or_create(&path).unwrap().into_config();
    assert!(!config.show_clock);
    assert_eq!(config.accent, Config::default().accent);
    assert_eq!(config.bottom_margin, 12);
    assert_eq!(
        config.pinned,
        Config::default().pinned,
        "omitted pins use the defaults"
    );
}

#[test]
fn invalid_values_fall_back_with_warnings() {
    let path = temp_dir("invalid").join("config.toml");
    fs::write(
        &path,
        "accent = \"orange\"\nclock_format = \"%Q\"\nbottom_margin = 999\n[[pinned]]\nname = \"nothing\"\n",
    )
    .unwrap();
    let LoadOutcome::Loaded { config, warnings } = load_or_create(&path).unwrap() else {
        panic!("expected Loaded");
    };
    assert_eq!(config.accent, "#f5b54a");
    assert_eq!(config.clock_format, "%H:%M");
    assert_eq!(config.bottom_margin, 200);
    assert_eq!(warnings.len(), 4, "{warnings:?}");
}

#[test]
fn broken_file_is_kept_aside_not_overwritten() {
    let path = temp_dir("broken").join("config.toml");
    let garbage = "this is = = not toml [[[";
    fs::write(&path, garbage).unwrap();
    let outcome = load_or_create(&path).unwrap();
    let LoadOutcome::Recovered { broken, .. } = &outcome else {
        panic!("expected Recovered, got {outcome:?}");
    };
    assert_eq!(broken, &broken_path(&path));
    assert_eq!(fs::read_to_string(broken).unwrap(), garbage);
    assert_eq!(outcome.config(), &Config::default());
    // A fresh, valid config replaced it.
    assert!(matches!(
        load_or_create(&path).unwrap(),
        LoadOutcome::Loaded { .. }
    ));
}

#[test]
fn round_trip_save_then_load() {
    let path = temp_dir("roundtrip").join("config.toml");
    let config = Config {
        accent: "#00ff7f".into(),
        bottom_margin: 0,
        pinned: vec![
            PinnedApp::exe(r"C:\Apps\a.exe"),
            PinnedApp::store("X.Y_abc!App", Some("Y".into())),
        ],
        ..Config::default()
    };
    save(&path, &config).unwrap();
    assert!(!path.with_extension("toml.tmp").exists());
    let loaded = load_or_create(&path).unwrap().into_config();
    assert_eq!(loaded, config);
}

#[test]
fn colour_and_format_validation() {
    assert_eq!(parse_hex_color("#f5b54a"), Some([0xf5, 0xb5, 0x4a]));
    assert_eq!(parse_hex_color("f5b54a"), None);
    assert_eq!(parse_hex_color("#f5b54"), None);
    assert_eq!(parse_hex_color("#gggggg"), None);
    assert!(is_valid_clock_format("%H:%M"));
    assert!(is_valid_clock_format("%-I:%M %p"));
    assert!(!is_valid_clock_format("%Q"));
    assert!(!is_valid_clock_format(""));
}

#[test]
fn unpinning_everything_survives_a_reload() {
    let path = temp_dir("nopins").join("config.toml");
    let config = Config {
        pinned: Vec::new(),
        ..Config::default()
    };
    save(&path, &config).unwrap();
    assert!(
        load_or_create(&path)
            .unwrap()
            .into_config()
            .pinned
            .is_empty()
    );
}

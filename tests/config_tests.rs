//! Config tests (filled in during phase 5).

use haumea_dock::cli;

#[test]
fn config_flag_reaches_cli() {
    let cli = cli::parse(["--config", "test.toml"]).unwrap();
    assert_eq!(
        cli.config.as_deref(),
        Some(std::path::Path::new("test.toml"))
    );
}

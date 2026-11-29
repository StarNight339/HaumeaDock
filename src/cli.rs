//! Command-line flags (plan.md §9.2).

use std::path::PathBuf;

pub const USAGE: &str = "\
Usage: haumea-dock [OPTIONS]

Options:
  --fake             Use fake window data instead of Win32
  --debug            Open the debug panel
  --dump-windows     Print all top-level windows and filter results, then exit
  --config <PATH>    Use a different config file
  -h, --help         Show this help";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cli {
    pub fake: bool,
    pub debug: bool,
    pub dump_windows: bool,
    pub config: Option<PathBuf>,
    pub help: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CliError {
    #[error("unknown option `{0}`")]
    Unknown(String),
    #[error("option `{0}` needs a value")]
    MissingValue(&'static str),
}

/// Parses arguments (without the program name).
pub fn parse<I>(args: I) -> Result<Cli, CliError>
where
    I: IntoIterator,
    I::Item: Into<String>,
{
    let mut cli = Cli::default();
    let mut args = args.into_iter().map(Into::into);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--fake" => cli.fake = true,
            "--debug" => cli.debug = true,
            "--dump-windows" => cli.dump_windows = true,
            "-h" | "--help" => cli.help = true,
            "--config" => {
                let value = args.next().ok_or(CliError::MissingValue("--config"))?;
                cli.config = Some(PathBuf::from(value));
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--config=") {
                    cli.config = Some(PathBuf::from(value));
                } else {
                    return Err(CliError::Unknown(arg));
                }
            }
        }
    }
    Ok(cli)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_args_give_defaults() {
        assert_eq!(parse(Vec::<String>::new()), Ok(Cli::default()));
    }

    #[test]
    fn parses_all_flags() {
        let cli = parse(["--fake", "--debug", "--dump-windows", "--config", "a.toml"]).unwrap();
        assert!(cli.fake && cli.debug && cli.dump_windows);
        assert_eq!(cli.config, Some(PathBuf::from("a.toml")));
    }

    #[test]
    fn config_with_equals() {
        let cli = parse(["--config=b.toml"]).unwrap();
        assert_eq!(cli.config, Some(PathBuf::from("b.toml")));
    }

    #[test]
    fn config_without_value_is_error() {
        assert_eq!(parse(["--config"]), Err(CliError::MissingValue("--config")));
    }

    #[test]
    fn unknown_flag_is_error() {
        assert_eq!(parse(["--bogus"]), Err(CliError::Unknown("--bogus".into())));
    }
}

use std::path::PathBuf;
use std::time::Duration;

pub const USAGE: &str = "\
Usage: helsesjekker [OPTIONS] <config.toml>

Checks the targets in <config.toml> and prints the results as JSON.

Options:
  -i, --interval <SECONDS>  Keep checking, pausing SECONDS between rounds.
                            Prints one JSON array per line. Stop with Ctrl+C.
  -h, --help                Show this help.
  -V, --version             Show the version.

Exit codes:
  0  all targets are up
  1  at least one target is unhealthy or unreachable
  2  usage or configuration error";

/// Hva brukeren ba programmet om.
#[derive(Debug, PartialEq)]
pub enum Command {
    Run(Options),
    Help,
    Version,
}

#[derive(Debug, PartialEq)]
pub struct Options {
    pub config: PathBuf,
    /// Pause mellom rundene. `None` betyr én enkelt kjøring.
    pub interval: Option<Duration>,
}

/// Tolker kommandolinjen (uten programnavnet). Feilmeldingen er klar til å skrives ut.
pub fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut config: Option<PathBuf> = None;
    let mut interval: Option<Duration> = None;
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--interval=") {
            interval = Some(parse_interval(value)?);
            continue;
        }

        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "-i" | "--interval" => {
                let value = args.next().ok_or("--interval needs a value in seconds")?;
                interval = Some(parse_interval(&value)?);
            }
            _ if arg.starts_with('-') => return Err(format!("unknown option: {arg}")),
            _ => {
                if config.is_some() {
                    return Err(format!("unexpected extra argument: {arg}"));
                }
                config = Some(PathBuf::from(arg));
            }
        }
    }

    let config = config.ok_or("missing config file")?;
    Ok(Command::Run(Options { config, interval }))
}

fn parse_interval(value: &str) -> Result<Duration, String> {
    match value.parse::<u64>() {
        Ok(seconds) if seconds >= 1 => Ok(Duration::from_secs(seconds)),
        _ => Err(format!(
            "--interval must be a whole number of seconds, at least 1 (got \"{value}\")"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(|arg| arg.to_string()))
    }

    fn run(config: &str, interval: Option<u64>) -> Command {
        Command::Run(Options {
            config: PathBuf::from(config),
            interval: interval.map(Duration::from_secs),
        })
    }

    #[test]
    fn config_file_only_runs_once() {
        assert_eq!(parse(&["targets.toml"]), Ok(run("targets.toml", None)));
    }

    #[test]
    fn interval_with_separate_value() {
        assert_eq!(
            parse(&["--interval", "30", "targets.toml"]),
            Ok(run("targets.toml", Some(30)))
        );
        assert_eq!(
            parse(&["-i", "5", "targets.toml"]),
            Ok(run("targets.toml", Some(5)))
        );
    }

    #[test]
    fn interval_with_equals_sign() {
        assert_eq!(
            parse(&["targets.toml", "--interval=60"]),
            Ok(run("targets.toml", Some(60)))
        );
    }

    #[test]
    fn help_and_version_win_wherever_they_appear() {
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert_eq!(parse(&["targets.toml", "-h"]), Ok(Command::Help));
        assert_eq!(parse(&["--version"]), Ok(Command::Version));
        assert_eq!(parse(&["-V"]), Ok(Command::Version));
    }

    #[test]
    fn missing_config_file_is_an_error() {
        assert!(parse(&[]).unwrap_err().contains("missing config file"));
        assert!(
            parse(&["--interval", "10"])
                .unwrap_err()
                .contains("missing config file")
        );
    }

    #[test]
    fn interval_without_value_is_an_error() {
        assert!(
            parse(&["targets.toml", "--interval"])
                .unwrap_err()
                .contains("needs a value")
        );
    }

    #[test]
    fn interval_must_be_a_positive_whole_number() {
        for bad in ["0", "-3", "abc", "1.5", ""] {
            let err = parse(&["targets.toml", "--interval", bad]).unwrap_err();
            assert!(
                err.contains("whole number of seconds"),
                "for {bad:?}: {err}"
            );
        }
    }

    #[test]
    fn unknown_option_is_an_error() {
        assert!(
            parse(&["--nope", "targets.toml"])
                .unwrap_err()
                .contains("unknown option: --nope")
        );
    }

    #[test]
    fn two_config_files_is_an_error() {
        assert!(
            parse(&["a.toml", "b.toml"])
                .unwrap_err()
                .contains("unexpected extra argument: b.toml")
        );
    }

    #[test]
    fn usage_mentions_every_option() {
        for option in ["--interval", "--help", "--version"] {
            assert!(USAGE.contains(option), "usage is missing {option}");
        }
    }
}

use std::env;
use std::process::ExitCode;
use std::time::Duration;

use helsesjekker::args::{self, Command, Options};
use helsesjekker::config::Config;
use helsesjekker::model::CheckResult;
use helsesjekker::probe::{DEFAULT_USER_AGENT, HttpProbe};
use helsesjekker::{reporter, runner};

#[tokio::main]
async fn main() -> ExitCode {
    let raw_args = env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned());

    let options = match args::parse_args(raw_args) {
        Ok(Command::Run(options)) => options,
        Ok(Command::Help) => {
            println!("{}", args::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
            println!("helsesjekker {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("{message}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };

    match run(options).await {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

/// Setter opp og kjører. `Err` betyr feil i bruk eller konfigurasjon (exit-kode 2).
async fn run(options: Options) -> Result<u8, String> {
    let config = Config::load(&options.config).map_err(|err| err.to_string())?;

    let user_agent = config.user_agent.as_deref().unwrap_or(DEFAULT_USER_AGENT);
    let probe = HttpProbe::with_user_agent(config.timeout(), config.slow_after(), user_agent)
        .map_err(|err| format!("could not build HTTP client: {err}"))?
        .with_max_redirects(config.max_redirects)
        .with_cert_warn_days(config.cert_warn_days);

    match options.interval {
        None => run_once(&probe, &config).await,
        Some(interval) => watch(&probe, &config, interval).await,
    }
}

async fn run_once(probe: &HttpProbe, config: &Config) -> Result<u8, String> {
    let results = runner::run_checks(probe, &config.targets, config.concurrency).await;

    let json =
        reporter::to_json(&results).map_err(|err| format!("could not serialize results: {err}"))?;
    println!("{json}");
    eprintln!("{}", reporter::summary(&results));

    Ok(reporter::exit_code(&results))
}

/// Overvåkingsmodus: kjører runde etter runde til brukeren trykker Ctrl+C.
/// Hver runde skrives som én JSON-linje til stdout. Exit-koden følger den siste fullførte runden.
async fn watch(probe: &HttpProbe, config: &Config, interval: Duration) -> Result<u8, String> {
    let mut ctrl_c = std::pin::pin!(tokio::signal::ctrl_c());
    let mut last_code = 0;

    loop {
        let results: Vec<CheckResult> = tokio::select! {
            results = runner::run_checks(probe, &config.targets, config.concurrency) => results,
            _ = &mut ctrl_c => break,
        };

        let line = reporter::to_json_line(&results)
            .map_err(|err| format!("could not serialize results: {err}"))?;
        println!("{line}");
        eprintln!("{}", reporter::summary(&results));
        last_code = reporter::exit_code(&results);

        tokio::select! {
            _ = tokio::time::sleep(interval) => {}
            _ = &mut ctrl_c => break,
        }
    }

    eprintln!("stopped");
    Ok(last_code)
}

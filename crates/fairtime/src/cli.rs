use crate::{load_config, plan, render_text};
use clap::{Parser, ValueEnum};
use std::{path::PathBuf, process::ExitCode};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// TOML file describing participants and preferred local hours.
    config: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
    format: OutputFormat,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
}

fn run_cli(cli: Cli) -> ExitCode {
    match run(cli) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("fairtime: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<String, Box<dyn std::error::Error>> {
    let config = load_config(&cli.config)?;
    let plan = plan(&config)?;
    match cli.format {
        OutputFormat::Text => Ok(render_text(&plan)),
        OutputFormat::Json => Ok(format!("{}\n", serde_json::to_string_pretty(&plan)?)),
    }
}

/// Argument schema used by the kit and standalone binary.
#[must_use]
pub fn command() -> clap::Command {
    <Cli as clap::CommandFactory>::command()
}

/// Execute arguments validated against this tool's schema.
pub fn run_matches(matches: &clap::ArgMatches) -> std::process::ExitCode {
    match <Cli as clap::FromArgMatches>::from_arg_matches(matches) {
        Ok(cli) => std::process::Termination::report(run_cli(cli)),
        Err(error) => {
            let _ = error.print();
            std::process::ExitCode::from(2)
        }
    }
}

/// Run the original standalone command.
pub fn entry() -> std::process::ExitCode {
    run_matches(&command().get_matches())
}

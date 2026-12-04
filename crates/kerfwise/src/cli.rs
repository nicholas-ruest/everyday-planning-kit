use crate::{plan, Project};
use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(version, about = "Plan kerf-aware one-dimensional stock cuts")]
struct Cli {
    /// TOML project file.
    project: PathBuf,

    /// Terminal output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Also write a standalone SVG cutting sheet.
    #[arg(long)]
    svg: Option<PathBuf>,

    /// Maximum expanded part count for exact branch-and-bound search.
    #[arg(long, default_value_t = 18)]
    exact_limit: usize,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Text,
    Json,
}

fn run_cli(cli: Cli) -> std::process::ExitCode {
    if let Err(error) = run(cli) {
        eprintln!("error: {error}");
        return std::process::ExitCode::from(2);
    }
    std::process::ExitCode::SUCCESS
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let input = std::fs::read_to_string(&cli.project)?;
    let project = Project::from_toml(&input)?;
    let result = plan(&project, cli.exact_limit)?;
    match cli.format {
        Format::Text => print!("{}", result.render_text()),
        Format::Json => println!("{}", serde_json::to_string_pretty(&result)?),
    }
    if let Some(path) = cli.svg {
        std::fs::write(&path, result.render_svg())?;
        eprintln!("wrote {}", path.display());
    }
    Ok(())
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

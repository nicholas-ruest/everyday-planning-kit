use crate::{load_manifest, optimize, render_markdown, render_text};
use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// TOML packing manifest.
    manifest: PathBuf,

    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Write to a file instead of stdout.
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Replace an existing output file.
    #[arg(long, requires = "output")]
    force: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
    Markdown,
}

fn run_cli(cli: Args) -> std::process::ExitCode {
    if let Err(error) = run(cli) {
        eprintln!("error: {error}");
        return std::process::ExitCode::from(1);
    }
    std::process::ExitCode::SUCCESS
}

fn run(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    let manifest = load_manifest(&args.manifest)?;
    let plan = optimize(&manifest)?;
    let output = match args.format {
        Format::Text => render_text(&plan),
        Format::Json => format!("{}\n", serde_json::to_string_pretty(&plan)?),
        Format::Markdown => render_markdown(&plan),
    };
    if let Some(path) = args.output {
        let mut options = std::fs::OpenOptions::new();
        options.write(true);
        if args.force {
            options.create(true).truncate(true);
        } else {
            options.create_new(true);
        }
        options.open(&path)?.write_all(output.as_bytes())?;
    } else {
        print!("{output}");
    }
    Ok(())
}

use std::io::Write as _;

/// Argument schema used by the kit and standalone binary.
#[must_use]
pub fn command() -> clap::Command {
    <Args as clap::CommandFactory>::command()
}

/// Execute arguments validated against this tool's schema.
pub fn run_matches(matches: &clap::ArgMatches) -> std::process::ExitCode {
    match <Args as clap::FromArgMatches>::from_arg_matches(matches) {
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

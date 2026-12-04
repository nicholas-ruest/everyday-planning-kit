use crate::{plan_layouts, render_svg, Plan};
use clap::Parser;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(version, about = "Plan and compare gallery-wall layouts")]
struct Cli {
    /// TOML file describing the wall and frames.
    #[arg(short, long)]
    input: PathBuf,

    /// Destination for the self-contained SVG comparison sheet.
    #[arg(long, default_value = "wall-loom.svg")]
    svg: PathBuf,

    /// Optional destination for the machine-readable JSON report.
    #[arg(long)]
    json: Option<PathBuf>,

    /// Number of distinct ranked candidates to retain.
    #[arg(short = 'n', long, default_value_t = 5)]
    candidates: usize,
}

fn run_cli(cli: Cli) -> std::process::ExitCode {
    if let Err(error) = run(cli) {
        eprintln!("wall-loom: {error}");
        return std::process::ExitCode::from(1);
    }
    std::process::ExitCode::SUCCESS
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    let source = fs::read_to_string(&cli.input)?;
    let plan: Plan = toml::from_str(&source)?;
    let report = plan_layouts(&plan, cli.candidates)?;

    fs::write(&cli.svg, render_svg(&report))?;
    if let Some(json_path) = &cli.json {
        fs::write(json_path, serde_json::to_string_pretty(&report)? + "\n")?;
    }

    let best = &report.candidates[0];
    println!(
        "planned {} candidate(s); best score {:.1}, {} rows, {:.0} × {:.0} mm; wrote {}{}",
        report.candidates.len(),
        best.score,
        best.rows,
        best.layout_width_mm,
        best.layout_height_mm,
        cli.svg.display(),
        cli.json
            .as_ref()
            .map(|path| format!(" and {}", path.display()))
            .unwrap_or_default()
    );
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

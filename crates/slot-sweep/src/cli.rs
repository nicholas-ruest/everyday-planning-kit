use crate::{AnalysisReport, Decision, parse_policy, read_reservations};
use clap::{Parser, ValueEnum};
use std::fs::File;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// TOML file declaring each pool's capacity.
    #[arg(long)]
    policy: PathBuf,

    /// JSONL reservation file, or '-' to read from stdin.
    #[arg(long)]
    reservations: PathBuf,

    /// Output format.
    #[arg(long, default_value = "text")]
    format: OutputFormat,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
}

fn run_cli(cli: Cli) -> ExitCode {
    match run(cli) {
        Ok(decision) => match decision {
            Decision::WithinCapacity => ExitCode::SUCCESS,
            Decision::OverCapacity | Decision::Invalid => ExitCode::from(2),
        },
        Err(error) => {
            eprintln!("slot-sweep: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<Decision, Box<dyn std::error::Error>> {
    let policy_text = std::fs::read_to_string(&cli.policy)?;
    let policy = parse_policy(&policy_text)?;
    let reservations = if cli.reservations == Path::new("-") {
        read_reservations(BufReader::new(io::stdin().lock()))?
    } else {
        read_reservations(BufReader::new(File::open(&cli.reservations)?))?
    };
    let report = crate::analyze(&policy, &reservations)?;

    match cli.format {
        OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&report)?),
        OutputFormat::Text => print_text(&report),
    }
    Ok(report.decision)
}

fn print_text(report: &AnalysisReport) {
    println!("decision: {:?}", report.decision);
    println!("reservations: {}", report.reservation_count);
    for pool in &report.pool_reports {
        println!(
            "pool {}: capacity={} peak={} occupied_ms={} utilization_unit_ms={} breaches={}",
            pool.pool,
            pool.capacity,
            pool.peak_units,
            pool.occupied_milliseconds,
            pool.utilization_unit_milliseconds,
            pool.breach_segments.len()
        );
        for breach in &pool.breach_segments {
            println!(
                "  breach {}..{} used={} excess={} active={}",
                breach.start.to_rfc3339(),
                breach.end.to_rfc3339(),
                breach.used_units,
                breach.excess_units,
                breach.active_reservations.join(",")
            );
        }
    }
    for finding in &report.findings {
        let id = finding.reservation_id.as_deref().unwrap_or("-");
        println!(
            "finding {} reservation={}: {}",
            finding.code, id, finding.message
        );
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

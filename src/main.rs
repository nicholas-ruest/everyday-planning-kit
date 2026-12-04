use std::process::ExitCode;

fn main() -> ExitCode {
    let command = clap::Command::new("everyday-planning-kit")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Everyday Planning Kit: 5 tools, one Rust executable")
        .subcommand_required(true)
        .arg_required_else_help(true);
    let command = command.subcommand(fairtime::cli::command().name("fairtime"));
    let command = command.subcommand(slot_sweep::cli::command().name("slot-sweep"));
    let command = command.subcommand(carry_fit::cli::command().name("carry-fit"));
    let command = command.subcommand(kerfwise::cli::command().name("kerfwise"));
    let command = command.subcommand(wall_loom::cli::command().name("wall-loom"));
    let matches = command.get_matches();
    match matches.subcommand() {
        Some(("fairtime", args)) => fairtime::cli::run_matches(args),
        Some(("slot-sweep", args)) => slot_sweep::cli::run_matches(args),
        Some(("carry-fit", args)) => carry_fit::cli::run_matches(args),
        Some(("kerfwise", args)) => kerfwise::cli::run_matches(args),
        Some(("wall-loom", args)) => wall_loom::cli::run_matches(args),
        _ => ExitCode::from(2),
    }
}

use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

fn fixture(reservations: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let directory = tempdir().unwrap();
    let policy = directory.path().join("policy.toml");
    let input = directory.path().join("reservations.jsonl");
    fs::write(&policy, "[pools.build]\ncapacity = 4\n").unwrap();
    fs::write(&input, reservations).unwrap();
    (directory, policy, input)
}

#[test]
fn within_capacity_exits_zero() {
    let (_directory, policy, input) = fixture(
        "{\"id\":\"a\",\"pool\":\"build\",\"start\":\"2026-10-12T10:00:00Z\",\"end\":\"2026-10-12T10:05:00Z\",\"units\":4}\n",
    );
    kit_command()
        .args([
            "--policy",
            policy.to_str().unwrap(),
            "--reservations",
            input.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("decision: WithinCapacity"));
}

#[test]
fn breach_exits_two_and_emits_machine_readable_segment() {
    let (_directory, policy, input) = fixture(
        "{\"id\":\"a\",\"pool\":\"build\",\"start\":\"2026-10-12T10:00:00Z\",\"end\":\"2026-10-12T10:10:00Z\",\"units\":3}\n{\"id\":\"b\",\"pool\":\"build\",\"start\":\"2026-10-12T10:04:00Z\",\"end\":\"2026-10-12T10:07:00Z\",\"units\":2}\n",
    );
    kit_command()
        .args([
            "--policy",
            policy.to_str().unwrap(),
            "--reservations",
            input.to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .code(2)
        .stdout(predicate::str::contains("\"decision\": \"over_capacity\""))
        .stdout(predicate::str::contains("\"excess_units\": 1"));
}

#[test]
fn malformed_input_is_an_operational_error() {
    let (_directory, policy, input) = fixture("not json\n");
    kit_command()
        .args([
            "--policy",
            policy.to_str().unwrap(),
            "--reservations",
            input.to_str().unwrap(),
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("line 1: invalid reservation JSON"));
}

fn kit_command() -> assert_cmd::Command {
    let mut command = assert_cmd::Command::new(env!("CARGO_BIN_EXE_everyday-planning-kit"));
    command
        .arg("slot-sweep")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/crates/slot-sweep"));
    command
}

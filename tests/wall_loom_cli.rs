use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn cli_writes_svg_and_json() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after Unix epoch")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!("wall-loom-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&directory).expect("temporary directory should be created");
    let svg = directory.join("layout.svg");
    let json = directory.join("layout.json");

    let output = kit_command()
        .args([
            "--input",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/crates/wall-loom/examples/living-room.toml"
            ),
            "--svg",
            svg.to_str().expect("UTF-8 temp path"),
            "--json",
            json.to_str().expect("UTF-8 temp path"),
            "--candidates",
            "3",
        ])
        .output()
        .expect("binary should run");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("planned 3 candidate(s)"));
    assert!(
        fs::read_to_string(&svg)
            .expect("SVG should exist")
            .contains("<svg")
    );
    let report = fs::read_to_string(&json).expect("JSON should exist");
    assert!(report.contains("\"candidates\""));

    fs::remove_dir_all(directory).expect("temporary directory should be removed");
}

#[test]
fn cli_fails_cleanly_for_invalid_input() {
    let output = kit_command()
        .args(["--input", "tests/fixtures/missing.toml"])
        .output()
        .expect("binary should run");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("wall-loom:"));
}

fn kit_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_everyday-planning-kit"));
    command
        .arg("wall-loom")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/crates/wall-loom"));
    command
}

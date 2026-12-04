use std::process::Command;

#[test]
fn example_config_runs_in_text_and_json_modes() {
    let config = format!(
        "{}/examples/global-team.toml",
        concat!(env!("CARGO_MANIFEST_DIR"), "/crates/fairtime")
    );

    let text = kit_command()
        .arg(&config)
        .output()
        .expect("text invocation should run");
    assert!(text.status.success());
    assert!(String::from_utf8_lossy(&text.stdout).contains("Global design review"));

    let json = kit_command()
        .args([&config, "--format", "json"])
        .output()
        .expect("JSON invocation should run");
    assert!(json.status.success());
    let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(value["meetings"].as_array().unwrap().len(), 4);
}

#[test]
fn invalid_config_returns_a_useful_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("bad.toml");
    std::fs::write(&path, "participants = []\n").unwrap();

    let output = kit_command()
        .arg(path)
        .output()
        .expect("invalid invocation should run");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("at least one participant"));
}

fn kit_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_everyday-planning-kit"));
    command
        .arg("fairtime")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/crates/fairtime"));
    command
}

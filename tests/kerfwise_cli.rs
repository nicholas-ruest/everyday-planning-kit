use std::process::Command;

#[test]
fn documented_example_runs_in_text_and_json_modes() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/crates/kerfwise");
    let input = format!("{root}/examples/bookshelf.toml");

    let text = kit_command().arg(&input).output().expect("run text mode");
    assert!(text.status.success());
    assert!(String::from_utf8_lossy(&text.stdout).contains("kerfwise plan"));

    let json = kit_command()
        .args([&input, "--format", "json"])
        .output()
        .expect("run json mode");
    assert!(json.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&json.stdout).expect("valid JSON");
    assert!(
        parsed["boards"]
            .as_array()
            .is_some_and(|boards| !boards.is_empty())
    );
}

#[test]
fn cli_writes_svg_file() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/crates/kerfwise");
    let input = format!("{root}/examples/bookshelf.toml");
    let directory = tempfile::tempdir().expect("temp directory");
    let svg = directory.path().join("plan.svg");

    let output = kit_command()
        .arg(input)
        .arg("--svg")
        .arg(&svg)
        .output()
        .expect("run SVG mode");
    assert!(output.status.success());
    let rendered = std::fs::read_to_string(svg).expect("SVG output");
    assert!(rendered.starts_with("<svg"));
    assert!(rendered.contains("Kerfwise cutting plan"));
}

fn kit_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_everyday-planning-kit"));
    command
        .arg("kerfwise")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/crates/kerfwise"));
    command
}

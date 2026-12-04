# Everyday Planning Kit

**5 tools. One install. One Rust executable.**

Plan fair meeting rotations, resource reservations, packing lists, material cuts and gallery-wall arrangements.

Every subcommand calls its Rust library in-process. No child tool binaries or shell dispatch are required. The original standalone binaries, examples, tests and license notices remain available under `crates/`.

## Install the review branch

Until the initial implementation PR is merged:

```bash
cargo install --git https://github.com/nicholas-ruest/everyday-planning-kit \
  --branch feat/combined-cli --locked everyday-planning-kit
everyday-planning-kit --help
```

From a checkout:

```bash
cargo install --path . --locked
everyday-planning-kit fairtime --help
```

After merge, the Git install command can omit `--branch feat/combined-cli`. The pinned and tested toolchain is Rust 1.100.1. Existing component MSRV declarations are retained, but this integration does not independently certify every older toolchain.

## Commands

| Command | Responsibility and original usage |
|---|---|
| `everyday-planning-kit fairtime` | [Plan fair rotating meeting times across UTC offsets](crates/fairtime/README.md) |
| `everyday-planning-kit slot-sweep` | [Exact capacity analysis for timestamped resource reservations](crates/slot-sweep/README.md) |
| `everyday-planning-kit carry-fit` | [Exact constraint-aware packing-list optimizer](crates/carry-fit/README.md) |
| `everyday-planning-kit kerfwise` | [Deterministic one-dimensional stock cutting plans with kerf-aware SVG sheets](crates/kerfwise/README.md) |
| `everyday-planning-kit wall-loom` | [Plan balanced gallery-wall layouts and render dimensioned SVG previews](crates/wall-loom/README.md) |

Append `--help` to any subcommand. All original flags, defaults, input formats, output formats and verdict exit codes are retained. Root `--version` reports the kit version; a tool's `--version` reports its component version. Files are resolved relative to the caller's working directory.

Original documentation shows standalone invocations. Replace the leading tool name with `everyday-planning-kit <tool-name>` and run examples from that tool's directory, or adjust example paths to `crates/<tool-name>/examples/`. Standalone development remains possible using `cargo run -p <tool-name> -- <arguments>`.

## Scope

Each planner works from its own supplied assumptions and format. Results are planning aids; packing capacity, material cuts and scheduling constraints retain their original models and limitations.

There is no universal pipeline or shared result schema in this release. Review each command's schema before joining inputs and outputs. New cross-tool workflows can be added without changing the standalone domain algorithms.

## Architecture

Each component exports `cli::command()` and `cli::run_matches()`. The root executable combines the Clap schemas and dispatches parsed arguments directly to the matching adapter. The standalone executable calls that same adapter. Existing process exit behavior is returned as Rust exit codes, preserving command results without terminating a library caller.

The domain libraries are copied from the immutable revisions in [docs/sources.json](docs/sources.json), with only the CLI module export added. Release optimization settings are centralized at the workspace root. Deprecated binary lookup helpers in upstream CLI tests are modernized without weakening their assertions.

## Verify

```bash
bash scripts/check.sh
cargo build --release --locked -p everyday-planning-kit
```

The suite includes original unit and standalone CLI tests, equivalent scenarios through the combined executable, help for every subcommand and unknown-command rejection. Tests exercise actual outputs and failure paths, not just argument parsing. The GitHub Actions workflow runs the same checks and builds a Linux executable artifact. See [validation](docs/validation.md) for local results.

## Provenance and rollback

Original repositories remain unchanged. Adoption can be reversed by reinstalling the original standalone tools; no service, database or data migration is introduced. This manually requested consolidation creates no schedules, agents or deployments.

MIT licensed integration; original MIT and dual MIT/Apache-2.0 notices are preserved per component. See [source revisions](docs/sources.json) and each crate's license files.

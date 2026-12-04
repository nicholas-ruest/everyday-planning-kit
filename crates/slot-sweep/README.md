# slot-sweep

`slot-sweep` is a small Rust CLI and library for answering an operational question exactly: **when did timestamped reservations exceed a resource pool's capacity?**

It reads JSONL reservations, applies half-open `[start, end)` time semantics, and reports deterministic peak usage, occupied time, unit-time utilization, and every constant-usage breach segment with its active reservation IDs. That makes it useful for CI runners, GPU pools, lab equipment, licenses, maintenance windows, and batch schedulers.

## Install

Rust 1.85 or newer is required.

```console
cargo install --git https://github.com/nicholas-ruest/slot-sweep
```

Or build a checkout:

```console
cargo build --release
```

## Use

Declare capacities in TOML:

```toml
[pools.build]
capacity = 4

[pools.gpu]
capacity = 8
```

Provide one reservation per JSONL line. Timestamps must be RFC 3339 and `units` must be positive:

```json
{"id":"compile-a","pool":"build","start":"2026-10-12T10:00:00Z","end":"2026-10-12T10:10:00Z","units":3}
{"id":"compile-b","pool":"build","start":"2026-10-12T10:04:00Z","end":"2026-10-12T10:07:00Z","units":2}
```

Run the analysis:

```console
slot-sweep --policy examples/policy.toml --reservations examples/reservations.jsonl
```

The example exits `2` because `build` uses five units from 10:04 through 10:07 while its capacity is four. Use `--format json` for CI or downstream processing, and `--reservations -` to read JSONL from standard input.

Exit codes are stable:

- `0`: all valid reservations fit.
- `2`: at least one capacity breach or semantic input finding.
- `1`: an operational or parsing error prevented analysis.

## Semantics

- Intervals are half-open: a reservation ending at 10:05 does not overlap one starting at 10:05.
- IDs must be globally unique. Unknown pools, zero units, invalid ranges, and zero-capacity pools produce an `invalid` decision.
- Invalid reservations are excluded from utilization calculations but remain visible as findings.
- Output ordering is deterministic; no wall-clock timestamp is embedded in a report.
- Durations use integer milliseconds. Sub-millisecond occupancy is therefore rounded down.

`slot-sweep` analyzes declared reservations offline. It does not query a scheduler, infer missing work, reserve resources, or prove that the source log is complete.

## Verify

```console
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## License

MIT

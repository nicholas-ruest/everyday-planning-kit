# wall-loom

`wall-loom` is a local Rust gallery-wall planner. Describe a wall and your frame sizes in TOML; it ranks distinct feasible arrangements and renders them together as a dimensioned, self-contained SVG comparison sheet. A JSON report is available for other tools.

It is useful before putting holes in a wall: the preview makes the required edge clearance, frame order, layout footprint, and alternatives visible at once.

![Five ranked gallery-wall layouts](examples/living-room.svg)

## Install

```bash
cargo install --git https://github.com/nicholas-ruest/wall-loom
```

Or clone the repository and run it directly with stable Rust 1.85 or newer:

```bash
cargo run --release -- \
  --input examples/living-room.toml \
  --svg living-room.svg \
  --json living-room.json \
  --candidates 5
```

Open `living-room.svg` in any browser. Measurements are millimetres.

## Input

```toml
[wall]
title = "Living Room"
width_mm = 3600
height_mm = 2400
margin_mm = 260
gap_mm = 90

[[frames]]
id = "Atlas"
width_mm = 610
height_mm = 810

[[frames]]
id = "Coast"
width_mm = 760
height_mm = 510
```

Frame IDs must be unique. All dimensions are outside dimensions, so include the physical frame rather than only the artwork.

## How ranking works

The planner tries deterministic orderings (input, reverse, area, width, height, and aspect ratio) across every possible row count. It rejects layouts that violate the wall margin, centres each feasible layout, removes geometrical duplicates, and ranks the remainder by packing density, fit to the available wall aspect ratio, and row balance.

This is a planning aid, not a structural or installation guarantee. It does not locate studs, account for hanging hardware offsets, rotate frames, or test arbitrary permutations. Check physical measurements and mounting requirements before drilling.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

The implementation forbids unsafe Rust. CI repeats the checks on stable Rust and the declared Rust 1.85 minimum.

## License

MIT

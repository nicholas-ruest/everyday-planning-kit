#![forbid(unsafe_code)]
//! Gallery-wall layout planning and SVG rendering.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use thiserror::Error;

const EPSILON: f64 = 1e-6;

/// Input document for a gallery-wall plan.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// Available wall area and spacing rules.
    pub wall: Wall,
    /// Frames to arrange.
    pub frames: Vec<Frame>,
}

/// Wall geometry and layout rules, measured in millimetres.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    /// Friendly title used in reports.
    pub title: String,
    /// Full usable wall width.
    pub width_mm: f64,
    /// Full usable wall height.
    pub height_mm: f64,
    /// Clearance held on every wall edge.
    pub margin_mm: f64,
    /// Minimum horizontal and vertical gap between frames.
    pub gap_mm: f64,
}

/// A rectangular frame, measured in millimetres.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// Stable identifier printed in the preview.
    pub id: String,
    /// Outside frame width.
    pub width_mm: f64,
    /// Outside frame height.
    pub height_mm: f64,
}

/// A positioned frame in wall coordinates.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Placement {
    /// Frame identifier.
    pub id: String,
    /// Distance from the wall's left edge.
    pub x_mm: f64,
    /// Distance from the wall's top edge.
    pub y_mm: f64,
    /// Frame width.
    pub width_mm: f64,
    /// Frame height.
    pub height_mm: f64,
}

/// One feasible layout candidate.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Candidate {
    /// Deterministic ordering heuristic used for this layout.
    pub strategy: String,
    /// Number of rows.
    pub rows: usize,
    /// Higher is better, in the inclusive range 0 to 100.
    pub score: f64,
    /// Bounding-box width around all frames.
    pub layout_width_mm: f64,
    /// Bounding-box height around all frames.
    pub layout_height_mm: f64,
    /// Final wall coordinates for each frame.
    pub placements: Vec<Placement>,
}

/// Serializable result containing ranked feasible candidates.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlanReport {
    /// Source wall title.
    pub title: String,
    /// Wall width.
    pub wall_width_mm: f64,
    /// Wall height.
    pub wall_height_mm: f64,
    /// Edge clearance.
    pub margin_mm: f64,
    /// Inter-frame gap.
    pub gap_mm: f64,
    /// Best-first unique candidates.
    pub candidates: Vec<Candidate>,
}

/// Failures caused by invalid or infeasible plans.
#[derive(Debug, Error, PartialEq)]
pub enum PlanError {
    /// Input geometry or identifiers are invalid.
    #[error("invalid plan: {0}")]
    Invalid(String),
    /// No candidate fits within the available wall.
    #[error("no layout fits inside the wall after applying margins and gaps")]
    Infeasible,
}

/// Validates a plan and returns a ranked set of distinct feasible layouts.
///
/// # Errors
///
/// Returns [`PlanError::Invalid`] for malformed geometry or duplicate frame IDs,
/// and [`PlanError::Infeasible`] when none of the generated layouts fit.
pub fn plan_layouts(plan: &Plan, candidate_limit: usize) -> Result<PlanReport, PlanError> {
    validate(plan, candidate_limit)?;
    let inner_width = plan.wall.width_mm - 2.0 * plan.wall.margin_mm;
    let inner_height = plan.wall.height_mm - 2.0 * plan.wall.margin_mm;

    let orders = candidate_orders(&plan.frames);
    let mut generated = Vec::new();
    for (strategy, order) in orders {
        for rows in 1..=plan.frames.len() {
            if let Some(candidate) = build_candidate(
                &strategy,
                &order,
                rows,
                &plan.wall,
                inner_width,
                inner_height,
            ) {
                generated.push(candidate);
            }
        }
    }

    generated.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.rows.cmp(&right.rows))
            .then_with(|| left.strategy.cmp(&right.strategy))
    });

    let mut seen = BTreeSet::new();
    generated.retain(|candidate| seen.insert(candidate_key(candidate)));
    generated.truncate(candidate_limit);
    if generated.is_empty() {
        return Err(PlanError::Infeasible);
    }

    Ok(PlanReport {
        title: plan.wall.title.clone(),
        wall_width_mm: plan.wall.width_mm,
        wall_height_mm: plan.wall.height_mm,
        margin_mm: plan.wall.margin_mm,
        gap_mm: plan.wall.gap_mm,
        candidates: generated,
    })
}

fn validate(plan: &Plan, candidate_limit: usize) -> Result<(), PlanError> {
    if plan.wall.title.trim().is_empty() {
        return Err(PlanError::Invalid("wall title cannot be empty".into()));
    }
    for (name, value) in [
        ("wall width", plan.wall.width_mm),
        ("wall height", plan.wall.height_mm),
    ] {
        if !value.is_finite() || value <= 0.0 {
            return Err(PlanError::Invalid(format!(
                "{name} must be a positive finite number"
            )));
        }
    }
    for (name, value) in [("margin", plan.wall.margin_mm), ("gap", plan.wall.gap_mm)] {
        if !value.is_finite() || value < 0.0 {
            return Err(PlanError::Invalid(format!(
                "{name} must be a non-negative finite number"
            )));
        }
    }
    if 2.0 * plan.wall.margin_mm >= plan.wall.width_mm
        || 2.0 * plan.wall.margin_mm >= plan.wall.height_mm
    {
        return Err(PlanError::Invalid(
            "margin leaves no usable wall area".into(),
        ));
    }
    if plan.frames.is_empty() {
        return Err(PlanError::Invalid("at least one frame is required".into()));
    }
    if plan.frames.len() > 64 {
        return Err(PlanError::Invalid("at most 64 frames are supported".into()));
    }
    if candidate_limit == 0 || candidate_limit > 20 {
        return Err(PlanError::Invalid(
            "candidate limit must be between 1 and 20".into(),
        ));
    }
    let mut ids = BTreeSet::new();
    for frame in &plan.frames {
        if frame.id.trim().is_empty() {
            return Err(PlanError::Invalid("frame ID cannot be empty".into()));
        }
        if !ids.insert(frame.id.as_str()) {
            return Err(PlanError::Invalid(format!(
                "duplicate frame ID: {}",
                frame.id
            )));
        }
        if !frame.width_mm.is_finite()
            || frame.width_mm <= 0.0
            || !frame.height_mm.is_finite()
            || frame.height_mm <= 0.0
        {
            return Err(PlanError::Invalid(format!(
                "frame {} dimensions must be positive finite numbers",
                frame.id
            )));
        }
    }
    Ok(())
}

fn candidate_orders(frames: &[Frame]) -> Vec<(String, Vec<Frame>)> {
    let mut orders = BTreeMap::new();
    orders.insert("input".to_string(), frames.to_vec());

    let mut variants = [
        ("area-desc", frames.to_vec()),
        ("height-desc", frames.to_vec()),
        ("width-desc", frames.to_vec()),
        ("aspect-wide-first", frames.to_vec()),
    ];
    variants[0].1.sort_by(|a, b| {
        (b.width_mm * b.height_mm)
            .total_cmp(&(a.width_mm * a.height_mm))
            .then_with(|| a.id.cmp(&b.id))
    });
    variants[1].1.sort_by(|a, b| {
        b.height_mm
            .total_cmp(&a.height_mm)
            .then_with(|| a.id.cmp(&b.id))
    });
    variants[2].1.sort_by(|a, b| {
        b.width_mm
            .total_cmp(&a.width_mm)
            .then_with(|| a.id.cmp(&b.id))
    });
    variants[3].1.sort_by(|a, b| {
        (b.width_mm / b.height_mm)
            .total_cmp(&(a.width_mm / a.height_mm))
            .then_with(|| a.id.cmp(&b.id))
    });
    for (name, order) in variants {
        orders.insert(name.to_string(), order);
    }

    let mut reversed = frames.to_vec();
    reversed.reverse();
    orders.insert("input-reversed".to_string(), reversed);
    orders.into_iter().collect()
}

fn build_candidate(
    strategy: &str,
    order: &[Frame],
    rows: usize,
    wall: &Wall,
    inner_width: f64,
    inner_height: f64,
) -> Option<Candidate> {
    let chunks = distribute(order.len(), rows);
    let mut row_specs = Vec::new();
    let mut cursor = 0;
    for count in chunks {
        let slice = &order[cursor..cursor + count];
        cursor += count;
        let width = slice.iter().map(|frame| frame.width_mm).sum::<f64>()
            + wall.gap_mm * count.saturating_sub(1) as f64;
        let height = slice
            .iter()
            .map(|frame| frame.height_mm)
            .fold(0.0_f64, f64::max);
        row_specs.push((slice, width, height));
    }

    let layout_width = row_specs
        .iter()
        .map(|(_, width, _)| *width)
        .fold(0.0_f64, f64::max);
    let layout_height = row_specs.iter().map(|(_, _, height)| *height).sum::<f64>()
        + wall.gap_mm * rows.saturating_sub(1) as f64;
    if layout_width > inner_width + EPSILON || layout_height > inner_height + EPSILON {
        return None;
    }

    let start_y = wall.margin_mm + (inner_height - layout_height) / 2.0;
    let mut placements = Vec::with_capacity(order.len());
    let mut y = start_y;
    for (slice, width, row_height) in &row_specs {
        let mut x = wall.margin_mm + (inner_width - width) / 2.0;
        for frame in *slice {
            placements.push(Placement {
                id: frame.id.clone(),
                x_mm: round3(x),
                y_mm: round3(y + (row_height - frame.height_mm) / 2.0),
                width_mm: frame.width_mm,
                height_mm: frame.height_mm,
            });
            x += frame.width_mm + wall.gap_mm;
        }
        y += row_height + wall.gap_mm;
    }

    let frame_area = order
        .iter()
        .map(|frame| frame.width_mm * frame.height_mm)
        .sum::<f64>();
    let density = frame_area / (layout_width * layout_height);
    let wall_aspect = inner_width / inner_height;
    let layout_aspect = layout_width / layout_height;
    let aspect_fit = 1.0 - ((layout_aspect / wall_aspect).ln().abs() / 2.0).min(1.0);
    let widest = row_specs
        .iter()
        .map(|(_, width, _)| *width)
        .fold(0.0_f64, f64::max);
    let narrowest = row_specs
        .iter()
        .map(|(_, width, _)| *width)
        .fold(f64::INFINITY, f64::min);
    let balance = if widest <= EPSILON {
        0.0
    } else {
        1.0 - (widest - narrowest) / widest
    };
    let score = round3(100.0 * (0.55 * density + 0.25 * aspect_fit + 0.20 * balance));

    Some(Candidate {
        strategy: strategy.to_string(),
        rows,
        score,
        layout_width_mm: round3(layout_width),
        layout_height_mm: round3(layout_height),
        placements,
    })
}

fn distribute(items: usize, rows: usize) -> Vec<usize> {
    let base = items / rows;
    let remainder = items % rows;
    (0..rows)
        .map(|index| base + usize::from(index < remainder))
        .collect()
}

fn candidate_key(candidate: &Candidate) -> String {
    let mut placements = candidate.placements.clone();
    placements.sort_by(|a, b| a.id.cmp(&b.id));
    placements
        .iter()
        .map(|item| format!("{}:{:.3}:{:.3}", item.id, item.x_mm, item.y_mm))
        .collect::<Vec<_>>()
        .join("|")
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// Renders all ranked candidates as a self-contained SVG comparison sheet.
#[must_use]
pub fn render_svg(report: &PlanReport) -> String {
    let panel_height = 720.0;
    let page_height = 110.0 + panel_height * report.candidates.len() as f64;
    let mut svg = String::new();
    let _ = write!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1120" height="{page_height:.0}" viewBox="0 0 1120 {page_height:.0}">
<rect width="100%" height="100%" fill="#f5f1e8"/>
<style>text{{font-family:ui-sans-serif,system-ui,sans-serif;fill:#263238}}.title{{font-size:30px;font-weight:700}}.meta{{font-size:15px;fill:#546e7a}}.frame{{fill:#d8a25e;stroke:#5d4037;stroke-width:2}}.label{{font-size:12px;font-weight:650;text-anchor:middle;dominant-baseline:middle}}.wall{{fill:#fffdf8;stroke:#455a64;stroke-width:2}}.safe{{fill:none;stroke:#90a4ae;stroke-dasharray:6 5;stroke-width:1.5}}</style>
<text x="40" y="48" class="title">{}</text>
<text x="40" y="78" class="meta">{} ranked layout{} · dimensions in millimetres · dashed line = required margin</text>
"##,
        escape_xml(&report.title),
        report.candidates.len(),
        if report.candidates.len() == 1 {
            ""
        } else {
            "s"
        }
    );

    for (index, candidate) in report.candidates.iter().enumerate() {
        let origin_y = 110.0 + index as f64 * panel_height;
        let drawing_x = 40.0;
        let drawing_y = origin_y + 66.0;
        let drawing_width = 1040.0;
        let drawing_height = 600.0;
        let scale =
            (drawing_width / report.wall_width_mm).min(drawing_height / report.wall_height_mm);
        let wall_width = report.wall_width_mm * scale;
        let wall_height = report.wall_height_mm * scale;
        let x_offset = drawing_x + (drawing_width - wall_width) / 2.0;
        let y_offset = drawing_y + (drawing_height - wall_height) / 2.0;

        let _ = write!(
            svg,
            r#"<text x="40" y="{:.1}" class="title" style="font-size:22px">#{:02} · score {:.1}</text>
<text x="1078" y="{:.1}" class="meta" text-anchor="end">{} · {} rows · {:.0} × {:.0} mm</text>
<rect x="{x_offset:.2}" y="{y_offset:.2}" width="{wall_width:.2}" height="{wall_height:.2}" rx="4" class="wall"/>
"#,
            origin_y + 28.0,
            index + 1,
            candidate.score,
            origin_y + 28.0,
            escape_xml(&candidate.strategy),
            candidate.rows,
            candidate.layout_width_mm,
            candidate.layout_height_mm
        );
        let margin = report.margin_mm * scale;
        let _ = writeln!(
            svg,
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" class="safe"/>"#,
            x_offset + margin,
            y_offset + margin,
            wall_width - 2.0 * margin,
            wall_height - 2.0 * margin
        );
        for frame in &candidate.placements {
            let x = x_offset + frame.x_mm * scale;
            let y = y_offset + frame.y_mm * scale;
            let width = frame.width_mm * scale;
            let height = frame.height_mm * scale;
            let _ = write!(
                svg,
                r#"<rect x="{x:.2}" y="{y:.2}" width="{width:.2}" height="{height:.2}" rx="2" class="frame"/>
<text x="{:.2}" y="{:.2}" class="label">{}</text>
"#,
                x + width / 2.0,
                y + height / 2.0,
                escape_xml(&frame.id)
            );
        }
    }
    svg.push_str("</svg>\n");
    svg
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan() -> Plan {
        Plan {
            wall: Wall {
                title: "Test Wall".into(),
                width_mm: 3000.0,
                height_mm: 2000.0,
                margin_mm: 200.0,
                gap_mm: 60.0,
            },
            frames: vec![
                Frame {
                    id: "A".into(),
                    width_mm: 500.0,
                    height_mm: 700.0,
                },
                Frame {
                    id: "B".into(),
                    width_mm: 700.0,
                    height_mm: 500.0,
                },
                Frame {
                    id: "C".into(),
                    width_mm: 400.0,
                    height_mm: 400.0,
                },
            ],
        }
    }

    #[test]
    fn ranks_unique_feasible_candidates() {
        let report = plan_layouts(&sample_plan(), 5).expect("plan should fit");
        assert!(report.candidates.len() >= 2);
        assert!(report
            .candidates
            .windows(2)
            .all(|pair| pair[0].score >= pair[1].score));
        let keys = report
            .candidates
            .iter()
            .map(candidate_key)
            .collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), report.candidates.len());
    }

    #[test]
    fn keeps_every_placement_inside_margin() {
        let plan = sample_plan();
        let report = plan_layouts(&plan, 5).expect("plan should fit");
        for candidate in report.candidates {
            for frame in candidate.placements {
                assert!(frame.x_mm >= plan.wall.margin_mm);
                assert!(frame.y_mm >= plan.wall.margin_mm);
                assert!(frame.x_mm + frame.width_mm <= plan.wall.width_mm - plan.wall.margin_mm);
                assert!(frame.y_mm + frame.height_mm <= plan.wall.height_mm - plan.wall.margin_mm);
            }
        }
    }

    #[test]
    fn rejects_duplicate_ids() {
        let mut plan = sample_plan();
        plan.frames[1].id = "A".into();
        assert_eq!(
            plan_layouts(&plan, 3),
            Err(PlanError::Invalid("duplicate frame ID: A".into()))
        );
    }

    #[test]
    fn rejects_margin_that_consumes_wall() {
        let mut plan = sample_plan();
        plan.wall.margin_mm = 1000.0;
        assert!(matches!(
            plan_layouts(&plan, 3),
            Err(PlanError::Invalid(message)) if message.contains("no usable wall")
        ));
    }

    #[test]
    fn reports_infeasible_frames() {
        let mut plan = sample_plan();
        plan.frames[0].width_mm = 4000.0;
        assert_eq!(plan_layouts(&plan, 3), Err(PlanError::Infeasible));
    }

    #[test]
    fn distribution_is_balanced_and_complete() {
        assert_eq!(distribute(7, 3), vec![3, 2, 2]);
        assert_eq!(distribute(4, 4), vec![1, 1, 1, 1]);
    }

    #[test]
    fn svg_contains_candidates_and_escapes_labels() {
        let mut plan = sample_plan();
        plan.wall.title = "Living & Dining".into();
        plan.frames[0].id = "A < B".into();
        let report = plan_layouts(&plan, 2).expect("plan should fit");
        let svg = render_svg(&report);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("Living &amp; Dining"));
        assert!(svg.contains("A &lt; B"));
        assert!(svg.ends_with("</svg>\n"));
    }
}

/// Command-line adapter shared with the kit.
pub mod cli;

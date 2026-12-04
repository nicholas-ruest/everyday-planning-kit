//! Exact, deterministic capacity analysis for half-open resource reservations.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::BufRead;
use thiserror::Error;

/// Capacity configuration, keyed by resource pool name.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub pools: BTreeMap<String, PoolPolicy>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolPolicy {
    pub capacity: u64,
}

/// A reservation occupies `[start, end)`, so an ending reservation never
/// overlaps one starting at the same instant.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reservation {
    pub id: String,
    pub pool: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub units: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    WithinCapacity,
    OverCapacity,
    Invalid,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalysisReport {
    pub decision: Decision,
    pub reservation_count: usize,
    pub pool_reports: Vec<PoolReport>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PoolReport {
    pub pool: String,
    pub capacity: u64,
    pub reservation_count: usize,
    pub peak_units: u64,
    pub occupied_milliseconds: u64,
    pub utilization_unit_milliseconds: u64,
    pub breach_segments: Vec<BreachSegment>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BreachSegment {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub used_units: u64,
    pub capacity: u64,
    pub excess_units: u64,
    pub active_reservations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Finding {
    pub code: &'static str,
    pub reservation_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Error)]
pub enum SlotSweepError {
    #[error("invalid policy TOML: {0}")]
    PolicyToml(#[from] toml::de::Error),
    #[error("line {line}: invalid reservation JSON: {source}")]
    ReservationJson {
        line: usize,
        source: serde_json::Error,
    },
    #[error("line {line}: blank lines are not allowed in reservation JSONL")]
    BlankLine { line: usize },
    #[error("failed to read reservations: {0}")]
    Read(#[from] std::io::Error),
    #[error("arithmetic overflow while analyzing pool {pool}")]
    ArithmeticOverflow { pool: String },
}

pub fn parse_policy(input: &str) -> Result<Policy, SlotSweepError> {
    Ok(toml::from_str(input)?)
}

pub fn read_reservations<R: BufRead>(reader: R) -> Result<Vec<Reservation>, SlotSweepError> {
    let mut reservations = Vec::new();
    for (index, line) in reader.lines().enumerate() {
        let line_number = index + 1;
        let line = line?;
        if line.trim().is_empty() {
            return Err(SlotSweepError::BlankLine { line: line_number });
        }
        let reservation =
            serde_json::from_str(&line).map_err(|source| SlotSweepError::ReservationJson {
                line: line_number,
                source,
            })?;
        reservations.push(reservation);
    }
    Ok(reservations)
}

#[derive(Default)]
struct Events<'a> {
    starts: Vec<&'a Reservation>,
    ends: Vec<&'a Reservation>,
}

/// Analyze reservations deterministically. Invalid reservations are reported
/// and excluded from sweep calculations.
pub fn analyze(
    policy: &Policy,
    reservations: &[Reservation],
) -> Result<AnalysisReport, SlotSweepError> {
    let mut findings = Vec::new();
    let mut invalid_ids = BTreeSet::new();

    for (pool, configuration) in &policy.pools {
        if configuration.capacity == 0 {
            findings.push(Finding {
                code: "zero_pool_capacity",
                reservation_id: None,
                message: format!("pool {pool:?} has zero capacity"),
            });
        }
    }

    let mut seen_ids = BTreeSet::new();
    for reservation in reservations {
        if reservation.id.trim().is_empty() {
            invalid_ids.insert(reservation.id.clone());
            findings.push(Finding {
                code: "empty_reservation_id",
                reservation_id: Some(reservation.id.clone()),
                message: "reservation id must not be empty".to_owned(),
            });
        }
        if !seen_ids.insert(reservation.id.clone()) {
            invalid_ids.insert(reservation.id.clone());
            findings.push(Finding {
                code: "duplicate_reservation_id",
                reservation_id: Some(reservation.id.clone()),
                message: format!("reservation id {:?} occurs more than once", reservation.id),
            });
        }
        if reservation.units == 0 {
            invalid_ids.insert(reservation.id.clone());
            findings.push(Finding {
                code: "zero_reservation_units",
                reservation_id: Some(reservation.id.clone()),
                message: "reservation units must be greater than zero".to_owned(),
            });
        }
        if reservation.start >= reservation.end {
            invalid_ids.insert(reservation.id.clone());
            findings.push(Finding {
                code: "invalid_reservation_range",
                reservation_id: Some(reservation.id.clone()),
                message: "reservation start must be earlier than end".to_owned(),
            });
        }
        if !policy.pools.contains_key(&reservation.pool) {
            invalid_ids.insert(reservation.id.clone());
            findings.push(Finding {
                code: "unknown_pool",
                reservation_id: Some(reservation.id.clone()),
                message: format!("pool {:?} is not configured", reservation.pool),
            });
        }
    }

    let mut pool_reports = Vec::with_capacity(policy.pools.len());
    for (pool, configuration) in &policy.pools {
        let selected: Vec<_> = reservations
            .iter()
            .filter(|reservation| {
                reservation.pool == *pool && !invalid_ids.contains(&reservation.id)
            })
            .collect();
        pool_reports.push(sweep_pool(pool, configuration.capacity, &selected)?);
    }

    let has_breach = pool_reports
        .iter()
        .any(|report| !report.breach_segments.is_empty());
    let decision = if !findings.is_empty() {
        Decision::Invalid
    } else if has_breach {
        Decision::OverCapacity
    } else {
        Decision::WithinCapacity
    };

    Ok(AnalysisReport {
        decision,
        reservation_count: reservations.len(),
        pool_reports,
        findings,
    })
}

fn sweep_pool(
    pool: &str,
    capacity: u64,
    reservations: &[&Reservation],
) -> Result<PoolReport, SlotSweepError> {
    let mut timeline: BTreeMap<DateTime<Utc>, Events<'_>> = BTreeMap::new();
    for reservation in reservations {
        timeline
            .entry(reservation.start)
            .or_default()
            .starts
            .push(reservation);
        timeline
            .entry(reservation.end)
            .or_default()
            .ends
            .push(reservation);
    }

    let instants: Vec<_> = timeline.keys().copied().collect();
    let mut active: BTreeMap<&str, u64> = BTreeMap::new();
    let mut peak_units = 0_u64;
    let mut occupied_milliseconds = 0_u64;
    let mut utilization_unit_milliseconds = 0_u64;
    let mut breach_segments = Vec::new();

    for window in instants.windows(2) {
        let current = window[0];
        let next = window[1];
        let events = &timeline[&current];

        // End before start preserves half-open `[start, end)` semantics.
        for reservation in &events.ends {
            active.remove(reservation.id.as_str());
        }
        for reservation in &events.starts {
            active.insert(reservation.id.as_str(), reservation.units);
        }

        let used_units = active.values().try_fold(0_u64, |total, units| {
            total
                .checked_add(*units)
                .ok_or_else(|| SlotSweepError::ArithmeticOverflow {
                    pool: pool.to_owned(),
                })
        })?;
        peak_units = peak_units.max(used_units);

        let duration = next.signed_duration_since(current).num_milliseconds();
        let duration = u64::try_from(duration).map_err(|_| SlotSweepError::ArithmeticOverflow {
            pool: pool.to_owned(),
        })?;
        if used_units > 0 {
            occupied_milliseconds =
                occupied_milliseconds.checked_add(duration).ok_or_else(|| {
                    SlotSweepError::ArithmeticOverflow {
                        pool: pool.to_owned(),
                    }
                })?;
        }
        let unit_milliseconds =
            used_units
                .checked_mul(duration)
                .ok_or_else(|| SlotSweepError::ArithmeticOverflow {
                    pool: pool.to_owned(),
                })?;
        utilization_unit_milliseconds = utilization_unit_milliseconds
            .checked_add(unit_milliseconds)
            .ok_or_else(|| SlotSweepError::ArithmeticOverflow {
                pool: pool.to_owned(),
            })?;

        if used_units > capacity && current < next {
            breach_segments.push(BreachSegment {
                start: current,
                end: next,
                used_units,
                capacity,
                excess_units: used_units - capacity,
                active_reservations: active.keys().map(|id| (*id).to_owned()).collect(),
            });
        }
    }

    Ok(PoolReport {
        pool: pool.to_owned(),
        capacity,
        reservation_count: reservations.len(),
        peak_units,
        occupied_milliseconds,
        utilization_unit_milliseconds,
        breach_segments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(capacity: u64) -> Policy {
        Policy {
            pools: BTreeMap::from([("build".to_owned(), PoolPolicy { capacity })]),
        }
    }

    fn reservation(id: &str, start: &str, end: &str, units: u64) -> Reservation {
        Reservation {
            id: id.to_owned(),
            pool: "build".to_owned(),
            start: start.parse().unwrap(),
            end: end.parse().unwrap(),
            units,
        }
    }

    #[test]
    fn adjacent_half_open_reservations_do_not_overlap() {
        let reservations = vec![
            reservation("first", "2026-10-12T10:00:00Z", "2026-10-12T10:05:00Z", 4),
            reservation("second", "2026-10-12T10:05:00Z", "2026-10-12T10:10:00Z", 4),
        ];
        let report = analyze(&policy(4), &reservations).unwrap();
        assert_eq!(report.decision, Decision::WithinCapacity);
        assert_eq!(report.pool_reports[0].peak_units, 4);
        assert_eq!(report.pool_reports[0].occupied_milliseconds, 600_000);
    }

    #[test]
    fn reports_exact_breach_segment_and_active_ids() {
        let reservations = vec![
            reservation("a", "2026-10-12T10:00:00Z", "2026-10-12T10:10:00Z", 3),
            reservation("b", "2026-10-12T10:04:00Z", "2026-10-12T10:07:00Z", 2),
        ];
        let report = analyze(&policy(4), &reservations).unwrap();
        let pool = &report.pool_reports[0];
        assert_eq!(report.decision, Decision::OverCapacity);
        assert_eq!(pool.peak_units, 5);
        assert_eq!(pool.utilization_unit_milliseconds, 2_160_000);
        assert_eq!(pool.breach_segments.len(), 1);
        assert_eq!(pool.breach_segments[0].excess_units, 1);
        assert_eq!(pool.breach_segments[0].active_reservations, ["a", "b"]);
    }

    #[test]
    fn validation_findings_make_report_invalid() {
        let reservations = vec![
            reservation(
                "duplicate",
                "2026-10-12T10:00:00Z",
                "2026-10-12T10:01:00Z",
                1,
            ),
            reservation(
                "duplicate",
                "2026-10-12T10:01:00Z",
                "2026-10-12T10:02:00Z",
                1,
            ),
            reservation("zero", "2026-10-12T10:00:00Z", "2026-10-12T10:01:00Z", 0),
        ];
        let report = analyze(&policy(2), &reservations).unwrap();
        assert_eq!(report.decision, Decision::Invalid);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "duplicate_reservation_id")
        );
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "zero_reservation_units")
        );
    }

    #[test]
    fn unknown_pool_is_not_silently_ignored() {
        let mut item = reservation("gpu-job", "2026-10-12T10:00:00Z", "2026-10-12T10:01:00Z", 1);
        item.pool = "gpu".to_owned();
        let report = analyze(&policy(2), &[item]).unwrap();
        assert_eq!(report.decision, Decision::Invalid);
        assert_eq!(report.findings[0].code, "unknown_pool");
    }

    #[test]
    fn pool_output_order_is_stable() {
        let policy = Policy {
            pools: BTreeMap::from([
                ("gpu".to_owned(), PoolPolicy { capacity: 8 }),
                ("build".to_owned(), PoolPolicy { capacity: 4 }),
            ]),
        };
        let report = analyze(&policy, &[]).unwrap();
        assert_eq!(report.pool_reports[0].pool, "build");
        assert_eq!(report.pool_reports[1].pool, "gpu");
    }

    #[test]
    fn blank_jsonl_line_is_rejected_with_line_number() {
        let input = b"{\"id\":\"a\",\"pool\":\"build\",\"start\":\"2026-10-12T10:00:00Z\",\"end\":\"2026-10-12T10:01:00Z\",\"units\":1}\n\n";
        let error = read_reservations(&input[..]).unwrap_err();
        assert!(error.to_string().contains("line 2"));
    }
}

/// Command-line adapter shared with the kit.
pub mod cli;

//! The closed-form scalar integrals against COLLIER's values.
//!
//! `validation/oneloop/scalar_reference.json` holds the integrals at fixed
//! arguments, converted to the normalisation of [`vibegraph::oneloop`] and
//! cross-checked against OneLOop. Entries of scope `core` are the
//! configurations [`ClosedForm`] covers, in every channel and on the removable
//! singularities of its formulae; the `extended` ones it has to refuse.
//!
//! The comparison is of complex Laurent coefficients, so it sees every phase
//! and the continuation. It cannot see an error in the table's conversion that
//! is repeated in the module's conventions, nor anything between the table's
//! points.

use std::collections::BTreeMap;

use num_complex::Complex64;
use serde_json::Value;
use vibegraph::oneloop::laurent::Laurent;
use vibegraph::oneloop::scalar::ClosedForm;
use vibegraph::oneloop::{ScalarIntegralError, ScalarIntegrals};

const REFERENCE: &str = include_str!("../../validation/oneloop/scalar_reference.json");

/// Relative to the largest Laurent coefficient of an entry: a pole that
/// vanishes analytically can be a rounding remainder in the table. The entry's own
/// error (`oneloop_rel`, against quadruple precision) is allowed on top.
const TOLERANCE: f64 = 1e-13;

fn numbers<const N: usize>(entry: &Value, field: &str) -> [f64; N] {
    let values: Vec<f64> = entry[field]
        .as_array()
        .unwrap_or_else(|| panic!("{field} is not a list: {entry}"))
        .iter()
        .map(|x| x.as_f64().expect("a number"))
        .collect();
    values
        .try_into()
        .unwrap_or_else(|v| panic!("{field} has the wrong length: {v:?}"))
}

fn evaluate(entry: &Value) -> Result<Laurent, ScalarIntegralError> {
    let integrals = ClosedForm::new(entry["mu2"].as_f64().expect("a scale"));
    match entry["kind"].as_str() {
        Some("A0") => integrals.a0(numbers::<1>(entry, "masses2")[0]),
        Some("B0") => {
            let [p10] = numbers(entry, "invariants");
            let [m0, m1] = numbers(entry, "masses2");
            integrals.b0(p10, m0, m1)
        }
        Some("C0") => integrals.c0(numbers(entry, "invariants"), numbers(entry, "masses2")),
        Some("D0") => integrals.d0(numbers(entry, "invariants"), numbers(entry, "masses2")),
        kind => panic!("unknown integral {kind:?}"),
    }
}

fn reference(entry: &Value) -> [Complex64; 3] {
    ["eps-2", "eps-1", "eps0"].map(|order| {
        let [re, im] = numbers(&entry["value"], order);
        Complex64::new(re, im)
    })
}

#[test]
fn closed_forms_match_collier() {
    let table: Value = serde_json::from_str(REFERENCE).expect("the table is JSON");
    let mut worst: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    let mut refused = 0;
    let mut failures = Vec::new();
    for entry in table["entries"].as_array().expect("a list of entries") {
        let config = entry["config"].as_str().expect("a configuration");
        let value = evaluate(entry);
        match entry["scope"].as_str() {
            Some("core") => {}
            Some("extended") => {
                assert!(value.is_err(), "computed, not refused: {entry}");
                refused += 1;
                continue;
            }
            scope => panic!("unknown scope {scope:?}"),
        }
        let value = value.unwrap_or_else(|e| panic!("{e}: {entry}"));
        let ours = [value.double_pole, value.single_pole, value.finite];
        let theirs = reference(entry);
        let size = theirs.iter().map(|c| c.norm()).fold(0.0, f64::max);
        let difference = (0..3)
            .map(|i| (ours[i] - theirs[i]).norm())
            .fold(0.0, f64::max);
        let error = if difference == 0.0 {
            0.0
        } else {
            difference / size
        };
        let record = worst.entry(config).or_default();
        record.0 += 1;
        record.1 = record.1.max(error);
        let of_reference = entry["oneloop_rel"].as_f64().unwrap_or(0.0);
        // `f64::max` above drops a `NaN`.
        let finite = ours.iter().all(|c| c.is_finite());
        if !(finite && error < TOLERANCE + 2.0 * of_reference) {
            failures.push(format!("off by {error:e}: {ours:?} against {entry}"));
        }
    }
    for (config, (count, error)) in &worst {
        println!("{config}: {count} entries, worst {error:e}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let compared: usize = worst.values().map(|w| w.0).sum();
    assert_eq!((compared, refused), (359, 87));
}

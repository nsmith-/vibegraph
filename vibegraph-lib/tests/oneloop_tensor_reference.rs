//! The tensor reduction against COLLIER's coefficients and tensor components.
//!
//! `validation/oneloop/tensor_reference.json` holds every coefficient up to
//! rank `N` at fixed points, in the normalisation of [`vibegraph::oneloop`] and
//! cross-checked against a quadruple-precision reduction (`quad_rel`, the
//! reference's own error).
//!
//! The reduction is fed [`ClosedForm`]. Where that refuses, the table supplies
//! the scalars: an entry's own is its coefficient `"0"`, and the massive
//! triangles inside a box follow from its `D_0`, `D_i` and `D_00`
//! ([`pinched_triangles`]). Those coefficients are then no test of the
//! reduction for the boxes concerned; every other one is.
//!
//! The comparison is of complex Laurent coefficients, coefficient by
//! coefficient, so it sees the continuation to physical kinematics and the
//! naming of the coefficients. It cannot see an error in the table's
//! normalisation that is repeated in the module's conventions.

use std::collections::BTreeMap;

use num_complex::Complex64;
use serde_json::Value;
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::oneloop::laurent::Laurent;
use vibegraph::oneloop::scalar::ClosedForm;
use vibegraph::oneloop::tensor::contraction::{contract, Numerator};
use vibegraph::oneloop::tensor::reduction::{reduce, Propagators, TensorCoefficients};
use vibegraph::oneloop::tensor::Estimate;
use vibegraph::oneloop::{ScalarIntegralError, ScalarIntegrals};

const REFERENCE: &str = include_str!("../../validation/oneloop/tensor_reference.json");

/// Relative accuracy claimed for the scalar integrals.
const SCALAR_PRECISION: f64 = 1e-14;

fn entries() -> Vec<Value> {
    let mut table: Value = serde_json::from_str(REFERENCE).expect("the table is JSON");
    match table["entries"].take() {
        Value::Array(entries) => entries,
        other => panic!("not a list of entries: {other}"),
    }
}

fn numbers(value: &Value) -> Vec<f64> {
    let list = value
        .as_array()
        .unwrap_or_else(|| panic!("no list: {value}"));
    list.iter().map(|x| x.as_f64().expect("a number")).collect()
}

fn array<const N: usize>(value: &Value) -> [f64; N] {
    numbers(value)
        .try_into()
        .expect("a list of the right length")
}

fn laurent(value: &Value) -> Laurent {
    let part = |order: &str| {
        let [re, im] = array(&value[order]);
        Complex64::new(re, im)
    };
    Laurent {
        double_pole: part("eps-2"),
        single_pole: part("eps-1"),
        finite: part("eps0"),
    }
}

fn size(series: Laurent) -> f64 {
    series
        .double_pole
        .norm()
        .max(series.single_pole.norm())
        .max(series.finite.norm())
}

fn is_gram_sequence(entry: &Value) -> bool {
    config(entry).starts_with("gram.")
}

fn config(entry: &Value) -> &str {
    entry["config"].as_str().expect("a configuration")
}

/// The digits of a coefficient's or component's key: `"0"` is the scalar among
/// the coefficients.
fn indices(key: &str) -> Vec<usize> {
    key.bytes().map(|digit| usize::from(digit - b'0')).collect()
}

/// Arguments `p10, p21, p20` and masses of a three-point function.
type TriangleArguments = ([f64; 3], [f64; 3]);

/// The four triangles inside a box, from the box's own tensor coefficients.
///
/// Contracting `D^{μν}` with the metric and `D^μ` with `2p_k` gives, for
/// `f_k = p_k² − m_k² + m_0²`, triangles `C_0(k)` without propagator `k`, and an
/// ultraviolet-finite `D_00`,
///
/// ```text
/// C_0(0) = 2 D_00 − 2 m_0² D_0 − Σ_n f_n D_n
/// C_0(k) = C_0(0) + f_k D_0 + Σ_m 2 p_k·p_m D_m
/// ```
fn pinched_triangles(entry: &Value) -> Vec<(TriangleArguments, Laurent)> {
    let [p10, p21, p32, p30, p20, p31] = array(&entry["invariants"]);
    let m: [f64; 4] = array(&entry["masses2"]);
    let p = [
        [0.0, p10, p20, p30],
        [p10, 0.0, p21, p31],
        [p20, p21, 0.0, p32],
        [p30, p31, p32, 0.0],
    ];
    let d = |name: &str| laurent(&entry["coefficients"][name]);
    let vector = [d("0"), d("1"), d("2"), d("3")];
    let f = |k: usize| p[k][0] - m[k] + m[0];
    let without_0 = (1..4).fold(d("00") * 2.0 - vector[0] * (2.0 * m[0]), |sum, n| {
        sum - vector[n] * f(n)
    });
    (0..4)
        .map(|k| {
            let value = if k == 0 {
                without_0
            } else {
                (1..4).fold(without_0 + vector[0] * f(k), |sum, m| {
                    sum + vector[m] * (p[k][0] + p[m][0] - p[k][m])
                })
            };
            let kept: Vec<usize> = (0..4).filter(|&j| j != k).collect();
            let [a, b, c] = kept[..] else { unreachable!() };
            (([p[a][b], p[b][c], p[a][c]], [m[a], m[b], m[c]]), value)
        })
        .collect()
}

/// The scalar integrals an entry's reduction asks for.
struct Supply {
    closed: ClosedForm,
    triangles: Vec<(TriangleArguments, Laurent)>,
    /// The entry's own scalar integral and its number of propagators.
    own: (usize, Laurent),
}

impl ScalarIntegrals for Supply {
    fn mu2(&self) -> f64 {
        self.closed.mu2()
    }

    fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
        self.closed.a0(m0)
    }

    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
        self.closed.b0(p10, m0, m1)
    }

    fn c0(&self, p: [f64; 3], masses: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
        match self.closed.c0(p, masses) {
            Err(_) if self.own.0 == 3 => Ok(self.own.1),
            Err(error) => {
                let known = self.triangles.iter().find(|(key, _)| *key == (p, masses));
                known.map(|(_, value)| *value).ok_or(error)
            }
            value => value,
        }
    }

    fn d0(&self, p: [f64; 6], masses: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
        self.closed.d0(p, masses).or(Ok(self.own.1))
    }
}

fn reduction_of(entry: &Value) -> TensorCoefficients {
    let (p, m) = (&entry["invariants"], &entry["masses2"]);
    let kind = entry["kind"].as_str();
    let propagators = match kind {
        Some("B") => Propagators::bubble(array::<1>(p)[0], array(m)),
        Some("C") => Propagators::triangle(array(p), array(m)),
        Some("D") => Propagators::quadrangle(array(p), array(m)),
        _ => panic!("unknown integral {kind:?}"),
    };
    let supply = Supply {
        closed: ClosedForm::new(entry["mu2"].as_f64().expect("a scale")),
        triangles: if kind == Some("D") {
            pinched_triangles(entry)
        } else {
            vec![]
        },
        own: (propagators.count(), laurent(&entry["coefficients"]["0"])),
    };
    let rank = entry["rank"].as_u64().expect("a rank") as usize;
    reduce(&supply, SCALAR_PRECISION, &propagators, rank)
        .unwrap_or_else(|error| panic!("{error}: {} {p} {m}", config(entry)))
}

/// Coefficients of one rank: the largest relative error, the largest relative
/// bound, and the largest ratio of error to bound.
#[derive(Clone, Copy, Default)]
struct Worst {
    error: f64,
    bound: f64,
    ratio: f64,
}

/// The reference's error at one rank, `None` where it has no measurement.
fn reference_error(entry: &Value, rank: usize) -> Option<f64> {
    match entry.get("quad_rel") {
        None => Some(0.0),
        Some(list) => list[rank].as_f64(),
    }
}

/// Every coefficient of an entry, summarised by rank.
fn compare(entry: &Value) -> Vec<Worst> {
    let ours = reduction_of(entry);
    let mut worst = vec![Worst::default(); ours.rank() + 1];
    for (key, value) in entry["coefficients"].as_object().expect("a map") {
        let name = if key == "0" { vec![] } else { indices(key) };
        let theirs = laurent(value);
        let Estimate {
            value,
            error: bound,
        } = ours.get(&name);
        let difference = size(value - theirs);
        let worst = &mut worst[name.len()];
        if difference > 0.0 {
            let scale = size(theirs);
            worst.error = worst.error.max(difference / scale);
            let of_reference = reference_error(entry, name.len()).unwrap_or(0.0) * scale;
            worst.ratio = worst.ratio.max((difference - 2.0 * of_reference) / bound);
        }
        if bound > 0.0 {
            worst.bound = worst.bound.max(bound / size(theirs));
        }
    }
    worst
}

#[test]
fn coefficients_match_collier() {
    let mut failures = Vec::new();
    let mut summary: BTreeMap<String, Vec<Worst>> = BTreeMap::new();
    let mut compared = 0;
    for entry in entries().iter().filter(|entry| !is_gram_sequence(entry)) {
        let worst = compare(entry);
        compared += 1;
        for (rank, worst) in worst.iter().enumerate() {
            let of_reference = reference_error(entry, rank).expect("a measured reference");
            if !(worst.error < TOLERANCE[rank] + 2.0 * of_reference && worst.ratio < 1.0) {
                failures.push(format!(
                    "{} {} {}, rank {rank}: error {:.1e}, bound {:.1e}, ratio {:.1e}",
                    config(entry),
                    entry["invariants"],
                    entry["masses2"],
                    worst.error,
                    worst.bound,
                    worst.ratio
                ));
            }
        }
        let total = summary.entry(config(entry).to_owned()).or_default();
        total.resize(worst.len(), Worst::default());
        for (total, worst) in total.iter_mut().zip(worst) {
            total.error = total.error.max(worst.error);
            total.bound = total.bound.max(worst.bound);
            total.ratio = total.ratio.max(worst.ratio);
        }
    }
    for (config, ranks) in &summary {
        let cells: Vec<_> = ranks
            .iter()
            .map(|w| format!("{:.0e}/{:.0e}", w.error, w.bound))
            .collect();
        println!("{config}: {}", cells.join("  "));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(compared, 57);
}

/// Relative, by rank: ten times the largest deviations measured, 9e-13, 2e-11,
/// 3e-10 and 1.3e-8 at ranks one to four, on two boxes with nearly degenerate
/// momenta. Elsewhere the bound of each coefficient, asserted too, is the
/// sharper test.
const TOLERANCE: [f64; 5] = [1e-13, 1e-11, 2e-10, 3e-9, 1.5e-7];

/// The same comparison where the Gram determinant is driven to zero: the
/// reduction loses its digits, and has to say so. Judged wherever the
/// reference's own error is known.
#[test]
fn the_error_bound_covers_the_gram_sequences() {
    let mut compared = 0;
    let mut largest = 0.0_f64;
    for entry in entries().iter().filter(|entry| is_gram_sequence(entry)) {
        let worst = compare(entry);
        compared += 1;
        let cells: Vec<_> = worst
            .iter()
            .map(|w| format!("{:.0e}/{:.0e}", w.error, w.bound))
            .collect();
        let determinant = entry["gram_ratio"].as_f64().expect("a number");
        println!("{} {determinant:.1e}: {}", config(entry), cells.join("  "));
        for (rank, worst) in worst.iter().enumerate() {
            if reference_error(entry, rank).is_some() {
                largest = largest.max(worst.ratio);
            }
        }
    }
    println!("largest error/bound {largest:.2e}");
    assert_eq!(compared, 42);
    assert!(largest < 1.0, "{largest:e}");
}

/// Contravariant tensor components, each the integral of one monomial, against
/// COLLIER's assembled tensors: the metric's sign, the symmetry factors and the
/// momenta in the contraction. The scale is the rank's largest component.
#[test]
fn components_match_collier() {
    let mut compared = 0;
    for entry in entries() {
        let Some(components) = entry.get("components") else {
            continue;
        };
        let coefficients = reduction_of(&entry);
        let offsets: Vec<_> = entry["momenta"]
            .as_array()
            .expect("a list of momenta")
            .iter()
            .map(|p| {
                let [e, x, y, z] = array(p);
                LorentzVector::new(e, x, y, z)
            })
            .collect();
        let mut errors = vec![(0.0_f64, 0.0_f64); coefficients.rank() + 1];
        for (key, value) in components.as_object().expect("a map") {
            let monomial = indices(key);
            let mut numerator = Numerator::zero(monomial.len());
            *numerator.coefficient_mut(&monomial) = Complex64::ONE;
            let ours = contract(&coefficients, &offsets, &numerator).value;
            let theirs = laurent(value);
            let (error, scale) = &mut errors[monomial.len()];
            *error = error.max(size(ours - theirs));
            *scale = scale.max(size(theirs));
        }
        for (rank, (error, scale)) in errors.into_iter().enumerate().skip(1) {
            let relative = error / scale;
            println!("{} rank {rank}: {relative:.1e}", config(&entry));
            let of_reference = reference_error(&entry, rank).expect("a measured reference");
            assert!(
                relative < 1e-12 + 2.0 * of_reference,
                "{} rank {rank}: {relative:e}",
                config(&entry)
            );
        }
        compared += 1;
    }
    assert_eq!(compared, 7);
}

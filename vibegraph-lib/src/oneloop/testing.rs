//! What the tests of several modules here share.

use std::f64::consts::PI;
#[cfg(feature = "extended-validation")]
use std::path::PathBuf;
#[cfg(feature = "extended-validation")]
use std::sync::LazyLock;

use crate::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
#[cfg(feature = "extended-validation")]
use crate::ufo::loop_model::LoopModel;
use crate::ufo::UFOModel;

/// MadGraph's `loop_sm` under its default restriction: the bottom and the top are massive,
/// and so in no loop.
#[cfg(feature = "extended-validation")]
pub(super) static LOOP_SM: LazyLock<LoopModel> = LazyLock::new(|| {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models/loop_sm");
    LoopModel::load(&path, None).unwrap_or_else(|e| panic!("loop_sm: {e}"))
});

/// Every class of loop and counterterm that the engine admits up to four loop propagators,
/// with the Born orders a card has to give.
pub(super) const PROCESSES: [&str; 9] = [
    "e+ e- > u u~",
    "u u~ > e+ e-",
    "e+ e- > u u~ g",
    "u u~ > z g",
    "u u~ > g g",
    "u g > u g",
    "g g > g g",
    "u u~ > d d~",
    "u u~ > u u~",
];

/// The processes of `validation/oneloop/madloop_reference.json` that need loops of five
/// propagators.
#[cfg(feature = "extended-validation")]
pub(super) const FIVE_POINT_PROCESSES: [&str; 7] = [
    "u u~ > z g g",
    "u u~ > e+ e- g g",
    "u g > e+ e- u g",
    "g g > e+ e- u u~",
    "u u~ > e+ e- d d~",
    "u u~ > e+ e- u u~",
    "u d > e+ e- u d",
];

/// Whether the comparisons with MadLoop on [`FIVE_POINT_PROCESSES`] must hold. While it is
/// `false` they accept a refusal of five propagators, and print what they measure otherwise.
#[cfg(feature = "extended-validation")]
pub(super) const ENFORCE_FIVE_POINT_PROCESSES: bool = true;

/// Processes with five partons and bosons, whose loops have up to five propagators: a
/// quark line through the pentagon, two quark lines, and three external gluons and quarks
/// crossed.
pub(super) const WITH_PENTAGONS: [&str; 3] = ["u u~ > z g g", "u u~ > z d d~", "g g > z u u~"];

/// The Born diagrams of `process`, which must be one subprocess.
pub(super) fn trees(process: &str, model: &UFOModel) -> DiagramSet {
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
    let mut sets = generate_from_proc_card(&card, model).unwrap();
    assert_eq!(sets.len(), 1, "{process} is one subprocess");
    sets.remove(0)
}

/// The largest of some non-negative numbers, `NaN` if one of them is. `f64::max` drops a
/// `NaN`, and a bound on the largest deviation would then hold for a result that is none.
pub(super) fn worst_of(values: impl IntoIterator<Item = f64>) -> f64 {
    let pick = |a: f64, b: f64| if a.is_nan() || a > b { a } else { b };
    values.into_iter().fold(0.0, pick)
}

#[test]
fn the_worst_of_some_numbers_is_nan_if_one_is() {
    assert_eq!(worst_of([]), 0.0);
    assert_eq!(worst_of([1.0, 3.0, 2.0]), 3.0);
    for values in [
        [f64::NAN, 1.0, 2.0],
        [1.0, f64::NAN, 2.0],
        [1.0, 2.0, f64::NAN],
    ] {
        assert!(worst_of(values).is_nan(), "{values:?}");
    }
}

/// Every ordering of `0..count`.
pub(super) fn permutations(count: usize) -> Vec<Vec<usize>> {
    let mut result = vec![vec![]];
    for next in 0..count {
        result = result
            .into_iter()
            .flat_map(|order: Vec<usize>| {
                (0..=order.len()).map(move |at| {
                    let mut longer = order.clone();
                    longer.insert(at, next);
                    longer
                })
            })
            .collect();
    }
    result
}

/// `n`-point Gauss–Legendre nodes and weights on `[0, 1]`.
pub(super) fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let mut x = (PI * (k as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut slope = 1.0;
            for _ in 0..100 {
                let (mut p, mut previous) = (1.0, 0.0);
                for j in 0..n {
                    let j = j as f64;
                    (p, previous) = (((2.0 * j + 1.0) * x * p - j * previous) / (j + 1.0), p);
                }
                slope = n as f64 * (x * p - previous) / (x * x - 1.0);
                x -= p / slope;
            }
            (0.5 * (1.0 - x), 1.0 / ((1.0 - x * x) * slope * slope))
        })
        .collect()
}

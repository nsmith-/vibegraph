//! The tensor reduction on the closed-form scalar integrals, against COLLIER.
//!
//! `validation/oneloop/tensor_reference.json` holds the covariant coefficients
//! of bubbles, triangles and boxes for every rank up to the number of
//! propagators, converted to the normalisation of [`vibegraph::oneloop`] and
//! cross-checked against a reduction in quadruple precision.
//!
//! Entries of scope `core` go through [`tensor_integrals`] alone. The
//! `extended` ones need scalar integrals [`ClosedForm`] refuses: a box with four
//! off-shell legs, and a triangle and a box that mix massless and massive
//! propagators. The scalar table has none of them at these arguments, so they
//! are taken from the entry itself ([`Supplied`]), and the coefficients used up
//! that way are not compared: rank zero, and for a box with internal masses
//! rank one and `D_00` as well.
//!
//! What no test here can see is an error shared by the table's conversion and the
//! module's conventions, and anything between the table's points.

use std::collections::{BTreeMap, BTreeSet};

use num_complex::Complex64;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde_json::Value;
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::oneloop::laurent::Laurent;
use vibegraph::oneloop::scalar::ClosedForm;
use vibegraph::oneloop::tensor::contraction::{contract, Numerator};
use vibegraph::oneloop::tensor::reduction::{reduce, Propagators, TensorCoefficients};
use vibegraph::oneloop::tensor::rotation::{
    integrate_from, Accuracy, IntegrationError, StableIntegral,
};
use vibegraph::oneloop::tensor::Estimate;
use vibegraph::oneloop::{
    integrate_numerator, tensor_integrals, ScalarIntegralError, ScalarIntegrals,
};

const REFERENCE: &str = include_str!("../../validation/oneloop/tensor_reference.json");

/// Largest accepted deviation of a coefficient per rank, away from small Gram
/// determinants, relative to its largest Laurent coefficient. The entry's own
/// error is allowed on top.
///
/// The worst entry sets it: a box with off-shell legs 314 and 266, `s = −780`
/// and `t = 1412`, whose recursion multiplies errors by up to about a hundred per
/// rank although its Gram determinant is ordinary (`|Z⁻¹f| = 11`). The same
/// reduction in quadruple precision has COLLIER's values there to 2e-14, so the
/// loss is rounding.
const TOLERANCE: [f64; 5] = [1e-13, 5e-12, 1e-10, 1e-9, 5e-8];

fn floats(value: &Value) -> Vec<f64> {
    let list = value.as_array().expect("a list");
    list.iter().map(|x| x.as_f64().expect("a number")).collect()
}

fn fixed<const N: usize>(values: &[f64]) -> [f64; N] {
    values.try_into().expect("a list of the right length")
}

fn laurent(value: &Value) -> Laurent {
    let part = |order: &str| {
        let [re, im] = fixed(&floats(&value[order]));
        Complex64::new(re, im)
    };
    Laurent {
        double_pole: part("eps-2"),
        single_pole: part("eps-1"),
        finite: part("eps0"),
    }
}

/// The largest of some non-negative numbers, `NaN` if one of them is: a
/// comparison must not pass because `f64::max` drops what it cannot order.
fn largest(values: impl IntoIterator<Item = f64>) -> f64 {
    let pick = |a: f64, b: f64| if a.is_nan() || a > b { a } else { b };
    values.into_iter().fold(0.0, pick)
}

fn magnitude(x: Laurent) -> f64 {
    largest([x.double_pole, x.single_pole, x.finite].map(|c| c.norm()))
}

/// `size/of`, where nothing of nothing is nothing.
fn ratio(size: f64, of: f64) -> f64 {
    if size == 0.0 {
        0.0
    } else {
        size / of
    }
}

/// The indices [`TensorCoefficients::get`] takes for one of the table's keys.
///
/// A key is the coefficient's usual name, one digit per index and `00` for a
/// metric tensor, except that the scalar integral, which has no index, is
/// written `0`.
fn indices(key: &str) -> Vec<usize> {
    if key == "0" {
        return vec![];
    }
    key.bytes().map(|digit| usize::from(digit - b'0')).collect()
}

struct Entry {
    config: String,
    core: bool,
    mu2: f64,
    invariants: Vec<f64>,
    masses: Vec<f64>,
    offsets: Vec<[f64; 4]>,
    coefficients: BTreeMap<String, Laurent>,
    components: BTreeMap<String, Laurent>,
    gram_ratio: f64,
    /// Relative error of the reference per rank. Where the quadruple-precision
    /// reduction lost its digits, the difference of COLLIER's two branches.
    reference_error: Vec<f64>,
}

impl Entry {
    fn new(json: &Value) -> Entry {
        let series = |field: &str| match json.get(field) {
            Some(table) => table
                .as_object()
                .expect("a table of series")
                .iter()
                .map(|(key, value)| (key.clone(), laurent(value)))
                .collect(),
            None => BTreeMap::new(),
        };
        let masses = floats(&json["masses2"]);
        let reference_error = (0..=masses.len())
            .map(|rank| match json.get("quad_rel") {
                Some(quad) => quad[rank]
                    .as_f64()
                    .or(json["coli_dd_rel"][rank].as_f64())
                    .expect("a measured error for every rank"),
                None => {
                    assert_eq!(json["config"], "bubble.scaleless");
                    0.0
                }
            })
            .collect();
        Entry {
            config: json["config"].as_str().expect("a name").to_owned(),
            core: match json["scope"].as_str() {
                Some("core") => true,
                Some("extended") => false,
                scope => panic!("unknown scope {scope:?}"),
            },
            mu2: json["mu2"].as_f64().expect("a scale"),
            invariants: floats(&json["invariants"]),
            offsets: json["momenta"]
                .as_array()
                .expect("offset momenta")
                .iter()
                .map(|p| fixed(&floats(p)))
                .collect(),
            coefficients: series("coefficients"),
            components: series("components"),
            gram_ratio: json["gram_ratio"].as_f64().expect("a number"),
            reference_error,
            masses,
        }
    }

    fn count(&self) -> usize {
        self.masses.len()
    }

    fn near_gram_zero(&self) -> bool {
        self.config.starts_with("gram.")
    }

    fn propagators(&self) -> Propagators {
        let (p, m) = (&self.invariants, &self.masses);
        match self.count() {
            2 => Propagators::bubble(p[0], fixed(m)),
            3 => Propagators::triangle(fixed(p), fixed(m)),
            4 => Propagators::quadrangle(fixed(p), fixed(m)),
            count => panic!("{count} propagators"),
        }
    }

    /// The reduction at full rank, with the names it cannot be judged by.
    fn reduce(&self) -> (TensorCoefficients, BTreeSet<&'static str>) {
        let propagators = self.propagators();
        if self.core {
            let result = tensor_integrals(self.mu2, &propagators, self.count());
            return (result.expect("a supported integral"), BTreeSet::new());
        }
        assert!(tensor_integrals(self.mu2, &propagators, self.count()).is_err());
        let (scalars, used) = Supplied::from_entry(self);
        let result = reduce(&scalars, ClosedForm::PRECISION, &propagators, self.count());
        (result.expect("every scalar integral is supplied"), used)
    }

    /// Every coefficient that can be judged: its name and rank, the
    /// reduction's estimate and the reference.
    fn compared(&self) -> Vec<(&str, usize, Estimate, Laurent)> {
        let (reduced, used) = self.reduce();
        self.coefficients
            .iter()
            .filter(|(key, _)| !used.contains(key.as_str()))
            .map(|(key, &reference)| {
                let indices = indices(key);
                (
                    key.as_str(),
                    indices.len(),
                    reduced.get(&indices),
                    reference,
                )
            })
            .collect()
    }
}

fn entries() -> Vec<Entry> {
    let table: Value = serde_json::from_str(REFERENCE).expect("the table is JSON");
    let entries = table["entries"].as_array().expect("a list of entries");
    entries.iter().map(Entry::new).collect()
}

/// The closed forms, and where they refuse, the values belonging to one entry of
/// the table.
struct Supplied {
    closed: ClosedForm,
    triangles: Vec<([f64; 3], [f64; 3], Laurent)>,
    box_: Option<Laurent>,
}

impl Supplied {
    fn nothing(closed: ClosedForm) -> (Supplied, BTreeSet<&'static str>) {
        let supplied = Supplied {
            closed,
            triangles: vec![],
            box_: None,
        };
        (supplied, BTreeSet::new())
    }

    /// What [`ClosedForm`] refuses, and the names of the coefficients used up.
    fn from_entry(entry: &Entry) -> (Supplied, BTreeSet<&'static str>) {
        if entry.core {
            return Supplied::nothing(ClosedForm::new(entry.mu2));
        }
        Supplied::solved(entry)
    }

    /// The top scalar integral is the entry's own rank zero. For a box the four
    /// triangles with one propagator removed follow from its rank one and
    /// `D_00`, reading the first two steps of the reduction backwards:
    ///
    /// ```text
    /// C(0) = 2(D − 3) D_00 − 2m_0² D_0 − Σ_n f_n D_n
    /// C(n) = C(0) + f_n D_0 + Σ_m 2p_n·p_m D_m
    /// ```
    ///
    /// Nothing is divided by, so this is as accurate near a vanishing Gram
    /// determinant as elsewhere. The remaining coefficients overdetermine the
    /// four values: a wrong one shows at rank two and above.
    fn solved(entry: &Entry) -> (Supplied, BTreeSet<&'static str>) {
        let closed = ClosedForm::new(entry.mu2);
        let scalar = entry.coefficients["0"];
        if entry.count() == 2 {
            return Supplied::nothing(closed);
        }
        if entry.count() == 3 {
            let triangle = (fixed(&entry.invariants), fixed(&entry.masses), scalar);
            let supplied = Supplied {
                closed,
                triangles: vec![triangle],
                box_: None,
            };
            return (supplied, BTreeSet::from(["0"]));
        }
        let mut supplied = Supplied {
            closed,
            triangles: vec![],
            box_: Some(scalar),
        };
        if entry.masses.iter().all(|&m| m == 0.0) {
            return (supplied, BTreeSet::from(["0"]));
        }
        let m: [f64; 4] = fixed(&entry.masses);
        let [p10, p21, p32, p30, p20, p31] = fixed(&entry.invariants);
        let squares = [p10, p20, p30];
        let between = [[0.0, p21, p31], [p21, 0.0, p32], [p31, p32, 0.0]];
        let f: [f64; 3] = std::array::from_fn(|n| squares[n] - m[n + 1] + m[0]);
        let rank_one = ["1", "2", "3"].map(|key| entry.coefficients[key]);
        let (two, minus_four) = (Complex64::new(2.0, 0.0), Complex64::new(-4.0, 0.0));
        let mut without_first =
            entry.coefficients["00"].times_analytic([two, minus_four, Complex64::ZERO])
                - scalar * (2.0 * m[0]);
        for n in 0..3 {
            without_first = without_first - rank_one[n] * f[n];
        }
        let without = |n: usize| {
            (0..3).fold(without_first + scalar * f[n], |sum, k| {
                sum + rank_one[k] * (squares[n] + squares[k] - between[n][k])
            })
        };
        supplied.triangles = vec![
            ([p21, p32, p31], [m[1], m[2], m[3]], without_first),
            ([p20, p32, p30], [m[0], m[2], m[3]], without(0)),
            ([p10, p31, p30], [m[0], m[1], m[3]], without(1)),
            ([p10, p21, p20], [m[0], m[1], m[2]], without(2)),
        ];
        (supplied, BTreeSet::from(["0", "1", "2", "3", "00"]))
    }
}

impl ScalarIntegrals for Supplied {
    fn mu2(&self) -> f64 {
        self.closed.mu2()
    }

    fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
        self.closed.a0(m0)
    }

    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
        self.closed.b0(p10, m0, m1)
    }

    fn c0(&self, invariants: [f64; 3], masses: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
        self.closed.c0(invariants, masses).or_else(|refusal| {
            // Also from another of its propagators, in the same cyclic order.
            let turned =
                |x: &[f64; 3], by: usize| -> [f64; 3] { std::array::from_fn(|k| x[(k + by) % 3]) };
            self.triangles
                .iter()
                .find(|(p, m, _)| {
                    (0..3).any(|by| turned(p, by) == invariants && turned(m, by) == masses)
                })
                .map(|&(_, _, value)| value)
                .ok_or(refusal)
        })
    }

    fn d0(&self, invariants: [f64; 6], masses: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
        let refused = self.closed.d0(invariants, masses);
        refused.or_else(|refusal| self.box_.ok_or(refusal))
    }
}

/// Worst cases per rank before any comparison: `f64::max` discards the `NaN`, so
/// what is still one at the end was never compared.
const NOT_COMPARED: [f64; 5] = [f64::NAN; 5];

fn row(values: &[f64]) -> String {
    let cells: Vec<_> = values.iter().map(|x| format!("{x:7.1e}")).collect();
    cells.join(" ")
}

/// Every coefficient away from the sequences of vanishing Gram determinants.
#[test]
fn coefficients_match_collier() {
    let mut worst: BTreeMap<String, (usize, usize, [f64; 5], [f64; 5])> = BTreeMap::new();
    let mut failures = vec![];
    let (mut core, mut extended) = ((0, 0), (0, 0));
    for entry in entries().iter().filter(|entry| !entry.near_gram_zero()) {
        let record =
            worst
                .entry(entry.config.clone())
                .or_insert((0, 0, NOT_COMPARED, NOT_COMPARED));
        record.0 += 1;
        let total = if entry.core { &mut core } else { &mut extended };
        total.0 += 1;
        for (key, rank, ours, reference) in entry.compared() {
            let error = magnitude(ours.value - reference);
            let relative = ratio(error, magnitude(reference));
            record.1 += 1;
            total.1 += 1;
            record.2[rank] = record.2[rank].max(relative);
            let of_reference = 2.0 * entry.reference_error[rank];
            let excess = (error - of_reference * magnitude(reference)).max(0.0);
            record.3[rank] = record.3[rank].max(ratio(excess, ours.error));
            if !(relative < TOLERANCE[rank] + of_reference) || excess > ours.error {
                failures.push(format!(
                    "{} {:?} {:?} T_{key}: off by {relative:.1e}, bound {:.1e}: {:?} for {reference:?}",
                    entry.config,
                    entry.invariants,
                    entry.masses,
                    ours.relative_error(),
                    ours.value
                ));
            }
        }
    }
    println!("configuration: entries, coefficients, worst relative error per rank | error/bound");
    for (config, (count, coefficients, error, of_bound)) in &worst {
        println!(
            "{config:18} {count:2} {coefficients:4}  {} | {}",
            row(error),
            row(of_bound)
        );
    }
    assert!(
        failures.is_empty(),
        "{} failures\n{}",
        failures.len(),
        failures.join("\n")
    );
    // 4, 13 and 46 coefficients per bubble, triangle and box, less those used up
    // as scalar integrals.
    assert_eq!(core, (53, 12 * 4 + 18 * 13 + 23 * 46));
    assert_eq!(extended, (4, 12 + 2 * 45 + 41));
}

/// Every other renaming of the momenta in the table's keys spoils the agreement
/// somewhere, so the comparison above does see the layout. It takes entries
/// without a symmetry of their own: exchanging `1` and `3` leaves a box
/// with four light-like legs alone.
#[test]
fn a_permuted_layout_disagrees() {
    let relabelled = |entry: &Entry, order: &[usize]| -> f64 {
        let (reduced, _) = entry.reduce();
        let deviation = |(key, &reference): (&String, &Laurent)| {
            let moved: Vec<_> = indices(key).iter().map(|&i| order[i]).collect();
            let ours = reduced.get(&moved).value;
            ratio(magnitude(ours - reference), magnitude(reference))
        };
        entry.coefficients.iter().map(deviation).fold(0.0, f64::max)
    };
    let table = entries();
    for (config, orders) in [
        ("triangle.3m", vec![vec![0, 2, 1]]),
        (
            "box.3m",
            vec![
                vec![0, 1, 3, 2],
                vec![0, 2, 1, 3],
                vec![0, 2, 3, 1],
                vec![0, 3, 1, 2],
                vec![0, 3, 2, 1],
            ],
        ),
    ] {
        for entry in table.iter().filter(|entry| entry.config == config) {
            for order in &orders {
                let deviation = relabelled(entry, order);
                assert!(deviation > 0.1, "{config} {order:?}: {deviation:e}");
            }
        }
    }
    let symmetric = table.iter().find(|entry| entry.config == "box.0m").unwrap();
    assert!(relabelled(symmetric, &[0, 3, 2, 1]) < 1e-12);
}

fn vectors(offsets: &[[f64; 4]]) -> Vec<LorentzVector<f64>> {
    let vector = |p: &[f64; 4]| LorentzVector::new(p[0], p[1], p[2], p[3]);
    offsets.iter().map(vector).collect()
}

/// The Minkowski product.
fn dot(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]
}

/// The contravariant components of COLLIER's tensors, one unit numerator
/// `q^{μ1} … q^{μP}` each: the metric's signs, the symmetry factors and the
/// position of the Lorentz indices against an assembly that is not ours.
///
/// Deviations are relative to the largest component of the rank, since a single
/// one can be a small difference of large terms.
#[test]
fn tensor_components_match_collier() {
    let mut compared = 0;
    let mut tested = 0;
    println!("configuration: worst relative error for ranks from 1");
    for entry in entries() {
        if entry.components.is_empty() {
            continue;
        }
        tested += 1;
        let (reduced, _) = entry.reduce();
        let offsets = vectors(&entry.offsets);
        let mut worst = [0.0_f64; 5];
        for (rank, worst) in worst.iter_mut().enumerate().skip(1) {
            let of_rank = || entry.components.iter().filter(|(key, _)| key.len() == rank);
            let size = of_rank().map(|(_, &x)| magnitude(x)).fold(0.0, f64::max);
            for (key, &reference) in of_rank() {
                // Unlike a coefficient's name, `0` here is the energy component.
                let lorentz: Vec<_> = key.bytes().map(|mu| usize::from(mu - b'0')).collect();
                let mut unit = Numerator::zero(rank);
                *unit.coefficient_mut(&lorentz) = Complex64::ONE;
                let ours = contract(&reduced, &offsets, &unit);
                let error = magnitude(ours.value - reference);
                assert!(
                    error < 1e-12 * size && error < ours.error + 1e-14 * size,
                    "{} T^{key}: {:?} for {reference:?}, bound {:e}, largest {size:e}",
                    entry.config,
                    ours.value,
                    ours.error
                );
                *worst = worst.max(error / size);
                compared += 1;
            }
        }
        println!("{:16} {}", entry.config, row(&worst[1..=entry.count()]));
    }
    // 14 distinct components up to rank two, 34 up to three, 69 up to four.
    assert_eq!((tested, compared), (7, 2 * 14 + 2 * 34 + 3 * 69));
}

/// The same components from every choice of first propagator: the shifted
/// numerator and the permuted invariants against COLLIER's tensors, whose loop
/// momentum is measured from the table's first propagator.
///
/// Sees a shift that is wrong in a way the choices have in common, which their
/// agreement with each other would not show.
#[test]
fn tensor_components_match_collier_from_every_first_propagator() {
    let mut compared = 0;
    println!("configuration, first propagator: worst relative error for ranks from 1");
    for entry in entries() {
        if entry.components.is_empty() {
            continue;
        }
        let (supplied, _) = Supplied::from_entry(&entry);
        let (propagators, offsets) = (entry.propagators(), vectors(&entry.offsets));
        for first in 0..entry.count() {
            let mut worst = [0.0_f64; 5];
            for (rank, worst) in worst.iter_mut().enumerate().skip(1) {
                let of_rank = || entry.components.iter().filter(|(key, _)| key.len() == rank);
                let size = largest(of_rank().map(|(_, &x)| magnitude(x)));
                for (key, &reference) in of_rank() {
                    let lorentz: Vec<_> = key.bytes().map(|mu| usize::from(mu - b'0')).collect();
                    let mut unit = Numerator::zero(rank);
                    *unit.coefficient_mut(&lorentz) = Complex64::ONE;
                    let ours = integrate_from(
                        &supplied,
                        ClosedForm::PRECISION,
                        &propagators,
                        &offsets,
                        &unit,
                        first,
                    )
                    .unwrap();
                    let error = magnitude(ours.value - reference);
                    assert!(
                        error < 1e-12 * size && error < ours.error + 1e-14 * size,
                        "{} T^{key} from {first}: {:?} for {reference:?}, bound {:e}, largest {size:e}",
                        entry.config,
                        ours.value,
                        ours.error
                    );
                    *worst = worst.max(error / size);
                    compared += 1;
                }
            }
            println!(
                "{:16} {first} {}",
                entry.config,
                row(&worst[1..=entry.count()])
            );
        }
    }
    assert_eq!(compared, 2 * 2 * 14 + 3 * 2 * 34 + 4 * 3 * 69);
}

/// `a·q + b`.
#[derive(Clone, Copy)]
struct Linear {
    a: [f64; 4],
    b: f64,
}

impl Linear {
    /// Coefficients of order one, for momenta of size `scale`.
    fn random(rng: &mut ChaCha8Rng, scale: f64) -> Linear {
        Linear {
            a: std::array::from_fn(|_| rng.random_range(-1.0..1.0)),
            b: scale * rng.random_range(-1.0..1.0),
        }
    }

    /// The same function of the loop momentum measured from offset `p`.
    fn shifted(&self, p: &[f64; 4]) -> Linear {
        Linear {
            a: self.a,
            b: self.b - dot(&self.a, p),
        }
    }
}

fn product(factors: &[Linear]) -> Numerator {
    let mut result = Numerator::zero(factors.len());
    for mut choice in 0..5_usize.pow(factors.len() as u32) {
        let (mut term, mut monomial) = (1.0, vec![]);
        for factor in factors {
            let component = choice % 5;
            choice /= 5;
            if component == 4 {
                term *= factor.b;
            } else {
                term *= factor.a[component] * if component == 0 { 1.0 } else { -1.0 };
                monomial.push(component);
            }
        }
        *result.coefficient_mut(&monomial) += term;
    }
    result
}

/// The integral of a product of linear factors from the table's coefficients
/// and the definition of the covariants: each factor contributes its constant,
/// a momentum, or a metric tensor shared with a later factor.
fn from_table(entry: &Entry, factors: &[Linear], name: &str) -> Laurent {
    let Some((first, rest)) = factors.split_first() else {
        let mut sorted: Vec<_> = name.chars().collect();
        sorted.sort_unstable();
        let key = String::from_iter(sorted);
        return entry.coefficients[if key.is_empty() { "0" } else { &key }];
    };
    let mut sum = from_table(entry, rest, name) * first.b;
    for (k, p) in entry.offsets.iter().enumerate() {
        sum = sum + from_table(entry, rest, &format!("{name}{}", k + 1)) * dot(&first.a, p);
    }
    for (j, partner) in rest.iter().enumerate() {
        let others = [&rest[..j], &rest[j + 1..]].concat();
        let metric = from_table(entry, &others, &format!("{name}00"));
        sum = sum + metric * dot(&first.a, &partner.a);
    }
    sum
}

/// Cuts on the relative error bound of a contraction.
const CUTS: [f64; 5] = [1.0, 1e-2, 1e-4, 1e-6, 1e-8];

/// The bound beside the error on the way to a vanishing Gram determinant, for the
/// single coefficients and for contractions with random numerators.
///
/// The reference's own error is allowed on top of the bound. From a normalised
/// determinant of about 1e-6 down, no independent calculation resolves the
/// highest ranks, and only the agreement of COLLIER's two branches vouches for
/// those values.
#[test]
fn the_error_bound_covers_the_loss_near_a_vanishing_gram_determinant() {
    /// Rounding of the table's coefficients in [`from_table`].
    const ASSEMBLY: f64 = 1e-13;
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_2);
    let mut worst_ratio = 0.0_f64;
    let mut judged = 0;
    let mut contractions = vec![];
    println!("coefficients: error, bound | contraction: error, bound (relative)");
    for entry in entries().iter().filter(|entry| entry.near_gram_zero()) {
        judged += 1;
        let mut error = NOT_COMPARED;
        let mut bound = NOT_COMPARED;
        for (key, rank, ours, reference) in entry.compared() {
            let size = magnitude(reference);
            let deviation = magnitude(ours.value - reference);
            let excess = deviation - 2.0 * entry.reference_error[rank] * size;
            error[rank] = error[rank].max(ratio(deviation, size));
            bound[rank] = bound[rank].max(ratio(ours.error, size));
            worst_ratio = worst_ratio.max(ratio(excess.max(0.0), ours.error));
            assert!(
                excess <= ours.error,
                "{} {:?} T_{key}: off by {deviation:e}, bound {:e}",
                entry.config,
                entry.invariants,
                ours.error
            );
        }
        let (reduced, _) = entry.reduce();
        let offsets = vectors(&entry.offsets);
        let scale = entry.invariants.iter().fold(0.0_f64, |s, p| s.max(p.abs()));
        for rank in 1..=entry.count() {
            let (mut contracted, mut covered) = (0.0_f64, 0.0_f64);
            for _ in 0..20 {
                let factors: Vec<_> = (0..rank)
                    .map(|_| Linear::random(&mut rng, scale.sqrt()))
                    .collect();
                let ours = contract(&reduced, &offsets, &product(&factors));
                let reference = from_table(entry, &factors, "");
                let size = magnitude(reference);
                let deviation = magnitude(ours.value - reference);
                contracted = contracted.max(deviation / size);
                covered = covered.max(ours.error / size);
                contractions.push((ours.relative_error(), deviation / size));
                assert!(
                    deviation <= ours.error + ASSEMBLY * size,
                    "{} {:?} rank {rank}: off by {deviation:e}, bound {:e}",
                    entry.config,
                    entry.invariants,
                    ours.error
                );
            }
            println!(
                "{:14} m0²={:2} det {:.1e} rank {rank}: {:.1e} {:.1e} | {contracted:.1e} {covered:.1e}   (reference {:.0e})",
                entry.config,
                entry.masses[0],
                entry.gram_ratio,
                error[rank],
                bound[rank],
                entry.reference_error[rank],
            );
        }
    }
    println!("largest error/bound of a coefficient: {worst_ratio:.1e}");
    for cut in CUTS {
        let kept: Vec<_> = contractions.iter().filter(|c| c.0 < cut).collect();
        let error = largest(kept.iter().map(|c| c.1));
        println!(
            "cut {cut:.0e} keeps {} of {} contractions, worst error {error:.1e}",
            kept.len(),
            contractions.len()
        );
    }
    assert_eq!(judged, 42);
}

/// The triangle with one mass `m²` in every propagator and a light-like leg,
/// the other two legs having squares `a` and `b`:
/// `(F(a) − F(b))/(a − b)`, where `F(s)/s` is the triangle whose other two legs
/// are light-like, `F(s) = ½ ln²((β + 1)/(β − 1))`, `β² = 1 − 4m²/(s + i0)`.
fn equal_mass_triangle(a: f64, b: f64, m2: f64) -> Complex64 {
    let f = |s: f64| -> Complex64 {
        if s == 0.0 {
            return Complex64::ZERO;
        }
        let beta2 = 1.0 - 4.0 * m2 / s;
        let log = if beta2 < 0.0 {
            Complex64::new(0.0, 2.0 * (0.25 * s / m2).sqrt().asin())
        } else {
            let beta = beta2.sqrt();
            let phase = if s > 0.0 { -std::f64::consts::PI } else { 0.0 };
            Complex64::new(((beta + 1.0) / (beta - 1.0)).abs().ln(), phase)
        };
        log * log * 0.5
    };
    (f(a) - f(b)) / (a - b)
}

/// The massive triangles with a light-like leg and equal masses, tabulated or
/// solved from a box by the first two reduction steps read backwards, against
/// their closed form written here a second time.
///
/// It tests the solution that [`Supplied`] relies on for a box that mixes
/// massless and massive propagators. Blind to `D_0` itself, which enters too.
#[test]
fn supplied_triangles_have_their_closed_forms() {
    let mut compared = 0;
    for entry in entries().iter().filter(|entry| entry.masses[0] != 0.0) {
        for (p, m, value) in Supplied::solved(entry).0.triangles {
            let Some(light_like) = p.iter().position(|&s| s == 0.0) else {
                continue;
            };
            if m[1] != m[0] || m[2] != m[0] {
                continue;
            }
            let (a, b) = (p[(light_like + 1) % 3], p[(light_like + 2) % 3]);
            let expected = equal_mass_triangle(a, b, m[0]);
            let error = magnitude(value - Laurent::constant(expected)) / expected.norm();
            println!("{} {p:?}: {error:.1e}", entry.config);
            assert!(error < 1e-12, "{p:?} {m:?}: {value:?} for {expected}");
            compared += 1;
        }
    }
    // Two tabulated triangles, and all four of four boxes.
    assert_eq!(compared, 2 + 16);
}

/// Two light-like momenta to two of squared masses `out`, seen as the box
/// whose legs follow each other in the order `cycle`.
struct Scattering {
    name: &'static str,
    out: [f64; 2],
    root_s: f64,
    cycle: [usize; 4],
}

impl Scattering {
    /// The offsets of the propagators and the invariants `[p10, p21, p32, p30,
    /// p20, p31]`, those of the legs exact, for `cos θ = 2y − 1`.
    fn at(&self, y: f64) -> ([[f64; 4]; 4], [f64; 6]) {
        let (e, s) = (0.5 * self.root_s, self.root_s * self.root_s);
        let [m3, m4] = self.out;
        let e3 = (s + m3 - m4) / (2.0 * self.root_s);
        let k = ((s - m3 - m4).powi(2) - 4.0 * m3 * m4).sqrt() / (2.0 * self.root_s);
        let (cos, sin) = (2.0 * y - 1.0, 2.0 * (y * (1.0 - y)).sqrt());
        let k3 = [e3, k * sin, 0.0, k * cos];
        // All four incoming.
        let legs = [
            [e, 0.0, 0.0, e],
            [e, 0.0, 0.0, -e],
            k3.map(|x| -x),
            [e3 - 2.0 * e, k3[1], k3[2], k3[3]],
        ];
        // Written so that nothing cancels toward either beam.
        let edge = m3 - 2.0 * e * m3 / (e3 + k);
        let t = edge - 4.0 * e * k * (1.0 - y);
        let u = edge - 4.0 * e * k * y;
        let square = [0.0, 0.0, m3, m4];
        let channel = |i: usize, j: usize| match (i.min(j), i.max(j)) {
            (0, 1) | (2, 3) => s,
            (0, 2) | (1, 3) => t,
            _ => u,
        };
        let [a, b, c, d] = self.cycle;
        let mut offsets = [[0.0; 4]; 4];
        for n in 1..4 {
            offsets[n] = std::array::from_fn(|mu| offsets[n - 1][mu] + legs[self.cycle[n - 1]][mu]);
        }
        let invariants = [
            square[a],
            square[b],
            square[c],
            square[d],
            channel(a, b),
            channel(b, c),
        ];
        (offsets, invariants)
    }
}

/// Angles per scan.
const POINTS: usize = 1000;

/// The squared mass of a massive leg, and the scale `μ²` of the scans.
const M2: f64 = 91.1876 * 91.1876;

/// None, one or two massive legs, at three energies each, seen as the three
/// boxes that differ in more than a rotation or a reflection.
fn scatterings() -> Vec<Scattering> {
    let mut scatterings = vec![];
    for (name, out, energies) in [
        ("massless", [0.0, 0.0], [50.0, 500.0, 14000.0]),
        ("one-mass", [0.0, M2], [100.0, 500.0, 14000.0]),
        ("two-mass", [M2, M2], [200.0, 500.0, 14000.0]),
    ] {
        for root_s in energies {
            for cycle in [[0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 1, 3]] {
                scatterings.push(Scattering {
                    name,
                    out,
                    root_s,
                    cycle,
                });
            }
        }
    }
    scatterings
}

/// How much of a two-to-two phase space a cut on the bound removes, and whether
/// what it keeps is good: boxes with massless lines and none, one or two massive
/// legs, flat in the cosine of the scattering angle, random numerators of
/// every rank. Each integral is reduced from all four choices of the first
/// propagator, and judged both for the first choice and for the one with the
/// smallest bound.
///
/// No reference exists on these points. The difference from the best-bounded of
/// the other three choices stands for the error; it is blind to an error all
/// four share.
#[test]
fn a_cut_on_the_error_bound_keeps_the_central_region() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_3);
    let scatterings = scatterings();
    println!("legs √s cycle rank | cut: % rejected, smallest |cos θ| rejected, worst error kept");
    for scattering in &scatterings {
        // |cos θ|, bound and error of every point, by rank; for the first
        // choice and the best.
        let mut points: [[Vec<(f64, f64, f64)>; 2]; 5] = Default::default();
        for i in 0..POINTS {
            // The midpoint of the i-th of equal intervals of (1 + cos θ)/2.
            let y = (i as f64 + 0.5) / POINTS as f64;
            let (at, [p10, p21, p32, p30, p20, p31]) = scattering.at(y);
            let factors: Vec<_> = (0..4)
                .map(|_| Linear::random(&mut rng, scattering.root_s))
                .collect();
            let mut invariants = [p10, p21, p32, p30, p20, p31];
            let integrals: Vec<_> = (0..4)
                .map(|first| {
                    let propagators = Propagators::quadrangle(invariants, [0.0; 4]);
                    let reduced = tensor_integrals(M2, &propagators, 4).unwrap();
                    let offsets: Vec<_> = (1..4)
                        .map(|k| std::array::from_fn(|mu| at[(first + k) % 4][mu] - at[first][mu]))
                        .collect();
                    // One step round the cycle.
                    let [a, b, c, d, ac, bd] = invariants;
                    invariants = [b, c, d, a, bd, ac];
                    (reduced, vectors(&offsets))
                })
                .collect();
            for rank in 1..=4 {
                let values: Vec<_> = (0..4)
                    .map(|first| {
                        let shifted: Vec<_> = factors[..rank]
                            .iter()
                            .map(|factor| factor.shifted(&at[first]))
                            .collect();
                        let (reduced, offsets) = &integrals[first];
                        contract(reduced, offsets, &product(&shifted))
                    })
                    .collect();
                let cos = (2.0 * y - 1.0).abs();
                let best_of = |candidates: &[usize]| -> usize {
                    let bound = |&i: &usize| values[i].relative_error();
                    let smaller = |a: &usize, b: &usize| bound(a).total_cmp(&bound(b));
                    *candidates.iter().min_by(|a, b| smaller(a, b)).unwrap()
                };
                for (record, judged) in points[rank].iter_mut().zip([0, best_of(&[0, 1, 2, 3])]) {
                    let others: Vec<_> = (0..4).filter(|&i| i != judged).collect();
                    let (ours, other) = (values[judged], values[best_of(&others)]);
                    let difference = magnitude(ours.value - other.value);
                    assert!(
                        difference <= ours.error + other.error,
                        "{} {} rank {rank} at {y}: {difference:e} for {:e} and {:e}",
                        scattering.name,
                        scattering.root_s,
                        ours.error,
                        other.error
                    );
                    let error = difference / magnitude(ours.value);
                    record.push((cos, ours.relative_error(), error));
                }
            }
        }
        for (rank, choices) in points.iter().enumerate().skip(1) {
            for (choice, points) in ["first", "best"].iter().zip(choices) {
                let mut cells = vec![];
                for cut in CUTS {
                    let (kept, rejected): (Vec<_>, Vec<_>) =
                        points.iter().copied().partition(|p| p.1 < cut);
                    let percent = 100.0 * rejected.len() as f64 / POINTS as f64;
                    let edge = rejected.iter().map(|p| p.0).fold(1.0, f64::min);
                    let error = largest(kept.iter().map(|p| p.2));
                    cells.push(format!("{cut:.0e}: {percent:5.1} {edge:.3} {error:.0e}"));
                    assert!(cut < 1e-2 || error < 1e-4, "{error:e} passes {cut:e}");
                    assert!(
                        cut < 1e-2 || *choice == "first" || percent < 2.0,
                        "cut {cut:e} rejects {percent} %"
                    );
                }
                let bad = |limit: f64| points.iter().filter(|p| !(p.2 < limit)).count();
                println!(
                    "{} {} {:?} {rank} {choice} | {} | error above 1e-6, 1e-3: {}, {}",
                    scattering.name,
                    scattering.root_s,
                    scattering.cycle,
                    cells.join(" | "),
                    bad(1e-6),
                    bad(1e-3)
                );
            }
        }
    }
}

/// The per cent of a scan that no choice of first propagator gives with a
/// bound below each cut, as [`integrate_numerator`] reports it, beside the per cent
/// whose first choice alone is not below it. Numerators of rank four.
fn percent_lost(scattering: &Scattering, cuts: &[f64], rng: &mut ChaCha8Rng) -> Vec<[f64; 2]> {
    let mut lost = vec![[0; 2]; cuts.len()];
    for i in 0..POINTS {
        let y = (i as f64 + 0.5) / POINTS as f64;
        let (offsets, invariants) = scattering.at(y);
        let factors: Vec<_> = (0..4)
            .map(|_| Linear::random(rng, scattering.root_s))
            .collect();
        let numerator = product(&factors);
        for (lost, &cut) in lost.iter_mut().zip(cuts) {
            let result = integrate_numerator(
                M2,
                &Propagators::quadrangle(invariants, [0.0; 4]),
                &vectors(&offsets[1..]),
                &numerator,
                Accuracy { target: cut, cut },
            );
            match result {
                Ok(StableIntegral { estimate, first }) => {
                    assert!(estimate.relative_error() < cut);
                    lost[0] += usize::from(first != 0);
                }
                Err(IntegrationError::Unstable { best, .. }) => {
                    assert!(!(best.estimate.relative_error() < cut));
                    *lost = lost.map(|count| count + 1);
                }
                Err(error) => panic!("{} at {y}: {error}", scattering.name),
            }
        }
    }
    lost.iter()
        .map(|lost| lost.map(|count| 100.0 * count as f64 / POINTS as f64))
        .collect()
}

/// The scan where the choice matters most: one massive leg, 9 GeV above
/// threshold, in the leg order whose propagator 0 is a bad choice. A third of
/// the points fails a cut of 1e-2 from there, and about one in a hundred from
/// the best choice.
///
/// Sees a search that returns the first choice. The bands are a few times the
/// counting error; what is counted is the bound, not the error, so a wrong
/// value with the right bound passes here.
#[test]
fn the_choice_of_first_propagator_saves_a_box_near_threshold() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_7);
    let scattering = Scattering {
        name: "one-mass",
        out: [0.0, M2],
        root_s: 100.0,
        cycle: [0, 1, 2, 3],
    };
    let [first, best] = percent_lost(&scattering, &[1e-2], &mut rng)[0];
    println!("lost at 1e-2: {first} % from the first choice, {best} % from the best");
    assert!((30.0..42.0).contains(&first), "{first} %");
    assert!((0.1..2.0).contains(&best), "{best} %");
}

/// The fractions of [`a_cut_on_the_error_bound_keeps_the_central_region`] at
/// rank four, on its points and numerators, from the library's own search.
#[test]
#[ignore = "prints a table; its one informative row is a test of its own"]
fn percentages_lost_after_the_choice_of_first_propagator() {
    let cuts = [1e-2, 1e-4, 1e-6];
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_3);
    println!("legs √s cycle | cut: % lost from the first choice, from the best");
    for scattering in scatterings() {
        let lost = percent_lost(&scattering, &cuts, &mut rng);
        let cells: Vec<_> = cuts
            .iter()
            .zip(&lost)
            .map(|(cut, [first, best])| format!("{cut:.0e}: {first:5.1} {best:5.1}"))
            .collect();
        println!(
            "{:8} {:5} {:?} | {}",
            scattering.name,
            scattering.root_s,
            scattering.cycle,
            cells.join(" | ")
        );
        assert!(lost[0][1] < 2.0, "{} %", lost[0][1]);
    }
}

const PENTAGONS: &str = include_str!("../../validation/oneloop/pentagon_reference.json");

/// An entry of the table of five-point tensors.
struct Pentagon {
    config: String,
    mu2: f64,
    propagators: Propagators,
    offsets: Vec<LorentzVector<f64>>,
    /// By rank, with the Lorentz indices.
    components: [Vec<(Vec<usize>, Laurent)>; 6],
    /// Relative error of the reference per rank.
    reference_error: [f64; 6],
    smallest_box_gram_ratio: f64,
}

impl Pentagon {
    fn new(json: &Value) -> Pentagon {
        let mut components = <[Vec<_>; 6]>::default();
        for (key, value) in json["components"].as_object().expect("components") {
            let lorentz: Vec<_> = match key.as_str() {
                "scalar" => vec![],
                key => key.bytes().map(|mu| usize::from(mu - b'0')).collect(),
            };
            components[lorentz.len()].push((lorentz, laurent(value)));
        }
        assert_eq!(components.each_ref().map(Vec::len), [1, 4, 10, 20, 35, 56]);
        let offsets = json["momenta"].as_array().expect("offsets").iter();
        let offsets: Vec<[f64; 4]> = offsets.map(|p| fixed(&floats(p))).collect();
        Pentagon {
            config: json["config"].as_str().expect("a name").to_owned(),
            mu2: json["mu2"].as_f64().expect("a scale"),
            propagators: Propagators::pentagon(
                fixed(&floats(&json["invariants"])),
                fixed(&floats(&json["masses2"])),
            ),
            offsets: vectors(&offsets),
            components,
            reference_error: fixed(&floats(&json["quad_rel"])),
            smallest_box_gram_ratio: json["smallest_box_gram_ratio"].as_f64().expect("a number"),
        }
    }

    /// Per rank, the worst error and the worst bound of a component reduced from
    /// propagator `first`, relative to the rank's largest component. Asserts that every
    /// bound covers its error.
    fn compare(&self, first: usize) -> [[f64; 6]; 2] {
        let closed = ClosedForm::new(self.mu2);
        let mut result = [[0.0; 6]; 2];
        for (rank, of_rank) in self.components.iter().enumerate() {
            let size = largest(of_rank.iter().map(|(_, x)| magnitude(*x)));
            for (lorentz, reference) in of_rank {
                let mut unit = Numerator::zero(rank);
                *unit.coefficient_mut(lorentz) = Complex64::ONE;
                let ours = integrate_from(
                    &closed,
                    ClosedForm::PRECISION,
                    &self.propagators,
                    &self.offsets,
                    &unit,
                    first,
                )
                .expect("a supported integral");
                let error = magnitude(ours.value - *reference);
                let slack = (2.0 * self.reference_error[rank] + 1e-14) * size;
                assert!(
                    error <= ours.error + slack,
                    "{} T^{lorentz:?} from {first}: off by {error:e}, bound {:e}, largest {size:e}",
                    self.config,
                    ours.error
                );
                for (worst, x) in result.iter_mut().zip([error, ours.error]) {
                    worst[rank] = largest([worst[rank], x / size]);
                }
            }
        }
        result
    }
}

/// The components of five-point tensors up to rank five, from every choice of first
/// propagator, and on the way to kinematic boundaries: a collinear and a soft
/// massless leg, where boxes inside the pentagon lose their Gram determinant, and momenta
/// that become coplanar, where only the pentagon does.
///
/// The reference reduces tensors, or divides by the Gram determinant in fifty digits, where
/// the code compared divides by that of `Y` alone, so this sees every weight and the
/// rational term. Its boxes are the closed forms here and other libraries' there. Blind to
/// internal masses, and to what the table's conversion shares with the module's
/// conventions.
#[test]
fn pentagon_tensors_match_collier() {
    let table: Value = serde_json::from_str(PENTAGONS).expect("the table is JSON");
    let entries = table["entries"].as_array().expect("a list of entries");
    assert_eq!(entries.len(), 24);
    println!("configuration, smallest Gram ratio of a box; error, bound per rank from 0, best first propagator");
    for entry in entries.iter().map(Pentagon::new) {
        let from = [0, 1, 2, 3, 4].map(|first| entry.compare(first));
        let best = |which: usize, rank: usize| {
            from.iter()
                .map(|result| result[which][rank])
                .fold(f64::INFINITY, f64::min)
        };
        let [errors, bounds] = [0, 1].map(|which| [0, 1, 2, 3, 4, 5].map(|rank| best(which, rank)));
        println!(
            "{:20} {:.0e}  {} | {}",
            entry.config,
            entry.smallest_box_gram_ratio,
            row(&errors),
            row(&bounds)
        );
        if !entry.config.starts_with("gram.") {
            for (rank, result) in from.iter().flat_map(|r| r[0].iter().enumerate()) {
                let tolerance = PENTAGON_TOLERANCE[rank] + 2.0 * entry.reference_error[rank];
                assert!(
                    *result < tolerance,
                    "{} rank {rank}: {result:e}",
                    entry.config
                );
            }
        }
    }
}

/// Largest accepted deviation of a component per rank, relative to the rank's largest, away
/// from the kinematic boundaries.
const PENTAGON_TOLERANCE: [f64; 6] = [1e-12, 1e-12, 1e-11, 1e-10, 1e-9, 1e-7];

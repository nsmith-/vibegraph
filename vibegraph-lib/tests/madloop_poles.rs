//! The insertion operator and the virtual provider against MadLoop, point by point and
//! coefficient by coefficient (`validation/nlo/madloop_poles.json`).
//!
//! Both sides are Laurent coefficients of the same expansion, so nothing is converted:
//!
//! | | MadLoop | here |
//! |---|---|---|
//! | prefactor | `(αs/2π)·(4π)^ε/Γ(1−ε)` | the same, [`LaurentCoefficients`] |
//! | `μR` | inside the coefficients | inside the coefficients |
//! | scheme | CDR, four-dimensional Born | the same |
//! | normalisation | ratio to the Born, any average cancels | divided by the summed Born |
//! | ultraviolet | MS-bar `αs`, four massless flavours, `b` and `t` decoupled | poles of a renormalised amplitude, `n_f` read from the model's masses |
//!
//! **Poles**: a renormalised one-loop amplitude has the poles of `−I⊗B`. The four-parton
//! rows are where that needs the colour-correlated Borns `B_ik` as dynamics: with two or
//! three coloured legs colour conservation fixes every `B_ik` to a multiple of `B`.
//!
//! **Finite part**: only where [`QuarkLineProvider`] admits the Born.
//!
//! The Born and the poles are compared on MadLoop's points without heavy-quark loops too
//! (`validation/oneloop/madloop_reference.json`), where the lepton pair with one and with
//! two partons is.
//!
//! Not seen: a finite error of `I` outside the provider's class, anything in `K`, `P` or
//! the dipoles, and an exchange of the collinear constants `γ_i` between legs, of which
//! the single pole has only the sum.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use vibegraph::helas::eval::BoundAmplitude;
use vibegraph::helas::LorentzVector;
use vibegraph::nlo::insertion::{BornPoint, LaurentCoefficients};
use vibegraph::nlo::integrand::process::massless_quarks;
use vibegraph::nlo::subtraction::{CorrelatedBorn, Legs, Subprocesses};
use vibegraph::nlo::virtuals::{OutsideClass, QuarkLineProvider, VirtualProvider};
use vibegraph::ufo::sm::{sm_model, SMRestrict};
use vibegraph::ufo::EvaluatedModel;

#[derive(Deserialize)]
struct Reference {
    n_f_massless: u32,
    alpha_s: f64,
    points: Vec<Point>,
}

#[derive(Deserialize)]
struct Point {
    process: String,
    sqrt_s: f64,
    mu_r: f64,
    momenta: Vec<[f64; 4]>,
    born_summed: f64,
    double_pole: f64,
    single_pole: f64,
    finite: f64,
}

/// A process of the reference: its name, incoming and outgoing PDG codes, the QCD order
/// of its Born, and whether the provider covers it.
type Process = (&'static str, [i64; 2], [i64; 2], u32, bool);

const PROCESSES: [Process; 7] = [
    ("e+ e- > u u~", [-11, 11], [2, -2], 0, true),
    ("u u~ > e+ e-", [2, -2], [-11, 11], 0, true),
    ("d u~ > e- ve~", [1, -2], [11, -12], 0, true),
    ("u u~ > z g", [2, -2], [23, 21], 1, false),
    ("u u~ > g g", [2, -2], [21, 21], 2, false),
    ("u g > u g", [2, 21], [2, 21], 2, false),
    ("g g > g g", [21, 21], [21, 21], 2, false),
];

/// Largest `|difference|`, relative to the sum of the moduli of the terms a coefficient
/// is made of. The largest measured is 3e-13; MadLoop's own accuracy estimate is 3e-11 at
/// its worst point.
const TOLERANCE: f64 = 1e-10;

fn reference() -> Reference {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo/madloop_poles.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `I⊗B` and `2 Re⟨M₀|M₁⟩` at a point, the second where the provider has it, over the
/// Born, and the size of the terms the poles of the first cancel among.
struct Evaluated {
    insertion: LaurentCoefficients,
    virtual_part: Option<LaurentCoefficients>,
    born: f64,
    single_pole_scale: f64,
}

fn over(l: LaurentCoefficients, born: f64) -> LaurentCoefficients {
    LaurentCoefficients {
        double_pole: l.double_pole / born,
        single_pole: l.single_pole / born,
        finite: l.finite / born,
    }
}

fn evaluate(
    born: &CorrelatedBorn,
    evaluated: &EvaluatedModel,
    point: &Point,
    n_f: u32,
) -> Evaluated {
    let momenta: Vec<LorentzVector<f64>> = point
        .momenta
        .iter()
        .map(|&[e, x, y, z]| LorentzVector::new(e, x, y, z))
        .collect();
    let bound = BoundAmplitude::<f64>::bind(born.evaluator(), evaluated);
    let mut scratch = bound.scratch_space();
    let correlations = born.correlations();
    let mut correlated = vec![0.0; correlations.pairs().len()];
    let summed =
        bound.eval_color_correlated_m2(correlations, &momenta, &mut scratch, &mut correlated);
    let at = BornPoint {
        pairs: correlations.pairs(),
        momenta: &momenta,
        born: summed,
        correlated: &correlated,
    };
    let mu_r2 = point.mu_r * point.mu_r;
    let virtual_part = match QuarkLineProvider.amplitude(born.diagrams(), evaluated) {
        Ok(amplitude) => Some(amplitude.interference(&momenta, summed, mu_r2)),
        Err(refusal) => {
            assert!(
                matches!(refusal.reason, OutsideClass::ColouredLegs(..)),
                "{refusal}"
            );
            None
        }
    };
    let single_pole_scale = 1.0
        + correlated.iter().map(|b| (b / summed).abs()).sum::<f64>()
            * (mu_r2 / (point.sqrt_s * point.sqrt_s)).ln().abs();
    Evaluated {
        insertion: over(at.i_operator(mu_r2, n_f), summed),
        virtual_part: virtual_part.map(|v| over(v, summed)),
        born: summed,
        single_pole_scale,
    }
}

/// Every coefficient of every point.
///
/// Catches a wrong `B_ik` (sign, colour factor, leg), a wrong logarithm or its argument,
/// `γ_g` with another number of flavours, a finite constant of the quark form factor, and
/// a Born that differs from MadLoop's.
#[test]
fn poles_and_finite_parts_are_madloops() {
    let reference = reference();
    let mut evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    evaluated.set_alpha_s(reference.alpha_s).unwrap();
    let n_f = massless_quarks(&evaluated).len() as u32;
    assert_eq!(n_f, reference.n_f_massless);

    let mut failures = Vec::new();
    let mut seen = BTreeSet::new();
    println!("| process | sqrt(s) | muR | Born | 1/eps^2 | 1/eps | finite |");
    println!("|---|---|---|---|---|---|---|");
    for (name, incoming, outgoing, qcd, in_class) in PROCESSES {
        let orders = BTreeMap::from([("QCD".to_owned(), qcd), ("QED".to_owned(), 2 - qcd)]);
        let mut subprocesses = Subprocesses::new(&evaluated, &orders);
        let born = subprocesses
            .born(&Legs::new(&incoming, &outgoing))
            .unwrap()
            .unwrap_or_else(|| panic!("{name} has no diagram"));
        for point in reference.points.iter().filter(|p| p.process == name) {
            let got = evaluate(&born, &evaluated, point, n_f);
            assert_eq!(got.virtual_part.is_some(), in_class, "{name}");
            let mut compare = |what: &str, got: f64, want: f64, scale: f64| -> String {
                let off = (got - want) / scale;
                if off.is_nan() || off.abs() > TOLERANCE {
                    failures.push(format!(
                        "{name}, sqrt(s) = {}, muR = {}, {what}: {got} against {want}",
                        point.sqrt_s, point.mu_r
                    ));
                }
                format!("{off:+.1e}")
            };
            let born = compare("Born", got.born, point.born_summed, point.born_summed);
            let insertion = got.insertion;
            let double = compare(
                "double pole of -I",
                -insertion.double_pole,
                point.double_pole,
                point.double_pole.abs(),
            );
            let single = compare(
                "single pole of -I",
                -insertion.single_pole,
                point.single_pole,
                got.single_pole_scale,
            );
            let finite = got.virtual_part.map_or("outside".to_owned(), |v| {
                compare("double pole of V", v.double_pole, point.double_pole, 1.0);
                let scale = got.single_pole_scale;
                compare("single pole of V", v.single_pole, point.single_pole, scale);
                let scale = 1.0 + point.finite.abs();
                compare("finite part of V", v.finite, point.finite, scale)
            });
            println!(
                "| {name} | {} | {} | {born} | {double} | {single} | {finite} |",
                point.sqrt_s, point.mu_r
            );
            seen.insert((name, point.sqrt_s as u64, point.mu_r as u64));
        }
    }
    assert_eq!(seen.len(), reference.points.len(), "a point was not read");
    assert_eq!(seen.len(), 4 * PROCESSES.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[derive(Deserialize)]
struct LightReference {
    alpha_s: f64,
    processes: Vec<LightProcess>,
}

#[derive(Deserialize)]
struct LightProcess {
    process: String,
    n_f: u32,
    alpha_s_power_of_born: u32,
    points: Vec<LightPoint>,
}

#[derive(Deserialize)]
struct LightPoint {
    sqrt_s: f64,
    mu_r: f64,
    momenta: Vec<[f64; 4]>,
    born_summed: f64,
    double_pole: f64,
    single_pole: f64,
}

fn pdg_codes(legs: &str) -> Vec<i64> {
    legs.split_whitespace()
        .map(|name| match name {
            "u" => 2,
            "u~" => -2,
            "d" => 1,
            "d~" => -1,
            "g" => 21,
            "z" => 23,
            "e-" => 11,
            "e+" => -11,
            other => panic!("leg {other}"),
        })
        .collect()
}

/// The Born and the poles of `−I⊗B` at every point of the bank without heavy-quark loops:
/// four coloured legs beside a lepton pair or a `Z`, three beside a lepton pair, and four
/// quarks.
///
/// The poles need no loop integral, so this holds the reference of the processes with
/// loops of five propagators against a second calculation whether or not the engine has
/// them. Catches momenta, helicity sums or a normalisation that the two sides read
/// differently, and a `B_ik` that is wrong beside a colour singlet. Blind to every finite
/// part and to a single helicity configuration.
#[test]
fn the_poles_without_heavy_quarks_are_madloops() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/oneloop/madloop_reference.json");
    let reference: LightReference =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    evaluated.set_alpha_s(reference.alpha_s).unwrap();
    println!("process, n_f: worst deviation of the Born, 1/eps^2, 1/eps");
    let mut failures = Vec::new();
    for process in &reference.processes {
        let name = &process.process;
        let (incoming, outgoing) = name.split_once(" > ").unwrap();
        let (incoming, outgoing) = (pdg_codes(incoming), pdg_codes(outgoing));
        let qcd = process.alpha_s_power_of_born;
        let qed = outgoing.len() as u32 - qcd;
        let orders = BTreeMap::from([("QCD".to_owned(), qcd), ("QED".to_owned(), qed)]);
        let mut subprocesses = Subprocesses::new(&evaluated, &orders);
        let born = subprocesses
            .born(&Legs::new(&incoming, &outgoing))
            .unwrap()
            .unwrap_or_else(|| panic!("{name} has no diagram"));
        let mut worst = [0.0_f64; 3];
        for point in &process.points {
            let point = Point {
                process: name.clone(),
                sqrt_s: point.sqrt_s,
                mu_r: point.mu_r,
                momenta: point.momenta.clone(),
                born_summed: point.born_summed,
                double_pole: point.double_pole,
                single_pole: point.single_pole,
                finite: f64::NAN,
            };
            let got = evaluate(&born, &evaluated, &point, process.n_f);
            let off = [
                got.born / point.born_summed - 1.0,
                got.insertion.double_pole / point.double_pole + 1.0,
                (got.insertion.single_pole + point.single_pole) / got.single_pole_scale,
            ];
            if !off.iter().all(|x| x.abs() <= TOLERANCE) {
                failures.push(format!("{name} {} {}: {off:?}", point.sqrt_s, point.mu_r));
            }
            for (worst, x) in worst.iter_mut().zip(off) {
                *worst = worst.max(x.abs());
            }
        }
        let [born, double, single] = worst;
        println!(
            "{name:17} {}: {born:.1e} {double:.1e} {single:.1e}",
            process.n_f
        );
    }
    assert_eq!(reference.processes.len(), 22);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

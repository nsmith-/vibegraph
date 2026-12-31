//! The poles of the one-loop engine against those of the insertion operator beyond the
//! class of the analytic provider, near singular kinematics of the Born.
//!
//! Needs `loop_sm` of the MadGraph submodule.

use std::path::Path;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::process::{NloProcess, PointScratch};
use super::tests::{beams_along_z, renormalisation};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::insertion::LaurentCoefficients;
use crate::nlo::virtuals::VirtualProvider;
use crate::oneloop::amplitude::provider::OneLoopProvider;
use crate::phasespace::rambo_massless;
use crate::ufo::loop_model::LoopModel;
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

fn loop_sm() -> LoopModel {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models/loop_sm");
    LoopModel::load(&path, None).unwrap()
}

fn largest(v: &LaurentCoefficients) -> f64 {
    let coefficients = [v.double_pole, v.single_pole, v.finite];
    coefficients.into_iter().fold(0.0, |m, c| m.max(c.abs()))
}

/// The two poles of `V + I`, each over the size the integrand's assertion judges it by.
fn uncancelled(v: &LaurentCoefficients, i: &LaurentCoefficients) -> [f64; 2] {
    [
        (v.double_pole + i.double_pole).abs() / i.double_pole.abs(),
        (v.single_pole + i.single_pole).abs() / (i.double_pole.abs() + i.single_pole.abs()),
    ]
}

/// The larger of the two, and `NaN` if either is.
fn worse([a, b]: [f64; 2]) -> f64 {
    if a > b || a.is_nan() {
        a
    } else {
        b
    }
}

/// The median and the largest of `values`, a `NaN` above all.
fn distribution(mut values: Vec<f64>) -> String {
    values.sort_by(f64::total_cmp);
    let last = values.len() - 1;
    format!(
        "median {:.1e}, worst {:.1e}",
        values[last / 2],
        values[last]
    )
}

/// `u ū g` production over `loop_sm` with the engine: a Born the analytic provider does
/// not cover, whose own collinear and soft limits spoil the reduction.
fn three_jets(model: &LoopModel) -> NloProcess {
    let card = parse_proc_card("generate e+ e- > j j g", &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, model.model()).unwrap();
    let evaluated = EvaluatedModel::from_model(model.model().clone());
    NloProcess::new(&sets, &evaluated, &OneLoopProvider::new(model.clone())).unwrap()
}

/// Points of `u ū g` at 500 GeV: the gluon with a scaled invariant `small` to the quark
/// alone, or to both.
fn singular(small: f64, soft: bool, turns: u32) -> Vec<Vec<Momentum>> {
    let other = if soft { 0.7 * small } else { 0.3 };
    let angle = |turn: u32| 0.3 + 0.5 * f64::from(turn);
    (0..turns)
        .map(|turn| three_body(500.0, small, other, angle(turn)))
        .collect()
}

/// Near a collinear limit the engine's poles leave a relative `1e-10`, and closer still
/// it has no value. An integration in a debug build passes both: the first within the
/// engine's own bound, the second as a `NaN`.
///
/// Catches an engine that states no bound, or one too small. How a too small bound is
/// seen is tested with a made-up provider.
#[test]
fn the_engine_states_the_accuracy_of_its_poles() {
    let model = loop_sm();
    let process = three_jets(&model);
    let mu_r = 91.188;
    let bound = process.bind(renormalisation(mu_r)).unwrap();
    let born = &bound.born[0];
    let legs = born.subprocess().legs();
    assert_eq!(legs.pdg()[4], 21, "{legs}");
    let engine = OneLoopProvider::new(model.clone());
    let evaluated = EvaluatedModel::from_model(model.model().clone());
    let set = born.subprocess().correlated().diagrams();
    let engine = engine.amplitude(set, &evaluated).unwrap();
    let mut scratch = PointScratch::default();
    for (small, has_value) in [(5e-5, true), (5e-7, false)] {
        for momenta in singular(small, false, 3) {
            let point = born.point(&momenta, &mut scratch);
            assert_eq!(born.one_loop(&point).is_finite(), has_value, "{small:e}");
            let stated = engine.rounding_bound(&momenta, point.born, mu_r * mu_r);
            let v = engine.interference(&momenta, point.born, mu_r * mu_r);
            if has_value {
                let i = point.i_operator(mu_r * mu_r, process.n_f());
                assert!(
                    worse(uncancelled(&v, &i)) > 1e-10,
                    "a harder point is needed"
                );
                assert!(stated < 1e-2 * largest(&v), "{stated:e} of {v:?}");
            } else {
                assert_eq!(stated, f64::INFINITY);
            }
        }
    }
}

/// How well the poles of the engine cancel those of the insertion operator beyond the
/// analytic provider's class, as the gluon of `e+ e− → u ū g` becomes collinear or soft.
#[test]
#[ignore = "prints the poles of V + I near singular Born kinematics"]
fn poles_near_singular_kinematics() {
    let model = loop_sm();
    let process = three_jets(&model);
    let mu_r = 91.188;
    let mu_r2 = mu_r * mu_r;
    let bound = process.bind(renormalisation(mu_r)).unwrap();
    let born = &bound.born[0];
    let evaluated = EvaluatedModel::from_model(model.model().clone());
    let set = born.subprocess().correlated().diagrams();
    let engine = OneLoopProvider::new(model.clone())
        .amplitude(set, &evaluated)
        .unwrap();
    println!("{} at 500 GeV, muR = {mu_r}", born.subprocess().legs());
    let study = |what: &str, points: Vec<Vec<Momentum>>| {
        let mut scratch = PointScratch::default();
        let (mut poles, mut bounds, mut used) = (Vec::new(), Vec::new(), Vec::new());
        let mut stops = 0;
        for momenta in &points {
            let point = born.point(momenta, &mut scratch);
            let v = engine.interference(momenta, point.born, mu_r2);
            let i = point.i_operator(mu_r2, process.n_f());
            let stated = engine.rounding_bound(momenta, point.born, mu_r2);
            poles.push(worse(uncancelled(&v, &i)));
            bounds.push(stated / largest(&v));
            let left = (v.double_pole + i.double_pole).abs();
            used.push(left.max((v.single_pole + i.single_pole).abs()) / stated);
            let evaluate = std::panic::AssertUnwindSafe(|| born.one_loop(&point));
            stops += u32::from(std::panic::catch_unwind(evaluate).is_err());
        }
        let nan = poles.iter().filter(|p| p.is_nan()).count();
        let fired = poles.iter().filter(|&&p| !(p <= 1e-10)).count();
        println!(
            "  {what}, {} points: no value {nan}, above 1e-10 {fired}, stopped {stops}\n    \
             poles {}\n    bound {}\n    poles over bound {}",
            points.len(),
            distribution(poles),
            distribution(bounds),
            distribution(used)
        );
    };
    for soft in [false, true] {
        for exponent in 1..=9 {
            let small = 0.5 * 10f64.powi(-exponent);
            let kind = if soft { "soft" } else { "collinear" };
            study(&format!("{kind} {small:.0e}"), singular(small, soft, 8));
        }
    }
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    let flat = (0..300).map(|_| {
        let mut momenta = beams_along_z(500.0);
        momenta.extend(rambo_massless(500.0, 3, &mut rng));
        momenta
    });
    study("flat", flat.collect());
}

/// `e+ e− → 1 2 3` with `y13 = 2p1·p3/s`, `y23 = 2p2·p3/s`, in a plane turned by `angle`
/// about an axis that is neither the beam's nor in the plane.
fn three_body(sqrt_s: f64, y13: f64, y23: f64, angle: f64) -> Vec<Momentum> {
    let e = [1.0 - y23, 1.0 - y13, y13 + y23].map(|x| 0.5 * sqrt_s * x);
    // p1 along the first axis; p3's direction from 2 p1·p3 = 2 E1 E3 (1 − cos).
    let half = (y13 * sqrt_s * sqrt_s / (4.0 * e[0] * e[2])).min(1.0);
    let (cos, sin) = (1.0 - 2.0 * half, 2.0 * (half * (1.0 - half)).sqrt());
    let p3 = [e[2] * cos, e[2] * sin];
    let p2 = [-e[0] - p3[0], -p3[1]];
    let axes = {
        let (s, c) = angle.sin_cos();
        let (st, ct) = (0.8_f64.sin(), 0.8_f64.cos());
        ([c * ct, s, -c * st], [-s * ct, c, s * st])
    };
    let place = |e: f64, p: [f64; 2]| {
        let at = |k: usize| p[0] * axes.0[k] + p[1] * axes.1[k];
        Momentum::new(e, at(0), at(1), at(2))
    };
    let mut momenta = beams_along_z(sqrt_s);
    momenta.extend([place(e[0], [e[0], 0.0]), place(e[1], p2), place(e[2], p3)]);
    momenta
}

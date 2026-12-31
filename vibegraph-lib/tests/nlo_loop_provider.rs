//! The one-loop engine as the virtual of `e+ e− → j j` at next-to-leading order, against
//! the analytic provider: point by point where the integration goes, and as a cross
//! section; and the tree-level content of `loop_sm`, which the engine has to be used with,
//! against that of the interned Standard Model.
//!
//! The analytic provider covers this process, so nothing here tests the engine beyond one
//! vertex correction. What it does test is the wiring: the momenta, Born, scale and
//! normalisation an integrand hands to a provider.
//!
//! Needs `loop_sm` of the MadGraph submodule, and no other data:
//!
//!     cargo test -p vibegraph-lib --features extended-validation \
//!                --test nlo_loop_provider -- --nocapture

#[path = "common/loop_provider.rs"]
mod loop_provider;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use loop_provider::{distribution, largest, loop_sm, report, uncancelled, worse, Comparison};
use num_complex::Complex64;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use vibegraph::budget::{Budget, StopSignal};
use vibegraph::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
use vibegraph::hadronic::{process_external_legs, FixedBeams};
use vibegraph::helas::eval::BoundAmplitude;
use vibegraph::helas::LorentzVector;
use vibegraph::nlo::integrand::process::{NloProcess, PointScratch, Renormalisation};
use vibegraph::nlo::integrand::{Estimate, FixedBeamNlo, NloCrossSection, Part};
use vibegraph::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use vibegraph::oneloop::amplitude::provider::OneLoopProvider;
use vibegraph::phasespace::rambo_massless;
use vibegraph::runcard::RunCard;
use vibegraph::ufo::loop_model::LoopModel;
use vibegraph::ufo::parameters::ParamNature;
use vibegraph::ufo::sm::{sm_model, SMRestrict};
use vibegraph::ufo::{EvaluatedModel, UFOModel};

type Momentum = LorentzVector<f64>;

fn enumerate(line: &str, model: &Arc<UFOModel>) -> Vec<DiagramSet> {
    let card = parse_proc_card(&format!("generate {line}"), &ParsingOptions::default()).unwrap();
    generate_from_proc_card(&card, model).unwrap()
}

fn expand(line: &str, model: &Arc<UFOModel>, provider: &dyn VirtualProvider) -> NloProcess {
    let evaluated = EvaluatedModel::from_model(model.clone());
    NloProcess::new(&enumerate(line, model), &evaluated, provider)
        .unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn renormalisation(mu_r: f64) -> Renormalisation {
    let source = AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
    Renormalisation::at(&source, mu_r)
}

/// The run cards of the two-jet rate on and above the `Z` pole.
const CARDS: [&str; 2] = ["ee91_jj_run_card.dat", "ee500_jj_run_card.dat"];

fn run_card(name: &str) -> (RunCard, Renormalisation) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/nlo")
        .join(name);
    let card = RunCard::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(card.fixed_ren_scale);
    let renormalisation = renormalisation(card.scale);
    (card, renormalisation)
}

fn integrand<'a>(process: &'a NloProcess, model: &UFOModel, card: &str) -> FixedBeamNlo<'a> {
    let (card, renormalisation) = run_card(card);
    let evaluator = process.born()[0].correlated().evaluator();
    let evaluated = process.evaluated();
    let beams =
        FixedBeams::from_run_card(&card, &process_external_legs(evaluator, model, evaluated));
    FixedBeamNlo::new(process, beams, renormalisation, &card).unwrap()
}

/// Two massless incoming momenta along the beam axis.
fn incoming(sqrt_s: f64) -> Vec<Momentum> {
    let e = 0.5 * sqrt_s;
    vec![
        Momentum::new(e, 0.0, 0.0, e),
        Momentum::new(e, 0.0, 0.0, -e),
    ]
}

fn run(integrand: &FixedBeamNlo, (neval, niter): (usize, usize), seed: u64) -> NloCrossSection {
    integrand.integrate(Budget::Fixed { neval, niter }, seed, &StopSignal::default())
}

/// `V` of the engine at the points two integrations of `e+ e− → j j` visit, all three
/// coefficients, every light flavour.
///
/// Catches momenta, a Born, a scale or a normalisation handed over differently from what
/// the engine takes them for, and a flavour with another's amplitude. Blind to an argument
/// the integrand gives both wrongly, which the poles of `V + I` see, and to anything done
/// with the result.
#[test]
fn the_engine_gives_the_analytic_virtual_at_the_points_of_the_two_jet_rate() {
    let model = loop_sm();
    for card in CARDS {
        let comparison = Comparison::new(model.clone(), 5);
        let process = expand("e+ e- > j j", model.model(), &comparison);
        run(&integrand(&process, model.model(), card), (40_000, 3), 1);
        let bound = process.bind(run_card(card).1).unwrap();
        let visits = report(
            &format!("e+ e- > j j on {card}"),
            &comparison,
            &bound,
            process.n_f(),
        );
        assert!(visits.len() > 2_000, "{} points", visits.len());
        let flavours: BTreeSet<&str> = visits.iter().map(|v| v.subprocess.as_str()).collect();
        assert_eq!(flavours.len(), 4, "{flavours:?}");
        for visit in &visits {
            let off = visit.deviation();
            assert!(off < 1e-11, "off by {off:e} at {visit:?}");
        }
    }
}

/// The number of a part that a reader compares, and its error.
fn show(e: Estimate) -> String {
    format!("{:.8e} ± {:.1e}", e.value, e.error)
}

/// How far `a` is from `b` in units of the error of `b`.
fn in_errors(a: Estimate, b: Estimate) -> f64 {
    if a.value == b.value {
        return 0.0;
    }
    (a.value - b.value).abs() / b.error
}

/// `σ_NLO(e+ e− → j j)` three times with the same seeds: the interned Standard Model with
/// the analytic virtual, `loop_sm` with the analytic virtual, and `loop_sm` with the
/// engine. All sample the same points, so they agree far inside the statistical error.
///
/// Catches any difference between the two models in any part, and between the two
/// providers; the numbers themselves are checked against closed forms elsewhere. The
/// integration of a debug build also runs the assertion on the poles at every point.
#[test]
fn the_two_jet_rate_depends_on_neither_the_provider_nor_the_model() {
    let model = loop_sm();
    let line = "e+ e- > j j";
    let (sm, loops) = (sm_model(SMRestrict::Default), model.model());
    let interned = expand(line, &sm, &QuarkLineProvider);
    let counted = Comparison::new(model.clone(), u64::MAX);
    let analytic = expand(line, loops, &counted);
    let engine = expand(line, loops, &OneLoopProvider::new(model.clone()));
    for card in CARDS {
        for seed in 1..3 {
            let runs = [(&interned, &sm), (&analytic, loops), (&engine, loops)];
            let runs = runs.map(|(process, model)| {
                let start = Instant::now();
                let result = run(&integrand(process, model, card), (2_000, 5), seed);
                (result, start.elapsed().as_secs_f64())
            });
            let [(interned, _), (analytic, fast), (engine, slow)] = &runs;
            println!(
                "{card}, seed {seed}: {} virtual points so far; the engine is {:.2}% of its run",
                counted.calls(),
                100.0 * (1.0 - fast / slow)
            );
            for ((r, seconds), name) in runs.iter().zip(["sm, form factor", "loop_sm", "engine"]) {
                println!(
                    "  {name:16} LO {}, V+I {}, R-D {}, NLO {}, {seconds:.2} s",
                    show(r.lo()),
                    show(r.part(Part::OneLoop).sigma),
                    show(r.part(Part::Real).sigma),
                    show(r.nlo()),
                );
            }
            for part in Part::ALL {
                let sigma = |r: &NloCrossSection| r.part(part).sigma;
                for (what, a, b) in [
                    ("model", analytic, interned),
                    ("provider", engine, analytic),
                ] {
                    let off = in_errors(sigma(a), sigma(b));
                    assert!(off < 1e-6, "{part}: the {what} moves it by {off:e} errors");
                }
            }
            let v = engine.part(Part::OneLoop).sigma;
            assert!(v.value > 10.0 * v.error, "V + I = {}", show(v));
        }
    }
}

// ---------------------------------------------------------------------------
// The tree-level model of `loop_sm`

/// The external parameters by block and code, with the name the model gives them.
fn externals(e: &EvaluatedModel, model: &UFOModel) -> BTreeMap<(String, Vec<i32>), (String, f64)> {
    let externals = model.params.externals.iter();
    externals
        .filter_map(|p| match &p.nature {
            ParamNature::External {
                lha_block,
                lha_code,
                ..
            } => Some((
                (lha_block.to_lowercase(), lha_code.clone()),
                (p.name.clone(), e.card_value(&p.name)),
            )),
            _ => None,
        })
        .collect()
}

/// Every parameter card entry of the interned model is one of `loop_sm`, by the same name
/// and at the same value, and the only one `loop_sm` has besides is `MU_R`. Every derived
/// parameter both define has one value.
///
/// Catches a mass, width or coupling that a run with the engine would take differently
/// from a run without. Blind to parameters only one of them defines, which it prints.
#[test]
fn loop_sm_has_the_parameters_of_the_interned_model() {
    let (sm, loops) = (sm_model(SMRestrict::Default), loop_sm());
    let loops = loops.model();
    let values = [&sm, loops].map(|m| EvaluatedModel::from_model(m.clone()));
    let [sm_card, mut loop_card] = [externals(&values[0], &sm), externals(&values[1], loops)];
    let scale = loop_card.remove(&("loop".to_owned(), vec![1])).unwrap();
    assert_eq!(scale, ("MU_R".to_owned(), 91.188));
    assert_eq!(sm_card, loop_card);

    let [a, b] = values.map(|v| v.param_values.into_iter().collect::<BTreeMap<_, _>>());
    let mut worst: f64 = 0.0;
    let mut shared = 0;
    for (name, x) in &a {
        if let Some(y) = b.get(name) {
            shared += 1;
            let size = x.norm().max(f64::MIN_POSITIVE);
            let off = (x - y).norm() / size;
            assert!(off < 1e-14, "{name}: {x} against {y}");
            worst = worst.max(off);
        }
    }
    let only = |a: &BTreeMap<String, Complex64>, b: &BTreeMap<String, Complex64>| -> Vec<String> {
        a.keys().filter(|n| !b.contains_key(*n)).cloned().collect()
    };
    println!(
        "{shared} shared parameters, worst {worst:.1e}; only in sm {:?}; only in loop_sm {:?}",
        only(&a, &b),
        only(&b, &a)
    );
}

/// The legs of a subprocess. The models spell the gluon `g` and `G`.
fn codes(set: &DiagramSet, model: &UFOModel) -> Vec<i64> {
    let code = |name: &String| model.particle(model.particle_id(name).unwrap()).pdg_code;
    let legs = set.particles_in.iter().chain(&set.particles_out);
    legs.map(code).collect()
}

/// The Born amplitudes over the two models, by helicity, as complex numbers without a
/// common phase taken out, or for several colour flows the squares of each flow and of the
/// whole: the processes the analytic provider covers, and some with
/// gluons, `W`s, photons and Higgs bosons.
///
/// Catches a coupling, a sign of a vertex or a width that differs. Blind to vertices of
/// none of these processes.
#[test]
fn the_born_amplitudes_are_those_of_the_interned_model() {
    let (sm, loops) = (sm_model(SMRestrict::Default), loop_sm());
    let loops = loops.model();
    let mut rng = ChaCha8Rng::seed_from_u64(0x10_0b5);
    for line in [
        "e+ e- > j j",
        "u u~ > e+ e-",
        "d d~ > e+ e-",
        "u d~ > e+ ve",
        "e- u > e- u",
        "u u~ > e+ e- g",
        "u d~ > e+ ve g",
        "u u~ > d d~",
        "u u~ > u u~",
        "g g > g g",
        "u u~ > a a",
        "e+ e- > mu+ mu- a",
        "u u~ > e+ e- ve ve~",
        "e+ e- > ve ve~ u u~ g",
    ] {
        let [a, b] =
            [&sm, loops].map(|m| (enumerate(line, m), EvaluatedModel::from_model(m.clone())));
        assert_eq!(a.0.len(), b.0.len(), "{line}");
        let mut worst: f64 = 0.0;
        let mut diagrams = [0, 0];
        for (sa, sb) in a.0.iter().zip(&b.0) {
            assert_eq!(
                codes(sa, &sm),
                codes(sb, loops),
                "the order of the subprocesses"
            );
            diagrams[0] += sa.diagrams.len();
            diagrams[1] += sb.diagrams.len();
            let ea = vibegraph::helas::eval::AmplitudeEvaluator::compile(sa, &sm).unwrap();
            let eb = vibegraph::helas::eval::AmplitudeEvaluator::compile(sb, loops).unwrap();
            assert_eq!(ea.helicities(), eb.helicities());
            let ba = BoundAmplitude::<f64>::bind(&ea, &a.1);
            let bb = BoundAmplitude::<f64>::bind(&eb, &b.1);
            let (mut wa, mut wb) = (ba.scratch_space(), bb.scratch_space());
            for _ in 0..4 {
                let mut momenta = incoming(200.0);
                momenta.extend(rambo_massless(200.0, sa.particles_out.len(), &mut rng));
                let (ma, mb) = (ba.eval_m2(&momenta, &mut wa), bb.eval_m2(&momenta, &mut wb));
                worst = worst.max((ma / mb - 1.0).abs());
                if ea.n_flows() > 1 {
                    let flows = [(&ba, &mut wa), (&bb, &mut wb)].map(|(amplitude, work)| {
                        let mut flows = vec![0.0; ea.n_flows()];
                        amplitude.eval_jamp2(&momenta, work, &mut flows);
                        flows
                    });
                    for (x, y) in flows[0].iter().zip(&flows[1]) {
                        worst = worst.max((x / y - 1.0).abs());
                    }
                    continue;
                }
                let table: Vec<(Complex64, Complex64)> = (ea.helicities().iter())
                    .map(|h| {
                        (
                            ba.eval_amplitude(&momenta, h, &mut wa),
                            bb.eval_amplitude(&momenta, h, &mut wb),
                        )
                    })
                    .collect();
                let size = table.iter().fold(0.0, |m: f64, (x, _)| m.max(x.norm()));
                assert!(size > 0.0, "{line}: no amplitude");
                let off = table
                    .iter()
                    .fold(0.0, |m: f64, (x, y)| m.max((x - y).norm()));
                worst = worst.max(off / size);
            }
        }
        println!("{line:22} diagrams {diagrams:?}, worst {worst:.1e}");
        assert!(worst < 1e-11, "{line}: {worst:e}");
    }
}

// ---------------------------------------------------------------------------
// Studies

/// The comparison of the first test on as many points as an ordinary run has.
#[test]
#[ignore = "minutes; prints the distribution over many points"]
fn many_points() {
    let model = loop_sm();
    for card in CARDS {
        let comparison = Comparison::new(model.clone(), 1);
        let process = expand("e+ e- > j j", model.model(), &comparison);
        run(&integrand(&process, model.model(), card), (40_000, 6), 2);
        let bound = process.bind(run_card(card).1).unwrap();
        report(
            &format!("e+ e- > j j on {card}"),
            &comparison,
            &bound,
            process.n_f(),
        );
    }
}

/// `u ū g` production over `loop_sm` with the engine: a Born the analytic provider does
/// not cover, whose own collinear and soft limits spoil the reduction.
fn three_jets(model: &LoopModel) -> NloProcess {
    expand(
        "e+ e- > j j g",
        model.model(),
        &OneLoopProvider::new(model.clone()),
    )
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
/// seen is tested with a made-up provider beside the integrand.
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
#[ignore = "minutes; prints the poles of V + I near singular Born kinematics"]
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
        let mut momenta = incoming(500.0);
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
    let mut momenta = incoming(sqrt_s);
    momenta.extend([place(e[0], [e[0], 0.0]), place(e[1], p2), place(e[2], p3)]);
    momenta
}

//! The emission strategies on samples with negative weights, drawn from an
//! integrand whose integrals are known in closed form.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::lhef::parse::LheFile;
use crate::lhef::record::{LheParticle, STATUS_INCOMING, STATUS_OUTGOING};
use crate::unweight::blocks::BlockedPass;
use crate::unweight::signed_tests::{assert_seeds_agree, exact, scanned, SignedRegions};
use crate::unweight::{AcceptedPoint, MaxRule};

const NORMS: [EventNorm; 3] = [EventNorm::Average, EventNorm::Sum, EventNorm::Unity];

/// An event of process `process` holding `x` and `y` in its first outgoing leg.
fn record(process: usize, x: f64, y: f64) -> LheEvent {
    let leg = |status, px, py| LheParticle {
        pdg: 13,
        status,
        mothers: [0, 0],
        color: [0, 0],
        momentum: [50.0, px, py, 0.0],
        mass: 0.0,
        lifetime: 0.0,
        spin: 1.0,
    };
    LheEvent {
        attributes: Vec::new(),
        process_id: process as i32 + 1,
        weight: f64::NAN,
        scale: 91.188,
        alpha_qed: 0.0075,
        alpha_qcd: 0.118,
        particles: vec![
            leg(STATUS_INCOMING, 0.0, 0.0),
            leg(STATUS_INCOMING, 0.0, 0.0),
            leg(STATUS_OUTGOING, x, y),
        ],
        trailer: Vec::new(),
        source: None,
    }
}

fn weighted(record: LheEvent, weight: f64, part: usize) -> WeightedEvent {
    WeightedEvent {
        record,
        weight,
        part,
        reweights: Vec::new(),
        lo_record: None,
    }
}

/// [`SignedRegions::standard`] unweighted: each channel a process and a part of
/// its own, in one pass or in one per part.
struct Regions {
    integrand: SignedRegions,
    passes: Vec<BlockedPass<(), 0>>,
}

impl Regions {
    fn new(seed: u64, by_part: bool) -> Self {
        let integrand = SignedRegions::standard();
        let unweighter = scanned(&integrand, 2_000, seed, MaxRule::default());
        let passes = if by_part {
            (0..integrand.regions.len())
                .map(|k| {
                    BlockedPass::in_lane(unweighter.restricted_to(k..k + 1), seed, 10_000, k as u64)
                })
                .collect()
        } else {
            vec![BlockedPass::new(unweighter, seed, 10_000)]
        };
        Regions { integrand, passes }
    }

    fn draw(&mut self, lane: usize) -> Option<WeightedEvent> {
        let prepare = |_: &AcceptedPoint, _: [f64; 0]| ();
        let (p, ()) = self.passes[lane].next(&self.integrand, &prepare)?;
        Some(weighted(
            record(p.channel, p.u[0], p.u[1]),
            p.weight,
            p.channel,
        ))
    }
}

impl EventSource for Regions {
    fn next_event(&mut self) -> Option<WeightedEvent> {
        self.draw(0)
    }
    fn restart(&mut self) {
        self.passes.iter_mut().for_each(BlockedPass::restart);
    }
    fn sigma_pb(&self) -> f64 {
        self.passes.iter().map(BlockedPass::sigma_from_events).sum()
    }
    fn sigma_abs_pb(&self) -> f64 {
        self.passes
            .iter()
            .map(BlockedPass::sigma_abs_from_events)
            .sum()
    }
    fn draws_by_part(&self) -> bool {
        self.passes.len() > 1
    }
    fn next_event_in(&mut self, part: usize) -> Option<WeightedEvent> {
        self.draw(part)
    }
    fn part_sigma_pb(&self, part: usize) -> Option<f64> {
        self.passes.get(part).map(BlockedPass::sigma_from_events)
    }
    fn part_sigma_abs_pb(&self, part: usize) -> Option<f64> {
        self.passes
            .get(part)
            .map(BlockedPass::sigma_abs_from_events)
    }
}

/// Weights handed out in turn, all of one part and process.
struct Cycle {
    weights: Vec<f64>,
    next: usize,
}

impl EventSource for Cycle {
    fn next_event(&mut self) -> Option<WeightedEvent> {
        let weight = self.weights[self.next % self.weights.len()];
        self.next += 1;
        Some(weighted(record(0, 0.0, 0.0), weight, 0))
    }
    fn restart(&mut self) {
        self.next = 0;
    }
    fn sigma_pb(&self) -> f64 {
        self.weights.iter().sum()
    }
    fn sigma_abs_pb(&self) -> f64 {
        self.weights.iter().map(|w| w.abs()).sum()
    }
}

/// A plan of the exact cross sections of [`SignedRegions::standard`], one process
/// per channel, and one part per channel where `parts`. The integration has no
/// error, so what the file declares as one is the sample's.
fn plan(nevents: usize, norm: EventNorm, parts: bool) -> EmitPlan {
    let regions = SignedRegions::standard().regions;
    let total = exact(&regions);
    EmitPlan {
        nevents,
        sigma_pb: total.net(),
        sigma_err_pb: 0.0,
        sigma_abs_pb: total.modulus(),
        parts: if parts {
            regions
                .iter()
                .map(|&r| {
                    let part = exact(&[r]);
                    PartSigma {
                        sigma_pb: part.net(),
                        sigma_err_pb: 0.0,
                        sigma_abs_pb: part.modulus(),
                    }
                })
                .collect()
        } else {
            Vec::new()
        },
        beam_pdg: [-11, 11],
        beam_energy: [45.6, 45.6],
        pdf_group: [0, 0],
        pdf_set: [0, 0],
        process_ids: (1..=regions.len() as i32).collect(),
        process_sigmas: Vec::new(),
        trailer: Vec::new(),
        header: None,
        header_blocks: Vec::new(),
        reweights: Vec::new(),
        event_norm: norm,
        systematics: None,
    }
}

fn emit(
    strategy: &dyn UnweightStrategy,
    source: &mut dyn EventSource,
    plan: &EmitPlan,
) -> (LheFile, EmitSummary, String) {
    let mut out = Vec::new();
    let summary = strategy.emit(source, plan, &mut out).expect("emit");
    let text = String::from_utf8(out).expect("ASCII");
    let file = LheFile::parse(&text).expect("our own file parses");
    (file, summary, text)
}

/// The three strategies that write signed samples, with whether the plan and the
/// source are split in parts. A one-pass source fills every plan but `Quota`'s.
fn strategies(seed: u64) -> Vec<(&'static str, Box<dyn UnweightStrategy>, bool, bool)> {
    vec![
        ("buffer", Box::new(Buffer), true, false),
        ("unit", Box::new(UnitWeight::new(seed)), true, false),
        ("quota", Box::new(Quota::new(seed)), true, true),
    ]
}

/// What a file's weights are worth in picobarns: their mean, their sum, or, for
/// weights of one, the plan's modulus times their mean.
fn worth(file: &LheFile, norm: EventNorm, sigma_abs: f64, f: impl Fn(&LheEvent) -> f64) -> f64 {
    let sum: f64 = file.events.iter().map(|e| e.weight * f(e)).sum();
    match norm {
        EventNorm::Average => sum / file.events.len() as f64,
        EventNorm::Sum => sum,
        EventNorm::Unity => sigma_abs * sum / file.events.len() as f64,
    }
}

/// The statistical error of the mean of `f(e)·sign(e)` over a file's events, those
/// of one stratum varying among themselves alone: `√(Σ (n_g/n)²·var_g/n_g)`.
fn mean_error(
    file: &LheFile,
    stratum: impl Fn(&LheEvent) -> usize,
    f: &dyn Fn(&LheEvent) -> f64,
) -> f64 {
    let mut groups = [(0.0, 0.0, 0.0); 6];
    for e in &file.events {
        let term = f(e) * e.weight.signum();
        let g = &mut groups[stratum(e)];
        *g = (g.0 + 1.0, g.1 + term, g.2 + term * term);
    }
    let variance: f64 = groups
        .iter()
        .filter(|g| g.0 > 0.0)
        .map(|(n, sum, squares)| squares - sum * sum / n)
        .sum();
    variance.sqrt() / file.events.len() as f64
}

/// Every strategy under every `event_norm`, over ten seeds, read back off the
/// bytes: the mean or the sum of the written weights is the signed integral, in
/// each process apart, one of which is negative; the signed mean of both
/// coordinates is the closed form's; and `<init>` declares the signed cross
/// section, per process and in sum, and the largest modulus as `XMAXUP`.
///
/// `Buffer`'s total is exact in each file, the others' an estimate with a
/// binomial error; `Unit` and `Quota` write every weight at `±` one modulus.
/// Catches a sign lost on the way to the file, the modulus put in for `σ` in
/// `XSECUP` or `σ` for the modulus in the weights, a quota taken from the net
/// cross section of a part, and a normalisation by the net weight. Blind to an
/// error common to the source's closed form and the plan's, which the
/// unweighting tests hold apart, and to a reader's use of the sign.
#[test]
fn signed_files_are_worth_the_signed_cross_section() {
    let nevents = 3_000;
    let regions = SignedRegions::standard().regions;
    let total = exact(&regions);
    let by_process = regions.iter().map(|&r| exact(&[r])).collect::<Vec<_>>();
    assert!(by_process[1].net() < 0.0, "a process of negative net sum");
    for norm in NORMS {
        for which in 0..3 {
            let mut sigma = Vec::new();
            let mut centred = [Vec::new(), Vec::new()];
            let mut per_process = [Vec::new(), Vec::new()];
            let mut declared = [Vec::new(), Vec::new()];
            let mut name = "";
            for seed in 1..=10 {
                let (label, strategy, parts, by_part) = strategies(seed).swap_remove(which);
                name = label;
                let plan = plan(nevents, norm, parts);
                let mut source = Regions::new(seed, by_part);
                let (file, summary, _) = emit(strategy.as_ref(), &mut source, &plan);
                let n = file.events.len() as f64;
                let worth_of =
                    |f: &dyn Fn(&LheEvent) -> f64| worth(&file, norm, plan.sigma_abs_pb, f);
                // Only what varies inside the strata a strategy leaves free
                // scatters: `Quota` fixes the count of each part, and `Buffer`
                // the weight of each part and sign.
                let stratum = |e: &LheEvent| match name {
                    "unit" => 0,
                    "quota" => e.process_id as usize,
                    _ => 2 * e.process_id as usize + sign_slot(e.weight),
                };
                let error_of = |f: &dyn Fn(&LheEvent) -> f64| {
                    plan.sigma_abs_pb * mean_error(&file, stratum, f)
                };
                let one = |_: &LheEvent| 1.0;
                sigma.push((worth_of(&one), error_of(&one)));
                for (k, mean) in total.means().into_iter().enumerate() {
                    let f = move |e: &LheEvent| e.particles[2].momentum[k + 1] - mean;
                    centred[k].push((worth_of(&f), error_of(&f)));
                }
                for p in 0..2 {
                    let f = move |e: &LheEvent| f64::from(e.process_id == p as i32 + 1);
                    per_process[p].push((worth_of(&f), error_of(&f)));
                    let entry = file.init.processes[p];
                    declared[p].push((entry.xsec_pb, entry.xerr_pb));
                }

                assert_eq!(
                    file.init.weight_strategy,
                    match norm {
                        EventNorm::Average => WeightStrategy::MeanCrossSectionPb,
                        _ => WeightStrategy::SumCrossSectionPb,
                    }
                );
                let xsecup: f64 = file.init.processes.iter().map(|p| p.xsec_pb).sum();
                assert!(
                    (xsecup / total.net() - 1.0).abs() < 1e-5,
                    "{name}: {xsecup}"
                );
                assert!((summary.xsec_pb / total.net() - 1.0).abs() < 1e-9);
                let largest = file
                    .events
                    .iter()
                    .map(|e| e.weight.abs())
                    .fold(0.0, f64::max);
                assert!((summary.xmax / largest - 1.0).abs() < 1e-6);
                assert!(file
                    .init
                    .processes
                    .iter()
                    .all(|p| p.xmax <= largest * (1.0 + 1e-6)));
                let negative = file.events.iter().filter(|e| e.weight < 0.0).count();
                assert_eq!(summary.negative, negative as u64);
                if name != "buffer" {
                    let modulus = match norm {
                        EventNorm::Average => total.modulus(),
                        EventNorm::Sum => total.modulus() / n,
                        EventNorm::Unity => 1.0,
                    };
                    let one_modulus = |e: &LheEvent| (e.weight.abs() / modulus - 1.0).abs() < 1e-6;
                    assert!(file.events.iter().all(one_modulus), "{name} {norm:?}");
                }
            }
            let what = |q: &str| format!("{name}, {norm:?}, {q}");
            if name == "buffer" && norm != EventNorm::Unity {
                // Normalised part by part and sign by sign: exact in every file.
                for (value, _) in &sigma {
                    assert!((value / total.net() - 1.0).abs() < 1e-5, "{value}");
                }
                for (values, want) in per_process.iter().zip(&by_process) {
                    for (value, _) in values {
                        assert!((value / want.net() - 1.0).abs() < 1e-5, "{value}");
                    }
                }
            } else if name != "buffer" {
                assert_seeds_agree(&what("σ"), &sigma, total.net());
                for p in 0..2 {
                    assert_seeds_agree(&what("process"), &per_process[p], by_process[p].net());
                    if name == "unit" {
                        assert_seeds_agree(&what("XSECUP"), &declared[p], by_process[p].net());
                    }
                }
            }
            // `Buffer` under `unity` flattens its overweights and is no estimate.
            if name != "buffer" || norm != EventNorm::Unity {
                assert_seeds_agree(&what("x"), &centred[0], 0.0);
                assert_seeds_agree(&what("y"), &centred[1], 0.0);
            }
        }
    }
}

/// `XERRUP` of a process against the spread of its `XSECUP` over 200 samples,
/// where the integration has no error of its own and the two processes sit in one
/// part, so that only the sample splits them.
///
/// The cross section of a process is `σ₊f₊ − σ₋f₋`, whose two terms' errors add;
/// an error taken from the process's share of the net `σ` is wrong here by a
/// factor of several, since one share is negative. Overweight copies add a few
/// percent the binomial form leaves out. Blind to the integration's part of the
/// error, which the next test reads.
#[test]
fn the_declared_process_error_is_the_samples_spread() {
    let plan = plan(1_000, EventNorm::Average, false);
    let mut entries = [Vec::new(), Vec::new()];
    for seed in 0..200 {
        let mut source = OnePart(Regions::new(seed, false));
        let (file, ..) = emit(&UnitWeight::new(seed), &mut source, &plan);
        for (p, entry) in file.init.processes.iter().enumerate() {
            entries[p].push((entry.xsec_pb, entry.xerr_pb));
        }
    }
    for of_process in &entries {
        let n = of_process.len() as f64;
        let mean = of_process.iter().map(|e| e.0).sum::<f64>() / n;
        let spread =
            (of_process.iter().map(|e| (e.0 - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
        let declared = of_process.iter().map(|e| e.1).sum::<f64>() / n;
        // 200 samples measure a spread to 5 %.
        assert!(
            (spread / declared - 1.0).abs() < 0.2,
            "spread {spread} against a declared {declared}"
        );
    }
}

/// [`Regions`] with every event in part `0`.
struct OnePart(Regions);

impl EventSource for OnePart {
    fn next_event(&mut self) -> Option<WeightedEvent> {
        self.0.next_event().map(|e| WeightedEvent { part: 0, ..e })
    }
    fn restart(&mut self) {
        self.0.restart();
    }
    fn sigma_pb(&self) -> f64 {
        self.0.sigma_pb()
    }
    fn sigma_abs_pb(&self) -> f64 {
        self.0.sigma_abs_pb()
    }
}

/// [`process_share`] by hand: a part of `σ = 1 ± 0.5` with `σ_abs = 5`, so
/// `σ₊ = 3` and `σ₋ = 2`, a process with half the positive and a quarter of the
/// negative weight. `XSECUP = 1.5 − 0.5 = 1`; its share of the modulus is
/// `(1.5 + 0.5)/5 = 0.4`, so the integration gives it `0.2`; the shares
/// themselves add `9·¼/100` and `4·(3/16)/50`.
///
/// Without negative weights the same numbers are the binomial form's.
#[test]
fn a_process_share_adds_its_two_signs() {
    let part = PartSigma {
        sigma_pb: 1.0,
        sigma_err_pb: 0.5,
        sigma_abs_pb: 5.0,
    };
    let (xsec, variance) = process_share(&part, [0.5, 0.25], [100.0, 50.0]);
    assert!((xsec - 1.0).abs() < 1e-14);
    assert!((variance - (0.04 + 0.0225 + 0.015)).abs() < 1e-14);

    let unsigned = PartSigma::unsigned(4.0, 0.5);
    let (xsec, variance) = process_share(&unsigned, [0.25, 0.0], [100.0, 0.0]);
    assert_eq!(xsec, 1.0);
    assert!((variance - (0.125f64.powi(2) + 16.0 * 0.1875 / 100.0)).abs() < 1e-14);
}

/// The quoted error of a signed sample's estimate against the spread of the
/// estimate over 400 accept/reject samples of 500 events, on weights that nearly
/// cancel: `+1` on 0.52 of the interval, `−1` on 0.46 and a peak of `±20` on 0.02,
/// against a maximum of 5.
///
/// `σ̂·√(Σw²)/Σw`, right for positive weights, would divide by the cancelling sum;
/// it is unbounded here and far off in the median. Blind to the correction of
/// order the efficiency the estimate drops, which the test's tolerance holds.
#[test]
fn the_sample_error_survives_a_cancellation() {
    let (w_max, events, replicas) = (5.0, 500, 400);
    let mut rng = ChaCha8Rng::seed_from_u64(0xCA9CE1);
    let (mut estimates, mut quoted, mut net) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..replicas {
        let (mut weights, mut trials) = (Vec::with_capacity(events), 0u64);
        while weights.len() < events {
            trials += 1;
            let x: f64 = rng.random();
            let f: f64 = match x {
                x if x < 0.52 => 1.0,
                x if x < 0.98 => -1.0,
                x if x < 0.99 => 20.0,
                _ => -20.0,
            };
            let r = f.abs() / w_max;
            if rng.random::<f64>() < r {
                weights.push(r.max(1.0).copysign(f));
            }
        }
        let unit = w_max / trials as f64;
        let sum: f64 = weights.iter().sum();
        let modulus: f64 = weights.iter().map(|w| w.abs()).sum();
        estimates.push(unit * sum);
        let error = sample_estimate_error(unit * modulus, weights.iter().copied());
        quoted.push(error);
        net.push(sum.abs() / modulus);
    }
    let n = replicas as f64;
    let mean = estimates.iter().sum::<f64>() / n;
    let spread = (estimates.iter().map(|e| (e - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    let q = quoted.iter().sum::<f64>() / n;
    assert!((mean - 0.06).abs() < 4.0 * spread / n.sqrt(), "mean {mean}");
    assert!(
        (spread / q - 1.0).abs() < 0.12,
        "spread {spread}, quoted {q}"
    );
    net.sort_by(f64::total_cmp);
    assert!(net[replicas / 2] < 0.1, "the weights do not cancel");
}

/// A sample whose signs cancel exactly has a cross section of zero, weights that
/// are finite and not zero, and an error that is not zero: nothing divides by the
/// net weight.
#[test]
fn an_exact_cancellation_is_an_ordinary_sample() {
    for norm in NORMS {
        let mut plan = plan(200, norm, false);
        plan.process_ids = vec![1];
        (plan.sigma_pb, plan.sigma_abs_pb) = (0.0, 4.0);
        for (name, strategy, ..) in strategies(3) {
            let mut source = Cycle {
                weights: vec![1.0, -1.0],
                next: 0,
            };
            let (file, summary, _) = emit(strategy.as_ref(), &mut source, &plan);
            let sum: f64 = file.events.iter().map(|e| e.weight).sum();
            assert_eq!(sum, 0.0, "{name} {norm:?}");
            assert!(file.events.iter().all(|e| e.weight.abs() > 1e-3));
            assert_eq!(file.init.processes[0].xsec_pb, 0.0);
            assert!(summary.xmax > 0.0 && summary.sample_sigma_err_pb > 0.0);
            assert_eq!(summary.negative, 100);
        }
    }
}

/// What does not fit a strategy or its plan is refused by name: a signed plan
/// under stochastic rounding, whose `IDWTUP` declares weights of `+1`; an event of
/// a sign the plan gives no cross section, in every strategy, so that a signed
/// source cannot run on a plan made for a positive one; and a modulus integral
/// below the cross section.
#[test]
fn what_a_signed_sample_cannot_be_is_refused() {
    let refusal = |strategy: &dyn UnweightStrategy, weights: &[f64], plan: &EmitPlan| {
        let mut source = Cycle {
            weights: weights.to_vec(),
            next: 0,
        };
        strategy
            .emit(&mut source, plan, &mut Vec::new())
            .expect_err("refused")
    };
    let mut one = plan(100, EventNorm::Average, false);
    one.process_ids = vec![1];
    let stochastic = StochasticRounding::new(1);
    let why = refusal(&stochastic, &[1.0, -1.0], &one);
    assert!(matches!(why, EmitError::SignUnsupported { .. }), "{why}");
    assert!(why.to_string().contains("stochastic rounding"));
    assert!(why.to_string().contains("IDWTUP = +3"));

    let mut unsigned = one.clone();
    unsigned.sigma_abs_pb = unsigned.sigma_pb;
    let why = refusal(&stochastic, &[1.0, -1.0], &unsigned);
    assert!(matches!(why, EmitError::SignUnsupported { .. }), "{why}");
    let mut negative = one.clone();
    negative.sigma_pb = -negative.sigma_abs_pb;
    let mut below = one.clone();
    below.sigma_abs_pb = 0.5 * below.sigma_pb;
    for (name, strategy, ..) in strategies(1) {
        for plan in [&unsigned, &negative] {
            let why = refusal(strategy.as_ref(), &[1.0, -1.0], plan);
            assert!(
                matches!(why, EmitError::UndeclaredSign { .. }),
                "{name}: {why}"
            );
        }
        let why = refusal(strategy.as_ref(), &[1.0], &below);
        assert!(
            matches!(why, EmitError::ModulusBelowSigma { .. }),
            "{name}: {why}"
        );
    }
}

/// The closing record of a signed sample counts its negative records and compares
/// its absolute cross section; an unsigned one's has no such line.
#[test]
fn the_closing_record_states_the_modulus_of_a_signed_sample() {
    let plan = plan(500, EventNorm::Average, true);
    let mut source = Regions::new(5, true);
    let (_, summary, text) = emit(&Quota::new(5), &mut source, &plan);
    let records = sample_records_in(&text);
    let [record] = records.as_slice() else {
        panic!("{} records", records.len())
    };
    let modulus = record.modulus.expect("a signed sample's line");
    assert_eq!(modulus.negative, summary.negative);
    assert!((modulus.sample_pb / summary.sample_sigma_abs_pb - 1.0).abs() < 1e-5);
    assert!((modulus.integration_pb / plan.sigma_abs_pb - 1.0).abs() < 1e-5);
    assert_eq!(record.parts.len(), 2, "the lines after it are still read");

    let mut one = plan.clone();
    one.parts.clear();
    one.process_ids = vec![1];
    one.sigma_abs_pb = one.sigma_pb;
    let mut source = Cycle {
        weights: vec![1.0],
        next: 0,
    };
    let (.., text) = emit(&UnitWeight::new(5), &mut source, &one);
    assert_eq!(sample_records_in(&text)[0].modulus, None);
    assert!(!text.contains("modulus"));
}

/// Every strategy writes the attributes an event came with on each record it
/// makes of it, the copies of an overweight one included.
#[test]
fn a_strategy_keeps_the_event_attributes() {
    struct Tagged(Cycle);
    impl EventSource for Tagged {
        fn next_event(&mut self) -> Option<WeightedEvent> {
            let mut event = self.0.next_event()?;
            let sign = event.weight.signum().to_string();
            event.record.attributes = vec![
                ("sign".to_string(), sign),
                ("npLO".to_string(), "0".to_string()),
            ];
            Some(event)
        }
        fn restart(&mut self) {
            self.0.restart();
        }
        fn sigma_pb(&self) -> f64 {
            self.0.sigma_pb()
        }
        fn sigma_abs_pb(&self) -> f64 {
            self.0.sigma_abs_pb()
        }
    }
    let mut plan = plan(300, EventNorm::Average, false);
    plan.process_ids = vec![1];
    for (name, strategy, ..) in strategies(2) {
        let mut source = Tagged(Cycle {
            weights: vec![1.0, 2.5, -1.0],
            next: 0,
        });
        let (file, ..) = emit(strategy.as_ref(), &mut source, &plan);
        assert_eq!(file.events.len(), 300);
        for e in &file.events {
            let names: Vec<_> = e.attributes.iter().map(|a| a.0.as_str()).collect();
            assert_eq!(names, ["sign", "npLO"], "{name}");
            assert_eq!(e.attributes[0].1, e.weight.signum().to_string(), "{name}");
        }
    }
}

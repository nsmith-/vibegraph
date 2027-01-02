//! The loops with their rational terms and counterterms: the poles, the finite parts of the
//! analytic provider and of MadLoop, the Ward identity of the finite part, and the provider.
//! All of it over MadGraph's `loop_sm`, whose counterterms these are.

use serde::Deserialize;

use super::*;
use crate::nlo::virtuals::{OutsideClass, QuarkLineProvider, VirtualProvider};
use crate::oneloop::amplitude::provider::{OneLoopProvider, QuarkLoops};
use crate::oneloop::amplitude::renormalised::{PointError, RenormalisedAmplitude};
use crate::oneloop::diagrams::LoopRefusal;
use crate::oneloop::testing::{
    ENFORCE_FIVE_POINT_PROCESSES, FIVE_POINT_PROCESSES, LOOP_SM as COUNTERTERMS,
};
use crate::ufo::loop_model::LoopModel;
use crate::ufo::loop_sm::loop_sm;

mod massive;

static LOOP_SM: LazyLock<EvaluatedModel> =
    LazyLock::new(|| EvaluatedModel::from_model(COUNTERTERMS.model().clone()));

fn born(process: &str) -> DiagramSet {
    trees(process, LOOP_SM.model())
}

fn subprocess(name: &str) -> Subprocess {
    subprocess_with(name, &LoopContent::massless_coloured(&LOOP_SM))
}

fn subprocess_with(name: &str, content: &LoopContent) -> Subprocess {
    Subprocess::over(&LOOP_SM, name, content)
}

/// The loop model with a massless `b`.
fn without_b_mass() -> LoopModel {
    loop_sm(SMRestrict::NoBMass).unwrap()
}

fn renormalised(name: &str, content: &LoopContent) -> RenormalisedAmplitude {
    RenormalisedAmplitude::compile(&born(name), &COUNTERTERMS, &LOOP_SM, content).unwrap()
}

/// With the counterterms the poles are those of the colour charges and nothing else, per
/// flow and helicity as complex numbers, and in the interference those of the insertion
/// operator, at two scales. Also with `u` quarks alone in the loops, and with `c`
/// forbidden, where charges and coupling take `n_f = 1` and 3: the loops and the
/// counterterms count the same flavours.
///
/// `u u~ > z z` and `u u~ > w+ w-` have more than one colourless boson on the quark line.
///
/// Blind to every finite part, the rational terms among them.
#[test]
fn the_renormalised_poles_are_the_insertion_operators() {
    let ufo = LOOP_SM.model();
    let massless = LoopContent::massless_coloured(&LOOP_SM);
    let only_u = LoopContent::new(
        ufo,
        (0..ufo.particles.len()).map(ParticleId::from).filter(|&p| {
            let particle = ufo.particle(p);
            particle.color == 8 || particle.pdg_code == 2
        }),
    );
    let without_c = massless.clone().forbidding(ufo, ufo.particle_id("c"));
    let cases = PROCESSES
        .iter()
        .chain(&["u u~ > z z", "u u~ > w+ w-"])
        .chain(&WITH_PENTAGONS)
        .map(|&name| (name, &massless, N_F))
        .chain([
            ("u u~ > u u~", &only_u, 1),
            ("g g > g g", &only_u, 1),
            ("u u~ > g g", &only_u, 1),
            ("u u~ > u u~", &without_c, 3),
        ]);
    let mut rng = ChaCha8Rng::seed_from_u64(0x9101);
    for (name, content, n_f) in cases {
        let s = subprocess_with(name, content);
        let whole = renormalised(name, content);
        let momenta = s.point(&mut rng);
        let (b, correlated) = s.born_squared(&momenta);
        let own = whole.born_squared(&s.amplitude.born_flows(&momenta));
        assert!((own / b - 1.0).abs() < 1e-12, "{name}: {own} {b}");
        let point = BornPoint {
            pairs: s.charges.pairs(),
            momenta: &momenta,
            born: b,
            correlated: &correlated,
        };
        for mu in [91.188_f64, 350.0] {
            let mu2 = mu * mu;
            let flows = whole.flow_amplitudes(&momenta, mu2).unwrap();
            let linear = worst_deviation(&s, &flows, &momenta, mu2, n_f, 0.0);
            let i = point.i_operator(mu2, n_f);
            let v = whole.interference(&momenta, mu2).unwrap();
            let size = i.double_pole.abs().max(i.single_pole.abs()).max(b);
            let left = [
                v.value.double_pole + i.double_pole,
                v.value.single_pole + i.single_pole,
            ];
            let summed = worst_of(left.map(f64::abs)) / size;
            println!("{name:14} n_f {n_f} mu {mu:7}: flows {linear:.1e} interference {summed:.1e}");
            let tolerance = left_by_rounding(name);
            assert!(linear < tolerance && summed < tolerance, "{name}");
        }
    }
}

/// The Ward identity of an external gluon in all three coefficients: with the rational terms
/// and the counterterms, the amplitude vanishes when the gluon's polarisation vector is its
/// momentum.
///
/// Configurations without a Born take part, which no interference sees. Blind to a
/// gauge-invariant set of terms, among them a closed quark loop with its own rational terms.
/// In `u u~ > z g` it does not see the rational terms at all: without them the finite part
/// vanishes as well.
#[test]
fn a_longitudinal_gluon_decouples() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x9102);
    for (name, leg) in LONGITUDINAL {
        let whole = renormalised(name, &LoopContent::massless_coloured(&LOOP_SM));
        let momenta = subprocess(name).point(&mut rng);
        let mut parts = longitudinal_loops(whole.loops(), leg, &momenta, 8100.0);
        let [_, _, without] = cancellation(&parts);
        let alter = |external: &mut [WaveformSlot<f64>]| longitudinal(external, leg, &momenta);
        let born = whole.loops().born_flows(&momenta);
        parts.push(
            whole
                .altered_counterterm_flows(&momenta, &born, 8100.0, &alter)
                .unwrap(),
        );
        let left = cancellation(&parts);
        println!("{name} leg {leg}: {left:?}; finite part of the loops alone {without:.1e}");
        assert!(
            left.iter().all(|&c| c < left_by_rounding(name)),
            "{name} leg {leg}: {left:?}"
        );
        assert_eq!(without > 1e-3, name != "u u~ > z g", "{name}: {without}");
    }
}

/// On the processes the analytic provider admits, this one gives its three coefficients:
/// `−8 + π²` for a quark pair, `−8` for a scattered quark, in units of `C_F B` at
/// `μR² = Q²`. This fixes the scheme of the rational terms. Without coloured legs both are
/// zero.
///
/// Blind to every loop but the vertex correction.
#[test]
fn the_provider_agrees_with_the_quark_form_factor() {
    let engine = OneLoopProvider::new(COUNTERTERMS.clone());
    let mut rng = ChaCha8Rng::seed_from_u64(0x9103);
    let c_f = 4.0 / 3.0;
    for (name, constant) in [
        ("e+ e- > u u~", Some(-8.0 + PI * PI)),
        ("u u~ > e+ e-", Some(-8.0 + PI * PI)),
        ("u d~ > e+ ve", Some(-8.0 + PI * PI)),
        ("e- u > e- u", Some(-8.0)),
        ("u~ e- > u~ e-", Some(-8.0)),
        ("u u~ > z h", None),
        ("e+ e- > u u~ h", None),
        ("e+ e- > mu+ mu-", None),
    ] {
        let set = born(name);
        let analytic = QuarkLineProvider.amplitude(&set, &LOOP_SM).unwrap();
        let computed = engine.amplitude(&set, &LOOP_SM).unwrap();
        let s = subprocess(name);
        for mu2 in [8100.0, 122_500.0] {
            let momenta = s.point(&mut rng);
            // Not the amplitude's own Born: the answer is a multiple of the one given.
            let b = 1.7;
            let want = analytic.interference(&momenta, b, mu2);
            let got = computed.interference(&momenta, b, mu2);
            let errors = [
                got.double_pole - want.double_pole,
                got.single_pole - want.single_pole,
                got.finite - want.finite,
            ];
            let error = worst_of(errors.map(f64::abs));
            println!("{name:16}: {got:?} off {error:.1e}");
            assert!(error < 1e-10, "{name}: {got:?} {want:?}");
            if let Some(constant) = constant {
                let leg = |i: usize| s.charges.pairs().legs()[i];
                let (p, q) = (momenta[leg(0)], momenta[leg(1)]);
                let q2 =
                    2.0 * (p.e() * q.e() - p.px() * q.px() - p.py() * q.py() - p.pz() * q.pz());
                let at_q2 = computed.interference(&momenta, b, q2).finite / (c_f * b);
                assert!((at_q2 - constant).abs() < 1e-10, "{name}: {at_q2}");
            }
        }
    }
}

/// The answer is the ratio at the compiled `αs` times the Born it is given, and the ratio
/// does not depend on `αs`.
#[test]
fn the_answer_follows_the_born_it_is_given() {
    let engine = OneLoopProvider::new(COUNTERTERMS.clone());
    let set = born("u u~ > z g");
    let momenta = subprocess("u u~ > z g").point(&mut ChaCha8Rng::seed_from_u64(0x9104));
    let mut stronger = LOOP_SM.clone();
    stronger.set_alpha_s(0.3).unwrap();
    let at = |model: &EvaluatedModel, b: f64| {
        let amplitude = engine.amplitude(&set, model).unwrap();
        let v = amplitude.interference(&momenta, b, 8100.0);
        [v.double_pole, v.single_pole, v.finite].map(|c| c / b)
    };
    let reference = at(&LOOP_SM, 1.0);
    for other in [at(&LOOP_SM, 0.02), at(&stronger, 1.0)] {
        for (a, b) in reference.iter().zip(other) {
            assert!((a - b).abs() < 1e-11 * 20.0, "{reference:?} {other:?}");
        }
    }
}

/// A result without two digits is not a number, and the typed interface, which goes by the
/// bound alone, says why.
#[test]
fn an_inaccurate_answer_is_not_a_number() {
    let whole = renormalised("u u~ > d d~", &LoopContent::massless_coloured(&LOOP_SM));
    let provider = OneLoopProvider::new(COUNTERTERMS.clone());
    let provided = provider.amplitude(&born("u u~ > d d~"), &LOOP_SM).unwrap();
    for (deviation, accurate, given) in [
        (1e-2_f64, true, true),
        (1e-6, false, true),
        (1e-9, false, false),
        (1e-12, false, false),
    ] {
        let (e, z) = (250.0, 1.0 - deviation);
        let x = (deviation * (2.0 - deviation)).sqrt();
        let momenta = [
            Momentum::new(e, 0.0, 0.0, e),
            Momentum::new(e, 0.0, 0.0, -e),
            Momentum::new(e, e * x, 0.0, e * z),
            Momentum::new(e, -e * x, 0.0, -e * z),
        ];
        let v = provided.interference(&momenta, 1.0, 8100.0);
        let coefficients = [v.double_pole, v.single_pole, v.finite];
        println!("{deviation:e}: {coefficients:?}");
        assert!(coefficients.iter().all(|c| c.is_nan() != given), "{v:?}");
        let i = whole.interference(&momenta, 8100.0).unwrap();
        match whole.interference_to(&momenta, 8100.0, 1e-2) {
            Ok(same) => assert!(accurate && same == i),
            Err(PointError::Inaccurate { best, cut }) => {
                assert!(!accurate && best == i && best.error > cut * best.value.finite.abs());
            }
            Err(other) => panic!("{other}"),
        }
    }
}

/// Where the bound on the rounding is above the cut, a value that is given is as good as it
/// says and one that is not is bad: by its poles, which the insertion operator has with all
/// digits, at points with a leg near the beam or another one.
///
/// Catches good points withheld, by a rotation that is none or by poles of another
/// normalisation. Blind to an error of the finite part alone.
#[test]
fn a_good_value_beyond_the_bound_is_given() {
    let provider = OneLoopProvider::new(COUNTERTERMS.clone());
    let (mut given, mut withheld) = (0, 0);
    for (name, seed) in [("u u~ > z g g", 0x9106), ("g g > z u u~", 0x9107)] {
        let s = subprocess(name);
        let whole = renormalised(name, &LoopContent::massless_coloured(&LOOP_SM));
        let provided = provider.amplitude(&born(name), &LOOP_SM).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut found = 0;
        while found < 8 {
            let momenta = s.point(&mut rng);
            let dot = |a: &Momentum, b: &Momentum| (*a + *b).m2() / (SQRT_S * SQRT_S);
            let closest = (0..2)
                .chain([3])
                .map(|n| dot(&momenta[n], &momenta[4]).abs())
                .fold(1.0, f64::min);
            // Most points this close are beyond the bound, few others are.
            if closest > 2e-4 {
                continue;
            }
            let bound = whole.interference(&momenta, 8100.0).unwrap();
            if bound.is_accurate_to(1e-2) {
                continue;
            }
            found += 1;
            let (b, correlated) = s.born_squared(&momenta);
            let i = BornPoint {
                pairs: s.charges.pairs(),
                momenta: &momenta,
                born: b,
                correlated: &correlated,
            }
            .i_operator(8100.0, N_F);
            let off = |v: LaurentCoefficients| {
                worst_of([
                    (v.double_pole + i.double_pole).abs(),
                    (v.single_pole + i.single_pole).abs(),
                ])
            };
            let size = i.double_pole.abs().max(i.single_pole.abs());
            let v = provided.interference(&momenta, b, 8100.0);
            let stated = provided.rounding_bound(&momenta, b, 8100.0);
            println!(
                "{name}: bound {:.1e}, stated {:.1e}, poles off by {:.1e}",
                bound.error / size,
                stated / size,
                off(bound.value) / size
            );
            if v.finite.is_nan() {
                withheld += 1;
                assert_eq!(stated, f64::INFINITY);
                assert!(
                    off(bound.value) > 1e-6 * size,
                    "{name}: a good point is lost"
                );
            } else {
                given += 1;
                assert!(off(v) < stated, "{name}");
            }
        }
    }
    println!("{given} given, {withheld} withheld");
    assert!(given >= 10);
}

/// What cannot be computed is refused before any point, with the reason in the message.
#[test]
fn the_provider_refuses_with_the_reason() {
    let engine = OneLoopProvider::new(COUNTERTERMS.clone());
    let refusal = |set: &DiagramSet, model: &EvaluatedModel| {
        let refusal = engine.amplitude(set, model).unwrap_err();
        assert!(matches!(refusal.reason, OutsideClass::OneLoop(_)));
        refusal.to_string()
    };
    assert_eq!(
        refusal(&born("u u~ > t t~"), &LOOP_SM),
        "no one-loop amplitude for 'u u~ > t t~': 'u u~ > t t~' has the massive coloured \
         external leg 't~'; one-loop amplitudes are implemented for massless coloured legs"
    );
    let massless_b = without_b_mass();
    let model = EvaluatedModel::from_model(massless_b.model().clone());
    let engine_b = OneLoopProvider::new(massless_b);
    let refused = (engine_b.amplitude(&trees("u u~ > z g", model.model()), &model)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "no one-loop amplitude for 'u u~ > Z G': 'u u~ > Z G' has closed loops of the massless \
         quarks d, u, s, c, b with a 'Z' attached, whose axial couplings to it do not cancel: \
         the missing partner of a quark is massive, its loops are left out, and without them \
         the result is anomalous"
    );
    let set = trees("e+ e- > u u~", model.model());
    engine_b.amplitude(&set, &model).unwrap();
    // The same physics, without the counterterms of the loop model.
    let interned = sm_model(SMRestrict::Default);
    let set = &trees("e+ e- > u u~", &interned);
    let message = refusal(set, &EvaluatedModel::from_model(interned.clone()));
    println!("{message}");
    assert!(message.contains("counterterms"), "{message}");
}

/// A `b` quark whose mass is zero by its value, in a model that was read with a massive one,
/// is a fifth flavour in the loops and in the counterterms alike: the result is that of the
/// model read without the mass.
///
/// Blind to what the two readings share; the second is compared with MadLoop below.
#[test]
fn a_quark_is_light_by_its_mass_value() {
    let massless_b = without_b_mass();
    let massless = EvaluatedModel::from_model(massless_b.model().clone());
    let mut light_b = LOOP_SM.clone();
    light_b.param_values.insert("MB".into(), Complex64::ZERO);
    let mut rng = ChaCha8Rng::seed_from_u64(0x9105);
    for name in ["u u~ > d d~", "u u~ > z g"] {
        let momenta = subprocess(name).point(&mut rng);
        let at = |loops: &LoopModel, model: &EvaluatedModel| {
            let set = trees(name, loops.model());
            let content = LoopContent::massless_coloured(model);
            let whole = RenormalisedAmplitude::compile(&set, loops, model, &content).unwrap();
            whole.interference(&momenta, 8100.0).unwrap().value.finite
        };
        let want = at(&massless_b, &massless);
        assert!((at(&COUNTERTERMS, &light_b) / want - 1.0).abs() < 1e-11);
        assert!((at(&COUNTERTERMS, &LOOP_SM) / want - 1.0).abs() > 1e-4);
    }
}

#[derive(Deserialize)]
struct Reference {
    alpha_s: f64,
    processes: Vec<ReferenceProcess>,
}

#[derive(Deserialize)]
struct ReferenceProcess {
    process: String,
    variant: String,
    points: Vec<ReferencePoint>,
}

#[derive(Deserialize)]
struct ReferencePoint {
    mu_r: f64,
    momenta: Vec<[f64; 4]>,
    born_summed: f64,
    #[serde(flatten)]
    sum: ReferenceRatios,
    helicities: Vec<ReferenceRow>,
}

#[derive(Deserialize)]
struct ReferenceRow {
    h: Vec<i32>,
    born: f64,
    #[serde(flatten)]
    ratios: ReferenceRatios,
}

#[derive(Deserialize)]
struct ReferenceRatios {
    double_pole: f64,
    single_pole: f64,
    finite: f64,
    loop_single_pole: f64,
    loop_finite: f64,
}

fn madloop_reference() -> Reference {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/oneloop/madloop_reference.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The amplitude of a process of the reference, with its flavours and its `αs`.
fn amplitude_of(
    reference: &ReferenceProcess,
    alpha_s: f64,
) -> Result<RenormalisedAmplitude, LoopAmplitudeRefusal> {
    let massless_b;
    let loops = match &reference.variant[..] {
        "nf4" => &*COUNTERTERMS,
        "nf5" => {
            massless_b = without_b_mass();
            &massless_b
        }
        other => panic!("variant {other}"),
    };
    let mut model = EvaluatedModel::from_model(loops.model().clone());
    model.set_alpha_s(alpha_s).unwrap();
    let content = LoopContent::massless_coloured(&model);
    let set = trees(&reference.process, loops.model());
    RenormalisedAmplitude::compile(&set, loops, &model, &content)
}

/// The worst deviations from MadLoop over the points of one process, relative to the row's
/// own Born and the largest coefficient of the row: of the loops alone (single pole, finite
/// part), of the whole (double pole, single pole, finite part), and of the sum over the
/// helicities (the same three).
fn off_from_madloop(
    whole: &RenormalisedAmplitude,
    reference: &ReferenceProcess,
    points: &[usize],
) -> Result<[f64; 8], PointError> {
    let mut worst = [0.0_f64; 8];
    for point in points.iter().map(|&n| &reference.points[n]) {
        let momenta: Vec<Momentum> = (point.momenta.iter())
            .map(|p| Momentum::new(p[0], p[1], p[2], p[3]))
            .collect();
        let mu2 = point.mu_r * point.mu_r;
        let flows = whole.loops().born_flows(&momenta);
        let summed = whole.born_squared(&flows);
        assert!((summed / point.born_summed - 1.0).abs() < 1e-12);
        let bare = whole.loops().interference_by_helicity(&momenta, mu2)?;
        let all = whole.interference_by_helicity(&momenta, mu2)?;
        assert_eq!(point.helicities.len(), interfering(&flows).len());
        let mut sum = LaurentCoefficients::default();
        for row in &point.helicities {
            let position = whole.loops().helicities().iter().position(|h| *h == row.h);
            let h = position.expect("a helicity configuration of the Born");
            let (bare, all) = (bare[h].value, all[h].value);
            let r = &row.ratios;
            let largest = [r.double_pole, r.single_pole, r.finite, r.loop_finite];
            let size = largest.iter().fold(1.0_f64, |m, c| m.max(c.abs()));
            let errors = [
                bare.single_pole / row.born - r.loop_single_pole,
                bare.finite / row.born - r.loop_finite,
                all.double_pole / row.born - r.double_pole,
                all.single_pole / row.born - r.single_pole,
                all.finite / row.born - r.finite,
            ]
            .map(|e| e.abs() / size);
            if errors.iter().any(|&e| e.is_nan() || e > 1e-9) {
                println!(
                    "{} {} {:?} mu {}: loops {bare:?}, all {all:?} over {}",
                    reference.process, reference.variant, row.h, point.mu_r, row.born
                );
            }
            for (worst, e) in worst.iter_mut().zip(errors) {
                *worst = worst_of([*worst, e]);
            }
            sum.double_pole += all.double_pole;
            sum.single_pole += all.single_pole;
            sum.finite += all.finite;
        }
        let r = &point.sum;
        let size = [r.double_pole, r.single_pole, r.finite]
            .iter()
            .fold(1.0_f64, |m, c| m.max(c.abs()));
        for (worst, (got, want)) in worst[5..].iter_mut().zip([
            (sum.double_pole, r.double_pole),
            (sum.single_pole, r.single_pole),
            (sum.finite, r.finite),
        ]) {
            *worst = worst_of([*worst, (got / summed - want).abs() / size]);
        }
    }
    Ok(worst)
}

/// The largest deviation from MadLoop that the enforced comparisons accept.
const MADLOOP_TOLERANCE: f64 = 1e-9;

/// The loops alone and the whole renormalised amplitude have the poles and the finite part of
/// MadLoop's, at each helicity configuration with a Born, for four and for five massless
/// flavours.
///
/// The one test that sees the finite part of the boxes and of the closed quark loops. Blind
/// to an imaginary part, to a phase the amplitude shares with its Born, and to the
/// configurations without a Born, whose finite part only the Ward identity tests.
///
/// With a lepton pair and one parton it also sees the interference of photon and `Z`, on
/// the `Z` peak and off it, and boxes with one leg off its shell at the pair's mass.
#[test]
fn every_helicity_is_madloops() {
    let reference = madloop_reference();
    let next = std::sync::atomic::AtomicUsize::new(0);
    // The slowest first.
    let mut processes: Vec<&ReferenceProcess> = (reference.processes.iter())
        .filter(|p| !FIVE_POINT_PROCESSES.contains(&&p.process[..]))
        .collect();
    assert_eq!(processes.len(), 15);
    processes.sort_by_key(|p| p.process != "g g > g g");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(p) = processes.get(n) else { break };
                // Every configuration of momenta, at both scales or at one in turn.
                let points: &[usize] = match &p.process[..] {
                    "g g > g g" => &[0, 3, 4, 7],
                    _ => &[0, 1, 2, 3, 4, 5, 6, 7],
                };
                assert_eq!(p.points.len(), 8);
                let whole = amplitude_of(p, reference.alpha_s).unwrap();
                let worst = off_from_madloop(&whole, p, points).unwrap();
                println!("{:15} {}: {worst:?}", p.process, p.variant);
                assert!(
                    worst.iter().all(|&w| w < MADLOOP_TOLERANCE),
                    "{} {}",
                    p.process,
                    p.variant
                );
            });
        }
    });
}

/// The same comparison on the processes with loops of five propagators.
///
/// While [`ENFORCE_FIVE_POINT_PROCESSES`] is off, the only refusal it accepts is that of
/// the five propagators, and it prints the deviations of a process that is not refused
/// without judging them. Then it sees nothing of the loops, only that the engine says so.
/// Blind, when on, to what [`every_helicity_is_madloops`] is blind to.
#[test]
fn every_helicity_with_five_propagators_is_madloops() {
    let reference = madloop_reference();
    let state = if ENFORCE_FIVE_POINT_PROCESSES {
        "ENFORCED"
    } else {
        "INFORMATIONAL"
    };
    let mut failures = Vec::new();
    for name in FIVE_POINT_PROCESSES {
        let mut of_name = reference.processes.iter().filter(|p| p.process == name);
        let p = of_name
            .next()
            .unwrap_or_else(|| panic!("{name}: no points"));
        assert!(of_name.next().is_none() && p.points.len() == 4, "{name}");
        let compared = match amplitude_of(p, reference.alpha_s) {
            Ok(whole) => off_from_madloop(&whole, p, &[0, 1, 2, 3]).map_err(|e| e.to_string()),
            Err(refusal) => {
                let five_propagators = matches!(
                    &refusal,
                    LoopAmplitudeRefusal::Enumeration(LoopRefusal::TooManyPropagators { n: 5, .. })
                );
                assert!(five_propagators, "{refusal}");
                Err(refusal.to_string())
            }
        };
        println!("{state} {name:17} {}: {compared:?}", p.variant);
        if !compared.is_ok_and(|worst| worst.iter().all(|&w| w < MADLOOP_TOLERANCE)) {
            failures.push(name);
        }
    }
    println!(
        "{state}: {} of {} processes agree with MadLoop to {MADLOOP_TOLERANCE:.0e}",
        FIVE_POINT_PROCESSES.len() - failures.len(),
        FIVE_POINT_PROCESSES.len()
    );
    assert!(
        !ENFORCE_FIVE_POINT_PROCESSES || failures.is_empty(),
        "{failures:?}"
    );
}

/// Measures where the time of a point goes: the numerators, summed with colour and Born,
/// the integrals, the counterterms and the Born's flows. Milliseconds per point.
#[test]
#[ignore = "a measurement: prints a table and asserts nothing"]
fn where_the_time_goes() {
    use std::time::{Duration, Instant};
    const POINTS: usize = 5;
    /// Points are repeated until this much time has passed.
    const LEAST: Duration = Duration::from_millis(500);
    println!("process: diagrams, integrals, helicities; numerators, integrals, counterterms, Born");
    for name in PROCESSES {
        let whole = renormalised(name, &LoopContent::massless_coloured(&LOOP_SM));
        let loops = whole.loops();
        let s = subprocess(name);
        let mut rng = ChaCha8Rng::seed_from_u64(0x9107);
        let points: Vec<_> = (0..POINTS).map(|_| s.point(&mut rng)).collect();
        let mut spent = [Duration::ZERO; 4];
        let mut rows = Vec::new();
        let mut evaluated = 0;
        while spent.iter().sum::<Duration>() < LEAST {
            for momenta in &points {
                let mut lap = Instant::now();
                let mut stop = |which: usize| {
                    spent[which] += lap.elapsed();
                    lap = Instant::now();
                };
                let born = loops.born_flows(momenta);
                rows = interfering(&born);
                stop(3);
                for topology in &loops.topologies {
                    let numerator = loops.numerator(topology, momenta, &rows, |h, c, choice| {
                        c.against_born(choice, |f| born.flows(h)[f])
                    });
                    stop(0);
                    let denominators = loops.denominators(topology, momenta);
                    std::hint::black_box(integral(8100.0, &denominators, &numerator).unwrap());
                    stop(1);
                }
                let counterterms = whole.interfering_counterterm_flows(momenta, &born, 8100.0);
                std::hint::black_box(counterterms.unwrap());
                stop(2);
            }
            evaluated += POINTS;
        }
        let ms = spent.map(|t| 1e3 * t.as_secs_f64() / evaluated as f64);
        println!(
            "{name:14}: {} {} {}; {:.3} {:.3} {:.3} {:.3}",
            loops.n_diagrams(),
            loops.topologies.len(),
            rows.len(),
            ms[0],
            ms[1],
            ms[2],
            ms[3]
        );
    }
}

/// Measures the time of a renormalised point, as a caller sees it, on one thread:
/// three repetitions of the same points, in milliseconds per point.
#[test]
#[ignore = "a measurement: prints a table and asserts nothing"]
fn time_per_point() {
    use std::time::{Duration, Instant};
    const POINTS: usize = 5;
    /// Points are repeated until this much time has passed.
    const LEAST: Duration = Duration::from_millis(500);
    println!("process: milliseconds per point, three repetitions");
    for name in PROCESSES {
        let amplitude = renormalised(name, &LoopContent::massless_coloured(&LOOP_SM));
        let s = subprocess(name);
        let mut rng = ChaCha8Rng::seed_from_u64(0x9107);
        let points: Vec<_> = (0..POINTS).map(|_| s.point(&mut rng)).collect();
        let repetitions = [(); 3].map(|()| {
            let start = Instant::now();
            let mut evaluated = 0;
            while evaluated == 0 || start.elapsed() < LEAST {
                for momenta in &points {
                    std::hint::black_box(amplitude.interference(momenta, 8100.0).unwrap());
                }
                evaluated += POINTS;
            }
            1e3 * start.elapsed().as_secs_f64() / evaluated as f64
        });
        let [a, b, c] = repetitions;
        println!("{name:14}: {a:8.3} {b:8.3} {c:8.3}");
    }
}

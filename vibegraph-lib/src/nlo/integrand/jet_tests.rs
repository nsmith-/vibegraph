//! Oracles for a run card's cuts on jets inside the subtraction.
//!
//! * **Single points**: the jets a card counts on momenta written out by hand, and the
//!   weighted `R − ΣD` against a sum in which each term is counted on its own momenta.
//! * **Limits**: with the cut on, `R − ΣD` falls below `R` as a gluon goes soft or
//!   collinear.
//! * **Cross sections**: `e+ e- → j j` with a cut that every Born point passes against
//!   the uncut one, and with one that bites, its leading order against the integral of
//!   `1 + cos²θ` and its correction at several [`DipoleCut`]s against each other.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::observable::{FinalState, JetCardError, JetCuts};
use super::process::massless_quarks;
use super::tests::{beams_along_z, closed_form_lo, process, renormalisation, run, ByHand, Sweep};
use super::*;
use crate::jets::Algorithm;
use crate::phasespace::rambo_massless;

/// The default run card without a cut on jets or partons, `lines` changed.
fn card(lines: &str) -> RunCard {
    RunCard::parse(&format!(
        "0 = drjj\n0 = draj\n0 = drjl\n0 = ptj\n-1 = etaj\n{lines}"
    ))
    .unwrap()
}

/// Two jets of 100 GeV within `|η| < 1.5`, out of 250 GeV a beam.
const BITING: &str = "-1 = jetalgo\n0.4 = jetradius\n100 = ptj\n1.5 = etaj\n";

fn observable(process: &NloProcess, card: &RunCard, legs: &Legs) -> RunCardCuts {
    RunCardCuts::compile(card, legs, process.born_partons(legs), process.evaluated()).unwrap()
}

fn passes(observable: &dyn Observable, partons: &[Momentum]) -> bool {
    observable.accepts(&FinalState {
        colourless: &[],
        partons,
    })
}

/// A massless momentum by transverse momentum, pseudorapidity and azimuth.
fn parton(pt: f64, eta: f64, phi: f64) -> Momentum {
    Momentum::new(
        pt * eta.cosh(),
        pt * phi.cos(),
        pt * phi.sin(),
        pt * eta.sinh(),
    )
}

/// What a card counts, on momenta whose jets are known by inspection.
///
/// Catches a field read for another, a threshold on partons where it belongs on jets, a
/// cut on the rapidity of a massive jet for its pseudorapidity, and an off switch that
/// cuts. Blind to the clustering of more than two partons, which the FastJet table sees.
#[test]
fn a_card_counts_the_jets_it_describes() {
    let cuts = |lines: &str| JetCuts::from_card(&card(lines)).unwrap();
    let count = |lines: &str, partons: &[Momentum]| cuts(lines).unwrap().count(partons);
    assert_eq!(cuts(""), None);
    let definition = |lines: &str| {
        let definition = cuts(lines).unwrap().definition();
        (definition.algorithm(), definition.radius())
    };
    assert_eq!(definition("1 = ptj\n"), (Algorithm::Kt, 0.7));
    for (value, algorithm) in [
        ("1", Algorithm::Kt),
        ("0", Algorithm::CambridgeAachen),
        ("-1", Algorithm::AntiKt),
    ] {
        let lines = format!("1 = ptj\n{value} = jetalgo\n1.5 = jetradius\n");
        assert_eq!(definition(&lines), (algorithm, 1.5));
    }
    // Two partons of 15 GeV half a unit apart: one jet of nearly 30 GeV, or two of 15.
    let pair = [parton(15.0, 0.1, 0.0), parton(15.0, 0.1, 0.5)];
    assert_eq!(count("20 = ptj\n", &pair), 1);
    assert_eq!(count("20 = ptj\n0.4 = jetradius\n", &pair), 0);
    assert_eq!(count("14 = ptj\n0.4 = jetradius\n", &pair), 2);
    assert_eq!(count("30 = ptj\n", &pair), 0);
    // A jet of two partons at η = 1.4 and 2.0 has mass, so |y| < |η|.
    let jet = [parton(50.0, 1.4, 0.0), parton(50.0, 2.0, 0.0)];
    let sum = jet[0] + jet[1];
    let rapidity = 0.5 * ((sum.e() + sum.pz()) / (sum.e() - sum.pz())).ln();
    let eta = (sum.pz() / sum.px()).asinh();
    assert!(eta - rapidity > 0.02);
    let between = 0.5 * (eta + rapidity);
    assert_eq!(count(&format!("20 = ptj\n{between} = etaj\n"), &jet), 0);
    assert_eq!(
        count(&format!("20 = ptj\n{} = etaj\n", eta + 1e-3), &jet),
        1
    );
    let backward = jet.map(|p| Momentum::new(p.e(), p.px(), p.py(), -p.pz()));
    assert_eq!(
        count(&format!("20 = ptj\n{between} = etaj\n"), &backward),
        0
    );
}

/// As many jets are asked for as the Born has partons, on a real point too, and none of
/// a process without a parton in its Born, whatever it radiates.
///
/// Catches a requirement of the real point's own number of partons, which is not
/// infrared safe, and a jet demanded beside a lepton pair.
#[test]
fn as_many_jets_are_asked_for_as_the_born_has_partons() {
    let jets = process("e+ e- > j j");
    let card = card("20 = ptj\n");
    let soft = [
        parton(50.0, 0.0, 0.0),
        parton(49.0, 0.0, 3.1),
        parton(1.0, 1.0, 1.5),
    ];
    let merged = [
        parton(50.0, 0.0, 0.0),
        parton(10.0, 0.0, 3.0),
        parton(19.0, 0.0, 4.5),
    ];
    let legs = jets.real()[0].legs();
    let real = observable(&jets, &card, legs);
    assert!(passes(&real, &soft) && !passes(&real, &merged));
    let born = observable(&jets, &card, jets.born()[0].legs());
    assert!(passes(&born, &soft[..2]) && !passes(&born, &merged[..2]));

    let drell_yan = process("u u~ > e+ e-");
    let leptons = [parton(30.0, 0.0, 0.0), parton(30.0, 0.0, 3.1)];
    for term in drell_yan.real() {
        let cuts = observable(&drell_yan, &card, term.legs());
        assert!(cuts.accepts(&FinalState {
            colourless: &leptons,
            partons: &[parton(1.0, 0.0, 1.0)],
        }));
    }
}

/// A massless quark that `maxjetflavor` leaves out of the jets is refused, and only while
/// a cut acts on jets.
///
/// Catches a quark counted, or dropped, against the card.
#[test]
fn a_massless_quark_outside_the_jets_is_refused() {
    let jets = process("e+ e- > j j");
    let build = |lines: &str| {
        FixedBeamNlo::new(
            &jets,
            FixedBeams::massless(500.0),
            renormalisation(91.0),
            &card(lines),
        )
        .map(|_| ())
    };
    assert!(build("4 = maxjetflavor\n20 = ptj\n").is_ok());
    assert!(build("3 = maxjetflavor\n").is_ok());
    match build("3 = maxjetflavor\n20 = ptj\n").unwrap_err() {
        FixedBeamError::Observable(ObservableError::Jets(
            JetCardError::MasslessQuarkOutsideJets { pdg, maxjetflavor },
        )) => assert_eq!((pdg.abs(), maxjetflavor), (4, 3)),
        other => panic!("{other}"),
    }
}

/// The integrand of a real point with a jet cut is `J(p)·R − Σ_d J(p̃_d)·D_d`, each `J`
/// read here off the momenta of its own term: the pair of a dipole by transverse
/// momentum and pseudorapidity alone, the three real partons by their jets.
///
/// Catches a dipole counted on the real partons or on another dipole's, partons taken in
/// for leptons, and an incoming leg among the partons. Every combination of verdicts is
/// among the points but one that no point has: a real point with two hard jets has a
/// hard quark in one of them, and a dipole along whose direction the Born is turned.
#[test]
fn each_dipole_is_clustered_on_its_own_mapped_momenta() {
    let jets = process("e+ e- > u u~");
    let bound = jets.bind(renormalisation(91.0)).unwrap();
    let real = &bound.real[0];
    let by_hand = ByHand::new(&jets, real, 91.0);
    let card = card(BITING);
    let cuts = observable(&jets, &card, real.term().legs());
    let jet_cuts = JetCuts::from_card(&card).unwrap().unwrap();
    let hard = |p: &Momentum| {
        let pt = p.px().hypot(p.py());
        pt >= 100.0 && (p.pz() / pt).asinh().abs() <= 1.5
    };
    let mut scratch = PointScratch::default();
    let mut rng = ChaCha8Rng::seed_from_u64(17);
    let mut seen = std::collections::BTreeMap::new();
    for _ in 0..4000 {
        let mut momenta = beams_along_z(500.0);
        momenta.extend(rambo_massless(500.0, 3, &mut rng));
        let (r, dipoles) = by_hand.eval(&momenta);
        assert_eq!(dipoles.len(), 2);
        let real_passes = jet_cuts.count(&momenta[2..]) >= 2;
        let mut want = if real_passes { r } else { 0.0 };
        let mut verdicts = vec![real_passes];
        let mut scale = r;
        for dipole in &dipoles {
            let pass = dipole.momenta[2..].iter().all(hard);
            verdicts.push(pass);
            want -= if pass { dipole.value } else { 0.0 };
            scale += dipole.value.abs();
        }
        let got = real.eval(&momenta, &cuts, &mut scratch);
        assert!(
            (got - want).abs() <= 1e-10 * scale,
            "{verdicts:?}: {got:e} against {want:e}"
        );
        *seen.entry(verdicts).or_insert(0) += 1;
    }
    println!("{seen:?}");
    assert_eq!(seen.len(), 7, "{seen:?}");
    assert!(!seen.contains_key(&vec![true, false, false]), "{seen:?}");
}

/// A real point `q q̄ g` of invariants `x_i = 2E_i/√s`, `1 − x_1` and `1 − x_2` given,
/// turned by `turn` from the frame in which the quark is along `z`, behind its beams.
fn three_partons(sqrt_s: f64, [r1, r2]: [f64; 2], turn: [f64; 3]) -> Vec<Momentum> {
    let half = 0.5 * sqrt_s;
    let (x1, x2) = (1.0 - r1, 1.0 - r2);
    let x3 = r1 + r2;
    // 1 − cos of the quark–gluon angle is 2 r2/(x1 x3): exact where it is small.
    let sine2 = r2 / (x1 * x3);
    let (sin, cos) = (2.0 * (sine2 * (1.0 - sine2)).sqrt(), 1.0 - 2.0 * sine2);
    let quark = [0.0, 0.0, half * x1];
    let gluon = [half * x3 * sin, 0.0, half * x3 * cos];
    let antiquark = [-gluon[0], 0.0, -gluon[2] - quark[2]];
    let mut momenta = beams_along_z(sqrt_s);
    for (x, p) in [(x1, quark), (x2, antiquark), (x3, gluon)] {
        let [a, b, c] = turn;
        let p = [
            p[0] * a.cos() - p[1] * a.sin(),
            p[0] * a.sin() + p[1] * a.cos(),
            p[2],
        ];
        let p = [
            p[0] * b.cos() + p[2] * b.sin(),
            p[1],
            p[2] * b.cos() - p[0] * b.sin(),
        ];
        momenta.push(Momentum::new(
            half * x,
            p[0] * c.cos() - p[1] * c.sin(),
            p[0] * c.sin() + p[1] * c.cos(),
            p[2],
        ));
    }
    momenta
}

/// With the cut on, `R − ΣD` over `R` vanishes in the soft and in both collinear limits,
/// on both sides of the cut. The same limits under a cut that asks every parton of a
/// point to be hard keep a ratio of order one: they do see an unsafe observable.
///
/// Catches a cut inside the subtraction that is not infrared safe, for each algorithm
/// and at each angle to the beams. Points whose Born is within a thousandth of the cut
/// are left out: there the limit is reached later.
#[test]
fn the_subtraction_stays_finite_under_a_jet_cut() {
    let jets = process("e+ e- > u u~");
    let bound = jets.bind(renormalisation(91.0)).unwrap();
    let real = &bound.real[0];
    let mut scratch = PointScratch::default();
    let mut rng = ChaCha8Rng::seed_from_u64(29);
    let mut worst = [0.0_f64; 2];
    let mut unsafe_ones = 0;
    let mut verdicts = [0; 2];
    for algorithm in [-1, 0, 1] {
        for n in 0..240 {
            // One threshold decides on each card: sin θ = 0.8, or η = 0.5.
            let (pt_min, eta_max) = [(200.0, 1.5), (100.0, 0.5)][n / 120];
            let card = card(&format!(
                "{BITING}{algorithm} = jetalgo\n{pt_min} = ptj\n{eta_max} = etaj\n"
            ));
            let cuts = observable(&jets, &card, real.term().legs());
            let [a, b, u, v, w]: [f64; 5] = rng.random();
            let turn = [2.0 * PI * u, (2.0 * v - 1.0).acos(), 2.0 * PI * w];
            let (a, b) = (0.1 + 0.3 * a, 0.1 + 0.3 * b);
            let direction = |l: f64| match n % 3 {
                0 => [l * a, l * b],
                1 => [l * a, b],
                _ => [a, l * b],
            };
            let limit = three_partons(500.0, direction(1e-12), turn);
            // The parton that recoils against the pair is the Born's axis.
            let axis = limit[if n % 3 == 1 { 2 } else { 3 }];
            let pt = 250.0 * axis.px().hypot(axis.py()) / axis.e();
            let eta = (axis.pz() / axis.px().hypot(axis.py())).asinh().abs();
            if (pt / pt_min - 1.0).abs() < 1e-3 || (eta - eta_max).abs() < 1e-3 {
                continue;
            }
            let passes = pt > pt_min && eta < eta_max;
            verdicts[usize::from(passes)] += 1;
            for (k, l) in [1e-4, 1e-6].into_iter().enumerate() {
                let momenta = three_partons(500.0, direction(l), turn);
                let r = real.eval(&momenta, &RealPointsOnly, &mut scratch);
                assert!(r > 0.0, "above the technical cut");
                let subtracted = real.eval(&momenta, &cuts, &mut scratch) / r;
                assert!(subtracted.is_finite());
                worst[k] = worst[k].max(subtracted.abs());
            }
            if passes && n % 3 == 0 {
                let momenta = three_partons(500.0, direction(1e-6), turn);
                let r = real.eval(&momenta, &RealPointsOnly, &mut scratch);
                let every_parton = EveryParton(pt_min);
                let left = real.eval(&momenta, &every_parton, &mut scratch) / r;
                assert!((left + 1.0).abs() < 1e-3, "only the dipoles count: {left}");
                unsafe_ones += 1;
            }
        }
    }
    println!("largest |R - ΣD|/R at 1e-4 and 1e-6: {worst:?}; {verdicts:?}, {unsafe_ones}");
    assert!(verdicts.iter().all(|&n| n > 200) && unsafe_ones > 50);
    assert!(worst[0] < 1e-2 && worst[1] < 1e-3, "{worst:?}");
}

/// Every parton of a point above a transverse momentum: not infrared safe.
struct EveryParton(f64);

impl Observable for EveryParton {
    fn accepts(&self, point: &FinalState) -> bool {
        (point.partons.iter()).all(|p| p.px().hypot(p.py()) >= self.0)
    }
}

/// Real points and none of their dipoles, so that the integrand is `R`.
struct RealPointsOnly;

impl Observable for RealPointsOnly {
    fn accepts(&self, point: &FinalState) -> bool {
        point.partons.len() == 3
    }
}

fn integrand<'a>(process: &'a NloProcess, card: &RunCard) -> FixedBeamNlo<'a> {
    let beams = FixedBeams::massless(500.0);
    FixedBeamNlo::new(process, beams, renormalisation(91.188), card).unwrap()
}

/// A threshold far below every Born point's jets leaves the cross section, at the same
/// seed, where it is without one, point by point: in each part, and for each algorithm.
///
/// Catches a jet requirement that takes a resolved or an unresolved emission out. Blind
/// to where a cut that bites is placed.
#[test]
fn a_cut_every_born_point_passes_changes_nothing() {
    let jets = process("e+ e- > j j");
    let values = |lines: &str| {
        let result = &run(&integrand(&jets, &card(lines)), (20_000, 4), 7..8)[0];
        assert!(result.part(Part::Real).sigma.value != 0.0);
        Part::ALL.map(|part| {
            let sigma = result.part(part).sigma;
            (sigma.value, sigma.error)
        })
    };
    let uncut = values("");
    for algorithm in ["1", "0", "-1"] {
        let lines = format!("1e-6 = ptj\n{algorithm} = jetalgo\n");
        assert_eq!(values(&lines), uncut, "jetalgo = {algorithm}");
    }
    assert_ne!(values("20 = ptj\n"), uncut);
}

/// `e+ e- → j j` with two jets above 100 GeV and within `|η| < 1.5`, five seeds: the
/// leading order is the total one times the integral of `1 + cos²θ` over the accepted
/// angles, and the correction is the same at three values of the dipoles' parameter `α`,
/// between which the one-loop and the real part move by more than the correction.
///
/// Catches a cut in one part and not in the other, and a real point or a dipole counted
/// on momenta that do not tend to the Born's. Blind to an infrared-safe cut other than
/// the card's, applied to every part alike beyond leading order.
#[test]
fn a_biting_jet_cut_does_not_depend_on_the_dipoles_parameter() {
    let jets = process("e+ e- > j j");
    let card = card(BITING);
    let quarks = massless_quarks(jets.evaluated());
    let cos = 1.5_f64.tanh().min((1.0 - 0.4_f64 * 0.4).sqrt());
    let accepted = 0.75 * (cos + cos.powi(3) / 3.0);
    let lo = closed_form_lo(500.0, &quarks, jets.evaluated()) * accepted;
    let mut corrections = Vec::new();
    let mut reals = Vec::new();
    for (alpha, at_most) in [(1.0, 1e-3), (0.5, 2e-3), (0.1, 4e-3)] {
        let mut integrand = integrand(&jets, &card);
        integrand.set_dipole_cut(DipoleCut::uniform(alpha).unwrap());
        let runs = run(&integrand, (60_000, 6), 1..6);
        let sweep = |read: &dyn Fn(&NloCrossSection) -> Estimate| {
            Sweep::of(&runs.iter().map(read).collect::<Vec<_>>())
        };
        let born = sweep(&|r| r.lo());
        let k = sweep(&|r| r.k_factor());
        let real = sweep(&|r| {
            let sigma = r.part(Part::Real).sigma;
            Estimate {
                value: sigma.value / lo,
                error: sigma.error / lo,
            }
        });
        println!(
            "alpha = {alpha}: LO {:.5} ± {:.5} pb against {lo:.5}, K {:.5} ± {:.5} (seed \
             chi2/dof {:.2}), real part {:+.5} ± {:.5} of LO (seed chi2/dof {:.2})",
            born.mean,
            born.quoted,
            k.mean,
            k.quoted,
            k.chi2_per_dof(),
            real.mean,
            real.quoted,
            real.chi2_per_dof(),
        );
        assert!(born.quoted < 1e-3 * lo && born.pull(lo).abs() < 4.0);
        assert!(k.quoted < at_most, "error {}", k.quoted);
        assert!((0.03..5.0).contains(&k.chi2_per_dof()));
        corrections.push(k);
        reals.push(real.mean);
    }
    assert!((reals[2] - reals[0]).abs() > 0.05, "{reals:?}");
    for k in &corrections[1..] {
        let error = k.quoted.hypot(corrections[0].quoted);
        let shift = k.mean - corrections[0].mean;
        assert!(shift.abs() < 4.0 * error, "{shift} ± {error}");
    }
}

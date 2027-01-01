//! Oracles for the cross section over FKS sectors.
//!
//! * **Single points** against the sum written out from a point's contributions with the
//!   cuts, the scales and the densities evaluated in the test.
//! * **`e⁺e⁻ → jets`** against its closed form, `K = 1 + αs/π`.
//! * **`p p → e⁺e⁻`** against the dipole subtraction, with toy densities.
//! * Both for three settings of the subtraction parameters and of the Ellis–Sexton
//!   scale, on which nothing depends.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::integrand::{
    Beams, ConstantScales, FksCrossSection, FksIntegrand, ScaleChoice, Scales, SectorChoice,
    Settings, Weighted,
};
use super::limits::Subtraction;
use super::point::{BornDrawn, Configuration, FksProcess, FksScratch, Needed, SectorDrawn, Term};
use super::point_tests::{borns, Left};
use super::test_support::Momentum;
use crate::budget::{Budget, StopSignal};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::{boost_z, FixedBeams};
use crate::nlo::born_draw::BornDraw;
use crate::nlo::integrand::observable::FinalState;
use crate::nlo::integrand::process::massless_quarks;
use crate::nlo::integrand::proton::tests::{toy, toy_pdf};
use crate::nlo::integrand::proton::ProtonNlo;
use crate::nlo::integrand::tests::{
    card_without_parton_cuts, closed_form_lo, process, renormalisation, Sweep,
};
use crate::nlo::integrand::Estimate;
use crate::nlo::subtraction::Legs;
use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use crate::oneloop::amplitude::provider::OneLoopProvider;
use crate::proton::ProtonBeams;
use crate::runcard::RunCard;
use crate::ufo::loop_sm::loop_sm;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;

fn fks(line: &str) -> FksProcess {
    let model = sm_model(SMRestrict::Default);
    let card = parse_proc_card(&format!("generate {line}"), &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    FksProcess::new(
        &sets,
        &EvaluatedModel::from_model(model),
        &QuarkLineProvider,
    )
    .unwrap()
}

const fn setting(xi_cut: f64, initial: f64, last: f64, soft: f64, collinear: f64) -> Subtraction {
    Subtraction {
        xi_cut,
        delta_initial: initial,
        delta_final: last,
        soft_range: soft,
        collinear_range: collinear,
    }
}

/// Subtraction parameters with `Q/μR`. The first are the defaults; the others move all
/// of `ξ_cut`, `δ_I`, `δ_O` and `Q`, to both sides, and one of them the ranges too.
const SETTINGS: [(Subtraction, f64); 3] = [
    (setting(0.5, 1.0, 1.0, 0.5, 1.0), 1.0),
    (setting(1.0, 2.0, 1.6, 0.5, 1.0), 3.0),
    (setting(0.2, 0.3, 0.5, 0.3, 0.6), 0.25),
];

const BEAMS: ProtonBeams = ProtonBeams::new(700.0, 400.0);
const GROWTH: f64 = 0.8;

fn sweep(
    integrand: &FksIntegrand,
    (neval, niter): (usize, usize),
    seeds: std::ops::Range<u64>,
    what: &str,
) -> Vec<FksCrossSection> {
    let start = std::time::Instant::now();
    let budget = Budget::Fixed { neval, niter };
    let runs: Vec<_> = seeds
        .map(|seed| integrand.integrate(budget, seed, &StopSignal::default()))
        .collect();
    let of = |f: &dyn Fn(&FksCrossSection) -> Estimate| {
        Sweep::of(&runs.iter().map(f).collect::<Vec<_>>())
    };
    let points: u64 = runs.iter().map(|r| r.report.points).sum();
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "{what}: {points} points, {:.2} μs each",
        1e6 * seconds / points as f64
    );
    for r in runs.iter().take(5) {
        println!(
            "  NLO {:.5} ± {:.5}, LO {:.5} ± {:.5}",
            r.nlo.value, r.nlo.error, r.lo.value, r.lo.error
        );
    }
    for (name, s) in [
        ("LO", of(&|r| r.lo)),
        ("NLO", of(&|r| r.nlo)),
        ("NLO - LO", of(&|r| r.correction)),
    ] {
        println!(
            "  {name}: {:.5} ± {:.5}, seed χ²/dof {:.2}",
            s.mean,
            s.quoted,
            s.chi2_per_dof()
        );
    }
    runs
}

fn nlo(runs: &[FksCrossSection]) -> Sweep {
    Sweep::of(&runs.iter().map(|r| r.nlo).collect::<Vec<_>>())
}

fn correction(runs: &[FksCrossSection]) -> Sweep {
    Sweep::of(&runs.iter().map(|r| r.correction).collect::<Vec<_>>())
}

/// Points per iteration, iterations and seeds.
type Statistics = ((usize, usize), std::ops::Range<u64>);

/// `σ_NLO` within `at_most` of `want` in relative error, within four errors of it, and
/// with seeds that scatter as they quote: `χ²/dof` of four degrees of freedom is outside
/// `0.03`–`5` once in 400, and of more in fewer cases.
#[track_caller]
fn assert_agrees(got: &Sweep, want: f64, want_error: f64, at_most: f64, what: &str) {
    let error = got.quoted.hypot(want_error);
    println!(
        "{what}: {:.5} ± {:.5} against {want:.5} ± {want_error:.5}, pull {:+.2}",
        got.mean,
        got.quoted,
        (got.mean - want) / error
    );
    assert!(error < at_most * want.abs(), "{what}: error {error}");
    assert!((got.mean - want).abs() < 4.0 * error, "{what}");
    let chi2 = got.chi2_per_dof();
    assert!((0.03..5.0).contains(&chi2), "{what}: seed χ²/dof {chi2}");
}

/// `e⁺e⁻ → jets` below and above the `Z` pole against `σ_LO (1 + αs/π)`, for each
/// setting.
///
/// Catches any error in the terms with an outgoing `j` that the subtraction does not
/// cancel: a counter-event with another weight than its integral, a missing factor of a
/// sector, a dependence on `ξ_cut`, `δ_O` or `Q`, a wrong finite part of the virtual or
/// of the integrated terms. Blind to every initial-state term and to scales and cuts.
#[test]
fn two_jet_rate_matches_its_closed_form_for_every_setting() {
    compare_two_jets(((40_000, 6), 1..6), 1e-3, 1.5e-2);
}

/// The same at four times the points and 20 other seeds: the errors shrink by four, and
/// every reading stays on its reference. Catches a region that five seeds miss together.
#[test]
#[ignore = "minutes of statistics"]
fn two_jet_rate_does_not_move_with_the_statistics() {
    compare_two_jets(((160_000, 6), 101..121), 2.5e-4, 4e-3);
}

/// With the largest relative errors that `σ_NLO` and the correction alone may have.
fn compare_two_jets(((neval, niter), seeds): Statistics, at_most: f64, of_correction: f64) {
    let process = fks("e+ e- > j j");
    let quarks = massless_quarks(process.evaluated());
    for (sqrt_s, mu_r) in [(35.0, 20.0), (500.0, 300.0)] {
        let alpha_s = renormalisation(mu_r).alpha_s();
        let lo = closed_form_lo(sqrt_s, &quarks, process.evaluated());
        for (n, (subtraction, ratio)) in SETTINGS.into_iter().enumerate() {
            let integrand = FksIntegrand::new(
                &process,
                Beams::Fixed(FixedBeams::massless(sqrt_s)),
                Arc::new(ConstantScales {
                    scales: Scales { mu_r, mu_f: 1.0 },
                    ellis_sexton: ratio * mu_r,
                }),
                Arc::new(move |_| alpha_s),
                Settings {
                    subtraction,
                    ..Settings::default()
                },
                &card_without_parton_cuts(),
            )
            .unwrap();
            let what = format!("√s = {sqrt_s}, setting {n}");
            let runs = sweep(&integrand, (neval, niter), seeds.clone(), &what);
            assert_agrees(&nlo(&runs), lo * (1.0 + alpha_s / PI), 0.0, at_most, &what);
            let expected = lo * alpha_s / PI;
            let what = format!("{what}, NLO - LO");
            assert_agrees(&correction(&runs), expected, 0.0, of_correction, &what);
        }
    }
}

/// `e⁺e⁻ → jets` at `μR = M_Z` against aMC@NLO's fixed-order runs, on and above the `Z`
/// pole.
///
/// The closed form above is the sharper reference for the total. This one is another
/// program with the same sectors, maps and prefactors, and catches a misreading of
/// `σ_LO` or of `αs` common to the closed form and the integrand.
#[test]
fn two_jet_rate_is_that_of_the_reference_program() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/nlo/amcatnlo_sigma_reference.json"
    );
    let reference: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let process = fks("e+ e- > j j");
    for (name, sqrt_s) in [("ee91_jj", 91.188), ("ee500_jj", 500.0)] {
        let rows = reference["rows"].as_array().unwrap();
        let row = rows.iter().find(|r| r["name"] == name).unwrap();
        let alpha_s = row["alpha_s"].as_f64().unwrap();
        let integrand = FksIntegrand::new(
            &process,
            Beams::Fixed(FixedBeams::massless(sqrt_s)),
            Arc::new(ConstantScales::new(Scales {
                mu_r: 91.188,
                mu_f: 91.188,
            })),
            Arc::new(move |_| alpha_s),
            Settings::default(),
            &card_without_parton_cuts(),
        )
        .unwrap();
        let runs = sweep(&integrand, (40_000, 6), 1..6, name);
        let lo = Sweep::of(&runs.iter().map(|r| r.lo).collect::<Vec<_>>());
        for (order, ours) in [("lo", lo), ("nlo", nlo(&runs))] {
            let number = |key: &str| row[order][key].as_f64().unwrap();
            let error = number("error_pb").max(number("seed_spread_error_pb"));
            let what = format!("{name} {order}");
            assert_agrees(&ours, number("sigma_pb"), error, 1.5e-3, &what);
        }
    }
}

fn lepton_card(extra: &str) -> RunCard {
    RunCard::parse(&format!(
        "0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n40 = mmll\n{extra}"
    ))
    .unwrap()
}

/// Switches off every cut of [`lepton_card`] but the pair's mass.
const INCLUSIVE: &str = "0 = ptl\n-1 = etal\n0 = drll\n";

/// `p p → e⁺e⁻` with cuts on the leptons, at beams of different energies and
/// `μR ≠ μF ≠ Q`, against the dipole subtraction for each setting.
///
/// Catches an error in any initial-state term, remnants included, a density at a wrong
/// fraction or of the Born's parton where the real's is meant, a wrong logarithm of a
/// scale, a sector or beam ordering missing or counted twice, and cuts applied in a
/// wrong frame or to the wrong configuration. The two codes share the matrix elements,
/// the densities and the cuts, and no part of the subtraction.
#[test]
fn drell_yan_is_that_of_the_dipole_subtraction_for_every_setting() {
    compare_drell_yan(((100_000, 6), 1..6), 3e-3, 1e-2);
}

/// The same at four times the points and 20 other seeds.
#[test]
#[ignore = "minutes of statistics"]
fn drell_yan_does_not_move_with_the_statistics() {
    compare_drell_yan(((400_000, 6), 101..121), 8e-4, 2.5e-3);
}

/// With the largest relative errors that the cross sections and the correction alone may
/// have.
fn compare_drell_yan(((neval, niter), seeds): Statistics, at_most: f64, of_correction: f64) {
    const MU_R: f64 = 45.0;
    const MU_F: f64 = 70.0;
    let pdf = toy_pdf(GROWTH);
    let card = lepton_card("");
    let dipoles = process("p p > e+ e-");
    let dipoles = ProtonNlo::new(
        &dipoles,
        &pdf,
        BEAMS,
        renormalisation(MU_R),
        [MU_F; 2],
        &card,
    )
    .unwrap();
    let start = std::time::Instant::now();
    let runs: Vec<_> = seeds
        .clone()
        .map(|seed| {
            let budget = Budget::Fixed { neval, niter };
            dipoles.integrate(budget, seed, &StopSignal::default())
        })
        .collect();
    let want = Sweep::of(&runs.iter().map(|r| r.nlo()).collect::<Vec<_>>());
    let want_lo = Sweep::of(&runs.iter().map(|r| r.lo()).collect::<Vec<_>>());
    let want_correction = Sweep::of(&runs.iter().map(|r| r.correction()).collect::<Vec<_>>());
    println!(
        "dipoles: NLO {:.5} ± {:.5}, LO {:.5} ± {:.5}, {:.1} s",
        want.mean,
        want.quoted,
        want_lo.mean,
        want_lo.quoted,
        start.elapsed().as_secs_f64()
    );

    let process = fks("p p > e+ e-");
    assert_eq!(process.borns().len(), 8);
    let alpha_s = renormalisation(MU_R).alpha_s();
    for (n, (subtraction, ratio)) in SETTINGS.into_iter().enumerate() {
        let integrand = FksIntegrand::new(
            &process,
            Beams::Protons {
                beams: BEAMS,
                densities: &pdf,
            },
            Arc::new(ConstantScales {
                scales: Scales {
                    mu_r: MU_R,
                    mu_f: MU_F,
                },
                ellis_sexton: ratio * MU_R,
            }),
            Arc::new(move |_| alpha_s),
            Settings {
                subtraction,
                ..Settings::default()
            },
            &card,
        )
        .unwrap();
        let what = format!("setting {n}");
        let runs = sweep(&integrand, (neval, niter), seeds.clone(), &what);
        let lo = Sweep::of(&runs.iter().map(|r| r.lo).collect::<Vec<_>>());
        assert_agrees(
            &lo,
            want_lo.mean,
            want_lo.quoted,
            at_most,
            &format!("{what}, LO"),
        );
        assert_agrees(&nlo(&runs), want.mean, want.quoted, at_most, &what);
        assert_agrees(
            &correction(&runs),
            want_correction.mean,
            want_correction.quoted,
            of_correction,
            &format!("{what}, NLO - LO"),
        );
    }
}

/// The variance of the emission with everything below a cutoff in `ξ̂` or `1 − y` left
/// out: it converges as the cutoff goes to zero, while that of the event alone keeps
/// growing.
///
/// Catches a counter-event that does not cancel its limit, soft or collinear, in any
/// sector: the difference would be singular and its variance grow as the event's.
///
/// The only cut is on the pair's mass, which an emission does not change. One on a
/// lepton's own momentum separates an event from its counter-events with a probability
/// proportional to the pair's recoil, which lets the variance grow with the logarithm
/// of the cutoff in `1 − y`.
#[test]
fn the_subtracted_emission_has_a_finite_variance() {
    let pdf = toy_pdf(GROWTH);
    let hadrons = fks("u u~ > e+ e-");
    let leptons = fks("e+ e- > u u~");
    let protons = Beams::Protons {
        beams: BEAMS,
        densities: &pdf,
    };
    let fixed = Beams::Fixed(FixedBeams::massless(200.0));
    for (what, process, beams, card) in [
        ("e+ e-", &leptons, fixed, card_without_parton_cuts()),
        ("p p", &hadrons, protons, lepton_card(INCLUSIVE)),
    ] {
        let scales = Scales {
            mu_r: 91.0,
            mu_f: 91.0,
        };
        let integrand = FksIntegrand::new(
            process,
            beams,
            Arc::new(ConstantScales::new(scales)),
            Arc::new(|_| 0.118),
            Settings::default(),
            &card,
        )
        .unwrap();
        // The same points for every cutoff; half of the uniforms of ξ̂ and y on a
        // logarithmic scale, so that the small ones are seen.
        const CUTS: [f64; 4] = [1e-1, 1e-2, 1e-4, 1e-6];
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        let ndim = integrand.channel_grid_ndim(0);
        const POINTS: usize = 60_000;
        // Per cutoff: squares of the subtracted emission and of the event alone.
        let mut squares = [[0.0; 2]; CUTS.len()];
        for _ in 0..POINTS {
            let mut u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
            let mut density = 1.0;
            for r in &mut u[ndim - 4..ndim - 2] {
                const DECADES: f64 = 4.0;
                if rng.random::<bool>() {
                    *r = 10f64.powf(-DECADES * *r);
                }
                let log = if *r > 10f64.powf(-DECADES) {
                    1.0 / (*r * DECADES * 10f64.ln())
                } else {
                    0.0
                };
                density *= 0.5 * (1.0 + log);
            }
            let smallest = u[ndim - 4].min(u[ndim - 3]).powi(2);
            let weighted = integrand.weighted(0, &u);
            let emission = weighted.iter().filter(|w| w.contribution.sector.is_some());
            let sum: f64 = emission.clone().map(|w| w.weight).sum();
            let event: f64 = emission
                .filter(|w| w.contribution.term == Term::Event)
                .map(|w| w.weight)
                .sum();
            for (cut, squares) in CUTS.iter().zip(&mut squares) {
                if smallest > *cut {
                    squares[0] += sum * sum / density;
                    squares[1] += event * event / density;
                }
            }
        }
        let root = |n: usize, k: usize| (squares[n][k] / POINTS as f64).sqrt();
        for (n, cut) in CUTS.iter().enumerate() {
            println!(
                "{what}, cutoff {cut:e}: subtracted {:.4e}, event alone {:.4e}",
                root(n, 0),
                root(n, 1)
            );
        }
        assert!((root(3, 0) / root(2, 0) - 1.0).abs() < 0.02, "{what}");
        // From the second cutoff: the smallest `1 − y` drawn, 5e-7 of its range, ends the
        // growth near the last.
        assert!(root(3, 1) > 10.0 * root(1, 1), "{what}");
    }
}

/// Averaged over which sector is picked, a point of the hypercube is the sum over the
/// sectors.
///
/// Catches a probability missing from a sector's terms, or one on the terms of the Born.
#[test]
fn picking_a_sector_is_an_unbiased_sum() {
    let pdf = toy_pdf(GROWTH);
    let process = fks("u u~ > e+ e-");
    let at = |sectors: SectorChoice| {
        FksIntegrand::new(
            &process,
            Beams::Protons {
                beams: BEAMS,
                densities: &pdf,
            },
            Arc::new(ConstantScales::new(Scales {
                mu_r: 45.0,
                mu_f: 70.0,
            })),
            Arc::new(|_| 0.118),
            Settings {
                sectors,
                ..Settings::default()
            },
            &lepton_card(""),
        )
        .unwrap()
    };
    let (drawn, summed) = (at(SectorChoice::Draw), at(SectorChoice::Sum));
    let n = process.borns()[0].sectors().len();
    assert_eq!(n, 4);
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let ndim = drawn.channel_grid_ndim(0);
    let mut nonzero = 0;
    for _ in 0..200 {
        let mut u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
        let want = summed.value_in_channel(0, &u);
        let size: f64 = summed.weighted(0, &u).iter().map(|w| w.weight.abs()).sum();
        let picked: f64 = (0..n)
            .map(|k| {
                u[ndim - 1] = (k as f64 + 0.5) / n as f64;
                drawn.value_in_channel(0, &u)
            })
            .sum();
        assert!((picked / n as f64 - want).abs() <= 1e-12 * size);
        nonzero += usize::from(want != 0.0);
    }
    assert!(nonzero > 50, "{nonzero}");
}

/// Scales that differ from point to point and from term to term: the transverse energy of
/// the colourless legs for `μR` and the total for `μF`, both above a floor of the term's.
struct Transverse;

impl Transverse {
    fn sum(momenta: &[Momentum]) -> f64 {
        momenta.iter().map(|p| p.px().hypot(p.py())).sum()
    }
}

impl ScaleChoice for Transverse {
    fn scales(&self, term: Term, point: &FinalState) -> Scales {
        let floor = 5.0 + Term::ALL.iter().position(|t| *t == term).unwrap() as f64;
        let leptons = Self::sum(point.colourless);
        Scales {
            mu_r: floor + leptons,
            mu_f: floor + leptons + Self::sum(point.partons),
        }
    }

    fn ellis_sexton(&self, born: &FinalState) -> f64 {
        30.0 + Self::sum(born.partons)
    }
}

/// Points of `u g → u e⁺e⁻` with a jet cut, term by term against the same thing written
/// out: the point's coefficient, `g_s^p` at the scale of the term's own final state, and
/// the densities' formula at the term's own partons and fractions, for the terms whose
/// final state has a hard jet.
///
/// Catches a term counted by another configuration's cut, a scale taken from another
/// one, for another term or in another frame, densities at the Born's fractions or with the Born's parton
/// where the real's is meant, and the lack of events whose Born fails.
#[test]
fn every_term_is_counted_on_its_own_kinematics() {
    const PT_JET: f64 = 20.0;
    const MASS: f64 = 40.0;
    let pdf = toy_pdf(GROWTH);
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let orders = BTreeMap::from([("QCD".into(), 1), ("QED".into(), 2)]);
    let legs = Legs::new(&[2, 21], &[2, 11, -11]);
    let wanted = |born: &Legs| *born == legs;
    let process = FksProcess::of_borns(&borns(1), &wanted, &orders, &evaluated, &Left).unwrap();
    let card = lepton_card(&format!(
        "20 = ptj\n0.4 = jetradius\n-1 = jetalgo\n3 = etaj\n4 = maxjetflavor\n{INCLUSIVE}"
    ));
    let coupling = |mu: f64| 0.1 + 1.0 / mu;
    let integrand = FksIntegrand::new(
        &process,
        Beams::Protons {
            beams: BEAMS,
            densities: &pdf,
        },
        Arc::new(Transverse),
        Arc::new(coupling),
        Settings::default(),
        &card,
    )
    .unwrap();
    let born = &process.borns()[0];
    let sqrt_s = BEAMS.sqrt_s();
    let set = born.correlated().diagrams();
    let window = [MASS, f64::INFINITY];
    let draw = BornDraw::new(set, &legs, &evaluated, sqrt_s, window, PT_JET).unwrap();
    let sectors = born.sectors();

    let mut rng = ChaCha8Rng::seed_from_u64(11);
    let ndim = integrand.channel_grid_ndim(0);
    // Points where both, only the Born, only the event and neither pass.
    let mut seen = [0; 4];
    for _ in 0..3000 {
        let u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
        let channel = rng.random_range(0..integrand.channel_count());
        let got = integrand.weighted(channel, &u);
        let drawn = draw.draw(channel, &u);
        if drawn.weight == 0.0 {
            assert!(got.is_empty());
            continue;
        }
        let at = &drawn.configuration;
        let [e_1, e_2] = BEAMS.energies();
        let beta = (at.x[0] * e_1 - at.x[1] * e_2) / (at.x[0] * e_1 + at.x[1] * e_2);
        // Legs 3 and 4 are the leptons.
        let split = |momenta: &[Momentum]| {
            let lab: Vec<_> = momenta.iter().map(|p| boost_z(*p, beta)).collect();
            let partons: Vec<_> = lab[2..3].iter().chain(&lab[5..]).copied().collect();
            (lab[3..5].to_vec(), partons)
        };
        // One jet of radius 0.4 suffices: two partons closer than that are one.
        let passes = |partons: &[Momentum]| {
            let hard = |p: &Momentum| {
                p.px().hypot(p.py()) >= PT_JET && (p.pz() / p.p3()).atanh().abs() <= 3.0
            };
            match partons {
                [a, b] => {
                    let rapidity = |p: &Momentum| ((p.e() + p.pz()) / (p.e() - p.pz())).ln() / 2.0;
                    let across = {
                        let d = (a.py().atan2(a.px()) - b.py().atan2(b.px())).abs();
                        d.min(2.0 * PI - d)
                    };
                    if (rapidity(a) - rapidity(b)).hypot(across) < 0.4 {
                        hard(&(*a + *b))
                    } else {
                        hard(a) || hard(b)
                    }
                }
                [a] => hard(a),
                _ => unreachable!(),
            }
        };
        let (leptons, partons) = split(&at.momenta);
        let q = 30.0 + Transverse::sum(&partons);
        let picked = (u[ndim - 1] * sectors.len() as f64) as usize;
        // With an incoming j, `x^{u²}` is `1 − ξ` at `y = 1`, where `ξ̂ = ξ/(1 − x)`, and
        // `1 − y` goes as the fifth power of its uniform, not as the square.
        let r_xi = |u: f64| match sectors[picked].sector().j {
            j @ (0 | 1) => (-(at.x[j].ln() * u * u).exp_m1() / (1.0 - at.x[j])).sqrt(),
            _ => u,
        };
        let r = u[ndim - 4];
        let v = u[ndim - 3];
        let (r_y, slope_y) = match sectors[picked].sector().j {
            0 | 1 => (v.powi(5).sqrt(), 2.5 * v.powi(3).sqrt()),
            _ => (v, 1.0),
        };
        let slope = (r_xi(r + 1e-5) - r_xi(r - 1e-5)) / 2e-5 * slope_y;
        let sector = SectorDrawn {
            sector: picked,
            probability: 1.0 / sectors.len() as f64 / slope,
            radiation: [r_xi(r), r_y, u[ndim - 2]],
            tau_min: ((MASS + PT_JET) / sqrt_s).powi(2),
        };
        let point = integrand.process().point(
            &BornDrawn {
                born: 0,
                momenta: &at.momenta,
                fractions: at.x,
                measure: drawn.weight,
            },
            &sector,
            &Subtraction::default(),
            q * q,
            &mut FksScratch::default(),
        );
        let event = point.kinematics.event.as_ref();
        let event = event.map(|event| split(&event.real.momenta));
        let born_passes = passes(&partons);
        let event_passes = event.as_ref().is_some_and(|(_, partons)| passes(partons));
        seen[usize::from(!born_passes) + 2 * usize::from(!event_passes)] += 1;
        let mut got: Vec<Weighted> = got;
        for c in &point.contributions {
            let (counts, (colourless, partons)) = match (c.term.configuration(), &event) {
                (Configuration::Event, Some((l, p))) => (event_passes, (l, p)),
                _ => (born_passes, (&leptons, &partons)),
            };
            let position = got.iter().position(|w| w.contribution.term == c.term);
            if !counts {
                assert!(position.is_none(), "{:?} fails the cuts", c.term);
                continue;
            }
            let point = FinalState {
                colourless,
                partons,
            };
            let scales = Transverse.scales(c.term, &point);
            let found = got.swap_remove(position.unwrap_or_else(|| panic!("no {:?}", c.term)));
            let same = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b;
            assert!(same(found.scales.mu_r, scales.mu_r), "{:?}", c.term);
            assert!(same(found.scales.mu_f, scales.mu_f), "{:?}", c.term);
            let [f_1, f_2] = [0, 1]
                .map(|n| toy(GROWTH, c.incoming[n], c.fractions[n], scales.mu_f) / c.fractions[n]);
            let g = (4.0 * PI * coupling(scales.mu_r)).sqrt();
            let logs = [
                1.0,
                2.0 * (scales.mu_r / q).ln(),
                2.0 * (scales.mu_f / q).ln(),
            ];
            let parts = [
                c.coefficients.constant,
                c.coefficients.mu_r,
                c.coefficients.mu_f,
            ];
            let terms = parts.iter().zip(logs).map(|(c, l)| c * l);
            let unit = f_1 * f_2 * g.powi(c.coupling_power as i32);
            let want = terms.clone().sum::<f64>() * unit;
            let size = terms.map(f64::abs).sum::<f64>() * unit;
            assert!(
                // That of the numerical slope, relative to a uniform that can be small.
                (found.weight - want).abs() <= 1e-6 * size,
                "{:?}: {} against {want}",
                c.term,
                found.weight
            );
        }
        assert!(got.is_empty(), "{got:?}");
    }
    println!("both, event only, Born only, neither: {seen:?}");
    assert!(seen[0] > 100 && seen[1] > 100 && seen[2] > 10, "{seen:?}");
}

/// Prints the time each part of a point takes, for `u ū → e⁺e⁻` with the analytic
/// virtual, and for `u g → u e⁺e⁻` and `u g → u g e⁺e⁻` with the one-loop engine's. A
/// measurement, not a check.
#[test]
#[ignore = "prints timings"]
fn costs_per_point() {
    use std::hint::black_box;
    let time = |what: &str, n: usize, f: &mut dyn FnMut(usize)| {
        let start = std::time::Instant::now();
        (0..n).for_each(&mut *f);
        println!(
            "  {what}: {:.2} μs",
            1e6 * start.elapsed().as_secs_f64() / n as f64
        );
    };
    let model = loop_sm(SMRestrict::Default).unwrap();
    let evaluated = EvaluatedModel::from_model(model.model().clone());
    let engine = OneLoopProvider::new(model);
    let cases: [(Legs, &dyn VirtualProvider); 3] = [
        (Legs::new(&[2, -2], &[11, -11]), &QuarkLineProvider),
        (Legs::new(&[2, 21], &[2, 11, -11]), &engine),
        (Legs::new(&[2, 21], &[2, 21, 11, -11]), &engine),
    ];
    let pdf = toy_pdf(GROWTH);
    for (jets, (legs, provider)) in cases.into_iter().enumerate() {
        let orders = BTreeMap::from([("QCD".into(), jets as u32), ("QED".into(), 2)]);
        let wanted = |born: &Legs| *born == legs;
        // The other Borns matter to the partition, and not to what it costs.
        let all = match jets {
            2 => vec![legs.clone()],
            _ => borns(jets as u32),
        };
        let process = FksProcess::of_borns(&all, &wanted, &orders, &evaluated, provider).unwrap();
        let bound = process.bind();
        let born = &process.borns()[0];
        let set = born.correlated().diagrams();
        let window = [60.0, 120.0];
        let draw = BornDraw::new(set, &legs, &evaluated, 13000.0, window, 20.0).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let points: Vec<_> = (0..500)
            .map(|_| {
                let u: Vec<f64> = (0..draw.ndim()).map(|_| rng.random()).collect();
                let radiation: [f64; 3] = std::array::from_fn(|_| rng.random_range(0.1..0.6));
                (u, radiation)
            })
            .collect();
        let drawn: Vec<_> = points.iter().map(|(u, _)| draw.draw(0, u)).collect();
        let at = |n: usize| BornDrawn {
            born: 0,
            momenta: &drawn[n].configuration.momenta,
            fractions: drawn[n].configuration.x,
            measure: 1.0,
        };
        let sectors = born.sectors().len();
        let sector = |n: usize| SectorDrawn {
            sector: n % sectors,
            probability: 1.0,
            radiation: points[n].1,
            tau_min: 0.0,
        };
        println!("{legs}: {sectors} sectors");
        let n = points.len();
        let parameters = Subtraction::default();
        let q2 = 91.188 * 91.188;
        let mut scratch = FksScratch::default();
        let mut out = Vec::new();
        time("draw of the Born", n, &mut |k| {
            black_box(draw.draw(0, &points[k].0));
        });
        time("Born and colour links", n, &mut |k| {
            black_box(bound.born_value(&at(k), &mut scratch));
        });
        let values: Vec<_> = (0..n)
            .map(|k| bound.born_value(&at(k), &mut scratch))
            .collect();
        time("Born, integrated and virtual", n, &mut |k| {
            out.clear();
            bound.born_terms(&at(k), &values[k], &parameters, q2, &mut out);
        });
        time("integrated alone", n, &mut |k| {
            black_box(bound.integrated(&at(k), &values[k], &parameters, q2));
        });
        time("four kinematics", n, &mut |k| {
            black_box(bound.kinematics(&at(k), &sector(k)));
        });
        let kinematics: Vec<_> = (0..n)
            .map(|k| bound.kinematics(&at(k), &sector(k)))
            .collect();
        for (what, event) in [("event", true), ("counter-events and remnants", false)] {
            let needed = Needed {
                event,
                counter_events: !event,
            };
            time(what, n, &mut |k| {
                out.clear();
                bound.sector_terms(
                    &at(k),
                    Some(&values[k]),
                    &sector(k),
                    &kinematics[k],
                    needed,
                    &parameters,
                    q2,
                    &mut scratch,
                    &mut out,
                );
            });
        }
        time("densities of two partons", n, &mut |k| {
            let x = drawn[k].configuration.x;
            black_box(pdf.xfx_q2(2, x[0], q2) * pdf.xfx_q2(21, x[1], q2));
        });
    }
}

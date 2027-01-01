//! Borns with one and with two partons beside a lepton pair at proton beams, with the
//! one-loop engine.

use std::collections::BTreeMap;
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::integrand::{
    Beams, ConstantScales, FksIntegrand, Scales, SectorChoice, Settings, Survey,
};
use super::limits::Subtraction;
use super::point::{FksProcess, Term};
use super::point_tests::borns;
use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::nlo::integrand::tests::Sweep;
use crate::nlo::integrand::Estimate;
use crate::nlo::subtraction::Legs;
use crate::oneloop::amplitude::provider::OneLoopProvider;
use crate::pdf::grid::SubGrid;
use crate::pdf::PdfMember;
use crate::phasespace::GEV2_TO_PB;
use crate::proton::ProtonBeams;
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::ufo::loop_sm::loop_sm;
use crate::ufo::sm::SMRestrict;
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, VegasConfig};

const BEAMS: ProtonBeams = ProtonBeams::new(6500.0, 6500.0);
const SCALE: f64 = 91.188;
const ALPHA_S: f64 = 0.1123;

/// The committed run card of the rows with jets.
fn card() -> RunCard {
    RunCard::parse(include_str!(
        "../../../../validation/nlo/dy13_4f_jets_ptj30_run_card.dat"
    ))
    .unwrap()
}

/// `x f(x)` of roughly the proton's shapes: valence quarks, a sea and gluons that rise
/// towards small `x`, no two flavours equal.
fn density(pdg: i32, x: f64) -> f64 {
    let sea = |size: f64| size * x.powf(-0.25) * (1.0 - x).powi(7);
    match pdg {
        21 => 2.0 * x.powf(-0.3) * (1.0 - x).powi(5),
        2 => 3.0 * x.powf(0.7) * (1.0 - x).powi(3) + sea(0.18),
        1 => 2.0 * x.powf(0.75) * (1.0 - x).powi(4) + sea(0.20),
        -1 => sea(0.20),
        -2 => sea(0.18),
        3 | -3 => sea(0.13),
        _ => sea(0.08),
    }
}

pub(in crate::nlo) fn densities() -> PdfMember {
    densities_of(&[-4, -3, -2, -1, 1, 2, 3, 4, 21])
}

/// Of these partons alone.
pub(super) fn densities_of(flavors: &[i32]) -> PdfMember {
    let flavors = flavors.to_vec();
    let mut x: Vec<f64> = (0..60)
        .map(|k| 10f64.powf(-6.0 + 0.1 * f64::from(k)))
        .collect();
    x.push(1.0);
    let q2 = vec![1.0, 1e10];
    let at = |x: &f64| [density_row(&flavors, *x), density_row(&flavors, *x)].concat();
    let xf = x.iter().flat_map(at).collect();
    PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
}

fn density_row(flavors: &[i32], x: f64) -> Vec<f64> {
    flavors.iter().map(|&f| density(f, x)).collect()
}

/// The Borns of a process line and the engine that has their one-loop amplitudes.
pub(in crate::nlo) fn process(line: &str) -> (Vec<DiagramSet>, EvaluatedModel, OneLoopProvider) {
    let model = loop_sm(SMRestrict::Default).unwrap();
    let card = parse_proc_card(&format!("generate {line}"), &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, model.model()).unwrap();
    let evaluated = EvaluatedModel::from_model(model.model().clone());
    (sets, evaluated, OneLoopProvider::new(model))
}

pub(super) fn integrand<'a>(
    process: &'a FksProcess,
    densities: &'a PdfMember,
    settings: Settings,
) -> FksIntegrand<'a> {
    integrand_at(process, densities, settings, SCALE)
}

fn integrand_at<'a>(
    process: &'a FksProcess,
    densities: &'a PdfMember,
    settings: Settings,
    ellis_sexton: f64,
) -> FksIntegrand<'a> {
    FksIntegrand::new(
        process,
        Beams::Protons {
            beams: BEAMS,
            densities,
        },
        Arc::new(ConstantScales {
            scales: Scales {
                mu_r: SCALE,
                mu_f: SCALE,
            },
            ellis_sexton,
        }),
        Arc::new(|_| ALPHA_S),
        settings,
        &card(),
    )
    .unwrap()
}

/// The sum of a point's weights by term, in the order of [`Term::ALL`].
fn by_term(integrand: &FksIntegrand, channel: usize, u: &[f64]) -> Vec<f64> {
    let weighted = integrand.weighted(channel, u);
    let of = |term: &Term| {
        let same = weighted.iter().filter(|w| w.contribution.term == *term);
        same.map(|w| w.weight).sum()
    };
    Term::ALL.iter().map(of).collect()
}

/// The Borns that a folded process evaluates, with the densities summed over the copies,
/// give at every point and for every term what all the Borns give, each with its own
/// densities, real processes and loops.
///
/// Catches a copy counted twice or left out, one with the densities of other partons, and
/// flavours exchanged that do not couple alike.
#[test]
fn folding_flavours_changes_no_term_of_a_point() {
    let (sets, evaluated, provider) = process("p p > e+ e- j");
    let all = FksProcess::new(&sets, &evaluated, &provider).unwrap();
    let folded = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
    assert_eq!((all.borns().len(), folded.borns().len()), (24, 12));
    assert_eq!(folded.n_f(), all.n_f());
    let pdf = densities();
    // The sectors of a copy can be in another order.
    let settings = Settings {
        sectors: SectorChoice::Sum,
        ..Settings::default()
    };
    let of_all = integrand(&all, &pdf, settings);
    let of_folded = integrand(&folded, &pdf, settings);
    let maps = of_folded.channel_count() / folded.borns().len();
    assert_eq!(of_all.channel_count(), maps * all.borns().len());
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    let mut seen = vec![0; Term::ALL.len()];
    for channel in 0..of_folded.channel_count() {
        let born = &folded.borns()[channel / maps];
        for _ in 0..4 {
            let u: Vec<f64> = (0..of_folded.channel_grid_ndim(channel))
                .map(|_| rng.random())
                .collect();
            let got = by_term(&of_folded, channel, &u);
            let mut want = vec![0.0; got.len()];
            for copy in born.copies() {
                let legs: Vec<i64> = born.legs().pdg().iter().map(|&p| copy.apply(p)).collect();
                let other = all.borns().iter().position(|b| b.legs().pdg() == legs);
                let at = other.unwrap() * maps + channel % maps;
                for (sum, value) in want.iter_mut().zip(by_term(&of_all, at, &u)) {
                    *sum += value;
                }
            }
            for (n, (got, want)) in got.iter().zip(&want).enumerate() {
                assert!(
                    (got - want).abs() <= 1e-9 * want.abs(),
                    "{} {:?}: {got} against {want}",
                    born.legs(),
                    Term::ALL[n]
                );
                seen[n] += usize::from(*want != 0.0);
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 10), "{seen:?}");
}

/// The one-loop amplitude at a share of the points averages to the one at all of them, for
/// any stand-in; and the points that evaluate it are the share asked for.
///
/// Catches a missing or doubled probability, a stand-in that differs between the points
/// that evaluate the amplitude and those that do not, and a choice of the points that is
/// not their share.
#[test]
fn a_sampled_virtual_averages_to_the_virtual() {
    let (sets, evaluated, provider) = process("p p > e+ e- j");
    let process = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
    let pdf = densities();
    let share = 0.2;
    let sampled = Settings {
        virtual_share: share,
        ..Settings::default()
    };
    let exact = integrand(&process, &pdf, Settings::default());
    let untrained = integrand(&process, &pdf, sampled);
    let mut trained = integrand(&process, &pdf, sampled);
    let survey = Survey {
        points: 0,
        rounds: 0,
        one_loop_points: 5,
    };
    trained.train(survey, 1);
    let mut rng = ChaCha8Rng::seed_from_u64(6);
    let virtual_of = |integrand: &FksIntegrand, channel: usize, u: &[f64]| {
        by_term(integrand, channel, u)[Term::ALL.iter().position(|t| *t == Term::Virtual).unwrap()]
    };
    let mut compared = 0;
    for channel in 0..exact.channel_count() {
        let mut u: Vec<f64> = (0..exact.channel_grid_ndim(channel))
            .map(|_| rng.random())
            .collect();
        let want = virtual_of(&exact, channel, &u);
        if want == 0.0 {
            continue;
        }
        compared += 1;
        let azimuth = u.len() - 2;
        let mut stand_ins = Vec::new();
        for integrand in [&untrained, &trained] {
            // Points that differ in the choice alone.
            let n = 10;
            let base = (u[azimuth] * 1000.0).floor() / 1024.0;
            let values: Vec<f64> = (0..n)
                .map(|k| {
                    u[azimuth] = base + (f64::from(k) + 0.5) / f64::from(n) / f64::from(1 << 20);
                    virtual_of(integrand, channel, &u)
                })
                .collect();
            let mean = values.iter().sum::<f64>() / f64::from(n);
            assert!(
                (mean - want).abs() <= 1e-9 * want.abs().max(values[9].abs()),
                "{mean} against {want}, of {values:?}"
            );
            let different = values.iter().filter(|v| **v != values[9]).count();
            assert_eq!(different, 2, "{values:?}");
            stand_ins.push(values[9]);
        }
        assert_ne!(stand_ins[0], stand_ins[1]);
    }
    assert!(compared > 20, "{compared}");
}

/// The difference of two integrands at the same points.
pub(super) struct Difference<'a, 'b>(
    pub(super) &'b FksIntegrand<'a>,
    pub(super) &'b FksIntegrand<'a>,
);

impl ChannelIntegrand for Difference<'_, '_> {
    fn channel_count(&self) -> usize {
        self.0.channel_count()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.0.channel_grid_ndim(channel)
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.0.coordinate_roles(channel)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.0.value_in_channel(channel, u) - self.1.value_in_channel(channel, u)
    }
}

/// `ξ_cut`, `δ_I`, `δ_O`, the ranges of the counter-events and `Q` do not matter with a
/// parton in the Born.
///
/// The integral of the difference of two settings point by point, where the events and
/// their variance drop out, over five seeds: compatible with zero, and known to a small
/// part of the terms that it is the sum of, which move by tens of pb.
///
/// Catches a wrong or missing term in the soft, collinear or remnant part that depends on
/// any of the parameters, and a pole of the virtual that the integrated terms do not have.
/// Blind to the finite part of the virtual, and to the event but for its limits.
#[test]
fn a_jet_cross_section_does_not_depend_on_the_subtraction() {
    let model = loop_sm(SMRestrict::Default).unwrap();
    let evaluated = EvaluatedModel::from_model(model.model().clone());
    let provider = OneLoopProvider::new(model);
    let wanted = [
        Legs::new(&[2, -2], &[11, -11, 21]),
        Legs::new(&[2, 21], &[2, 11, -11]),
    ];
    let orders = BTreeMap::from([("QCD".into(), 1), ("QED".into(), 2)]);
    let process = FksProcess::of_borns(
        &borns(1),
        &|born| wanted.contains(born),
        &orders,
        &evaluated,
        &provider,
    )
    .unwrap();
    assert_eq!(process.borns().len(), 2);
    compare_settings(&process, (20_000, 4), 0.5);
}

/// Subtraction parameters with `Q/μR`, to compare with the defaults.
const OTHERS: [(Subtraction, f64); 3] = [
    (
        Subtraction {
            xi_cut: 1.0,
            delta_initial: 2.0,
            delta_final: 1.6,
            soft_range: 0.5,
            collinear_range: 1.0,
        },
        1.0,
    ),
    (
        Subtraction {
            xi_cut: 0.2,
            delta_initial: 0.3,
            delta_final: 0.5,
            soft_range: 0.3,
            collinear_range: 0.6,
        },
        1.0,
    ),
    (
        Subtraction {
            xi_cut: 0.5,
            delta_initial: 1.0,
            delta_final: 1.0,
            soft_range: 0.5,
            collinear_range: 1.0,
        },
        3.0,
    ),
];

/// Asserts that every setting of [`OTHERS`] gives the cross section of the default one,
/// with an error of at most `at_most` pb.
fn compare_settings(process: &FksProcess, (neval, niter): (usize, usize), at_most: f64) {
    let pdf = densities();
    let at = |(subtraction, q): (Subtraction, f64)| {
        let settings = Settings {
            subtraction,
            virtual_share: 0.01,
            ..Settings::default()
        };
        let mut integrand = integrand_at(process, &pdf, settings, q * SCALE);
        // Equal shares, or the points would not be the same.
        let survey = Survey {
            points: 0,
            rounds: 0,
            one_loop_points: 20,
        };
        integrand.train(survey, 3);
        integrand
    };
    let default = at((Subtraction::default(), 1.0));
    for other in OTHERS {
        let changed = at(other);
        let difference = Difference(&changed, &default);
        let n = default.channel_count();
        let seeds: Vec<Estimate> = (0..5)
            .map(|seed| {
                let total = integrate_channels(
                    &difference,
                    &vec![1.0 / n as f64; n],
                    &VegasConfig::new(VEGAS_ALPHA_MAPPED),
                    IterationCombination::default(),
                    Budget::Fixed { neval, niter },
                    BlockAllocation::Neyman,
                    seed,
                    &StopSignal::default(),
                )
                .1;
                Estimate {
                    value: total.integral * GEV2_TO_PB,
                    error: total.std_dev * GEV2_TO_PB,
                }
            })
            .collect();
        let sweep = Sweep::of(&seeds);
        println!(
            "{other:?}: {:.3} ± {:.3} pb, χ²/dof {:.2}",
            sweep.mean,
            sweep.quoted,
            sweep.chi2_per_dof()
        );
        assert!(sweep.quoted < at_most, "{}", sweep.quoted);
        assert!(sweep.pull(0.0).abs() < 4.0, "{}", sweep.pull(0.0));
        assert!((0.03..5.0).contains(&sweep.chi2_per_dof()));
    }
}

/// Prints how the pieces of a run behave. A measurement, not a check.
#[test]
#[ignore = "prints a survey"]
fn survey() {
    let line = std::env::var("LINE").unwrap_or("p p > e+ e- j".into());
    let number = |name: &str, or: f64| std::env::var(name).map_or(or, |v| v.parse().unwrap());
    let start = std::time::Instant::now();
    let mut lap = {
        let mut last = start;
        move |what: &str| {
            println!("[{:.2} s] {what}", last.elapsed().as_secs_f64());
            last = std::time::Instant::now();
        }
    };
    let (sets, evaluated, provider) = process(&line);
    lap("enumerated");
    let process = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
    lap("compiled");
    for born in process.borns() {
        println!(
            "  {} ×{}, {} sectors",
            born.legs(),
            born.copies().len(),
            born.sectors().len()
        );
    }
    let pdf = densities();
    let mut settings = Settings {
        virtual_share: number("SHARE", 0.05),
        ..Settings::default()
    };
    let parameters = &mut settings.subtraction;
    println!("default {parameters:?}");
    for (name, value) in [
        ("XI_CUT", &mut parameters.xi_cut),
        ("SOFT", &mut parameters.soft_range),
        ("COLLINEAR", &mut parameters.collinear_range),
        ("DELTA_I", &mut parameters.delta_initial),
        ("DELTA_O", &mut parameters.delta_final),
    ] {
        *value = number(name, *value);
    }
    let mut integrand = integrand(&process, &pdf, settings);
    lap(&format!("{} channels", integrand.channel_count()));
    let survey = Survey {
        points: number("POINTS", 5000.0) as usize,
        rounds: number("ROUNDS", 4.0) as usize,
        one_loop_points: number("LOOPS", 50.0) as usize,
    };
    integrand.train(survey, 7);
    lap("trained");
    let (neval, niter) = (
        number("NEVAL", 100_000.0) as usize,
        number("NITER", 5.0) as usize,
    );
    for seed in 0..number("SEEDS", 2.0) as u64 {
        let run = integrand.integrate(Budget::Fixed { neval, niter }, seed, &StopSignal::default());
        println!(
            "seed {seed}: LO {:.3} ± {:.3}, NLO {:.3} ± {:.3}, NLO-LO {:.3} ± {:.3}, {:?} |w| {:.1}, {:?} {} points",
            run.lo.value, run.lo.error, run.nlo.value, run.nlo.error,
            run.correction.value, run.correction.error,
            run.parts.map(|p| format!("{:.2} ± {:.2}", p.value, p.error)),
            run.modulus, run.virtual_points, run.report.points
        );
        lap("integrated");
    }
}

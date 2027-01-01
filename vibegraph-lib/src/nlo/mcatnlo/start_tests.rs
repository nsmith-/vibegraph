//! Oracles for a starting scale of S events that is a function of the Born alone.
//!
//! * **At a fixed Born** the scale is the same whatever the radiation.
//! * **The counterterm** is the undamped one times the fraction of S events that start
//!   above its emission, found from the scales that are written.
//! * **The Born's own shower** starts above a hardness as often as the counterterm
//!   assumes, where aMC@NLO's choice does not: the comparison known to fail.
//! * **The cross sections** of S and H events against those of aMC@NLO's choice.
//!
//! The densities are made up, so no number here is one of a real process.

use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::integrand::{MatchedIntegrand, MatchedSettings, SectorWeight};
use super::integrand_tests::{fixed_order, integrate, process, settings, Moving, Run};
use super::modulation::starting_scale_damping;
use super::point::{Counterterm, Modulations, SectorShower};
use super::run_card::matched_processes;
use super::scale::{EventKind, ScaleRange};
use super::start::{BornLevel, FromKinematics, StartingScales};
use crate::budget::Budget;
use crate::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::nlo::fks::integrand::DrawnBorn;
use crate::nlo::fks::jet_tests::densities;
use crate::nlo::fks::limits::Splitting;
use crate::nlo::fks::point::FksProcess;
use crate::nlo::fks::point_tests::Left;
use crate::nlo::integrand::tests::Sweep;
use crate::nlo::integrand::Estimate;
use crate::nlo::subtraction::Legs;
use crate::pdf::PdfMember;
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;

fn start(born_level: bool) -> Arc<dyn StartingScales> {
    let from_kinematics = FromKinematics::new(13000.0);
    if born_level {
        Arc::new(BornLevel(from_kinematics))
    } else {
        Arc::new(from_kinematics)
    }
}

/// Lepton pairs without a jet and with one, and the cut on the jet.
fn processes() -> [(FksProcess, f64); 2] {
    let none = [Legs::new(&[2, -2], &[11, -11])];
    let one = [
        Legs::new(&[2, -2], &[11, -11, 21]),
        Legs::new(&[21, -1], &[-1, 11, -11]),
    ];
    [
        (process(0, &|born| none.contains(born)), 0.0),
        (process(1, &|born| one.contains(born)), 20.0),
    ]
}

fn matched<'a>(
    process: &'a FksProcess,
    pdf: &'a PdfMember,
    ptj: f64,
    born_level: bool,
    modulations: Modulations,
) -> MatchedIntegrand<'a> {
    let settings = MatchedSettings {
        start: start(born_level),
        modulations,
        ..settings()
    };
    MatchedIntegrand::new(fixed_order(process, pdf, Arc::new(Moving), ptj), settings).unwrap()
}

/// The fraction of events of one point that start at the hardness `q` or above it, from
/// the scales written at the draws in `[0, 1]`, which grow with the draw.
fn start_above(written: impl Fn(f64) -> f64, q: f64) -> f64 {
    if written(0.0) >= q {
        return 1.0;
    }
    if written(1.0) < q {
        return 0.0;
    }
    let (mut below, mut above) = (0.0, 1.0);
    for _ in 0..60 {
        let middle = 0.5 * (below + above);
        if written(middle) < q {
            below = middle;
        } else {
            above = middle;
        }
    }
    1.0 - above
}

/// Whether a point with radiation off an incoming leg has no counterterm whatever the
/// starting scale: the FKS soft limit stands in for it at `1 − ξ > 0.99`, and the emission
/// may need a momentum fraction above one, the Born's over `z = 1 − ξ`.
fn without_shower(of: &SectorWeight, at: &DrawnBorn, leg: usize) -> bool {
    let xi = of.event.as_ref().unwrap().emission.xi;
    xi < 0.01 || at.fractions[leg] > (1.0 - xi) * (1.0 - 1e-9)
}

const DRAWS: [f64; 5] = [0.0, 0.2, 0.5, 0.9, 1.0];

/// At a Born, all sectors at all radiation points have one starting scale for the S event
/// at each draw, that of the terms on Born kinematics too, with and without merging. With
/// aMC@NLO's choice they do not.
///
/// Catches any use of the radiation in the scale: the status of the counterterm, the
/// hardness, or clusterings of the event. Blind to whether the scale is a good one.
#[test]
fn a_born_level_start_does_not_see_the_radiation() {
    let pdf = densities();
    let card = |more: &str| {
        let text = include_str!("../../../../validation/nlo/dy13_4f_fxfx_run_card.dat");
        RunCard::parse(&format!("{text}\n{more}\n")).unwrap()
    };
    let (born, radiation) = (card("born = s_event_start"), card(""));
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let lines = "generate u u~ > e+ e- g [QCD]\nadd process g u > e+ e- u [QCD]\n";
    let sets = parse_proc_card(lines, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&sets, &model).unwrap();
    let clustered = matched_processes(&sets, &evaluated, &Left, &born).unwrap();
    let coupling = || AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
    let merged = |card: &RunCard| {
        MatchedIntegrand::from_run_card(&clustered[0], &pdf, coupling(), card).unwrap()
    };
    let processes = processes();
    let unmerged = |born_level| {
        (processes.each_ref())
            .map(|(p, ptj)| matched(p, &pdf, *ptj, born_level, Modulations::default()))
    };
    let levels = unmerged(true).into_iter().chain([merged(&born)]);
    let others = unmerged(false).into_iter().chain([merged(&radiation)]);
    for (n, (level, other)) in levels.zip(others).enumerate() {
        let mut rng = ChaCha8Rng::seed_from_u64(61);
        let (mut compared, mut apart) = (0, 0);
        for _ in 0..150 {
            let channel = rng.random_range(0..level.channel_count() / 2);
            let ndim = level.channel_grid_ndim(channel);
            let at_born: Vec<f64> = (0..ndim - 4).map(|_| rng.random()).collect();
            let mut first = None;
            let mut first_of_other = None;
            for _ in 0..12 {
                let radiation = (0..5).map(|_| rng.random());
                let u: Vec<f64> = at_born.iter().copied().chain(radiation).collect();
                let written = |of: &MatchedIntegrand| -> Vec<[f64; 5]> {
                    let sectors = of.weights(channel, &u).sectors;
                    (sectors.iter())
                        .flat_map(|s| {
                            let of_sector = |d| s.shower.written(EventKind::S, d);
                            let of_born = |d| s.shower.written_for_born(d);
                            [DRAWS.map(of_sector), DRAWS.map(of_born)]
                        })
                        .collect()
                };
                for scales in written(&level) {
                    assert_eq!(scales, *first.get_or_insert(scales));
                    compared += 1;
                }
                for scales in written(&other) {
                    apart += usize::from(scales != *first_of_other.get_or_insert(scales));
                }
            }
        }
        println!("integrand {n}: {compared} alike, {apart} that differ with aMC@NLO's choice");
        assert!(compared > 500 && apart > 50);
    }
}

/// The counterterm of every sector and point is the one without damping, times the
/// fraction of S events of its Born that start at its hardness or above it. It is there
/// wherever there are such events, off an incoming leg; off an outgoing one the shower
/// has a bound of its own besides.
///
/// Each sector is compared at its own hardness and with its own scales, so this holds for
/// aMC@NLO's choice as well; only with a Born-level start are these the scales of every
/// other point of the Born too. Catches a damping or a dead zone that the written scales
/// do not have. Blind to the size of the undamped counterterm, to the FKS limits beside
/// it, and in practice to the veto of radiation harder than the Born's jet: less than one
/// point in a thousand has a counterterm to lose there.
#[test]
fn the_counterterm_is_damped_by_the_scales_that_are_written() {
    let pdf = densities();
    let with = |damping: fn(f64, &ScaleRange) -> f64| Modulations {
        damping,
        ..Modulations::default()
    };
    for (jets, (process, ptj)) in processes().iter().enumerate() {
        for born_level in [true, false] {
            let of = |modulations| matched(process, &pdf, *ptj, born_level, modulations);
            let integrands = [
                of(Modulations::default()),
                of(with(|_, _| 1.0)),
                of(with(|_, _| 0.0)),
            ];
            let n = integrands[0].channel_count() / 2;
            let mut rng = ChaCha8Rng::seed_from_u64(67);
            let (mut compared, mut partly, mut wrong) = (0, 0, 0);
            for k in 0..6000 {
                let channel = n + k % n;
                let ndim = integrands[0].channel_grid_ndim(channel);
                let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
                let weights = integrands.each_ref().map(|i| i.weights(channel, &u));
                let fks = integrands[0].fixed_order();
                let drawn = fks.draw_born(&fks.channels()[k % n], &u);
                let sectors = weights[0].sectors.iter().zip(&weights[1].sectors);
                for ((of_event, undamped), none) in sectors.zip(&weights[2].sectors) {
                    let shower: &SectorShower = &of_event.shower;
                    if matches!(
                        shower.counterterm,
                        Counterterm::NoBorn | Counterterm::NoEvent
                    ) {
                        continue;
                    }
                    let counterterm = none.weights[0] - of_event.weights[0];
                    let undamped = none.weights[0] - undamped.weights[0];
                    let size = none.weights[0].abs().max(undamped.abs());
                    let written = |draw| shower.written(EventKind::S, draw);
                    let want = start_above(written, shower.hardness);
                    let born = integrands[0].fixed_order().channels()[k % n].born;
                    let sector = &process.borns()[born].sectors()[of_event.sector];
                    let (splitting, leg) = (sector.splitting(), sector.sector().j);
                    let as_written = if undamped.abs() > 1e-9 * size {
                        (counterterm - want * undamped).abs() <= 1e-6 * size
                    } else {
                        want == 0.0
                            || size == 0.0
                            || matches!(splitting, Splitting::Final(_))
                            || without_shower(of_event, &drawn, leg)
                    };
                    compared += 1;
                    partly += usize::from(want > 0.0 && want < 1.0);
                    wrong += usize::from(!as_written);
                }
            }
            println!(
                "{jets} jets, Born level {born_level}: {compared} sectors, {partly} partly \
                 damped, {wrong} not as the written scales say"
            );
            assert!(compared > 2000 && partly > 200);
            assert_eq!(wrong, 0);
        }
    }
}

/// At lowest order the weight of an S event is the Born spread over the radiation, and
/// the spectrum of its first emission is the shower's rate times the fraction of this
/// weight that starts above it. With a Born-level start that is the damping of the
/// counterterm at every Born; with aMC@NLO's more of it starts high.
///
/// A difference here is one of the relative order `α_s⁰` in the counterterm's region, so
/// of `α_s` in the spectrum of the hardest emission. Blind to the order beyond.
#[test]
fn the_born_starts_its_shower_as_high_as_the_counterterm_assumes() {
    const HARDNESSES: [f64; 5] = [10.0, 20.0, 30.0, 40.0, 60.0];
    let pdf = densities();
    for (jets, (process, ptj)) in processes().iter().enumerate() {
        let mut apart = [[0.0; 5]; 2];
        let mut assumed = [0.0; 5];
        for (born_level, apart) in apart.iter_mut().enumerate() {
            let integrand = matched(process, &pdf, *ptj, born_level == 1, Modulations::default());
            let n = integrand.channel_count() / 2;
            let mut rng = ChaCha8Rng::seed_from_u64(71);
            let mut total = 0.0;
            assumed = [0.0; 5];
            for k in 0..8000 {
                let ndim = integrand.channel_grid_ndim(k % n);
                let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
                let pick = rng.random();
                let weights = integrand.weights(k % n, &u);
                let born = weights.leading_order.all;
                let Some(any) = weights.sectors.first() else {
                    continue;
                };
                let written = |draw| match weights.sector_of_scale(0, pick) {
                    Some(sector) => sector.shower.written(EventKind::S, draw),
                    None => any.shower.written_for_born(draw),
                };
                let start = &any.shower.start;
                total += born;
                for (n, q) in HARDNESSES.into_iter().enumerate() {
                    let reached = q <= start.scales.s_event.max(3.0);
                    let want = if reached {
                        starting_scale_damping(q, &start.range)
                    } else {
                        0.0
                    };
                    let off = start_above(written, q) - want;
                    if born_level == 1 {
                        assert!(off.abs() < 1e-9, "{q} GeV: {off:e}");
                    }
                    assumed[n] += born * want;
                    apart[n] += born * off;
                }
            }
            for n in 0..5 {
                apart[n] /= total;
                assumed[n] /= total;
            }
        }
        println!(
            "{jets} jets, above {HARDNESSES:?} GeV: {assumed:.4?} assumed, more by {apart:.4?}"
        );
        assert!(apart[0][2] > 0.01, "{jets} jets");
    }
}

/// `σ` of S and of H events and their sum with a Born-level start against aMC@NLO's,
/// five seeds each.
///
/// Without a jet nothing is vetoed, and every weight is the same to the bit. With one,
/// what the veto took out of the counterterm moves from H to S, and the sum of an unmerged
/// process does not change. Blind to the scales themselves.
#[test]
fn a_born_level_start_keeps_the_cross_section() {
    compare(20_000, 1..6);
}

#[test]
#[ignore = "minutes of statistics"]
fn the_cross_sections_of_a_born_level_start() {
    compare(200_000, 1..21);
}

fn compare(neval: usize, seeds: std::ops::Range<u64>) {
    let pdf = densities();
    for (jets, (process, ptj)) in processes().iter().enumerate() {
        let of = [false, true].map(|level| {
            let integrand = matched(process, &pdf, *ptj, level, Modulations::default());
            let runs: Vec<Run> = (seeds.clone())
                .map(|seed| integrate(&integrand, Budget::Fixed { neval, niter: 6 }, seed))
                .collect();
            let sweep = |of: &dyn Fn(&Run) -> Estimate| {
                Sweep::of(&runs.iter().map(of).collect::<Vec<Estimate>>())
            };
            [
                sweep(&|r| r.parts[0]),
                sweep(&|r| r.parts[1]),
                sweep(&|r| Estimate::sum(r.parts.iter().copied())),
            ]
        });
        for (n, what) in ["S", "H", "S + H"].into_iter().enumerate() {
            let [default, level] = [&of[0][n], &of[1][n]];
            println!(
                "{jets} jets, {what}: {:.3} ± {:.3} (χ² {:.2}), at the Born level {:.3} ± {:.3} \
                 (χ² {:.2})",
                default.mean,
                default.quoted,
                default.chi2_per_dof(),
                level.mean,
                level.quoted,
                level.chi2_per_dof()
            );
            if jets == 0 {
                assert_eq!(default.mean, level.mean);
            }
        }
        let [default, level] = [&of[0][2], &of[1][2]];
        let error = default.quoted.hypot(level.quoted);
        assert!((default.mean - level.mean).abs() < 4.0 * error);
    }
}

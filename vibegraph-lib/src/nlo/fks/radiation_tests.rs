//! The measure of the radiation off Borns with two partons: the draw of the sector, the
//! Jacobians of the maps and the ranges of their variables. The one-loop amplitude, which
//! has none of them, is left out.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::integrand::{
    Beams, ConstantScales, FksCrossSection, FksIntegrand, Scales, SectorChoice, Settings, Survey,
};
use super::jet_tests::{densities, densities_of, Difference};
use super::limits::Subtraction;
use super::point::FksProcess;
use super::point_tests::{borns, Left};
use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::nlo::integrand::observable::{Observable, ObservableError, OutgoingLegs, RunCardCuts};
use crate::nlo::integrand::tests::Sweep;
use crate::nlo::integrand::Estimate;
use crate::nlo::subtraction::Legs;
use crate::pdf::PdfMember;
use crate::phasespace::GEV2_TO_PB;
use crate::proton::ProtonBeams;
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, VegasConfig};

const SCALE: f64 = 91.188;

fn model() -> EvaluatedModel {
    EvaluatedModel::from_model(sm_model(SMRestrict::Default))
}

/// Those of `wanted` among the Borns of `p p → e⁺e⁻ j j`, with the sectors they have there.
fn of_two_jets(wanted: &[Legs], evaluated: &EvaluatedModel) -> FksProcess {
    let orders = BTreeMap::from([("QCD".into(), 2), ("QED".into(), 2)]);
    let all = borns(2);
    let found = FksProcess::of_borns(&all, &|b| wanted.contains(b), &orders, evaluated, &Left);
    let found = found.unwrap();
    assert_eq!(found.borns().len(), wanted.len());
    found
}

/// Jets of `ptj = 30`.
fn card() -> RunCard {
    RunCard::parse(
        "6500 = ebeam1\n6500 = ebeam2\n30 = ptj\n4.5 = etaj\n0 = ptl\n-1 = etal\n0 = drll\n\
         0 = drjl\n0 = draj\n60 = mmll\n120 = mmllmax\n0 = drjj\n-1 = jetalgo\n\
         0.4 = jetradius\n",
    )
    .unwrap()
}

/// With as many jets as the Born has partons, and `more`.
fn integrand<'a>(
    process: &'a FksProcess,
    pdf: &'a PdfMember,
    alpha_s: f64,
    settings: Settings,
    more: usize,
) -> FksIntegrand<'a> {
    let card = card();
    let evaluated = process.evaluated();
    let cuts = |legs: &Legs| -> Result<Arc<dyn Observable>, ObservableError> {
        let jets = OutgoingLegs::of(legs, evaluated)?.partons.len() + more;
        let cuts = RunCardCuts::compile(&card, legs, jets, evaluated)?;
        Ok(Arc::new(cuts))
    };
    FksIntegrand::with_cuts(
        process,
        Beams::Protons {
            beams: ProtonBeams::equal(13000.0),
            densities: pdf,
        },
        Arc::new(ConstantScales::new(Scales {
            mu_r: SCALE,
            mu_f: SCALE,
        })),
        Arc::new(move |_| alpha_s),
        Settings {
            jet_pt: 30.0,
            ..settings
        },
        &cuts,
    )
    .unwrap()
}

/// Averaged over the sector that is picked, a point is the sum over the sectors, with the
/// shares that a run starts from and with those it has learnt.
///
/// Catches a share that is not the probability of its sector, a sector never picked, and
/// one in the terms of the Born. Says nothing about what a sector gives.
#[test]
fn picking_a_sector_of_two_jets_is_an_unbiased_sum() {
    let evaluated = model();
    let process = of_two_jets(
        &[
            Legs::new(&[2, 21], &[2, 21, 11, -11]),
            Legs::new(&[21, 21], &[2, -2, 11, -11]),
            Legs::new(&[2, -2], &[21, 21, 11, -11]),
            Legs::new(&[2, 2], &[2, 2, 11, -11]),
        ]
        .map(|wanted| listed(&wanted)),
        &evaluated,
    );
    let pdf = densities();
    let at = |sectors| {
        let settings = Settings {
            sectors,
            ..Settings::default()
        };
        integrand(&process, &pdf, 0.118, settings, 0)
    };
    let mut summed = at(SectorChoice::Sum);
    let mut trained = at(SectorChoice::Draw);
    trained.train(
        Survey {
            points: 300,
            rounds: 2,
            one_loop_points: 0,
        },
        1,
    );
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let (mut nonzero, mut uneven) = (0, 0.0_f64);
    for drawn in [&at(SectorChoice::Draw), &trained] {
        // The maps of the Born have learnt shares too.
        summed.restore(&drawn.trained()).unwrap();
        for channel in 0..summed.channels().len() {
            let shares = &drawn.sector_shares[summed.channels()[channel].born];
            assert!((shares.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            uneven = uneven.max(shares[0] * shares.len() as f64);
            let ndim = summed.born_ndim(&summed.channels()[channel]) + 4;
            for _ in 0..20 {
                let mut u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
                let value = |integrand: &FksIntegrand, u: &[f64]| -> [f64; 2] {
                    let all = integrand.weighted(channel, u);
                    let sum = all.iter().map(|w| w.weight).sum();
                    [sum, all.iter().map(|w| w.weight.abs()).sum()]
                };
                let [want, size] = value(&summed, &u);
                let mut below = 0.0;
                let mut picked = 0.0;
                for share in shares {
                    u[ndim - 1] = below + 0.5 * share;
                    below += share;
                    picked += share * value(drawn, &u)[0];
                }
                assert!((picked - want).abs() <= 1e-10 * size, "{picked}, {want}");
                nonzero += usize::from(want != 0.0);
            }
        }
    }
    println!("{nonzero} points, a share up to {uneven:.2} of the even one");
    assert!(nonzero > 500, "{nonzero}");
    assert!(uneven > 1.1);
}

/// `legs` in the order that [`borns`] lists them in.
fn listed(legs: &Legs) -> Legs {
    let key = |legs: &Legs| {
        let mut outgoing = legs.pdg()[2..].to_vec();
        outgoing.sort_unstable();
        (legs.pdg()[..2].to_vec(), outgoing)
    };
    let all = borns(2);
    let found = all.iter().find(|b| key(b) == key(legs));
    found.unwrap_or_else(|| panic!("no Born {legs}")).clone()
}

fn number(name: &str, or: f64) -> f64 {
    std::env::var(name).map_or(or, |v| v.parse().unwrap())
}

/// Seeds, points and iterations of a run.
type Statistics = (u64, usize, usize);

fn runs(
    process: &FksProcess,
    (pdf, alpha_s): (&PdfMember, f64),
    settings: Settings,
    more: usize,
    (seeds, neval, niter): Statistics,
) -> Vec<FksCrossSection> {
    (1..=seeds)
        .map(|seed| {
            let start = std::time::Instant::now();
            let mut integrand = integrand(process, pdf, alpha_s, settings, more);
            let survey = Survey {
                points: 2000,
                rounds: 3,
                one_loop_points: 0,
            };
            integrand.train(survey, seed);
            let budget = Budget::Fixed { neval, niter };
            let run = integrand.integrate(budget, seed, &StopSignal::default());
            println!(
                "  seed {seed}: LO {:.4} ± {:.4}, NLO {:.4} ± {:.4}, {} points, {:.0} s",
                run.lo.value,
                run.lo.error,
                run.nlo.value,
                run.nlo.error,
                run.report.points,
                start.elapsed().as_secs_f64()
            );
            run
        })
        .collect()
}

fn sweep(runs: &[FksCrossSection], of: impl Fn(&FksCrossSection) -> Estimate) -> Sweep {
    Sweep::of(&runs.iter().map(of).collect::<Vec<_>>())
}

/// Subtraction parameters to compare with the defaults: those of the same test with one
/// jet, which move every counter-event, and then one at a time.
const OTHERS: [(&str, Subtraction); 5] = {
    const DEFAULT: Subtraction = Subtraction {
        xi_cut: 0.5,
        delta_initial: 1.0,
        delta_final: 1.0,
        soft_range: 0.5,
        collinear_range: 1.0,
    };
    [
        (
            "wide",
            Subtraction {
                xi_cut: 1.0,
                delta_initial: 2.0,
                delta_final: 1.6,
                ..DEFAULT
            },
        ),
        (
            "narrow",
            Subtraction {
                xi_cut: 0.2,
                delta_initial: 0.3,
                delta_final: 0.5,
                soft_range: 0.3,
                collinear_range: 0.6,
            },
        ),
        (
            "xi_cut",
            Subtraction {
                xi_cut: 0.1,
                ..DEFAULT
            },
        ),
        (
            "delta_initial",
            Subtraction {
                delta_initial: 0.2,
                ..DEFAULT
            },
        ),
        (
            "delta_final",
            Subtraction {
                delta_final: 0.2,
                ..DEFAULT
            },
        ),
    ]
};

/// The integral of the cross section at each of [`OTHERS`] minus the one at the defaults,
/// point by point, so that the events drop out with their variance; pb.
fn differences(
    process: &FksProcess,
    others: &[(&'static str, Subtraction)],
    first: u64,
    (seeds, neval, niter): Statistics,
) -> Vec<(&'static str, Sweep)> {
    let pdf = densities();
    assert_eq!(Subtraction::default().xi_cut, 0.5);
    let at = |subtraction| {
        let settings = Settings {
            subtraction,
            ..Settings::default()
        };
        integrand(process, &pdf, 0.118, settings, 0)
    };
    let mut default = at(Subtraction::default());
    let survey = Survey {
        points: 2000,
        rounds: 3,
        one_loop_points: 0,
    };
    default.train(survey, 1);
    let of = |(name, subtraction): (&'static str, Subtraction)| {
        let mut changed = at(subtraction);
        // The same points.
        changed.restore(&default.trained()).unwrap();
        let difference = Difference(&changed, &default);
        let n = default.channel_count();
        let seeds: Vec<Estimate> = (first..first + seeds)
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
                let estimate = Estimate {
                    value: total.integral * GEV2_TO_PB,
                    error: total.std_dev * GEV2_TO_PB,
                };
                println!(
                    "  seed {seed}: {:.4} ± {:.4}",
                    estimate.value, estimate.error
                );
                estimate
            })
            .collect();
        let sweep = Sweep::of(&seeds);
        println!(
            "{name}: {:.4} ± {:.4} pb, χ²/dof {:.2}",
            sweep.mean,
            sweep.quoted,
            sweep.chi2_per_dof()
        );
        (name, sweep)
    };
    others.iter().copied().map(of).collect()
}

/// Without the one-loop amplitude, the cross section of `u g → e⁺e⁻ u g` and the radiation
/// off it does not depend on `ξ_cut`, `δ_I`, `δ_O` and the ranges of the counter-events.
///
/// The counter-events come with the Jacobians of the maps and the probability of the
/// sector, the integrated terms with neither, so this catches an error of either, and a
/// wrong integrated term. Blind to the events where there is no counter-event.
#[test]
#[ignore = "minutes of statistics"]
fn two_jets_do_not_depend_on_the_subtraction() {
    let evaluated = model();
    let born = listed(&Legs::new(&[2, 21], &[2, 21, 11, -11]));
    let process = of_two_jets(&[born], &evaluated);
    for (name, sweep) in differences(&process, &OTHERS[..2], 1, (3, 200_000, 8)) {
        assert!(sweep.quoted < 0.12, "{name}: {}", sweep.quoted);
        assert!(sweep.pull(0.0).abs() < 4.0, "{name}: {}", sweep.pull(0.0));
    }
}

/// Prints [`differences`] of one Born, `ORDER=gu` for the other order of the beams.
#[test]
#[ignore = "prints a measurement of minutes"]
fn survey_of_the_differences() {
    let evaluated = model();
    let incoming = match std::env::var("ORDER").as_deref() {
        Ok("gu") => [21, 2],
        _ => [2, 21],
    };
    let process = of_two_jets(
        &[listed(&Legs::new(&incoming, &[2, 21, 11, -11]))],
        &evaluated,
    );
    let statistics = (
        number("SEEDS", 1.0) as u64,
        number("NEVAL", 200_000.0) as usize,
        number("NITER", 8.0) as usize,
    );
    let only = std::env::var("ONLY").ok();
    let others: Vec<_> = OTHERS
        .into_iter()
        .filter(|(name, _)| only.as_deref().is_none_or(|only| only == *name))
        .collect();
    differences(&process, &others, number("FIRST", 1.0) as u64, statistics);
}

/// An integrand that keeps its largest value, and counts those beyond [`LARGE`] pb.
struct Watched<'a, 'b> {
    integrand: &'b FksIntegrand<'a>,
    /// The bits of the largest modulus, whose order is that of the numbers.
    largest: AtomicU64,
    large: AtomicU64,
}

const LARGE: f64 = 1e4;

impl ChannelIntegrand for Watched<'_, '_> {
    fn channel_count(&self) -> usize {
        self.integrand.channel_count()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.integrand.channel_grid_ndim(channel)
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.integrand.coordinate_roles(channel)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.integrand.value_in_channel(channel, u)
    }

    fn share_count(&self) -> usize {
        self.integrand.share_count()
    }

    fn share_window(&self, channel: usize) -> Range<usize> {
        self.integrand.share_window(channel)
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let value = (self.integrand).value_in_channel_shared(channel, u, shares);
        let size = value.abs() * GEV2_TO_PB;
        self.largest.fetch_max(size.to_bits(), Ordering::Relaxed);
        self.large
            .fetch_add(u64::from(size > LARGE), Ordering::Relaxed);
        value
    }
}

/// Prints the cross section without the one-loop amplitude, part by part, for settings of
/// the subtraction.
#[test]
#[ignore = "prints a measurement of many minutes"]
fn survey_of_the_subtraction() {
    let evaluated = model();
    let wanted = [Legs::new(&[2, 21], &[2, 21, 11, -11])].map(|legs| listed(&legs));
    let process = of_two_jets(&wanted, &evaluated);
    let setting = |xi_cut, delta_initial, delta_final, soft_range, collinear_range| Subtraction {
        xi_cut,
        delta_initial,
        delta_final,
        soft_range,
        collinear_range,
    };
    let all = [
        ("default", Subtraction::default(), SectorChoice::Draw),
        ("wide", setting(1.0, 2.0, 1.6, 0.5, 1.0), SectorChoice::Draw),
        (
            "narrow",
            setting(0.2, 0.3, 0.5, 0.3, 0.6),
            SectorChoice::Draw,
        ),
        ("summed", Subtraction::default(), SectorChoice::Sum),
    ];
    let statistics = (
        number("SEEDS", 1.0) as u64,
        number("NEVAL", 200_000.0) as usize,
        number("NITER", 8.0) as usize,
    );
    let only = std::env::var("ONLY").ok();
    for (name, subtraction, sectors) in all {
        if only.as_deref().is_some_and(|only| only != name) {
            continue;
        }
        println!("{name}: {subtraction:?}");
        let settings = Settings {
            subtraction,
            sectors,
            ..Settings::default()
        };
        let pdf = densities();
        let (seeds, neval, niter) = statistics;
        // The Born, the correction, and the parts of it.
        let mut shares: [Vec<Estimate>; 6] = Default::default();
        for seed in 1..=seeds {
            let mut integrand = integrand(&process, &pdf, 0.118, settings, 0);
            let survey = Survey {
                points: 2000,
                rounds: 3,
                one_loop_points: 0,
            };
            integrand.train(survey, seed);
            let watched = Watched {
                integrand: &integrand,
                largest: AtomicU64::new(0),
                large: AtomicU64::new(0),
            };
            let n = integrand.channel_count();
            let report = integrate_channels(
                &watched,
                &vec![1.0 / n as f64; n],
                &VegasConfig::new(VEGAS_ALPHA_MAPPED),
                IterationCombination::default(),
                Budget::Fixed { neval, niter },
                BlockAllocation::Neyman,
                seed,
                &StopSignal::default(),
            )
            .2;
            for (all, share) in shares.iter_mut().zip(&report.shares) {
                all.push(Estimate {
                    value: share.integral * GEV2_TO_PB,
                    error: share.std_dev * GEV2_TO_PB,
                });
            }
            println!(
                "  seed {seed}: correction {:.4} ± {:.4}, {} points in {n} channels, largest \
                 {:.2e} pb, {} beyond {LARGE:.0e}",
                shares[1].last().unwrap().value,
                shares[1].last().unwrap().error,
                report.points,
                f64::from_bits(watched.largest.into_inner()),
                watched.large.into_inner()
            );
        }
        let names = [
            "LO",
            "correction",
            "virtual",
            "integrated",
            "real",
            "remnants",
        ];
        for (what, all) in names.iter().zip(&shares) {
            let sweep = Sweep::of(all);
            println!(
                "{name} {what}: {:.4} ± {:.4}, χ²/dof {:.2}",
                sweep.mean,
                sweep.quoted,
                sweep.chi2_per_dof()
            );
        }
    }
}

/// The line of a process whose beams hold gluons and `u` alone.
const GLUON_AND_UP: &str = "define p = g u\ngenerate p p > e+ e- j j";

/// `σ_LO(p p → e⁺e⁻ j j j)` of [`GLUON_AND_UP`]'s beams, pb, with its error: `vibegraph
/// integrate` of the process with one `j` more, with these densities and this `α_s`, and
/// partons that `drjj = 0.4` separates in place of jets. Mean of five seeds.
const THREE_JETS: (f64, f64) = (21.246, 0.076);
const ALPHA_S: f64 = 0.1123;

/// The radiation that is a jet of its own, off all Borns, is the leading order of the
/// process with that jet. Every Born fails these cuts, so there are events only, over the
/// whole range of the radiation variables.
///
/// Catches a wrong Jacobian, a range that is cut short, a sector missing or drawn with the
/// wrong probability, and a Born that the draw leaves out because it has no hard jets
/// itself. Blind to soft and collinear radiation, and to the counter-events.
#[test]
#[ignore = "minutes of statistics"]
fn radiation_that_is_a_jet_is_the_leading_order_of_three_jets() {
    let sum = sweep(&one_more_jet(1, ALPHA_S, (3, 500_000, 8)).1, |r| r.nlo);
    let (want, error) = THREE_JETS;
    println!("{:.3} ± {:.3}, for {want} ± {error}", sum.mean, sum.quoted);
    assert!(sum.quoted < 0.01 * want);
    assert!((sum.mean - want).abs() < 4.0 * sum.quoted.hypot(error));
}

/// The legs of the Borns, and the runs with this many jets more than they have partons.
fn one_more_jet(
    more: usize,
    alpha_s: f64,
    statistics: Statistics,
) -> (Vec<Legs>, Vec<FksCrossSection>) {
    let evaluated = model();
    let card = parse_proc_card(GLUON_AND_UP, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, evaluated.model()).unwrap();
    let process = FksProcess::folded(&sets, &evaluated, &Left).unwrap();
    let pdf = densities_of(&[2, 21]);
    let runs = runs(
        &process,
        (&pdf, alpha_s),
        Settings::default(),
        more,
        statistics,
    );
    (
        process.borns().iter().map(|b| b.legs().clone()).collect(),
        runs,
    )
}

/// Prints [`one_more_jet`] Born by Born; with `MORE=0` the leading order of the Borns.
#[test]
#[ignore = "prints a measurement of many minutes"]
fn survey_of_one_more_jet() {
    let statistics = (
        number("SEEDS", 1.0) as u64,
        number("NEVAL", 200_000.0) as usize,
        number("NITER", 8.0) as usize,
    );
    let (borns, runs) = one_more_jet(number("MORE", 1.0) as usize, ALPHA_S, statistics);
    for (n, legs) in borns.iter().enumerate() {
        let sum = sweep(&runs, |r| r.borns[n].nlo);
        println!("{legs}: {:.4} ± {:.4}", sum.mean, sum.quoted);
    }
    for (what, sum) in [
        ("LO", sweep(&runs, |r| r.lo)),
        ("all", sweep(&runs, |r| r.nlo)),
    ] {
        println!(
            "{what}: {:.4} ± {:.4}, χ²/dof {:.2}",
            sum.mean,
            sum.quoted,
            sum.chi2_per_dof()
        );
    }
}

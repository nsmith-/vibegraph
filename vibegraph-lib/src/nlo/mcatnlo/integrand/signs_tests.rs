//! What folding, a sum over the emitting legs and a Born-level start do to the negative
//! weight of a whole run, and what each costs. Measurements, with made-up densities: the
//! ratios between rows mean something, a row alone does not.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::MatchedIntegrand;
use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
use crate::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::nlo::events::EventIntegrand;
use crate::nlo::fks::integrand::Survey;
use crate::nlo::fks::jet_tests::densities;
use crate::nlo::fks::point_tests::Left;
use crate::nlo::fxfx::sample::Multiplicities;
use crate::nlo::integrand::tests::Sweep;
use crate::nlo::integrand::Estimate;
use crate::nlo::mcatnlo::run_card::matched_processes;
use crate::phasespace::GEV2_TO_PB;
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, VegasConfig};

const MATCHED: &str = include_str!("../../../../../validation/nlo/dy13_4f_matched_run_card.dat");
const MERGED: &str = include_str!("../../../../../validation/nlo/dy13_4f_fxfx_run_card.dat");
const LINES: [&str; 3] = [
    "generate p p > e+ e- [QCD] @0\n",
    "add process p p > e+ e- j [QCD] @1\n",
    "add process p p > e+ e- j j [QCD] @2\n",
];

/// The lines that a row adds to the run card.
type Row = &'static str;

const PLAIN: Row = "";
const FOLDED: Row = "2, 2, 1 = folding\n";
const MORE_FOLDED: Row = "4, 4, 1 = folding\n";
const BORN: Row = "born = s_event_start\n";
const FOLDED_BORN: Row = "2, 2, 1 = folding\nborn = s_event_start\n";
const LEGS: Row = "True = folding_over_legs\n";
const FOLDED_LEGS: Row = "2, 2, 1 = folding\nTrue = folding_over_legs\n";

/// The modulus of each part as a share, and the time all evaluations took.
struct Signs<'a, 'b> {
    of: &'a Multiplicities<MatchedIntegrand<'b>>,
    parts: Vec<Range<usize>>,
    nanoseconds: AtomicU64,
    points: AtomicU64,
}

impl ChannelIntegrand for Signs<'_, '_> {
    fn channel_count(&self) -> usize {
        self.of.channel_count()
    }
    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.of.channel_grid_ndim(channel)
    }
    fn scale_draw_ndim(&self) -> usize {
        self.of.scale_draw_ndim()
    }
    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.of.coordinate_roles(channel)
    }
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.of.value_in_channel(channel, u)
    }
    fn share_count(&self) -> usize {
        self.parts.len()
    }
    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let start = Instant::now();
        let value = self.value_in_channel(channel, u);
        let took = start.elapsed().as_nanos() as u64;
        self.nanoseconds.fetch_add(took, Ordering::Relaxed);
        self.points.fetch_add(1, Ordering::Relaxed);
        let part = self.parts.iter().position(|part| part.contains(&channel));
        shares[part.unwrap()] += value.abs();
        value
    }
}

/// A line for each part of each option: `σ` in pb over the seeds, the modulus and its
/// negative fraction; and for each option the cost factor `(1 − 2f)⁻²`, the time of a point
/// and their product, relative to the first.
fn table(jets: usize, card: &str, options: &[Row], neval: usize, seeds: Range<u64>) {
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let lines = format!("import model sm\n{}", LINES[..=jets].concat());
    let parsed = parse_proc_card(&lines, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&parsed, &model).unwrap();
    let pdf = densities();
    let mut of_first = None;
    for more in options {
        let card = RunCard::parse(&format!("{card}\n{more}")).unwrap();
        let processes = matched_processes(&sets, &evaluated, &Left, &card).unwrap();
        let coupling = AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
        let mut run = Multiplicities::from_run_card(&processes, &pdf, coupling, &card).unwrap();
        for member in run.members_mut() {
            // A Born with two jets is one of many, and ten times as slow.
            let (points, rounds) = if jets == 2 { (300, 3) } else { (2000, 5) };
            let survey = Survey {
                points,
                rounds,
                one_loop_points: 0,
            };
            member.train(survey, 1);
        }
        let what = more.trim().replace('\n', ", ");
        let mut parts = Vec::new();
        for part in run.parts() {
            let first = parts.last().map_or(0, |before: &Range<usize>| before.end);
            parts.push(first..first + part.channels);
        }
        let mut signs = Signs {
            of: &run,
            parts,
            nanoseconds: 0.into(),
            points: 0.into(),
        };
        let runs: Vec<(Vec<Estimate>, Vec<f64>)> = (seeds.clone())
            .map(|seed| {
                let (channels, _, report) = integrate_channels(
                    &signs,
                    &run.channel_weights(),
                    &VegasConfig::new(VEGAS_ALPHA_MAPPED),
                    IterationCombination::default(),
                    Budget::Fixed { neval, niter: 5 },
                    BlockAllocation::Neyman,
                    seed,
                    &StopSignal::default(),
                );
                let of_part = |part: &Range<usize>| {
                    Estimate::sum(channels[part.clone()].iter().map(|c| Estimate {
                        value: c.result.integral * GEV2_TO_PB,
                        error: c.result.std_dev * GEV2_TO_PB,
                    }))
                };
                let moduli = report.shares.iter().map(|s| s.integral * GEV2_TO_PB);
                (signs.parts.iter().map(of_part).collect(), moduli.collect())
            })
            .collect();
        let (mut sigma, mut size) = (0.0, 0.0);
        for k in 0..signs.parts.len() {
            let sweep = Sweep::of(&runs.iter().map(|r| r.0[k]).collect::<Vec<_>>());
            let modulus = runs.iter().map(|r| r.1[k]).sum::<f64>() / runs.len() as f64;
            println!(
                "{jets} | {what} | {}{} | {:.1} ± {:.1} | {:.2} | {modulus:.1} | {:.2}%",
                ["S", "H"][k % 2],
                k / 2,
                sweep.mean,
                sweep.quoted,
                sweep.chi2_per_dof(),
                50.0 * (1.0 - sweep.mean / modulus)
            );
            sigma += sweep.mean;
            size += modulus;
        }
        let points = *signs.points.get_mut() as f64;
        let time = *signs.nanoseconds.get_mut() as f64 / points / 1e3;
        let factor = (size / sigma).powi(2);
        let (first_time, first_factor) = *of_first.get_or_insert((time, factor));
        println!(
            "{jets} | {what} | all | {sigma:.1} | | {size:.1} | {:.2}% | cost factor \
             {factor:.3} | {time:.0} µs, {:.2} | product {:.2}",
            50.0 * (1.0 - sigma / size),
            time / first_time,
            time / first_time * factor / first_factor
        );
    }
}

#[test]
#[ignore = "minutes of statistics"]
fn negative_weight_matched() {
    let options = [PLAIN, FOLDED, LEGS, FOLDED_LEGS, BORN, FOLDED_BORN];
    table(0, MATCHED, &options, 60_000, 1..6);
}

#[test]
#[ignore = "minutes of statistics"]
fn negative_weight_merged() {
    let options = [
        PLAIN,
        FOLDED,
        MORE_FOLDED,
        LEGS,
        FOLDED_LEGS,
        BORN,
        FOLDED_BORN,
    ];
    table(1, MERGED, &options, 20_000, 1..4);
}

#[test]
#[ignore = "minutes of statistics"]
fn negative_weight_merged_with_two_jets() {
    let options = [PLAIN, FOLDED, FOLDED_LEGS, BORN];
    table(2, MERGED, &options, 20_000, 1..2);
}

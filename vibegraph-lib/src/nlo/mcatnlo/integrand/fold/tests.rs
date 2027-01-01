//! Oracles for folded S events.
//!
//! * **At a point**: the folded weight against the mean of the single points of an
//!   integrand without folding, laid out here by hand.
//! * **The integral** of S and of H, folded against not, with the modulus that folding
//!   lowers.
//! * **What the shower is told**: the starting scale at a fixed Born, folded against not.
//!
//! The densities are made up, so no number here is one of a real process.

use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::super::{MatchedSettings, POINT_OF_START, SECTOR_OF_START, START};
use super::*;
use crate::budget::Budget;
use crate::nlo::events::{EventIntegrand, LABEL_DRAWS};
use crate::nlo::fks::jet_tests;
use crate::nlo::fks::point::FksProcess;
use crate::nlo::integrand::proton::tests::toy_pdf;
use crate::nlo::integrand::tests::Sweep;
use crate::nlo::integrand::Estimate;
use crate::nlo::mcatnlo::integrand_tests::{
    fixed_order, integrate, process, settings, with_loops, Moving, Run,
};
use crate::nlo::subtraction::Legs;
use crate::pdf::PdfMember;
use crate::unweight::ChannelIntegrand;

fn folded<'a>(
    process: &'a FksProcess,
    pdf: &'a PdfMember,
    ptj: f64,
    folding: Folding,
) -> MatchedIntegrand<'a> {
    let fks = fixed_order(process, pdf, Arc::new(Moving), ptj);
    let settings = MatchedSettings {
        folding,
        ..settings()
    };
    MatchedIntegrand::new(fks, settings).unwrap()
}

impl MatchedIntegrand<'_> {
    /// Of one radiation point, whatever the folding.
    fn weights_with(&self, channel: usize, u: &[f64], one_loop: OneLoop) -> MatchedWeights {
        let (kind, channel) = self.channel(channel);
        let scratch = &mut Scratch::default();
        let drawn = self.fks.draw_born(channel, u);
        let same = &mut SameBorn::default();
        self.evaluate(kind, channel, u, &drawn, one_loop, same, scratch, true)
    }
}

/// Lepton pairs without a jet and with one.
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

/// The points that a fold averages, by hand: every combination of strata, at the same
/// place in each.
fn points(u: &[f64], [xi, y, phi]: [usize; 3]) -> Vec<Vec<f64>> {
    let first = u.len() - 5;
    let mut points = Vec::new();
    for k in 0..phi {
        for j in 0..y {
            for i in 0..xi {
                let mut at = u.to_vec();
                for (at, (stratum, n)) in at[first..].iter_mut().zip([(i, xi), (j, y), (k, phi)]) {
                    *at = (stratum as f64 + *at) / n as f64;
                }
                points.push(at);
            }
        }
    }
    points
}

/// At each point of the hypercube the value of a folded S event is, for each flavour copy,
/// the mean of the weights of single points that an integrand without folding has there;
/// the scale of its event is that of one of them, drawn by the modulus. An H event is that
/// without folding, to the bit, and so is everything with one fold of each variable.
///
/// Catches a stratum left out or used twice, a variable whose number of strata is not
/// divided by, terms of the Born counted once or kept from another Born, H events folded.
/// Blind to an error in the weight of a single point, and to how good the points are.
#[test]
fn a_folded_weight_is_the_mean_of_single_points() {
    let pdf = toy_pdf(0.8);
    for (process, ptj) in &processes() {
        let of = |folding| folded(process, &pdf, *ptj, folding);
        compare_points(&of, OneLoop::Evaluated, 600);
    }
}

/// The same where not every point evaluates the one-loop amplitude: with its stand-in at
/// all points, with the amplitude at all, and as the integral mixes them, where one draw
/// decides for all points of a fold.
///
/// Catches a decision of their own for the points of a fold, which would evaluate the
/// amplitude for one and weight it for all.
#[test]
fn the_points_of_a_fold_share_one_evaluation_of_the_one_loop_amplitude() {
    let (sets, evaluated, provider) = jet_tests::process("p p > e+ e- j");
    let process = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
    let pdf = jet_tests::densities();
    let of = |folding| MatchedIntegrand {
        folding,
        ..with_loops(&process, &pdf, 0.3)
    };
    for one_loop in [OneLoop::StandIn, OneLoop::Evaluated, OneLoop::Sampled] {
        compare_points(&of, one_loop, 400);
    }
}

fn compare_points<'a>(
    of: &dyn Fn(Folding) -> MatchedIntegrand<'a>,
    one_loop: OneLoop,
    points_each: usize,
) {
    let size = |weights: &[f64]| weights.iter().map(|w| w.abs()).sum::<f64>();
    let single = of(Folding::default());
    let n = single.channel_count();
    let share = single.fks.settings().virtual_share;
    let mut mixed = 0;
    let mut rng = ChaCha8Rng::seed_from_u64(17);
    for folds in [[1, 1, 1], [2, 1, 1], [1, 4, 1], [1, 1, 2], [4, 2, 2]] {
        let integrand = of(Folding::from(folds));
        let (mut nonzero, mut sampled) = ([0; 2], 0);
        for _ in 0..points_each {
            let channel = rng.random_range(0..n);
            let ndim = single.channel_grid_ndim(channel);
            let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            let labels: [f64; LABEL_DRAWS] = std::array::from_fn(|_| rng.random());
            let (kind, got, copies) = integrand.of_point(channel, &u, one_loop);
            let weights = got.picked_from(kind, copies);
            nonzero[kind as usize] += usize::from(size(&weights) > 0.0);

            if kind == EventKind::H || folds == [1, 1, 1] {
                let (_, want, _) = single.of_point(channel, &u, one_loop);
                assert_eq!(weights, want.picked_from(kind, copies));
                assert_eq!(got.modulus(kind, copies), want.modulus(kind, copies));
                assert_eq!(got.leading_order(), want.leading_order());
                if size(&weights) > 0.0 {
                    let event = |of: &MatchedIntegrand| of.candidate(channel, &u, &labels);
                    assert_eq!(event(&integrand).unwrap(), event(&single).unwrap());
                }
                continue;
            }

            let at = points(&u, folds);
            // For each copy the mean, and how large its terms are.
            let by_hand = |one_loop: OneLoop| {
                let of_points: Vec<_> = (at.iter())
                    .map(|at| single.weights_with(channel, at, one_loop))
                    .collect();
                let mut sums = vec![0.0; copies];
                let mut scale = 0.0;
                for point in &of_points {
                    for (copy, sum) in sums.iter_mut().enumerate() {
                        let born = point.born.get(copy).copied().unwrap_or(0.0);
                        let of_sectors = point.sectors.iter().map(|s| s.weights[copy]);
                        let (all, moduli) =
                            of_sectors.fold((born, born.abs()), |(a, m), w| (a + w, m + w.abs()));
                        *sum += all / at.len() as f64;
                        scale += moduli / at.len() as f64;
                    }
                }
                (sums, scale, of_points)
            };
            let close = |got: f64, want: f64, scale: f64| {
                assert!((got - want).abs() <= 1e-12 * scale, "{got:e}, {want:e}");
            };
            let (evaluated, scale, of_points) = by_hand(OneLoop::Evaluated);
            let (near, _, _) = by_hand(OneLoop::StandIn);
            // Where the integral evaluates the amplitude, it counts for the points that
            // do not.
            let by = match (one_loop, &got.points[0].1.sampled) {
                (OneLoop::Evaluated, _) => 1.0,
                (OneLoop::Sampled, Some(_)) => 1.0 / share,
                _ => 0.0,
            };
            sampled += usize::from(by > 1.0);
            let mix = |near: f64, evaluated: f64| near + by * (evaluated - near);
            for (got, (near, evaluated)) in weights.iter().zip(near.iter().zip(&evaluated)) {
                close(*got, mix(*near, *evaluated), scale * by.max(1.0));
            }
            let modulus = mix(size(&near), size(&evaluated));
            close(got.modulus(kind, copies), modulus, scale * by.max(1.0));
            let lo = of_points.iter().map(|p| p.leading_order.all).sum::<f64>();
            let lo = lo / at.len() as f64;
            close(got.leading_order().all, lo, lo);

            if size(&evaluated) == 0.0 {
                continue;
            }
            let event = integrand.candidate(channel, &u, &labels).unwrap();
            let picked = signed_pick(&evaluated, u[ndim]).unwrap();
            let of_copy: Vec<f64> = (of_points.iter())
                .map(|p| p.of_copies(&p.born, copies)[picked.index])
                .collect();
            let signs = |sign: f64| of_copy.iter().any(|w| sign * w > 0.0);
            mixed += usize::from(signs(1.0) && signs(-1.0));
            close(event.value, picked.value, scale);
            let of_scale = &of_points[signed_pick(&of_copy, labels[POINT_OF_START]).unwrap().index];
            let want = match of_scale.sector_of_scale(picked.index, labels[SECTOR_OF_START]) {
                Some(sector) => sector.shower.written(kind, labels[START]),
                None => of_scale.sectors[0].shower.written_for_born(labels[START]),
            };
            assert_eq!(event.scale, want);
        }
        println!("{one_loop:?} {folds:?}: {nonzero:?} S and H, {sampled} sampled");
        assert!(nonzero.iter().all(|&n| n > points_each / 10));
        assert!(one_loop != OneLoop::Sampled || sampled > points_each / 50 || folds == [1, 1, 1]);
    }
    println!("{mixed} averages over both signs");
    assert!(mixed > points_each / 15);
}

/// Averaged over the legs that emit as well, the weight is the mean over one point for
/// each of them, and the fold of each of them.
///
/// Catches a leg left out or counted twice. Blind to the same as the test of one leg.
#[test]
fn every_mother_is_averaged_over() {
    let pdf = toy_pdf(0.8);
    for (jets, (process, ptj)) in processes().iter().enumerate() {
        let drawn = folded(process, &pdf, *ptj, Folding::new(2, 1, 1));
        let summed = folded(
            process,
            &pdf,
            *ptj,
            Folding {
                every_mother: true,
                ..Folding::new(2, 1, 1)
            },
        );
        let n = drawn.channel_count() / 2;
        let mothers = 2 + jets;
        let mut rng = ChaCha8Rng::seed_from_u64(19);
        let mut nonzero = 0;
        for k in 0..600 {
            let channel = k % n;
            let ndim = drawn.channel_grid_ndim(channel);
            let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            let got = summed.value_in_channel(channel, &u);
            let mut size = 0.0;
            let mut want = 0.0;
            for mother in 0..mothers {
                u[ndim - 1] = (mother as f64 + rng.random::<f64>()) / mothers as f64;
                want += drawn.value_in_channel(channel, &u) / mothers as f64;
                for (_, point) in drawn.folded_weights(channel, &u).points {
                    let of_sectors = point.sectors.iter().flat_map(|s| &s.weights);
                    size += point
                        .born
                        .iter()
                        .chain(of_sectors)
                        .map(|w| w.abs())
                        .sum::<f64>();
                }
            }
            assert!((got - want).abs() <= 1e-12 * size, "{got:e}, {want:e}");
            nonzero += usize::from(got != 0.0);
        }
        assert!(nonzero > 100);
    }
}

/// `σ` of S and of H by folding, each over the same seeds.
///
/// Catches what the sampling of a folded integrand misses, and a fold whose points do not
/// cover the range of a variable evenly. Blind to an error that the weight of a single
/// point has.
#[test]
fn folding_moves_the_modulus_and_no_cross_section() {
    compare(&[[1, 1, 1], [2, 2, 1], [4, 4, 1]], 0, (20_000, 6), 1..6);
}

/// The scale that an S event tells the shower, at fixed Borns: its distribution over the
/// radiation, each event with its sign, folded against not.
///
/// The average over radiation points keeps the integral over the radiation at every Born
/// and not this distribution: where points of both signs are averaged, the event has the
/// scale of one of them and the weight of all. A scale that depends on the Born alone has
/// the same distribution with both, here up to the noise of the sample.
///
/// Catches a fold that gives its events the scale of a fixed point. Blind to the scale of
/// a single point.
#[test]
fn folding_moves_the_starting_scale_at_a_fixed_born() {
    compare_scales(6, 6_000);
}

#[test]
#[ignore = "a minute of statistics"]
fn the_starting_scale_at_fixed_borns() {
    compare_scales(24, 100_000);
}

fn compare_scales(borns: usize, points_each: usize) {
    /// Of the logarithm of the scale, each a factor of √2.
    const BINS: usize = 24;
    let pdf = toy_pdf(0.8);
    for (jets, (process, ptj)) in processes().iter().enumerate() {
        let of = |folds: [usize; 3]| folded(process, &pdf, *ptj, Folding::from(folds));
        let settings = [[1, 1, 1], [1, 1, 1], [2, 2, 1], [4, 4, 1]].map(of);
        let mut rng = ChaCha8Rng::seed_from_u64(23);
        // Per Born, per setting: the distribution of the scale and of the one of the Born.
        let mut apart = [[0.0; 2]; 4];
        let mut total = 0.0;
        let mut means = [0.0; 4];
        let mut kept = 0;
        while kept < borns {
            let channel = rng.random_range(0..settings[0].channel_count() / 2);
            let ndim = settings[0].channel_grid_ndim(channel);
            let at_born: Vec<f64> = (0..ndim - 4).map(|_| rng.random()).collect();
            let point = |rng: &mut ChaCha8Rng| -> Vec<f64> {
                at_born
                    .iter()
                    .copied()
                    .chain((0..5).map(|_| rng.random()))
                    .collect()
            };
            if settings[0].value_in_channel(channel, &point(&mut rng)) == 0.0 {
                continue;
            }
            kept += 1;
            let of_settings: Vec<_> = (settings.iter())
                .map(|integrand| {
                    let mut bins = [[0.0; BINS]; 2];
                    let (mut sum, mut logs) = (0.0, 0.0);
                    for _ in 0..points_each {
                        let u = point(&mut rng);
                        let labels: [f64; LABEL_DRAWS] = std::array::from_fn(|_| rng.random());
                        let (kind, weights, copies) =
                            integrand.of_point(channel, &u, OneLoop::Evaluated);
                        let Some(pick) = signed_pick(&weights.picked_from(kind, copies), 0.5)
                        else {
                            continue;
                        };
                        let point = weights.point_of_scale(0, labels[POINT_OF_START]);
                        let draw = labels[START];
                        let scale = match point.sector_of_scale(0, labels[SECTOR_OF_START]) {
                            Some(sector) => sector.shower.written(kind, draw),
                            None => point.sectors[0].shower.written_for_born(draw),
                        };
                        let start = &point.sectors[0].shower.start;
                        for (bins, scale) in bins.iter_mut().zip([scale, start.range.draw(draw)]) {
                            let bin = (2.0 * scale.log2()).max(0.0) as usize;
                            bins[bin.min(BINS - 1)] += pick.value;
                        }
                        sum += pick.value;
                        logs += pick.value * scale.ln();
                    }
                    (bins.map(|bins| bins.map(|b| b / sum)), sum, logs / sum)
                })
                .collect();
            let weight = of_settings[0].1.abs();
            total += weight;
            for (k, (bins, _, mean)) in of_settings.iter().enumerate() {
                means[k] += weight * mean;
                for (apart, (bins, of_one)) in
                    apart[k].iter_mut().zip(bins.iter().zip(&of_settings[0].0))
                {
                    let moved = bins.iter().zip(of_one).map(|(a, b)| (a - b).abs());
                    *apart += weight * 0.5 * moved.sum::<f64>();
                }
            }
        }
        for (k, name) in ["1,1,1", "1,1,1 again", "2,2,1", "4,4,1"]
            .iter()
            .enumerate()
        {
            println!(
                "{jets} jets, {name}: {:.2}% of the events elsewhere, {:.2}% with a scale of the \
                 Born; the scale's geometric mean {:.2} GeV",
                100.0 * apart[k][0] / total,
                100.0 * apart[k][1] / total,
                (means[k] / total).exp()
            );
        }
        if jets == 1 {
            assert!(apart[3][0] > 2.0 * apart[1][0]);
        }
        assert!(apart[3][1] < 2.0 * apart[1][1]);
    }
}

/// The same with more statistics and foldings, and for a Born with a jet.
#[test]
#[ignore = "minutes of statistics"]
fn the_modulus_by_folding() {
    compare(&MANY, 0, (20_000, 6), 101..106);
}

#[test]
#[ignore = "minutes of statistics"]
fn the_modulus_by_folding_with_a_jet() {
    compare(&MANY, 1, (20_000, 6), 101..106);
}

const MANY: [[usize; 3]; 7] = [
    [1, 1, 1],
    [2, 1, 1],
    [1, 2, 1],
    [1, 1, 2],
    [2, 2, 1],
    [4, 4, 1],
    [8, 8, 1],
];

fn compare(
    foldings: &[[usize; 3]],
    jets: usize,
    (neval, niter): (usize, usize),
    seeds: std::ops::Range<u64>,
) {
    let pdf = toy_pdf(0.8);
    let process = process(jets as u32, &|born| {
        born.pdg()[..2].iter().all(|p| [2, -2, 21].contains(p))
    });
    let ptj = if jets == 0 { 0.0 } else { 20.0 };
    let mut of_one = None;
    for every_mother in [false, true] {
        for &folds in foldings {
            let folding = Folding {
                every_mother,
                ..Folding::from(folds)
            };
            let integrand = folded(&process, &pdf, ptj, folding);
            // Microseconds for a point of S and of H.
            let mut rng = ChaCha8Rng::seed_from_u64(29);
            let n = integrand.channel_count();
            let cost = [0, 1].map(|kind| {
                let points: Vec<(usize, Vec<f64>)> = (0..2000)
                    .map(|k| {
                        let channel = kind * n / 2 + k % (n / 2);
                        let ndim = integrand.channel_grid_ndim(channel);
                        (channel, (0..=ndim).map(|_| rng.random()).collect())
                    })
                    .collect();
                let start = std::time::Instant::now();
                let sum: f64 = (points.iter())
                    .map(|(channel, u)| integrand.value_in_channel(*channel, u))
                    .sum();
                std::hint::black_box(sum);
                1e6 * start.elapsed().as_secs_f64() / points.len() as f64
            });
            let runs: Vec<Run> = seeds
                .clone()
                .map(|seed| integrate(&integrand, Budget::Fixed { neval, niter }, seed))
                .collect();
            let part =
                |k: usize| Sweep::of(&runs.iter().map(|r| r.parts[k]).collect::<Vec<Estimate>>());
            let modulus =
                |k: usize| runs.iter().map(|r| r.moduli[k]).sum::<f64>() / runs.len() as f64;
            let parts = [part(0), part(1)];
            let negative = [0, 1].map(|k| 50.0 * (1.0 - parts[k].mean / modulus(k)));
            let total = (parts[0].mean + parts[1].mean) / (modulus(0) + modulus(1));
            println!(
                "{jets} jets, {folds:?}{}: S {:.2} ± {:.2} (χ² {:.2}) of {:.2}, {:.2}% negative; \
                 H {:.2} ± {:.2} (χ² {:.2}) of {:.2}, {:.2}%; all {:.2}%, cost factor {:.3}; \
                 {:.1} and {:.1} µs a point",
                if every_mother { " all legs" } else { "" },
                parts[0].mean,
                parts[0].quoted,
                parts[0].chi2_per_dof(),
                modulus(0),
                negative[0],
                parts[1].mean,
                parts[1].quoted,
                parts[1].chi2_per_dof(),
                modulus(1),
                negative[1],
                50.0 * (1.0 - total),
                total.powi(-2),
                cost[0],
                cost[1],
            );
            let (one, s_modulus) = of_one
                .get_or_insert(([0, 1].map(|k| (parts[k].mean, parts[k].quoted)), modulus(0)));
            for (part, (mean, error)) in parts.iter().zip(one) {
                let error = part.quoted.hypot(*error);
                assert!((part.mean - *mean).abs() < 4.0 * error, "{folds:?}");
                assert!((0.03..5.0).contains(&part.chi2_per_dof()), "{folds:?}");
            }
            if folds != [1, 1, 1] {
                assert!(modulus(0) < *s_modulus);
            }
        }
    }
}

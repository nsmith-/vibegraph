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

use super::integrand::{Folding, MatchedIntegrand, MatchedSettings};
use super::integrand_tests::{fixed_order, integrate, process, settings, Moving, Run};
use crate::budget::Budget;
use crate::nlo::events::{signed_pick, EventIntegrand};
use crate::nlo::fks::point::FksProcess;
use crate::nlo::integrand::proton::tests::toy_pdf;
use crate::nlo::integrand::tests::Sweep;
use crate::nlo::integrand::Estimate;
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

/// At each point of the hypercube the value of a folded S event is the mean of the weights
/// of single points that an integrand without folding has there, and the scale of its
/// event is that of one of them, drawn by the modulus; an H event is that without folding,
/// to the bit, and so is everything with one fold of each variable.
///
/// Catches a stratum left out or used twice, a variable whose number of strata is not
/// divided by, terms of the Born counted once or kept from another Born, H events folded.
/// Blind to an error in the weight of a single point, and to how good the points are.
#[test]
fn a_folded_weight_is_the_mean_of_single_points() {
    let pdf = toy_pdf(0.8);
    for (process, ptj) in &processes() {
        let of = |folding| folded(process, &pdf, *ptj, folding);
        let single = of(Folding::default());
        let n = single.channel_count();
        let mut mixed = 0;
        let mut rng = ChaCha8Rng::seed_from_u64(17);
        let mut draw = |channel: usize| -> (Vec<f64>, [f64; 7]) {
            let ndim = single.channel_grid_ndim(channel);
            let u = (0..=ndim).map(|_| rng.random()).collect();
            (u, std::array::from_fn(|_| rng.random()))
        };
        for folds in [[1, 1, 1], [2, 1, 1], [1, 4, 1], [1, 1, 2], [4, 2, 2]] {
            let integrand = of(Folding::from(folds));
            let (mut worst, mut nonzero, mut signs) = (0.0_f64, [0; 2], 0);
            for k in 0..600 {
                let channel = k % n;
                let (u, draws) = draw(channel);
                let got = integrand.value_in_channel(channel, &u);
                let alone = single.value_in_channel(channel, &u);
                let is_h = channel >= n / 2;
                nonzero[usize::from(is_h)] += usize::from(got != 0.0);
                if is_h || folds == [1, 1, 1] {
                    assert_eq!(got.to_bits(), alone.to_bits());
                } else {
                    let weights: Vec<_> = (points(&u, folds).iter())
                        .map(|at| single.weights(channel, at))
                        .collect();
                    let sums: Vec<f64> = weights.iter().map(|w| w.sum()).collect();
                    let parts = weights.iter().flat_map(|w| {
                        let of_sectors = w.sectors.iter().map(|s| s.weight);
                        of_sectors.chain([w.born])
                    });
                    let size = parts.map(f64::abs).sum::<f64>() / sums.len() as f64;
                    let want = sums.iter().sum::<f64>() / sums.len() as f64;
                    let off = (got - want).abs();
                    assert!(off <= 1e-12 * size, "{folds:?}: {got:e} against {want:e}");
                    if size > 0.0 {
                        worst = worst.max(off / size);
                    }
                    let differ = sums.iter().any(|s| *s > 0.0) && sums.iter().any(|s| *s < 0.0);
                    signs += usize::from(differ);
                }
                if got == 0.0 {
                    continue;
                }
                let labels = std::array::from_fn(|n| draws.get(n).copied().unwrap_or(0.5));
                let event = integrand.candidate(channel, &u, &labels).unwrap();
                if is_h || folds == [1, 1, 1] {
                    assert_eq!(event, single.candidate(channel, &u, &labels).unwrap());
                    continue;
                }
                let at = points(&u, folds);
                let sums: Vec<f64> = (at.iter())
                    .map(|at| single.weights(channel, at).sum())
                    .collect();
                let picked = signed_pick(&sums, labels[4]).unwrap();
                let of_point = single.candidate(channel, &at[picked.index], &labels);
                assert_eq!(event, of_point.unwrap());
            }
            println!(
                "{ptj}: {folds:?} off by {worst:.1e}; {nonzero:?} S and H, {signs} of mixed sign"
            );
            assert!(nonzero.iter().all(|&n| n > 100));
            mixed += signs;
        }
        assert!(mixed > 50);
    }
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
                for point in drawn.folded_weights(channel, &u).points {
                    size += point.born.abs();
                    size += point.sectors.iter().map(|s| s.weight.abs()).sum::<f64>();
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

/// The same with more statistics and foldings, and for a Born with a jet.
#[test]
#[ignore = "minutes of statistics"]
fn the_modulus_by_folding() {
    let all = [
        [1, 1, 1],
        [2, 1, 1],
        [1, 2, 1],
        [1, 1, 2],
        [2, 2, 1],
        [4, 4, 1],
        [4, 4, 2],
        [8, 8, 1],
    ];
    compare(&all, 0, (60_000, 6), 101..111);
    compare(&all, 1, (60_000, 6), 101..111);
}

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
            let start = std::time::Instant::now();
            let runs: Vec<Run> = seeds
                .clone()
                .map(|seed| integrate(&integrand, Budget::Fixed { neval, niter }, seed))
                .collect();
            let seconds = start.elapsed().as_secs_f64();
            let part =
                |k: usize| Sweep::of(&runs.iter().map(|r| r.parts[k]).collect::<Vec<Estimate>>());
            let modulus =
                |k: usize| runs.iter().map(|r| r.moduli[k]).sum::<f64>() / runs.len() as f64;
            let parts = [part(0), part(1)];
            let negative = [0, 1].map(|k| 50.0 * (1.0 - parts[k].mean / modulus(k)));
            let total = (parts[0].mean + parts[1].mean) / (modulus(0) + modulus(1));
            println!(
                "{jets} jets, {folds:?}{}: S {:.2} ± {:.2} (χ² {:.2}) of {:.2}, {:.2}% negative; \
                 H {:.2} ± {:.2} (χ² {:.2}) of {:.2}, {:.2}%; all {:.2}%, cost factor {:.3}, \
                 {seconds:.1} s",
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

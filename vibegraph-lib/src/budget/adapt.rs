//! One sampler's adaptation, driven from a single generator: the reference
//! loop the block-split drivers are checked against, and the plain
//! `[0, 1]^ndim` integrator.
//!
//! The settings of an adaptation rather than of a trained sampler live here:
//! how many leading iterations are discarded ([`Adaptation::warmup`]) and how
//! the survivors are combined ([`Adaptation::combination`]).

use rand::RngCore;

use crate::sampler::{fill_uniforms, AdaptiveSampler};
#[cfg(test)]
use crate::vegas::{adapt_blocks_iteration_points, BlockPlan};
use crate::vegas::{combine_iterations, moments, IterationCombination, VegasResult};

/// Leading adaptation iterations an adaptation excludes from its combined
/// estimate by default — see [`crate::vegas`]'s "Combining the iterations".
///
/// The unweighted mean gives every surviving iteration the same weight, so the
/// iterations that ran before the grid found the peak enter it at full strength
/// and their variance dominates the result. Dropping them is what makes the
/// unweighted rule affordable: in the same 5-dimensional Gaussian study, the
/// seeds' RMS spread at 10 000 points an iteration runs `0.53%` at `warmup = 0`,
/// `0.20%` at 1, `0.19%` at 2, `0.20%` at 3, `0.22%` at 4 — a minimum one or two
/// iterations in, then the slow rise of spending a tenth of the run per further
/// discard (`0.22%`, `0.25%` at 4 and 5). Two rather than one because the
/// minimum is flat there and the harder configurations (7 dimensions) put it at
/// two.
pub(crate) const DEFAULT_WARMUP_ITERS: usize = 2;

/// How an adaptation turns its iterations into one estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Adaptation {
    /// Leading iterations excluded from the combined estimate.
    ///
    /// Those iterations still draw their points and still refine the sampler;
    /// only their `(integral, variance)` pairs are kept out of the combination.
    /// An adaptation always contributes at least its last iteration: a
    /// `warmup` at or above `niter` is clamped to `niter - 1`, since an
    /// estimate from no iterations is not an estimate.
    pub(crate) warmup: usize,
    /// How the surviving iterations are averaged.
    pub(crate) combination: IterationCombination,
}

impl Default for Adaptation {
    fn default() -> Self {
        Adaptation {
            warmup: DEFAULT_WARMUP_ITERS,
            combination: IterationCombination::default(),
        }
    }
}

impl Adaptation {
    /// Iterations of an `niter`-iteration adaptation that are discarded.
    pub(crate) fn effective_warmup(&self, niter: usize) -> usize {
        self.warmup.min(niter.saturating_sub(1))
    }
}

/// One evaluation point handed to a batched integrand callback.
///
/// `u` is the `ndim`-length point in `[0,1]^ndim` after the sampler's draw (the
/// same coordinate the unbatched integrand receives), borrowed from the
/// batch's internal buffer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SamplePoint<'a> {
    pub(crate) u: &'a [f64],
}

/// The single-generator adaptation of any [`AdaptiveSampler`] at `f64`.
///
/// Each point consumes exactly `draws_per_point()` 64-bit draws of `rng`, in
/// point order, and the iteration's sums and accumulator are formed in point
/// order, so a block-split run that seeks each chunk to its first point
/// reproduces it bit for bit.
pub(crate) trait Adapt: AdaptiveSampler<f64> {
    /// Integrate `f` over `[0, 1]^ndim` under [`Adaptation::default`],
    /// refining the sampler between iterations.
    ///
    /// * `f`     – integrand; receives a `&[f64]` of length `ndim`
    /// * `neval` – integrand evaluations per iteration
    /// * `niter` – number of adaptation iterations
    /// * `rng`   – random number source
    fn adapt(
        &mut self,
        f: impl FnMut(&[f64]) -> f64,
        neval: usize,
        niter: usize,
        rng: &mut impl RngCore,
    ) -> VegasResult {
        self.adapt_with(Adaptation::default(), f, neval, niter, rng)
    }

    /// [`adapt`](Self::adapt) under `how`. The returned estimate combines the
    /// iterations after the first `how.warmup` of them; all `niter` still
    /// sample and refine.
    fn adapt_with(
        &mut self,
        how: Adaptation,
        mut f: impl FnMut(&[f64]) -> f64,
        neval: usize,
        niter: usize,
        rng: &mut impl RngCore,
    ) -> VegasResult {
        self.adapt_batched(
            how,
            |points, out| {
                for (p, o) in points.iter().zip(out.iter_mut()) {
                    *o = f(p.u);
                }
            },
            neval,
            niter,
            1,
            rng,
        )
    }

    /// Batched-integrand form of [`adapt_with`](Self::adapt_with).
    ///
    /// `f` is invoked once per batch of up to `batch_size` points, writing
    /// each point's raw integrand value (before the sampler's Jacobian weight)
    /// into the matching slot of the output slice — the seam a lane-batched
    /// evaluator plugs into. Draw order and accumulation order are
    /// independent of `batch_size`: the result is bit-identical to
    /// [`adapt_with`](Self::adapt_with) for any `batch_size`.
    fn adapt_batched<Fb>(
        &mut self,
        how: Adaptation,
        mut f: Fb,
        neval: usize,
        niter: usize,
        batch_size: usize,
        rng: &mut impl RngCore,
    ) -> VegasResult
    where
        Fb: FnMut(&[SamplePoint], &mut [f64]),
    {
        let warmup = how.effective_warmup(niter);
        let mut iter_results: Vec<(f64, f64)> = Vec::with_capacity(niter - warmup);
        for iter_idx in 0..niter {
            let (integral, var, acc) = self.run_iter_batched(&mut f, neval, batch_size, rng);
            if iter_idx >= warmup {
                iter_results.push((integral, var.max(f64::MIN_POSITIVE)));
            }
            if iter_idx + 1 < niter {
                self.refine(&acc, neval);
            }
        }
        combine_iterations(&iter_results, how.combination)
    }

    /// One sampler's adaptation driven through [`adapt_blocks_iteration`] as a
    /// single block, `niter` iterations of `neval` points on generator stream
    /// `stream` of `seed`.
    ///
    /// The result is bit-for-bit that of the sequential `adapt` driven by
    /// `SubStream::new(seed, stream, 0)`, at any `chunk_size` and pool size, for
    /// the reasons [`adapt_blocks_iteration`] documents. `init` builds the
    /// per-chunk state from the chunk's first global point index, and `f`
    /// evaluates one point against it.
    #[allow(clippy::too_many_arguments)]
    #[cfg(test)]
    fn adapt_parallel_seeded<S, Init, Fp>(
        &mut self,
        how: Adaptation,
        init: Init,
        f: Fp,
        neval: usize,
        niter: usize,
        seed: u64,
        stream: u64,
        chunk_size: usize,
    ) -> VegasResult
    where
        Init: Fn(u64) -> S + Sync,
        Fp: Fn(&mut S, &[f64]) -> f64 + Sync,
        S: Send,
    {
        let warmup = how.effective_warmup(niter);
        let mut iter_results: Vec<(f64, f64)> = Vec::with_capacity(niter - warmup);
        for iter_idx in 0..niter {
            let plan = BlockPlan {
                neval,
                first_point: (iter_idx * neval) as u64,
                stream,
                chunk_size,
            };
            let out = adapt_blocks_iteration_points(
                std::slice::from_ref(self),
                &[plan],
                seed,
                0,
                |_, first| init(first),
                |_, state, x, _| f(state, x),
            )
            .pop()
            .expect("one block in, one block out");
            if iter_idx >= warmup {
                iter_results.push((out.integral, out.variance.max(f64::MIN_POSITIVE)));
            }
            if iter_idx + 1 < niter {
                self.refine(&out.acc, neval);
            }
        }
        combine_iterations(&iter_results, how.combination)
    }

    /// One importance-sampling pass over `f` with **no** refinement — sample
    /// against a previously adapted (and possibly deserialized) sampler.
    fn sample_frozen_with(
        &self,
        combination: IterationCombination,
        mut f: impl FnMut(&[f64]) -> f64,
        neval: usize,
        rng: &mut impl RngCore,
    ) -> VegasResult {
        self.sample_frozen_batched(
            combination,
            |points, out| {
                for (p, o) in points.iter().zip(out.iter_mut()) {
                    *o = f(p.u);
                }
            },
            neval,
            1,
            rng,
        )
    }

    /// Batched-integrand form of [`sample_frozen_with`](Self::sample_frozen_with). See
    /// [`adapt_batched`](Self::adapt_batched) for the batching and ordering
    /// contract.
    fn sample_frozen_batched<Fb>(
        &self,
        combination: IterationCombination,
        mut f: Fb,
        neval: usize,
        batch_size: usize,
        rng: &mut impl RngCore,
    ) -> VegasResult
    where
        Fb: FnMut(&[SamplePoint], &mut [f64]),
    {
        let (integral, var, _acc) = self.run_iter_batched(&mut f, neval, batch_size, rng);
        combine_iterations(&[(integral, var.max(f64::MIN_POSITIVE))], combination)
    }

    /// One iteration of [`adapt`](Self::adapt) against the sampler as it
    /// stands, which it leaves unrefined: the estimate, its variance, and the
    /// accumulator [`AdaptiveSampler::refine`] reshapes from.
    ///
    /// `adapt` is this in a loop at a constant `neval`. Driving the loop from
    /// outside is what an adaptation whose per-iteration point count *varies*
    /// needs — a channel of a block split is allocated afresh every iteration —
    /// and it is how a sequential reference for such a run is written.
    #[cfg(test)]
    fn adapt_iteration(
        &self,
        mut f: impl FnMut(&[f64]) -> f64,
        neval: usize,
        rng: &mut impl RngCore,
    ) -> (f64, f64, Self::Accumulator) {
        self.run_iter_batched(
            &mut |points: &[SamplePoint], out: &mut [f64]| {
                for (p, o) in points.iter().zip(out.iter_mut()) {
                    *o = f(p.u);
                }
            },
            neval,
            1,
            rng,
        )
    }

    /// Draw `neval` samples in batches, evaluating `f` once per batch.
    /// Returns `(integral_estimate, variance, acc)`, `acc` the iteration's
    /// accumulator formed in point order.
    fn run_iter_batched<Fb>(
        &self,
        f: &mut Fb,
        neval: usize,
        batch_size: usize,
        rng: &mut impl RngCore,
    ) -> (f64, f64, Self::Accumulator)
    where
        Fb: FnMut(&[SamplePoint], &mut [f64]),
    {
        let batch_size = batch_size.max(1);
        let (ndim, draws, nrec) = (self.ndim(), self.draws_per_point(), self.record_len());
        let mut acc = self.accumulator();
        let mut sum = 0.0_f64;
        let mut sum2 = 0.0_f64;

        let mut r = vec![0.0_f64; draws];
        let mut flat_x = vec![0.0_f64; batch_size * ndim];
        let mut drec = vec![Self::DrawRecord::default(); nrec];
        let mut flat_rec = vec![Self::Record::default(); batch_size * nrec];
        let mut wgts = vec![0.0_f64; batch_size];
        let mut fvals = vec![0.0_f64; batch_size];

        let mut remaining = neval;
        while remaining > 0 {
            let this_batch = remaining.min(batch_size);
            for i in 0..this_batch {
                fill_uniforms(rng, &mut r);
                wgts[i] = self.draw_recorded(&r, &mut flat_x[i * ndim..(i + 1) * ndim], &mut drec);
                self.unpack(&drec, 0, &mut flat_rec[i * nrec..(i + 1) * nrec]);
            }
            let points: Vec<SamplePoint> = flat_x[..this_batch * ndim]
                .chunks_exact(ndim)
                .map(|u| SamplePoint { u })
                .collect();
            f(&points, &mut fvals[..this_batch]);

            for i in 0..this_batch {
                let fval = fvals[i] * wgts[i];
                sum += fval;
                sum2 += fval * fval;
                self.accumulate(&mut acc, fval, &flat_rec[i * nrec..(i + 1) * nrec]);
            }
            remaining -= this_batch;
        }

        let (mean, variance) = moments(sum, sum2, neval);
        (mean, variance, acc)
    }
}

impl<S: AdaptiveSampler<f64>> Adapt for S {}

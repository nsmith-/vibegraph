//! The importance sampler in front of the phase-space map: a density on the
//! unit hypercube that hands the map `u ∈ [0, 1)^d` and the Jacobian `1/p(u)`
//! of its own draw.
//!
//! Two traits split what an integration needs from what an accept/reject pass
//! needs. A [`FrozenSampler`] only draws. An [`AdaptiveSampler`] also reports a
//! per-point record of each draw, folds `(weight, record)` pairs into an
//! accumulator in point order, and refines itself from one iteration's
//! accumulator. A trained sampler is frozen by cloning it: its frozen state is
//! the trained state.
//!
//! The scalar is a parameter of the trait, so a lane pack or a GPU kernel can
//! implement the same draw over many points; the implementations here are at
//! `f64`. A draw takes uniforms rather than a generator: the caller fills `r`
//! with [`draws_per_point`](FrozenSampler::draws_per_point) uniforms from the
//! point's own position in its stream, which is what keeps `-j` from moving a
//! bit. Accumulation is scalar `f64` and runs in point order whatever the draw's
//! scalar, so the sums an adaptation refines from never depend on batching.

use rand::RngCore;
use serde::{Deserialize, Serialize};

use crate::helas::repr::Real;
use crate::phasespace::rng::u64_to_uniform;

/// What an adapted coordinate means to the phase-space map that reads it.
///
/// A channel reports one role per coordinate of its point, and configurations
/// address coordinates by role rather than by index, which is what lets one
/// setting apply across channels whose layouts differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CoordRole {
    /// The partonic `τ = ŝ/s` of a hadronic point.
    Tau,
    /// The partonic system's rapidity.
    Rapidity,
    /// A propagator's invariant: an s-channel mass or a t-channel momentum
    /// transfer.
    Invariant,
    /// A two-body split's polar angle at the core of the topology.
    Polar,
    /// A two-body split's azimuth at the core of the topology.
    Azimuth,
    /// A polar angle in the decay of an s-channel subsystem.
    DecayPolar,
    /// An azimuth in the decay of an s-channel subsystem.
    DecayAzimuth,
    /// A coordinate with no physical role: a flat map's uniforms (RAMBO), or a
    /// test integrand's.
    Flat,
}

/// Hears the role of each coordinate a phase-space walk reads, in the order it
/// reads them. The unit sink discards them, which is what a draw passes so the
/// same walk serves sampling and role reporting at no cost to the draw.
pub(crate) trait RoleSink {
    fn take(&mut self, role: CoordRole);
}

impl RoleSink for () {
    #[inline(always)]
    fn take(&mut self, _role: CoordRole) {}
}

impl RoleSink for Vec<CoordRole> {
    fn take(&mut self, role: CoordRole) {
        self.push(role);
    }
}

/// A trained density on `[0, 1)^ndim` that draws points against itself.
pub trait FrozenSampler<F: Real>: Clone + Send + Sync {
    /// Coordinates of a drawn point.
    fn ndim(&self) -> usize;

    /// Uniforms one draw consumes, the same for every point, so a chunk of
    /// points can seek straight to its first point's uniforms.
    fn draws_per_point(&self) -> usize;

    /// Draw one point from the uniforms `r` (`draws_per_point()` of them): fill
    /// `u` (`ndim()` long) and return the Jacobian `1/p(u)`.
    fn draw(&self, r: &[F], u: &mut [F]) -> F;

    /// [`draw`](Self::draw) for consecutive points: `r` holds each point's
    /// uniforms one after another, `u` each point's coordinates, and `w` takes
    /// each point's `1/p`. The result is the scalar draw's, point for point.
    fn draw_batch(&self, r: &[F], u: &mut [F], w: &mut [F]) {
        let (nr, nu) = (self.draws_per_point(), self.ndim());
        for (i, wi) in w.iter_mut().enumerate() {
            *wi = self.draw(&r[i * nr..(i + 1) * nr], &mut u[i * nu..(i + 1) * nu]);
        }
    }

    /// The draw's `1/p(u)` at `u` split into one factor per coordinate, whose
    /// product is the Jacobian, where the density factorises that way. A
    /// diagnostic only; `None` for a density that does not factorise.
    fn weight_factors(&self, _u: &[f64]) -> Option<Vec<f64>> {
        None
    }
}

/// A sampler that adapts: each draw reports a record, an iteration's
/// `(weight, record)` pairs are accumulated in point order, and the sampler
/// refines itself from the accumulator.
pub trait AdaptiveSampler<F: Real>: FrozenSampler<F> {
    /// What one coordinate of a draw tells the refinement.
    type Record: Copy + Default + Send + Sync;

    /// One iteration's refinement statistics.
    type Accumulator: Send;

    /// Records one draw writes.
    fn record_len(&self) -> usize;

    /// [`draw`](FrozenSampler::draw), also writing the draw's record into
    /// `rec` (`record_len()` long). It draws the same point as `draw`.
    fn draw_recorded(&self, r: &[F], u: &mut [F], rec: &mut [Self::Record]) -> F;

    /// [`draw_recorded`](Self::draw_recorded) for consecutive points, laid out
    /// as in [`draw_batch`](FrozenSampler::draw_batch), with each point's
    /// records one after another in `rec`.
    fn draw_recorded_batch(&self, r: &[F], u: &mut [F], rec: &mut [Self::Record], w: &mut [F]) {
        let (nr, nu, nk) = (self.draws_per_point(), self.ndim(), self.record_len());
        for (i, wi) in w.iter_mut().enumerate() {
            *wi = self.draw_recorded(
                &r[i * nr..(i + 1) * nr],
                &mut u[i * nu..(i + 1) * nu],
                &mut rec[i * nk..(i + 1) * nk],
            );
        }
    }

    /// An empty accumulator for one iteration against the sampler as it stands.
    fn accumulator(&self) -> Self::Accumulator;

    /// Fold in one point: `w` is its weighted value `f·(1/p)`, `rec` the record
    /// its draw wrote. Called once per point, in point order.
    fn accumulate(&self, acc: &mut Self::Accumulator, w: f64, rec: &[Self::Record]);

    /// Add a finished accumulator `other` into `acc`, entry by entry. Sums
    /// formed this way are `acc`'s sums plus `other`'s, which is not in general
    /// bit-equal to accumulating `other`'s points after `acc`'s.
    fn merge(&self, acc: &mut Self::Accumulator, other: Self::Accumulator);

    /// Reshape the sampler from one iteration of `neval` points.
    fn refine(&mut self, acc: &Self::Accumulator, neval: usize);
}

/// Fill `r` with uniforms from `rng`, one 64-bit draw each, by
/// [`u64_to_uniform`].
#[inline]
pub(crate) fn fill_uniforms<F: Real>(rng: &mut impl RngCore, r: &mut [F]) {
    for ri in r {
        *ri = u64_to_uniform(rng.next_u64());
    }
}

/// Draw one point of `sampler` from `rng`: fill `u` and return its `1/p`. The
/// draw consumes `draws_per_point()` 64-bit words of `rng`, one per uniform.
#[inline]
pub(crate) fn draw_from_rng<S: FrozenSampler<f64>>(
    sampler: &S,
    rng: &mut impl RngCore,
    u: &mut [f64],
) -> f64 {
    const ON_STACK: usize = 32;
    let n = sampler.draws_per_point();
    if n <= ON_STACK {
        let mut r = [0.0_f64; ON_STACK];
        fill_uniforms(rng, &mut r[..n]);
        sampler.draw(&r[..n], u)
    } else {
        let mut r = vec![0.0_f64; n];
        fill_uniforms(rng, &mut r);
        sampler.draw(&r, u)
    }
}

/// The uniform density on `[0, 1)^ndim`: `u = r`, `1/p = 1`, and nothing to
/// learn. It adapts trivially, which is what shows the traits ask nothing
/// VEGAS-shaped of an implementor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UniformSampler {
    ndim: usize,
}

impl UniformSampler {
    pub fn new(ndim: usize) -> Self {
        UniformSampler { ndim }
    }
}

impl FrozenSampler<f64> for UniformSampler {
    fn ndim(&self) -> usize {
        self.ndim
    }

    fn draws_per_point(&self) -> usize {
        self.ndim
    }

    fn draw(&self, r: &[f64], u: &mut [f64]) -> f64 {
        u.copy_from_slice(r);
        1.0
    }

    fn weight_factors(&self, u: &[f64]) -> Option<Vec<f64>> {
        Some(vec![1.0; u.len()])
    }
}

impl AdaptiveSampler<f64> for UniformSampler {
    type Record = ();
    type Accumulator = ();

    fn record_len(&self) -> usize {
        0
    }

    fn draw_recorded(&self, r: &[f64], u: &mut [f64], _rec: &mut [()]) -> f64 {
        self.draw(r, u)
    }

    fn accumulator(&self) {}

    fn accumulate(&self, _acc: &mut (), _w: f64, _rec: &[()]) {}

    fn merge(&self, _acc: &mut (), _other: ()) {}

    fn refine(&mut self, _acc: &(), _neval: usize) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{Rng, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    /// The draw's uniform is `u64_to_uniform` of one 64-bit word, which is what
    /// `rand`'s `random::<f64>()` computes from the same word: every grid the
    /// sampler draws from an `Rng` is the one drawn before the seam. Checked on
    /// a million ChaCha8 words of one stream and on the words at either end of
    /// the conversion's range. A conversion that rounded differently, kept a
    /// different 53 bits or took a 32-bit word would fail here.
    #[test]
    fn the_uniform_is_rands_f64_from_the_same_word() {
        let mut words = ChaCha8Rng::seed_from_u64(0x5eed);
        let mut floats = ChaCha8Rng::seed_from_u64(0x5eed);
        for _ in 0..1_000_000 {
            let mine: f64 = u64_to_uniform(words.next_u64());
            let theirs: f64 = floats.random();
            assert_eq!(mine.to_bits(), theirs.to_bits());
        }
        struct Fixed(u64);
        impl RngCore for Fixed {
            fn next_u32(&mut self) -> u32 {
                self.0 as u32
            }
            fn next_u64(&mut self) -> u64 {
                self.0
            }
            fn fill_bytes(&mut self, dst: &mut [u8]) {
                rand::rand_core::impls::fill_bytes_via_next(self, dst)
            }
        }
        for word in [0, 1, (1 << 11) - 1, 1 << 11, u64::MAX - 1, u64::MAX] {
            let mine: f64 = u64_to_uniform(word);
            let theirs: f64 = Fixed(word).random();
            assert_eq!(mine.to_bits(), theirs.to_bits(), "word {word:#x}");
        }
    }

    /// The uniform sampler hands its uniforms through with unit weight, and a
    /// batch draw is the scalar draw point for point.
    #[test]
    fn the_uniform_sampler_is_the_identity_with_unit_weight() {
        let s = UniformSampler::new(3);
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut r = [0.0; 12];
        fill_uniforms(&mut rng, &mut r);
        let mut u = [0.0; 12];
        let mut w = [0.0; 4];
        s.draw_batch(&r, &mut u, &mut w);
        assert_eq!(u, r);
        assert_eq!(w, [1.0; 4]);
        let mut rec = [(); 0];
        let mut one = [0.0; 3];
        assert_eq!(s.draw_recorded(&r[3..6], &mut one, &mut rec), 1.0);
        assert_eq!(one, r[3..6]);
        assert_eq!(s.weight_factors(&one), Some(vec![1.0; 3]));
    }
}

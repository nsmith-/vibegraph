//! Classic VEGAS adaptive Monte Carlo integrator (Lepage 1978).
//!
//! Integrates a function `f: [0,1]^N → ℝ` by iteratively reshaping a
//! piecewise-uniform importance-sampling grid to concentrate evaluations
//! where `|f|` is large.
//!
//! # Algorithm summary
//!
//! The integration domain `[0,1]^N` is partitioned into `nbins` equal-probability
//! bins per dimension.  Each iteration:
//!
//! 1. Draw `neval` random samples; accumulate the integral estimate and
//!    per-bin f² weights.
//! 2. Refine the grid: rescale bin boundaries so that each bin captures an
//!    equal share of `∫ |f| dx` (Lepage's importance-function update with
//!    α-damping to suppress noise).
//!
//! Multiple iterations are then combined into one estimate (next section); the
//! χ²/dof across iterations diagnoses convergence.
//!
//! # Combining the iterations
//!
//! Every iteration's estimate is unbiased for the integral whatever grid it ran
//! on — importance sampling divides by the density it drew from. What is *not*
//! unbiased is the `1/σ²` combination of them, because each iteration's weight
//! is estimated from the very samples that produced its integral: an iteration
//! that undersamples the peak returns a low integral **and** a low variance, so
//! the combination weights that low answer up. The resulting bias is `O(1/N)` in
//! the per-iteration sample count, and at the per-channel budgets a
//! multichannel integration can afford it is the dominant error.
//!
//! Two independent knobs control the combination, both recoverable to the plain
//! Lepage behaviour:
//!
//! * [`VegasGrid::warmup`] — leading iterations excluded from the combination.
//!   They still draw their points and still refine the grid; only their
//!   estimates are dropped, so this costs `warmup/niter` of the run's
//!   statistics and no integrand evaluations. What it buys is variance, not
//!   bias: the first iterations run on a grid that has not found the peak, and
//!   their estimates are the noisy ones.
//! * [`VegasGrid::with_combination`] — how the surviving iterations are averaged.
//!   [`IterationCombination::Unweighted`] takes the arithmetic mean, whose
//!   weights are fixed in advance and therefore cannot correlate with the
//!   estimates; [`IterationCombination::InverseVariance`] is Lepage's `1/σ²`
//!   mean.
//!
//! Measured on a 5-dimensional product of Gaussians (`σ = 0.15`) whose exact
//! integral is known, over 4 000 seeds at `niter = 10` — mean relative error,
//! the seeds' RMS spread about the truth, and the error the rule quotes:
//!
//! | points/iter | rule, warm-up | mean rel | RMS rel | mean quoted err |
//! |---|---|--:|--:|--:|
//! | 2 000 | `1/σ²`, 0 (Lepage) | **−1.21%** | 8.2% | 0.72% |
//! | 2 000 | `1/σ²`, 2 | **−1.40%** | 9.3% | 0.76% |
//! | 2 000 | unweighted, 2 | +0.14% | 10.7% | 1.70% |
//! | 10 000 | `1/σ²`, 0 (Lepage) | **−0.024%** | 0.187% | 0.182% |
//! | 10 000 | `1/σ²`, 2 | **−0.022%** | 0.191% | 0.186% |
//! | 10 000 | unweighted, 2 | −0.0004% | 0.193% | 0.191% |
//! | 50 000 | `1/σ²`, 0 (Lepage) | −0.0028% | 0.076% | 0.076% |
//! | 50 000 | unweighted, 2 | +0.0011% | 0.081% | 0.081% |
//!
//! The mean's own error over 4 000 seeds is the RMS over `√4000`, so the bold
//! entries are 8–9 standard errors from zero and the unweighted ones are inside
//! one. Two readings set the defaults. **The warm-up discard alone does not
//! remove the bias** — the correlation between an iteration's estimate and its
//! weight is in every iteration, not only the early ones, and dropping the
//! early ones makes it marginally worse by leaving the sharper grids to
//! dominate. The unweighted mean does remove it, at no cost in spread once the
//! warm-up iterations are out of it, and it quotes an error much closer to the
//! spread it actually has (at 2 000 points Lepage's rule is wrong by 1.2% while
//! claiming 0.7%).
//!
//! # Two-phase usage: adapt, then freeze
//!
//! [`VegasGrid::adapt`] both estimates the integral and reshapes the grid.
//! Once a grid has converged it can be serialized ([`VegasGrid`] implements
//! `Serialize`/`Deserialize`), shipped elsewhere, and reused for importance
//! sampling with no further refinement via [`VegasGrid::sample_frozen`] — the
//! primitive a distributed event-generation phase builds on.
//!
//! # Quick start
//!
//! ```rust
//! use vibegraph::vegas::Vegas;
//! use rand::SeedableRng;
//!
//! let mut vegas = Vegas::new(1, 50, 1.5);
//! let mut rng = rand::rngs::StdRng::seed_from_u64(0);
//! // Integrate f(u) = 3u² over [0,1] — exact answer is 1.
//! let result = vegas.integrate(|u| 3.0 * u[0] * u[0], 10_000, 5, &mut rng);
//! assert!((result.integral - 1.0).abs() < 0.01);
//! ```

use std::collections::BTreeMap;
use std::ops::Range;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

use crate::budget::adapt::Adapt;
use crate::coupling::scales::with_tile_memos;
use crate::helas::eval::{LaneField, Lanes, SupportedLanes};
use crate::helas::repr::lanewise::{LaneIndex, Lanewise};
use crate::helas::repr::Real;
use crate::phasespace::rng::WORDS_PER_DRAW;
use crate::sampler::{fill_uniforms, AdaptiveSampler, CoordRole, FrozenSampler, Refine};

/// How an adaptation's surviving per-iteration estimates are averaged.
///
/// See the module's "Combining the iterations" section for why the default is
/// not Lepage's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum IterationCombination {
    /// Arithmetic mean of the iteration estimates, quoting `√(Σσᵢ²)/n` for the
    /// mean's own error.
    ///
    /// The weights are fixed before any sampling, so they cannot correlate with
    /// what they weight, and the mean is exactly as unbiased as the individual
    /// estimates are. It is not the minimum-variance combination when the
    /// iterations genuinely differ in precision — but the `1/σ²` weights that
    /// would be are estimated from the same samples, and paying that
    /// correlation is what the bias is.
    #[default]
    Unweighted,
    /// Lepage's `1/σ²` weighted mean, quoting `1/√(Σ1/σᵢ²)`.
    #[cfg_attr(not(test), allow(dead_code))]
    InverseVariance,
}

/// What one point adds to each of its bins in the refinement histogram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BinWeight {
    /// `(f·w)²`, the point's squared weight.
    ///
    /// A bin's share of the next grid then grows with the squares of the
    /// weights it carries, and a bin that mostly fails the cuts is credited
    /// only with its few accepted points.
    #[default]
    Squared,
    /// `|f·w|`, the point's weight — MadEvent's accumulation
    /// (`dsample.f:1890`, `grid(1, i, j) = grid(1, i, j) + abs(wgt)`).
    Absolute,
}

/// The largest factor the acceptance rescale multiplies a bin by, MadEvent's
/// cap (`dsample.f:2113-2117`, `min(non_zero/inon_zero, 10000.)`).
const MAX_ACCEPTANCE_RESCALE: f64 = 1.0e4;

/// The most bins a grid holds: a draw records each coordinate's bin as a `u16`.
pub(crate) const MAX_NBINS: usize = u16::MAX as usize + 1;

/// Bins per dimension of a VEGAS grid unless its [`VegasConfig`] says
/// otherwise.
pub const DEFAULT_NBINS: usize = 64;

/// How a VEGAS grid is built and how it adapts: everything about a VEGAS
/// sampler that is not its trained bin edges.
///
/// `nbins` and `alpha` are also recorded on the trained grid, which carries
/// them in its wire format. The rule and the per-role bounds are not: an
/// integration artifact records the rule beside the grids.
#[derive(Debug, Clone, PartialEq)]
pub struct VegasConfig {
    /// Bins per dimension.
    pub nbins: usize,
    /// Lepage's damping exponent `α`.
    pub alpha: f64,
    /// How a grid turns an iteration into its next bin edges.
    pub rule: GridRule,
    /// Bin-width bounds that replace the rule's
    /// [`max_bin_width`](GridRule::max_bin_width) on every coordinate of the
    /// role, each a multiple of the uniform width above `1`. Empty by default,
    /// which bounds every role by the rule.
    pub max_bin_width_by_role: BTreeMap<CoordRole, f64>,
}

impl VegasConfig {
    /// [`DEFAULT_NBINS`] bins damped by `alpha`, the default rule, and no
    /// per-role bound.
    pub fn new(alpha: f64) -> Self {
        VegasConfig {
            nbins: DEFAULT_NBINS,
            alpha,
            rule: GridRule::default(),
            max_bin_width_by_role: BTreeMap::new(),
        }
    }

    /// The config with `rule` in place of its rule.
    pub fn with_rule(mut self, rule: GridRule) -> Self {
        self.rule = rule;
        self
    }

    /// The config with every `role` coordinate's bin width bounded at `k`
    /// uniform widths.
    ///
    /// # Panics
    ///
    /// If `k` is not a finite multiple above `1`.
    pub fn with_role_bound(mut self, role: CoordRole, k: f64) -> Self {
        assert!(
            k > 1.0 && k.is_finite(),
            "a bin-width bound is a multiple of the uniform width above 1, got {k}"
        );
        self.max_bin_width_by_role.insert(role, k);
        self
    }

    /// A fresh, uniform grid over coordinates of the given `roles`, one per
    /// dimension.
    pub fn grid(&self, roles: &[CoordRole]) -> VegasGrid {
        let mut grid = VegasGrid::new(roles.len(), self.nbins, self.alpha).with_rule(self.rule);
        if !self.max_bin_width_by_role.is_empty() {
            grid.dim_bounds = Some(
                roles
                    .iter()
                    .map(|r| self.max_bin_width_by_role.get(r).copied())
                    .collect(),
            );
        }
        grid
    }
}

/// The bin-width bound of the default [`GridRule`], as a multiple of the
/// uniform width.
pub const DEFAULT_MAX_BIN_WIDTH: f64 = 6.0;

/// How a grid turns one iteration's points into its next bin edges.
///
/// The default accumulates `(f·w)²` with no acceptance correction and bounds
/// every bin at [`DEFAULT_MAX_BIN_WIDTH`] times the uniform width. The bound
/// and the acceptance rescale counter the weight tail an adapted grid builds
/// where the cuts reject most of a bin: there the importance function is
/// small, the bin is widened, and the few points that pass carry the width into
/// their weight.
///
/// The rule is a property of an adaptation, not of a trained grid, so a stored
/// [`VegasGrid`]'s bytes do not depend on it; an integration artifact records
/// it beside the grids instead. Its serialized form is that record's wire
/// format, field for field.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GridRule {
    /// What a point adds to its bins.
    pub weight: BinWeight,
    /// Multiply each bin's histogram entry by the inverse of its own acceptance,
    /// `N_acc / n_acc(bin)` — the iteration's non-zero points over the bin's —
    /// capped at `10⁴`; a bin with no non-zero point is left
    /// at zero. MadEvent's correction while its grid adapts (`dsample.f:2106-2124`,
    /// under the default `use_cut = 2`, `dsample.f:753`).
    ///
    /// On equal-probability bins `N_acc / n_acc(bin)` is the bin count times the
    /// iteration's acceptance over the bin's, and the constant cancels in the
    /// refinement, which normalises each dimension: what the bin is credited
    /// with is the mean over its accepted points, as if the cuts had passed
    /// everything there.
    pub acceptance_rescale: bool,
    /// The widest a refined bin may be, as a multiple of the uniform width
    /// `1/nbins`; must exceed `1`. Every bin's importance is raised to at least
    /// `ρ·width`, with the density floor `ρ` solved so that the refined edges,
    /// which give each new bin `1/nbins` of the raised total, leave none wider
    /// than this. A bound of `K` caps each coordinate's Jacobian factor at `K`.
    pub max_bin_width: Option<f64>,
}

impl GridRule {
    /// The rule every grid was refined under before the bin width was bounded:
    /// `(f·w)²`, no acceptance rescale, no bound.
    pub const UNBOUNDED: GridRule = GridRule {
        weight: BinWeight::Squared,
        acceptance_rescale: false,
        max_bin_width: None,
    };

    /// Whether the rule is the default one.
    pub fn is_default(&self) -> bool {
        *self == GridRule::default()
    }
}

impl Default for GridRule {
    fn default() -> Self {
        GridRule {
            max_bin_width: Some(DEFAULT_MAX_BIN_WIDTH),
            ..GridRule::UNBOUNDED
        }
    }
}

/// One iteration's refinement histogram, accumulated point by point in draw
/// order under a [`GridRule`]: the [`VegasGrid`]'s
/// [`AdaptiveSampler::Accumulator`].
#[derive(Debug, Clone)]
pub struct BinHistogram {
    weight: BinWeight,
    hist: Vec<Vec<f64>>,
    /// Non-zero points per bin, kept only under the acceptance rescale.
    accepted: Option<Vec<Vec<u64>>>,
    total_accepted: u64,
}

impl BinHistogram {
    fn new(grid: &VegasGrid) -> Self {
        let rule = grid.rule;
        BinHistogram {
            weight: rule.weight,
            hist: vec![vec![0.0_f64; grid.nbins]; grid.ndim],
            accepted: rule
                .acceptance_rescale
                .then(|| vec![vec![0_u64; grid.nbins]; grid.ndim]),
            total_accepted: 0,
        }
    }

    /// Add one point of weighted value `fval` (`fval2 = fval²`) to the bins
    /// `bins` yields, one per dimension in dimension order.
    #[inline]
    fn add(&mut self, fval: f64, fval2: f64, bins: impl Iterator<Item = usize>) {
        let v = match self.weight {
            BinWeight::Squared => fval2,
            BinWeight::Absolute => fval.abs(),
        };
        match &mut self.accepted {
            None => {
                for (dim, k) in bins.enumerate() {
                    self.hist[dim][k] += v;
                }
            }
            Some(accepted) => {
                let hit = fval != 0.0;
                self.total_accepted += u64::from(hit);
                for (dim, k) in bins.enumerate() {
                    self.hist[dim][k] += v;
                    accepted[dim][k] += u64::from(hit);
                }
            }
        }
    }

    /// Add `other`'s entries and counts into this histogram's, bin by bin.
    fn merge(&mut self, other: BinHistogram) {
        assert_eq!(
            self.weight, other.weight,
            "histograms under different rules"
        );
        for (a, b) in self.hist.iter_mut().zip(&other.hist) {
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
        match (&mut self.accepted, other.accepted) {
            (None, None) => {}
            (Some(a), Some(b)) => {
                for (x, y) in a.iter_mut().zip(&b) {
                    for (p, q) in x.iter_mut().zip(y) {
                        *p += q;
                    }
                }
            }
            _ => panic!("histograms under different rules"),
        }
        self.total_accepted += other.total_accepted;
    }

    /// The histogram [`VegasGrid::refine_grid`] reshapes from.
    fn finished(&self) -> Vec<Vec<f64>> {
        let mut hist = self.hist.clone();
        if let Some(accepted) = &self.accepted {
            let total = self.total_accepted as f64;
            for (h_dim, a_dim) in hist.iter_mut().zip(accepted) {
                for (h, &a) in h_dim.iter_mut().zip(a_dim) {
                    if a > 0 {
                        *h *= (total / a as f64).min(MAX_ACCEPTANCE_RESCALE);
                    }
                }
            }
        }
        hist
    }
}

/// Raise each bin's importance `m[k]` to at least `ρ·width[k]`, with `ρ` the
/// fixed point `ρ = Σ max(m, ρ·width) / max_width`, so that partitioning the
/// raised importance into `nbins` equal shares makes no bin wider than
/// `max_width / nbins`.
///
/// Within an old bin the refinement interpolates linearly, so the importance
/// density there is `m[k]/width[k]`; a new bin holding `Σm'/nbins` over a density
/// of at least `ρ = Σm'/max_width` is at most `max_width/nbins` wide. The fixed
/// point is unique for `max_width > 1` (the residual's slope is at most
/// `1 − max_width`), and is found exactly by admitting bins to the raised set in
/// increasing order of their density.
fn bound_bin_width(m: &mut [f64], edges: &[f64], max_width: f64) {
    let widths: Vec<f64> = edges.windows(2).map(|w| w[1] - w[0]).collect();
    let mut order: Vec<usize> = (0..m.len()).collect();
    order.sort_by(|&a, &b| (m[a] / widths[a]).total_cmp(&(m[b] / widths[b])));
    let mut rest: f64 = m.iter().sum();
    let mut raised_width = 0.0_f64;
    let mut rho = rest / max_width;
    for &k in &order {
        if m[k] / widths[k] >= rho {
            break;
        }
        rest -= m[k];
        raised_width += widths[k];
        rho = rest / (max_width - raised_width);
    }
    let raised = map_bins(&RaiseToFloor { rho }, [m, &widths]);
    m.copy_from_slice(&raised);
}

/// The lane width refine's per-bin steps run at.
const REFINE_LANES: usize = 4;

/// A per-bin step of [`VegasGrid::refine_grid`]: one output bin from the same
/// bin of `K` input arrays, with no dependence on any other bin.
trait BinKernel<const K: usize> {
    fn apply<F: Real>(&self, x: [F; K]) -> F;
}

/// `kernel` over every bin: whole chunks of [`REFINE_LANES`] bins as one lane
/// value, the remainder one `f64` at a time. Every lane operation is the `f64`
/// operation on that lane (the kernels call no vector special function), so the
/// result is the scalar loop's, bit for bit.
fn map_bins<const K: usize>(kernel: &impl BinKernel<K>, ins: [&[f64]; K]) -> Vec<f64> {
    let n = ins[0].len();
    debug_assert!(ins.iter().all(|v| v.len() == n));
    let mut out = vec![0.0; n];
    let full = n - n % REFINE_LANES;
    for s in (0..full).step_by(REFINE_LANES) {
        let x =
            ins.map(|v| <LaneField<REFINE_LANES> as Lanewise>::from_lanes(&v[s..s + REFINE_LANES]));
        let y = kernel.apply(x);
        for (l, o) in out[s..s + REFINE_LANES].iter_mut().enumerate() {
            *o = y.lane(l);
        }
    }
    for (k, o) in out.iter_mut().enumerate().skip(full) {
        *o = kernel.apply(ins.map(|v| v[k]));
    }
    out
}

/// The floor every refine step holds a bin's importance above.
const MIN_IMPORTANCE: f64 = 1e-100;

/// Step 1: a bin's accumulated weight per expected hit.
struct Normalise {
    hits_per_bin: f64,
}

impl BinKernel<1> for Normalise {
    fn apply<F: Real>(&self, [v]: [F; 1]) -> F {
        (v / F::splat(self.hits_per_bin)).max(F::splat(MIN_IMPORTANCE))
    }
}

/// Step 2: Lepage's α-damping, `m → avg·((m/avg − 1)/ln(m/avg))^α`, which is
/// `avg` itself where `m/avg` is within `1e-7` of 1 (the limit of the 0/0).
struct Damp {
    avg: f64,
    alpha: f64,
}

impl BinKernel<1> for Damp {
    fn apply<F: Real>(&self, [mk]: [F; 1]) -> F {
        let tiny = F::splat(MIN_IMPORTANCE);
        let one = F::one();
        let avg = F::splat(self.avg);
        let ratio = (mk / avg).max(tiny);
        let near = (ratio - one).abs().lt_mask(F::splat(1e-7));
        // glibc's `ln` and `powf` on each lane rather than the lane pack's
        // vector routines, so the refined grid is the scalar loop's bit for bit.
        let alpha = self.alpha;
        let damped = avg * per_lane(ratio, |r| ((r - 1.0) / r.ln()).powf(alpha));
        F::select(near, avg, damped).max(tiny)
    }
}

/// `f` on each lane of `x` in `f64`: the scalar routine's result on every lane,
/// where `F`'s own method may be a vector approximation of it.
fn per_lane<F: Real>(x: F, f: impl Fn(f64) -> f64) -> F {
    debug_assert!(F::LANES <= REFINE_LANES);
    let mut lanes = [0.0; REFINE_LANES];
    for (k, l) in lanes.iter_mut().enumerate().take(F::LANES) {
        *l = f(x.lane(k));
    }
    F::from_lanes(&lanes[..F::LANES])
}

/// Step 3: the mean of a bin and its two neighbours, with zero past either end.
struct Smooth;

impl BinKernel<3> for Smooth {
    fn apply<F: Real>(&self, [left, centre, right]: [F; 3]) -> F {
        ((left + centre + right) / F::splat(3.0)).max(F::splat(MIN_IMPORTANCE))
    }
}

/// Step 4's last part: raise a bin's importance to the density floor `rho`
/// over its width.
struct RaiseToFloor {
    rho: f64,
}

impl BinKernel<2> for RaiseToFloor {
    fn apply<F: Real>(&self, [mk, w]: [F; 2]) -> F {
        mk.max(F::splat(self.rho) * w)
    }
}

/// Errors rejected by [`VegasGrid::from_raw`] (and hence by `Deserialize`).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub(crate) enum VegasGridError {
    #[error("VegasGrid: ndim must be nonzero")]
    ZeroDims,
    #[error("VegasGrid: nbins must be nonzero")]
    ZeroBins,
    #[error("VegasGrid: {0} bins, more than the {MAX_NBINS} a draw's u16 bin record holds")]
    TooManyBins(usize),
    #[error("VegasGrid: xi has {got} dimension(s), expected ndim = {expected}")]
    ShapeMismatch { expected: usize, got: usize },
    #[error("VegasGrid: xi[{dim}] has {got} edge(s), expected nbins+1 = {expected}")]
    BinCountMismatch {
        dim: usize,
        expected: usize,
        got: usize,
    },
    #[error("VegasGrid: xi[{dim}][{which}] = {value}, expected {expected}")]
    BadEndpoint {
        dim: usize,
        which: &'static str,
        value: f64,
        expected: f64,
    },
    #[error(
        "VegasGrid: xi[{dim}] is not strictly increasing at bin edge {bin} ({prev} >= {next})"
    )]
    NonMonotone {
        dim: usize,
        bin: usize,
        prev: f64,
        next: f64,
    },
}

/// VEGAS adaptive importance-sampling grid.
///
/// The grid `xi[d][k]` stores the `k`-th bin boundary in dimension `d`,
/// with `xi[d][0] = 0` and `xi[d][nbins] = 1`.
///
/// `Deserialize` runs the same validation as [`VegasGrid::from_raw`]
/// (monotone edges, `0`/`1` endpoints, shape consistency) so a corrupt grid
/// is rejected at deserialize time rather than surfacing as silent
/// mis-sampling later.
#[derive(Debug, Clone, Serialize)]
pub struct VegasGrid {
    ndim: usize,
    nbins: usize,
    alpha: f64,
    xi: Vec<Vec<f64>>,
    /// How the grid refines. Not serialized: it describes an adaptation, not
    /// a grid, and keeping it out of the wire format leaves every banked
    /// artifact's bytes unchanged.
    #[serde(skip)]
    rule: GridRule,
    /// Per dimension, a bin-width bound that replaces the rule's
    /// [`GridRule::max_bin_width`] there; `None` where every dimension takes
    /// the rule's. Not serialized, for the same reason.
    #[serde(skip)]
    dim_bounds: Option<Vec<Option<f64>>>,
}

/// Plain deserialization target; validated into a [`VegasGrid`] afterward.
#[derive(Debug, Deserialize)]
struct VegasGridRaw {
    ndim: usize,
    nbins: usize,
    alpha: f64,
    xi: Vec<Vec<f64>>,
}

impl<'de> Deserialize<'de> for VegasGrid {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = VegasGridRaw::deserialize(deserializer)?;
        VegasGrid::from_raw(raw.ndim, raw.nbins, raw.alpha, raw.xi)
            .map_err(serde::de::Error::custom)
    }
}

/// Result returned by a VEGAS integration pass (adapt or frozen).
#[derive(Debug, Clone, Copy)]
pub struct VegasResult {
    /// Best estimate of the integral: the iterations past the warm-up, combined
    /// under the grid's [`IterationCombination`] (by default their arithmetic
    /// mean).
    pub integral: f64,
    /// Standard deviation of the estimate.
    pub std_dev: f64,
    /// χ²/dof across iterations.  For a run or a part of one, each iteration's
    /// residual over that residual's variance, the mean's error taken at the
    /// median iteration's; for a channel, the iterations' scatter over the mean
    /// variance they quote.  Values near 1 indicate consistency between
    /// iterations; large values warn of poor convergence or a pathological
    /// integrand.  `None` where fewer than two iterations entered the estimate
    /// (a frozen-grid pass, or a run whose warm-up left one), since a χ² over one
    /// value has no degree of freedom, and where no iteration quotes an error.
    pub chi2_per_dof: Option<f64>,
}

/// A [`VegasResult::chi2_per_dof`] as a line prints it: the number under the
/// caller's width and precision, or `n/a` (right-aligned to the width) where it
/// is undefined, so a statistic over one iteration never reads as perfect
/// agreement.
#[derive(Debug, Clone, Copy)]
pub struct Chi2PerDof(pub Option<f64>);

impl std::fmt::Display for Chi2PerDof {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(chi2) => std::fmt::Display::fmt(&chi2, f),
            None => write!(f, "{:>1$}", "n/a", f.width().unwrap_or(0)),
        }
    }
}

impl VegasGrid {
    /// Create a new VEGAS grid with a uniform initial bin layout.
    ///
    /// * `ndim`  – integration dimensions
    /// * `nbins` – bins per dimension (50–100 is typical)
    /// * `alpha` – grid-damping exponent (Lepage: 1.5)
    ///
    /// Starts at [`DEFAULT_WARMUP_ITERS`] warm-up iterations (see
    /// [`warmup`](Self::warmup)); a grid rebuilt from trained edges by
    /// [`from_raw`](Self::from_raw) starts at none.
    pub fn new(ndim: usize, nbins: usize, alpha: f64) -> Self {
        assert!(
            nbins <= MAX_NBINS,
            "{nbins} bins, more than the {MAX_NBINS} a draw's u16 bin record holds"
        );
        let xi = (0..ndim)
            .map(|_| (0..=nbins).map(|i| i as f64 / nbins as f64).collect())
            .collect();
        VegasGrid {
            ndim,
            nbins,
            alpha,
            xi,
            rule: GridRule::default(),
            dim_bounds: None,
        }
    }

    /// Build a grid from raw parts, validating shape and bin-edge invariants.
    ///
    /// Used directly and by `Deserialize`. Rejects: zero `ndim`/`nbins`,
    /// `xi.len() != ndim`, any `xi[d].len() != nbins + 1`, endpoints other
    /// than `0.0`/`1.0`, and non-strictly-increasing edges.
    pub(crate) fn from_raw(
        ndim: usize,
        nbins: usize,
        alpha: f64,
        xi: Vec<Vec<f64>>,
    ) -> Result<Self, VegasGridError> {
        if ndim == 0 {
            return Err(VegasGridError::ZeroDims);
        }
        if nbins == 0 {
            return Err(VegasGridError::ZeroBins);
        }
        if nbins > MAX_NBINS {
            return Err(VegasGridError::TooManyBins(nbins));
        }
        if xi.len() != ndim {
            return Err(VegasGridError::ShapeMismatch {
                expected: ndim,
                got: xi.len(),
            });
        }
        for (dim, edges) in xi.iter().enumerate() {
            if edges.len() != nbins + 1 {
                return Err(VegasGridError::BinCountMismatch {
                    dim,
                    expected: nbins + 1,
                    got: edges.len(),
                });
            }
            if edges[0] != 0.0 {
                return Err(VegasGridError::BadEndpoint {
                    dim,
                    which: "first",
                    value: edges[0],
                    expected: 0.0,
                });
            }
            if edges[nbins] != 1.0 {
                return Err(VegasGridError::BadEndpoint {
                    dim,
                    which: "last",
                    value: edges[nbins],
                    expected: 1.0,
                });
            }
            for (bin, w) in edges.windows(2).enumerate() {
                if !(w[0] < w[1]) {
                    return Err(VegasGridError::NonMonotone {
                        dim,
                        bin,
                        prev: w[0],
                        next: w[1],
                    });
                }
            }
        }
        Ok(VegasGrid {
            ndim,
            nbins,
            alpha,
            xi,
            // Edges supplied from outside are a trained grid, so there is no
            // warm-up phase to discard; a caller that means to keep adapting
            // from uniform edges asks for one explicitly.
            rule: GridRule::default(),
            dim_bounds: None,
        })
    }

    pub fn ndim(&self) -> usize {
        self.ndim
    }

    #[cfg(test)]
    pub(crate) fn nbins(&self) -> usize {
        self.nbins
    }

    #[cfg(test)]
    pub(crate) fn alpha(&self) -> f64 {
        self.alpha
    }

    /// Bin edges per dimension: `xi()[d]` has length `nbins() + 1`.
    #[cfg(test)]
    pub(crate) fn xi(&self) -> &[Vec<f64>] {
        &self.xi
    }

    /// Builder that sets how the grid refines. See [`GridRule`].
    ///
    /// # Panics
    ///
    /// If the rule bounds the bin width at or below the uniform width, which no
    /// grid of `nbins` bins spanning `[0, 1]` can satisfy except the uniform one.
    pub(crate) fn with_rule(mut self, rule: GridRule) -> Self {
        if let Some(k) = rule.max_bin_width {
            assert!(
                k > 1.0 && k.is_finite(),
                "a bin-width bound is a multiple of the uniform width above 1, got {k}"
            );
        }
        self.rule = rule;
        self
    }

    // ── Private helpers ──────────────────────────────────────────────────

    /// One importance-sampling pass over `f` with **no** grid refinement —
    /// the distributed-generation phase primitive: sample against a
    /// previously adapted (and possibly deserialized) grid.
    pub fn sample_frozen(
        &self,
        f: impl FnMut(&[f64]) -> f64,
        neval: usize,
        rng: &mut impl Rng,
    ) -> VegasResult {
        self.sample_frozen_with(IterationCombination::default(), f, neval, rng)
    }

    /// The Jacobian [`FrozenSampler::draw`] returns at `x`, one factor per
    /// dimension: `nbins` times the width of the bin `x` falls in, so the product
    /// is the draw's `1/p(x)`. A factor above one marks a dimension the grid has
    /// widened at the point, i.e. thinned its sampling there.
    pub(crate) fn jacobian_factors(&self, x: &[f64]) -> Vec<f64> {
        let nbins = self.nbins;
        x.iter()
            .zip(&self.xi)
            .map(|(&xd, edges)| {
                let k = edges.partition_point(|&e| e <= xd).clamp(1, nbins) - 1;
                nbins as f64 * (edges[k + 1] - edges[k])
            })
            .collect()
    }

    /// Draw one point: fill `x` (length `ndim`) and `ks` (length `ndim`,
    /// bin index per dimension) and return the VEGAS Jacobian weight.
    #[cfg(test)]
    fn draw_point(&self, rng: &mut impl rand::RngCore, x: &mut [f64], ks: &mut [usize]) -> f64 {
        fill_uniforms(rng, x);
        self.draw_in_place(x, |dim, k| ks[dim] = k)
    }

    /// The draw itself, reporting each dimension's bin index to `record` — so a
    /// caller that needs the bins for grid refinement and one that needs only the
    /// point share a single definition of the sampling.
    ///
    /// `x` holds the point's `ndim` uniforms on entry and the point on return:
    /// each coordinate is read before it is overwritten.
    ///
    /// Generic over the scalar: on a lane pack each lane runs the `f64` draw's
    /// operations in its order on its own uniform, so it is that draw bit for
    /// bit, its bin index included.
    fn draw_in_place<F: Real>(&self, x: &mut [F], mut record: impl FnMut(usize, F::Index)) -> F {
        debug_assert_eq!(x.len(), self.ndim);
        let nbins = <F as Lanewise>::splat(self.nbins as f64);
        let mut wgt = F::one();
        for (dim, (xd, edges)) in x.iter_mut().zip(&self.xi).enumerate() {
            let pos = *xd * nbins;
            let k = pos.floor_index(self.nbins - 1);
            let r = pos - F::from_index(k);
            let lo = F::gather(edges, k);
            let hi = F::gather(edges, k.offset(1));
            *xd = lo + r * (hi - lo);
            wgt = wgt * (nbins * (hi - lo)); // Jacobian dx/du = bin_width, wgt = 1/p(x)
            record(dim, k);
        }
        wgt
    }

    /// Reshape the grid from one iteration's histogram, as its [`GridRule`]
    /// accumulated it.
    ///
    /// Each dimension is processed independently:
    /// 1. Normalize by expected hits per bin.
    /// 2. Apply Lepage's α-damping to smooth the importance function.
    /// 3. Smooth with nearest-neighbour averaging.
    /// 4. Under a bin-width bound, raise the importance to the density floor that
    ///    bound implies ([`GridRule::max_bin_width`]).
    /// 5. Redistribute bin edges so each new bin captures equal total weight.
    pub(crate) fn refine_grid(&mut self, d: &[Vec<f64>], neval: usize) {
        let nbins = self.nbins;
        let hits_per_bin = (neval / nbins).max(1) as f64;

        for (dim, d_dim) in d.iter().enumerate() {
            // Step 1: normalise by expected hits per bin.
            let m = map_bins(&Normalise { hits_per_bin }, [d_dim]);

            // Step 2: Lepage α-damping.
            let avg = (m.iter().sum::<f64>() / nbins as f64).max(MIN_IMPORTANCE);
            let m = map_bins(
                &Damp {
                    avg,
                    alpha: self.alpha,
                },
                [&m],
            );

            // Step 3: nearest-neighbour smoothing.
            let left: Vec<f64> = std::iter::once(0.0)
                .chain(m[..nbins - 1].iter().copied())
                .collect();
            let right: Vec<f64> = m[1..].iter().copied().chain(std::iter::once(0.0)).collect();
            let mut m = map_bins(&Smooth, [&left, &m, &right]);

            // Step 4: the bin-width bound.
            let bound = match &self.dim_bounds {
                Some(b) => b[dim].or(self.rule.max_bin_width),
                None => self.rule.max_bin_width,
            };
            if let Some(max_width) = bound {
                bound_bin_width(&mut m, &self.xi[dim], max_width);
            }

            // Step 5: redistribute bin edges.
            let total: f64 = m.iter().sum();
            let target = total / nbins as f64; // weight per new bin

            let mut new_xi = vec![0.0_f64; nbins + 1];
            new_xi[0] = 0.0;
            new_xi[nbins] = 1.0;

            let mut acc = 0.0_f64;
            let mut k_old = 0_usize;
            let mut k_new = 1_usize;

            while k_new < nbins {
                while acc < target && k_old < nbins {
                    acc += m[k_old];
                    k_old += 1;
                }
                // k_old has overshot by `overshoot`; interpolate within old bin k_old-1.
                let overshoot = acc - target;
                let old_width = self.xi[dim][k_old] - self.xi[dim][k_old - 1];
                let frac = overshoot / m[k_old - 1];
                new_xi[k_new] =
                    (self.xi[dim][k_old] - frac * old_width).clamp(new_xi[k_new - 1], 1.0);
                acc = overshoot;
                k_new += 1;
            }

            self.xi[dim] = new_xi;
        }
    }
}

impl<F: Real> FrozenSampler<F> for VegasGrid {
    fn ndim(&self) -> usize {
        self.ndim
    }

    fn draws_per_point(&self) -> usize {
        self.ndim
    }

    /// The weight an accept/reject pass over a frozen grid divides by: a point's
    /// full sampling weight is this Jacobian times the integrand there, so the
    /// per-point maximum of that product is what unweighting is normalised
    /// against.
    fn draw(&self, r: &[F], u: &mut [F]) -> F {
        u.copy_from_slice(r);
        self.draw_in_place(u, |_, _| {})
    }

    fn weight_factors(&self, u: &[f64]) -> Option<Vec<f64>> {
        Some(self.jacobian_factors(u))
    }
}

impl<F: Real> AdaptiveSampler<F> for VegasGrid {
    /// Each coordinate's bin, one per point `F` holds.
    type DrawRecord = F::Index;

    fn draw_recorded(&self, r: &[F], u: &mut [F], rec: &mut [F::Index]) -> F {
        u.copy_from_slice(r);
        self.draw_in_place(u, |dim, k| rec[dim] = k)
    }

    /// A grid holds at most `u16::MAX + 1` bins ([`VegasGrid::from_raw`]), so
    /// every lane's index fits the scalar record.
    fn unpack(&self, rec: &[F::Index], lane: usize, out: &mut [u16]) {
        for (o, k) in out.iter_mut().zip(rec) {
            *o = k.lane(lane) as u16;
        }
    }
}

impl Refine for VegasGrid {
    /// The bin a coordinate fell in. A grid holds at most `u16::MAX + 1` bins
    /// ([`VegasGrid::from_raw`]), so the index fits.
    type Record = u16;
    type Accumulator = BinHistogram;

    fn record_len(&self) -> usize {
        self.ndim
    }

    fn accumulator(&self) -> BinHistogram {
        BinHistogram::new(self)
    }

    fn accumulate(&self, acc: &mut BinHistogram, w: f64, rec: &[u16]) {
        acc.add(w, w * w, rec.iter().map(|&k| usize::from(k)));
    }

    fn merge(&self, acc: &mut BinHistogram, other: BinHistogram) {
        acc.merge(other);
    }

    fn refine(&mut self, acc: &BinHistogram, neval: usize) {
        self.refine_grid(&acc.finished(), neval);
    }
}

/// What one block draws in one iteration of a block-split adaptation.
///
/// A "block" is one grid sampled over its own coordinates — in the multichannel
/// integrand's case, one channel with the channel frozen. Blocks never share a
/// point, so a block's numbers depend on its own plan alone and on nothing about
/// how the blocks were scheduled.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BlockPlan {
    /// Points the block draws this iteration.
    pub(crate) neval: usize,
    /// How many points the block has already drawn in this run, which is where
    /// its generator seeks to. Iterations of one block must therefore be planned
    /// with a running total, not with `iteration × neval`, once `neval` varies.
    pub(crate) first_point: u64,
    /// The block's `ChaCha8Rng` stream id.
    pub(crate) stream: u64,
    /// Points one rayon task evaluates. Scheduling only — the result is
    /// identical at any chunk size, for the reasons [`adapt_blocks_iteration`]
    /// documents.
    pub(crate) chunk_size: usize,
}

/// One block's estimate from one iteration, with the refinement histogram that
/// iteration accumulated.
#[derive(Debug, Clone)]
pub(crate) struct BlockIteration<A> {
    /// The block's integral estimate over its own coordinates.
    pub(crate) integral: f64,
    /// Variance of that estimate (not of a single point).
    pub(crate) variance: f64,
    /// The block's estimate of `∫|f|`, from the same points as
    /// [`integral`](Self::integral) and formed the same way: where no value is
    /// negative, the same number to the bit.
    pub(crate) integral_abs: f64,
    /// Points whose integrand value was not exactly zero.
    ///
    /// For an integrand that returns a hard zero on every point its cuts reject —
    /// what a cut-first evaluation does — this counts the points that contributed
    /// to the estimate at all, and `accepted / neval` is the block's acceptance.
    /// An integrand whose support had interior zeros would be undercounted by
    /// them, a set a continuous draw hits with probability zero.
    pub(crate) accepted: usize,
    /// `Σwᵢ²` over the block's points, unscaled: with
    /// [`integral`](Self::integral) and the point count it is what an
    /// effective sample size `(Σw)²/Σw²` is formed from.
    pub(crate) sum_sq: f64,
    /// The iteration's accumulator, formed in point order: what
    /// [`AdaptiveSampler::refine`] reshapes the block's sampler from.
    pub(crate) acc: A,
    /// Per share of the block's window ([`ShareWindows`]), in window order,
    /// its `(estimate, variance)` from the same points; empty where no share
    /// was asked for, and once an `on_close` hook has taken them.
    pub(crate) shares: Vec<(f64, f64)>,
}

impl<A> BlockIteration<A> {
    /// The per-*point* variance this iteration measured, the quantity a Neyman
    /// allocation compares across blocks. The estimate's variance is this
    /// divided by the points behind it.
    pub(crate) fn point_variance(&self, neval: usize) -> f64 {
        self.variance * neval as f64
    }
}

/// Points per tile of [`adapt_blocks_iteration`]'s share sums: a chunk of a
/// run that accumulates shares holds a whole number of tiles.
pub(crate) const SHARE_TILE: usize = 256;

/// How many of the next `left` points, from point `at` of a block, lie in the
/// share tile `at` is in.
fn tile_len(at: usize, left: usize) -> usize {
    (SHARE_TILE - at % SHARE_TILE).min(left)
}

/// One chunk of [`adapt_blocks_iteration`]: its points' weighted values, their
/// draws' records (`record_len()` per point) and its share tiles.
struct ChunkOutput<R> {
    fvals: Vec<f64>,
    recs: Vec<R>,
    tiles: Vec<f64>,
}

/// How many points an integration hands its integrand at once.
///
/// A chunk's points are evaluated in packs of this many, handed to the
/// integrand [`LANE_WINDOW`] points at a time, in point order, and a chunk
/// whose length is not a multiple of the width ends in a pack padded with
/// copies of its first point, whose values are discarded.
/// A point's value depends on that point and on its share tile's earlier
/// points in draw order, never on how they are grouped
/// ([`ChannelIntegrand::value_in_channel_lanes`](crate::unweight::ChannelIntegrand::value_in_channel_lanes)),
/// so the grouping moves no value: what the width changes is only which
/// evaluation code runs.
///
/// A built binary evaluates one or four points at a time: no release target
/// has the 512-bit vectors a width of eight pays on, and each width is one
/// more instantiation of the whole evaluation chain. The lane code is generic
/// over the width, and the crate's own tests also run it at two and eight
/// (`Two`, `Eight`), which exist in test builds only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaneWidth {
    /// One point at a time, through the scalar evaluation.
    #[default]
    One,
    #[cfg(test)]
    Two,
    Four,
    #[cfg(test)]
    Eight,
}

impl LaneWidth {
    /// The points per group.
    pub fn lanes(self) -> usize {
        match self {
            Self::One => 1,
            #[cfg(test)]
            Self::Two => 2,
            Self::Four => 4,
            #[cfg(test)]
            Self::Eight => 8,
        }
    }

    /// The width of `lanes` points per group, if it is one an integration runs.
    pub fn from_lanes(lanes: usize) -> Option<Self> {
        match lanes {
            1 => Some(Self::One),
            #[cfg(test)]
            2 => Some(Self::Two),
            4 => Some(Self::Four),
            #[cfg(test)]
            8 => Some(Self::Eight),
            _ => None,
        }
    }
}

/// What [`adapt_blocks_iteration`] evaluates a block's points with: one
/// point at a time, or `N` at a time.
///
/// `S` is a chunk's state, built by the iteration's `init`. `parts` follows
/// [`adapt_blocks_iteration`]'s share contract: zeroed on entry, and left at
/// zero for a point of value zero.
pub(crate) trait PointEval<S>: Sync {
    /// Point `x` of `block`.
    fn point(&self, block: usize, state: &mut S, x: &[f64], parts: &mut [f64]) -> f64;

    /// A window of consecutive packs of `N` points of `block`, in point
    /// order: pack `p` is `x[p·d..(p + 1)·d]`, where `d = x.len() / out.len()`
    /// is the point's coordinate count, `x[p·d + i][k]` is coordinate `i` of
    /// its point `k`, `out[p][k]` receives that point's value and
    /// `parts[p·s + j][k]` its part `j`, where `s = parts.len() / out.len()`.
    /// The first `live` points are the window's, and only the last pack holds
    /// others: its lanes from `live` on copy its lane 0's coordinates,
    /// whatever they produce is discarded, and they must not advance `state`.
    ///
    /// A window holds at most [`LANE_WINDOW`] points of one chunk and never
    /// crosses a chunk boundary. The driver draws the points and pushes their
    /// values and parts in point order; whatever else a point changes in
    /// `state` or in the evaluator, the evaluator applies for the live points
    /// in point order, whatever grouping it evaluates them in, so neither the
    /// values nor the state depend on the window's size.
    ///
    /// The provided body evaluates the live points through
    /// [`point`](Self::point), in point order, and copies each pack's lane 0
    /// results into its padding.
    fn lanes<const N: usize>(
        &self,
        block: usize,
        state: &mut S,
        x: &[[f64; N]],
        live: usize,
        parts: &mut [[f64; N]],
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let packs = out.len();
        let (d, s) = (x.len() / packs, parts.len() / packs);
        let mut point = vec![0.0; d];
        let mut point_parts = vec![0.0; s];
        for (p, out) in out.iter_mut().enumerate() {
            let (x, parts) = (&x[p * d..(p + 1) * d], &mut parts[p * s..(p + 1) * s]);
            let pack_live = live.saturating_sub(p * N).min(N);
            for k in 0..pack_live {
                for (q, coord) in point.iter_mut().zip(x) {
                    *q = coord[k];
                }
                out[k] = self.point(block, state, &point, &mut point_parts);
                for (part, q) in parts.iter_mut().zip(&mut point_parts) {
                    part[k] = *q;
                    *q = 0.0;
                }
            }
            for k in pack_live..N {
                out[k] = out[0];
                for part in parts.iter_mut() {
                    part[k] = part[0];
                }
            }
        }
    }
}

/// A per-point closure as a [`PointEval`] with the provided lane body.
#[cfg(test)]
struct PerPoint<F>(F);

#[cfg(test)]
impl<S, F> PointEval<S> for PerPoint<F>
where
    F: Fn(usize, &mut S, &[f64], &mut [f64]) -> f64 + Sync,
{
    fn point(&self, block: usize, state: &mut S, x: &[f64], parts: &mut [f64]) -> f64 {
        (self.0)(block, state, x, parts)
    }
}

/// A chunk's results as its points arrive, in point order: the weighted values,
/// the draws' records and the share tiles.
struct ChunkSink<R> {
    out: ChunkOutput<R>,
    /// The tile being summed: `(Σ part·w, Σ (part·w)²)` per share of the
    /// block's window.
    tile: Vec<f64>,
    /// Points pushed so far.
    pushed: usize,
    len: usize,
    /// The parts each point's slice holds, whether or not the block writes them;
    /// zero where no share is summed.
    n_shares: usize,
    /// The parts of each point's slice the block's points can write
    /// ([`ShareWindows`]), the only ones summed.
    window: Range<usize>,
}

impl<R: Clone> ChunkSink<R> {
    fn new(len: usize, nrec: usize, n_shares: usize, window: Range<usize>) -> Self {
        let width = window.len();
        Self {
            out: ChunkOutput {
                fvals: Vec::with_capacity(len),
                recs: Vec::with_capacity(len * nrec),
                tiles: Vec::with_capacity(len.div_ceil(SHARE_TILE) * 2 * width),
            },
            tile: vec![0.0; 2 * width],
            pushed: 0,
            len,
            n_shares,
            window,
        }
    }

    /// The next point: its value, its draw's weight and records, and its parts,
    /// which are zeroed as they are summed.
    fn push(&mut self, value: f64, wgt: f64, rec: &[R], parts: &mut [f64]) {
        self.out.fvals.push(value * wgt);
        self.out.recs.extend_from_slice(rec);
        if self.n_shares > 0 {
            // A tile sum starts at +0.0 and so never holds -0.0, which makes
            // adding a zero point's +0.0 parts an exact no-op: skipping it
            // moves no bit.
            if value != 0.0 {
                debug_assert!(
                    parts[..self.window.start]
                        .iter()
                        .chain(&parts[self.window.end..])
                        .all(|&p| p == 0.0),
                    "a point wrote a share outside its block's window"
                );
                let in_window = &mut parts[self.window.clone()];
                for (acc, p) in self.tile.as_chunks_mut::<2>().0.iter_mut().zip(in_window) {
                    let w = *p * wgt;
                    acc[0] += w;
                    acc[1] += w * w;
                    *p = 0.0;
                }
            } else {
                debug_assert!(
                    parts.iter().all(|&p| p == 0.0),
                    "a point of value zero wrote a share"
                );
            }
            if (self.pushed + 1).is_multiple_of(SHARE_TILE) || self.pushed + 1 == self.len {
                self.out.tiles.extend_from_slice(&self.tile);
                self.tile.iter_mut().for_each(|t| *t = 0.0);
            }
        }
        self.pushed += 1;
    }
}

/// The most points an integration hands its integrand in one call at a lane
/// width ([`PointEval::lanes`]): whole packs, so an integrand can regroup the
/// points that survive its cuts across packs.
pub(crate) const LANE_WINDOW: usize = SHARE_TILE;

/// Draw and evaluate `sink`'s points in windows of `window` points (a
/// multiple of `N`, at most [`LANE_WINDOW`]), packs of `N`, each point drawn
/// from `rng` in point order as the scalar loop draws it, and each pushed in
/// point order.
///
/// A window holds points of this chunk only: it never reaches past the
/// chunk's last point, so the next chunk's points, drawn from their own
/// position in the stream and on their own state, never share a call with
/// these. Nor does it reach past the end of a share tile, each of which runs in
/// its own [`with_tile_memos`] scope; `first` is the chunk's first point in its
/// block. The last window of a tile is as short as the tile leaves it.
#[allow(clippy::too_many_arguments)]
fn run_lane_groups<const N: usize, G, S, E>(
    grid: &G,
    rng: &mut ChaCha8Rng,
    block: usize,
    first: usize,
    state: &mut S,
    eval: &E,
    window: usize,
    sink: &mut ChunkSink<G::Record>,
) where
    G: AdaptiveSampler<f64>,
    E: PointEval<S>,
    Lanes<N>: SupportedLanes<N>,
{
    const { assert!(LANE_WINDOW.is_multiple_of(8)) };
    assert!(
        window >= N && window.is_multiple_of(N) && window <= LANE_WINDOW,
        "a lane window of {window} points is not whole packs of {N} within {LANE_WINDOW}"
    );
    let packs = window / N;
    let (ndim, draws, nrec) = (grid.ndim(), grid.draws_per_point(), grid.record_len());
    let n_shares = sink.n_shares;
    let window_parts = sink.window.clone();
    let mut r = vec![0.0_f64; draws];
    let mut x = vec![0.0_f64; ndim];
    let mut drec = vec![G::DrawRecord::default(); nrec];
    let mut recs = vec![G::Record::default(); window * nrec];
    let mut xl = vec![[0.0_f64; N]; packs * ndim];
    let mut parts = vec![[0.0_f64; N]; packs * n_shares];
    let mut point_parts = vec![0.0_f64; n_shares];
    let mut wgt = vec![0.0_f64; window];
    let mut out = vec![[0.0_f64; N]; packs];
    while sink.pushed < sink.len {
        let tile_end = sink.pushed + tile_len(first + sink.pushed, sink.len - sink.pushed);
        with_tile_memos(|| {
            while sink.pushed < tile_end {
                let live = (tile_end - sink.pushed).min(window);
                let used = live.div_ceil(N);
                for i in 0..live {
                    let (p, k) = (i / N, i % N);
                    fill_uniforms(rng, &mut r);
                    wgt[i] = grid.draw_recorded(&r, &mut x, &mut drec);
                    grid.unpack(&drec, 0, &mut recs[i * nrec..(i + 1) * nrec]);
                    for (coord, &xi) in xl[p * ndim..(p + 1) * ndim].iter_mut().zip(&x) {
                        coord[k] = xi;
                    }
                }
                let tail = live - (used - 1) * N;
                for coord in &mut xl[(used - 1) * ndim..used * ndim] {
                    let first = coord[0];
                    coord[tail..].fill(first);
                }
                eval.lanes::<N>(
                    block,
                    state,
                    &xl[..used * ndim],
                    live,
                    &mut parts[..used * n_shares],
                    &mut out[..used],
                );
                debug_assert!(
                    parts[..used * n_shares]
                        .chunks(n_shares.max(1))
                        .all(|pack| pack[..window_parts.start]
                            .iter()
                            .chain(&pack[window_parts.end..])
                            .all(|part| part.iter().all(|&q| q == 0.0))),
                    "a point wrote a share outside its block's window"
                );
                for i in 0..live {
                    let (p, k) = (i / N, i % N);
                    let pack = &parts[p * n_shares..(p + 1) * n_shares];
                    for (q, part) in point_parts[window_parts.clone()]
                        .iter_mut()
                        .zip(&pack[window_parts.clone()])
                    {
                        *q = part[k];
                    }
                    sink.push(
                        out[p][k],
                        wgt[i],
                        &recs[i * nrec..(i + 1) * nrec],
                        &mut point_parts,
                    );
                }
                parts.fill([0.0; N]);
            }
        });
    }
}

/// One block's sums over the chunks of an iteration folded in so far, in
/// point order.
struct BlockSums<A> {
    acc: A,
    sum: f64,
    sum_abs: f64,
    sum2: f64,
    accepted: usize,
    share_sums: Vec<f64>,
}

impl<A> BlockSums<A> {
    /// Empty sums for a block whose share window is `width` parts wide.
    fn new<S: AdaptiveSampler<f64, Accumulator = A>>(sampler: &S, width: usize) -> Self {
        BlockSums {
            acc: sampler.accumulator(),
            sum: 0.0,
            sum_abs: 0.0,
            sum2: 0.0,
            accepted: 0,
            share_sums: vec![0.0; 2 * width],
        }
    }

    /// Fold in the block's next chunk.
    fn add<S: AdaptiveSampler<f64, Accumulator = A>>(
        &mut self,
        sampler: &S,
        chunk: &ChunkOutput<S::Record>,
        width: usize,
    ) {
        let k = sampler.record_len();
        for tile in chunk.tiles.chunks_exact(2 * width.max(1)) {
            for (acc, &t) in self.share_sums.iter_mut().zip(tile) {
                *acc += t;
            }
        }
        for (i, &fval) in chunk.fvals.iter().enumerate() {
            let fval2 = fval * fval;
            self.sum += fval;
            self.sum_abs += fval.abs();
            self.sum2 += fval2;
            self.accepted += usize::from(fval != 0.0);
            sampler.accumulate(&mut self.acc, fval, &chunk.recs[i * k..(i + 1) * k]);
        }
    }

    fn finish(self, neval: usize, width: usize) -> BlockIteration<A> {
        let (mean, variance) = moments(self.sum, self.sum2, neval);
        let (mean_abs, _) = moments(self.sum_abs, self.sum2, neval);
        debug_assert_eq!(self.share_sums.len(), 2 * width);
        BlockIteration {
            integral: mean,
            variance,
            integral_abs: mean_abs,
            accepted: self.accepted,
            sum_sq: self.sum2,
            acc: self.acc,
            shares: self
                .share_sums
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| moments(s[0], s[1], neval))
                .collect(),
        }
    }
}

/// The shares an iteration sums: each point fills a slice of `parts` values
/// ([`PointEval`]), and block `b`'s points can write only `windows[b]` of it.
/// Every part outside a block's window is exactly zero at each of its points,
/// so only the window is summed, carried and returned
/// ([`BlockIteration::shares`]): the dropped parts would add `+0.0` to sums that
/// start at `+0.0`. An empty `windows` gives every block the whole slice.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShareWindows<'a> {
    pub(crate) parts: usize,
    pub(crate) windows: &'a [Range<usize>],
}

impl ShareWindows<'_> {
    /// No shares summed.
    pub(crate) const NONE: ShareWindows<'static> = ShareWindows {
        parts: 0,
        windows: &[],
    };

    /// `parts` shares, every block's window the whole slice.
    #[cfg(test)]
    pub(crate) fn whole(parts: usize) -> ShareWindows<'static> {
        ShareWindows {
            parts,
            windows: &[],
        }
    }

    /// Block `block`'s window: empty where no share is summed.
    fn window(&self, block: usize) -> Range<usize> {
        if self.parts == 0 {
            0..0
        } else if self.windows.is_empty() {
            0..self.parts
        } else {
            let w = self.windows[block].clone();
            debug_assert!(w.end <= self.parts, "a share window past the parts");
            w
        }
    }
}

/// Bytes of chunk output one wave of [`adapt_blocks_iteration`] may hold.
///
/// A chunk returns every point's weighted value and draw records, and, where
/// shares are summed, `2 × n_shares` tile values per [`SHARE_TILE`] points. An
/// iteration's chunks all held at once grow with its point count, which a
/// convergence target can raise to hundreds of millions; folding each wave
/// before the next runs bounds them.
const WAVE_BYTES: usize = 256 << 20;

/// Tasks per wave of [`adapt_blocks_iteration`]: as many as keep the wave's
/// chunk outputs within `wave_bytes`, but never fewer than the pool has
/// threads. `point_bytes[b]` is what one point of block `b` leaves in its
/// chunk's output: its weighted value and its draw records.
fn wave_len(
    plans: &[BlockPlan],
    shares: ShareWindows,
    point_bytes: &[usize],
    tasks: usize,
    wave_bytes: usize,
) -> usize {
    let per_task = plans
        .iter()
        .enumerate()
        .map(|(b, p)| {
            let chunk = p.chunk_size.max(1);
            let tiles = chunk.div_ceil(SHARE_TILE) * 2 * shares.window(b).len() * size_of::<f64>();
            chunk * point_bytes[b] + tiles
        })
        .max()
        .unwrap_or(1)
        .max(1);
    (wave_bytes / per_task)
        .max(rayon::current_num_threads())
        .max(1)
        .min(tasks.max(1))
}

/// Run one iteration of every block, every block's chunks scheduled together
/// by `(block, chunk)`.
///
/// Each block's result is bit-for-bit one iteration of the sequential
/// [`VegasGrid::adapt`] on that block's grid, its single generator standing at
/// draw `plan.first_point · ndim` of stream `plan.stream` of `seed`, whatever
/// the chunk size and the rayon pool size. Two properties make that identity hold
/// rather than merely hold usually:
///
/// * **Draw addressing.** One point consumes exactly `ndim` 64-bit draws, so the
///   point at index `p` of the block's run (counting across iterations, as a
///   sequential generator does) starts at draw `p · ndim`. A chunk seeks straight
///   to its own first point instead of inheriting a predecessor's generator
///   state, which is what lets chunks run out of order without moving a point.
/// * **Accumulation order.** Chunks return their per-point weighted values and
///   bin indices; each block's sums and refinement histogram are then formed in
///   point order on one thread. Floating-point addition is not associative, so a
///   per-chunk partial sum would give a different — equally valid, but
///   different — grid at the next refinement, and from there a different point
///   sequence entirely.
///
/// Scheduling every block's chunks together, rather than one region per block,
/// changes only *when* the work runs: a narrow block alone could not fill the
/// pool. Nothing about a block's arithmetic can see the difference. The chunks
/// run in consecutive waves sized by [`WAVE_BYTES`], each folded into its
/// blocks' sums before the next starts, so the chunk outputs alive at once
/// (values, records and share tiles) are bounded whatever the number of blocks
/// or points; a wave boundary moves no point and no sum either.
///
/// `init` builds a block's per-chunk state from `(block, first global point of
/// the chunk)` — a substream of its own for any coordinates the integrand draws
/// beyond the grid's, positioned from that index — and `eval` evaluates a
/// block's points against it ([`PointEval`]), in windows of packs of `width`
/// ([`LaneWidth`]); [`LaneWidth::One`] evaluates every point through
/// [`PointEval::point`]. The grouping moves no draw and no sum: every point is
/// drawn, and its value pushed, in point order whatever the width. Grids are
/// **not** refined here: the caller decides whether another iteration follows
/// and refines from [`BlockIteration::hist`].
///
/// `shares` asks for further sums per block ([`ShareWindows`]): `eval` also
/// fills a zeroed slice of `shares.parts` parts of each point's value, leaving
/// every part at zero where the value is zero and every part outside the
/// block's window at zero always, and [`BlockIteration::shares`] carries each
/// part of the block's window: its estimate and variance from the same
/// weighted points as the block's own. The parts never reach the grid, so they are summed apart
/// from it, in an order no chunk size moves: per tile of [`SHARE_TILE`]
/// consecutive points of the block's iteration, then tile by tile in point
/// order. Every chunk but a block's last must therefore hold a whole number of
/// tiles, which is asserted where any share is asked for.
///
/// Each block's result is handed to `on_close` as soon as its last chunk is
/// folded in, before the next block's, in block order; what it takes out of the
/// result (its shares, say) is not held for the rest of the iteration.
#[allow(clippy::too_many_arguments)]
pub(crate) fn adapt_blocks_iteration<G, S, Init, E>(
    grids: &[G],
    plans: &[BlockPlan],
    seed: u64,
    shares: ShareWindows,
    width: LaneWidth,
    init: Init,
    eval: &E,
    on_close: impl FnMut(usize, &mut BlockIteration<G::Accumulator>),
) -> Vec<BlockIteration<G::Accumulator>>
where
    G: AdaptiveSampler<f64>,
    Init: Fn(usize, u64) -> S + Sync,
    E: PointEval<S>,
    S: Send,
{
    adapt_blocks_iteration_in_waves(
        grids,
        plans,
        seed,
        shares,
        WAVE_BYTES,
        width,
        LANE_WINDOW,
        init,
        eval,
        on_close,
    )
}

/// [`adapt_blocks_iteration`] with lane windows of `window` points, a multiple
/// of the width up to [`LANE_WINDOW`], in place of [`LANE_WINDOW`].
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn adapt_blocks_iteration_windowed<G, S, Init, E>(
    grids: &[G],
    plans: &[BlockPlan],
    seed: u64,
    n_shares: usize,
    width: LaneWidth,
    window: usize,
    init: Init,
    eval: &E,
) -> Vec<BlockIteration<G::Accumulator>>
where
    G: AdaptiveSampler<f64>,
    Init: Fn(usize, u64) -> S + Sync,
    E: PointEval<S>,
    S: Send,
{
    adapt_blocks_iteration_in_waves(
        grids,
        plans,
        seed,
        ShareWindows::whole(n_shares),
        WAVE_BYTES,
        width,
        window,
        init,
        eval,
        |_, _| {},
    )
}

/// [`adapt_blocks_iteration`] one point at a time, through the closure `f`.
#[cfg(test)]
pub(crate) fn adapt_blocks_iteration_points<G, S, Init, Fp>(
    grids: &[G],
    plans: &[BlockPlan],
    seed: u64,
    n_shares: usize,
    init: Init,
    f: Fp,
) -> Vec<BlockIteration<G::Accumulator>>
where
    G: AdaptiveSampler<f64>,
    Init: Fn(usize, u64) -> S + Sync,
    Fp: Fn(usize, &mut S, &[f64], &mut [f64]) -> f64 + Sync,
    S: Send,
{
    adapt_blocks_iteration(
        grids,
        plans,
        seed,
        ShareWindows::whole(n_shares),
        LaneWidth::One,
        init,
        &PerPoint(f),
        |_, _| {},
    )
}

/// [`adapt_blocks_iteration`] with its waves sized to hold at most
/// `wave_bytes` of chunk output ([`wave_len`]), and its lane windows of
/// `window` points.
#[allow(clippy::too_many_arguments)]
fn adapt_blocks_iteration_in_waves<G, S, Init, E>(
    grids: &[G],
    plans: &[BlockPlan],
    seed: u64,
    shares: ShareWindows,
    wave_bytes: usize,
    width: LaneWidth,
    window: usize,
    init: Init,
    eval: &E,
    mut on_close: impl FnMut(usize, &mut BlockIteration<G::Accumulator>),
) -> Vec<BlockIteration<G::Accumulator>>
where
    G: AdaptiveSampler<f64>,
    Init: Fn(usize, u64) -> S + Sync,
    E: PointEval<S>,
    S: Send,
{
    let n_shares = shares.parts;
    if n_shares > 0 {
        assert!(
            shares.windows.is_empty() || shares.windows.len() == plans.len(),
            "one share window per block: {} window(s), {} plan(s)",
            shares.windows.len(),
            plans.len()
        );
        for plan in plans {
            assert!(
                plan.chunk_size % SHARE_TILE == 0,
                "a chunk of {} points splits a share tile of {SHARE_TILE}",
                plan.chunk_size
            );
        }
    }
    assert_eq!(
        grids.len(),
        plans.len(),
        "one plan per grid: {} grid(s), {} plan(s)",
        grids.len(),
        plans.len()
    );
    // (block, chunk index within the block), block-major and ascending in chunk
    // index, so a block's chunk results come back contiguous and in point order.
    let tasks: Vec<(usize, usize)> = plans
        .iter()
        .enumerate()
        .flat_map(|(b, p)| {
            let nchunks = p.neval.div_ceil(p.chunk_size.max(1));
            (0..nchunks).map(move |c| (b, c))
        })
        .collect();

    let run_chunk = |task: usize, (b, c): (usize, usize)| -> ChunkOutput<G::Record> {
        worker_fault::at_task(task);
        let grid = &grids[b];
        let plan = &plans[b];
        let ndim = grid.ndim();
        let draws = grid.draws_per_point();
        let nrec = grid.record_len();
        let chunk_size = plan.chunk_size.max(1);
        let offset = c * chunk_size;
        let this_chunk = chunk_size.min(plan.neval - offset);
        let chunk_first = plan.first_point + offset as u64;

        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        rng.set_stream(plan.stream);
        rng.set_word_pos(u128::from(chunk_first) * draws as u128 * WORDS_PER_DRAW);

        let mut state = init(b, chunk_first);
        let mut sink = ChunkSink::new(this_chunk, nrec, n_shares, shares.window(b));
        match width {
            LaneWidth::One => {
                let mut r = vec![0.0_f64; draws];
                let mut x = vec![0.0_f64; ndim];
                let mut drec = vec![G::DrawRecord::default(); nrec];
                let mut rec = vec![G::Record::default(); nrec];
                let mut parts = vec![0.0_f64; n_shares];
                let mut done = 0;
                while done < this_chunk {
                    let tile = tile_len(offset + done, this_chunk - done);
                    with_tile_memos(|| {
                        for _ in 0..tile {
                            fill_uniforms(&mut rng, &mut r);
                            let wgt = grid.draw_recorded(&r, &mut x, &mut drec);
                            grid.unpack(&drec, 0, &mut rec);
                            let value = eval.point(b, &mut state, &x, &mut parts);
                            sink.push(value, wgt, &rec, &mut parts);
                        }
                    });
                    done += tile;
                }
            }
            #[cfg(test)]
            LaneWidth::Two => run_lane_groups::<2, _, _, _>(
                grid, &mut rng, b, offset, &mut state, eval, window, &mut sink,
            ),
            LaneWidth::Four => run_lane_groups::<4, _, _, _>(
                grid, &mut rng, b, offset, &mut state, eval, window, &mut sink,
            ),
            #[cfg(test)]
            LaneWidth::Eight => run_lane_groups::<8, _, _, _>(
                grid, &mut rng, b, offset, &mut state, eval, window, &mut sink,
            ),
        }
        sink.out
    };

    // The chunks run in waves of consecutive tasks, and each wave's results are
    // folded into their blocks' sums, in task order, before the next wave runs.
    // A block's chunks are consecutive tasks in ascending chunk order, so every
    // sum is formed in the point order a single collection of every chunk would
    // give it; a wave bounds how many chunks' outputs are alive at once.
    let point_bytes: Vec<usize> = grids
        .iter()
        .map(|g| size_of::<f64>() + g.record_len() * size_of::<G::Record>())
        .collect();
    let wave = wave_len(plans, shares, &point_bytes, tasks.len(), wave_bytes);
    let mut out = Vec::with_capacity(plans.len());
    // The sums of block `out.len()`, once one of its chunks has been folded in:
    // chunks arrive in block order, so every block before it is finished.
    let mut open: Option<BlockSums<G::Accumulator>> = None;
    let mut close_through =
        |end: usize, open: &mut Option<BlockSums<G::Accumulator>>, out: &mut Vec<_>| {
            while out.len() < end {
                let b = out.len();
                let width = shares.window(b).len();
                let sums = open
                    .take()
                    .unwrap_or_else(|| BlockSums::new(&grids[b], width));
                let mut block = sums.finish(plans[b].neval, width);
                on_close(b, &mut block);
                out.push(block);
            }
        };
    for (w, wave_tasks) in tasks.chunks(wave).enumerate() {
        let first = w * wave;
        let results: Vec<ChunkOutput<G::Record>> = wave_tasks
            .par_iter()
            .enumerate()
            .map(|(i, &task)| run_chunk(first + i, task))
            .collect();
        for (&(b, _), chunk) in wave_tasks.iter().zip(&results) {
            close_through(b, &mut open, &mut out);
            let width = shares.window(b).len();
            open.get_or_insert_with(|| BlockSums::new(&grids[b], width))
                .add(&grids[b], chunk, width);
        }
    }
    close_through(plans.len(), &mut open, &mut out);
    out
}

/// One iteration's estimate and its variance from the sums of its `neval`
/// weighted values `wᵢ`: the mean `Σwᵢ/n`, and `(Σwᵢ²/n − mean²)/(n − 1)`, the
/// variance of that mean, floored at zero against the cancellation.
pub(crate) fn moments(sum: f64, sum2: f64, neval: usize) -> (f64, f64) {
    let n = neval as f64;
    let mean = sum / n;
    let variance = ((sum2 / n - mean * mean) / (n - 1.0)).max(0.0);
    (mean, variance)
}

/// Combine per-iteration `(integral, variance)` pairs, the variances as
/// measured, under `rule`.
///
/// The estimate and its error floor every variance at [`f64::MIN_POSITIVE`], so
/// an inverse-variance weight stays finite. The χ²/dof is
/// [`chi2_per_dof_about`] the combined estimate over the variances as given, the
/// same statistic under either rule, since what it diagnoses is whether the
/// iterations agree, not how they were averaged.
pub(crate) fn combine_iterations(
    iter_results: &[(f64, f64)],
    rule: IterationCombination,
) -> VegasResult {
    let n = iter_results.len() as f64;
    let floored = || {
        iter_results
            .iter()
            .map(|&(i, v)| (i, v.max(f64::MIN_POSITIVE)))
    };
    let (integral, std_dev) = match rule {
        IterationCombination::Unweighted => {
            let integral = floored().map(|(i, _)| i).sum::<f64>() / n;
            let var: f64 = floored().map(|(_, v)| v).sum::<f64>();
            (integral, var.sqrt() / n)
        }
        IterationCombination::InverseVariance => {
            let weight: f64 = floored().map(|(_, v)| 1.0 / v).sum();
            let integral: f64 = floored().map(|(i, v)| i / v).sum::<f64>() / weight;
            (integral, (1.0 / weight).sqrt())
        }
    };
    VegasResult {
        integral,
        std_dev,
        chi2_per_dof: chi2_per_dof_about(iter_results, integral),
    }
}

/// The χ²/dof of a run's `k` iterations, `(integral, variance)` pairs, about
/// `center`, their mean: each residual over the variance it has, averaged,
///
/// `(1/k) Σ (Iᵢ − center)² / [σᵢ²(1 − 2/k) + m/k]`, `m` the median `σᵢ²`.
///
/// A residual `Iᵢ − Ī` carries the iteration's own error and the mean's, which
/// share `σᵢ²/k` twice over: its variance is `σᵢ²(1 − 2/k) + Σσⱼ²/k²`. Where
/// every iteration quotes the same error this is the textbook
/// `Σ(Iᵢ − Ī)²/σᵢ²/(k − 1)`, and where they quote similar ones it is close to
/// it. Dividing by `σᵢ²` alone leaves the mean's error out, and an iteration
/// quoting next to none (few points landed, all light) then sets the statistic
/// alone, at any size. Here its term is at most `k(Iᵢ − Ī)²/m`.
///
/// The mean's error is taken at the median `σᵢ²` and not as the mean quotes it,
/// because this is the statistic a heavy tail is read from. One iteration that
/// drew a far-out point quotes an error as large as its shift, and the mean
/// inherits both; against that error the quiet iterations agree with the mean,
/// and the run would read as consistent. The median does not move with one
/// iteration, so they read as many of their own errors away.
///
/// Only the iterations that quote a positive finite variance are counted, in
/// `k` as in the sum. One that quotes none had no accepted point, or points all
/// equal, and holds no measure of its own error. On a cut that passes a few
/// points in a million most iterations are of that kind, and each would put the
/// whole estimate over the error of a mean of hundreds of iterations. `None`
/// where fewer than two are left.
pub(crate) fn chi2_per_dof_about(iterations: &[(f64, f64)], center: f64) -> Option<f64> {
    let mut quoting: Vec<(f64, f64)> = iterations
        .iter()
        .copied()
        .filter(|&(_, v)| v > 0.0 && v.is_finite())
        .collect();
    let n = quoting.len();
    if n < 2 {
        return None;
    }
    quoting.sort_by(|a, b| a.1.total_cmp(&b.1));
    let median = 0.5 * (quoting[(n - 1) / 2].1 + quoting[n / 2].1);
    let k = n as f64;
    let sum: f64 = quoting
        .iter()
        .map(|&(i, v)| (i - center).powi(2) / (v * (1.0 - 2.0 / k) + median / k))
        .sum();
    Some(sum / k)
}

/// The χ²/dof of one channel's `k` iterations about `center`: the variance they
/// scatter with over the mean variance they quote,
/// `[Σ(Iᵢ − center)²/(k − 1)] / [Σσᵢ²/k]`, the ratio the convergence stop
/// widens a channel's variance by. Equal to [`chi2_per_dof_about`] where every
/// iteration quotes the same error.
///
/// A channel on the allocation's floor lands a point or two an iteration, and
/// most of its iterations can quote next to no error: the median is then as
/// small as the rest, and no form that divides by a typical iteration's variance
/// is bounded. This one is large only where the iterations scatter by more than
/// they quote between them. The cost is that one iteration quoting a large error
/// hides any disagreement smaller than it, which the run's own statistic is
/// there to show.
///
/// `None` below two iterations, and where they quote no positive finite variance
/// between them.
pub(crate) fn pooled_chi2_per_dof(iterations: &[(f64, f64)], center: f64) -> Option<f64> {
    let k = iterations.len() as f64;
    let quoted = iterations.iter().map(|&(_, v)| v).sum::<f64>() / k;
    (iterations.len() > 1 && quoted > 0.0 && quoted.is_finite()).then(|| {
        let scatter = iterations
            .iter()
            .map(|&(i, _)| (i - center).powi(2))
            .sum::<f64>()
            / (k - 1.0);
        scatter / quoted
    })
}

/// A one-grid integrator: [`VegasGrid::new`] and [`VegasGrid::adapt`] behind a
/// single owner, for callers that never serialize or reuse the grid.
pub struct Vegas {
    grid: VegasGrid,
}

impl Vegas {
    /// Create a new VEGAS integrator with a uniform initial grid.
    ///
    /// * `ndim`  – integration dimensions
    /// * `nbins` – bins per dimension (50–100 is typical)
    /// * `alpha` – grid-damping exponent (Lepage: 1.5)
    pub fn new(ndim: usize, nbins: usize, alpha: f64) -> Self {
        Vegas {
            grid: VegasGrid::new(ndim, nbins, alpha),
        }
    }

    /// Integrate `f` over `[0, 1]^ndim`, refining the grid between iterations
    /// and combining every iteration after the default warm-up.
    pub fn integrate(
        &mut self,
        f: impl FnMut(&[f64]) -> f64,
        neval: usize,
        niter: usize,
        rng: &mut impl Rng,
    ) -> VegasResult {
        Adapt::adapt(&mut self.grid, f, neval, niter, rng)
    }
}

// ── Unit tests ─────────────────────────────────────────────────────────────────

/// A fault point in the parallel adaptation, compiled into debug builds only.
///
/// With `VIBEGRAPH_FAULT_WORKER_PANIC` set to a number of milliseconds, the
/// first task of every adaptation iteration panics and every other task stalls
/// that long before its points: a worker panic beside long-running sibling
/// work, which is what a caller's handling of a worker panic has to survive.
/// Release builds, every shipped binary among them, compile it to nothing, so
/// no environment can reach it there; debug builds read the variable once.
mod worker_fault {
    #[cfg(debug_assertions)]
    pub(super) fn at_task(task: usize) {
        static STALL: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
        let stall = STALL.get_or_init(|| {
            std::env::var("VIBEGRAPH_FAULT_WORKER_PANIC")
                .ok()
                .and_then(|v| v.trim().parse().ok())
        });
        if let Some(ms) = *stall {
            if task == 0 {
                panic!("injected worker panic (VIBEGRAPH_FAULT_WORKER_PANIC)");
            }
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    }

    #[cfg(not(debug_assertions))]
    #[inline(always)]
    pub(super) fn at_task(_task: usize) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::adapt::{Adapt, Adaptation, DEFAULT_WARMUP_ITERS};
    use crate::sampler::{draw_from_rng, UniformSampler};

    fn warm(warmup: usize) -> Adaptation {
        Adaptation {
            warmup,
            ..Adaptation::default()
        }
    }
    use crate::phasespace::rng::SubStream;
    use rand::SeedableRng;

    fn seeded_rng() -> impl Rng {
        rand::rngs::StdRng::seed_from_u64(12345)
    }

    /// Asserts an adaptation recovered a known integral: within five of its own
    /// quoted standard deviations of `exact`, and quoting a relative error no
    /// larger than `max_rel`, so a gate cannot pass by quoting a wide one.
    fn assert_recovers(r: VegasResult, exact: f64, max_rel: f64, what: &str) {
        let pull = (r.integral - exact) / r.std_dev;
        assert!(
            pull.abs() < 5.0,
            "{what}: {:.6} ± {:.2e} vs exact {exact:.6} ({pull:.2}σ)",
            r.integral,
            r.std_dev
        );
        assert!(
            r.std_dev / exact.abs() < max_rel,
            "{what}: quoted relative error {:.2e}",
            r.std_dev / exact.abs()
        );
    }

    /// Constant integrand: ∫₀¹ 1 du = 1.
    #[test]
    fn test_constant() {
        let mut v = Vegas::new(1, 50, 1.5);
        let mut rng = seeded_rng();
        let r = v.integrate(|_| 1.0, 10_000, 5, &mut rng);
        assert_recovers(r, 1.0, 0.01, "constant");
    }

    /// Linear: ∫₀¹ 2u du = 1.
    #[test]
    fn test_linear() {
        let mut v = Vegas::new(1, 50, 1.5);
        let mut rng = seeded_rng();
        let r = v.integrate(|u| 2.0 * u[0], 10_000, 5, &mut rng);
        assert_recovers(r, 1.0, 0.01, "linear");
    }

    /// Quadratic: ∫₀¹ 3u² du = 1.
    #[test]
    fn test_quadratic() {
        let mut v = Vegas::new(1, 50, 1.5);
        let mut rng = seeded_rng();
        let r = v.integrate(|u| 3.0 * u[0] * u[0], 10_000, 5, &mut rng);
        assert_recovers(r, 1.0, 0.01, "quadratic");
    }

    /// Gaussian peak: ∫₀¹ exp(−(u−0.3)²/0.01) du = 0.1·(√π/2)·(erf(7)+erf(3)).
    ///
    /// Derivation: substitute t = (u−0.3)/0.1, du = 0.1·dt, limits t ∈ [−3, 7]:
    ///   = 0.1 · ∫₋₃⁷ exp(−t²) dt = 0.1 · (√π/2) · (erf(7) + erf(3))
    ///
    /// VEGAS should adapt to the peak and converge quickly.
    #[test]
    fn test_peaked() {
        let half_sqrt_pi = std::f64::consts::PI.sqrt() / 2.0;
        let exact = 0.1 * half_sqrt_pi * (libm::erf(7.0) + libm::erf(3.0));
        let mut v = Vegas::new(1, 50, 1.5);
        let mut rng = seeded_rng();
        let r = v.integrate(
            |u| (-(u[0] - 0.3).powi(2) / 0.01).exp(),
            50_000,
            10,
            &mut rng,
        );
        assert_recovers(r, exact, 0.01, "peaked");
    }

    /// 2D: ∫₀¹∫₀¹ (u + v) du dv = 1.
    #[test]
    fn test_2d() {
        let mut v = Vegas::new(2, 50, 1.5);
        let mut rng = seeded_rng();
        let r = v.integrate(|u| u[0] + u[1], 20_000, 5, &mut rng);
        assert_recovers(r, 1.0, 0.01, "2d");
    }

    /// Asserts a value sits within `1e-12` relative of a pinned golden.
    ///
    /// The goldens are exact bit patterns captured on one platform, but the
    /// grid refinement runs `ln`/`powf` through the system libm, and system
    /// libms legitimately disagree at the last ulp; through the `sum2/n −
    /// mean²` cancellation that shows up as a relative drift measured at
    /// ≤ 2.4e-15 in `std_dev` between the two platforms this suite runs on.
    /// The `1e-12` bound keeps ~400× headroom over that noise while sitting
    /// orders of magnitude below what any change to draw order, accumulation
    /// order, or the refinement algorithm produces (≥ 1e-6 in practice), so
    /// the golden still guards the refactor it was captured for.
    fn assert_matches_golden(got: f64, golden_bits: u64, what: &str) {
        let golden = f64::from_bits(golden_bits);
        let rel = ((got - golden) / golden).abs();
        assert!(
            rel < 1e-12,
            "{what}: got {got:.17e} ({:#018x}), golden {golden:.17e} ({golden_bits:#018x}), rel {rel:.2e}",
            got.to_bits()
        );
    }

    /// Pinned-seed regression golden for [`VegasGrid::adapt`]: any change to
    /// draw order, accumulation order or the refinement algorithm moves these
    /// values far beyond the golden tolerance. [`Vegas::integrate`] is the same
    /// call behind a wrapper.
    ///
    /// Driven at `warmup = 0` under the `1/σ²` combination, the configuration the
    /// bit patterns were captured in. The discard's own effect on a seed is
    /// pinned by [`test_warmup_discards_leading_iterations`].
    #[test]
    fn test_pinned_seed_regression_grid_adapt() {
        let mut grid = VegasGrid::new(2, 50, 1.5);
        let how = Adaptation {
            warmup: 0,
            combination: IterationCombination::InverseVariance,
        };
        let mut rng = rand::rngs::StdRng::seed_from_u64(999);
        let r = grid.adapt_with(how, |u| u[0] * u[0] + u[1], 5000, 4, &mut rng);
        assert_matches_golden(r.integral, 4605706486304428084, "integral");
        assert_matches_golden(r.std_dev, 4564401184564159150, "std_dev");
        assert_matches_golden(
            r.chi2_per_dof.expect("four kept iterations"),
            0x3feb_17ed_b19c_6d84,
            "chi2_per_dof",
        );
    }

    // ── Warm-up discard ─────────────────────────────────────────────────

    /// The discard changes nothing about sampling: the grid a run ends on, and
    /// the last iterations' estimates, are the ones a `warmup = 0` run of the
    /// same seed produced. What changes is which of them the combination sees.
    #[test]
    fn test_warmup_discards_leading_iterations() {
        let f = |u: &[f64]| (-(u[0] - 0.3).powi(2) / 0.01).exp() + u[1];

        // Per-iteration estimates, recovered by running 1..=niter iterations
        // from the same seed: iteration k's own (integral, σ) is what a
        // `warmup = k-1` run over k iterations reports as a single-iteration
        // combination.
        let per_iter: Vec<(f64, f64)> = (1..=6)
            .map(|k| {
                let mut grid = VegasGrid::new(2, 50, 1.5);
                let mut rng = rand::rngs::StdRng::seed_from_u64(4242);
                let r = grid.adapt_with(warm(k - 1), f, 4000, k, &mut rng);
                (r.integral, r.std_dev)
            })
            .collect();

        for rule in [
            IterationCombination::Unweighted,
            IterationCombination::InverseVariance,
        ] {
            for warmup in 0..6 {
                let mut grid = VegasGrid::new(2, 50, 1.5);
                let how = Adaptation {
                    warmup,
                    combination: rule,
                };
                let mut rng = rand::rngs::StdRng::seed_from_u64(4242);
                let got = grid.adapt_with(how, f, 4000, 6, &mut rng);
                let kept: Vec<(f64, f64)> = per_iter[warmup..]
                    .iter()
                    .map(|&(i, s)| (i, s * s))
                    .collect();
                let want = combine_iterations(&kept, rule);
                assert!(
                    (got.integral - want.integral).abs() <= 1e-12 * want.integral.abs(),
                    "{rule:?} warmup {warmup}: integral {} vs {}",
                    got.integral,
                    want.integral
                );
                assert!(
                    (got.std_dev - want.std_dev).abs() <= 1e-12 * want.std_dev,
                    "{rule:?} warmup {warmup}: std_dev {} vs {}",
                    got.std_dev,
                    want.std_dev
                );
            }
        }
    }

    /// The unweighted rule is the arithmetic mean of the surviving iterations,
    /// and quotes the error that mean actually has.
    #[test]
    fn test_unweighted_combination_is_the_arithmetic_mean() {
        let r = combine_iterations(
            &[(10.0, 1.0), (20.0, 4.0), (30.0, 4.0)],
            IterationCombination::Unweighted,
        );
        assert_eq!(r.integral, 20.0);
        assert!((r.std_dev - 9.0f64.sqrt() / 3.0).abs() < 1e-15, "{r:?}");

        // The same three iterations under Lepage's rule are pulled toward the
        // precise one, which is the correlation the default avoids.
        let w = combine_iterations(
            &[(10.0, 1.0), (20.0, 4.0), (30.0, 4.0)],
            IterationCombination::InverseVariance,
        );
        assert!((w.integral - 15.0).abs() < 1e-13, "{w:?}");
    }

    /// The grid a run trains does not depend on how many iterations the
    /// combination keeps — the discard is an estimator change, not a sampling
    /// change.
    #[test]
    fn test_warmup_leaves_the_trained_grid_untouched() {
        let f = |u: &[f64]| (-(u[0] - 0.7).powi(2) / 0.004).exp();
        let mut baseline = VegasGrid::new(1, 50, 1.5);
        let mut rng = rand::rngs::StdRng::seed_from_u64(31337);
        baseline.adapt_with(warm(0), f, 3000, 5, &mut rng);

        for warmup in [1usize, 3, 4] {
            let mut grid = VegasGrid::new(1, 50, 1.5);
            let mut rng = rand::rngs::StdRng::seed_from_u64(31337);
            grid.adapt_with(warm(warmup), f, 3000, 5, &mut rng);
            assert_eq!(grid.xi(), baseline.xi(), "warmup {warmup} moved the grid");
        }
    }

    /// A `warmup` at or above `niter` keeps the last iteration rather than
    /// combining nothing.
    #[test]
    fn test_warmup_clamped_to_leave_one_iteration() {
        let f = |u: &[f64]| 3.0 * u[0] * u[0];
        let mut clamped = VegasGrid::new(1, 50, 1.5);
        let mut rng = rand::rngs::StdRng::seed_from_u64(5);
        let got = clamped.adapt_with(warm(99), f, 5000, 4, &mut rng);

        let mut last_only = VegasGrid::new(1, 50, 1.5);
        let mut rng = rand::rngs::StdRng::seed_from_u64(5);
        let want = last_only.adapt_with(warm(3), f, 5000, 4, &mut rng);

        assert!(got.integral.is_finite() && got.std_dev.is_finite());
        assert_eq!(got.integral.to_bits(), want.integral.to_bits());
        assert_eq!(got.std_dev.to_bits(), want.std_dev.to_bits());
        assert_eq!(got.chi2_per_dof, None);
    }

    /// A defined χ²/dof prints under the caller's format; an undefined one
    /// prints `n/a` at the caller's width, never a number.
    #[test]
    fn an_undefined_chi2_prints_as_not_a_number() {
        assert_eq!(format!("{:.3}", Chi2PerDof(Some(1.02))), "1.020");
        assert_eq!(format!("{:6.2}", Chi2PerDof(Some(1.0))), "  1.00");
        assert_eq!(format!("{:.3}", Chi2PerDof(None)), "n/a");
        assert_eq!(format!("{:6.2}", Chi2PerDof(None)), "   n/a");
    }

    /// A per-role bin-width bound is a run-time knob, not part of a stored
    /// grid: the wire format of a grid built with overrides is the plain
    /// grid's, and a round-trip carries the edges.
    #[test]
    fn test_role_bounds_are_not_serialized() {
        let roles = [CoordRole::Invariant, CoordRole::Polar];
        let grid = VegasConfig::new(1.5)
            .with_role_bound(CoordRole::Polar, 4.0)
            .grid(&roles);
        let bytes = bincode::serialize(&grid).expect("bincode serialize");
        let back: VegasGrid = bincode::deserialize(&bytes).expect("bincode deserialize");
        assert_eq!(back.xi(), grid.xi());

        let plain = VegasConfig::new(1.5).grid(&roles);
        assert_eq!(
            bytes,
            bincode::serialize(&plain).expect("bincode serialize"),
            "a role bound reached the wire format"
        );
    }

    // ── Serde round-trip / validation ───────────────────────────────────

    #[test]
    fn test_serde_roundtrip_bincode() {
        let mut grid = VegasGrid::new(2, 20, 1.5);
        let mut rng = seeded_rng();
        grid.adapt(|u| u[0] + u[1], 2_000, 3, &mut rng);

        let bytes = bincode::serialize(&grid).expect("bincode serialize");
        let restored: VegasGrid = bincode::deserialize(&bytes).expect("bincode deserialize");
        assert_eq!(restored.ndim(), grid.ndim());
        assert_eq!(restored.nbins(), grid.nbins());
        assert_eq!(restored.alpha(), grid.alpha());
        assert_eq!(restored.xi(), grid.xi());
    }

    #[test]
    fn test_serde_roundtrip_json() {
        let mut grid = VegasGrid::new(2, 20, 1.5);
        let mut rng = seeded_rng();
        grid.adapt(|u| u[0] + u[1], 2_000, 3, &mut rng);

        let json = serde_json::to_string(&grid).expect("json serialize");
        let restored: VegasGrid = serde_json::from_str(&json).expect("json deserialize");
        assert_eq!(restored.ndim(), grid.ndim());
        assert_eq!(restored.nbins(), grid.nbins());
        assert_eq!(restored.alpha(), grid.alpha());
        assert_eq!(restored.xi(), grid.xi());
    }

    #[test]
    fn test_from_raw_rejects_non_monotone() {
        let err = VegasGrid::from_raw(1, 3, 1.5, vec![vec![0.0, 0.9, 0.5, 1.0]]).unwrap_err();
        assert!(matches!(err, VegasGridError::NonMonotone { .. }));
    }

    #[test]
    fn test_from_raw_rejects_bad_endpoint() {
        let err = VegasGrid::from_raw(1, 2, 1.5, vec![vec![0.1, 0.5, 1.0]]).unwrap_err();
        assert!(matches!(err, VegasGridError::BadEndpoint { .. }));

        let err = VegasGrid::from_raw(1, 2, 1.5, vec![vec![0.0, 0.5, 0.9]]).unwrap_err();
        assert!(matches!(err, VegasGridError::BadEndpoint { .. }));
    }

    #[test]
    fn test_from_raw_rejects_shape_mismatch() {
        let err = VegasGrid::from_raw(2, 2, 1.5, vec![vec![0.0, 0.5, 1.0]]).unwrap_err();
        assert!(matches!(err, VegasGridError::ShapeMismatch { .. }));
    }

    #[test]
    fn test_from_raw_rejects_bin_count_mismatch() {
        let err = VegasGrid::from_raw(1, 3, 1.5, vec![vec![0.0, 0.5, 1.0]]).unwrap_err();
        assert!(matches!(err, VegasGridError::BinCountMismatch { .. }));
    }

    #[test]
    fn test_from_raw_rejects_zero_dims_or_bins() {
        assert!(matches!(
            VegasGrid::from_raw(0, 2, 1.5, vec![]).unwrap_err(),
            VegasGridError::ZeroDims
        ));
        assert!(matches!(
            VegasGrid::from_raw(1, 0, 1.5, vec![vec![]]).unwrap_err(),
            VegasGridError::ZeroBins
        ));
    }

    /// Mirrors `VegasGridRaw`'s field order/types so a corrupt payload can
    /// be constructed without going through the validating constructor.
    #[derive(Serialize)]
    struct RawGridForTest {
        ndim: usize,
        nbins: usize,
        alpha: f64,
        xi: Vec<Vec<f64>>,
    }

    #[test]
    fn test_deserialize_rejects_corrupt_bincode() {
        let bad = RawGridForTest {
            ndim: 1,
            nbins: 3,
            alpha: 1.5,
            xi: vec![vec![0.0, 0.9, 0.5, 1.0]], // non-monotone
        };
        let bytes = bincode::serialize(&bad).unwrap();
        let result: Result<VegasGrid, _> = bincode::deserialize(&bytes);
        assert!(result.is_err());
    }

    #[test]
    fn test_deserialize_rejects_corrupt_json() {
        let json = r#"{"ndim":1,"nbins":3,"alpha":1.5,"xi":[[0.0,0.9,0.5,1.0]]}"#;
        let result: Result<VegasGrid, _> = serde_json::from_str(json);
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("increasing") || err.contains("monoton"),
            "unexpected error message: {err}"
        );
    }

    // ── Frozen-grid sampling vs adapt-phase estimate ────────────────────

    #[test]
    fn test_frozen_agrees_with_adapt() {
        let mut grid = VegasGrid::new(1, 50, 1.5);
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let adapt_result = grid.adapt(|u| 3.0 * u[0] * u[0], 20_000, 8, &mut rng);

        let mut frozen_rng = rand::rngs::StdRng::seed_from_u64(1234);
        let frozen_result = grid.sample_frozen(|u| 3.0 * u[0] * u[0], 50_000, &mut frozen_rng);

        assert!(
            (adapt_result.integral - 1.0).abs() < 0.02,
            "adapt: {:.6}",
            adapt_result.integral
        );
        assert!(
            (frozen_result.integral - 1.0).abs() < 0.02,
            "frozen: {:.6}",
            frozen_result.integral
        );
        let combined_err = (adapt_result.std_dev.powi(2) + frozen_result.std_dev.powi(2)).sqrt();
        assert!(
            (adapt_result.integral - frozen_result.integral).abs() < 5.0 * combined_err,
            "adapt {:.6} vs frozen {:.6}, combined_err {:.6}",
            adapt_result.integral,
            frozen_result.integral,
            combined_err
        );
    }

    // ── Batched vs unbatched bit-identity ───────────────────────────────

    #[test]
    fn test_adapt_batched_matches_unbatched() {
        let seed = 42;
        let f = |u: &[f64]| u[0] * u[0] + 2.0 * u[1];

        let mut grid_scalar = VegasGrid::new(2, 30, 1.5);
        let mut rng_scalar = rand::rngs::StdRng::seed_from_u64(seed);
        let r_scalar = grid_scalar.adapt(f, 4000, 3, &mut rng_scalar);

        for batch_size in [2usize, 7, 64, 4000] {
            let mut grid_batched = VegasGrid::new(2, 30, 1.5);
            let mut rng_batched = rand::rngs::StdRng::seed_from_u64(seed);
            let r_batched = grid_batched.adapt_batched(
                Adaptation::default(),
                |points, out| {
                    for (p, o) in points.iter().zip(out.iter_mut()) {
                        *o = f(p.u);
                    }
                },
                4000,
                3,
                batch_size,
                &mut rng_batched,
            );
            assert_eq!(
                r_scalar.integral.to_bits(),
                r_batched.integral.to_bits(),
                "batch_size={batch_size}"
            );
            assert_eq!(
                r_scalar.std_dev.to_bits(),
                r_batched.std_dev.to_bits(),
                "batch_size={batch_size}"
            );
            assert_eq!(
                grid_scalar.xi(),
                grid_batched.xi(),
                "batch_size={batch_size}"
            );
        }
    }

    #[test]
    fn test_sample_frozen_batched_matches_unbatched() {
        let grid = VegasGrid::new(1, 40, 1.5);
        let f = |u: &[f64]| (u[0] - 0.5).abs();
        let seed = 314;

        let mut rng_scalar = rand::rngs::StdRng::seed_from_u64(seed);
        let r_scalar = grid.sample_frozen(f, 3000, &mut rng_scalar);

        for batch_size in [1usize, 8, 3000] {
            let mut rng_batched = rand::rngs::StdRng::seed_from_u64(seed);
            let r_batched = grid.sample_frozen_batched(
                IterationCombination::default(),
                |points, out| {
                    for (p, o) in points.iter().zip(out.iter_mut()) {
                        *o = f(p.u);
                    }
                },
                3000,
                batch_size,
                &mut rng_batched,
            );
            assert_eq!(
                r_scalar.integral.to_bits(),
                r_batched.integral.to_bits(),
                "batch_size={batch_size}"
            );
        }
    }

    // ── Thread-count bit-identity ────────────────────────────────────────

    fn run_with_threads<T>(nthreads: usize, work: impl FnOnce() -> T + Send) -> T
    where
        T: Send,
    {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(nthreads)
            .build()
            .unwrap();
        pool.install(work)
    }

    /// The public per-point draw reproduces the sampling `sample_frozen` performs
    /// internally: same points, and a mean of `weight · f` equal to the frozen
    /// pass's integral. A `draw` that diverged from the internal one would make an
    /// accept/reject pass sample a different density than the integral it is
    /// normalised against.
    #[test]
    fn test_draw_matches_sample_frozen() {
        let mut grid = VegasGrid::new(2, 40, 1.5);
        let mut warm = rand::rngs::StdRng::seed_from_u64(5);
        grid.adapt(|u| 3.0 * u[0] * u[0] + u[1], 5_000, 5, &mut warm);

        let f = |u: &[f64]| 3.0 * u[0] * u[0] + u[1];
        let n = 20_000;

        let mut rng_frozen = rand::rngs::StdRng::seed_from_u64(31);
        let frozen = grid.sample_frozen(f, n, &mut rng_frozen);

        let mut rng_draw = rand::rngs::StdRng::seed_from_u64(31);
        let mut x = vec![0.0; grid.ndim()];
        let mut sum = 0.0;
        for _ in 0..n {
            let w = draw_from_rng(&grid, &mut rng_draw, &mut x);
            sum += w * f(&x);
        }
        assert_eq!((sum / n as f64).to_bits(), frozen.integral.to_bits());
    }

    /// The per-dimension Jacobian factors at a drawn point multiply to the
    /// Jacobian the draw returned, on an adapted, non-uniform grid.
    #[test]
    fn test_jacobian_factors_rebuild_the_draw() {
        let mut grid = VegasGrid::new(3, 40, 1.5);
        let mut warm = rand::rngs::StdRng::seed_from_u64(5);
        grid.adapt(
            |u| (-(u[0] - 0.3).powi(2) / 0.01).exp() * (1.0 + u[1]) / (0.01 + u[2]),
            5_000,
            5,
            &mut warm,
        );
        let mut rng = rand::rngs::StdRng::seed_from_u64(31);
        let mut x = vec![0.0; grid.ndim()];
        let mut spread = (f64::INFINITY, 0.0f64);
        for _ in 0..2_000 {
            let w = draw_from_rng(&grid, &mut rng, &mut x);
            let factors = grid.jacobian_factors(&x);
            let product: f64 = factors.iter().product();
            assert!(
                (product - w).abs() <= 1e-12 * w,
                "{product} vs {w} at {x:?}"
            );
            spread = (spread.0.min(w), spread.1.max(w));
        }
        assert!(
            spread.1 > 10.0 * spread.0,
            "the grid did not adapt: {spread:?}"
        );
    }

    // ── Seeked-substream parallelism: identical to the sequential form ───

    /// A point consumes exactly `ndim` 64-bit draws — the arithmetic the seeked
    /// parallel path addresses chunks with. Pinned directly on the generator
    /// rather than inferred, because a change in how `rand` renders an `f64`
    /// would silently shift every chunk's starting point.
    #[test]
    fn test_a_point_costs_ndim_draws() {
        for ndim in 1..5 {
            let grid = VegasGrid::new(ndim, 32, 1.5);
            let mut rng = ChaCha8Rng::seed_from_u64(9);
            rng.set_stream(3);
            rng.set_word_pos(0);
            let mut x = vec![0.0; ndim];
            let mut ks = vec![0_usize; ndim];
            for point in 1..4_u128 {
                grid.draw_point(&mut rng, &mut x, &mut ks);
                assert_eq!(
                    rng.get_word_pos(),
                    point * ndim as u128 * WORDS_PER_DRAW,
                    "ndim={ndim}"
                );
            }
        }
    }

    /// The seeked parallel adaptation is the sequential one, bit for bit, at any
    /// chunk size and any pool size — the property that lets the validation layer
    /// run single-threaded and still measure what the parallel CLI produces.
    #[test]
    fn test_adapt_parallel_seeded_is_the_sequential_adapt() {
        let f = |u: &[f64]| (u[0] * 3.0).exp() * (1.0 + u[1]) / (0.05 + u[2]);
        let seed = 0x5EED_1;
        let stream = 0xC7A0_0000;
        let (neval, niter) = (4000, 5);

        let mut grid_seq = VegasGrid::new(3, 64, 1.5);
        let mut seq_extra = SubStream::from_stream(seed, 0x5CA1_0000);
        let mut seq_tail = [0.0_f64; 2];
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        rng.set_stream(stream);
        rng.set_word_pos(0);
        let r_seq = grid_seq.adapt(
            |u| {
                seq_extra.fill_uniforms(&mut seq_tail);
                f(u) * (1.0 + seq_tail[0] + seq_tail[1])
            },
            neval,
            niter,
            &mut rng,
        );

        for nthreads in [1, 3, 8] {
            for chunk in [1, 7, 512, neval, neval * 2] {
                let r_par = run_with_threads(nthreads, || {
                    let mut grid = VegasGrid::new(3, 64, 1.5);
                    let r = grid.adapt_parallel_seeded(
                        Adaptation::default(),
                        |first| (SubStream::new(seed, 0x5CA1_0000, first * 2), [0.0_f64; 2]),
                        |(extra, tail), u| {
                            extra.fill_uniforms(tail);
                            f(u) * (1.0 + tail[0] + tail[1])
                        },
                        neval,
                        niter,
                        seed,
                        stream,
                        chunk,
                    );
                    (r, grid)
                });
                assert_eq!(
                    r_par.0.integral.to_bits(),
                    r_seq.integral.to_bits(),
                    "integral at {nthreads} threads, chunk {chunk}"
                );
                assert_eq!(
                    r_par.0.std_dev.to_bits(),
                    r_seq.std_dev.to_bits(),
                    "std_dev at {nthreads} threads, chunk {chunk}"
                );
                assert_eq!(
                    r_par.0.chi2_per_dof.map(f64::to_bits),
                    r_seq.chi2_per_dof.map(f64::to_bits),
                    "chi2 at {nthreads} threads, chunk {chunk}"
                );
                // The trained grid, not only the estimate: a refinement fed
                // differently-rounded histograms would still agree on the first
                // iteration's integral and diverge from there.
                for (dim, (a, b)) in r_par.1.xi().iter().zip(grid_seq.xi()).enumerate() {
                    for (k, (ea, eb)) in a.iter().zip(b).enumerate() {
                        assert_eq!(
                            ea.to_bits(),
                            eb.to_bits(),
                            "edge {k} of dim {dim} at {nthreads} threads, chunk {chunk}"
                        );
                    }
                }
            }
        }
    }

    /// The `(block, chunk)` scheduler is the per-block sequential adaptation,
    /// bit for bit, at any chunk size and pool size.
    ///
    /// Three blocks of deliberately unequal width — one of them narrow enough
    /// that on its own it could not fill a pool — driven iteration-major through
    /// one parallel region per iteration, against each block adapted on its own
    /// by the sequential `adapt` over one generator. Both the estimates and the
    /// trained grids must agree exactly: a histogram summed in a different order
    /// would still match on the first iteration and diverge from the second.
    #[test]
    fn test_adapt_blocks_iteration_is_the_per_block_adaptation() {
        let f = |b: usize, u: &[f64]| {
            (u[0] * (2.0 + b as f64)).exp() * (1.0 + u[1]) / (0.05 + u[2] + 0.1 * b as f64)
        };
        let seed = 0x5EED_B10C;
        let streams = [0xC7A0_0000_u64, 0xC7A0_0001, 0xC7A0_0002];
        let nevals = [4000_usize, 517, 1300];
        let niter = 5;
        let ndim = 3;

        let mut want_results = Vec::new();
        let mut want_grids = Vec::new();
        for b in 0..3 {
            let mut grid = VegasGrid::new(ndim, 64, 1.5);
            let mut extra = SubStream::from_stream(seed, 0x5CA1_0000 + b as u64);
            let mut tail = [0.0_f64; 2];
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(streams[b]);
            rng.set_word_pos(0);
            let r = grid.adapt(
                |u| {
                    extra.fill_uniforms(&mut tail);
                    f(b, u) * (1.0 + tail[0] + tail[1])
                },
                nevals[b],
                niter,
                &mut rng,
            );
            want_results.push(r);
            want_grids.push(grid);
        }

        for nthreads in [1, 3, 8] {
            for chunk in [1, 7, 512, 4000, 9000] {
                let (got_results, got_grids) = run_with_threads(nthreads, || {
                    let mut grids: Vec<VegasGrid> =
                        (0..3).map(|_| VegasGrid::new(ndim, 64, 1.5)).collect();
                    let mut drawn = [0_u64; 3];
                    let mut kept: Vec<Vec<(f64, f64)>> = vec![Vec::new(); 3];
                    for iter_idx in 0..niter {
                        let plans: Vec<BlockPlan> = (0..3)
                            .map(|b| BlockPlan {
                                neval: nevals[b],
                                first_point: drawn[b],
                                stream: streams[b],
                                chunk_size: chunk,
                            })
                            .collect();
                        let out = adapt_blocks_iteration_points(
                            &grids,
                            &plans,
                            seed,
                            0,
                            |b, first| {
                                (
                                    SubStream::new(seed, 0x5CA1_0000 + b as u64, first * 2),
                                    [0.0_f64; 2],
                                )
                            },
                            |b, (extra, tail): &mut (SubStream, [f64; 2]), u, _| {
                                extra.fill_uniforms(tail);
                                f(b, u) * (1.0 + tail[0] + tail[1])
                            },
                        );
                        for b in 0..3 {
                            drawn[b] += nevals[b] as u64;
                            if iter_idx >= DEFAULT_WARMUP_ITERS {
                                kept[b].push((out[b].integral, out[b].variance));
                            }
                            if iter_idx + 1 < niter {
                                grids[b].refine(&out[b].acc, nevals[b]);
                            }
                        }
                    }
                    let results: Vec<VegasResult> = kept
                        .iter()
                        .map(|k| combine_iterations(k, IterationCombination::default()))
                        .collect();
                    (results, grids)
                });

                for b in 0..3 {
                    let (g, w) = (&got_results[b], &want_results[b]);
                    assert_eq!(
                        g.integral.to_bits(),
                        w.integral.to_bits(),
                        "block {b} integral at {nthreads} threads, chunk {chunk}"
                    );
                    assert_eq!(
                        g.std_dev.to_bits(),
                        w.std_dev.to_bits(),
                        "block {b} std_dev at {nthreads} threads, chunk {chunk}"
                    );
                    assert_eq!(
                        g.chi2_per_dof.map(f64::to_bits),
                        w.chi2_per_dof.map(f64::to_bits),
                        "block {b} chi2 at {nthreads} threads, chunk {chunk}"
                    );
                    for (dim, (a, e)) in
                        got_grids[b].xi().iter().zip(want_grids[b].xi()).enumerate()
                    {
                        for (k, (ea, eb)) in a.iter().zip(e).enumerate() {
                            assert_eq!(
                                ea.to_bits(),
                                eb.to_bits(),
                                "block {b} edge {k} of dim {dim} at {nthreads} threads, chunk {chunk}"
                            );
                        }
                    }
                }
            }
        }
    }

    // ── Grid rules ──────────────────────────────────────────────────────

    /// Each setting alone on the unbounded rule, and MadEvent's pair; none of
    /// them is the default rule.
    fn non_default_rules() -> [GridRule; 4] {
        [
            GridRule {
                weight: BinWeight::Absolute,
                ..GridRule::UNBOUNDED
            },
            GridRule {
                acceptance_rescale: true,
                ..GridRule::UNBOUNDED
            },
            GridRule {
                weight: BinWeight::Absolute,
                acceptance_rescale: true,
                ..GridRule::UNBOUNDED
            },
            GridRule {
                max_bin_width: Some(4.0),
                ..GridRule::UNBOUNDED
            },
        ]
    }

    /// A unit-height integrand that the "cuts" reject over most of the strip
    /// `u₀ > 0.75`: there only `|u₁ − ½| < 0.02` passes, a 4% acceptance, the
    /// shape of a large lepton-pair rapidity under a lepton-rapidity cut. The
    /// integral is `0.75 + 0.25 · 0.04 = 0.76`.
    fn low_acceptance_strip(u: &[f64]) -> f64 {
        if u[0] < 0.75 || (u[1] - 0.5).abs() < 0.02 {
            1.0
        } else {
            0.0
        }
    }
    const STRIP_INTEGRAL: f64 = 0.76;

    /// The histogram each rule hands the refinement, replayed by hand from the
    /// same draws: `(f·w)²` or `|f·w|` per bin, and under the acceptance rescale
    /// each bin times `min(N_acc / n_acc(bin), 10⁴)`, a bin with nothing accepted
    /// left as it is.
    #[test]
    fn test_rule_histograms_are_the_hand_replayed_ones() {
        let mut rules = vec![GridRule::default(), GridRule::UNBOUNDED];
        rules.extend(non_default_rules());
        for rule in rules {
            let grid = VegasGrid::new(2, 8, 1.5).with_rule(rule);
            let neval = 3000;
            let mut rng = seeded_rng();
            let (_, _, got) = grid.adapt_iteration(low_acceptance_strip, neval, &mut rng);
            let got = got.finished();

            let mut rng = seeded_rng();
            let mut want = vec![vec![0.0_f64; 8]; 2];
            let mut hits = vec![vec![0_u64; 8]; 2];
            let mut total = 0_u64;
            let (mut x, mut ks) = ([0.0_f64; 2], [0_usize; 2]);
            for _ in 0..neval {
                let w = grid.draw_point(&mut rng, &mut x, &mut ks);
                let fw = low_acceptance_strip(&x) * w;
                let v = match rule.weight {
                    BinWeight::Squared => fw * fw,
                    BinWeight::Absolute => fw.abs(),
                };
                total += u64::from(fw != 0.0);
                for dim in 0..2 {
                    want[dim][ks[dim]] += v;
                    hits[dim][ks[dim]] += u64::from(fw != 0.0);
                }
            }
            if rule.acceptance_rescale {
                for dim in 0..2 {
                    for k in 0..8 {
                        if hits[dim][k] > 0 {
                            want[dim][k] *= (total as f64 / hits[dim][k] as f64).min(1.0e4);
                        }
                    }
                }
            }
            for dim in 0..2 {
                for k in 0..8 {
                    assert_eq!(
                        got[dim][k].to_bits(),
                        want[dim][k].to_bits(),
                        "{rule:?}: bin {k} of dim {dim}"
                    );
                }
            }
        }
    }

    /// The rescale is capped at MadEvent's `10⁴`: one accepted point in a bin out
    /// of 30 000 accepted would otherwise multiply it by 30 000. The cap is written
    /// out rather than read from [`MAX_ACCEPTANCE_RESCALE`], so a change to the
    /// constant fails here.
    #[test]
    fn test_acceptance_rescale_is_capped() {
        let grid = VegasGrid::new(1, 2, 1.5).with_rule(GridRule {
            acceptance_rescale: true,
            ..GridRule::default()
        });
        let mut hist = BinHistogram::new(&grid);
        hist.add(2.0, 4.0, std::iter::once(0));
        for _ in 0..29_999 {
            hist.add(1.0, 1.0, std::iter::once(1));
        }
        hist.add(0.0, 0.0, std::iter::once(0));
        let got = hist.finished();
        assert_eq!(got[0][0], 4.0 * 1.0e4);
        assert_eq!(got[0][1], 29_999.0 * (30_000.0 / 29_999.0));
    }

    /// Under a bound of `K`, no refined bin is wider than `K/nbins` however hard
    /// the integrand pulls, and on this integrand the unbounded rule does make
    /// wider ones — so the bound is binding, not vacuous. The widest bin also
    /// reaches `K/nbins`: the integrand's flat tails span many bins, so new bins
    /// fall wholly inside the raised floor, where the density is exactly `ρ` and
    /// the width exactly `K/nbins`. A bound tighter than asked, down to the
    /// uniform grid, would pass the upper bound alone.
    #[test]
    fn test_bin_width_bound_holds_through_refinement() {
        let peaked = |u: &[f64]| (-(u[0] - 0.3).powi(2) / 2e-4).exp() + 1e-6;
        let nbins = 50;
        let widest = |g: &VegasGrid| {
            g.xi()[0]
                .windows(2)
                .map(|w| w[1] - w[0])
                .fold(0.0_f64, f64::max)
        };

        let mut free = VegasGrid::new(1, nbins, 1.5).with_rule(GridRule::UNBOUNDED);
        let mut rng = seeded_rng();
        free.adapt(peaked, 20_000, 6, &mut rng);
        assert!(
            widest(&free) > 4.0 / nbins as f64,
            "the unbounded grid's widest bin {} must exceed the bound for the test to bind",
            widest(&free)
        );

        for k in [1.5, 4.0, 10.0] {
            let mut grid = VegasGrid::new(1, nbins, 1.5).with_rule(GridRule {
                max_bin_width: Some(k),
                ..GridRule::default()
            });
            let mut rng = seeded_rng();
            for _ in 0..6 {
                let (_, _, d) = grid.adapt_iteration(peaked, 20_000, &mut rng);
                grid.refine(&d, 20_000);
                let w = widest(&grid);
                assert!(
                    w <= k / nbins as f64 * (1.0 + 1e-9),
                    "bound {k}: widest bin {w} exceeds {}",
                    k / nbins as f64
                );
                assert!(
                    w >= k / nbins as f64 * (1.0 - 1e-9),
                    "bound {k}: widest bin {w} short of {}",
                    k / nbins as f64
                );
            }
        }
    }

    /// The density floor is the fixed point it is documented as: every raised
    /// bin sits exactly at `ρ·width`, every other is untouched and at or above
    /// it, and `ρ = Σm'/K`.
    #[test]
    fn test_bound_bin_width_is_the_fixed_point() {
        let edges: Vec<f64> = vec![0.0, 0.01, 0.05, 0.3, 0.32, 0.6, 0.61, 1.0];
        let m0 = vec![5.0, 9.0, 0.2, 3.0, 0.01, 7.0, 0.5];
        let k = 2.5;
        let mut m = m0.clone();
        bound_bin_width(&mut m, &edges, k);
        let total: f64 = m.iter().sum();
        let rho = total / k;
        for (j, w) in edges.windows(2).enumerate() {
            let width = w[1] - w[0];
            if m[j] != m0[j] {
                assert!(
                    ((m[j] - rho * width) / m[j]).abs() < 1e-12,
                    "raised bin {j}"
                );
            } else {
                assert!(m[j] / width >= rho * (1.0 - 1e-12), "untouched bin {j}");
            }
        }
        assert!(
            m.iter().zip(&m0).any(|(a, b)| a != b),
            "the bound must bind here"
        );
    }

    /// The case the rules exist for, on [`low_acceptance_strip`]: under the
    /// unbounded rule the grid widens the strip's bins of `u₀`, and the points
    /// that pass there carry that width. The acceptance rescale credits those
    /// bins with their accepted points' mean, so it keeps them near the uniform
    /// width, alone or with `|f·w|`; a bound, the default's or a tighter one,
    /// holds them at or inside its cap. `|f·w|` alone widens them further than `(f·w)²`
    /// does: a wide bin's few accepted points carry large weights, which the
    /// square credits more. Every rule still integrates to the same `σ`.
    #[test]
    fn test_rules_on_a_low_acceptance_region() {
        let nbins = 32;
        let strip_widest = |g: &VegasGrid| -> f64 {
            g.xi()[0]
                .windows(2)
                .filter(|w| w[1] > 0.75)
                .map(|w| w[1] - w[0])
                .fold(0.0_f64, f64::max)
                * nbins as f64
        };
        let mut rules = vec![GridRule::UNBOUNDED, GridRule::default()];
        rules.extend(non_default_rules());
        let mut widths = Vec::new();
        for rule in rules {
            let mut grid = VegasGrid::new(2, nbins, 1.5).with_rule(rule);
            let mut rng = seeded_rng();
            let r = grid.adapt(low_acceptance_strip, 20_000, 8, &mut rng);
            let pull = (r.integral - STRIP_INTEGRAL) / r.std_dev;
            assert!(pull.abs() < 5.0, "{rule:?}: {r:?}, pull {pull:.2}");
            widths.push((rule, strip_widest(&grid)));
        }
        let of = |pred: &dyn Fn(&GridRule) -> bool| {
            widths
                .iter()
                .find(|(r, _)| pred(r))
                .map(|&(_, w)| w)
                .expect("rule measured")
        };
        let unbounded = of(&|r| *r == GridRule::UNBOUNDED);
        let default = of(&|r| r.is_default());
        let absolute = of(&|r| r.weight == BinWeight::Absolute && !r.acceptance_rescale);
        let rescale = of(&|r| r.acceptance_rescale && r.weight == BinWeight::Squared);
        let madevent = of(&|r| r.acceptance_rescale && r.weight == BinWeight::Absolute);
        let bound = of(&|r| r.max_bin_width == Some(4.0));
        eprintln!(
            "widest strip bin, × uniform: unbounded {unbounded:.3}, |f·w| {absolute:.3}, \
             rescale {rescale:.3}, |f·w| + rescale {madevent:.3}, bound 4 {bound:.3}, \
             default (bound {DEFAULT_MAX_BIN_WIDTH}) {default:.3}"
        );
        assert!(
            unbounded > DEFAULT_MAX_BIN_WIDTH,
            "unbounded rule's widest strip bin {unbounded}× uniform"
        );
        assert!(
            absolute > unbounded,
            "|f·w| alone {absolute}× against {unbounded}×"
        );
        assert!(
            rescale < 2.5,
            "rescaled widest strip bin {rescale}× uniform"
        );
        assert!(
            madevent < 2.5,
            "|f·w| + rescale widest strip bin {madevent}× uniform"
        );
        assert!(
            (bound - 4.0).abs() <= 4.0e-9,
            "bounded widest strip bin {bound}× uniform, not at the bound 4"
        );
        assert!(
            default <= DEFAULT_MAX_BIN_WIDTH * (1.0 + 1.0e-9) && default < unbounded,
            "default rule's widest strip bin {default}× uniform, against its bound \
             {DEFAULT_MAX_BIN_WIDTH} and the unbounded {unbounded}"
        );
    }

    /// The test function of [`lane_groups_give_every_point_its_own_value`]: a
    /// value and three parts at `x`, scaled by a factor set by the point's
    /// index in its block's run (`index`), which only a driver that hands
    /// every point its own state in point order reproduces.
    fn indexed_point(b: usize, index: u64, x: &[f64], parts: &mut [f64]) -> f64 {
        if x[1] < 0.25 {
            return 0.0;
        }
        let w = (3.0 * x[0]).exp() * (0.2 + x[1]) * (1 + b) as f64 * (1 + index % 3) as f64;
        let frac = [x[0] * x[0], 1.0 - x[0] * x[0], 0.0];
        for (p, f) in parts.iter_mut().zip(frac) {
            *p += w * f;
        }
        w
    }

    /// A [`PointEval`] whose lane form is its own: each live lane read from its
    /// column and its parts added into the zeroed `parts`, as an integrand's
    /// shares are, and every padding lane's value and parts written as NaN, so a
    /// padding lane that reached a sum would show there. The state is the next
    /// point's index in the block's run; a point and a live lane advance it
    /// by one, a padding lane not at all.
    struct PoisonedPadding;

    impl PointEval<u64> for PoisonedPadding {
        fn point(&self, b: usize, index: &mut u64, x: &[f64], parts: &mut [f64]) -> f64 {
            let v = indexed_point(b, *index, x, parts);
            *index += 1;
            v
        }

        fn lanes<const N: usize>(
            &self,
            b: usize,
            index: &mut u64,
            x: &[[f64; N]],
            live: usize,
            parts: &mut [[f64; N]],
            out: &mut [[f64; N]],
        ) where
            Lanes<N>: SupportedLanes<N>,
        {
            let packs = out.len();
            let (d, s) = (x.len() / packs, parts.len() / packs);
            let mut lane_parts = vec![0.0; s];
            for (p, out) in out.iter_mut().enumerate() {
                let (x, parts) = (&x[p * d..(p + 1) * d], &mut parts[p * s..(p + 1) * s]);
                for k in 0..N {
                    if p * N + k < live {
                        let point: Vec<f64> = x.iter().map(|coord| coord[k]).collect();
                        out[k] = indexed_point(b, *index, &point, &mut lane_parts);
                        *index += 1;
                        for (part, q) in parts.iter_mut().zip(&mut lane_parts) {
                            part[k] += *q;
                            *q = 0.0;
                        }
                    } else {
                        out[k] = f64::NAN;
                        for part in parts.iter_mut() {
                            part[k] = f64::NAN;
                        }
                    }
                }
            }
        }
    }

    /// Lane groups change which code evaluates a point and nothing else: at
    /// every width, through the provided lane body and through a lane form of
    /// its own, every block's estimate, variance, refinement histogram and
    /// share sums are those of one point at a time, bit for bit, on one thread
    /// and on four.
    ///
    /// The blocks' lengths are not multiples of any width or of their chunks,
    /// so each width ends chunks in padded packs, and every window size ends
    /// a chunk in a short window; a window of three packs is no divisor of a
    /// chunk either, so windows end at chunk boundaries mid-stride. A padding lane's NaN that
    /// reached a sum, a point drawn out of order, a point handed another's
    /// state or a padding lane that advanced the state would each move the
    /// bits. Comparing `Debug` renderings compares every `f64` exactly.
    #[test]
    fn lane_groups_give_every_point_its_own_value() {
        let seed = 0x1A_4E5;
        let plans: Vec<BlockPlan> = [3 * SHARE_TILE + 77, 2 * SHARE_TILE + 5, 13]
            .into_iter()
            .enumerate()
            .map(|(b, neval)| BlockPlan {
                neval,
                first_point: 1000 * b as u64,
                stream: 0xC7A0_0100 + b as u64,
                chunk_size: SHARE_TILE,
            })
            .collect();
        let grids: Vec<VegasGrid> = (0..plans.len())
            .map(|b| VegasGrid::new(2, 32, 1.5 + b as f64))
            .collect();
        let run = |nthreads: usize, width: LaneWidth, window: usize, own_lanes: bool| {
            let out = run_with_threads(nthreads, || {
                let init = |b: usize, first: u64| first - plans[b].first_point;
                let f = |b: usize, index: &mut u64, x: &[f64], parts: &mut [f64]| {
                    let v = indexed_point(b, *index, x, parts);
                    *index += 1;
                    v
                };
                match own_lanes {
                    true => adapt_blocks_iteration_windowed(
                        &grids,
                        &plans,
                        seed,
                        3,
                        width,
                        window,
                        init,
                        &PoisonedPadding,
                    ),
                    false => adapt_blocks_iteration_windowed(
                        &grids,
                        &plans,
                        seed,
                        3,
                        width,
                        window,
                        init,
                        &PerPoint(f),
                    ),
                }
            });
            format!("{out:?}")
        };
        let scalar = run(1, LaneWidth::One, LANE_WINDOW, false);
        assert!(!scalar.contains("NaN"), "the scalar run carries a NaN");
        assert_eq!(run(1, LaneWidth::One, LANE_WINDOW, true), scalar);
        for width in [LaneWidth::Two, LaneWidth::Four, LaneWidth::Eight] {
            let n = width.lanes();
            // One pack a call; three, which no chunk's length is a multiple
            // of; and the widest window.
            for window in [n, 3 * n, LANE_WINDOW] {
                for own_lanes in [false, true] {
                    for nthreads in [1, 4] {
                        assert_eq!(
                            run(nthreads, width, window, own_lanes),
                            scalar,
                            "{width:?}, window {window}, own lanes {own_lanes}, {nthreads} thread(s)"
                        );
                    }
                }
            }
        }
    }

    /// A block's shares are summed in tiles independent of the chunking, so
    /// every chunk size and pool size gives the same bits; each share is the
    /// estimate of its own part of the integrand, and the parts' estimates sum
    /// to the block's to rounding. A tile summed in a chunk-dependent order would
    /// differ in the last bits between the chunkings. Points of value zero, which
    /// add nothing to any tile, are part of the draw.
    #[test]
    fn block_shares_are_independent_of_the_chunking_and_sum_to_the_block() {
        let seed = 0x5EED_5A4E;
        let plan = |chunk_size| BlockPlan {
            neval: 3 * SHARE_TILE + 77,
            first_point: 0,
            stream: 0xC7A0_0010,
            chunk_size,
        };
        let grid = VegasGrid::new(2, 32, 1.5);
        // A quarter of the square carries no weight, as a cut would leave it.
        let parts = |u: &[f64], out: &mut [f64]| {
            if u[1] < 0.25 {
                return 0.0;
            }
            let w = (3.0 * u[0]).exp() * (0.2 + u[1]);
            let frac = [u[0] * u[0], 1.0 - u[0] * u[0], 0.0];
            for (o, f) in out.iter_mut().zip(frac) {
                *o += w * f;
            }
            w
        };
        let mut seen: Option<Vec<(f64, f64)>> = None;
        for nthreads in [1, 4] {
            for chunk in [SHARE_TILE, 2 * SHARE_TILE, 8 * SHARE_TILE] {
                let out = run_with_threads(nthreads, || {
                    adapt_blocks_iteration_points(
                        std::slice::from_ref(&grid),
                        &[plan(chunk)],
                        seed,
                        3,
                        |_, _| (),
                        |_, _, u, out| parts(u, out),
                    )
                })
                .pop()
                .unwrap();
                assert_eq!(out.shares.len(), 3);
                let summed: f64 = out.shares.iter().map(|&(i, _)| i).sum();
                assert!(
                    (summed - out.integral).abs() <= 1e-13 * out.integral.abs(),
                    "shares {summed} against the block's {}",
                    out.integral
                );
                assert_eq!(out.shares[2], (0.0, 0.0));
                match &seen {
                    None => seen = Some(out.shares.clone()),
                    Some(first) => assert_eq!(
                        first, &out.shares,
                        "chunk {chunk} on {nthreads} threads moved a share"
                    ),
                }
            }
        }
    }

    /// Every point of an iteration runs in the jet-memo scope of its share tile:
    /// with the tile's earlier points, in draw order, and no other point, at
    /// every lane width, lane window, chunk size and pool size. A window of
    /// twelve does not divide a tile, so a window that ran on past a tile's end
    /// would put its next points in the old scope.
    #[test]
    fn every_point_runs_in_the_memo_scope_of_its_share_tile() {
        use crate::coupling::scales::tile_probe;
        use std::sync::Mutex;
        let seed = 0x7113_5EED;
        let grids = [VegasGrid::new(2, 16, 1.5), VegasGrid::new(3, 16, 1.5)];
        let nevals = [3 * SHARE_TILE + 77, SHARE_TILE + 3];
        let mut runs = vec![(LaneWidth::One, LANE_WINDOW)];
        for (width, n) in [
            (LaneWidth::Two, 2),
            (LaneWidth::Four, 4),
            (LaneWidth::Eight, 8),
        ] {
            runs.extend([(width, n), (width, 3 * n), (width, LANE_WINDOW)]);
        }
        for nthreads in [1, 3] {
            for chunk in [SHARE_TILE, 2 * SHARE_TILE] {
                for &(width, window) in &runs {
                    let plans: Vec<BlockPlan> = (0..2)
                        .map(|b| BlockPlan {
                            neval: nevals[b],
                            first_point: 0,
                            stream: 0xC7A0_0300 + b as u64,
                            chunk_size: chunk,
                        })
                        .collect();
                    let seen = Mutex::new(Vec::new());
                    run_with_threads(nthreads, || {
                        adapt_blocks_iteration_in_waves(
                            &grids,
                            &plans,
                            seed,
                            ShareWindows::NONE,
                            usize::MAX,
                            width,
                            window,
                            |_, first: u64| (first as usize, 0_usize),
                            &PerPoint(|b, at: &mut (usize, usize), _: &[f64], _: &mut [f64]| {
                                let index = at.0 + at.1;
                                at.1 += 1;
                                seen.lock().unwrap().push((b, index, tile_probe()));
                                1.0
                            }),
                            |_, _| {},
                        )
                    });
                    let mut seen = seen.into_inner().unwrap();
                    seen.sort_unstable();
                    for (b, &n) in nevals.iter().enumerate() {
                        let points: Vec<_> = seen.iter().filter(|p| p.0 == b).collect();
                        assert_eq!(points.len(), n, "block {b}");
                        for &&(_, index, probe) in &points {
                            assert_eq!(
                                probe,
                                Some(index % SHARE_TILE + 1),
                                "block {b} point {index}: {width:?} window {window}, \
                                 chunk {chunk}, {nthreads} threads"
                            );
                        }
                    }
                }
            }
        }
    }

    /// A block's `∫|f|` is its `∫f` to the bit where no value is negative, so a
    /// stop measured against it is the stop measured against `|σ|`; where values
    /// of both signs cancel it is the mean of their moduli, replayed one point at
    /// a time. Both sums are formed by the one fold every lane width shares.
    #[test]
    fn the_modulus_integral_is_the_integral_where_no_value_is_negative() {
        let seed = 0xAB5_5EED;
        let grid = VegasGrid::new(2, 16, 1.5);
        let plan = BlockPlan {
            neval: 3 * SHARE_TILE + 5,
            first_point: 0,
            stream: 0xC7A0_0200,
            chunk_size: SHARE_TILE,
        };
        let positive = |u: &[f64]| (3.0 * u[0]).exp() * (0.2 + u[1]);
        let signed = |u: &[f64]| positive(u) * (u[1] - 0.6);
        let iterate = |f: &(dyn Fn(&[f64]) -> f64 + Sync)| {
            adapt_blocks_iteration_in_waves(
                std::slice::from_ref(&grid),
                &[plan],
                seed,
                ShareWindows::NONE,
                usize::MAX,
                LaneWidth::One,
                LANE_WINDOW,
                |_, _| (),
                &PerPoint(|_, _: &mut (), u: &[f64], _: &mut [f64]| f(u)),
                |_, _| {},
            )
            .pop()
            .unwrap()
        };
        let got = iterate(&positive);
        assert!(got.integral > 0.0);
        assert_eq!(got.integral_abs.to_bits(), got.integral.to_bits());

        let got = iterate(&signed);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        rng.set_stream(plan.stream);
        let (mut x, mut ks) = (vec![0.0; 2], vec![0_usize; 2]);
        let mut sum_abs = 0.0;
        for _ in 0..plan.neval {
            let wgt = grid.draw_point(&mut rng, &mut x, &mut ks);
            sum_abs += (signed(&x) * wgt).abs();
        }
        let want = sum_abs / plan.neval as f64;
        assert!(
            (got.integral_abs - want).abs() <= 1e-12 * want,
            "{} against {want}",
            got.integral_abs
        );
        assert!(got.integral_abs > 2.0 * got.integral.abs(), "{got:?}");
    }

    /// Folding the chunks in wave by wave forms every sum in point order: the
    /// blocks' estimates, histograms and shares come out bit for bit those of
    /// each block run alone as one chunk, at a wave budget that holds one chunk's
    /// output per thread, five chunks' or every chunk, on one thread and on
    /// several, with a block of no points between the others, with shares
    /// summed and without (a warm-up iteration's waves). A fold that
    /// took a block's chunks out of point order, dropped or restarted one, or
    /// lost or repeated a block at a wave boundary would move a bit or a block.
    /// What it cannot see is the memory a wave holds; [`wave_len`]'s bound is
    /// pinned apart.
    #[test]
    fn waves_move_no_bit() {
        for shares in [ShareWindows::whole(3), ShareWindows::NONE] {
            waves_move_no_bit_with(shares);
        }
    }

    fn waves_move_no_bit_with(shares: ShareWindows) {
        let seed = 0x5EED_3A7E;
        let grid = VegasGrid::new(2, 16, 1.5);
        let nevals = [
            5 * SHARE_TILE + 13,
            2 * SHARE_TILE,
            0,
            7 * SHARE_TILE + 1,
            300,
        ];
        let plans: Vec<BlockPlan> = nevals
            .iter()
            .enumerate()
            .map(|(b, &neval)| BlockPlan {
                neval,
                first_point: 17 * b as u64,
                stream: 0xC7A0_0100 + b as u64,
                chunk_size: SHARE_TILE,
            })
            .collect();
        let grids = vec![grid; plans.len()];
        let parts = |b: usize, u: &[f64], out: &mut [f64]| {
            if u[1] < 0.25 {
                return 0.0;
            }
            let w = (3.0 * u[0]).exp() * (0.2 + u[1]) * (1 + b) as f64;
            let frac = [u[0] * u[0], 1.0 - u[0] * u[0], 0.0];
            for (o, f) in out.iter_mut().zip(frac) {
                *o += w * f;
            }
            w
        };
        // A point leaves its weighted value and a bin index per dimension.
        let point_bytes = vec![size_of::<f64>() + 2 * size_of::<u16>(); plans.len()];
        let per_task = SHARE_TILE * point_bytes[0] + 2 * shares.parts * size_of::<f64>();
        let run = |nthreads: usize, wave_bytes: usize| {
            run_with_threads(nthreads, || {
                let tasks = 18;
                let wave = wave_len(&plans, shares, &point_bytes, tasks, wave_bytes);
                assert!(
                    wave < tasks || wave_bytes == usize::MAX,
                    "waves of {wave} tasks do not split the iteration's {tasks}"
                );
                adapt_blocks_iteration_in_waves(
                    &grids,
                    &plans,
                    seed,
                    shares,
                    wave_bytes,
                    LaneWidth::One,
                    LANE_WINDOW,
                    |_, _| (),
                    &PerPoint(|b, _: &mut (), u: &[f64], out: &mut [f64]| parts(b, u, out)),
                    |_, _| {},
                )
            })
        };
        // Each block alone as a single chunk: no wave, no chunk boundary.
        let alone: Vec<BlockIteration<BinHistogram>> = plans
            .iter()
            .enumerate()
            .map(|(b, plan)| {
                let whole = BlockPlan {
                    chunk_size: plan.neval.max(1).next_multiple_of(SHARE_TILE),
                    ..*plan
                };
                run_with_threads(1, || {
                    adapt_blocks_iteration_in_waves(
                        std::slice::from_ref(&grids[b]),
                        &[whole],
                        seed,
                        shares,
                        usize::MAX,
                        LaneWidth::One,
                        LANE_WINDOW,
                        |_, _| (),
                        &PerPoint(|_, _: &mut (), u: &[f64], out: &mut [f64]| parts(b, u, out)),
                        |_, _| {},
                    )
                })
                .pop()
                .unwrap()
            })
            .collect();
        // The comparison above runs the code under test on both sides, so a fault
        // in how a block's sums are formed or closed is on both. Each block's
        // points replayed one at a time share nothing with it but the draw.
        for (b, (plan, got)) in plans.iter().zip(&alone).enumerate() {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(plan.stream);
            rng.set_word_pos(u128::from(plan.first_point) * 2 * WORDS_PER_DRAW);
            let (mut x, mut ks) = (vec![0.0; 2], vec![0_usize; 2]);
            let (mut sum, mut sum2, mut accepted) = (0.0, 0.0, 0_usize);
            let mut shares = [0.0; 3];
            for _ in 0..plan.neval {
                let wgt = grids[b].draw_point(&mut rng, &mut x, &mut ks);
                let mut out = [0.0; 3];
                let fval = parts(b, &x, &mut out) * wgt;
                sum += fval;
                sum2 += fval * fval;
                accepted += usize::from(fval != 0.0);
                for (acc, o) in shares.iter_mut().zip(out) {
                    *acc += o * wgt;
                }
            }
            assert_eq!(got.accepted, accepted, "block {b}");
            if plan.neval == 0 {
                continue;
            }
            let rel = |a: f64, b: f64| (a - b).abs() / b.abs().max(f64::MIN_POSITIVE);
            let (mean, variance) = moments(sum, sum2, plan.neval);
            assert!(rel(got.integral, mean) < 1e-12, "block {b} integral");
            assert!(rel(got.variance, variance) < 1e-9, "block {b} variance");
            assert!(rel(got.sum_sq, sum2) < 1e-12, "block {b} sum of squares");
            for (c, (&(i, _), &total)) in got.shares.iter().zip(&shares).enumerate() {
                let mean = total / plan.neval as f64;
                assert!(
                    (i - mean).abs() <= 1e-12 * got.integral.abs(),
                    "block {b} share {c}: {i} against {mean}"
                );
            }
        }
        let want = format!("{alone:?}");
        for nthreads in [1, 3] {
            for wave_bytes in [1, 5 * per_task, usize::MAX] {
                let got = run(nthreads, wave_bytes);
                assert_eq!(got.len(), plans.len());
                assert_eq!(
                    format!("{got:?}"),
                    want,
                    "{nthreads} thread(s), waves of {wave_bytes} bytes, {} shares",
                    shares.parts
                );
            }
        }
    }

    /// A wave holds no more chunk output than its budget once the budget covers
    /// a chunk per thread, with shares summed and without: a warm-up iteration's
    /// waves are bounded by its points' values and records alone. At least a
    /// chunk per thread whatever the budget, and never more than every task.
    #[test]
    fn a_wave_keeps_within_its_budget() {
        let plans: Vec<BlockPlan> = [SHARE_TILE, 8 * SHARE_TILE]
            .iter()
            .map(|&chunk_size| BlockPlan {
                neval: 100 * chunk_size,
                first_point: 0,
                stream: 0,
                chunk_size,
            })
            .collect();
        let n_shares = 1000;
        let point_bytes = [size_of::<f64>() + 10 * size_of::<u16>(); 2];
        let points = 8 * SHARE_TILE * point_bytes[0];
        let tiles = 8 * 2 * n_shares * size_of::<f64>();
        run_with_threads(2, || {
            for (shares, per_task) in [
                (ShareWindows::NONE, points),
                (ShareWindows::whole(n_shares), points + tiles),
            ] {
                assert_eq!(wave_len(&plans, shares, &point_bytes, 200, 1), 2);
                assert_eq!(wave_len(&plans, shares, &point_bytes, 200, usize::MAX), 200);
                for budget in [10 * per_task, WAVE_BYTES] {
                    let wave = wave_len(&plans, shares, &point_bytes, 200, budget);
                    assert!(
                        wave >= 2 && wave * per_task <= budget,
                        "{wave} tasks in {budget} bytes, {} shares",
                        shares.parts
                    );
                }
            }
        });
    }

    /// The block-split adaptation and the sequential one agree bit for bit under
    /// every rule, as they do under the default: the rule changes what is
    /// accumulated, never the order.
    #[test]
    fn test_adapt_blocks_iteration_matches_sequential_under_every_rule() {
        let seed = 0x5EED_B10D;
        let stream = 0xC7A0_0010_u64;
        let neval = 3000;
        let niter = 4;
        let rules = [GridRule::default(), GridRule::UNBOUNDED];
        for rule in rules.into_iter().chain(non_default_rules()) {
            let mut want = VegasGrid::new(2, 16, 1.5).with_rule(rule);
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(stream);
            let w = want.adapt(low_acceptance_strip, neval, niter, &mut rng);
            for chunk in [7, 1000] {
                let mut got = VegasGrid::new(2, 16, 1.5).with_rule(rule);
                let g = run_with_threads(3, || {
                    got.adapt_parallel_seeded(
                        Adaptation::default(),
                        |_| (),
                        |_, u| low_acceptance_strip(u),
                        neval,
                        niter,
                        seed,
                        stream,
                        chunk,
                    )
                });
                assert_eq!(g.integral.to_bits(), w.integral.to_bits(), "{rule:?}");
                assert_eq!(g.std_dev.to_bits(), w.std_dev.to_bits(), "{rule:?}");
                for (a, b) in got.xi().iter().zip(want.xi()) {
                    for (ea, eb) in a.iter().zip(b) {
                        assert_eq!(ea.to_bits(), eb.to_bits(), "{rule:?} chunk {chunk}");
                    }
                }
            }
        }
    }

    // ── The sampler seam ────────────────────────────────────────────────

    /// The block engine draws through the sampler traits and asks nothing
    /// VEGAS-shaped of them: over the uniform sampler, one iteration is the
    /// plain Monte Carlo mean of the block's stream, bit for bit, at every chunk
    /// size and thread count. The plain loop reads each point's uniforms from
    /// its own seek into the block's stream, so a chunk that sought to the wrong
    /// word, or sums formed out of point order, would move a bit here.
    #[test]
    fn the_uniform_sampler_through_the_block_engine_is_plain_monte_carlo() {
        let seed = 0xA11CE;
        let f = |u: &[f64]| (2.0 * u[0]).exp() * (0.3 + u[1] * u[2]);
        let sampler = UniformSampler::new(3);
        let plan = |chunk_size| BlockPlan {
            neval: 1_001,
            first_point: 37,
            stream: 0x5A_0001,
            chunk_size,
        };

        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        rng.set_stream(0x5A_0001);
        let (mut sum, mut sum2, mut accepted) = (0.0_f64, 0.0_f64, 0);
        let mut u = [0.0_f64; 3];
        for i in 0..1_001_u64 {
            rng.set_word_pos(u128::from(37 + i) * 3 * WORDS_PER_DRAW);
            fill_uniforms(&mut rng, &mut u);
            let v = f(&u);
            sum += v;
            sum2 += v * v;
            accepted += usize::from(v != 0.0);
        }
        let (mean, variance) = moments(sum, sum2, 1_001);

        for nthreads in [1, 3] {
            for chunk in [1, 7, 64, 1_001, 5_000] {
                let out = run_with_threads(nthreads, || {
                    adapt_blocks_iteration_points(
                        std::slice::from_ref(&sampler),
                        &[plan(chunk)],
                        seed,
                        0,
                        |_, _| (),
                        |_, _, u, _| f(u),
                    )
                })
                .pop()
                .unwrap();
                assert_eq!(out.integral.to_bits(), mean.to_bits(), "chunk {chunk}");
                assert_eq!(out.variance.to_bits(), variance.to_bits(), "chunk {chunk}");
                assert_eq!(out.accepted, accepted);
            }
        }
    }

    /// A bin-width bound set on one role reshapes only the coordinates that
    /// carry it. Two grids over the same roles see one identical iteration (they
    /// start uniform, so they draw the same points and fill the same
    /// histogram), and refine from it: the coordinates without the role come out
    /// bit-identical to the unbounded grid's, and the one with it is held to the
    /// bound, which the unbounded grid breaks there.
    #[test]
    fn a_role_bound_reshapes_only_its_roles_coordinates() {
        let nbins = 40;
        let peaked = |u: &[f64]| {
            (-(u[0] - 0.3).powi(2) / 1e-3).exp()
                * (-(u[1] - 0.6).powi(2) / 1e-3).exp()
                * (-(u[2] - 0.2).powi(2) / 1e-3).exp()
                + 1e-9
        };
        let roles = [CoordRole::Invariant, CoordRole::Polar, CoordRole::Azimuth];
        let free = VegasConfig {
            nbins,
            ..VegasConfig::new(1.5).with_rule(GridRule::UNBOUNDED)
        };
        let bound = 2.0;
        let held = free.clone().with_role_bound(CoordRole::Polar, bound);

        let refined = |config: &VegasConfig| {
            let mut grid = config.grid(&roles);
            let (_, _, hist) = grid.adapt_iteration(peaked, 20_000, &mut seeded_rng());
            grid.refine(&hist, 20_000);
            grid
        };
        let (a, b) = (refined(&free), refined(&held));
        let widest = |g: &VegasGrid, d: usize| {
            g.xi()[d]
                .windows(2)
                .map(|w| w[1] - w[0])
                .fold(0.0_f64, f64::max)
        };
        assert_eq!(a.xi()[0], b.xi()[0], "the Invariant coordinate moved");
        assert_eq!(a.xi()[2], b.xi()[2], "the Azimuth coordinate moved");
        let limit = bound / nbins as f64;
        assert!(widest(&a, 1) > limit, "the bound would not bind");
        assert!(widest(&b, 1) <= limit * (1.0 + 1e-9), "{}", widest(&b, 1));
        assert_ne!(a.xi()[1], b.xi()[1]);
    }

    /// A batch draw is the scalar draw point for point, records included, on
    /// an adapted grid.
    #[test]
    fn the_vegas_batch_draw_is_the_scalar_draw() {
        let mut grid = VegasGrid::new(3, 40, 1.5);
        grid.adapt(
            |u| (-(u[0] - 0.3).powi(2) / 0.01).exp() * (1.0 + u[1]) / (0.01 + u[2]),
            5_000,
            4,
            &mut seeded_rng(),
        );
        let n = 37;
        let mut r = vec![0.0_f64; 3 * n];
        fill_uniforms(&mut seeded_rng(), &mut r);
        let (mut u, mut w, mut rec) =
            (vec![0.0_f64; 3 * n], vec![0.0_f64; n], vec![0_usize; 3 * n]);
        grid.draw_recorded_batch(&r, &mut u, &mut rec, &mut w);
        let (mut ub, mut wb) = (vec![0.0_f64; 3 * n], vec![0.0_f64; n]);
        grid.draw_batch(&r, &mut ub, &mut wb);
        for i in 0..n {
            let (mut x, mut k) = ([0.0_f64; 3], [0_usize; 3]);
            let wi = grid.draw_recorded(&r[3 * i..3 * i + 3], &mut x, &mut k);
            assert_eq!(wi.to_bits(), w[i].to_bits());
            assert_eq!(wi.to_bits(), wb[i].to_bits());
            assert_eq!(x, u[3 * i..3 * i + 3]);
            assert_eq!(x, ub[3 * i..3 * i + 3]);
            assert_eq!(k, rec[3 * i..3 * i + 3]);
        }
    }

    /// Merging an empty accumulator in is the identity, and merging adds two
    /// accumulators' entries and acceptance counts bin by bin, under every rule.
    #[test]
    fn a_histogram_merge_is_elementwise() {
        let mut rules = vec![GridRule::default()];
        rules.extend(non_default_rules());
        for rule in rules {
            let grid = VegasGrid::new(2, 8, 1.5).with_rule(rule);
            let mut rng = seeded_rng();
            let (_, _, a) = grid.adapt_iteration(low_acceptance_strip, 2_000, &mut rng);
            let (_, _, c) = grid.adapt_iteration(low_acceptance_strip, 1_500, &mut rng);

            let mut empty = grid.accumulator();
            grid.merge(&mut empty, a.clone());
            assert_eq!(empty.hist, a.hist, "{rule:?}");
            assert_eq!(empty.accepted, a.accepted, "{rule:?}");
            assert_eq!(empty.total_accepted, a.total_accepted, "{rule:?}");
            let mut b = a.clone();
            grid.merge(&mut b, grid.accumulator());
            assert_eq!(b.hist, a.hist, "{rule:?}");

            let mut m = a.clone();
            grid.merge(&mut m, c.clone());
            for d in 0..2 {
                for k in 0..8 {
                    assert_eq!(m.hist[d][k], a.hist[d][k] + c.hist[d][k], "{rule:?}");
                    if let (Some(ma), Some(aa), Some(ca)) = (&m.accepted, &a.accepted, &c.accepted)
                    {
                        assert_eq!(ma[d][k], aa[d][k] + ca[d][k]);
                    }
                }
            }
            assert_eq!(m.total_accepted, a.total_accepted + c.total_accepted);
        }
    }

    // ── Lane draws ──────────────────────────────────────────────────────

    /// The uniforms of `npoints` points of `ndim` coordinates, point after
    /// point: the edge words first — `r = 0`, the largest `f64` below 1, and a
    /// uniform whose `r·nbins` is an interior edge exactly — then two points in
    /// one bin, then `r = 1` (which no 53-bit uniform reaches, and which only the
    /// bin clamp keeps on the grid), then draws spread over the grid.
    fn lane_test_uniforms(ndim: usize, nbins: usize, npoints: usize) -> Vec<f64> {
        let below_one = f64::from_bits(1.0_f64.to_bits() - 1);
        let on_edge = 10.0 / nbins as f64;
        assert_eq!(
            on_edge * nbins as f64,
            10.0,
            "the edge uniform must land on the edge"
        );
        let mut r = vec![0.0_f64; ndim * npoints];
        fill_uniforms(&mut seeded_rng(), &mut r[6 * ndim..]);
        for d in 0..ndim {
            r[d] = 0.0;
            r[ndim + d] = below_one;
            r[2 * ndim + d] = on_edge;
            r[3 * ndim + d] = 0.61;
            r[4 * ndim + d] = 0.61 + 1e-9;
            r[5 * ndim + d] = 1.0;
        }
        r
    }

    fn adapted_lane_test_grid() -> VegasGrid {
        let mut grid = VegasGrid::new(3, 40, 1.5);
        grid.adapt(
            |u| (-(u[0] - 0.3).powi(2) / 0.01).exp() * (1.0 + u[1]) / (0.01 + u[2]),
            5_000,
            4,
            &mut seeded_rng(),
        );
        grid
    }

    /// A lane draw is the `f64` draw on every lane: the same coordinates, the
    /// same `1/p` and the same bin index, bit for bit, from the same uniforms,
    /// on an adapted grid whose bins differ in width. Every point of the
    /// uniforms runs in every lane position across the packs.
    fn lane_draw_is_the_scalar_draw<const N: usize>()
    where
        crate::helas::eval::Lanes<N>: crate::helas::eval::SupportedLanes<N>,
    {
        type L<const M: usize> = crate::helas::eval::LaneField<M>;
        let grid = adapted_lane_test_grid();
        let ndim = 3;
        let npoints = 6 + 3 * N;
        let r = lane_test_uniforms(ndim, grid.nbins, npoints);
        let (mut on_edge_bin, mut below_one_bin, mut one_bin) = (None, None, None);
        for first in 0..=npoints - N {
            let points = &r[first * ndim..(first + N) * ndim];
            let mut rl = vec![L::<N>::splat(0.0); ndim];
            crate::sampler::pack_lanes(points, ndim, &mut rl);
            let mut ul = vec![L::<N>::splat(0.0); ndim];
            let mut rec = vec![Default::default(); ndim];
            let wl = grid.draw_recorded(&rl, &mut ul, &mut rec);
            let mut frozen = vec![L::<N>::splat(0.0); ndim];
            let wf = FrozenSampler::<L<N>>::draw(&grid, &rl, &mut frozen);
            for lane in 0..N {
                let p = first + lane;
                let (mut x, mut k) = ([0.0_f64; 3], [0_usize; 3]);
                let w = grid.draw_recorded(&r[p * ndim..(p + 1) * ndim], &mut x, &mut k);
                let mut unpacked = [0_u16; 3];
                AdaptiveSampler::<L<N>>::unpack(&grid, &rec, lane, &mut unpacked);
                assert_eq!(
                    wl.lane(lane).to_bits(),
                    w.to_bits(),
                    "point {p} lane {lane}"
                );
                assert_eq!(
                    wf.lane(lane).to_bits(),
                    w.to_bits(),
                    "point {p} lane {lane}"
                );
                for d in 0..ndim {
                    assert_eq!(
                        ul[d].lane(lane).to_bits(),
                        x[d].to_bits(),
                        "point {p} dim {d}"
                    );
                    assert_eq!(frozen[d].lane(lane).to_bits(), x[d].to_bits());
                    assert_eq!(usize::from(unpacked[d]), k[d], "point {p} dim {d}");
                }
                match p {
                    1 => below_one_bin = Some(k[0]),
                    2 => on_edge_bin = Some(k[0]),
                    5 => one_bin = Some(k[0]),
                    _ => {}
                }
            }
        }
        assert_eq!(
            below_one_bin,
            Some(grid.nbins - 1),
            "the largest uniform below 1 is in the top bin"
        );
        assert_eq!(
            one_bin,
            Some(grid.nbins - 1),
            "r = 1 is clamped to the top bin"
        );
        assert_eq!(
            on_edge_bin,
            Some(10),
            "a uniform on an edge opens the bin above it"
        );
    }

    #[test]
    fn a_lane_draw_is_the_scalar_draw_at_4_lanes() {
        lane_draw_is_the_scalar_draw::<4>();
    }

    #[test]
    fn a_lane_draw_is_the_scalar_draw_at_8_lanes() {
        lane_draw_is_the_scalar_draw::<8>();
    }

    /// Lane draws, unpacked lane by lane and accumulated in point order, fill
    /// the histogram the scalar draws fill, bit for bit, and so refine to the
    /// same grid. Points share bins across and within packs.
    #[test]
    fn lane_draws_accumulate_to_the_scalar_histogram() {
        type L4 = crate::helas::eval::LaneField<4>;
        let f = |u: &[f64]| (-(u[0] - 0.3).powi(2) / 0.01).exp() * (1.0 + u[1]) + u[2];
        let grid = adapted_lane_test_grid();
        let (ndim, npoints) = (3, 4 * 250);
        let r = lane_test_uniforms(ndim, grid.nbins, npoints);

        let mut scalar = grid.accumulator();
        for p in 0..npoints {
            let (mut x, mut k) = ([0.0_f64; 3], [0_usize; 3]);
            let w = grid.draw_recorded(&r[p * ndim..(p + 1) * ndim], &mut x, &mut k);
            let rec: Vec<u16> = k.iter().map(|&k| k as u16).collect();
            grid.accumulate(&mut scalar, f(&x) * w, &rec);
        }

        let mut lanes = grid.accumulator();
        for first in (0..npoints).step_by(4) {
            let mut rl = vec![L4::splat(0.0); ndim];
            crate::sampler::pack_lanes(&r[first * ndim..(first + 4) * ndim], ndim, &mut rl);
            let mut ul = vec![L4::splat(0.0); ndim];
            let mut rec = vec![Default::default(); ndim];
            let wl = grid.draw_recorded(&rl, &mut ul, &mut rec);
            for lane in 0..4 {
                let x: Vec<f64> = ul.iter().map(|u| u.lane(lane)).collect();
                let mut k = [0_u16; 3];
                AdaptiveSampler::<L4>::unpack(&grid, &rec, lane, &mut k);
                grid.accumulate(&mut lanes, f(&x) * wl.lane(lane), &k);
            }
        }
        assert_eq!(lanes.hist, scalar.hist);
        let (mut a, mut b) = (grid.clone(), grid.clone());
        a.refine(&scalar, npoints);
        b.refine(&lanes, npoints);
        assert_eq!(a.xi(), b.xi());
    }

    /// The uniform sampler at lanes hands every lane its uniforms with unit
    /// weight.
    #[test]
    fn the_uniform_sampler_at_lanes_is_the_identity() {
        type L4 = crate::helas::eval::LaneField<4>;
        let s = UniformSampler::new(2);
        let rl = [
            L4::from_lanes(&[0.1, 0.2, 0.3, 0.4]),
            L4::from_lanes(&[0.5, 0.6, 0.7, 0.8]),
        ];
        let mut ul = [L4::splat(0.0); 2];
        let w = FrozenSampler::<L4>::draw(&s, &rl, &mut ul);
        for lane in 0..4 {
            assert_eq!(w.lane(lane), 1.0);
            assert_eq!(ul[0].lane(lane), rl[0].lane(lane));
            assert_eq!(ul[1].lane(lane), rl[1].lane(lane));
        }
    }

    /// Refine's per-bin steps written as one scalar loop per step, the form the
    /// lane kernels must reproduce bit for bit.
    fn scalar_refine_dim(
        xi: &[f64],
        d: &[f64],
        neval: usize,
        alpha: f64,
        bound: Option<f64>,
    ) -> Vec<f64> {
        let nbins = d.len();
        let hits_per_bin = (neval / nbins).max(1) as f64;
        let mut m: Vec<f64> = d.iter().map(|&v| (v / hits_per_bin).max(1e-100)).collect();
        let avg = (m.iter().sum::<f64>() / nbins as f64).max(1e-100);
        for mk in &mut m {
            let ratio = (*mk / avg).max(1e-100);
            *mk = if (ratio - 1.0).abs() < 1e-7 {
                avg
            } else {
                avg * ((ratio - 1.0) / ratio.ln()).powf(alpha)
            };
            *mk = mk.max(1e-100);
        }
        let m_copy = m.clone();
        for k in 0..nbins {
            let left = if k > 0 { m_copy[k - 1] } else { 0.0 };
            let right = if k + 1 < nbins { m_copy[k + 1] } else { 0.0 };
            m[k] = ((left + m_copy[k] + right) / 3.0).max(1e-100);
        }
        if let Some(max_width) = bound {
            let widths: Vec<f64> = xi.windows(2).map(|w| w[1] - w[0]).collect();
            let mut order: Vec<usize> = (0..nbins).collect();
            order.sort_by(|&a, &b| (m[a] / widths[a]).total_cmp(&(m[b] / widths[b])));
            let mut rest: f64 = m.iter().sum();
            let mut raised_width = 0.0_f64;
            let mut rho = rest / max_width;
            for &k in &order {
                if m[k] / widths[k] >= rho {
                    break;
                }
                rest -= m[k];
                raised_width += widths[k];
                rho = rest / (max_width - raised_width);
            }
            for (mk, &w) in m.iter_mut().zip(&widths) {
                *mk = mk.max(rho * w);
            }
        }
        let target = m.iter().sum::<f64>() / nbins as f64;
        let mut new_xi = vec![0.0_f64; nbins + 1];
        new_xi[nbins] = 1.0;
        let (mut acc, mut k_old) = (0.0_f64, 0_usize);
        for k_new in 1..nbins {
            while acc < target && k_old < nbins {
                acc += m[k_old];
                k_old += 1;
            }
            let overshoot = acc - target;
            let old_width = xi[k_old] - xi[k_old - 1];
            new_xi[k_new] =
                (xi[k_old] - overshoot / m[k_old - 1] * old_width).clamp(new_xi[k_new - 1], 1.0);
            acc = overshoot;
        }
        new_xi
    }

    /// Refine with its per-bin steps on lanes is the scalar refine, bit for
    /// bit, at bin counts with and without a partial last chunk, with and
    /// without the width bound. The histogram has empty bins (the floor), bins
    /// exactly at the mean (damping's `ratio = 1` limit), bins within `1e-7` of
    /// it, and a spread of six decades.
    #[test]
    fn lane_refine_is_the_scalar_refine() {
        let mut rng = seeded_rng();
        for nbins in [1, 3, 4, 5, 40, 41, 43] {
            for bound in [None, Some(4.0)] {
                let mut grid = VegasGrid::new(2, nbins, 1.5);
                grid.rule.max_bin_width = bound;
                grid.adapt(
                    |u| (-(u[0] - 0.3).powi(2) / 0.01).exp() + u[1],
                    2_000,
                    2,
                    &mut rng,
                );
                let neval = 50 * nbins + 7;
                let spread: Vec<f64> = (0..nbins)
                    .map(|k| match k % 5 {
                        0 => 0.0,
                        _ => 10f64.powf(6.0 * rng.random::<f64>()),
                    })
                    .collect();
                let hits = ((neval / nbins).max(1)) as f64;
                let flat: Vec<f64> = (0..nbins)
                    .map(|k| match k % 3 {
                        0 => 2.0 * hits,
                        1 => 2.0 * hits * (1.0 + 3e-8),
                        _ => 2.0 * hits * (1.0 - 5e-8),
                    })
                    .collect();
                let d = vec![spread, flat];
                let expected: Vec<Vec<f64>> = (0..2)
                    .map(|dim| scalar_refine_dim(&grid.xi[dim], &d[dim], neval, 1.5, bound))
                    .collect();
                grid.refine_grid(&d, neval);
                for dim in 0..2 {
                    let got: Vec<u64> = grid.xi[dim].iter().map(|x| x.to_bits()).collect();
                    let want: Vec<u64> = expected[dim].iter().map(|x| x.to_bits()).collect();
                    assert_eq!(got, want, "nbins {nbins}, bound {bound:?}, dim {dim}");
                }
            }
        }
    }
}

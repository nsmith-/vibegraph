//! Runtime amplitude evaluation: a single forward pass over a compiled [`Program`](super::layout::Program).
//!
//! [`BoundAmplitude`] holds a compiled [`AmplitudeEvaluator`] together with its
//! card-resolved constant pools (see [`BoundAmplitude::bind`]). For each
//! phase-space point `fill_arenas` runs the program's typed instructions in their
//! execution order, each writing its result to the arena its output class selects.
//! The generic [`apply`], which reduces one folded node over
//! [`WaveformSlot`]s, serves constant folding and the test-only reference pass.

use crate::helas::color::BoundColorCorrelations;
use crate::helas::repr::lanewise::Mask;
use crate::helas::repr::lorentz::{Bispinor, Bra, ComplexVector, Ket, LorentzVector, Multivector};
use crate::helas::repr::numbers::{Charge, SpinorHelicity};
use crate::helas::repr::{Real, C};
use crate::helas::wavefn::{InDiracWf, OutDiracWf, ScalarWf, VectorWf};
use num_traits::{FromPrimitive, Zero};

#[cfg(any(test, debug_assertions, feature = "extended-validation"))]
use super::analysis::NodeAnalysis;
use super::compile::AmplitudeEvaluator;
use super::fold::{ExtLeg, Folded};
use super::kernel;
use super::lane_field::{LaneField, Lanes, SupportedLanes};
use super::lanes::{transpose_points, unpack};
use super::layout::{AmpWeight, Instr, RootKind, N_ARENAS};
#[cfg(any(test, debug_assertions, feature = "extended-validation"))]
use super::op::NodeId;
use super::op::{Const, ConstKind, Node, Op};
use super::spin_correlation::SpinCorrelatedLeg;
#[cfg(test)]
use super::tree::Tree;
#[cfg(any(debug_assertions, feature = "extended-validation"))]
use super::waveform_slot::MultivectorWf;
use super::waveform_slot::WaveformSlot;
use crate::ufo::EvaluatedModel;

#[cfg(test)]
use super::ast::Ast;
#[cfg(test)]
use super::lower;
#[cfg(test)]
use super::root_diagram::{compile_diagram_ast, DiagramEval};

/// Reusable evaluation workspace for a [`BoundAmplitude`].
///
/// Owns the evaluator's heap storage so the hot loops (helicity combinations
/// inside `eval_m2`, phase-space points outside it) share one allocation. Create
/// with the amplitude's `scratch_space()`; any `ScratchSpace` of matching `F` works
/// with any bound amplitude (it grows on demand). Opaque so the evaluation strategy
/// can change without touching the API.
#[derive(Debug, Default)]
pub struct ScratchSpace<F: Real> {
    /// One result arena per output class (real / scalar / vector / flow-in / flow-out
    /// fermion). Each node writes its result to the arena its statically-known class
    /// selects, and consumers read operands directly from the correct arena — no
    /// per-value enum tag. The elements are momentum-stripped (a bare `C`/`ComplexVector`/
    /// `Bispinor`): a current's routing momentum lives in `moms` instead, keyed by the
    /// node's momentum id. Filled in storage (topological) order; every slot is written
    /// before it is read within a pass, so arenas are never cleared between passes.
    reals: Vec<F>,
    scalars: Vec<C<F>>,
    vectors: Vec<ComplexVector<F>>,
    multivectors: Vec<Multivector<F>>,
    fin: Vec<Bispinor<F, Ket>>,
    fout: Vec<Bispinor<F, Bra>>,
    /// Per-point momentum pool: `moms[id]` is the external-momentum combination the
    /// momentum table interns at `id` (`Σ ± p_leg`), resolved once per phase-space point.
    moms: Vec<LorentzVector<F>>,
    /// Which `(amplitude, constant pools)` the arenas were last filled from, as the
    /// amplitude's [`BoundAmplitude::fill_token`]. `0` means the arenas hold nothing a
    /// reader may trust. Every path that writes the arenas outside the helicity-summed
    /// entry points clears it, so a hit implies the stream that filled them was the one
    /// the reader is about to run.
    fill_token: u64,
    /// The external momenta the arenas were filled at, alongside `fill_token`. Compared
    /// bit-for-bit, so a hit implies identical inputs and therefore identical values.
    fill_moms: Vec<LorentzVector<F>>,
    /// The flows of one spin-contracted colour vector. Empty until a spin-correlated
    /// amplitude is evaluated.
    contracted: Vec<C<F>>,
    /// Forward passes run against this workspace, for the reuse tests.
    #[cfg(test)]
    fills: u64,
    /// Set once the one-shot compiled-DAG cross-check ([`validate_arenas`]) has passed for
    /// this workspace, so it runs a single time rather than per point. The checked
    /// properties (output type, constness, momentum-routing / pool-index consistency) are
    /// invariant across phase-space points. Debug / `extended-validation` only.
    #[cfg(any(debug_assertions, feature = "extended-validation"))]
    validated: bool,
}

/// Bitwise equality of two scalars on every lane: `==` plus sign agreement, so `-0.0`
/// and `0.0` are distinguished and a `NaN` never compares equal. Two points equal under
/// this relation drive every kernel to the same result. The sign is compared per lane
/// before reducing, so a pack equals another only if each lane does.
#[inline]
fn same_bits<F: Real>(a: F, b: F) -> bool {
    (a.eq_mask(b) & !(a.sign_negative_mask() ^ b.sign_negative_mask())).all()
}

impl<F: Real> ScratchSpace<F> {
    /// Grow every result arena to at least the program's slot count, so each node
    /// writes its result by direct index (`arena[loc]`). Stale values from a previous
    /// pass are never read — within a pass, every slot is written by the node the
    /// allocator assigned it to before any consumer reads it — so nothing is cleared.
    /// Leaves `moms` untouched — it is resolved per point by [`resolve_moms`].
    #[inline]
    fn ensure_sizes(&mut self, sizes: &[u32; N_ARENAS]) {
        if self.reals.len() < sizes[0] as usize {
            self.reals.resize(sizes[0] as usize, F::zero());
        }
        if self.scalars.len() < sizes[1] as usize {
            self.scalars.resize(sizes[1] as usize, C::zero());
        }
        if self.vectors.len() < sizes[2] as usize {
            self.vectors
                .resize(sizes[2] as usize, ComplexVector::zero());
        }
        if self.multivectors.len() < sizes[3] as usize {
            self.multivectors
                .resize(sizes[3] as usize, Multivector::zero());
        }
        if self.fin.len() < sizes[4] as usize {
            self.fin.resize(sizes[4] as usize, Bispinor::zero());
        }
        if self.fout.len() < sizes[5] as usize {
            self.fout.resize(sizes[5] as usize, Bispinor::zero());
        }
    }

    /// Whether the arenas already hold the fill `token` produced at `momenta`.
    #[inline]
    fn holds(&self, token: u64, momenta: &[LorentzVector<F>]) -> bool {
        self.fill_token == token
            && token != 0
            && self.fill_moms.len() == momenta.len()
            && self.fill_moms.iter().zip(momenta).all(|(&a, &b)| {
                same_bits(a.e(), b.e())
                    && same_bits(a.px(), b.px())
                    && same_bits(a.py(), b.py())
                    && same_bits(a.pz(), b.pz())
            })
    }

    /// Record which fill the arenas now hold.
    #[inline]
    fn record_fill(&mut self, token: u64, momenta: &[LorentzVector<F>]) {
        self.fill_moms.clear();
        self.fill_moms.extend_from_slice(momenta);
        self.fill_token = token;
    }

    /// Forward passes this workspace has run — the anti-vacuity handle for the
    /// arena-reuse tests, which need to see a *skipped* pass and not merely an equal
    /// answer.
    #[cfg(test)]
    pub(super) fn fills(&self) -> u64 {
        self.fills
    }
}

/// The per-evaluation immutable context every node reduction reads: the bound
/// constant pools and leg table, plus one phase-space point's kinematics.
pub(super) struct EvalEnv<'a, F: Real> {
    pub(crate) consts_c: &'a [C<F>],
    pub(crate) consts_f: &'a [F],
    pub(crate) ext_legs: &'a [ExtLeg],
    pub(crate) momenta: &'a [LorentzVector<F>],
    pub(crate) helicities: &'a [i32],
    /// Test-only: an external vector leg and the four-vector that stands in place of
    /// its polarisation. Always `None` in production.
    pub(crate) replaced_polarization: Option<(usize, &'a LorentzVector<F>)>,
}

/// A compiled amplitude bound to a parameter card at scalar precision `F`.
///
/// Created by [`BoundAmplitude::bind`]: it borrows the card-independent
/// [`AmplitudeEvaluator`] and owns the resolved constant pools (`consts_c` couplings,
/// `consts_f` masses/widths/coeffs), so evaluation is pure kinematics — no parameter
/// lookups on the hot path.
///
/// `Clone` duplicates the pools while sharing the evaluator, which is how a caller
/// that rewrites the pools per event gets one independent copy per thread.
#[derive(Debug)]
pub struct BoundAmplitude<'a, F: Real> {
    eval: &'a AmplitudeEvaluator,
    consts_c: Box<[C<F>]>,
    consts_f: Box<[F]>,
    /// The JAMP contraction weights resolved to `F` (row-major over the root's
    /// JAMPs, [`AmplitudeEvaluator::jamp_cf`]): the colour-factor matrix
    /// `cf[i*n_flows + j] = CF_{ij}` without a squared-order split.
    cf: Box<[F]>,
    /// Names this amplitude *and* the current contents of its constant pools, drawn
    /// from a process-wide counter at construction and again on every pool rewrite.
    /// A [`ScratchSpace`] stamped with it holds arenas that this amplitude, at these
    /// pools, produced — which is what lets a second read-out of the same point skip
    /// the forward pass instead of repeating it.
    fill_token: u64,
}

/// Source of [`BoundAmplitude::fill_token`] values. Monotone and never reused, so a
/// stamp cannot survive the state it was taken from — including across a clone, a
/// drop, or a reallocation at the same address.
///
/// Handed out in per-thread blocks: a parallel integrator draws one token per point per
/// thread (every per-event coupling move rewrites the pools), and a shared counter would
/// put a contended cache line on that path. Values start at 1, leaving `0` to mean "the
/// arenas hold nothing".
static FILL_TOKEN_BLOCKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Tokens per block. Wide enough that a thread claims one and keeps it; a thread that
/// does exhaust its block claims the next.
const FILL_TOKEN_BLOCK: u64 = 1 << 40;

thread_local! {
    /// This thread's unissued token range, `(next, end)`.
    static FILL_TOKENS: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
}

#[inline]
fn next_fill_token() -> u64 {
    FILL_TOKENS.with(|c| {
        let (next, end) = c.get();
        if next < end {
            c.set((next + 1, end));
            return next;
        }
        let base =
            FILL_TOKEN_BLOCKS.fetch_add(FILL_TOKEN_BLOCK, std::sync::atomic::Ordering::Relaxed);
        c.set((base + 1, base + FILL_TOKEN_BLOCK));
        base
    })
}

impl<F: Real> Clone for BoundAmplitude<'_, F> {
    fn clone(&self) -> Self {
        BoundAmplitude {
            eval: self.eval,
            consts_c: self.consts_c.clone(),
            consts_f: self.consts_f.clone(),
            cf: self.cf.clone(),
            fill_token: next_fill_token(),
        }
    }
}

impl<'a, F: Real + FromPrimitive> BoundAmplitude<'a, F> {
    /// Resolve a parameter card at scalar precision `F` against a compiled
    /// [`AmplitudeEvaluator`], baking all couplings/masses/widths into the constant
    /// pools. The same evaluator binds against any card and precision.
    pub fn bind(eval: &'a AmplitudeEvaluator, evaluated: &EvaluatedModel) -> Self {
        let (consts_c, consts_f) = eval.folded().pools::<F>(evaluated);
        // Resolve the exact rational CF matrix to `F` (each num/den converted before
        // the division, mirroring the constant-pool rationals).
        let cf: Box<[F]> = eval
            .jamp_cf()
            .iter()
            .map(|r| {
                F::from_i64(*r.numer()).expect("CF numerator convertible to scalar")
                    / F::from_i64(*r.denom()).expect("CF denominator convertible to scalar")
            })
            .collect();
        BoundAmplitude::new(eval, consts_c, consts_f, cf)
    }
}

impl<'a, F: Real> BoundAmplitude<'a, F> {
    /// Build from a compiled evaluator and its card-resolved pools (see [`bind`]).
    ///
    /// [`bind`]: BoundAmplitude::bind
    pub(super) fn new(
        eval: &'a AmplitudeEvaluator,
        consts_c: Box<[C<F>]>,
        consts_f: Box<[F]>,
        cf: Box<[F]>,
    ) -> Self {
        BoundAmplitude {
            eval,
            consts_c,
            consts_f,
            cf,
            fill_token: next_fill_token(),
        }
    }

    /// The compiled (card-independent) evaluator this amplitude is bound to.
    pub fn evaluator(&self) -> &'a AmplitudeEvaluator {
        self.eval
    }

    /// The token naming this amplitude and its current pools, for the reuse tests.
    #[cfg(test)]
    pub(super) fn fill_token(&self) -> u64 {
        self.fill_token
    }

    /// The card-resolved constant pools, `(couplings, masses/widths/coeffs)`, in the
    /// layout the folded skeleton indexes them by.
    ///
    /// Exposed so a validation oracle can compare two ways of resolving the same card
    /// entry by entry, which is a far finer comparison than |M|².
    pub fn pools(&self) -> (&[C<F>], &[F]) {
        (&self.consts_c, &self.consts_f)
    }

    /// Replace both constant pools in place (same layout, new values).
    pub(super) fn set_pools(&mut self, consts_c: Box<[C<F>]>, consts_f: Box<[F]>) {
        debug_assert_eq!(consts_c.len(), self.consts_c.len());
        debug_assert_eq!(consts_f.len(), self.consts_f.len());
        self.consts_c = consts_c;
        self.consts_f = consts_f;
        self.fill_token = next_fill_token();
    }

    /// Mutable access to both constant pools, for in-place rewriting. Retires the
    /// current fill token: the caller is about to change what the arenas would hold.
    pub(super) fn pools_mut(&mut self) -> (&mut [C<F>], &mut [F]) {
        self.fill_token = next_fill_token();
        (&mut self.consts_c, &mut self.consts_f)
    }

    /// A workspace sized for this amplitude. Create once and pass to every
    /// `eval_*` call; reuse across points to keep the hot path allocation-free.
    pub fn scratch_space(&self) -> ScratchSpace<F> {
        let sizes = self.eval.folded().program().arena_sizes;
        ScratchSpace {
            reals: Vec::with_capacity(sizes[0] as usize),
            scalars: Vec::with_capacity(sizes[1] as usize),
            vectors: Vec::with_capacity(sizes[2] as usize),
            multivectors: Vec::with_capacity(sizes[3] as usize),
            fin: Vec::with_capacity(sizes[4] as usize),
            fout: Vec::with_capacity(sizes[5] as usize),
            moms: Vec::with_capacity(self.eval.folded().analysis().mom_table().len()),
            #[cfg(test)]
            fills: 0,
            fill_token: 0,
            fill_moms: Vec::with_capacity(self.eval.n_ext()),
            contracted: Vec::new(),
            #[cfg(any(debug_assertions, feature = "extended-validation"))]
            validated: false,
        }
    }

    /// Evaluate the color- and helicity-summed |M|² (MadGraph's MATRIX1 convention,
    /// not averaged).
    ///
    /// `momenta` are the external 4-momenta `[E, px, py, pz]`, incoming legs first then
    /// outgoing.
    ///
    /// Runs the helicity-expanded program (see `Folded::expand_helicities`): every
    /// combination's currents live in one arena, hash-consed so a current shared
    /// between combinations is computed exactly once per phase-space point, and one
    /// linear pass fills them all. The per-combination amplitudes are then read off
    /// the [`RootKind::Hels`] root scalars in combination order.
    ///
    /// For a single color flow (`NCOLOR = 1`) each combination's root is a scalar `M`,
    /// and the constant color factor `CF(1,1)` multiplies the helicity sum *after* it
    /// is formed (`CF · Σ_hel |M|²`) — preserving the exact floating-point operation
    /// order of a color-free evaluation, since `Σ (CF·x_h) ≠ CF·Σ x_h` bitwise. For
    /// several flows the per-combination JAMPs `J_i` are contracted through the CF
    /// matrix in MadGraph's ZTEMP order, `Σ_i (Σ_j CF_{ji} J_j) · J_i*`, and summed
    /// over combinations. The CF weights scale each JAMP as a real factor, matching
    /// MADGRAPH's real-matrix × complex-JAMP product.
    ///
    /// On a helicity-filtered evaluator (see
    /// [`AmplitudeEvaluator::prune_zero_helicities`]) the sum runs over the
    /// surviving combinations only — bit-for-bit with the full sum, but under that
    /// method's kinematic contract: partonic-CM momenta with the beams along ±z.
    pub fn eval_m2(&self, momenta: &[LorentzVector<F>], scratch: &mut ScratchSpace<F>) -> F {
        if momenta.len() != self.eval.n_ext() {
            return F::zero();
        }
        if self.eval.is_pruned() {
            assert_partonic_cm_beams_along_z(momenta, self.eval.n_in());
        }
        let folded = self.eval.folded_hel();
        // Baked-helicity externals never read the per-evaluation helicity assignment.
        self.fill_for(folded, momenta, scratch);

        let RootKind::Hels { n_flows, locs } = &folded.program().root else {
            panic!("eval_m2 on a program without a helicity-expanded root");
        };
        let n = *n_flows as usize;
        debug_assert_eq!(n, self.eval.n_jamps());

        if n == 1 {
            let mut hel_sum = F::zero();
            for &l in locs.iter() {
                hel_sum = hel_sum + scratch.scalars[l as usize].norm_sqr();
            }
            return hel_sum * self.cf[0];
        }

        // MATRIX1 += Σ_i ( Σ_j CF_{ji}·J_j ) · conj(J_i); the imaginary parts cancel
        // over the i-sum (MADGRAPH assigns the complex product to a real accumulator),
        // so only the real part contributes.
        let mut total = F::zero();
        for jamps in locs.chunks_exact(n) {
            for i in 0..n {
                let mut ztemp = C::new(F::zero(), F::zero());
                for (j, &lj) in jamps.iter().enumerate() {
                    ztemp = ztemp + scratch.scalars[lj as usize].scale(self.cf[j * n + i]);
                }
                total = total + (ztemp * scratch.scalars[jamps[i] as usize].conj()).re;
            }
        }
        total
    }

    /// Fill `jamp2` with the per-flow helicity-summed diagonal
    /// `JAMP2(i) = Σ_hel |JAMPᵢ(p)|²` — MadGraph's `SELECT_COLOR` input.
    ///
    /// This is *not* a decomposition of |M|²: the color-flow basis is not
    /// orthogonal, so `Σᵢ JAMP2(i)` differs from the CF contraction
    /// [`eval_m2`](Self::eval_m2) returns. It is the categorical weight vector a
    /// per-event color-flow selection draws from, and it enters nothing else — no
    /// integrand, no cross section.
    ///
    /// Kept separate from `eval_m2` so the integration path never forms it: the
    /// consumer is per accepted event, not per probe. `jamp2` must hold one entry
    /// per flow; for `NCOLOR = 1` the single entry is `Σ_hel |M|²` with the
    /// constant color factor left off (it cancels in the selection probability).
    ///
    /// On a helicity-filtered evaluator the sum runs over the surviving
    /// combinations only, under the same partonic-CM kinematic contract
    /// [`eval_m2`](Self::eval_m2) documents.
    pub fn eval_jamp2(
        &self,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        jamp2: &mut [F],
    ) {
        assert_eq!(
            jamp2.len(),
            self.eval.n_flows(),
            "jamp2 buffer must hold one entry per color flow"
        );
        for slot in jamp2.iter_mut() {
            *slot = F::zero();
        }
        if momenta.len() != self.eval.n_ext() {
            return;
        }
        if self.eval.is_pruned() {
            assert_partonic_cm_beams_along_z(momenta, self.eval.n_in());
        }
        let folded = self.eval.folded_hel();
        self.fill_for(folded, momenta, scratch);

        let RootKind::Hels { n_flows, locs } = &folded.program().root else {
            panic!("eval_jamp2 on a program without a helicity-expanded root");
        };
        let n = *n_flows as usize;
        debug_assert_eq!(n, self.eval.n_jamps());

        let pairs = self.eval.jamp2_pairs();
        if pairs.is_empty() {
            for jamps in locs.chunks_exact(n) {
                for (acc, &l) in jamp2.iter_mut().zip(jamps) {
                    *acc = *acc + scratch.scalars[l as usize].norm_sqr();
                }
            }
            return;
        }
        // Under a squared-order split, MadGraph's `JAMP2(i)` sums
        // `|Re JAMP(i,M)·JAMP(i,N)*|` over the selected class pairs
        // (`matrix_madevent_group_v4.inc:380-388`).
        for jamps in locs.chunks_exact(n) {
            for &(x, y, flow) in pairs {
                let term =
                    scratch.scalars[jamps[x] as usize] * scratch.scalars[jamps[y] as usize].conj();
                jamp2[flow] = jamp2[flow] + term.re.abs();
            }
        }
    }

    /// Fill `amp2` with the per-configuration helicity-summed squared amplitude
    /// `AMP2(c) = Σ_hel |Σ_{a ∈ c} A_a(p)|²` — MadGraph's `AMP2` array.
    ///
    /// The amplitudes of one configuration are summed *coherently* and the sum
    /// squared, which is `get_amp2_lines`' own `(Σ_a AMP(a))·dconjg(Σ_a AMP(a))`
    /// over every amplitude of every diagram MadGraph's channel mapping calls one
    /// topology. Each `AMP(a)` is a colour-stripped diagram amplitude carrying
    /// neither the symmetry factor, the Fermi sign nor the colour coefficient the
    /// JAMPs multiply it by, exactly as MadGraph's is.
    ///
    /// This is the distribution MadEvent's per-event integration configuration
    /// follows: under single-diagram-enhanced multi-channel integration configuration
    /// `j`'s integrand carries the factor `AMP2_j / Σ_i AMP2_i`, so at a phase-space
    /// point the configurations are distributed by that share — independently of how
    /// the point was sampled. It selects an event's colour flow (through the
    /// configuration's `ICOLAMP` mask) and nothing else: no integrand, no cross
    /// section.
    ///
    /// `amp2` must hold one entry per configuration
    /// ([`AmplitudeEvaluator::n_configs`](super::compile::AmplitudeEvaluator::n_configs)).
    /// On a helicity-filtered evaluator the sum runs over the surviving combinations
    /// only, under the same partonic-CM kinematic contract
    /// [`eval_m2`](Self::eval_m2) documents — and, unlike the JAMP diagonal, that is
    /// not a bit-for-bit-neutral restriction: a combination can be dropped because the
    /// *coherent* amplitude cancels while the individual diagram amplitudes do not.
    /// The pruned and unpruned `AMP2` are pinned against each other, and against
    /// MadGraph's own array, by the amplitude gate.
    pub fn eval_amp2(
        &self,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        amp2: &mut [F],
    ) {
        assert_eq!(
            amp2.len(),
            self.eval.n_configs(),
            "amp2 buffer must hold one entry per integration configuration"
        );
        for slot in amp2.iter_mut() {
            *slot = F::zero();
        }
        if momenta.len() != self.eval.n_ext() {
            return;
        }
        if self.eval.is_pruned() {
            assert_partonic_cm_beams_along_z(momenta, self.eval.n_in());
        }
        let folded = self.eval.folded_hel();
        self.fill_for(folded, momenta, scratch);
        self.filled_amp2(scratch, amp2);
    }

    /// [`eval_amp2`](Self::eval_amp2) at the point `scratch` was last filled
    /// at, read off the configuration amplitudes that fill left in it rather
    /// than filling again: after [`eval_m2`](Self::eval_m2) at `p`, the `AMP2`
    /// of `p` at the pools that evaluation ran with, at no second evaluation.
    /// `amp2` is overwritten.
    pub(crate) fn filled_amp2(&self, scratch: &ScratchSpace<F>, amp2: &mut [F]) {
        assert_eq!(
            amp2.len(),
            self.eval.n_configs(),
            "amp2 buffer must hold one entry per integration configuration"
        );
        for slot in amp2.iter_mut() {
            *slot = F::zero();
        }
        let program = self.eval.folded_hel().program();
        let n = program.n_amps as usize;
        if n == 0 {
            return;
        }
        // One pass along each row, closing a configuration's coherent sum where
        // its last amplitude sits. A configuration of no amplitude closes nowhere
        // and keeps its zero, which adding the empty sum's `+0` would not change.
        let ends = self.eval.config_ends();
        debug_assert_eq!(ends.len(), n, "configuration spans cover the row");
        let rows = program.amp_locs.chunks_exact(n);
        for (row, weights) in rows.zip(program.amp_weights.chunks_exact(n)) {
            let mut coherent = C::new(F::zero(), F::zero());
            for ((&l, &w), &end) in row.iter().zip(weights).zip(ends) {
                coherent = coherent + self.weighted(w, scratch.scalars[l as usize]);
                if let Some(acc) = amp2.get_mut(end as usize) {
                    *acc = *acc + coherent.norm_sqr();
                    coherent = C::new(F::zero(), F::zero());
                }
            }
        }
    }

    /// Fill `hel_m2` with the per-combination squared matrix element `|M_c(p)|²`,
    /// colour-contracted through CF — MadGraph's `SELECT_HEL` input.
    ///
    /// This *is* a decomposition of |M|²: the CF contraction is a sum over helicity
    /// combinations, so `Σ_c hel_m2[c]` is the value [`eval_m2`](Self::eval_m2)
    /// returns (to rounding — the two associate the same terms differently). It is
    /// the categorical weight vector a per-event helicity selection draws from, and
    /// it enters nothing else: no integrand, no cross section.
    ///
    /// Kept separate from `eval_m2` for the same reason
    /// [`eval_jamp2`](Self::eval_jamp2) is — the consumer is per accepted event, not
    /// per probe, so the integration path never forms it. `hel_m2` must hold one
    /// entry per *surviving* helicity combination
    /// ([`AmplitudeEvaluator::helicities`](crate::helas::eval::AmplitudeEvaluator::helicities)),
    /// which on a helicity-filtered evaluator is the pruned set, under the same
    /// partonic-CM kinematic contract [`eval_m2`](Self::eval_m2) documents.
    pub(crate) fn eval_hel_m2(
        &self,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        hel_m2: &mut [F],
    ) {
        assert_eq!(
            hel_m2.len(),
            self.eval.helicities().len(),
            "hel_m2 buffer must hold one entry per helicity combination"
        );
        for slot in hel_m2.iter_mut() {
            *slot = F::zero();
        }
        if momenta.len() != self.eval.n_ext() {
            return;
        }
        if self.eval.is_pruned() {
            assert_partonic_cm_beams_along_z(momenta, self.eval.n_in());
        }
        let folded = self.eval.folded_hel();
        self.fill_for(folded, momenta, scratch);
        self.contract_per_combination(folded, scratch, hel_m2);
    }

    /// The JAMPs of every surviving helicity combination at `momenta`, written to
    /// `out` as `out[combo * n_jamps + jamp]` (one JAMP per flow, or per
    /// `(order class, flow)` under a squared-order split,
    /// [`AmplitudeEvaluator::jamp_slots`]) — the complex objects
    /// [`eval_m2`](Self::eval_m2) contracts through [`cf_weights`](Self::cf_weights)
    /// and sums. Reuses `out`'s allocation.
    ///
    /// On a helicity-filtered evaluator this is under the same partonic-CM
    /// kinematic contract [`eval_m2`](Self::eval_m2) documents.
    pub(crate) fn eval_hel_jamps(
        &self,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        out: &mut Vec<C<F>>,
    ) {
        out.clear();
        if momenta.len() != self.eval.n_ext() {
            return;
        }
        if self.eval.is_pruned() {
            assert_partonic_cm_beams_along_z(momenta, self.eval.n_in());
        }
        let folded = self.eval.folded_hel();
        self.fill_for(folded, momenta, scratch);
        let RootKind::Hels { locs, .. } = &folded.program().root else {
            panic!("eval_hel_jamps on a program without a helicity-expanded root");
        };
        out.extend(locs.iter().map(|&l| scratch.scalars[l as usize]));
    }

    /// The colour-correlated squared amplitudes `⟨M|T_i·T_k|M⟩` of every pair of
    /// coloured external legs, written to `out` in the order of
    /// [`BoundColorCorrelations::pairs`]; returns the uncorrelated `⟨M|M⟩`, the value
    /// [`eval_m2`](Self::eval_m2) has at the point.
    ///
    /// Both are summed over colour and helicity and not averaged. `T_i` is the colour
    /// charge of leg `i` (Catani and Seymour, hep-ph/9605323, Eqs. `colam` and
    /// `ccamp`, without the latter's `1/n_c` of the initial-state legs), so
    /// `Σ_{k≠i} ⟨T_i·T_k⟩ = −C_i ⟨M|M⟩` for each coloured leg `i`.
    ///
    /// `momenta` are physical, incoming first, **in any frame**. `correlations` are
    /// this amplitude's own
    /// ([`AmplitudeEvaluator::color_correlations`](super::compile::AmplitudeEvaluator::color_correlations)
    /// bound at `F`). One helicity pass serves every pair, and it is the pass
    /// `eval_m2` makes, so calling `eval_m2` at the same point and scratch adds none.
    /// A wrong number of momenta gives zeros, as `eval_m2` does.
    ///
    /// # Panics
    /// If `out` does not hold one entry per pair, if `correlations` belong to a
    /// subprocess whose legs carry other colours or with another number of flows, or if this
    /// evaluator's helicities are pruned.
    pub fn eval_color_correlated_m2(
        &self,
        correlations: &BoundColorCorrelations<F>,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        out: &mut [F],
    ) -> F {
        assert_eq!(
            out.len(),
            correlations.pairs().len(),
            "the output must hold one entry per pair of coloured legs"
        );
        assert!(
            !self.eval.is_pruned(),
            "a colour-correlated amplitude is evaluated on an unpruned evaluator"
        );
        assert!(
            correlations.belong_to(self.eval.external_colors(), self.eval.n_jamps()),
            "the correlations were built for another subprocess"
        );
        for slot in out.iter_mut() {
            *slot = F::zero();
        }
        // Leaves the arenas holding every combination's JAMPs at `momenta`.
        let m2 = self.eval_m2(momenta, scratch);
        if momenta.len() != self.eval.n_ext() {
            return m2;
        }
        let RootKind::Hels { n_flows, locs } = &self.eval.folded_hel().program().root else {
            panic!("colour correlations on a program without a helicity-expanded root");
        };
        for jamps in locs.chunks_exact(*n_flows as usize) {
            correlations.accumulate(|f| scratch.scalars[jamps[f] as usize], out);
        }
        m2
    }

    /// The colour-correlated squared amplitudes with the spin of the gluon `gluon`
    /// contracted with the real four-vector `q`, written to `out` in the order of
    /// [`BoundColorCorrelations::pairs`]; returns the colour-diagonal one.
    ///
    /// Write the amplitude as `M = V_μ(λ) M^μ`, with `V(λ)` the leg's polarisation
    /// vector as it enters: `ε(p,λ)` for an incoming gluon, `ε(p,λ)*` for an outgoing
    /// one. The results are
    ///
    /// ```text
    /// B(q)    = Σ' ⟨q·M | q·M⟩,     B_ik(q) = Σ' ⟨q·M | T_i·T_k | q·M⟩,
    /// q·M = q_μ M^μ = −Σ_λ (q·V(λ)*) M(λ),
    /// ```
    ///
    /// `Σ'` running over the helicities of the other legs and over colour, neither
    /// averaged. So `q^μ q^ν` contracts the tensor whose contraction with `−g_μν` is
    /// the ordinary `B` and `B_ik` of
    /// [`eval_color_correlated_m2`](Self::eval_color_correlated_m2), with no sign and
    /// no factor beside it: `B(q) ≥ 0`, and `B(q₁) + B(q₂) = B`,
    /// `B_ik(q₁) + B_ik(q₂) = B_ik` for two orthogonal vectors with `q₁² = q₂² = −1`,
    /// both orthogonal to the gluon's momentum. A dipole whose splitting kernel is
    /// `a (−g^μν) + c q^μ q^ν` therefore needs `a B_ik + c B_ik(q)`. Every pair of
    /// coloured legs is filled, those without the gluon too, and
    /// `Σ_{k≠i} B_ik(q) = −C_i B(q)` for each coloured leg `i`.
    ///
    /// `q` is meant to be orthogonal to the gluon's momentum `p`. A multiple of `p` in
    /// it drops out, up to rounding of that multiple's size; were `q·p ≠ 0`, the result
    /// would be that of `q` projected on the span of the two polarisation vectors, which
    /// is frame dependent. `q = 0` gives zeros.
    ///
    /// `momenta` are physical, incoming first, **in any frame**. The helicity pass is
    /// the one `eval_m2` and `eval_color_correlated_m2` make, so a call at the same
    /// point and scratch as either adds none. A wrong number of momenta gives zeros.
    ///
    /// # Panics
    /// As [`eval_color_correlated_m2`](Self::eval_color_correlated_m2), and if `gluon`
    /// was built for another subprocess.
    pub fn eval_spin_correlated_m2(
        &self,
        correlations: &BoundColorCorrelations<F>,
        gluon: &SpinCorrelatedLeg,
        q: &LorentzVector<F>,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        out: &mut [F],
    ) -> F {
        assert_eq!(
            out.len(),
            correlations.pairs().len(),
            "the output must hold one entry per pair of coloured legs"
        );
        assert!(
            correlations.belong_to(self.eval.external_colors(), self.eval.n_jamps()),
            "the correlations were built for another subprocess"
        );
        for slot in out.iter_mut() {
            *slot = F::zero();
        }
        let n = self.eval.n_jamps();
        let mut diagonal = F::zero();
        self.for_each_contracted_flows(gluon, q, momenta, scratch, |_, flows| {
            for i in 0..n {
                let mut ket = C::new(F::zero(), F::zero());
                for (j, &jamp) in flows.iter().enumerate() {
                    ket = ket + jamp.scale(self.cf[j * n + i]);
                }
                diagonal = diagonal + (ket * flows[i].conj()).re;
            }
            correlations.accumulate(|f| flows[f], out);
        });
        diagonal
    }

    /// Call `visit(combo, flows)` once per helicity assignment of the legs other than
    /// `gluon`, with `flows` the per-flow `−Σ_λ (q·V(λ)*) J_f(λ)` of
    /// [`eval_spin_correlated_m2`](Self::eval_spin_correlated_m2) and `combo` the index
    /// of one of the two full combinations that have this assignment.
    pub(super) fn for_each_contracted_flows(
        &self,
        gluon: &SpinCorrelatedLeg,
        q: &LorentzVector<F>,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
        mut visit: impl FnMut(usize, &[C<F>]),
    ) {
        assert!(
            !self.eval.is_pruned(),
            "a spin-correlated amplitude is evaluated on an unpruned evaluator"
        );
        assert!(
            gluon.belongs_to(self.eval),
            "the spin-correlated leg was built for another subprocess"
        );
        if momenta.len() != self.eval.n_ext() {
            return;
        }
        let folded = self.eval.folded_hel();
        self.fill_for(folded, momenta, scratch);
        let RootKind::Hels { n_flows, locs } = &folded.program().root else {
            panic!("spin correlations on a program without a helicity-expanded root");
        };
        let n = *n_flows as usize;

        let leg = gluon.leg();
        let nsv = if leg < self.eval.n_in() { -1 } else { 1 };
        // A real `q` contracted with V* is the conjugate of its contraction with V.
        let [minus, plus] = [-1, 1].map(|helicity| {
            -VectorWf::vxxxxx(momenta[leg], F::zero(), helicity, nsv)
                .eps
                .dot_lorentz(q)
                .conj()
        });

        // Taken out of the workspace so the scalar arena stays readable beside it.
        let mut flows = std::mem::take(&mut scratch.contracted);
        for &[m, p] in gluon.combinations() {
            flows.clear();
            flows.extend(
                locs[m * n..(m + 1) * n]
                    .iter()
                    .zip(&locs[p * n..(p + 1) * n])
                    .map(|(&m, &p)| {
                        scratch.scalars[m as usize] * minus + scratch.scalars[p as usize] * plus
                    }),
            );
            visit(m, &flows);
        }
        scratch.contracted = flows;
    }

    /// The weights [`eval_m2`](Self::eval_m2) contracts the JAMPs with:
    /// `n_jamps²` entries, `cf[j * n_jamps + i]` weighting `J_j` against
    /// `conj(J_i)`, so `|M|² = Σ_hel Re Σ_ij cf[j·n+i] J_j conj(J_i)`.
    pub(crate) fn cf_weights(&self) -> &[F] {
        &self.cf
    }

    /// Contract the filled helicity-expanded root into one CF-weighted `|M_c|²` per
    /// helicity combination, `out[c]`. The arenas must already hold this point's
    /// values.
    ///
    /// Each entry is non-negative — CF is positive semidefinite — unless a
    /// squared-order selection keeps an interference term without its squares
    /// ([`AmplitudeEvaluator::is_signed`]). The imaginary parts cancel over the
    /// JAMP sum, so only the real part contributes (the same combination
    /// `eval_m2` accumulates over, per combination instead of pooled).
    fn contract_per_combination(&self, folded: &Folded, scratch: &ScratchSpace<F>, out: &mut [F]) {
        let RootKind::Hels { n_flows, locs } = &folded.program().root else {
            panic!("per-helicity |M|² on a program without a helicity-expanded root");
        };
        let n = *n_flows as usize;
        debug_assert_eq!(locs.len(), out.len() * n);

        for (t, jamps) in out.iter_mut().zip(locs.chunks_exact(n)) {
            *t = self.contract_combination(jamps, scratch);
        }
    }

    /// One combination's CF-weighted `|M_c|²` from its JAMPs at the scalar-arena
    /// locations `jamps` (one per flow): the term
    /// [`contract_per_combination`](Self::contract_per_combination) forms per combination.
    fn contract_combination(&self, jamps: &[u32], scratch: &ScratchSpace<F>) -> F {
        let n = jamps.len();
        if n == 1 {
            return scratch.scalars[jamps[0] as usize].norm_sqr() * self.cf[0];
        }
        let mut t = F::zero();
        for i in 0..n {
            let mut ztemp = C::new(F::zero(), F::zero());
            for (j, &lj) in jamps.iter().enumerate() {
                ztemp = ztemp + scratch.scalars[lj as usize].scale(self.cf[j * n + i]);
            }
            t = t + (ztemp * scratch.scalars[jamps[i] as usize].conj()).re;
        }
        t
    }

    /// Per helicity combination `helicities[c]`, its CF-weighted `|M_c|²` at `momenta`,
    /// from one forward pass of the unexpanded arena per combination.
    ///
    /// Each pass runs the per-node arithmetic the helicity-expanded program runs for that
    /// combination (the same kernels on the same operands), and the contraction is the
    /// one the expanded read-out applies, so every entry is bitwise the expanded
    /// program's — without the expansion ever being built.
    pub(super) fn combination_weights(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[Vec<i32>],
        scratch: &mut ScratchSpace<F>,
    ) -> Vec<F> {
        let folded = self.eval.folded();
        resolve_moms(folded, momenta, scratch);
        helicities
            .iter()
            .map(|hel| {
                let env = self.eval_env(folded, momenta, hel, None);
                fill_arenas(folded, &env, scratch);
                match &folded.program().root {
                    RootKind::Single(loc) => {
                        self.contract_combination(std::slice::from_ref(loc), scratch)
                    }
                    RootKind::Flows(locs) => self.contract_combination(locs, scratch),
                    RootKind::Hels { .. } => {
                        unreachable!("the unexpanded arena has no helicity-expanded root")
                    }
                }
            })
            .collect()
    }

    /// [`combination_weights`](Self::combination_weights) read off the full
    /// helicity-expanded program instead: the reference the per-combination passes
    /// are checked against.
    #[cfg(test)]
    pub(super) fn combination_weights_expanded(
        &self,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
    ) -> Vec<F> {
        let folded = self.eval.folded_hel();
        self.fill_for(folded, momenta, scratch);
        let mut ts = vec![F::zero(); self.eval.helicities().len()];
        self.contract_per_combination(folded, scratch, &mut ts);
        ts
    }

    /// The per-flow JAMPs of every helicity combination, `out[combo][flow]`, read
    /// off the helicity-expanded root — the same scratch slots
    /// [`eval_m2`](Self::eval_m2) and [`eval_jamp2`](Self::eval_jamp2) accumulate
    /// from. Allocates; a validation handle, not a hot path.
    #[cfg(test)]
    pub(super) fn hel_jamps(
        &self,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
    ) -> Vec<Vec<C<F>>> {
        let folded = self.eval.folded_hel();
        self.fill_for(folded, momenta, scratch);
        let RootKind::Hels { n_flows, locs } = &folded.program().root else {
            panic!("hel_jamps on a program without a helicity-expanded root");
        };
        locs.chunks_exact(*n_flows as usize)
            .map(|jamps| jamps.iter().map(|&l| scratch.scalars[l as usize]).collect())
            .collect()
    }

    /// Mark the helicity combinations that contribute at this phase-space point:
    /// sets `good[c] = true` for every combination whose |M_c|² (CF-contracted, as
    /// `eval_m2` forms it) exceeds `Σ_c |M_c|² · rel_threshold / NCOMB`; other
    /// entries are left untouched, so repeated calls accumulate across probe points.
    ///
    /// This is MadGraph's helicity-filter criterion (`DABS(TS(I)) .GT.
    /// ANS*LIMHEL/NCOMB` in its init-mode survey). A relative threshold — rather
    /// than an exact-zero test — is needed because identically-zero combinations
    /// come in two kinds: chirality-forbidden ones propagate the *structural* zeros
    /// of the massless-spinor components and evaluate to exact `0.0`, but
    /// MHV-type zeros (e.g. all-plus gluons) cancel *across* diagrams and leave
    /// O(ε²) floating-point residues in |M_c|².
    /// Backs [`AmplitudeEvaluator::prune_zero_helicities`], which chooses the
    /// threshold. Marks nothing when the point's total is zero or non-finite.
    pub(super) fn mark_contributing_helicities(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[Vec<i32>],
        rel_threshold: F,
        scratch: &mut ScratchSpace<F>,
        good: &mut [bool],
    ) {
        debug_assert_eq!(helicities.len(), good.len());
        // Per-combination T_c: the CF-contracted |M_c|², nonnegative because CF is
        // positive semidefinite, unless a squared-order selection keeps an
        // interference term alone, when its sign is the kinematics'. MadGraph
        // compares moduli (`DABS(TS(I))` against `ANS = Σ DABS(T)`), which on a
        // nonnegative T_c is T_c itself. The threshold below is relative to their
        // sum, so a common positive factor on every T_c leaves the filter unchanged.
        let mut ts = self.combination_weights(momenta, helicities, scratch);
        for t in ts.iter_mut() {
            *t = t.abs();
        }
        let ans = ts.iter().fold(F::zero(), |acc, &t| acc + t);
        if !(ans > F::zero()) {
            return;
        }
        let ncomb = num_traits::cast::<usize, F>(good.len()).expect("NCOMB representable");
        let cut = ans * rel_threshold / ncomb;
        for (g, &t) in good.iter_mut().zip(&ts) {
            *g = *g || t > cut;
        }
    }

    /// Evaluate the complex amplitude M for a single helicity configuration (the
    /// coherent sum over all diagrams).
    pub fn eval_amplitude(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[i32],
        scratch: &mut ScratchSpace<F>,
    ) -> C<F> {
        if momenta.len() != self.eval.n_ext() || helicities.len() != self.eval.n_ext() {
            return C::new(F::zero(), F::zero());
        }
        self.run(momenta, helicities, None, scratch)
    }

    /// Fill the result arenas with `momenta`'s currents through the helicity-expanded
    /// program, unless they already hold exactly that.
    ///
    /// A hit needs the same amplitude, the same constant pools (both named by
    /// [`fill_token`](Self::fill_token)) and bit-identical momenta, so the values the
    /// forward pass would write are the ones already there — the reuse is exact, not
    /// approximate. It is what makes a second read-out of one point (`AMP2` before the
    /// matrix element on a configuration-drawing integrand; the three event diagonals
    /// after it) cost its read-out and not another pass.
    ///
    /// The stamp lives in the workspace, which is per thread, so no thread can observe
    /// another's fill. Every other writer of the arenas clears it in [`fill_arenas`].
    #[inline]
    fn fill_for(
        &self,
        folded: &Folded,
        momenta: &[LorentzVector<F>],
        scratch: &mut ScratchSpace<F>,
    ) {
        if scratch.holds(self.fill_token, momenta) {
            return;
        }
        resolve_moms(folded, momenta, scratch);
        let env = self.eval_env(folded, momenta, &[], None);
        fill_arenas(folded, &env, scratch);
        scratch.record_fill(self.fill_token, momenta);
    }

    /// The per-evaluation immutable context for one (momenta, helicity) point,
    /// reading `folded`'s external-leg table (the base or helicity-expanded arena).
    fn eval_env<'e>(
        &'e self,
        folded: &'e Folded,
        momenta: &'e [LorentzVector<F>],
        helicities: &'e [i32],
        replaced_polarization: Option<(usize, &'e LorentzVector<F>)>,
    ) -> EvalEnv<'e, F> {
        EvalEnv {
            consts_c: &self.consts_c,
            consts_f: &self.consts_f,
            ext_legs: folded.ext_legs(),
            momenta,
            helicities,
            replaced_polarization,
        }
    }

    /// Walk the folded arena for one (momenta, helicity) point. `replaced`
    /// substitutes one external boson's polarisation with a given vector (test-only).
    fn run(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[i32],
        replaced: Option<(usize, &LorentzVector<F>)>,
        scratch: &mut ScratchSpace<F>,
    ) -> C<F> {
        let folded = self.eval.folded();
        resolve_moms(folded, momenta, scratch);
        let env = self.eval_env(folded, momenta, helicities, replaced);
        run_forward_typed(folded, &env, scratch)
    }

    /// Walk the folded arena for one (momenta, helicity) point, returning the
    /// per-flow JAMPs `J_i` — the scalar children of the [`Op::Flows`] root. Backs the
    /// per-flow JAMP probes ([`eval_m2`](Self::eval_m2) reads its JAMPs from the
    /// helicity-expanded root instead).
    ///
    /// This is the finest linear object the evaluator exposes, and the only one at
    /// which a per-flow phase, a per-flow normalisation, or a permutation of the
    /// colour basis is observable: [`eval_m2`](Self::eval_m2) contracts the flows
    /// through CF and [`eval_jamp2`](Self::eval_jamp2) squares them, so both are
    /// blind to a phase. Allocates per call; a validation handle, not a hot path.
    pub fn run_flows(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[i32],
        scratch: &mut ScratchSpace<F>,
    ) -> Vec<C<F>> {
        let folded = self.eval.folded();
        resolve_moms(folded, momenta, scratch);
        let env = self.eval_env(folded, momenta, helicities, None);
        run_forward_flows_typed(folded, &env, scratch)
    }

    /// The per-configuration diagram amplitudes `A_d` at one `(momenta, helicity)`
    /// point, in the flattened
    /// [`config_amp_counts`](super::compile::AmplitudeEvaluator::config_amp_counts)
    /// layout — the complex objects [`eval_amp2`](Self::eval_amp2) squares.
    ///
    /// This is the level at which the configuration amplitudes are comparable to
    /// MadGraph's `AMP()` directly: they carry neither the colour coefficient nor
    /// the symmetry factor and Fermi sign the JAMPs multiply them by, exactly as
    /// `AMP()` does not. `eval_amp2` takes the modulus, so it is blind to a phase
    /// and to a permutation within a configuration; this is not. Allocates per
    /// call; a validation handle, not a hot path.
    pub fn run_config_amps(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[i32],
        scratch: &mut ScratchSpace<F>,
    ) -> Vec<C<F>> {
        let folded = self.eval.folded();
        resolve_moms(folded, momenta, scratch);
        let env = self.eval_env(folded, momenta, helicities, None);
        fill_arenas(folded, &env, scratch);
        let program = folded.program();
        program
            .amp_locs
            .iter()
            .zip(program.amp_weights.iter())
            .map(|(&l, &w)| self.weighted(w, scratch.scalars[l as usize]))
            .collect()
    }

    /// A configuration amplitude from its arena value and constant weight.
    fn weighted(&self, w: AmpWeight, value: C<F>) -> C<F> {
        match w {
            AmpWeight::Real(i) => value * self.consts_f[i as usize],
            AmpWeight::Complex(i) => value * self.consts_c[i as usize],
        }
    }

    /// Test-only: evaluate the amplitude with one external boson's polarisation ε^μ
    /// replaced by its 4-momentum q^μ (full-amplitude Ward-identity check).
    #[cfg(test)]
    fn eval_amplitude_ward(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[i32],
        ward_leg: usize,
        scratch: &mut ScratchSpace<F>,
    ) -> C<F> {
        self.run(
            momenta,
            helicities,
            Some((ward_leg, &momenta[ward_leg])),
            scratch,
        )
    }

    /// Test-only: the per-flow JAMPs at one helicity assignment with the polarisation
    /// vector of the external boson `leg` replaced by `polarization`; the leg's own
    /// helicity is not read. One entry where the process has a single flow.
    #[cfg(test)]
    pub(super) fn flows_with_polarization(
        &self,
        momenta: &[LorentzVector<F>],
        helicities: &[i32],
        leg: usize,
        polarization: &LorentzVector<F>,
        scratch: &mut ScratchSpace<F>,
    ) -> Vec<C<F>> {
        let replaced = Some((leg, polarization));
        if self.eval.n_jamps() == 1 {
            return vec![self.run(momenta, helicities, replaced, scratch)];
        }
        let folded = self.eval.folded();
        resolve_moms(folded, momenta, scratch);
        let env = self.eval_env(folded, momenta, helicities, replaced);
        run_forward_flows_typed(folded, &env, scratch)
    }
}

impl<'a> BoundAmplitude<'a, f64> {
    /// Rebind this scalar amplitude onto an `N`-wide SIMD lane pack, splatting each
    /// card constant across all lanes. The lane amplitude borrows the same compiled
    /// evaluator; build it once, pair it with its own
    /// [`scratch_space`](BoundAmplitude::scratch_space), and evaluate `N` points at a
    /// time with [`eval_m2_lanes`] to keep the hot loop allocation-free.
    ///
    /// [`eval_m2_lanes`]: fn@eval_m2_lanes
    pub fn broadcast_lanes<const N: usize>(&self) -> BoundAmplitude<'a, LaneField<N>>
    where
        Lanes<N>: SupportedLanes<N>,
        LaneField<N>: Real,
    {
        let consts_c = self
            .consts_c
            .iter()
            .map(|z| C::new(LaneField::splat(z.re), LaneField::splat(z.im)))
            .collect();
        let consts_f = self.consts_f.iter().map(|&x| LaneField::splat(x)).collect();
        let cf = self.cf.iter().map(|&x| LaneField::splat(x)).collect();
        BoundAmplitude::new(self.eval, consts_c, consts_f, cf)
    }
}

/// Color- and helicity-summed |M|² for `N` phase-space points in one lane-batched
/// pass. `points[k]` is the external 4-momenta of point `k` in [`eval_m2`] order;
/// the returned lane `k` is bit-identical to the scalar [`eval_m2`] at `points[k]`,
/// provided the batch is kinematically homogeneous (see the [`lanes`](super::lanes)
/// contract). `amp` is a lane amplitude from [`BoundAmplitude::broadcast_lanes`].
///
/// [`eval_m2`]: BoundAmplitude::eval_m2
pub fn eval_m2_lanes<const N: usize>(
    amp: &BoundAmplitude<'_, LaneField<N>>,
    points: &[&[LorentzVector<f64>]; N],
    scratch: &mut ScratchSpace<LaneField<N>>,
) -> [f64; N]
where
    Lanes<N>: SupportedLanes<N>,
    LaneField<N>: Real,
{
    let momenta = pack_lane_points(points);
    eval_m2_lanes_packed(amp, &momenta, scratch)
}

/// Transpose `N` scalar phase-space points, each in [`eval_m2`] order, into the
/// array-of-structures-to-structure-of-arrays lane-packed momentum list that
/// [`eval_m2_lanes_packed`] consumes. Split out so a caller holding lane-packed
/// kinematics — or one measuring what the transpose itself costs — can hoist it
/// out of the evaluation loop.
///
/// [`eval_m2`]: BoundAmplitude::eval_m2
pub fn pack_lane_points<const N: usize>(
    points: &[&[LorentzVector<f64>]; N],
) -> Vec<LorentzVector<LaneField<N>>>
where
    Lanes<N>: SupportedLanes<N>,
    LaneField<N>: Real,
{
    transpose_points(points)
}

/// [`eval_m2_lanes`] on momenta that are already lane-packed by
/// [`pack_lane_points`]: the same colour- and helicity-summed |M|², one value per
/// lane, with no transpose in the call.
pub fn eval_m2_lanes_packed<const N: usize>(
    amp: &BoundAmplitude<'_, LaneField<N>>,
    momenta: &[LorentzVector<LaneField<N>>],
    scratch: &mut ScratchSpace<LaneField<N>>,
) -> [f64; N]
where
    Lanes<N>: SupportedLanes<N>,
    LaneField<N>: Real,
{
    unpack(amp.eval_m2(momenta, scratch))
}

/// Test helper: evaluate the folded arena through the generic [`WaveformSlot`] forward
/// pass, returning the root slot. Nodes are visited in arena (storage) order; each node's
/// children are already computed and read from `res` by id, so a shared (DAG) node is
/// evaluated exactly once. Rooting a sub-tree returns that node's slot, which the
/// per-diagram probes read. It shares the kernels with production but not the typed
/// [`Program`](super::layout::Program) that `fill_arenas` runs, so a probe through it
/// checks rooting, lowering and kernels, not the production instruction stream. The
/// `probe_bridge` test pins the probes' scalar amplitudes, per amplitude and per flow,
/// to that program's.
#[cfg(test)]
pub(super) fn run_forward_slot<F: Real>(
    folded: &Folded,
    env: &EvalEnv<'_, F>,
    res: &mut Vec<WaveformSlot<F>>,
) -> WaveformSlot<F> {
    let ast = &folded.ast;
    res.clear();
    res.reserve(ast.len());
    for id in ast.iter() {
        let ids = ast.children_ids(id);
        let value = apply(ast.value(id), ids.len(), |i| &res[ids[i] as usize], env);
        cross_check_node(
            folded.analysis(),
            id,
            &value,
            env.momenta,
            env.replaced_polarization.is_none(),
        );
        res.push(value);
    }
    res[ast.root() as usize]
}

/// Check the kinematic contract a helicity-pruned evaluator requires: two incoming
/// legs, each along the z axis (zero transverse momentum), with zero total incoming
/// 3-momentum (partonic CM). A combination `prune_zero_helicities` drops can be an
/// exact identity in this frame yet contribute at the ~1e-3 level once the event is
/// boosted — massive-particle helicity is not boost invariant, so J_z conservation
/// about the beam axis (which zeroes those combinations) only holds in the frame the
/// pruning survey used. Compiled into debug builds and `extended-validation` only;
/// released binaries pay nothing for it.
#[inline]
fn assert_partonic_cm_beams_along_z<F: Real>(momenta: &[LorentzVector<F>], n_in: usize) {
    #[cfg(any(debug_assertions, feature = "extended-validation"))]
    {
        assert_eq!(
            n_in, 2,
            "pruned evaluator has {n_in} incoming legs; the pruning survey only \
             probes 2 → n kinematics"
        );
        let tol: F = num_traits::cast(1e-6_f64).expect("tolerance representable");
        let scale = momenta[0].e().abs().max(momenta[1].e().abs()).max(F::one());
        let small = |x: F| x.abs() <= tol * scale;

        assert!(
            small(momenta[0].px())
                && small(momenta[0].py())
                && small(momenta[1].px())
                && small(momenta[1].py()),
            "pruned evaluator requires beams along the z axis; got incoming transverse \
             momenta ({:?}, {:?}) and ({:?}, {:?})",
            momenta[0].px(),
            momenta[0].py(),
            momenta[1].px(),
            momenta[1].py(),
        );

        let px_tot = momenta[0].px() + momenta[1].px();
        let py_tot = momenta[0].py() + momenta[1].py();
        let pz_tot = momenta[0].pz() + momenta[1].pz();
        assert!(
            small(px_tot) && small(py_tot) && small(pz_tot),
            "pruned evaluator requires partonic-CM kinematics (zero total incoming \
             3-momentum); got ({px_tot:?}, {py_tot:?}, {pz_tot:?}) — a boosted input \
             silently revives helicity combinations the pruning survey dropped"
        );
    }
    #[cfg(not(any(debug_assertions, feature = "extended-validation")))]
    {
        let _ = (momenta, n_in);
    }
}

/// Resolve the per-point momentum pool: `scratch.moms[id]` becomes the external-momentum
/// combination the momentum table interns at `id`. Helicity-independent, so callers that
/// loop over helicities (`eval_m2`) resolve it once per point and reuse it.
fn resolve_moms<F: Real>(
    folded: &Folded,
    momenta: &[LorentzVector<F>],
    scratch: &mut ScratchSpace<F>,
) {
    let table = folded.analysis().mom_table();
    scratch.moms.clear();
    scratch.moms.reserve(table.len());
    for id in 0..table.len() as u32 {
        scratch.moms.push(table.resolve(id, momenta));
    }
}

/// Evaluate the whole-amplitude arena through the typed instruction stream, returning the
/// root scalar = M. Assumes [`resolve_moms`] has populated the momentum pool for this point.
fn run_forward_typed<F: Real>(
    folded: &Folded,
    env: &EvalEnv<'_, F>,
    scratch: &mut ScratchSpace<F>,
) -> C<F> {
    fill_arenas(folded, env, scratch);
    match &folded.program().root {
        RootKind::Single(loc) => scratch.scalars[*loc as usize],
        _ => panic!("run_forward_typed on a multi-root amplitude"),
    }
}

/// Evaluate a `Flows`-rooted arena through the typed instruction stream, returning each
/// JAMP scalar (the root's children) in flow order. Assumes [`resolve_moms`] has populated
/// the momentum pool for this point. Backs the per-flow JAMP probes.
fn run_forward_flows_typed<F: Real>(
    folded: &Folded,
    env: &EvalEnv<'_, F>,
    scratch: &mut ScratchSpace<F>,
) -> Vec<C<F>> {
    fill_arenas(folded, env, scratch);
    match &folded.program().root {
        RootKind::Flows(locs) => locs.iter().map(|&l| scratch.scalars[l as usize]).collect(),
        _ => panic!("run_forward_flows_typed on a non-Flows amplitude"),
    }
}

/// Arena read in [`fill_arenas`]: plain checked indexing. Under the `unchecked-study`
/// feature it is `get_unchecked`, the floor any bounds-check removal can reach; that
/// build exists only to measure the checks' cost and never ships.
#[inline(always)]
#[track_caller]
fn rd<T, I: std::slice::SliceIndex<[T]> + Clone>(s: &[T], i: I) -> &I::Output {
    #[cfg(feature = "unchecked-study")]
    {
        debug_assert!(s.get(i.clone()).is_some(), "arena read out of range");
        // SAFETY: study build only. `Program::build` draws every operand and result
        // index from `0..arena_sizes[class]`, `ensure_sizes` grows each arena to at
        // least that, and `validate_arenas` re-checks the stream in debug builds.
        unsafe { s.get_unchecked(i) }
    }
    #[cfg(not(feature = "unchecked-study"))]
    {
        &s[i]
    }
}

/// Arena write in [`fill_arenas`]; the counterpart of [`rd`].
#[inline(always)]
#[track_caller]
fn wr<T, I: std::slice::SliceIndex<[T]> + Clone>(s: &mut [T], i: I) -> &mut I::Output {
    #[cfg(feature = "unchecked-study")]
    {
        debug_assert!(s.get(i.clone()).is_some(), "arena write out of range");
        // SAFETY: as for `rd`.
        unsafe { s.get_unchecked_mut(i) }
    }
    #[cfg(not(feature = "unchecked-study"))]
    {
        &mut s[i]
    }
}

/// Run the typed instruction stream, filling the per-class result arenas. Every node
/// writes its result — by direct index (`arena[loc]`) — to the arena its statically-known
/// output class selects; operands are read directly from the arena their class fixes, so no
/// per-value type dispatch happens on the hot path. The remaining per-iteration branches are
/// the instruction dispatch and the slice bounds checks on arena indexing.
fn fill_arenas<F: Real>(folded: &Folded, env: &EvalEnv<'_, F>, scratch: &mut ScratchSpace<F>) {
    let prog = folded.program();
    // Whatever the arenas held is about to be overwritten; only `fill_for` re-stamps
    // them, so every other writer leaves them unreusable.
    scratch.fill_token = 0;
    #[cfg(test)]
    {
        scratch.fills += 1;
    }
    scratch.ensure_sizes(&prog.arena_sizes);
    let ops = &prog.operands;
    let mom_ops = &prog.mom_operands;
    let consts_c = env.consts_c;
    let consts_f = env.consts_f;
    // Every arena is taken once, as a local slice, through split field borrows. Held that
    // way its `ptr`/`len` pair stays in registers for the whole pass; read back through
    // `scratch.<arena>` per instruction the pair has to be reloaded from the `Vec` header
    // each time, because an arena store is a write the compiler cannot prove misses it.
    let ScratchSpace {
        reals,
        scalars,
        vectors,
        multivectors,
        fin,
        fout,
        moms,
        ..
    } = &mut *scratch;
    let reals = reals.as_mut_slice();
    let scalars = scalars.as_mut_slice();
    let vectors = vectors.as_mut_slice();
    let multivectors = multivectors.as_mut_slice();
    let fin = fin.as_mut_slice();
    let fout = fout.as_mut_slice();
    let moms = moms.as_slice();

    for (instr, &loc) in prog.instrs.iter().zip(prog.dest.iter()) {
        let loc = loc as usize;
        match *instr {
            Instr::ComplexConst { pool } => *wr(scalars, loc) = *rd(consts_c, pool as usize),
            Instr::RealConst { pool } => *wr(reals, loc) = *rd(consts_f, pool as usize),
            Instr::ExternalScalar { leg } => {
                let WaveformSlot::Scalar(s) = build_external_slot(env, leg as usize) else {
                    panic!("external scalar leg produced a non-scalar slot");
                };
                *wr(scalars, loc) = s.value;
            }
            Instr::ExternalVector { leg } => {
                let WaveformSlot::Vector(v) = build_external_slot(env, leg as usize) else {
                    panic!("external vector leg produced a non-vector slot");
                };
                *wr(vectors, loc) = v.eps;
            }
            Instr::ExternalFin { leg } => {
                let WaveformSlot::FermionIn(f) = build_external_slot(env, leg as usize) else {
                    panic!("external ket leg produced a non-fermion-in slot");
                };
                *wr(fin, loc) = f.spinor;
            }
            Instr::ExternalFout { leg } => {
                let WaveformSlot::FermionOut(f) = build_external_slot(env, leg as usize) else {
                    panic!("external bra leg produced a non-fermion-out slot");
                };
                *wr(fout, loc) = f.spinor;
            }
            Instr::PropagateScalar {
                input,
                mass,
                width,
                mom,
            } => {
                let out = kernel::propagate_scalar_bare(
                    *rd(scalars, input as usize),
                    rd(moms, mom as usize),
                    *rd(reals, mass as usize),
                    *rd(reals, width as usize),
                );
                *wr(scalars, loc) = out;
            }
            Instr::PropagateVector {
                input,
                mass,
                width,
                mom,
            } => {
                let out = kernel::propagate_vector_bare(
                    rd(vectors, input as usize),
                    rd(moms, mom as usize),
                    *rd(reals, mass as usize),
                    *rd(reals, width as usize),
                );
                *wr(vectors, loc) = out;
            }
            Instr::PropagateFin {
                input,
                mass,
                width,
                mom,
            } => {
                let out = kernel::propagate_fin_bare(
                    rd(fin, input as usize),
                    rd(moms, mom as usize),
                    *rd(reals, mass as usize),
                    *rd(reals, width as usize),
                );
                *wr(fin, loc) = out;
            }
            Instr::PropagateFout {
                input,
                mass,
                width,
                mom,
            } => {
                let out = kernel::propagate_fout_bare(
                    rd(fout, input as usize),
                    rd(moms, mom as usize),
                    *rd(reals, mass as usize),
                    *rd(reals, width as usize),
                );
                *wr(fout, loc) = out;
            }
            Instr::AddScalar { start, len } => {
                let slice = rd(ops, start as usize..(start + len) as usize);
                let mut value = *rd(scalars, rd(slice, 0).index());
                for op in rd(slice, 1..) {
                    value = value + *rd(scalars, op.index());
                }
                *wr(scalars, loc) = value;
            }
            Instr::AddScaled {
                start,
                n_real,
                n_complex,
            } => {
                let start = start as usize;
                let mid = start + 2 * n_real as usize;
                let end = mid + 2 * n_complex as usize;
                let mut value = C::new(F::zero(), F::zero());
                for &[weight, term] in rd(ops, start..mid).as_chunks::<2>().0 {
                    let r = *rd(consts_f, weight.index());
                    value = kernel::scaled_add_real_bare(value, r, *rd(scalars, term.index()));
                }
                for &[weight, term] in rd(ops, mid..end).as_chunks::<2>().0 {
                    let k = *rd(consts_c, weight.index());
                    value = kernel::scaled_add_complex_bare(value, k, *rd(scalars, term.index()));
                }
                *wr(scalars, loc) = value;
            }
            Instr::AddVector { start, len } => {
                let slice = rd(ops, start as usize..(start + len) as usize);
                let mut eps = *rd(vectors, rd(slice, 0).index());
                for op in rd(slice, 1..) {
                    eps = eps + *rd(vectors, op.index());
                }
                *wr(vectors, loc) = eps;
            }
            Instr::AddFin { start, len } => {
                let slice = rd(ops, start as usize..(start + len) as usize);
                let mut spinor = *rd(fin, rd(slice, 0).index());
                for op in rd(slice, 1..) {
                    spinor = spinor + *rd(fin, op.index());
                }
                *wr(fin, loc) = spinor;
            }
            Instr::AddFout { start, len } => {
                let slice = rd(ops, start as usize..(start + len) as usize);
                let mut spinor = *rd(fout, rd(slice, 0).index());
                for op in rd(slice, 1..) {
                    spinor = spinor + *rd(fout, op.index());
                }
                *wr(fout, loc) = spinor;
            }
            Instr::MulScalarC { a, b } => {
                *wr(scalars, loc) = *rd(scalars, a as usize) * *rd(scalars, b as usize);
            }
            Instr::MulScalarR { s, r } => {
                *wr(scalars, loc) = *rd(scalars, s as usize) * *rd(reals, r as usize);
            }
            Instr::ScaleVecC { v, scale } => {
                *wr(vectors, loc) = *rd(vectors, v as usize) * *rd(scalars, scale as usize);
            }
            Instr::ScaleVecR { v, scale } => {
                *wr(vectors, loc) = *rd(vectors, v as usize) * *rd(reals, scale as usize);
            }
            Instr::ScaleFinC { f, scale } => {
                *wr(fin, loc) = *rd(fin, f as usize) * *rd(scalars, scale as usize);
            }
            Instr::ScaleFinR { f, scale } => {
                *wr(fin, loc) = *rd(fin, f as usize) * *rd(reals, scale as usize);
            }
            Instr::ScaleFoutC { f, scale } => {
                *wr(fout, loc) = *rd(fout, f as usize) * *rd(scalars, scale as usize);
            }
            Instr::ScaleFoutR { f, scale } => {
                *wr(fout, loc) = *rd(fout, f as usize) * *rd(reals, scale as usize);
            }
            Instr::GammaVout { bra, ket, reversed } => {
                let out = kernel::gamma_vout_bare(
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                    reversed,
                );
                *wr(vectors, loc) = out;
            }
            Instr::FfvVout {
                bra,
                ket,
                gl,
                gr,
                reversed,
            } => {
                let out = kernel::ffv_vout_bare(
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                    *rd(scalars, gl as usize),
                    *rd(scalars, gr as usize),
                    reversed,
                );
                *wr(vectors, loc) = out;
            }
            Instr::GammaFin { v, f } => {
                let eps = *rd(vectors, v as usize);
                let out = kernel::off_shell_fin_bare(&eps, rd(fin, f as usize));
                *wr(fin, loc) = out;
            }
            Instr::GammaFout { v, f } => {
                let eps = *rd(vectors, v as usize);
                let out = kernel::off_shell_fout_bare(&eps, rd(fout, f as usize));
                *wr(fout, loc) = out;
            }
            Instr::FfvFin { v, f, gl, gr } => {
                let eps = *rd(vectors, v as usize);
                let out = kernel::ffv_fin_bare(
                    &eps,
                    rd(fin, f as usize),
                    *rd(scalars, gl as usize),
                    *rd(scalars, gr as usize),
                );
                *wr(fin, loc) = out;
            }
            Instr::FfvFout { v, f, gl, gr } => {
                let eps = *rd(vectors, v as usize);
                let out = kernel::ffv_fout_bare(
                    &eps,
                    rd(fout, f as usize),
                    *rd(scalars, gl as usize),
                    *rd(scalars, gr as usize),
                );
                *wr(fout, loc) = out;
            }
            Instr::ProjFin { f, chirality } => {
                let out = kernel::proj_fin_bare(rd(fin, f as usize), chirality);
                *wr(fin, loc) = out;
            }
            Instr::ProjFout { f, chirality } => {
                let out = kernel::proj_fout_bare(rd(fout, f as usize), chirality);
                *wr(fout, loc) = out;
            }
            Instr::Gamma5Fin { f } => {
                let out = kernel::gamma5_fin_bare(rd(fin, f as usize));
                *wr(fin, loc) = out;
            }
            Instr::Gamma5Fout { f } => {
                let out = kernel::gamma5_fout_bare(rd(fout, f as usize));
                *wr(fout, loc) = out;
            }
            Instr::Bilinear {
                bra,
                ket,
                chirality,
            } => {
                let out = kernel::scalar_bilinear_bare(
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                    chirality,
                );
                *wr(scalars, loc) = out;
            }
            Instr::Pseudoscalar { bra, ket } => {
                let out = kernel::pseudoscalar_bilinear_bare(
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                );
                *wr(scalars, loc) = out;
            }
            Instr::Metric { a, b } => {
                let out = kernel::metric_bare(rd(vectors, a as usize), rd(vectors, b as usize));
                *wr(scalars, loc) = out;
            }
            Instr::MetricVout { v } => {
                let out = kernel::metric_vout_bare(rd(vectors, v as usize));
                *wr(vectors, loc) = out;
            }
            Instr::EpsilonVout { a, b, c } => {
                let out = kernel::epsilon_vout_bare(
                    rd(vectors, a as usize),
                    rd(vectors, b as usize),
                    rd(vectors, c as usize),
                );
                *wr(vectors, loc) = out;
            }
            Instr::EpsilonAmp { a, b, c, d } => {
                let out = kernel::epsilon_amp_bare(
                    rd(vectors, a as usize),
                    rd(vectors, b as usize),
                    rd(vectors, c as usize),
                    rd(vectors, d as usize),
                );
                *wr(scalars, loc) = out;
            }
            Instr::PMom { mom } => {
                let out = kernel::pmom_bare(rd(moms, mom as usize));
                *wr(vectors, loc) = out;
            }
            Instr::PMomOut { start, len } => {
                let slice = rd(mom_ops, start as usize..(start + len) as usize);
                let mut acc = LorentzVector::zero();
                for &(mid, sign) in slice {
                    let p = *rd(moms, mid as usize);
                    acc = if sign < 0 { acc - p } else { acc + p };
                }
                let neg = -acc;
                *wr(vectors, loc) = kernel::pmom_bare(&neg);
            }
            Instr::FierzOut {
                bra,
                ket,
                reversed_order,
            } => {
                let out = kernel::fierz_out_bare(
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                    reversed_order,
                );
                *wr(multivectors, loc) = out;
            }
            Instr::MultivectorFin { m, f } => {
                let out =
                    kernel::multivector_fin_bare(rd(multivectors, m as usize), rd(fin, f as usize));
                *wr(fin, loc) = out;
            }
            Instr::MultivectorFout { m, f } => {
                let out = kernel::multivector_fout_bare(
                    rd(multivectors, m as usize),
                    rd(fout, f as usize),
                );
                *wr(fout, loc) = out;
            }
            Instr::FierzPair { m, bra, ket } => {
                let out = kernel::fierz_pair_bare(
                    rd(multivectors, m as usize),
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                );
                *wr(scalars, loc) = out;
            }
            Instr::SigmaVout {
                bra,
                ket,
                v,
                negate,
            } => {
                let out = kernel::sigma_vout_bare(
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                    rd(vectors, v as usize),
                    negate,
                );
                *wr(vectors, loc) = out;
            }
            Instr::SigmaMv { a, b } => {
                let out = kernel::sigma_mv_bare(rd(vectors, a as usize), rd(vectors, b as usize));
                *wr(multivectors, loc) = out;
            }
            Instr::SigmaOut {
                bra,
                ket,
                reversed_order,
            } => {
                let out = kernel::sigma_out_bare(
                    rd(fout, bra as usize),
                    rd(fin, ket as usize),
                    reversed_order,
                );
                *wr(multivectors, loc) = out;
            }
            Instr::ScaleMvC { m, scale } => {
                *wr(multivectors, loc) =
                    *rd(multivectors, m as usize) * *rd(scalars, scale as usize);
            }
            Instr::ScaleMvR { m, scale } => {
                *wr(multivectors, loc) = *rd(multivectors, m as usize) * *rd(reals, scale as usize);
            }
            Instr::AddMultivector { start, len } => {
                let slice = rd(ops, start as usize..(start + len) as usize);
                let mut acc = *rd(multivectors, rd(slice, 0).index());
                for op in rd(slice, 1..) {
                    acc = acc + *rd(multivectors, op.index());
                }
                *wr(multivectors, loc) = acc;
            }
            Instr::Flows | Instr::Hels | Instr::Configs => {}
        }
    }

    validate_arenas(folded, env, scratch);
}

/// One-shot cross-check of the whole compiled typed stream against the static analysis:
/// reconstructs every node's slot — re-attaching the routing momentum from the per-point
/// pool (keyed by the node's momentum id) — and runs [`cross_check_node`] (output type,
/// constness, momentum-routing / pool-index consistency). The reconstructed slot's *value*
/// is never inspected (only its class and pool momentum are), so slot recycling in the
/// value arenas is immaterial and reading a recycled slot is harmless.
///
/// The checked properties are compiled-DAG invariants — independent of the phase-space
/// point — so this runs once per workspace (guarded by `scratch.validated`) instead of per
/// node per point, off the hot loop. It waits for an in-contract point (no polarisation
/// replaced, so the momentum leg is active) before latching, so a workspace first exercised
/// under the Ward gauge substitution is still fully validated on its first real point.
/// Debug / `extended-validation` only; compiled out of release.
#[inline(never)]
fn validate_arenas<F: Real>(folded: &Folded, env: &EvalEnv<'_, F>, scratch: &mut ScratchSpace<F>) {
    #[cfg(any(debug_assertions, feature = "extended-validation"))]
    {
        use super::analysis::Storage;
        if scratch.validated {
            return;
        }
        let an = folded.analysis();
        let prog = folded.program();
        for id in 0..prog.instrs.len() as NodeId {
            let Some(class) = an.out_type(id).storage() else {
                continue;
            };
            let loc = prog.loc[id as usize] as usize;
            let mom = scratch.moms[an.mom_id(id) as usize];
            let slot = match class {
                Storage::Real => WaveformSlot::Real(scratch.reals[loc]),
                Storage::Scalar => WaveformSlot::Scalar(ScalarWf {
                    value: scratch.scalars[loc],
                    momentum: mom,
                }),
                Storage::Vector => WaveformSlot::Vector(VectorWf {
                    eps: scratch.vectors[loc],
                    momentum: mom,
                }),
                Storage::Multivector => WaveformSlot::Multivector(MultivectorWf {
                    m: scratch.multivectors[loc],
                    momentum: mom,
                }),
                Storage::FermionIn => {
                    WaveformSlot::FermionIn(InDiracWf::from_spinor(scratch.fin[loc], mom))
                }
                Storage::FermionOut => {
                    WaveformSlot::FermionOut(OutDiracWf::from_spinor(scratch.fout[loc], mom))
                }
            };
            cross_check_node(
                an,
                id,
                &slot,
                env.momenta,
                env.replaced_polarization.is_none(),
            );
        }
        if env.replaced_polarization.is_none() {
            scratch.validated = true;
        }
    }
    #[cfg(not(any(debug_assertions, feature = "extended-validation")))]
    {
        let _ = (folded, env, scratch);
    }
}

/// Build one external wavefunction slot from the folded leg table, applying the
/// (test-only) replacement of its polarisation vector when this leg is the chosen one. A
/// leg entry with a baked helicity (helicity-expanded arenas) uses it; otherwise the
/// helicity comes from the per-evaluation assignment.
fn build_external_slot<F: Real>(env: &EvalEnv<'_, F>, leg_table_idx: usize) -> WaveformSlot<F> {
    let leg = env.ext_legs[leg_table_idx];
    let leg_idx = leg.leg_idx as usize;
    // Test-only. With its own 4-momentum in place of ε^μ, the coherent diagram sum must
    // vanish (current conservation).
    if let Some((replaced, polarization)) = env.replaced_polarization {
        if replaced == leg_idx {
            return WaveformSlot::Vector(VectorWf {
                eps: ComplexVector::from(*polarization),
                momentum: env.momenta[leg_idx],
            });
        }
    }
    let helicity = match leg.hel {
        Some(h) => i32::from(h),
        None => env.helicities[leg_idx],
    };
    build_external_core(
        env.momenta[leg_idx],
        helicity,
        leg.spin,
        leg.charge,
        leg.incoming,
        env.consts_f[leg.mass as usize],
    )
}

/// Cross-check the static [`NodeAnalysis`] against a node's freshly-computed slot: the
/// predicted output type must match the slot variant, a node marked constant must carry
/// no momentum, and the predicted momentum combination must resolve to the slot's routed
/// momentum. Enabled in debug builds and under `extended-validation` (so it runs over the
/// full unit suite and both MG gate suites); compiled out of release builds.
#[cfg(any(test, debug_assertions, feature = "extended-validation"))]
#[inline(always)]
fn cross_check_node<F: Real>(
    analysis: &NodeAnalysis,
    id: NodeId,
    slot: &WaveformSlot<F>,
    momenta: &[LorentzVector<F>],
    check_momentum: bool,
) {
    #[cfg(any(debug_assertions, feature = "extended-validation"))]
    {
        use super::analysis::{MomTable, NodeType};
        use crate::helas::repr::lorentz::LorentzVector as LV;

        let ty = analysis.out_type(id);
        let type_ok = match slot {
            WaveformSlot::Real(_) => ty == NodeType::RealConst,
            WaveformSlot::Scalar(_) => {
                matches!(ty, NodeType::ScalarConst | NodeType::ScalarWf)
            }
            WaveformSlot::Vector(_) => ty == NodeType::Vector,
            WaveformSlot::Multivector(_) => ty == NodeType::Multivector,
            WaveformSlot::FermionIn(_) => ty == NodeType::FermionIn,
            WaveformSlot::FermionOut(_) => ty == NodeType::FermionOut,
            // A structurally-zero node (empty product/sum) leaves the type unconstrained.
            WaveformSlot::Empty => true,
        };
        assert!(
            type_ok,
            "analysis node {id}: predicted output type {ty:?} but slot is {slot:?}"
        );

        // A card-time constant must be momentum-free (Real, or a zero-momentum Scalar).
        if analysis.is_const(id) {
            if let Some(m) = slot.momentum() {
                assert!(
                    m == LV::zero(),
                    "analysis node {id}: marked constant but slot carries momentum {m:?}"
                );
            }
        }

        // The predicted momentum combination must resolve to the slot's routed momentum
        // (up to the reassociation rounding of summing externals in a different order).
        // Skipped under the Ward gauge substitution, which deliberately overrides an
        // external boson's stored momentum with its raw `+q` off convention.
        let predicted = analysis.resolve_mom(id, momenta);
        match slot.momentum() {
            _ if !check_momentum => {}
            Some(actual) => {
                let tol: F = num_traits::cast(1e-9_f64).expect("tolerance representable");
                let close =
                    |x: F, y: F| -> bool { (x - y).abs() <= tol * x.abs().max(y.abs()) + tol };
                assert!(
                    close(predicted.e(), actual.e())
                        && close(predicted.px(), actual.px())
                        && close(predicted.py(), actual.py())
                        && close(predicted.pz(), actual.pz()),
                    "analysis node {id}: predicted momentum {predicted:?} \
                     disagrees with slot momentum {actual:?}"
                );
            }
            None => assert!(
                analysis.mom_id(id) == MomTable::ZERO,
                "analysis node {id}: momentum-free slot but non-zero momentum id"
            ),
        }
    }
    #[cfg(not(any(debug_assertions, feature = "extended-validation")))]
    {
        let _ = (analysis, id, slot, momenta, check_momentum);
    }
}

/// Slack allowed on the routed momenta of two currents entering one sum, in ulps of the
/// scale the accumulation runs at. Currents summed at a propagator route the same
/// combination of external momenta, but two vertex orderings accumulate that combination
/// in different summation orders, so a component that cancels arrives as `0.0` down one
/// ordering and as a rounding residue down the other. Summing `n` externals leaves a
/// residue growing like `n²` ulps of the largest external component; over the 2→3 QCD
/// probe evaluations the largest observed gap is 1.4 ulps, so this bound carries ~700×
/// headroom while staying ~12 orders of magnitude below the whole external momentum a
/// genuine routing mismatch differs by.
const SUMMED_MOMENTUM_ULPS: f64 = 1024.0;

/// Per-component tolerance for [`SUMMED_MOMENTUM_ULPS`] at this point's kinematics. The
/// scale is the largest external momentum component: every routed momentum is a signed
/// subset sum of the externals, so that is what its rounding residue is measured in —
/// not the routed momentum's own magnitude, which a near-cancelling combination (a
/// small-angle t-channel line) drives arbitrarily far below the terms that built it.
fn summed_momentum_tol<F: Real>(momenta: &[LorentzVector<F>]) -> F {
    let scale = momenta.iter().fold(F::zero(), |acc, p| {
        acc.max(p.e().abs())
            .max(p.px().abs())
            .max(p.py().abs())
            .max(p.pz().abs())
    });
    let ulps: F = num_traits::cast(SUMMED_MOMENTUM_ULPS).expect("ulp count representable");
    ulps * F::epsilon() * scale
}

/// Check that two currents about to be summed route the same combination of external
/// momenta, to within [`summed_momentum_tol`]. Scalar operands are exempt: the coherent
/// sum over diagram amplitudes deliberately mixes their (physically irrelevant) momenta.
fn assert_summable<F: Real>(acc: &WaveformSlot<F>, rhs: &WaveformSlot<F>, tol: F) {
    let (Some(a), Some(b)) = (acc.current_momentum(), rhs.current_momentum()) else {
        return;
    };
    let gap = (a.e() - b.e())
        .abs()
        .max((a.px() - b.px()).abs())
        .max((a.py() - b.py()).abs())
        .max((a.pz() - b.pz()).abs());
    assert!(
        gap <= tol,
        "cannot add currents routing different momenta: {a:?} vs {b:?} \
         (component gap {gap:?} exceeds {tol:?})"
    );
}

/// Reduce one folded node from its children's already-evaluated results, read through
/// the `kid` accessor — the forward scan hands out references into its result buffer
/// by child id. Constant leaves resolve from the pools;
/// `External` reads the leg table; `Mul`/`Add` fold over the accessor; the Lorentz
/// primitives have their true arity in the `kernel::` signatures, so operands pass
/// straight through by reference — no staging array, no slice bounds checks in the
/// outlined kernels.
pub(super) fn apply<'a, F: Real + 'a>(
    node: &Node<Const>,
    n_kids: usize,
    kid: impl Fn(usize) -> &'a WaveformSlot<F>,
    env: &EvalEnv<'_, F>,
) -> WaveformSlot<F> {
    match node.op {
        Op::Coupling => {
            debug_assert_eq!(node.leaf.kind(), ConstKind::Complex);
            WaveformSlot::Scalar(ScalarWf {
                value: env.consts_c[node.leaf.index() as usize],
                momentum: LorentzVector::zero(),
            })
        }
        Op::Mass | Op::Width | Op::Coeff => {
            debug_assert_eq!(node.leaf.kind(), ConstKind::Real);
            WaveformSlot::Real(env.consts_f[node.leaf.index() as usize])
        }
        // Folds to a real-pool index when its rational carries no factor of `i`, else
        // a complex-pool index (see `fold::Folded::build`).
        Op::CoeffRat => match node.leaf.kind() {
            ConstKind::Real => WaveformSlot::Real(env.consts_f[node.leaf.index() as usize]),
            ConstKind::Complex => WaveformSlot::Scalar(ScalarWf {
                value: env.consts_c[node.leaf.index() as usize],
                momentum: LorentzVector::zero(),
            }),
            _ => panic!("CoeffRat node without a resolved pool index"),
        },
        Op::External => {
            debug_assert_eq!(node.leaf.kind(), ConstKind::Ext);
            build_external_slot(env, node.leaf.index() as usize)
        }
        Op::Propagate => kernel::propagate(kid(0), kid(1), kid(2)),
        Op::Add => {
            let tol = summed_momentum_tol(env.momenta);
            (0..n_kids).fold(WaveformSlot::Empty, |acc, i| {
                let rhs = kid(i);
                assert_summable(&acc, rhs, tol);
                acc + *rhs
            })
        }
        Op::AddScaled => {
            let mut value = C::new(F::zero(), F::zero());
            for i in (0..n_kids).step_by(2) {
                let WaveformSlot::Scalar(x) = kid(i + 1) else {
                    panic!("AddScaled term {} is not a scalar: {:?}", i / 2, kid(i + 1));
                };
                value = match kid(i) {
                    WaveformSlot::Real(r) => kernel::scaled_add_real_bare(value, *r, x.value),
                    WaveformSlot::Scalar(k) => {
                        kernel::scaled_add_complex_bare(value, k.value, x.value)
                    }
                    other => panic!("AddScaled weight {} is not a constant: {other:?}", i / 2),
                };
            }
            let WaveformSlot::Scalar(first) = kid(1) else {
                unreachable!("checked above")
            };
            WaveformSlot::Scalar(ScalarWf {
                value,
                momentum: first.momentum,
            })
        }
        Op::Mul => mul_apply((0..n_kids).map(|i| *kid(i))),
        // Lorentz primitives: each `Op` maps 1-to-1 to a `kernel::` fn named for it.
        Op::GammaVout => kernel::gamma_vout(kid(0), kid(1)),
        Op::FfvVout => kernel::ffv_vout(kid(0), kid(1), kid(2), kid(3)),
        Op::FfvIout => kernel::ffv_iout(kid(0), kid(1), kid(2), kid(3)),
        Op::FfvOout => kernel::ffv_oout(kid(0), kid(1), kid(2), kid(3)),
        Op::GammaIout => kernel::gamma_iout(kid(0), kid(1)),
        Op::GammaOout => kernel::gamma_oout(kid(0), kid(1)),
        Op::ProjM => kernel::proj_m(kid(0)),
        Op::ProjP => kernel::proj_p(kid(0)),
        Op::ProjMAmp => kernel::proj_m_amp(kid(0), kid(1)),
        Op::ProjPAmp => kernel::proj_p_amp(kid(0), kid(1)),
        Op::Metric => kernel::metric(kid(0), kid(1)),
        Op::MetricVout => kernel::metric_vout(kid(0)),
        Op::IdentityAmp => kernel::identity_amp(kid(0), kid(1)),
        Op::Gamma5 => kernel::gamma5(kid(0)),
        Op::Gamma5Amp => kernel::gamma5_amp(kid(0), kid(1)),
        Op::FierzOut => kernel::fierz_out(kid(0), kid(1)),
        Op::FierzOutRev => kernel::fierz_out_rev(kid(0), kid(1)),
        Op::MultivectorIout => kernel::multivector_iout(kid(0), kid(1)),
        Op::MultivectorOout => kernel::multivector_oout(kid(0), kid(1)),
        Op::FierzPair => kernel::fierz_pair(kid(0), kid(1), kid(2)),
        Op::SigmaVout => kernel::sigma_vout(kid(0), kid(1), kid(2)),
        Op::SigmaVoutRev => kernel::sigma_vout_rev(kid(0), kid(1), kid(2)),
        Op::SigmaMv => kernel::sigma_mv(kid(0), kid(1)),
        Op::SigmaOut => kernel::sigma_out(kid(0), kid(1)),
        Op::SigmaOutRev => kernel::sigma_out_rev(kid(0), kid(1)),
        Op::EpsilonVout => kernel::epsilon_vout(kid(0), kid(1), kid(2)),
        Op::EpsilonAmp => kernel::epsilon_amp(kid(0), kid(1), kid(2), kid(3)),
        Op::PMom => kernel::pmom(kid(0)),
        // n-ary (all vertex inputs): the one variadic kernel takes the operands as
        // an iterator of references.
        Op::PMomOut => kernel::pmom_out((0..n_kids).map(kid)),
        // The variadic roots are only ever amplitude roots: the CF-weighted /
        // helicity-summed `eval_m2` (not this per-node, single-scalar `apply`) is
        // what consumes their children's slots directly.
        Op::Flows => panic!("Op::Flows has no single-scalar node evaluation"),
        Op::Hels => panic!("Op::Hels has no single-scalar node evaluation"),
        Op::Configs => panic!("Op::Configs has no single-scalar node evaluation"),
    }
}

/// n-ary product (the `Mul` op). Scalar/real children fold into a complex coefficient
/// (reals kept in `F`); at most one non-scalar child carries the output type and absorbs
/// the scalar momentum.
pub fn mul_apply<F: Real>(children: impl IntoIterator<Item = WaveformSlot<F>>) -> WaveformSlot<F> {
    let mut real_acc = F::one();
    let mut cplx_acc = C::new(F::one(), F::zero());
    let mut scalar_mom = LorentzVector::zero();
    let mut non_scalar = WaveformSlot::Empty;
    for child in children {
        match child {
            WaveformSlot::Real(r) => real_acc = real_acc * r,
            WaveformSlot::Scalar(s) => {
                cplx_acc = cplx_acc * s.value;
                scalar_mom = scalar_mom + s.momentum;
            }
            WaveformSlot::Empty => {}
            other => {
                assert!(
                    matches!(non_scalar, WaveformSlot::Empty),
                    "Mul: at most one non-scalar child"
                );
                non_scalar = other;
            }
        }
    }
    let coeff = cplx_acc * real_acc;
    match non_scalar {
        WaveformSlot::Empty => WaveformSlot::Scalar(ScalarWf {
            value: coeff,
            momentum: scalar_mom,
        }),
        // Route the scalar factors' momentum into the surviving non-scalar current so
        // the propagator sees the conserved q. A continuing *fermion* current follows
        // the HELAS off-shell conventions (`fsixxx` q = fi − s, `fsoxxx` q = fo + s,
        // mirroring `fvixxx`/`fvoxxx`): ket subtracts the absorbed boson's
        // momentum, bra adds it. Pinned by e+e-→τ+τ-H (H emitted off the τ
        // ket line) vs MadGraph per-diagram AMP().
        other => match coeff * other {
            WaveformSlot::Vector(mut v) => {
                v.momentum = v.momentum + scalar_mom;
                WaveformSlot::Vector(v)
            }
            WaveformSlot::FermionIn(mut f) => {
                f.momentum = f.momentum - scalar_mom;
                WaveformSlot::FermionIn(f)
            }
            WaveformSlot::FermionOut(mut f) => {
                f.momentum = f.momentum + scalar_mom;
                WaveformSlot::FermionOut(f)
            }
            scaled => scaled,
        },
    }
}

/// Test helper: lower a single diagram (symmetry × Fermi sign folded in) with the
/// test-only [`lower::lower`] and run the generic [`run_forward_slot`] pass, returning
/// the root [`WaveformSlot`]. With a `ContractAmplitude` root this is the scalar
/// amplitude; rooting at an off-shell current returns that current, which lets the
/// cross-checks read an intermediate node.
#[cfg(test)]
fn eval_single_diagram_slot<F: Real + FromPrimitive>(
    diagram: &DiagramEval,
    momenta: &[LorentzVector<F>],
    helicities: &[i32],
    evaluated: &EvaluatedModel,
) -> WaveformSlot<F> {
    let symbolic = lower::lower(std::slice::from_ref(diagram));
    let folded = Folded::build(&symbolic);
    let (consts_c, consts_f) = folded.pools::<F>(evaluated);
    let env = EvalEnv {
        consts_c: &consts_c,
        consts_f: &consts_f,
        ext_legs: folded.ext_legs(),
        momenta,
        helicities,
        replaced_polarization: None,
    };
    run_forward_slot(&folded, &env, &mut Vec::new())
}

/// Test helper: the scalar amplitude of a single diagram (see
/// [`eval_single_diagram_slot`]). Used by the per-diagram probes.
#[cfg(test)]
pub(crate) fn eval_single_diagram<F: Real + FromPrimitive>(
    diagram: &DiagramEval,
    momenta: &[LorentzVector<F>],
    helicities: &[i32],
    evaluated: &EvaluatedModel,
) -> C<F> {
    match eval_single_diagram_slot(diagram, momenta, helicities, evaluated) {
        WaveformSlot::Scalar(s) => s.value,
        WaveformSlot::Empty => C::new(F::zero(), F::zero()),
        other => panic!("amplitude root is not a scalar: {other:?}"),
    }
}

/// Build an external wavefunction from its kinematics + interned mass.
pub(crate) fn build_external_core<F: Real>(
    momentum: LorentzVector<F>,
    helicity: i32,
    spin: i32,
    charge: Charge,
    is_incoming: bool,
    mass: F,
) -> WaveformSlot<F> {
    match spin {
        1 => WaveformSlot::Scalar(ScalarWf::sxxxxx(momentum, if is_incoming { -1 } else { 1 })),
        2 => {
            let hel = match helicity {
                -1 => SpinorHelicity::Down,
                1 => SpinorHelicity::Up,
                other => panic!("invalid fermion helicity {other}"),
            };
            // HELAS external adjoint: a leg is a ket (ket, ixxxxx) iff it is an
            // incoming particle or an outgoing antiparticle; otherwise it is a bra
            // (bra, oxxxxx). Equivalently ket ⟺ (is_incoming == is_particle).
            let is_particle = matches!(charge, Charge::Particle);
            if is_incoming == is_particle {
                WaveformSlot::FermionIn(InDiracWf::from_momentum(momentum, mass, hel, charge))
            } else {
                WaveformSlot::FermionOut(OutDiracWf::from_momentum(momentum, mass, hel, charge))
            }
        }
        3 => {
            let wf = VectorWf::vxxxxx(momentum, mass, helicity, if is_incoming { -1 } else { 1 });
            WaveformSlot::Vector(wf)
        }
        other => unreachable!("external spin code {other}: AmplitudeEvaluator::compile refuses every spin code but 1, 2 and 3"),
    }
}

#[cfg(test)]
mod probe_bridge;

#[cfg(test)]
mod tests {
    use itertools::iproduct;
    use num_complex::Complex64;

    use super::kernel::*;
    use super::*;
    use crate::helas::repr::lorentz::{SpinorRepr, VectorRepr};
    use crate::helas::repr::numbers::Chirality;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::{
        helas::{
            eval::diagram_eval::{ExtLegInfo, PropInfo, VertexInfo, VertexTerm},
            eval::root_diagram::{EvalNode, EvalNodeId},
            iovxxx, jioxxx,
            repr::numbers::Charge,
            vertex::{ffv2_3, ffv2_4_3, ffv4_3},
            OutDiracWf,
        },
        ufo::color::ColorExpr,
        ufo::particles::ParticleId,
        ufo::slha::ParamCard,
    };
    use num_complex::ComplexFloat;

    /// At `f64` the mask form of `same_bits` is the scalar expression it
    /// replaced, on every pair of signed zeros, NaNs, infinities and ordinary
    /// values.
    #[test]
    fn same_bits_at_f64_is_equality_with_sign_agreement() {
        let xs = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            f64::NAN,
            -f64::NAN,
            f64::INFINITY,
            f64::MIN_POSITIVE,
        ];
        for (&a, &b) in iproduct!(&xs, &xs) {
            let scalar = a == b && a.is_sign_negative() == b.is_sign_negative();
            assert_eq!(same_bits(a, b), scalar, "{a:?} vs {b:?}");
        }
    }

    /// On lanes the sign is compared lane by lane. Reducing each sign over the
    /// pack first made `[0, -0]` and `[-0, 0]` "the same bits": every lane is
    /// `==`, and both packs have some negative lane.
    #[test]
    fn same_bits_on_lanes_compares_each_lanes_sign() {
        let pack = |x: [f64; 2]| LaneField::<2>::from_array(x);
        assert!(!same_bits(pack([0.0, -0.0]), pack([-0.0, 0.0])));
        assert!(same_bits(pack([0.0, -0.0]), pack([0.0, -0.0])));
        assert!(
            !same_bits(pack([1.0, 2.0]), pack([1.0, 3.0])),
            "one lane differs"
        );
        assert!(!same_bits(pack([f64::NAN, 1.0]), pack([f64::NAN, 1.0])));
    }

    /// Probe kinematics for the routed-momentum guard: a 500 GeV partonic-CM point.
    fn guard_momenta() -> [LorentzVector<f64>; 4] {
        [
            LorentzVector::new(250.0, 0.0, 0.0, 250.0),
            LorentzVector::new(250.0, 0.0, 0.0, -250.0),
            LorentzVector::new(250.0, 100.0, 30.0, 220.0),
            LorentzVector::new(250.0, -100.0, -30.0, -220.0),
        ]
    }

    fn zero_vector_slot(momentum: LorentzVector<f64>) -> WaveformSlot<f64> {
        WaveformSlot::Vector(VectorWf {
            eps: ComplexVector::zero(),
            momentum,
        })
    }

    /// The routed-momentum guard on a current sum admits the rounding residue two
    /// summation orders leave on a cancelling component, and admits nothing larger:
    /// its tolerance is set by the external scale the accumulation runs at, not by the
    /// routed momentum's own (possibly near-cancelled) magnitude.
    #[test]
    fn summed_momentum_guard_admits_accumulation_residue() {
        let momenta = guard_momenta();
        let tol = summed_momentum_tol(&momenta);
        assert!(tol > 0.0, "tolerance must be positive at 500 GeV: {tol:e}");
        assert!(
            tol < 1e-9,
            "tolerance must stay far below any physical momentum: {tol:e}"
        );

        // A residue a few ulps of the 250 GeV external scale, on a component that
        // cancels to zero — the shape the two vertex orderings actually produce.
        let residue = 8.0 * f64::EPSILON * 250.0;
        let q = LorentzVector::new(500.0, 0.0, 0.0, 0.0);
        let nudged = LorentzVector::new(500.0, residue, -residue, residue);
        assert_summable(&zero_vector_slot(q), &zero_vector_slot(nudged), tol);

        // A near-cancelling routed momentum keeps the same absolute tolerance: the
        // residue is inherited from the terms, not from the (tiny) result.
        let small = LorentzVector::new(1e-14, 0.0, 0.0, 0.0);
        let small_nudged = LorentzVector::new(1e-14 + residue, 0.0, 0.0, 0.0);
        assert_summable(
            &zero_vector_slot(small),
            &zero_vector_slot(small_nudged),
            tol,
        );
    }

    /// The relaxed guard still rejects what it exists to catch: a sum of two currents
    /// routing momenta that differ by a whole external leg.
    #[test]
    #[should_panic(expected = "routing different momenta")]
    fn summed_momentum_guard_rejects_a_misrouted_leg() {
        let momenta = guard_momenta();
        let tol = summed_momentum_tol(&momenta);
        let q = LorentzVector::new(500.0, 0.0, 0.0, 0.0);
        assert_summable(&zero_vector_slot(q), &zero_vector_slot(q + momenta[2]), tol);
    }

    /// The guard is not vacuous at its own scale either: an order of magnitude above
    /// the admitted residue already aborts.
    #[test]
    #[should_panic(expected = "routing different momenta")]
    fn summed_momentum_guard_rejects_ten_times_its_tolerance() {
        let momenta = guard_momenta();
        let tol = summed_momentum_tol(&momenta);
        let q = LorentzVector::new(500.0, 0.0, 0.0, 0.0);
        let off = LorentzVector::new(0.0, 10.0 * tol, 0.0, 0.0);
        assert_summable(&zero_vector_slot(q), &zero_vector_slot(q + off), tol);
    }

    /// The fermion pairing every `FFV`/`FFS` structure carries: legs 1 and 2 share the
    /// vertex's one line, ket slot first. Every hand-built `VertexTerm` here is a
    /// two-fermion vertex.
    const FFV_FLOW: &[(usize, usize)] = &[(0, 1)];

    /// Placeholder color factor for hand-built `VertexTerm`s in tests that don't
    /// exercise color at all — `VertexTerm::from_ufo` ignores its `_color` arg.
    fn no_color() -> ColorExpr {
        ColorExpr {
            coeff: 1,
            atoms: vec![],
        }
    }

    /// Uncrossed per-leg binding shorthand for hand-built adjoint vectors (the
    /// hand-built diagrams bind wavefunctions in MG order, so no crossing).
    #[cfg(feature = "extended-validation")]
    fn lf(
        adjoint: crate::helas::eval::root_lorentz::Adjoint,
    ) -> Option<crate::helas::eval::root_lorentz::LegAdjoint> {
        Some(crate::helas::eval::root_lorentz::LegAdjoint {
            adjoint,
            crossed: false,
        })
    }

    /// Cross-check the VVS off-shell *vector* current (`MetricVout` node) against
    /// ALOHA `VVS1P1N_1.f` times +i. ALOHA's routine (coupling stripped) is
    ///   V1(3) = -i·V2(3)·S ;  V1(4..6) = +i·V2(4..6)·S    (i.e. -i·g·V2·S);
    /// vibegraph's producer is the bare physical current `g^{μν}V2_ν·S = V2^μ·S`
    /// (i·ALOHA): the −i ALOHA folds into the vertex routine lives in vibegraph's
    /// vector propagator instead (see `metric_vout` / `propagate_core`). vibegraph
    /// applies the coupling separately, so the bare dispatch tree for `Metric(1,2)`
    /// rooted at vector leg 1 must reproduce this.
    #[test]
    fn test_metric_vout_vs_aloha_vvs1p1n1() {
        let v2 = VectorWf {
            eps: ComplexVector::new([
                C::new(2.0, 1.0),
                C::new(3.0, -1.0),
                C::new(5.0, 2.0),
                C::new(7.0, -3.0),
            ]),
            momentum: LorentzVector::new(10.0, 1.0, 2.0, 3.0),
        };
        let s = ScalarWf {
            value: C::new(2.0, 0.0),
            momentum: LorentzVector::new(4.0, 0.0, 0.0, 1.0),
        };
        // VVS1 `Metric(1,2)` rooted at vector leg 1 is a `MetricVout` current on the
        // partner vector V2, with the spectator scalar leg S multiplied in (the `Mul`
        // the rooted tree carries). Both primitives here are the production helpers.
        let out = mul_apply([
            metric_vout(&WaveformSlot::Vector(v2)),
            WaveformSlot::Scalar(s),
        ]);
        // `MetricVout` emits the physical contravariant current `V2^μ`.
        let WaveformSlot::Vector(out) = out else {
            panic!("VVS rooted at a vector leg must produce a contravariant vector current");
        };

        // +i × ALOHA VVS1P1N_1 (coupling stripped): g·V2 · S.value = V2^μ · S.value
        let sv = s.value;
        let expect = [
            v2.eps.component(0) * sv,
            v2.eps.component(1) * sv,
            v2.eps.component(2) * sv,
            v2.eps.component(3) * sv,
        ];
        for (mu, &exp) in expect.iter().enumerate() {
            let got = out.eps.component(mu);
            assert!(
                (got - exp).norm() < 1e-12,
                "component {mu}: got {got:?}, ALOHA expects {exp:?}",
            );
        }
        // Momentum is conserved through the vertex: q = p_V2 + p_S.
        assert_eq!(out.momentum, v2.momentum + s.momentum);
    }

    /// Harness smoke test: drive a real (private) eval kernel through the `prop_harness`
    /// toolbox, proving the generators + `check_agree` driver wire up to the production
    /// kernels. `kernel::metric` realises the symmetric bilinear `g_{μν} V^μ W^ν`, so
    /// contracting two random vectors in either order must agree; this exercises the vector
    /// generators, the driver, and the scalar comparison path. It is a harness self-check,
    /// not a kernel-equivalence certificate.
    #[test]
    fn prop_harness_drives_metric_symmetry() {
        use crate::helas::eval::prop_harness::{check_agree, rand_vector};
        check_agree(
            256,
            0xC0FFEE,
            1e-11,
            |rng| vec![rand_vector(rng), rand_vector(rng)],
            |c| metric(&c[0], &c[1]),
            |c| metric(&c[1], &c[0]),
        );
    }

    /// External spin-1/2 leg of a hand-built diagram.
    fn fermion_leg(leg_idx: usize, id: ParticleId, charge: Charge, incoming: bool) -> ExtLegInfo {
        ExtLegInfo {
            leg_idx,
            id,
            spin: 2,
            charge,
            incoming,
        }
    }

    /// The nodes of a single s-channel current f f̄ → (FFV) → boson*: the two externals
    /// feed the off-shell current (rooted at the vector leg), and the propagator dresses
    /// it. Children reference earlier nodes by index.
    fn s_channel_current_nodes(
        leg1: &ExtLegInfo,
        leg2: &ExtLegInfo,
        vertex: &VertexInfo,
        prop_id: ParticleId,
    ) -> Vec<EvalNode> {
        vec![
            EvalNode::External(leg1.clone()),
            EvalNode::External(leg2.clone()),
            EvalNode::OffShellCurrent {
                info: vertex.clone(),
                adjoint: None,
                children: vec![EvalNodeId::new(0), EvalNodeId::new(1)],
                fermion_pairs: vec![(0, 1)],
            },
            EvalNode::Propagate {
                info: PropInfo {
                    id: prop_id,
                    t_channel: false,
                },
                adjoint: None,
                child: EvalNodeId::new(2),
            },
        ]
    }

    /// The s-channel current as a two-leg diagram. Rooting at the propagator makes
    /// `run_forward_slot` return the dressed current itself (a vector).
    fn s_channel_current_diagram(
        leg1: &ExtLegInfo,
        leg2: &ExtLegInfo,
        vertex: &VertexInfo,
        prop_id: ParticleId,
    ) -> DiagramEval {
        DiagramEval::from_nodes(2, s_channel_current_nodes(leg1, leg2, vertex, prop_id))
    }

    /// The s-channel current extended with the sink contraction on `legs[2]`, `legs[3]`
    /// (a scalar M). The sink's first child fills the UFO slot whose spinor index
    /// `ProjM`/`ProjP` act on: with the ket there (`reversed = false`) the line is read
    /// along the vertex's own orientation, as the current side is; with the bra there
    /// the evaluator reads the line reversed, through C γ^{μT} C⁻¹ = −γ^μ, which
    /// exchanges the chiral projectors.
    fn s_channel_amplitude_diagram(
        legs: &[ExtLegInfo; 4],
        current: &VertexInfo,
        prop_id: ParticleId,
        sink: &VertexInfo,
        reversed: bool,
    ) -> DiagramEval {
        let mut nodes = s_channel_current_nodes(&legs[0], &legs[1], current, prop_id);
        nodes.push(EvalNode::External(legs[2].clone()));
        nodes.push(EvalNode::External(legs[3].clone()));
        let (first, second) = if reversed { (4, 5) } else { (5, 4) };
        nodes.push(EvalNode::ContractAmplitude {
            info: sink.clone(),
            children: vec![
                EvalNodeId::new(first),
                EvalNodeId::new(second),
                EvalNodeId::new(3),
            ],
            fermion_pairs: vec![(0, 1)],
        });
        DiagramEval::from_nodes(4, nodes)
    }

    /// Chiral weights `(w_L, w_R)` of an SM FFV Lorentz structure, read off its UFO
    /// definition `Gamma·(w_L·ProjM + w_R·ProjP)`: a term `c·FFVk` is the HELAS
    /// coupling pair `[w_L·Im c, w_R·Im c]`.
    fn ffv_chiral_weights(lorentz: &str) -> (f64, f64) {
        match lorentz {
            "FFV1" => (1.0, 1.0),
            "FFV2" => (1.0, 0.0),
            "FFV4" => (1.0, 2.0),
            "FFV5" => (1.0, 4.0),
            other => panic!("no chiral weights for {other}"),
        }
    }

    /// One hand-built s-channel FFV cross-check: the fermion pair feeding the current,
    /// the pair at the amplitude sink, the CM energy, and the `(Lorentz, coupling)` terms
    /// of the current-side and sink-side vertices.
    struct JioxxxCase {
        label: &'static str,
        current_pair: [&'static str; 2],
        sink_pair: [&'static str; 2],
        sqrts: f64,
        current_terms: &'static [(&'static str, &'static str)],
        sink_terms: &'static [(&'static str, &'static str)],
    }

    /// Cross-check the s-channel FFV current and amplitude — evaluated through the
    /// generic `run_forward_slot` pass — per helicity, as complex values, against the
    /// `jioxxx`/`iovxxx` reference routines.
    ///
    /// Hand-built single diagrams (f f̄ → boson* [→ f' f̄']) are assembled from
    /// `EvalNode`s and run through lower → fold → `run_forward_slot`, which shares the
    /// kernels with the production `fill_arenas` pass but not its typed instruction
    /// stream. Rooting at the propagator returns the dressed s-channel current; the full
    /// diagram adds the sink contraction. Both must equal the reference for every FFV
    /// structure (vector / left / left+2·right) and both the photon and Z propagators.
    ///
    /// Two regimes, which see different error classes:
    /// - massless e⁺e⁻ → μ⁺μ⁻: each helicity carries a single chirality, so a flipped
    ///   L/R relative sign is a per-helicity global sign, and `q·J = 0`, so the massive
    ///   propagator's longitudinal `q^μ(q·J)/m²` term vanishes;
    /// - massive t t̄ → τ⁺τ⁻ at √s = 500 GeV: the helicity states mix chiralities and
    ///   the axial current's divergence `∝ 2m·ψ̄γ⁵ψ` makes `q·J ≠ 0` on both lines, so
    ///   a relative L/R sign, the longitudinal term and its denominator all enter the
    ///   current and the amplitude. Here the vertices include the real SM Z couplings
    ///   (tt̄Z: FFV2·GC_51 ⊕ FFV5·GC_58; τ⁺τ⁻Z: FFV2·GC_50 ⊕ FFV4·GC_59, both
    ///   `g_L ≠ g_R`), which lower to the fused chiral-pair kernels.
    ///
    /// In the massive regime the single-structure FFV2/FFV4 currents are also compared
    /// against the component-for-component ALOHA transcriptions `ffv2_3`/`ffv4_3`,
    /// which share no bilinear code with either side and pin the longitudinal
    /// denominator to ALOHA's literal `OM3 = 1/M3²`.
    #[test]
    fn test_eval_jioxxx() {
        // Both sides evaluate the same few products and one propagator division, so
        // they agree to a handful of roundings.
        const JIOXXX_REL_TOL: f64 = 1e-12;
        const SINGLE: [(&str, &[(&str, &str)]); 3] = [
            ("FFV1", &[("FFV1", "GC_3")]),
            ("FFV2", &[("FFV2", "GC_3")]),
            ("FFV4", &[("FFV4", "GC_3")]),
        ];
        let mut cases = Vec::new();
        for (label, terms) in SINGLE {
            cases.push(JioxxxCase {
                label,
                current_pair: ["e+", "e-"],
                sink_pair: ["mu+", "mu-"],
                sqrts: 1.0,
                current_terms: terms,
                sink_terms: terms,
            });
            cases.push(JioxxxCase {
                label,
                current_pair: ["t~", "t"],
                sink_pair: ["ta+", "ta-"],
                sqrts: 500.0,
                current_terms: terms,
                sink_terms: terms,
            });
        }
        cases.push(JioxxxCase {
            label: "SM Z",
            current_pair: ["t~", "t"],
            sink_pair: ["ta+", "ta-"],
            sqrts: 500.0,
            current_terms: &[("FFV2", "GC_51"), ("FFV5", "GC_58")],
            sink_terms: &[("FFV2", "GC_50"), ("FFV4", "GC_59")],
        });

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let vertex = |terms: &[(&str, &str)], vout: Option<usize>| VertexInfo {
            terms: terms
                .iter()
                .map(|&(lorentz, coupling)| {
                    VertexTerm::from_ufo(
                        &model,
                        model.lorentz_id(lorentz).unwrap(),
                        &no_color(),
                        model.coupling_id(coupling).unwrap(),
                        FFV_FLOW,
                        vout,
                        &[],
                    )
                    .unwrap()
                })
                .collect(),
        };
        // The SM FFV couplings are pure imaginary; the real chiral strength is the
        // imaginary part, and the real part is checked to be absent.
        let coupling_im = |name: &str| {
            let c = evaluated.coupling(model.coupling_id(name).unwrap());
            assert!(
                c.re.abs() <= 1e-15 * c.im.abs(),
                "{name} = {c} is not imaginary"
            );
            c.im
        };
        let helas_gc = |terms: &[(&str, &str)]| {
            terms
                .iter()
                .fold([0.0, 0.0], |[gl, gr], &(lorentz, coupling)| {
                    let (wl, wr) = ffv_chiral_weights(lorentz);
                    let g = coupling_im(coupling);
                    [gl + wl * g, gr + wr * g]
                })
        };
        let mut aloha_checks = 0;

        for (case, prop_name) in iproduct!(&cases, ["a", "Z"]) {
            let gc_current = helas_gc(case.current_terms);
            let gc_sink = helas_gc(case.sink_terms);

            let inpart_id = model.particle_id(case.current_pair[0]).unwrap();
            let inpart_p_id = model.particle_id(case.current_pair[1]).unwrap();
            let m_in = evaluated.mass(inpart_id);

            let outpart_id = model.particle_id(case.sink_pair[0]).unwrap();
            let outpart_p_id = model.particle_id(case.sink_pair[1]).unwrap();
            let m_out = evaluated.mass(outpart_id);

            let prop_id = model.particle_id(prop_name).unwrap();
            let mprop = evaluated.mass(prop_id);
            let wprop = evaluated.width(prop_id);

            let sqrts = case.sqrts;
            let p3_in = (sqrts * sqrts / 4.0 - m_in * m_in).sqrt();
            let p_in_m = LorentzVector::from_pxpypzmass(0.0, 0.0, -p3_in, m_in);
            let p_in_p = LorentzVector::from_pxpypzmass(0.0, 0.0, p3_in, m_in);
            let p3_out = (sqrts * sqrts / 4.0 - m_out * m_out).sqrt();
            let costheta = -0.9_f64;
            let sintheta = (1.0 - costheta * costheta).sqrt();
            let p_out_m =
                LorentzVector::from_pxpypzmass(p3_out * sintheta, 0.0, p3_out * costheta, m_out);
            let p_out_p =
                LorentzVector::from_pxpypzmass(-p3_out * sintheta, 0.0, -p3_out * costheta, m_out);
            let tag = format!(
                "{}/{prop_name}, {}{}→{}{}",
                case.label,
                case.current_pair[0],
                case.current_pair[1],
                case.sink_pair[0],
                case.sink_pair[1]
            );

            let legs = [
                fermion_leg(0, inpart_id, Charge::Particle, true),
                fermion_leg(1, inpart_p_id, Charge::Antiparticle, true),
                fermion_leg(2, outpart_id, Charge::Particle, false),
                fermion_leg(3, outpart_p_id, Charge::Antiparticle, false),
            ];
            let vertex_info = vertex(case.current_terms, Some(2));
            let amp_info = vertex(case.sink_terms, None);
            let current_diagram =
                s_channel_current_diagram(&legs[0], &legs[1], &vertex_info, prop_id);

            let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
            // Physical adjoint (per the leg charge labels): leg1 (Particle, in) and
            // leg4 (Antiparticle, out) are kets; leg2 (Antiparticle, in) and
            // leg3 (Particle, out) are bras. The reference s-channel current is
            // jioxxx(fo=leg2 bra, fi=leg1 ket); the sink is iovxxx.
            let ket_in = |hel| InDiracWf::from_momentum(p_in_m, m_in, hel, Charge::Particle);
            let bra_in = |hel| OutDiracWf::from_momentum(p_in_p, m_in, hel, Charge::Antiparticle);
            let ref_current =
                |hel1, hel2| jioxxx(&bra_in(hel2), &ket_in(hel1), gc_current, mprop, wprop);
            // The amplitude reproduces the composed reference iovxxx∘jioxxx up to a
            // global factor: the i the routines fold into the amplitude vs. the i the
            // UFO coupling carries at each vertex, times a sign this hand-built diagram
            // carries for its sink orientation: +i along the vertex, −i reversed. Both
            // are pinned as measured here; neither is visible in |M|², and relative
            // diagram signs are the MadGraph-gated processes' to pin. Read reversed,
            // the line couples `[g_R, g_L]`.
            let ref_amp = |hel1, hel2, hel3, hel4, reversed: bool| {
                let fo_out_m = OutDiracWf::from_momentum(p_out_m, m_out, hel3, Charge::Particle);
                let fi_out_p = InDiracWf::from_momentum(p_out_p, m_out, hel4, Charge::Antiparticle);
                let current = ref_current(hel1, hel2);
                if reversed {
                    let swapped = [gc_sink[1], gc_sink[0]];
                    iovxxx(&fo_out_m, &fi_out_p, &current, swapped) * -Complex64::i()
                } else {
                    iovxxx(&fo_out_m, &fi_out_p, &current, gc_sink) * Complex64::i()
                }
            };
            // The current comparisons are relative to the largest reference current over
            // the helicities, so a helicity whose reference vanishes is still held to the
            // same scale and currents orders of magnitude apart (photon and Z) are held
            // to the same relative precision.
            let current_scale = iproduct!(hels, hels)
                .map(|(h1, h2)| ref_current(h1, h2).eps.bare_norm_sq().sqrt())
                .fold(0.0_f64, f64::max);
            assert!(
                current_scale > 0.0,
                "every reference current vanishes ({tag})"
            );

            // Which regime the case is in: `q·ε` of the dressed current is `q·J` over
            // `−m²` (massive) or `q²` (massless boson), so it vanishes exactly when the
            // longitudinal term does. A current is conserved when its fermions are
            // massless or it has no axial part (`g_L = g_R`); the rest must sit well
            // clear of rounding, or the case does not test what it claims.
            let divergence = iproduct!(hels, hels)
                .map(|(h1, h2)| {
                    let v = ref_current(h1, h2);
                    v.eps.dot_lorentz(&v.momentum).norm()
                })
                .fold(0.0_f64, f64::max)
                / (current_scale * sqrts);
            if m_in == 0.0 || gc_current[0] == gc_current[1] {
                assert!(divergence < 1e-13, "q·ε = {divergence:.3e} ({tag})");
            } else {
                assert!(divergence > 1e-2, "q·ε = {divergence:.3e} ({tag})");
            }

            for (hel1, hel2) in iproduct!(hels, hels) {
                let want = ref_current(hel1, hel2);
                let WaveformSlot::Vector(got) = eval_single_diagram_slot(
                    &current_diagram,
                    &[p_in_m, p_in_p],
                    &[hel1.sign(), hel2.sign()],
                    &evaluated,
                ) else {
                    panic!("s-channel current must evaluate to a vector");
                };
                assert_eq!(
                    got.momentum, want.momentum,
                    "current momentum ({tag}, hel {hel1}{hel2})"
                );
                let cdiff: f64 = (got.eps - want.eps).bare_norm_sq().sqrt();
                assert!(
                    cdiff <= JIOXXX_REL_TOL * current_scale,
                    "current vs jioxxx ({tag}, hel {hel1}{hel2}): \
                     |diff|={cdiff:.3e}, scale={current_scale:.3e}"
                );

                // ALOHA's FFVk_3 folds a −i into the current that vibegraph carries in
                // the coupling, so `FFVk_3(c = g) = −i·jioxxx([w_L·g, w_R·g])`.
                let (fi, fo) = (ket_in(hel1), bra_in(hel2));
                let aloha = match (m_in != 0.0, case.current_terms) {
                    (true, [("FFV2", c)]) => {
                        Some(ffv2_3(&fi, &fo, coupling_im(c).into(), mprop, wprop))
                    }
                    (true, [("FFV4", c)]) => {
                        Some(ffv4_3(&fi, &fo, coupling_im(c).into(), mprop, wprop))
                    }
                    _ => None,
                };
                if let Some(aloha) = aloha {
                    aloha_checks += 1;
                    let adiff = (aloha.eps - want.eps * -Complex64::i())
                        .bare_norm_sq()
                        .sqrt();
                    assert!(
                        adiff <= JIOXXX_REL_TOL * current_scale,
                        "−i·jioxxx vs ALOHA FFVk_3 ({tag}, hel {hel1}{hel2}): \
                         |diff|={adiff:.3e}, scale={current_scale:.3e}"
                    );
                }
            }

            for reversed in [false, true] {
                let diagram =
                    s_channel_amplitude_diagram(&legs, &vertex_info, prop_id, &amp_info, reversed);
                let amp_scale = iproduct!(hels, hels, hels, hels)
                    .map(|(h1, h2, h3, h4)| ref_amp(h1, h2, h3, h4, reversed).norm())
                    .fold(0.0_f64, f64::max);
                assert!(
                    amp_scale > 0.0,
                    "every reference amplitude vanishes ({tag})"
                );
                for (hel1, hel2, hel3, hel4) in iproduct!(hels, hels, hels, hels) {
                    let momenta = [p_in_m, p_in_p, p_out_m, p_out_p];
                    let hel_codes = [hel1.sign(), hel2.sign(), hel3.sign(), hel4.sign()];
                    let got = eval_single_diagram(&diagram, &momenta, &hel_codes, &evaluated);
                    let want = ref_amp(hel1, hel2, hel3, hel4, reversed);
                    let diff = (got - want).norm();
                    assert!(
                        diff <= JIOXXX_REL_TOL * amp_scale,
                        "amplitude vs iovxxx∘jioxxx ({tag}, reversed sink {reversed}, \
                         hel {hel1}{hel2}{hel3}{hel4}): got={got:.6e} want={want:.6e} \
                         diff={diff:.3e} scale={amp_scale:.3e}"
                    );
                }
            }
        }
        // The ALOHA cross-check applies to the single-structure FFV2 and FFV4 massive
        // cases: 2 structures x 2 propagators x 4 helicity pairs.
        assert_eq!(aloha_checks, 16, "ALOHA comparisons run");
    }

    /// Cross-check the *combined* SM Z off-shell current — built through
    /// `run_forward_slot` from a two-term (FFV2 ⊕ FFV4) vertex — against the ALOHA
    /// `FFV2_4_3` reference routine.
    ///
    /// `FFV2_4_3` adds the pure-left (FFV2, ProjM) and left+2·right (FFV4,
    /// ProjM + 2·ProjP) Lorentz structures with independent couplings — exactly the
    /// SM ℓ̄ℓZ current. Here both structures carry the same coupling `GC_3`, so the
    /// evaluator's combined current equals `jioxxx([2g, 2g])` and ALOHA's
    /// `ffv2_4_3(g, g)`. The two differ only by the global `−i` that ALOHA folds into
    /// each Lorentz structure while vibegraph carries it in the UFO coupling, so the
    /// production current matches `i · ffv2_4_3`. Both the massless photon (no
    /// longitudinal term) and the massive Z (OM3 ≠ 0, exercising the `P3·P3/M²`
    /// longitudinal subtraction) propagators are checked.
    #[test]
    fn test_eval_ffv2_4_3() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());

        let coupling_id = model.coupling_id("GC_3").unwrap();
        let g = evaluated.coupling(coupling_id).im; // real chiral coupling

        let ffv2_id = model.lorentz_id("FFV2").unwrap();
        let ffv4_id = model.lorentz_id("FFV4").unwrap();

        let inpart_id = model.particle_id("e+").unwrap();
        let inpart_p_id = model.particle_id("e-").unwrap();
        let m_in = evaluated.mass(inpart_id);

        let leg1_info = fermion_leg(0, inpart_id, Charge::Particle, true);
        let leg2_info = fermion_leg(1, inpart_p_id, Charge::Antiparticle, true);

        // Two-term vertex: FFV2 (left) ⊕ FFV4 (left + 2·right), both with GC_3.
        let vertex_info = VertexInfo {
            terms: vec![
                VertexTerm::from_ufo(
                    &model,
                    ffv2_id,
                    &no_color(),
                    coupling_id,
                    FFV_FLOW,
                    Some(2),
                    &[],
                )
                .unwrap(),
                VertexTerm::from_ufo(
                    &model,
                    ffv4_id,
                    &no_color(),
                    coupling_id,
                    FFV_FLOW,
                    Some(2),
                    &[],
                )
                .unwrap(),
            ],
        };

        let i = Complex64::i();
        let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
        // q² = s, so sqrts ≈ MZ drives the internal Z onto its pole — the regime where
        // the longitudinal q^μq^ν/m² subtraction dominates and any spinor-basis or OM3
        // mismatch would show up. sqrts = 1 keeps a deep-off-pole point for contrast.
        for (sqrts, prop_name) in iproduct!([1.0_f64, 91.188], ["a", "Z"]) {
            let p3_in = (sqrts * sqrts / 4.0 - m_in * m_in).sqrt();
            let p_in_m = LorentzVector::from_pxpypzmass(0.0, 0.0, -p3_in, m_in);
            let p_in_p = LorentzVector::from_pxpypzmass(0.0, 0.0, p3_in, m_in);

            let prop_id = model.particle_id(prop_name).unwrap();
            let mprop = evaluated.mass(prop_id);
            let wprop = evaluated.width(prop_id);

            let current_diagram =
                s_channel_current_diagram(&leg1_info, &leg2_info, &vertex_info, prop_id);

            for (hel1, hel2) in iproduct!(hels, hels) {
                let fi_em = InDiracWf::from_momentum(p_in_m, m_in, hel1, Charge::Particle);
                let fo_ep = OutDiracWf::from_momentum(p_in_p, m_in, hel2, Charge::Antiparticle);

                // Literal ALOHA FFV2_4_3 reference: FFV2(g) + FFV4(g).
                let aloha = ffv2_4_3(
                    &fi_em,
                    &fo_ep,
                    Complex64::from(g),
                    Complex64::from(g),
                    mprop,
                    wprop,
                );

                // Faithfulness: the transcribed ALOHA current equals our validated
                // `jioxxx` in the equivalent [gL, gR] = [2g, 2g] chiral basis, times −i.
                let jio = jioxxx(&fo_ep, &fi_em, [2.0 * g, 2.0 * g], mprop, wprop);
                for mu in 0..4 {
                    let diff = (aloha.eps.component(mu) - (-i) * jio.eps.component(mu)).norm();
                    assert!(
                        diff < 1e-10,
                        "ffv2_4_3 vs −i·jioxxx (√s={sqrts}, {prop_name}, hel {hel1}{hel2}, μ={mu}): diff={diff}"
                    );
                }

                // Headline: the combined current (run_forward_slot) matches the
                // ALOHA reference up to the global −i UFO-coupling convention factor.
                let WaveformSlot::Vector(got) = eval_single_diagram_slot(
                    &current_diagram,
                    &[p_in_m, p_in_p],
                    &[hel1.sign(), hel2.sign()],
                    &evaluated,
                ) else {
                    panic!("combined Z current must evaluate to a vector");
                };
                assert_eq!(
                    got.momentum, aloha.momentum,
                    "current momentum (√s={sqrts}, {prop_name}, hel {hel1}{hel2})"
                );
                for mu in 0..4 {
                    let diff = (got.eps.component(mu) - i * aloha.eps.component(mu)).norm();
                    assert!(
                        diff < 1e-8,
                        "eval current vs i·ffv2_4_3 (√s={sqrts}, {prop_name}, hel {hel1}{hel2}, μ={mu}): diff={diff}"
                    );
                }
            }
        }
    }

    /// Ward identity for the off-shell **Z** current: built from a **massless** fermion
    /// pair it must be transverse, `q_μ J^μ = 0`, so the `q^μq^ν/m²` longitudinal piece
    /// of the massive-vector propagator decouples.
    ///
    /// This targets the one continuum-residual mechanism that survives every other test:
    /// the longitudinal Z mode on the massless spine. Unlike the external-photon Ward
    /// tests (`test_ward_identity_full_amplitude_*`), which only constrain the conserved
    /// **vector** current, this uses the real `ℓ̄ℓZ` couplings (FFV2·GC_50 + FFV4·GC_59,
    /// `gL ≠ gR`) so the current carries a genuine **axial** part — the parity-odd piece
    /// that, if its conservation were broken on the massless line, would leave a residual
    /// longitudinal contribution and reweight the L/R (parity-conjugate) helicities. The
    /// axial current's divergence is `∝ 2m·(pseudoscalar)`, so transversality is exact
    /// only for massless fermions; the contraction is checked at the very `q²/m_Z²`
    /// (`√s = m_Z`) where the longitudinal numerator is largest.
    #[test]
    fn test_longitudinal_z_current_transverse_for_massless_fermions() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());

        // Real ℓ̄ℓZ vertex (SM V_107): FFV2·GC_50 (pure left) ⊕ FFV4·GC_59 (left+2·right),
        // i.e. gL = GC_50+GC_59, gR = 2·GC_59 — a parity-violating (gL ≠ gR) current.
        let gc50 = model.coupling_id("GC_50").unwrap();
        let gc59 = model.coupling_id("GC_59").unwrap();
        let ffv2_id = model.lorentz_id("FFV2").unwrap();
        let ffv4_id = model.lorentz_id("FFV4").unwrap();
        // Sanity: this is genuinely chiral (the axial part is non-trivial).
        assert_ne!(
            evaluated.coupling(gc50),
            evaluated.coupling(gc59),
            "test needs gL ≠ gR to exercise the axial current"
        );

        let inpart_id = model.particle_id("e+").unwrap();
        let inpart_p_id = model.particle_id("e-").unwrap();
        let m_in = evaluated.mass(inpart_id);
        assert_eq!(
            m_in, 0.0,
            "Ward identity requires massless producing fermions"
        );

        let leg1_info = fermion_leg(0, inpart_id, Charge::Particle, true);
        let leg2_info = fermion_leg(1, inpart_p_id, Charge::Antiparticle, true);

        let vertex_info = VertexInfo {
            terms: vec![
                VertexTerm::from_ufo(&model, ffv2_id, &no_color(), gc50, FFV_FLOW, Some(2), &[])
                    .unwrap(),
                VertexTerm::from_ufo(&model, ffv4_id, &no_color(), gc59, FFV_FLOW, Some(2), &[])
                    .unwrap(),
            ],
        };

        let z_id = model.particle_id("Z").unwrap();
        let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
        // √s = m_Z drives q² to the pole region, maximising the longitudinal numerator.
        for sqrts in [1.0_f64, 91.1876] {
            let p3 = sqrts / 2.0; // massless ⇒ |p| = √s/2
            let p_in_m = LorentzVector::from_pxpypzmass(0.0, 0.0, -p3, 0.0);
            let p_in_p = LorentzVector::from_pxpypzmass(0.0, 0.0, p3, 0.0);

            let current_diagram =
                s_channel_current_diagram(&leg1_info, &leg2_info, &vertex_info, z_id);

            // Track the largest current over helicities so transversality is not
            // vacuously satisfied (the chiral coupling kills the equal-helicity combos).
            let mut max_jnorm = 0.0_f64;
            for (hel1, hel2) in iproduct!(hels, hels) {
                let WaveformSlot::Vector(j) = eval_single_diagram_slot(
                    &current_diagram,
                    &[p_in_m, p_in_p],
                    &[hel1.sign(), hel2.sign()],
                    &evaluated,
                ) else {
                    panic!("Z current must evaluate to a vector");
                };

                // Minkowski contraction q·J = q⁰J⁰ − q⃗·J⃗ with the current's own momentum.
                let q = j.momentum;
                let qdotj = Complex64::from(q.e()) * j.eps.component(0)
                    - Complex64::from(q.px()) * j.eps.component(1)
                    - Complex64::from(q.py()) * j.eps.component(2)
                    - Complex64::from(q.pz()) * j.eps.component(3);

                let jnorm = (0..4)
                    .map(|k| j.eps.component(k).norm_sqr())
                    .sum::<f64>()
                    .sqrt();
                let qnorm =
                    (q.e() * q.e() + q.px() * q.px() + q.py() * q.py() + q.pz() * q.pz()).sqrt();
                max_jnorm = max_jnorm.max(jnorm);

                // q·J must vanish relative to |q||J| (absolute floor covers the
                // equal-helicity combos where the current itself is zero).
                assert!(
                    qdotj.norm() < 1e-9 * qnorm * jnorm + 1e-12,
                    "longitudinal Z fails to decouple for massless fermions \
                     (√s={sqrts}, hel {hel1}{hel2}): q·J={qdotj} vs |q||J|={}",
                    qnorm * jnorm
                );
            }
            assert!(
                max_jnorm > 1e-6,
                "Z current vacuously zero at all helicities (√s={sqrts})"
            );
        }
    }

    /// Cross-check the production off-shell fermion current (`off_shell_fermion_current`
    /// + `propagate_core`) against the `fvixxx`/`fvoxxx` reference routines.
    ///
    /// The current follows the input fermion's adjoint: seeding it from a ket
    /// fermion is `fvixxx`; from a bra fermion is `fvoxxx`. The runtime
    /// applies the bare γ^μ vertex structure and the Dirac propagator as two steps, so
    /// we compare against the reference (which folds both in) with a unit coupling. As
    /// in `test_eval_jioxxx`, the propagator carries the routed momentum unchanged.
    #[test]
    fn test_eval_off_shell_fermion_vs_fvixxx() {
        use crate::helas::vertex::{fvixxx, fvoxxx};

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());

        // Off-shell fermion line propagates an electron.
        let prop_id = model.particle_id("e-").unwrap();
        let mass = evaluated.mass(prop_id);
        let width = evaluated.width(prop_id);

        // UFO convention: coupling includes i. fvixxx/fvoxxx fold the vertex factor in,
        // so we cross-check the bare structure + propagator at unit coupling [1, 1].
        let g = Complex64::new(0.0, 1.0);

        // Generic (unphysical) vector input — any ε works for an impl cross-check.
        let v = VectorWf {
            eps: ComplexVector::new([
                Complex64::new(1.0, 0.0),
                Complex64::new(0.5, 0.2),
                Complex64::new(0.3, 0.1),
                Complex64::new(0.4, 0.0),
            ]),
            momentum: LorentzVector::new(50.0, 10.0, 0.0, 20.0),
        };
        let p_f = LorentzVector::from_pxpypzmass(30.0, 0.0, 40.0, mass);

        let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
        for (hel, charge) in iproduct!(hels, [Charge::Particle, Charge::Antiparticle]) {
            // ── fvixxx: off-shell current seeded from the ket fermion ──
            let fi = InDiracWf::from_momentum(p_f, mass, hel, charge);
            let vertex =
                off_shell_fermion_current(&WaveformSlot::Vector(v), &WaveformSlot::FermionIn(fi));
            let WaveformSlot::FermionIn(got) = propagate_core(&vertex, mass, width) else {
                panic!("expected ket fermion from propagation");
            };
            let want = fvixxx(&fi, &v, [g.im, g.im], mass, width);
            // The fermion propagator carries the accumulated momentum unchanged
            // (no flip), matching fvixxx's `q = fi.p + v.p`. Production carries the
            // Feynman-propagator i that the HELAS transcription leaves to the vertex
            // routine, hence the relative factor i.
            assert_eq!(
                got.momentum, want.momentum,
                "fvixxx momentum (hel {hel}, {charge:?})"
            );
            let diff: f64 = (got.spinor - want.spinor * g).bare_norm_sq();
            assert!(
                diff < 1e-10,
                "off-shell current vs i·fvixxx diff={diff} (hel {hel}, {charge:?})"
            );

            // ── fvoxxx: off-shell current seeded from the bra fermion ──
            // The current follows the input fermion's adjoint, so the input slot must
            // itself be bra (a bra) to produce a bra current.
            let fo = fi.to_outgoing();
            let vertex =
                off_shell_fermion_current(&WaveformSlot::Vector(v), &WaveformSlot::FermionOut(fo));
            let WaveformSlot::FermionOut(got) = propagate_core(&vertex, mass, width) else {
                panic!("expected bra fermion from propagation");
            };
            let want = fvoxxx(&fo, &v, [g.im, g.im], mass, width);
            assert_eq!(
                got.momentum, want.momentum,
                "fvoxxx momentum (hel {hel}, {charge:?})"
            );
            let diff: f64 = (got.spinor - want.spinor * g).bare_norm_sq();
            assert!(
                diff < 1e-10,
                "off-shell current vs i·fvoxxx diff={diff} (hel {hel}, {charge:?})"
            );
        }
    }

    /// Cross-check the production *chiral* off-shell fermion current — the path an
    /// e-line uses when it absorbs an internal **Z** (FFV2/FFV4, gL≠gR) — against the
    /// independent ALOHA `FFV2_2` routine.
    ///
    /// This is the one Z-specific fermion path never validated before: SESSION 6b's
    /// chain check used a pure-vector `γ q̸ γ` (no projector), and
    /// `test_eval_off_shell_fermion_vs_fvixxx` uses the vector coupling `gc=[g,g]`
    /// (P_L+P_R, projector-insensitive). The per-diagram matcher shows each internal Z
    /// injects a ~5% helicity-dependent error while photons (vector current) are exact,
    /// pointing straight at the chiral fermion current.
    ///
    /// The production tree for `Gamma(3,2,-1)·ProjM(-1,1)` rooted at the output fermion
    /// is `Propagate ∘ off_shell_fermion_current ∘ chiral_project(Left)`. It must equal
    /// `i·fvixxx([1,0])` (self-consistency; the i is the Feynman-propagator phase) and
    /// `−1 ·` ALOHA `FFV2_2` (the −1 = that i × the −i-per-Lorentz-structure ALOHA
    /// folds into its coupling).
    #[test]
    fn test_chiral_off_shell_fermion_vs_ffv2_2() {
        use crate::helas::vertex::{ffv2_2, ffv4_2, fvixxx};

        // Generic vector input (transverse + longitudinal parts) — any ε exercises the
        // linear map; an internal-Z current is just one such ε.
        let v = VectorWf {
            eps: ComplexVector::new([
                Complex64::new(1.0, 0.0),
                Complex64::new(0.5, 0.2),
                Complex64::new(0.3, 0.1),
                Complex64::new(0.4, 0.0),
            ]),
            momentum: LorentzVector::new(50.0, 10.0, 0.0, 20.0),
        };
        let i = Complex64::i();
        let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
        // Massless (electron line) and massive (exercises the FFV2_2 M2 terms F2(5,6)).
        for (mass, width) in [(0.0_f64, 0.0_f64), (0.106, 0.0)] {
            let p_f = LorentzVector::from_pxpypzmass(30.0, 0.0, 40.0, mass);
            for (hel, charge) in iproduct!(hels, [Charge::Particle, Charge::Antiparticle]) {
                let fi = InDiracWf::from_momentum(p_f, mass, hel, charge);

                // Production composition for the chiral (ProjM) fermion current.
                let projected = chiral_project(&WaveformSlot::FermionIn(fi), Chirality::Left);
                let vertex = off_shell_fermion_current(&WaveformSlot::Vector(v), &projected);
                let WaveformSlot::FermionIn(got) = propagate_core(&vertex, mass, width) else {
                    panic!("expected ket fermion from chiral propagation");
                };

                // (a) Self-consistency: i × our pure-left fvixxx helper (the i is the
                // Feynman-propagator phase the production chain carries; the HELAS
                // transcription leaves it to the vertex routine).
                let fvi = fvixxx(&fi, &v, [1.0, 0.0], mass, width);
                assert_eq!(got.momentum, fvi.momentum);
                let d_self: f64 = (got.spinor - fvi.spinor * i).bare_norm_sq();
                assert!(
                    d_self < 1e-10,
                    "chiral current vs i·fvixxx[1,0] (m={mass}, {hel}, {charge:?}): diff={d_self}"
                );

                // (b) Independent ALOHA FFV2_2 (the decisive check), up to the global
                // −1 (= i·i: the propagator i above × the −i-per-Lorentz-structure
                // ALOHA folds into its coupling while vibegraph keeps it in the UFO
                // coupling value).
                let aloha = ffv2_2(&fi, &v, Complex64::from(1.0), mass, width);
                assert_eq!(
                    got.momentum, aloha.momentum,
                    "ffv2_2 momentum (m={mass}, {hel}, {charge:?})"
                );
                let d_aloha: f64 = (got.spinor + aloha.spinor).bare_norm_sq();
                assert!(
                    d_aloha < 1e-10,
                    "chiral current vs -ffv2_2 (m={mass}, {hel}, {charge:?}): diff={d_aloha}"
                );

                // (c) Full Z fermion current FFV4 = P_L + 2·P_R (exercises the ProjP /
                // right path and its coefficient): the tree sums the two projected
                // slashes BEFORE the shared propagator.
                let WaveformSlot::FermionIn(left) = off_shell_fermion_current(
                    &WaveformSlot::Vector(v),
                    &chiral_project(&WaveformSlot::FermionIn(fi), Chirality::Left),
                ) else {
                    unreachable!()
                };
                let WaveformSlot::FermionIn(right) = off_shell_fermion_current(
                    &WaveformSlot::Vector(v),
                    &chiral_project(&WaveformSlot::FermionIn(fi), Chirality::Right),
                ) else {
                    unreachable!()
                };
                let summed = WaveformSlot::FermionIn(InDiracWf::from_spinor(
                    left.spinor + right.spinor * 2.0,
                    left.momentum,
                ));
                let WaveformSlot::FermionIn(got4) = propagate_core(&summed, mass, width) else {
                    unreachable!()
                };
                let aloha4 = ffv4_2(&fi, &v, Complex64::from(1.0), mass, width);
                let d4: f64 = (got4.spinor + aloha4.spinor).bare_norm_sq();
                assert!(
                    d4 < 1e-10,
                    "FFV4 chiral current vs -ffv4_2 (m={mass}, {hel}, {charge:?}): diff={d4}"
                );
            }
        }
    }

    /// Validate **both leg rootings** of the production *chiral* off-shell fermion
    /// current against a textbook Dirac-matrix reconstruction (adjoint-IN / ket input).
    ///
    /// An FFV2/FFV4 vertex `ψ̄ γ^μ P ψ` rooted at a fermion output leg can land the
    /// projector on either side of the gamma:
    ///   • **leg-0** (`Some(0)`, `ProjM`/column leg): `Propagate ∘ chiral_project ∘
    ///     off_shell_fermion_current` = `P·ε̸·ψ` (projector AFTER the gamma);
    ///   • **leg-1** (`Some(1)`, gamma's row leg): `Propagate ∘ off_shell_fermion_current
    ///     ∘ chiral_project` = `ε̸·P·ψ` (projector BEFORE the gamma).
    /// Since `γ^μ P_L = P_R γ^μ`, the two carry OPPOSITE chirality — genuinely distinct
    /// code paths that ee→μμ (vector output) and the leg-2 tests never exercise. The
    /// production e-spine uses **leg-1**; this test pins the **adjoint-IN (ket)**
    /// realization of *both* rootings against the textbook (the adjoint-OUT realization
    /// is pinned by `test_chiral_off_shell_fermion_flowout_vs_textbook`).
    ///
    /// Reference: `S(q)·P·ε̸·ψ` (leg-0) and `S(q)·ε̸·P·ψ` (leg-1), Dirac propagator
    /// `S(q) = (q̸ + m)/(q² − m²)`, `q = ψ.p − v.p`, built from explicit Weyl-basis γ
    /// matrices independent of the evaluator's representation. The evaluator's
    /// Feynman-propagator phase `−i` from `propagate_core` is folded into the
    /// reference. FFV2 uses `P = P_L`; FFV4 uses `P = P_L + 2P_R`.
    #[test]
    fn test_chiral_off_shell_fermion_espine_vs_textbook() {
        // Weyl basis γ^μ = [[0,σ^μ],[σ̄^μ,0]], σ^μ=(I,σ_i), σ̄^μ=(I,−σ_i); metric (+,−,−,−).
        type M4 = [[Complex64; 4]; 4];
        let z = Complex64::new(0.0, 0.0);
        let o = Complex64::new(1.0, 0.0);
        let ii = Complex64::new(0.0, 1.0);
        let g0: M4 = [[z, z, o, z], [z, z, z, o], [o, z, z, z], [z, o, z, z]];
        let g1: M4 = [[z, z, z, o], [z, z, o, z], [z, -o, z, z], [-o, z, z, z]];
        let g2: M4 = [[z, z, z, -ii], [z, z, ii, z], [z, ii, z, z], [-ii, z, z, z]];
        let g3: M4 = [[z, z, o, z], [z, z, z, -o], [-o, z, z, z], [z, o, z, z]];
        let matvec = |m: &M4, x: &[Complex64; 4]| -> [Complex64; 4] {
            core::array::from_fn(|r| (0..4).map(|c| m[r][c] * x[c]).sum())
        };
        let add = |a: [Complex64; 4], b: [Complex64; 4]| -> [Complex64; 4] {
            core::array::from_fn(|k| a[k] + b[k])
        };
        let scale = |s: Complex64, a: [Complex64; 4]| -> [Complex64; 4] {
            core::array::from_fn(|k| s * a[k])
        };
        // Covariant slash v̸ = γ^0 v^0 − γ^1 v^1 − γ^2 v^2 − γ^3 v^3.
        let slash = |v: &[Complex64; 4], x: &[Complex64; 4]| -> [Complex64; 4] {
            let mut r = scale(v[0], matvec(&g0, x));
            r = add(r, scale(-v[1], matvec(&g1, x)));
            r = add(r, scale(-v[2], matvec(&g2, x)));
            add(r, scale(-v[3], matvec(&g3, x)))
        };

        let v = VectorWf {
            eps: ComplexVector::new([
                Complex64::new(1.0, 0.0),
                Complex64::new(0.5, 0.2),
                Complex64::new(0.3, 0.1),
                Complex64::new(0.4, 0.0),
            ]),
            momentum: LorentzVector::new(50.0, 10.0, 0.0, 20.0),
        };
        let eps = core::array::from_fn(|k| v.eps.component(k));
        let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
        for (mass, width) in [(0.0_f64, 0.0_f64), (0.106, 0.0)] {
            let p_f = LorentzVector::from_pxpypzmass(30.0, 0.0, 40.0, mass);
            for (hel, charge) in iproduct!(hels, [Charge::Particle, Charge::Antiparticle]) {
                let fi = InDiracWf::from_momentum(p_f, mass, hel, charge);
                let psi: [Complex64; 4] = core::array::from_fn(|k| fi.spinor.component(k));
                let q = fi.momentum - v.momentum;
                let qvec = [
                    Complex64::from(q.e()),
                    Complex64::from(q.px()),
                    Complex64::from(q.py()),
                    Complex64::from(q.pz()),
                ];
                let denom = Complex64::from(q.m2() - mass * mass);

                // Textbook S(q)·P·ε̸·ψ for P = P_L (FFV2) and P = P_L + 2P_R (FFV4),
                // with the evaluator's overall −i from propagate_core folded in.
                let textbook = |pl: Complex64, pr: Complex64| -> [Complex64; 4] {
                    let eps_psi = slash(&eps, &psi);
                    // P · ε̸ψ with chiral weights (P_L keeps [0,1], P_R keeps [2,3]).
                    let projected = [
                        pl * eps_psi[0],
                        pl * eps_psi[1],
                        pr * eps_psi[2],
                        pr * eps_psi[3],
                    ];
                    // (q̸ + m)/(q²−m²), then ×(−i).
                    let qslash = slash(&qvec, &projected);
                    let massterm = scale(Complex64::from(mass), projected);
                    scale(-ii / denom, add(qslash, massterm))
                };

                // ── FFV2 e-spine current: ProjM(ε̸·ψ) propagated ─────────────────
                let curr = off_shell_fermion_current(
                    &WaveformSlot::Vector(v),
                    &WaveformSlot::FermionIn(fi),
                );
                let WaveformSlot::FermionIn(got2) =
                    propagate_core(&chiral_project(&curr, Chirality::Left), mass, width)
                else {
                    panic!("expected ket fermion from chiral propagation");
                };
                let want2 = textbook(o, z);
                for (k, want) in want2.iter().enumerate() {
                    let d = (got2.spinor.component(k) - want).norm();
                    assert!(
                        d < 1e-10,
                        "FFV2 e-spine vs textbook (m={mass}, {hel}, {charge:?}, comp {k}): {d}"
                    );
                }

                // ── FFV4 e-spine current: ProjM(ε̸ψ) + 2·ProjP(ε̸ψ) propagated ───
                let mk = |chi| {
                    let WaveformSlot::FermionIn(c) = chiral_project(
                        &off_shell_fermion_current(
                            &WaveformSlot::Vector(v),
                            &WaveformSlot::FermionIn(fi),
                        ),
                        chi,
                    ) else {
                        unreachable!()
                    };
                    c
                };
                let left = mk(Chirality::Left);
                let right = mk(Chirality::Right);
                let summed = WaveformSlot::FermionIn(InDiracWf::from_spinor(
                    left.spinor + right.spinor * 2.0,
                    left.momentum,
                ));
                let WaveformSlot::FermionIn(got4) = propagate_core(&summed, mass, width) else {
                    unreachable!()
                };
                let want4 = textbook(o, Complex64::new(2.0, 0.0));
                for (k, want) in want4.iter().enumerate() {
                    let d = (got4.spinor.component(k) - want).norm();
                    assert!(
                        d < 1e-10,
                        "FFV4 e-spine vs textbook (m={mass}, {hel}, {charge:?}, comp {k}): {d}"
                    );
                }

                // ══ The OTHER rooting: leg-1 (`Some(1)`), projector BEFORE the gamma ══
                // The production e+-spine Z absorption roots the FFV2/FFV4 vertex at the
                // gamma's row/output leg, giving `GammaXout(V, ProjM(F))` = `ε̸·P_χ·ψ` —
                // the mirror of the leg-0 `P_χ·ε̸·ψ` above. Since `γ^μ P_L = P_R γ^μ` the
                // two rootings carry OPPOSITE chirality, so this is a genuinely distinct
                // current. Here the input is a adjoint-IN ket, so this exercises the
                // `fvixxx`/`GammaIout` realization, which equals ALOHA FFV2_2 (see
                // `test_chiral_off_shell_fermion_vs_ffv2_2`); the adjoint-OUT (bra)
                // realization is pinned by `test_chiral_off_shell_fermion_flowout_vs_textbook`
                // and, end-to-end vs MadGraph, by `test_espine_eline_z_absorption_ratio_vs_mg`.
                let textbook_proj_first = |pl: Complex64, pr: Complex64| -> [Complex64; 4] {
                    // ε̸ · (P_L+P_R-weighted ψ), then (q̸+m)/(q²−m²), then ×(−i).
                    let projected = [pl * psi[0], pl * psi[1], pr * psi[2], pr * psi[3]];
                    let eps_proj = slash(&eps, &projected);
                    let qslash = slash(&qvec, &eps_proj);
                    let massterm = scale(Complex64::from(mass), eps_proj);
                    scale(-ii / denom, add(qslash, massterm))
                };

                // FFV2 leg-1: ε̸·P_L·ψ propagated.
                let WaveformSlot::FermionIn(g2b) = propagate_core(
                    &off_shell_fermion_current(
                        &WaveformSlot::Vector(v),
                        &chiral_project(&WaveformSlot::FermionIn(fi), Chirality::Left),
                    ),
                    mass,
                    width,
                ) else {
                    panic!("expected ket fermion");
                };
                let want2b = textbook_proj_first(o, z);
                for (k, want) in want2b.iter().enumerate() {
                    let d = (g2b.spinor.component(k) - want).norm();
                    assert!(
                        d < 1e-10,
                        "FFV2 leg-1 (ε̸·P_L·ψ) vs textbook (m={mass}, {hel}, {charge:?}, comp {k}): {d}"
                    );
                }

                // FFV4 leg-1: ε̸·(P_L+2P_R)·ψ propagated — project the INPUT first, slash
                // after (mirror of `mk`, which projects after the slash for leg-0).
                let mk1 = |chi| {
                    let WaveformSlot::FermionIn(c) = off_shell_fermion_current(
                        &WaveformSlot::Vector(v),
                        &chiral_project(&WaveformSlot::FermionIn(fi), chi),
                    ) else {
                        unreachable!()
                    };
                    c
                };
                let l1 = mk1(Chirality::Left);
                let r1 = mk1(Chirality::Right);
                let summed1 = WaveformSlot::FermionIn(InDiracWf::from_spinor(
                    l1.spinor + r1.spinor * 2.0,
                    l1.momentum,
                ));
                let WaveformSlot::FermionIn(g4b) = propagate_core(&summed1, mass, width) else {
                    unreachable!()
                };
                let want4b = textbook_proj_first(o, Complex64::new(2.0, 0.0));
                for (k, want) in want4b.iter().enumerate() {
                    let d = (g4b.spinor.component(k) - want).norm();
                    assert!(
                        d < 1e-10,
                        "FFV4 leg-1 (ε̸·(P_L+2P_R)·ψ) vs textbook (m={mass}, {hel}, {charge:?}, comp {k}): {d}"
                    );
                }
            }
        }
    }

    /// Pin the **adjoint-OUT (bra)** leg-1 chiral-absorption primitives: `chiral_project`
    /// on a bra acts ADJACENT to the bra, so the raw composition
    /// `off_shell_fermion_current ∘ chiral_project` gives `ψ̄·P_χ·ε̸·S` — which is NOT
    /// the physical vertex action `ψ̄·ε̸·P_χ·S` (they differ by `ψ̄·ε̸·γ5·S`, a
    /// polarisation-dependent term; for a ket input the same composition IS physical,
    /// see the leg-1 half of `test_chiral_off_shell_fermion_espine_vs_textbook`).
    /// The physical vertex is recovered one level up: the adjoint-driven rooting
    /// (`root_lorentz.rs`) hands a bra-side leg-1 absorption the conjugated projector
    /// (`P_χ → P_χ̄`), and `P_χ̄·ε̸ = ε̸·P_χ` lands it on the physical side. That full
    /// composition is pinned end-to-end vs MadGraph by
    /// `test_espine_eline_z_absorption_ratio_vs_mg` (this bra/ket asymmetry, applied
    /// unconjugated, was the historical hel-42 0.6403 continuum bug).
    ///
    /// This test reconstructs a storage-independent **bra** textbook via the bilinear
    /// scalar `R_out · χ_ref` (a bra spinor dotted with a ket gives the Lorentz
    /// scalar `ψ̄ … χ`), validated FIRST on the chirality-blind photon. It then pins the
    /// primitive composition to `ψ̄·P_χ·ε̸·S` and asserts it differs from `ψ̄·ε̸·P_χ·S`,
    /// so any silent change to which side the bra projector acts on is caught here.
    #[test]
    fn test_chiral_off_shell_fermion_flowout_vs_textbook() {
        type M4 = [[Complex64; 4]; 4];
        let z = Complex64::new(0.0, 0.0);
        let o = Complex64::new(1.0, 0.0);
        let ii = Complex64::new(0.0, 1.0);
        let g0: M4 = [[z, z, o, z], [z, z, z, o], [o, z, z, z], [z, o, z, z]];
        let g1: M4 = [[z, z, z, o], [z, z, o, z], [z, -o, z, z], [-o, z, z, z]];
        let g2: M4 = [[z, z, z, -ii], [z, z, ii, z], [z, ii, z, z], [-ii, z, z, z]];
        let g3: M4 = [[z, z, o, z], [z, z, z, -o], [-o, z, z, z], [z, o, z, z]];
        let matmul = |a: &M4, b: &M4| -> M4 {
            core::array::from_fn(|r| {
                core::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum())
            })
        };
        let matadd = |a: &M4, b: &M4| -> M4 {
            core::array::from_fn(|r| core::array::from_fn(|c| a[r][c] + b[r][c]))
        };
        let smul = |s: Complex64, a: &M4| -> M4 {
            core::array::from_fn(|r| core::array::from_fn(|c| s * a[r][c]))
        };
        let ident: M4 =
            core::array::from_fn(|r| core::array::from_fn(|c| if r == c { o } else { z }));
        // Slash matrix v̸ = γ^0 v0 − γ^1 v1 − γ^2 v2 − γ^3 v3 (contravariant v).
        let slashm = |v: &[Complex64; 4]| -> M4 {
            let mut m = smul(v[0], &g0);
            m = matadd(&m, &smul(-v[1], &g1));
            m = matadd(&m, &smul(-v[2], &g2));
            matadd(&m, &smul(-v[3], &g3))
        };
        let rowmat = |r: &[Complex64; 4], m: &M4| -> [Complex64; 4] {
            core::array::from_fn(|c| (0..4).map(|k| r[k] * m[k][c]).sum())
        };
        let dot = |a: &[Complex64; 4], b: &[Complex64; 4]| -> Complex64 {
            (0..4).map(|k| a[k] * b[k]).sum()
        };

        let v = VectorWf {
            eps: ComplexVector::new([
                Complex64::new(1.0, 0.0),
                Complex64::new(0.5, 0.2),
                Complex64::new(0.3, 0.1),
                Complex64::new(0.4, 0.0),
            ]),
            momentum: LorentzVector::new(50.0, 10.0, 0.0, 20.0),
        };
        let eps: [Complex64; 4] = core::array::from_fn(|k| v.eps.component(k));
        let eslash = slashm(&eps);
        // Arbitrary reference ket (probes all components).
        let chi_ref = [
            Complex64::new(0.7, 0.1),
            Complex64::new(-0.2, 0.4),
            Complex64::new(0.5, -0.3),
            Complex64::new(0.1, 0.6),
        ];
        let proj = |pl: Complex64, pr: Complex64| -> M4 {
            let mut m = ident;
            m[0][0] = pl;
            m[1][1] = pl;
            m[2][2] = pr;
            m[3][3] = pr;
            m
        };

        let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
        for (mass, width) in [(0.0_f64, 0.0_f64), (0.106, 0.0)] {
            let p_f = LorentzVector::from_pxpypzmass(30.0, 0.0, 40.0, mass);
            for (hel, charge) in iproduct!(hels, [Charge::Particle, Charge::Antiparticle]) {
                let fo = OutDiracWf::from_momentum(p_f, mass, hel, charge);
                let ket = InDiracWf::from_momentum(p_f, mass, hel, charge);
                let psi: [Complex64; 4] = core::array::from_fn(|k| ket.spinor.component(k));
                // Physical bra ψ̄ = ψ† γ⁰  (OutDiracWf::from_momentum == bar(InDiracWf)).
                let psibar: [Complex64; 4] =
                    core::array::from_fn(|j| (0..4).map(|i| psi[i].conj() * g0[i][j]).sum());

                // q = fo.p + v.p (bra current momentum); S(q) with eval's −1.
                let q = fo.momentum + v.momentum;
                let qvec = [
                    Complex64::from(q.e()),
                    Complex64::from(q.px()),
                    Complex64::from(q.py()),
                    Complex64::from(q.pz()),
                ];
                let denom = Complex64::from(q.m2() - mass * mass);
                let sprop = smul(
                    -ii / denom,
                    &matadd(&slashm(&qvec), &smul(Complex64::from(mass), &ident)),
                );

                // Textbook scalar for a bra operator `op` (applied to ψ̄ from the right),
                // propagated, then contracted with the reference ket.
                let textbook = |op: &M4| -> Complex64 {
                    let r = rowmat(&psibar, op);
                    let r = rowmat(&r, &sprop);
                    dot(&r, &chi_ref)
                };
                // Eval bra scalar: dot the produced bra with the reference ket.
                let eval_scalar = |r: &OutDiracWf<f64>| -> Complex64 {
                    let comps: [Complex64; 4] = core::array::from_fn(|k| r.spinor.component(k));
                    dot(&comps, &chi_ref)
                };

                // ── Photon (no projector): validates the bra machinery end-to-end ──
                let WaveformSlot::FermionOut(ph) = propagate_core(
                    &off_shell_fermion_current(
                        &WaveformSlot::Vector(v),
                        &WaveformSlot::FermionOut(fo),
                    ),
                    mass,
                    width,
                ) else {
                    panic!("expected bra fermion");
                };
                let s_ph_eval = eval_scalar(&ph);
                let s_ph_book = textbook(&eslash); // ψ̄·ε̸·S
                let d_ph = (s_ph_eval - s_ph_book).norm();
                assert!(
                    d_ph < 1e-9 * (s_ph_book.norm() + 1.0),
                    "PHOTON bra bra recon failed (m={mass}, {hel}, {charge:?}): \
                     eval={s_ph_eval:.5e} book={s_ph_book:.5e} d={d_ph:.2e}"
                );

                // Project-bra-first builder for the eval bra current.
                let eval_flowout = |proj_chi: Option<Chirality>, tworight: bool| -> Complex64 {
                    // FFV2: single P_L term. FFV4: P_L + 2·P_R.
                    let build = |chi: Chirality| {
                        let WaveformSlot::FermionOut(c) = off_shell_fermion_current(
                            &WaveformSlot::Vector(v),
                            &chiral_project(&WaveformSlot::FermionOut(fo), chi),
                        ) else {
                            unreachable!()
                        };
                        c
                    };
                    let combined = match (proj_chi, tworight) {
                        (Some(chi), false) => build(chi).spinor, // FFV2: P_L only
                        (None, true) => {
                            build(Chirality::Left).spinor + build(Chirality::Right).spinor * 2.0
                        } // FFV4
                        _ => unreachable!(),
                    };
                    let WaveformSlot::FermionOut(r) = propagate_core(
                        &WaveformSlot::FermionOut(OutDiracWf::from_spinor(
                            combined,
                            fo.momentum + v.momentum,
                        )),
                        mass,
                        width,
                    ) else {
                        unreachable!()
                    };
                    eval_scalar(&r)
                };

                // The eval projects the bra BEFORE slashing: `ψ̄·P_χ·ε̸·S`. Because
                // `P_L·ε̸ = ε̸·P_R`, that is the OPPOSITE-chirality action of the nominal
                // `P_L` vertex on the bra — the precise bra structure, here pinned
                // against the textbook for every helicity/charge/mass.
                // FFV2 (P_L vertex):
                let s_ffv2 = eval_flowout(Some(Chirality::Left), false);
                let book_ffv2 = textbook(&matmul(&proj(o, z), &eslash)); // ψ̄·P_L·ε̸·S
                let d2 = (s_ffv2 - book_ffv2).norm();
                assert!(
                    d2 < 1e-9 * (book_ffv2.norm() + 1.0),
                    "FFV2 bra (m={mass}, {hel}, {charge:?}): eval={s_ffv2:.5e} vs ψ̄·P_L·ε̸·S={book_ffv2:.5e}, d={d2:.2e}"
                );
                // It must NOT equal the gamma-first `ψ̄·ε̸·P_L·S` (off the massless point).
                let book_gammafirst = textbook(&matmul(&eslash, &proj(o, z)));
                if mass == 0.0 && (book_ffv2 - book_gammafirst).norm() > 1e-6 {
                    assert!(
                        (s_ffv2 - book_gammafirst).norm() > 1e-6,
                        "FFV2 bra unexpectedly matched the gamma-first ordering"
                    );
                }

                // FFV4 (P_L + 2P_R vertex):
                let s_ffv4 = eval_flowout(None, true);
                // Eval order: ψ̄·(P_L+2P_R)·ε̸·S.
                let book_ffv4 = textbook(&matmul(
                    &matadd(&proj(o, z), &smul(o + o, &proj(z, o))),
                    &eslash,
                ));
                let d4 = (s_ffv4 - book_ffv4).norm();
                assert!(
                    d4 < 1e-9 * (book_ffv4.norm() + 1.0),
                    "FFV4 bra (m={mass}, {hel}, {charge:?}): eval={s_ffv4:.5e} vs ψ̄·(P_L+2P_R)·ε̸·S={book_ffv4:.5e}, d={d4:.2e}"
                );
            }
        }
    }

    /// Fermion-line reversal: a single fermion line absorbing two vectors must give
    /// the SAME amplitude whether the off-shell current is seeded from the ket end
    /// (`fvixxx`) or the bra end (`fvoxxx`). This is the consistency MadGraph relies
    /// on — it builds the e-line spine from the e⁺ (bra) end via FFV1_1, while
    /// vibegraph always seeds from the FermionIn (ket) end. If these disagree by a
    /// sign, every incoming-spine diagram (e-line off-shell) gets a spurious −1.
    #[test]
    fn test_fermion_line_reversal_ket_vs_bra() {
        use crate::helas::vertex::{fvixxx, fvoxxx};

        let mass = 0.0_f64; // massless internal fermion (the continuum case)
        let width = 0.0_f64;
        let gc = [1.0_f64, 2.0];

        // Cover all charge/helicity combinations: the e-line spine has an
        // ANTIparticle bra (e⁺) while μ/τ-line spines have an ANTIparticle ket
        // (μ⁺/τ⁺). The reversal identity is algebraic, so it must hold for every
        // combination; a break on a specific charge isolates the continuum −1.
        for (qi, qo, hi, ho) in iproduct!(
            [Charge::Particle, Charge::Antiparticle],
            [Charge::Particle, Charge::Antiparticle],
            [SpinorHelicity::Down, SpinorHelicity::Up],
            [SpinorHelicity::Down, SpinorHelicity::Up]
        ) {
            let fi_spinor = InDiracWf::from_momentum(
                LorentzVector::from_pxpypzmass(12.0, -7.0, 3.0, 0.0),
                0.0,
                hi,
                qi,
            )
            .spinor;
            let fo_spinor = OutDiracWf::from_momentum(
                LorentzVector::from_pxpypzmass(-4.0, 9.0, -5.0, 0.0),
                0.0,
                ho,
                qo,
            )
            .spinor;

            let v1 = VectorWf {
                eps: ComplexVector::new([
                    Complex64::new(1.0, 0.2),
                    Complex64::new(0.5, -0.1),
                    Complex64::new(0.3, 0.4),
                    Complex64::new(-0.2, 0.0),
                ]),
                momentum: LorentzVector::new(40.0, 10.0, -5.0, 20.0),
            };
            let v2 = VectorWf {
                eps: ComplexVector::new([
                    Complex64::new(0.7, -0.3),
                    Complex64::new(-0.4, 0.6),
                    Complex64::new(0.2, 0.1),
                    Complex64::new(0.9, -0.2),
                ]),
                momentum: LorentzVector::new(55.0, -15.0, 8.0, -10.0),
            };

            // Momentum conservation along the line: the intermediate momentum seen by
            // fvixxx (fi.p − v1.p) must equal that seen by fvoxxx (fo.p + v2.p).
            let fi_mom = LorentzVector::new(120.0, 5.0, 0.0, 30.0);
            let fo_mom = fi_mom - v1.momentum - v2.momentum;
            let fi = InDiracWf::from_spinor(fi_spinor, fi_mom);
            let fo = OutDiracWf::from_spinor(fo_spinor, fo_mom);

            // A: seed from the ket (fvixxx absorbs v1), amplitude with bra + v2.
            let off_ket = fvixxx(&fi, &v1, gc, mass, width);
            let a = iovxxx(&fo, &off_ket, &v2, gc);

            // B: seed from the bra (fvoxxx absorbs v2), amplitude with ket + v1.
            let off_bra = fvoxxx(&fo, &v2, gc, mass, width);
            let b = iovxxx(&off_bra, &fi, &v1, gc);

            let diff = (a - b).norm();
            assert!(
                diff < 1e-9,
                "fermion line reversal broken (qi={qi:?} qo={qo:?} hi={hi} ho={ho}): \
             ket-build={a:.6e} bra-build={b:.6e} diff={diff:.3e}"
            );
        }
    }

    /// Process-parameterized per-diagram probe (paired with the MG-side matcher
    /// `validation/madgraph/compare_amps.py`), so any failing process gets the
    /// note-12 diagnostic treatment immediately.
    ///
    /// Reads everything from the process's generated reference data:
    /// momenta + MG |M|² from CSV point 0 of `output/<NAME>_amplitude.csv` (whose
    /// `# process:` header is the proc-card line), the param card from
    /// `output/<NAME>/Cards/param_card.dat`.  Dumps the full [diagram × helicity]
    /// complex amplitudes to `output/vibegraph_amps_<NAME>.txt` (match against an
    /// MG AMP-dump probe), prints the coherent |M|² vs the MG reference, and runs
    /// sign-flip experiments — exhaustive over diagram subsets when the diagram
    /// count is small, else one flip per propagator-signature class — reporting any
    /// assignment that collapses the residual (instant diagnosis for sign bugs).
    ///
    /// For a multi-flow process (NCOLOR > 1) it additionally binds the whole
    /// evaluator and dumps the per-flow JAMPs `J_f` (the [`Op::Flows`] root
    /// children, one column per helicity) to `output/vibegraph_jamps_<NAME>.txt`,
    /// matched flow-by-flow against MadGraph's `JAMP()` by `compare_amps.py`.
    ///
    /// Run: VG_PROBE_NAME=ee_to_ee cargo test -p vibegraph-lib --features extended-validation \
    ///        --lib helas::eval::run::tests::probe_process_diagrams -- --ignored --nocapture
    #[test]
    #[ignore = "writes a per-flow JAMP dump for compare_amps.py; needs VG_PROBE_NAME"]
    #[cfg(feature = "extended-validation")]
    fn probe_process_diagrams() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};

        let name = std::env::var("VG_PROBE_NAME").expect("set VG_PROBE_NAME=<process name>");

        let model = sm_model(SMRestrict::Default);
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let out_dir = std::path::Path::new(&manifest).join("../validation/madgraph/output");

        // CSV: process string from the header, momenta + m2_ref from point 0.
        let csv = std::fs::read_to_string(out_dir.join(format!("{name}_amplitude.csv")))
            .expect("amplitude CSV (run generate-amplitude first)");
        let process_str = csv
            .lines()
            .find_map(|l| l.trim().strip_prefix("# process:"))
            .expect("# process: header")
            .trim()
            .to_owned();
        let n_ext: usize = csv
            .lines()
            .find_map(|l| l.trim().strip_prefix("# n_ext:"))
            .expect("# n_ext: header")
            .trim()
            .parse()
            .unwrap();
        let row: Vec<f64> = csv
            .lines()
            .filter(|l| !l.trim().starts_with('#') && !l.trim().is_empty())
            .nth(1) // skip the column-header row
            .expect("data row")
            .split(',')
            .map(|c| c.trim().parse().unwrap())
            .collect();
        assert_eq!(row.len(), 1 + 4 * n_ext);
        let m2_ref = row[0];
        let p: Vec<LorentzVector<f64>> = (0..n_ext)
            .map(|i| {
                let b = 1 + 4 * i;
                LorentzVector::new(row[b], row[b + 1], row[b + 2], row[b + 3])
            })
            .collect();

        let card = std::fs::read_to_string(out_dir.join(format!("{name}/Cards/param_card.dat")))
            .expect("param_card.dat")
            .parse::<ParamCard>()
            .unwrap();
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();

        let opts = ParsingOptions::default();
        let pc = parse_proc_card(&format!("generate {process_str}"), &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        let set = &sets[0];
        let asts = compile_diagram_ast(set, &model).unwrap();
        let n = asts.len();
        let evaluator = AmplitudeEvaluator::compile(set, &model).unwrap();
        let combos = evaluator.helicities();
        println!(
            "[{name}] {process_str}: {n} diagrams, {} hel combos",
            combos.len()
        );

        let prop_sig = |ast: &DiagramEval| -> String {
            let names: Vec<String> = ast
                .propagator_particles()
                .map(|id| model.particle(id).name.clone())
                .collect();
            names.join("+")
        };
        for (i, ast) in asts.iter().enumerate() {
            println!(
                "  diagram {i:3}  fermi_sign={:+}  [{}]",
                ast.fermi_sign,
                prop_sig(ast)
            );
        }
        // VG_PROBE_DUMP=3,17: print the full rooted trees of selected diagrams.
        if let Ok(dump) = std::env::var("VG_PROBE_DUMP") {
            for tok in dump.split(',') {
                let i: usize = tok.trim().parse().unwrap();
                println!("--- diagram {i} tree:\n{}", asts[i]);
            }
        }

        // amps[d][hel] via the generic forward pass, one diagram at a time.
        let amps: Vec<Vec<C<f64>>> = asts
            .iter()
            .map(|d| {
                let symbolic = lower::lower(std::slice::from_ref(d));
                let f = Folded::build(&symbolic);
                let (cc, cf_pool) = f.pools::<f64>(&evaluated);
                let mut res = Vec::new();
                combos
                    .iter()
                    .map(|hel| {
                        let env = EvalEnv {
                            consts_c: &cc,
                            consts_f: &cf_pool,
                            ext_legs: f.ext_legs(),
                            momenta: &p,
                            helicities: hel,
                            replaced_polarization: None,
                        };
                        match run_forward_slot(&f, &env, &mut res) {
                            WaveformSlot::Scalar(s) => s.value,
                            WaveformSlot::Empty => C::new(0.0, 0.0),
                            other => panic!("amplitude root is not a scalar: {other:?}"),
                        }
                    })
                    .collect()
            })
            .collect();

        // Full [diagram][helicity] dump for the MG-side per-diagram matcher
        // (validation/madgraph/compare_amps.py). The `#hel` header lists the
        // helicity combos column-by-column so the matcher evaluates MadGraph's
        // AMP() at exactly the same combos in the same order.
        {
            use std::fmt::Write as _;
            let mut s = String::from("#hel");
            for hel in combos {
                let cs: Vec<String> = hel.iter().map(|h| h.to_string()).collect();
                let _ = write!(s, "\t{}", cs.join(","));
            }
            s.push('\n');
            for (i, arow) in amps.iter().enumerate() {
                let _ = write!(s, "{}\t{}", i, prop_sig(&asts[i]));
                for a in arow {
                    let _ = write!(s, "\t{}\t{}", a.re, a.im);
                }
                s.push('\n');
            }
            let out = out_dir.join(format!("vibegraph_amps_{name}.txt"));
            std::fs::write(&out, s).unwrap();
            println!("wrote {}", out.display());
        }

        // Per-flow JAMP dump (multi-flow processes only): bind the whole
        // evaluator and read the Op::Flows root's children `J_f` per helicity,
        // matched flow-by-flow against MadGraph's JAMP() by compare_amps.py.
        // The flow order is the color basis's sorted-key order (matching MG's
        // JAMP order), so a permutation/phase surfacing here is a real finding.
        let n_flows = evaluator.n_flows();
        if n_flows > 1 {
            let bound = BoundAmplitude::<f64>::bind(&evaluator, &evaluated);
            let mut js_scratch = bound.scratch_space();
            let mut jamps: Vec<Vec<C<f64>>> = vec![Vec::with_capacity(combos.len()); n_flows];
            for hel in combos {
                let per_flow = bound.run_flows(&p, hel, &mut js_scratch);
                assert_eq!(
                    per_flow.len(),
                    n_flows,
                    "run_flows returned wrong flow count"
                );
                for (f, jf) in per_flow.into_iter().enumerate() {
                    jamps[f].push(jf);
                }
            }
            use std::fmt::Write as _;
            let mut s = String::from("#hel");
            for hel in combos {
                let cs: Vec<String> = hel.iter().map(|h| h.to_string()).collect();
                let _ = write!(s, "\t{}", cs.join(","));
            }
            s.push('\n');
            for (f, jrow) in jamps.iter().enumerate() {
                let _ = write!(s, "{f}\tflow{f}");
                for j in jrow {
                    let _ = write!(s, "\t{}\t{}", j.re, j.im);
                }
                s.push('\n');
            }
            let out = out_dir.join(format!("vibegraph_jamps_{name}.txt"));
            std::fs::write(&out, s).unwrap();
            println!("wrote {} ({n_flows} flows)", out.display());
        }

        // The color-summed |M|² MadGraph reports. For a single flow this is the
        // scalar diagonal factor CF(1,1) times the coherent diagram sum; for
        // several flows it is the full CF-weighted contraction (eval_m2), which
        // the JAMP dump above lets one debug flow-by-flow.
        let cf = {
            let r = evaluator.cf_matrix()[0];
            *r.numer() as f64 / *r.denom() as f64
        };

        // |M|² with a per-diagram sign assignment (subset S of diagrams flipped);
        // the single-flow diagnostic — for one color flow, |M|² = CF(1,1)·Σ_hel
        // |Σ_d amp_d|², so a relative sign error between diagrams shows up as a
        // subset flip that collapses the residual.
        let m2_flipped = |flip: &dyn Fn(usize) -> bool| -> f64 {
            let mut m2 = 0.0;
            for h in 0..combos.len() {
                let mut tot = C::new(0.0, 0.0);
                for (d, arow) in amps.iter().enumerate() {
                    tot += if flip(d) { -arow[h] } else { arow[h] };
                }
                m2 += tot.norm_sqr();
            }
            cf * m2
        };

        let base = if n_flows == 1 {
            m2_flipped(&|_| false)
        } else {
            let bound = BoundAmplitude::<f64>::bind(&evaluator, &evaluated);
            let mut sc = bound.scratch_space();
            bound.eval_m2(&p, &mut sc)
        };
        println!("MG ref |M|²      = {m2_ref:.10e}");
        println!(
            "vibegraph |M|²   = {base:.10e}   rel_diff = {:.3e}   (n_flows={n_flows}, CF(1,1)={cf})",
            (base - m2_ref).abs() / m2_ref
        );

        // The coherent-sum sign-flip search assumes a single color flow (a scalar
        // CF); with several flows the CF-weighted JAMP dump is the diagnostic.
        if n_flows > 1 {
            println!(
                "multi-flow process: per-flow JAMP dump is the diagnostic \
                 (compare_amps.py {name}); skipping single-flow sign-flip search"
            );
        } else if n <= 16 {
            // Exhaustive subset flips (diagram 0 held fixed: global sign is irrelevant).
            let mut hits: Vec<(u32, f64)> = (0u32..(1 << (n - 1)))
                .map(|mask| {
                    let m2 = m2_flipped(&|d| d > 0 && (mask >> (d - 1)) & 1 == 1);
                    (mask, (m2 - m2_ref).abs() / m2_ref)
                })
                .collect();
            hits.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            println!("best sign assignments (flipped diagram set -> rel_diff):");
            for (mask, rel) in hits.iter().take(4) {
                let flipped: Vec<usize> = (1..n).filter(|d| (mask >> (d - 1)) & 1 == 1).collect();
                println!("  flip {flipped:?} -> rel_diff {rel:.3e}");
            }
        } else {
            // One flip per propagator-signature class.
            let sigs: Vec<String> = asts.iter().map(prop_sig).collect();
            let uniq: std::collections::BTreeSet<&String> = sigs.iter().collect();
            println!("per-class sign flips ({} classes):", uniq.len());
            for sig in uniq {
                let m2 = m2_flipped(&|d| &sigs[d] == sig);
                println!(
                    "  flip [{sig}] -> rel_diff {:.3e}",
                    (m2 - m2_ref).abs() / m2_ref
                );
            }
        }
    }

    /// Per-diagram × per-helicity amplitudes of a process line and of the same line with
    /// its outgoing legs listed in another order, at the same physical point. Pairs each
    /// diagram of the second with the first's by helicity-vector overlap and prints the
    /// complex ratio together with each diagram's pairing sign, line sign and lines.
    ///
    /// Run: VG_PAIR='e+ e- > e+ e-|e+ e- > e- e+|1,0' cargo test -p vibegraph-lib --lib \
    ///        helas::eval::run::tests::probe_final_order_pair -- --ignored --nocapture
    /// (the third field is `with_final_order`'s `order`: outgoing leg `order[i]` of the
    /// first line is outgoing leg `i` of the second).
    #[test]
    #[ignore = "diagnostic dump; needs VG_PAIR"]
    fn probe_final_order_pair() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massless;
        use rand::SeedableRng;

        let spec = std::env::var("VG_PAIR").expect("VG_PAIR='<proc A>|<proc B>|<order>'");
        let parts: Vec<&str> = spec.split('|').collect();
        let order: Vec<usize> = parts[2]
            .split(',')
            .map(|s| s.trim().parse().unwrap())
            .collect();
        let model = sm_model(SMRestrict::Default);
        let evaluated = match std::env::var("VG_CARD") {
            Ok(path) => {
                let card = std::fs::read_to_string(path)
                    .unwrap()
                    .parse::<ParamCard>()
                    .unwrap();
                EvaluatedModel::from_model_card(model.clone(), &card).unwrap()
            }
            Err(_) => EvaluatedModel::from_model(model.clone()),
        };
        let opts = ParsingOptions::default();
        let set_of = |p: &str| {
            let pc = parse_proc_card(&format!("generate {p}"), &opts).unwrap();
            generate_from_proc_card(&pc, &model)
                .unwrap()
                .into_iter()
                .find(|s| !s.diagrams.is_empty())
                .unwrap()
        };
        let sa = set_of(parts[0]);
        let sb = set_of(parts[1]);
        let n_in = sa.particles_in.len();
        let n_ext = n_in + sa.particles_out.len();
        let mut rng = rand::rngs::StdRng::seed_from_u64(
            std::env::var("VG_SEED")
                .map(|s| s.parse().unwrap())
                .unwrap_or(7),
        );
        let sqrt_s = 500.0;
        let mut pa = vec![
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
        ];
        pa.extend(rambo_massless(sqrt_s, n_ext - 2, &mut rng));
        if let Ok(given) = std::env::var("VG_PA") {
            let x: Vec<f64> = given
                .split(',')
                .map(|c| c.trim().parse().unwrap())
                .collect();
            pa = (0..n_ext)
                .map(|i| LorentzVector::new(x[4 * i], x[4 * i + 1], x[4 * i + 2], x[4 * i + 3]))
                .collect();
        }
        let mut pb = pa[..n_in].to_vec();
        pb.extend(order.iter().map(|&k| pa[n_in + k]));
        let perm_hel = |hb: &[i32]| -> Vec<i32> {
            let mut ha = hb[..n_in].to_vec();
            ha.resize(n_ext, 0);
            for (i, &k) in order.iter().enumerate() {
                ha[n_in + k] = hb[n_in + i];
            }
            ha
        };

        let per_diagram = |set: &crate::diagrams::DiagramSet,
                           p: &[LorentzVector<f64>],
                           hels: &[Vec<i32>]|
         -> Vec<Vec<C<f64>>> {
            let asts = compile_diagram_ast(set, &model).unwrap();
            asts.iter()
                .map(|d| {
                    let symbolic = lower::lower(std::slice::from_ref(d));
                    let f = Folded::build(&symbolic);
                    let (cc, cf_pool) = f.pools::<f64>(&evaluated);
                    let mut res = Vec::new();
                    hels.iter()
                        .map(|hel| {
                            let env = EvalEnv {
                                consts_c: &cc,
                                consts_f: &cf_pool,
                                ext_legs: f.ext_legs(),
                                momenta: p,
                                helicities: hel,
                                replaced_polarization: None,
                            };
                            match run_forward_slot(&f, &env, &mut res) {
                                WaveformSlot::Scalar(s) => s.value,
                                WaveformSlot::Empty => C::new(0.0, 0.0),
                                other => panic!("amplitude root is not a scalar: {other:?}"),
                            }
                        })
                        .collect()
                })
                .collect()
        };
        let ev_b = AmplitudeEvaluator::compile(&sb, &model).unwrap();
        let hels_b: Vec<Vec<i32>> = ev_b.helicities().to_vec();
        let hels_a: Vec<Vec<i32>> = hels_b.iter().map(|h| perm_hel(h)).collect();
        let amps_a = per_diagram(&sa, &pa, &hels_a);
        let amps_b = per_diagram(&sb, &pb, &hels_b);

        let describe = |set: &crate::diagrams::DiagramSet, i: usize| -> String {
            let d = &set.diagrams[i];
            let names: Vec<&String> = set.particles_in.iter().chain(&set.particles_out).collect();
            let lines: Vec<String> = d
                .fermion_lines(&model)
                .iter()
                .map(|l| {
                    format!(
                        "({}{},{}{};P={})",
                        l.legs[0].0,
                        names[l.legs[0].0],
                        l.legs[1].0,
                        names[l.legs[1].0],
                        l.vertices.len() - 1
                    )
                })
                .collect();
            let props: Vec<String> = d
                .props
                .iter()
                .map(|p| model.particle(p.particle).name.clone())
                .collect();
            format!(
                "sign={:+} pairing={:+} line={:+} props=[{}] lines {}",
                d.sign,
                d.fermion_pairing_sign(&model),
                d.fermion_line_sign(&model),
                props.join(","),
                lines.join(" ")
            )
        };
        println!("A = {}   B = {}   order {order:?}", sa.label(), sb.label());
        let quiet = std::env::var("VG_QUIET").is_ok();
        for (i, _) in sa.diagrams.iter().enumerate().filter(|_| !quiet) {
            println!("  A d{i}: {}", describe(&sa, i));
        }
        for (i, _) in sb.diagrams.iter().enumerate().filter(|_| !quiet) {
            println!("  B d{i}: {}", describe(&sb, i));
        }
        let dot = |x: &[C<f64>], y: &[C<f64>]| -> C<f64> {
            x.iter().zip(y).map(|(a, b)| a.conj() * b).sum()
        };
        let norm = |x: &[C<f64>]| dot(x, x).re.sqrt();
        let mut ratio_classes: std::collections::BTreeMap<String, usize> = Default::default();
        for (ib, rb) in amps_b.iter().enumerate() {
            let (ia, ov) = amps_a
                .iter()
                .enumerate()
                .map(|(ia, ra)| (ia, dot(ra, rb).norm() / (norm(ra) * norm(rb)).max(1e-300)))
                .max_by(|x, y| x.1.partial_cmp(&y.1).unwrap())
                .unwrap();
            let ra = &amps_a[ia];
            let ratio = dot(ra, rb) / dot(ra, ra);
            let resid: f64 = ra
                .iter()
                .zip(rb)
                .map(|(a, b)| (b - ratio * a).norm())
                .fold(0.0, f64::max)
                / norm(rb).max(1e-300);
            *ratio_classes
                .entry(format!("{:+.6} {:+.6}i", ratio.re, ratio.im))
                .or_default() += 1;
            if !quiet {
                println!(
                    "  B d{ib} <-> A d{ia}: overlap {ov:.12}  ratio B/A = {:+.12} {:+.12}i  max resid {resid:.2e}",
                    ratio.re, ratio.im
                );
            }
        }
        println!("  B/A per-diagram ratio classes: {ratio_classes:?}");
        if std::env::var("VG_DUMP").is_ok() {
            for (h, hb) in hels_b.iter().enumerate() {
                let row = |amps: &[Vec<C<f64>>]| -> String {
                    amps.iter()
                        .map(|r| format!("{:+.6e}{:+.6e}i", r[h].re, r[h].im))
                        .collect::<Vec<_>>()
                        .join("  ")
                };
                if amps_b.iter().all(|r| r[h].norm() == 0.0) {
                    continue;
                }
                println!("  hel B {hb:?} | A {:?}", hels_a[h]);
                println!("     A: {}", row(&amps_a));
                println!("     B: {}", row(&amps_b));
            }
        }
        let m2 = |amps: &[Vec<C<f64>>]| -> f64 {
            (0..hels_b.len())
                .map(|h| amps.iter().map(|r| r[h]).sum::<C<f64>>().norm_sqr())
                .sum()
        };
        let ev_a = AmplitudeEvaluator::compile(&sa, &model).unwrap();
        let ba = BoundAmplitude::<f64>::bind(&ev_a, &evaluated);
        let bb = BoundAmplitude::<f64>::bind(&ev_b, &evaluated);
        let ma = ba.eval_m2(&pa, &mut ba.scratch_space());
        let mb = bb.eval_m2(&pb, &mut bb.scratch_space());
        println!(
            "eval_m2 A {ma:.12e}  B {mb:.12e}  rel {:.3e};  coherent sums (no colour) A {:.12e} B {:.12e}",
            (ma - mb).abs() / ma,
            m2(&amps_a),
            m2(&amps_b)
        );
    }

    /// One process line against the same line with its legs listed in another order,
    /// evaluated at the same physical point: `|M|²` must agree, and so must every
    /// helicity's colour-summed `|M|²`. `incoming` and `outgoing` say where
    /// each leg of `a` goes: leg `incoming[i]` of `a` is incoming leg `i` of `b`, and
    /// likewise for the outgoing legs.
    fn assert_relabelling_invariant(a: &str, incoming: &[usize], outgoing: &[usize]) {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massive;
        use rand::SeedableRng;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let (head, orders) = a.split_once(" QED").map_or((a, ""), |(h, o)| (h, o));
        let (ins, outs) = head.split_once(" > ").expect("a process line");
        let ins: Vec<&str> = ins.split_whitespace().collect();
        let outs: Vec<&str> = outs.split_whitespace().collect();
        let b = format!(
            "{} > {}{}{orders}",
            incoming
                .iter()
                .map(|&k| ins[k])
                .collect::<Vec<_>>()
                .join(" "),
            outgoing
                .iter()
                .map(|&k| outs[k])
                .collect::<Vec<_>>()
                .join(" "),
            if orders.is_empty() { "" } else { " QED" },
        );
        let compile = |p: &str| {
            let pc = parse_proc_card(&format!("generate {p}"), &opts).unwrap();
            let set = generate_from_proc_card(&pc, &model)
                .unwrap()
                .into_iter()
                .find(|s| !s.diagrams.is_empty())
                .unwrap();
            AmplitudeEvaluator::compile(&set, &model).unwrap()
        };
        let (ea, eb) = (compile(a), compile(&b));
        let (ba, bb) = (
            BoundAmplitude::<f64>::bind(&ea, &evaluated),
            BoundAmplitude::<f64>::bind(&eb, &evaluated),
        );
        let (mut sa, mut sb) = (ba.scratch_space(), bb.scratch_space());
        let n_in = ins.len();
        let to_a = |vb: &[i32]| -> Vec<i32> {
            let mut va = vec![0; vb.len()];
            for (i, &k) in incoming.iter().enumerate() {
                va[k] = vb[i];
            }
            for (i, &k) in outgoing.iter().enumerate() {
                va[n_in + k] = vb[n_in + i];
            }
            va
        };
        let masses: Vec<f64> = outs
            .iter()
            .map(|n| evaluated.mass(model.particle_id(n).unwrap()))
            .collect();
        let mut rng = rand::rngs::StdRng::seed_from_u64(11);
        let sqrt_s = 1000.0;
        for _ in 0..2 {
            let mut pa = vec![
                LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
            ];
            pa.extend(rambo_massive(sqrt_s, &masses, &mut rng));
            let mut pb: Vec<_> = incoming.iter().map(|&k| pa[k]).collect();
            pb.extend(outgoing.iter().map(|&k| pa[n_in + k]));
            let (ma, mb) = (ba.eval_m2(&pa, &mut sa), bb.eval_m2(&pb, &mut sb));
            let rel = (ma - mb).abs() / ma;
            assert!(rel < 1e-12, "{a}: {ma:.12e}, {b}: {mb:.12e}, rel {rel:.3e}");
            let mut ha = vec![0.0; ea.helicities().len()];
            let mut hb = vec![0.0; eb.helicities().len()];
            ba.eval_hel_m2(&pa, &mut sa, &mut ha);
            bb.eval_hel_m2(&pb, &mut sb, &mut hb);
            for (vb, mb) in eb.helicities().iter().zip(&hb) {
                let va = to_a(vb);
                let k = ea
                    .helicities()
                    .iter()
                    .position(|h| *h == va)
                    .expect("the relabelled helicity combination");
                let d = (ha[k] - mb).abs();
                assert!(
                    d <= 1e-12 * ma,
                    "{a} at {va:?}: {:.12e}, {b} at {vb:?}: {mb:.12e}",
                    ha[k]
                );
            }
        }
    }

    /// A process line's relative Fermi signs do not read the order its legs are
    /// listed in. Each case pairs one ordering with another whose fermion lines join
    /// the same legs but list one pair the other way round: Bhabha's s channel (one
    /// initial-state, one final-state line) against its t channel (two mixed lines);
    /// the same with quarks; four identical leptons paired two ways among the final
    /// state; and `t t~ b b~`'s (t t~)(b b~) pairing against the (t b~)(b t~) one a W
    /// joins.
    #[test]
    fn relative_fermi_signs_do_not_read_the_leg_order() {
        assert_relabelling_invariant("e+ e- > e+ e-", &[0, 1], &[1, 0]);
        assert_relabelling_invariant("e+ e- > e+ e-", &[1, 0], &[0, 1]);
        assert_relabelling_invariant("u u~ > u u~", &[1, 0], &[0, 1]);
        assert_relabelling_invariant("u u~ > u u~", &[0, 1], &[1, 0]);
        assert_relabelling_invariant("u u~ > e+ e- e+ e- QED<=4", &[0, 1], &[0, 1, 3, 2]);
        assert_relabelling_invariant("u u~ > t t~ b b~ QED<=2", &[0, 1], &[0, 1, 3, 2]);
    }

    /// Cross-check the production scalar bilinear (`scalar_bilinear_current` × scalar
    /// leg) against the `iosxxx` reference routine.
    ///
    /// FFS1 (`ProjM`) is the left bilinear `ψ̄ P_L ψ`; FFS3 (`ProjP`) the right one.
    /// Each is multiplied by the off-shell scalar leg (the `Mul` the rooted FFS tree
    /// carries). `iosxxx` uses gc=[g,0] (left) for FFS1 and gc=[0,g] (right) for FFS3.
    #[test]
    fn test_eval_proj_amp_vs_iosxxx() {
        use crate::helas::vertex::iosxxx;
        use num_complex::Complex64;

        let mass = 0.511e-3_f64;
        let p_fi = LorentzVector::from_pxpypzmass(30.0, 0.0, 40.0, mass);
        let p_fo = LorentzVector::from_pxpypzmass(-20.0, 10.0, -30.0, mass);
        let p_s = -(p_fi + p_fo);
        let s_wf = ScalarWf {
            value: Complex64::new(0.7, -0.3),
            momentum: p_s,
        };
        let g = Complex64::new(1.0, 0.0);

        let hels = [SpinorHelicity::Down, SpinorHelicity::Up];
        for (hel1, hel2) in iproduct!(hels, hels) {
            for charge in [Charge::Particle, Charge::Antiparticle] {
                let fo = OutDiracWf::from_momentum(p_fo, mass, hel1, charge);
                let fi = InDiracWf::from_momentum(p_fi, mass, hel2, charge);

                let left_ref = iosxxx(&fo, &fi, &s_wf, [g, Complex64::new(0.0, 0.0)]);
                let right_ref = iosxxx(&fo, &fi, &s_wf, [Complex64::new(0.0, 0.0), g]);

                // leg1 = fi (column / ket), leg2 = fo (row / bra), leg3 = scalar.
                let fi_slot = WaveformSlot::FermionIn(fi);
                let fo_slot = WaveformSlot::FermionOut(fo);
                let s_slot = WaveformSlot::Scalar(s_wf);

                // FFS1: left bilinear × s
                let WaveformSlot::Scalar(got1) = mul_apply([
                    scalar_bilinear_current(&fi_slot, &fo_slot, Chirality::Left),
                    s_slot,
                ]) else {
                    panic!("FFS1 did not produce a scalar");
                };
                let diff1 = (got1.value - left_ref).norm();
                assert!(
                    diff1 < 1e-10,
                    "left bilinear vs iosxxx diff={diff1} (hel {hel1},{hel2}, {charge:?})"
                );

                // FFS3: right bilinear × s
                let WaveformSlot::Scalar(got3) = mul_apply([
                    scalar_bilinear_current(&fi_slot, &fo_slot, Chirality::Right),
                    s_slot,
                ]) else {
                    panic!("FFS3 did not produce a scalar");
                };
                let diff3 = (got3.value - right_ref).norm();
                assert!(
                    diff3 < 1e-10,
                    "right bilinear vs iosxxx diff={diff3} (hel {hel1},{hel2}, {charge:?})"
                );
            }
        }
    }

    /// Full-amplitude Ward identity for a 2→3 process with a final-state photon:
    /// `e+ e- > mu+ mu- a`. Replacing the external photon's polarisation ε^μ with
    /// its 4-momentum k^μ must make the *coherent sum over all diagrams* vanish
    /// (U(1) gauge invariance / current conservation). Unlike the single-current
    /// unit Ward tests, this exercises the multi-vertex paths the uux continuum
    /// depends on but 2→2 ee→μμ never hits:
    ///   - a fermion propagator chaining two vertices on one line (FSR: the muon
    ///     line absorbs the s-channel boson, propagates, then radiates the photon),
    ///   - an off-shell γ/Z (internal `VectorWf`, −i/q²) absorbed by a fermion line
    ///     via `GammaIout`/`GammaOout`.
    ///
    /// If the relative phases/signs between continuum diagrams are wrong (the
    /// diagnosed bug), this sum will NOT cancel.
    ///
    /// Largest U(1) Ward residual `|Σ_diagrams M(ε_γ→k_γ)| / max|M|`, maximised
    /// over all helicity configurations, for `proc` at momenta `p` with the photon
    /// on `ward_leg` replaced by its 4-momentum. Lepton masses are zeroed so the
    /// hand-built massless momenta are exactly on-shell (else the spinors fail the
    /// Dirac equation and Ward picks up an O(m²/s) artifact). Returns ~0 (machine
    /// precision) iff the coherent sum over diagrams gauge-cancels correctly.
    fn ward_max_ratio(proc: &str, p: &[LorentzVector<f64>], ward_leg: usize) -> f64 {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model_card(
            model.clone(),
            &"Block MASS\n 11 0.0\n 13 0.0\n 15 0.0\n"
                .parse::<ParamCard>()
                .unwrap(),
        )
        .unwrap();
        let opts = ParsingOptions::default();
        let card = parse_proc_card(proc, &opts).unwrap();
        let sets = generate_from_proc_card(&card, &model).unwrap();
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);

        let mut scratch = bound.scratch_space();
        let global_scale = eval
            .helicities()
            .iter()
            .map(|hel| bound.eval_amplitude(p, hel, &mut scratch).norm())
            .fold(0.0_f64, f64::max)
            .max(1e-30);

        eval.helicities()
            .iter()
            .map(|hel| {
                bound
                    .eval_amplitude_ward(p, hel, ward_leg, &mut scratch)
                    .norm()
                    / global_scale
            })
            .fold(0.0_f64, f64::max)
    }

    /// Full-amplitude Ward identity for a 2→3 process with a final-state photon:
    /// `e+ e- > mu+ mu- a`. Replacing the external photon's polarisation ε^μ with
    /// its 4-momentum k^μ must make the *coherent sum over all diagrams* vanish
    /// (U(1) gauge invariance). Exercises the multi-vertex paths the uux continuum
    /// depends on but 2→2 ee→μμ never hits: a fermion propagator chaining two
    /// vertices on one line, and an off-shell γ/Z (internal `VectorWf`, −i/q²)
    /// absorbed by a fermion line via the off-shell-current nodes.
    #[test]
    fn test_ward_identity_full_amplitude_eemumua() {
        // Massless on-shell momenta in the e+e- CM frame, √s = 100; photon = leg 4.
        let s40 = 5.0 * 40.0_f64.sqrt();
        let p = [
            LorentzVector::new(50.0, 0.0, 0.0, 50.0),   // e+ (leg 0)
            LorentzVector::new(50.0, 0.0, 0.0, -50.0),  // e- (leg 1)
            LorentzVector::new(30.0, 30.0, 0.0, 0.0),   // mu+ (leg 2)
            LorentzVector::new(35.0, -15.0, s40, 0.0),  // mu- (leg 3)
            LorentzVector::new(35.0, -15.0, -s40, 0.0), // a   (leg 4)
        ];
        let ratio = ward_max_ratio("generate e+ e- > mu+ mu- a", &p, 4);
        assert!(
            ratio < 1e-9,
            "2→3 Ward identity violated: max |k·M|/scale = {ratio:.3e}"
        );
    }

    /// Quark-line counterpart of the 2→3 Ward test: `u u~ > mu+ mu- a`. The photon
    /// radiates off the (massless) initial-state up-quark line or the final muon
    /// line; the up-type quark FFV couplings (and the quark off-shell current) must
    /// gauge-cancel just like the leptonic case. This is the quark-continuum path
    /// the uux 2→6 process depends on.
    #[test]
    fn test_ward_identity_full_amplitude_uumumua() {
        let s40 = 5.0 * 40.0_f64.sqrt();
        let p = [
            LorentzVector::new(50.0, 0.0, 0.0, 50.0),   // u   (leg 0)
            LorentzVector::new(50.0, 0.0, 0.0, -50.0),  // u~  (leg 1)
            LorentzVector::new(30.0, 30.0, 0.0, 0.0),   // mu+ (leg 2)
            LorentzVector::new(35.0, -15.0, s40, 0.0),  // mu- (leg 3)
            LorentzVector::new(35.0, -15.0, -s40, 0.0), // a   (leg 4)
        ];
        let ratio = ward_max_ratio("generate u u~ > mu+ mu- a", &p, 4);
        assert!(
            ratio < 1e-9,
            "u u~ Ward identity violated: max |k·M|/scale = {ratio:.3e}"
        );
    }

    /// 2→5 Ward identity with THREE fermion lines: `e+ e- > mu+ mu- ta+ ta- a`.
    /// With three lepton lines joined by internal bosons, the boson-tree forces at
    /// least one fermion line to absorb TWO *internal* (off-shell, −i/q²) bosons in
    /// series — the exact path the uux 2→6 continuum needs but the 2→3/2→4 photon
    /// tests (one internal boson + external photons) never exercise. The photon
    /// (leg 6) is Ward-substituted.
    ///
    /// Regression guard for the FFS off-shell *scalar* (Higgs) current momentum bug:
    /// it used `fo.p + fi.p`, while the analogous off-shell vector current
    /// `GammaVout` uses `fo.p − fi.p` (the HELAS jioxxx convention). The sum is
    /// harmless at the amplitude sink (momentum unused there) but non-conserving when
    /// the scalar is an off-shell Higgs current feeding a VVS vertex — which only
    /// happens with ≥3 fermion lines.
    #[test]
    fn test_ward_identity_full_amplitude_eemumutata_a() {
        let r3 = 3.0_f64.sqrt();
        let p = [
            LorentzVector::new(50.0, 0.0, 0.0, 50.0),  // e+  (leg 0)
            LorentzVector::new(50.0, 0.0, 0.0, -50.0), // e-  (leg 1)
            LorentzVector::new(20.0, 20.0, 0.0, 0.0),  // mu+ (leg 2)
            LorentzVector::new(20.0, -20.0, 0.0, 0.0), // mu- (leg 3)
            LorentzVector::new(20.0, 0.0, 20.0, 0.0),  // ta+ (leg 4)
            LorentzVector::new(20.0, 0.0, -10.0, 10.0 * r3), // ta- (leg 5)
            LorentzVector::new(20.0, 0.0, -10.0, -10.0 * r3), // a  (leg 6)
        ];
        let ratio = ward_max_ratio("generate e+ e- > mu+ mu- ta+ ta- a", &p, 6);
        assert!(
            ratio < 1e-9,
            "2→5 Ward identity violated: max |k·M|/scale = {ratio:.3e}"
        );
    }

    /// Full-amplitude Ward identity for a 2→4 process with TWO final-state photons:
    /// `e+ e- > mu+ mu- a a`. Beyond the 2→3 test this exercises a fermion line
    /// with THREE attachments (s-channel boson + two photons) → a *chained*
    /// off-shell fermion current (two fermion propagators in series), and
    /// `GammaVout` built from off-shell currents — the longer chains the 2→6 uux
    /// continuum needs. Ward-substituting one photon must still cancel the sum.
    #[test]
    fn test_ward_identity_full_amplitude_eemumuaa() {
        // Equal-energy massless tetrahedral final state (Σp⃗=0, ΣE=√s=100), e+e- on z.
        let c = 25.0 / 3.0_f64.sqrt();
        let p = [
            LorentzVector::new(50.0, 0.0, 0.0, 50.0),  // e+  (leg 0)
            LorentzVector::new(50.0, 0.0, 0.0, -50.0), // e-  (leg 1)
            LorentzVector::new(25.0, c, c, c),         // mu+ (leg 2)
            LorentzVector::new(25.0, c, -c, -c),       // mu- (leg 3)
            LorentzVector::new(25.0, -c, c, -c),       // a   (leg 4)
            LorentzVector::new(25.0, -c, -c, c),       // a   (leg 5)
        ];
        let ratio = ward_max_ratio("generate e+ e- > mu+ mu- a a", &p, 4);
        assert!(
            ratio < 1e-9,
            "2→4 Ward identity violated: max |k·M|/scale = {ratio:.3e}"
        );
    }

    /// The unified `Ast<Sym>` round-trips through its s-expression `Display`/`FromStr`
    /// (the egglog boundary): re-rendering the parsed tree reproduces the original
    /// string exactly.
    #[test]
    fn test_sexpr_roundtrip_eemumu() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::helas::eval::op::Sym;

        let model = sm_model(SMRestrict::Default);
        let opts = ParsingOptions::default();
        let card = parse_proc_card("generate e+ e- > mu+ mu-", &opts).unwrap();
        let sets = generate_from_proc_card(&card, &model).unwrap();
        let diagrams = compile_diagram_ast(&sets[0], &model).unwrap();

        let ast = lower::lower(&diagrams);
        let rendered = ast.to_string();
        let reparsed: Ast<Sym> = rendered.parse().expect("s-expr should re-parse");
        // `Display` expands the shared (DAG) currents into a tree, so the reparsed arena
        // has at least as many nodes; the rendered string is the stable invariant
        // (re-merging shared subterms is the future hash-consing/egglog pass).
        assert_eq!(
            rendered,
            reparsed.to_string(),
            "s-expr round-trip changed the tree"
        );
        assert!(reparsed.len() >= ast.len());
    }

    /// Cross-check the Z current from the *outgoing* mu-pair against MadGraph's W11
    /// intermediate wavefunction (hardcoded from the MG_EVAL_WFUNCS probe at the
    /// ee→μμττ CSV point-0 momenta), for helicities 38 and 42.
    ///
    /// The test sets up FFV2·GC_50 ⊕ FFV4·GC_59 with OUTGOING mu+ (Antiparticle,
    /// incoming=false) and mu- (Particle, incoming=false), then propagates through
    /// the Z. The current must equal MG's W-array bit-for-bit (VG = MG, no
    /// convention factor) — the wavefunction-level anchor tying the production
    /// vector chain to MadGraph.
    #[test]
    #[cfg(feature = "extended-validation")]
    fn test_z_current_outgoing_mupair_vs_mg() {
        use num_complex::Complex64;

        let model = sm_model(SMRestrict::Default);
        // The committed massless-tau card the probe's reference values were taken at.
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let card_path = std::path::Path::new(&manifest)
            .join("../validation/madgraph/param_card_masslesstau.dat");
        let card = std::fs::read_to_string(&card_path)
            .ok()
            .and_then(|s| s.parse::<ParamCard>().ok())
            .expect("validation/madgraph/param_card_masslesstau.dat is missing or unparseable");
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();

        let gc50 = model.coupling_id("GC_50").unwrap();
        let gc59 = model.coupling_id("GC_59").unwrap();
        let ffv2_id = model.lorentz_id("FFV2").unwrap();
        let ffv4_id = model.lorentz_id("FFV4").unwrap();
        let mu_id = model.particle_id("mu-").unwrap();
        let amu_id = model.particle_id("mu+").unwrap();
        let z_id = model.particle_id("Z").unwrap();

        // CSV point-0 momenta: mu+ (outgoing antiparticle) and mu- (outgoing particle).
        // MG Fortran leg ordering: P(0,3)=mu+, P(0,4)=mu- (leg indices 3,4 in Fortran = 2,3 in Python).
        let p_mup = LorentzVector::new(
            130.98844490914234,
            -106.66561232781022,
            -0.9379201403415187,
            -76.02328690775641,
        );
        let p_mum = LorentzVector::new(
            167.2530959714149,
            134.2336665209957,
            -62.607066356179416,
            -77.68703963098595,
        );

        // OUTGOING mu+ = Antiparticle; OUTGOING mu- = Particle.
        // leg_idx is the index into the momenta/helicities slice passed to eval, so 0/1.
        let leg_mup = ExtLegInfo {
            leg_idx: 0,
            id: amu_id,
            spin: 2,
            charge: Charge::Antiparticle,
            incoming: false,
        };
        let leg_mum = ExtLegInfo {
            leg_idx: 1,
            id: mu_id,
            spin: 2,
            charge: Charge::Particle,
            incoming: false,
        };

        // FFV2·GC_50 + FFV4·GC_59 = SM ℓ̄ℓZ vertex (same as test_eval_ffv2_4_3 but
        // rooted at the Z (vector output leg = leg index 2 in the vertex).
        let vertex_info = VertexInfo {
            terms: vec![
                VertexTerm::from_ufo(&model, ffv2_id, &no_color(), gc50, FFV_FLOW, Some(2), &[])
                    .unwrap(),
                VertexTerm::from_ufo(&model, ffv4_id, &no_color(), gc59, FFV_FLOW, Some(2), &[])
                    .unwrap(),
            ],
        };

        let mz = evaluated.mass(z_id);

        let current_diagram = DiagramEval::from_nodes(
            2,
            vec![
                EvalNode::External(leg_mup.clone()),
                EvalNode::External(leg_mum.clone()),
                EvalNode::OffShellCurrent {
                    info: vertex_info.clone(),
                    adjoint: None,
                    children: vec![EvalNodeId::new(0), EvalNodeId::new(1)],
                    fermion_pairs: vec![(0, 1)],
                },
                EvalNode::Propagate {
                    info: PropInfo {
                        id: z_id,
                        t_channel: false,
                    },
                    adjoint: None,
                    child: EvalNodeId::new(2),
                },
            ],
        );

        // MG W11 values (indices [2..6], i.e. the 4 eps components) from MG_EVAL_WFUNCS,
        // measured at CSV point 0 via the probe_wfuncs.py script.
        // Convention check (contrast with test_eval_ffv2_4_3 incoming case): VG = MG here.
        // Hel 38: (e+:+1, e-:-1, mu+:-1, mu-:+1, ta+:+1, ta-:-1)
        //   → mu+ nhel=-1, mu- nhel=+1 → Down/Up
        // Hel 42: (e+:+1, e-:-1, mu+:+1, mu-:-1, ta+:+1, ta-:-1)
        //   → mu+ nhel=+1, mu- nhel=-1 → Up/Down
        let mg_w11 = [
            // hel 38: [eps_t, eps_x, eps_y, eps_z] from MG probe
            [
                Complex64::new(4.20870284e-04, 3.03971367e-04),
                Complex64::new(9.71186197e-05, -1.51285696e-04),
                Complex64::new(1.55174433e-04, -7.61571054e-04),
                Complex64::new(-8.63339445e-04, -3.02084576e-04),
            ],
            // hel 42: [eps_t, eps_x, eps_y, eps_z]
            [
                Complex64::new(-5.22725529e-04, 3.84361483e-04),
                Complex64::new(-1.22982451e-04, -1.88027964e-04),
                Complex64::new(-2.02039917e-04, -9.50088237e-04),
                Complex64::new(1.07570329e-03, -3.86719509e-04),
            ],
        ];

        let test_cases = [
            // hel 38: mu+ Down, mu- Up
            (SpinorHelicity::Down, SpinorHelicity::Up, mg_w11[0], "hel38"),
            // hel 42: mu+ Up, mu- Down
            (SpinorHelicity::Up, SpinorHelicity::Down, mg_w11[1], "hel42"),
        ];

        for (hel_mup, hel_mum, mg_eps, label) in test_cases {
            let WaveformSlot::Vector(got) = eval_single_diagram_slot(
                &current_diagram,
                &[p_mup, p_mum],
                &[hel_mup.sign(), hel_mum.sign()],
                &evaluated,
            ) else {
                panic!("Z current ({label}) must evaluate to a vector");
            };

            // The outgoing mu-pair convention is VG = MG (no i factor).
            for (mu, &expected) in mg_eps.iter().enumerate() {
                let vg = got.eps.component(mu);
                let diff = (vg - expected).norm();
                assert!(
                    diff < 5e-10 * mz as f64,
                    "Z current from outgoing mu-pair ({label}, μ={mu}): \
                     VG={vg:.4e} vs MG={expected:.4e}, diff={diff:.2e}"
                );
            }
        }
    }

    /// Pin the **e-line Z absorption** (chiral off-shell electron) against MadGraph.
    ///
    /// Controlled experiment on the e+-spine (MadGraph AMP(18) vs AMP(22), CSV point 0):
    /// the off-shell electron is built two ways that differ ONLY in the μ-side boson —
    ///   γ-path: e⁺ absorbs γ[μ] = `FFV1_1(e⁺, FFV1P0_3(μ-,μ+))`   (→ AMP(18))
    ///   Z-path: e⁺ absorbs Z[μ] = `FFV2_4_1(e⁺, FFV2_4_3(μ-,μ+))` (→ AMP(22))
    /// The γ path (chirality-blind, L=R) pins the rooting/adjoint/propagator machinery;
    /// the Z path adds the chiral (FFV2/FFV4) physics. The hand-built μ-pair current
    /// binds (μ⁻ bra, μ⁺ ket) at slots (mu+, mu-) — a reversed traversal — so the
    /// vertex is given the per-leg flows and the rooting conjugates its projector.
    ///
    /// Against MadGraph's actual off-shell electron (`probe_wfuncs.py`, slots 6=γ,
    /// 7=Z), both paths must equal MG exactly at both helicities. (Historically
    /// the Z path was 0.6403 × MG at the flipped-μ helicity — the per-Z continuum
    /// bug, fixed by the adjoint/crossing-aware chiral projector.)
    #[test]
    #[cfg(feature = "extended-validation")]
    fn test_espine_eline_z_absorption_ratio_vs_mg() {
        use num_complex::Complex64;

        let model = sm_model(SMRestrict::Default);
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let card_path = std::path::Path::new(&manifest)
            .join("../validation/madgraph/param_card_masslesstau.dat");
        let card = std::fs::read_to_string(&card_path)
            .ok()
            .and_then(|s| s.parse::<ParamCard>().ok())
            .expect("validation/madgraph/param_card_masslesstau.dat is missing or unparseable");
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();

        let gc3 = model.coupling_id("GC_3").unwrap();
        let gc50 = model.coupling_id("GC_50").unwrap();
        let gc59 = model.coupling_id("GC_59").unwrap();
        let ffv1_id = model.lorentz_id("FFV1").unwrap();
        let ffv2_id = model.lorentz_id("FFV2").unwrap();
        let ffv4_id = model.lorentz_id("FFV4").unwrap();
        let ep_id = model.particle_id("e+").unwrap();
        let em_id = model.particle_id("e-").unwrap();
        let mu_id = model.particle_id("mu-").unwrap();
        let amu_id = model.particle_id("mu+").unwrap();
        let a_id = model.particle_id("a").unwrap();
        let z_id = model.particle_id("Z").unwrap();

        let p_ep = LorentzVector::new(250.0, 0.0, 0.0, 250.0);
        let p_mup = LorentzVector::new(
            130.98844490914234,
            -106.66561232781022,
            -0.9379201403415187,
            -76.02328690775641,
        );
        let p_mum = LorentzVector::new(
            167.2530959714149,
            134.2336665209957,
            -62.607066356179416,
            -77.68703963098595,
        );

        let leg_mum = ExtLegInfo {
            leg_idx: 0,
            id: mu_id,
            spin: 2,
            charge: Charge::Particle,
            incoming: false,
        };
        let leg_mup = ExtLegInfo {
            leg_idx: 1,
            id: amu_id,
            spin: 2,
            charge: Charge::Antiparticle,
            incoming: false,
        };
        let leg_ep = ExtLegInfo {
            leg_idx: 2,
            id: ep_id,
            spin: 2,
            charge: Charge::Antiparticle,
            incoming: true,
        };
        let ep_flow = leg_ep.adjoint().unwrap();

        // Build the off-shell-electron sub-diagram for a given boson (γ via FFV1/GC_3,
        // or Z via FFV2⊕FFV4/GC_50,GC_59): μ-pair → boson current → e⁺ absorbs it.
        let make_diagram = |current_vertex: VertexInfo, absorb_vertex: VertexInfo, boson| {
            DiagramEval::from_nodes(
                3,
                vec![
                    EvalNode::External(leg_mum.clone()),
                    EvalNode::External(leg_mup.clone()),
                    EvalNode::OffShellCurrent {
                        info: current_vertex,
                        adjoint: None,
                        children: vec![EvalNodeId::new(0), EvalNodeId::new(1)],
                        fermion_pairs: vec![(0, 1)],
                    },
                    EvalNode::Propagate {
                        info: PropInfo {
                            id: boson,
                            t_channel: false,
                        },
                        adjoint: None,
                        child: EvalNodeId::new(2),
                    },
                    EvalNode::External(leg_ep.clone()),
                    EvalNode::OffShellCurrent {
                        info: absorb_vertex,
                        adjoint: Some(ep_flow),
                        children: vec![EvalNodeId::new(4), EvalNodeId::new(3)],
                        fermion_pairs: vec![],
                    },
                    EvalNode::Propagate {
                        info: PropInfo {
                            id: em_id,
                            t_channel: false,
                        },
                        adjoint: Some(ep_flow),
                        child: EvalNodeId::new(5),
                    },
                ],
            )
        };

        // The μ-pair current binds (μ⁻ bra, μ⁺ ket) at slots (mu+, mu-) — the line
        // reads against the UFO slots (bra at the column), so the rooting needs the
        // per-leg flows to conjugate the chiral projector (uncrossed reversal).
        let mu_flows = [
            lf(leg_mum.adjoint().unwrap()),
            lf(leg_mup.adjoint().unwrap()),
            None,
        ];
        let gamma_current = VertexInfo {
            terms: vec![VertexTerm::from_ufo(
                &model,
                ffv1_id,
                &no_color(),
                gc3,
                FFV_FLOW,
                Some(2),
                &mu_flows,
            )
            .unwrap()],
        };
        let gamma_absorb = VertexInfo {
            terms: vec![VertexTerm::from_ufo(
                &model,
                ffv1_id,
                &no_color(),
                gc3,
                FFV_FLOW,
                Some(1),
                &[lf(ep_flow), lf(ep_flow), None],
            )
            .unwrap()],
        };
        let z_current = VertexInfo {
            terms: vec![
                VertexTerm::from_ufo(
                    &model,
                    ffv2_id,
                    &no_color(),
                    gc50,
                    FFV_FLOW,
                    Some(2),
                    &mu_flows,
                )
                .unwrap(),
                VertexTerm::from_ufo(
                    &model,
                    ffv4_id,
                    &no_color(),
                    gc59,
                    FFV_FLOW,
                    Some(2),
                    &mu_flows,
                )
                .unwrap(),
            ],
        };
        let z_absorb = VertexInfo {
            terms: vec![
                VertexTerm::from_ufo(
                    &model,
                    ffv2_id,
                    &no_color(),
                    gc50,
                    FFV_FLOW,
                    Some(1),
                    &[lf(ep_flow), lf(ep_flow), None],
                )
                .unwrap(),
                VertexTerm::from_ufo(
                    &model,
                    ffv4_id,
                    &no_color(),
                    gc59,
                    FFV_FLOW,
                    Some(1),
                    &[lf(ep_flow), lf(ep_flow), None],
                )
                .unwrap(),
            ],
        };

        let gamma_diagram = make_diagram(gamma_current, gamma_absorb, a_id);
        let z_diagram = make_diagram(z_current, z_absorb, z_id);

        let off_shell_e = |diagram: &DiagramEval, hmum, hmup| -> [Complex64; 4] {
            match eval_single_diagram_slot(
                diagram,
                &[p_mum, p_mup, p_ep],
                &[hmum, hmup, 1], // e+ helicity +1 (Up) for both hel 38 and 42
                &evaluated,
            ) {
                WaveformSlot::FermionOut(f) => core::array::from_fn(|k| f.spinor.component(k)),
                WaveformSlot::FermionIn(f) => core::array::from_fn(|k| f.spinor.component(k)),
                other => panic!("off-shell e must be a fermion, got {other:?}"),
            }
        };

        // r = eZ / eγ at the dominant component (cancels the orientation convention).
        let ratio = |ez: [Complex64; 4], eg: [Complex64; 4]| -> Complex64 {
            let k = (0..4)
                .max_by(|&a, &b| eg[a].norm().total_cmp(&eg[b].norm()))
                .unwrap();
            ez[k] / eg[k]
        };

        // MadGraph off-shell electron (probe_wfuncs.py slots 6=γ, 7=Z; physical [2..6]).
        let mg_ratio = |ez: [Complex64; 4], eg: [Complex64; 4]| ratio(ez, eg);
        let mg = [
            // (label, mu-, mu+ helicity codes, eγ[2..6], eZ[2..6])
            (
                "hel38",
                1_i32,
                -1_i32,
                [
                    Complex64::ZERO,
                    Complex64::ZERO,
                    Complex64::new(-2.108086e-05, -4.566556e-06),
                    Complex64::new(3.215450e-05, 1.827798e-05),
                ],
                [
                    Complex64::ZERO,
                    Complex64::ZERO,
                    Complex64::new(8.735431e-06, 1.853315e-06),
                    Complex64::new(-1.334406e-05, -7.510224e-06),
                ],
            ),
            (
                "hel42",
                -1_i32,
                1_i32,
                [
                    Complex64::ZERO,
                    Complex64::ZERO,
                    Complex64::new(1.989177e-05, -1.598997e-05),
                    Complex64::new(2.804911e-05, -1.685689e-05),
                ],
                [
                    Complex64::ZERO,
                    Complex64::ZERO,
                    Complex64::new(1.025656e-05, -8.316966e-06),
                    Complex64::new(1.447519e-05, -8.783500e-06),
                ],
            ),
        ];

        for (label, hmum, hmup, mg_eg, mg_ez) in mg {
            let vg_eg = off_shell_e(&gamma_diagram, hmum, hmup);
            let vg_ez = off_shell_e(&z_diagram, hmum, hmup);
            let r_vg = ratio(vg_ez, vg_eg);
            let r_mg = mg_ratio(mg_ez, mg_eg);
            eprintln!(
                "\n{label}: e-line off-shell electron, Z/γ ratio  VG={:+.5}{:+.5}i  MG={:+.5}{:+.5}i",
                r_vg.re, r_vg.im, r_mg.re, r_mg.im
            );

            // Photon absorption is chirality-blind (γ couples L=R), so it pins the
            // rooting/adjoint/propagator/momentum machinery: VG's γ-path off-shell electron
            // must equal MadGraph's EXACTLY (the fermion chain carries the Feynman
            // propagator −i, in phase with ALOHA). The Z path, below, adds the chiral
            // physics.
            let kmax = (0..4)
                .max_by(|&a, &b| mg_eg[a].norm().total_cmp(&mg_eg[b].norm()))
                .unwrap();
            let scale = mg_eg[kmax].norm();
            for k in 0..4 {
                let diff = (vg_eg[k] - mg_eg[k]).norm();
                assert!(
                    diff < 1e-6 * scale,
                    "{label} γ-path off-shell e [{k}]: VG={:.4e} vs MG={:.4e}, diff={diff:.2e}",
                    vg_eg[k],
                    mg_eg[k]
                );
            }

            // Z path: identical machinery, only the chiral (FFV2/FFV4) vertex differs,
            // and the adjoint-corrected chiral projector must reproduce MadGraph's
            // off-shell electron to the same precision, component by component.
            let kz = (0..4)
                .max_by(|&a, &b| mg_ez[a].norm().total_cmp(&mg_ez[b].norm()))
                .unwrap();
            let zscale = mg_ez[kz].norm();
            for k in 0..4 {
                let diff = (vg_ez[k] - mg_ez[k]).norm();
                assert!(
                    diff < 1e-6 * zscale,
                    "{label} Z-path off-shell e [{k}]: VG={:.4e} vs MG={:.4e}, diff={diff:.2e}",
                    vg_ez[k],
                    mg_ez[k]
                );
            }
        }
    }

    /// Every process of the MG-validated suite evaluates end-to-end in the default
    /// suite (no MG reference data): each helicity amplitude is finite (per-flow
    /// JAMPs for multi-flow processes, since those root on `Op::Flows` rather than a
    /// scalar) and the helicity-summed |M|² is finite and positive. Catches
    /// compile-pipeline and evaluator panics/NaNs on the full op mix, including the
    /// 2→6 processes; value-level validation is `amplitude_oracle`. RAMBO kinematics
    /// are massless (unphysical for the massive-external processes) — irrelevant for
    /// a finiteness check.
    #[test]
    fn mg_suite_forward_eval_is_finite() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        use super::super::compile::MG_VALIDATED_PROCESSES;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massless;

        let model = sm_model(SMRestrict::Default);
        let evaluated = crate::ufo::EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0x0F0F_5EED);
        let sqrt_s = 500.0;
        for process in MG_VALIDATED_PROCESSES {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            assert!(!sets.is_empty(), "no diagrams for '{process}'");
            for set in &sets {
                let eval = AmplitudeEvaluator::compile(set, &model).unwrap();
                let amp = BoundAmplitude::<f64>::bind(&eval, &evaluated);
                let mut scratch = amp.scratch_space();
                let mut p = vec![
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                ];
                p.extend(rambo_massless(sqrt_s, eval.n_ext() - 2, &mut rng));
                for hel in eval.helicities() {
                    if eval.n_flows() == 1 {
                        let a = amp.eval_amplitude(&p, hel, &mut scratch);
                        assert!(
                            a.re.is_finite() && a.im.is_finite(),
                            "[{process}] non-finite amplitude at hel {hel:?}: {a:?}"
                        );
                    } else {
                        // `eval_amplitude` requires a scalar amplitude root; a
                        // multi-flow process roots on `Op::Flows` instead, so check
                        // each per-flow JAMP directly.
                        let jamps = amp.run_flows(&p, hel, &mut scratch);
                        for (i, j) in jamps.iter().enumerate() {
                            assert!(
                                j.re.is_finite() && j.im.is_finite(),
                                "[{process}] non-finite JAMP[{i}] at hel {hel:?}: {j:?}"
                            );
                        }
                    }
                }
                let m2 = amp.eval_m2(&p, &mut scratch);
                assert!(m2.is_finite() && m2 > 0.0, "[{process}] bad |M|²: {m2:?}");
            }
        }
    }

    /// A lane of [`eval_m2_lanes`] against scalar `eval_m2` at the same point, bit
    /// for bit: both run the same operation sequence on every target, their
    /// multiply-adds included ([`Real::mul_add_fast`]). A lane that took the wrong
    /// branch of a lane-divergent predicate fails this, which is what it pins.
    fn assert_lane_matches_scalar(scalar: f64, lane: f64, ctx: std::fmt::Arguments<'_>) {
        assert_eq!(
            scalar.to_bits(),
            lane.to_bits(),
            "{ctx}: scalar {scalar} vs lane {lane} not bit-identical"
        );
    }

    /// Each extracted lane of the SIMD-batched [`eval_m2_lanes`] is **bit-identical**
    /// to the scalar [`eval_m2`](BoundAmplitude::eval_m2) at the same point, for every process in the MG-validated suite, across three kinematically
    /// homogeneous batch regimes: partonic-CM z-beams, generic off-axis momenta, and
    /// threshold-adjacent (near-rest final-state) z-beams. Homogeneity keeps every
    /// data-dependent branch in the external-wavefunction builders lane-uniform (see
    /// the [`lanes`](super::lanes) contract), so the elementwise lane arithmetic
    /// reproduces the scalar float sequence with no reassociation. This pins the
    /// lane-uniformity claim: a mixed-branch batch would silently apply one branch to
    /// all lanes and break the assertion.
    #[test]
    fn eval_m2_lanes_match_scalar() {
        use rand::rngs::StdRng;
        use rand::{Rng, SeedableRng};

        use super::super::compile::MG_VALIDATED_PROCESSES;
        use super::eval_m2_lanes;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massless;

        // Two lanes suffice: `transpose_points`/`eval_m2_lanes` are generic over the
        // width, so N=2 exercises the full pack/eval/unpack path.
        // (`lanes4_lanes8_match_scalar` covers the wider widths on one small
        // process.)
        const N: usize = 2;

        let model = sm_model(SMRestrict::Default);
        let evaluated = crate::ufo::EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0x51D_1DE0);

        // One fully-random timelike, off-axis 4-momentum: E is strictly larger than
        // |p⃗| (so `pp = |p⃗|`), and a generic direction keeps every leg off the
        // z-axis. Physical on-shell-ness is irrelevant — the same momenta feed both
        // the scalar and lane paths — but the off-axis, timelike form drives the
        // "generic moving" branch of every wavefunction builder on all lanes.
        let random_mom = |rng: &mut StdRng| {
            let px = rng.random_range(-100.0..100.0);
            let py = rng.random_range(-100.0..100.0);
            let pz = rng.random_range(-100.0..100.0);
            let p3 = (px * px + py * py + pz * pz).sqrt();
            let e = p3 + rng.random_range(1.0..100.0);
            LorentzVector::new(e, px, py, pz)
        };

        for process in MG_VALIDATED_PROCESSES {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            assert!(!sets.is_empty(), "no diagrams for '{process}'");
            for set in &sets {
                let eval = AmplitudeEvaluator::compile(set, &model).unwrap();
                let n_ext = eval.n_ext();
                let amp = BoundAmplitude::<f64>::bind(&eval, &evaluated);
                let lane_amp = amp.broadcast_lanes::<N>();
                let mut scratch = amp.scratch_space();
                let mut lane_scratch = lane_amp.scratch_space();

                // z-beam partonic CM at √s, threshold-adjacent at a small √s (slow
                // finals), and fully generic off-axis momenta.
                let z_beam = |rng: &mut StdRng, sqrt_s: f64| {
                    let mut p = vec![
                        LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                        LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                    ];
                    p.extend(rambo_massless(sqrt_s, n_ext - 2, rng));
                    p
                };

                // One kinematic regime: a draw of a full external momentum set.
                type Regime<'a> = Box<dyn Fn(&mut StdRng) -> Vec<LorentzVector<f64>> + 'a>;
                let regimes: [Regime<'_>; 3] = [
                    Box::new(|rng: &mut StdRng| z_beam(rng, 500.0)),
                    Box::new(|rng: &mut StdRng| z_beam(rng, 12.0)),
                    Box::new(|rng: &mut StdRng| (0..n_ext).map(|_| random_mom(rng)).collect()),
                ];

                // The 2→6 arenas are heavy in debug; the smaller processes (which
                // include every external-wavefunction branch class — massless/massive
                // vectors, massive fermions) carry the off-axis and threshold regimes,
                // so the 8-leg processes only run the production z-beam regime.
                let n_regimes = if n_ext >= 8 { 1 } else { regimes.len() };
                for (r, make_point) in regimes.iter().enumerate().take(n_regimes) {
                    let batch: [Vec<LorentzVector<f64>>; N] =
                        std::array::from_fn(|_| make_point(&mut rng));
                    let point_refs: [&[LorentzVector<f64>]; N] =
                        std::array::from_fn(|k| batch[k].as_slice());

                    let scalar: [f64; N] =
                        std::array::from_fn(|k| amp.eval_m2(&batch[k], &mut scratch));
                    let lanes = eval_m2_lanes(&lane_amp, &point_refs, &mut lane_scratch);

                    for k in 0..N {
                        assert_lane_matches_scalar(
                            scalar[k],
                            lanes[k],
                            format_args!("[{process}] regime {r} lane {k}"),
                        );
                    }
                }
            }
        }
    }

    /// The lane pack/eval/unpack path matches scalar at the wider widths
    /// `N ∈ {4, 8}` too, on one light process — the width-4/8 counterpart to the
    /// full-suite N=2 gate above (which pins every process at N=2).
    #[test]
    fn lanes4_lanes8_match_scalar() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        use super::eval_m2_lanes;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massless;

        let model = sm_model(SMRestrict::Default);
        let evaluated = crate::ufo::EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0xC0FFEE_11);

        let pc = parse_proc_card("generate e+ e- > mu+ mu- a", &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let n_ext = eval.n_ext();
        let amp = BoundAmplitude::<f64>::bind(&eval, &evaluated);

        let point = |rng: &mut StdRng| {
            let mut p = vec![
                LorentzVector::new(250.0, 0.0, 0.0, 250.0),
                LorentzVector::new(250.0, 0.0, 0.0, -250.0),
            ];
            p.extend(rambo_massless(500.0, n_ext - 2, rng));
            p
        };

        fn check<const M: usize>(
            amp: &BoundAmplitude<'_, f64>,
            batch: &[Vec<LorentzVector<f64>>; M],
        ) where
            Lanes<M>: SupportedLanes<M>,
            LaneField<M>: Real,
        {
            let lane_amp = amp.broadcast_lanes::<M>();
            let mut lscratch = lane_amp.scratch_space();
            let mut sscratch = amp.scratch_space();
            let refs: [&[LorentzVector<f64>]; M] = std::array::from_fn(|k| batch[k].as_slice());
            let lanes = eval_m2_lanes(&lane_amp, &refs, &mut lscratch);
            for k in 0..M {
                let scalar = amp.eval_m2(&batch[k], &mut sscratch);
                assert_lane_matches_scalar(scalar, lanes[k], format_args!("N={M} lane {k}"));
            }
        }

        let batch4: [Vec<LorentzVector<f64>>; 4] = std::array::from_fn(|_| point(&mut rng));
        check::<4>(&amp, &batch4);
        let batch8: [Vec<LorentzVector<f64>>; 8] = std::array::from_fn(|_| point(&mut rng));
        check::<8>(&amp, &batch8);
    }

    /// The helicity-expanded `eval_m2` equals the per-combination sum through the
    /// unexpanded program, **bit-for-bit**: the expansion copies each node's arithmetic
    /// verbatim (same kernels, same operand order), so every combination's amplitude —
    /// and the identically-ordered CF-weighted sum over combinations — is the same
    /// float. Covers single-flow (colorless + massive-external) and multi-flow
    /// (NCOLOR=2 and NCOLOR=6) processes.
    #[test]
    fn expanded_eval_m2_matches_per_helicity_sum() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massless;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0x5A5A_11A5);
        let sqrt_s = 400.0;

        for process in [
            "e+ e- > mu+ mu-",
            "e+ e- > w+ w-",
            "e+ e- > ta+ ta- h",
            "u u~ > u u~",
            "g g > g g",
        ] {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            for set in &sets {
                let eval = AmplitudeEvaluator::compile(set, &model).unwrap();
                let amp = BoundAmplitude::<f64>::bind(&eval, &evaluated);
                let mut scratch = amp.scratch_space();

                let mut p = vec![
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                ];
                p.extend(rambo_massless(sqrt_s, eval.n_ext() - 2, &mut rng));

                let expanded = amp.eval_m2(&p, &mut scratch);

                // The same sum through the unexpanded program, one combination at a
                // time, replicating eval_m2's accumulation order exactly.
                let n = eval.n_flows();
                let reference = if n == 1 {
                    let mut hel_sum = 0.0f64;
                    for hel in eval.helicities() {
                        let m = amp.eval_amplitude(&p, hel, &mut scratch);
                        hel_sum += m.norm_sqr();
                    }
                    hel_sum * amp.cf[0]
                } else {
                    let mut total = 0.0f64;
                    for hel in eval.helicities() {
                        let jamps = amp.run_flows(&p, hel, &mut scratch);
                        for i in 0..n {
                            let mut ztemp = C::new(0.0, 0.0);
                            for (j, jamp_j) in jamps.iter().enumerate() {
                                ztemp += jamp_j.scale(amp.cf[j * n + i]);
                            }
                            total += (ztemp * jamps[i].conj()).re;
                        }
                    }
                    total
                };

                assert_eq!(
                    expanded, reference,
                    "[{process}] expanded eval_m2 diverged from the per-helicity sum"
                );
            }
        }
    }

    /// `eval_jamp2` accumulates the diagonal of the *same* JAMP slots `eval_m2`
    /// contracts.
    ///
    /// The two are different numbers — the color-flow basis is not orthogonal, so
    /// `Σᵢ JAMP2(i)` is not |M|² and asserting that would be wrong. What does hold
    /// is the pair of relations against one shared per-`(combination, flow)` JAMP
    /// dump read off the helicity-expanded root:
    ///
    /// - `Σ_hel Σᵢⱼ CF_{ij} JAMPᵢ* JAMPⱼ` reproduces `eval_m2` bit-for-bit, which
    ///   pins the dump to the slots `eval_m2` reads;
    /// - `Σ_hel |JAMPᵢ|²` reproduces `eval_jamp2` bit-for-bit, which pins the
    ///   accumulator to the same slots.
    ///
    /// A wrong slot (or a flow-index transpose) in either breaks one of the two.
    /// The test also asserts the diagonal sum and |M|² *differ* on the
    /// non-orthogonal processes, so a future "simplification" that quietly makes
    /// `eval_jamp2` return the contraction cannot pass.
    #[test]
    fn eval_jamp2_is_the_diagonal_of_the_slots_eval_m2_contracts() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massless;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0x1EA7_7A22);
        let sqrt_s = 500.0;

        for process in [
            "e+ e- > mu+ mu-",
            "u u~ > e+ e- g",
            "u u~ > u u~",
            "g g > g g",
        ] {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            for set in &sets {
                let eval = AmplitudeEvaluator::compile(set, &model).unwrap();
                let amp = BoundAmplitude::<f64>::bind(&eval, &evaluated);
                let mut scratch = amp.scratch_space();
                let n = eval.n_flows();

                let mut p = vec![
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                ];
                p.extend(rambo_massless(sqrt_s, eval.n_ext() - 2, &mut rng));

                let m2 = amp.eval_m2(&p, &mut scratch);
                let mut jamp2 = vec![0.0f64; n];
                amp.eval_jamp2(&p, &mut scratch, &mut jamp2);
                let jamps = amp.hel_jamps(&p, &mut scratch);

                // The CF contraction of the dumped JAMPs, in eval_m2's order.
                let contracted = if n == 1 {
                    jamps.iter().map(|j| j[0].norm_sqr()).sum::<f64>() * amp.cf[0]
                } else {
                    let mut total = 0.0f64;
                    for combo in &jamps {
                        for i in 0..n {
                            let mut ztemp = C::new(0.0, 0.0);
                            for (j, jamp_j) in combo.iter().enumerate() {
                                ztemp += jamp_j.scale(amp.cf[j * n + i]);
                            }
                            total += (ztemp * combo[i].conj()).re;
                        }
                    }
                    total
                };
                assert_eq!(
                    contracted, m2,
                    "[{process}] CF contraction of the dumped JAMPs is not eval_m2"
                );

                let mut diagonal = vec![0.0f64; n];
                for combo in &jamps {
                    for (acc, j) in diagonal.iter_mut().zip(combo) {
                        *acc += j.norm_sqr();
                    }
                }
                assert_eq!(
                    diagonal, jamp2,
                    "[{process}] eval_jamp2 is not the diagonal of those JAMPs"
                );

                assert!(
                    jamp2.iter().all(|w| w.is_finite() && *w >= 0.0),
                    "[{process}] JAMP2 weights must be finite and nonnegative"
                );
                assert!(
                    jamp2.iter().sum::<f64>() > 0.0,
                    "[{process}] JAMP2 weights carry no probability"
                );

                // Off-diagonal CF entries make the diagonal sum a genuinely
                // different number from |M|²; only the trivial NCOLOR=1 basis is
                // orthogonal (and there the constant CF(1,1) still separates them
                // unless it is 1).
                if n > 1 {
                    let sum = jamp2.iter().sum::<f64>();
                    assert!(
                        (sum - m2).abs() > 1e-6 * m2.abs(),
                        "[{process}] Σ JAMP2 coincides with |M|²; the diagonal is \
                         being confused with the contraction"
                    );
                }
            }
        }
    }

    /// Diagnostic (`--ignored --nocapture`): per-combination relative contribution
    /// spectrum, to see the gap between contributing combinations and the
    /// floating-point residues of identically-zero ones.
    #[test]
    #[ignore = "diagnostic table; run with --nocapture"]
    fn helicity_contribution_spectrum() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massive;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0x5BEC7);
        let sqrt_s = 500.0;

        for process in [
            "g g > g g",
            "g g > t t~",
            "e+ e- > w+ w-",
            "e+ e- > z h",
            "e+ e- > mu+ mu- ta+ ta- QCD=0",
        ] {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            let amp = BoundAmplitude::<f64>::bind(&eval, &evaluated);
            let mut scratch = amp.scratch_space();
            let m_out: Vec<f64> = eval.external_particles()[eval.n_in()..]
                .iter()
                .map(|&pid| evaluated.mass(pid))
                .collect();
            let mut p = vec![
                LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
            ];
            p.extend(rambo_massive(sqrt_s, &m_out, &mut rng));

            let n = eval.n_flows();
            let mut ts: Vec<f64> = Vec::new();
            for hel in eval.helicities() {
                let t = if n == 1 {
                    amp.eval_amplitude(&p, hel, &mut scratch).norm_sqr() * amp.cf[0]
                } else {
                    let jamps = amp.run_flows(&p, hel, &mut scratch);
                    let mut total = 0.0f64;
                    for i in 0..n {
                        let mut ztemp = C::new(0.0, 0.0);
                        for (j, jamp_j) in jamps.iter().enumerate() {
                            ztemp += jamp_j.scale(amp.cf[j * n + i]);
                        }
                        total += (ztemp * jamps[i].conj()).re;
                    }
                    total
                };
                ts.push(t);
            }
            let ans: f64 = ts.iter().sum();
            let mut rel: Vec<f64> = ts.iter().map(|t| t / ans).collect();
            rel.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let shown: Vec<String> = rel.iter().map(|r| format!("{r:.2e}")).collect();
            println!("{process}: ncomb={} rel spectrum = {shown:?}", rel.len());

            // z-boosted variant of the same point
            let boosted: Vec<LorentzVector<f64>> =
                p.iter().map(|q| q.boost([0.0, 0.0, 0.43])).collect();
            let mut ts2: Vec<f64> = Vec::new();
            for hel in eval.helicities() {
                let t = if n == 1 {
                    amp.eval_amplitude(&boosted, hel, &mut scratch).norm_sqr() * amp.cf[0]
                } else {
                    let jamps = amp.run_flows(&boosted, hel, &mut scratch);
                    let mut total = 0.0f64;
                    for i in 0..n {
                        let mut ztemp = C::new(0.0, 0.0);
                        for (j, jamp_j) in jamps.iter().enumerate() {
                            ztemp += jamp_j.scale(amp.cf[j * n + i]);
                        }
                        total += (ztemp * jamps[i].conj()).re;
                    }
                    total
                };
                ts2.push(t);
            }
            let ans2: f64 = ts2.iter().sum();
            let mut rel2: Vec<f64> = ts2.iter().map(|t| t / ans2).collect();
            rel2.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let shown2: Vec<String> = rel2.iter().map(|r| format!("{r:.2e}")).collect();
            println!("  z-boosted: {shown2:?}");
        }
    }

    /// `prune_zero_helicities` keeps exactly the combination counts MadGraph's own
    /// helicity filter bakes into its helicity-recycled sources (the `NCOMB` of each
    /// process's generated `matrix1_optim.f`), and the pruned `eval_m2` equals the
    /// unpruned one **bit-for-bit** on fresh phase-space points — every dropped
    /// combination contributed exactly `+0.0` to the helicity sum.
    #[test]
    fn prune_zero_helicities_matches_madgraph_filter_bitwise() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massive;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0xF117E5);
        let sqrt_s = 500.0;

        // (process, combinations, survivors): survivor counts pinned against
        // MadGraph's generated helicity-recycled sources.
        for (process, n_all, n_good) in [
            ("e+ e- > mu+ mu-", 16, 4),
            ("u u~ > mu+ mu-", 16, 4),
            ("e+ e- > e+ e-", 16, 6),
            ("e+ e- > mu+ mu- a", 32, 8),
            ("e+ e- > t t~", 16, 8),
            ("e+ e- > w+ w-", 36, 16),
            ("e+ e- > z h", 12, 6),
            ("e+ e- > ta+ ta- h", 16, 8),
            ("e+ e- > mu+ mu- ta+ ta- QCD=0", 64, 16),
            ("u u~ > c c~ e+ e- mu+ mu- QCD=0", 256, 16),
            ("b b~ > c c~ e+ e- mu+ mu- QCD=0", 256, 32),
            ("u u~ > u u~", 16, 6),
            ("g g > t t~", 16, 12),
            ("g g > g g", 16, 6),
        ] {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            let eval_full = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            let mut eval_pruned = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            assert_eq!(eval_full.helicities().len(), n_all, "[{process}] combos");

            let dropped = eval_pruned.prune_zero_helicities(&evaluated);
            assert_eq!(
                eval_pruned.helicities().len(),
                n_good,
                "[{process}] survivors (dropped {dropped})"
            );
            assert_eq!(dropped, n_all - n_good, "[{process}] dropped");

            let full = BoundAmplitude::<f64>::bind(&eval_full, &evaluated);
            let pruned = BoundAmplitude::<f64>::bind(&eval_pruned, &evaluated);
            let mut scratch_full = full.scratch_space();
            let mut scratch_pruned = pruned.scratch_space();
            let m_out: Vec<f64> = eval_full.external_particles()[eval_full.n_in()..]
                .iter()
                .map(|&pid| evaluated.mass(pid))
                .collect();
            for _ in 0..8 {
                let mut p = vec![
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                ];
                p.extend(rambo_massive(sqrt_s, &m_out, &mut rng));
                let a = full.eval_m2(&p, &mut scratch_full);
                let b = pruned.eval_m2(&p, &mut scratch_pruned);
                assert_eq!(
                    a.to_bits(),
                    b.to_bits(),
                    "[{process}] pruned eval_m2 diverged: {a:e} vs {b:e}"
                );
            }
        }
    }

    /// Every 2→3 QCD process with a quark line reaches at least one propagator through
    /// two different vertex orderings, which accumulate that propagator's routed
    /// momentum in two different summation orders: a transverse component that cancels
    /// arrives as `0.0` down one and as a rounding residue down the other. The
    /// all-gluon process has no such pair. All four must compile and prune, and the
    /// pruned evaluator must stay bit-for-bit with the unpruned one.
    #[test]
    fn prune_zero_helicities_handles_reordered_momentum_sums() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massless;
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0x2_70C_3);
        let sqrt_s = 500.0;

        for process in ["u u~ > g g g", "g g > g u u~", "g u > g g u", "g g > g g g"] {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            let eval_full = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            let mut eval_pruned = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            eval_pruned.prune_zero_helicities(&evaluated);

            let full = BoundAmplitude::<f64>::bind(&eval_full, &evaluated);
            let pruned = BoundAmplitude::<f64>::bind(&eval_pruned, &evaluated);
            let mut scratch_full = full.scratch_space();
            let mut scratch_pruned = pruned.scratch_space();
            for _ in 0..4 {
                let mut p = vec![
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                ];
                p.extend(rambo_massless(sqrt_s, 3, &mut rng));
                let a = full.eval_m2(&p, &mut scratch_full);
                let b = pruned.eval_m2(&p, &mut scratch_pruned);
                assert!(a > 0.0, "[{process}] |M|^2 must be positive: {a:e}");
                assert_eq!(
                    a.to_bits(),
                    b.to_bits(),
                    "[{process}] pruned eval_m2 diverged: {a:e} vs {b:e}"
                );
            }
        }
    }

    /// A pruned evaluator's `eval_m2` requires partonic-CM momenta with beams along
    /// ±z (`prune_zero_helicities` docs): `g g > t t~` drops same-helicity-gluon /
    /// opposite-helicity-top combinations that vanish by J_z conservation about the
    /// beam axis only in that frame. Feeding it a z-boosted point (physically valid
    /// kinematics, just the wrong frame for a pruned evaluator) must be caught
    /// rather than silently under-counting the sum. Without the frame guard in
    /// `eval_m2` this call would return a low-by-~3e-3 result instead of panicking.
    #[test]
    #[cfg(any(debug_assertions, feature = "extended-validation"))]
    #[should_panic(expected = "partonic-CM kinematics")]
    fn eval_m2_pruned_rejects_boosted_frame() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::phasespace::rambo_massive;
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0xB005_1E5);
        let sqrt_s = 500.0;

        let pc = parse_proc_card("generate g g > t t~", &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        let mut eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let dropped = eval.prune_zero_helicities(&evaluated);
        assert!(
            dropped > 0,
            "expected g g > t t~ to prune some combinations"
        );
        assert!(eval.is_pruned());

        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
        let mut scratch = bound.scratch_space();
        let m_out: Vec<f64> = eval.external_particles()[eval.n_in()..]
            .iter()
            .map(|&pid| evaluated.mass(pid))
            .collect();
        let mut p = vec![
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
        ];
        p.extend(rambo_massive(sqrt_s, &m_out, &mut rng));

        // Boost the whole event along the beam axis: still on-shell, momentum-
        // conserving kinematics, but no longer the partonic-CM frame the pruning
        // survey assumed.
        let boosted: Vec<LorentzVector<f64>> =
            p.iter().map(|q| q.boost([0.0, 0.0, 0.43])).collect();
        bound.eval_m2(&boosted, &mut scratch);
    }

    /// The one-shot compiled-DAG validation still catches a broken momentum route after
    /// being lifted off the per-node hot loop: corrupting a momentum-pool entry so a
    /// node's routed momentum no longer matches the analysis's directly-resolved
    /// combination must make the check panic. Pins that the pool-index-consistency leg is
    /// live, not silently dropped when the check moved out of the forward scan. Compiled
    /// only where the cross-check itself is (debug / extended-validation).
    #[test]
    #[cfg(any(debug_assertions, feature = "extended-validation"))]
    #[should_panic(expected = "disagrees with slot momentum")]
    fn one_shot_validation_catches_corrupted_momentum_route() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let sqrt_s = 500.0;

        let pc = parse_proc_card("generate e+ e- > mu+ mu-", &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
        let mut scratch = bound.scratch_space();

        let p = vec![
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
            LorentzVector::new(sqrt_s / 2.0, sqrt_s / 2.0, 0.0, 0.0),
            LorentzVector::new(sqrt_s / 2.0, -sqrt_s / 2.0, 0.0, 0.0),
        ];

        let folded = eval.folded_hel();
        // A clean pass validates and latches the flag.
        resolve_moms(folded, &p, &mut scratch);
        let env = bound.eval_env(folded, &p, &[], None);
        fill_arenas(folded, &env, &mut scratch);
        assert!(
            scratch.validated,
            "clean pass should latch the validation flag"
        );

        // Break every non-trivial routed momentum (index 0 is the zero-momentum slot),
        // then force a re-validation: at least one momentum-carrying node now disagrees
        // with its analysis-predicted combination.
        let bogus = LorentzVector::new(1.0, 2.0, 3.0, 4.0);
        for m in scratch.moms.iter_mut().skip(1) {
            *m = *m + bogus;
        }
        scratch.validated = false;
        validate_arenas(folded, &env, &mut scratch);
    }

    /// The tensor-tensor contact's currents route the momentum the static analysis
    /// predicts, on both fermion flows.
    ///
    /// [`cross_check_node`] compares each node's kernel-produced momentum against the
    /// combination [`NodeAnalysis`](super::super::analysis::NodeAnalysis) derives from
    /// the compiled DAG, and it is the analysis's copy — not the kernel's — that the
    /// typed instruction stream feeds to a propagator. So the element's own routing
    /// (`p_bra − p_ket` out of the cut line, then subtracted by a continuing ket and
    /// added by a continuing bra) is checked only where the generic slot pass runs, and
    /// only where those currents exist: a four-fermion contact sitting on an internal
    /// fermion line, rooted at one of its own fermion legs.
    #[test]
    fn tensor_contact_currents_route_the_analysed_momentum() {
        use crate::diagrams::diagram::VtxIdx;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::helas::eval::root_diagram::{
            clear_root_override, compile_single_diagram, set_root_override,
        };
        use crate::phasespace::rambo_massless;
        use rand::SeedableRng;

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let model = crate::ufo::UFOModel::load(
            &root.join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO"),
            Some(&root.join("../validation/madgraph/cards/smeft/restrict_vg_cleQt3.dat")),
        )
        .expect("load SMEFTsim under the tensor four-fermion card");
        let card: ParamCard = std::fs::read_to_string(
            root.join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO/param_card_massless.dat"),
        )
        .expect("the vendored param card")
        .parse()
        .expect("parse the vendored param card");
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();

        let opts = ParsingOptions::default();
        let pc = parse_proc_card("generate ta+ ta- > t t~ a NP<=1", &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();

        let sqrt_s = 500.0;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x7e_c0_de);
        let mut momenta = vec![
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
            LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
        ];
        momenta.extend(rambo_massless(sqrt_s, 3, &mut rng));
        let helicities = [1, -1, 1, -1, 1];

        let mut checked = 0usize;
        for set in &sets {
            for diagram in &set.diagrams {
                let four_fermion = diagram.vertices.iter().any(|v| {
                    model
                        .vertex_def(v.interaction)
                        .particles
                        .iter()
                        .filter(|&&p| model.particle(p).spin == 2)
                        .count()
                        == 4
                });
                if !four_fermion || diagram.vertices.len() < 2 {
                    continue;
                }
                let chain = vec![0u8; diagram.vertices.len()];
                for r in 0..diagram.vertices.len() {
                    set_root_override(Box::new(move |_| VtxIdx(r)));
                    let compiled = compile_single_diagram(diagram, &model, &chain).unwrap();
                    clear_root_override();
                    // The assertions are inside `cross_check_node`, which every node of
                    // the generic pass goes through.
                    let slot = eval_single_diagram_slot::<f64>(
                        &compiled,
                        &momenta,
                        &helicities,
                        &evaluated,
                    );
                    assert!(
                        matches!(slot, WaveformSlot::Scalar(_)),
                        "amplitude root is not a scalar: {slot:?}"
                    );
                    checked += 1;
                }
            }
        }
        assert!(
            checked >= 8,
            "only {checked} rootings of a tensor contact on an internal line were run"
        );
    }
}

#[cfg(test)]
mod hel_expand_stats {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::ufo::sm::{sm_model, SMRestrict};

    const PROCESSES: [&str; 4] = [
        "e+ e- > mu+ mu-",
        "g g > g g",
        "e+ e- > mu+ mu- ta+ ta- QCD=0",
        "u u~ > c c~ e+ e- mu+ mu- QCD=0",
    ];

    fn compiled(process: &str) -> AmplitudeEvaluator {
        let model = sm_model(SMRestrict::Default);
        let pc =
            parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        AmplitudeEvaluator::compile(&sets[0], &model).unwrap()
    }

    /// Hash-consing shares something on every process: the helicity-expanded arena is
    /// strictly smaller than combinations × base nodes (`--nocapture` prints the sizes).
    #[test]
    fn expansion_shares_nodes() {
        for process in PROCESSES {
            let eval = compiled(process);
            let base = eval.folded();
            let n_combos = eval.helicities().len();
            let t0 = std::time::Instant::now();
            let hel = eval.folded_hel();
            let dt = t0.elapsed();
            println!(
                "{process}: combos={n_combos} base_nodes={} expanded_nodes={} (naive {}), \
                 base_arenas={:?} hel_arenas={:?}, expand_time={dt:?}",
                base.ast.len(),
                hel.ast.len(),
                base.ast.len() * n_combos,
                base.program().arena_sizes,
                hel.program().arena_sizes,
            );
            assert!(
                hel.ast.len() < n_combos * base.ast.len(),
                "[{process}] the expansion shares no node"
            );
        }
    }

    /// The liveness allocator keeps the arenas well below one slot per node.
    #[test]
    #[ignore = "fails on three of the four processes: the read-out scalars are pinned \
                live, and they dominate the scalar arena"]
    fn expansion_bounds_arenas() {
        for process in PROCESSES {
            let eval = compiled(process);
            let hel = eval.folded_hel();
            let peak: u32 = hel.program().arena_sizes.iter().sum();
            assert!(
                (peak as usize) < hel.ast.len() / 2,
                "[{process}] liveness allocation degenerated: peak {peak} live slots \
                 for {} nodes",
                hel.ast.len()
            );
        }
    }
}

/// The arena reuse: a second read-out of one point, at the same amplitude and the same
/// constant pools, must skip the forward pass and still answer to the last bit.
#[cfg(test)]
mod arena_reuse {
    use super::super::compile::{AmplitudeEvaluator, MG_VALIDATED_PROCESSES};
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::helas::eval::rescale::ScaleAwareAmplitude;
    use crate::phasespace::rambo_massless;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::EvaluatedModel;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn compiled(process: &str) -> (Vec<AmplitudeEvaluator>, EvaluatedModel) {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        let evals = sets
            .iter()
            .map(|s| {
                let mut e = AmplitudeEvaluator::compile(s, &model).unwrap();
                e.prune_zero_helicities(&evaluated);
                e
            })
            .collect();
        (evals, evaluated)
    }

    fn points(n_ext: usize, n: usize, seed: u64) -> Vec<Vec<LorentzVector<f64>>> {
        let mut rng = StdRng::seed_from_u64(seed);
        let sqrt_s = 500.0;
        (0..n)
            .map(|_| {
                let mut p = vec![
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                ];
                p.extend(rambo_massless(sqrt_s, n_ext - 2, &mut rng));
                p
            })
            .collect()
    }

    /// Every entry point that reads the helicity-expanded arenas returns exactly what a
    /// workspace that had never seen the point returns — and the repeats run no second
    /// forward pass, so the equality is evidence about reuse and not about determinism.
    #[test]
    fn reused_arenas_answer_bit_for_bit() {
        for process in MG_VALIDATED_PROCESSES {
            let (evals, evaluated) = compiled(process);
            for eval in &evals {
                let amp = BoundAmplitude::<f64>::bind(eval, &evaluated);
                let n_conf = eval.n_configs();
                let n_flow = eval.n_flows();
                let n_hel = eval.helicities().len();
                for p in points(eval.n_ext(), 3, 0x5EED_1) {
                    // Reference: one fresh workspace per quantity, so nothing is reused.
                    let m2_ref = amp.eval_m2(&p, &mut amp.scratch_space());
                    let mut amp2_ref = vec![0.0; n_conf];
                    amp.eval_amp2(&p, &mut amp.scratch_space(), &mut amp2_ref);
                    let mut jamp2_ref = vec![0.0; n_flow];
                    amp.eval_jamp2(&p, &mut amp.scratch_space(), &mut jamp2_ref);
                    let mut hel_ref = vec![0.0; n_hel];
                    amp.eval_hel_m2(&p, &mut amp.scratch_space(), &mut hel_ref);
                    assert!(
                        m2_ref.is_finite() && m2_ref != 0.0,
                        "{process}: reference |M|² is not a live number"
                    );

                    // One workspace through the whole event sequence: the draw's AMP2,
                    // the matrix element, then the three event diagonals.
                    let mut sc = amp.scratch_space();
                    let mut amp2 = vec![0.0; n_conf];
                    amp.eval_amp2(&p, &mut sc, &mut amp2);
                    let after_first = sc.fills();
                    assert_eq!(after_first, 1, "{process}: the first read-out must fill");
                    let m2 = amp.eval_m2(&p, &mut sc);
                    let mut hel = vec![0.0; n_hel];
                    amp.eval_hel_m2(&p, &mut sc, &mut hel);
                    let mut jamp2 = vec![0.0; n_flow];
                    amp.eval_jamp2(&p, &mut sc, &mut jamp2);
                    assert_eq!(
                        sc.fills(),
                        after_first,
                        "{process}: a read-out of the point already in the arenas ran a \
                         second forward pass — the reuse test would be vacuous"
                    );

                    assert_eq!(m2.to_bits(), m2_ref.to_bits(), "{process}: |M|² moved");
                    for (i, (a, b)) in amp2.iter().zip(&amp2_ref).enumerate() {
                        assert_eq!(a.to_bits(), b.to_bits(), "{process}: AMP2[{i}] moved");
                    }
                    for (i, (a, b)) in jamp2.iter().zip(&jamp2_ref).enumerate() {
                        assert_eq!(a.to_bits(), b.to_bits(), "{process}: JAMP2[{i}] moved");
                    }
                    for (i, (a, b)) in hel.iter().zip(&hel_ref).enumerate() {
                        assert_eq!(a.to_bits(), b.to_bits(), "{process}: |M_c|²[{i}] moved");
                    }
                }
            }
        }
    }

    /// `AMP2` read along each row's configuration ends is, bit for bit, the sum
    /// taken configuration by configuration over each one's slice of the row,
    /// zeroed accumulator and coherent sum included: the two run the same
    /// additions in the same order, which a regrouping of a configuration's
    /// amplitudes, or a sum closed at the wrong position, would not.
    #[test]
    fn amp2_along_the_row_matches_the_sum_per_configuration() {
        let mut multi = false;
        for process in MG_VALIDATED_PROCESSES {
            let (evals, evaluated) = compiled(process);
            for eval in &evals {
                let amp = BoundAmplitude::<f64>::bind(eval, &evaluated);
                let spans = eval.config_amp_counts();
                multi |= spans.iter().any(|&s| s > 1);
                let program = eval.folded_hel().program();
                let n = program.n_amps as usize;
                assert_eq!(spans.iter().sum::<usize>(), n, "{process}: row width");
                for p in points(eval.n_ext(), 3, 0x5EED_A2) {
                    let mut sc = amp.scratch_space();
                    let mut amp2 = vec![0.0; eval.n_configs()];
                    amp.eval_amp2(&p, &mut sc, &mut amp2);
                    let mut want = vec![0.0_f64; eval.n_configs()];
                    let rows = program.amp_locs.chunks_exact(n);
                    for (row, weights) in rows.zip(program.amp_weights.chunks_exact(n)) {
                        let mut at = 0;
                        for (acc, &span) in want.iter_mut().zip(spans) {
                            let mut coherent = C::new(0.0, 0.0);
                            for k in at..at + span {
                                let a = sc.scalars[row[k] as usize];
                                coherent += amp.weighted(weights[k], a);
                            }
                            *acc += coherent.norm_sqr();
                            at += span;
                        }
                    }
                    assert!(amp2.iter().any(|&a| a > 0.0), "{process}: AMP2 vanished");
                    for (i, (a, b)) in amp2.iter().zip(&want).enumerate() {
                        assert_eq!(a.to_bits(), b.to_bits(), "{process}: AMP2[{i}]");
                    }
                }
            }
        }
        assert!(
            multi,
            "no process has a configuration of several amplitudes"
        );
    }

    /// The three things that must retire a fill: a different point, a rewritten pool,
    /// and a different amplitude instance sharing the workspace.
    #[test]
    fn a_stale_fill_is_never_reused() {
        let (evals, evaluated) = compiled("g u > e+ e- u QCD=2 QED=2");
        let eval = &evals[0];
        let pts = points(eval.n_ext(), 2, 0x5EED_2);

        // A different point.
        let amp = BoundAmplitude::<f64>::bind(eval, &evaluated);
        let mut sc = amp.scratch_space();
        let a = amp.eval_m2(&pts[0], &mut sc);
        let fills = sc.fills();
        let b = amp.eval_m2(&pts[1], &mut sc);
        assert_eq!(sc.fills(), fills + 1, "a new point must refill");
        assert_ne!(a.to_bits(), b.to_bits(), "the two probe points coincide");
        assert_eq!(
            b.to_bits(),
            amp.eval_m2(&pts[1], &mut amp.scratch_space()).to_bits()
        );

        // A rewritten pool: `set_alpha_s` moves the couplings, so the arenas must be
        // refilled even though the point is the same.
        let mut running = ScaleAwareAmplitude::<f64>::new(eval, &evaluated);
        assert!(
            running.depends_on_alpha_s(),
            "the probe process must carry a strong coupling for this to test anything"
        );
        let alpha_ref = running.alpha_s_ref();
        let mut sc = running.scratch_space();
        let mut amp2 = vec![0.0; eval.n_configs()];
        running.amplitude().eval_amp2(&pts[0], &mut sc, &mut amp2);
        let fills = sc.fills();
        running.set_alpha_s(alpha_ref * 1.7);
        let moved = running.eval_m2(&pts[0], &mut sc);
        assert_eq!(sc.fills(), fills + 1, "a pool rewrite must refill");
        let mut fresh = ScaleAwareAmplitude::<f64>::new(eval, &evaluated);
        fresh.set_alpha_s(alpha_ref * 1.7);
        let want = fresh.eval_m2(&pts[0], &mut fresh.scratch_space());
        assert_eq!(
            moved.to_bits(),
            want.to_bits(),
            "|M|² at the moved coupling"
        );
        // Anti-vacuity: the coupling move is visible at all.
        let mut at_ref = ScaleAwareAmplitude::<f64>::new(eval, &evaluated);
        assert_ne!(
            moved.to_bits(),
            at_ref
                .eval_m2(&pts[0], &mut at_ref.scratch_space())
                .to_bits()
        );
        at_ref.set_alpha_s(alpha_ref);

        // A second amplitude instance: a clone carries its own token, so a workspace
        // stamped by one is not read by the other.
        let one = BoundAmplitude::<f64>::bind(eval, &evaluated);
        let two = one.clone();
        assert_ne!(one.fill_token(), two.fill_token());
        let mut sc = one.scratch_space();
        one.eval_m2(&pts[0], &mut sc);
        let fills = sc.fills();
        two.eval_m2(&pts[0], &mut sc);
        assert_eq!(sc.fills(), fills + 1, "another instance must refill");
    }

    /// The workspace carrying the fill is per thread, so threads running the same
    /// amplitude at *different* couplings cannot read each other's arenas. Each thread
    /// reproduces the single-threaded answer for its own coupling.
    #[test]
    fn fills_do_not_cross_threads() {
        let (evals, evaluated) = compiled("g u > e+ e- u QCD=2 QED=2");
        let eval = &evals[0];
        let pts = points(eval.n_ext(), 4, 0x5EED_3);
        let base = ScaleAwareAmplitude::<f64>::new(eval, &evaluated);
        let alpha_ref = base.alpha_s_ref();
        let scales = [0.6, 0.9, 1.3, 2.1];

        // Single-threaded truth, one independent amplitude and workspace per scale.
        let want: Vec<Vec<f64>> = scales
            .iter()
            .map(|f| {
                let mut a = ScaleAwareAmplitude::<f64>::new(eval, &evaluated);
                a.set_alpha_s(alpha_ref * f);
                let mut s = a.scratch_space();
                pts.iter().map(|p| a.eval_m2(p, &mut s)).collect()
            })
            .collect();
        assert!(
            want[0]
                .iter()
                .zip(&want[1])
                .all(|(a, b)| a.to_bits() != b.to_bits()),
            "the probe scales must give different |M|², or the test sees nothing"
        );

        let got: Vec<Vec<f64>> = std::thread::scope(|s| {
            let handles: Vec<_> = scales
                .iter()
                .map(|f| {
                    let base = &base;
                    let pts = &pts;
                    s.spawn(move || {
                        let mut mine = base.fork();
                        mine.set_alpha_s(alpha_ref * f);
                        let mut sc = mine.scratch_space();
                        let mut amp2 = vec![0.0; mine.amplitude().evaluator().n_configs()];
                        pts.iter()
                            .map(|p| {
                                // The production sequence: AMP2 first, matrix element
                                // second, on the same momenta.
                                mine.amplitude().eval_amp2(p, &mut sc, &mut amp2);
                                mine.eval_m2(p, &mut sc)
                            })
                            .collect::<Vec<f64>>()
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });

        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            for (j, (a, b)) in g.iter().zip(w).enumerate() {
                assert_eq!(
                    a.to_bits(),
                    b.to_bits(),
                    "thread {i} point {j}: |M|² differs from the single-threaded value"
                );
            }
        }
    }
}

//! Per-diagram phase-space channel: a recursive 2-body-decomposition of the
//! `n`-body final state read off a [`Diagram`]'s propagator chain.
//!
//! A tree Feynman diagram organises its final state into a nested set of
//! subsystems. Each timelike (s-channel) internal line bounds one subsystem — the
//! final-state legs on the beam-free side of the cut it makes — and those
//! subsystems form a laminar family, i.e. a tree. Reading that subsystem off the
//! stored momentum takes care: feyngraph's momentum routing eliminates the
//! highest-indexed external, so the beam-free side is the complementary final
//! state whenever the stored coefficients happen to carry both beams (see
//! [`subsystem_mask`]). [`DiagramChannel`] turns that tree into a chain of 2-body decays: the
//! total system `(√ŝ, 0, 0, 0)` splits into two daughters, each daughter with a
//! fixed mass (a single outgoing particle) or a sampled invariant mass (a
//! composite subsystem), and each composite daughter recurses.
//!
//! A timelike (s-channel) invariant whose subsystem carries a finite-width pole is
//! drawn through the Breit–Wigner tan-substitution `s = m² + mΓ·tan θ`, so the
//! sampling density concentrates on the resonance as `1/((s−m²)²+(mΓ)²)`. A
//! *zero-width* pole at or below the kinematic floor — the massless `γ*` of a
//! lepton-pair subsystem, above all — instead contributes a `1/(s−m²)²` rise
//! toward that floor, with no width to regulate it; its invariant is drawn
//! logarithmically in `t = s − m²` down to a floor, the two-piece map of
//! [`log_scale`]. A subsystem with no pole at all keeps the flat draw over its
//! kinematic range. Each node records the propagator particle's mass and width, so
//! the resonance-aware draw of a chosen invariant slots in without changing the
//! tree.
//!
//! Leaving that zero-width rise on a flat draw is not a mere inefficiency: the
//! estimator acquires a tail heavy enough that a run either misses the region
//! (collapsing `σ̂`) or catches it (inflating `σ̂`). An iteration that misses it
//! reports a small integral *and* a small variance, so a run that misses it in
//! every iteration quotes an error bar as small as its answer is wrong, and under
//! a `1/σ²` combination of iterations the ones that miss dominate even a run that
//! caught it. The failure is therefore silent — a confidently wrong cross section,
//! not a visibly noisy one.
//!
//! A spacelike (t-channel) line is peripheral, not a subsystem mass: it carries a
//! momentum transfer `t = (p_beam − p_emitted)² ≤ 0`. A diagram with a single
//! spacelike line is decomposed as a [`Spine`] instead of an all-timelike tree — a
//! top-level peripheral emission off one beam whose polar angle is fixed by `t`
//! (only the azimuth is free), with the emitted and recoil subsystems recursing
//! into the same 2-body-decay machinery. The transfer is importance-sampled through
//! the logarithmic substitution `t = m² − (m²−t_min)·exp(−x·N)` (density
//! `∝ 1/(m²−t)`), and a spacelike line carries no width.
//!
//! A ladder — several spacelike lines in one diagram — is the same construction
//! repeated. Its spacelike lines nest, so they form an *ordered chain* of rungs,
//! each emitting one blob against the running momentum transfer left by the rungs
//! before it, which is what [`DiagramChannel::from_diagram_regulated`] builds. The
//! system each rung leaves behind, until the last, bounds no line of the diagram;
//! its invariant `ŝ_i` is drawn from an even mixture of a flat and a `1/ŝ_i` map,
//! the latter for the small momentum fraction a soft exchange further along the
//! chain carries in (see [`Spine::rest_mixed`]). A
//! chain importance-samples every spacelike propagator of the diagram; the
//! all-timelike tree, which is what a derivation admitting only one rung falls
//! back to, samples none of them and both under-covers the peripheral region and
//! carries orders more per-point variance on a ladder integrand.
//!
//! # Regulating the spacelike pole
//!
//! With a *massless* exchanged line and a massless subsystem on one side, the
//! transfer's upper edge sits analytically on the pole, `t_max = m² = 0`, and is
//! computed as a cancelling difference. Whether the arithmetic reproduces the zero
//! decides whether the propagator map switches on or the draw falls back flat, so
//! the conditioning of that difference is a physics-level question, not a cosmetic
//! one: a map that switches on at `|t| ~ 1e-11` while the density recomputes `t`
//! from the momenta with a cancellation error of the same size is sampling from one
//! density and weighting by another, and the estimator is *biased*, not merely
//! noisy.
//!
//! Two things keep the edge exact. The Källén function is evaluated in its grouped
//! form, which cancels once rather than against terms of order `ŝ²` (see
//! [`kallen`]); and each blob is boosted out of its own rest frame with `γ = E/√s`
//! rather than from `β` (see [`boost_from_rest`]), so a subsystem's daughters sum
//! back to it. Together those pin the edge at exactly zero whenever the emitted
//! subsystem's invariant is *fixed* — a single on-shell leg — and the flat fallback
//! then fires deterministically. The residual case is a **composite emitted
//! subsystem**, whose drawn invariant cancels against `ŝ` in the edge and puts it on
//! either side of zero at the rounding scale.
//!
//! Every rung therefore draws against a **pole floor**: its propagator pole is
//! raised to at least `POLE_FRACTION_OF_FIDUCIAL_SCALE` times a scale, so the
//! log map is always on and its pole sits orders above the cancellation noise,
//! whichever side of zero the edge lands on. The floor moves only the sampling
//! density — `draw_t` and `t_measure` read the same `t_mass2`, so the estimator is
//! unbiased for any non-negative value — and so it needs no justification from the
//! cuts. The scale is the **fiducial scale** the process's own single-leg
//! transverse-momentum cuts imply where they imply one, and the fixed
//! `DEFAULT_POLE_SCALE` where they do not.
//!
//! The fiducial scale does a second job that the default never does: it **bounds**
//! each rung's transfer at `t ≤ −scale`, which is where the cuts provably stop
//! accepting. The bound narrows the channel's *support*, which
//! [`Channel::density`] reports as an exact zero above the edge, so it is applied
//! only from a scale the cuts guarantee ([`DiagramChannel::from_diagram_regulated`]);
//! a run with no single-leg `pT` cut keeps the whole kinematic window. A rung
//! whose line has a single leg on one side is then held to what that leg's own
//! threshold proves, and keeps no bound where the leg is uncut
//! ([`DiagramChannel::with_side_transfer_bounds`]). With the floor always on, a
//! spine is built for every final state whose spacelike lines form a chain, cut or
//! no cut.
//!
//! The weight is the exact product of the 2-body LIPS factors `R_2 = π|p*|/√s`
//! and each invariant's draw measure `ds/dx`, so a flat Monte-Carlo average of
//! `weight · f` estimates `∫ dR_n f` over the same invariant volume `R_n` that
//! flat RAMBO integrates — the channel is a different parametrisation of the same
//! phase space. [`PhaseSpaceMap::sample`] accumulates that product **as it walks**,
//! independently of [`Channel::density`], which recomputes it from the realised
//! momenta; the two agreeing is then a real check on the map rather than an
//! identity the code arranged.
//!
//! # Energy
//!
//! The tree is a `√ŝ`-independent structure: masks, masses, resonances and the
//! spacelike pole do not move with the collision energy. The fixed-energy
//! [`PhaseSpaceMap`]/[`Channel`] impls use the `sqrt_s` a channel was built at;
//! [`ScaledChannel`] takes it per draw, which is what lets one channel set serve a
//! hadronic run whose `ŝ = τ s` changes every event.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::diagrams::diagram::Diagram;
use crate::helas::repr::lanewise::{Lanewise, Mask};
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::{debug_assert_log_domain, Real};
use crate::sampler::{CoordRole, RoleSink};
use crate::ufo::EvaluatedModel;

use super::beams::{beam_momenta, beam_momenta_m2, kallen};
use super::channel::{Channel, PhaseSpaceMap, PhaseSpacePoint, ScaledChannel, SubsystemMemo};

/// The propagator pole a subsystem's invariant sits on: the timelike line's mass
/// and width, driving the Breit–Wigner importance map for that invariant.
#[derive(Clone, Copy, Debug)]
pub struct Resonance<F: Real> {
    pub mass: F,
    pub(crate) width: F,
}

/// One rung of a hand-specified peripheral chain: the outgoing-leg slots the rung
/// emits, an optional [`Resonance`] on that blob's own invariant, and the mass of
/// the spacelike propagator its transfer sits on (width zero by construction).
pub type RungSpec<F> = (Vec<usize>, Option<Resonance<F>>, F);

/// A spacelike (t-channel) internal line: its propagator mass and width, kept for
/// a later t-channel importance map. Its invariant is a momentum transfer, not a
/// subsystem mass, so it drives no node in the flat decay tree here.
#[derive(Clone, Copy, Debug)]
pub struct TChannel<F: Real> {
    pub(crate) mass: F,
    pub(crate) width: F,
}

/// A node of the decay tree: either a single outgoing particle of fixed mass, or
/// a 2-body split of a composite system.
#[derive(Clone, Debug)]
enum Node<F: Real> {
    Leaf { slot: usize, mass: F },
    Branch(Box<Branch<F>>),
}

#[derive(Clone, Debug)]
struct Branch<F: Real> {
    left: Node<F>,
    right: Node<F>,
    /// Sum of the subtree's leaf masses — the minimal invariant mass of the
    /// system this branch decays.
    mu: F,
    /// Outgoing-leg slots this subtree spans, as a bitmask over `0..n_out`: which
    /// [`SubsystemMemo`] slot this branch's momentum and invariant occupy.
    mask: u64,
    /// Fingerprint of the subtree's leaf slots *and* its bracketing ([`shape_of`]).
    /// What makes a memo hit reproduce this branch's own floating-point sum rather
    /// than another channel's grouping of the same legs.
    shape: u128,
    /// Cut-implied lower bound (GeV²) on this subsystem's invariant, or zero for no
    /// bound. Installed by [`DiagramChannel::with_timelike_floors`]; the draw's lower
    /// edge is [`draw_lo`] of it and `mu²`.
    floor: F,
    /// The s-channel propagator whose pole sits on this branch's invariant, if the
    /// diagram has one. `None` for the root (invariant fixed at √ŝ) and for the
    /// auxiliary branches introduced when a vertex has more than two subsystems.
    resonance: Option<Resonance<F>>,
    /// The range `(s_lo, s_hi)` (GeV²) a forced on-shell line holds this
    /// subsystem's invariant to, or `None`. Installed by
    /// [`DiagramChannel::with_forced_windows`]; see [`windowed`].
    window: Option<(F, F)>,
    /// How this split draws its decay angle: isotropically, or with one of the
    /// shaped maps of [`AngleShape`] confined to the window the cut-implied lower
    /// bounds (GeV) on the two daughters' CM energies admit. Installed by
    /// [`DiagramChannel::with_split_angles`].
    angle: AngleMap<F>,
    /// Whether the split draws its two daughters' invariants in either order,
    /// each with probability ½, rather than the left one first. Installed by
    /// [`DiagramChannel::with_symmetric_pairs`] on the splits whose daughters
    /// both carry a finite-width resonance.
    either_first: bool,
}

impl<F: Real> Node<F> {
    fn mu(&self) -> F {
        match self {
            Node::Leaf { mass, .. } => *mass,
            Node::Branch(b) => b.mu,
        }
    }
}

/// The shaped 2-body angular maps a split can draw with instead of the isotropic
/// one. Both measure the decay angle from the parent's direction of flight in the
/// collision CM and confine it to the window in which each daughter clears its
/// cut-implied energy floor; they differ in the density over that window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AngleShape {
    /// Uniform in `cos θ*` over the window — the isotropic map with the region the
    /// cuts reject taken out of it.
    Windowed,
    /// Density `∝ 1/(E₁E₂)` in the daughters' CM energies over the window, the
    /// `1/(z(1−z))` of a splitting kernel's soft limits ([`SoftSplit`]).
    Soft,
}

/// A branch's angular map: [`AngleShape`] plus the energy floors its window is
/// built from, or the isotropic draw.
#[derive(Clone, Copy, Debug)]
enum AngleMap<F: Real> {
    Isotropic,
    Shaped { shape: AngleShape, floors: (F, F) },
}

/// One rung of a t-channel spine: the final-state blob emitted at this step of the
/// chain, and the spacelike propagator the step's momentum transfer sits on.
#[derive(Clone, Debug)]
struct SpineRung<F: Real> {
    /// The blob this rung emits, `B_i = S_i \ S_{i-1}`, as a subtree that recurses
    /// into the timelike 2-body-decay machinery unchanged.
    emitted: Node<F>,
    /// The spacelike propagator's mass²; its width is zero by construction.
    t_mass2: F,
    /// Upper edge (`≤ 0`) this rung's transfer is restricted to, or `None` for the
    /// full kinematic window. A restriction narrows the channel's *support*, so
    /// the density reports exactly zero above it.
    t_max_cap: Option<F>,
    /// Cut-implied lower bound (GeV²) on the invariant of the remainder `R_i` this
    /// rung leaves behind, or zero for no bound. The blob's own bound lives on
    /// `emitted`; installed together by [`DiagramChannel::with_timelike_floors`].
    rest_floor: F,
    /// Whether the remainder `R_i`'s invariant, where it bounds no line of the
    /// diagram, is drawn from [`draw_rest`]'s mixture of a flat and a `1/ŝ_i`
    /// map rather than flat alone. Set only on rungs before the last: the last
    /// remainder is the recoil subsystem and carries its own resonance.
    rest_mixed: bool,
}

/// A t-channel spine: the ordered chain of peripheral emissions a diagram's
/// spacelike lines drive.
///
/// The spacelike lines of a tree diagram cut the final state into sides that nest,
/// `S_1 ⊂ S_2 ⊂ … ⊂ S_r` (each `S_k` the outgoing legs on beam `0`'s side of line
/// `k`), so they form a chain rather than an unordered set. Rung `i` emits the blob
/// `B_i = S_i \ S_{i-1}` against the running momentum transfer
/// `q_i = p_a − (p_{B_1} + … + p_{B_i})`, and what is left after the last rung is
/// the `recoil`. The polar angle of each emission is fixed by that rung's sampled
/// `t_i = q_i²`, so only its azimuth is free.
///
/// Rung `i > 1` scatters a *spacelike* incoming line, so its `m_a² = t_{i-1}` is
/// negative — the peripheral kinematics is algebraically fine there, and it pushes
/// the transfer's upper edge off the collinear pole in proportion to `t_{i-1}`.
///
/// The chain order is a property of the map, not of a configuration: the multiset
/// `{t_i}` is the same read from either end of the ladder, so no invariant-level
/// check can see a wrong ordering. What a wrong ordering costs is importance
/// sampling — its draws concentrate where a *different* diagram's propagators peak.
#[derive(Clone, Debug)]
struct Spine<F: Real> {
    /// Ordered away from beam `0`: `rungs[i]` emits against the transfer that
    /// follows every earlier rung's emission.
    rungs: Vec<SpineRung<F>>,
    recoil: Node<F>,
}

impl<F: Real> Spine<F> {
    /// Whether the running remainder `R_i = B_{i+1} ∪ … ∪ B_r ∪ recoil` — the
    /// system rung `i` leaves behind, whose invariant `ŝ_i` the rung draws — spans
    /// more than one leg and so carries an invariant of its own.
    fn rest_is_composite(&self, i: usize) -> bool {
        i + 1 < self.rungs.len() || matches!(self.recoil, Node::Branch(_))
    }

    /// Sum of `R_i`'s leaf masses: the remainder's minimal invariant mass.
    fn rest_mu(&self, i: usize) -> F {
        self.rungs[i + 1..]
            .iter()
            .fold(self.recoil.mu(), |m, r| m + r.emitted.mu())
    }

    /// The propagator pole `R_i`'s invariant sits on. Only the last remainder is a
    /// timelike subsystem of the diagram — the earlier ones straddle the chain and
    /// bound no line of their own (see [`rest_mixed`](Self::rest_mixed)).
    fn rest_resonance(&self, i: usize) -> Option<Resonance<F>> {
        if i + 1 < self.rungs.len() {
            return None;
        }
        match &self.recoil {
            Node::Branch(b) => b.resonance,
            Node::Leaf { .. } => None,
        }
    }

    /// Whether `R_i`'s invariant is drawn from [`draw_rest`]'s mixture: a
    /// remainder before the last rung, on a rung that asks for it.
    ///
    /// Every rung after `i` hangs off `R_i`, so `ŝ_i ≈ x_i ŝ_{i−1}` with `x_i` the
    /// momentum fraction the exchange at rung `i + 1` carries in from beam `0`. A
    /// soft exchange — a quasi-real photon, the lepton line of `γγ → ℓℓ` — puts
    /// `|M|² ∝ 1/x_i` there, which a flat draw in `ŝ_i` thins by `ŝ_{i−1}/ŝ_i`;
    /// where cuts keep the exchanges hard, a `1/ŝ_i` draw alone spends most of its
    /// points where nothing passes. The mixture covers both.
    fn rest_mixed(&self, i: usize) -> bool {
        i + 1 < self.rungs.len() && self.rungs[i].rest_mixed
    }

    /// Draw `R_i`'s invariant on `[lo, hi]` from the uniform `x`: from
    /// [`draw_rest`]'s mixture where [`rest_mixed`](Self::rest_mixed) asks for
    /// it, otherwise from [`draw_invariant`] under
    /// [`rest_resonance`](Self::rest_resonance). The walk and the density read
    /// the matching measure from
    /// [`rest_invariant_measure`](Self::rest_invariant_measure), so the two
    /// cannot pick different maps.
    fn draw_rest_invariant(&self, i: usize, lo: F, hi: F, x: F) -> F {
        if self.rest_mixed(i) {
            draw_rest(lo, hi, x)
        } else {
            draw_invariant(lo, hi, self.rest_resonance(i), x)
        }
    }

    /// The measure `ds/dx` of [`draw_rest_invariant`](Self::draw_rest_invariant)
    /// at `s`.
    fn rest_invariant_measure(&self, i: usize, lo: F, hi: F, s: F) -> F {
        if self.rest_mixed(i) {
            rest_measure(lo, hi, s)
        } else {
            invariant_measure(lo, hi, self.rest_resonance(i), s)
        }
    }

    /// The forced window on `R_i`'s invariant, which only the last remainder —
    /// the recoil subsystem — can carry.
    fn rest_window(&self, i: usize) -> Option<(F, F)> {
        if i + 1 < self.rungs.len() {
            return None;
        }
        match &self.recoil {
            Node::Branch(b) => b.window,
            Node::Leaf { .. } => None,
        }
    }

    /// Four-momentum of `R_i` at a configuration.
    fn rest_momentum(
        &self,
        i: usize,
        momenta: &[LorentzVector<F>],
        memo: &mut SubsystemMemo<F>,
    ) -> LorentzVector<F> {
        let start = subtree_momentum(&self.recoil, momenta, memo);
        self.rungs[i + 1..].iter().fold(start, |acc, r| {
            let p = subtree_momentum(&r.emitted, momenta, memo);
            LorentzVector::new(
                acc.e() + p.e(),
                acc.px() + p.px(),
                acc.py() + p.py(),
                acc.pz() + p.pz(),
            )
        })
    }

    /// Invariant mass² of `R_i` at a configuration, clamped away from the tiny
    /// negative value a near-threshold configuration can pick up.
    fn rest_invariant(
        &self,
        i: usize,
        momenta: &[LorentzVector<F>],
        memo: &mut SubsystemMemo<F>,
    ) -> F {
        if i + 1 == self.rungs.len() {
            node_invariant(&self.recoil, momenta, memo)
        } else {
            self.rest_momentum(i, momenta, memo).m2().max(F::zero())
        }
    }
}

/// The top-level structure of a channel: an all-timelike decay tree, a
/// peripheral t-channel spine with timelike subsystems hanging off it, or the
/// single outgoing particle of a `2 → 1` collision.
#[derive(Clone, Debug)]
enum ChannelTopology<F: Real> {
    Timelike(Branch<F>),
    Spine(Spine<F>),
    /// One outgoing particle carrying the whole collision momentum,
    /// `(√ŝ, 0, 0, 0)`. Its phase space `d³p/(2E) δ⁴(P − p) = δ(ŝ − M²)` has no
    /// coordinate to draw: the map consumes none and weighs the point `1`, and the
    /// `δ(ŝ − M²)` is the caller's, which has to fix `ŝ = M²` itself
    /// (MadEvent's `τ = M²/s`, `genps.f`).
    OneBody,
}

/// A single-diagram phase-space channel on one outgoing-mass set.
///
/// `sqrt_s` is the energy the fixed-energy [`PhaseSpaceMap`]/[`Channel`] impls
/// draw at; [`ScaledChannel`] takes the energy per draw instead and leaves this
/// field unread.
#[derive(Clone, Debug)]
pub struct DiagramChannel<F: Real> {
    sqrt_s: F,
    n_out: usize,
    /// Pole masses of the two incoming legs, from which the CM beam momenta (beam
    /// `0` along `+z`) — the reference for a spacelike line's momentum transfer
    /// `t` — are rebuilt at whatever energy a draw is made at.
    beam_masses: [F; 2],
    topology: ChannelTopology<F>,
    t_channels: Vec<TChannel<F>>,
}

impl<F: Real> DiagramChannel<F> {
    /// Build the channel from a diagram's propagator chain at CM energy `sqrt_s`,
    /// with no fiducial scale: every peripheral rung keeps its whole kinematic
    /// window and draws against the pole floor `DEFAULT_POLE_SCALE` implies.
    ///
    /// Outgoing-leg masses and each internal line's mass/width are read from
    /// `model`. The incoming legs are externals `0..n_in`: two beams, or on a
    /// `1 → n` decay the decaying particle, every internal line of which is
    /// timelike, so the channel is the all-timelike tree at `sqrt_s = M`.
    pub fn from_diagram(diagram: &Diagram, model: &EvaluatedModel, sqrt_s: F) -> Self {
        Self::from_diagram_regulated(diagram, model, sqrt_s, F::zero())
    }

    /// [`from_diagram`](Self::from_diagram) with the peripheral rungs regulated at
    /// the process's own `fiducial_scale` (GeV², the largest single-leg `pT_min`
    /// squared): each rung's transfer bounded at `t ≤ −fiducial_scale` and its pole
    /// floored at a fraction of it. A scale of zero is [`from_diagram`](Self::from_diagram).
    ///
    /// A diagram with several spacelike lines is a ladder, and this decomposes it
    /// as the ordered chain of rungs those lines imply, each drawing its own `t`
    /// against the transfer the rungs before it left.
    pub fn from_diagram_regulated(
        diagram: &Diagram,
        model: &EvaluatedModel,
        sqrt_s: F,
        fiducial_scale: F,
    ) -> Self {
        Self::from_diagram_with(diagram, model, sqrt_s, fiducial_scale, usize::MAX)
    }

    /// [`from_diagram_regulated`](Self::from_diagram_regulated) admitting a chain of
    /// at most `max_rungs` rungs and falling back to the all-timelike tree for a
    /// diagram with more spacelike lines than that.
    ///
    /// Nothing derives a cap this way — production admits every rung. It exists so
    /// the chain can be measured against a truncated map; at `max_rungs = 1` every
    /// ladder falls back to the all-timelike tree, and at `max_rungs = 0` every
    /// diagram does.
    pub fn from_diagram_capped(
        diagram: &Diagram,
        model: &EvaluatedModel,
        sqrt_s: F,
        fiducial_scale: F,
        max_rungs: usize,
    ) -> Self {
        Self::from_diagram_with(diagram, model, sqrt_s, fiducial_scale, max_rungs)
    }

    /// The shared construction, admitting a peripheral chain of at most `max_rungs`
    /// rungs and falling back to the all-timelike tree otherwise.
    ///
    /// Every rung's propagator pole is floored at `POLE_FRACTION_OF_FIDUCIAL_SCALE`
    /// times a scale, so the draw is well posed rather than one whose pole sits on
    /// the transfer's own rounding noise. The floor enters `draw_t` and `t_measure`
    /// alike, so it reshapes the sampling density and nothing else, and it is on
    /// whatever the cuts: the scale is `fiducial_scale` when that is positive and
    /// `DEFAULT_POLE_SCALE` otherwise.
    ///
    /// A positive `fiducial_scale` — a run with an active single-leg `pT` cut —
    /// additionally bounds each rung's transfer at `t ≤ −fiducial_scale`, the region
    /// those cuts reject anyway. The bound narrows the channel's support, which the
    /// density reports honestly as an exact zero above the edge. A scale of zero
    /// leaves the support whole.
    fn from_diagram_with(
        diagram: &Diagram,
        model: &EvaluatedModel,
        sqrt_s: F,
        fiducial_scale: F,
        max_rungs: usize,
    ) -> Self {
        let n_in = diagram.n_in;
        let n_ext = diagram.n_ext();
        let n_out = n_ext - n_in;
        assert!(n_out >= 1, "a channel needs at least one outgoing leg");

        let masses: Vec<F> = (0..n_out)
            .map(|slot| {
                let particle = diagram.legs[n_in + slot].particle;
                cast(model.mass(particle))
            })
            .collect();
        // A decay's one incoming leg sits alone in slot `0`: it has no spacelike
        // line (`Prop::is_spacelike`), so nothing reads the second slot.
        let beam_masses = [
            cast(model.mass(diagram.legs[0].particle)),
            if n_in == 2 {
                cast(model.mass(diagram.legs[1].particle))
            } else {
                F::zero()
            },
        ];

        // Timelike subsystems drive the decay tree; spacelike lines are peripheral.
        let mut resonances: BTreeMap<u64, Resonance<F>> = BTreeMap::new();
        let mut t_channels = Vec::new();
        let mut spacelike: Vec<(u64, F)> = Vec::new();
        for prop in diagram.props.iter() {
            if prop.is_spacelike(n_in) {
                let m: F = cast(model.mass(prop.particle));
                spacelike.push((spine_partition(&prop.momentum, n_in, n_ext).0, m * m));
                t_channels.push(TChannel {
                    mass: cast(model.mass(prop.particle)),
                    width: cast(model.width(prop.particle)),
                });
                continue;
            }
            if let Some(mask) = subsystem_mask(&prop.momentum, n_in, n_ext) {
                resonances.entry(mask).or_insert(Resonance {
                    mass: cast(model.mass(prop.particle)),
                    width: cast(model.width(prop.particle)),
                });
            }
        }

        let subsystems: Vec<u64> = resonances.keys().copied().collect();
        // Spacelike lines are peripheral: they are decomposed as a chain of t-channel
        // rungs rather than as an all-timelike tree.
        let chain = if !spacelike.is_empty() && spacelike.len() <= max_rungs {
            spine_chain(
                &spacelike,
                n_out,
                fiducial_scale,
                &masses,
                &subsystems,
                &resonances,
            )
        } else {
            None
        };
        let topology = match chain {
            _ if n_out == 1 => ChannelTopology::OneBody,
            Some(spine) => ChannelTopology::Spine(spine),
            None => ChannelTopology::Timelike(build_root(n_out, &masses, &subsystems, &resonances)),
        };
        DiagramChannel {
            sqrt_s,
            n_out,
            beam_masses,
            topology,
            t_channels,
        }
    }

    /// The outgoing-leg slots of `diagram` carrying a massless vector boson — a
    /// gluon or a photon, the emissions whose splitting kernels are singular in the
    /// soft limit — as a bitmask over `0..n_out`.
    pub(crate) fn massless_vector_slots(diagram: &Diagram, model: &EvaluatedModel) -> u64 {
        let n_in = diagram.n_in;
        diagram.legs[n_in..]
            .iter()
            .enumerate()
            .filter(|(_, leg)| {
                model.model().particle(leg.particle).spin == 3
                    && model.mass(leg.particle) == 0.0_f64
            })
            .fold(0u64, |m, (slot, _)| m | (1u64 << slot))
    }

    /// The mass and width of `diagram`'s finite-width timelike propagator whose
    /// final-state side is the whole final state — an s-channel resonance every
    /// outgoing leg comes from, whose Breit–Wigner then shapes the distribution of
    /// `ŝ` itself — the first in propagator order, or `None` where it has none.
    pub(crate) fn whole_state_resonance(
        diagram: &Diagram,
        model: &EvaluatedModel,
    ) -> Option<(f64, f64)> {
        let n_in = diagram.n_in;
        let n_ext = diagram.n_ext();
        diagram.props.iter().find_map(|prop| {
            if prop.is_spacelike(n_in) {
                return None;
            }
            let beams = prop.momentum[..n_in].iter().filter(|&&c| c != 0).count();
            let finals = prop.momentum[n_in..n_ext]
                .iter()
                .filter(|&&c| c != 0)
                .count();
            // The side away from the beams is the stored side when the stored
            // coefficients carry no beam, and its complement when they carry both.
            let whole = (beams == 0 && finals == n_ext - n_in) || (beams == n_in && finals == 0);
            let (mass, width) = (model.mass(prop.particle), model.width(prop.particle));
            (whole && mass > 0.0 && width > 0.0).then_some((mass, width))
        })
    }

    /// The rule that selects a split when one of its daughters *is* a leg in
    /// `emitters` — a single massless vector, not a subsystem containing one —
    /// which is where a splitting kernel's soft singularity sits.
    pub(crate) fn soft_emission_rule(emitters: u64) -> impl Fn(u64, u64) -> bool {
        move |left, right| {
            (left.count_ones() == 1 && left & emitters != 0)
                || (right.count_ones() == 1 && right & emitters != 0)
        }
    }

    /// How many 2-body splits of this channel `rule` selects, not counting the root
    /// of an all-timelike tree: that split's parent is at rest in the collision
    /// CM, so no angular map can shape it and selecting it changes nothing.
    pub(crate) fn splits_selected(&self, rule: &dyn Fn(u64, u64) -> bool) -> usize {
        fn count<F: Real>(node: &Node<F>, rule: &dyn Fn(u64, u64) -> bool) -> usize {
            match node {
                Node::Leaf { .. } => 0,
                Node::Branch(b) => count_branch(b, rule),
            }
        }
        fn count_branch<F: Real>(b: &Branch<F>, rule: &dyn Fn(u64, u64) -> bool) -> usize {
            usize::from(rule(node_mask(&b.left), node_mask(&b.right)))
                + count(&b.left, rule)
                + count(&b.right, rule)
        }
        match &self.topology {
            ChannelTopology::OneBody => 0,
            ChannelTopology::Timelike(root) => count(&root.left, rule) + count(&root.right, rule),
            ChannelTopology::Spine(spine) => {
                spine
                    .rungs
                    .iter()
                    .map(|r| count(&r.emitted, rule))
                    .sum::<usize>()
                    + count(&spine.recoil, rule)
            }
        }
    }

    /// The number of peripheral rungs — spacelike lines the chain draws a transfer
    /// for. Zero for an all-timelike tree.
    pub(crate) fn rung_count(&self) -> usize {
        match &self.topology {
            ChannelTopology::Timelike(_) | ChannelTopology::OneBody => 0,
            ChannelTopology::Spine(spine) => spine.rungs.len(),
        }
    }

    /// Build a channel directly from an explicit subsystem list — the same tree
    /// construction as [`from_diagram`](Self::from_diagram) without a diagram, for
    /// exercising a controlled topology. Each entry of `subsystems` is a set of
    /// outgoing-leg slots (`0..masses.len()`) that share an s-channel line.
    #[cfg(test)]
    pub(crate) fn from_topology(sqrt_s: F, masses: Vec<F>, subsystems: &[Vec<usize>]) -> Self {
        let n_out = masses.len();
        assert!(n_out >= 2, "a 2-body decomposition needs at least two legs");
        let masks: Vec<u64> = subsystems
            .iter()
            .map(|s| s.iter().fold(0u64, |m, &i| m | (1 << i)))
            .collect();
        let root = build_root(n_out, &masses, &masks, &BTreeMap::new());
        DiagramChannel {
            sqrt_s,
            n_out,
            beam_masses: [F::zero(), F::zero()],
            topology: ChannelTopology::Timelike(root),
            t_channels: Vec::new(),
        }
    }

    /// Build a channel from an explicit subsystem list, attaching an optional
    /// [`Resonance`] to each subsystem so its invariant is Breit–Wigner-mapped — the
    /// same tree as [`from_topology`](Self::from_topology) but with resonance-aware
    /// invariant draws, for exercising the pole map on a controlled topology.
    #[cfg(test)]
    pub(crate) fn from_topology_resonant(
        sqrt_s: F,
        masses: Vec<F>,
        subsystems: &[(Vec<usize>, Option<Resonance<F>>)],
    ) -> Self {
        let n_out = masses.len();
        assert!(n_out >= 2, "a 2-body decomposition needs at least two legs");
        let mut masks = Vec::with_capacity(subsystems.len());
        let mut resonances: BTreeMap<u64, Resonance<F>> = BTreeMap::new();
        for (slots, res) in subsystems {
            let mask = slots.iter().fold(0u64, |m, &i| m | (1 << i));
            masks.push(mask);
            if let Some(r) = res {
                resonances.insert(mask, *r);
            }
        }
        let root = build_root(n_out, &masses, &masks, &resonances);
        DiagramChannel {
            sqrt_s,
            n_out,
            beam_masses: [F::zero(), F::zero()],
            topology: ChannelTopology::Timelike(root),
            t_channels: Vec::new(),
        }
    }

    /// Build a single-rung t-channel spine directly, without a diagram, for
    /// exercising the peripheral kinematics on a controlled topology. `beam_masses`
    /// are the two incoming masses; `emitted` and `recoil` are disjoint outgoing-leg
    /// slot sets partitioning `0..masses.len()` across the spacelike cut (`emitted`
    /// anchored to beam `0`), each optionally carrying a [`Resonance`] on its own
    /// invariant. `t_mass` is the spacelike propagator mass (width zero).
    pub fn from_topology_tchannel(
        sqrt_s: F,
        beam_masses: [F; 2],
        masses: Vec<F>,
        emitted: (Vec<usize>, Option<Resonance<F>>),
        recoil: (Vec<usize>, Option<Resonance<F>>),
        t_mass: F,
    ) -> Self {
        let n_out = masses.len();
        assert!(n_out >= 2, "a 2-body decomposition needs at least two legs");
        let mut resonances: BTreeMap<u64, Resonance<F>> = BTreeMap::new();
        let mut masks = Vec::new();
        let mut mask_of = |slots: &[usize], res: Option<Resonance<F>>| -> u64 {
            let mask = slots.iter().fold(0u64, |m, &i| m | (1 << i));
            if let Some(r) = res {
                resonances.insert(mask, r);
            }
            masks.push(mask);
            mask
        };
        let emitted_mask = mask_of(&emitted.0, emitted.1);
        let recoil_mask = mask_of(&recoil.0, recoil.1);
        assert_eq!(
            emitted_mask | recoil_mask,
            (1u64 << n_out) - 1,
            "emitted and recoil slots must partition the final state"
        );
        assert_eq!(
            emitted_mask & recoil_mask,
            0,
            "emitted and recoil slots must be disjoint"
        );
        let subsystems: Vec<u64> = resonances.keys().copied().collect();
        let spine = Spine {
            rungs: vec![SpineRung {
                emitted: build_node(emitted_mask, &masses, &subsystems, &resonances),
                t_mass2: t_mass * t_mass,
                t_max_cap: None,
                rest_floor: F::zero(),
                rest_mixed: false,
            }],
            recoil: build_node(recoil_mask, &masses, &subsystems, &resonances),
        };
        DiagramChannel {
            sqrt_s,
            n_out,
            beam_masses,
            topology: ChannelTopology::Spine(spine),
            t_channels: Vec::new(),
        }
    }

    /// Build a multi-rung t-channel spine directly, without a diagram, for
    /// exercising a controlled ladder.
    ///
    /// `rungs` lists the emitted blobs in chain order away from beam `0` — each a
    /// disjoint outgoing-leg slot set, an optional [`Resonance`] on its own
    /// invariant, and the mass of the spacelike propagator the rung's transfer sits
    /// on (width zero) — and `recoil` is what the chain leaves behind. Together they
    /// must partition `0..masses.len()`. The remainders between rungs are drawn
    /// flat, as [`with_flat_remainders`](Self::with_flat_remainders) leaves them.
    pub fn from_topology_ladder(
        sqrt_s: F,
        beam_masses: [F; 2],
        masses: Vec<F>,
        rungs: &[RungSpec<F>],
        recoil: (Vec<usize>, Option<Resonance<F>>),
    ) -> Self {
        let n_out = masses.len();
        assert!(n_out >= 2, "a 2-body decomposition needs at least two legs");
        assert!(!rungs.is_empty(), "a spine carries at least one rung");
        let mut resonances: BTreeMap<u64, Resonance<F>> = BTreeMap::new();
        let mut masks = Vec::new();
        let mut mask_of = |slots: &[usize], res: Option<Resonance<F>>| -> u64 {
            let mask = slots.iter().fold(0u64, |m, &i| m | (1 << i));
            if let Some(r) = res {
                resonances.insert(mask, r);
            }
            masks.push(mask);
            mask
        };
        let rung_masks: Vec<(u64, F)> = rungs
            .iter()
            .map(|(slots, res, t_mass)| (mask_of(slots, *res), *t_mass * *t_mass))
            .collect();
        let recoil_mask = mask_of(&recoil.0, recoil.1);
        let union = rung_masks.iter().fold(recoil_mask, |acc, &(m, _)| acc | m);
        let sizes: u32 =
            rung_masks.iter().map(|&(m, _)| m.count_ones()).sum::<u32>() + recoil_mask.count_ones();
        assert_eq!(
            union,
            (1u64 << n_out) - 1,
            "the rung blobs and the recoil must partition the final state"
        );
        assert_eq!(
            sizes,
            union.count_ones(),
            "the rung blobs and the recoil must be disjoint"
        );
        let subsystems: Vec<u64> = resonances.keys().copied().collect();
        let spine = Spine {
            rungs: rung_masks
                .iter()
                .map(|&(mask, t_mass2)| SpineRung {
                    emitted: build_node(mask, &masses, &subsystems, &resonances),
                    t_mass2,
                    t_max_cap: None,
                    rest_floor: F::zero(),
                    rest_mixed: false,
                })
                .collect(),
            recoil: build_node(recoil_mask, &masses, &subsystems, &resonances),
        };
        DiagramChannel {
            sqrt_s,
            n_out,
            beam_masses,
            topology: ChannelTopology::Spine(spine),
            t_channels: Vec::new(),
        }
    }

    /// A canonical encoding of everything the map is a function of: the outgoing
    /// multiplicity, the beam pole masses the peripheral reference frame is built
    /// from, the energy the fixed-energy impls draw at, and the whole topology —
    /// each node's leg slot or minimal invariant, its mass, its cut-implied floor
    /// and its resonance, and each peripheral rung's pole location, transfer bound
    /// and remainder floor.
    ///
    /// Two channels with equal keys are the same map. [`Channel::density`],
    /// [`ScaledChannel::density_at`] and the two `sample` entry points read
    /// `n_out`, `beam_masses`, `sqrt_s` and `topology` and nothing else, and the
    /// encoding is injective on those, so equal keys give a pointwise equal
    /// density — the condition under which two terms of a mixture may be replaced
    /// by one carrying the sum of their selection weights.
    ///
    /// [`t_channels`](Self::t_channels) is deliberately absent: it records the
    /// diagram's spacelike lines for inspection and no draw or density reads it.
    /// The key is finer than density equality where a symmetry of the Jacobian
    /// makes two encodings agree pointwise anyway, so it can only under-count
    /// coincidences, never invent one.
    ///
    /// Scalars are encoded by their exact mantissa/exponent/sign decomposition
    /// rather than a printed decimal, so no two distinct poles round together.
    pub fn map_key(&self) -> String {
        let mut out = String::new();
        out.push_str("n=");
        out.push_str(&self.n_out.to_string());
        out.push_str(";beams(");
        key_scalar(self.beam_masses[0], &mut out);
        out.push(',');
        key_scalar(self.beam_masses[1], &mut out);
        out.push_str(");sqrt_s(");
        key_scalar(self.sqrt_s, &mut out);
        out.push_str(");");
        match &self.topology {
            ChannelTopology::OneBody => out.push('1'),
            ChannelTopology::Timelike(root) => {
                out.push('T');
                key_branch(root, &mut out);
            }
            ChannelTopology::Spine(spine) => {
                out.push_str("S[");
                for rung in &spine.rungs {
                    out.push_str("G(");
                    key_scalar(rung.t_mass2, &mut out);
                    out.push(',');
                    match rung.t_max_cap {
                        None => out.push('-'),
                        Some(cap) => key_scalar(cap, &mut out),
                    }
                    out.push(',');
                    key_scalar(rung.rest_floor, &mut out);
                    // Written only when set: a chain whose remainders are all
                    // flat, every single-rung chain among them, encodes exactly
                    // as a chain with no such field.
                    if rung.rest_mixed {
                        out.push('M');
                    }
                    out.push(',');
                    key_node(&rung.emitted, &mut out);
                    out.push(')');
                }
                out.push('|');
                key_node(&spine.recoil, &mut out);
                out.push(']');
            }
        }
        out
    }

    /// The s-channel propagator poles the sampled invariants sit on, for a
    /// resonance-aware invariant map.
    pub fn resonances(&self) -> Vec<Resonance<F>> {
        let mut out = Vec::new();
        match &self.topology {
            ChannelTopology::OneBody => {}
            ChannelTopology::Timelike(root) => collect_resonances(root, &mut out),
            ChannelTopology::Spine(spine) => {
                for rung in &spine.rungs {
                    collect_node_resonances(&rung.emitted, &mut out);
                }
                collect_node_resonances(&spine.recoil, &mut out);
            }
        }
        out
    }

    /// The spacelike (t-channel) lines of the diagram, for a t-channel importance
    /// map. Listed in the diagram's propagator order, which carries no kinematic
    /// meaning; the chain order a peripheral map draws in is
    /// [`spine_poles`](Self::spine_poles).
    pub fn t_channels(&self) -> &[TChannel<F>] {
        &self.t_channels
    }

    /// Bound every peripheral rung's transfer at `t ≤ t_max` (`t_max ≤ 0`), the
    /// scale a process's fiducial cuts imply, so the map spends no draw on the
    /// collinear region those cuts reject anyway.
    ///
    /// It narrows the channel's *support*: above the bound [`Channel::density`] is
    /// exactly zero, so a channel set built this way is unbiased only if the union
    /// of its members still covers everywhere the integrand is non-zero.
    ///
    /// The bound is applied per rung and per configuration, and is skipped for a
    /// rung whose kinematic window already lies entirely below it (nothing to
    /// narrow) or entirely above it (which would empty the window), so a rung never
    /// ends up with no window to draw from. An interior rung's window is pushed off
    /// the collinear edge by the previous transfer, so it is typically the first and
    /// last rungs the bound acts on.
    pub fn with_fiducial_t_max(mut self, t_max: F) -> Self {
        if let ChannelTopology::Spine(spine) = &mut self.topology {
            for rung in &mut spine.rungs {
                rung.t_max_cap = Some(t_max);
            }
        }
        self
    }

    /// Raise the pole (GeV²) each peripheral rung draws its transfer against to at
    /// least `floor`: the density `1/(floor + |t|)` then flattens out below `floor`,
    /// where more of the draw would otherwise go the closer the transfer is to zero.
    ///
    /// The floor moves the density and not the support, so any value is unbiased.
    pub(crate) fn with_pole_floor(mut self, floor: F) -> Self {
        if let ChannelTopology::Spine(spine) = &mut self.topology {
            for rung in &mut spine.rungs {
                rung.t_mass2 = rung.t_mass2.max(floor);
            }
        }
        self
    }

    /// Lower each peripheral rung's transfer bound to what the cuts prove for the
    /// line that rung draws, dropping it where they prove nothing.
    ///
    /// A rung's line splits the final state into the side `S` the chain has
    /// emitted so far and the rest `R`. With massless beams, `S` carries no more
    /// light-cone momentum than the beam it is emitted against, and any system of
    /// invariant mass `M` and transverse momentum `pT` taking a fraction `x ≤ 1` of
    /// it transfers `t = M² − (M² + pT²)/x ≤ −pT²`; transverse balance gives `S`
    /// and `R` the same `pT`. So a side that is a single leg held above `pT_min`
    /// bounds the line at `|t| ≥ pT_min²`, whichever end the chain is drawn from.
    ///
    /// `bound` receives a side's outgoing-leg slots as a bitmask and returns that
    /// square for a single leg (zero for a leg with no transverse-momentum
    /// threshold) and `None` for a composite side, which bounds nothing on its
    /// own. Where either side is a single leg, the rung's bound becomes the
    /// smaller of its current one and the larger proven square, and is dropped
    /// where that is zero. A rung with two composite sides keeps its bound as a
    /// scale, and a rung with no bound is left without one.
    ///
    /// The bound narrows the channel's support, so a bound the cuts do not prove
    /// removes accepted configurations from this channel. A single uncut leg
    /// emitted off a beam — a `b` from `g → b b̄` with no `ptb` — then reaches
    /// transfers far below another leg's threshold, and the configurations there
    /// fall to whichever other channels happen to cover them, as rare heavy
    /// weights.
    pub fn with_side_transfer_bounds(mut self, bound: &dyn Fn(u64) -> Option<F>) -> Self {
        let full = if self.n_out >= 64 {
            u64::MAX
        } else {
            (1u64 << self.n_out) - 1
        };
        if let ChannelTopology::Spine(spine) = &mut self.topology {
            let mut side = 0u64;
            for rung in &mut spine.rungs {
                side |= node_mask(&rung.emitted);
                let proven = [bound(side), bound(full & !side)]
                    .into_iter()
                    .flatten()
                    .reduce(|a, b| if b > a { b } else { a });
                if let (Some(cap), Some(proven)) = (rung.t_max_cap, proven) {
                    let limit = if proven < -cap { proven } else { -cap };
                    rung.t_max_cap = (limit > F::zero()).then_some(-limit);
                }
            }
        }
        self
    }

    /// Raise every drawn timelike invariant's lower edge from the kinematic
    /// threshold `(Σ mᵢ)²` to the floor a process's own cuts imply.
    ///
    /// `floor` receives the outgoing-leg slots of a subsystem as a bitmask and
    /// returns a lower bound (GeV²) on that subsystem's invariant mass² over the
    /// accepted region — `Cuts::timelike_floor` is that derivation. The caller owes
    /// a bound that actually holds: one that cuts into the accepted region removes
    /// configurations the integrand needs and biases the estimate.
    ///
    /// The floor enters the draw and its measure alike, so the sampler's weight and
    /// the density stay exact reciprocals; what it changes is where the map puts its
    /// density. A zero-width pole is the case it is for — its logarithmic map
    /// otherwise starts at a fixed absolute floor and spends a tenth of the draw
    /// reaching a kinematic edge no accepted point comes near, mixing zero-weight
    /// and largest-weight draws into one grid cell.
    ///
    /// Configurations below the floor keep a positive density here rather than the
    /// exact zero a support restriction would report. That is consistent, not sloppy:
    /// the same bound that makes the floor admissible says every such configuration
    /// fails the cuts, so it carries integrand zero and its density is never read
    /// against a non-zero contribution.
    pub fn with_timelike_floors(mut self, floor: &dyn Fn(u64) -> F) -> Self {
        match &mut self.topology {
            ChannelTopology::OneBody => {}
            ChannelTopology::Timelike(root) => {
                floor_branch(root, floor);
            }
            ChannelTopology::Spine(spine) => {
                let blobs: Vec<u64> = spine
                    .rungs
                    .iter_mut()
                    .map(|rung| floor_node(&mut rung.emitted, floor))
                    .collect();
                // `R_i` is what the chain has not emitted by rung `i`: the recoil
                // plus every later blob.
                let mut rest = floor_node(&mut spine.recoil, floor);
                for i in (0..spine.rungs.len()).rev() {
                    spine.rungs[i].rest_floor = floor(rest);
                    rest |= blobs[i];
                }
            }
        }
        self
    }

    /// Confine each subsystem invariant a decay chain forces on shell to its
    /// Breit–Wigner window.
    ///
    /// `window` receives the outgoing-leg slots of a subsystem as a bitmask and
    /// returns the range `(s_lo, s_hi)` (GeV²) its invariant is held to, or `None`
    /// for a subsystem no forced line bounds. The draw is the subsystem's own map —
    /// the Breit–Wigner of its resonance — over the window's intersection with the
    /// kinematic range, so no point is spent where the integrand's window cut
    /// rejects it.
    ///
    /// It narrows the channel's *support*, and [`Channel::density`] reports exactly
    /// zero at a configuration whose forced invariant lies outside the window. That
    /// matters where different diagrams force different leg sets (identical
    /// particles across decays): the integrand is non-zero wherever *some* set is
    /// inside its windows, and a channel must not claim density at points it
    /// cannot draw. Where the kinematic range left by the rest of the draw does not
    /// reach the window at all, the draw keeps the full range, and the density
    /// reads the same range at that configuration, so sampler and density agree
    /// there too.
    pub(crate) fn with_forced_windows(mut self, window: &dyn Fn(u64) -> Option<(F, F)>) -> Self {
        match &mut self.topology {
            ChannelTopology::OneBody => {}
            ChannelTopology::Timelike(root) => {
                window_branch(root, window);
            }
            ChannelTopology::Spine(spine) => {
                for rung in &mut spine.rungs {
                    window_node(&mut rung.emitted, window);
                }
                window_node(&mut spine.recoil, window);
            }
        }
        self
    }

    /// Give the 2-body splits `rule` selects a shaped angular map, regulated at
    /// the energies `energy_floor` implies, leaving the other splits isotropic.
    ///
    /// `rule` receives the outgoing-leg slots of a split's two daughters as bitmasks
    /// and names the [`AngleShape`] that split should draw its decay angle with —
    /// measured from the parent's direction of flight — or `None` to leave it
    /// isotropic. `energy_floor` receives a subsystem's slots and returns a lower
    /// bound (GeV) on its CM energy holding at every accepted configuration —
    /// `Cuts::energy_floor` is that derivation — and the draw is confined to the
    /// angles that respect it, since a `1/E` map left to run down to the kinematic
    /// edge spends most of its draws below the transverse-momentum threshold that
    /// rejects them. A split whose parent is at rest in the collision CM (the root
    /// of an all-timelike tree) has no direction of flight and stays isotropic
    /// whatever `rule` says, since every shape reduces to the flat one there.
    ///
    /// The shape and the floors enter the draw and its measure alike, so the
    /// sampler's weight and the density stay exact reciprocals; what they change is
    /// where the map puts its density. Configurations outside the confined window
    /// keep the window's positive density rather than an exact zero, consistently:
    /// the bound that makes the floor admissible says every such configuration
    /// fails the cuts, so its density is never read against a non-zero integrand.
    /// The soft shape applied to a split whose integrand carries no soft
    /// enhancement is a *worse* map, because the weight then varies as `E₁E₂`
    /// where the integrand does not.
    pub(crate) fn with_split_angles(
        mut self,
        rule: &dyn Fn(u64, u64) -> Option<AngleShape>,
        energy_floor: &dyn Fn(u64) -> F,
    ) -> Self {
        match &mut self.topology {
            ChannelTopology::OneBody => {}
            ChannelTopology::Timelike(root) => angle_branch(root, rule, energy_floor),
            ChannelTopology::Spine(spine) => {
                for rung in &mut spine.rungs {
                    angle_node(&mut rung.emitted, rule, energy_floor);
                }
                angle_node(&mut spine.recoil, rule, energy_floor);
            }
        }
        self
    }

    /// Draw the daughters of every split whose two daughters both carry a
    /// finite-width resonance in either order, each with probability ½.
    ///
    /// The ordered draw puts the left daughter on its Breit–Wigner over
    /// `[lo, (√s − μ_r)²]` and the right one over what the left leaves,
    /// `[lo, (√s − √s_l)²]`. Where the parent sits below the sum of the two poles
    /// (`H → ZZ*`), the right daughter cannot reach its pole while the left sits
    /// on its own, so the configurations with the right daughter on shell lie in
    /// the left one's Breit–Wigner tail, at a density orders of magnitude below
    /// the one the matrix element asks for. Drawing either daughter first covers
    /// both halves.
    ///
    /// The split's first coordinate picks the order (the left daughter first
    /// below ½) and, rescaled to the unit interval, draws the first invariant;
    /// the second coordinate draws the other, so the dimension is unchanged. The
    /// density is the mean of the two orders' densities ([`either_order_measure`]),
    /// so the weight stays the exact reciprocal of the density; where one order
    /// alone already covered a configuration, the density there falls by at most
    /// a factor 2.
    pub(crate) fn with_symmetric_pairs(mut self) -> Self {
        match &mut self.topology {
            ChannelTopology::OneBody => {}
            ChannelTopology::Timelike(root) => pair_branch(root),
            ChannelTopology::Spine(spine) => {
                for rung in &mut spine.rungs {
                    pair_node(&mut rung.emitted);
                }
                pair_node(&mut spine.recoil);
            }
        }
        self
    }

    /// How many splits of this channel have two daughters that both carry a
    /// finite-width resonance: the splits
    /// [`with_symmetric_pairs`](Self::with_symmetric_pairs) draws in either order.
    pub(crate) fn resonant_pair_splits(&self) -> usize {
        fn count<F: Real>(node: &Node<F>) -> usize {
            match node {
                Node::Leaf { .. } => 0,
                Node::Branch(b) => count_branch(b),
            }
        }
        fn count_branch<F: Real>(b: &Branch<F>) -> usize {
            usize::from(resonant_pair(b)) + count(&b.left) + count(&b.right)
        }
        match &self.topology {
            ChannelTopology::OneBody => 0,
            ChannelTopology::Timelike(root) => count_branch(root),
            ChannelTopology::Spine(spine) => {
                spine.rungs.iter().map(|r| count(&r.emitted)).sum::<usize>() + count(&spine.recoil)
            }
        }
    }

    /// Reorder the peripheral chain's rungs, `order[i]` naming the rung that moves
    /// into position `i`. The blobs and the recoil are unchanged, so the resulting
    /// channel is a valid map over the same phase space — a *different* map, whose
    /// draws concentrate on a different set of running transfers.
    ///
    /// The derived order is the diagram's own nesting; this is how a run asks for
    /// another one — [`RungOrder::Reversed`](super::maps::RungOrder::Reversed)
    /// applies it — and how a deliberately wrong ordering is built and measured
    /// against the derived one.
    pub fn with_rung_order(mut self, order: &[usize]) -> Self {
        if let ChannelTopology::Spine(spine) = &mut self.topology {
            assert_eq!(order.len(), spine.rungs.len(), "order must name every rung");
            let mut seen = vec![false; order.len()];
            for &i in order {
                assert!(
                    !std::mem::replace(&mut seen[i], true),
                    "order repeats a rung"
                );
            }
            // The remainder mixture belongs to a position in the chain, not to a
            // line: it is set on every rung but the last, whichever line that is.
            let mixed = spine.rungs.iter().any(|r| r.rest_mixed);
            spine.rungs = order.iter().map(|&i| spine.rungs[i].clone()).collect();
            let last = spine.rungs.len() - 1;
            for (i, rung) in spine.rungs.iter_mut().enumerate() {
                rung.rest_mixed = mixed && i < last;
            }
        }
        self
    }

    /// The pole locations `t_mass²` the peripheral rungs draw their transfers
    /// against, in chain order away from beam `0` — after whatever floor the
    /// regulator installed, so they differ from [`t_channels`](Self::t_channels)
    /// wherever it bound. Empty for an all-timelike tree.
    pub fn spine_poles(&self) -> Vec<F> {
        match &self.topology {
            ChannelTopology::Timelike(_) | ChannelTopology::OneBody => Vec::new(),
            ChannelTopology::Spine(spine) => spine.rungs.iter().map(|r| r.t_mass2).collect(),
        }
    }

    /// Drop the fiducial transfer bound from every peripheral rung, leaving the
    /// regulating pole floor in place — the map the bound narrows.
    ///
    /// Production always bounds where a fiducial scale exists. This exists so the
    /// bound's effect can be measured against the same channels without it, on the
    /// same seeds, rather than against a differently-poled map — and so a channel
    /// floored from any pole scale `X` can be built without the bound, as
    /// `from_diagram_regulated(.., X).without_transfer_bound()`, which at
    /// `X = DEFAULT_POLE_SCALE` is the channel [`from_diagram`](Self::from_diagram)
    /// builds.
    pub fn without_transfer_bound(mut self) -> Self {
        if let ChannelTopology::Spine(spine) = &mut self.topology {
            for rung in &mut spine.rungs {
                rung.t_max_cap = None;
            }
        }
        self
    }

    /// Draw every straddling remainder's invariant flat instead of from
    /// [`draw_rest`]'s mixture, leaving the channel otherwise unchanged: for
    /// measuring the mixture against the flat draw on the same diagrams and seeds.
    pub fn with_flat_remainders(mut self) -> Self {
        if let ChannelTopology::Spine(spine) = &mut self.topology {
            for rung in &mut spine.rungs {
                rung.rest_mixed = false;
            }
        }
        self
    }

    /// Draw every straddling remainder from [`draw_rest`]'s mixture, as a chain
    /// derived from a diagram does: for a hand-built ladder under test.
    #[cfg(test)]
    pub(crate) fn with_mixed_remainders(mut self) -> Self {
        if let ChannelTopology::Spine(spine) = &mut self.topology {
            let last = spine.rungs.len() - 1;
            for (i, rung) in spine.rungs.iter_mut().enumerate() {
                rung.rest_mixed = i < last;
            }
        }
        self
    }

    /// The CM beam momenta at energy `sqrt_s`, beam `0` along `+z`.
    fn beams_at(&self, sqrt_s: F) -> [LorentzVector<F>; 2] {
        beam_momenta(sqrt_s, self.beam_masses[0], self.beam_masses[1])
    }

    /// Everything the channel's draw and density read, every float by its exact
    /// bit pattern: two channels with equal identities are the same function of
    /// `(√ŝ, u)` and of `(√ŝ, momenta)`, whatever diagrams they were built from.
    ///
    /// Each struct is destructured whole, so a field added to the map without
    /// being added here does not compile.
    pub(crate) fn map_identity(&self) -> MapIdentity {
        let DiagramChannel {
            sqrt_s,
            n_out,
            beam_masses,
            topology,
            t_channels,
        } = self;
        let mut w = IdentityWords::default();
        w.real(*sqrt_s);
        w.word(*n_out as u64);
        w.real(beam_masses[0]);
        w.real(beam_masses[1]);
        match topology {
            ChannelTopology::OneBody => w.word(2),
            ChannelTopology::Timelike(root) => {
                w.word(0);
                w.branch(root);
            }
            ChannelTopology::Spine(Spine { rungs, recoil }) => {
                w.word(1);
                w.word(rungs.len() as u64);
                for SpineRung {
                    emitted,
                    t_mass2,
                    t_max_cap,
                    rest_floor,
                    rest_mixed,
                } in rungs
                {
                    w.node(emitted);
                    w.real(*t_mass2);
                    w.option_real(*t_max_cap);
                    w.real(*rest_floor);
                    w.word(u64::from(*rest_mixed));
                }
                w.node(recoil);
            }
        }
        w.word(t_channels.len() as u64);
        for TChannel { mass, width } in t_channels {
            w.real(*mass);
            w.real(*width);
        }
        MapIdentity(w.0)
    }
}

/// A channel's [`DiagramChannel::map_identity`]: equal exactly when two channels
/// sample and weigh every point alike.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MapIdentity(Vec<u64>);

/// The word stream a [`MapIdentity`] is built from. Every variant writes a tag
/// and every sequence its length, so no two structures share a stream.
#[derive(Default)]
struct IdentityWords(Vec<u64>);

impl IdentityWords {
    fn word(&mut self, w: u64) {
        self.0.push(w);
    }

    /// A float by its decomposition, which tells `−0` from `+0` and is exact.
    fn real<F: Real>(&mut self, x: F) {
        let (mantissa, exponent, sign) = x.integer_decode();
        self.0.push(mantissa);
        self.0.push(exponent as u64);
        self.0.push(sign as u64);
    }

    fn option_real<F: Real>(&mut self, x: Option<F>) {
        match x {
            None => self.word(0),
            Some(x) => {
                self.word(1);
                self.real(x);
            }
        }
    }

    fn node<F: Real>(&mut self, node: &Node<F>) {
        match node {
            Node::Leaf { slot, mass } => {
                self.word(0);
                self.word(*slot as u64);
                self.real(*mass);
            }
            Node::Branch(b) => {
                self.word(1);
                self.branch(b);
            }
        }
    }

    fn branch<F: Real>(&mut self, branch: &Branch<F>) {
        let Branch {
            left,
            right,
            mu,
            mask,
            shape,
            floor,
            resonance,
            window,
            angle,
            either_first,
        } = branch;
        self.node(left);
        self.node(right);
        self.real(*mu);
        self.word(*mask);
        self.word(*shape as u64);
        self.word((*shape >> 64) as u64);
        self.real(*floor);
        match resonance {
            None => self.word(0),
            Some(Resonance { mass, width }) => {
                self.word(1);
                self.real(*mass);
                self.real(*width);
            }
        }
        match window {
            None => self.word(0),
            Some((lo, hi)) => {
                self.word(1);
                self.real(*lo);
                self.real(*hi);
            }
        }
        match angle {
            AngleMap::Isotropic => self.word(0),
            AngleMap::Shaped { shape, floors } => {
                self.word(match shape {
                    AngleShape::Windowed => 1,
                    AngleShape::Soft => 2,
                });
                self.real(floors.0);
                self.real(floors.1);
            }
        }
        self.word(u64::from(*either_first));
    }
}

impl<F: Real> DiagramChannel<F> {
    /// Draw the point at `u`, reporting each coordinate's role to `roles` as
    /// the walk reads it.
    fn walk(&self, sqrt_s: F, u: &[F], roles: &mut impl RoleSink) -> PhaseSpacePoint<F> {
        let s = sqrt_s * sqrt_s;
        let mut walk = Walk {
            roles,
            decay: false,
        };
        let total = LorentzVector::new(sqrt_s, F::zero(), F::zero(), F::zero());
        let mut slots: Vec<Option<LorentzVector<F>>> = vec![None; self.n_out];
        let mut cursor = 0usize;
        // Accumulated as the walk draws, from the drawn invariants rather than from
        // the momenta they produce — an independent computation of the same
        // Jacobian `density_at` reconstructs, so the two agreeing is a check.
        let mut weight = F::one();
        match &self.topology {
            ChannelTopology::OneBody => slots[0] = Some(total),
            ChannelTopology::Timelike(root) => sample_branch(
                root,
                s,
                total,
                u,
                &mut cursor,
                &mut slots,
                &mut weight,
                &mut walk,
            ),
            ChannelTopology::Spine(spine) => sample_spine(
                spine,
                s,
                &self.beams_at(sqrt_s),
                total,
                u,
                &mut cursor,
                &mut slots,
                &mut weight,
                &mut walk,
            ),
        }
        // A decomposition is only a parametrisation of the same phase space if it
        // consumes exactly its own dimension: a chain that dropped a rung's azimuth,
        // or drew a running remainder's invariant that the kinematics had already
        // fixed, would still produce momenta and would be integrating a different
        // volume. Cheap enough to assert on every draw a debug build makes.
        debug_assert_eq!(
            cursor,
            self.ndim(),
            "the walk consumed {cursor} coordinates, not the {} the map declares",
            self.ndim()
        );
        let momenta: Vec<LorentzVector<F>> = slots
            .into_iter()
            .map(|m| m.expect("every outgoing slot is filled"))
            .collect();
        PhaseSpacePoint { momenta, weight }
    }
}

/// Where the walk is in the topology, and who hears each coordinate's role.
struct Walk<'r, R: RoleSink> {
    roles: &'r mut R,
    /// Inside an s-channel subsystem's decay rather than at the core.
    decay: bool,
}

impl<R: RoleSink> Walk<'_, R> {
    #[inline(always)]
    fn take_angle(&mut self, core: CoordRole, decay: CoordRole) {
        self.roles.take(if self.decay { decay } else { core });
    }

    /// The walk one level down, into a subsystem's decay.
    fn decay(&mut self) -> Walk<'_, R> {
        Walk {
            roles: &mut *self.roles,
            decay: true,
        }
    }
}

impl<F: Real> ScaledChannel<F> for DiagramChannel<F> {
    fn sample_at(&self, sqrt_s: F, u: &[F]) -> PhaseSpacePoint<F> {
        self.walk(sqrt_s, u, &mut ())
    }

    fn density_at(&self, sqrt_s: F, momenta: &[LorentzVector<F>]) -> F {
        let mut memo = SubsystemMemo::new(self.n_out);
        memo.next_point();
        self.density_at_memo(sqrt_s, momenta, &mut memo)
    }

    fn density_at_memo(
        &self,
        sqrt_s: F,
        momenta: &[LorentzVector<F>],
        memo: &mut SubsystemMemo<F>,
    ) -> F {
        let s = sqrt_s * sqrt_s;
        let jac = match &self.topology {
            ChannelTopology::OneBody => F::one(),
            ChannelTopology::Timelike(root) => branch_jacobian(root, s, momenta, memo),
            ChannelTopology::Spine(spine) => {
                spine_jacobian(spine, s, &self.beams_at(sqrt_s), momenta, memo)
            }
        };
        F::one() / jac
    }
}

impl<F: Real> PhaseSpaceMap<F> for DiagramChannel<F> {
    fn ndim(&self) -> usize {
        if self.n_out == 1 {
            return 0;
        }
        3 * self.n_out - 4
    }

    fn sample(&self, u: &[F]) -> PhaseSpacePoint<F> {
        self.sample_at(self.sqrt_s, u)
    }

    /// The roles in the order the walk reads its coordinates: each split's
    /// invariants, then its polar angle and azimuth, at the core of the
    /// topology or in an s-channel subsystem's decay; a t-channel rung's
    /// transfer and azimuth.
    fn coordinate_roles(&self) -> Vec<CoordRole> {
        let mut roles = Vec::with_capacity(self.ndim());
        let half = F::one() / (F::one() + F::one());
        self.walk(self.sqrt_s, &vec![half; self.ndim()], &mut roles);
        roles
    }
}

impl<F: Real> Channel<F> for DiagramChannel<F> {
    fn density(&self, momenta: &[LorentzVector<F>]) -> F {
        ScaledChannel::density_at(self, self.sqrt_s, momenta)
    }

    fn density_memo(&self, momenta: &[LorentzVector<F>], memo: &mut SubsystemMemo<F>) -> F {
        self.density_at_memo(self.sqrt_s, momenta, memo)
    }
}

// ── Tree construction ────────────────────────────────────────────────────────

/// The set of outgoing-leg slots a timelike (s-channel) internal line bounds, as a
/// bitmask over `0..n_out`. `None` for a spacelike (t-channel) transfer, for the
/// s-channel core (whose subsystem is the whole final state), and for a line that
/// bounds a single leg rather than a composite subsystem.
///
/// The stored `momentum` is not a plain "which externals sit on this side"
/// indicator: feyngraph routes momenta by eliminating the highest-indexed
/// external through global conservation, so a stored coefficient vector is the
/// signed combination for the cut side *away from* that external. Its raw beam
/// coefficients are therefore gauge-dependent and cannot be read as "is this the
/// beam side". The convention-robust classifier is the beam content of the cut: a
/// genuine final-state s-channel subsystem is the side of the cut carrying *no*
/// beam. That zero-beam side is the stored side when the stored coefficients touch
/// no beam, and the complementary final-state set when they touch every beam (the
/// non-prefix case the elimination produces). A cut whose two sides each carry a
/// beam is a spacelike momentum transfer and bounds no subsystem here.
fn subsystem_mask(momentum: &[i8], n_in: usize, n_ext: usize) -> Option<u64> {
    let n_out = n_ext - n_in;
    let beams = momentum[..n_in].iter().filter(|&&c| c != 0).count();
    let mut stored = 0u64;
    for (bit, &c) in momentum[n_in..n_ext].iter().enumerate() {
        if c != 0 {
            stored |= 1 << bit;
        }
    }
    let full = if n_out >= 64 {
        u64::MAX
    } else {
        (1u64 << n_out) - 1
    };
    let subsystem = if beams == 0 {
        stored
    } else if beams == n_in {
        full & !stored
    } else {
        return None;
    };
    let count = subsystem.count_ones() as usize;
    if count >= 2 && count < n_out {
        Some(subsystem)
    } else {
        None
    }
}

fn build_root<F: Real>(
    n_out: usize,
    masses: &[F],
    subsystems: &[u64],
    resonances: &BTreeMap<u64, Resonance<F>>,
) -> Branch<F> {
    let universe = if n_out >= 64 {
        u64::MAX
    } else {
        (1u64 << n_out) - 1
    };
    match build_node(universe, masses, subsystems, resonances) {
        Node::Branch(b) => *b,
        Node::Leaf { .. } => unreachable!("the full outgoing set has at least two legs"),
    }
}

/// Build the subtree spanning the outgoing-leg set `mask`.
fn build_node<F: Real>(
    mask: u64,
    masses: &[F],
    subsystems: &[u64],
    resonances: &BTreeMap<u64, Resonance<F>>,
) -> Node<F> {
    if mask.count_ones() == 1 {
        let slot = mask.trailing_zeros() as usize;
        return Node::Leaf {
            slot,
            mass: masses[slot],
        };
    }

    // Children: the maximal candidate sets strictly inside `mask`. Candidates are
    // the diagram subsystems plus every singleton; a set is maximal when no other
    // candidate strictly inside `mask` contains it. For a tree diagram these
    // partition `mask`.
    let mut candidates: Vec<u64> = subsystems
        .iter()
        .copied()
        .filter(|&s| s != mask && s & mask == s)
        .collect();
    for i in 0..64 {
        let bit = 1u64 << i;
        if mask & bit != 0 {
            candidates.push(bit);
        }
    }
    let mut children: Vec<u64> = candidates
        .iter()
        .copied()
        .filter(|&c| {
            !candidates
                .iter()
                .any(|&other| other != c && other != mask && c & other == c)
        })
        .collect();
    children.sort_unstable();
    children.dedup();

    let child_nodes: Vec<Node<F>> = children
        .iter()
        .map(|&c| build_node(c, masses, subsystems, resonances))
        .collect();

    let resonance = resonances.get(&mask).copied();
    binarize(child_nodes, resonance)
}

/// Fold a vertex's children into a binary chain. A 2-body vertex maps directly; a
/// higher vertex becomes a right-leaning caterpillar whose interior branches carry
/// an auxiliary invariant (no propagator pole). The outermost branch carries the
/// subsystem's own resonance, since its invariant is the subsystem mass.
fn binarize<F: Real>(mut children: Vec<Node<F>>, resonance: Option<Resonance<F>>) -> Node<F> {
    assert!(
        children.len() >= 2,
        "a composite subsystem splits in two or more"
    );
    let left = children.remove(0);
    let right = if children.len() == 1 {
        children.remove(0)
    } else {
        binarize(children, None)
    };
    let mu = left.mu() + right.mu();
    let mask = node_mask(&left) | node_mask(&right);
    let shape = shape_of(&left, &right);
    Node::Branch(Box::new(Branch {
        left,
        right,
        mu,
        mask,
        shape,
        floor: F::zero(),
        resonance,
        window: None,
        angle: AngleMap::Isotropic,
        either_first: false,
    }))
}

/// The outgoing-leg slots a node spans.
fn node_mask<F: Real>(node: &Node<F>) -> u64 {
    match node {
        Node::Leaf { slot, .. } => 1u64 << *slot,
        Node::Branch(b) => b.mask,
    }
}

/// Serialise a subtree's leaf slots and bracketing — everything
/// [`subtree_momentum`] reads, and nothing else, so two subtrees summing the same
/// legs the same way agree here even when their poles, floors or masses differ.
fn shape_bytes<F: Real>(node: &Node<F>, out: &mut Vec<u8>) {
    match node {
        Node::Leaf { slot, .. } => {
            out.push(b'L');
            out.extend_from_slice(&(*slot as u64).to_le_bytes());
        }
        Node::Branch(b) => {
            out.push(b'(');
            shape_bytes(&b.left, out);
            shape_bytes(&b.right, out);
            out.push(b')');
        }
    }
}

/// A subtree's structural fingerprint: the 128-bit prefix of SHA-256 over
/// [`shape_bytes`].
///
/// The memo compares this rather than the serialisation itself, which turns a
/// lookup into one integer comparison; two structurally different subtrees
/// colliding is a `2^-128` event, and the alternative — keying on the leg mask
/// alone — would silently hand one channel another's summation order. Computed
/// once per branch at construction, so the digest's cost is not on any hot path.
fn shape_of<F: Real>(left: &Node<F>, right: &Node<F>) -> u128 {
    let mut bytes = vec![b'('];
    shape_bytes(left, &mut bytes);
    shape_bytes(right, &mut bytes);
    bytes.push(b')');
    let digest = Sha256::digest(&bytes);
    u128::from_le_bytes(digest[..16].try_into().expect("SHA-256 is 32 bytes"))
}

/// Install `floor`'s bound on `branch` and on every composite node beneath it,
/// returning the outgoing-leg slots the subtree spans.
fn floor_branch<F: Real>(branch: &mut Branch<F>, floor: &dyn Fn(u64) -> F) -> u64 {
    let mask = floor_node(&mut branch.left, floor) | floor_node(&mut branch.right, floor);
    branch.floor = floor(mask);
    mask
}

/// [`floor_branch`] over a node; a leaf has a fixed invariant and takes no floor.
fn floor_node<F: Real>(node: &mut Node<F>, floor: &dyn Fn(u64) -> F) -> u64 {
    match node {
        Node::Leaf { slot, .. } => 1u64 << *slot,
        Node::Branch(b) => floor_branch(b, floor),
    }
}

/// Install `window`'s range on every composite node beneath `branch`, returning
/// the outgoing-leg slots the subtree spans. The branch itself is left alone: a
/// caller reaches it as a node, except the root, whose invariant is the fixed
/// collision energy and is never drawn.
fn window_branch<F: Real>(branch: &mut Branch<F>, window: &dyn Fn(u64) -> Option<(F, F)>) -> u64 {
    window_node(&mut branch.left, window) | window_node(&mut branch.right, window)
}

fn window_node<F: Real>(node: &mut Node<F>, window: &dyn Fn(u64) -> Option<(F, F)>) -> u64 {
    match node {
        Node::Leaf { slot, .. } => 1u64 << *slot,
        Node::Branch(b) => {
            let mask = window_branch(b, window);
            b.window = window(mask);
            mask
        }
    }
}

fn angle_branch<F: Real>(
    branch: &mut Branch<F>,
    rule: &dyn Fn(u64, u64) -> Option<AngleShape>,
    energy_floor: &dyn Fn(u64) -> F,
) {
    let (left, right) = (node_mask(&branch.left), node_mask(&branch.right));
    branch.angle = match rule(left, right) {
        None => AngleMap::Isotropic,
        // A subsystem's energy is at least its mass, whatever the cuts say.
        Some(shape) => AngleMap::Shaped {
            shape,
            floors: (
                energy_floor(left).max(branch.left.mu()),
                energy_floor(right).max(branch.right.mu()),
            ),
        },
    };
    angle_node(&mut branch.left, rule, energy_floor);
    angle_node(&mut branch.right, rule, energy_floor);
}

fn angle_node<F: Real>(
    node: &mut Node<F>,
    rule: &dyn Fn(u64, u64) -> Option<AngleShape>,
    energy_floor: &dyn Fn(u64) -> F,
) {
    if let Node::Branch(b) = node {
        angle_branch(b, rule, energy_floor);
    }
}

/// Whether both daughters of `branch` are subsystems drawn on a finite-width
/// Breit–Wigner.
fn resonant_pair<F: Real>(branch: &Branch<F>) -> bool {
    match (&branch.left, &branch.right) {
        (Node::Branch(l), Node::Branch(r)) => {
            bw_scale(l.resonance).is_some() && bw_scale(r.resonance).is_some()
        }
        _ => false,
    }
}

fn pair_branch<F: Real>(branch: &mut Branch<F>) {
    branch.either_first = resonant_pair(branch);
    pair_node(&mut branch.left);
    pair_node(&mut branch.right);
}

fn pair_node<F: Real>(node: &mut Node<F>) {
    if let Node::Branch(b) = node {
        pair_branch(b);
    }
}

/// Append a scalar's exact `(mantissa, exponent, sign)` decomposition, so two keys
/// compare equal only for bit-identical values.
fn key_scalar<F: Real>(x: F, out: &mut String) {
    let (mantissa, exponent, sign) = x.integer_decode();
    out.push_str(&mantissa.to_string());
    out.push(':');
    out.push_str(&exponent.to_string());
    out.push(':');
    out.push_str(&sign.to_string());
}

fn key_node<F: Real>(node: &Node<F>, out: &mut String) {
    match node {
        Node::Leaf { slot, mass } => {
            out.push_str("L(");
            out.push_str(&slot.to_string());
            out.push(',');
            key_scalar(*mass, out);
            out.push(')');
        }
        Node::Branch(b) => key_branch(b, out),
    }
}

fn key_branch<F: Real>(branch: &Branch<F>, out: &mut String) {
    out.push_str("B(");
    key_scalar(branch.mu, out);
    out.push(',');
    key_scalar(branch.floor, out);
    out.push(',');
    match branch.resonance {
        None => out.push('-'),
        Some(r) => {
            out.push_str("R(");
            key_scalar(r.mass, out);
            out.push(',');
            key_scalar(r.width, out);
            out.push(')');
        }
    }
    out.push(',');
    if let Some((lo, hi)) = branch.window {
        out.push_str("F(");
        key_scalar(lo, out);
        out.push(',');
        key_scalar(hi, out);
        out.push_str("),");
    }
    if let AngleMap::Shaped {
        shape,
        floors: (e1, e2),
    } = branch.angle
    {
        out.push_str(match shape {
            AngleShape::Windowed => "W(",
            AngleShape::Soft => "S(",
        });
        key_scalar(e1, out);
        out.push(',');
        key_scalar(e2, out);
        out.push_str("),");
    }
    if branch.either_first {
        out.push_str("E,");
    }
    key_node(&branch.left, out);
    out.push(',');
    key_node(&branch.right, out);
    out.push(')');
}

fn collect_resonances<F: Real>(branch: &Branch<F>, out: &mut Vec<Resonance<F>>) {
    if let Some(r) = branch.resonance {
        out.push(r);
    }
    if let Node::Branch(b) = &branch.left {
        collect_resonances(b, out);
    }
    if let Node::Branch(b) = &branch.right {
        collect_resonances(b, out);
    }
}

fn collect_node_resonances<F: Real>(node: &Node<F>, out: &mut Vec<Resonance<F>>) {
    if let Node::Branch(b) = node {
        collect_resonances(b, out);
    }
}

/// Split the outgoing legs across a spacelike line into `(emitted, recoil)` masks,
/// `emitted` on beam `0`'s side. The stored `momentum` marks the externals on one
/// side of the cut (feyngraph's routing sign-decorates them, so only the nonzero
/// pattern is read); a spacelike line carries exactly one beam on that side. The
/// emitted subsystem is the outgoing legs sharing beam `0`'s side.
fn spine_partition(momentum: &[i8], n_in: usize, n_ext: usize) -> (u64, u64) {
    let n_out = n_ext - n_in;
    let full = (1u64 << n_out) - 1;
    let stored_has_beam0 = momentum[0] != 0;
    let mut stored_out = 0u64;
    for (bit, &c) in momentum[n_in..n_ext].iter().enumerate() {
        if c != 0 {
            stored_out |= 1 << bit;
        }
    }
    let emitted = if stored_has_beam0 {
        stored_out
    } else {
        full & !stored_out
    };
    (emitted, full & !emitted)
}

/// Fraction of the pole scale left under a rung's propagator pole.
///
/// Where the scale is a fiducial bound, the bound is what shapes the draw, so the
/// pole only has to be far enough below it to leave the propagator map essentially
/// bare `1/|t|` over the window, and far enough above the scale at which a massless
/// transfer's upper edge is a cancelling difference of large quantities for the
/// draw to be well posed at all on a configuration the bound could not narrow.
/// Three orders below the bound sits between those.
const POLE_FRACTION_OF_FIDUCIAL_SCALE: f64 = 1e-3;

/// The pole scale (GeV²) a rung is floored from when the cuts supply no fiducial
/// scale, giving a pole floor of `POLE_FRACTION_OF_FIDUCIAL_SCALE` times this.
///
/// It is a sampling choice and never a bound: the floor moves the density the
/// transfer is drawn from, not the support, so any positive value is unbiased and
/// the value is chosen for variance. Measured as the relative per-draw variance of
/// plain Monte Carlo over the production channel set (remainders on
/// [`draw_rest`]'s mixture), eight seeds of `2·10⁶`, at scales `1`, `10²`, `10³`,
/// `10⁴` and `10⁵ GeV²`:
///
/// * `u c → e⁺e⁻ u c` (`QCD = 0`, `√ŝ = 1 TeV`, `mmjj > 300`, `mmll > 50`):
///   `1.04e3`, `606`, `433`, `355`, `784`;
/// * `e⁺e⁻ → e⁺e⁻ µ⁺µ⁻` (`√ŝ = 500 GeV`, `mmll > 50`): `337`, `224`, `174`,
///   `124`, `84`;
/// * `u u → e⁺e⁻ u u` at the `γγ → ℓℓ` corner of a DY generation (`√ŝ = 1047 GeV`,
///   `mℓℓ > 50`, quark `pT > 2 GeV`, `4·10⁵` draws): `620`, `356`, `273`, `664`,
///   `2.4e3`, with the corner's own weight at `1.6e3` times the mean at `10³` and
///   `9.9e3` at `10⁴` — a lepton line `0.66 GeV²` off shell there sits under a
///   `10 GeV²` floor.
///
/// `10³ GeV²` — a pole floor of `1 GeV²` — costs the first two a factor of
/// `1.2–1.4` against `10⁴` (the second `2.1` against its best, at `10⁵`) and
/// gains the third `2.4` in variance and `6` in the corner's weight. Every
/// scale's σ agreed with the others, and on the second process with flat RAMBO.
/// The floor sits seven orders above a massless edge's rounding noise
/// (`~4e-8 GeV²` at `ŝ = 2.5·10⁵ GeV²`).
const DEFAULT_POLE_SCALE: f64 = 1e3;

/// Order a diagram's spacelike lines into a chain of rungs, or report that they do
/// not form one.
///
/// `spacelike` gives, per spacelike line, the outgoing legs it leaves on beam `0`'s
/// side (`S_k`) and its propagator mass². For a tree diagram those sides are totally
/// ordered by strict inclusion, so sorting them by size is sorting them along the
/// chain, and rung `i` emits `B_i = S_i \ S_{i-1}` with the recoil left over. Two
/// sides that are equal or incomparable would mean the lines are not a path — no
/// rung ordering exists then, and the caller falls back to the all-timelike tree
/// rather than picking one arbitrarily.
fn spine_chain<F: Real>(
    spacelike: &[(u64, F)],
    n_out: usize,
    fiducial_scale: F,
    masses: &[F],
    subsystems: &[u64],
    resonances: &BTreeMap<u64, Resonance<F>>,
) -> Option<Spine<F>> {
    let full = (1u64 << n_out) - 1;
    let mut sides: Vec<(u64, F)> = spacelike.to_vec();
    sides.sort_by_key(|&(mask, _)| mask.count_ones());
    for w in sides.windows(2) {
        if w[0].0.count_ones() == w[1].0.count_ones() || w[0].0 & w[1].0 != w[0].0 {
            return None;
        }
    }
    let bounded = fiducial_scale > F::zero();
    let pole_scale = if bounded {
        fiducial_scale
    } else {
        cast(DEFAULT_POLE_SCALE)
    };
    let pole_floor = pole_scale * cast(POLE_FRACTION_OF_FIDUCIAL_SCALE);
    let mut rungs = Vec::with_capacity(sides.len());
    let mut previous = 0u64;
    for (i, &(side, m2)) in sides.iter().enumerate() {
        let blob = side & !previous;
        if blob == 0 {
            return None;
        }
        rungs.push(SpineRung {
            emitted: build_node(blob, masses, subsystems, resonances),
            t_mass2: m2.max(pole_floor),
            t_max_cap: bounded.then(|| -fiducial_scale),
            rest_floor: F::zero(),
            rest_mixed: i + 1 < sides.len(),
        });
        previous = side;
    }
    let recoil_mask = full & !previous;
    if recoil_mask == 0 {
        return None;
    }
    Some(Spine {
        rungs,
        recoil: build_node(recoil_mask, masses, subsystems, resonances),
    })
}

// ── Sampling & Jacobian ──────────────────────────────────────────────────────
//
// The draw and the Jacobians take one point per lane. A comparison on a drawn or
// rebuilt quantity is a lane mask, and the two paths it chooses between are
// joined by [`pick`]. What a channel was built with (its resonances, windows,
// floors, angle shapes, which daughter draws first) is the same in every lane,
// so it stays an ordinary branch.

/// A lane mask of the scalar field `F`.
type LaneMask<F> = <F as Lanewise>::Mask;

/// A value with one entry per lane that a mask can choose between.
trait Pick<F: Real>: Sized {
    /// `a` where `m` is set, `b` elsewhere.
    fn select(m: LaneMask<F>, a: Self, b: Self) -> Self;
}

impl<F: Real> Pick<F> for F {
    #[inline(always)]
    fn select(m: LaneMask<F>, a: Self, b: Self) -> Self {
        <F as Lanewise>::select(m, a, b)
    }
}

impl<F: Real> Pick<F> for LorentzVector<F> {
    #[inline(always)]
    fn select(m: LaneMask<F>, a: Self, b: Self) -> Self {
        LorentzVector::new(
            F::select(m, a.e(), b.e()),
            F::select(m, a.px(), b.px()),
            F::select(m, a.py(), b.py()),
            F::select(m, a.pz(), b.pz()),
        )
    }
}

impl<F: Real, const N: usize> Pick<F> for [F; N] {
    #[inline(always)]
    fn select(m: LaneMask<F>, a: Self, b: Self) -> Self {
        std::array::from_fn(|i| F::select(m, a[i], b[i]))
    }
}

impl<F: Real, A: Pick<F>, B: Pick<F>> Pick<F> for (A, B) {
    #[inline(always)]
    fn select(m: LaneMask<F>, a: Self, b: Self) -> Self {
        (A::select(m, a.0, b.0), B::select(m, a.1, b.1))
    }
}

impl<F: Real, A: Pick<F>, B: Pick<F>, C: Pick<F>> Pick<F> for (A, B, C) {
    #[inline(always)]
    fn select(m: LaneMask<F>, a: Self, b: Self) -> Self {
        (
            A::select(m, a.0, b.0),
            B::select(m, a.1, b.1),
            C::select(m, a.2, b.2),
        )
    }
}

/// [`Lanewise::select_with`] for any [`Pick`] value: `a()` alone where every lane
/// of `m` is set, `b()` alone where none is, both and a select on a mixed mask.
/// At `f64` it is the `if`/`else` it replaces. Both arms may run, so they must be
/// pure.
#[inline(always)]
fn pick<F: Real, T: Pick<F>>(m: LaneMask<F>, a: impl FnOnce() -> T, b: impl FnOnce() -> T) -> T {
    if m.all() {
        a()
    } else if !m.any() {
        b()
    } else {
        T::select(m, a(), b())
    }
}

/// The lanes where `x` is `±∞`.
#[inline(always)]
fn infinite_mask<F: Real>(x: F) -> LaneMask<F> {
    !(x.finite_mask() | x.nan_mask())
}

/// The lanes of a Jacobian walk that have stopped at an infinite factor (density
/// zero), with the value each returns. A scalar walk returns at that factor; a
/// lane walk carries on for the other lanes and returns when every lane has
/// stopped, and [`finish`](Self::finish) gives each stopped lane its own value.
#[derive(Clone, Copy)]
struct Stops<F: Real> {
    dead: LaneMask<F>,
    value: F,
}

impl<F: Real> Stops<F> {
    fn none() -> Self {
        Stops {
            dead: LaneMask::<F>::splat(false),
            value: F::infinity(),
        }
    }

    /// Stop the lanes of `hit` that are still running, at `value`. Whether every
    /// lane has now stopped, in which case the walk returns
    /// [`value`](Self::value).
    #[inline(always)]
    fn stop(&mut self, hit: LaneMask<F>, value: F) -> bool {
        if !hit.any() {
            return false;
        }
        let fresh = hit & !self.dead;
        self.value = F::select(fresh, value, self.value);
        self.dead = self.dead | fresh;
        self.dead.all()
    }

    /// `f` on the running lanes and each stopped lane's own value elsewhere.
    #[inline(always)]
    fn finish(self, f: F) -> F {
        if self.dead.any() {
            F::select(self.dead, self.value, f)
        } else {
            f
        }
    }
}

/// CM momentum magnitude of a 2-body split of invariant `s` into masses² `sl`,`sr`.
fn p_star<F: Real>(s: F, sqrt_s: F, sl: F, sr: F) -> F {
    let two = F::one() + F::one();
    kallen(s, sl, sr).max(F::zero()).sqrt() / (two * sqrt_s)
}

/// The 2-body LIPS factor `R_2 = π|p*|/√s`.
fn r2_factor<F: Real>(s: F, sqrt_s: F, sl: F, sr: F) -> F {
    F::select_with(
        sqrt_s.gt_mask(F::zero()),
        || F::PI() * p_star(s, sqrt_s, sl, sr) / sqrt_s,
        F::zero,
    )
}

/// Boost a vector out of the rest frame of a system whose lab momentum is `p_lab`
/// and whose invariant mass² is `s`.
///
/// The Lorentz factor is taken as `γ = E/√s`, not from `1/√(1−β²)`. The latter
/// forms `1 − |p⃗|²/E²`, which retains only the digits by which the system is off
/// its own light cone: a low-mass subsystem carried at `γ ~ 10³` — a lepton pair
/// drawn near the bottom of its invariant range — loses ten of them, and its
/// daughters then fail to sum back to it at the `1e-11` level, which propagates
/// into every invariant a density rebuilds downstream. With `γ = E/√s` the
/// rest-frame total `(√s, 0⃗)` maps back onto `p_lab` identically instead.
///
/// A degenerate system (`E → 0`, `s → 0`, or numerically superluminal) is left
/// unboosted: it sits at the phase-space boundary where the weight already
/// vanishes, so it is enough to keep the momenta finite.
fn boost_from_rest<F: Real>(
    v: LorentzVector<F>,
    p_lab: LorentzVector<F>,
    s: F,
) -> LorentzVector<F> {
    let e = p_lab.e();
    let mut boosted = e.gt_mask(F::zero()) & s.gt_mask(F::zero());
    if !boosted.any() {
        return v;
    }
    let beta = [p_lab.px() / e, p_lab.py() / e, p_lab.pz() / e];
    let b2 = beta[0] * beta[0] + beta[1] * beta[1] + beta[2] * beta[2];
    boosted = boosted & !b2.ge_mask(F::one());
    if !boosted.any() {
        return v;
    }
    let gamma = e / s.sqrt();
    boosted = boosted & gamma.ge_mask(F::one());
    if !boosted.any() {
        return v;
    }
    pick(
        boosted,
        || {
            let bp = beta[0] * v.px() + beta[1] * v.py() + beta[2] * v.pz();
            let coef = gamma * gamma / (gamma + F::one()) * bp + gamma * v.e();
            LorentzVector::new(
                gamma * (v.e() + bp),
                v.px() + coef * beta[0],
                v.py() + coef * beta[1],
                v.pz() + coef * beta[2],
            )
        },
        || v,
    )
}

/// [`boost_from_rest`] inverted: a lab-frame vector into the rest frame of a system
/// with lab momentum `p_lab` and invariant mass² `s`.
fn boost_to_rest<F: Real>(v: LorentzVector<F>, p_lab: LorentzVector<F>, s: F) -> LorentzVector<F> {
    let reflected = LorentzVector::new(p_lab.e(), -p_lab.px(), -p_lab.py(), -p_lab.pz());
    boost_from_rest(v, reflected, s)
}

/// The Breit–Wigner scale `(m², mΓ)` a resonance imposes on its invariant draw,
/// or `None` when the line carries no finite-width pole (`mΓ ≤ 0`) — a zero-width
/// or massless line, whose rise is handled by [`log_scale`] instead. The pole is
/// the channel's, the same in every lane.
fn bw_scale<F: Real>(res: Option<Resonance<F>>) -> Option<(F, F)> {
    let r = res?;
    let mg = r.mass * r.width;
    if mg.gt_mask(F::zero()).uniform() {
        Some((r.mass * r.mass, mg))
    } else {
        None
    }
}

/// Absolute floor (GeV²) on the shifted invariant `t = s − m²` below which a
/// zero-width pole's `1/t` rise is no longer chased, mirroring the `10/stot` term
/// of MadEvent's `set_peaks` (`myamp.f`). A massless pole has no kinematic lower
/// edge of its own, so without a floor the log map has no normalisable lower
/// limit.
const LOG_MAP_FLOOR_GEV2: f64 = 10.0;
/// Fraction of the draw spent covering `[t_lo, t0]` — the region below the log
/// map's floor — linearly, so the map keeps full support and the estimator stays
/// unbiased. MadEvent reserves the same tenth of its grid bins (`ngd = ng − 0.9·ng`
/// in `setgrid`, `dsample.f`) to reach down past `xo`.
const LOG_MAP_TAIL_FRACTION: f64 = 0.1;

/// The logarithmic map a **zero-width** timelike line imposes on its invariant
/// draw, in the shifted variable `t = s − m²`.
#[derive(Clone, Copy, Debug)]
struct LogMap<F: Real> {
    /// Pole location `m²`; the draw is logarithmic in `t = s − m²`.
    m2: F,
    /// Kinematic lower edge `lo − m²`.
    t_lo: F,
    /// Where the logarithmic piece starts: `max(t_lo, floor)`.
    t0: F,
    /// Upper edge `hi − m²`.
    t_hi: F,
    /// Share of `x` spent covering `[t_lo, t0]` linearly. Zero when the kinematic
    /// edge already sits at or above the floor, in which case there is no
    /// sub-floor region and the logarithmic piece takes the whole draw — the
    /// linear piece would otherwise be a zero-width interval carrying zero
    /// measure, collapsing the weight.
    frac: F,
    /// The lanes the map applies to; the others take the flat draw, and their
    /// fields are not read.
    on: LaneMask<F>,
}

/// The [`LogMap`] parameters a **zero-width** timelike line imposes on its
/// invariant draw, or `None` when the map does not apply.
///
/// A zero-width propagator contributes `1/(s − m²)²` to `|M|²`, which rises without
/// bound toward the kinematic edge `s → lo`. A flat draw over `[lo, hi]` therefore
/// samples an integrand whose variance is dominated by the edge — the estimator
/// acquires a heavy tail, and a run either misses the spike (collapsing `σ̂`) or
/// catches it (inflating `σ̂`). Sampling `∝ 1/t` — uniform in `ln t` — flattens
/// that rise.
///
/// The pole must sit at or below the kinematic floor (`m² ≤ lo`) for `1/(s − m²)`
/// to be a monotone rise toward `lo`; a zero-width pole *inside* the range is a
/// genuine singularity this map does not regulate, and the flat draw stands.
///
/// Whether the line has a width is the channel's; where the map applies is the
/// point's, so the map carries the lanes it covers ([`LogMap::on`]) and is `None`
/// when it covers none.
fn log_scale<F: Real>(lo: F, hi: F, res: Option<Resonance<F>>) -> Option<LogMap<F>> {
    let r = res?;
    if (r.mass * r.width).gt_mask(F::zero()).uniform() {
        return None;
    }
    let m2 = r.mass * r.mass;
    let mut on = !m2.gt_mask(lo);
    if !on.any() {
        return None;
    }
    let t_lo = lo - m2;
    let t_hi = hi - m2;
    // MadEvent's floor is `min(10/stot, stot/50, 0.5)` in units of `stot`; the
    // second term keeps the floor inside a range narrower than the absolute one.
    let floor = cast::<F>(LOG_MAP_FLOOR_GEV2).min(t_hi / cast(50.0));
    let t0 = t_lo.max(floor);
    // Positive comparisons, so a NaN bound falls back to the flat draw rather than
    // reaching `ln`/`powf`.
    on = on & t_hi.gt_mask(t0) & t0.gt_mask(F::zero());
    if !on.any() {
        return None;
    }
    let frac = F::select(t0.gt_mask(t_lo), cast(LOG_MAP_TAIL_FRACTION), F::zero());
    Some(LogMap {
        m2,
        t_lo,
        t0,
        t_hi,
        frac,
        on,
    })
}

/// Share of a straddling remainder's draw ([`draw_rest`]) spent on the `1/ŝ_i`
/// map; the rest is flat.
const REST_LOG_SHARE: f64 = 0.5;

/// The `1/ŝ_i` map a straddling remainder's draw mixes in: [`log_scale`] under a
/// massless zero-width pole, with the lanes it applies to; `None` where it applies
/// to none on `[lo, hi]`.
fn rest_log_map<F: Real>(lo: F, hi: F) -> Option<(Resonance<F>, LaneMask<F>)> {
    let massless = Resonance {
        mass: F::zero(),
        width: F::zero(),
    };
    log_scale(lo, hi, Some(massless)).map(|m| (massless, m.on))
}

/// Draw a straddling remainder's invariant from the mixture
/// `p(s) = REST_LOG_SHARE · p_log(s) + (1 − REST_LOG_SHARE)/(hi − lo)` of the
/// `1/ŝ_i` map and the flat one ([`Spine::rest_mixed`]); flat alone where the log
/// map does not apply.
///
/// A defensive mixture: its density is at least each component's share of that
/// component's, so its weight is at most `1/share` times either map's, and it
/// costs at most that factor in variance against whichever suits the integrand.
/// [`rest_measure`] is its `ds/dx`.
fn draw_rest<F: Real>(lo: F, hi: F, x: F) -> F {
    let Some((pole, on)) = rest_log_map(lo, hi) else {
        return draw_invariant(lo, hi, None, x);
    };
    let share: F = cast(REST_LOG_SHARE);
    F::select_with(
        on,
        || {
            F::select_with(
                x.lt_mask(share),
                || draw_invariant(lo, hi, Some(pole), x / share),
                || draw_invariant(lo, hi, None, (x - share) / (F::one() - share)),
            )
        },
        || draw_invariant(lo, hi, None, x),
    )
}

/// [`draw_rest`]'s measure `ds/dx` at `s`: the reciprocal of the mixture
/// density, whichever component drew `s`.
fn rest_measure<F: Real>(lo: F, hi: F, s: F) -> F {
    let Some((pole, on)) = rest_log_map(lo, hi) else {
        return invariant_measure(lo, hi, None, s);
    };
    F::select_with(
        on,
        || {
            let share: F = cast(REST_LOG_SHARE);
            let density = share / invariant_measure(lo, hi, Some(pole), s)
                + (F::one() - share) / invariant_measure(lo, hi, None, s);
            F::one() / density
        },
        || invariant_measure(lo, hi, None, s),
    )
}

/// The lower edge of an invariant draw over `[·, hi]`: the kinematic threshold
/// `mu²`, raised to a cut-implied `floor` where one is installed.
///
/// The floor is never allowed past `hi`. A configuration that leaves a subsystem
/// less energy than its own cuts demand is one the cuts reject; the draw is
/// degenerate there, and clamping keeps the range non-negative — which a bare
/// `max` would not — instead of handing `draw_invariant` an inverted one. With no
/// floor installed this is exactly `mu²`.
#[inline]
fn draw_lo<F: Real>(mu: F, floor: F, hi: F) -> F {
    let kinematic = mu * mu;
    kinematic.max(floor.min(hi))
}

/// Relative slack on a forced window's edges when a density asks whether a
/// configuration lies inside it. The draw puts every point inside; the density
/// recomputes the invariant from momenta, which can land a rounding error
/// outside, and a point the channel drew must never read density zero there.
const WINDOW_EDGE_SLACK: f64 = 1e-9;

/// The range an invariant is drawn over, `[lo, hi]` narrowed to a forced
/// `window`, and the lanes it was narrowed in. A window the kinematic range does
/// not reach leaves that lane's range as it is.
fn windowed<F: Real>(lo: F, hi: F, window: Option<(F, F)>) -> (F, F, LaneMask<F>) {
    if let Some((w_lo, w_hi)) = window {
        let (l, h) = (lo.max(w_lo), hi.min(w_hi));
        let narrowed = l.lt_mask(h);
        if narrowed.any() {
            let (l, h) = pick(narrowed, || (l, h), || (lo, hi));
            return (l, h, narrowed);
        }
    }
    (lo, hi, LaneMask::<F>::splat(false))
}

/// The lanes where `s` lies outside a narrowed range `[lo, hi]`, beyond the
/// rounding slack: where a channel with a forced window has density zero.
fn outside_window<F: Real>(lo: F, hi: F, narrowed: LaneMask<F>, s: F) -> LaneMask<F> {
    if !narrowed.any() {
        return narrowed;
    }
    let slack = F::one() + cast::<F>(WINDOW_EDGE_SLACK);
    narrowed & ((s * slack).lt_mask(lo) | s.gt_mask(hi * slack))
}

/// Map `x ∈ [0,1]` to an invariant `s ∈ [lo, hi]`.
///
/// A finite-width pole importance-samples the relativistic Breit–Wigner via
/// `s = m² + mΓ·tan θ`, with `θ` uniform over `[atan((lo−m²)/mΓ), atan((hi−m²)/mΓ)]`.
/// A zero-width pole instead gets the two-piece map of [`log_scale`]: the last
/// `1 − LOG_MAP_TAIL_FRACTION` of `x` is uniform in `ln t` over `[t0, t_hi]`,
/// importance-sampling the `1/t` rise, and the leading fraction covers the
/// remaining `[t_lo, t0]` linearly so the map still reaches the kinematic edge.
/// With neither, the draw is flat.
///
/// The result is clamped to `[lo, hi]`. The Breit–Wigner and log maps reach
/// their edges through `m² + mΓ·tan θ` and `m² + t`, which cancel to the edge
/// only up to rounding in `m²`: at `x = 0` far below a pole the BW draw lands
/// a few ulps of `m²` outside, `s < 0` for a massless pair. The clamp moves only
/// such rounding excursions, onto the edge they were meant to reach, so
/// [`invariant_measure`] — the map's analytic `ds/dx` — is unchanged at the
/// precision either is computed to.
fn draw_invariant<F: Real>(lo: F, hi: F, res: Option<Resonance<F>>, x: F) -> F {
    let s = if let Some((m2, mg)) = bw_scale(res) {
        let theta_lo = ((lo - m2) / mg).atan();
        let theta_hi = ((hi - m2) / mg).atan();
        let theta = theta_lo + (theta_hi - theta_lo) * x;
        m2 + mg * theta.tan()
    } else if let Some(m) = log_scale(lo, hi, res) {
        F::select_with(
            m.on,
            || {
                F::select_with(
                    m.frac.gt_mask(F::zero()) & x.lt_mask(m.frac),
                    || m.m2 + m.t_lo + (m.t0 - m.t_lo) * (x / m.frac),
                    || {
                        let y = (x - m.frac) / (F::one() - m.frac);
                        // `log_scale` keeps only lanes with t_hi > t0 > 0: the
                        // base is above 1.
                        debug_assert_log_domain(m.t_hi / m.t0, m.on);
                        m.m2 + m.t0 * (m.t_hi / m.t0).powf(y)
                    },
                )
            },
            || lo + (hi - lo) * x,
        )
    } else {
        lo + (hi - lo) * x
    };
    s.max(lo).min(hi)
}

/// The invariant-draw measure `ds/dx` at the realised `s`, whose reciprocal is the
/// sampling density: the flat range length `hi − lo`; for the Breit–Wigner map
/// `[(s−m²)²/(mΓ) + mΓ]·(θ_hi−θ_lo)`, the exact `ds/dθ · dθ/dx`; and for the
/// zero-width log map the piecewise `(t0 − t_lo)/frac` below the floor and
/// `t·ln(t_hi/t0)/(1 − frac)` above it — a density `∝ 1/t` over the rise.
fn invariant_measure<F: Real>(lo: F, hi: F, res: Option<Resonance<F>>, s: F) -> F {
    if let Some((m2, mg)) = bw_scale(res) {
        let theta_lo = ((lo - m2) / mg).atan();
        let theta_hi = ((hi - m2) / mg).atan();
        let d = s - m2;
        return (d * d / mg + mg) * (theta_hi - theta_lo);
    }
    if let Some(m) = log_scale(lo, hi, res) {
        return F::select_with(
            m.on,
            || {
                let t = s - m.m2;
                F::select_with(
                    m.frac.gt_mask(F::zero()) & t.lt_mask(m.t0),
                    || (m.t0 - m.t_lo) / m.frac,
                    || {
                        // `log_scale` keeps only lanes with t_hi > t0 > 0.
                        debug_assert_log_domain(m.t_hi / m.t0, m.on);
                        t * (m.t_hi / m.t0).ln() / (F::one() - m.frac)
                    },
                )
            },
            || hi - lo,
        );
    }
    hi - lo
}

/// The range a daughter subsystem's invariant is drawn over when its sibling
/// has invariant mass `sibling` (the sibling's threshold `μ` when this daughter
/// is drawn first, its drawn `√s` when second): `[lo, (√s − sibling)²]`, the
/// lower edge raised to the daughter's cut-implied floor and the range narrowed
/// to its forced window, with the lanes the window narrowed.
fn daughter_range<F: Real>(b: &Branch<F>, sqrt_s: F, sibling: F) -> (F, F, LaneMask<F>) {
    let hi = (sqrt_s - sibling).powi(2);
    windowed(draw_lo(b.mu, b.floor, hi), hi, b.window)
}

/// Map `x ∈ [0,1]` to a daughter's invariant over [`daughter_range`].
fn draw_daughter<F: Real>(b: &Branch<F>, sqrt_s: F, sibling: F, x: F) -> F {
    let (lo, hi, _) = daughter_range(b, sqrt_s, sibling);
    draw_invariant(lo, hi, b.resonance, x)
}

/// The measure `ds_a ds_b / dx dy` of drawing daughter `a`'s invariant first,
/// over the range `b`'s threshold leaves it, and then `b`'s over the range `s_a`
/// leaves: the product of the two invariant measures, or infinity — density
/// zero — where either invariant lies outside its forced window.
fn ordered_pair_measure<F: Real>(a: &Branch<F>, b: &Branch<F>, sqrt_s: F, s_a: F, s_b: F) -> F {
    let (lo, hi, narrowed) = daughter_range(a, sqrt_s, b.mu);
    let mut outside = outside_window(lo, hi, narrowed, s_a);
    if outside.all() {
        return F::infinity();
    }
    let first = invariant_measure(lo, hi, a.resonance, s_a);
    let (lo, hi, narrowed) = daughter_range(b, sqrt_s, s_a.sqrt());
    outside = outside | outside_window(lo, hi, narrowed, s_b);
    if outside.all() {
        return F::infinity();
    }
    let measure = first * invariant_measure(lo, hi, b.resonance, s_b);
    if outside.any() {
        F::select(outside, F::infinity(), measure)
    } else {
        measure
    }
}

/// The measure of a split that draws its daughters `l` and `r` in either order
/// with probability ½: the reciprocal of the mean of the two orders' densities,
/// so a configuration only one order reaches keeps half that order's density,
/// and one neither reaches reads infinity.
fn either_order_measure<F: Real>(l: &Branch<F>, r: &Branch<F>, sqrt_s: F, sl: F, sr: F) -> F {
    let two = F::one() + F::one();
    let density = (F::one() / ordered_pair_measure(l, r, sqrt_s, sl, sr)
        + F::one() / ordered_pair_measure(r, l, sqrt_s, sr, sl))
        / two;
    F::one() / density
}

/// The soft-emission angular map of a 2-body split: the decay angle `θ*` measured
/// from the parent's direction of flight in the collision CM, drawn with density
/// `∝ 1/(E₁E₂)` in the daughters' CM energies, over the angles at which both
/// daughters clear their cut-implied energy floors.
///
/// A parent of CM energy `E`, momentum `P` and mass `M` (`γ = E/M`, `β = P/E`)
/// gives its daughters `E₁ = γ(a + b·c)` and `E₂ = γ(a′ − b·c)` with `a`, `a′` their
/// rest-frame energies, `b = β·p*` and `c = cos θ*`; so `E₁E₂/E² = z(1−z)` in the
/// parent's energy fraction `z = E₁/E`, and a density `∝ 1/(E₁E₂)` is the
/// `dz/(z(1−z))` that flattens a splitting kernel's soft limits at both ends — the
/// structure a massless emission leaves in `|M|²` and an isotropic draw leaves in
/// the weight. The map is `w = ln((a + b·c)/(a′ − b·c))` uniform over the image of
/// the admitted window `[c_lo, c_hi]`, whose `dw/dc ∝ 1/((a + b·c)(a′ − b·c))` is
/// the shape wanted; it is written against `w − ln(a/a′)` in `log1p`/`expm1` so a
/// barely-moving parent (`b → 0`) reaches the isotropic map continuously rather
/// than through a cancelling difference of logarithms, and a parent exactly at
/// rest returns `None`, meaning the isotropic map itself.
///
/// The window is [`angle_window`]'s. `b < min(a, a′)` always: `a ≥ p* > β·p*` and
/// likewise for `a′`, so every logarithm's argument is positive and no endpoint is
/// singular.
#[derive(Clone, Copy, Debug)]
struct SoftSplit<F: Real> {
    a: F,
    a_prime: F,
    b: F,
    w_lo: F,
    dw: F,
}

impl<F: Real> SoftSplit<F> {
    /// The map for daughters of rest-frame energies `a`, `a_prime`, a boost
    /// `b = β·p*` and the window `[c_lo, c_hi]`, with the lanes it applies to;
    /// `None` when the parent does not move (`b ≤ 0`) or the split is degenerate
    /// in every lane.
    fn new(a: F, a_prime: F, b: F, (c_lo, c_hi): (F, F)) -> Option<(Self, LaneMask<F>)> {
        let mut on = b.gt_mask(F::zero()) & a.gt_mask(b) & a_prime.gt_mask(b);
        if !on.any() {
            return None;
        }
        let w = |c: F| (b * c / a).ln_1p() - (-b * c / a_prime).ln_1p();
        let w_lo = w(c_lo);
        let dw = w(c_hi) - w_lo;
        on = on & dw.gt_mask(F::zero()) & dw.finite_mask();
        on.any().then_some((
            Self {
                a,
                a_prime,
                b,
                w_lo,
                dw,
            },
            on,
        ))
    }

    /// `cos θ*` for the unit-interval coordinate `x`.
    fn cos(&self, x: F) -> F {
        let w = self.w_lo + self.dw * x;
        let ratio = self.a / self.a_prime;
        let c = self.a * w.exp_m1() / (self.b * (F::one() + ratio * w.exp()));
        c.max(-F::one()).min(F::one())
    }

    /// The measure `d(cos θ*)/dx` at `cos θ* = c`, whose reciprocal is the density.
    /// The isotropic map's value is `2`, which this reaches as `b → 0` over the
    /// full window.
    fn measure(&self, c: F) -> F {
        self.dw * (self.a + self.b * c) * (self.a_prime - self.b * c)
            / (self.b * (self.a + self.a_prime))
    }

    /// [`measure`](Self::measure) from the daughters' CM energies `e1`, `e2` and the
    /// parent's `E` and `M`: `(a + b·c)(a′ − b·c) = E₁E₂/γ²`, which is what a density
    /// rebuilding the split from momenta has in hand.
    fn measure_from_energies(&self, e1: F, e2: F, e: F, m: F) -> F {
        self.dw * e1 * e2 * m / (self.b * e * e)
    }
}

/// A shaped angular draw of one split, built from the parent's motion: the window
/// alone with a flat density over it, or the soft map.
#[derive(Clone, Copy, Debug)]
enum ShapedSplit<F: Real> {
    Windowed { c_lo: F, c_hi: F },
    Soft(SoftSplit<F>),
}

impl<F: Real> ShapedSplit<F> {
    /// `cos θ*` for the unit-interval coordinate `x`.
    fn cos(&self, x: F) -> F {
        match self {
            ShapedSplit::Windowed { c_lo, c_hi } => *c_lo + (*c_hi - *c_lo) * x,
            ShapedSplit::Soft(map) => map.cos(x),
        }
    }

    /// The measure `d(cos θ*)/dx` at `cos θ* = c`, from the drawn quantities.
    fn measure(&self, c: F) -> F {
        match self {
            ShapedSplit::Windowed { c_lo, c_hi } => *c_hi - *c_lo,
            ShapedSplit::Soft(map) => map.measure(c),
        }
    }

    /// The same measure from a configuration's daughter CM energies `e1`, `e2` and
    /// parent `E`, `M` — what a density rebuilding the split from momenta has.
    fn measure_from_energies(&self, e1: F, e2: F, e: F, m: F) -> F {
        match self {
            ShapedSplit::Windowed { c_lo, c_hi } => *c_hi - *c_lo,
            ShapedSplit::Soft(map) => map.measure_from_energies(e1, e2, e, m),
        }
    }
}

/// The `cos θ*` window over which both daughters clear their CM-energy floors:
/// `E₁ = γ(a + b·c) ≥ e1_min` and `E₂ = γ(a′ − b·c) ≥ e2_min`, i.e.
/// `c ≥ (e1_min/γ − a)/b` and `c ≤ (a′ − e2_min/γ)/b`, clipped to `[−1, 1]`.
/// The lanes with a window come with it. A lane has none when the parent does not
/// move (no direction to measure from, and every shape is the isotropic map), the
/// split is degenerate, or no angle satisfies both floors — a split outside the
/// cuts altogether; `None` when no lane has one.
fn angle_window<F: Real>(
    a: F,
    a_prime: F,
    b: F,
    gamma: F,
    (e1_min, e2_min): (F, F),
) -> Option<((F, F), LaneMask<F>)> {
    let mut on = b.gt_mask(F::zero()) & a.gt_mask(b) & a_prime.gt_mask(b) & gamma.ge_mask(F::one());
    if !on.any() {
        return None;
    }
    let c_lo = ((e1_min / gamma - a) / b).max(-F::one());
    let c_hi = ((a_prime - e2_min / gamma) / b).min(F::one());
    on = on & c_lo.lt_mask(c_hi);
    on.any().then_some(((c_lo, c_hi), on))
}

/// The [`ShapedSplit`] of a system with invariant `s` (mass `sqrt_s`) and CM
/// momentum `p_lab`, splitting into daughters of invariants `sl`, `sr` under the
/// angular map `angle`, with the lanes it shapes; the other lanes take the
/// isotropic draw, which is also what every shape reduces to when
/// [`angle_window`] has nothing to confine. `None` when no lane is shaped.
fn shaped_split<F: Real>(
    angle: AngleMap<F>,
    s: F,
    sqrt_s: F,
    p_lab: LorentzVector<F>,
    sl: F,
    sr: F,
) -> Option<(ShapedSplit<F>, LaneMask<F>)> {
    let AngleMap::Shaped { shape, floors } = angle else {
        return None;
    };
    let two = F::one() + F::one();
    let moving = sqrt_s.gt_mask(F::zero()) & p_lab.e().gt_mask(F::zero());
    if !moving.any() {
        return None;
    }
    let two_sqrt_s = two * sqrt_s;
    let a = (s + sl - sr) / two_sqrt_s;
    let a_prime = (s + sr - sl) / two_sqrt_s;
    let beta = p_lab.p3_squared().sqrt() / p_lab.e();
    let gamma = p_lab.e() / sqrt_s;
    let b = beta * p_star(s, sqrt_s, sl, sr);
    let (window, windowed) = angle_window(a, a_prime, b, gamma, floors)?;
    let on = moving & windowed;
    if !on.any() {
        return None;
    }
    match shape {
        AngleShape::Windowed => Some((
            ShapedSplit::Windowed {
                c_lo: window.0,
                c_hi: window.1,
            },
            on,
        )),
        AngleShape::Soft => {
            let (map, soft) = SoftSplit::new(a, a_prime, b, window)?;
            let on = on & soft;
            on.any().then_some((ShapedSplit::Soft(map), on))
        }
    }
}

/// Draw the invariants and angles of one 2-body split and recurse into composite
/// daughters. `s` is the (fixed) invariant mass² of the system this branch
/// decays; `p_lab` is its four-momentum in the CM frame. `weight` accumulates the
/// draw measures and LIPS factors of the walk.
#[allow(clippy::too_many_arguments)]
fn sample_branch<F: Real>(
    branch: &Branch<F>,
    s: F,
    p_lab: LorentzVector<F>,
    u: &[F],
    cursor: &mut usize,
    slots: &mut [Option<LorentzVector<F>>],
    weight: &mut F,
    walk: &mut Walk<impl RoleSink>,
) {
    let two = F::one() + F::one();
    let sqrt_s = s.sqrt();
    let mu_l = branch.left.mu();
    let mu_r = branch.right.mu();

    let (sl, sr) = match (&branch.left, &branch.right) {
        (Node::Branch(l), Node::Branch(r)) if branch.either_first => {
            let x = u[*cursor];
            let y = u[*cursor + 1];
            *cursor += 2;
            walk.roles.take(CoordRole::Invariant);
            walk.roles.take(CoordRole::Invariant);
            let (sl, sr) = pick(
                (x + x).lt_mask(F::one()),
                || {
                    let sl = draw_daughter(l, sqrt_s, mu_r, x + x);
                    (sl, draw_daughter(r, sqrt_s, sl.sqrt(), y))
                },
                || {
                    let sr = draw_daughter(r, sqrt_s, mu_l, x + x - F::one());
                    (draw_daughter(l, sqrt_s, sr.sqrt(), y), sr)
                },
            );
            *weight = *weight * either_order_measure(l, r, sqrt_s, sl, sr);
            (sl, sr)
        }
        _ => {
            let sl = match &branch.left {
                Node::Leaf { mass, .. } => *mass * *mass,
                Node::Branch(b) => {
                    let hi = (sqrt_s - mu_r).powi(2);
                    let (lo, hi, _) = windowed(draw_lo(mu_l, b.floor, hi), hi, b.window);
                    let x = u[*cursor];
                    *cursor += 1;
                    walk.roles.take(CoordRole::Invariant);
                    let s = draw_invariant(lo, hi, b.resonance, x);
                    *weight = *weight * invariant_measure(lo, hi, b.resonance, s);
                    s
                }
            };
            let sqrt_sl = sl.sqrt();
            let sr = match &branch.right {
                Node::Leaf { mass, .. } => *mass * *mass,
                Node::Branch(b) => {
                    let hi = (sqrt_s - sqrt_sl).powi(2);
                    let (lo, hi, _) = windowed(draw_lo(mu_r, b.floor, hi), hi, b.window);
                    let x = u[*cursor];
                    *cursor += 1;
                    walk.roles.take(CoordRole::Invariant);
                    let s = draw_invariant(lo, hi, b.resonance, x);
                    *weight = *weight * invariant_measure(lo, hi, b.resonance, s);
                    s
                }
            };
            (sl, sr)
        }
    };
    *weight = *weight * r2_factor(s, sqrt_s, sl, sr);

    // `R_2` carries the isotropic angular volume; a shaped draw replaces the flat
    // `d cos θ* / dx = 2` with its own measure, so the ratio is what enters.
    let soft = shaped_split(branch.angle, s, sqrt_s, p_lab, sl, sr);
    let x = u[*cursor];
    *cursor += 1;
    walk.take_angle(CoordRole::Polar, CoordRole::DecayPolar);
    let isotropic = || two * x - F::one();
    let (cos, shaped) = match soft {
        Some((map, on)) => {
            let c = F::select_with(on, || map.cos(x), isotropic);
            let w = *weight;
            *weight = F::select_with(on, || w * map.measure(c) / two, || w);
            (c, on)
        }
        None => (isotropic(), LaneMask::<F>::splat(false)),
    };
    let phi = two * F::PI() * u[*cursor];
    *cursor += 1;
    walk.take_angle(CoordRole::Azimuth, CoordRole::DecayAzimuth);
    let sin = (F::one() - cos * cos).max(F::zero()).sqrt();
    let (dx, dy, dz) = (sin * phi.cos(), sin * phi.sin(), cos);

    // A subsystem invariant sampled at its degenerate lower edge (`√s → 0`, or a
    // sibling taking all the energy) makes the rest-frame split and the boost
    // singular. Such points sit at the phase-space boundary where the upstream
    // `p*` — and thus the weight — already vanishes, so it suffices to keep the
    // momenta finite: the split contributes nothing to the integral.
    let (e_l, e_r, pstar) = pick(
        sqrt_s.gt_mask(F::zero()),
        || {
            let two_sqrt_s = two * sqrt_s;
            (
                (s + sl - sr) / two_sqrt_s,
                (s + sr - sl) / two_sqrt_s,
                p_star(s, sqrt_s, sl, sr),
            )
        },
        || (F::zero(), F::zero(), F::zero()),
    );
    let mut pl_rest = LorentzVector::new(e_l, pstar * dx, pstar * dy, pstar * dz);
    let mut pr_rest = LorentzVector::new(e_r, -pstar * dx, -pstar * dy, -pstar * dz);
    if shaped.any() {
        // The shaped angle is the one from the parent's direction of flight, which
        // is the polar axis the rest-frame vectors were built against.
        let axis = spatial_direction(p_lab);
        let (l, r) = (pl_rest, pr_rest);
        (pl_rest, pr_rest) = pick(
            shaped,
            || (rotate_from_z(l, axis), rotate_from_z(r, axis)),
            || (l, r),
        );
    }

    let pl = boost_from_rest(pl_rest, p_lab, s);
    let pr = boost_from_rest(pr_rest, p_lab, s);

    let mut daughters = walk.decay();
    match &branch.left {
        Node::Leaf { slot, .. } => slots[*slot] = Some(pl),
        Node::Branch(b) => sample_branch(b, sl, pl, u, cursor, slots, weight, &mut daughters),
    }
    match &branch.right {
        Node::Leaf { slot, .. } => slots[*slot] = Some(pr),
        Node::Branch(b) => sample_branch(b, sr, pr, u, cursor, slots, weight, &mut daughters),
    }
}

/// Total four-momentum of a node's subtree, summed over its leaves.
fn subtree_momentum<F: Real>(
    node: &Node<F>,
    momenta: &[LorentzVector<F>],
    memo: &mut SubsystemMemo<F>,
) -> LorentzVector<F> {
    match node {
        Node::Leaf { slot, .. } => momenta[*slot],
        Node::Branch(b) => {
            // A hit is the sum this branch would have formed itself: the memo key
            // carries the bracketing, so nothing else's grouping can land here.
            if let Some(p) = memo.momentum(b.mask, b.shape) {
                return p;
            }
            let l = subtree_momentum(&b.left, momenta, memo);
            let r = subtree_momentum(&b.right, momenta, memo);
            let p = LorentzVector::new(
                l.e() + r.e(),
                l.px() + r.px(),
                l.py() + r.py(),
                l.pz() + r.pz(),
            );
            memo.put(b.mask, b.shape, p, None);
            p
        }
    }
}

fn node_invariant<F: Real>(
    node: &Node<F>,
    momenta: &[LorentzVector<F>],
    memo: &mut SubsystemMemo<F>,
) -> F {
    match node {
        Node::Leaf { mass, .. } => *mass * *mass,
        Node::Branch(b) => {
            if let Some(m2) = memo.invariant(b.mask, b.shape) {
                return m2;
            }
            let p = subtree_momentum(node, momenta, memo);
            // A composite subsystem is timelike; clamp away the tiny negative `m²` a
            // near-threshold configuration can pick up so `√s` stays real.
            let m2 = p.m2().max(F::zero());
            memo.put(b.mask, b.shape, p, Some(m2));
            m2
        }
    }
}

/// The product of 2-body LIPS factors and flat invariant-range measures for the
/// subtree rooted at `branch`, evaluated at `momenta`. Its reciprocal is the
/// channel density; the sampler's weight is the reciprocal of the density, so the
/// two are exact inverses at any generated point.
fn branch_jacobian<F: Real>(
    branch: &Branch<F>,
    s: F,
    momenta: &[LorentzVector<F>],
    memo: &mut SubsystemMemo<F>,
) -> F {
    let sqrt_s = s.sqrt();
    let mu_l = branch.left.mu();
    let mu_r = branch.right.mu();
    let sl = node_invariant(&branch.left, momenta, memo);
    let sqrt_sl = sl.sqrt();
    let sr = node_invariant(&branch.right, momenta, memo);

    let mut f = F::one();
    let mut stops = Stops::none();
    match (&branch.left, &branch.right) {
        (Node::Branch(l), Node::Branch(r)) if branch.either_first => {
            let m = either_order_measure(l, r, sqrt_s, sl, sr);
            if stops.stop(infinite_mask(m), m) {
                return stops.value;
            }
            f = m;
        }
        _ => {
            if let Node::Branch(b) = &branch.left {
                let hi = (sqrt_s - mu_r).powi(2);
                let (lo, hi, narrowed) = windowed(draw_lo(mu_l, b.floor, hi), hi, b.window);
                if stops.stop(outside_window(lo, hi, narrowed, sl), F::infinity()) {
                    return stops.value;
                }
                f = f * invariant_measure(lo, hi, b.resonance, sl);
            }
            if let Node::Branch(b) = &branch.right {
                let hi = (sqrt_s - sqrt_sl).powi(2);
                let (lo, hi, narrowed) = windowed(draw_lo(mu_r, b.floor, hi), hi, b.window);
                if stops.stop(outside_window(lo, hi, narrowed, sr), F::infinity()) {
                    return stops.value;
                }
                f = f * invariant_measure(lo, hi, b.resonance, sr);
            }
        }
    }
    f = f * r2_factor(s, sqrt_s, sl, sr);
    if !matches!(branch.angle, AngleMap::Isotropic) {
        let parent = subtree_momentum_of_branch(branch, momenta, memo);
        if let Some((map, on)) = shaped_split(branch.angle, s, sqrt_s, parent, sl, sr) {
            let e1 = subtree_momentum(&branch.left, momenta, memo).e();
            let e2 = subtree_momentum(&branch.right, momenta, memo).e();
            let two = F::one() + F::one();
            let g = f;
            f = F::select_with(
                on,
                || g * map.measure_from_energies(e1, e2, parent.e(), sqrt_s) / two,
                || g,
            );
        }
    }
    // A daughter outside its window reports an infinite Jacobian, which must
    // reach the caller as such rather than meet a zero factor here.
    if let Node::Branch(b) = &branch.left {
        let jac = branch_jacobian(b, sl, momenta, memo);
        if stops.stop(infinite_mask(jac), jac) {
            return stops.value;
        }
        f = f * jac;
    }
    if let Node::Branch(b) = &branch.right {
        let jac = branch_jacobian(b, sr, momenta, memo);
        if stops.stop(infinite_mask(jac), jac) {
            return stops.value;
        }
        f = f * jac;
    }
    stops.finish(f)
}

/// The CM four-momentum of the system `branch` decays, through the same memo the
/// daughters use so the sum is the one the branch itself would form.
fn subtree_momentum_of_branch<F: Real>(
    branch: &Branch<F>,
    momenta: &[LorentzVector<F>],
    memo: &mut SubsystemMemo<F>,
) -> LorentzVector<F> {
    if let Some(p) = memo.momentum(branch.mask, branch.shape) {
        return p;
    }
    let l = subtree_momentum(&branch.left, momenta, memo);
    let r = subtree_momentum(&branch.right, momenta, memo);
    let p = LorentzVector::new(
        l.e() + r.e(),
        l.px() + r.px(),
        l.py() + r.py(),
        l.pz() + r.pz(),
    );
    memo.put(branch.mask, branch.shape, p, None);
    p
}

// ── T-channel spine ──────────────────────────────────────────────────────────

/// Whether the propagator `1/(t − m²)` can shape the draw over `[t_min, t_max]`:
/// both endpoints strictly below the pole `m²`, and a non-degenerate window. A
/// massless line whose window reaches the collinear edge (`t_max = m²`) cannot —
/// the density would diverge — so the draw falls back to flat, exactly as a
/// zero-width timelike pole keeps the flat invariant draw.
fn t_pole_shapes<F: Real>(a: F, b: F) -> LaneMask<F> {
    a.gt_mask(F::zero()) & b.gt_mask(F::zero()) & !a.eq_mask(b)
}

/// Map `x ∈ [0,1]` to a spacelike momentum transfer `t ∈ [t_min, t_max]` (both
/// `≤ 0`) importance-sampling the propagator `1/(t − m²)`: density `∝ 1/(m² − t)`,
/// realised by `t = m² − (m²−t_min)·exp(−x·N)` with `N = ln[(m²−t_min)/(m²−t_max)]`.
/// A spacelike line has no width, so `m²` is its bare mass². When the pole cannot
/// shape the draw (a massless line at the collinear edge `t_max = m²`, or a
/// threshold-degenerate window) the draw is flat over `[t_min, t_max]`, which makes
/// the spine reduce to the isotropic 2-body split there.
fn draw_t<F: Real>(t_min: F, t_max: F, t_mass2: F, x: F) -> F {
    let a = t_mass2 - t_min;
    let b = t_mass2 - t_max;
    F::select_with(
        t_pole_shapes(a, b),
        || {
            // t_min ≤ t_max, so a ≥ b > 0 where the pole shapes the draw.
            debug_assert_log_domain(a / b, t_pole_shapes(a, b));
            let n = (a / b).ln();
            t_mass2 - a * (-x * n).exp()
        },
        || t_min + (t_max - t_min) * x,
    )
}

/// The t-draw measure `dt/dx` at the realised `t`: `N·(m² − t)` with
/// `N = ln[(m²−t_min)/(m²−t_max)]`, whose reciprocal is the sampling density
/// `∝ 1/(m² − t)`; or the flat range `t_max − t_min` where the pole cannot shape
/// the draw. Its reciprocal is the spine's sampling density in `t`.
fn t_measure<F: Real>(t_min: F, t_max: F, t_mass2: F, t: F) -> F {
    let a = t_mass2 - t_min;
    let b = t_mass2 - t_max;
    F::select_with(
        t_pole_shapes(a, b),
        || {
            // t_min ≤ t_max, so a ≥ b > 0 where the pole shapes the draw.
            debug_assert_log_domain(a / b, t_pole_shapes(a, b));
            let n = (a / b).ln();
            n * (t_mass2 - t)
        },
        || t_max - t_min,
    )
}

/// The peripheral 2-body kinematics of a system of invariant `s` scattering beam
/// masses² `ma2`, `mb2` into subsystems of invariant `s1` (emitted, beam-`0` side)
/// and `s2` (recoil).
struct TKin<F: Real> {
    /// Bounds of the spacelike transfer `t`, both `≤ 0`, at `cosθ = ∓1`.
    t_min: F,
    t_max: F,
    /// `t` at `cosθ = 0`: `t = center + 2·k·p*·cosθ`.
    center: F,
    /// Beam and emitted-subsystem CM momentum magnitudes.
    k: F,
    pstar: F,
    /// Emitted / recoil CM energies.
    e1: F,
    e2: F,
}

fn t_kinematics<F: Real>(s: F, ma2: F, mb2: F, s1: F, s2: F) -> TKin<F> {
    let two = F::one() + F::one();
    let sqrt_s = s.sqrt();
    let inv = F::one() / (two * sqrt_s);
    let ea = (s + ma2 - mb2) * inv;
    let e1 = (s + s1 - s2) * inv;
    let e2 = (s + s2 - s1) * inv;
    let k = kallen(s, ma2, mb2).max(F::zero()).sqrt() * inv;
    let pstar = kallen(s, s1, s2).max(F::zero()).sqrt() * inv;
    // t = ma² + s1 − 2(Ea·E1 − k·p*·cosθ); the beam is along +z, so cosθ is the
    // emitted subsystem's polar angle from beam 0.
    let center = ma2 + s1 - two * ea * e1;
    let span = two * k * pstar;
    TKin {
        t_min: center - span,
        t_max: center + span,
        center,
        k,
        pstar,
        e1,
        e2,
    }
}

/// Narrow the transfer window to `t ≤ cap`, reporting the lanes it moved in.
///
/// Skipped when the kinematic window already lies below the cap (nothing to
/// narrow) or when the cap would empty it, so the rung always keeps a window to
/// draw from. Sampling and density both go through it at the same `(s, s₁, s₂)`,
/// which is what keeps the two describing one map.
fn apply_fiducial_t_max<F: Real>(tk: &mut TKin<F>, cap: Option<F>) -> LaneMask<F> {
    let Some(cap) = cap else {
        return LaneMask::<F>::splat(false);
    };
    let moves = !(cap.ge_mask(tk.t_max) | cap.le_mask(tk.t_min));
    if moves.any() {
        tk.t_max = F::select(moves, cap, tk.t_max);
    }
    moves
}

/// The peripheral 2-body factor `π·(dt/dx)/(4√s·k)` a spine rung contributes: the
/// solid-angle LIPS `R_2` reparametrised from `(cosθ, φ)` to `(t, φ)` via
/// `dcosθ = dt/(2k·p*)`, with the azimuth's `2π` folded in and `p*` cancelling.
fn peripheral_factor<F: Real>(s: F, k: F, t_measure_val: F) -> F {
    let sqrt_s = s.sqrt();
    let four = F::from(4).expect("4 fits the scalar field");
    F::select_with(
        k.gt_mask(F::zero()) & sqrt_s.gt_mask(F::zero()),
        || F::PI() * t_measure_val / (four * sqrt_s * k),
        F::zero,
    )
}

/// The invariant `(pa − p1)²` — the momentum transfer between a beam and an emitted
/// subsystem, evaluated frame-independently so the spine density is well-defined on
/// a configuration the channel did not itself generate.
fn transfer_invariant<F: Real>(pa: LorentzVector<F>, p1: LorentzVector<F>) -> F {
    let de = pa.e() - p1.e();
    let dx = pa.px() - p1.px();
    let dy = pa.py() - p1.py();
    let dz = pa.pz() - p1.pz();
    de * de - dx * dx - dy * dy - dz * dz
}

/// Rotate a vector out of a frame whose `+z` is the unit vector `axis`, back into
/// the frame `axis` is expressed in. The identity when `axis` is `+z` itself, which
/// is what the first rung of a chain always sees — beam `0` is along `+z` in the
/// collision CM by construction — so a single-rung spine performs no rotation at
/// all.
fn rotate_from_z<F: Real>(v: LorentzVector<F>, axis: [F; 3]) -> LorentzVector<F> {
    let (nx, ny, nz) = (axis[0], axis[1], axis[2]);
    let st = (nx * nx + ny * ny).sqrt();
    pick(
        st.gt_mask(F::zero()),
        || {
            let (cp, sp) = (nx / st, ny / st);
            let (ct, s_t) = (nz, st);
            LorentzVector::new(
                v.e(),
                ct * cp * v.px() - sp * v.py() + s_t * cp * v.pz(),
                ct * sp * v.px() + cp * v.py() + s_t * sp * v.pz(),
                -s_t * v.px() + ct * v.pz(),
            )
        },
        // The axis is ±z: either nothing to do, or a half turn about x.
        || {
            pick(
                nz.lt_mask(F::zero()),
                || LorentzVector::new(v.e(), v.px(), -v.py(), -v.pz()),
                || v,
            )
        },
    )
}

/// The unit 3-vector of `v`, or `+z` when its spatial part is degenerate — in which
/// case the rung it would orient carries no transfer to speak of and the weight has
/// already collapsed.
fn spatial_direction<F: Real>(v: LorentzVector<F>) -> [F; 3] {
    let n = v.p3_squared().sqrt();
    pick(
        n.gt_mask(F::zero()),
        || [v.px() / n, v.py() / n, v.pz() / n],
        || [F::zero(), F::zero(), F::one()],
    )
}

/// Walk the peripheral chain: at each rung draw the emitted blob's invariant, the
/// remainder's invariant, the transfer `t_i` and the azimuth, place the blob, and
/// carry the running momentum transfer into the next rung. `s` is the collision
/// system's invariant mass²; `p_lab` its four-momentum; `beams` the incoming beams
/// in that frame (beam `0` along `+z`).
///
/// Rung `i` is the same peripheral 2-body step the single-rung spine takes, with the
/// incoming line's invariant `m_a²` replaced by the previous rung's transfer
/// `t_{i-1}` — spacelike, hence negative — and the spectator beam's mass² unchanged,
/// since the system left after every rung still contains beam `1`. What a chain adds
/// is the frame: rung `i > 1` is built in the CM of what the previous rung left
/// behind, with `q_{i-1}` — not beam `0` — as its polar axis.
#[allow(clippy::too_many_arguments)]
fn sample_spine<F: Real>(
    spine: &Spine<F>,
    s: F,
    beams: &[LorentzVector<F>; 2],
    p_lab: LorentzVector<F>,
    u: &[F],
    cursor: &mut usize,
    slots: &mut [Option<LorentzVector<F>>],
    weight: &mut F,
    walk: &mut Walk<impl RoleSink>,
) {
    let two = F::one() + F::one();
    let mb2 = beams[1].m2();
    let mut s_sys = s;
    let mut p_sys = p_lab;
    let mut t_prev = beams[0].m2();
    // The incoming line's direction in the current system's rest frame. Beam `0` is
    // along `+z` in the collision CM, so the first rung needs no rotation.
    let mut axis = [F::zero(), F::zero(), F::one()];

    for (i, rung) in spine.rungs.iter().enumerate() {
        let sqrt_s_sys = s_sys.sqrt();
        let mu_blob = rung.emitted.mu();
        let mu_rest = spine.rest_mu(i);

        let s_blob = match &rung.emitted {
            Node::Leaf { mass, .. } => *mass * *mass,
            Node::Branch(b) => {
                let hi = (sqrt_s_sys - mu_rest).powi(2);
                let (lo, hi, _) = windowed(draw_lo(mu_blob, b.floor, hi), hi, b.window);
                let x = u[*cursor];
                *cursor += 1;
                walk.roles.take(CoordRole::Invariant);
                let drawn = draw_invariant(lo, hi, b.resonance, x);
                *weight = *weight * invariant_measure(lo, hi, b.resonance, drawn);
                drawn
            }
        };
        let sqrt_s_blob = s_blob.sqrt();
        let s_rest = if spine.rest_is_composite(i) {
            let hi = (sqrt_s_sys - sqrt_s_blob).powi(2);
            let (lo, hi, _) = windowed(
                draw_lo(mu_rest, rung.rest_floor, hi),
                hi,
                spine.rest_window(i),
            );
            let x = u[*cursor];
            *cursor += 1;
            walk.roles.take(CoordRole::Invariant);
            let drawn = spine.draw_rest_invariant(i, lo, hi, x);
            *weight = *weight * spine.rest_invariant_measure(i, lo, hi, drawn);
            drawn
        } else {
            mu_rest * mu_rest
        };

        let mut tk = t_kinematics(s_sys, t_prev, mb2, s_blob, s_rest);
        apply_fiducial_t_max(&mut tk, rung.t_max_cap);
        let t = draw_t(tk.t_min, tk.t_max, rung.t_mass2, u[*cursor]);
        *cursor += 1;
        walk.roles.take(CoordRole::Invariant);
        *weight = *weight
            * peripheral_factor(s_sys, tk.k, t_measure(tk.t_min, tk.t_max, rung.t_mass2, t));
        let phi = two * F::PI() * u[*cursor];
        *cursor += 1;
        walk.take_angle(CoordRole::Azimuth, CoordRole::DecayAzimuth);

        let span = two * tk.k * tk.pstar;
        let cos = F::select_with(
            span.gt_mask(F::zero()),
            || ((t - tk.center) / span).max(-F::one()).min(F::one()),
            F::zero,
        );
        let sin = (F::one() - cos * cos).max(F::zero()).sqrt();
        let (dx, dy, dz) = (sin * phi.cos(), sin * phi.sin(), cos);
        let pstar = tk.pstar;
        let pb_rest = rotate_from_z(
            LorentzVector::new(tk.e1, pstar * dx, pstar * dy, pstar * dz),
            axis,
        );
        let pr_rest = rotate_from_z(
            LorentzVector::new(tk.e2, -pstar * dx, -pstar * dy, -pstar * dz),
            axis,
        );

        let pb = boost_from_rest(pb_rest, p_sys, s_sys);
        let pr = boost_from_rest(pr_rest, p_sys, s_sys);

        match &rung.emitted {
            Node::Leaf { slot, .. } => slots[*slot] = Some(pb),
            Node::Branch(b) => {
                sample_branch(b, s_blob, pb, u, cursor, slots, weight, &mut walk.decay())
            }
        }

        if i + 1 < spine.rungs.len() {
            // The next rung scatters `q_i = q_{i-1} − p_{B_i}`, built in this rung's
            // own frame so its invariant is the `t` just drawn rather than an
            // accumulation of lab-frame differences.
            let qa = rotate_from_z(beam_momenta_m2(sqrt_s_sys, t_prev, mb2)[0], axis);
            let q_rest = LorentzVector::new(
                qa.e() - pb_rest.e(),
                qa.px() - pb_rest.px(),
                qa.py() - pb_rest.py(),
                qa.pz() - pb_rest.pz(),
            );
            axis = spatial_direction(boost_to_rest(
                boost_from_rest(q_rest, p_sys, s_sys),
                pr,
                s_rest,
            ));
            t_prev = t;
            s_sys = s_rest;
            p_sys = pr;
        } else {
            match &spine.recoil {
                Node::Leaf { slot, .. } => slots[*slot] = Some(pr),
                Node::Branch(b) => {
                    sample_branch(b, s_rest, pr, u, cursor, slots, weight, &mut walk.decay())
                }
            }
        }
    }
}

/// The spine's phase-space Jacobian at an arbitrary configuration.
///
/// Every quantity is rebuilt from the configuration and the stored beams as an
/// invariant — the blob invariants `s_i`, the running remainder invariants `ŝ_i`,
/// and each transfer `t_i = (p_a − Σ_{j ≤ i} p_{B_j})²` — so no frame the sampler
/// worked in leaks in, and the density is defined at a configuration that looks
/// nothing like this chain's own ordering.
fn spine_jacobian<F: Real>(
    spine: &Spine<F>,
    s: F,
    beams: &[LorentzVector<F>; 2],
    momenta: &[LorentzVector<F>],
    memo: &mut SubsystemMemo<F>,
) -> F {
    let mb2 = beams[1].m2();
    let mut f = F::one();
    let mut stops = Stops::none();
    let mut s_sys = s;
    let mut t_prev = beams[0].m2();
    let mut emitted_so_far = LorentzVector::new(F::zero(), F::zero(), F::zero(), F::zero());

    for (i, rung) in spine.rungs.iter().enumerate() {
        let sqrt_s_sys = s_sys.sqrt();
        let mu_blob = rung.emitted.mu();
        let mu_rest = spine.rest_mu(i);
        let s_blob = node_invariant(&rung.emitted, momenta, memo);
        let sqrt_s_blob = s_blob.sqrt();
        let s_rest = spine.rest_invariant(i, momenta, memo);

        if let Node::Branch(b) = &rung.emitted {
            let hi = (sqrt_s_sys - mu_rest).powi(2);
            let (lo, hi, narrowed) = windowed(draw_lo(mu_blob, b.floor, hi), hi, b.window);
            if stops.stop(outside_window(lo, hi, narrowed, s_blob), F::infinity()) {
                return stops.value;
            }
            f = f * invariant_measure(lo, hi, b.resonance, s_blob);
        }
        if spine.rest_is_composite(i) {
            let hi = (sqrt_s_sys - sqrt_s_blob).powi(2);
            let (lo, hi, narrowed) = windowed(
                draw_lo(mu_rest, rung.rest_floor, hi),
                hi,
                spine.rest_window(i),
            );
            if stops.stop(outside_window(lo, hi, narrowed, s_rest), F::infinity()) {
                return stops.value;
            }
            f = f * spine.rest_invariant_measure(i, lo, hi, s_rest);
        }

        let mut tk = t_kinematics(s_sys, t_prev, mb2, s_blob, s_rest);
        let restricted = apply_fiducial_t_max(&mut tk, rung.t_max_cap);
        let p_blob = subtree_momentum(&rung.emitted, momenta, memo);
        emitted_so_far = LorentzVector::new(
            emitted_so_far.e() + p_blob.e(),
            emitted_so_far.px() + p_blob.px(),
            emitted_so_far.py() + p_blob.py(),
            emitted_so_far.pz() + p_blob.pz(),
        );
        let t = transfer_invariant(beams[0], emitted_so_far);
        // Above a restricted window the channel generates nothing, so it must report
        // density zero — a positive density where no point can be drawn is what would
        // bias a combiner. The unrestricted window is the kinematic one, whose upper
        // edge a configuration only crosses by the cancellation noise of `t_max`
        // itself, so the test is asked only of a window that was narrowed.
        if restricted.any() && stops.stop(restricted & t.gt_mask(tk.t_max), F::infinity()) {
            return stops.value;
        }
        f = f * peripheral_factor(s_sys, tk.k, t_measure(tk.t_min, tk.t_max, rung.t_mass2, t));

        t_prev = t;
        s_sys = s_rest;
    }

    for rung in &spine.rungs {
        if let Node::Branch(b) = &rung.emitted {
            let s_blob = node_invariant(&rung.emitted, momenta, memo);
            let jac = branch_jacobian(b, s_blob, momenta, memo);
            if stops.stop(infinite_mask(jac), jac) {
                return stops.value;
            }
            f = f * jac;
        }
    }
    if let Node::Branch(b) = &spine.recoil {
        let s_recoil = node_invariant(&spine.recoil, momenta, memo);
        let jac = branch_jacobian(b, s_recoil, momenta, memo);
        if stops.stop(infinite_mask(jac), jac) {
            return stops.value;
        }
        f = f * jac;
    }
    stops.finish(f)
}

fn cast<F: Real>(x: f64) -> F {
    F::from(x).expect("mass/width fits the scalar field")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::diagram::{Diagram, LegIdx, Ray};
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::phasespace::rambo::massless_volume;
    use crate::phasespace::rng::SubStream;
    use crate::phasespace::RamboChannel;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::EvaluatedModel;

    /// A spread of topologies for the volume and kinematics checks, each as
    /// `(√ŝ, masses, subsystems)`.
    fn topologies() -> Vec<(f64, Vec<f64>, Vec<Vec<usize>>)> {
        vec![
            // 2→2, no internal subsystem.
            (500.0, vec![0.0, 0.0], vec![]),
            // 2→3 caterpillar: {1,2} pair off the total.
            (500.0, vec![0.0, 0.0, 0.0], vec![vec![1, 2]]),
            // 2→4 balanced: {0,1} and {2,3}.
            (600.0, vec![0.0; 4], vec![vec![0, 1], vec![2, 3]]),
            // 2→4 caterpillar: {1,2,3} then {2,3}.
            (600.0, vec![0.0; 4], vec![vec![1, 2, 3], vec![2, 3]]),
            // 2→5 nested.
            (
                700.0,
                vec![0.0; 5],
                vec![vec![1, 2, 3, 4], vec![3, 4], vec![1, 2]],
            ),
            // 2→6 two W-like pairs plus a nested pair.
            (
                800.0,
                vec![0.0; 6],
                vec![vec![0, 1], vec![2, 3, 4, 5], vec![2, 3], vec![4, 5]],
            ),
            // Massive 2→4: a heavy pair recoiling against two light legs.
            (600.0, vec![80.4, 80.4, 5.0, 5.0], vec![vec![0, 1]]),
        ]
    }

    fn total<F: Real>(momenta: &[LorentzVector<F>]) -> [F; 4] {
        momenta.iter().fold([F::zero(); 4], |a, p| {
            [a[0] + p.e(), a[1] + p.px(), a[2] + p.py(), a[3] + p.pz()]
        })
    }

    /// The invariant draw stays inside `[lo, hi]` at its edges. The Breit–Wigner
    /// map's `m² + mΓ·tan θ` reaches an edge only up to rounding in `m²`, which
    /// at `x = 0` far below a pole put `s` below `lo` (`s < 0` for a massless
    /// pair) and at `x = 1` above `hi`: a pair with no momentum, or a sibling
    /// with more than the parent has. The clamp moves `s` by no more than that
    /// rounding, so the measure read at it is the edge's own.
    #[test]
    fn the_invariant_draw_stays_inside_its_range() {
        let mut checked = 0;
        for (m, w) in [
            (91.1876, 2.4952),
            (80.379, 2.085),
            (160.0, 0.0025629705720000002),
        ] {
            let res = Some(Resonance { mass: m, width: w });
            for lo in [0.0, 4.0 * 0.1057 * 0.1057, 4.0 * 1.777 * 1.777, 1.0, 100.0] {
                for hi in [1e4, 1e6, 1.69e8] {
                    for x in [0.0, 1e-300, 0.5, 1.0 - f64::EPSILON / 2.0, 1.0] {
                        let s = draw_invariant(lo, hi, res, x);
                        assert!(
                            lo <= s && s <= hi,
                            "m {m}, Γ {w}: x = {x} drew s = {s:e} outside [{lo}, {hi}]"
                        );
                        // The unclamped map value, and the measure there and at
                        // the clamped one.
                        let (m2, mg) = (m * m, m * w);
                        let (t_lo, t_hi) = (((lo - m2) / mg).atan(), ((hi - m2) / mg).atan());
                        let raw = m2 + mg * (t_lo + (t_hi - t_lo) * x).tan();
                        // `ds/dx ∝ (s − m²)²/mΓ + mΓ`, so moving `s` by `δ` moves
                        // it by at most `2δ/|s − m²|` relative: no more than the
                        // rounding the clamp undoes. Near `θ = ±π/2` that is
                        // `tan`'s, amplified by `1/cos²θ`: a 160 GeV line of
                        // 2.6 MeV drawn up to `1.69·10⁸ GeV²` overshoots by about
                        // `10⁻⁸` relative.
                        let measure = |e: f64| invariant_measure(lo, hi, res, e);
                        let rel = (measure(s) - measure(raw)).abs() / measure(raw);
                        let bound = 2.0 * (s - raw).abs() / (raw - m2).abs() + 1e-15;
                        assert!(
                            rel <= bound,
                            "the clamp moved the measure by {rel:e} > {bound:e}"
                        );
                        assert!(
                            (s - raw).abs() <= 1e-6 * raw.abs().max(m2),
                            "the clamp moved s from {raw:e} to {s:e}"
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 3 * 5 * 3 * 5);
    }

    /// Every channel emits on-shell, momentum-conserving points across seeds and
    /// topologies.
    #[test]
    fn on_shell_and_conserving_fuzz() {
        let mut stream = SubStream::from_stream(0xD1A6, 2);
        for (sqrt_s, masses, subs) in topologies() {
            let ch = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs);
            assert_eq!(ch.ndim(), 3 * masses.len() - 4);
            for _ in 0..200 {
                let u = stream.uniforms::<f64>(ch.ndim());
                let pt = ch.sample(&u);
                assert_eq!(pt.momenta.len(), masses.len());
                let tot = total(&pt.momenta);
                assert!(
                    (tot[0] - sqrt_s).abs() < 1e-7 * sqrt_s,
                    "energy not conserved: {} vs {sqrt_s}",
                    tot[0]
                );
                for c in &tot[1..] {
                    assert!(c.abs() < 1e-7 * sqrt_s, "3-momentum not conserved: {c}");
                }
                for (p, &m) in pt.momenta.iter().zip(&masses) {
                    let scale = sqrt_s * sqrt_s;
                    assert!(
                        (p.m2() - m * m).abs() < 1e-6 * scale + 1e-6,
                        "off shell: m² = {} want {}",
                        p.m2(),
                        m * m
                    );
                    assert!(p.e() > 0.0 && p.e().is_finite());
                }
                assert!(pt.weight > 0.0 && pt.weight.is_finite());
            }
        }
    }

    /// The weight the walk accumulated and the density reconstructed from the
    /// realised momenta are reciprocal — a check with content, because the two are
    /// computed from different inputs.
    ///
    /// `sample` multiplies each draw measure and LIPS factor in as it draws, from
    /// the invariants it *drew*; `density` re-derives every one of them from the
    /// momenta the walk produced. A walk that sampled from one density and weighted
    /// by another — the failure a floorless spacelike pole produces, where the two
    /// disagree by orders of magnitude — separates them here. Agreement is not
    /// exact: the two arithmetic paths multiply the same factors in different
    /// orders, and the deepest tree here (`2 → 6`) accumulates ~1e-12 of relative
    /// reordering noise. The bound sits above that and some nine orders below the
    /// defect class it exists to catch, so it distinguishes a structural mismatch
    /// from rounding without being a fitted number.
    #[test]
    fn density_is_reciprocal_weight() {
        let mut stream = SubStream::from_stream(0xD1A7, 5);
        let mut worst = 0.0f64;
        for (sqrt_s, masses, subs) in topologies() {
            let ch = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs);
            for _ in 0..50 {
                let u = stream.uniforms::<f64>(ch.ndim());
                let pt = ch.sample(&u);
                let recip = 1.0 / ch.density(&pt.momenta);
                assert!(pt.weight > 0.0 && pt.weight.is_finite());
                let rel = (pt.weight - recip).abs() / recip;
                worst = worst.max(rel);
                assert!(
                    rel < 1e-9,
                    "walk weight {} vs 1/density {recip} (rel {rel:.3e})",
                    pt.weight
                );
            }
        }
        eprintln!("walk-weight vs density: worst relative disagreement {worst:.3e}");
    }

    /// A subsystem's cut-implied floor is the draw's lower edge: no point comes back
    /// below it, and the walk's weight is still the reciprocal of the density.
    ///
    /// The topology is the one the defect was diagnosed on — a massless zero-width
    /// pole on a pair's invariant, whose logarithmic map otherwise spends its tail
    /// fraction below the floor an unfloored draw has no way to know about. The
    /// unfloored channel is drawn on the same stream to show that the region really
    /// is populated without the floor, so the support claim is not vacuous.
    ///
    /// Reciprocity is the contract a mixture rests on: the floor enters `sample` and
    /// `density` through one expression, so raising it may move where the draws land
    /// but may never make the weight and the density disagree.
    #[test]
    fn a_floored_subsystem_draws_above_its_floor_and_stays_reciprocal() {
        const FLOOR: f64 = 400.0;
        let photon = Resonance {
            mass: 0.0,
            width: 0.0,
        };
        let build = || {
            DiagramChannel::from_topology_resonant(
                500.0,
                vec![0.0; 3],
                &[(vec![0, 1], Some(photon))],
            )
        };
        let floored =
            build().with_timelike_floors(&|slots| if slots == 0b011 { FLOOR } else { 0.0 });
        let plain = build();

        let mut stream = SubStream::from_stream(0xF100_2, 1);
        let (mut below_plain, mut worst_rel, mut lowest) = (0usize, 0.0f64, f64::INFINITY);
        for _ in 0..2_000 {
            let u = stream.uniforms::<f64>(floored.ndim());

            let pt = floored.sample(&u);
            let m2 = (pt.momenta[0] + pt.momenta[1]).m2();
            assert!(
                m2 >= FLOOR,
                "a floored channel drew the pair at m² {m2}, below its floor {FLOOR}"
            );
            lowest = lowest.min(m2);
            let recip = 1.0 / floored.density(&pt.momenta);
            assert!(pt.weight > 0.0 && pt.weight.is_finite());
            let rel = (pt.weight - recip).abs() / recip;
            worst_rel = worst_rel.max(rel);
            assert!(
                rel < 1e-9,
                "floored walk weight {} vs 1/density {recip} (rel {rel:.3e})",
                pt.weight
            );

            let bare = plain.sample(&u);
            if (bare.momenta[0] + bare.momenta[1]).m2() < FLOOR {
                below_plain += 1;
            }
        }
        eprintln!(
            "floored draws bottom out at m² {lowest:.4} against the floor {FLOOR}; \
             the unfloored map put {below_plain} of 2000 draws below it; \
             worst reciprocity {worst_rel:.3e}"
        );
        assert!(
            below_plain > 0,
            "the unfloored map never draws below the floor, so the floor removes nothing \
             and this test cannot see it work"
        );
        assert!(
            lowest < FLOOR * 1.05,
            "the floored draws stop well above the floor at {lowest}, so the lower edge \
             is not the floor"
        );
    }

    /// Monte-Carlo estimate of a channel's flat-weight average, with its standard
    /// error.
    fn mc_volume(ch: &DiagramChannel<f64>, seed: u64, n: usize) -> (f64, f64) {
        let mut stream = SubStream::from_stream(seed, 11);
        let ndim = ch.ndim();
        let mut sum = 0.0;
        let mut sum_sq = 0.0;
        for _ in 0..n {
            let u = stream.uniforms::<f64>(ndim);
            let w = ch.sample(&u).weight;
            sum += w;
            sum_sq += w * w;
        }
        let mean = sum / n as f64;
        let var = (sum_sq / n as f64 - mean * mean).max(0.0);
        (mean, (var / n as f64).sqrt())
    }

    /// The flat channel Jacobian reproduces the analytic massless phase-space
    /// volume `V_n` for 2→2 up to 2→6 topologies: the channel is a different
    /// parametrisation of the same invariant volume, so its flat integral matches.
    #[test]
    fn flat_volume_matches_massless_v_n() {
        for (sqrt_s, masses, subs) in topologies() {
            if masses.iter().any(|&m| m != 0.0) {
                continue;
            }
            let n = masses.len();
            let ch = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs);
            let (mean, err) = mc_volume(&ch, 0xF00D, 400_000);
            let analytic: f64 = massless_volume(sqrt_s, n);
            // A 2→2 channel has a constant weight (zero variance); fall back to a
            // tight relative bound there and use the MC error bar otherwise.
            let tol = (5.0 * err).max(1e-9 * analytic);
            eprintln!(
                "n={n} sub={subs:?}: channel V_n = {mean:.6e} ± {err:.2e}, \
                 analytic {analytic:.6e}, diff {:.2e}",
                (mean - analytic).abs()
            );
            assert!(
                (mean - analytic).abs() < tol,
                "n={n}: channel V_n {mean:.6e} ± {err:.2e} vs analytic {analytic:.6e}"
            );
        }
    }

    /// Known-wrong-tripping cross-check: the channel and flat RAMBO estimate the
    /// same volume `V_n` on the same masses, so their flat-MC estimates must agree
    /// within the combined MC error. A wrong invariant ordering or 2-body Jacobian
    /// would separate them.
    #[test]
    fn flat_volume_matches_flat_rambo() {
        for (sqrt_s, masses, subs) in topologies() {
            let n = masses.len();
            let ch = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs);
            let (m_ch, e_ch) = mc_volume(&ch, 0xBEEF, 400_000);

            let rambo = RamboChannel::new(sqrt_s, masses.clone());
            let mut stream = SubStream::from_stream(0xBEE5, 7);
            let mut sum = 0.0;
            let mut sum_sq = 0.0;
            let np = 400_000;
            for _ in 0..np {
                let u = stream.uniforms::<f64>(4 * n);
                let w = rambo.sample(&u).weight;
                sum += w;
                sum_sq += w * w;
            }
            let m_rb = sum / np as f64;
            let var = (sum_sq / np as f64 - m_rb * m_rb).max(0.0);
            let e_rb = (var / np as f64).sqrt();

            let err = (e_ch * e_ch + e_rb * e_rb).sqrt();
            let tol = (5.0 * err).max(1e-9 * m_rb);
            eprintln!(
                "n={n} sub={subs:?}: channel {m_ch:.6e} ± {e_ch:.2e} vs \
                 RAMBO {m_rb:.6e} ± {e_rb:.2e} (diff {:.2e})",
                (m_ch - m_rb).abs()
            );
            assert!(
                (m_ch - m_rb).abs() < tol,
                "n={n}: channel V_n {m_ch:.6e} disagrees with flat RAMBO {m_rb:.6e}"
            );
        }
    }

    /// Z-boson pole parameters used across the resonance tests.
    const M_Z: f64 = 91.1876;
    const G_Z: f64 = 2.4952;

    fn z_resonance() -> Resonance<f64> {
        Resonance {
            mass: M_Z,
            width: G_Z,
        }
    }

    /// Invariant mass² of the outgoing pair `(0, 1)`.
    fn s01(momenta: &[LorentzVector<f64>]) -> f64 {
        let (a, b) = (&momenta[0], &momenta[1]);
        let e = a.e() + b.e();
        let px = a.px() + b.px();
        let py = a.py() + b.py();
        let pz = a.pz() + b.pz();
        e * e - px * px - py * py - pz * pz
    }

    /// The Breit–Wigner draw is measure-preserving: averaging its `ds/dx` over
    /// uniform `x` reproduces the flat range integral `∫ ds = hi − lo`, since the
    /// Jacobian exactly cancels the sampling density. A wrong `ds/dθ` misses it.
    #[test]
    fn bw_map_is_measure_preserving() {
        let res = Some(z_resonance());
        let (lo, hi) = (0.0_f64, 250_000.0);
        let mut stream = SubStream::from_stream(0xB011, 9);
        let n = 400_000;
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..n {
            let x = stream.uniforms::<f64>(1)[0];
            let s = draw_invariant(lo, hi, res, x);
            let w = invariant_measure(lo, hi, res, s);
            sum += w;
            sum_sq += w * w;
        }
        let mean = sum / n as f64;
        let err = ((sum_sq / n as f64 - mean * mean).max(0.0) / n as f64).sqrt();
        eprintln!("BW ∫ds = {mean:.6e} ± {err:.2e}, want {:.6e}", hi - lo);
        assert!(
            (mean - (hi - lo)).abs() < 5.0 * err,
            "BW measure not preserving: ∫ds = {mean:.6e} ± {err:.2e} vs {:.6e}",
            hi - lo
        );
    }

    /// A massless zero-width pole (the `gamma* -> l+ l-` case) at the kinematic
    /// edge `lo = 0`. Its invariant is the pair mass², drawn over the full range.
    fn photon_resonance() -> Resonance<f64> {
        Resonance {
            mass: 0.0,
            width: 0.0,
        }
    }

    /// The zero-width log map is measure-preserving, exactly as the Breit–Wigner
    /// map is: averaging `ds/dx` over uniform `x` must reproduce `∫ ds = hi − lo`.
    /// This is what pins the *two-piece* Jacobian — a map that silently dropped the
    /// sub-floor linear piece, or mismatched the `1/(1−frac)` normalisation on the
    /// log piece, would bias every cross section using it.
    #[test]
    fn log_map_is_measure_preserving() {
        let res = Some(photon_resonance());
        let (lo, hi) = (0.0_f64, 250_000.0);
        let mut stream = SubStream::from_stream(0xF07E, 3);
        let n = 400_000;
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..n {
            let x = stream.uniforms::<f64>(1)[0];
            let s = draw_invariant(lo, hi, res, x);
            let w = invariant_measure(lo, hi, res, s);
            sum += w;
            sum_sq += w * w;
        }
        let mean = sum / n as f64;
        let err = ((sum_sq / n as f64 - mean * mean).max(0.0) / n as f64).sqrt();
        eprintln!("log ∫ds = {mean:.6e} ± {err:.2e}, want {:.6e}", hi - lo);
        assert!(
            (mean - (hi - lo)).abs() < 5.0 * err,
            "log measure not preserving: ∫ds = {mean:.6e} ± {err:.2e} vs {:.6e}",
            hi - lo
        );
    }

    /// Above its floor the log map turns the `1/s` rise of a massless pole into a
    /// *constant* integrand — `measure(s)/s = ln(t_hi/t0)/(1−frac)` at every `x` —
    /// so the estimator has zero variance there. This is the sharpest pin on
    /// `ds/dx`, and the property the flat draw lacked: against `1/s` a flat draw's
    /// estimator spans the full dynamic range of the propagator.
    #[test]
    fn log_map_zero_variance_on_one_over_s() {
        let res = Some(photon_resonance());
        let (lo, hi) = (0.0_f64, 250_000.0);
        let m = log_scale(lo, hi, res).expect("massless pole takes the log map");
        let analytic = (m.t_hi / m.t0).ln() / (1.0 - LOG_MAP_TAIL_FRACTION);
        // Sample strictly above the floor fraction, where the log piece applies.
        for k in 0..=40 {
            let x = LOG_MAP_TAIL_FRACTION + (1.0 - LOG_MAP_TAIL_FRACTION) * k as f64 / 40.0;
            let s = draw_invariant(lo, hi, res, x);
            let est = invariant_measure(lo, hi, res, s) / s;
            assert!(
                (est - analytic).abs() < 1e-12 * analytic,
                "measure/s = {est:.12e} not constant at analytic {analytic:.12e}"
            );
        }
    }

    /// A kinematic edge already at or above the floor leaves no sub-floor region,
    /// so the logarithmic piece must take the whole draw. Were the linear piece
    /// still allotted its share of `x`, that share would map onto the zero-width
    /// interval `[t_lo, t0]` and carry zero measure — every point drawn there gets
    /// an infinite weight, and any channel evaluating its density at such a point
    /// reports zero. Both are caught here: the measure stays finite and positive,
    /// and the draw stays inside `[lo, hi]`, right across the `x` range the linear
    /// piece would otherwise have claimed.
    #[test]
    fn log_map_without_subfloor_region_stays_finite() {
        // `lo` above the 10 GeV^2 floor: `t_lo = lo > floor`, so `frac = 0`.
        let (lo, hi) = (400.0_f64, 250_000.0);
        let res = Some(photon_resonance());
        let m = log_scale(lo, hi, res).expect("massless pole above the floor still log-maps");
        assert_eq!(m.frac, 0.0, "no sub-floor region means no linear piece");
        assert_eq!(m.t0, m.t_lo, "the log piece starts at the kinematic edge");
        for k in 0..=100 {
            let x = k as f64 / 100.0;
            let s = draw_invariant(lo, hi, res, x);
            let w = invariant_measure(lo, hi, res, s);
            assert!(
                (lo..=hi).contains(&s),
                "draw left the range at x = {x}: s = {s:.6e}"
            );
            assert!(
                w > 0.0 && w.is_finite(),
                "measure not finite and positive at x = {x}: s = {s:.6e}, w = {w:.6e}"
            );
        }
    }

    /// The log map only claims the draw when the pole sits at or below the
    /// kinematic floor and the range is wide enough to hold the floor. A
    /// finite-width pole must still route to the Breit–Wigner branch, and a
    /// zero-width pole *inside* the range must fall back to the flat draw rather
    /// than take a log map whose shifted lower limit would be negative.
    #[test]
    fn log_map_claims_only_zero_width_poles_below_threshold() {
        let hi = 250_000.0_f64;
        assert!(
            log_scale(0.0, hi, Some(z_resonance())).is_none(),
            "a finite-width pole belongs to the Breit-Wigner branch"
        );
        assert!(
            log_scale(0.0, hi, None).is_none(),
            "a line with no pole keeps the flat draw"
        );
        // Zero-width pole above the kinematic floor: singularity inside the range.
        let heavy = Resonance {
            mass: 100.0,
            width: 0.0,
        };
        assert!(
            log_scale(0.0, hi, Some(heavy)).is_none(),
            "a zero-width pole inside the range is not regulated by the log map"
        );
        assert!(
            log_scale(100.0 * 100.0, hi, Some(heavy)).is_some(),
            "the same pole at the kinematic floor does take the log map"
        );
    }

    /// The Breit–Wigner map turns `∫ ds · BW(s)` into a constant integrand: with
    /// the exact `ds/dθ`, `measure(s)·BW(s)` equals the analytic
    /// `∫BW ds = (θ_hi−θ_lo)/mΓ` at every `x`, so the estimator has zero variance.
    /// A wrong Jacobian breaks the constancy — the sharpest pin on `ds/dθ`.
    #[test]
    fn bw_map_zero_variance_on_bw_integrand() {
        let res = Some(z_resonance());
        let (lo, hi) = (100.0_f64, 250_000.0);
        let (m2, mg) = (M_Z * M_Z, M_Z * G_Z);
        let bw = |s: f64| 1.0 / ((s - m2).powi(2) + mg * mg);
        let analytic = (((hi - m2) / mg).atan() - ((lo - m2) / mg).atan()) / mg;
        for k in 0..=40 {
            let x = k as f64 / 40.0;
            let s = draw_invariant(lo, hi, res, x);
            let est = invariant_measure(lo, hi, res, s) * bw(s);
            assert!(
                (est - analytic).abs() < 1e-12 * analytic,
                "measure·BW = {est:.12e} not constant at analytic ∫BW = {analytic:.12e}"
            );
        }
    }

    /// Importance sampling reshapes variance, not volume: a channel with
    /// Breit–Wigner invariant maps installed still integrates to the massless
    /// phase-space volume `V_n`. A draw/measure mismatch would bias this.
    #[test]
    fn resonant_channel_volume_still_v_n() {
        let z = Some(z_resonance());
        // (√s, outgoing masses, one (subsystem, resonance) list per channel).
        type Case = (f64, Vec<f64>, Vec<(Vec<usize>, Option<Resonance<f64>>)>);
        let cases: Vec<Case> = vec![
            (500.0, vec![0.0; 3], vec![(vec![0, 1], z)]),
            (
                600.0,
                vec![0.0; 4],
                vec![(vec![0, 1], z), (vec![2, 3], None)],
            ),
            // A Breit–Wigner on the *second* pair — the non-prefix subsystem the
            // routing-aware classifier recovers — must be volume-neutral too.
            (
                600.0,
                vec![0.0; 4],
                vec![(vec![0, 1], None), (vec![2, 3], z)],
            ),
            (
                700.0,
                vec![0.0; 5],
                vec![
                    (vec![1, 2, 3, 4], None),
                    (vec![3, 4], z),
                    (vec![1, 2], None),
                ],
            ),
        ];
        for (sqrt_s, masses, subs) in cases {
            let n = masses.len();
            let ch = DiagramChannel::from_topology_resonant(sqrt_s, masses.clone(), &subs);
            let (mean, err) = mc_volume(&ch, 0xF11D, 2_000_000);
            let analytic: f64 = massless_volume(sqrt_s, n);
            let tol = (6.0 * err).max(1e-9 * analytic);
            eprintln!(
                "n={n}: resonant V_n = {mean:.6e} ± {err:.2e}, analytic {analytic:.6e}, \
                 diff {:.2e}",
                (mean - analytic).abs()
            );
            assert!(
                (mean - analytic).abs() < tol,
                "n={n}: resonant channel V_n {mean:.6e} ± {err:.2e} vs analytic {analytic:.6e}"
            );
        }
    }

    /// Monte-Carlo estimate of `∫ dΦ_n f` and the sample variance of the per-point
    /// estimator `weight·f`, for a resonant integrand `f`.
    fn mc_integrand(
        ch: &DiagramChannel<f64>,
        seed: u64,
        n: usize,
        f: impl Fn(&[LorentzVector<f64>]) -> f64,
    ) -> (f64, f64) {
        let mut stream = SubStream::from_stream(seed, 13);
        let ndim = ch.ndim();
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..n {
            let u = stream.uniforms::<f64>(ndim);
            let pt = ch.sample(&u);
            let v = pt.weight * f(&pt.momenta);
            sum += v;
            sum_sq += v * v;
        }
        let mean = sum / n as f64;
        let var = (sum_sq / n as f64 - mean * mean).max(0.0);
        (mean, var)
    }

    /// On a Z-pole process (`2 → 3` with a `{0,1}` resonant pair recoiling against a
    /// massless leg), the Breit–Wigner channel and flat RAMBO estimate the same
    /// resonant cross section, but the BW channel's per-point variance is far below
    /// flat RAMBO's at fixed `N` — the point of the importance map.
    #[test]
    fn z_pole_lower_variance_than_flat_rambo() {
        let (m2, mg) = (M_Z * M_Z, M_Z * G_Z);
        let bw = |p: &[LorentzVector<f64>]| 1.0 / ((s01(p) - m2).powi(2) + mg * mg);
        let sqrt_s = 500.0;
        let masses = vec![0.0; 3];

        let ch = DiagramChannel::from_topology_resonant(
            sqrt_s,
            masses.clone(),
            &[(vec![0, 1], Some(z_resonance()))],
        );
        let rb = DiagramChannel::from_topology(sqrt_s, masses.clone(), &[vec![0, 1]]);

        let n = 400_000;
        let (mean_ch, var_ch) = mc_integrand(&ch, 0x2110, n, bw);
        let (mean_rb, var_rb) = mc_integrand(&rb, 0x2111, n, bw);

        let err = ((var_ch + var_rb) / n as f64).sqrt();
        eprintln!(
            "Z-pole σ: BW {mean_ch:.6e} (var {var_ch:.3e}) vs flat {mean_rb:.6e} \
             (var {var_rb:.3e}); var ratio {:.2e}",
            var_ch / var_rb
        );
        assert!(
            (mean_ch - mean_rb).abs() < 6.0 * err,
            "resonant σ disagrees: BW {mean_ch:.6e} vs flat {mean_rb:.6e} (err {err:.2e})"
        );
        assert!(
            var_ch < var_rb,
            "BW variance {var_ch:.3e} not below flat RAMBO variance {var_rb:.3e}"
        );
    }

    /// The sampled invariant-mass distribution of the resonant pair reproduces the
    /// analytic Breit–Wigner line shape. The differential cross section of a
    /// resonant integrand factorises as `dσ/ds ∝ (ŝ − s)·BW(s)` (the two-body
    /// phase-space factor times the pole); binning `weight·BW` from the channel must
    /// track that curve. A mis-sampled pole would distort the line shape even where
    /// σ stays unchanged.
    #[test]
    fn z_pole_histogram_matches_breit_wigner() {
        let (m2, mg) = (M_Z * M_Z, M_Z * G_Z);
        let bw = |p: &[LorentzVector<f64>]| 1.0 / ((s01(p) - m2).powi(2) + mg * mg);
        let sqrt_s = 500.0;
        let s_hat = sqrt_s * sqrt_s;
        let masses = vec![0.0; 3];
        let ch = DiagramChannel::from_topology_resonant(
            sqrt_s,
            masses.clone(),
            &[(vec![0, 1], Some(z_resonance()))],
        );

        let window = 30.0 * mg;
        let (win_lo, win_hi) = (m2 - window, m2 + window);
        let nbins = 24usize;
        let bin_w = (win_hi - win_lo) / nbins as f64;
        let mut hist = vec![0.0_f64; nbins];
        let mut hist_sq = vec![0.0_f64; nbins];
        let mut count = vec![0usize; nbins];

        let mut stream = SubStream::from_stream(0x2112, 17);
        let n = 2_000_000;
        for _ in 0..n {
            let u = stream.uniforms::<f64>(ch.ndim());
            let pt = ch.sample(&u);
            let s = s01(&pt.momenta);
            if s < win_lo || s >= win_hi {
                continue;
            }
            let k = ((s - win_lo) / bin_w) as usize;
            let v = pt.weight * bw(&pt.momenta);
            hist[k] += v;
            hist_sq[k] += v * v;
            count[k] += 1;
        }

        // Analytic antiderivative of `(ŝ − s)·BW(s)`:
        //   A(s) = (ŝ−m²)/mΓ · atan((s−m²)/mΓ) − ½·ln((s−m²)²+(mΓ)²).
        let anti = |s: f64| {
            (s_hat - m2) / mg * ((s - m2) / mg).atan() - 0.5 * ((s - m2).powi(2) + mg * mg).ln()
        };

        let mut mc: Vec<f64> = Vec::new();
        let mut mc_err: Vec<f64> = Vec::new();
        let mut an: Vec<f64> = Vec::new();
        for k in 0..nbins {
            if count[k] < 200 {
                continue;
            }
            let mean = hist[k] / n as f64;
            let err = ((hist_sq[k] / n as f64 - mean * mean).max(0.0) / n as f64).sqrt();
            let lo = win_lo + k as f64 * bin_w;
            mc.push(mean);
            mc_err.push(err);
            an.push(anti(lo + bin_w) - anti(lo));
        }
        assert!(mc.len() >= 12, "too few populated bins: {}", mc.len());

        let s_mc: f64 = mc.iter().sum();
        let s_an: f64 = an.iter().sum();
        let mut chi2 = 0.0;
        for i in 0..mc.len() {
            let p_mc = mc[i] / s_mc;
            let p_an = an[i] / s_an;
            let e = (mc_err[i] / s_mc).max(1e-12);
            chi2 += ((p_mc - p_an) / e).powi(2);
        }
        let dof = mc.len() as f64;
        eprintln!(
            "Z-pole line shape: {} bins, χ²/dof = {:.2}",
            mc.len(),
            chi2 / dof
        );
        assert!(
            chi2 / dof < 3.0,
            "sampled line shape departs from analytic BW: χ²/dof = {:.2}",
            chi2 / dof
        );
    }

    // ── T-channel spine ─────────────────────────────────────────────────────────

    /// A massive-beam t-channel window with both endpoints strictly below zero,
    /// the regime where the peripheral map is well-defined (a massless beam pins
    /// `t_max = 0`, the collinear edge).
    fn t_window() -> (f64, f64, f64) {
        // √s = 500, equal 80 GeV beams, massless final state: t_max < 0.
        let tk = t_kinematics(500.0 * 500.0, 80.0 * 80.0, 80.0 * 80.0, 0.0, 0.0);
        (tk.t_min, tk.t_max, 0.0)
    }

    /// The t-draw is measure-preserving: averaging `dt/dx` over uniform `x`
    /// reproduces the flat range integral `∫ dt = t_max − t_min`, since the
    /// Jacobian exactly cancels the sampling density. A wrong `dt/dx` misses it.
    #[test]
    fn t_map_is_measure_preserving() {
        let (t_min, t_max, m2) = t_window();
        assert!(t_max < 0.0 && t_min < t_max, "window must be spacelike");
        let mut stream = SubStream::from_stream(0x7C01, 41);
        let n = 400_000;
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..n {
            let x = stream.uniforms::<f64>(1)[0];
            let t = draw_t(t_min, t_max, m2, x);
            assert!(t <= 0.0, "sampled t = {t} not spacelike");
            let w = t_measure(t_min, t_max, m2, t);
            sum += w;
            sum_sq += w * w;
        }
        let mean = sum / n as f64;
        let err = ((sum_sq / n as f64 - mean * mean).max(0.0) / n as f64).sqrt();
        let want = t_max - t_min;
        eprintln!("t-map ∫dt = {mean:.6e} ± {err:.2e}, want {want:.6e}");
        assert!(
            (mean - want).abs() < 5.0 * err,
            "t measure not preserving: ∫dt = {mean:.6e} ± {err:.2e} vs {want:.6e}"
        );
    }

    /// With the exact `dt/dx`, `measure(t)·(1/(t−m²))` is a constant at every `x`:
    /// the map's density is exactly `∝ 1/(m²−t)`, so an estimator of `∫ dt/(t−m²)`
    /// has zero variance. A wrong Jacobian breaks the constancy — the sharpest pin
    /// on `dt/dx`, tested for a massless and a massive spacelike propagator.
    #[test]
    fn t_map_zero_variance_on_propagator() {
        let (t_min, t_max, _) = t_window();
        for m2 in [0.0_f64, 91.1876 * 91.1876] {
            let analytic = -((m2 - t_min) / (m2 - t_max)).ln();
            for k in 0..=40 {
                let x = k as f64 / 40.0;
                let t = draw_t(t_min, t_max, m2, x);
                let est = t_measure(t_min, t_max, m2, t) * (1.0 / (t - m2));
                assert!(
                    (est - analytic).abs() < 1e-10 * analytic.abs(),
                    "measure·1/(t−m²) = {est:.12e} not constant at {analytic:.12e} (m²={m2})"
                );
            }
        }
    }

    /// Beam mass moves the spacelike bounds: a massless beam pins `t_max = 0` (the
    /// collinear edge), while a massive initial state pushes `t_max` strictly below
    /// zero — the boundary condition note-07 2.9.3 flags as the classic wrong
    /// default. Both bounds stay `≤ 0`.
    #[test]
    fn t_bounds_include_initial_state_mass() {
        let s = 500.0_f64 * 500.0;
        let massless = t_kinematics(s, 0.0, 0.0, 0.0, 0.0);
        assert!(
            massless.t_max.abs() < 1e-6,
            "massless beam should pin t_max = 0, got {}",
            massless.t_max
        );
        let massive = t_kinematics(s, 80.0 * 80.0, 80.0 * 80.0, 0.0, 0.0);
        assert!(
            massive.t_max < -1.0,
            "massive initial state must push t_max below 0, got {}",
            massive.t_max
        );
        assert!(massive.t_min < massive.t_max && massive.t_max <= 0.0);
    }

    /// A *spacelike* incoming line pushes the transfer's upper edge off the pole in
    /// exact proportion to its own virtuality: with a massless spectator beam and a
    /// massless emitted subsystem,
    ///
    /// ```text
    /// t_max = t_in · s_recoil / s
    /// ```
    ///
    /// which is `0` when the incoming line is on shell and massless (the collinear
    /// edge) and strictly negative otherwise. The peripheral kinematics is
    /// algebraically fine for `t_in < 0` — nothing in it assumes a timelike incoming
    /// leg — so a chain of spacelike lines can reuse it, and only the ends of such a
    /// chain sit on the edge.
    #[test]
    fn a_spacelike_incoming_line_pushes_the_transfer_edge_off_the_pole() {
        let s = 500.0_f64 * 500.0;
        for &t_in in &[0.0, -1.0, -400.0, -25_000.0] {
            for &s_recoil in &[0.0, 100.0, 40_000.0, 0.5 * s] {
                let tk = t_kinematics(s, t_in, 0.0, 0.0, s_recoil);
                let expected = t_in * s_recoil / s;
                assert!(
                    (tk.t_max - expected).abs() <= 1e-9 * s,
                    "t_max = {} not t_in·s_recoil/s = {expected} (t_in = {t_in}, \
                     s_recoil = {s_recoil})",
                    tk.t_max
                );
                assert!(tk.t_max <= 0.0 && tk.t_min <= tk.t_max);
            }
        }
        // The two ways the edge reaches the pole, kept visible so the formula is not
        // read as "an interior rung is always safe".
        assert_eq!(t_kinematics(s, 0.0, 0.0, 0.0, 40_000.0).t_max, 0.0);
        assert_eq!(t_kinematics(s, -400.0, 0.0, 0.0, 0.0).t_max, 0.0);
    }

    /// An interior rung of a peripheral chain scatters a *spacelike* incoming line,
    /// so the frame it is built in has to be constructible from a negative `m²`.
    /// [`beam_momenta_m2`] is that construction: the line comes out with
    /// `E < |p⃗|` — the statement that it is off shell in the spacelike direction —
    /// and with its invariant reproduced, while the spectator beam stays on shell.
    ///
    /// The mass-taking [`beam_momenta`] cannot express this at all: `√(m²)` of a
    /// negative invariant is not a real number.
    #[test]
    fn a_spacelike_incoming_line_has_a_frame_of_its_own() {
        let sqrt_s = 500.0_f64;
        let mb2 = 80.0 * 80.0;
        for &ma2 in &[-1.0_f64, -400.0, -25_000.0, -240_000.0] {
            let [a, b] = beam_momenta_m2(sqrt_s, ma2, mb2);
            let scale = sqrt_s * sqrt_s;
            assert!(
                (a.m2() - ma2).abs() < 1e-9 * scale,
                "incoming line m² = {} not {ma2}",
                a.m2()
            );
            assert!(
                (b.m2() - mb2).abs() < 1e-9 * scale,
                "spectator m² = {} not {mb2}",
                b.m2()
            );
            assert!(
                a.e() < a.p3_squared().sqrt(),
                "a spacelike line should carry E = {} below |p| = {}",
                a.e(),
                a.p3_squared().sqrt()
            );
            assert!(
                (a.e() + b.e() - sqrt_s).abs() < 1e-9 * sqrt_s,
                "the two do not add up to the system energy"
            );
            assert!(
                (a.pz() + b.pz()).abs() < 1e-9 * sqrt_s,
                "the two do not balance along the beam axis"
            );
        }
        // On shell it is the mass-taking form, exactly — a chain's first rung reads
        // the collision's own beams through this path.
        let [a, b] = beam_momenta_m2(sqrt_s, 80.0 * 80.0, mb2);
        let [ra, rb] = beam_momenta(sqrt_s, 80.0, 80.0);
        assert_eq!((a.e(), a.pz()), (ra.e(), ra.pz()));
        assert_eq!((b.e(), b.pz()), (rb.e(), rb.pz()));
    }

    /// The rotation between rungs is a rotation: it is the identity on `+z` — which
    /// is the only axis a single-rung spine ever sees, and why one is bit-identical
    /// to a chain of length one — and it preserves invariants and relative angles on
    /// every other axis while actually moving the vector.
    #[test]
    fn the_inter_rung_rotation_is_a_rotation() {
        let v = LorentzVector::new(7.0_f64, 1.0, -2.0, 3.0);
        let w = LorentzVector::new(5.0_f64, -0.5, 0.25, -4.0);
        let identity = rotate_from_z(v, [0.0, 0.0, 1.0]);
        assert_eq!(
            (identity.e(), identity.px(), identity.py(), identity.pz()),
            (v.e(), v.px(), v.py(), v.pz()),
            "the +z axis must leave a vector bit-identical"
        );
        let mut moved = 0usize;
        for axis in [
            [0.0_f64, 0.0, -1.0],
            [1.0, 0.0, 0.0],
            [0.6, 0.8, 0.0],
            [0.36, 0.48, 0.8],
            [-0.36, 0.48, -0.8],
        ] {
            let rv = rotate_from_z(v, axis);
            let rw = rotate_from_z(w, axis);
            assert!(
                (rv.m2() - v.m2()).abs() < 1e-12 * v.e() * v.e(),
                "the rotation changed an invariant: {} vs {}",
                rv.m2(),
                v.m2()
            );
            let dot = |a: LorentzVector<f64>, b: LorentzVector<f64>| {
                a.px() * b.px() + a.py() * b.py() + a.pz() * b.pz()
            };
            assert!(
                (dot(rv, rw) - dot(v, w)).abs()
                    < 1e-12 * v.p3_squared().sqrt() * w.p3_squared().sqrt(),
                "the rotation changed a relative angle"
            );
            // `+z` itself must land on the axis, which is what makes it *this*
            // rotation and not merely some rotation.
            let z = rotate_from_z(LorentzVector::new(1.0, 0.0, 0.0, 1.0), axis);
            for (got, want) in [(z.px(), axis[0]), (z.py(), axis[1]), (z.pz(), axis[2])] {
                assert!((got - want).abs() < 1e-12, "+z did not land on the axis");
            }
            if (rv.px() - v.px()).abs() + (rv.py() - v.py()).abs() + (rv.pz() - v.pz()).abs() > 1e-6
            {
                moved += 1;
            }
        }
        assert_eq!(moved, 5, "some axis left the vector where it was");
    }

    /// A controlled three-rung ladder is a valid map: it consumes exactly its own
    /// dimension, emits on-shell momentum-conserving points, keeps every transfer
    /// spacelike, and its two weightings agree.
    ///
    /// The dimension is the check with the most content here. A chain of `r` rungs
    /// spends `2r` coordinates on the transfers and azimuths, one on each composite
    /// blob's invariant and one on each running remainder's, and the rest inside the
    /// blobs' own decay trees; that it lands on `3n−4` is not arranged anywhere, and
    /// a rung that drew an invariant the kinematics had already fixed would break it.
    #[test]
    fn a_three_rung_ladder_is_a_valid_map() {
        let z = z_resonance();
        let ch = DiagramChannel::from_topology_ladder(
            600.0,
            [0.0, 0.0],
            vec![0.0, 0.0, 0.0, 0.0, 0.0],
            &[
                (vec![4], None, 0.0),
                (vec![0, 1], Some(z), 0.0),
                (vec![2], None, 80.4),
            ],
            (vec![3], None),
        );
        assert_eq!(ch.ndim(), 3 * 5 - 4);
        assert_eq!(ch.spine_poles().len(), 3);
        let beams = beam_momenta::<f64>(600.0, 0.0, 0.0);
        let mut stream = SubStream::from_stream(0x1ADDE, 11);
        let mut worst_gap = 0.0f64;
        for _ in 0..3000 {
            let u = stream.uniforms::<f64>(ch.ndim());
            let pt = ch.sample(&u);
            let tot = total(&pt.momenta);
            assert!((tot[0] - 600.0).abs() < 1e-6 * 600.0, "energy: {}", tot[0]);
            for c in &tot[1..] {
                assert!(c.abs() < 1e-6 * 600.0, "3-momentum: {c}");
            }
            for p in &pt.momenta {
                assert!(p.m2().abs() < 1e-4, "off shell: m² = {}", p.m2());
            }
            // The running transfers, read off the chain's own prefixes.
            for slots in [vec![4], vec![4, 0, 1], vec![4, 0, 1, 2]] {
                let mut acc = LorentzVector::new(0.0, 0.0, 0.0, 0.0);
                for s in slots {
                    let p = pt.momenta[s];
                    acc = LorentzVector::new(
                        acc.e() + p.e(),
                        acc.px() + p.px(),
                        acc.py() + p.py(),
                        acc.pz() + p.pz(),
                    );
                }
                let t = transfer_invariant(beams[0], acc);
                assert!(t <= 1e-6, "a running transfer came out timelike: {t}");
            }
            let recip = 1.0 / ch.density(&pt.momenta);
            worst_gap = worst_gap.max((pt.weight - recip).abs() / recip);
        }
        eprintln!("three-rung ladder walk-vs-density worst {worst_gap:.3e}");
        assert!(
            worst_gap < 1e-9,
            "walk and density disagree by {worst_gap:.3e}"
        );
    }

    /// Threshold kinematics: as `√s → (m₁+m₂)` the emitted momentum `p*` vanishes,
    /// so the whole spacelike window collapses to a point. A map that ignored the
    /// threshold would keep sampling a finite range and bias the integral.
    #[test]
    fn t_channel_threshold_window_collapses() {
        let (m1, m2) = (40.0_f64, 40.0);
        let (s1, s2) = (m1 * m1, m2 * m2);
        // Light beams so √s can approach the final-state threshold from above.
        let wide = t_kinematics(300.0 * 300.0, 0.0, 0.0, s1, s2);
        let near = t_kinematics((m1 + m2 + 0.01).powi(2), 0.0, 0.0, s1, s2);
        assert!(
            near.pstar < 1e-2 * wide.pstar,
            "p* did not collapse near threshold: {} vs {}",
            near.pstar,
            wide.pstar
        );
        let (wide_w, near_w) = (wide.t_max - wide.t_min, near.t_max - near.t_min);
        assert!(
            near_w < 1e-2 * wide_w,
            "spacelike window {near_w:.3e} did not collapse near threshold (wide {wide_w:.3e})"
        );
    }

    /// Every composite node of a channel, as the `(mask, shape)` pair that keys its
    /// [`SubsystemMemo`] slot.
    fn memo_keys(ch: &DiagramChannel<f64>) -> Vec<(u64, u128)> {
        fn walk(node: &Node<f64>, out: &mut Vec<(u64, u128)>) {
            if let Node::Branch(b) = node {
                out.push((b.mask, b.shape));
                walk(&b.left, out);
                walk(&b.right, out);
            }
        }
        let mut out = Vec::new();
        match &ch.topology {
            ChannelTopology::Timelike(root) => {
                out.push((root.mask, root.shape));
                walk(&root.left, &mut out);
                walk(&root.right, &mut out);
            }
            ChannelTopology::Spine(spine) => {
                for rung in &spine.rungs {
                    walk(&rung.emitted, &mut out);
                }
                walk(&spine.recoil, &mut out);
            }
            ChannelTopology::OneBody => {}
        }
        out
    }

    /// A spread of channels over one five-body final state, the way a per-diagram
    /// mixture holds them: several timelike trees and several spines, all pricing
    /// the same configurations.
    fn five_body_mixture() -> (f64, Vec<f64>, Vec<DiagramChannel<f64>>) {
        let sqrt_s = 700.0;
        let masses = vec![0.0; 5];
        let z = z_resonance();
        let channels = vec![
            DiagramChannel::from_topology(sqrt_s, masses.clone(), &[vec![0, 1]]),
            DiagramChannel::from_topology(sqrt_s, masses.clone(), &[vec![3, 4]]),
            DiagramChannel::from_topology(sqrt_s, masses.clone(), &[vec![1, 2, 3, 4], vec![3, 4]]),
            DiagramChannel::from_topology(sqrt_s, masses.clone(), &[vec![0, 1, 2], vec![0, 1]]),
            DiagramChannel::from_topology_resonant(
                sqrt_s,
                masses.clone(),
                &[(vec![0, 1], Some(z))],
            ),
            DiagramChannel::from_topology_ladder(
                sqrt_s,
                [0.0, 0.0],
                masses.clone(),
                &[(vec![4], None, 0.0), (vec![0, 1], Some(z), 80.4)],
                (vec![2, 3], None),
            ),
            DiagramChannel::from_topology_ladder(
                sqrt_s,
                [0.0, 0.0],
                masses.clone(),
                &[(vec![0], None, 0.0), (vec![1, 2], None, 80.4)],
                (vec![3, 4], None),
            ),
        ];
        (sqrt_s, masses, channels)
    }

    /// Each coordinate's role comes from the walk that reads the coordinate, so
    /// the roles follow the draw order exactly: a split's invariants, then its
    /// polar angle and azimuth, then its composite daughters' decays. A
    /// t-channel rung's transfer stands in for its polar angle. The hand-written
    /// sequences pin the order and the core/decay split on each kind of node,
    /// including a symmetric pair's two-invariant draw. The census checks every
    /// mixture channel for one role per coordinate and one azimuth per two-body
    /// split, which catches a role taken out of step with the cursor.
    #[test]
    fn coordinate_roles_follow_the_walk() {
        use CoordRole::{Azimuth, DecayAzimuth, DecayPolar, Invariant, Polar};
        let two = DiagramChannel::from_topology(100.0, vec![0.0; 2], &[]);
        assert_eq!(two.coordinate_roles(), [Polar, Azimuth]);

        let three = DiagramChannel::from_topology(100.0, vec![0.0; 3], &[vec![0, 1]]);
        assert_eq!(
            three.coordinate_roles(),
            [Invariant, Polar, Azimuth, DecayPolar, DecayAzimuth]
        );

        let z = z_resonance();
        let pair = DiagramChannel::from_topology_resonant(
            500.0,
            vec![0.0; 4],
            &[(vec![0, 1], Some(z)), (vec![2, 3], Some(z))],
        )
        .with_symmetric_pairs();
        assert_eq!(
            pair.resonant_pair_splits(),
            1,
            "the pair must draw either-first"
        );
        assert_eq!(
            pair.coordinate_roles(),
            [
                Invariant,
                Invariant,
                Polar,
                Azimuth,
                DecayPolar,
                DecayAzimuth,
                DecayPolar,
                DecayAzimuth
            ]
        );

        let t = DiagramChannel::from_topology_tchannel(
            100.0,
            [0.0; 2],
            vec![0.0; 2],
            (vec![0], None),
            (vec![1], None),
            0.0,
        );
        assert_eq!(t.coordinate_roles(), [Invariant, Azimuth]);

        let (_, masses, channels) = five_body_mixture();
        for c in &channels {
            let roles = c.coordinate_roles();
            assert_eq!(roles.len(), c.ndim(), "{}", c.map_key());
            let azimuths = roles
                .iter()
                .filter(|r| matches!(r, Azimuth | DecayAzimuth))
                .count();
            assert_eq!(azimuths, masses.len() - 1, "{}", c.map_key());
        }
    }

    /// Sharing the subsystem memo across a mixture's channels moves no channel's
    /// density by a single bit.
    ///
    /// The memo hands one channel a four-momentum another channel summed, which is
    /// the same computation only if the two summed the same legs in the same
    /// bracketing — a sum of four-momenta is not associative, and keying on the leg
    /// mask alone would quietly reassociate the mixture's weights. Each channel is
    /// therefore priced twice at the same configuration: once against
    /// [`SubsystemMemo::disabled`], which holds nothing and so is the plain
    /// recursion, and once against a memo every *other* channel has already written
    /// to. The sweep is repeated in reverse channel order, since a key that failed
    /// to separate two subtrees would produce an answer that depends on who wrote
    /// the slot first.
    #[test]
    fn a_shared_memo_leaves_every_channel_density_bit_identical() {
        let (sqrt_s, masses, channels) = five_body_mixture();

        // Non-vacuity: the mixture really does route the same subsystem through
        // several channels, so the sweeps below exercise hits and not only misses.
        let all: Vec<(u64, u128)> = channels.iter().flat_map(memo_keys).collect();
        let distinct: std::collections::BTreeSet<(u64, u128)> = all.iter().copied().collect();
        assert!(
            distinct.len() < all.len(),
            "no subsystem is shared between these channels, so the test would prove nothing"
        );

        let mut stream = SubStream::from_stream(0x5EED_7, 7);
        for round in 0..40 {
            let src = round % channels.len();
            let u = stream.uniforms::<f64>(channels[src].ndim());
            let momenta = channels[src].sample(&u).momenta;

            let plain: Vec<f64> = channels
                .iter()
                .map(|c| {
                    let mut off = SubsystemMemo::disabled();
                    c.density_at_memo(sqrt_s, &momenta, &mut off)
                })
                .collect();

            for reversed in [false, true] {
                let mut memo = SubsystemMemo::new(masses.len());
                memo.next_point();
                let order: Vec<usize> = if reversed {
                    (0..channels.len()).rev().collect()
                } else {
                    (0..channels.len()).collect()
                };
                for j in order {
                    let shared = channels[j].density_memo(&momenta, &mut memo);
                    assert_eq!(
                        shared.to_bits(),
                        plain[j].to_bits(),
                        "channel {j} priced {shared} against a shared memo \
                         (reversed sweep: {reversed}) and {} on its own",
                        plain[j]
                    );
                }
            }
        }
    }

    /// The memo key separates two bracketings of one leg set.
    ///
    /// `({0,1},({2},{3}))` and `({0},({1},{2,3}))` span the same four legs, so a
    /// mask-keyed memo would let either serve the other. They sum those legs in
    /// different orders, which is a different floating-point value, so the
    /// fingerprint has to tell them apart — and has to repeat itself for a subtree
    /// rebuilt from the same inputs, or nothing is ever shared.
    #[test]
    fn the_memo_key_separates_two_bracketings_of_one_leg_set() {
        let build =
            |subs: &[Vec<usize>]| DiagramChannel::<f64>::from_topology(500.0, vec![0.0; 4], subs);
        let roots = |ch: &DiagramChannel<f64>| match &ch.topology {
            ChannelTopology::Timelike(root) => (root.mask, root.shape),
            ChannelTopology::Spine(_) | ChannelTopology::OneBody => {
                panic!("an all-timelike topology was asked for")
            }
        };

        let (mask_a, shape_a) = roots(&build(&[vec![0, 1]]));
        let (mask_b, shape_b) = roots(&build(&[vec![2, 3]]));
        assert_eq!(mask_a, mask_b, "both roots span the whole final state");
        assert_ne!(
            shape_a, shape_b,
            "two bracketings of one leg set must not share a memo slot"
        );

        let (mask_c, shape_c) = roots(&build(&[vec![0, 1]]));
        assert_eq!((mask_a, shape_a), (mask_c, shape_c));
    }

    /// [`DiagramChannel::map_key`] separates every field the map is a function of.
    ///
    /// The key exists to decide when two channels of a mixture are the same
    /// distribution, so a field it silently dropped would merge two channels that
    /// draw differently — a wrong sampler reporting no error. Each entry below
    /// moves exactly one determinant of the map off a common base; all the keys
    /// have to differ, and a channel rebuilt from identical inputs has to repeat
    /// its own.
    #[test]
    fn map_key_separates_every_field_the_map_reads() {
        let z = z_resonance();
        let heavier = Resonance {
            mass: z.mass + 1.0,
            ..z
        };
        let wider = Resonance {
            width: z.width + 1.0,
            ..z
        };
        let ladder = |sqrt_s, beams, masses: Vec<f64>, rungs: &[RungSpec<f64>], recoil| {
            DiagramChannel::from_topology_ladder(sqrt_s, beams, masses, rungs, recoil)
        };
        let base_rungs: [RungSpec<f64>; 2] = [(vec![3], None, 0.0), (vec![0, 1], Some(z), 80.4)];
        let base = || {
            ladder(
                600.0,
                [0.0, 0.0],
                vec![0.0, 0.0, 0.0, 0.0],
                &base_rungs,
                (vec![2], None),
            )
        };

        assert_eq!(
            base().map_key(),
            base().map_key(),
            "the same inputs must rebuild the same key"
        );

        let variations: Vec<(&str, DiagramChannel<f64>)> = vec![
            ("base", base()),
            (
                "energy",
                ladder(
                    601.0,
                    [0.0, 0.0],
                    vec![0.0, 0.0, 0.0, 0.0],
                    &base_rungs,
                    (vec![2], None),
                ),
            ),
            (
                "beam mass",
                ladder(
                    600.0,
                    [1.0, 0.0],
                    vec![0.0, 0.0, 0.0, 0.0],
                    &base_rungs,
                    (vec![2], None),
                ),
            ),
            (
                "leg mass",
                ladder(
                    600.0,
                    [0.0, 0.0],
                    vec![0.0, 0.0, 0.0, 5.0],
                    &base_rungs,
                    (vec![2], None),
                ),
            ),
            (
                "resonance mass",
                ladder(
                    600.0,
                    [0.0, 0.0],
                    vec![0.0, 0.0, 0.0, 0.0],
                    &[(vec![3], None, 0.0), (vec![0, 1], Some(heavier), 80.4)],
                    (vec![2], None),
                ),
            ),
            (
                "resonance width",
                ladder(
                    600.0,
                    [0.0, 0.0],
                    vec![0.0, 0.0, 0.0, 0.0],
                    &[(vec![3], None, 0.0), (vec![0, 1], Some(wider), 80.4)],
                    (vec![2], None),
                ),
            ),
            (
                "no resonance",
                ladder(
                    600.0,
                    [0.0, 0.0],
                    vec![0.0, 0.0, 0.0, 0.0],
                    &[(vec![3], None, 0.0), (vec![0, 1], None, 80.4)],
                    (vec![2], None),
                ),
            ),
            (
                "spacelike pole",
                ladder(
                    600.0,
                    [0.0, 0.0],
                    vec![0.0, 0.0, 0.0, 0.0],
                    &[(vec![3], None, 0.0), (vec![0, 1], Some(z), 91.2)],
                    (vec![2], None),
                ),
            ),
            (
                "blob membership",
                ladder(
                    600.0,
                    [0.0, 0.0],
                    vec![0.0, 0.0, 0.0, 0.0],
                    &[(vec![2], None, 0.0), (vec![0, 1], Some(z), 80.4)],
                    (vec![3], None),
                ),
            ),
            ("transfer bound", base().with_fiducial_t_max(-400.0)),
            ("rung order", base().with_rung_order(&[1, 0])),
            ("remainder mixture", base().with_mixed_remainders()),
            (
                "blob floor",
                base().with_timelike_floors(&|slots| if slots == 0b0011 { 25.0 } else { 0.0 }),
            ),
            (
                "remainder floor",
                base().with_timelike_floors(&|slots| if slots == 0b0111 { 25.0 } else { 0.0 }),
            ),
            (
                "timelike tree",
                DiagramChannel::from_topology_resonant(
                    600.0,
                    vec![0.0, 0.0, 0.0, 0.0],
                    &[(vec![0, 1], Some(z))],
                ),
            ),
        ];

        for (a, (name_a, ch_a)) in variations.iter().enumerate() {
            for (name_b, ch_b) in &variations[a + 1..] {
                assert_ne!(
                    ch_a.map_key(),
                    ch_b.map_key(),
                    "'{name_a}' and '{name_b}' share a key but are different maps"
                );
            }
        }
    }

    /// A two-rung chain emitting leg 3, then legs `{0, 1}`, against leg 2, every
    /// rung capped at the scale `t ≤ −100`: the first line has the single leg 3 on
    /// one side and the second the single leg 2.
    fn two_rung_chain() -> DiagramChannel<f64> {
        DiagramChannel::<f64>::from_topology_ladder(
            600.0,
            [0.0, 0.0],
            vec![0.0, 0.0, 0.0, 4.7],
            &[(vec![3], None, 4.7), (vec![0, 1], None, 0.0)],
            (vec![2], None),
        )
        .with_fiducial_t_max(-100.0)
    }

    fn rung_caps<F: Real>(ch: &DiagramChannel<F>) -> Vec<Option<F>> {
        let ChannelTopology::Spine(spine) = &ch.topology else {
            panic!("a ladder builds a spine");
        };
        spine.rungs.iter().map(|r| r.t_max_cap).collect()
    }

    /// The rung caps `with_side_transfer_bounds` leaves on [`two_rung_chain`] when
    /// leg 3 proves `leg3` and leg 2 proves `leg2` (a composite side proves nothing).
    fn side_bounded_caps(leg3: f64, leg2: f64) -> (Vec<Option<f64>>, String) {
        let ch = two_rung_chain().with_side_transfer_bounds(&|slots| match slots {
            0b1000 => Some(leg3),
            0b0100 => Some(leg2),
            s if s.count_ones() == 1 => Some(0.0),
            _ => None,
        });
        (rung_caps(&ch), ch.map_key())
    }

    /// A line with an uncut single leg on one side and a composite on the other
    /// loses its bound, since that leg is accepted at any `pT` and its transfer
    /// reaches the collinear edge; a line with a cut single leg on either side
    /// keeps the cut's square, and a bound the cuts already prove is left bit
    /// for bit, map key included.
    #[test]
    fn a_side_bound_drops_only_what_no_single_leg_cut_proves() {
        let (uncut, _) = side_bounded_caps(0.0, 100.0);
        assert_eq!(uncut, vec![None, Some(-100.0)]);

        let (lower, _) = side_bounded_caps(25.0, 100.0);
        assert_eq!(lower, vec![Some(-25.0), Some(-100.0)]);

        let (both, key) = side_bounded_caps(100.0, 100.0);
        assert_eq!(both, vec![Some(-100.0), Some(-100.0)]);
        assert_eq!(key, two_rung_chain().map_key());

        // A higher threshold than the scale never raises the bound.
        let (higher, _) = side_bounded_caps(400.0, 400.0);
        assert_eq!(higher, vec![Some(-100.0), Some(-100.0)]);
    }

    /// The second line's single leg 2 sits across from the legs `{3, 0, 1}` the
    /// chain has emitted by then, so its bound is read off the far side of the
    /// line and the emitted side is the union of every rung so far.
    #[test]
    fn the_second_rung_reads_the_single_leg_across_its_line() {
        let (cut, _) = side_bounded_caps(100.0, 25.0);
        assert_eq!(cut, vec![Some(-100.0), Some(-25.0)]);

        let (uncut, _) = side_bounded_caps(100.0, 0.0);
        assert_eq!(uncut, vec![Some(-100.0), None]);

        let (neither, _) = side_bounded_caps(0.0, 0.0);
        assert_eq!(neither, vec![None, None]);
    }

    /// Where both sides of a line are single legs, the line carries the larger of
    /// the two squares (each leg's `pT` equals the other's), capped at the scale.
    #[test]
    fn a_line_between_two_single_legs_takes_the_larger_square() {
        let two_legs = || {
            DiagramChannel::<f64>::from_topology_ladder(
                600.0,
                [0.0, 0.0],
                vec![0.0, 0.0],
                &[(vec![0], None, 0.0)],
                (vec![1], None),
            )
            .with_fiducial_t_max(-100.0)
        };
        let caps = |emitted: f64, recoil: f64| {
            rung_caps(&two_legs().with_side_transfer_bounds(&|slots| match slots {
                0b01 => Some(emitted),
                0b10 => Some(recoil),
                _ => None,
            }))
        };
        assert_eq!(caps(30.0, 60.0), vec![Some(-60.0)]);
        assert_eq!(caps(60.0, 30.0), vec![Some(-60.0)]);
        assert_eq!(caps(300.0, 60.0), vec![Some(-100.0)]);
        assert_eq!(caps(0.0, 0.0), vec![None]);
    }

    /// Where the uncut single leg's line had been bounded, the channel reaches
    /// configurations below the bound again: a draw lands there with a positive
    /// density, which the bounded channel reports as exactly zero.
    #[test]
    fn dropping_a_side_bound_restores_the_collinear_support() {
        let bounded = two_rung_chain();
        let unbounded = two_rung_chain().with_side_transfer_bounds(&|slots| match slots {
            0b0100 => Some(100.0),
            s if s.count_ones() == 1 => Some(0.0),
            _ => None,
        });
        let beams = beam_momenta::<f64>(600.0, 0.0, 0.0);
        let mut stream = SubStream::from_stream(0x5EED_1, 7);
        let mut reached = 0;
        for _ in 0..20_000 {
            let u = stream.uniforms::<f64>(unbounded.ndim());
            let pt = unbounded.sample(&u);
            let t = transfer_invariant(beams[0], pt.momenta[3]);
            if t > -100.0 {
                reached += 1;
                assert!(unbounded.density(&pt.momenta) > 0.0);
                assert_eq!(bounded.density(&pt.momenta), 0.0);
            }
        }
        assert!(reached > 100, "only {reached} draws below the bound");
    }

    /// A single-rung spine at √s = 500 with 80 GeV beams and massless final legs.
    fn spine_channel() -> DiagramChannel<f64> {
        DiagramChannel::from_topology_tchannel(
            500.0,
            [80.0, 80.0],
            vec![0.0, 0.0],
            (vec![0], None),
            (vec![1], None),
            0.0,
        )
    }

    /// Every generated spine point is on shell, momentum-conserving, and its
    /// reconstructed transfer `t = (p_beam − p_emitted)²` is spacelike (`≤ 0`,
    /// note-07 2.8.0). A positive `t` would signal a broken bound or map.
    #[test]
    fn spine_on_shell_and_spacelike() {
        let ch = spine_channel();
        assert_eq!(ch.ndim(), 2);
        let beams = beam_momenta::<f64>(500.0, 80.0, 80.0);
        let mut stream = SubStream::from_stream(0x7C02, 43);
        for _ in 0..5000 {
            let u = stream.uniforms::<f64>(ch.ndim());
            let pt = ch.sample(&u);
            let tot = total(&pt.momenta);
            assert!((tot[0] - 500.0).abs() < 1e-6 * 500.0, "energy: {}", tot[0]);
            for c in &tot[1..] {
                assert!(c.abs() < 1e-6 * 500.0, "3-momentum: {c}");
            }
            for p in &pt.momenta {
                assert!(p.m2().abs() < 1e-4, "off shell: m² = {}", p.m2());
            }
            let t = transfer_invariant(beams[0], pt.momenta[0]);
            assert!(t <= 1e-6, "reconstructed t = {t} not spacelike");
            assert!(pt.weight > 0.0 && pt.weight.is_finite());
        }
    }

    /// Importance sampling reshapes variance, not volume: the peripheral spine still
    /// integrates to the analytic massless phase-space volume `V_2`, independent of
    /// the beam mass that shapes its `t` window.
    #[test]
    fn t_channel_volume_still_v2() {
        let ch = spine_channel();
        let (mean, err) = mc_volume(&ch, 0x7C03, 400_000);
        let analytic = massless_volume(500.0, 2);
        eprintln!(
            "spine V_2 = {mean:.6e} ± {err:.2e}, analytic {analytic:.6e}, diff {:.2e}",
            (mean - analytic).abs()
        );
        // A 2→2 spine has a single sampled invariant `t`; its weight varies, so use
        // the MC error bar with a floor.
        let tol = (6.0 * err).max(1e-9 * analytic);
        assert!(
            (mean - analytic).abs() < tol,
            "spine V_2 {mean:.6e} ± {err:.2e} vs analytic {analytic:.6e}"
        );
    }

    /// The spine's walk-accumulated weight is the reciprocal of the density read
    /// back off the momenta, and that density stays finite and non-negative on a
    /// foreign on-shell configuration (here a flat-RAMBO point) — the contract the
    /// multichannel combiner relies on.
    ///
    /// The first half is the peripheral rung's share of
    /// [`density_is_reciprocal_weight`]: `sample` accumulates `dt/dx` at the `t` it
    /// drew, `density` recomputes `t` from the emitted subsystem's momenta. A rung
    /// whose draw and weight describe different maps fails here.
    #[test]
    fn spine_density_reciprocal_and_foreign() {
        let ch = spine_channel();
        let mut stream = SubStream::from_stream(0x7C04, 45);
        for _ in 0..2000 {
            let u = stream.uniforms::<f64>(ch.ndim());
            let pt = ch.sample(&u);
            let recip = 1.0 / pt.weight;
            assert!(
                (ch.density(&pt.momenta) - recip).abs() <= 1e-9 * recip,
                "spine density {} not reciprocal of weight {}",
                ch.density(&pt.momenta),
                pt.weight
            );
        }
        // Foreign on-shell points the spine did not generate: density stays finite,
        // non-negative, and reads the same transfer off the momenta.
        let rambo = RamboChannel::new(500.0, vec![0.0, 0.0]);
        let mut fstream = SubStream::from_stream(0x7C05, 47);
        for _ in 0..2000 {
            let u = fstream.uniforms::<f64>(rambo.ndim());
            let pt = rambo.sample(&u);
            let g = ch.density(&pt.momenta);
            assert!(
                g.is_finite() && g >= 0.0,
                "foreign spine density {g} invalid"
            );
        }
    }

    /// The transfer of the emitted subsystem, evaluated frame-independently from the
    /// final momenta, matches the transfer against the *recoil* side by momentum
    /// conservation: `(p_a − p_emitted)² = (p_recoil − p_b)²`. This pins that the
    /// emitted blob is paired with beam 0 (not beam 1 — that would read the crossed
    /// `u`-channel invariant), the note-07 2.9.0 ordering hazard.
    #[test]
    fn spine_transfer_pairs_emitted_with_beam0() {
        let ch = spine_channel();
        let beams = beam_momenta::<f64>(500.0, 80.0, 80.0);
        let mut stream = SubStream::from_stream(0x7C06, 49);
        for _ in 0..2000 {
            let u = stream.uniforms::<f64>(ch.ndim());
            let pt = ch.sample(&u);
            let t_beam0 = transfer_invariant(beams[0], pt.momenta[0]);
            let t_beam1 = transfer_invariant(beams[1], pt.momenta[1]);
            assert!(
                (t_beam0 - t_beam1).abs() < 1e-6 * t_beam0.abs().max(1.0),
                "emitted/recoil transfer mismatch: {t_beam0} vs {t_beam1}"
            );
        }
    }

    /// Ordering firing test (note-07 2.9.0): the peripheral map is forward-peaked
    /// along the anchoring beam, so the emitted subsystem drifts toward beam 0
    /// (`⟨p_z⟩ > 0`) and the recoil toward beam 1 (`⟨p_z⟩ < 0`). Swapping which leg
    /// the rung emits flips both signs — a silent swap of the rung's emitted/recoil
    /// assignment changes the physics, so the test fails under the wrong ordering.
    #[test]
    fn spine_emitted_is_forward_biased() {
        let forward = |ch: &DiagramChannel<f64>, seed: u64| -> (f64, f64) {
            let mut stream = SubStream::from_stream(seed, 51);
            let (mut pz0, mut pz1) = (0.0, 0.0);
            let n = 200_000;
            for _ in 0..n {
                let u = stream.uniforms::<f64>(ch.ndim());
                let pt = ch.sample(&u);
                pz0 += pt.momenta[0].pz();
                pz1 += pt.momenta[1].pz();
            }
            (pz0 / n as f64, pz1 / n as f64)
        };
        let (pz0, pz1) = forward(&spine_channel(), 0x7C07);
        eprintln!("emitted ⟨pz⟩ = {pz0:.3}, recoil ⟨pz⟩ = {pz1:.3}");
        assert!(
            pz0 > 1.0,
            "emitted subsystem not forward-biased: ⟨pz⟩ = {pz0}"
        );
        assert!(
            pz1 < -1.0,
            "recoil subsystem not backward-biased: ⟨pz⟩ = {pz1}"
        );

        // Swapping the emitted leg flips the bias — the ordering is load-bearing.
        let swapped = DiagramChannel::from_topology_tchannel(
            500.0,
            [80.0, 80.0],
            vec![0.0, 0.0],
            (vec![1], None),
            (vec![0], None),
            0.0,
        );
        let (spz0, spz1) = forward(&swapped, 0x7C08);
        assert!(
            spz0 < -1.0 && spz1 > 1.0,
            "swapped ordering did not flip the forward bias: {spz0}, {spz1}"
        );
    }

    /// The payoff: on a forward-peaked t-channel integrand `1/(t−m_t²)²`, the
    /// peripheral spine's per-point variance is far below flat RAMBO's at fixed `N`,
    /// while both agree on the integral. Per AGENTS.md this variance win does *not*
    /// confirm the ordering convention — the firing tests above do that.
    #[test]
    fn t_channel_beats_flat_rambo_variance() {
        let beams = beam_momenta::<f64>(500.0, 80.0, 80.0);
        let m_t2 = 0.0_f64;
        let integrand = move |p: &[LorentzVector<f64>]| {
            let t = transfer_invariant(beams[0], p[0]);
            1.0 / (t - m_t2).powi(2)
        };
        let ch = spine_channel();
        let rb = RamboChannel::new(500.0, vec![0.0, 0.0]);

        let n = 400_000;
        let (mean_ch, var_ch) = mc_integrand(&ch, 0x7C09, n, integrand);
        let (mean_rb, var_rb) = {
            let mut stream = SubStream::from_stream(0x7C0A, 53);
            let (mut sum, mut sum_sq) = (0.0, 0.0);
            for _ in 0..n {
                let u = stream.uniforms::<f64>(rb.ndim());
                let pt = rb.sample(&u);
                let v = pt.weight * integrand(&pt.momenta);
                sum += v;
                sum_sq += v * v;
            }
            let mean = sum / n as f64;
            (mean, (sum_sq / n as f64 - mean * mean).max(0.0))
        };
        let err = ((var_ch + var_rb) / n as f64).sqrt();
        eprintln!(
            "t-channel σ: spine {mean_ch:.6e} (var {var_ch:.3e}) vs flat {mean_rb:.6e} \
             (var {var_rb:.3e}); var ratio {:.2e}",
            var_rb / var_ch
        );
        assert!(
            (mean_ch - mean_rb).abs() < 6.0 * err,
            "t-channel σ disagrees: spine {mean_ch:.6e} vs flat {mean_rb:.6e} (err {err:.2e})"
        );
        assert!(
            var_ch < var_rb,
            "spine variance {var_ch:.3e} not below flat RAMBO {var_rb:.3e}"
        );
    }

    /// A `2 → 1` diagram builds the one-body channel: no coordinate, the whole
    /// collision momentum on the outgoing leg at whatever energy it is asked
    /// for, and weight and density `1`, so the `δ(ŝ − M²)` stays with whoever
    /// draws `ŝ`. The map key and identity tell it from every multi-leg map, and
    /// the map builders a production channel passes through leave it alone.
    #[test]
    fn a_two_to_one_diagram_is_the_one_body_channel() {
        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let card = parse_proc_card("generate u u~ > z", &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let d = &sets[0].diagrams[0];
        let ch = DiagramChannel::<f64>::from_diagram(d, &ev, 91.188)
            .with_timelike_floors(&|_| 1.0e4)
            .with_split_angles(&|_, _| Some(AngleShape::Soft), &|_| 50.0)
            .with_symmetric_pairs();
        assert_eq!(ch.ndim(), 0);
        assert!(ch.resonances().is_empty() && ch.spine_poles().is_empty());
        assert_eq!(ch.rung_count(), 0);
        for sqrt_s in [91.188, 250.0] {
            let pt = ScaledChannel::sample_at(&ch, sqrt_s, &[]);
            assert_eq!(pt.momenta.len(), 1);
            let p = pt.momenta[0];
            assert_eq!([p.e(), p.px(), p.py(), p.pz()], [sqrt_s, 0.0, 0.0, 0.0]);
            assert_eq!(pt.weight, 1.0);
            assert_eq!(ScaledChannel::density_at(&ch, sqrt_s, &pt.momenta), 1.0);
        }
        let key = ch.map_key();
        assert!(key.starts_with("n=1;") && key.ends_with(";1"), "{key}");
        let card = parse_proc_card("generate u u~ > e+ e-", &ParsingOptions::default()).unwrap();
        let two = &generate_from_proc_card(&card, &m).unwrap()[0].diagrams[0];
        let two = DiagramChannel::<f64>::from_diagram(two, &ev, 91.188);
        assert_ne!(ch.map_identity(), two.map_identity());
        assert_ne!(ch.map_key(), two.map_key());
    }

    /// `from_diagram` builds a t-channel spine for a real 2→2 process (`u u~ > u u~`,
    /// t-channel gluon), and the emitted subsystem it pairs with beam 0 matches the
    /// independent graph cut of the spacelike line. This pins the peripheral
    /// pairing directly off the diagram, with no reliance on a cross section.
    #[test]
    fn spine_built_for_real_t_channel_process() {
        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let card = parse_proc_card("generate u u~ > u u~", &opts).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let mut spines = 0usize;
        for set in &sets {
            for d in &set.diagrams {
                let n_in = d.n_in;
                let n_ext = d.n_ext();
                let spacelike: Vec<usize> = (0..d.props.len())
                    .filter(|&pi| d.props[pi].is_spacelike(n_in))
                    .collect();
                if spacelike.len() != 1 || n_ext - n_in != 2 {
                    continue;
                }
                // The momentum-based emitted mask must match the graph cut's
                // beam-0-side outgoing legs.
                let (emitted, _) = spine_partition(&d.props[spacelike[0]].momentum, n_in, n_ext);
                let side0 = cut_side_externals(d, spacelike[0]);
                let has_beam0 = side0.contains(&0);
                let mut want = 0u64;
                for e in n_in..n_ext {
                    let on_beam0_side = if has_beam0 {
                        side0.contains(&e)
                    } else {
                        !side0.contains(&e)
                    };
                    if on_beam0_side {
                        want |= 1 << (e - n_in);
                    }
                }
                assert_eq!(
                    emitted, want,
                    "emitted mask disagrees with graph cut (mom {:?})",
                    d.props[spacelike[0]].momentum
                );

                let ch = DiagramChannel::<f64>::from_diagram(d, &ev, 500.0);
                assert_eq!(ch.ndim(), 2, "a 2→2 spine channel has ndim 2");
                let beams = beam_momenta::<f64>(500.0, 0.0, 0.0);
                let mut stream = SubStream::from_stream(0x7C0B, 55);
                for _ in 0..500 {
                    let u = stream.uniforms::<f64>(ch.ndim());
                    let pt = ch.sample(&u);
                    let t = transfer_invariant(beams[0], pt.momenta[0]);
                    assert!(t <= 1e-6, "u u~ spine t = {t} not spacelike");
                }
                spines += 1;
            }
        }
        assert!(spines > 0, "no t-channel spine built for u u~ > u u~");
    }

    /// The artifact's channel-map digest separates a spine from the all-timelike
    /// tree on the same diagrams. `u u~ > u u~` built with the spine admitted and
    /// with it capped at zero rungs gives the same channel count and the same
    /// grid dimension per channel, which is everything the `(group, diagram)` key
    /// check reads, so only the digest can tell the two sets apart.
    #[test]
    fn the_channel_map_digest_separates_a_spine_from_the_timelike_tree() {
        use crate::artifact::channel_map_digest;
        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let card = parse_proc_card("generate u u~ > u u~", &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let diagrams: Vec<&Diagram> = sets.iter().flat_map(|s| s.diagrams.iter()).collect();
        let build = |max_rungs: usize| -> Vec<DiagramChannel<f64>> {
            diagrams
                .iter()
                .map(|d| DiagramChannel::from_diagram_capped(d, &ev, 500.0, 0.0, max_rungs))
                .collect()
        };
        let spine = build(usize::MAX);
        let timelike = build(0);
        assert!(
            spine
                .iter()
                .any(|c| matches!(c.topology, ChannelTopology::Spine(_))),
            "no diagram of u u~ > u u~ was built on a spine"
        );
        assert!(timelike
            .iter()
            .all(|c| matches!(c.topology, ChannelTopology::Timelike(_))));
        assert_eq!(spine.len(), timelike.len());
        for (s, t) in spine.iter().zip(&timelike) {
            assert_eq!(s.ndim(), t.ndim());
        }

        let keys = |chs: &[DiagramChannel<f64>]| -> Vec<String> {
            chs.iter().map(DiagramChannel::map_key).collect()
        };
        let (spine_keys, timelike_keys) = (keys(&spine), keys(&timelike));
        assert_eq!(
            channel_map_digest(&spine_keys),
            channel_map_digest(&keys(&build(usize::MAX))),
            "one build of the same maps gives one digest"
        );
        assert_ne!(
            channel_map_digest(&spine_keys),
            channel_map_digest(&timelike_keys)
        );
        let mut reordered = spine_keys.clone();
        reordered.reverse();
        assert_ne!(
            reordered, spine_keys,
            "reversing the channels must reorder the keys"
        );
        assert_ne!(
            channel_map_digest(&spine_keys),
            channel_map_digest(&reordered),
            "the digest reads the channel order"
        );
    }

    // ── Diagram classification against the momentum-routing convention ──────────

    /// The externals attached to the connected component of `prop[cut]`'s first
    /// endpoint after `prop[cut]` is removed — an independent, momentum-free
    /// derivation of one side of the cut, from the vertex/propagator adjacency
    /// alone. Cross-checking it against the stored-momentum reading catches a
    /// future feyngraph routing-convention change in either derivation.
    fn cut_side_externals(d: &Diagram, cut: usize) -> Vec<usize> {
        let nv = d.vertices.len();
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nv];
        for (pi, p) in d.props.iter().enumerate() {
            if pi == cut {
                continue;
            }
            let (a, b) = (p.endpoints[0].0, p.endpoints[1].0);
            adj[a.0].push(b.0);
            adj[b.0].push(a.0);
        }
        let start = d.props[cut].endpoints[0].0 .0;
        let mut seen = vec![false; nv];
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(v) = stack.pop() {
            for &w in &adj[v] {
                if !seen[w] {
                    seen[w] = true;
                    stack.push(w);
                }
            }
        }
        let mut ext = Vec::new();
        for (vi, vtx) in d.vertices.iter().enumerate() {
            if !seen[vi] {
                continue;
            }
            for ray in &vtx.rays {
                if let Ray::Leg(LegIdx(li)) = ray {
                    ext.push(*li);
                }
            }
        }
        ext.sort_unstable();
        ext
    }

    /// Classify `prop[cut]` from the graph cut alone: the outgoing-slot subsystem
    /// it bounds (the beam-free side, under the same `2 ≤ count < n_out` guard),
    /// together with whether the cut splits the two beams (a spacelike transfer).
    fn classify_by_cut(d: &Diagram, cut: usize) -> (Option<u64>, bool) {
        let n_in = d.n_in;
        let n_ext = d.n_ext();
        let n_out = n_ext - n_in;
        let side_a = cut_side_externals(d, cut);
        let mut in_a = vec![false; n_ext];
        for &e in &side_a {
            in_a[e] = true;
        }
        let beams_a = (0..n_in).filter(|&e| in_a[e]).count();
        let splits_beams = beams_a != 0 && beams_a != n_in;
        if splits_beams {
            return (None, true);
        }
        let mut mask = 0u64;
        let mut count = 0usize;
        for (bit, &in_side_a) in in_a[n_in..n_ext].iter().enumerate() {
            // The beam-free side is `side_a` when it holds no beam, else its
            // complement; either way, take its outgoing legs.
            let on_zero_beam_side = if beams_a == 0 { in_side_a } else { !in_side_a };
            if on_zero_beam_side {
                mask |= 1 << bit;
                count += 1;
            }
        }
        let subsystem = if count >= 2 && count < n_out {
            Some(mask)
        } else {
            None
        };
        (subsystem, false)
    }

    /// The τ⁺τ⁻ s-channel line in `e+ e- > mu+ mu- ta+ ta-` is stored on the
    /// both-beam complement side (feyngraph eliminates the highest external, τ⁺),
    /// so the routing-aware classifier must relabel it onto the τ outgoing slots
    /// `{2,3}` and drive a Z Breit–Wigner node there. This pins the convention
    /// directly: it fails if feyngraph's routing changes or the relabel regresses,
    /// with no reliance on a cross section.
    #[test]
    fn tautau_non_prefix_s_channel_recovered() {
        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let z_mass = ev.mass(m.particle_id("Z").expect("SM model has a Z"));
        let opts = ParsingOptions::default();
        let card = parse_proc_card("generate e+ e- > mu+ mu- ta+ ta-", &opts).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let set = sets.into_iter().find(|s| !s.diagrams.is_empty()).unwrap();
        assert_eq!(set.particles_out, vec!["mu+", "mu-", "ta+", "ta-"]);

        // Legs: 0=e+ 1=e- 2=mu- 3=mu+ 4=ta- 5=ta+; the τ pair is externals {4,5}
        // = outgoing slots {2,3}. External 5 (τ⁺) is the eliminated one, so a Z on
        // the τ pair is stored on the complementary {0,1,2,3} side with both beams.
        const TAU_MASK: u64 = (1 << 2) | (1 << 3);
        let mut z_tau_diag = None;
        for d in &set.diagrams {
            let n_in = d.n_in;
            let n_ext = d.n_ext();
            for p in &d.props {
                if m.particle(p.particle).pdg_code != 23 {
                    continue;
                }
                if subsystem_mask(&p.momentum, n_in, n_ext) != Some(TAU_MASK) {
                    continue;
                }
                // The stored routing: both beams present, τ slots zero.
                assert_eq!(
                    p.momentum,
                    vec![1, 1, -1, -1, 0, 0],
                    "unexpected stored routing for the τ-pair Z line"
                );
                assert_eq!(
                    p.momentum[..n_in].iter().filter(|&&c| c != 0).count(),
                    2,
                    "τ-pair s-channel line must carry both beams in the stored routing"
                );
                assert!(
                    !p.is_spacelike(n_in),
                    "τ-pair s-channel line must not be classed spacelike"
                );
                z_tau_diag = Some(d);
            }
        }
        let d = z_tau_diag.expect("no τ-pair Z line recovered onto outgoing slots {2,3}");

        // The recovered subsystem installs a Z Breit–Wigner node in the built channel.
        assert!(
            (z_mass - 91.1876).abs() < 0.5,
            "model Z mass {z_mass} not ~M_Z"
        );
        let ch = DiagramChannel::<f64>::from_diagram(d, &ev, 500.0);
        assert!(
            ch.resonances()
                .iter()
                .any(|r| (r.mass - z_mass).abs() < 1e-9),
            "built channel has no Z resonance on the recovered τ-pair subsystem"
        );
    }

    /// The stored-momentum classifier agrees with the independent graph cut on
    /// every propagator of a spread of processes — including genuine t-channels
    /// (Bhabha, `u u~ > u u~`) and the non-prefix s-channel of the τ-pair process.
    /// Two derivations of the same partition pin the routing convention from both
    /// sides.
    #[test]
    fn subsystem_classification_matches_graph_cut() {
        let m = sm_model(SMRestrict::Default);
        let opts = ParsingOptions::default();
        for proc in ["e+ e- > mu+ mu- ta+ ta-", "e+ e- > e+ e-", "u u~ > u u~"] {
            let card = parse_proc_card(&format!("generate {proc}"), &opts).unwrap();
            let sets = generate_from_proc_card(&card, &m).unwrap();
            let mut checked = 0usize;
            let mut spacelike_seen = false;
            for set in &sets {
                for d in &set.diagrams {
                    let n_in = d.n_in;
                    let n_ext = d.n_ext();
                    for (pi, p) in d.props.iter().enumerate() {
                        let via_mom = subsystem_mask(&p.momentum, n_in, n_ext);
                        let (via_cut, splits_beams) = classify_by_cut(d, pi);
                        assert_eq!(
                            via_mom, via_cut,
                            "{proc}: prop {pi} subsystem disagrees (mom {:?})",
                            p.momentum
                        );
                        assert_eq!(
                            p.is_spacelike(n_in),
                            splits_beams,
                            "{proc}: prop {pi} spacelike flag disagrees (mom {:?})",
                            p.momentum
                        );
                        spacelike_seen |= splits_beams;
                        checked += 1;
                    }
                }
            }
            assert!(checked > 0, "{proc}: no propagators exercised");
            if proc != "e+ e- > mu+ mu- ta+ ta-" {
                assert!(spacelike_seen, "{proc}: expected a t-channel propagator");
            }
        }
    }

    /// The soft-shaped angular map is a different parametrisation of the same phase
    /// space: with every split shaped, the walk's weight is still the reciprocal of
    /// the density at every point, and the flat integral of the weight is still the
    /// massless volume `V_n`.
    #[test]
    fn soft_split_angles_stay_reciprocal_and_cover_the_same_volume() {
        let mut stream = SubStream::from_stream(0x50F7, 5);
        for (sqrt_s, masses, subs) in topologies() {
            let ch = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs)
                .with_split_angles(&|_, _| Some(AngleShape::Soft), &|_| 0.0);
            for _ in 0..200 {
                let u = stream.uniforms::<f64>(ch.ndim());
                let pt = ch.sample(&u);
                let recip = 1.0 / ch.density(&pt.momenta);
                assert!(pt.weight > 0.0 && pt.weight.is_finite());
                let rel = (pt.weight - recip).abs() / recip;
                assert!(
                    rel < 1e-9,
                    "walk weight {} vs 1/density {recip} (rel {rel:.3e})",
                    pt.weight
                );
                let tot = total(&pt.momenta);
                assert!((tot[0] - sqrt_s).abs() < 1e-9 * sqrt_s);
                for c in &tot[1..] {
                    assert!(c.abs() < 1e-9 * sqrt_s, "momentum not conserved: {tot:?}");
                }
            }
            if masses.iter().all(|&m| m == 0.0) {
                let n = masses.len();
                let (mean, err) = mc_volume(&ch, 0x50F7, 400_000);
                let analytic: f64 = massless_volume(sqrt_s, n);
                let tol = (5.0 * err).max(1e-9 * analytic);
                eprintln!(
                    "n={n} sub={subs:?}: soft-angle V_n = {mean:.6e} ± {err:.2e}, analytic {analytic:.6e}"
                );
                assert!(
                    (mean - analytic).abs() < tol,
                    "n={n}: soft-angle V_n {mean:.6e} ± {err:.2e} vs analytic {analytic:.6e}"
                );
            }
        }
    }

    /// A rule that selects no split leaves the channel bit-identical to one that
    /// was never asked, key included; a rule that selects one changes the key. The
    /// root of an all-timelike tree is at rest in the CM, so shaping it draws the
    /// same points as the isotropic map and its density reads the same to rounding.
    #[test]
    fn soft_split_angles_off_is_bit_identical_and_the_root_is_isotropic_either_way() {
        let mut stream = SubStream::from_stream(0x50F8, 7);
        for (sqrt_s, masses, subs) in topologies() {
            let plain = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs);
            let off = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs)
                .with_split_angles(&|_, _| None, &|_| 0.0);
            let on = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs)
                .with_split_angles(&|_, _| Some(AngleShape::Soft), &|_| 0.0);
            assert_eq!(plain.map_key(), off.map_key());
            assert_ne!(plain.map_key(), on.map_key());
            assert!(on.map_key().contains("S("));
            for _ in 0..50 {
                let u = stream.uniforms::<f64>(plain.ndim());
                let a = plain.sample(&u);
                let b = off.sample(&u);
                assert_eq!(a.weight.to_bits(), b.weight.to_bits());
                for (x, y) in a.momenta.iter().zip(&b.momenta) {
                    assert_eq!(x.e().to_bits(), y.e().to_bits());
                    assert_eq!(x.pz().to_bits(), y.pz().to_bits());
                }
                if masses.len() == 2 {
                    let c = on.sample(&u);
                    assert_eq!(a.weight.to_bits(), c.weight.to_bits());
                    for (x, y) in a.momenta.iter().zip(&c.momenta) {
                        assert_eq!(x.px().to_bits(), y.px().to_bits());
                    }
                    let d_on = on.density(&c.momenta);
                    let d_off = plain.density(&c.momenta);
                    assert!(((d_on - d_off) / d_off).abs() < 1e-12, "{d_on} vs {d_off}");
                }
            }
        }
    }

    /// The map's purpose: on an integrand carrying a splitting kernel's soft
    /// enhancement `1/(E₁E₂)` on a boosted pair, the shaped draw estimates the same
    /// integral as the isotropic one at a fraction of the per-point variance —
    /// the isotropic weight varies as `1/(E₁E₂)` where the shaped one is flat in
    /// the angle. The pair's invariant is floored so the isotropic variance is
    /// finite at all, and its remaining variance is the invariant draw's, common to
    /// both.
    #[test]
    fn soft_split_angles_flatten_a_soft_singular_pair() {
        let sqrt_s = 500.0;
        let masses = vec![0.0; 3];
        let subs = vec![vec![1, 2]];
        let floor = |slots: u64| if slots == 0b110 { 25.0 } else { 0.0 };
        let flat = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs)
            .with_timelike_floors(&floor);
        let soft = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs)
            .with_timelike_floors(&floor)
            .with_split_angles(&|_, _| Some(AngleShape::Soft), &|_| 0.0);
        let f = |p: &[LorentzVector<f64>]| 1.0 / (p[1].e() * p[2].e());
        let n = 400_000;
        let (m_flat, v_flat) = mc_integrand(&flat, 0x50F9, n, f);
        let (m_soft, v_soft) = mc_integrand(&soft, 0x50FA, n, f);
        let err = ((v_flat + v_soft) / n as f64).sqrt();
        eprintln!(
            "soft-singular pair: isotropic {m_flat:.6e} (var {v_flat:.3e}) vs shaped \
             {m_soft:.6e} (var {v_soft:.3e}); variance ratio {:.1}",
            v_flat / v_soft
        );
        assert!(
            (m_flat - m_soft).abs() < 5.0 * err,
            "estimates disagree: {m_flat:.6e} vs {m_soft:.6e} ± {err:.2e}"
        );
        // Measured 4.7 at this floor and budget; what is left in the shaped
        // estimator is the flat invariant draw's own spread, common to both maps.
        assert!(
            v_soft * 3.0 < v_flat,
            "shaped variance {v_soft:.3e} not well below isotropic {v_flat:.3e}"
        );
    }

    /// The energy floors confine the shaped draw: with both daughters of a boosted
    /// pair held above a threshold, no draw whose window is non-empty lands below
    /// it, the weight stays the reciprocal of the density, and the confinement is
    /// visible against the unfloored map on the same stream.
    #[test]
    fn soft_split_floors_confine_the_draw_and_stay_reciprocal() {
        const E_MIN: f64 = 40.0;
        let sqrt_s = 500.0;
        let masses = vec![0.0; 3];
        let subs = vec![vec![1, 2]];
        let floor = |slots: u64| {
            if slots == 0b010 || slots == 0b100 {
                E_MIN
            } else {
                0.0
            }
        };
        let floored = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs)
            .with_split_angles(&|_, _| Some(AngleShape::Soft), &floor);
        let free = DiagramChannel::from_topology(sqrt_s, masses.clone(), &subs)
            .with_split_angles(&|_, _| Some(AngleShape::Soft), &|_| 0.0);
        assert_ne!(floored.map_key(), free.map_key());

        let mut stream = SubStream::from_stream(0x50FB, 9);
        let (mut below_floored, mut below_free, mut windowed) = (0usize, 0usize, 0usize);
        for _ in 0..4000 {
            let u = stream.uniforms::<f64>(floored.ndim());
            let a = floored.sample(&u);
            let b = free.sample(&u);
            let recip = 1.0 / floored.density(&a.momenta);
            let rel = (a.weight - recip).abs() / recip;
            assert!(rel < 1e-9, "walk weight {} vs 1/density {recip}", a.weight);
            // The pair's energy fixes whether any angle can clear both floors: the
            // most either daughter can carry is `γ(a + βp*)`, i.e. `(E + P)/2` for
            // massless daughters, so the window is non-empty iff each daughter can
            // reach `E_MIN` while the other keeps its own.
            let pair: LorentzVector<f64> = LorentzVector::new(
                a.momenta[1].e() + a.momenta[2].e(),
                a.momenta[1].px() + a.momenta[2].px(),
                a.momenta[1].py() + a.momenta[2].py(),
                a.momenta[1].pz() + a.momenta[2].pz(),
            );
            let e = pair.e();
            let p = pair.p3_squared().sqrt();
            let feasible = (e - p) / 2.0 <= e - E_MIN && e >= 2.0 * E_MIN && (e + p) / 2.0 >= E_MIN;
            if feasible {
                windowed += 1;
                if a.momenta[1].e() < E_MIN * (1.0 - 1e-12)
                    || a.momenta[2].e() < E_MIN * (1.0 - 1e-12)
                {
                    below_floored += 1;
                }
            }
            if b.momenta[1].e() < E_MIN || b.momenta[2].e() < E_MIN {
                below_free += 1;
            }
        }
        eprintln!(
            "floored soft split: {below_floored} of {windowed} feasible draws below {E_MIN} GeV; \
             unfloored map on the same stream: {below_free} of 4000"
        );
        assert_eq!(below_floored, 0);
        assert!(
            below_free > 100,
            "the unfloored map must populate the sub-floor region for the check to mean anything"
        );
    }

    /// A finite-width propagator carrying the whole final state is detected on
    /// Drell–Yan (the `Z`), and nothing is detected where the only whole-state line
    /// is a photon or gluon (zero width) or where the lepton pair's `Z` recoils
    /// against a jet. The stored momentum of the core line is the beam sum on some
    /// diagrams and the final-state sum on others, so both conventions are covered
    /// by the Drell–Yan case whichever feyngraph produces.
    #[test]
    fn whole_state_resonance_is_the_drell_yan_z_and_nothing_else() {
        let m = sm_model(SMRestrict::Default);
        let ev = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let any = |process: &str| -> bool {
            let card = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            generate_from_proc_card(&card, &m)
                .unwrap()
                .iter()
                .flat_map(|s| s.diagrams.iter())
                .any(|d| DiagramChannel::<f64>::whole_state_resonance(d, &ev).is_some())
        };
        assert!(any("u u~ > e+ e-"));
        assert!(any("e+ e- > mu+ mu-"));
        assert!(!any("u u~ > e+ e- g"));
        assert!(!any("g g > g g"));
        assert!(!any("u u~ > d d~ QED=0"));
    }

    // ── Forced Breit–Wigner windows ──────────────────────────────────────────

    /// `bwcutoff` times the width of the pole the window tests use.
    const HALF: f64 = 15.0 * G_Z;

    fn z_window() -> (f64, f64) {
        ((M_Z - HALF).powi(2), (M_Z + HALF).powi(2))
    }

    /// Invariant mass² of the outgoing legs `i` and `j`.
    fn pair_s(momenta: &[LorentzVector<f64>], i: usize, j: usize) -> f64 {
        let (a, b) = (&momenta[i], &momenta[j]);
        let (e, x, y, z) = (
            a.e() + b.e(),
            a.px() + b.px(),
            a.py() + b.py(),
            a.pz() + b.pz(),
        );
        e * e - x * x - y * y - z * z
    }

    /// Four massless legs as two `Z → ff̄` pairs, `(pair₁, pair₂)`, each pair's
    /// invariant on a Breit–Wigner map and — with `windowed` — held to the window.
    fn zz_channel(pairs: [[usize; 2]; 2], windowed: bool) -> DiagramChannel<f64> {
        let z = Some(z_resonance());
        let ch = DiagramChannel::from_topology_resonant(
            500.0,
            vec![0.0; 4],
            &[(pairs[0].to_vec(), z), (pairs[1].to_vec(), z)],
        );
        if !windowed {
            return ch;
        }
        let masks = pairs.map(|p| (1u64 << p[0]) | (1u64 << p[1]));
        ch.with_forced_windows(&|m| masks.contains(&m).then(z_window))
    }

    /// A windowed channel draws every forced invariant inside its window, and its
    /// weight stays the reciprocal of its density there.
    #[test]
    fn a_forced_window_holds_every_draw_and_stays_reciprocal() {
        let ch = zz_channel([[0, 1], [2, 3]], true);
        let (lo, hi) = z_window();
        let mut stream = SubStream::from_stream(0xB0C0, 1);
        let mut worst = 0.0f64;
        for _ in 0..20_000 {
            let pt = ch.sample(&stream.uniforms::<f64>(ch.ndim()));
            for (i, j) in [(0, 1), (2, 3)] {
                let s = pair_s(&pt.momenta, i, j);
                assert!(
                    s >= lo * (1.0 - 1e-12) && s <= hi * (1.0 + 1e-12),
                    "s = {s}"
                );
            }
            let recip = 1.0 / ch.density(&pt.momenta);
            assert!(pt.weight > 0.0 && pt.weight.is_finite());
            worst = worst.max((pt.weight - recip).abs() / recip);
        }
        assert!(worst < 1e-9, "walk weight vs 1/density: {worst:.3e}");
    }

    /// Outside its window a channel generates nothing, so its density is exactly
    /// zero there; the same configuration has positive density under the channel
    /// without the window.
    #[test]
    fn a_forced_window_has_zero_density_outside() {
        let windowed = zz_channel([[0, 1], [2, 3]], true);
        let open = zz_channel([[0, 1], [2, 3]], false);
        let (lo, hi) = z_window();
        let mut stream = SubStream::from_stream(0xB0C0, 2);
        let mut outside = 0;
        for _ in 0..20_000 {
            let pt = open.sample(&stream.uniforms::<f64>(open.ndim()));
            let s = pair_s(&pt.momenta, 0, 1);
            if s < lo * 0.99 || s > hi * 1.01 {
                outside += 1;
                assert_eq!(windowed.density(&pt.momenta), 0.0);
                assert!(open.density(&pt.momenta) > 0.0);
            }
        }
        assert!(
            outside > 100,
            "the open channel reached outside the window {outside} times"
        );
    }

    /// The window is a restriction of the support, not a reweighting: over the two
    /// pairs' Breit–Wigner product, the windowed channel integrates what the open
    /// channel integrates inside both windows — and with a small fraction of its
    /// variance, since it draws nothing outside.
    #[test]
    fn a_forced_window_integrates_the_windowed_integrand() {
        let windowed = zz_channel([[0, 1], [2, 3]], true);
        let open = zz_channel([[0, 1], [2, 3]], false);
        let (lo, hi) = z_window();
        let (m2, mg) = (M_Z * M_Z, M_Z * G_Z);
        let integrand = |p: &[LorentzVector<f64>]| {
            [(0, 1), (2, 3)]
                .iter()
                .map(|&(i, j)| {
                    let s = pair_s(p, i, j);
                    if s > lo && s < hi {
                        1.0 / ((s - m2).powi(2) + mg * mg)
                    } else {
                        0.0
                    }
                })
                .product::<f64>()
        };
        let estimate = |ch: &DiagramChannel<f64>, stream_id: u64| {
            let mut stream = SubStream::from_stream(0xB0C0, stream_id);
            let n = 200_000;
            let (mut sum, mut sum_sq) = (0.0, 0.0);
            for _ in 0..n {
                let pt = ch.sample(&stream.uniforms::<f64>(ch.ndim()));
                let w = pt.weight * integrand(&pt.momenta);
                sum += w;
                sum_sq += w * w;
            }
            let mean = sum / n as f64;
            (mean, ((sum_sq / n as f64 - mean * mean) / n as f64).sqrt())
        };
        let (a, ea) = estimate(&windowed, 3);
        let (b, eb) = estimate(&open, 4);
        let err = (ea * ea + eb * eb).sqrt();
        eprintln!("windowed {a:.6e} ± {ea:.1e}, open inside the window {b:.6e} ± {eb:.1e}");
        assert!((a - b).abs() < 5.0 * err, "{a} vs {b} (err {err})");
        assert!(
            ea < 0.5 * eb,
            "the window should narrow the estimate: {ea} vs {eb}"
        );
    }

    /// Two pairings of four legs, each channel held to its own windows — the
    /// channels of a decay chain whose two decays share their products' flavours.
    /// The mixture integrates the union of the two windowed regions, which is only
    /// right if each channel's density is zero where it cannot draw: a positive
    /// density read off the other pairing's region would bias it.
    #[test]
    fn mixed_pairings_integrate_the_union_of_their_windows() {
        let channels: Vec<Box<dyn Channel<f64>>> = vec![
            Box::new(zz_channel([[0, 1], [2, 3]], true)),
            Box::new(zz_channel([[0, 3], [2, 1]], true)),
        ];
        let mixture = crate::phasespace::MultiChannel::uniform(channels);
        let reference = zz_channel([[0, 1], [2, 3]], false);
        let (lo, hi) = z_window();
        let in_pairing = |p: &[LorentzVector<f64>], a: [(usize, usize); 2]| {
            a.iter().all(|&(i, j)| {
                let s = pair_s(p, i, j);
                s > lo && s < hi
            })
        };
        let union = |p: &[LorentzVector<f64>]| {
            in_pairing(p, [(0, 1), (2, 3)]) || in_pairing(p, [(0, 3), (2, 1)])
        };
        let n = 400_000;
        let mut stream = SubStream::from_stream(0xB0C0, 5);
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..n {
            let u = stream.uniforms::<f64>(mixture.ndim());
            let pt = mixture.sample(&u);
            let w = if union(&pt.momenta) { pt.weight } else { 0.0 };
            sum += w;
            sum_sq += w * w;
        }
        let a = sum / n as f64;
        let ea = ((sum_sq / n as f64 - a * a) / n as f64).sqrt();
        // The reference covers the second pairing's region only through its tail,
        // so it gets more points.
        let m = 4 * n;
        let mut stream = SubStream::from_stream(0xB0C0, 6);
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..m {
            let pt = reference.sample(&stream.uniforms::<f64>(reference.ndim()));
            let w = if union(&pt.momenta) { pt.weight } else { 0.0 };
            sum += w;
            sum_sq += w * w;
        }
        let b = sum / m as f64;
        let eb = ((sum_sq / m as f64 - b * b) / m as f64).sqrt();
        let err = (ea * ea + eb * eb).sqrt();
        eprintln!("mixture {a:.6e} ± {ea:.1e}, open channel {b:.6e} ± {eb:.1e}");
        assert!((a - b).abs() < 5.0 * err, "{a} vs {b} (err {err})");
    }

    /// A window the kinematic range cannot reach leaves the draw on its full range,
    /// and the density reads the same range: the channel stays a valid map.
    #[test]
    fn an_unreachable_window_leaves_the_draw_whole() {
        let z = Some(z_resonance());
        // At √s = 50 GeV the pair's mass cannot reach the window's lower edge.
        let ch = DiagramChannel::from_topology_resonant(50.0, vec![0.0; 3], &[(vec![0, 1], z)])
            .with_forced_windows(&|m| (m == 0b011).then(z_window));
        assert!(z_window().0 > 50.0 * 50.0);
        let (mean, err) = mc_volume(&ch, 0xB0C0, 400_000);
        let analytic = massless_volume(50.0, 3);
        assert!(
            (mean - analytic).abs() < 5.0 * err,
            "{mean} vs {analytic} ± {err}"
        );
    }

    /// The window enters the map key, so two channels that differ only in it are
    /// never merged into one mixture term.
    #[test]
    fn the_map_key_separates_a_forced_window() {
        assert_ne!(
            zz_channel([[0, 1], [2, 3]], true).map_key(),
            zz_channel([[0, 1], [2, 3]], false).map_key()
        );
    }

    /// `H → Z Z*` at rest: four massless legs as two Z pairs under a 125 GeV
    /// parent, below the two poles' sum.
    fn h_to_zz(symmetric: bool) -> DiagramChannel<f64> {
        let ch = zz_like(125.0);
        if symmetric {
            ch.with_symmetric_pairs()
        } else {
            ch
        }
    }

    fn zz_like(sqrt_s: f64) -> DiagramChannel<f64> {
        let z = Some(z_resonance());
        DiagramChannel::from_topology_resonant(
            sqrt_s,
            vec![0.0; 4],
            &[(vec![0, 1], z), (vec![2, 3], z)],
        )
    }

    /// The configuration with the two pairs exchanged: the point the other draw
    /// order reaches the way this one reaches `momenta`.
    fn pairs_swapped(momenta: &[LorentzVector<f64>]) -> Vec<LorentzVector<f64>> {
        vec![momenta[2], momenta[3], momenta[0], momenta[1]]
    }

    /// The either-order density is the mean of the two orders' densities, each
    /// order computed by the ordered map itself — at the point, and at the point
    /// with the pairs exchanged, which is where the ordered map draws the other
    /// pair first. A density that counted one order only would read the ordered
    /// map's value, which differs from the mean by orders of magnitude on the
    /// half of the peak the ordered map leaves in a tail.
    #[test]
    fn an_either_order_split_has_the_mean_density_of_the_two_orders() {
        let sym = h_to_zz(true);
        let ordered = h_to_zz(false);
        assert_eq!(sym.resonant_pair_splits(), 1);
        let mut stream = SubStream::from_stream(0x5E77, 3);
        let (mut first_left, mut largest_gain) = (0usize, 0.0_f64);
        let n = 20_000;
        for _ in 0..n {
            let u = stream.uniforms::<f64>(sym.ndim());
            let pt = sym.sample(&u);
            let g = sym.density(&pt.momenta);
            let mean =
                0.5 * (ordered.density(&pt.momenta) + ordered.density(&pairs_swapped(&pt.momenta)));
            // The exchanged configuration re-forms every subsystem sum in another
            // order, so the two agree to rounding, not to the bit.
            assert!(
                (g - mean).abs() <= 1e-9 * mean,
                "density {g:e} against the two orders' mean {mean:e}"
            );
            assert!(
                (pt.weight * g - 1.0).abs() < 1e-9,
                "weight {:e} is not the reciprocal of density {g:e}",
                pt.weight
            );
            first_left += usize::from(u[0] < 0.5);
            largest_gain = largest_gain.max(g / ordered.density(&pt.momenta));
        }
        // Either pair first, each half the time.
        let frac = first_left as f64 / n as f64;
        assert!((frac - 0.5).abs() < 0.02, "left first on {frac} of draws");
        // The half the ordered map leaves in its first pair's tail.
        assert!(
            largest_gain > 100.0,
            "the either-order map gains at most {largest_gain}x on the ordered map"
        );
    }

    /// Drawing either order is a parametrisation of the same phase space: the
    /// channel still integrates to the massless volume `V_4`, below the two
    /// poles' sum and above it.
    #[test]
    fn an_either_order_split_keeps_the_phase_space_volume() {
        for sqrt_s in [125.0, 500.0] {
            let ch = zz_like(sqrt_s).with_symmetric_pairs();
            let (mean, err) = mc_volume(&ch, 0x5E78, 1_000_000);
            let analytic = massless_volume(sqrt_s, 4);
            eprintln!("√s {sqrt_s}: V_4 = {mean:.6e} ± {err:.2e}, analytic {analytic:.6e}");
            assert!(
                (mean - analytic).abs() < 6.0 * err,
                "√s {sqrt_s}: V_4 {mean:e} ± {err:e} against {analytic:e}"
            );
        }
    }

    /// A forced window on each pair holds in either order, and the density stays
    /// the reciprocal of the weight with the windows' ranges read per order.
    #[test]
    fn an_either_order_split_respects_forced_windows() {
        let ch = zz_channel([[0, 1], [2, 3]], true).with_symmetric_pairs();
        let (lo, hi) = z_window();
        let mut stream = SubStream::from_stream(0x5E79, 3);
        for _ in 0..5_000 {
            let u = stream.uniforms::<f64>(ch.ndim());
            let pt = ch.sample(&u);
            for (i, j) in [(0, 1), (2, 3)] {
                let s = pair_s(&pt.momenta, i, j);
                assert!(
                    s >= lo * (1.0 - 1e-9) && s <= hi * (1.0 + 1e-9),
                    "{s} outside"
                );
            }
            assert!((pt.weight * ch.density(&pt.momenta) - 1.0).abs() < 1e-9);
        }
    }

    /// Only a split whose two daughters both carry a finite-width resonance is
    /// drawn in either order: on any other channel the installer changes nothing,
    /// and on one it does change, the map's identity and key say so.
    #[test]
    fn only_a_resonant_pair_is_drawn_in_either_order() {
        let z = Some(z_resonance());
        let single = DiagramChannel::from_topology_resonant(
            500.0,
            vec![0.0; 4],
            &[(vec![0, 1], z), (vec![2, 3], None)],
        );
        assert_eq!(single.resonant_pair_splits(), 0);
        let installed = single.clone().with_symmetric_pairs();
        assert_eq!(installed.map_identity(), single.map_identity());
        assert_eq!(installed.map_key(), single.map_key());
        let mut stream = SubStream::from_stream(0x5E7A, 3);
        for _ in 0..200 {
            let u = stream.uniforms::<f64>(single.ndim());
            let (a, b) = (single.sample(&u), installed.sample(&u));
            assert_eq!(a.weight.to_bits(), b.weight.to_bits());
        }
        let pair = zz_like(500.0);
        assert_ne!(
            pair.clone().with_symmetric_pairs().map_identity(),
            pair.map_identity()
        );
        assert_ne!(
            pair.clone().with_symmetric_pairs().map_key(),
            pair.map_key()
        );
    }
}

/// The draw and the Jacobians on lane packs whose lanes take different paths,
/// against each lane's `f64` call, to the vector routines' error ([`MAP_REL`],
/// [`COS_ABS`]).
#[cfg(test)]
mod lane_tests {
    use super::*;
    use crate::helas::eval::LaneField;
    use crate::lane_close::{assert_abs, assert_rel, assert_rel_scaled};
    use crate::phasespace::rng::SubStream;
    use num_traits::Float;

    /// A lane draw, weight, measure or density against the scalar one, relative
    /// (a momentum component on its leg's energy). Largest difference measured:
    /// 6.3e-15.
    const MAP_REL: f64 = 1e-12;
    /// A lane `cos θ*` against the scalar one, absolute: it is a difference of
    /// order-one terms, so its error sits at an ulp of 1 however small it is.
    /// Largest difference measured: 1.4e-16.
    const COS_ABS: f64 = 1e-14;

    type L = LaneField<4>;

    const M_Z: f64 = 91.1876;
    const G_Z: f64 = 2.4952;

    fn pack(x: [f64; 4]) -> L {
        L::from_array(x)
    }

    fn mask(m: LaneMask<L>) -> [bool; 4] {
        std::array::from_fn(|k| m.lane(k))
    }

    fn mixed(m: LaneMask<L>) -> bool {
        m.any() && !m.all()
    }

    fn assert_lanes(got: L, want: impl Fn(usize) -> f64, what: &str) {
        for (k, g) in got.to_array().into_iter().enumerate() {
            assert_rel(g, want(k), MAP_REL, format_args!("{what}, lane {k}"));
        }
    }

    fn assert_vector(
        got: LorentzVector<L>,
        want: impl Fn(usize) -> LorentzVector<f64>,
        what: &str,
    ) {
        for k in 0..4 {
            let w = want(k);
            let g = [got.e(), got.px(), got.py(), got.pz()].map(|c| c.to_array()[k]);
            let w = [w.e(), w.px(), w.py(), w.pz()];
            for c in 0..4 {
                // A component can vanish while the leg's energy does not.
                assert_rel_scaled(
                    g[c],
                    w[c],
                    MAP_REL,
                    w[0],
                    format_args!("{what}, component {c}, lane {k}"),
                );
            }
        }
    }

    fn lane_vector(per_lane: [[f64; 4]; 4]) -> LorentzVector<L> {
        let c = |i: usize| pack(std::array::from_fn(|k| per_lane[k][i]));
        LorentzVector::new(c(0), c(1), c(2), c(3))
    }

    fn scalar_vector(v: [f64; 4]) -> LorentzVector<f64> {
        LorentzVector::new(v[0], v[1], v[2], v[3])
    }

    fn resonance<F: Real>(mass: f64, width: f64) -> Option<Resonance<F>> {
        Some(Resonance {
            mass: cast(mass),
            width: cast(width),
        })
    }

    /// The flat, Breit–Wigner and zero-width log draws and their measures. The
    /// packs put lanes on either side of the log map's reach (a pole above the
    /// lower edge, a range too narrow for the floor) and of its linear tail.
    #[test]
    fn invariant_draw_lanes_match_scalar() {
        let lo = [-1.0, 0.0, 400.0, 3.0];
        let hi = [250_000.0, 250_000.0, 250_000.0, 9.0];
        let x = [0.05, 0.03, 0.6, 0.97];
        let mut straddled = false;
        for (mass, width) in [(M_Z, G_Z), (0.0, 0.0), (200.0, 0.0)] {
            let (lo_l, hi_l, x_l) = (pack(lo), pack(hi), pack(x));
            let res = resonance::<L>(mass, width);
            let want_res = resonance::<f64>(mass, width);
            let what = format!("pole ({mass}, {width})");
            if let Some(m) = log_scale(lo_l, hi_l, res) {
                straddled |= mixed(m.on);
                for k in 0..4 {
                    let want = log_scale(lo[k], hi[k], want_res);
                    assert_eq!(m.on.lane(k), want.is_some(), "{what}: log map, lane {k}");
                    if let Some(w) = want {
                        for (g, w, field) in [
                            (m.t_lo, w.t_lo, "t_lo"),
                            (m.t0, w.t0, "t0"),
                            (m.t_hi, w.t_hi, "t_hi"),
                            (m.frac, w.frac, "frac"),
                        ] {
                            assert_eq!(g.to_array()[k].to_bits(), w.to_bits(), "{what}: {field}");
                        }
                    }
                }
            }
            let s = draw_invariant(lo_l, hi_l, res, x_l);
            let want_s = |k: usize| draw_invariant(lo[k], hi[k], want_res, x[k]);
            assert_lanes(s, want_s, &format!("{what}: draw"));
            assert_lanes(
                invariant_measure(lo_l, hi_l, res, s),
                |k| invariant_measure(lo[k], hi[k], want_res, want_s(k)),
                &format!("{what}: measure"),
            );
        }
        assert!(straddled, "some pack straddles the log map's reach");
    }

    /// The straddling remainder's mixture, with lanes where its log component
    /// applies and where it does not, and draws on either side of the share.
    #[test]
    fn rest_mixture_lanes_match_scalar() {
        let lo = [0.0, 9.0, 50.0, 0.0];
        let hi = [90_000.0, 9.0, 40_000.0, 1_000.0];
        let (lo_l, hi_l) = (pack(lo), pack(hi));
        let (_, on) = rest_log_map(lo_l, hi_l).expect("some lane takes the log map");
        assert!(mixed(on), "the pack straddles the log map's reach");
        for k in 0..4 {
            assert_eq!(on.lane(k), rest_log_map(lo[k], hi[k]).is_some(), "lane {k}");
        }
        for x in [[0.2, 0.7, 0.45, 0.93], [0.6, 0.1, 0.99, 0.5]] {
            let s = draw_rest(lo_l, hi_l, pack(x));
            let want_s = |k: usize| draw_rest(lo[k], hi[k], x[k]);
            assert_lanes(s, want_s, "draw");
            assert_lanes(
                rest_measure(lo_l, hi_l, s),
                |k| rest_measure(lo[k], hi[k], want_s(k)),
                "measure",
            );
        }
    }

    /// A forced window that narrows some lanes' ranges and misses others, and
    /// invariants inside, at the edges of and outside the narrowed range.
    #[test]
    fn window_lanes_match_scalar() {
        let window = ((M_Z - 10.0).powi(2), (M_Z + 10.0).powi(2));
        let lo = [0.0, 9_000.0, 0.0, 20_000.0];
        let hi = [40_000.0, 40_000.0, 5_000.0, 90_000.0];
        let (l, h, narrowed) = windowed(pack(lo), pack(hi), Some((cast(window.0), cast(window.1))));
        assert!(
            mixed(narrowed),
            "the window narrows some lanes and not others"
        );
        for k in 0..4 {
            let (wl, wh, wn) = windowed(lo[k], hi[k], Some(window));
            assert_eq!(narrowed.lane(k), wn, "narrowed, lane {k}");
            assert_eq!(l.to_array()[k].to_bits(), wl.to_bits(), "lo, lane {k}");
            assert_eq!(h.to_array()[k].to_bits(), wh.to_bits(), "hi, lane {k}");
        }
        for s in [
            [M_Z * M_Z, 8_000.0, 100.0, window.1 * (1.0 + 1e-12)],
            [window.0, 10_000.0, 4_000.0, 30_000.0],
        ] {
            let outside = outside_window(l, h, narrowed, pack(s));
            for k in 0..4 {
                let (wl, wh, wn) = windowed(lo[k], hi[k], Some(window));
                assert_eq!(
                    outside.lane(k),
                    outside_window(wl, wh, wn, s[k]),
                    "s {:e}",
                    s[k]
                );
            }
        }
        let none = windowed(pack(lo), pack(hi), None).2;
        assert_eq!(mask(none), [false; 4]);
    }

    /// The t-channel draw, its measure, the transfer cap and the peripheral
    /// factor, with lanes where the pole shapes the draw and where it cannot (a
    /// massless line at the collinear edge, a degenerate window), and a cap that
    /// moves some lanes' windows.
    #[test]
    fn t_draw_lanes_match_scalar() {
        let t_min = [-90_000.0, -40_000.0, -500.0, -1_000.0];
        let t_max = [-20.0, 0.0, -500.0, -3.0];
        let t_mass2 = [0.0, 0.0, 6_464.16, 0.0];
        let x = [0.3, 0.9, 0.5, 0.01];
        let shapes = t_pole_shapes(pack(t_mass2) - pack(t_min), pack(t_mass2) - pack(t_max));
        assert!(mixed(shapes), "the pack straddles the pole's reach");
        let t = draw_t(pack(t_min), pack(t_max), pack(t_mass2), pack(x));
        let want_t = |k: usize| draw_t(t_min[k], t_max[k], t_mass2[k], x[k]);
        assert_lanes(t, want_t, "draw_t");
        let measure = t_measure(pack(t_min), pack(t_max), pack(t_mass2), t);
        let want_m = |k: usize| t_measure(t_min[k], t_max[k], t_mass2[k], want_t(k));
        assert_lanes(measure, want_m, "t_measure");

        let s = [360_000.0, 4.0, 90_000.0, 0.0];
        let s1 = [0.0, 0.0, 2_500.0, 0.0];
        let s2 = [0.0, 22.09, 1_000.0, 0.0];
        let mut tk = t_kinematics(pack(s), L::splat(0.0), L::splat(0.0), pack(s1), pack(s2));
        let moved = apply_fiducial_t_max(&mut tk, Some(L::splat(-100.0)));
        assert!(
            mixed(moved),
            "the cap moves some lanes' windows and not others"
        );
        for k in 0..4 {
            let mut want = t_kinematics(s[k], 0.0, 0.0, s1[k], s2[k]);
            assert_eq!(
                moved.lane(k),
                apply_fiducial_t_max(&mut want, Some(-100.0)),
                "lane {k}"
            );
            assert_eq!(
                tk.t_max.to_array()[k].to_bits(),
                want.t_max.to_bits(),
                "lane {k}"
            );
        }
        assert_eq!(mask(apply_fiducial_t_max(&mut tk, None)), [false; 4]);
        assert_lanes(
            peripheral_factor(pack(s), tk.k, measure),
            |k| {
                let want = t_kinematics(s[k], 0.0, 0.0, s1[k], s2[k]);
                peripheral_factor(s[k], want.k, want_m(k))
            },
            "peripheral factor",
        );
    }

    /// The frames: a boost out of the rest frame of a system at rest, of zero or
    /// negative mass², numerically superluminal, or with `γ < 1`, beside an
    /// ordinary one; the rotation onto `+z`, `−z` and a tilted axis; the direction
    /// of a null vector; and the 2-body factor at a vanishing `√s`.
    #[test]
    fn frame_lanes_match_scalar() {
        let v = [
            [5.0, 1.0, -2.0, 3.0],
            [7.0, 0.5, 0.25, -6.0],
            [3.0, -1.0, 1.0, 2.0],
            [9.0, 2.0, 4.0, -1.0],
        ];
        let p_lab = [
            [0.0, 0.0, 0.0, 0.0],
            [100.0, 10.0, 20.0, 30.0],
            [50.0, 30.0, 40.0, 1e-9],
            [120.0, 40.0, -30.0, 70.0],
        ];
        let s = [0.0, -4.0, 1.0, 9_000.0];
        let s_gamma = [100.0, 8_000.0, 2_499.999_9, 14_400.5];
        for s in [s, s_gamma] {
            assert_vector(
                boost_from_rest(lane_vector(v), lane_vector(p_lab), pack(s)),
                |k| boost_from_rest(scalar_vector(v[k]), scalar_vector(p_lab[k]), s[k]),
                "boost_from_rest",
            );
        }
        let axes = [
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [0.6, 0.0, 0.8],
            [0.0, -0.28, 0.96],
        ];
        let axis = std::array::from_fn(|i| pack(std::array::from_fn(|k| axes[k][i])));
        assert_vector(
            rotate_from_z(lane_vector(v), axis),
            |k| rotate_from_z(scalar_vector(v[k]), axes[k]),
            "rotate_from_z",
        );
        let direction = spatial_direction(lane_vector(p_lab));
        for (i, d) in direction.iter().enumerate() {
            assert_lanes(
                *d,
                |k| spatial_direction(scalar_vector(p_lab[k]))[i],
                "direction",
            );
        }
        let roots = [0.0, -1.0, f64::NAN, 300.0];
        assert_lanes(
            r2_factor(
                pack(roots).powi(2),
                pack(roots),
                L::splat(0.0),
                L::splat(100.0),
            ),
            |k| r2_factor(roots[k].powi(2), roots[k], 0.0, 100.0),
            "r2_factor",
        );
    }

    /// The shaped angular maps: a parent at rest, one barely moving, a window the
    /// daughters' floors close, and ordinary ones, for both shapes.
    #[test]
    fn shaped_split_lanes_match_scalar() {
        let s = [10_000.0, 10_000.0, 40_000.0, 90_000.0];
        let p_lab = [
            [100.0, 0.0, 0.0, 0.0],
            [100.000001, 0.0, 0.0, 0.01],
            [260.0, 0.0, 50.0, 120.0],
            [500.0, 200.0, 0.0, 300.0],
        ];
        let (sl, sr) = ([0.0, 0.0, 900.0, 0.0], [0.0, 25.0, 0.0, 400.0]);
        let x = [0.2, 0.5, 0.75, 0.05];
        let mut straddled = false;
        for floors in [(5.0, 5.0), (120.0, 0.0), (0.0, 0.0)] {
            for shape in [AngleShape::Windowed, AngleShape::Soft] {
                let angle = AngleMap::Shaped {
                    shape,
                    floors: (cast(floors.0), cast(floors.1)),
                };
                let lane = shaped_split(
                    angle,
                    pack(s),
                    pack(s).sqrt(),
                    lane_vector(p_lab),
                    pack(sl),
                    pack(sr),
                );
                let want = |k: usize| {
                    shaped_split(
                        AngleMap::Shaped { shape, floors },
                        s[k],
                        s[k].sqrt(),
                        scalar_vector(p_lab[k]),
                        sl[k],
                        sr[k],
                    )
                };
                let what = format!("{shape:?} under floors {floors:?}");
                let Some((map, on)) = lane else {
                    assert!((0..4).all(|k| want(k).is_none()), "{what}");
                    continue;
                };
                straddled |= mixed(on);
                for k in 0..4 {
                    let Some((w, _)) = want(k) else {
                        assert!(!on.lane(k), "{what}: lane {k} is isotropic");
                        continue;
                    };
                    assert!(on.lane(k), "{what}: lane {k} is shaped");
                    let c = map.cos(pack(x));
                    let wc = w.cos(x[k]);
                    assert_abs(c.to_array()[k], wc, COS_ABS, format_args!("{what}: cos"));
                    // The measure at the lane's own cosine against the scalar
                    // measure at the scalar's: a cosine difference moves it only
                    // at the map's own derivative.
                    assert_rel(
                        map.measure(c).to_array()[k],
                        w.measure(wc),
                        MAP_REL,
                        format_args!("{what}: measure"),
                    );
                }
            }
        }
        assert!(straddled, "some pack mixes shaped and isotropic lanes");
    }

    fn c<F: Real>(x: f64) -> F {
        cast(x)
    }

    /// Every way a channel draws, at one scalar field, all over four outgoing
    /// legs so that one channel's points are another's foreign configurations.
    fn channels<F: Real>() -> Vec<(&'static str, DiagramChannel<F>)> {
        let z = || resonance::<F>(M_Z, G_Z);
        let photon = || resonance::<F>(0.0, 0.0);
        let near_z = || (c::<F>((M_Z - 6.0).powi(2)), c::<F>((M_Z + 6.0).powi(2)));
        let massless = || vec![c::<F>(0.0); 4];
        let ladder = || {
            DiagramChannel::from_topology_ladder(
                c(600.0),
                [c(0.0), c(0.0)],
                vec![c(0.0), c(0.0), c(0.0), c(4.7)],
                &[(vec![3], None, c(4.7)), (vec![0, 1], z(), c(0.0))],
                (vec![2], None),
            )
        };
        vec![
            (
                "resonant pairs in either order, one windowed",
                DiagramChannel::from_topology_resonant(
                    c(500.0),
                    massless(),
                    &[(vec![0, 1], z()), (vec![2, 3], z())],
                )
                .with_symmetric_pairs()
                .with_forced_windows(&|m| (m == 0b0011).then(near_z)),
            ),
            (
                "photon log map under a floor",
                DiagramChannel::from_topology_resonant(
                    c(500.0),
                    massless(),
                    &[(vec![1, 2, 3], None), (vec![2, 3], photon())],
                )
                .with_timelike_floors(&|m| {
                    if m == 0b1100 {
                        c(25.0)
                    } else {
                        c(0.0)
                    }
                }),
            ),
            (
                "soft splits",
                DiagramChannel::from_topology(c(500.0), massless(), &[vec![1, 2, 3], vec![2, 3]])
                    .with_split_angles(&|_, _| Some(AngleShape::Soft), &|_| c(20.0)),
            ),
            (
                "windowed splits",
                DiagramChannel::from_topology(c(500.0), massless(), &[vec![0, 1], vec![2, 3]])
                    .with_split_angles(&|_, _| Some(AngleShape::Windowed), &|_| c(40.0)),
            ),
            ("capped ladder", ladder().with_fiducial_t_max(c(-100.0))),
            (
                "ladder with mixed remainders and a windowed blob",
                ladder()
                    .with_mixed_remainders()
                    .with_forced_windows(&|m| (m == 0b0011).then(near_z)),
            ),
            (
                "t-channel with a resonant recoil",
                DiagramChannel::from_topology_tchannel(
                    c(600.0),
                    [c(0.0), c(0.0)],
                    massless(),
                    (vec![0, 1], None),
                    (vec![2, 3], z()),
                    c(80.4),
                ),
            ),
        ]
    }

    /// Whether the scalar draw at `(√ŝ, u)` is stable under nudges of `√ŝ` and
    /// of each coordinate by one ulp and by `1e-13` relative, above the lane
    /// path's measured deviations: its weight moves by at most `1e-9` relative.
    ///
    /// Where it is not, no lane-against-scalar tolerance exists: the scalar map
    /// itself jumps between branches on rounding noise (a massless spacelike
    /// line whose `t_max` is zero up to rounding, so the sign of a residue
    /// decides whether the pole shapes the draw), and the lane path's few-ulp
    /// differences land on either side.
    fn draw_is_well_conditioned(ch: &DiagramChannel<f64>, sqrt_s: f64, u: &[f64]) -> bool {
        let w = ch.sample_at(sqrt_s, u).weight;
        let stable = |r: f64, v: &[f64]| {
            let x = ch.sample_at(r, v).weight;
            (x - w).abs() <= 1e-9 * x.abs().max(w.abs())
        };
        let nudges = |x: f64| {
            [
                x.next_down(),
                x.next_up(),
                x * (1.0 - 1e-13),
                x * (1.0 + 1e-13),
            ]
        };
        nudges(sqrt_s).into_iter().all(|r| stable(r, u))
            && (0..u.len()).all(|i| {
                nudges(u[i]).into_iter().all(|x| {
                    let mut v = u.to_vec();
                    v[i] = x;
                    stable(sqrt_s, &v)
                })
            })
    }

    /// Each channel's draw at four lanes of different `√ŝ` and coordinates, and
    /// its density at its own points and at every other channel's, against each
    /// lane's scalar draw and density. Foreign points put some lanes outside a
    /// window or above a transfer cap (density zero) while others go on, which
    /// the test asserts happens.
    ///
    /// A draw is compared only where the scalar draw is well conditioned
    /// ([`draw_is_well_conditioned`]); every channel must have most of its draws
    /// compared, except the ladder with mixed remainders, whose scalar draws are
    /// ill-conditioned at most points (6 of its 192 are compared). A
    /// density is compared on the lane's own momenta, read per lane into `f64`,
    /// so the two sides evaluate one point and draw conditioning does not enter.
    /// What this cannot see: a lane-path error confined to the ill-conditioned
    /// draws it skips.
    #[test]
    fn draws_and_densities_per_lane_are_the_scalar_ones() {
        let report = std::env::var_os("LANE_CLOSE_LOG").is_some();
        let scalar = channels::<f64>();
        let lanes = channels::<L>();
        let mut stream = SubStream::from_stream(0x1A4E_D2A3, 1);
        let mut mixed_zero = 0;
        let mut compared = vec![0usize; scalar.len()];
        for pack_no in 0..48 {
            let roots: [f64; 4] = std::array::from_fn(|k| match (pack_no + k) % 4 {
                0 => 600.0,
                1 => 92.0 + 400.0 * stream.uniforms::<f64>(1)[0],
                2 => 20.0 + 3_000.0 * stream.uniforms::<f64>(1)[0],
                _ => 181.0,
            });
            let root_lanes = pack(roots);
            let mut points: Vec<Vec<LorentzVector<L>>> = Vec::new();
            for (c, ((name, ch), (_, lane_ch))) in scalar.iter().zip(&lanes).enumerate() {
                let ndim = ch.ndim();
                let us: [Vec<f64>; 4] = std::array::from_fn(|_| stream.uniforms::<f64>(ndim));
                let u: Vec<L> = (0..ndim)
                    .map(|i| pack(std::array::from_fn(|k| us[k][i])))
                    .collect();
                let got = lane_ch.sample_at(root_lanes, &u);
                for k in 0..4 {
                    if !draw_is_well_conditioned(ch, roots[k], &us[k]) {
                        continue;
                    }
                    compared[c] += 1;
                    let want = ch.sample_at(roots[k], &us[k]);
                    assert_rel(
                        got.weight.to_array()[k],
                        want.weight,
                        MAP_REL,
                        format_args!("{name}: weight, lane {k}"),
                    );
                    for (i, (p, w)) in got.momenta.iter().zip(&want.momenta).enumerate() {
                        let g = lane_point(std::slice::from_ref(p), k)[0];
                        for (c, (gc, wc)) in [g.e(), g.px(), g.py(), g.pz()]
                            .into_iter()
                            .zip([w.e(), w.px(), w.py(), w.pz()])
                            .enumerate()
                        {
                            assert_rel_scaled(
                                gc,
                                wc,
                                MAP_REL,
                                w.e(),
                                format_args!("{name}: leg {i}, component {c}, lane {k}"),
                            );
                        }
                    }
                }
                points.push(got.momenta);
            }
            for ((name, ch), (_, lane_ch)) in scalar.iter().zip(&lanes) {
                for lane_points in &points {
                    let g = lane_ch.density_at(root_lanes, lane_points);
                    assert_lanes(
                        g,
                        |k| ch.density_at(roots[k], &lane_point(lane_points, k)),
                        &format!("{name}: density"),
                    );
                    let zero = g.eq_mask(L::splat(0.0));
                    mixed_zero += usize::from(mixed(zero));
                }
            }
        }
        for (c, (name, _)) in scalar.iter().enumerate() {
            if report {
                eprintln!("COMPARED {name}: {}", compared[c]);
            }
            // The mixed ladder's scalar draw is well conditioned at 6 of these
            // 192 points; every other channel's at all of them.
            let floor = if *name == "ladder with mixed remainders and a windowed blob" {
                4
            } else {
                150
            };
            assert!(
                compared[c] >= floor,
                "{name}: {} of 192 draws compared",
                compared[c]
            );
        }
        assert!(
            mixed_zero > 0,
            "some density pack mixes zero and positive lanes"
        );
    }

    /// Lane `k` of each momentum, in `f64`.
    fn lane_point(momenta: &[LorentzVector<L>], k: usize) -> Vec<LorentzVector<f64>> {
        momenta
            .iter()
            .map(|p| {
                let c = |x: L| x.to_array()[k];
                LorentzVector::new(c(p.e()), c(p.px()), c(p.py()), c(p.pz()))
            })
            .collect()
    }
}

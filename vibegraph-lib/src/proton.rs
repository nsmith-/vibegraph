//! Flavour decomposition of a hadron-collider process: which of its enumerated
//! subprocesses share one matrix element, and which parton-distribution
//! luminosity each of them carries.
//!
//! A proc card written with beam multiparticles (`p p > l+ l- j`) expands into
//! many concrete subprocesses, most of which are the *same* partonic calculation
//! with a different flavour label on the incoming legs. Compiling and evaluating
//! each of them separately would be arithmetic wasted on a distinction the matrix
//! element does not make. [`derive_flavor_groups`] partitions them into
//! [`FlavorGroup`]s — one compiled amplitude, one phase-space map, one cut filter
//! per group — and gives each group the summed luminosity of the flavours inside
//! it.
//!
//! # The grouping rule
//!
//! Two subprocesses join a group when their `|M|²` agree, to
//! [`GROUP_REL_TOL`], at a shared set of probe phase-space points spanning
//! several partonic energies. Nothing is hand-listed: the coupling classes
//! (up-type vs down-type), the generation copies (`u`/`c`, `d`/`s`), the lepton
//! flavours (`e`/`mu`) and the separation of `q g` from `q̄ g` all fall out of
//! the measurement. A subprocess joins a group only if it also shares the
//! group's colour bookkeeping — a pairing of its flows with the representative's,
//! under which the two colour-factor matrices agree entry by entry — so an
//! event's colour flow can be read off the representative. A charge-conjugate
//! pair such as `u d > d g u` with `u~ d~ > d~ g u~` sorts the same flows into
//! different orders and shares a group through that pairing. One that matches a
//! group's `|M|²` but whose flows cannot be paired (a member carrying extra
//! diagrams whose couplings vanish at the evaluated card, say) starts a group of
//! its own, and so does one whose [`Cuts`] filter differs from the group's: a
//! group carries one cut indicator, and every group its own
//! ([`ProtonIntegrand`]). At `maxjetflavor = 4` with a massless b, `g g > g u u~`
//! and `g g > g b b~` share a matrix element, but the b legs are cut with the
//! b-class thresholds, so the two are two groups. Two subprocesses whose traces
//! separate by more than the tolerance, however little, are two groups: a
//! charge-conjugate pair whose `|M|²` differ through the W width, as
//! `u b~ > a u b~` and `u~ b > a u~ b` do at `9e-7` under the CKM restriction, is
//! a physical distinction, and a split costs one more evaluation per point where
//! a merge of distinct functions would be an error. Grouping is refused unless the
//! members also share the *external pole masses*, incoming and outgoing slot by
//! slot once their outgoing legs are paired by content (so one phase-space map
//! serves the decomposition; a card whose subprocesses differ in them is split
//! into one decomposition per list of masses before it gets here, by
//! [`crate::multiplicity::split_by_external_masses`]).
//!
//! The extra requirements are there because `|M|²` is a sum: it is blind to a
//! global phase, and it would not move if two members' colour bases differed by a
//! relabelling. `|M|²` equality alone is therefore not enough to license reusing
//! one member's colour flow, cuts or phase-space map for another.
//!
//! # Both beam orderings
//!
//! Diagram enumeration emits **one ordering per unordered initial state**: `g u`
//! is generated, `u g` is not. Both are physical — the parton distributions of
//! the two beams are evaluated at different momentum fractions — so the missing
//! ordering must be restored. It is restored as MadEvent restores it
//! (`IMIRROR = 2` in `super_auto_dsig_group_v4.inc`): every leg of the sampled
//! configuration `(x₁, x₂, q)` is rotated by π about the x axis,
//!
//! ```text
//! R: (E, pₓ, p_y, p_z) ↦ (E, pₓ, −p_y, −p_z),
//! ```
//!
//! which carries the representative's first parton onto the `−z` beam and its
//! second onto the `+z` one. The rotated configuration is the event of the
//! exchanged ordering: beam 1 carries `b` at the sampled `x₂`, beam 2 carries `a`
//! at the sampled `x₁`, and the outgoing legs are `R q`. Its matrix element is the
//! sampled one, `|M_{b a}(R q)|² = |M_{a b}(q)|²` by rotation invariance, so a
//! group contributes
//!
//! ```text
//! xf_a(x₁, μ_F1)·xf_b(x₂, μ_F2)·|M(q)|²·Θ(q)  +  xf_a(x₁, μ_F1)·xf_b(x₂, μ_F2)·|M(q)|²·Θ(R q)
//! ```
//!
//! for a mirrored member, with one matrix element per point. The mirror term's
//! densities are the beams' exchanged — `a`'s read from beam 2, `b`'s from beam
//! 1 — at each parton's own sampled fraction and factorisation scale, which is
//! MadEvent's `PDG2PDF(LPP(IB(1)), a, IB(1), XBK(IB(1)), Q2FACT(1))` after it
//! exchanges `XBK` and `IB`; both beams are protons, so the two terms read the
//! same numbers. The term peaks where the direct one does, which is where the
//! group's own channels sample. Each term is cut on its own event's lab frame
//! (`Θ(R q)` boosted at the exchanged fractions), which at equal beam energies is
//! the direct lab frame rotated. [`exchange_into`] builds the exchanged event and
//! [`FlavorGroup::luminosity`] returns the two sums. An initial state with
//! `a == b` has only one ordering and contributes no mirror term.
//!
//! # Identical outgoing particles
//!
//! The symmetry factor `1/Π_s n_s!` belongs to a subprocess's outgoing multiset,
//! which the grouping rule does not constrain: members share `|M|²` and outgoing
//! *masses*, and `p p → j j` puts `g g → g g` (`1/2`) and `q q̄ → q q̄` (`1`) in
//! different groups with the same mass list `[0, 0]`. Every member therefore
//! carries its own factor ([`Subprocess::symmetry_factor`]) into the luminosity
//! sum ([`FlavorGroup::symmetry_weighted_luminosity_rows`]), which is where the sum over
//! subprocesses can still tell them apart.
//!
//! # The integrand
//!
//! [`ProtonIntegrand`] convolves the decomposition with parton distributions over
//! a `(τ, y)` outer map and a multichannel inner map with one channel per MadGraph
//! configuration, and presents the
//! result as a [`ChannelIntegrand`] so per-channel VEGAS banking, frozen-grid scans
//! and accept/reject need no hadronic special case. Its master formula, frames and
//! change of variables are documented on the type.

use std::cell::{Cell, RefCell};
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::f64::consts::PI;
#[cfg(test)]
use std::sync::atomic::AtomicBool;
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use rand::SeedableRng;
use rayon::prelude::*;
use thiserror::Error;
use thread_local::ThreadLocal;

use crate::artifact::ChannelSampler;
use crate::budget::{
    integrate_channels, BlockAllocation, Budget, ConvergenceReport, StopSignal, SurveyEstimate,
    SurveyIteration,
};
use crate::coupling::alphas::AlphaSSource;
use crate::coupling::cluster::graph::ChannelSet;
use crate::coupling::cluster::graph::ColorTable;
use crate::coupling::cluster::rewgt::{
    rewgt, rewgt_weight, Rewgt, RewgtError, RewgtHistory, RewgtSettings,
};
use crate::coupling::cluster::setclscales::ScaleRefusal;
use crate::coupling::scales::{
    with_tile_memos, ClosedForms, EventScales, MatchedRecord, ScaleError,
};
use crate::cuts::{cut_class, CutError, Cuts, ExternalLeg, ForcedResonances};
use crate::diagrams::artifact::diagram_set_digest;
use crate::diagrams::diagram::Diagram;
use crate::diagrams::{DiagramSet, OnShellLists};
use crate::hadronic::{
    bind_vetoes, enhancement_weights, mask_zeroed, share_offsets, vetoed_m2, vetoed_of,
    zeroed_diagonals, BoundVetoed, KeptClustering, ShareSplit, VetoedAmplitudes,
};
use crate::hadronic::{
    boost_z, channel_diagrams, compile_configuration_weights, compile_scale_source,
    complete_compiles, components, constant_scale_report, initial_spin_color_average,
    make_subs_scale_aware, process_external_legs, refuse_polarized_frame, report_channel_maps,
    BoundSubprocess, ChannelIntegration, EventScaleSource, HadronicError, PointHistory,
    PointScales, RunningCouplingReport, SampledChannel, ScaleProbeTally, ScaleVeto,
    SubprocessProto, SCALE_PROBE_DRAWS, SCALE_PROBE_SEED, VEGAS_ALPHA_MAPPED,
};
use crate::helas::color::flow_tags::{ColorFlowTags, LegColor};
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude, Lanes, SupportedLanes};
use crate::helas::repr::color::ColorRep;
use crate::helas::repr::lanewise::{LaneBits, Lanewise, Mask};
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::{debug_assert_log_domain_all, Real};
use crate::lhef::resonance::SubprocessResonances;
use crate::onshell::{set_marking, OnShellVeto, OnShellVetoError};
use crate::pairing::{BoundPairings, PairingAmplitudes, PairingSplit};
use crate::pdf::grid::AlphaSInfo;
use crate::pdf::{flavor_slot, FlavorRow, PdfMember, FLAVOR_SLOTS};
use crate::phasespace::beams;
use crate::phasespace::diagram_channel::{DiagramChannel, MapIdentity};
use crate::phasespace::maps::{
    pole_in_tau, MapChoices, MapOptions, ProcessShape, ShatDraw, TauMap, UnionBounds,
};
use crate::phasespace::rng::{SubStream, SCALE_DRAW_STREAM_BASE};
use crate::phasespace::{
    floored_alphas, identical_particle_factor, kleiss_pittau_step, AlphaAdaptation, LaneCombiner,
    PhaseSpaceMap, RamboChannel, ScaledChannel, ScaledMultiChannel, DEFAULT_ALPHA_FLOOR,
    GEV2_TO_PB,
};
use crate::progress;
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::select::select_index;
use crate::support::{CensusCell, PointCensus};
use crate::ufo::{EvaluatedModel, UFOModel};
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, LaneWidth, VegasConfig, VegasResult};

type V = LorentzVector<f64>;

/// Relative agreement at which two subprocesses' `|M|²` count as one group's.
///
/// Two subprocesses with one matrix element need not be one arithmetic: two
/// flavour assignments related by a relabelling, or by charge conjugation,
/// compile to programs that reach the same value through other couplings and
/// in another order. Their traces then differ by rounding, amplified by the
/// gauge cancellations of an electroweak amplitude. The worst such separation
/// measured is `1.48e-10` (it is `3.9e-11` on another machine: last-ulp
/// arithmetic), on `d c~ > w- z s d~` against `s u~ > w- z d s~`
/// under the five-flavour CKM restriction, and it is rounding: evaluated in `f32` the same pair separates
/// `2.3e8` times further, which a coupling difference would not. The bound sits
/// a factor 6.8 above it. The closest separation measured that does not grow
/// with the precision is `1.2e-7` (`u b~ > a u b~` against its conjugate with
/// the CKM phase at zero), a factor 120 above the bound.
///
/// A pair separated by more than the bound is two groups, each evaluated with
/// its own compiled amplitude, which is right whether or not the separation is
/// physical. Rounding that crosses the bound therefore costs one evaluation per
/// point, not a wrong cross section.
pub(crate) const GROUP_REL_TOL: f64 = 1e-9;

/// Probe points drawn at each of [`probe_energies`]' three energies.
const PROBE_POINTS_PER_ENERGY: usize = 4;

/// RNG stream the probe draws from, distinct from any integration stream.
const PROBE_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// One concrete external flavour assignment inside a group: the subprocess an
/// event of this group is finally labelled with.
#[derive(Clone, Debug, PartialEq)]
pub struct Subprocess {
    /// The process number (`@N`) of the card line this subprocess came from.
    pub process: u32,
    /// PDG codes of the two incoming partons, in the enumerated beam order.
    pub incoming: [i32; 2],
    /// PDG codes of the outgoing legs, in the group's shared leg order.
    pub outgoing: Vec<i32>,
    /// The helicities each outgoing leg is polarized to, `None` where it is
    /// summed over, in the same order. Every member of a group shares them.
    pub(crate) outgoing_polarizations: Vec<Option<Vec<i32>>>,
    /// SU(3) rep of every leg, in the group's shared leg order (incoming first),
    /// read off *this* member's own compiled amplitude.
    ///
    /// A group's members share a matrix element but not necessarily a colour rep —
    /// a quark and an antiquark share `|M|²`, mass list, cut filter and colour-factor
    /// matrix — and the record layer needs the member's own reps to check the table
    /// it is about to write.
    pub(crate) colors: Vec<ColorRep>,
    /// This member's **own** per-flow `ICOLUP` tags, reordered into the group
    /// representative's flow indexing by [`flow_permutation`].
    ///
    /// Nothing downstream sees the permutation: the configuration draw, the
    /// `ICOLAMP` mask and the flow draw all happen in the representative's indexing,
    /// and labelling an event is a plain index into this table.
    pub flows: ColorFlowTags,
    /// `flow_permutation[f]` is the flow of this member's own colour basis that
    /// corresponds to flow `f` of the representative's. Kept for the tests and for
    /// failure messages; production reads [`Self::flows`], which has it applied.
    pub(crate) flow_permutation: Vec<usize>,
    /// Whether the card generated this subprocess in both beam orderings
    /// ([`DiagramSet::mirrored`]), so that the exchanged ordering carries
    /// luminosity. Only ever set for two different beam partons.
    pub(crate) mirrored: bool,
    /// [`Self::symmetry_factor`], counted once from [`Self::outgoing`] and
    /// [`Self::outgoing_polarizations`] when the subprocess is built: the
    /// luminosity reads it for every member at every point.
    symmetry_factor: f64,
}

impl Subprocess {
    /// The subprocess by its PDG codes, `PDG 2 -1 > -11 12 5 -5 21`.
    fn label(&self) -> String {
        let codes = |c: &[i32]| c.iter().map(i32::to_string).collect::<Vec<_>>().join(" ");
        format!("PDG {} > {}", codes(&self.incoming), codes(&self.outgoing))
    }

    /// Whether the exchanged beam ordering is part of this subprocess: the card
    /// generated it in both orderings, which requires the two beams to carry
    /// different partons. A card line written in one ordering (`u u~ > e+ e-`)
    /// has none, as in MadGraph, whose `MIRRORPROCS` flag is set by the same rule.
    pub fn has_mirror(&self) -> bool {
        self.mirrored
    }

    /// This subprocess's identical-particle symmetry factor `1/Π_s n_s!`, from its
    /// own outgoing flavours and their polarizations ([`identical_particle_factor`]):
    /// two legs of one particle count as identical only when they are polarized
    /// alike, as in MadGraph's `identical_particle_factor`.
    ///
    /// Read from the concrete assignment rather than from the group's
    /// representative, because the outgoing multiset is what the factor counts and
    /// nothing in the grouping rule holds it fixed across members.
    pub(crate) fn symmetry_factor(&self) -> f64 {
        self.symmetry_factor
    }

    /// The factor [`Self::symmetry_factor`] returns, for outgoing flavours and
    /// their polarizations in one leg order.
    fn count_symmetry_factor(outgoing: &[i32], polarizations: &[Option<Vec<i32>>]) -> f64 {
        let legs: Vec<_> = outgoing.iter().zip(polarizations).collect();
        identical_particle_factor(&legs)
    }
}

/// Which of a member's two beam orderings an event was assigned to.
///
/// The enumeration produces one ordering of each unordered initial state, so the
/// other is reached through the mirror identity rather than through a second
/// compiled subprocess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamOrdering {
    /// The enumerated ordering: beam 1 carries [`Subprocess::incoming`]`[0]`, and
    /// the shared matrix element is evaluated at the point as drawn.
    Direct,
    /// The exchanged ordering: beam 1 carries [`Subprocess::incoming`]`[1]`, and
    /// the event is the sampled one rotated by π about the x axis with its beams
    /// exchanged ([`exchange_into`]), at which the shared matrix element takes the
    /// value it takes at the point as drawn.
    Exchanged,
}

/// A set of subprocesses sharing one matrix element, one phase-space map and one
/// cut filter, differing only in the parton-distribution luminosity they carry.
pub struct FlavorGroup {
    representative: DiagramSet,
    /// Per member, parallel to `members`: its own diagrams. The members share one
    /// `|M|²` at the card's parameters, which is what grouped them; at other
    /// parameters each is its own process again.
    member_sets: Vec<DiagramSet>,
    /// Per member, parallel to `members`: the order its enumerated outgoing legs
    /// were put in ([`DiagramSet::with_final_order`]), the identity where they
    /// were left as enumerated.
    member_orders: Vec<Vec<usize>>,
    evaluator: AmplitudeEvaluator,
    legs: Vec<ExternalLeg>,
    cuts: Cuts,
    /// The representative's per-pairing amplitudes where `cuts` is
    /// pairing-weighted ([`crate::pairing`]), shared by every member as its
    /// `|M|²` is.
    pairings: Option<PairingSplit>,
    members: Vec<Subprocess>,
    /// Per member, parallel to `members`: where its beam partons sit in a
    /// flavour row.
    member_slots: Vec<BeamSlots>,
    spin_color_avg: f64,
    /// Every member's matrix element vanishes identically at the card
    /// ([`vanishes_at_card`]).
    vanishes: bool,
}

/// One member's luminosity addressing: the [`crate::pdf::flavor_slot`] of each
/// beam parton, resolved once at setup, and whether the member has a mirrored
/// ordering ([`Subprocess::has_mirror`]).
#[derive(Debug, Clone, Copy)]
struct BeamSlots {
    slots: [usize; 2],
    mirrored: bool,
}

/// The index of `ordering` in a `[direct, mirrored]` pair.
fn ordering_slot(ordering: BeamOrdering) -> usize {
    match ordering {
        BeamOrdering::Direct => 0,
        BeamOrdering::Exchanged => 1,
    }
}

/// One ordering's symmetry-weighted luminosity, `Σ_i S_i · L_i^o`, with each
/// member's term multiplied by its matched reweighting factor where there is one.
/// One group's calibration factor `Σ f / Σ p` over the calibration points'
/// `(term, prior)` pairs, with what it rests on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CalibrationFactor {
    ratio: f64,
    /// The ratio's relative standard error, from the scatter of `f − r p`
    /// about zero (the ratio estimator's first-order variance); infinite with
    /// fewer than two points or no prior.
    rel_error: f64,
    /// Points whose term was nonzero.
    nonzero: usize,
}

impl CalibrationFactor {
    fn of(pairs: &[(f64, f64)]) -> Self {
        let n = pairs.len();
        let terms: f64 = pairs.iter().map(|p| p.0).sum();
        let priors: f64 = pairs.iter().map(|p| p.1).sum();
        let nonzero = pairs.iter().filter(|p| p.0 != 0.0).count();
        if !(priors > 0.0) || !terms.is_finite() || n < 2 {
            return CalibrationFactor {
                ratio: 0.0,
                rel_error: f64::INFINITY,
                nonzero,
            };
        }
        let ratio = terms / priors;
        let residual: f64 = pairs.iter().map(|&(f, p)| (f - ratio * p).powi(2)).sum();
        let se = (residual / (n - 1) as f64).sqrt() * (n as f64).sqrt() / priors;
        CalibrationFactor {
            ratio,
            rel_error: if ratio > 0.0 {
                se / ratio
            } else {
                f64::INFINITY
            },
            nonzero,
        }
    }

    /// Whether the factor rests on enough nonzero terms to be used.
    fn trusted(&self) -> bool {
        self.nonzero >= GROUP_CALIBRATION_MIN_TERMS && self.ratio > 0.0
    }
}

/// How a card's group-draw calibration came out, over its groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CalibrationSummary {
    groups: usize,
    /// Groups whose factor is used.
    trusted: usize,
    /// Groups drawn by the defensive share alone: too few nonzero terms, or no
    /// positive ratio.
    defensive_only: usize,
    /// Of those, groups whose term was zero at every calibration point.
    never_nonzero: usize,
}

impl CalibrationSummary {
    fn of(factors: &[CalibrationFactor]) -> Self {
        let trusted = factors.iter().filter(|f| f.trusted()).count();
        CalibrationSummary {
            groups: factors.len(),
            trusted,
            defensive_only: factors.len() - trusted,
            never_nonzero: factors.iter().filter(|f| f.nonzero == 0).count(),
        }
    }
}

/// `n` empty `[direct, mirrored]` slots in `slots`, one per flavour group.
fn reset_slots<T>(slots: &mut Vec<[Option<T>; 2]>, n: usize) {
    slots.clear();
    slots.resize_with(n, || [None, None]);
}

/// The share of the group draw's probability spread evenly over the groups
/// the cuts accept, whatever their prior ([`ProtonIntegrand::group_proposal`]).
///
/// It is what makes the draw an unbiased estimator of the sum over groups: a
/// group whose prior is zero at a point where its term is not (its prior
/// clustering vetoed, say) is still drawn, with probability at least this over
/// the number of accepted groups. It also bounds a term's weight at that
/// count over this share times the term, which caps how far a poor prior can
/// widen the weight distribution.
const DEFENSIVE_GROUP_SHARE: f64 = 0.05;

/// The seed the group draw's calibration points are drawn from
/// ([`ProtonIntegrand::calibrate_group_draw`]).
const GROUP_CALIBRATION_SEED: u64 = 0x6E0_CA1B;

/// Cut-passing points the group draw's calibration factors are formed over.
const GROUP_CALIBRATION_POINTS: usize = 2_000;

/// Points the calibration draws at most looking for
/// [`GROUP_CALIBRATION_POINTS`] that pass the cuts.
const GROUP_CALIBRATION_DRAWS: usize = 200_000;

/// Calibration points with a nonzero term a group needs before its factor is
/// trusted. Below it the ratio rests on a handful of draws, and the group is
/// left to the draw's defensive share alone (a factor of zero) rather than to
/// a noisy number.
const GROUP_CALIBRATION_MIN_TERMS: usize = 20;

fn term_luminosity<F: Real>(
    g: &FlavorGroup,
    rows: &[FlavorRow<F>; 2],
    ordering: BeamOrdering,
    rewgt: Option<&[F]>,
) -> F {
    let slot = ordering_slot(ordering);
    let Some(factors) = rewgt else {
        return g.symmetry_weighted_luminosity_rows(&rows[0], &rows[1])[slot];
    };
    g.members().iter().zip(factors).enumerate().fold(
        F::neg_zero(),
        |sum, (i, (member, &factor))| {
            sum + cast::<F>(member.symmetry_factor())
                * g.member_luminosity_rows(i, &rows[0], &rows[1])[slot]
                * factor
        },
    )
}

/// An event's per-member reweighting factors for group `gi`, per ordering.
fn rewgt_of(event: &ProtonEvent, gi: usize) -> [Option<&[f64]>; 2] {
    match event.group_rewgt.get(gi) {
        Some([direct, mirrored]) => [direct.as_deref(), mirrored.as_deref()],
        None => [None, None],
    }
}

/// The two per-beam flavour rows one phase-space point reads: `x·f` at
/// `(x₁, μ²_F1)` and at `(x₂, μ²_F2)`, every flavour at once. Every subprocess
/// summed over the point reads these same two, whatever its beam flavours.
pub(crate) fn beam_rows(pdf: &PdfMember, x1: f64, x2: f64, mu_f: [f64; 2]) -> [FlavorRow; 2] {
    let mut rows = [[0.0; FLAVOR_SLOTS]; 2];
    pdf.xfx_all(x1, mu_f[0] * mu_f[0], &mut rows[0]);
    pdf.xfx_all(x2, mu_f[1] * mu_f[1], &mut rows[1]);
    rows
}

/// The exchanged beam ordering's event built from the sampled one, in physical
/// leg order: every leg rotated by π about the x axis, `(E, pₓ, p_y, p_z) ↦
/// (E, pₓ, −p_y, −p_z)`, and the two beams exchanged, so that `out[0]` is the
/// sampled second beam rotated onto `+z` and `out[1]` the sampled first beam
/// rotated onto `−z`. Physical leg `i` is the representative's leg
/// `order[i]` of [`FlavorGroup::event_legs`].
///
/// The rotation is proper, so every invariant of the sampled configuration —
/// its `|M|²`, each diagram's and each colour flow's squared amplitude, every
/// helicity — is the rotated event's. `momenta` is in any frame whose z axis is
/// the beam axis; `out` is overwritten and may be a reused buffer.
pub fn exchange_into<F: Real>(momenta: &[LorentzVector<F>], out: &mut Vec<LorentzVector<F>>) {
    let rotate = |p: &LorentzVector<F>| LorentzVector::new(p.e(), p.px(), -p.py(), -p.pz());
    out.clear();
    out.push(rotate(&momenta[1]));
    out.push(rotate(&momenta[0]));
    out.extend(momenta[2..].iter().map(rotate));
}

/// The scales of the exchanged ordering's event, from the ones the sampled
/// configuration was evaluated at: the same renormalisation scale and clustering,
/// with the two factorisation scales exchanged into physical beam order.
///
/// A factorisation scale belongs to a parton, not to a beam: MadEvent reads
/// `Q2FACT(1)` for the representative's first parton in either ordering, and
/// under `IMIRROR = 2` that parton rides beam 2.
pub(crate) fn exchanged_scales(scales: EventScales) -> EventScales {
    EventScales {
        mu_f: [scales.mu_f[1], scales.mu_f[0]],
        mu_f_record: [scales.mu_f_record[1], scales.mu_f_record[0]],
        ..scales
    }
}

impl FlavorGroup {
    /// Whether every member's matrix element vanishes identically at the card:
    /// each of its diagrams passes through a vertex whose every coupling
    /// evaluates to exactly zero.
    ///
    /// Such members agree with one another at every probe point (`0 = 0`)
    /// whatever their diagrams, so the group can join crossings of different
    /// topology — `g u > h+ d` with `u d~ > h+ g` — that share no clustering. The
    /// group carries no cross section and is never clustered
    /// ([`ProtonIntegrand`]), so no event is ever drawn from it.
    pub(crate) fn vanishes(&self) -> bool {
        self.vanishes
    }

    /// The compiled, helicity-pruned amplitude every member shares.
    pub fn evaluator(&self) -> &AmplitudeEvaluator {
        &self.evaluator
    }

    /// The representative subprocess's diagrams — the input the per-configuration
    /// phase-space channels are derived from.
    pub fn diagrams(&self) -> &[Diagram] {
        &self.representative.diagrams
    }

    /// Member `i`'s own diagrams, its legs in the positions of the
    /// representative's.
    pub fn member_diagram_set(&self, i: usize) -> &DiagramSet {
        &self.member_sets[i]
    }

    /// The representative subprocess's enumerated particle names.
    pub fn diagram_set(&self) -> &DiagramSet {
        &self.representative
    }

    /// Each member as an index into the enumeration `sets` it was derived from
    /// and the order its outgoing legs were put in, members in order (the
    /// representative first): the enumerated set which, reordered, is the
    /// member's diagram set, compared by [`diagram_set_digest`].
    ///
    /// # Errors
    ///
    /// Naming the member, where no set of `sets` reorders to it.
    pub fn member_origins(
        &self,
        sets: &[DiagramSet],
        model: &UFOModel,
    ) -> Result<Vec<crate::artifact::SetRef>, String> {
        self.member_sets
            .iter()
            .zip(&self.member_orders)
            .map(|(member, order)| {
                let want = diagram_set_digest(std::slice::from_ref(member));
                sets.iter()
                    .position(|set| {
                        set.particles_in == member.particles_in
                            && set.diagrams.len() == member.diagrams.len()
                            && set
                                .with_final_order(order, model)
                                .is_some_and(|r| diagram_set_digest(&[r]) == want)
                    })
                    .map(|set| crate::artifact::SetRef {
                        set,
                        final_order: order.clone(),
                    })
                    .ok_or_else(|| {
                        format!(
                            "no enumerated set reorders to the group member {}",
                            label(member)
                        )
                    })
            })
            .collect()
    }

    /// The cut filter every member compiles to.
    pub fn cuts(&self) -> &Cuts {
        &self.cuts
    }

    /// The per-pairing amplitudes of the pairing-weighted `cut_decays`
    /// exemption, `None` where the group's filter is not pairing-weighted.
    pub fn pairing_split(&self) -> Option<&PairingSplit> {
        self.pairings.as_ref()
    }

    /// Concrete flavour assignments summed into this group.
    pub fn members(&self) -> &[Subprocess] {
        &self.members
    }

    /// `1 / Π_a (n_spin · n_colour)` over the incoming legs.
    pub(crate) fn spin_color_average(&self) -> f64 {
        self.spin_color_avg
    }

    /// Outgoing pole masses in leg order — the phase-space map's targets.
    pub fn final_masses(&self) -> Vec<f64> {
        self.legs[self.n_in()..].iter().map(|l| l.mass).collect()
    }

    /// Number of incoming legs; two for every hadronic subprocess.
    pub(crate) fn n_in(&self) -> usize {
        self.evaluator.n_in()
    }

    /// Whether any member has a mirrored ordering ([`Subprocess::has_mirror`]),
    /// i.e. whether the mirrored ordering carries luminosity at all. A group of
    /// identical-parton initial states (`g g`), or of subprocesses the card wrote
    /// in one beam ordering only, has no mirror term to evaluate.
    pub fn has_mirror(&self) -> bool {
        self.members.iter().any(Subprocess::has_mirror)
    }

    /// Summed `x·f` luminosity of the group, as `[direct, mirror]`:
    ///
    /// ```text
    /// direct = Σ_members xf_a^(beam 1)(x₁, μ_F1) · xf_b^(beam 2)(x₂, μ_F2)
    /// mirror = Σ_members xf_a^(beam 2)(x₁, μ_F1) · xf_b^(beam 1)(x₂, μ_F2)   (mirrored members only)
    /// ```
    ///
    /// at the sampled fractions, with `a` and `b` the member's incoming partons in
    /// enumerated order. Both weight the matrix element at the sampled point,
    /// `|M(q)|²`: the mirror term is the event rotated by π about the x axis
    /// ([`exchange_into`]), where `a` rides beam 2 at `x₁` and `b` beam 1 at `x₂`,
    /// as MadEvent evaluates `IMIRROR = 2`. `mu_f` is per parton in the
    /// representative's leg order — `μ_F1` is `a`'s scale in both orderings, as
    /// MadEvent's `Q2FACT(1)` is — since `q2fact(1)` and `q2fact(2)` need not
    /// coincide. Both beams are protons, so a mirrored member contributes the same
    /// number to both sums.
    ///
    /// A member without a mirrored ordering ([`Subprocess::has_mirror`]) — its
    /// beams carry the same parton, or the card generated it in one ordering —
    /// contributes to `direct` only: counting it twice would double that
    /// subprocess's cross section.
    ///
    /// This reads the densities itself. Every group of a process evaluates them
    /// at the same two points, so a caller summing over groups reads the two
    /// beam rows once with [`beam_rows`] and takes
    /// [`luminosity_rows`](Self::luminosity_rows) instead.
    pub fn luminosity(&self, pdf: &PdfMember, x1: f64, x2: f64, mu_f: [f64; 2]) -> [f64; 2] {
        let [f1, f2] = beam_rows(pdf, x1, x2, mu_f);
        self.luminosity_rows(&f1, &f2)
    }

    /// [`luminosity`](Self::luminosity) off the two beam flavour rows directly.
    pub(crate) fn luminosity_rows(&self, f1: &FlavorRow, f2: &FlavorRow) -> [f64; 2] {
        let mut sums = [0.0; 2];
        for i in 0..self.members.len() {
            let m = self.member_luminosity_rows(i, f1, f2);
            sums[0] += m[0];
            sums[1] += m[1];
        }
        sums
    }

    /// [`symmetry_weighted_luminosity_rows`](Self::symmetry_weighted_luminosity_rows),
    /// reading the two beam rows itself.
    #[cfg(test)]
    pub(crate) fn symmetry_weighted_luminosity(
        &self,
        pdf: &PdfMember,
        x1: f64,
        x2: f64,
        mu_f: [f64; 2],
    ) -> [f64; 2] {
        let [f1, f2] = beam_rows(pdf, x1, x2, mu_f);
        self.symmetry_weighted_luminosity_rows(&f1, &f2)
    }

    /// [`luminosity_rows`](Self::luminosity_rows) with each member weighted by its
    /// own identical-particle symmetry factor — the combination the cross section
    /// takes.
    ///
    /// ```text
    /// Σ_members S_i · xf_a(x₁, μ_F1) · xf_b(x₂, μ_F2)
    /// ```
    ///
    /// The members share `|M|²`, so their `S_i` cannot be pulled out in front of the
    /// group unless they happen to agree: a group is a statement about the matrix
    /// element, not about the outgoing multiset.
    pub(crate) fn symmetry_weighted_luminosity_rows<F: Real>(
        &self,
        f1: &FlavorRow<F>,
        f2: &FlavorRow<F>,
    ) -> [F; 2] {
        let mut sums = [F::zero(); 2];
        for (i, member) in self.members.iter().enumerate() {
            let s = cast::<F>(member.symmetry_factor());
            let m = self.member_luminosity_rows(i, f1, f2);
            sums[0] = sums[0] + s * m[0];
            sums[1] = sums[1] + s * m[1];
        }
        sums
    }

    /// One member's `[direct, mirror]` luminosity — the share that decides which
    /// concrete flavour an accepted event of this group is labelled with — off the
    /// two flavour rows at the sampled `(x₁, μ_F1)` and `(x₂, μ_F2)`: two array
    /// reads, at slots resolved when the group was built.
    ///
    /// The mirror term reads `a` at `x₁` and `b` at `x₂` as the direct one does
    /// ([`luminosity`](Self::luminosity)); only the beams those densities belong
    /// to are exchanged, and at proton–proton beams that is the same row.
    pub(crate) fn member_luminosity_rows<F: Real>(
        &self,
        member: usize,
        f1: &FlavorRow<F>,
        f2: &FlavorRow<F>,
    ) -> [F; 2] {
        let m = self.member_slots[member];
        let [a, b] = m.slots;
        let direct = f1[a] * f2[b];
        let mirror = if m.mirrored { direct } else { F::zero() };
        [direct, mirror]
    }

    /// The members' matched reweighting factors under the exchanged ordering,
    /// from their direct ones: a mirrored member's is its direct factor, since
    /// the exchanged event clusters as the sampled one with every parton at its
    /// own fraction; a member without a mirrored ordering carries no luminosity
    /// there and takes `1`.
    pub(crate) fn mirrored_rewgts<F: Real>(&self, direct: &[F]) -> Vec<F> {
        direct
            .iter()
            .zip(&self.member_slots)
            .map(|(&f, m)| if m.mirrored { f } else { F::one() })
            .collect()
    }

    /// The external legs one member carries under one beam ordering, as an event
    /// record sees them: the PDG code of every leg in **physical** order (beam 1
    /// first), and the permutation `order[physical] = representative` that carries
    /// the shared amplitude's per-leg data onto those legs.
    ///
    /// Under [`BeamOrdering::Exchanged`] the two beams trade places. The exchanged
    /// event is the sampled configuration rotated by π about the x axis
    /// ([`exchange_into`]), which carries the representative's leg 0 onto the
    /// `−z` beam, so everything the representative says about its leg 0 — colour
    /// lines, helicity, mass — describes the event's *second* beam. The rotation
    /// is a proper one, so a helicity is carried across unchanged, and it keeps
    /// each outgoing leg in its place.
    pub fn event_legs(&self, member: usize, ordering: BeamOrdering) -> (Vec<i32>, Vec<usize>) {
        let m = &self.members[member];
        let mut order: Vec<usize> = (0..self.legs.len()).collect();
        let mut incoming = m.incoming;
        if ordering == BeamOrdering::Exchanged {
            order.swap(0, 1);
            incoming.swap(0, 1);
        }
        let pdg = incoming
            .iter()
            .chain(m.outgoing.iter())
            .copied()
            .collect::<Vec<i32>>();
        (pdg, order)
    }

    /// The colour reps one member carries under one beam ordering, in the same
    /// **physical** leg order [`event_legs`](Self::event_legs) reports its codes in.
    ///
    /// These are the member's own reps, not the group representative's; the two
    /// differ wherever a group joins subprocesses that conjugate some of their legs.
    /// `incoming` is positional, since the beams are the first two legs whichever
    /// parton is on them.
    pub fn event_leg_colors(&self, member: usize, ordering: BeamOrdering) -> Vec<LegColor> {
        let mut colors = self.members[member].colors.clone();
        if ordering == BeamOrdering::Exchanged {
            colors.swap(0, 1);
        }
        let n_in = self.n_in();
        colors
            .into_iter()
            .enumerate()
            .map(|(leg, rep)| LegColor {
                rep,
                incoming: leg < n_in,
            })
            .collect()
    }
}

/// The flavour decomposition of one hadronic process.
pub struct FlavorGroups {
    groups: Vec<FlavorGroup>,
}

impl FlavorGroups {
    pub fn groups(&self) -> &[FlavorGroup] {
        &self.groups
    }

    /// The process numbers (`@N`) of every subprocess, each once, in
    /// increasing order.
    pub fn process_ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .groups
            .iter()
            .flat_map(|g| g.members().iter().map(|m| m.process))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The pole masses of the two incoming legs in beam order, which every group
    /// shares ([`derive_flavor_groups`] refuses a decomposition where they differ).
    pub fn initial_masses(&self) -> [f64; 2] {
        let legs = &self.groups[0].legs;
        [legs[0].mass, legs[1].mass]
    }

    /// Total number of concrete subprocesses summed, over all groups — the count
    /// the enumeration produced.
    pub fn subprocess_count(&self) -> usize {
        self.groups.iter().map(|g| g.members.len()).sum()
    }
}

#[derive(Debug, Error)]
pub enum ProtonError {
    #[error(transparent)]
    Hadronic(#[from] HadronicError),
    #[error("cut compilation failed: {0}")]
    Cut(#[from] CutError),
    #[error(transparent)]
    OnShellVeto(#[from] OnShellVetoError),
    #[error("the enumeration produced no subprocess with diagrams")]
    NoSubprocess,
    #[error("subprocess {process} has {n_in} incoming legs; a beam decomposition needs 2")]
    NotTwoIncoming { process: String, n_in: usize },
    /// A subprocess whose incoming parton has no parton density: a hadron beam
    /// carries quarks, gluons and the photon only.
    #[error(
        "subprocess {process} has the incoming particle {particle} (PDG {pdg}) on a proton beam, \
         which carries no density for it; a lepton or other fixed-energy beam is lpp = 0"
    )]
    UntabulatedParton {
        process: String,
        particle: String,
        pdg: i32,
    },
    /// Every subprocess is a `2 → 1` whose run card's cuts reject every point it
    /// could reach: its single outgoing particle has zero transverse momentum,
    /// and a positive `pT` minimum on it rejects that
    /// ([`Cuts::rejects_zero_transverse_momentum`]). The decomposition contributes
    /// exactly nothing, as it does in MadGraph, and a caller summing
    /// multiplicities drops it ([`crate::multiplicity::multiplicity_groups`]).
    #[error(
        "subprocess {process} has a single outgoing particle with zero transverse momentum, \
         and the run card's pT minimum on it rejects every point, so it contributes nothing"
    )]
    OneBodyCutToZero { process: String },
    /// A `2 → 1` subprocess whose outgoing particle is massless. Its phase space
    /// `δ(ŝ − M²)` sits at `ŝ = 0`, where no parton density is defined.
    #[error(
        "subprocess {process} has a single massless outgoing particle, whose one-body phase \
         space δ(ŝ) sits at zero partonic energy, where no parton density is defined"
    )]
    MasslessOneBody { process: String },
    /// A `2 → 1` subprocess whose outgoing mass the beams cannot produce: at or
    /// above the collider energy, or at or below the incoming partons' threshold.
    #[error(
        "the single outgoing particle of {process} has mass {mass} GeV, which the partons of a \
         {sqrt_s} GeV collider cannot produce (its threshold is {threshold} GeV)"
    )]
    OneBodyOutOfReach {
        process: String,
        mass: f64,
        sqrt_s: f64,
        threshold: f64,
    },
    /// The decomposition was handed subprocesses whose incoming legs carry
    /// different pole masses. The incoming masses fix the partonic-frame beams,
    /// the flux and the threshold every group of one decomposition shares, so
    /// the subprocesses are split by incoming masses before they are decomposed
    /// ([`crate::multiplicity::split_by_external_masses`]).
    #[error(
        "subprocesses {a} and {b} have different incoming masses, so no single partonic frame \
         covers the sum; split them by incoming masses first"
    )]
    UnequalInitialMasses { a: String, b: String },
    /// The decomposition was handed subprocesses on two phase spaces: outgoing
    /// masses that differ slot by slot once the legs are paired by content. Every
    /// group of one decomposition is evaluated at every point its channels draw,
    /// so the subprocesses are split by outgoing masses before they are
    /// decomposed ([`crate::multiplicity::split_by_external_masses`]).
    #[error(
        "subprocesses {a} and {b} have different outgoing masses, so no single phase-space map \
         covers the sum; split them by outgoing masses first"
    )]
    UnequalFinalMasses { a: String, b: String },
    #[error(
        "{amps} bound amplitudes were supplied for {groups} flavour groups, in an order that must \
         match one for one"
    )]
    AmplitudeCount { amps: usize, groups: usize },
    #[error(
        "the bound amplitude at position {index} was not built from group {index}'s evaluator, so \
         the luminosity of one group would weight another's matrix element"
    )]
    AmplitudeMismatch { index: usize },
    /// No cut bounds `ŝ` from below — every outgoing leg is massless and no cut
    /// keeps the partonic energy away from zero — and the diagrams do not show
    /// the cross section to be finite down to `ŝ = 0` ([`low_shat`]). Refused
    /// before any point is drawn: the `τ` map needs a positive lower end, and a
    /// divergent cross section has no value at any.
    #[error(
        "subprocess {process} has no lower bound on ŝ: the outgoing {legs} massless and \
         uncut (no pT minimum, and no ŝ, invariant-mass or HT cut bounds the final state), and \
         {why}; {remedy}"
    )]
    ZeroTauFloor {
        process: String,
        legs: String,
        why: String,
        remedy: String,
    },
}

/// Partonic energies the grouping probe measures at, spread over two decades so
/// a coincidence at one energy cannot survive.
///
/// The rungs are scaled by the outgoing pole masses, with a floor for the
/// massless case, and every rung is pushed above the final state's own threshold
/// so a heavy final state is probed above it rather than at an energy RAMBO
/// cannot fill. Two rungs are there for a specific blind spot each:
///
/// * the lowest, a fifth of the base, because the integrator routinely visits
///   `ŝ` below the electroweak scale, and a pair of subprocesses agreeing over a
///   ladder that starts above it while differing below would be merged silently;
/// * `resonance`, the `s`-channel pole the model supplies, because nothing else
///   in the ladder is deliberately placed on one, and a propagator on its pole is
///   where two subprocesses' weak content separates most sharply.
///
/// Rungs that collide after the threshold clamp collapse to one, so a heavy final
/// state costs fewer points rather than repeating a point.
fn probe_energies(
    initial_masses: [f64; 2],
    final_masses: &[f64],
    resonance: Option<f64>,
) -> Vec<f64> {
    let threshold: f64 = final_masses
        .iter()
        .sum::<f64>()
        .max(initial_masses[0] + initial_masses[1]);
    let base = threshold.max(100.0);
    let floor = 1.2 * threshold;
    let mut rungs: Vec<f64> = [
        Some(0.2 * base),
        resonance,
        Some(3.0 * base),
        Some(5.0 * base),
        Some(13.0 * base),
    ]
    .into_iter()
    .flatten()
    .map(|e| e.max(floor))
    .collect();
    rungs.sort_by(f64::total_cmp);
    rungs.dedup_by(|a, b| (*a - *b).abs() <= 1e-9 * a.abs().max(b.abs()));
    rungs
}

/// Whether an outgoing momentum is one a configuration can carry weight at:
/// finite in every component, with positive energy. A massless leg drawn at
/// zero momentum fails it, and so does any momentum a singular boost left
/// non-finite.
fn physical_outgoing<F: Real>(p: &LorentzVector<F>) -> F::Mask {
    [p.px(), p.py(), p.pz()]
        .iter()
        .fold(p.e().gt_mask(F::zero()) & p.e().finite_mask(), |ok, c| {
            ok & c.finite_mask()
        })
}

/// A filter's `[direct, mirrored]` pairing words as cut indicators: an ordering
/// passes where some pairing's filter, or the filter itself, accepts its event.
fn cut_indicators<F: Real>(words: [F::Bits<u64>; 2]) -> [F::Mask; 2] {
    words.map(|w| !w.eq_zero())
}

/// `[direct, mirrored]` luminosities with each ordering zeroed where its event is
/// cut.
fn cut_ordering_luminosities<F: Real>(passes: [F::Mask; 2], lumi: [F; 2]) -> [F; 2] {
    [0, 1].map(|o| F::select(passes[o], lumi[o], F::zero()))
}

/// One group's `avg · (L^direct w^direct + L^mirror w^mirror) · |M|²` from its
/// cut luminosities `lumi`, its pairing weights (`None`: both 1) and its squared
/// matrix element. `m2` is not evaluated where every point's luminosity is zero,
/// and a point with zero luminosity is zero whatever `m2` reads.
fn group_term_value<F: Real>(
    avg: f64,
    [direct, mirrored]: [F; 2],
    weights: Option<[F; 2]>,
    m2: impl FnOnce() -> F,
) -> F {
    let luminosity = match weights {
        Some([w_direct, w_mirrored]) => direct * w_direct + mirrored * w_mirrored,
        None => direct + mirrored,
    };
    let dead = luminosity.eq_mask(F::zero());
    if dead.all() {
        return F::zero();
    }
    F::select(dead, F::zero(), cast::<F>(avg) * (luminosity * m2()))
}

/// The two incoming partons in the partonic centre of mass at `sqrt_shat`, beam 1
/// along `+z`, each on its own mass shell: MadEvent's
/// `mom2cx(√ŝ, m₁, m₂, 1, 0, p₁, p₂)` (`genps.f`), with
/// `E₁ = (ŝ + m₁² − m₂²)/(2√ŝ)` and `|p| = λ^{1/2}(ŝ, m₁², m₂²)/(2√ŝ)`.
///
/// Two massless partons come out as `(√ŝ/2)(1, 0, 0, ±1)`, the value the massive
/// formula rounds to, written directly so the light-cone case is exact.
pub(crate) fn partonic_beams<F: Real>(sqrt_shat: F, masses: [f64; 2]) -> [LorentzVector<F>; 2] {
    if masses == [0.0, 0.0] {
        let e = sqrt_shat / (F::one() + F::one());
        let z = F::zero();
        return [
            LorentzVector::new(e, z, z, e),
            LorentzVector::new(e, z, z, -e),
        ];
    }
    beams::beam_momenta(sqrt_shat, cast(masses[0]), cast(masses[1]))
}

/// The lab velocity of the partonic system at fractions `x₁`, `x₂` of beams
/// whose energy ratio is `r = E₂/E₁`: `tanh` of MadGraph's
/// `cm_rap = ½ ln(x₁E₁/(x₂E₂))`, written so equal beams (`r = 1` exactly)
/// reduce to `(x₁ − x₂)/(x₁ + x₂)` bit for bit.
fn lab_beta<F: Real>(x1: F, x2: F, r: F) -> F {
    (x1 - r * x2) / (x1 + r * x2)
}

/// The lab-frame event at fractions `x` of beams of energies `energies`, from
/// its partonic-CM beams and outgoing legs, appended to `lab`: massless beams
/// are exactly `xᵢPᵢ`, and everything else is boosted at [`lab_beta`].
fn lab_frame_into<F: Real>(
    x: [F; 2],
    energies: [f64; 2],
    massless_beams: bool,
    cm_beams: &[LorentzVector<F>],
    outgoing: &[LorentzVector<F>],
    lab: &mut Vec<LorentzVector<F>>,
) {
    let [e1, e2] = energies.map(cast::<F>);
    let beta = lab_beta(x[0], x[1], e2 / e1);
    let z = F::zero();
    if massless_beams {
        lab.push(LorentzVector::new(x[0] * e1, z, z, x[0] * e1));
        lab.push(LorentzVector::new(x[1] * e2, z, z, -x[1] * e2));
    } else {
        lab.extend(cm_beams.iter().map(|p| boost_z(*p, beta)));
    }
    lab.extend(outgoing.iter().map(|p| boost_z(*p, beta)));
}

/// The exchanged ordering's event ([`exchange_into`]) in the frame the cuts
/// read, from the fractions `x` and the partonic-CM momenta `cm`, into `out`:
/// the partonic configuration rotated with its beams exchanged, boosted at
/// [`lab_beta`] for beam 1 carrying `x₂` and beam 2 carrying `x₁`. Massless
/// beams are then exactly `x₂P₁` and `x₁P₂`.
fn exchanged_lab_frame_into<F: Real>(
    x: [F; 2],
    energies: [f64; 2],
    massless_beams: bool,
    cm: &[LorentzVector<F>],
    out: &mut Vec<LorentzVector<F>>,
) {
    let [e1, e2] = energies.map(cast::<F>);
    let beta = lab_beta(x[1], x[0], e2 / e1);
    exchange_into(cm, out);
    for p in out.iter_mut() {
        *p = boost_z(*p, beta);
    }
    if massless_beams {
        let z = F::zero();
        out[0] = LorentzVector::new(x[1] * e1, z, z, x[1] * e1);
        out[1] = LorentzVector::new(x[0] * e2, z, z, -x[0] * e2);
    }
}

/// Partonic-CM probe points: the beams along ±z on their own mass shells
/// ([`partonic_beams`]) and a flat RAMBO draw over the outgoing legs, at each of
/// [`probe_energies`].
fn probe_momenta(
    initial_masses: [f64; 2],
    final_masses: &[f64],
    resonance: Option<f64>,
    seed: u64,
) -> Vec<Vec<V>> {
    // A single outgoing particle is on its mass shell at one partonic energy
    // only, `√ŝ = M`, and carries the whole collision momentum there: that one
    // configuration is every point the integrand can reach. Above the incoming
    // threshold it is a point the integrand evaluates; below it no subprocess
    // contributes and the integrand refuses the decomposition.
    if let [mass] = final_masses {
        let sqrt_shat = mass.max(1.2 * (initial_masses[0] + initial_masses[1]));
        let mut momenta = partonic_beams(sqrt_shat, initial_masses).to_vec();
        momenta.push(V::new(sqrt_shat, 0.0, 0.0, 0.0));
        return vec![momenta];
    }
    let mut points = Vec::new();
    for (i, sqrt_s) in probe_energies(initial_masses, final_masses, resonance)
        .into_iter()
        .enumerate()
    {
        let rambo = RamboChannel::<f64>::new(sqrt_s, final_masses.to_vec());
        let mut stream = SubStream::from_stream(seed, i as u64);
        for _ in 0..PROBE_POINTS_PER_ENERGY {
            let u = stream.uniforms::<f64>(rambo.ndim());
            let drawn = rambo.sample(&u);
            let mut momenta = partonic_beams(sqrt_s, initial_masses).to_vec();
            momenta.extend(drawn.momenta.iter().cloned());
            points.push(momenta);
        }
    }
    points
}

/// The `s`-channel pole the probe ladder places a rung on: the model's `Z` mass,
/// or nothing if the model has no `Z` or leaves it massless.
fn s_channel_resonance(model: &UFOModel, evaluated: &EvaluatedModel) -> Option<f64> {
    let mass = evaluated.mass(model.particle_id("Z")?);
    (mass > 0.0).then_some(mass)
}

/// Whether every diagram of `set` passes through a vertex whose every coupling
/// is exactly zero at the evaluated card, so that its matrix element vanishes
/// at every phase-space point. This is read off the couplings, not off sampled
/// values: a matrix element that is zero only through a cancellation between
/// diagrams is not counted.
pub(crate) fn vanishes_at_card(
    set: &DiagramSet,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> bool {
    !set.diagrams.is_empty()
        && set.diagrams.iter().all(|diagram| {
            diagram.vertices.iter().any(|vertex| {
                let couplings = model.bound_coupling_ids(vertex.interaction);
                !couplings.is_empty()
                    && couplings.into_iter().all(|coupling| {
                        let value = evaluated.coupling(coupling);
                        value.re == 0.0 && value.im == 0.0
                    })
            })
        })
}

/// Worst relative disagreement between two probe traces.
fn worst_rel(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs() / x.abs().max(y.abs()).max(f64::MIN_POSITIVE))
        .fold(0.0f64, f64::max)
}

/// `u u~ > e+ e- g`-style label for an enumerated subprocess.
fn label(set: &DiagramSet) -> String {
    set.label()
}

/// Where the survey left the channel selection weights: the spread of `αⱼ` and the
/// channels carrying the most variance, which between them say whether the mixture
/// concentrated on a few channels or stayed broad.
fn report_alpha_spread(variance_shares: &[f64], alphas: &[f64]) {
    if !tracing::enabled!(tracing::Level::DEBUG) || alphas.is_empty() {
        return;
    }
    let lo = alphas.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = alphas.iter().copied().fold(0.0, f64::max);
    let mut ranked: Vec<(usize, f64)> = variance_shares.iter().copied().enumerate().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top: Vec<String> = ranked
        .iter()
        .take(3)
        .map(|(j, w)| format!("{j}: {w:.3e}"))
        .collect();
    tracing::debug!(
        "alphas span {lo:.3e}..{hi:.3e}; largest variance shares {}",
        top.join(", ")
    );
}

/// What the map rule reads off the channels [`ProtonIntegrand`] builds for
/// `groups` at collider energy `sqrt_s_had`: every group's channel diagrams, under
/// the bounds every group's cuts share ([`UnionBounds`]), as the channels are
/// built.
pub fn process_shape(
    groups: &FlavorGroups,
    model: &EvaluatedModel,
    sqrt_s_had: f64,
) -> ProcessShape {
    let (filters, group_filter) = distinct_filters(groups);
    let bounds = UnionBounds(&filters);
    // A refused decomposition is refused where its integrand is built.
    let range = shat_draw(groups, &filters, &group_filter, model, sqrt_s_had)
        .unwrap_or_else(|_| ShatDraw::of_cuts(&bounds, sqrt_s_had * sqrt_s_had));
    ProcessShape::over(
        groups
            .groups()
            .iter()
            .flat_map(|g| channel_diagrams(g.diagrams(), model)),
        model,
        sqrt_s_had,
        &bounds,
        range,
    )
}

/// Whether `ŝ` runs down to zero in `groups` where no cut stops it: two outgoing
/// particles or more, which a `τ` is drawn for, on massless incoming partons. Massive
/// outgoing particles are a floor of the filter's own.
fn reaches_zero_shat(groups: &FlavorGroups) -> bool {
    groups.groups()[0].final_masses().len() > 1 && groups.initial_masses() == [0.0; 2]
}

/// Whether some flavour group of `groups` has no lower bound on `ŝ`, neither
/// from its cuts nor from its particles' masses.
pub(crate) fn lacks_shat_floor(groups: &FlavorGroups) -> bool {
    reaches_zero_shat(groups) && groups.groups().iter().any(|g| !(g.cuts().shat_min() > 0.0))
}

/// The `τ` range of `groups`, before the incoming partons' masses raise its
/// floor: what the cuts bound, and where they leave `τ` reaching zero on a
/// massless initial state, the floor the diagrams allow
/// ([`low_shat::shat_floor`]).
fn shat_draw(
    groups: &FlavorGroups,
    filters: &[&Cuts],
    group_filter: &[usize],
    model: &EvaluatedModel,
    sqrt_s_had: f64,
) -> Result<ShatDraw, ProtonError> {
    let s = sqrt_s_had * sqrt_s_had;
    let cut = ShatDraw::of_cuts(&UnionBounds(filters), s);
    if cut.tau_min > 0.0 || !reaches_zero_shat(groups) {
        return Ok(cut);
    }
    let (floor, open) = low_shat::shat_floor(groups, filters, group_filter, model, sqrt_s_had)?;
    let tau_min = floor / s;
    Ok(ShatDraw {
        tau_min,
        tau_max: cut.tau_max.max(tau_min),
        open,
    })
}

/// The distinct cut filters of `groups`, in order of first appearance, and per
/// group the index of its own filter among them. Groups of one filter share its
/// evaluation at every point; most cards have one filter for all of them.
fn distinct_filters(groups: &FlavorGroups) -> (Vec<&Cuts>, Vec<usize>) {
    let mut filters: Vec<&Cuts> = Vec::new();
    let group_filter = groups
        .groups()
        .iter()
        .map(|g| match filters.iter().position(|&c| c == g.cuts()) {
            Some(k) => k,
            None => {
                filters.push(g.cuts());
                filters.len() - 1
            }
        })
        .collect();
    (filters, group_filter)
}

/// Refuse a subprocess with an incoming particle no parton density describes,
/// before anything is compiled.
fn refuse_untabulated_partons(sets: &[DiagramSet], model: &UFOModel) -> Result<(), ProtonError> {
    for set in sets {
        for name in &set.particles_in {
            let id = model
                .particle_id(name)
                .expect("an enumerated leg is a model particle");
            let pdg = model.particle(id).pdg_code;
            let slot = i32::try_from(pdg).ok().and_then(flavor_slot);
            if slot.is_none() {
                return Err(ProtonError::UntabulatedParton {
                    process: label(set),
                    particle: name.clone(),
                    pdg: i32::try_from(pdg).unwrap_or(i32::MAX),
                });
            }
        }
    }
    Ok(())
}

/// Partition a hadronic enumeration into flavour groups.
///
/// `sets` are the `DiagramSet`s of one proc card (empty ones ignored), `card` the
/// run card whose cuts every member must compile to alike. See the module
/// documentation for the rule and for what it refuses.
pub fn derive_flavor_groups(
    sets: Vec<DiagramSet>,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    card: &RunCard,
) -> Result<FlavorGroups, ProtonError> {
    derive_flavor_groups_with(
        sets.into_iter().map(|s| (s, None)).collect(),
        &OnShellLists::default(),
        model,
        evaluated,
        card,
    )
}

/// [`derive_flavor_groups`], each set paired with its evaluator where the caller
/// compiled one already: what [`compile_class`](crate::hadronic::compile_class) builds from that set under
/// `evaluated`. A set whose outgoing legs the decomposition reorders is
/// compiled again in its new order; every other one is compiled only where it
/// comes without an evaluator, the missing ones across the rayon pool.
///
/// Subprocesses on which the `$` lists of their process lines mark different
/// propagators go into groups of their own.
pub(crate) fn derive_flavor_groups_with(
    sets: Vec<(DiagramSet, Option<AmplitudeEvaluator>)>,
    forbidden: &OnShellLists,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    card: &RunCard,
) -> Result<FlavorGroups, ProtonError> {
    let (sets, mut precompiled): (Vec<DiagramSet>, Vec<Option<AmplitudeEvaluator>>) = sets
        .into_iter()
        .filter(|(s, _)| !s.diagrams.is_empty())
        .unzip();
    if sets.is_empty() {
        return Err(ProtonError::NoSubprocess);
    }
    refuse_untabulated_partons(&sets, model)?;

    let (sets, final_orders): (Vec<DiagramSet>, Vec<Vec<usize>>) =
        content_ordered(sets, model, evaluated, card)?
            .into_iter()
            .unzip();
    for (evaluator, order) in precompiled.iter_mut().zip(&final_orders) {
        if order.iter().enumerate().any(|(i, &j)| i != j) {
            *evaluator = None;
        }
    }
    let labels: Vec<String> = sets.iter().map(label).collect();
    let processes: Vec<u32> = sets
        .iter()
        .map(|s| s.diagrams[0].provenance.process)
        .collect();

    let evaluators = complete_compiles(&sets, precompiled, model, evaluated);
    let mut compiled = Vec::with_capacity(sets.len());
    let mut one_body: Option<(String, bool)> = None;
    let mut massless_one_body: Option<String> = None;
    // The compiles ran on the pool; their progress is reported here, in set
    // order on this thread, so it carries this thread's group and rises.
    for ((set, process), evaluator) in sets.iter().zip(&labels).zip(evaluators) {
        progress::step(
            progress::stage::COMPILE,
            compiled.len() as u64,
            Some(sets.len() as u64),
        );
        let evaluator = evaluator?;
        if evaluator.n_in() != 2 {
            return Err(ProtonError::NotTwoIncoming {
                process: process.clone(),
                n_in: evaluator.n_in(),
            });
        }
        let legs = process_external_legs(&evaluator, model, evaluated);
        let cuts =
            Cuts::compile_with(card, &legs, &ForcedResonances::of(&set.diagrams, evaluated))?;
        if legs.len() < 4 {
            let cut_to_zero = cuts.rejects_zero_transverse_momentum();
            one_body = Some(match one_body {
                Some((first, all)) => (first, all && cut_to_zero),
                None => (process.clone(), cut_to_zero),
            });
            if !(legs[2].mass > 0.0) {
                massless_one_body.get_or_insert(process.clone());
            }
        }
        compiled.push((evaluator, legs, cuts));
    }
    // Every subprocess is read first, so `cut_to_zero` holds of all of them and
    // not only of the first.
    if let Some((process, true)) = one_body {
        return Err(ProtonError::OneBodyCutToZero { process });
    }
    if let Some(process) = massless_one_body {
        return Err(ProtonError::MasslessOneBody { process });
    }
    refuse_polarized_frame(card, compiled.iter().map(|(e, ..)| e), model)?;
    progress::step(
        progress::stage::COMPILE,
        compiled.len() as u64,
        Some(sets.len() as u64),
    );

    let initial_masses = [compiled[0].1[0].mass, compiled[0].1[1].mass];
    let final_masses: Vec<f64> = compiled[0].1[2..].iter().map(|l| l.mass).collect();
    for (i, (_, legs, _)) in compiled.iter().enumerate().skip(1) {
        if [legs[0].mass, legs[1].mass] != initial_masses {
            return Err(ProtonError::UnequalInitialMasses {
                a: labels[0].clone(),
                b: labels[i].clone(),
            });
        }
        let masses: Vec<f64> = legs[2..].iter().map(|l| l.mass).collect();
        if masses != final_masses {
            return Err(ProtonError::UnequalFinalMasses {
                a: labels[0].clone(),
                b: labels[i].clone(),
            });
        }
    }

    let points = probe_momenta(
        initial_masses,
        &final_masses,
        s_channel_resonance(model, evaluated),
        PROBE_SEED,
    );
    let traces: Vec<Vec<f64>> = compiled
        .par_iter()
        .map(|(evaluator, ..)| {
            let bound = BoundAmplitude::<f64>::bind(evaluator, evaluated);
            let mut scratch = bound.scratch_space();
            points
                .iter()
                .map(|k| bound.eval_m2(k, &mut scratch))
                .collect()
        })
        .collect();

    let markings = sets
        .iter()
        .map(|set| set_marking(set, forbidden, model))
        .collect::<Result<Vec<_>, _>>()?;

    // Members of a group share the representative's initial-state average and
    // its per-leg helicity sums, so a polarized subprocess only ever joins one
    // polarized the same way, whatever its probe trace. They also share its
    // colour bookkeeping (see `colour_pairing`) and its cut filter, so a
    // subprocess whose basis cannot be paired with a group's, or whose cuts
    // differ from it, starts a group of its own: it is compiled already, and a
    // separate group costs one more evaluation per point, not a refusal. Each
    // entry carries the member's flow permutation into its head's indexing.
    let mut partition: Vec<Vec<(usize, Vec<usize>)>> = Vec::new();
    for i in 0..compiled.len() {
        let joined = partition.iter_mut().find_map(|g| {
            let head = g[0].0;
            if compiled[head].0.polarizations() != compiled[i].0.polarizations()
                || worst_rel(&traces[head], &traces[i]) >= GROUP_REL_TOL
            {
                return None;
            }
            if compiled[head].2 != compiled[i].2 {
                tracing::debug!(
                    "{} shares the matrix element of {} but not its cut filter; grouped \
                     separately",
                    labels[i],
                    labels[head]
                );
                return None;
            }
            if markings[head] != markings[i] {
                tracing::debug!(
                    "{} shares the matrix element of {} but not the propagators its '$' \
                     restriction marks; grouped separately",
                    labels[i],
                    labels[head]
                );
                return None;
            }
            match colour_pairing(&compiled[head].0, &compiled[i].0) {
                Ok(pi) => Some((g, pi)),
                Err(reason) => {
                    tracing::debug!(
                        "{} shares the matrix element of {} but not its colour bookkeeping \
                         ({reason}); grouped separately",
                        labels[i],
                        labels[head]
                    );
                    None
                }
            }
        });
        match joined {
            Some((group, pi)) => group.push((i, pi)),
            None => partition.push(vec![(i, (0..compiled[i].0.n_flows()).collect())]),
        }
    }

    let vanishing: Vec<bool> = sets
        .iter()
        .map(|set| vanishes_at_card(set, model, evaluated))
        .collect();
    let mut sets: Vec<Option<DiagramSet>> = sets.into_iter().map(Some).collect();
    let mut compiled: Vec<Option<_>> = compiled.into_iter().map(Some).collect();
    let mut groups = Vec::with_capacity(partition.len());
    for entries in &partition {
        let head = entries[0].0;
        debug_assert!(
            entries[1..]
                .iter()
                .all(|&(i, _)| compiled[i].as_ref().map(|c| &c.2)
                    == compiled[head].as_ref().map(|c| &c.2)),
            "a member joined a group whose cut filter it does not share"
        );
        let indices: Vec<usize> = entries.iter().map(|&(i, _)| i).collect();
        // The representative's entry carries the identity: its table *is* the one
        // an event was drawn from, so there is no correspondence to establish and
        // the fingerprint was not consulted for it. Every other member's
        // permutation is the pairing it joined the group on.
        let members: Vec<Subprocess> = entries
            .iter()
            .map(|(i, flow_permutation)| {
                let i = *i;
                let (evaluator, legs, _) = compiled[i].as_ref().expect("member unclaimed");
                // The member's own table, put into the representative's flow
                // indexing once, so no consumer downstream has to know about the
                // permutation.
                let flows = evaluator
                    .color_flow_tags()
                    .reindexed(flow_permutation)
                    .expect("flow_permutation is a permutation of this basis");
                debug_assert!(
                    !sets[i].as_ref().expect("member unclaimed").mirrored
                        || legs[0].pdg != legs[1].pdg,
                    "a mirrored subprocess has two different beam partons"
                );
                let outgoing: Vec<i32> = legs[2..].iter().map(|l| l.pdg).collect();
                let outgoing_polarizations = evaluator.polarizations()[2..].to_vec();
                let member = sets[i].as_ref().expect("member unclaimed");
                Subprocess {
                    mirrored: member.mirrored,
                    process: processes[i],
                    incoming: [legs[0].pdg, legs[1].pdg],
                    // MadGraph's single pairing carries its own factor, counted on
                    // the member's own decays.
                    symmetry_factor: member.madgraph_symmetry.unwrap_or_else(|| {
                        Subprocess::count_symmetry_factor(&outgoing, &outgoing_polarizations)
                    }),
                    outgoing,
                    outgoing_polarizations,
                    colors: evaluator.external_colors().iter().map(|l| l.rep).collect(),
                    flows,
                    flow_permutation: flow_permutation.clone(),
                }
            })
            .collect();
        let member_sets = indices
            .iter()
            .map(|&i| sets[i].clone().expect("member unclaimed"))
            .collect();
        let member_orders = indices.iter().map(|&i| final_orders[i].clone()).collect();
        let vanishes = indices.iter().all(|&i| vanishing[i]);
        if vanishes {
            tracing::debug!(
                "vanishing at the card: {}",
                indices
                    .iter()
                    .map(|&i| labels[i].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        debug_assert!(
            !vanishes || traces[head].iter().all(|&t| t == 0.0),
            "a group whose couplings vanish at the card has a non-zero probe trace"
        );
        let (evaluator, legs, cuts) = compiled[head].take().expect("group head unclaimed");
        let representative = sets[head].take().expect("group head unclaimed");
        let pairings = PairingSplit::new(&representative, &cuts, model, evaluated)?;
        let spin_color_avg = initial_spin_color_average(&evaluator, model, evaluated);
        let member_slots = members
            .iter()
            .map(|m| {
                let [a, b] = m.incoming;
                let slot = |pdg: i32| {
                    flavor_slot(pdg).expect("refuse_untabulated_partons admitted every beam parton")
                };
                BeamSlots {
                    slots: [slot(a), slot(b)],
                    mirrored: m.has_mirror(),
                }
            })
            .collect();
        groups.push(FlavorGroup {
            representative,
            member_sets,
            member_orders,
            evaluator,
            legs,
            cuts,
            pairings,
            members,
            member_slots,
            spin_color_avg,
            vanishes,
        });
    }

    let vanishing_groups: Vec<&FlavorGroup> = groups.iter().filter(|g| g.vanishes).collect();
    if !vanishing_groups.is_empty() {
        tracing::info!(
            "{} of {} flavour groups ({} subprocesses) have a matrix element that vanishes at \
             the card; they carry no cross section and are not clustered",
            vanishing_groups.len(),
            groups.len(),
            vanishing_groups
                .iter()
                .map(|g| g.members.len())
                .sum::<usize>()
        );
    }
    Ok(FlavorGroups { groups })
}

/// Put every subprocess's outgoing legs in the first one's order of mass and cut
/// class, where its own order differs and its content allows it.
///
/// Process lines of one card are summed into one phase-space map and one cut
/// filter, and both are laid out by outgoing leg: the map's masses and the cut
/// classes (`j`, `b`, `l`, `a`) per slot. Two lines that list the same kinds of
/// particle in different orders (`p p > w+ j` and `add process p p > j w-`)
/// describe final states that agree once the legs are paired by content, which
/// is how MadGraph, integrating each process on its own, sees them. Each outgoing
/// slot of the first subprocess takes the first leg of the other with the same
/// mass and class, so legs already in order stay where they are; a subprocess
/// whose content does not match is left as enumerated, for the checks below to
/// refuse.
fn content_ordered(
    sets: Vec<DiagramSet>,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    card: &RunCard,
) -> Result<Vec<(DiagramSet, Vec<usize>)>, ProtonError> {
    let Some(first) = sets.first() else {
        return Ok(Vec::new());
    };
    let reference = final_keys(first, model, evaluated, card.maxjetflavor);
    sets.into_iter()
        .map(|set| {
            let own = final_keys(&set, model, evaluated, card.maxjetflavor);
            match content_order(&reference, &own) {
                Some(order) if order.iter().enumerate().any(|(i, &j)| i != j) => {
                    let reordered = set
                        .with_final_order(&order, model)
                        .expect("a matching of every slot is a permutation");
                    Ok((reordered, order))
                }
                _ => {
                    let identity: Vec<usize> = (0..set.particles_out.len()).collect();
                    Ok((set, identity))
                }
            }
        })
        .collect()
}

/// One outgoing leg's pole mass, as its bit pattern, and cut class: the content
/// [`content_ordered`] pairs legs by. A name the model does not know keys as NaN
/// with no class.
type FinalKey = (u64, Option<char>);

fn final_keys(
    set: &DiagramSet,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    maxjetflavor: i64,
) -> Vec<FinalKey> {
    set.particles_out
        .iter()
        .map(|name| match model.particle_id(name) {
            Some(id) => (
                evaluated.mass(id).to_bits(),
                cut_class(model.particle(id).pdg_code as i32, maxjetflavor),
            ),
            None => (f64::NAN.to_bits(), None),
        })
        .collect()
}

/// The slot order that pairs `own`'s legs with `reference`'s by content: slot
/// `i` takes the first unused leg of `own` with `reference[i]`'s key. The
/// identity when the two already agree slot by slot, and `None` when the
/// contents differ.
fn content_order(reference: &[FinalKey], own: &[FinalKey]) -> Option<Vec<usize>> {
    if own.len() != reference.len() {
        return None;
    }
    if own == reference {
        return Some((0..own.len()).collect());
    }
    let mut used = vec![false; own.len()];
    let mut order = Vec::with_capacity(own.len());
    for key in reference {
        let j = (0..own.len()).find(|&j| !used[j] && own[j] == *key)?;
        used[j] = true;
        order.push(j);
    }
    Some(order)
}

/// The outgoing pole masses, as bit patterns, that `set` presents in a
/// decomposition whose first subprocess is `reference`: its own in leg order,
/// after [`content_ordered`] pairs its legs with the reference's.
///
/// [`derive_flavor_groups`] refuses ([`ProtonError::UnequalFinalMasses`]) a
/// subprocess whose masses here differ from the reference's own
/// (`final_masses_against(reference, reference, ..)`), so subprocesses split
/// by this key ([`crate::multiplicity::split_by_external_masses`]) are never
/// refused for their outgoing masses.
pub(crate) fn final_masses_against(
    reference: &DiagramSet,
    set: &DiagramSet,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    card: &RunCard,
) -> Vec<u64> {
    let reference = final_keys(reference, model, evaluated, card.maxjetflavor);
    let own = final_keys(set, model, evaluated, card.maxjetflavor);
    match content_order(&reference, &own) {
        Some(order) => order.iter().map(|&j| own[j].0).collect(),
        None => own.iter().map(|k| k.0).collect(),
    }
}

/// Whether `member` can share `representative`'s colour bookkeeping, and if so the
/// permutation that reindexes its flows into the representative's
/// ([`flow_permutation`]).
///
/// An event's flow is drawn in the representative's indexing, off the
/// representative's `JAMP2`, and each member's own table is reindexed into it. That
/// needs a bijection between the two bases under which they are the same colour
/// algebra: flow `f` of the representative and flow `π(f)` of the member built from
/// the same contributions, and `CF_rep[i][j] = CF_member[π(i)][π(j)]` exactly.
/// `|M|²` on its own implies neither: it is a sum over the basis and would not move
/// if two members' bases differed by a relabelling.
///
/// `π` comes from the fingerprints alone, and the colour-factor matrix only confirms
/// it. A permutation found by matching the matrices would not be unique: the CF
/// matrix of `u u > g g u u` has sixteen automorphisms, and all but one of them would
/// pass this check while labelling the member's events with the wrong flows. The
/// matrices are compared under `π` and never in their own orders, because two bases
/// holding the same flows sort them differently: a charge-conjugate pair's matrices
/// disagree entry by entry until they are reindexed.
fn colour_pairing(
    representative: &AmplitudeEvaluator,
    member: &AmplitudeEvaluator,
) -> Result<Vec<usize>, String> {
    if member.n_flows() != representative.n_flows() {
        return Err(format!(
            "{} flows against {}",
            representative.n_flows(),
            member.n_flows()
        ));
    }
    let pi = flow_permutation(representative, member)?;
    let n = pi.len();
    let (ours, theirs) = (representative.cf_matrix(), member.cf_matrix());
    for i in 0..n {
        for j in 0..n {
            if ours[i * n + j] != theirs[pi[i] * n + pi[j]] {
                return Err(format!(
                    "the colour-factor matrices differ under the flow pairing, at flows {} \
                     and {} of the representative",
                    i + 1,
                    j + 1
                ));
            }
        }
    }
    Ok(pi)
}

/// Pair up two subprocesses' colour flows: `π[f]` is the flow of `member`'s basis
/// built from the same contributions as flow `f` of `representative`'s.
///
/// Two subprocesses that share a matrix element carry the same set of colour
/// structures, but their bases are sorted by key and the keys differ, so the same
/// flow generally sits at a different index in each. Matching is on the structural
/// fingerprint — which diagram, through which colour-index chain, lands on the flow
/// at which power of `Nc` and with what rational magnitude — rather than on numbers
/// that agree at a probe point, because that is a statement about the colour algebra
/// and holds at every point by construction.
///
/// **Ambiguity is refused, never broken.** If either basis has two flows with equal
/// fingerprints, or no bijection exists, or more than one does, this returns an error
/// and the member is not admitted to the representative's group. A wrong `π` is a
/// silently wrong colour label on every event of that member; a group of its own is
/// one more evaluation per point.
fn flow_permutation(
    representative: &AmplitudeEvaluator,
    member: &AmplitudeEvaluator,
) -> Result<Vec<usize>, String> {
    let ours = representative.flow_fingerprints();
    let theirs = member.flow_fingerprints();
    if ours.len() != theirs.len() {
        return Err(format!("{} flows against {}", ours.len(), theirs.len()));
    }
    for (side, keys) in [("the representative", ours), ("the member", theirs)] {
        for a in 0..keys.len() {
            if let Some(b) = (a + 1..keys.len()).find(|&b| keys[a] == keys[b]) {
                return Err(format!(
                    "flows {} and {} of {side}'s own basis have the same contributions, so no \
                     fingerprint can tell them apart",
                    a + 1,
                    b + 1
                ));
            }
        }
    }
    let mut pi = Vec::with_capacity(ours.len());
    for (f, key) in ours.iter().enumerate() {
        let hits: Vec<usize> = theirs
            .iter()
            .enumerate()
            .filter(|(_, other)| *other == key)
            .map(|(g, _)| g)
            .collect();
        match hits[..] {
            [g] => pi.push(g),
            [] => {
                return Err(format!(
                    "flow {} of the representative has no counterpart in the member's basis",
                    f + 1
                ))
            }
            _ => {
                return Err(format!(
                    "flow {} of the representative matches {} of the member's flows",
                    f + 1,
                    hits.len()
                ))
            }
        }
    }
    Ok(pi)
}

/// One Breit–Wigner component of [`TauMixture`]: MadEvent's
/// `transpole(pole, width)` in `τ`, `τ = τ₀ + w tan z` with `z` flat over the
/// arctangents of the range's ends, so its density is
/// `w/((τ − τ₀)² + w²)/(z_hi − z_lo)` on `[τ_min, τ_max]`.
#[derive(Clone, Copy, Debug)]
struct TauPole {
    mass: f64,
    width: f64,
    /// `M²/s`.
    tau0: f64,
    /// `MΓ/s`.
    w: f64,
    z_lo: f64,
    z_hi: f64,
    /// The share of the `(group, diagram)` channels that carry this pole.
    weight: f64,
}

impl TauPole {
    fn density<F: Real>(&self, tau: F) -> F {
        let w = cast::<F>(self.w);
        let d = tau - cast(self.tau0);
        w / (d * d + w * w) / (cast::<F>(self.z_hi) - cast(self.z_lo))
    }
}

/// The `τ` density of [`TauMap::BreitWigner`]: the mean, over the
/// `(group, diagram)` channels, of the density MadEvent maps each channel's `τ`
/// with — a Breit–Wigner at the channel's whole-state pole where it has one in
/// range, the logarithmic map elsewhere.
///
/// The draw splits the unit coordinate into one segment per component, sized by
/// its weight, and maps the segment's own uniform through that component; the
/// Jacobian is the reciprocal of the whole mixture's density at the drawn `τ`, so
/// a point reached through any component carries the same weight. VEGAS adapts
/// on the coordinate as it does on any other, and so moves points between the
/// components.
#[derive(Clone, Debug)]
struct TauMixture {
    /// The share of the channels without a pole in range: the log map's weight.
    log_weight: f64,
    poles: Vec<TauPole>,
    tau_min: f64,
    tau_max: f64,
    /// `ln(τ_max/τ_min)`, the log component's normalisation.
    ln_range: f64,
}

/// `τ_min^(1−v) τ_max^v`: the logarithmic map's draw over `[τ_min, τ_max]`.
fn log_tau<F: Real>(tau_min: F, tau_max: F, v: F) -> F {
    // τ_min = ŝ_min/s is refused at setup unless positive; it is a physical
    // threshold over the collider energy, nowhere near 1e-308.
    debug_assert_log_domain_all(tau_min);
    tau_min.powf(F::one() - v) * tau_max.powf(v)
}

/// The inverse-square map's draw over `[τ_min, τ_max]`,
/// `τ = 1/(1/τ_min − u k)` with `k = 1/τ_min − 1/τ_max`, and `(dτ/du)/τ = τ k`.
fn inverse_square_tau<F: Real>(tau_min: F, tau_max: F, u: F) -> (F, F) {
    let k = F::one() / tau_min - F::one() / tau_max;
    let tau = F::one() / (F::one() / tau_min - u * k);
    (tau, tau * k)
}

/// The partonic system at `τ` and the rapidity coordinate `u1`, at hadronic
/// invariant `s_had`: `y = (2u₁ − 1) y_max` with `y_max = −½ ln τ`, and
/// `x₁,₂ = √τ e^{±y}`. The Jacobian is `(dτ/du)/τ · 2 y_max`, or, where `τ` is
/// fixed (`dtau_du_over_tau` is `None`), the one-body `2 y_max/(τ s)`.
fn outer_point<F: Real>(tau: F, dtau_du_over_tau: Option<F>, u1: F, s_had: F) -> OuterPoint<F> {
    let two = F::one() + F::one();
    let sqrt_tau = tau.sqrt();
    // τ ≥ τ_min, the positive physical threshold `log_tau` bounds.
    debug_assert_log_domain_all(tau);
    let y_max = cast::<F>(-0.5) * tau.ln();
    let y = (two * u1 - F::one()) * y_max;
    OuterPoint {
        x1: sqrt_tau * y.exp(),
        x2: sqrt_tau * (-y).exp(),
        sqrt_shat: (tau * s_had).sqrt(),
        jac: match dtau_du_over_tau {
            Some(d) => d * two * y_max,
            None => two * y_max / (tau * s_had),
        },
    }
}

/// `x` in the scalar field `F`, for the card and grid constants a generic
/// function reads.
fn cast<F: Real>(x: f64) -> F {
    F::from(x).expect("an f64 constant fits the scalar field")
}

impl TauMixture {
    /// The mixture for `groups`' channel diagrams over `[tau_min, tau_max]` at
    /// hadronic invariant `s`, or `None` where no channel's whole-state pole lies
    /// strictly inside the range.
    fn of(
        groups: &FlavorGroups,
        model: &EvaluatedModel,
        s: f64,
        tau_min: f64,
        tau_max: f64,
    ) -> Option<Self> {
        let mut log_count = 0usize;
        let mut counts: Vec<((f64, f64), usize)> = Vec::new();
        for g in groups.groups() {
            for d in channel_diagrams(g.diagrams(), model) {
                let pole = DiagramChannel::<f64>::whole_state_resonance(d, model)
                    .filter(|&(m, _)| pole_in_tau(m, s, tau_min, tau_max));
                match pole {
                    Some(key) => match counts.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, n)) => *n += 1,
                        None => counts.push((key, 1)),
                    },
                    None => log_count += 1,
                }
            }
        }
        Self::from_counts(log_count, counts, s, tau_min, tau_max)
    }

    /// The mixture of `log_count` log-map channels and, for each `(M, Γ)` pole,
    /// its count of channels, over `[tau_min, tau_max]` at hadronic invariant
    /// `s`; `None` without a pole.
    fn from_counts(
        log_count: usize,
        counts: Vec<((f64, f64), usize)>,
        s: f64,
        tau_min: f64,
        tau_max: f64,
    ) -> Option<Self> {
        if counts.is_empty() {
            return None;
        }
        let total = (log_count + counts.iter().map(|(_, n)| n).sum::<usize>()) as f64;
        let poles = counts
            .into_iter()
            .map(|((mass, width), n)| {
                let tau0 = mass * mass / s;
                let w = mass * width / s;
                TauPole {
                    mass,
                    width,
                    tau0,
                    w,
                    z_lo: ((tau_min - tau0) / w).atan(),
                    z_hi: ((tau_max - tau0) / w).atan(),
                    weight: n as f64 / total,
                }
            })
            .collect();
        Some(TauMixture {
            log_weight: log_count as f64 / total,
            poles,
            tau_min,
            tau_max,
            ln_range: (tau_max / tau_min).ln(),
        })
    }

    /// `τ` at the unit coordinate `u0`, and `(dτ/du)/τ` there. Each lane
    /// draws from the component its own `u0` falls in.
    fn draw<F: Real>(&self, u0: F) -> (F, F) {
        let log_weight: F = cast(self.log_weight);
        let tau = F::select_with(
            u0.lt_mask(log_weight),
            || log_tau(cast(self.tau_min), cast(self.tau_max), u0 / log_weight),
            || self.pole_draw(u0),
        );
        (tau, F::one() / (tau * self.density(tau)))
    }

    /// The pole components' share of [`draw`](Self::draw), for `u0` at or above
    /// the log weight: each lane's pole is the first whose cumulative weight
    /// passes its `u0`, and the last pole takes whatever rounding leaves above
    /// the summed weights.
    fn pole_draw<F: Real>(&self, u0: F) -> F {
        let (tau_min, tau_max): (F, F) = (cast(self.tau_min), cast(self.tau_max));
        let last = self.poles.len() - 1;
        let mut start: F = cast(self.log_weight);
        let mut drawn = <F as Lanewise>::Mask::splat(false);
        let mut tau = tau_min;
        for (i, pole) in self.poles.iter().enumerate() {
            let weight: F = cast(pole.weight);
            let here = if i == last {
                !drawn
            } else {
                !drawn & u0.lt_mask(start + weight)
            };
            if here.any() {
                let from = if i == last {
                    cast(1.0 - pole.weight)
                } else {
                    start
                };
                let v = ((u0 - from) / weight).max(F::zero()).min(F::one());
                let z_lo: F = cast(pole.z_lo);
                let z = z_lo + v * cast::<F>(pole.z_hi - pole.z_lo);
                let at = (cast::<F>(pole.tau0) + cast::<F>(pole.w) * z.tan())
                    .max(tau_min)
                    .min(tau_max);
                tau = F::select(here, at, tau);
                drawn = drawn | here;
                if drawn.all() {
                    break;
                }
            }
            start = start + weight;
        }
        tau
    }

    /// The mixture's density in `τ`.
    fn density<F: Real>(&self, tau: F) -> F {
        cast::<F>(self.log_weight) / (tau * cast(self.ln_range))
            + self.poles.iter().fold(F::neg_zero(), |sum, p| {
                sum + cast::<F>(p.weight) * p.density(tau)
            })
    }

    /// One line naming each component and its weight.
    fn describe(&self, s: f64) -> String {
        let poles: Vec<String> = self
            .poles
            .iter()
            .map(|p| {
                format!(
                    "Breit-Wigner at M = {} GeV, width {} GeV ({:.3})",
                    p.mass, p.width, p.weight
                )
            })
            .collect();
        format!(
            "log ({:.3}), {} over sqrt(s) {:.4e} GeV",
            self.log_weight,
            poles.join(", "),
            s.sqrt()
        )
    }
}

/// Unit-hypercube coordinates the `(τ, y)` outer map consumes. They are *prepended*
/// to each channel's own coordinates, so a channel grid is over
/// `OUTER_NDIM + channel_ndim`.
const OUTER_NDIM: usize = 2;

/// RNG substream the channel-weight survey draws on, kept distinct from the
/// per-channel integration streams so the survey and the integral neither share nor
/// correlate their sequences.
const ADAPT_STREAM: u64 = 0xA1FA_9110;

/// Survey points one rayon task evaluates before its partial variance shares are
/// reduced ([`ProtonIntegrand::survey_variance`]).
///
/// Fixed, rather than derived from the pool size as the per-iteration VEGAS chunking
/// is, because the survey reduces per-chunk partial sums: the chunk boundaries fix
/// the summation order, so the survey is thread-count independent only while the
/// split itself is. Sized so the smallest survey a run takes (10k points) still hands
/// a 16-thread pool several chunks each, while the per-chunk cost — two generator
/// seeks and one `n_channels` accumulator — stays far below the points in it.
const SURVEY_CHUNK: usize = 128;

/// Which diagram of which flavour group a sampling channel was derived from.
///
/// The channels of every group are pooled into one mixture, so a channel is
/// identified by the pair rather than by a diagram index alone — the key a banked
/// per-channel grid is stored under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelId {
    pub group: usize,
    pub channel: usize,
}

/// An accepted point, reconstructed from the coordinates it was drawn at.
///
/// The two frames are both kept because both are load-bearing: the record carries
/// the lab-frame momenta, while the labels are read off diagonals of the matrix
/// element, which lives in the partonic CM.
#[derive(Clone, Debug)]
pub struct ProtonEvent {
    /// The channel term's value here, the number
    /// [`value_in_channel`](ProtonIntegrand::value_in_channel) returns at the same
    /// coordinates.
    pub weight: f64,
    /// Beam momentum fractions `(x₁, x₂)` of the sampled configuration: the
    /// representative's first parton at `x₁`, its second at `x₂`, in either beam
    /// ordering.
    pub x: [f64; 2],
    /// Per flavour group, the scales its two beam orderings' terms were evaluated
    /// at, `[direct, mirrored]`, each with its factorisation scales in that
    /// ordering's physical beam order; `None` where that term's factorisation
    /// scale fell below the floor, where its event fails the group's cuts, or
    /// where the group has no mirrored ordering. Every group's entry is the same
    /// where the prescription does not read an integration configuration; under
    /// the clustering each group's scale is clustered in its own configurations,
    /// at the sampled momenta. The two orderings of a group share the clustering
    /// and differ only in which beam each factorisation scale is reported on.
    pub group_scales: Vec<[Option<EventScales>; 2]>,
    /// Per flavour group and beam ordering, `[direct, mirrored]`, the matched
    /// reweighting factor (`rewgt`) of each member of the group, in member order;
    /// `None` without matching, where every factor is `1`, and where the term
    /// carries no weight.
    pub(crate) group_rewgt: Vec<[Option<Vec<f64>>; 2]>,
    /// Per flavour group and beam ordering, `[direct, mirrored]`, what the event
    /// record reads of the term's matched clustering (`ptclus` and the on-shell
    /// propagators); `None` without matching and where the term carries no
    /// weight.
    pub(crate) group_records: Vec<[Option<MatchedRecord>; 2]>,
    /// Per flavour group and beam ordering, `[direct, mirrored]`, the matched
    /// clustering `rewgt` read, from which the drawn member's `<mgrwt>` record
    /// is taken; `None` without matching and where the term carries no weight.
    pub(crate) group_histories: Vec<[Option<RewgtHistory>; 2]>,
    /// Per flavour group and beam ordering, `[direct, mirrored]`, the pairing
    /// weight its term's luminosity was multiplied by under the pairing-weighted
    /// `cut_decays` exemption ([`crate::pairing`]); empty where no group's
    /// filter is pairing-weighted, where every weight is one.
    pub(crate) group_pairing_weights: Vec<[f64; 2]>,
    /// Per flavour group and beam ordering, `[direct, mirrored]`, the
    /// [`Cuts::pass_pairings`] mask its pairing weight was taken from; empty
    /// where `group_pairing_weights` is.
    pub(crate) group_pairing_masks: Vec<[u64; 2]>,
    /// Lab-frame external momenta of the sampled configuration, beams first —
    /// what the event record reports under the direct ordering
    /// ([`ProtonIntegrand::record_momenta`] gives either ordering's).
    pub lab: Vec<V>,
    /// Partonic-CM external momenta of the sampled configuration, beams first —
    /// the frame `|M|²` is taken in, in both orderings.
    pub cm: Vec<V>,
}

/// The uniforms [`ProtonIntegrand::select_event`] draws an event's labels from:
/// the flavour group, the `(flavour, beam ordering)` pair inside it, the
/// helicity, the integration configuration and the colour flow.
pub const SELECT_EVENT_DRAWS: usize = 5;

/// The discrete labels an accepted hadronic event carries besides its momenta.
///
/// Every one of them is summed over in the cross section, so none is a sampling
/// channel: they are read off accumulators after the fact, to fill in a record.
/// The concrete flavour is the one label with no fixed-beam counterpart — a
/// hadronic group is a sum over flavours, and which of them an event is labelled
/// with is decided by their parton-luminosity shares at the event's own `(x₁, x₂)`.
#[derive(Clone, Debug, PartialEq)]
pub struct ProtonSelection {
    /// Index into [`FlavorGroups::groups`].
    pub group: usize,
    /// Index into that group's [`FlavorGroup::members`].
    pub member: usize,
    /// Which beam carries which of the member's two partons.
    pub ordering: BeamOrdering,
    /// The helicity of each external leg, in the **physical** leg order — the same
    /// order [`FlavorGroup::event_legs`] returns codes in, so an exchanged
    /// ordering's beam helicities are already swapped.
    pub helicity: Vec<i32>,
    /// The same helicities in the group representative's leg order, the order
    /// [`ProtonEvent::cm`] holds the momenta in for either beam ordering: the
    /// combination the drawn member's amplitude carries at those momenta.
    pub cm_helicity: Vec<i32>,
    /// The `|M|²` of that combination alone at those momenta, off the
    /// representative's diagonal the draw was made from, at the drawn term's
    /// coupling.
    pub helicity_m2: f64,
    /// Index into the group **representative's** colour-flow basis — the indexing
    /// the draw is made in, off the representative's `JAMP2`.
    ///
    /// The members' bases are *not* equal: two subprocesses can share a matrix
    /// element and a colour-factor matrix while routing their colour lines between
    /// different pairs of legs. Each member's own table is reindexed into this
    /// indexing once at group construction, by the permutation stored on
    /// [`Subprocess::flow_permutation`], so the index is meaningful for every member
    /// without their bases agreeing. A beam exchange permutes the legs of a flow
    /// rather than the flows, and so does not touch it either.
    pub flow: usize,
    /// The integration configuration of the group the flow was drawn in, `None`
    /// where none carried weight.
    pub config: Option<usize>,
    /// Whether that configuration reaches the flow at leading colour.
    pub leading: bool,
    /// The scales the drawn group's term was evaluated at — the event's own
    /// `SCALUP` and the argument of its `AQCDUP`.
    pub scales: EventScales,
    /// Under matching, what the record reads of the drawn term's clustering,
    /// in the group representative's leg order (its first parton on clustering
    /// beam 0, which is physical beam 2 under the exchanged ordering); `None`
    /// without matching.
    pub record: Option<MatchedRecord>,
    /// Under matching, the drawn member's reweighting under the drawn
    /// ordering, factor by factor, in clustering order; `None` without it.
    pub rewgt: Option<Rewgt>,
    /// The drawn group's `|M|²` at the sampled point, as this integrand
    /// evaluated it for the point's value, at the term's own coupling: what any
    /// other evaluation of the event's member at the model's own parameters, at
    /// the same momenta, must reproduce. Under the exchanged ordering it is also
    /// the member's mirrored subprocess at the written (rotated) event.
    pub m2: f64,
    /// The drawn ordering's [`Cuts::pass_pairings`] mask where the drawn
    /// group's filter is pairing-weighted, the mask its pairing weight was
    /// taken from; `None` elsewhere.
    pub pairings: Option<u64>,
    /// The drawn group's pairing weight under that mask, the share of its
    /// `|M|²` the drawn ordering's term carried; one where its filter is not
    /// pairing-weighted.
    pub pairing_weight: f64,
}

/// One accepted point's terms per flavour group
/// ([`ProtonIntegrand::ordering_contributions`]).
struct OrderingTerms {
    /// Per group, `[direct, mirrored]`, the matrix element each ordering's term
    /// read, zero where the term carries no luminosity.
    m2: Vec<[f64; 2]>,
    /// Per group, its whole term of the point's value.
    terms: Vec<f64>,
    /// Per group, `[direct, mirrored]`, that term split by ordering.
    split: Vec<[f64; 2]>,
    /// Per group, the density rows each ordering's term read.
    rows: Vec<[[FlavorRow; 2]; 2]>,
}

/// What one point's multichannel weight is made of
/// ([`ProtonIntegrand::point_anatomy`]).
#[derive(Clone, Debug)]
pub(crate) struct PointAnatomy {
    /// The channel the point was drawn in.
    pub(crate) channel: usize,
    /// The partonic collision energy.
    pub(crate) sqrt_shat: f64,
    /// Every channel's selection weight `αₖ`, in channel order.
    pub(crate) alphas: Vec<f64>,
    /// Every channel's own density `gₖ` at the point, in channel order.
    pub(crate) densities: Vec<f64>,
    /// The point itself, carrying the channel term's value `αⱼ f/g`.
    pub(crate) event: ProtonEvent,
}

impl PointAnatomy {
    /// The mixture density `g = Σₖ αₖ gₖ`.
    pub(crate) fn mixture_density(&self) -> f64 {
        self.alphas
            .iter()
            .zip(&self.densities)
            .map(|(a, g)| a * g)
            .sum()
    }

    /// The integrand `f = value · g/αⱼ`, independent of how the point was drawn.
    pub(crate) fn integrand(&self) -> f64 {
        self.event.weight * self.mixture_density() / self.alphas[self.channel]
    }
}

/// The laboratory energies of two head-on proton beams, beam 1 along `+z` and
/// beam 2 along `−z`, taken massless.
///
/// The collider invariant is `s = 4E₁E₂` and a parton carrying fraction `xᵢ` of
/// its beam has lab energy `xᵢEᵢ`. MadGraph's `stot` (`genps.f`) carries the
/// proton mass instead; the two differ by `m_p²/s`, and only the massless form
/// returns `E₁ + E₂` exactly for equal beams.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProtonBeams {
    energies: [f64; 2],
}

impl ProtonBeams {
    /// Beams at lab energies `e1` (along `+z`) and `e2` (along `−z`), in GeV.
    pub const fn new(e1: f64, e2: f64) -> Self {
        ProtonBeams { energies: [e1, e2] }
    }

    /// The run card's `ebeam1`, `ebeam2`.
    pub fn from_run_card(rc: &RunCard) -> Self {
        Self::new(rc.ebeam1, rc.ebeam2)
    }

    /// Two beams of energy `√s/2` each.
    pub fn equal(sqrt_s: f64) -> Self {
        Self::new(sqrt_s / 2.0, sqrt_s / 2.0)
    }

    /// The lab energies `[E₁, E₂]`.
    pub fn energies(self) -> [f64; 2] {
        self.energies
    }

    /// The collider energy `√s = 2√(E₁E₂)`.
    ///
    /// For equal beams this is `E₁ + E₂` to the bit: in binary floating point
    /// with round-to-nearest, `√(fl(E·E)) = E` for every `E` whose square
    /// neither overflows nor underflows, and doubling is exact.
    pub fn sqrt_s(self) -> f64 {
        let [e1, e2] = self.energies;
        2.0 * (e1 * e2).sqrt()
    }
}

/// Counts of how the lane path's group buckets fell.
#[cfg(test)]
#[derive(Default, Debug)]
struct BucketTally {
    /// Points whose matrix element was evaluated in a bucket.
    bucketed: AtomicUsize,
    /// Points that drew a group and evaluated its matrix element themselves.
    unbucketed: AtomicUsize,
    /// Windows with two or more buckets of different sizes.
    mixed_windows: AtomicUsize,
    /// Bucket packs holding fewer than `N` points.
    padded_packs: AtomicUsize,
    /// Windows with both bucketed points and points off the buckets.
    both_routes: AtomicUsize,
}

/// A drawn group's matrix element and `AMP2` at one point, at the
/// configuration draw's coupling, evaluated outside the group's scalar copy:
/// what [`ProtonIntegrand::drawn_group_term`] would evaluate itself, bit for
/// bit, on the single-evaluation path.
#[derive(Clone, Copy)]
struct BoundTerm<'b> {
    m2: f64,
    amp2: &'b [f64],
}

/// A VEGAS point's outer coordinates, mapped to the partonic system.
#[derive(Clone, Copy, Debug)]
pub struct OuterPoint<F = f64> {
    /// Beam-1 momentum fraction.
    pub x1: F,
    /// Beam-2 momentum fraction.
    pub x2: F,
    /// The partonic collision energy `√ŝ = √(x₁x₂ s)`.
    pub sqrt_shat: F,
    /// `dτ dy / (du₀ du₁)` with the `1/τ` from `f = (x·f)/x` on both legs already
    /// divided out. For a single outgoing particle `τ` is fixed and `dτ/du₀` is
    /// the one-body `δ(ŝ − M²)` integrated over `τ`, `1/s`, so the Jacobian is in
    /// GeV⁻².
    pub jac: F,
}

/// A refusal a sampled point ran into: something the reference stops the run
/// on, met where the run cannot return an error. The point carries no weight,
/// the first refusal is kept ([`ProtonIntegrand::fault`]), and whoever drove
/// the sampling turns it into the run's error.
#[derive(Debug, PartialEq, Error)]
pub enum SampledPointFault {
    /// `rewgt` refused a member's flavours on the clustering of its group.
    #[error("matched reweighting of {member} on a sampled point: {error}")]
    Rewgt { member: String, error: RewgtError },
    /// The scale prescription refused the point.
    #[error("per-event scale on a sampled point: {0}")]
    Scale(ScaleError),
}

/// A ready-to-integrate hadronic cross section for an arbitrary flavour-decomposed
/// process at proton beams (`lpp = 1`), sampled by a multichannel map with one
/// channel per MadGraph configuration at each event's own partonic energy.
///
/// # Master formula
///
/// ```text
/// σ = ∫ dτ dy dΦ_n  Σ_g avg_g · [ L_g^direct(x₁,x₂,μF) Θ_g(q)
///                               + L_g^mirror(x₁,x₂,μF) Θ_g(R q) ] · |M_g(q)|² / F
/// ```
///
/// with `F = 2λ^{1/2}(ŝ, m₁², m₂²)` the Møller flux of the incoming partons at
/// their pole masses, `2ŝ` when both are massless, and `ŝ = x₁x₂s` from the
/// massless convolution whatever the masses, as in MadEvent (`genps.f`). A
/// massive parton sits on its mass shell in the partonic frame
/// ([`partonic_beams`]), and a point below `√ŝ = m₁ + m₂` carries no weight.
///
/// summed over the [`FlavorGroup`]s of the process, with `L^direct`/`L^mirror` the
/// group's two beam orderings summed over its members, each member weighted by its
/// own identical-particle symmetry factor
/// ([`FlavorGroup::symmetry_weighted_luminosity_rows`]), and `R q` the exchanged
/// ordering's event, the sampled one rotated by π about the x axis with its beams
/// exchanged ([`exchange_into`]). Both terms weight the matrix element at the
/// sampled point, as MadEvent's `IMIRROR = 2` does, so the mirror term peaks
/// where the direct one does and the group's own channels sample both. Each group
/// carries its own filter ([`FlavorGroup::cuts`]), read on each term's own event
/// in the lab frame: `Θ_g(q)` at the sampled fractions, `Θ_g(R q)` with `x₁` and
/// `x₂` on the exchanged beams. At equal beam energies the second is the first
/// rotated, and the two differ only for a cut that tells `+z` from `−z`.
///
/// # Groups cut apart
///
/// Groups whose subprocesses classify their legs differently, or force different
/// decay-chain lines, compile to different filters, and each term is cut by its
/// own, as MadEvent cuts each subprocess directory with its own `passcuts` and
/// adds their cross sections. A point is integrated wherever some group's filter
/// accepts it, and the event it writes is drawn among the groups whose filters
/// do: a rejecting group's scales are recorded as absent, which is how
/// [`select_event`](Self::select_event) reads a term that carries no weight.
/// The channels of every group are pooled into one mixture, and every channel is
/// built under the bounds that hold over the union of the groups' accepted
/// regions, the weakest of each floor ([`UnionBounds`]), with the `τ` range the
/// hull of the groups' ranges. A channel built under one group's tighter floors
/// would keep a positive density below them, where another group's term is not
/// zero, and the mixture would overstate its own density there and read σ low
/// (`g g > z j j, z > j j` at `cut_decays = F`, whose same-flavour groups cut all
/// four quarks and whose others cut only the two not from the `Z`, by 4%).
/// Groups that share one filter, which on most cards is all of them, share its
/// evaluation at every point.
///
/// Each group's term is taken at **that group's own scales**: `L_g` at its `μF`,
/// `|M_g|²` at `αs` of its `μR`. They are the same numbers for every group under a
/// constant prescription or a closed form, and differ under the kT clustering,
/// which clusters a group's term in one of *that group's* integration
/// configurations — MadEvent integrates each subprocess group apart, so a point
/// is never clustered in another group's merge graph.
///
/// # Change of variables
///
/// The outer two coordinates are `(τ, y)` rather than `(x₁, x₂)`: a dilepton mass
/// window is a one-dimensional bound on `τ` rather than a thin diagonal band in
/// `(x₁, x₂)`, and VEGAS resolves the former far better.
///
/// ```text
/// τ = τ_min^(1−u₀)   (ln τ uniform),   dτ/du₀ = τ · ln(1/τ_min)
/// y = (2u₁ − 1)·y_max,  y_max = ½ ln(1/τ),   dy/du₁ = 2·y_max
/// ```
///
/// with `τ = ŝ/s = x₁x₂`, `y = ½ ln(x₁/x₂)` and `τ_min = ŝ_min/s` from
/// [`Cuts::shat_min`]. Since the grids return `x·f(x)` and `x₁x₂ = τ` matches the
/// `dτ` Jacobian, the `1/x₁x₂` in `f = (x·f)/x` cancels the `τ` and the luminosity is
/// built directly from `x·f` products, leaving the bare `ln(1/τ_min)·2·y_max`.
///
/// The remaining `3n−4` coordinates are the multichannel's, evaluated at the event's
/// own `√ŝ = √(τ s)` ([`ScaledMultiChannel`]) — the channel trees are `√ŝ`-independent
/// structures, so nothing is rebuilt per point.
///
/// # Frames
///
/// The matrix element is evaluated in the **partonic CM** with the beams along ±z,
/// the frame the helicity-pruned [`BoundAmplitude::eval_m2`] requires and the frame
/// the channel maps generate in. The cut filter and the closed-form scale
/// prescriptions operate in the **lab frame**, so the outgoing momenta are boosted
/// along z by the partonic rapidity `y` first. The clustering prescription reads
/// the partonic CM, as MadEvent's does: its beam tie-break and its massive-pair
/// measure are not invariant under that boost.
pub struct ProtonIntegrand<'a> {
    groups: &'a FlavorGroups,
    subs: Vec<SubprocessProto<'a>>,
    pdf: &'a PdfMember,
    /// The distinct cut filters of the groups, in order of first appearance.
    filters: Vec<&'a Cuts>,
    /// Per flavour group, the index into `filters` of the group's own filter.
    group_filter: Vec<usize>,
    /// Per filter, whether some group cut by it has a mirrored ordering, so that
    /// the exchanged event is cut at all.
    filter_mirrored: Vec<bool>,
    combiner: ScaledMultiChannel<f64>,
    /// Per sampling channel, the first `(group, diagram)` pair its map was built
    /// from — the channel's name.
    channel_ids: Vec<ChannelId>,
    /// Per sampling channel, every `(group, diagram)` pair whose map is this
    /// channel's ([`DiagramChannel::map_identity`](crate::phasespace::DiagramChannel::map_identity)), in derivation order.
    channel_members: Vec<Vec<ChannelId>>,
    /// What the composition rule chose for each channel, read off the channel as
    /// it was built and kept because the built channels are type-erased behind
    /// [`ScaledChannel`] afterwards.
    channel_samplers: Vec<ChannelSampler>,
    /// Each channel's [`DiagramChannel::map_key`](crate::phasespace::DiagramChannel::map_key),
    /// in channel order: the map a banked grid is replayed through.
    channel_map_keys: Vec<String>,
    /// Total hadronic invariant `s = 4E₁E₂` (head-on beams).
    s_had: f64,
    beams: ProtonBeams,
    /// The incoming partons' pole masses in beam order
    /// ([`FlavorGroups::initial_masses`]).
    initial_masses: [f64; 2],
    /// Lower support of the `τ = ŝ/s` map, `ŝ_min/s`.
    tau_min: f64,
    /// Upper support of the `τ` map: one, or below it where the decay-chain
    /// windows bound `ŝ` ([`Cuts::shat_max`]).
    tau_max: f64,
    /// `ln(τ_max/τ_min)`, the logarithmic map's `(dτ/du)/τ`.
    ln_tau_range: f64,
    /// The Breit–Wigner components of [`TauMap::BreitWigner`], `None` under any
    /// other map and where no whole-state pole lies inside `[τ_min, τ_max]`.
    tau_mixture: Option<TauMixture>,
    /// `τ = M²/s` of a single outgoing particle of mass `M`, which the one-body
    /// phase space's `δ(ŝ − M²)` fixes; `None` for two or more outgoing legs.
    /// Where it is set, the `τ` coordinate is drawn but read by nothing, as
    /// MadEvent leaves its `τ` coordinate in the grid for a `2 → 1`
    /// (`genps.f`).
    one_body_tau: Option<f64>,
    /// The maps this integrand was built under, every choice settled.
    maps: MapChoices,
    /// The `(2π)^{4−3n}` measure factor.
    lips_2pi: f64,
    scales: EventScaleSource,
    /// One evaluation context per thread that has evaluated a point, forked from
    /// `subs` on first use. See [`ProtonScratch`].
    scratch: ThreadLocal<ProtonScratch<'a>>,
    /// How a per-channel adaptation builds and refines the channels' grids.
    vegas: VegasConfig,
    /// Length the configuration draw's `AMP2` buffer is sized to — the widest
    /// group's configuration count — and zero where no draw runs.
    amp2_len: usize,
    /// The coupling the configuration draw forms `AMP2` at, so the drawn
    /// configuration is a function of the momenta and not of whatever scale the
    /// previous point left bound. `None` where no draw runs.
    amp2_alpha_s: Option<f64>,
    /// Per-group draws whose `AMP2` carried no probability at all, where the draw
    /// kept the group's fallback channel instead.
    scale_draw_fallbacks: AtomicU64,
    /// The first refusal a sampled point ran into.
    fault: OnceLock<SampledPointFault>,
    /// Raised with the first fault ([`stop_at_fault`](Self::stop_at_fault)); a
    /// signal nobody reads until a caller installs its own.
    fault_stop: StopSignal,
    /// The mean of the mixture estimator `f/g` over the last α-survey — that
    /// survey's estimate of the cross section — and zero before any survey.
    survey_mean: f64,
    /// Per flavour group, the factor the group draw's prior is multiplied by
    /// ([`calibrate_group_draw`](Self::calibrate_group_draw)); empty where the
    /// draw is uncalibrated.
    group_calibration: Vec<f64>,
    /// Per flavour group, `Some(n)` where its drawn term evaluates one matrix
    /// element and rescales it to the term's coupling by `(αs/αs₀)ⁿ`, `None`
    /// where it evaluates the configuration weights and the matrix element in
    /// two passes ([`single_pass_powers`](Self::single_pass_powers)); empty
    /// off the clustering path.
    group_alpha_s_power: Vec<Option<i32>>,
    /// Route the clustering path through every group's term
    /// ([`per_group_sum_reference`](Self::per_group_sum_reference)) rather
    /// than the drawn one, for the tests that check the draw against it.
    #[cfg(test)]
    sum_every_group: AtomicBool,
    /// How the lane path's group buckets fell, for the tests that check they
    /// were exercised.
    #[cfg(test)]
    bucket_tally: BucketTally,
    /// Every iteration of the last α-survey's estimate, in order.
    survey_iterations: Vec<SurveyIteration>,
    /// The floor every selection weight is raised to after the α survey
    /// ([`floored_alphas`]), or `None` to install the survey's weights as they
    /// came out.
    alpha_floor: Option<f64>,
    /// Per flavour group, the channel forests MadEvent's enhancement weight is a
    /// product over, where the run card makes that weight something other than the
    /// squared amplitude. `None` leaves every configuration draw on `AMP2`.
    config_weights: Option<Vec<ChannelSet>>,
    /// Whether any flavour group's matrix element moves with the strong coupling.
    ///
    /// The prescription is compiled whatever the answer — the parton densities
    /// consume its factorisation scale — and so is the coupling, which the event
    /// record reports. What this decides is whether the integrand rebinds its
    /// amplitudes per point: with no `αs` in them there is nothing to rebind.
    alpha_s_dependent: bool,
    /// Per flavour group, the amplitudes with forbidden on-shell s-channels (`$`)
    /// zeroed ([`use_onshell_veto`](Self::use_onshell_veto)). Empty, or `None`
    /// for a group, leaves its matrix element whole.
    vetoes: Vec<Option<VetoedAmplitudes<'a>>>,
    /// Per flavour group, its per-pairing amplitudes where its filter is
    /// pairing-weighted, `None` elsewhere.
    pairings: Vec<Option<PairingAmplitudes<'a>>>,
    /// Per group, the timelike lines of every configuration
    /// ([`use_resonances`](Self::use_resonances)). Empty leaves the event
    /// configuration draw on `AMP2` alone.
    resonances: &'a [SubprocessResonances],
    /// Whether the mirrored beam ordering is cut where MadEvent 3.7.1 cuts it
    /// ([`emulate_madevent_mirrored_cut`](Self::emulate_madevent_mirrored_cut)).
    #[cfg(any(test, feature = "extended-validation"))]
    madevent_mirrored_cut: bool,
    /// Per flavour group, its first part of a point's split over
    /// configurations ([`ShareSplit`]), and the total last.
    share_offsets: Vec<usize>,
    /// The process lines a value is split over as well
    /// ([`use_process_lines`](Self::use_process_lines)).
    lines: Option<ProcessLines>,
    /// Whether the peripheral channels' transfer bound is held, as `build`
    /// was asked: a lane combiner rebuilds the same channels.
    bound_transfer: bool,
    /// How many points an integration evaluates at once.
    lane_width: LaneWidth,
    /// The channel combiner at [`lane_width`](Self::lane_width), at the scalar
    /// combiner's selection weights; empty at one lane.
    lane_combiner: LaneCombiner,
}

/// One thread's private half of a [`ProtonIntegrand`].
///
/// Everything a point evaluation writes lives here, so the integrand itself is
/// immutable while an integration runs and can be shared across a rayon pool.
/// Nothing in it carries information from one point to the next that changes a
/// value: the amplitudes rescale from the card's own `αs` rather than from the
/// previous point's, and the coupling memo returns what a recomputation would.
/// A point's value is therefore the same whichever thread takes it.
struct ProtonScratch<'a> {
    /// This thread's own amplitudes ([`SubprocessProto::bind`]).
    subs: Vec<BoundSubprocess<'a>>,
    scale_buf: RefCell<Vec<[f64; 4]>>,
    /// The clustering this point's group proposal made, for its term to take
    /// where it clusters the same event in the same channel.
    kept_clustering: RefCell<KeptClustering>,
    cm_buf: RefCell<Vec<V>>,
    lab_buf: RefCell<Vec<V>>,
    /// The exchanged ordering's event in the frame the cuts read
    /// ([`ProtonIntegrand::exchanged_lab_into`]).
    exchanged_lab_buf: RefCell<Vec<V>>,
    /// The last `(μR, αs(μR))` pair, so a repeated scale does not repeat the
    /// coupling lookup.
    last_coupling: Cell<(f64, f64)>,
    /// Reused `AMP2` buffer for the configuration draw, sized to the widest
    /// group's configuration count.
    amp2_buf: RefCell<Vec<f64>>,
    /// Reused buffer for the group draw's probabilities
    /// ([`ProtonIntegrand::group_proposal`]).
    group_proposal: RefCell<Vec<f64>>,
    /// The last evaluated point's scales, per flavour group
    /// ([`ProtonEvent::group_scales`]).
    group_scales: RefCell<Vec<[Option<EventScales>; 2]>>,
    /// The last evaluated point's matched reweighting factors
    /// ([`ProtonEvent::group_rewgt`]).
    group_rewgt: RefCell<Vec<[Option<Vec<f64>>; 2]>>,
    /// The last evaluated point's matched record fields
    /// ([`ProtonEvent::group_records`]).
    group_records: RefCell<Vec<[Option<MatchedRecord>; 2]>>,
    /// The last evaluated point's matched clusterings
    /// ([`ProtonEvent::group_histories`]).
    group_histories: RefCell<Vec<[Option<RewgtHistory>; 2]>>,
    /// Whether the point being evaluated becomes an event
    /// ([`ProtonIntegrand::event_in_channel`]), the only reader of
    /// `group_records` and `group_histories`; a value alone fills neither.
    building_event: Cell<bool>,
    /// This thread's copies of [`ProtonIntegrand::vetoes`], per group.
    vetoed: Vec<Option<BoundVetoed<'a>>>,
    /// This thread's count of the points it evaluated
    /// ([`ProtonIntegrand::census`]).
    census: CensusCell,
    /// Per cut filter ([`ProtonIntegrand::filters`]), which of the point's
    /// `[direct, mirrored]` events it passes, as a [`Cuts::pass_pairings`] mask:
    /// the sampled one, and the exchanged one where the filter cuts a mirrored
    /// group (zero elsewhere).
    filter_passes: RefCell<Vec<[u64; 2]>>,
    /// This thread's copies of [`ProtonIntegrand::pairings`], per group.
    pairings: Vec<Option<BoundPairings<'a>>>,
    /// The last evaluated point's pairing weights, per flavour group
    /// ([`ProtonEvent::group_pairing_weights`]); `[1, 1]` for a group whose
    /// filter is not pairing-weighted.
    pairing_weights: RefCell<Vec<[f64; 2]>>,
    /// The masks those weights were taken from
    /// ([`ProtonEvent::group_pairing_masks`]).
    pairing_masks: RefCell<Vec<[u64; 2]>>,
    /// This thread's split of a point's value over configurations.
    shares: ShareSplit,
    /// Per process line slot, the luminosity its members bring to the last
    /// group term of several lines ([`ProtonIntegrand::record_line_luminosity`]).
    line_luminosity: RefCell<Vec<f64>>,
    /// Per cut filter, whether it accepted any point this thread evaluated;
    /// kept only where the integrand keeps process lines.
    filter_seen: RefCell<Vec<bool>>,
    /// This thread's state for evaluating a lane group, built on its first.
    lanes: lanes::LaneScratches<'a>,
}

impl ProtonScratch<'_> {
    /// [`ProtonEvent::group_pairing_weights`] at the last evaluated point.
    fn event_pairing_weights(&self) -> Vec<[f64; 2]> {
        if self.pairings.iter().any(Option::is_some) {
            self.pairing_weights.borrow().clone()
        } else {
            Vec::new()
        }
    }

    /// [`ProtonEvent::group_pairing_masks`] at the last evaluated point.
    fn event_pairing_masks(&self) -> Vec<[u64; 2]> {
        if self.pairings.iter().any(Option::is_some) {
            self.pairing_masks.borrow().clone()
        } else {
            Vec::new()
        }
    }
}

impl<'a> ProtonIntegrand<'a> {
    /// Build the integrand over a process's flavour decomposition.
    ///
    /// * `groups` — the decomposition ([`derive_flavor_groups`]).
    /// * `amps` — one bound amplitude per group, **in group order**, each bound from
    ///   that group's own [`FlavorGroup::evaluator`]. The pairing is checked by
    ///   identity rather than trusted: crossing it would weight one group's matrix
    ///   element with another's luminosity, which no cross-section-level check
    ///   separates from a coupling error.
    /// * `model` — the evaluated model the channel trees read pole masses and widths
    ///   from.
    /// * `beams` — the two beams' lab energies; the collider energy is
    ///   [`ProtonBeams::sqrt_s`].
    /// * `mu_f` — a constant scale on both beams, replaced by the run card's
    ///   prescription by [`use_run_card_scales`](Self::use_run_card_scales).
    ///
    /// Every group's diagrams contribute a channel and all of them are pooled into
    /// one mixture. A group's mirror term weights the matrix element at the
    /// sampled point, so the group's own channels cover both of its orderings.
    /// Diagrams whose maps are the same function
    /// ([`DiagramChannel::map_identity`](crate::phasespace::DiagramChannel::map_identity)),
    /// within a group or across groups, share one channel at their summed
    /// selection weight: a point's value does not depend on which of them drew it.
    ///
    /// The peripheral channels are regulated at [`Cuts::spacelike_floor`], the scale
    /// the process's own transverse-momentum cuts imply (the weakest of the groups'
    /// where their cuts differ): it bounds each rung's
    /// transfer and sets its pole floor. A run with no such cut gets a spine on the
    /// default pole floor and an unbounded transfer.
    pub fn new(
        groups: &'a FlavorGroups,
        amps: &'a [BoundAmplitude<'a, f64>],
        model: &EvaluatedModel,
        pdf: &'a PdfMember,
        beams: ProtonBeams,
        mu_f: f64,
    ) -> Result<Self, ProtonError> {
        Self::build(
            groups,
            amps,
            model,
            pdf,
            beams,
            mu_f,
            true,
            true,
            MapOptions::default(),
        )
    }

    /// [`new`](Self::new) under particular phase-space maps: every choice `maps`
    /// names is taken as asked, every other one settled by [`MapOptions::resolve`]
    /// from the process. A generator replaying an artifact names every choice the
    /// artifact banked.
    pub fn new_with_maps(
        groups: &'a FlavorGroups,
        amps: &'a [BoundAmplitude<'a, f64>],
        model: &EvaluatedModel,
        pdf: &'a PdfMember,
        beams: ProtonBeams,
        mu_f: f64,
        maps: MapOptions,
    ) -> Result<Self, ProtonError> {
        Self::build(groups, amps, model, pdf, beams, mu_f, true, true, maps)
    }

    /// [`new_with_maps`](Self::new_with_maps) with one sampling channel per
    /// `(group, diagram)` pair, identical maps left unmerged.
    ///
    /// Production merges. This builds the mixture the merge collapses, whose
    /// density is the same function at the same `αⱼ` sums, so the merge can be
    /// measured and pinned against it.
    #[allow(clippy::too_many_arguments)]
    #[cfg(test)]
    pub(crate) fn new_unmerged_with_maps(
        groups: &'a FlavorGroups,
        amps: &'a [BoundAmplitude<'a, f64>],
        model: &EvaluatedModel,
        pdf: &'a PdfMember,
        beams: ProtonBeams,
        mu_f: f64,
        maps: MapOptions,
    ) -> Result<Self, ProtonError> {
        Self::build(groups, amps, model, pdf, beams, mu_f, true, false, maps)
    }

    /// The maps this integrand samples under, every choice settled — what an
    /// artifact banks so a generator rebuilds the same channels and `τ` draw.
    pub(crate) fn maps(&self) -> MapChoices {
        self.maps
    }

    /// [`new`](Self::new) with the peripheral channels' fiducial transfer bound
    /// dropped, leaving only the regulating pole floor.
    ///
    /// Production always bounds. This builds the map the bound narrows, on the same
    /// channels, so what the bound is worth can be measured on a real integration
    /// rather than argued from the channel's own variance.
    pub fn new_unbounded(
        groups: &'a FlavorGroups,
        amps: &'a [BoundAmplitude<'a, f64>],
        model: &EvaluatedModel,
        pdf: &'a PdfMember,
        beams: ProtonBeams,
        mu_f: f64,
    ) -> Result<Self, ProtonError> {
        Self::build(
            groups,
            amps,
            model,
            pdf,
            beams,
            mu_f,
            false,
            true,
            MapOptions::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        groups: &'a FlavorGroups,
        amps: &'a [BoundAmplitude<'a, f64>],
        model: &EvaluatedModel,
        pdf: &'a PdfMember,
        beams: ProtonBeams,
        mu_f: f64,
        bound_transfer: bool,
        merge_maps: bool,
        map_options: MapOptions,
    ) -> Result<Self, ProtonError> {
        if amps.len() != groups.groups().len() {
            return Err(ProtonError::AmplitudeCount {
                amps: amps.len(),
                groups: groups.groups().len(),
            });
        }
        for (i, (g, amp)) in groups.groups().iter().zip(amps).enumerate() {
            if !std::ptr::eq(amp.evaluator(), g.evaluator()) {
                return Err(ProtonError::AmplitudeMismatch { index: i });
            }
        }
        let (filters, group_filter) = distinct_filters(groups);
        let mut filter_mirrored = vec![false; filters.len()];
        for (g, &k) in groups.groups().iter().zip(&group_filter) {
            filter_mirrored[k] |= g.has_mirror();
        }
        // Every channel is shaped by bounds that hold wherever some group's cuts
        // accept, since a channel's density below its floors is positive and is
        // read against every group's term ([`ChannelBounds`]).
        let bounds = UnionBounds(&filters);
        if filters.len() > 1 {
            tracing::info!(
                "{} flavour groups are cut by {} distinct filters, each group by its own",
                groups.groups().len(),
                filters.len()
            );
        }

        let sqrt_s_had = beams.sqrt_s();
        let shape = process_shape(groups, model, sqrt_s_had);
        let maps = map_options.resolve(&shape);
        tracing::info!(
            "phase-space maps: {} ({} soft-emission splits, chains of up to {} rungs, \
             {} resonant pairs)",
            maps.describe(&map_options),
            shape.soft_emission_splits,
            shape.max_rungs,
            shape.resonant_pair_splits
        );
        let mut channels: Vec<Box<dyn ScaledChannel<f64>>> = Vec::new();
        let mut channel_ids = Vec::new();
        let mut channel_members: Vec<Vec<ChannelId>> = Vec::new();
        let mut channel_samplers = Vec::new();
        let mut channel_map_keys = Vec::new();
        let mut by_identity: HashMap<MapIdentity, usize> = HashMap::new();
        for (gi, g) in groups.groups().iter().enumerate() {
            for (di, d) in channel_diagrams(g.diagrams(), model)
                .into_iter()
                .enumerate()
            {
                // The baked-in energy is unread through `ScaledChannel`, which takes
                // the event's own; the collider energy is the well-formed value to
                // leave it at.
                let channel = maps.channel(d, model, sqrt_s_had, &bounds);
                let channel = if bound_transfer {
                    channel
                } else {
                    channel.without_transfer_bound()
                };
                let id = ChannelId {
                    group: gi,
                    channel: di,
                };
                // Two pairs whose maps are one function share one channel: the
                // point's value never reads which pair drew it, so the mixture
                // density is the same at the summed weight, and the one grid
                // pays one coverage floor instead of one per pair.
                if merge_maps {
                    match by_identity.entry(channel.map_identity()) {
                        Entry::Occupied(slot) => {
                            channel_members[*slot.get()].push(id);
                            continue;
                        }
                        Entry::Vacant(slot) => {
                            slot.insert(channels.len());
                        }
                    }
                }
                channel_samplers.push(ChannelSampler::of(&channel));
                channel_map_keys.push(channel.map_key());
                channels.push(Box::new(channel));
                channel_ids.push(id);
                channel_members.push(vec![id]);
            }
        }

        report_channel_maps(&channel_samplers);
        let pairs: usize = channel_members.iter().map(Vec::len).sum();
        if pairs != channels.len() {
            tracing::info!(
                "{} (group, diagram) channels share {} distinct phase-space maps",
                pairs,
                channels.len()
            );
        }
        // Each channel starts at its pairs' share, so the mixture density is the
        // unmerged uniform one.
        let mut combiner = ScaledMultiChannel::uniform(channels);
        if pairs != combiner.channels().len() {
            combiner.set_alphas(
                channel_members
                    .iter()
                    .map(|m| m.len() as f64 / pairs as f64)
                    .collect(),
            );
        }

        let final_masses = groups.groups()[0].final_masses();
        let n_out = final_masses.len();
        let s_had = sqrt_s_had * sqrt_s_had;
        // The cuts and any whole-state decay window bound τ (`tau_range`), and
        // the map covers every group's range; the incoming partons' masses raise
        // its floor to their production threshold.
        let initial_masses = groups.initial_masses();
        let threshold = initial_masses[0] + initial_masses[1];
        let one_body_tau = match final_masses[..] {
            [mass] => {
                let tau = mass * mass / s_had;
                if !(mass > threshold && tau < 1.0) {
                    return Err(ProtonError::OneBodyOutOfReach {
                        process: label(groups.groups()[0].diagram_set()),
                        mass,
                        sqrt_s: sqrt_s_had,
                        threshold,
                    });
                }
                Some(tau)
            }
            _ => None,
        };
        // A one-body `τ` is fixed whatever the cuts: they act on the momenta it
        // produces, through the filter, and bound no draw.
        let (tau_min, tau_max) = match one_body_tau {
            Some(tau) => (tau, tau),
            None => {
                let draw = shat_draw(groups, &filters, &group_filter, model, sqrt_s_had)?;
                if draw.open {
                    tracing::info!(
                        "{} has no lower bound on ŝ from the cuts and a cross section that is \
                         finite without one: √ŝ is drawn from {:.3e} GeV, and the part below \
                         is left out (under 1e-4 of the whole)",
                        label(groups.groups()[0].diagram_set()),
                        (draw.tau_min * s_had).sqrt()
                    );
                }
                let tau_min = draw.tau_min.max(threshold * threshold / s_had);
                (tau_min, draw.tau_max.max(tau_min))
            }
        };
        // A grid trained over another `τ` range would be replayed shifted: a range
        // that the pairs' masses start is part of every channel's map.
        let least = |bound: fn(&Cuts) -> f64| {
            filters
                .iter()
                .map(|c| bound(c))
                .fold(f64::INFINITY, f64::min)
        };
        let shat_min = least(Cuts::shat_min);
        if one_body_tau.is_none() && shat_min != least(Cuts::shat_min_by_mmll) {
            for key in &mut channel_map_keys {
                key.push_str(&format!(";shat>={shat_min:.6e}"));
            }
        }
        let tau_mixture = match (maps.tau, one_body_tau) {
            (TauMap::BreitWigner, None) => TauMixture::of(groups, model, s_had, tau_min, tau_max),
            _ => None,
        };
        if let Some(mix) = &tau_mixture {
            tracing::info!("tau: {}", mix.describe(s_had));
        }
        Ok(ProtonIntegrand {
            subs: amps.iter().map(SubprocessProto::fixed).collect(),
            groups,
            pdf,
            filter_mirrored,
            filters,
            group_filter,
            combiner,
            channel_ids,
            channel_members,
            channel_samplers,
            channel_map_keys,
            s_had,
            beams,
            initial_masses,
            tau_min,
            tau_max,
            ln_tau_range: (tau_max / tau_min).ln(),
            tau_mixture,
            one_body_tau,
            maps,
            lips_2pi: (2.0 * PI).powi(4 - 3 * n_out as i32),
            scales: EventScaleSource::constant(mu_f),
            scratch: ThreadLocal::new(),
            amp2_len: 0,
            amp2_alpha_s: None,
            scale_draw_fallbacks: AtomicU64::new(0),
            fault: OnceLock::new(),
            fault_stop: StopSignal::new(),
            survey_mean: 0.0,
            group_calibration: Vec::new(),
            group_alpha_s_power: Vec::new(),
            #[cfg(test)]
            sum_every_group: AtomicBool::new(false),
            #[cfg(test)]
            bucket_tally: BucketTally::default(),
            survey_iterations: Vec::new(),
            alpha_floor: Some(DEFAULT_ALPHA_FLOOR),
            vegas: VegasConfig::new(VEGAS_ALPHA_MAPPED),
            config_weights: None,
            alpha_s_dependent: false,
            vetoes: Vec::new(),
            pairings: groups
                .groups()
                .iter()
                .map(|g| {
                    g.pairing_split()
                        .map(|split| PairingAmplitudes::new(split, model))
                })
                .collect(),
            resonances: &[],
            #[cfg(any(test, feature = "extended-validation"))]
            madevent_mirrored_cut: false,
            share_offsets: share_offsets(groups.groups().iter().map(|g| g.evaluator().n_configs())),
            lines: None,
            bound_transfer,
            lane_width: LaneWidth::One,
            lane_combiner: LaneCombiner::none(),
        })
    }

    /// Draw an event's configuration only among those whose forced
    /// Breit–Wigner lines are inside their windows at the event's momenta, as
    /// [`FixedBeamIntegrand::use_resonances`](crate::hadronic::FixedBeamIntegrand::use_resonances)
    /// does; `resonances` holds one entry per group, or none.
    ///
    /// # Panics
    ///
    /// If `resonances` is neither empty nor one entry per group.
    pub fn use_resonances(&mut self, resonances: &'a [SubprocessResonances]) {
        assert!(
            resonances.is_empty() || resonances.len() == self.groups.groups().len(),
            "one resonance table per flavour group"
        );
        self.resonances = resonances;
    }

    /// This thread's evaluation context, forked from the integrand's own
    /// subprocesses the first time the thread evaluates a point.
    ///
    /// Setup takes `&mut self` and so runs before any of these exist; a fork
    /// therefore starts from the fully configured amplitudes.
    fn scratch(&self) -> &ProtonScratch<'a> {
        self.scratch.get_or(|| {
            let n_out = self.groups.groups()[0].final_masses().len();
            ProtonScratch {
                subs: self.subs.iter().map(SubprocessProto::bind).collect(),
                scale_buf: RefCell::new(Vec::with_capacity(n_out)),
                kept_clustering: RefCell::new(KeptClustering::default()),
                cm_buf: RefCell::new(Vec::with_capacity(2 + n_out)),
                lab_buf: RefCell::new(Vec::with_capacity(2 + n_out)),
                exchanged_lab_buf: RefCell::new(Vec::with_capacity(2 + n_out)),
                last_coupling: Cell::new((f64::NAN, f64::NAN)),
                amp2_buf: RefCell::new(vec![0.0; self.amp2_len]),
                group_proposal: RefCell::new(Vec::with_capacity(self.groups.groups().len())),
                group_scales: RefCell::new(Vec::with_capacity(self.groups.groups().len())),
                group_rewgt: RefCell::new(Vec::with_capacity(self.groups.groups().len())),
                group_records: RefCell::new(Vec::with_capacity(self.groups.groups().len())),
                group_histories: RefCell::new(Vec::with_capacity(self.groups.groups().len())),
                building_event: Cell::new(false),
                vetoed: bind_vetoes(&self.vetoes),
                census: CensusCell::default(),
                filter_passes: RefCell::new(vec![[1, 1]; self.filters.len()]),
                pairings: self
                    .pairings
                    .iter()
                    .map(|p| p.as_ref().map(PairingAmplitudes::bind))
                    .collect(),
                pairing_weights: RefCell::new(vec![[1.0, 1.0]; self.groups.groups().len()]),
                pairing_masks: RefCell::new(vec![[0, 0]; self.groups.groups().len()]),
                shares: ShareSplit::new(
                    self.configuration_share_count(),
                    self.line_slot_count(),
                    self.groups
                        .groups()
                        .iter()
                        .map(|g| g.evaluator().n_configs())
                        .max()
                        .unwrap_or(0),
                ),
                line_luminosity: RefCell::new(vec![0.0; self.line_slot_count()]),
                filter_seen: RefCell::new(vec![false; self.filters.len()]),
                lanes: lanes::LaneScratches::default(),
            }
        })
    }

    /// The parts [`value_in_channel_shared`](Self::value_in_channel_shared)
    /// splits a value into: per flavour group, in group order, one per
    /// integration configuration of the group's evaluator (the order `AMP2`
    /// takes) and one for the weight no configuration carried; then, under
    /// [`use_process_lines`](Self::use_process_lines), one per line slot.
    pub fn share_count(&self) -> usize {
        self.configuration_share_count() + self.line_slot_count()
    }

    /// The leading parts of [`share_count`](Self::share_count) that partition a
    /// value over the configurations.
    pub fn configuration_share_count(&self) -> usize {
        self.share_offsets.last().copied().unwrap_or(0)
    }

    /// Group `gi`'s first part in [`share_count`](Self::share_count)'s layout.
    pub fn share_offset(&self, gi: usize) -> usize {
        self.share_offsets[gi]
    }

    /// [`value_in_channel`](Self::value_in_channel), its value split over the
    /// configurations of every flavour group and added into `shares`
    /// ([`share_count`](Self::share_count) long).
    ///
    /// Each group's term, both beam orderings and every member's luminosity in
    /// it, is divided by MadEvent's enhancement weights of the group's matrix
    /// element at the point ([`enhancement_weights`]): the factor a grouped
    /// MadEvent channel multiplies each of its subprocesses' integrands by,
    /// `AMP2(CONFSUB(IPROC, c)) / Σ AMP2` over the subprocess's own
    /// configurations. The exchanged ordering's event is the sampled one
    /// rotated, at which every weight is the same.
    pub fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let sc = self.scratch();
        sc.shares.begin();
        let value = self.value_in_channel(channel, u);
        sc.shares.finish(value, shares);
        value
    }

    /// Record group `gi`'s `term` at `cm` in the thread's [`ShareSplit`].
    ///
    /// `amp2` is the group's `AMP2` where its matrix element was evaluated
    /// outside its scalar copy ([`BoundTerm`]), which then holds no evaluation
    /// at the point: only a group whose weights are its plain `AMP2` (no
    /// configuration cuts, no veto) is evaluated that way.
    fn split_term(
        &self,
        sc: &ProtonScratch<'a>,
        gi: usize,
        cm: &[V],
        term: f64,
        amp2: Option<&[f64]>,
    ) {
        let sub = &sc.subs[gi];
        let n = self.groups.groups()[gi].evaluator().n_configs();
        let cuts = self
            .config_weights
            .as_ref()
            .map(|sets| (&sets[gi], self.s_had));
        sc.shares
            .split(self.share_offsets[gi], n, term, |w| match amp2 {
                Some(amp2) => {
                    debug_assert!(cuts.is_none() && vetoed_of(&sc.vetoed, gi).is_none());
                    w.copy_from_slice(amp2);
                }
                None => enhancement_weights(vetoed_of(&sc.vetoed, gi), sub, cm, cuts, w),
            });
        self.count_in_lines(sc, gi, term, &sc.line_luminosity.borrow());
    }

    /// The points evaluated since the integrand was built or the census last
    /// cleared, every route a point takes to the cuts and the matrix element
    /// counted: how many, how many passed the cuts, and how many of those had
    /// weight.
    ///
    /// A thread's scratch carries its count, so discarding the scratches drops
    /// the counts with them; only setup does that.
    pub fn census(&mut self) -> PointCensus {
        self.scratch.iter_mut().map(|sc| sc.census.get()).sum()
    }

    /// Start [`census`](Self::census) over from zero.
    pub fn clear_census(&mut self) {
        for sc in self.scratch.iter_mut() {
            sc.census.clear();
        }
    }

    /// Evaluate each flavour group's matrix element as MadEvent does under a
    /// forbidden on-shell s-channel (`$`), as
    /// [`FixedBeamIntegrand::use_onshell_veto`] does a subprocess's: the direct
    /// and the mirrored term each with the marked propagators zeroed where their
    /// own argument puts them on their windows, and the scale's and the colour
    /// flow's configurations drawn from that matrix element's `AMP2`.
    ///
    /// `vetoes` holds one entry per group, in group order
    /// ([`crate::onshell::group_vetoes`]).
    ///
    /// [`FixedBeamIntegrand::use_onshell_veto`]: crate::hadronic::FixedBeamIntegrand::use_onshell_veto
    ///
    /// # Panics
    ///
    /// If `vetoes` is neither empty nor one entry per group, or a veto's
    /// configuration count is not its group's.
    pub fn use_onshell_veto(
        &mut self,
        vetoes: &'a [Option<OnShellVeto>],
        evaluated: &EvaluatedModel,
    ) {
        if vetoes.is_empty() {
            return;
        }
        assert_eq!(
            vetoes.len(),
            self.groups.groups().len(),
            "one on-shell veto entry per flavour group"
        );
        self.vetoes = vetoes
            .iter()
            .zip(&self.subs)
            .map(|(veto, sub)| {
                veto.as_ref()
                    .map(|v| VetoedAmplitudes::new(v, sub, evaluated))
            })
            .collect();
        for (pairings, veto) in self.pairings.iter_mut().zip(vetoes) {
            if let (Some(pairings), Some(veto)) = (pairings, veto) {
                pairings.use_onshell_veto(veto, evaluated);
            }
        }
        self.reset_scratch();
    }

    /// Discard every thread's evaluation context, so the next point forks a fresh
    /// one from the integrand's own subprocesses.
    ///
    /// Setup that changes what a subprocess evaluates — installing a scale
    /// prescription, moving the coupling — must run this, or a thread that has
    /// already evaluated a point would keep the amplitudes it forked before.
    fn reset_scratch(&mut self) {
        self.scratch.clear();
    }

    /// Take the renormalisation and per-beam factorisation scales — and the strong
    /// coupling `μR` implies — from the run card instead of the constant `μF`
    /// [`new`](Self::new) was given.
    ///
    /// `alpha_s` is the `AlphaS_*` metadata of the set the beams read their densities
    /// from. A card whose `pdlabel` delegates `αs` to LHAPDF is resolved from that
    /// tabulation, and refuses rather than falling back to a beta-function solve the
    /// densities were not fitted with.
    ///
    /// The channel forests the `-1` scale clusters against are derived per flavour
    /// group, from that group's own diagrams and external flavours — the groups of
    /// one process do not share a merge graph, and a sampling channel belongs to
    /// exactly one of them. A prescription that actually reads them is resolved
    /// once here on a sampled, cut-passing point, so a clustering this crate
    /// refuses stops the run at setup rather than at the first VEGAS point.
    pub fn use_run_card_scales(
        &mut self,
        model: &UFOModel,
        evaluated: &'a EvaluatedModel,
        card: &RunCard,
        alpha_s: Option<&AlphaSInfo>,
    ) -> Result<RunningCouplingReport, ProtonError> {
        let awareness = make_subs_scale_aware(&mut self.subs, evaluated);
        self.alpha_s_dependent = awareness.depends_on_alpha_s;
        // Unlike a fixed-beam run, the factorisation scale has a consumer whatever
        // the matrix element is made of, so the prescription is compiled even when
        // nothing moves with the strong coupling.
        let subprocesses: Vec<(&AmplitudeEvaluator, &[Diagram])> = self
            .groups
            .groups()
            .iter()
            .map(|g| (g.evaluator(), g.diagrams()))
            .collect();
        self.config_weights = compile_configuration_weights(&subprocesses, model, evaluated, card)?;
        let source = compile_scale_source(
            &subprocesses,
            model,
            evaluated,
            card,
            alpha_s,
            // The record reports `αs(μR)` on every run that has a strong coupling
            // to report, so it is built whether or not the matrix element moves
            // with it. At hadron beams that is the set's own tabulation wherever
            // `pdlabel` delegates the running to it.
            evaluated.alpha_s().is_some() || awareness.depends_on_alpha_s,
            // The closed forms honoured here are the ones a banked hadron-beam
            // run checks; a scale taken under any other would feed the parton
            // densities with nothing on the other side of it.
            ClosedForms::HadronBeams,
        )?;
        // Every pooled sampling channel has to name a channel of its own group's
        // forests: that pairing is the whole of how a drawn channel reaches the
        // cluster scale, and it is an index into a set built elsewhere.
        // The matched reweighting divides by `αs(μR)` and multiplies by `αs` at
        // each vertex's own scale, whatever the matrix element is made of.
        if source.rewgt_settings().is_some() && source.alpha_s().is_none() {
            return Err(HadronicError::MissingAlphaS.into());
        }
        if let Some(sets) = source.channels() {
            assert_eq!(sets.len(), self.groups.groups().len());
            for id in &self.channel_ids {
                assert!(
                    id.channel < sets[id.group].len(),
                    "sampling channel (group {}, channel {}) has no forest in a set of {}",
                    id.group,
                    id.channel,
                    sets[id.group].len()
                );
            }
        }
        if source.constant_scales().is_none() {
            self.probe_scale(&source)?;
        }
        let report = constant_scale_report(&mut self.subs, Some(&source), awareness);
        if source.draws_configuration() {
            let widest = self
                .groups
                .groups()
                .iter()
                .map(|g| g.evaluator().n_configs())
                .max()
                .unwrap_or(0);
            self.amp2_len = widest;
            self.amp2_alpha_s = report.alpha_s_ref;
        }
        self.scales = source;
        self.reset_scratch();
        // The powers first: the calibration's terms are formed the way the
        // run forms them.
        self.group_alpha_s_power = if self.scales.draws_configuration() {
            self.single_pass_powers(model)
        } else {
            Vec::new()
        };
        self.group_calibration = if self.scales.draws_configuration() {
            self.calibrate_group_draw()
        } else {
            Vec::new()
        };
        Ok(report)
    }

    /// Resolve the scale on the cut-passing points of a fixed pseudo-random draw,
    /// so a refusal that would otherwise surface mid-integration surfaces at
    /// setup.
    ///
    /// A vetoed point is not a refusal — it is one ordinary zero-weight point, as
    /// `reweight.f` treats it — so the probe steps over it and keeps drawing, and
    /// stops at the first point that resolves a scale. The one degenerate case it
    /// reports ([`ScaleProbeTally`]) is the factorisation floor's: enough
    /// cut-passing points fell below the floor and none resolved a scale, so the
    /// card's scale prescription puts its support below the densities' fitted
    /// range and the cross section is zero by construction. MadGraph has no such setup step and would integrate the
    /// card to zero; the refusal says why before anything is spent. Every other
    /// outcome lets the integration run and decide: a point vetoed by `xqcut` or
    /// on degenerate momenta says nothing about the floor, and fewer floor
    /// vetoes than the minimum is too little evidence to refuse on.
    ///
    /// The draws go round the sampling channels in turn, so one channel whose
    /// region the cuts or the matching mostly reject cannot stand for the card.
    fn probe_scale(&self, source: &EventScaleSource) -> Result<(), ProtonError> {
        use rand::Rng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(SCALE_PROBE_SEED);
        let ndim = self.channel_grid_ndim();
        let n_channels = self.channel_ids.len();
        let mut tally = ScaleProbeTally::default();
        for draw in 0..SCALE_PROBE_DRAWS {
            let channel = draw % n_channels;
            let u: Vec<f64> = (0..ndim).map(|_| rng.random::<f64>()).collect();
            // The probe asks whether any accepted point clears the floor, not how the
            // run samples. The logarithmic `τ` spreads its draws over the whole `ŝ`
            // range; a steeper map crowds them at `ŝ_min`, where a card that is only
            // partly below the floor would read as wholly below it.
            let m = self.map_point_with(TauMap::Log, &u);
            let pt = self
                .combiner
                .draw_in_channel_at(channel, m.sqrt_shat, &u[OUTER_NDIM..]);
            if !pt.momenta.iter().all(physical_outgoing) {
                continue;
            }
            let sc = self.scratch();
            self.build_frames(sc, &m, &pt.momenta);
            let lab = sc.lab_buf.borrow();
            if self.filters.iter().any(|c| c.pass(&lab)) {
                let resolved = self
                    .scales_of(sc, source, &lab, self.sampled_channel(channel))
                    .map_err(HadronicError::from)?;
                match resolved {
                    PointScales::Scales(_) => return Ok(()),
                    PointScales::Vetoed(veto) => tally.record(veto),
                }
            }
        }
        Ok(tally.verdict()?)
    }

    /// Lower support `ŝ_min/s` of the logarithmic τ map.
    pub fn tau_min(&self) -> f64 {
        self.tau_min
    }

    /// The spacelike-pole floor (GeV²) the peripheral channels were built with,
    /// the weakest of the groups' own cuts imply.
    #[cfg(test)]
    pub(crate) fn spacelike_floor(&self) -> f64 {
        use crate::phasespace::maps::ChannelBounds;
        UnionBounds(&self.filters).spacelike_floor()
    }

    /// Whether some group's cuts accept the lab-frame momenta `lab`.
    #[cfg(test)]
    pub(crate) fn any_group_passes(&self, lab: &[V]) -> bool {
        self.filters.iter().any(|c| c.pass(lab))
    }

    /// What the rule-based composition chose for each sampling channel, in channel
    /// order — the map kind and the propagator poles that shaped it.
    pub fn channel_samplers(&self) -> &[ChannelSampler] {
        &self.channel_samplers
    }

    /// Each sampling channel's
    /// [`DiagramChannel::map_key`](crate::phasespace::DiagramChannel::map_key), in
    /// channel order.
    pub(crate) fn channel_map_keys(&self) -> &[String] {
        &self.channel_map_keys
    }

    /// Which diagram of which group each sampling channel was first built from,
    /// in channel order — the name a per-channel grid is banked under.
    pub fn channel_ids(&self) -> &[ChannelId] {
        &self.channel_ids
    }

    /// Every `(group, diagram)` pair each sampling channel's map serves, in
    /// channel order: one pair unless several pairs' maps are the same function
    /// ([`DiagramChannel::map_identity`](crate::phasespace::DiagramChannel::map_identity)).
    pub(crate) fn channel_members(&self) -> &[Vec<ChannelId>] {
        &self.channel_members
    }

    /// The partonic system the outer coordinates `u[0], u[1]` map to — the `(τ, y)`
    /// map every channel term shares, with its Jacobian.
    ///
    /// Exposed so a pointwise oracle can drive the production map at pinned
    /// coordinates instead of reimplementing it; the integration reads the same
    /// function.
    pub fn outer_point(&self, u: &[f64]) -> OuterPoint {
        self.map_point(u)
    }

    /// The channels the integral is split across: one per distinct map among the
    /// diagrams of every group, pooled into a single mixture.
    pub fn channel_count(&self) -> usize {
        self.combiner.channels().len()
    }

    /// The current channel selection weights, in channel order.
    pub fn channel_alphas(&self) -> Vec<f64> {
        self.combiner.alphas().to_vec()
    }

    /// Install selection weights taken from a completed adaptation instead of
    /// re-surveyed — the exactness a replayed run needs, since `αⱼ` enters every
    /// channel's weight.
    ///
    /// # Panics
    ///
    /// If `alphas` is not one normalised set of positive weights per channel.
    pub fn set_channel_alphas(&mut self, alphas: Vec<f64>) {
        self.install_alphas(alphas);
    }

    /// Replace the selection weights of the scalar combiner and the lane one.
    fn install_alphas(&mut self, alphas: Vec<f64>) {
        self.lane_combiner.set_alphas(&alphas);
        self.combiner.set_alphas(alphas);
    }

    /// Evaluate an integration's points `width` at a time ([`LaneWidth`]),
    /// building the channel combiner at that width from `model`, the model the
    /// integrand was built against.
    pub fn set_lane_width(&mut self, width: LaneWidth, model: &EvaluatedModel) {
        self.lane_width = width;
        self.lane_combiner = LaneCombiner::new(
            width.lanes(),
            self.combiner.alphas(),
            &ProtonChannels {
                integrand: self,
                model,
            },
        );
    }

    /// Raise every selection weight [`adapt_alphas`](Self::adapt_alphas) settles
    /// on to at least `floor` and renormalise ([`floored_alphas`]);
    /// [`DEFAULT_ALPHA_FLOOR`] unless set, and `None` installs the survey's
    /// weights as they are. A survey that leaves no weight below the floor
    /// installs its weights bit for bit either way. Weights installed by
    /// [`set_channel_alphas`](Self::set_channel_alphas) are taken as given.
    pub fn set_alpha_floor(&mut self, floor: Option<f64>) {
        self.alpha_floor = floor;
    }

    /// The floor [`adapt_alphas`](Self::adapt_alphas) raises the surveyed
    /// weights to ([`set_alpha_floor`](Self::set_alpha_floor)).
    pub fn alpha_floor(&self) -> Option<f64> {
        self.alpha_floor
    }

    /// The coordinates one channel's grid is built over: the two outer `(τ, y)`
    /// coordinates followed by the channel's own `3n − 4`.
    pub fn channel_grid_ndim(&self) -> usize {
        OUTER_NDIM + self.combiner.channel_ndim()
    }

    /// The roles of channel `channel`'s grid coordinates: the outer `(τ, y)`,
    /// then the channel's own.
    pub fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        let mut roles = vec![CoordRole::Tau, CoordRole::Rapidity];
        roles.extend(self.combiner.channel_roles(channel));
        roles
    }

    /// The uniforms a point carries beyond its channel's grid coordinates: where
    /// the scale prescription draws a configuration, two (the configuration
    /// draw's and the flavour-group draw's, [`per_group_sum`](Self::per_group_sum)),
    /// and none otherwise.
    ///
    /// It is not a grid coordinate — the grids stay over
    /// [`channel_grid_ndim`](Self::channel_grid_ndim) exactly.
    pub fn scale_draw_ndim(&self) -> usize {
        2 * usize::from(self.scales.draws_configuration())
    }

    /// The full length of the coordinate slice a point is evaluated at: its
    /// channel's grid coordinates followed by
    /// [`scale_draw_ndim`](Self::scale_draw_ndim) trailing uniforms.
    pub fn point_ndim(&self) -> usize {
        self.channel_grid_ndim() + self.scale_draw_ndim()
    }

    /// Split a point's coordinates into the ones its maps consume and the trailing
    /// ones the scale prescription does.
    ///
    /// # Panics
    ///
    /// If `u` is not [`point_ndim`](Self::point_ndim) long. A driver that handed
    /// over only the grid's coordinates would silently drop the scale draw and
    /// evaluate every point in the sampler's own channel, which is a difference no
    /// cross section announces.
    fn split_point<'u, F>(&self, u: &'u [F]) -> (&'u [F], &'u [F]) {
        let grid_ndim = self.channel_grid_ndim();
        assert_eq!(
            u.len(),
            grid_ndim + self.scale_draw_ndim(),
            "a point is {} map coordinates and {} scale-draw uniforms",
            grid_ndim,
            self.scale_draw_ndim()
        );
        u.split_at(grid_ndim)
    }

    /// The damping exponent every channel's grid is built with.
    pub(crate) fn vegas_alpha(&self) -> f64 {
        self.vegas.alpha
    }

    /// The flavour groups this integrand sums.
    pub fn groups(&self) -> &'a FlavorGroups {
        self.groups
    }

    /// The strong coupling's source, once a run card installed one.
    pub fn alpha_s_source(&self) -> Option<&AlphaSSource> {
        self.scales.alpha_s()
    }

    /// The compiled per-event scale prescription this integrand runs.
    pub fn scale_source(&self) -> &EventScaleSource {
        &self.scales
    }

    /// Map a VEGAS point's outer coordinates to the partonic system.
    ///
    /// `τ` is drawn over `[τ_min, τ_max]` ([`tau_range`](crate::phasespace::maps::tau_range)) by the banked
    /// [`TauMap`]: the logarithmic `τ = τ_min^(1−u) τ_max^u` with
    /// `dτ/du = τ ln(τ_max/τ_min)`; the inverse-square
    /// `τ = 1/(1/τ_min − u(1/τ_min − 1/τ_max))` with
    /// `dτ/du = τ²(1/τ_min − 1/τ_max)`; or the Breit–Wigner mixture
    /// ([`TauMixture`]), whose `(dτ/du)/τ` is `1/(τ p(τ))` at the mixture's
    /// density `p`, and which is the logarithmic map where it has no pole in
    /// range. Every measure carries one power of `τ` that the `1/(x₁x₂)` of the
    /// luminosity cancels (the type's doc), so what enters the Jacobian is
    /// `(dτ/du)/τ`.
    fn map_point<F: Real>(&self, u: &[F]) -> OuterPoint<F> {
        self.map_point_with(self.maps.tau, u)
    }

    /// [`map_point`](Self::map_point) under a named `τ` map rather than the run's.
    ///
    /// A single outgoing particle of mass `M` fixes `τ = M²/s` whatever `u[0]`:
    /// `∫ dτ δ(τ s − M²) = 1/s` replaces `dτ/du`, so the Jacobian is
    /// `2 y_max/(τ s) = 2 y_max/M²`, in GeV⁻², and the one-body map's own weight
    /// is `1` ([`DiagramChannel`]). This is
    /// MadEvent's `sjac = 1/stot` with `τ = pmass(3)²/stot` (`genps.f`).
    fn map_point_with<F: Real>(&self, tau_map: TauMap, u: &[F]) -> OuterPoint<F> {
        let (tau_min, tau_max): (F, F) = (cast(self.tau_min), cast(self.tau_max));
        // `dτ/du` over `τ` of the drawn `τ`; `None` where `τ` is fixed.
        let (tau, dtau_du_over_tau) = match (self.one_body_tau, tau_map, &self.tau_mixture) {
            (Some(tau), ..) => (cast(tau), None),
            (None, TauMap::BreitWigner, Some(mix)) => {
                let (tau, d) = mix.draw(u[0]);
                (tau, Some(d))
            }
            (None, TauMap::Log | TauMap::BreitWigner, _) => (
                log_tau(tau_min, tau_max, u[0]),
                Some(cast(self.ln_tau_range)),
            ),
            (None, TauMap::InverseSquare, _) => {
                let (tau, d) = inverse_square_tau(tau_min, tau_max, u[0]);
                (tau, Some(d))
            }
        };
        outer_point(tau, dtau_du_over_tau, u[1], cast(self.s_had))
    }

    /// Fill the partonic-CM and lab-frame external momenta of one point: beams first,
    /// then the outgoing legs.
    ///
    /// The partonic-CM beams are on their own mass shells ([`partonic_beams`]).
    /// The lab frame is reached by MadEvent's `cm_rap`, the rapidity of the
    /// massless convolution's `x₁P₁ + x₂P₂`, as `passcuts` reads it: massless
    /// beams are then exactly `xᵢPᵢ`, and massive ones are their partonic-CM
    /// momenta boosted by it, at `ŝ = x₁x₂s` either way.
    fn build_frames(&self, sc: &ProtonScratch<'a>, m: &OuterPoint, out: &[V]) {
        let mut cm = sc.cm_buf.borrow_mut();
        cm.clear();
        cm.extend(partonic_beams(m.sqrt_shat, self.initial_masses));
        cm.extend_from_slice(out);

        let mut lab = sc.lab_buf.borrow_mut();
        lab.clear();
        lab_frame_into(
            [m.x1, m.x2],
            self.beams.energies(),
            self.initial_masses == [0.0, 0.0],
            &cm[..2],
            out,
            &mut lab,
        );
    }

    /// `1/F`, the inverse Møller flux of the two incoming partons at `√ŝ`:
    /// `1/(2λ^{1/2}(ŝ, m₁², m₂²))` (`genps.f`), which is `1/(2ŝ)` for massless
    /// partons. `None` below the incoming threshold `√ŝ ≤ m₁ + m₂`, where
    /// MadEvent's `one_tree` rejects the point (`jac = −5`) before any weight is
    /// formed.
    fn inverse_flux(&self, sqrt_shat: f64) -> Option<f64> {
        let (open, flux) = inverse_flux_value(self.initial_masses, sqrt_shat);
        open.then_some(flux)
    }

    /// The integrand at one point with the phase-space map's own weight left out:
    /// the `(τ, y)` Jacobian, the flux, the `2π` measure and the luminosity-weighted
    /// sum over groups. Zero where the cuts reject the lab-frame configuration or no
    /// group carries luminosity.
    ///
    /// Each group's term is evaluated at that group's own scales, left in the
    /// scratch's `group_scales` for [`event_in_channel`](Self::event_in_channel).
    fn shape(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        out: &[V],
        channel: usize,
        scale_u: &[f64],
    ) -> f64 {
        // Below the incoming threshold the point carries no weight before any
        // cut is read, as MadEvent's `one_tree` rejects it; the census counts it
        // with the points the cuts reject.
        let Some(flux) = self.inverse_flux(m.sqrt_shat) else {
            sc.census.rejected();
            return 0.0;
        };
        // A channel map that draws an invariant at its degenerate edge (a massless
        // pair at `s = 0`) builds its daughters at zero momentum, or, through a
        // singular boost, non-finite. The point lies on the boundary of phase space
        // and carries no weight there, but neither the cuts nor the scale
        // clustering read such momenta meaningfully, so it is zeroed before either.
        if !out.iter().all(physical_outgoing) {
            sc.census.degenerate();
            sc.census.rejected();
            return 0.0;
        }
        self.build_frames(sc, m, out);
        let cm = sc.cm_buf.borrow();
        let passes = self.cut_point(sc, m, &cm);
        if !passes {
            sc.census.rejected();
            return 0.0;
        }
        let acc = if self.scales.draws_configuration() {
            #[cfg(test)]
            if self.sum_every_group.load(Ordering::Relaxed) {
                let acc = self.per_group_sum_reference(sc, m, &cm, channel, scale_u);
                let value = if acc == 0.0 {
                    0.0
                } else {
                    m.jac * flux * self.lips_2pi * acc
                };
                sc.census.passed(value);
                return value;
            }
            self.per_group_sum(sc, m, &cm, channel, scale_u)
        } else {
            self.shared_scale_sum(sc, m, &cm, self.sampled_channel(channel))
        };
        let value = if acc == 0.0 {
            0.0
        } else {
            m.jac * flux * self.lips_2pi * acc
        };
        sc.census.passed(value);
        self.inject_fault();
        value
    }

    /// Cut the mirrored beam ordering where MadEvent 3.7.1 cuts it, so a cross
    /// section can be compared with a MadGraph reference at unequal beam
    /// energies. Test-side emulation of a MadGraph defect, which this crate keeps
    /// as a registered deviation: never a production mode.
    ///
    /// **The defect** (MadGraph at `b7687064`). Grouped MadEvent evaluates
    /// `passcuts` once per phase-space point, on the sampled momenta at the
    /// sampled `cm_rap = ½ ln(x₁E₁/(x₂E₂))` (`dsample.f:181`), before
    /// `select_grouping` picks the beam ordering (`dsample.f:222`); the mirror
    /// rotates the momenta, exchanges `x₁` and `x₂` and flips `CM_RAP` only
    /// afterwards (`super_auto_dsig_group_v4.inc:815-829`), and the `PASSCUTS`
    /// call there (`:835`) is commented out. A mirrored event is therefore cut
    /// on the configuration it was sampled from, not on the one it is written
    /// as: here, the mirror term takes the direct term's cut. At equal beams
    /// the two coincide; at `E₁ ≠ E₂` they differ by `ln(E₁/E₂)` in every
    /// rapidity.
    ///
    /// Cross section only: drawing an event from the integrand panics.
    #[cfg(any(test, feature = "extended-validation"))]
    pub fn emulate_madevent_mirrored_cut(&mut self) {
        self.madevent_mirrored_cut = true;
    }

    /// Evaluate every distinct cut filter on the point in the frame buffers,
    /// recording in the scratch which filters pass each ordering's event, and
    /// whether any does: a point is integrated wherever some group's cuts accept
    /// it, and each group's term carries its own filter's indicator on its own
    /// event. The exchanged event ([`exchanged_lab_into`](Self::exchanged_lab_into))
    /// is cut only by a filter some mirrored group reads.
    fn cut_point(&self, sc: &ProtonScratch<'a>, m: &OuterPoint, cm: &[V]) -> bool {
        let lab = sc.lab_buf.borrow();
        let mut exchanged = sc.exchanged_lab_buf.borrow_mut();
        let mut built = false;
        let mut passes = sc.filter_passes.borrow_mut();
        let mut any = false;
        for (k, (p, cuts)) in passes.iter_mut().zip(&self.filters).enumerate() {
            let direct = cuts.pass_pairings(&lab);
            let mirrored = if !self.filter_mirrored[k] {
                0
            } else if self.cuts_exchanged_as_sampled() {
                direct
            } else {
                if !built {
                    self.exchanged_lab_into([m.x1, m.x2], cm, &mut exchanged);
                    built = true;
                }
                cuts.pass_pairings(&exchanged)
            };
            *p = [direct, mirrored];
            any |= direct != 0 || mirrored != 0;
        }
        self.note_filters(sc, &passes);
        any
    }

    /// Whether the exchanged ordering is cut on the sampled configuration rather
    /// than on its own event ([`emulate_madevent_mirrored_cut`](Self::emulate_madevent_mirrored_cut)).
    #[cfg(any(test, feature = "extended-validation"))]
    fn cuts_exchanged_as_sampled(&self) -> bool {
        self.madevent_mirrored_cut
    }

    /// Whether the exchanged ordering is cut on the sampled configuration rather
    /// than on its own event: never, outside the test-side emulation.
    #[cfg(not(any(test, feature = "extended-validation")))]
    fn cuts_exchanged_as_sampled(&self) -> bool {
        false
    }

    /// The exchanged ordering's event ([`exchange_into`]) in the frame the cuts
    /// read, from the sampled fractions `x` and partonic-CM momenta `cm`: the
    /// partonic configuration rotated with its beams exchanged, boosted at
    /// MadEvent's `cm_rap` for beam 1 carrying `x₂` and beam 2 carrying `x₁`,
    /// `½ ln(x₂E₁/(x₁E₂))`. Massless beams are then exactly `x₂P₁` and `x₁P₂`.
    /// At equal beam energies this is the sampled lab frame rotated.
    fn exchanged_lab_into(&self, x: [f64; 2], cm: &[V], out: &mut Vec<V>) {
        exchanged_lab_frame_into(
            x,
            self.beams.energies(),
            self.initial_masses == [0.0, 0.0],
            cm,
            out,
        );
    }

    /// Whether group `gi`'s cuts accept the point last cut, in either beam
    /// ordering ([`cut_point`](Self::cut_point)).
    fn group_passes(&self, sc: &ProtonScratch<'a>, gi: usize) -> bool {
        let [direct, mirrored] = self.group_cut(sc, gi);
        direct || mirrored
    }

    /// Group `gi`'s cut indicator on each ordering's event, `[direct, mirrored]`,
    /// at the point last cut.
    fn group_cut(&self, sc: &ProtonScratch<'a>, gi: usize) -> [bool; 2] {
        cut_indicators::<f64>(sc.filter_passes.borrow()[self.group_filter[gi]])
    }

    /// Group `gi`'s pairing weights `[direct, mirrored]` at the point last cut,
    /// at the partonic-CM momenta `cm` and the coupling `sub` is at: the share of
    /// its `|M|²` carried by the pairings whose filters accept each ordering's
    /// event ([`crate::pairing`]), formed from the amplitudes a `$` veto leaves.
    /// `None` for a group whose filter is not pairing-weighted.
    ///
    /// Both orderings read the sampled point's pairing amplitudes, as they read
    /// its `|M|²`: the exchanged event is that configuration rotated.
    fn pairing_weights(
        &self,
        sc: &ProtonScratch<'a>,
        gi: usize,
        sub: &BoundSubprocess<'a>,
        cm: &[V],
    ) -> Option<[f64; 2]> {
        let pairings = sc.pairings.get(gi)?.as_ref()?;
        let masks = sc.filter_passes.borrow()[self.group_filter[gi]];
        let weights = pairings.weights(masks, sub, cm);
        sc.pairing_weights.borrow_mut()[gi] = weights;
        sc.pairing_masks.borrow_mut()[gi] = masks;
        Some(weights)
    }
    /// Group `gi`'s `[direct, mirrored]` luminosities with the ordering whose
    /// event its cuts reject zeroed.
    fn cut_luminosities(&self, sc: &ProtonScratch<'a>, gi: usize, lumi: [f64; 2]) -> [f64; 2] {
        cut_ordering_luminosities(self.group_cut(sc, gi), lumi)
    }

    /// The luminosity-weighted sum over groups where every group reads the same
    /// scales: a constant prescription, or one of `setscales.f`'s closed forms,
    /// neither of which reads an integration configuration.
    fn shared_scale_sum(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        cm: &[V],
        channel: SampledChannel,
    ) -> f64 {
        let n_groups = self.groups.groups().len();
        // A point whose factorisation scale fell below the floor carries no
        // weight, and returning here is before both of the things that follow:
        // the coupling is not moved for a point that contributes nothing, and the
        // parton densities are not queried below roughly their own grid's lowest
        // tabulated `Q`, which is most of why the floor sits where it does.
        let scales = self.event_scales_in(sc, channel);
        {
            let mut out = sc.group_scales.borrow_mut();
            out.clear();
            // An ordering whose event the group's cuts reject carries no weight
            // here. The exchanged event's scales are the sampled ones with the
            // beams' factorisation scales exchanged: MadEvent evaluates the
            // prescription once, on the sampled momenta, and reads `Q2FACT(1)`
            // for the representative's first parton in either ordering.
            out.extend((0..n_groups).map(|gi| {
                let [direct, mirrored] = self.group_cut(sc, gi);
                [
                    scales.filter(|_| direct),
                    scales.filter(|_| mirrored).map(exchanged_scales),
                ]
            }));
            let mut factors = sc.group_rewgt.borrow_mut();
            factors.clear();
            factors.resize(n_groups, [None, None]);
            let mut records = sc.group_records.borrow_mut();
            records.clear();
            records.resize(n_groups, [None, None]);
            let mut histories = sc.group_histories.borrow_mut();
            histories.clear();
            histories.resize(n_groups, [None, None]);
        }
        let Some(scales) = scales else {
            return 0.0;
        };
        self.apply_scale(sc, scales.mu_r);

        // Two density readings for the whole point: every group reads `x·f` at
        // the same two `(x, μ²_F)`, and differs only in which flavours it picks
        // out of them.
        let [f1, f2] = beam_rows(self.pdf, m.x1, m.x2, scales.mu_f);

        let mut acc = 0.0;
        for (gi, (g, sub)) in self.groups.groups().iter().zip(&sc.subs).enumerate() {
            if self.group_passes(sc, gi) {
                let term = self.group_term(sc, gi, g, sub, cm, &f1, &f2);
                if sc.shares.active() {
                    self.split_term(sc, gi, cm, term, None);
                }
                acc += term;
            }
        }
        acc
    }

    /// The luminosity-weighted sum over groups where the scale is clustered in an
    /// integration configuration, estimated from one group drawn per point.
    ///
    /// Each group's term is [`drawn_group_term`](Self::drawn_group_term): the
    /// group draws its own configuration `∝ AMP2_c` from the first trailing
    /// uniform, clusters in it, reads its parton densities at its own `μF` and
    /// moves its coupling to its own `μR`. Rather than every group's term, one
    /// group `g` is drawn from the second trailing uniform with probability
    /// `q_g` ([`group_proposal`](Self::group_proposal)), and the point's value
    /// is its term over `q_g`: discrete importance sampling over the groups, as
    /// MadEvent selects one (configuration, subprocess, mirror) term by its
    /// parton luminosity and weights the event by `SUMPROB/SELPROC`
    /// (`super_auto_dsig_group_v4.inc`). Its expectation over the draw is the
    /// sum over groups for any `q` that is positive wherever a term can be,
    /// which the proposal's defensive share guarantees for every group the cuts
    /// accept; only the variance depends on how well `q` follows the terms.
    ///
    /// Only the drawn group is clustered in its `AMP2` configuration and has
    /// its matrix element evaluated, and only its scales, reweighting factors,
    /// matched record and clustering are left in the scratch: an event's other
    /// groups carry none, so [`select_event`](Self::select_event) labels it with
    /// the drawn group. The pair (point, group) is distributed `∝` the group's
    /// term after unweighting, since the draw's `q_g` cancels against the
    /// weight's `1/q_g`.
    fn per_group_sum(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        cm: &[V],
        channel: usize,
        scale_u: &[f64],
    ) -> f64 {
        let &[v, w] = scale_u else {
            panic!("a configuration-drawing prescription takes two trailing uniforms")
        };
        self.reset_group_slots(sc);
        let Some((gi, p)) = self.draw_group(sc, m, cm, w) else {
            return 0.0;
        };
        self.drawn_group_value(sc, m, cm, channel, (gi, p), v, None)
    }

    /// Clear every group's scales, records, clusterings and reweighting
    /// factors in the scratch, ahead of a point's drawn term.
    fn reset_group_slots(&self, sc: &ProtonScratch<'a>) {
        let n = self.groups.groups().len();
        reset_slots(&mut sc.group_scales.borrow_mut(), n);
        reset_slots(&mut sc.group_records.borrow_mut(), n);
        reset_slots(&mut sc.group_histories.borrow_mut(), n);
        reset_slots(&mut sc.group_rewgt.borrow_mut(), n);
    }

    /// The group [`per_group_sum`](Self::per_group_sum) draws at the point
    /// with `w`, and its probability, or `None` where no group can carry
    /// weight. Reads the point's cut words and nothing it changes.
    fn draw_group(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        cm: &[V],
        w: f64,
    ) -> Option<(usize, f64)> {
        let mut q = sc.group_proposal.borrow_mut();
        self.group_proposal(sc, m, cm, &mut q);
        let gi = select_index(&q, w)?;
        Some((gi, q[gi] / q.iter().sum::<f64>()))
    }

    /// The point's value through drawn group `gi`, drawn with probability
    /// `p`: its term over `p`, split over the group's configurations when the
    /// shares are on. `bound` carries the group's matrix element and `AMP2`
    /// where they were evaluated outside its scalar copy.
    #[allow(clippy::too_many_arguments)]
    fn drawn_group_value(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        cm: &[V],
        channel: usize,
        (gi, p): (usize, f64),
        v: f64,
        bound: Option<BoundTerm<'_>>,
    ) -> f64 {
        let term = self.drawn_group_term(sc, m, cm, channel, gi, v, bound);
        if term == 0.0 {
            return 0.0;
        }
        let value = term / p;
        if sc.shares.active() {
            self.split_term(sc, gi, cm, value, bound.map(|b| b.amp2));
        }
        value
    }

    /// Group `gi`'s term of [`per_group_sum`](Self::per_group_sum) at the
    /// point, `avg_g · (L_g^direct Θ + L_g^mirror Θ) · |M_g|²`, with its
    /// configuration drawn from `v`; its scales, reweighting factors, matched
    /// record and clustering are written into the scratch's slots for `gi`.
    ///
    /// A group the cuts reject or whose matrix element vanishes at the card
    /// carries no weight and is not clustered: its members joined on `0 = 0`,
    /// so the representative's diagrams need not be theirs. MadEvent clusters
    /// each subprocess on its own diagrams and weights it by its `|M|² = 0`.
    ///
    /// `bound`, where given, is the group's matrix element and `AMP2` at the
    /// configuration draw's coupling, evaluated elsewhere at this point's
    /// momenta: the term takes them in place of its own evaluation. Only a
    /// group on the single-evaluation path takes it.
    #[allow(clippy::too_many_arguments)]
    fn drawn_group_term(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        cm: &[V],
        channel: usize,
        gi: usize,
        v: f64,
        bound: Option<BoundTerm<'_>>,
    ) -> f64 {
        let g = &self.groups.groups()[gi];
        let sub = &sc.subs[gi];
        if g.vanishes() || !self.group_passes(sc, gi) {
            return 0.0;
        }
        let [cut_direct, cut_mirrored] = self.group_cut(sc, gi);
        let mirrored = cut_mirrored && g.has_mirror();
        let fallback = self.group_fallback(channel, gi);
        // One evaluation where the group allows it: the matrix element at the
        // configuration draw's coupling, the configuration weights read off
        // the same evaluation, and the term's coupling applied as a power.
        let single = self.group_alpha_s_power.get(gi).copied().flatten();
        debug_assert!(
            bound.is_none() || single.is_some(),
            "a bound term on a group off the single-evaluation path"
        );
        let (drawn, bound_m2) = match single {
            Some(n) => {
                let m2 = match bound {
                    Some(b) => b.m2,
                    None => {
                        if let Some(alpha_s) = self.amp2_alpha_s {
                            sub.set_alpha_s(alpha_s);
                        }
                        sub.eval_m2(cm)
                    }
                };
                let mut buf = sc.amp2_buf.borrow_mut();
                let amp2 = &mut buf[..g.evaluator().n_configs()];
                match bound {
                    Some(b) => amp2.copy_from_slice(b.amp2),
                    None => sub.filled_amp2(amp2),
                }
                (
                    self.select_configuration(sc, cm, fallback, v, amp2),
                    Some((m2, n)),
                )
            }
            None => (self.scale_channel(sc, cm, fallback, v), None),
        };
        // A term whose factorisation scale fell below the floor carries no
        // weight, and the densities are not read there.
        let Some((scales, history, record)) = self.term_at(sc, cm, drawn) else {
            return 0.0;
        };
        // The matched reweighting of each member. The exchanged event's
        // clustering is the sampled one with every parton at its own
        // fraction, so a mirrored member's factor is its direct one.
        let direct_rewgt = history
            .as_ref()
            .map(|h| self.member_rewgts(gi, g, h, [m.x1, m.x2]));
        let mirrored_rewgt = direct_rewgt
            .as_ref()
            .filter(|_| mirrored)
            .map(|direct| g.mirrored_rewgts(direct));
        let f = beam_rows(self.pdf, m.x1, m.x2, scales.mu_f);
        let lumi = [
            if cut_direct {
                term_luminosity(g, &f, BeamOrdering::Direct, direct_rewgt.as_deref())
            } else {
                0.0
            },
            if mirrored {
                term_luminosity(g, &f, BeamOrdering::Exchanged, mirrored_rewgt.as_deref())
            } else {
                0.0
            },
        ];
        let mut term = 0.0;
        let mut pairing = [1.0; 2];
        if lumi != [0.0, 0.0] {
            term = match bound_m2 {
                // No pairing weights and no marked lines on this path.
                Some((m2, n)) => {
                    let ratio = match (self.running_alpha_s(sc, scales.mu_r), self.amp2_alpha_s) {
                        (Some(alpha_s), Some(bound)) => (alpha_s / bound).powi(n),
                        _ => 1.0,
                    };
                    (lumi[0] + lumi[1]) * (m2 * ratio)
                }
                None => {
                    self.apply_scale_to(sc, sub, scales.mu_r);
                    let weights = self.pairing_weights(sc, gi, sub, cm);
                    if let Some(w) = weights {
                        pairing = w;
                    }
                    let luminosity = match weights {
                        Some([w_direct, w_mirrored]) => lumi[0] * w_direct + lumi[1] * w_mirrored,
                        None => lumi[0] + lumi[1],
                    };
                    luminosity * vetoed_m2(vetoed_of(&sc.vetoed, gi), sub, cm)
                }
            };
        }
        if self.mixes_lines(gi) {
            let orderings = [
                (cut_direct, pairing[0], direct_rewgt.as_deref()),
                (mirrored, pairing[1], mirrored_rewgt.as_deref()),
            ]
            .map(|(open, weight, rewgt)| OrderingLuminosity {
                open,
                weight,
                rewgt,
            });
            self.record_line_luminosity(sc, gi, g, [&f[0], &f[1]], orderings);
        }
        sc.group_scales.borrow_mut()[gi] = [
            cut_direct.then_some(scales),
            mirrored.then_some(exchanged_scales(scales)),
        ];
        if sc.building_event.get() {
            sc.group_records.borrow_mut()[gi] = [
                record.clone().filter(|_| cut_direct),
                record.filter(|_| mirrored),
            ];
            sc.group_histories.borrow_mut()[gi] = [
                history.clone().filter(|_| cut_direct),
                history.filter(|_| mirrored),
            ];
        }
        sc.group_rewgt.borrow_mut()[gi] = [direct_rewgt.filter(|_| cut_direct), mirrored_rewgt];
        g.spin_color_average() * term
    }

    /// The channel group `gi` keeps where its configuration draw finds no
    /// probability: its own diagram of the sampling channel where the channel
    /// was built from one, its first configuration otherwise.
    fn group_fallback(&self, channel: usize, gi: usize) -> SampledChannel {
        SampledChannel {
            group: gi,
            channel: self.channel_members[channel]
                .iter()
                .find(|id| id.group == gi)
                .map_or(0, |id| id.channel),
        }
    }

    /// The probability [`per_group_sum`](Self::per_group_sum) draws each
    /// group with at this point, written into `q` (normalised, one entry per
    /// group): a prior on the group's term that evaluates no matrix element.
    ///
    /// Each group the cuts accept is weighted by its raw prior
    /// ([`group_prior`](Self::group_prior)) times its calibration factor
    /// ([`group_calibration`](Self::group_calibration)), the build-time ratio
    /// of its terms to its raw prior, which carries what the luminosity alone
    /// cannot: how large the group's matrix element is. A share
    /// [`DEFENSIVE_GROUP_SHARE`] of the probability is spread evenly over the
    /// accepted groups, so every group whose term can be nonzero is drawn with
    /// positive probability even where its prior or its calibration is zero;
    /// that is what keeps the estimator unbiased. A group the cuts reject, or
    /// whose matrix element vanishes at the card, has no term and gets zero.
    fn group_proposal(&self, sc: &ProtonScratch<'a>, m: &OuterPoint, cm: &[V], q: &mut Vec<f64>) {
        let accepted = self.group_prior(sc, m, cm, q);
        if accepted == 0 {
            return;
        }
        if !self.group_calibration.is_empty() {
            for (qi, c) in q.iter_mut().zip(&self.group_calibration) {
                *qi *= c;
            }
        }
        let total: f64 = q.iter().sum();
        let even = 1.0 / accepted as f64;
        let prior = if total > 0.0 && total.is_finite() {
            1.0 - DEFENSIVE_GROUP_SHARE
        } else {
            0.0
        };
        let groups = self.groups.groups();
        for (gi, qi) in q.iter_mut().enumerate() {
            *qi = if !groups[gi].vanishes() && self.group_passes(sc, gi) {
                prior * *qi / total.max(f64::MIN_POSITIVE) + (1.0 - prior) * even
            } else {
                0.0
            };
        }
    }

    /// Each group's raw prior at the point, written into `q`, and the number of
    /// groups the cuts accept: the spin-colour-averaged, symmetry-weighted
    /// parton luminosity in the orderings its cuts accept, with no matched
    /// reweighting; MadEvent's `SELPROC` is the same luminosity. Every group's
    /// densities are read at one set of scales, the first accepted group's
    /// clustered without `AMP2` in its first configuration: one clustering per
    /// point, where a clustering per group cost more than the draw saved.
    /// Zero for a group the cuts reject or whose matrix element vanishes, and
    /// for every group where that one clustering is vetoed.
    ///
    /// Nothing in it reads the sampling channel, so the same uniforms draw the
    /// same group in every channel: a merged channel's value stays the sum of
    /// the unmerged ones it replaces.
    fn group_prior(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        cm: &[V],
        q: &mut Vec<f64>,
    ) -> usize {
        q.clear();
        let groups = self.groups.groups();
        let open = |gi: usize| !groups[gi].vanishes() && self.group_passes(sc, gi);
        let scales = (0..groups.len()).find(|&gi| open(gi)).and_then(|gi| {
            self.quiet_scales(
                sc,
                cm,
                SampledChannel {
                    group: gi,
                    channel: 0,
                },
            )
        });
        let rows = scales.map(|s| beam_rows(self.pdf, m.x1, m.x2, s.mu_f));
        let mut accepted = 0_usize;
        for (gi, g) in groups.iter().enumerate() {
            if !open(gi) {
                q.push(0.0);
                continue;
            }
            accepted += 1;
            let Some(f) = &rows else {
                q.push(0.0);
                continue;
            };
            let [cut_direct, cut_mirrored] = self.group_cut(sc, gi);
            let direct = if cut_direct {
                term_luminosity(g, f, BeamOrdering::Direct, None)
            } else {
                0.0
            };
            let mirrored = if cut_mirrored && g.has_mirror() {
                term_luminosity(g, f, BeamOrdering::Exchanged, None)
            } else {
                0.0
            };
            q.push(g.spin_color_average() * (direct + mirrored));
        }
        accepted
    }

    /// Per flavour group, whether its drawn term can take its configuration
    /// weights and its matrix element from one evaluation, and the power of
    /// `αs` that moves that `|M|²` to the term's coupling.
    ///
    /// `Some(n)` where every one of these holds, `None` otherwise:
    /// * the configuration draw reads the group's own `AMP2` (not MadEvent's
    ///   channel-cut weights), at a known coupling where the coupling runs;
    /// * the group has no marked lines (no vetoed part-amplitude, whose `|M|²`
    ///   is another evaluation) and no pairing weights (which read the
    ///   amplitudes at the term's coupling);
    /// * moving the coupling only scales its pools by powers of `G`
    ///   ([`SubprocessProto::rescales_by_powers`]), and every diagram of the
    ///   group carries the same QCD order `n`, so `|M|² ∝ G²ⁿ ∝ αsⁿ`. A group
    ///   whose amplitude does not depend on `αs` takes `n = 0`.
    ///
    /// Decided per group when the prescription is installed, never per point.
    fn single_pass_powers(&self, model: &UFOModel) -> Vec<Option<i32>> {
        self.groups
            .groups()
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                if self.config_weights.is_some()
                    || self.vetoes.get(gi).is_some_and(Option::is_some)
                    || self.pairings.get(gi).is_some_and(Option::is_some)
                    || !self.subs[gi].rescales_by_powers()
                {
                    return None;
                }
                if !self.alpha_s_dependent {
                    return Some(0);
                }
                self.amp2_alpha_s?;
                let mut orders = g
                    .diagram_set()
                    .diagrams
                    .iter()
                    .map(|d| crate::coupling::cluster::configs::qcd_order(d, model));
                let n = orders.next()?;
                orders
                    .all(|o| o == n)
                    .then(|| i32::try_from(n).ok())
                    .flatten()
            })
            .collect()
    }

    /// The group draw's calibration factors: per group, `Σ f_g / Σ p_g` over a
    /// fixed set of [`GROUP_CALIBRATION_POINTS`] cut-passing points, `f_g` the
    /// group's term ([`drawn_group_term`](Self::drawn_group_term)) and `p_g`
    /// its raw prior ([`group_prior`](Self::group_prior)); empty where no point
    /// passed.
    ///
    /// The points are drawn from [`GROUP_CALIBRATION_SEED`] through the run's
    /// own maps, round-robin over the sampling channels, and read nothing but
    /// the integrand's own inputs, so every build of the same integrand,
    /// `integrate`'s and `generate`'s alike, draws with the same probabilities.
    /// The factors only shape the draw: any of them leaves the estimator
    /// unbiased, and the calibration's own variance only moves its variance.
    ///
    /// The per-group configuration draws it makes are not the run's, so the
    /// fallback count they add is taken back out.
    fn calibrate_group_draw(&self) -> Vec<f64> {
        // The calibration is one sequential draw, so one set of carried jet
        // memos over it is fixed by its seed.
        with_tile_memos(|| self.calibrate_group_draw_in_scope())
    }

    fn calibrate_group_draw_in_scope(&self) -> Vec<f64> {
        if self.groups.groups().len() < 2 || self.channel_ids.is_empty() {
            return Vec::new();
        }
        let fallbacks = self.scale_draw_fallbacks.load(Ordering::Relaxed);
        let pairs = self.calibration_pairs();
        let accepted = pairs[0].len();
        self.scale_draw_fallbacks
            .store(fallbacks, Ordering::Relaxed);
        if accepted == 0 {
            return Vec::new();
        }
        let factors: Vec<CalibrationFactor> = pairs
            .iter()
            .map(|pair| CalibrationFactor::of(pair))
            .collect();
        let summary = CalibrationSummary::of(&factors);
        tracing::info!(
            "group draw calibration over {accepted} points: {} of {} groups calibrated, {} \
             drawn by the {:.0}% defensive share alone (fewer than \
             {GROUP_CALIBRATION_MIN_TERMS} nonzero terms), {} of them with no nonzero term",
            summary.trusted,
            summary.groups,
            summary.defensive_only,
            100.0 * DEFENSIVE_GROUP_SHARE,
            summary.never_nonzero,
        );
        factors
            .iter()
            .enumerate()
            .map(|(gi, &factor)| {
                tracing::debug!(
                    "group {gi} ({}) draw calibration: factor {:.4e} ± {:.1}% over {} nonzero \
                     terms{}",
                    self.groups.groups()[gi].diagram_set().label(),
                    factor.ratio,
                    100.0 * factor.rel_error,
                    factor.nonzero,
                    if factor.trusted() {
                        ""
                    } else {
                        " (untrusted: defensive share only)"
                    }
                );
                if factor.trusted() {
                    factor.ratio
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// The scales clustered in `channel` at the partonic CM `cm` for the
    /// group proposal, or `None` where the clustering vetoes the point or
    /// fails. Nothing is recorded: the proposal is a prior, and a clustering
    /// it reads is not one the point's weight is taken at, so neither a veto
    /// nor a failure here is the point's. The one exception is a jet count the
    /// restricted clustering cannot reach, which says the channel's memo does
    /// not hold one count: that stops the run, as it does in a term.
    fn quiet_scales(
        &self,
        sc: &ProtonScratch<'a>,
        cm: &[V],
        channel: SampledChannel,
    ) -> Option<EventScales> {
        let mut buf = sc.scale_buf.borrow_mut();
        buf.clear();
        buf.extend(cm[2..].iter().map(components));
        match self.scales.point_scales_keeping(
            [components(&cm[0]), components(&cm[1])],
            &buf,
            channel,
            &mut sc.kept_clustering.borrow_mut(),
        ) {
            Ok(PointScales::Scales(scales)) => Some(scales),
            Err(e @ ScaleError::Clustering(ScaleRefusal::JetCountUnreachable)) => {
                self.record_fault(SampledPointFault::Scale(e));
                None
            }
            _ => None,
        }
    }

    /// Every flavour group's term summed at the point: the estimator
    /// [`per_group_sum`](Self::per_group_sum) draws one term of. The definition
    /// the drawn estimator is checked against, kept as the sum it replaced
    /// rather than built from its helpers, so the two cannot drift together.
    #[cfg(test)]
    fn per_group_sum_reference(
        &self,
        sc: &ProtonScratch<'a>,
        m: &OuterPoint,
        cm: &[V],
        channel: usize,
        scale_u: &[f64],
    ) -> f64 {
        let &[v, _] = scale_u else {
            panic!("a configuration-drawing prescription takes two trailing uniforms")
        };
        let mut out = sc.group_scales.borrow_mut();
        out.clear();
        let mut factors = sc.group_rewgt.borrow_mut();
        factors.clear();
        let mut records = sc.group_records.borrow_mut();
        records.clear();
        let mut histories = sc.group_histories.borrow_mut();
        histories.clear();
        let mut rows: Option<([f64; 2], [FlavorRow; 2])> = None;
        let mut rows_at = |mu_f: [f64; 2]| match rows {
            Some((at, r)) if at == mu_f => r,
            _ => {
                let r = beam_rows(self.pdf, m.x1, m.x2, mu_f);
                rows = Some((mu_f, r));
                r
            }
        };
        let mut acc = 0.0;
        for (gi, (g, sub)) in self.groups.groups().iter().zip(&sc.subs).enumerate() {
            // A group whose cuts reject the point carries no weight and is not
            // clustered there. Nor is a group whose matrix element vanishes at
            // the card: its members joined on `0 = 0`, so the representative's
            // diagrams need not be theirs, and reading a member's flavours onto
            // the representative's clustering can build a vertex none of its
            // own diagrams has. MadEvent clusters each subprocess on its own
            // diagrams and weights it by its `|M|² = 0`; nothing it records
            // depends on that clustering.
            if g.vanishes() || !self.group_passes(sc, gi) {
                out.push([None, None]);
                records.push([None, None]);
                histories.push([None, None]);
                factors.push([None, None]);
                continue;
            }
            let [cut_direct, cut_mirrored] = self.group_cut(sc, gi);
            let mirrored = cut_mirrored && g.has_mirror();
            let fallback = SampledChannel {
                group: gi,
                channel: self.channel_members[channel]
                    .iter()
                    .find(|id| id.group == gi)
                    .map_or(0, |id| id.channel),
            };
            let drawn = self.scale_channel(sc, cm, fallback, v);
            // A term whose factorisation scale fell below the floor carries no
            // weight, and the densities are not read there.
            let Some((scales, history, record)) = self.term_at(sc, cm, drawn) else {
                out.push([None, None]);
                records.push([None, None]);
                histories.push([None, None]);
                factors.push([None, None]);
                continue;
            };
            // The matched reweighting of each member. The exchanged event's
            // clustering is the sampled one with every parton at its own
            // fraction, so a mirrored member's factor is its direct one.
            let direct_rewgt = history
                .as_ref()
                .map(|h| self.member_rewgts(gi, g, h, [m.x1, m.x2]));
            let mirrored_rewgt = direct_rewgt
                .as_ref()
                .filter(|_| mirrored)
                .map(|direct| g.mirrored_rewgts(direct));
            let f = rows_at(scales.mu_f);
            let lumi = [
                if cut_direct {
                    term_luminosity(g, &f, BeamOrdering::Direct, direct_rewgt.as_deref())
                } else {
                    0.0
                },
                if mirrored {
                    term_luminosity(g, &f, BeamOrdering::Exchanged, mirrored_rewgt.as_deref())
                } else {
                    0.0
                },
            ];
            let mut term = 0.0;
            if lumi != [0.0, 0.0] {
                self.apply_scale_to(sc, sub, scales.mu_r);
                let weights = self.pairing_weights(sc, gi, sub, cm);
                if self.mixes_lines(gi) {
                    let w = weights.unwrap_or([1.0; 2]);
                    let orderings = [
                        (cut_direct, w[0], direct_rewgt.as_deref()),
                        (mirrored, w[1], mirrored_rewgt.as_deref()),
                    ]
                    .map(|(open, weight, rewgt)| OrderingLuminosity {
                        open,
                        weight,
                        rewgt,
                    });
                    self.record_line_luminosity(sc, gi, g, [&f[0], &f[1]], orderings);
                }
                let luminosity = match weights {
                    Some([w_direct, w_mirrored]) => lumi[0] * w_direct + lumi[1] * w_mirrored,
                    None => lumi[0] + lumi[1],
                };
                term = luminosity * vetoed_m2(vetoed_of(&sc.vetoed, gi), sub, cm);
            }
            out.push([
                cut_direct.then_some(scales),
                mirrored.then_some(exchanged_scales(scales)),
            ]);
            records.push([
                record.clone().filter(|_| cut_direct),
                record.filter(|_| mirrored),
            ]);
            histories.push([
                history.clone().filter(|_| cut_direct),
                history.filter(|_| mirrored),
            ]);
            factors.push([direct_rewgt.filter(|_| cut_direct), mirrored_rewgt]);
            let term = g.spin_color_average() * term;
            if sc.shares.active() {
                self.split_term(sc, gi, cm, term, None);
            }
            acc += term;
        }
        acc
    }

    /// Each member's matched reweighting factor in group `gi`, from the
    /// clustering the group's scale was taken in, at the momentum fractions `x`
    /// of the representative's two partons.
    ///
    /// `rewgt` reads the flavours of the one combination MadEvent drew for the
    /// point; here every member carries its own factor, weighted by its own
    /// luminosity, which is that draw's expectation.
    ///
    /// Where `reweight.f` would stop the run on a member (a colour structure
    /// `ipartupdate` does not name), the refusal is kept as the integrand's
    /// [`fault`](Self::fault) and every factor of the group is zero.
    fn member_rewgts(
        &self,
        gi: usize,
        g: &FlavorGroup,
        history: &RewgtHistory,
        x: [f64; 2],
    ) -> Vec<f64> {
        let mut flavours: Vec<i64> = Vec::with_capacity(history.n_external);
        let mut factors = Vec::with_capacity(g.members().len());
        for i in 0..g.members().len() {
            match self.member_rewgt_weight(gi, g, i, history, x, &mut flavours) {
                Ok(weight) => factors.push(weight),
                Err(fault) => {
                    self.record_fault(fault);
                    return vec![0.0; g.members().len()];
                }
            }
        }
        factors
    }

    /// Member `i`'s matched reweighting of group `gi`, with every factor it
    /// multiplied in, from the clustering one ordering's term was scaled in and
    /// that ordering's momentum fractions in clustering order. `flavours` is
    /// scratch space for the member's codes.
    ///
    /// # Errors
    ///
    /// Where `reweight.f` stops the run: a colour structure `ipartupdate` does
    /// not name.
    fn member_rewgt(
        &self,
        gi: usize,
        g: &FlavorGroup,
        i: usize,
        history: &RewgtHistory,
        x: [f64; 2],
        flavours: &mut Vec<i64>,
    ) -> Result<Rewgt, SampledPointFault> {
        let (settings, colors, alpha_s) = self.member_rewgt_inputs(gi, g, i, flavours);
        rewgt(
            history,
            colors,
            &settings,
            flavours,
            x,
            |q| alpha_s.eval(q),
            |pdg, x, q2| self.pdf.xfx_q2(pdg as i32, x, q2),
        )
        .map_err(|error| SampledPointFault::Rewgt {
            member: g.members()[i].label(),
            error,
        })
    }

    /// [`member_rewgt`](Self::member_rewgt)'s weight alone, without the records
    /// of how each factor was reached: the same bits, and nothing allocated.
    fn member_rewgt_weight(
        &self,
        gi: usize,
        g: &FlavorGroup,
        i: usize,
        history: &RewgtHistory,
        x: [f64; 2],
        flavours: &mut Vec<i64>,
    ) -> Result<f64, SampledPointFault> {
        let (settings, colors, alpha_s) = self.member_rewgt_inputs(gi, g, i, flavours);
        rewgt_weight(
            history,
            colors,
            &settings,
            flavours,
            x,
            |q| alpha_s.eval(q),
            |pdg, x, q2| self.pdf.xfx_q2(pdg as i32, x, q2),
        )
        .map_err(|error| SampledPointFault::Rewgt {
            member: g.members()[i].label(),
            error,
        })
    }

    /// What member `i` of group `gi` is reweighted with: the card's settings,
    /// the group's colour table and the running coupling, with the member's
    /// codes written into `flavours`.
    fn member_rewgt_inputs(
        &self,
        gi: usize,
        g: &FlavorGroup,
        i: usize,
        flavours: &mut Vec<i64>,
    ) -> (RewgtSettings, &ColorTable, &AlphaSSource) {
        let settings = self
            .scales
            .rewgt_settings()
            .expect("a clustering history is returned only under matching");
        let colors = self
            .scales
            .channels()
            .expect("matching clusters every event")[gi]
            .colors();
        let alpha_s = self
            .scales
            .alpha_s()
            .expect("matching is installed only with a running coupling");
        let member = &g.members()[i];
        flavours.clear();
        flavours.extend(
            member
                .incoming
                .iter()
                .chain(&member.outgoing)
                .map(|&c| i64::from(c)),
        );
        (settings, colors, alpha_s)
    }

    /// One group's `avg_g · (L_g^direct Θ(q) + L_g^mirror Θ(R q)) · |M_g(q)|²` at
    /// the coupling its amplitudes are bound at and the density rows given: one
    /// matrix element for both orderings.
    #[allow(clippy::too_many_arguments)]
    fn group_term(
        &self,
        sc: &ProtonScratch<'a>,
        gi: usize,
        g: &FlavorGroup,
        sub: &BoundSubprocess<'a>,
        cm: &[V],
        f1: &FlavorRow,
        f2: &FlavorRow,
    ) -> f64 {
        let lumi = g.symmetry_weighted_luminosity_rows(f1, f2);
        let cut = self.cut_luminosities(sc, gi, lumi);
        let weights = self.pairing_weights(sc, gi, sub, cm);
        if self.mixes_lines(gi) {
            let (open, w) = (self.group_cut(sc, gi), weights.unwrap_or([1.0; 2]));
            let orderings = [0, 1].map(|o| OrderingLuminosity {
                open: open[o],
                weight: w[o],
                rewgt: None,
            });
            self.record_line_luminosity(sc, gi, g, [f1, f2], orderings);
        }
        group_term_value(g.spin_color_average(), cut, weights, || {
            vetoed_m2(vetoed_of(&sc.vetoed, gi), sub, cm)
        })
    }

    /// Which of a group's channels names the integration configuration its scale
    /// is clustered in at this point, drawn with the uniform `v`.
    ///
    /// The configuration is drawn `∝ AMP2_c(p)` from the group's own squared
    /// amplitudes (or MadEvent's channel-cut weights, where the card makes the
    /// enhancement weight those) and named back through *its own diagram*, the
    /// common ground between the evaluator's configuration order and the channel
    /// forests'. `AMP2` is formed at the coupling the amplitudes were bound at, so
    /// the drawn configuration is a function of the momenta and not of evaluation
    /// history. `fallback` names the group and the channel kept where no
    /// configuration carries probability.
    ///
    /// `cm` is the sampled configuration; the exchanged ordering's event is its
    /// rotation, at which every `AMP2_c` is the same, so one draw serves both.
    fn scale_channel(
        &self,
        sc: &ProtonScratch<'a>,
        cm: &[V],
        fallback: SampledChannel,
        v: f64,
    ) -> SampledChannel {
        let group = fallback.group;
        let sub = &sc.subs[group];
        let eval = self.groups.groups()[group].evaluator();
        let mut buf = sc.amp2_buf.borrow_mut();
        let amp2 = &mut buf[..eval.n_configs()];
        match &self.config_weights {
            None => {
                if let Some(alpha_s) = self.amp2_alpha_s {
                    sub.set_alpha_s(alpha_s);
                }
                sub.eval_amp2(cm, amp2);
            }
            Some(sets) => {
                let momenta: Vec<[f64; 4]> = cm.iter().map(components).collect();
                sets[group].channel_cuts(&momenta, self.s_had, amp2);
            }
        }
        self.select_configuration(sc, cm, fallback, v, amp2)
    }

    /// The configuration [`scale_channel`](Self::scale_channel) draws from the
    /// group's configuration weights `amp2`, already filled, with `v`.
    fn select_configuration(
        &self,
        sc: &ProtonScratch<'a>,
        cm: &[V],
        fallback: SampledChannel,
        v: f64,
        amp2: &mut [f64],
    ) -> SampledChannel {
        let group = fallback.group;
        // A configuration whose marked line is on its window rejected this point
        // in MadEvent, so its scale is never clustered there. Where every one of
        // the group's did, the group carries no weight here and any channel serves.
        if self.config_weights.is_none()
            && mask_zeroed(vetoed_of(&sc.vetoed, group), cm, amp2)
            && amp2.iter().all(|&w| w == 0.0)
        {
            return fallback;
        }
        match select_index(amp2, v) {
            Some(c) => SampledChannel { group, channel: c },
            // Every diagram amplitude vanished here, so the coherent sum does too
            // and this group carries no weight whichever channel names its scale.
            None => {
                self.scale_draw_fallbacks.fetch_add(1, Ordering::Relaxed);
                fallback
            }
        }
    }

    /// Per-group configuration draws that found no probability in the group's
    /// `AMP2` and kept the group's fallback channel. Expected to be zero on a run
    /// that produces anything.
    pub fn scale_draw_fallbacks(&self) -> u64 {
        self.scale_draw_fallbacks.load(Ordering::Relaxed)
    }

    /// The first refusal a sampled point ran into since the integrand was
    /// built, or `None`. A run that reads one here has had points weighted zero
    /// that the reference would have stopped on, and is not an estimate of
    /// anything.
    pub fn fault(&self) -> Option<&SampledPointFault> {
        self.fault.get()
    }

    /// Keep `fault` unless an earlier one is kept already.
    fn record_fault(&self, fault: SampledPointFault) {
        let _ = self.fault.set(fault);
        self.fault_stop.request();
    }

    /// Keep the refusal a debug build injects at the point just evaluated, if
    /// any ([`crate::fault_point`]).
    fn inject_fault(&self) {
        if let Some(fault) = crate::fault_point::at_point() {
            self.record_fault(fault);
        }
    }

    /// Raise `stop` at the first sampled-point [`fault`](Self::fault), so a
    /// loop that reads it ends at its next check instead of spending its
    /// budget on a run that will be refused.
    pub fn stop_at_fault(&mut self, stop: StopSignal) {
        self.fault_stop = stop;
    }

    /// The scales at the lab-frame point currently in the frame buffers, in the
    /// sampling channel that drew it, or `None` where the point fell below the
    /// factorisation floor and so carries no weight.
    ///
    /// Every *other* scale error is kept as the integrand's
    /// [`fault`](Self::fault) and the point carries no weight: those say the
    /// prescription does not apply to this process, which no amount of
    /// sampling fixes.
    fn event_scales_in(
        &self,
        sc: &ProtonScratch<'a>,
        channel: SampledChannel,
    ) -> Option<EventScales> {
        if let Some(fixed) = self.scales.constant_scales() {
            return Some(fixed);
        }
        let lab = sc.lab_buf.borrow();
        self.scales_at(sc, &lab, channel)
    }

    /// [`event_scales_in`](Self::event_scales_in) at lab-frame momenta `lab`,
    /// beams first, for a prescription that reads them.
    fn scales_at(
        &self,
        sc: &ProtonScratch<'a>,
        lab: &[V],
        channel: SampledChannel,
    ) -> Option<EventScales> {
        let point = match self.scales_of(sc, &self.scales, lab, channel) {
            Ok(point) => point,
            Err(e) => {
                self.record_fault(SampledPointFault::Scale(e));
                return None;
            }
        };
        match point {
            PointScales::Scales(scales) => Some(scales),
            PointScales::Vetoed(veto) => {
                if veto == ScaleVeto::Degenerate {
                    sc.census.degenerate();
                }
                None
            }
        }
    }

    /// One term's clustered scales, with the clustering the matched reweighting
    /// reads where matching is on, at `cm`: the partonic-CM momenta the term's
    /// matrix element is evaluated at, beams first.
    ///
    /// The frame is MadEvent's: `update_scale_coupling` clusters the `PP` that
    /// `DSIGPROC` receives, the sampled partonic CM, in either beam ordering. The
    /// clustering is not invariant under the
    /// longitudinal boost to the lab: `cluster.f` breaks the tie between the two
    /// beams of an initial-state merge on the sign of the merged leg's `p_z`, and
    /// its massive-pair measure reads pseudorapidities.
    fn term_at(
        &self,
        sc: &ProtonScratch<'a>,
        cm: &[V],
        channel: SampledChannel,
    ) -> Option<(EventScales, Option<RewgtHistory>, Option<MatchedRecord>)> {
        let mut buf = sc.scale_buf.borrow_mut();
        buf.clear();
        buf.extend(cm[2..].iter().map(components));
        let point = match self.scales.point_history_keeping(
            [components(&cm[0]), components(&cm[1])],
            &buf,
            channel,
            &mut sc.kept_clustering.borrow_mut(),
            sc.building_event.get(),
        ) {
            Ok(point) => point,
            Err(e) => {
                self.record_fault(SampledPointFault::Scale(e));
                return None;
            }
        };
        match point {
            PointHistory::Scales {
                scales,
                rewgt,
                record,
            } => Some((scales, rewgt, record)),
            PointHistory::Vetoed(veto) => {
                if veto == ScaleVeto::Degenerate {
                    sc.census.degenerate();
                }
                None
            }
        }
    }

    /// The pooled sampling channel `j` as the scale prescription names it: the
    /// first flavour group it was built for, and its channel inside that group.
    fn sampled_channel(&self, j: usize) -> SampledChannel {
        let id = self.channel_ids[j];
        SampledChannel {
            group: id.group,
            channel: id.channel,
        }
    }

    fn scales_of(
        &self,
        sc: &ProtonScratch<'a>,
        source: &EventScaleSource,
        lab: &[V],
        channel: SampledChannel,
    ) -> Result<PointScales, ScaleError> {
        let mut buf = sc.scale_buf.borrow_mut();
        buf.clear();
        buf.extend(lab[2..].iter().map(components));
        source.point_scales([components(&lab[0]), components(&lab[1])], &buf, channel)
    }

    /// Move every group's amplitude to the coupling `mu_r` implies. A constant
    /// prescription was applied once at installation and a matrix element with no
    /// strong coupling has none to move, so both return without touching the pools.
    fn apply_scale(&self, sc: &ProtonScratch<'a>, mu_r: f64) {
        let Some(alpha_s) = self.running_alpha_s(sc, mu_r) else {
            return;
        };
        for sub in &sc.subs {
            sub.set_alpha_s(alpha_s);
        }
    }

    /// [`apply_scale`](Self::apply_scale) for one group's amplitude.
    fn apply_scale_to(&self, sc: &ProtonScratch<'a>, sub: &BoundSubprocess<'a>, mu_r: f64) {
        if let Some(alpha_s) = self.running_alpha_s(sc, mu_r) {
            sub.set_alpha_s(alpha_s);
        }
    }

    /// `αs(mu_r)` where a per-point coupling has to be bound, `None` where nothing
    /// moves with it.
    fn running_alpha_s(&self, sc: &ProtonScratch<'a>, mu_r: f64) -> Option<f64> {
        if !self.alpha_s_dependent {
            return None;
        }
        if self.scales.constant_scales().is_some() {
            return None;
        }
        let source = self.scales.alpha_s()?;
        let (last_mu_r, last_alpha_s) = sc.last_coupling.get();
        Some(if mu_r == last_mu_r {
            last_alpha_s
        } else {
            let alpha_s = source.eval(mu_r);
            sc.last_coupling.set((mu_r, alpha_s));
            alpha_s
        })
    }

    /// The `channel`-th term of the channel-split estimator at
    /// `u ∈ [0,1]^channel_grid_ndim`, in natural units (GeV⁻²): the outer map takes
    /// `u[0..2]`, the channel's own map the rest, and the point is weighted by
    /// `αⱼ/g` so the terms' integrals sum to the cross section.
    ///
    /// # Panics
    ///
    /// If `channel` is not a channel index.
    pub fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let (grid_u, scale_u) = self.split_point(u);
        let m = self.map_point(grid_u);
        let point = self
            .combiner
            .draw_in_channel_at(channel, m.sqrt_shat, &grid_u[OUTER_NDIM..]);
        let shape = self.shape(self.scratch(), &m, &point.momenta, channel, scale_u);
        if shape == 0.0 {
            return 0.0;
        }
        shape * self.channel_weight(channel, &m, &point.momenta)
    }

    /// The `αⱼ/g` weight a point drawn in `channel` at this partonic system's
    /// energy carries.
    ///
    /// Kept apart from the draw because `g` is a density evaluation in every
    /// channel, which a point the cuts reject never needs: such a point
    /// contributes zero whatever weight it would have carried.
    fn channel_weight(&self, channel: usize, m: &OuterPoint, momenta: &[V]) -> f64 {
        self.combiner
            .channel_weight_at(channel, m.sqrt_shat, momenta)
    }

    /// [`value_in_channel`](Self::value_in_channel) with the point kept: the two
    /// frames, the beam momentum fractions and the scales the matrix element ran
    /// at, for a point that carries weight.
    ///
    /// An accept/reject pass needs all of that only for the points it keeps, so the
    /// trial loop runs on `value_in_channel` and reconstructs an accepted point
    /// through this — the same map at the same `u`, hence the same weight. `None`
    /// where the cuts reject the point or no group carries luminosity, which is
    /// where the trial would have carried no weight either.
    pub fn event_in_channel(&self, channel: usize, u: &[f64]) -> Option<ProtonEvent> {
        #[cfg(any(test, feature = "extended-validation"))]
        assert!(
            !self.madevent_mirrored_cut,
            "MadEvent's mirrored-ordering cut is emulated for the cross section only"
        );
        let (grid_u, scale_u) = self.split_point(u);
        let m = self.map_point(grid_u);
        let point = self
            .combiner
            .draw_in_channel_at(channel, m.sqrt_shat, &grid_u[OUTER_NDIM..]);
        let sc = self.scratch();
        sc.building_event.set(true);
        let shape = self.shape(sc, &m, &point.momenta, channel, scale_u);
        sc.building_event.set(false);
        if shape == 0.0 {
            return None;
        }
        Some(ProtonEvent {
            weight: shape * self.channel_weight(channel, &m, &point.momenta),
            x: [m.x1, m.x2],
            group_scales: sc.group_scales.borrow().clone(),
            group_rewgt: sc.group_rewgt.borrow().clone(),
            group_records: sc.group_records.borrow().clone(),
            group_histories: sc.group_histories.borrow().clone(),
            group_pairing_weights: sc.event_pairing_weights(),
            group_pairing_masks: sc.event_pairing_masks(),
            lab: sc.lab_buf.borrow().clone(),
            cm: sc.cm_buf.borrow().clone(),
        })
    }

    /// The laboratory momenta an accepted event's record carries under `ordering`,
    /// beams first, in physical beam order.
    ///
    /// Under [`BeamOrdering::Exchanged`] the event is the sampled configuration
    /// rotated by π about the x axis with its beams exchanged ([`exchange_into`]),
    /// beam 1 carrying the member's second parton at the sampled `x₂` and beam 2
    /// its first at `x₁`, as MadEvent writes an `IMIRROR = 2` event. Everything
    /// below reads that event's partonic momenta and fractions.
    ///
    /// With massless partons this is the event's lab frame as the cuts read it:
    /// beams `xᵢPᵢ`, the outgoing legs boosted by `cm_rap` (for the direct
    /// ordering, [`ProtonEvent::lab`]).
    ///
    /// With a massive parton it is the frame MadEvent's `write_leshouche` writes
    /// (`unwgt.f`), which is a different boost from the one its cuts read. The
    /// beams are put on their own mass shells in the partonic CM, and one beam is
    /// chosen as the anchor: beam 1 when its parton is massless,
    /// beam 2 otherwise. The boost along `z` is the one that takes the anchor's
    /// `E*/xᵢ` to its beam energy `Eᵢ`, so the anchor's lab energy is `xᵢEᵢ`
    /// while the other beam's is whatever its mass shell and the boost leave
    /// it. MadEvent falls back to the `cm_rap` boost wherever that puts either
    /// beam above its beam energy, and so does this. Unlike MadEvent, whose
    /// anchor boost takes the anchor and its beam at the proton mass, this keeps
    /// them massless, as [`ProtonBeams`] does: the two boosts differ at
    /// `O(m_p²x²/E*²)`, which is largest where the anchor's `E*/x` falls far
    /// below its beam energy. MadEvent's massless-parton record takes the same
    /// anchored boost, so the light-cone record above differs from it at the
    /// same order.
    pub fn record_momenta(&self, event: &ProtonEvent, ordering: BeamOrdering) -> Vec<V> {
        let massless = self.initial_masses == [0.0, 0.0];
        if ordering == BeamOrdering::Direct && massless {
            return event.lab.clone();
        }
        let mut cm = Vec::with_capacity(event.cm.len());
        if massless {
            self.exchanged_lab_into(event.x, &event.cm, &mut cm);
            return cm;
        }
        let [m1, m2] = self.initial_masses;
        let (x, beam1_mass) = match ordering {
            BeamOrdering::Direct => {
                cm.extend_from_slice(&event.cm);
                (event.x, m1)
            }
            BeamOrdering::Exchanged => {
                exchange_into(&event.cm, &mut cm);
                ([event.x[1], event.x[0]], m2)
            }
        };
        let incoming = [cm[0], cm[1]];
        let energies = self.beams.energies();
        let anchor = usize::from(beam1_mass != 0.0);
        let r = energies[anchor] * x[anchor] / incoming[anchor].e();
        let along = if anchor == 0 { 1.0 } else { -1.0 };
        let mut beta = along * (r * r - 1.0) / (r * r + 1.0);
        let over_beam = |b: f64| (0..2).any(|i| boost_z(incoming[i], b).e() > energies[i]);
        if over_beam(beta) {
            let [e1, e2] = energies;
            let rr = e2 / e1;
            beta = (x[0] - rr * x[1]) / (x[0] + rr * x[1]);
        }
        cm.iter().map(|p| boost_z(*p, beta)).collect()
    }

    /// A point's weight taken apart into the factors it is a product of: the
    /// channel term's value `αⱼ f/g`, the selection weight `αⱼ`, and every
    /// channel's own density `gₖ` at the point, from which `g = Σₖ αₖ gₖ` and the
    /// integrand `f = value · g/αⱼ` follow. `None` where the point carries no
    /// weight.
    ///
    /// The densities are the ones the weight was formed from: the same sweep, at
    /// the same momenta and energy, as [`value_in_channel`](Self::value_in_channel).
    pub(crate) fn point_anatomy(&self, channel: usize, u: &[f64]) -> Option<PointAnatomy> {
        let event = self.event_in_channel(channel, u)?;
        let (grid_u, _) = self.split_point(u);
        let m = self.map_point(grid_u);
        let mut densities = Vec::with_capacity(self.channel_count());
        let out = &event.cm[2..];
        self.combiner
            .channel_weight_at_recording(channel, m.sqrt_shat, out, &mut densities);
        Some(PointAnatomy {
            channel,
            sqrt_shat: m.sqrt_shat,
            alphas: self.combiner.alphas().to_vec(),
            densities,
            event,
        })
    }

    /// Each flavour group's share of an accepted point's value, per beam ordering:
    /// the terms [`select_event`](Self::select_event) draws the group and the
    /// ordering from, each read at the coupling and densities its term of the
    /// point's value was taken at.
    fn ordering_terms(&self, event: &ProtonEvent) -> OrderingTerms {
        let sc = self.scratch();
        let mut m2 = Vec::with_capacity(sc.subs.len());
        let mut terms = Vec::with_capacity(sc.subs.len());
        let mut split = Vec::with_capacity(sc.subs.len());
        // Per group, the density rows each ordering's term read.
        let mut group_rows: Vec<[[FlavorRow; 2]; 2]> = Vec::with_capacity(sc.subs.len());
        let mut last: Option<([f64; 2], [FlavorRow; 2])> = None;
        let mut rows_at = |mu_f: [f64; 2]| match last {
            Some((at, r)) if at == mu_f => r,
            _ => {
                let r = beam_rows(self.pdf, event.x[0], event.x[1], mu_f);
                last = Some((mu_f, r));
                r
            }
        };
        let no_rows = [[0.0; FLAVOR_SLOTS]; 2];
        for (gi, (g, sub)) in self.groups.groups().iter().zip(&sc.subs).enumerate() {
            // Each ordering's diagonal is read at its own coupling and densities,
            // the ones its term of the point's value was taken at.
            let [direct_scales, mirrored_scales] = event.group_scales[gi];
            let [direct_rewgt, mirrored_rewgt] = rewgt_of(event, gi);
            let pairing_weights = event.group_pairing_weights.get(gi).copied();
            let mut term_m2 = [0.0; 2];
            let mut rows = [no_rows; 2];
            let mut term = 0.0;
            let mut lumis = [0.0; 2];
            if let Some(scales) = direct_scales {
                rows[0] = rows_at(scales.mu_f);
                let mut lumi = term_luminosity(g, &rows[0], BeamOrdering::Direct, direct_rewgt);
                if let Some([w, _]) = pairing_weights {
                    lumi *= w;
                }
                lumis[0] = lumi;
                if lumi != 0.0 {
                    self.apply_scale_to(sc, sub, scales.mu_r);
                    term_m2[0] = vetoed_m2(vetoed_of(&sc.vetoed, gi), sub, &event.cm);
                }
                term += lumi * term_m2[0];
            }
            if let Some(scales) = mirrored_scales {
                // The densities are read per parton, in the representative's leg
                // order, which the exchanged scales hold in physical beam order.
                rows[1] = rows_at(exchanged_scales(scales).mu_f);
                let mut lumi =
                    term_luminosity(g, &rows[1], BeamOrdering::Exchanged, mirrored_rewgt);
                if let Some([_, w]) = pairing_weights {
                    lumi *= w;
                }
                lumis[1] = lumi;
                if lumi != 0.0 {
                    // The sampled point's matrix element, at the same coupling.
                    let shared =
                        direct_scales.filter(|d| d.mu_r == scales.mu_r && term_m2[0] != 0.0);
                    term_m2[1] = if shared.is_some() {
                        term_m2[0]
                    } else {
                        self.apply_scale_to(sc, sub, scales.mu_r);
                        vetoed_m2(vetoed_of(&sc.vetoed, gi), sub, &event.cm)
                    };
                }
                term += lumi * term_m2[1];
            }
            m2.push(term_m2);
            group_rows.push(rows);
            terms.push(g.spin_color_average() * term);
            split.push([0, 1].map(|o| g.spin_color_average() * (lumis[o] * term_m2[o])));
        }
        OrderingTerms {
            m2,
            terms,
            split,
            rows: group_rows,
        }
    }

    /// Per flavour group, `[direct, mirrored]`, the two orderings' terms of an
    /// accepted point's value, `avg_g · L_g^o · |M_g(q)|²` with each ordering's
    /// cut and scales: what a mirror term contributes against its direct term
    /// at this point. A symmetric proton–proton process gives a mirrored member
    /// equal terms in both orderings at every point.
    pub fn ordering_contributions(&self, event: &ProtonEvent) -> Vec<[f64; 2]> {
        self.ordering_terms(event).split
    }

    /// Fill in an accepted event's discrete labels: which flavour group produced
    /// it, which concrete flavour assignment inside that group, which way round the
    /// beams carry it, which helicity combination and which colour flow.
    ///
    /// The five uniforms are consumed in that order. The draws are nested rather
    /// than independent, and each is proportional to the term of the point's own
    /// value that the label names:
    ///
    /// * the group `∝ avg_g · (L_g^direct + L_g^mirror) · |M_g(q)|²`, each ordering
    ///   cut on its own event, with the two luminosities symmetry-weighted as in
    ///   the cross section and each group's term at its own scales
    ///   ([`ProtonEvent::group_scales`]), which become the selection's;
    /// * the `(flavour, beam ordering)` pair inside it `∝ S_i · L_i^o · |M(q)|²`,
    ///   the member's share of the group's summed parton luminosity at this
    ///   event's `(x₁, x₂)`, times its own identical-particle factor — the whole of
    ///   what distinguishes one member of a group from another, since they share
    ///   the matrix element exactly. A mirrored member's two orderings carry the
    ///   same share, so the beams are exchanged on half of its events;
    /// * the helicity `∝ |M_c|²`, then the colour flow through
    ///   [`AmplitudeEvaluator::select_config_and_flow`] — the integration
    ///   configuration `∝` its channel weight and the flow `∝ JAMP2(i)` inside that configuration's
    ///   admitted set — all evaluated at the sampled point, as on a fixed-beam
    ///   run. The exchanged event is its rotation, at which every one of them is
    ///   the same, and its helicities are relabelled onto the physical legs
    ///   ([`FlavorGroup::event_legs`]).
    ///
    /// All of them are selections, not sampling channels: the cross section sums
    /// over every one, and this reads accumulators that sum already contains. A
    /// caller may skip it entirely and integrate the same number.
    ///
    /// `None` when the point carries no weight, where no label is defined.
    pub fn select_event(
        &self,
        event: &ProtonEvent,
        u: [f64; SELECT_EVENT_DRAWS],
    ) -> Option<ProtonSelection> {
        let sc = self.scratch();
        assert_eq!(
            event.group_scales.len(),
            sc.subs.len(),
            "an event carries one scale entry per flavour group"
        );

        let OrderingTerms {
            m2,
            terms,
            rows: group_rows,
            ..
        } = self.ordering_terms(event);
        let group = select_index(&terms, u[0])?;
        let g = &self.groups.groups()[group];
        let [direct_rows, mirrored_rows] = group_rows[group];

        // One categorical draw over the group's `(member, ordering)` terms: the
        // matrix element is common to the members, so within an ordering this is the
        // luminosity share times the member's own identical-particle factor, and
        // under matching times its own reweighting factor.
        let [direct_rewgt, mirrored_rewgt] = rewgt_of(event, group);
        let weights: Vec<f64> = g
            .members()
            .iter()
            .enumerate()
            .flat_map(|(i, member)| {
                let s = member.symmetry_factor();
                let [direct, _] = g.member_luminosity_rows(i, &direct_rows[0], &direct_rows[1]);
                let [_, mirrored] =
                    g.member_luminosity_rows(i, &mirrored_rows[0], &mirrored_rows[1]);
                let r = [direct_rewgt, mirrored_rewgt].map(|f| f.map_or(1.0, |f| f[i]));
                match (direct_rewgt, mirrored_rewgt) {
                    (None, None) => [s * direct * m2[group][0], s * mirrored * m2[group][1]],
                    _ => [
                        s * direct * r[0] * m2[group][0],
                        s * mirrored * r[1] * m2[group][1],
                    ],
                }
            })
            .collect();
        let picked = select_index(&weights, u[1])?;
        let (member, ordering) = (
            picked / 2,
            if picked % 2 == 0 {
                BeamOrdering::Direct
            } else {
                BeamOrdering::Exchanged
            },
        );

        // Both orderings' labels are read at the sampled point: the exchanged
        // event is its rotation, which no diagonal sees.
        let argument = &event.cm;
        let scales = event.group_scales[group][ordering_slot(ordering)]
            .expect("a drawn ordering carries weight");
        let sub = &sc.subs[group];
        // The helicity and colour diagonals at the drawn term's own coupling.
        self.apply_scale_to(sc, sub, scales.mu_r);
        let eval = sub.evaluator();
        let mut hel_m2 = vec![0.0; eval.helicities().len()];
        let mut amp2 = vec![0.0; eval.n_configs()];
        let mut jamp2 = vec![0.0; eval.n_flows()];
        sub.eval_diagonals(argument, &mut hel_m2, &mut amp2, &mut jamp2);
        match &self.config_weights {
            Some(sets) => {
                let momenta: Vec<[f64; 4]> = argument.iter().map(components).collect();
                sets[group].channel_cuts(&momenta, self.s_had, &mut amp2);
            }
            None => {
                mask_zeroed(vetoed_of(&sc.vetoed, group), argument, &mut amp2);
            }
        }
        let (drawn, helicity_m2) =
            match zeroed_diagonals(vetoed_of(&sc.vetoed, group), sub, argument, &mut jamp2) {
                Some((part, part_hel_m2)) => part.select_helicity(&part_hel_m2, u[2])?,
                None => eval.select_helicity(&hel_m2, u[2])?,
            };
        let (_, order) = g.event_legs(member, ordering);
        if let Some(table) = self.resonances.get(group) {
            let outgoing: Vec<[f64; 4]> = event.cm[2..].iter().map(components).collect();
            table.mask_unadmitted(&mut amp2, &outgoing);
        }
        let color =
            eval.select_config_and_flow(&amp2, &jamp2, [u[3], u[4]], scales.clustered_config)?;
        // The drawn member's own reweighting, with every factor it took: the
        // event's `<mgrwt>` record is read off it.
        let slot = ordering_slot(ordering);
        // The clustering's beams are the representative's partons, at their
        // sampled fractions in either ordering. A member the reweighting refuses
        // carries no weight, so no event of it is labelled.
        let rewgt = match event
            .group_histories
            .get(group)
            .and_then(|h| h[slot].as_ref())
        {
            Some(history) => {
                match self.member_rewgt(group, g, member, history, event.x, &mut Vec::new()) {
                    Ok(r) => Some(r),
                    Err(fault) => {
                        self.record_fault(fault);
                        return None;
                    }
                }
            }
            None => None,
        };

        Some(ProtonSelection {
            group,
            member,
            ordering,
            helicity: order.iter().map(|&leg| drawn[leg]).collect(),
            cm_helicity: drawn.to_vec(),
            helicity_m2,
            flow: color.flow,
            config: color.config,
            leading: color.leading,
            scales,
            record: event.group_records[group][slot].clone(),
            rewgt,
            m2: m2[group][slot],
            pairings: event
                .group_pairing_masks
                .get(group)
                .filter(|_| g.pairing_split().is_some())
                .map(|masks| masks[slot]),
            pairing_weight: event
                .group_pairing_weights
                .get(group)
                .filter(|_| g.pairing_split().is_some())
                .map_or(1.0, |weights| weights[slot]),
        })
    }

    /// The uniforms the whole map consumes as one mixture: the two outer coordinates,
    /// one channel-selection coordinate, and the channel's own `3n − 4`.
    pub fn vegas_ndim(&self) -> usize {
        self.channel_grid_ndim() + 1 + self.scale_draw_ndim()
    }

    /// The integrand at `u ∈ [0,1]^vegas_ndim` drawn through the mixture rather than
    /// one frozen channel, in natural units (GeV⁻²): `u[2]` selects the channel and
    /// the point is weighted by `1/g`.
    ///
    /// Its integral is the same cross section the channel-split terms sum to; this is
    /// the undivided form, and the estimator whose variance the selection weights are
    /// adapted to minimise.
    pub fn value(&self, u: &[f64]) -> f64 {
        let m = self.map_point(u);
        let j = self.combiner.select(u[OUTER_NDIM]);
        let point = self
            .combiner
            .draw_in_channel_at(j, m.sqrt_shat, &u[OUTER_NDIM + 1..]);
        let shape = self.shape(
            self.scratch(),
            &m,
            &point.momenta,
            j,
            &u[self.channel_grid_ndim() + 1..],
        );
        if shape == 0.0 {
            return 0.0;
        }
        // `channel_weight` weights by `αⱼ/g`, and the mixture that drew this point
        // has density `g`.
        shape * self.channel_weight(j, &m, &point.momenta) / self.combiner.alphas()[j]
    }

    /// Refine the channel selection weights toward the variance-minimising mixture,
    /// jointly over the `(group, diagram)` channel space.
    ///
    /// This is [`MultiChannel::adapt_alphas`](crate::phasespace::MultiChannel::adapt_alphas)'
    /// survey→refine loop driven from outside the combiner, because the integrand —
    /// not the combiner — owns the `(τ, y)` coordinates and so owns the energy each
    /// draw is made at. Each survey draws `n_survey` points from the *current*
    /// mixture over the full hypercube (outer coordinates, a channel-selection
    /// coordinate, then the channel's own), estimates every channel's variance share
    /// `Wⱼ = E_g[(f/g)²·gⱼ/g]`, and reallocates by [`kleiss_pittau_step`].
    ///
    /// The surveyed `f` is the whole integrand shape — the `(τ, y)` Jacobian, the
    /// flux, the cut and the luminosity-weighted sum over groups — so weight flows to
    /// the channels that carry variance *of the hadronic integral*, not of a partonic
    /// one at some representative energy.
    ///
    /// The surveyed weights are then raised to the α floor
    /// ([`set_alpha_floor`](Self::set_alpha_floor), [`DEFAULT_ALPHA_FLOOR`] unless
    /// set) where any lies below it, and the floored set is installed as the
    /// trajectory's last entry: the entry before it stays the weights the final
    /// survey drew with.
    ///
    /// A survey iteration that ran into a [`fault`](Self::fault) is the last,
    /// and its estimate is dropped.
    pub fn adapt_alphas(
        &mut self,
        seed: u64,
        n_survey: usize,
        n_iter: usize,
        damping: f64,
    ) -> AlphaAdaptation<f64> {
        let _span = tracing::info_span!("alpha_survey").entered();
        tracing::info!(
            "surveying {} channels over {n_iter} × {n_survey} points",
            self.channel_count()
        );
        let mut trajectory = vec![self.channel_alphas()];
        let mut variance_shares = vec![0.0; self.channel_count()];
        self.survey_iterations.clear();
        for it in 0..n_iter {
            let (w, mean) = self.survey_variance(seed, ADAPT_STREAM + it as u64, n_survey);
            if self.fault().is_some() {
                break;
            }
            self.survey_mean = mean;
            self.survey_iterations.push(survey_iteration(
                self.combiner.alphas(),
                &w,
                mean,
                n_survey,
            ));
            variance_shares = w.clone();
            let Some(raw) = kleiss_pittau_step(self.combiner.alphas(), &w, damping) else {
                tracing::debug!("survey iteration {} carried no variance; stopping", it + 1);
                break;
            };
            self.install_alphas(raw.clone());
            trajectory.push(raw);
            progress::step(
                progress::stage::ALPHA_SURVEY,
                it as u64 + 1,
                Some(n_iter as u64),
            );
        }
        if let Some(floored) = self
            .alpha_floor
            .and_then(|floor| floored_alphas(self.combiner.alphas(), floor))
        {
            self.install_alphas(floored.clone());
            *trajectory
                .last_mut()
                .expect("the trajectory starts at the starting weights") = floored;
        }
        report_alpha_spread(&variance_shares, self.combiner.alphas());
        AlphaAdaptation {
            trajectory,
            variance_shares,
        }
    }

    /// One survey pass: every channel's variance share `Wⱼ = E_g[(f/g)²·gⱼ/g]` under
    /// the current mixture. Each drawn point informs every channel, so the estimate
    /// is low-variance in the channels it does not draw from.
    ///
    /// The point loop runs in one rayon region split into fixed-size chunks. Both
    /// substreams are addressed by the point's index within the survey, so a chunk
    /// seeks straight to its own first point and draws exactly the points it would
    /// have drawn in sequence; what the split changes is the summation, which is
    /// reduced from per-chunk partials in chunk order. Carrying every point's whole
    /// `n_channels` density row out to a single sequential reduction — the stronger
    /// contract [`crate::vegas::adapt_blocks_iteration`] holds — would cost
    /// `n_survey × n_channels` doubles, which on a several-hundred-channel process is
    /// hundreds of megabytes, so the partials are summed per chunk instead. That
    /// makes [`SURVEY_CHUNK`] part of the answer and the thread count not.
    ///
    /// The mean of `f/g` over the same points comes back beside the shares, from
    /// a slot of its own in each chunk's partial, so it leaves the shares' sums
    /// untouched.
    fn survey_variance(&self, seed: u64, stream: u64, n_survey: usize) -> (Vec<f64>, f64) {
        let n = self.channel_count();
        let ndim = self.channel_grid_ndim() + 1;
        let scale_ndim = self.scale_draw_ndim();
        let nchunks = n_survey.div_ceil(SURVEY_CHUNK);
        let partials: Vec<(Vec<f64>, f64)> = (0..nchunks)
            .into_par_iter()
            .map(|chunk| {
                let first = chunk * SURVEY_CHUNK;
                let points = (n_survey - first).min(SURVEY_CHUNK);
                let mut s = SubStream::new(seed, stream, (first * ndim) as u64);
                // The scale draw's uniforms come off a stream of their own, so the
                // survey's own point sequence is what it would be with no draw
                // installed.
                let mut scale_draw = SubStream::new(
                    seed,
                    SCALE_DRAW_STREAM_BASE + stream,
                    (first * scale_ndim) as u64,
                );
                let sc = self.scratch();
                let mut w = vec![0.0; n];
                let mut est_sum = 0.0;
                let mut scale_u = vec![0.0; scale_ndim];
                let mut densities = Vec::with_capacity(n);
                // One set of carried jet memos per survey chunk: its points are
                // fixed by the chunk's index, whatever the pool size.
                with_tile_memos(|| {
                    for _ in 0..points {
                        let u = s.uniforms::<f64>(ndim);
                        let m = self.map_point(&u);
                        let j = self.combiner.select(u[OUTER_NDIM]);
                        let point =
                            self.combiner
                                .draw_in_channel_at(j, m.sqrt_shat, &u[OUTER_NDIM + 1..]);
                        scale_draw.fill_uniforms(&mut scale_u);
                        let shape = self.shape(sc, &m, &point.momenta, j, &scale_u);
                        // A point the cuts reject adds zero to every `Wⱼ`, so the
                        // mixture density — one evaluation per channel — is formed only
                        // for points that carry something.
                        if shape == 0.0 {
                            continue;
                        }
                        // The `gⱼ` row the shares are formed from is the one the
                        // weight's `g` was summed over, so the channel sweep runs once
                        // for both.
                        let weight = self.combiner.channel_weight_at_recording(
                            j,
                            m.sqrt_shat,
                            &point.momenta,
                            &mut densities,
                        );
                        // `channel_weight` weights by `αⱼ/g`; the mixture that actually
                        // drew this point has density `g`, so the mixture estimator is `f/g`.
                        let g = self.combiner.alphas()[j] / weight;
                        let est = shape / g;
                        if est == 0.0 {
                            continue;
                        }
                        est_sum += est;
                        let est2 = est * est;
                        for (wj, gj) in w.iter_mut().zip(&densities) {
                            *wj += est2 * gj / g;
                        }
                    }
                });
                (w, est_sum)
            })
            .collect();
        let mut w = vec![0.0; n];
        let mut est_sum = 0.0;
        for (partial, partial_sum) in &partials {
            for (wj, pj) in w.iter_mut().zip(partial) {
                *wj += pj;
            }
            est_sum += partial_sum;
        }
        let inv = 1.0 / n_survey as f64;
        for wj in &mut w {
            *wj *= inv;
        }
        (w, est_sum * inv)
    }

    /// The mean of the mixture estimator `f/g` over the last α-survey
    /// ([`adapt_alphas`](Self::adapt_alphas)): that survey's estimate of the
    /// cross section in natural units, and zero before any survey.
    pub(crate) fn survey_mean(&self) -> f64 {
        self.survey_mean
    }

    /// The last α-survey's estimate of this integrand, pooled over its
    /// iterations ([`SurveyEstimate`]); `None` before any survey.
    pub fn survey_estimate(&self) -> Option<SurveyEstimate> {
        SurveyEstimate::pooled(self.survey_iterations.clone())
    }

    /// Run one VEGAS adaptation per channel, returning each channel's trained grid and
    /// term alongside their sum — the primitive a banked integration serialises.
    ///
    /// Channel `j` is integrated over its own `channel_grid_ndim` coordinates with the
    /// channel frozen, on a budget of `αⱼ · neval` per iteration and its own RNG
    /// substream, exactly as the fixed-beam path does.
    pub fn adapt_grids(
        &self,
        neval: usize,
        niter: usize,
        seed: u64,
    ) -> (Vec<ChannelIntegration>, VegasResult) {
        let (per_channel, total, _) = integrate_channels(
            self,
            &self.channel_alphas(),
            &self.vegas,
            IterationCombination::default(),
            Budget::Fixed { neval, niter },
            BlockAllocation::ByAlpha,
            seed,
            &StopSignal::default(),
        );
        (per_channel, total)
    }

    /// Integrate under an arbitrary [`Budget`] and channel-allocation rule,
    /// reporting what was spent alongside the terms.
    ///
    /// [`adapt_grids`](Self::adapt_grids) is the [`Budget::Fixed`],
    /// [`BlockAllocation::ByAlpha`] case of this, under a signal nobody holds. A
    /// raised `stop` ends the run at the next iteration boundary, with the grids
    /// and terms of the iterations it did complete.
    pub fn adapt_grids_budget(
        &self,
        budget: Budget,
        allocation: BlockAllocation,
        seed: u64,
        stop: &StopSignal,
    ) -> (Vec<ChannelIntegration>, VegasResult, ConvergenceReport) {
        integrate_channels(
            self,
            &self.channel_alphas(),
            &self.vegas,
            IterationCombination::default(),
            budget,
            allocation,
            seed,
            stop,
        )
    }

    /// Integrate the cross section with VEGAS, returning `(σ, Δσ)` in picobarns.
    pub fn integrate(&self, neval: usize, niter: usize, seed: u64) -> (f64, f64) {
        let result = self.adapt_grids(neval, niter, seed).1;
        (result.integral * GEV2_TO_PB, result.std_dev * GEV2_TO_PB)
    }
}

/// The seam a frozen-grid scan and an accept/reject pass drive this integrand
/// through — the same one the fixed-beam path exposes, so neither is rebuilt for
/// hadronic beams.
impl ChannelIntegrand for ProtonIntegrand<'_> {
    fn channel_count(&self) -> usize {
        ProtonIntegrand::channel_count(self)
    }

    fn channel_grid_ndim(&self, _channel: usize) -> usize {
        ProtonIntegrand::channel_grid_ndim(self)
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        ProtonIntegrand::coordinate_roles(self, channel)
    }

    fn scale_draw_ndim(&self) -> usize {
        ProtonIntegrand::scale_draw_ndim(self)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        ProtonIntegrand::value_in_channel(self, channel, u)
    }

    fn share_count(&self) -> usize {
        ProtonIntegrand::share_count(self)
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        ProtonIntegrand::value_in_channel_shared(self, channel, u, shares)
    }

    fn value_in_channel_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let layout = WindowLayout {
            point: u.len() / out.len(),
            share: 0,
            at: 0,
        };
        self.value_lanes(channel, u, layout, live, None, out);
    }

    fn value_in_channel_shared_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        shares: &mut [[f64; N]],
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let layout = WindowLayout {
            point: u.len() / out.len(),
            share: shares.len() / out.len(),
            at: 0,
        };
        self.value_lanes(channel, u, layout, live, Some(shares), out);
    }

    fn lane_width(&self) -> LaneWidth {
        ProtonIntegrand::lane_width(self)
    }
}

mod calibration;
#[cfg(test)]
mod edge_probe;
mod lanes;
mod low_shat;
mod process_lines;

use lanes::ProtonChannels;
pub(crate) use lanes::WindowLayout;
use process_lines::{OrderingLuminosity, ProcessLines};

/// One α-survey iteration's estimate from what [`ProtonIntegrand::survey_variance`]
/// returns: `mean` the mean of `f/g` over `points` draws, `shares` the variance
/// shares `Wⱼ`, and `alphas` the weights the iteration drew with. Since the
/// mixture density is `g = Σⱼ αⱼ gⱼ`, `Σⱼ αⱼ Wⱼ = E[(f/g)²]`, and the mean's
/// standard error is `(E[(f/g)²] − mean²)^½ / √points`.
fn survey_iteration(alphas: &[f64], shares: &[f64], mean: f64, points: usize) -> SurveyIteration {
    let second: f64 = alphas.iter().zip(shares).map(|(a, w)| a * w).sum();
    let spread = (second - mean * mean).max(0.0).sqrt();
    SurveyIteration {
        integral: mean,
        std_dev: spread / (points.max(1) as f64).sqrt(),
        points,
    }
}

/// `1/F`, the inverse Møller flux of two incoming partons of masses
/// `initial_masses` at `√ŝ`, per lane: `1/(2λ^{1/2}(ŝ, m₁², m₂²))` (`genps.f`),
/// `1/(2ŝ)` for massless partons. The mask is the lanes above the incoming
/// threshold `√ŝ > m₁ + m₂`; a lane at or below it, where MadEvent's `one_tree`
/// rejects the point, holds `1` instead of the flux, so a caller that zeroes it
/// never carries a NaN from the square root of a negative `λ`.
pub(crate) fn inverse_flux_value<F: Real>(initial_masses: [f64; 2], sqrt_shat: F) -> (F::Mask, F) {
    let s = sqrt_shat * sqrt_shat;
    let [m1, m2] = initial_masses;
    let (one, two) = (F::one(), F::splat(2.0));
    if m1 == 0.0 && m2 == 0.0 {
        return (F::Mask::splat(true), one / (two * s));
    }
    let open = sqrt_shat.gt_mask(F::splat(m1 + m2));
    if !open.any() {
        return (open, one);
    }
    let flux = one / (two * beams::kallen(s, F::splat(m1 * m1), F::splat(m2 * m2)).sqrt());
    (open, F::select(open, flux, one))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifact::SamplerTopology;
    use crate::budget::sequential_channel_reference;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::hadronic::{channel_share, compile_class, CHANNEL_STREAM_BASE, VEGAS_NBINS};
    use crate::lane_close::assert_rel;
    use crate::lhef::build::SubprocessRecord;
    use crate::pdf::grid::SubGrid;
    use crate::phasespace::DiagramChannel;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::vegas::VegasGrid;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    /// A lane outer point against the scalar one, relative. Largest difference
    /// measured: 2.1e-16.
    const MAP_REL: f64 = 1e-13;

    /// An integrand under the maps every banked row was integrated under, for the
    /// tests that invert the logarithmic `τ` map by hand.
    fn legacy_integrand<'a>(
        groups: &'a FlavorGroups,
        amps: &'a [BoundAmplitude<'a, f64>],
        evaluated: &EvaluatedModel,
        pdf: &'a PdfMember,
    ) -> Result<ProtonIntegrand<'a>, ProtonError> {
        ProtonIntegrand::new_with_maps(
            groups,
            amps,
            evaluated,
            pdf,
            BEAMS,
            MU_F,
            MapOptions::fixed(MapChoices::LEGACY),
        )
    }

    /// The survey's mean is the mean of the undivided mixture estimator
    /// ([`ProtonIntegrand::value`]) over the survey's own points, drawn here in
    /// sequence off the same stream under the weights the survey starts from.
    /// Only the summation order differs, which the survey splits into chunks.
    #[test]
    fn the_survey_mean_is_the_mixture_estimator_s_mean_over_its_points() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let mut integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");
        let (seed, n) = (0x5EED_3, 3_000);
        let ndim = integ.vegas_ndim();
        let mut stream = SubStream::new(seed, ADAPT_STREAM, 0);
        let mean = (0..n)
            .map(|_| integ.value(&stream.uniforms::<f64>(ndim)))
            .sum::<f64>()
            / n as f64;
        assert_eq!(integ.survey_mean(), 0.0);
        integ.adapt_alphas(seed, n, 1, 0.5);
        let rel = integ.survey_mean() / mean - 1.0;
        assert!(
            mean > 0.0 && rel.abs() < 1e-12,
            "{} against {mean}",
            integ.survey_mean()
        );
    }

    /// Both `τ` maps carry the Jacobian their draw implies: the flat average of
    /// the outer weight times a smooth `h(τ)` reproduces `∫ h(τ) dτ/τ` over
    /// `[τ_min, 1]` analytically, with the `1/τ` the luminosity cancels restored.
    /// A wrong measure on either map misses by far more than the error.
    #[test]
    fn both_tau_maps_integrate_a_known_function() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");
        let tau_min = integ.tau_min();
        // `τ^(−1/2)` sits between the two maps' densities, so both estimate it
        // with a small variance and a wrong measure on either shows at many σ.
        let p = -0.5f64;
        let exact = (1.0 - tau_min.powf(p)) / p;
        for map in [TauMap::Log, TauMap::InverseSquare] {
            let mut stream = SubStream::from_stream(0x7A0_2222, 5);
            let n = 400_000;
            let (mut sum, mut sq) = (0.0f64, 0.0f64);
            for _ in 0..n {
                let u = stream.uniforms::<f64>(2);
                let pt = integ.map_point_with(map, &u);
                let tau = pt.x1 * pt.x2;
                let y_max = -0.5 * tau.ln();
                // `jac` is `(dτ/du)/τ · 2 y_max`; the rapidity factor belongs to the
                // `y` draw, so it is divided out to leave `∫ dτ/τ`.
                let v = pt.jac / (2.0 * y_max) * tau.powf(p);
                sum += v;
                sq += v * v;
            }
            let mean = sum / n as f64;
            let err = ((sq / n as f64 - mean * mean) / n as f64).sqrt();
            eprintln!("{map:?}: {mean:.6} ± {err:.1e} against {exact:.6}");
            assert!(
                (mean - exact).abs() < 5.0 * err,
                "{map:?}: {mean} ± {err} against the exact {exact}"
            );
        }
    }

    /// A decay chain that forces a line carrying the whole final state confines
    /// both `τ` maps to that line's window, `√ŝ ∈ (M − 15Γ, M + 15Γ)` at the
    /// default `bwcutoff`, and each still integrates `∫ τ^p dτ/τ` over the
    /// narrowed range. Unbounded, the draw would reach `√s`, and a point above the
    /// window would carry no weight.
    #[test]
    fn a_whole_state_window_bounds_both_tau_maps() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive_flavor_groups(
            enumerate("p p > z, z > e+ e-", &m),
            &m,
            &evaluated,
            &RunCard::default(),
        )
        .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");
        let z = m.particle_id("Z").expect("Z");
        let (mz, wz) = (evaluated.mass(z), evaluated.width(z));
        let s_had = SQRT_S_HAD * SQRT_S_HAD;
        let (lo, hi) = (mz - 15.0 * wz, mz + 15.0 * wz);
        let (tau_min, tau_max) = (integ.tau_min, integ.tau_max);
        assert!(
            (tau_min * s_had / (lo * lo) - 1.0).abs() < 1e-12,
            "{tau_min}"
        );
        assert!(
            (tau_max * s_had / (hi * hi) - 1.0).abs() < 1e-12,
            "{tau_max}"
        );
        let p = -0.5f64;
        let exact = (tau_max.powf(p) - tau_min.powf(p)) / p;
        for map in [TauMap::Log, TauMap::InverseSquare] {
            for edge in [0.0, 1.0] {
                let pt = integ.map_point_with(map, &[edge, 0.5]);
                let bound = if edge == 0.0 { lo } else { hi };
                assert!((pt.sqrt_shat / bound - 1.0).abs() < 1e-12, "{map:?} {edge}");
            }
            let mut stream = SubStream::from_stream(0x7A0_3333, 5);
            let n = 200_000;
            let (mut sum, mut sq) = (0.0f64, 0.0f64);
            for _ in 0..n {
                let pt = integ.map_point_with(map, &stream.uniforms::<f64>(2));
                assert!(pt.sqrt_shat >= lo * (1.0 - 1e-12) && pt.sqrt_shat <= hi * (1.0 + 1e-12));
                let tau = pt.x1 * pt.x2;
                let v = pt.jac / (-tau.ln()) * tau.powf(p);
                sum += v;
                sq += v * v;
            }
            let mean = sum / n as f64;
            let err = ((sq / n as f64 - mean * mean) / n as f64).sqrt();
            assert!(
                (mean - exact).abs() < 5.0 * err,
                "{map:?}: {mean} ± {err} against the exact {exact}"
            );
        }
    }

    /// The Breit–Wigner `τ` mixture carries the Jacobian of its own density. On
    /// Drell–Yan, whose `γ` and `Z` channels give the log map and the `Z` pole one
    /// half each, the flat average of the outer weight reproduces both
    /// `∫ τ^(−1/2) dτ/τ`, which the log component carries, and the `Z`'s own
    /// Lorentzian in `τ`, which the pole component carries.
    /// A component missing from the density, or a segment mapped through the
    /// wrong component, misses either by many standard errors.
    #[test]
    fn the_breit_wigner_tau_mixture_integrates_known_functions() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate("p p > e+ e-", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = ProtonIntegrand::new_with_maps(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            BEAMS,
            MU_F,
            MapOptions {
                tau: Some(TauMap::BreitWigner),
                ..MapOptions::fixed(MapChoices::LEGACY)
            },
        )
        .expect("integrand");
        let mix = integ.tau_mixture.clone().expect("the Z pole is in range");
        let z = m.particle_id("Z").expect("Z");
        let (mz, wz) = (evaluated.mass(z), evaluated.width(z));
        assert_eq!(mix.poles.len(), 1);
        let pole = mix.poles[0];
        assert_eq!((pole.mass, pole.width), (mz, wz));
        assert!((mix.log_weight - 0.5).abs() < 1e-15 && (pole.weight - 0.5).abs() < 1e-15);
        let (tau_min, tau_max) = (integ.tau_min, integ.tau_max);
        for (edge, want) in [(0.0, tau_min), (1.0, tau_max)] {
            let pt = integ.map_point_with(TauMap::BreitWigner, &[edge, 0.5]);
            assert!(((pt.x1 * pt.x2) / want - 1.0).abs() < 1e-9, "{edge}");
        }
        let p = -0.5f64;
        let power = (tau_max.powf(p) - tau_min.powf(p)) / p;
        let lorentzian = pole.z_hi - pole.z_lo;
        // The last entry bounds the relative error. The pole half of the draws
        // carries the Lorentzian at a near-constant weight and the log half almost
        // none of it, so its error is the binomial `1/√n` of that split; without
        // the pole component it would be an order of magnitude larger.
        /// A name, the exact integral, the integrand and the relative error bound.
        type Target<'f> = (&'f str, f64, &'f dyn Fn(f64) -> f64, f64);
        let targets: [Target; 2] = [
            ("tau^-1/2", power, &|tau: f64| tau.powf(p), 5e-3),
            (
                "Z Lorentzian",
                lorentzian,
                &|tau: f64| tau * pole.w / ((tau - pole.tau0).powi(2) + pole.w * pole.w),
                3e-3,
            ),
        ];
        for (name, exact, h, precision) in targets {
            let mut stream = SubStream::from_stream(0x7A0_4444, 5);
            let n = 400_000;
            let (mut sum, mut sq) = (0.0f64, 0.0f64);
            for _ in 0..n {
                let pt = integ.map_point_with(TauMap::BreitWigner, &stream.uniforms::<f64>(2));
                let tau = pt.x1 * pt.x2;
                assert!(tau >= tau_min * (1.0 - 1e-12) && tau <= tau_max * (1.0 + 1e-12));
                let v = pt.jac / (-tau.ln()) * h(tau);
                sum += v;
                sq += v * v;
            }
            let mean = sum / n as f64;
            let err = ((sq / n as f64 - mean * mean) / n as f64).sqrt();
            eprintln!("{name}: {mean:.8} ± {err:.1e} against {exact:.8}");
            assert!(
                (mean - exact).abs() < 5.0 * err,
                "{name}: {mean} ± {err} against the exact {exact}"
            );
            assert!(err < precision * exact, "{name}: error {err} on {exact}");
        }
    }

    /// The outer map on lanes under every `τ` map the run can name: the Drell–Yan
    /// mixture's lanes fall in its log and pole components alike.
    #[test]
    fn map_point_lanes_match_scalar() {
        use crate::helas::eval::LaneField;
        type L = LaneField<4>;
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate("p p > e+ e-", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = ProtonIntegrand::new_with_maps(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            BEAMS,
            MU_F,
            MapOptions {
                tau: Some(TauMap::BreitWigner),
                ..MapOptions::fixed(MapChoices::LEGACY)
            },
        )
        .expect("integrand");
        assert!(integ.tau_mixture.is_some(), "the Z pole is in range");
        let u0 = [0.12, 0.51, 0.97, 0.4999];
        let u1 = [0.5, 0.03, 0.88, 0.61];
        let u = [L::from_array(u0), L::from_array(u1)];
        let check = |got: OuterPoint<L>, want: &dyn Fn(usize) -> OuterPoint, what: &str| {
            for k in 0..4 {
                let w = want(k);
                for (g, w, field) in [
                    (got.x1, w.x1, "x1"),
                    (got.x2, w.x2, "x2"),
                    (got.sqrt_shat, w.sqrt_shat, "sqrt_shat"),
                    (got.jac, w.jac, "jac"),
                ] {
                    assert_rel(
                        g.to_array()[k],
                        w,
                        MAP_REL,
                        format_args!("{what}: {field}, lane {k}"),
                    );
                }
            }
        };
        for map in [TauMap::BreitWigner, TauMap::Log, TauMap::InverseSquare] {
            check(
                integ.map_point_with(map, &u),
                &|k| integ.map_point_with(map, &[u0[k], u1[k]]),
                &format!("{map:?}"),
            );
        }
        check(
            integ.map_point(&u),
            &|k| integ.map_point(&[u0[k], u1[k]]),
            "the run's map",
        );
    }

    /// A mixture of the log map and three poles, built from channel counts 1, 1,
    /// 1 and 2, over a range whose ceiling cuts into the upper pole's line. Each
    /// component's segment of the unit coordinate draws that component's own
    /// distribution, so the drawn `τ` follows the weighted sum of the
    /// components' distribution functions; and the returned `(dτ/du)/τ` is
    /// `1/(τ p)` at the summed density `p`, so each component's own normalised
    /// density integrates to one under it. Both are read off the components'
    /// definitions, not off the mixture. The draw runs on a midpoint grid of the
    /// unit coordinate, so both checks are deterministic: a count of grid points
    /// below `τ` is off by under one per segment, and each integral by under one
    /// grid step of its largest value, `1/c` for the smallest weight `c`, per
    /// segment edge.
    #[test]
    fn a_three_pole_tau_mixture_draws_its_density_over_a_bounded_range() {
        let (s, tau_min, tau_max) = (1e8f64, 1e-4f64, 1e-2f64);
        // Poles at `τ₀` = 1e-3, 3e-3 and 8e-3 with `MΓ/s` = 5e-5, 1.5e-4 and
        // 4e-4: the ceiling sits five half-widths above the upper one, and the
        // middle pole's segment starts neither at the log map's end nor at the
        // last pole's.
        let line = |tau0: f64, w: f64| {
            let mass = (tau0 * s).sqrt();
            (mass, w * s / mass)
        };
        let (a, m, b) = (line(1e-3, 5e-5), line(3e-3, 1.5e-4), line(8e-3, 4e-4));
        let mix = TauMixture::from_counts(1, vec![(a, 1), (m, 1), (b, 2)], s, tau_min, tau_max)
            .expect("every pole is in range");
        let weights: Vec<f64> = mix.poles.iter().map(|p| p.weight).collect();
        let fifth = 1.0 / 5.0;
        assert_eq!(
            (mix.log_weight, weights),
            (fifth, vec![fifth, fifth, 2.0 / 5.0])
        );

        let ln_range = (tau_max / tau_min).ln();
        // A component's distribution function and density at `τ`.
        let log = move |tau: f64| ((tau / tau_min).ln() / ln_range, 1.0 / (tau * ln_range));
        let breit_wigner = |(mass, width): (f64, f64)| {
            let (tau0, w) = (mass * mass / s, mass * width / s);
            let lo = ((tau_min - tau0) / w).atan();
            let norm = ((tau_max - tau0) / w).atan() - lo;
            move |tau: f64| {
                (
                    (((tau - tau0) / w).atan() - lo) / norm,
                    w / ((tau - tau0).powi(2) + w * w) / norm,
                )
            }
        };
        let (bw_a, bw_m, bw_b) = (breit_wigner(a), breit_wigner(m), breit_wigner(b));
        /// A name, the weight, and the distribution function and density at `τ`.
        type Component<'f> = (&'f str, f64, &'f dyn Fn(f64) -> (f64, f64));
        let components: [Component; 4] = [
            ("log", fifth, &log),
            ("pole a", fifth, &bw_a),
            ("pole m", fifth, &bw_m),
            ("pole b", 2.0 / 5.0, &bw_b),
        ];

        assert_eq!(mix.draw(0.0).0, tau_min);
        assert!((mix.draw(1.0).0 / tau_max - 1.0).abs() < 1e-9);
        let n = 400_000;
        let draws: Vec<(f64, f64)> = (0..n)
            .map(|i| mix.draw((i as f64 + 0.5) / n as f64))
            .collect();
        assert!(draws
            .iter()
            .all(|&(tau, _)| (tau_min..=tau_max).contains(&tau)));

        let count_bound = components.len() as f64 / n as f64;
        for t in [
            1.5e-4, 5e-4, 9.5e-4, 1e-3, 1.05e-3, 2.8e-3, 3e-3, 3.3e-3, 7.6e-3, 8e-3, 8.8e-3, 9.9e-3,
        ] {
            let below = draws.iter().filter(|&&(tau, _)| tau <= t).count() as f64 / n as f64;
            let want: f64 = components.iter().map(|(_, c, f)| c * f(t).0).sum();
            assert!(
                (below - want).abs() < count_bound,
                "P(τ ≤ {t}): drawn {below}, the components' {want}"
            );
        }
        let integral_bound = components.len() as f64 / fifth / n as f64;
        for (name, _, f) in components {
            let integral = draws
                .iter()
                .map(|&(tau, jac)| f(tau).1 * tau * jac)
                .sum::<f64>()
                / n as f64;
            eprintln!("{name}: ∫ p dτ = {integral:.9}");
            assert!(
                (integral - 1.0).abs() < integral_bound,
                "{name}: ∫ p dτ = {integral} under the mixture's weight"
            );
        }
    }

    /// `breit-wigner` with no whole-state pole inside the range is the log map,
    /// point for point: Drell–Yan above `m_ll > 150 GeV` puts the `Z` pole below
    /// `τ_min`, so the mixture has no Breit–Wigner component.
    #[test]
    fn the_breit_wigner_map_without_a_pole_in_range_is_the_log_map() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  150.0 = mmll\n",
        )
        .expect("run card");
        let groups = derive_flavor_groups(enumerate("p p > e+ e-", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = ProtonIntegrand::new_with_maps(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            BEAMS,
            MU_F,
            MapOptions {
                tau: Some(TauMap::BreitWigner),
                ..MapOptions::fixed(MapChoices::LEGACY)
            },
        )
        .expect("integrand");
        assert!(integ.tau_mixture.is_none());
        let mut stream = SubStream::from_stream(0x7A0_5555, 5);
        for _ in 0..1000 {
            let u = stream.uniforms::<f64>(2);
            let (bw, log) = (
                integ.map_point_with(TauMap::BreitWigner, &u),
                integ.map_point_with(TauMap::Log, &u),
            );
            let bits = |p: &OuterPoint| [p.x1, p.x2, p.sqrt_shat, p.jac].map(f64::to_bits);
            assert_eq!(bits(&bw), bits(&log), "{u:?}");
        }
    }

    /// The rule judges a whole-state resonance's narrowness over the range the
    /// `τ` map draws, which a decay chain's window bounds. At `Γ_Z` = 0.1 GeV the
    /// `Z` of `p p > e+ e-` above `m_ll > 50 GeV` holds about 2e-4 of the log
    /// map's unit interval and takes the Breit–Wigner mixture; `p p > z, z > e+ e-`
    /// confines the draw to the `Z`'s ±15Γ window, where it holds about 3e-2,
    /// and keeps the log map, as card 048's chain does.
    #[test]
    fn the_tau_rule_reads_the_range_a_decay_window_bounds() {
        let m = model();
        let card: crate::ufo::slha::ParamCard = "DECAY 23 0.1\n".parse().expect("param card");
        let evaluated = EvaluatedModel::from_model_card(m.clone(), &card).expect("the card binds");
        let shape = |process: &str, card: &RunCard| {
            let groups = derive_flavor_groups(enumerate(process, &m), &m, &evaluated, card)
                .expect("flavour groups");
            process_shape(&groups, &evaluated, SQRT_S_HAD)
        };
        let open = shape("p p > e+ e-", &llj_card());
        let chain = shape("p p > z, z > e+ e-", &RunCard::default());
        assert!(open.whole_state_resonance && open.narrow_whole_state_resonance);
        assert!(chain.whole_state_resonance && !chain.narrow_whole_state_resonance);
        let rule = MapOptions::default();
        assert_eq!(rule.resolve(&open).tau, TauMap::BreitWigner);
        assert_eq!(rule.resolve(&chain).tau, TauMap::Log);
    }

    /// The multi-subprocess hadronic process the grouping rule is measured on:
    /// two beam multiparticles, two coupling classes, and a jet that is a gluon
    /// in one arrangement and a quark in the other.
    const LLJ: &str = "p p > l+ l- j QCD=2 QED=2";

    /// The hadronic process whose flavour groups join subprocesses across all three
    /// colour-rep relations: equal (`u u > u u` with `c c > c c`), globally conjugate
    /// (`g u > g u` with `g u~ > g u~`) and partially conjugate — the crossing class,
    /// `u c > u c` with `u c~ > u c~`, which no slot operation relates.
    const JJ: &str = "p p > j j";

    fn model() -> Arc<UFOModel> {
        sm_model(SMRestrict::Default)
    }

    fn enumerate(process: &str, model: &UFOModel) -> Vec<DiagramSet> {
        let opts = ParsingOptions::default();
        let card = parse_proc_card(&format!("generate {process}"), &opts).expect("proc card");
        generate_from_proc_card(&card, model).expect("enumeration")
    }

    /// An incoming particle with no parton density on a proton beam is refused
    /// before any subprocess is compiled, naming it: a lepton (`e+ e-` on an
    /// explicit `lpp = 1` card, or `ta+ ta-`, which MadGraph's default card
    /// leaves on proton beams) and a W.
    #[test]
    fn an_untabulated_beam_parton_is_refused() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse("1 = lpp1\n1 = lpp2\n").expect("card");
        for (process, particle) in [
            ("e+ e- > mu+ mu-", "e+"),
            ("ta+ ta- > mu+ mu-", "ta+"),
            ("w+ d > u g", "W+"),
        ] {
            match derive_flavor_groups(enumerate(process, &m), &m, &evaluated, &card) {
                Err(ProtonError::UntabulatedParton { particle: p, .. }) => {
                    assert_eq!(p, particle, "{process}")
                }
                Err(e) => panic!("{process}: {e}"),
                Ok(_) => panic!("{process}: decomposed"),
            }
        }
    }

    fn derive(process: &str, model: &UFOModel, evaluated: &EvaluatedModel) -> FlavorGroups {
        derive_flavor_groups(
            enumerate(process, model),
            model,
            evaluated,
            &RunCard::default(),
        )
        .expect("flavour groups")
    }

    /// Probe points at energies and on a stream the partition was *not* derived
    /// from, so a within-group agreement measured here is a prediction.
    ///
    /// These points serve the partition — that a subprocess matches exactly one
    /// group and that no two groups agree — and the mirror *identity*, both of
    /// which are energy-independent claims. The mirror term's *visibility* is
    /// not, so it is measured on a ladder of its own against
    /// `mirror_visibility_floor` rather than on these three energies.
    fn fresh_points(final_masses: &[f64]) -> Vec<Vec<V>> {
        let mut points = Vec::new();
        for (i, sqrt_s) in [220.0f64, 740.0, 2100.0].into_iter().enumerate() {
            let rambo = RamboChannel::<f64>::new(sqrt_s, final_masses.to_vec());
            let mut stream = SubStream::from_stream(0x0FF5_E7ED, i as u64);
            for _ in 0..12 {
                let u = stream.uniforms::<f64>(rambo.ndim());
                let drawn = rambo.sample(&u);
                let e = sqrt_s / 2.0;
                let mut momenta = vec![V::new(e, 0.0, 0.0, e), V::new(e, 0.0, 0.0, -e)];
                momenta.extend(drawn.momenta.iter().cloned());
                points.push(momenta);
            }
        }
        points
    }

    fn m2_trace(
        evaluator: &AmplitudeEvaluator,
        evaluated: &EvaluatedModel,
        points: &[Vec<V>],
    ) -> Vec<f64> {
        let bound = BoundAmplitude::<f64>::bind(evaluator, evaluated);
        let mut scratch = bound.scratch_space();
        points
            .iter()
            .map(|k| bound.eval_m2(k, &mut scratch))
            .collect()
    }

    /// A synthetic parton distribution whose `x·f` differs per flavour and whose
    /// `x` shape differs per flavour too, so a luminosity that swapped the two
    /// beam orderings or dropped one of them produces a different number. A
    /// common `x` shape would make the two orderings equal and the check vacuous.
    fn probe_pdf() -> PdfMember {
        let flavors = vec![-4, -3, -2, -1, 1, 2, 3, 4, 21];
        let x = vec![1e-7, 1.0];
        let q2 = vec![1.0, 1e8];
        let mut xf = Vec::new();
        for ix in 0..x.len() {
            for iq in 0..q2.len() {
                for ifl in 0..flavors.len() {
                    let shape = 1.0 + ix as f64 * 0.1 * (ifl + 1) as f64;
                    xf.push(0.01 * (ifl + 1) as f64 * shape * (1.0 + 0.5 * iq as f64));
                }
            }
        }
        PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
    }

    /// [`probe_pdf`] restricted to `alive`: every other flavour is absent from the
    /// grid and so carries exactly zero, which switches off the flavour groups whose
    /// initial states need it while leaving their sampling channels in the mixture.
    fn probe_pdf_restricted(alive: &[i32]) -> PdfMember {
        let flavors = alive.to_vec();
        let x = vec![1e-7, 1.0];
        let q2 = vec![1.0, 1e8];
        let mut xf = Vec::new();
        for ix in 0..x.len() {
            for iq in 0..q2.len() {
                for ifl in 0..flavors.len() {
                    let shape = 1.0 + ix as f64 * 0.1 * (ifl + 1) as f64;
                    xf.push(0.01 * (ifl + 1) as f64 * shape * (1.0 + 0.5 * iq as f64));
                }
            }
        }
        PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
    }

    /// A probe distribution whose `x` shape differs *sharply* per flavour, so which
    /// beam a momentum fraction belongs to changes the luminosity shares by a wide
    /// margin. [`probe_pdf`] is flat enough in `x` that exchanging `x₁` and `x₂`
    /// barely moves them, which would leave the beam orientation unpinned.
    fn beam_asymmetric_pdf() -> PdfMember {
        let flavors = vec![-4, -3, -2, -1, 1, 2, 3, 4, 21];
        let x = vec![1e-7, 1e-4, 1e-2, 1.0];
        let q2 = vec![1.0, 1e8];
        let mut xf = Vec::new();
        for ix in 0..x.len() {
            for iq in 0..q2.len() {
                for ifl in 0..flavors.len() {
                    let slope = (1.0 + ix as f64).powi(ifl as i32 + 1);
                    xf.push(0.01 * (ifl + 1) as f64 * slope * (1.0 + 0.5 * iq as f64));
                }
            }
        }
        PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
    }

    /// The ladder's own shape, which no grouping outcome pins: the partition would
    /// still come out right if a rung were silently dropped or left below its
    /// final state's threshold.
    #[test]
    fn the_probe_ladder_reaches_below_the_electroweak_scale_and_onto_the_pole() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let m_z = s_channel_resonance(&m, &evaluated).expect("the SM has a massive Z");

        // A massless final state: five distinct rungs over two decades, one of
        // them the pole and one of them below the electroweak scale.
        let massless = probe_energies([0.0, 0.0], &[0.0, 0.0, 0.0], Some(m_z));
        assert_eq!(massless.len(), 5);
        assert!(massless[0] < 91.0, "no rung below the electroweak scale");
        assert!(
            massless.contains(&m_z),
            "the pole is not a rung: {massless:?}"
        );
        assert!(
            massless.last().unwrap() / massless[0] > 50.0,
            "ladder too narrow"
        );

        // A heavy final state: every rung sits above its threshold, and the ones
        // that would not collapse onto the floor instead of repeating a point.
        let m_t = evaluated.mass(m.particle_id("t").expect("t in the SM"));
        let heavy = probe_energies([0.0, 0.0], &[m_t, m_t], Some(m_z));
        assert!(
            heavy.iter().all(|&e| e > 2.0 * m_t),
            "a rung below the t t~ threshold: {heavy:?}"
        );
        assert!(
            heavy.windows(2).all(|w| w[1] > w[0]),
            "rungs repeat: {heavy:?}"
        );
    }

    #[test]
    fn llj_partitions_into_six_groups_of_four_concrete_subprocesses() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(LLJ, &m, &evaluated);

        assert_eq!(groups.subprocess_count(), 24);
        assert_eq!(groups.groups().len(), 6);

        // Each group is one coupling class × one colour arrangement: two quark
        // generations × two lepton flavours, all with the same `|M|²`.
        let mut initial_states: BTreeSet<[i32; 2]> = BTreeSet::new();
        for g in groups.groups() {
            assert_eq!(g.members().len(), 4);
            let pairs: BTreeSet<[i32; 2]> = g.members().iter().map(|s| s.incoming).collect();
            assert_eq!(pairs.len(), 2, "a group should hold two quark generations");
            // Two lepton flavours per initial state; `q q̄` groups share the
            // outgoing gluon, so it is the whole assignment that must be distinct.
            let distinct: BTreeSet<([i32; 2], &[i32])> = g
                .members()
                .iter()
                .map(|s| (s.incoming, &s.outgoing[..]))
                .collect();
            assert_eq!(distinct.len(), 4);
            initial_states.extend(pairs);
        }
        // Eight gluon-quark initial states and four annihilations, one ordering each.
        assert_eq!(initial_states.len(), 12);

        let averages: BTreeSet<String> = groups
            .groups()
            .iter()
            .map(|g| format!("{:.6}", g.spin_color_average()))
            .collect();
        let expected: BTreeSet<String> = [1.0 / 96.0, 1.0 / 36.0]
            .iter()
            .map(|v| format!("{v:.6}"))
            .collect();
        assert_eq!(averages, expected);
    }

    /// The mirrored ordering carries luminosity exactly where the card generated
    /// it: nowhere on a line written in one beam ordering, on every unequal pair
    /// of a multiparticle line, and nowhere on two lines writing the two
    /// orderings, each of which carries its own direct term instead.
    #[test]
    fn mirror_luminosity_follows_the_orderings_the_card_generated() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let mut f1 = [0.0; FLAVOR_SLOTS];
        let mut f2 = [0.0; FLAVOR_SLOTS];
        for k in 0..FLAVOR_SLOTS {
            f1[k] = 1.0 + k as f64;
            f2[k] = 1.0 / (2.0 + k as f64);
        }
        let terms = |card: &str| -> Vec<([i32; 2], bool, [f64; 2])> {
            let groups = derive(card, &m, &evaluated);
            groups
                .groups()
                .iter()
                .flat_map(|g| {
                    (0..g.members().len()).map(move |i| {
                        let s = &g.members()[i];
                        (
                            s.incoming,
                            s.has_mirror(),
                            g.member_luminosity_rows(i, &f1, &f2),
                        )
                    })
                })
                .collect()
        };
        let lumi = |a: i32, b: i32| f1[flavor_slot(a).unwrap()] * f2[flavor_slot(b).unwrap()];

        for (card, [a, b]) in [("u u~ > e+ e-", [2, -2]), ("u g > u z", [2, 21])] {
            let t = terms(card);
            assert_eq!(t.len(), 1, "{card}");
            assert_eq!(t[0], ([a, b], false, [lumi(a, b), 0.0]), "{card}");
            assert!(
                !derive(card, &m, &evaluated).groups()[0].has_mirror(),
                "{card}"
            );
        }

        for (card, firsts) in [
            ("u u~ > e+ e-\nadd process u~ u > e+ e-", [[2, -2], [-2, 2]]),
            ("u g > u z\nadd process g u > u z", [[2, 21], [21, 2]]),
        ] {
            let mut t = terms(card);
            t.sort_by_key(|(i, ..)| firsts.iter().position(|f| f == i));
            let expect: Vec<_> = firsts
                .iter()
                .map(|&[a, b]| ([a, b], false, [lumi(a, b), 0.0]))
                .collect();
            assert_eq!(t, expect, "{card}");
        }

        let t = terms("p p > e+ e-");
        assert_eq!(t.len(), 4, "u u~, c c~, d d~, s s~, each once");
        for ([a, b], mirrored, l) in t {
            assert!(mirrored, "{a} {b}");
            // The exchanged event reads each parton at its own fraction, on the
            // other beam: the direct product again.
            assert_eq!(l, [lumi(a, b), lumi(a, b)], "{a} {b}");
        }
    }

    /// The partition predicts, rather than merely records: members agree at points
    /// it was not fitted on, and distinct groups disagree by a wide margin there.
    #[test]
    fn group_members_agree_where_the_partition_was_not_measured() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(LLJ, &m, &evaluated);
        let points = fresh_points(&groups.groups()[0].final_masses());

        let representatives: Vec<Vec<f64>> = groups
            .groups()
            .iter()
            .map(|g| m2_trace(g.evaluator(), &evaluated, &points))
            .collect();

        // Every enumerated subprocess is re-derived from the card and matched
        // against the partition, so both halves are checked: that it agrees with
        // the group it was put in, and that the group claims it as a member.
        let mut worst_within = 0.0f64;
        let mut matched = 0usize;
        for set in enumerate(LLJ, &m).iter().filter(|s| !s.diagrams.is_empty()) {
            let evaluator = compile_class(set, &m, &evaluated).expect("subprocess compiles");
            let legs = process_external_legs(&evaluator, &m, &evaluated);
            let flows = evaluator.color_flow_tags().clone();
            let flow_permutation = (0..evaluator.n_flows()).collect();
            let outgoing: Vec<i32> = legs[2..].iter().map(|l| l.pdg).collect();
            let outgoing_polarizations = evaluator.polarizations()[2..].to_vec();
            let subprocess = Subprocess {
                mirrored: set.mirrored,
                process: 1,
                incoming: [legs[0].pdg, legs[1].pdg],
                symmetry_factor: Subprocess::count_symmetry_factor(
                    &outgoing,
                    &outgoing_polarizations,
                ),
                outgoing,
                outgoing_polarizations,
                colors: evaluator.external_colors().iter().map(|l| l.rep).collect(),
                flows,
                flow_permutation,
            };
            let trace = m2_trace(&evaluator, &evaluated, &points);
            let hits: Vec<usize> = (0..groups.groups().len())
                .filter(|&i| worst_rel(&representatives[i], &trace) < 1e-12)
                .collect();
            assert_eq!(
                hits.len(),
                1,
                "{} matches {} groups at fresh points",
                label(set),
                hits.len()
            );
            assert!(
                groups.groups()[hits[0]].members().contains(&subprocess),
                "{} agrees with a group that does not list it",
                label(set)
            );
            worst_within = worst_within.max(worst_rel(&representatives[hits[0]], &trace));
            matched += 1;
        }
        assert_eq!(matched, groups.subprocess_count());

        let mut min_cross = f64::INFINITY;
        for (i, a) in representatives.iter().enumerate() {
            for b in &representatives[i + 1..] {
                min_cross = min_cross.min(worst_rel(a, b));
            }
        }
        eprintln!("within-group {worst_within:.3e}, cross-group {min_cross:.3e}");
        assert!(
            min_cross > 0.1,
            "two groups differ by only {min_cross:.3e}; the partition is not a coupling distinction"
        );
    }

    /// A subprocess two decay assignments reach (`g g > u u~ c c~` from
    /// `g g > z j j, z > j j`) is two members, one per assignment, each in the group
    /// whose `|M|²` is its own at points the partition was not measured on. The
    /// two assignments' `|M|²` agree, each in its own leg order, only through a
    /// flavour symmetry (u ↔ c here), and then they share a group with two luminosity
    /// terms, as MadGraph's one matrix element with two PDF terms does.
    #[test]
    fn each_decay_assignment_of_one_subprocess_is_a_member() {
        const CHAIN: &str = "g g > z j j, z > j j";
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(CHAIN, &m, &evaluated);
        let points = fresh_points(&groups.groups()[0].final_masses());
        let representatives: Vec<Vec<f64>> = groups
            .groups()
            .iter()
            .map(|g| m2_trace(g.evaluator(), &evaluated, &points))
            .collect();

        let sets: Vec<DiagramSet> = enumerate(CHAIN, &m)
            .into_iter()
            .filter(|s| !s.diagrams.is_empty())
            .collect();
        assert_eq!(sets.len(), 16);
        assert_eq!(groups.subprocess_count(), sets.len());
        let mut placed: BTreeMap<(Vec<i32>, Vec<i32>), Vec<usize>> = BTreeMap::new();
        for set in &sets {
            let evaluator = compile_class(set, &m, &evaluated).expect("subprocess compiles");
            let legs = process_external_legs(&evaluator, &m, &evaluated);
            let incoming = [legs[0].pdg, legs[1].pdg];
            let outgoing: Vec<i32> = legs[2..].iter().map(|l| l.pdg).collect();
            let trace = m2_trace(&evaluator, &evaluated, &points);
            let hits: Vec<usize> = (0..groups.groups().len())
                .filter(|&i| worst_rel(&representatives[i], &trace) < 1e-12)
                .collect();
            assert_eq!(
                hits.len(),
                1,
                "{} matches {} groups",
                label(set),
                hits.len()
            );
            let group = &groups.groups()[hits[0]];
            assert_eq!(
                group
                    .members()
                    .iter()
                    .filter(|s| s.incoming == incoming && s.outgoing == outgoing)
                    .count(),
                1,
                "{} is not a member of the group it agrees with",
                label(set)
            );
            let mut content = outgoing.clone();
            content.sort_unstable();
            placed
                .entry((incoming.to_vec(), content))
                .or_default()
                .push(hits[0]);
        }
        let shared: Vec<_> = placed.iter().filter(|(_, g)| g.len() > 1).collect();
        assert_eq!(shared.len(), 6, "{placed:?}");
        for (content, in_groups) in &shared {
            assert_eq!(in_groups.len(), 2, "{content:?}");
            eprintln!("{content:?}: assignments in groups {in_groups:?}");
        }

        // Every member carries its own luminosity: at unit parton densities each
        // is one term, so the groups' terms add up to one per subprocess.
        let ones: FlavorRow = [1.0; FLAVOR_SLOTS];
        let terms: f64 = groups
            .groups()
            .iter()
            .map(|g| g.luminosity_rows(&ones, &ones)[0])
            .sum();
        assert_eq!(terms, sets.len() as f64);
    }

    /// The mirror identity `|M_{b a}(E)|² = |M_{a b}(q)|²`, with `E` the exchanged
    /// event the integrand writes ([`exchange_into`]: the sampled point rotated by
    /// π about the x axis, beams exchanged), against explicitly enumerated
    /// mirrored subprocesses.
    ///
    /// This is the term the enumeration does not produce: only one ordering of
    /// each unordered initial state exists, and its parton luminosity is not the
    /// other's. The identity control is the load-bearing half — the mirrored
    /// subprocess at the sampled momenta with only the beams' flavours exchanged
    /// is what writing the exchanged event *unrotated* would amount to, and it
    /// has to be wrong by enough to be seen.
    ///
    /// How much is enough is a function of `s-hat`, not a constant, and it is not
    /// a statement about the *weakest* point: the visibility vanishes wherever
    /// the two orderings happen to agree, so a minimum over random draws is a
    /// property of the sample size — it falls by a decade from 32 draws to 512 at
    /// every energy. The control is therefore stated on the tenth percentile,
    /// against `mirror_visibility_floor`, over a ladder that reaches well below
    /// the electroweak scale.
    ///
    /// What this cannot see: `|M|²` is invariant under a further reflection in the
    /// `xz` plane, so the sign of `p_y` in `R` is unpinned — asserted below as a
    /// measured fact rather than left as an assumption. What `R` must do is
    /// reverse `p_z`, and that is what the identity control pins.
    #[test]
    fn the_mirrored_beam_ordering_needs_the_reflected_matrix_element() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(LLJ, &m, &evaluated);
        let points = fresh_points(&groups.groups()[0].final_masses());

        let (mut worst_mirror, mut worst_py) = (0.0f64, 0.0f64);
        let pairs = mirror_pairs(&m, &evaluated, &groups);
        for (g, mirror_eval) in &pairs {
            let bound = BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated);
            let mut scratch = bound.scratch_space();
            let mirror_bound = BoundAmplitude::<f64>::bind(mirror_eval, &evaluated);
            let mut mirror_scratch = mirror_bound.scratch_space();

            let mut exchanged = Vec::new();
            for k in &points {
                let target = bound.eval_m2(k, &mut scratch);
                let rel = |x: f64| (x - target).abs() / target.abs().max(f64::MIN_POSITIVE);

                exchange_into(k, &mut exchanged);
                worst_mirror =
                    worst_mirror.max(rel(mirror_bound.eval_m2(&exchanged, &mut mirror_scratch)));

                let py_flipped: Vec<V> = k
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        if i < g.n_in() {
                            *p
                        } else {
                            V::new(p.e(), p.px(), -p.py(), p.pz())
                        }
                    })
                    .collect();
                let direct = bound.eval_m2(k, &mut scratch);
                let flipped = bound.eval_m2(&py_flipped, &mut scratch);
                worst_py =
                    worst_py.max((direct - flipped).abs() / direct.abs().max(f64::MIN_POSITIVE));
            }
        }
        eprintln!(
            "mirror identity worst {worst_mirror:.3e}; an xz reflection alone moves |M|² by \
             {worst_py:.3e}"
        );
        // The bound is set by the probe points, not by the identity. One of the 36
        // RAMBO draws is 8e-10 off the light cone and 2e-12 off momentum
        // conservation, where the two independently compiled programs route the
        // gauge-dependent parts differently and land 5.4e-13 apart; every other
        // point agrees to 4.4e-15. Nothing downstream sees this: the integrand
        // evaluates *one* program at both arguments.
        assert!(
            worst_mirror < 1e-11,
            "the mirrored subprocess at the exchanged event disagrees with the sampled \
             point's matrix element by {worst_mirror:.3e}"
        );
        assert!(
            worst_py < 1e-12,
            "|M|² moved by {worst_py:.3e} under a reflection in the xz plane, so the sign of p_y \
             in the mirror map is pinned after all and this test's blind spot is misstated"
        );

        // What an unrotated exchanged event would cost, as a function of s-hat
        // rather than as one number: at each rung, nine draws in ten move by more
        // than the floor.
        let masses = groups.groups()[0].final_masses();
        for sqrt_s in [25.0f64, 65.0, 150.0, 400.0, 1200.0] {
            let rels = mirror_visibility(&evaluated, &pairs, &masses, sqrt_s, 32, 0x0FF5_E7ED);
            let p10 = rels[((rels.len() as f64 - 1.0) * 0.10) as usize];
            let floor = mirror_visibility_floor(sqrt_s);
            eprintln!(
                "  sqrt(s-hat) {sqrt_s:7.1}: tenth-percentile visibility {p10:.3e}, \
                 floor {floor:.3e} ({:.2}x)",
                p10 / floor
            );
            assert!(
                p10 > floor,
                "at sqrt(s-hat) = {sqrt_s} nine draws in ten move |M|² by only {p10:.3e}, under \
                 the measured floor {floor:.3e}; an unrotated exchanged event would not be \
                 visible there"
            );
        }
    }

    /// Each ordering's term of an accepted point is the physical term of the event
    /// that ordering writes, assembled from parts that share no code with the
    /// integrand's: the member's densities read straight from the parton
    /// distribution at the partons' own fractions and beams, the mirrored
    /// subprocess compiled from **its own** proc card evaluated at the exchanged
    /// event ([`exchange_into`]), and the group's filter applied to the lab-frame
    /// record of that event ([`ProtonIntegrand::record_momenta`]). Between beams of
    /// 6500 and 4000 GeV, so the two orderings' events are boosted differently.
    ///
    /// Proton–proton symmetry then makes a mirrored member's two terms equal
    /// wherever both events pass the cuts: the exact-symmetry gate. MadEvent's
    /// `IMIRROR = 2` meets it point by point, which is why its mirror term is
    /// sampled where its direct term is. The construction that kept the beams
    /// and rotated only the outgoing legs met it in expectation only, reading
    /// `f_b(x₁)·f_a(x₂)·|M(p₁, p₂, R q)|²` at the point: the known-wrong reading,
    /// asserted to be rejected at most points so the gate can tell the two apart.
    ///
    /// What it cannot see: anything the integrand and this oracle share — the
    /// cut filter, the representative's compiled amplitude for the direct term,
    /// and the scales, which are fixed here (the clustered scales of the two
    /// orderings are pinned by `matched_terms_carry_each_member_s_own_reweighting`).
    #[test]
    fn each_ordering_carries_the_term_of_the_event_it_writes() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let (groups, _) = llj_setup(&m, &evaluated);
        let pdf = beam_asymmetric_pdf();
        let amps = bind_all(&groups, &evaluated);
        let (e1, e2) = (6500.0, 4000.0);
        let integ = ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::new(e1, e2),
            MU_F,
        )
        .expect("integrand");
        let pairs = mirror_pairs(&m, &evaluated, &groups);
        let q2 = MU_F * MU_F;
        let xf = |pdg: i32, x: f64| pdf.xfx_q2(pdg, x, q2);
        let rel = |a: f64, b: f64| (a - b).abs() / a.abs().max(b.abs()).max(f64::MIN_POSITIVE);

        let events = find_events(&integ, 0x0E1D_E0A2, |_| true, 300);
        let (mut worst, mut worst_symmetry) = (0.0f64, 0.0f64);
        let (mut mirrored_terms, mut symmetric, mut one_sided, mut old_rejected) = (0, 0, 0, 0);
        let mut exchanged = Vec::new();
        for event in &events {
            let split = integ.ordering_contributions(event);
            let [x1, x2] = event.x;
            let lab = integ.record_momenta(event, BeamOrdering::Direct);
            let written = integ.record_momenta(event, BeamOrdering::Exchanged);
            assert!(rel(written[0].e(), x2 * e1) < 1e-12, "beam 1 carries x₂");
            assert!(rel(written[1].e(), x1 * e2) < 1e-12, "beam 2 carries x₁");
            exchange_into(&event.cm, &mut exchanged);
            for (gi, (g, mirror_eval)) in pairs.iter().enumerate() {
                let rep = BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated);
                let mirror = BoundAmplitude::<f64>::bind(mirror_eval, &evaluated);
                let m2 = rep.eval_m2(&event.cm, &mut rep.scratch_space());
                let m2_written = mirror.eval_m2(&exchanged, &mut mirror.scratch_space());
                let cut = [g.cuts().pass(&lab), g.cuts().pass(&written)];
                let (mut direct, mut mirrored, mut old) = (0.0, 0.0, 0.0);
                for member in g.members() {
                    let [a, b] = member.incoming;
                    let s = member.symmetry_factor() * g.spin_color_average();
                    direct += s * xf(a, x1) * xf(b, x2) * m2;
                    if member.has_mirror() {
                        // Beam 1 carries `b` at x₂, beam 2 carries `a` at x₁.
                        mirrored += s * xf(b, x2) * xf(a, x1) * m2_written;
                        let mut kept = event.cm[..2].to_vec();
                        kept.extend(
                            event.cm[2..]
                                .iter()
                                .map(|p| V::new(p.e(), p.px(), -p.py(), -p.pz())),
                        );
                        old += s
                            * xf(b, x1)
                            * xf(a, x2)
                            * rep.eval_m2(&kept, &mut rep.scratch_space());
                    }
                }
                let want = [
                    if cut[0] { direct } else { 0.0 },
                    if cut[1] { mirrored } else { 0.0 },
                ];
                for o in 0..2 {
                    worst = worst.max(rel(split[gi][o], want[o]));
                }
                if mirrored != 0.0 && cut[1] {
                    mirrored_terms += 1;
                    old_rejected += usize::from(rel(old, mirrored) > 1e-3);
                }
                if cut == [true, true]
                    && g.has_mirror()
                    && g.members().iter().all(Subprocess::has_mirror)
                {
                    symmetric += 1;
                    worst_symmetry = worst_symmetry.max(rel(split[gi][0], split[gi][1]));
                }
                one_sided += usize::from(g.has_mirror() && cut[0] != cut[1]);
            }
        }
        eprintln!(
            "ordering terms: worst {worst:.2e} against the written events' own terms; \
             {symmetric} fully mirrored group terms symmetric to {worst_symmetry:.2e}; \
             {one_sided} cut on one ordering only; the beams-kept reading rejected on \
             {old_rejected} of {mirrored_terms} mirrored terms"
        );
        assert!(
            worst < 1e-10,
            "an ordering's term is off its event's by {worst:.2e}"
        );
        assert!(
            worst_symmetry < 1e-12,
            "a mirrored group's two orderings differ by {worst_symmetry:.2e}"
        );
        assert!(symmetric > 100, "{symmetric} symmetric terms compared");
        assert!(one_sided > 0, "no point separates the two orderings' cuts");
        assert!(
            old_rejected * 10 > mirrored_terms * 9,
            "the beams-kept reading agrees with the written event's term on {} of \
             {mirrored_terms} points, so this gate could not reject it",
            mirrored_terms - old_rejected
        );
    }

    /// `u~ u > u u~` compiled as its own line equals `u u~ > u u~` at the exchanged
    /// event ([`exchange_into`]: every leg rotated by π about x, the beams swapped):
    /// the two are one configuration with its legs listed in another order. The
    /// pairings that differ between them are an initial-state line with a
    /// final-state line (s channel) against two mixed lines (t channel), so the
    /// relative Fermi sign of the two must not read the order the legs are listed
    /// in. Controls: the distinct-flavour line, the same mirrored process with its
    /// outgoing legs listed the other way, and C-conjugate lines at one point.
    #[test]
    fn antiquark_first_line_with_its_flavour_in_the_final_state() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let m2 = |process: &str, ext: &[V]| {
            let set = enumerate(process, &m)
                .into_iter()
                .find(|s| !s.diagrams.is_empty())
                .expect("enumerates");
            let eval = compile_class(&set, &m, &evaluated).expect("compiles");
            let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
            bound.eval_m2(ext, &mut bound.scratch_space())
        };
        let agree = |what: &str, a: f64, b: f64| {
            let rel = (a - b).abs() / a;
            assert!(
                rel < 1e-12,
                "{what}: {a:.12e} against {b:.12e}, rel {rel:.3e}"
            );
        };
        let (th, ph, e) = (0.7f64, 0.3f64, 250.0);
        let k = [
            e * th.sin() * ph.cos(),
            e * th.sin() * ph.sin(),
            e * th.cos(),
        ];
        let cm = vec![
            V::new(e, 0.0, 0.0, e),
            V::new(e, 0.0, 0.0, -e),
            V::new(e, k[0], k[1], k[2]),
            V::new(e, -k[0], -k[1], -k[2]),
        ];
        let mut exchanged = Vec::new();
        exchange_into(&cm, &mut exchanged);
        for (direct, mirrored) in [
            ("u u~ > u u~", "u~ u > u u~"),
            ("u u~ > d d~", "u~ u > d d~"),
        ] {
            agree(
                &format!("{direct} against {mirrored} at the exchanged event"),
                m2(direct, &cm),
                m2(mirrored, &exchanged),
            );
        }
        let swapped = vec![exchanged[0], exchanged[1], exchanged[3], exchanged[2]];
        agree(
            "u u~ > u u~ against u~ u > u~ u at the exchanged event, outgoing legs swapped",
            m2("u u~ > u u~", &cm),
            m2("u~ u > u~ u", &swapped),
        );
        // QCD is C-invariant: a line equals its conjugate at the same momenta.
        for (quarks, antiquarks) in [
            ("u u > u u", "u~ u~ > u~ u~"),
            ("u c > u c", "u~ c~ > u~ c~"),
            ("u u~ > u u~", "u~ u > u~ u"),
            ("u u~ > u~ u", "u~ u > u u~"),
        ] {
            agree(
                &format!("{quarks} against {antiquarks}"),
                m2(quarks, &cm),
                m2(antiquarks, &cm),
            );
        }
    }

    /// Under the pairing-weighted `cut_decays` exemption each ordering's term of
    /// an accepted point carries the weight of the event that ordering writes:
    /// `Σ_p |M_p|² / Σ_q |M_q|²` over the pairings whose filters accept that
    /// event, with the mirrored ordering's per-pairing amplitudes compiled from
    /// **its own** process line and evaluated at the exchanged event. Between
    /// beams of 6500 and 4000 GeV with a tight rapidity cut, so the two events
    /// often pass different pairings.
    ///
    /// What it cannot see: anything the integrand and this oracle share, the
    /// filters' thresholds and the representative's compiled amplitude; the
    /// partition of the diagrams into pairings is read with the same
    /// [`ForcedResonances`] on both sides.
    #[test]
    fn each_ordering_carries_the_pairing_weight_of_its_event() {
        use crate::cuts::{diagram_forced_lines, ForcedResonances};
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  F = cut_decays\n  20.0 = ptj\n  1.5 = etaj\n  \
             0.4 = drjj\n  4 = maxjetflavor\n",
        )
        .expect("run card");
        // A line whose initial state lists both orderings, so `d d~` carries its
        // mirror. The beam quarks are not the identical ones, so the mirrored
        // line's own amplitude is the representative's at the exchanged event.
        let proc_card = parse_proc_card(
            "define q = d d~\ngenerate q q > z u u~, z > u u~",
            &ParsingOptions::default(),
        )
        .expect("proc card");
        let sets = generate_from_proc_card(&proc_card, &m).expect("enumeration");
        let groups = derive_flavor_groups(sets, &m, &evaluated, &card).expect("flavour groups");
        let gi = groups
            .groups()
            .iter()
            .position(FlavorGroup::has_mirror)
            .expect("a mirrored group");
        let g = &groups.groups()[gi];
        assert!(g.cuts().is_pairing_weighted());
        assert_eq!(g.pairing_split().map(PairingSplit::len), Some(4));
        let pdf = beam_asymmetric_pdf();
        let amps = bind_all(&groups, &evaluated);
        let (e1, e2) = (6500.0, 4000.0);
        let integ = ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::new(e1, e2),
            MU_F,
        )
        .expect("integrand");

        // Per pairing, its products and the amplitude over its diagrams, compiled
        // here from the set of each ordering's own process line.
        let parts = |set: &DiagramSet| -> Vec<(u64, AmplitudeEvaluator)> {
            let forced = ForcedResonances::of(&set.diagrams, &evaluated);
            forced
                .pairings()
                .iter()
                .map(|p| {
                    let subset = DiagramSet {
                        diagrams: set
                            .diagrams
                            .iter()
                            .filter(|d| diagram_forced_lines(d, &evaluated) == p.lines())
                            .cloned()
                            .collect(),
                        ..set.clone()
                    };
                    let eval = compile_class(&subset, &m, &evaluated).expect("pairing compiles");
                    (p.products(), eval)
                })
                .collect()
        };
        let direct_parts = parts(g.diagram_set());
        let set = g.diagram_set();
        let swapped = format!(
            "{} {} > z u u~, z > u u~",
            set.particles_in[1], set.particles_in[0]
        );
        let mirror_set = enumerate(&swapped, &m)
            .into_iter()
            .find(|s| !s.diagrams.is_empty())
            .expect("the mirrored ordering enumerates");
        let mirror_parts = parts(&mirror_set);
        let weight = |parts: &[(u64, AmplitudeEvaluator)], ext: &[V], passed: u64| -> f64 {
            let m2: Vec<(u64, f64)> = parts
                .iter()
                .map(|(products, eval)| {
                    let bound = BoundAmplitude::<f64>::bind(eval, &evaluated);
                    (*products, bound.eval_m2(ext, &mut bound.scratch_space()))
                })
                .collect();
            let total: f64 = m2.iter().map(|(_, v)| v).sum();
            let kept: f64 = m2
                .iter()
                .filter(|(products, _)| g.cuts().pairing_bit(*products).unwrap() & passed != 0)
                .map(|(_, v)| v)
                .sum();
            kept / total
        };

        let events = find_events(&integ, 0x9A1_12E5, |_| true, 300);
        let rel = |a: f64, b: f64| (a - b).abs() / a.abs().max(b.abs()).max(f64::MIN_POSITIVE);
        let (mut worst, mut fractional, mut differ) = (0.0f64, 0, 0);
        let mut exchanged = Vec::new();
        for event in &events {
            let lab = integ.record_momenta(event, BeamOrdering::Direct);
            let written = integ.record_momenta(event, BeamOrdering::Exchanged);
            exchange_into(&event.cm, &mut exchanged);
            let passed = [
                g.cuts().pass_pairings(&lab),
                g.cuts().pass_pairings(&written),
            ];
            let want = [
                if passed[0] != 0 {
                    weight(&direct_parts, &event.cm, passed[0])
                } else {
                    0.0
                },
                if passed[1] != 0 {
                    weight(&mirror_parts, &exchanged, passed[1])
                } else {
                    0.0
                },
            ];
            let got = event.group_pairing_weights[gi];
            for o in 0..2 {
                if passed[o] != 0 {
                    worst = worst.max(rel(got[o], want[o]));
                    fractional += usize::from(want[o] > 0.0 && want[o] < 1.0);
                }
            }
            differ += usize::from(passed[0] != passed[1] && passed[0] != 0 && passed[1] != 0);
        }
        eprintln!(
            "pairing weights: worst {worst:.2e} against each written event's own; \
             {fractional} fractional weights; {differ} points whose orderings pass different \
             pairings"
        );
        assert!(
            worst < 1e-10,
            "a pairing weight is off its event's by {worst:.2e}"
        );
        assert!(
            fractional > 50,
            "only {fractional} fractional weights compared"
        );
        assert!(
            differ > 10,
            "only {differ} points pass different pairings per ordering"
        );
    }

    /// Under a `$` list the weight of each ordering's event is formed from the
    /// amplitudes the veto leaves each pairing, `|M'_p|² / Σ_q |M'_q|²`, read here
    /// from a veto built on each pairing's diagrams in each ordering's own process
    /// line. Without the veto the weight is another number at most points.
    ///
    /// What it cannot see: which lines a veto marks and zeroes, which
    /// [`OnShellVeto`] decides on both sides.
    #[test]
    fn each_ordering_s_pairing_weight_is_the_vetoed_amplitudes() {
        use crate::cuts::{diagram_forced_lines, ForcedResonances};
        use crate::diagrams::{forbidden_onshell_lists, LineLists};
        use crate::onshell::{group_vetoes, BwWindow};
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  F = cut_decays\n  10.0 = ptl\n  1.5 = etal\n",
        )
        .expect("run card");
        let parsed = |text: &str| parse_proc_card(text, &ParsingOptions::default()).expect("card");
        let proc_card = parsed("define q = u d~\ngenerate q q > z e+ ve $ w+, z > e+ e-");
        let lists = forbidden_onshell_lists(&proc_card, &m).expect("lists");
        let sets = generate_from_proc_card(&proc_card, &m).expect("enumeration");
        let groups = derive_flavor_groups(sets, &m, &evaluated, &card).expect("flavour groups");
        assert_eq!(groups.groups().len(), 1);
        let g = &groups.groups()[0];
        assert!(g.has_mirror() && g.cuts().is_pairing_weighted());
        let vetoes = group_vetoes(&groups, &lists, &evaluated, &card).expect("vetoes");
        let pdf = beam_asymmetric_pdf();
        let amps = bind_all(&groups, &evaluated);
        let beams = ProtonBeams::new(6500.0, 4000.0);
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, beams, MU_F).expect("integrand");
        integ.use_onshell_veto(&vetoes, &evaluated);

        struct Part {
            bit: u64,
            eval: AmplitudeEvaluator,
            veto: OnShellVeto,
        }
        let parts = |set: &DiagramSet| -> Vec<Part> {
            ForcedResonances::of(&set.diagrams, &evaluated)
                .pairings()
                .iter()
                .map(|p| {
                    let subset = DiagramSet {
                        diagrams: set
                            .diagrams
                            .iter()
                            .filter(|d| diagram_forced_lines(d, &evaluated) == p.lines())
                            .cloned()
                            .collect(),
                        ..set.clone()
                    };
                    let eval = compile_class(&subset, &m, &evaluated).expect("pairing compiles");
                    let window = BwWindow::from_run_card(&card);
                    let veto = OnShellVeto::new(
                        &subset,
                        &eval,
                        &LineLists::core(&[24]),
                        &evaluated,
                        window,
                    )
                    .expect("a veto")
                    .expect("a W+ line");
                    Part {
                        bit: g.cuts().pairing_bit(p.products()).unwrap(),
                        eval,
                        veto,
                    }
                })
                .collect()
        };
        let set = g.diagram_set();
        let direct_parts = parts(set);
        let swapped = parsed(&format!(
            "generate {} {} > z e+ ve, z > e+ e-",
            set.particles_in[1], set.particles_in[0]
        ));
        let mirror_set = generate_from_proc_card(&swapped, &m)
            .expect("enumeration")
            .remove(0);
        let mirror_parts = parts(&mirror_set);
        let m2 = |eval: &AmplitudeEvaluator, ext: &[V]| {
            let bound = BoundAmplitude::<f64>::bind(eval, &evaluated);
            bound.eval_m2(ext, &mut bound.scratch_space())
        };
        // `[vetoed, unvetoed]`.
        let weight = |parts: &[Part], ext: &[V], passed: u64| -> [f64; 2] {
            let squares: Vec<[f64; 2]> = parts
                .iter()
                .map(|p| {
                    let whole = m2(&p.eval, ext);
                    match p.veto.pattern(ext) {
                        0 => [whole, whole],
                        pattern => [
                            p.veto.amplitude(pattern).map_or(0.0, |(e, _)| m2(e, ext)),
                            whole,
                        ],
                    }
                })
                .collect();
            [0, 1].map(|k| {
                let total: f64 = squares.iter().map(|s| s[k]).sum();
                let kept: f64 = squares
                    .iter()
                    .zip(parts)
                    .filter(|(_, p)| p.bit & passed != 0)
                    .map(|(s, _)| s[k])
                    .sum();
                kept / total
            })
        };

        let events = find_events(&integ, 0x9A1_12E5, |_| true, 300);
        let (mut worst, mut moved) = (0.0f64, [0usize; 2]);
        let mut exchanged = Vec::new();
        for event in &events {
            exchange_into(&event.cm, &mut exchanged);
            for (o, (ordering, parts, ext)) in [
                (BeamOrdering::Direct, &direct_parts, &event.cm),
                (BeamOrdering::Exchanged, &mirror_parts, &exchanged),
            ]
            .into_iter()
            .enumerate()
            {
                let passed = g
                    .cuts()
                    .pass_pairings(&integ.record_momenta(event, ordering));
                if passed == 0 {
                    continue;
                }
                let [want, unvetoed] = weight(parts, ext, passed);
                let got = event.group_pairing_weights[0][o];
                worst = worst.max((got - want).abs());
                moved[o] += usize::from((want - unvetoed).abs() > 1e-3);
            }
        }
        eprintln!("worst {worst:.2e}; {moved:?} weights moved by the veto");
        assert!(worst < 1e-10, "{worst:.2e}");
        assert!(moved.iter().all(|&n| n > 20), "{moved:?}");
    }

    /// Every group paired with the compiled matrix element of its mirrored beam
    /// ordering, asserted to be the same process.
    fn mirror_pairs<'a>(
        m: &UFOModel,
        evaluated: &EvaluatedModel,
        groups: &'a FlavorGroups,
    ) -> Vec<(&'a FlavorGroup, AmplitudeEvaluator)> {
        groups
            .groups()
            .iter()
            .map(|g| {
                let set = g.diagram_set();
                let swapped = format!(
                    "{} {} > {} QCD=2 QED=2",
                    set.particles_in[1],
                    set.particles_in[0],
                    set.particles_out.join(" ")
                );
                let mirror_set = enumerate(&swapped, m)
                    .into_iter()
                    .find(|s| !s.diagrams.is_empty())
                    .expect("the mirrored ordering enumerates");
                assert_eq!(
                    mirror_set.diagrams.len(),
                    set.diagrams.len(),
                    "{swapped} is not the same process as {}",
                    label(set)
                );
                let mirror_eval =
                    compile_class(&mirror_set, m, evaluated).expect("mirror compiles");
                (g, mirror_eval)
            })
            .collect()
    }

    /// How far `|M|²` moves when the mirrored ordering's matrix element is
    /// replaced by the representative's at the *unrotated* point — what writing
    /// the exchanged event without its rotation amounts to — over `npts` RAMBO
    /// draws at `sqrt_s`, for every group. Returned sorted.
    fn mirror_visibility(
        evaluated: &EvaluatedModel,
        pairs: &[(&FlavorGroup, AmplitudeEvaluator)],
        masses: &[f64],
        sqrt_s: f64,
        npts: usize,
        stream_seed: u64,
    ) -> Vec<f64> {
        let rambo = RamboChannel::<f64>::new(sqrt_s, masses.to_vec());
        let mut rels = Vec::with_capacity(npts * pairs.len());
        for seed in 0..npts as u64 {
            let mut stream = SubStream::from_stream(stream_seed, seed);
            let u = stream.uniforms::<f64>(rambo.ndim());
            let drawn = rambo.sample(&u);
            let e = sqrt_s / 2.0;
            let mut k = vec![V::new(e, 0.0, 0.0, e), V::new(e, 0.0, 0.0, -e)];
            k.extend(drawn.momenta.iter().cloned());
            for (g, mirror_eval) in pairs {
                let bound = BoundAmplitude::<f64>::bind(g.evaluator(), evaluated);
                let mut scratch = bound.scratch_space();
                let mirror_bound = BoundAmplitude::<f64>::bind(mirror_eval, evaluated);
                let mut mirror_scratch = mirror_bound.scratch_space();
                let target = mirror_bound.eval_m2(&k, &mut mirror_scratch);
                let direct = bound.eval_m2(&k, &mut scratch);
                rels.push((direct - target).abs() / target.abs().max(f64::MIN_POSITIVE));
            }
        }
        rels.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rels
    }

    /// A lower bound on the tenth percentile of `mirror_visibility` at `sqrt_s`.
    ///
    /// The mirror term is the beam-direction asymmetry of `p p > l+ l- j`, and
    /// the ladder in `probe_mirror_visibility_ladder` measures it growing like
    /// `s-hat` while `s-hat` sits below the electroweak scale and saturating
    /// above it — the shape of a `gamma*/Z` core whose forward-backward asymmetry
    /// is set by `s-hat / m_Z²`. Fitting that shape to the measured plateau and
    /// halving it gives this floor, which sits between 1.58 and 4.86 times under
    /// every point of that ladder from 25 GeV to 4 TeV, over three independent
    /// streams and two sample sizes.
    fn mirror_visibility_floor(sqrt_s: f64) -> f64 {
        const M_Z2: f64 = 91.188 * 91.188;
        let s = sqrt_s * sqrt_s;
        0.076 * s / (s + M_Z2)
    }

    /// The ladder `mirror_visibility_floor` is fitted to: two sample sizes and
    /// three stream seeds, of which only the first row (32 points, `0x0ff5e7ed`)
    /// is the gate's own draw, so the floor stands on five measurements besides
    /// the one it is asserted against. Tenth percentiles:
    ///
    /// ```text
    /// npts stream          25       65      150      400     1200     4000
    ///   32 0x0ff5e7ed   2.3e-2   9.3e-2   1.0e-1   2.9e-1   2.5e-1   2.5e-1
    ///   32 0xdeadbeef   1.6e-2   7.8e-2   8.8e-2   1.8e-1   1.9e-1   1.9e-1
    ///   32 0x12345678   1.7e-2   5.9e-2   1.7e-1   2.7e-1   2.9e-1   2.8e-1
    ///  512 0x0ff5e7ed   1.3e-2   5.9e-2   1.0e-1   1.8e-1   1.9e-1   1.9e-1
    ///  512 0xdeadbeef   1.4e-2   6.0e-2   9.4e-2   1.5e-1   1.6e-1   1.7e-1
    ///  512 0x12345678   1.4e-2   6.7e-2   1.2e-1   1.9e-1   2.1e-1   2.1e-1
    /// ```
    ///
    /// It also shows why the bound is a percentile and not a minimum: the
    /// smallest visibility over the same draws falls by a decade going from 32
    /// points to 512 at every energy, because the two orderings agree exactly
    /// wherever the configuration happens to be symmetric and a larger sample
    /// gets closer to one. A minimum measures the sample, not the physics.
    #[test]
    #[ignore]
    fn probe_mirror_visibility_ladder() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(LLJ, &m, &evaluated);
        let masses = groups.groups()[0].final_masses();
        let pairs = mirror_pairs(&m, &evaluated, &groups);
        for npts in [32usize, 512] {
            for stream_seed in [0x0FF5_E7EDu64, 0xDEAD_BEEF, 0x1234_5678] {
                print!("npts {npts:4} stream {stream_seed:#011x}:");
                for sqrt_s in [10.0f64, 25.0, 65.0, 150.0, 400.0, 1200.0, 4000.0] {
                    let rels =
                        mirror_visibility(&evaluated, &pairs, &masses, sqrt_s, npts, stream_seed);
                    let p10 = rels[((rels.len() as f64 - 1.0) * 0.10) as usize];
                    print!(
                        "  {sqrt_s:.0}: p10 {p10:.2e} min {:.2e} ({:.2}x floor)",
                        rels[0],
                        p10 / mirror_visibility_floor(sqrt_s)
                    );
                }
                println!();
            }
        }
    }

    /// `p p > w+ j @1` and `add process p p > j w- @2` list the same kinds of
    /// particle in different orders. Each subprocess is put in the first line's
    /// order of mass and cut class, so the card groups instead of being refused
    /// for its slot-ordered masses, every member keeps its line's process number,
    /// and a reordered subprocess is the one its reordered line would enumerate:
    /// the same `|M|²` at the same momenta.
    #[test]
    fn process_lines_group_by_content_rather_than_slot_order() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = parse_proc_card(
            "generate p p > w+ j @1\nadd process p p > j w- @2\n",
            &ParsingOptions::default(),
        )
        .expect("proc card");
        let sets = generate_from_proc_card(&card, &m).expect("enumeration");
        let groups = derive_flavor_groups(sets, &m, &evaluated, &RunCard::default())
            .expect("lines of the same content group");
        let mw = evaluated.mass(m.particle_id("W+").expect("W+"));
        let mut processes = BTreeSet::new();
        for g in groups.groups() {
            assert_eq!(g.final_masses(), [mw, 0.0]);
            for member in g.members() {
                processes.insert(member.process);
                let w = member.outgoing[0];
                assert_eq!(w.abs(), 24, "the W leads: {:?}", member.outgoing);
                assert_eq!(member.process, if w > 0 { 1 } else { 2 });
            }
        }
        assert_eq!(processes, BTreeSet::from([1, 2]));

        let reordered = enumerate("d u~ > g w-", &m)
            .into_iter()
            .find(|s| !s.diagrams.is_empty())
            .expect("a subprocess")
            .with_final_order(&[1, 0], &m)
            .expect("a permutation");
        let direct = enumerate("d u~ > w- g", &m)
            .into_iter()
            .find(|s| !s.diagrams.is_empty())
            .expect("a subprocess");
        assert_eq!(reordered.particles_out, direct.particles_out);
        let a = compile_class(&reordered, &m, &evaluated).expect("compiles");
        let b = compile_class(&direct, &m, &evaluated).expect("compiles");
        let (ba, bb) = (
            BoundAmplitude::<f64>::bind(&a, &evaluated),
            BoundAmplitude::<f64>::bind(&b, &evaluated),
        );
        let (mut sa, mut sb) = (ba.scratch_space(), bb.scratch_space());
        for point in probe_momenta([0.0, 0.0], &[mw, 0.0], None, 7) {
            let (ma, mb) = (ba.eval_m2(&point, &mut sa), bb.eval_m2(&point, &mut sb));
            assert!((ma / mb - 1.0).abs() < 1e-12, "{ma} against {mb}");
        }
    }

    /// A caller's evaluator compiled in a set's enumerated leg order is dropped
    /// when the decomposition reorders that set's outgoing legs, and the set is
    /// compiled again in its new order: with every set of `p p > w+ j @1` and
    /// `p p > j w- @2` handed in precompiled, each group gets the evaluator the
    /// uncompiled path gives, by external order and by |M|² at probe points,
    /// bit for bit. It cannot see an evaluator compiled under different
    /// parameters than `evaluated`, which the caller vouches for.
    #[test]
    fn a_reordered_set_is_compiled_again_whatever_the_caller_compiled() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = parse_proc_card(
            "generate p p > w+ j @1\nadd process p p > j w- @2\n",
            &ParsingOptions::default(),
        )
        .expect("proc card");
        let sets: Vec<DiagramSet> = generate_from_proc_card(&card, &m)
            .expect("enumeration")
            .into_iter()
            .filter(|s| !s.diagrams.is_empty())
            .collect();
        let precompiled = sets
            .iter()
            .map(|s| {
                let evaluator = compile_class(s, &m, &evaluated).expect("compiles");
                (s.clone(), Some(evaluator))
            })
            .collect();
        let with = derive_flavor_groups_with(
            precompiled,
            &OnShellLists::default(),
            &m,
            &evaluated,
            &RunCard::default(),
        )
        .expect("groups");
        let without =
            derive_flavor_groups(sets, &m, &evaluated, &RunCard::default()).expect("groups");
        assert!(
            without
                .groups()
                .iter()
                .any(|g| g.member_orders.iter().any(|o| o != &[0, 1])),
            "the card reorders a set"
        );
        assert_eq!(with.groups().len(), without.groups().len());
        let mw = evaluated.mass(m.particle_id("W+").expect("W+"));
        for (a, b) in with.groups().iter().zip(without.groups()) {
            assert_eq!(
                a.evaluator.external_particles(),
                b.evaluator.external_particles()
            );
            let (ba, bb) = (
                BoundAmplitude::<f64>::bind(&a.evaluator, &evaluated),
                BoundAmplitude::<f64>::bind(&b.evaluator, &evaluated),
            );
            let (mut sa, mut sb) = (ba.scratch_space(), bb.scratch_space());
            for point in probe_momenta([0.0, 0.0], &[mw, 0.0], None, 7) {
                let (ma, mb) = (ba.eval_m2(&point, &mut sa), bb.eval_m2(&point, &mut sb));
                assert_eq!(ma.to_bits(), mb.to_bits(), "{ma} against {mb}");
            }
        }
    }

    /// A decomposition whose groups carry *different* identical-particle factors is
    /// accepted, and each group's luminosity is weighted by its own members' factors.
    ///
    /// `u ū → g g` (`1/2`) and `u ū → d d̄` (`1`) share the outgoing mass list
    /// `[0, 0]` and a cut filter, so nothing below the outgoing flavours can tell
    /// their factors apart — the shape `p p > j j` is made of.
    #[test]
    fn groups_with_different_symmetry_factors_are_accepted_and_weighted_apart() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let mut sets = enumerate("u u~ > g g", &m);
        sets.extend(enumerate("u u~ > d d~", &m));
        let groups = derive_flavor_groups(sets, &m, &evaluated, &RunCard::default())
            .expect("a mixed-factor decomposition is accepted");
        assert_eq!(groups.groups().len(), 2);

        let pdf = probe_pdf();
        let (x1, x2, mu_f) = (0.12, 0.31, [MU_F, MU_F]);
        let mut factors = Vec::new();
        for g in groups.groups() {
            let raw = g.luminosity(&pdf, x1, x2, mu_f);
            let weighted = g.symmetry_weighted_luminosity(&pdf, x1, x2, mu_f);
            let expected: f64 = g.members()[0].symmetry_factor();
            assert!(
                g.members().iter().all(|s| s.symmetry_factor() == expected),
                "a group whose members disagree needs the per-member sum, not this check"
            );
            assert!(raw[0] > 0.0, "a group carries no direct luminosity");
            for k in 0..2 {
                assert_eq!(weighted[k], expected * raw[k]);
            }
            factors.push(expected);
        }
        factors.sort_by(f64::total_cmp);
        assert_eq!(factors, vec![0.5, 1.0]);
    }

    /// Every member of `p p > l+ l- j` carries factor one, so its enforced cross
    /// section is the row that would move if the weighting were applied where it
    /// does not belong.
    #[test]
    fn a_final_state_of_distinct_species_is_left_alone() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(LLJ, &m, &evaluated);
        let pdf = probe_pdf();
        for g in groups.groups() {
            assert!(g.members().iter().all(|s| s.symmetry_factor() == 1.0));
            let raw = g.luminosity(&pdf, 0.12, 0.31, [MU_F, MU_F]);
            let weighted = g.symmetry_weighted_luminosity(&pdf, 0.12, 0.31, [MU_F, MU_F]);
            assert_eq!(raw, weighted);
        }
    }

    /// The flavour partition of `p p > e+ e-` lands on the two Z/gamma* coupling
    /// classes — up-type `{u, c}` and down-type `{d, s}`. Each group's direct
    /// luminosity is the class's `q(x₁)q̄(x₂)`, its mirror term reads each parton
    /// at its own fraction on the other beam and so is the same number, and the
    /// direct luminosities at `(x₁, x₂)` and `(x₂, x₁)` sum to the class's
    /// unordered pair.
    #[test]
    fn drell_yan_classes_and_their_two_orderings_are_reproduced() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive("p p > e+ e-", &m, &evaluated);
        assert_eq!(groups.groups().len(), 2);

        let pdf = probe_pdf();
        let (x1, x2, mu_f) = (0.03, 0.007, [91.188, 91.188]);
        let q2 = [mu_f[0] * mu_f[0], mu_f[1] * mu_f[1]];
        for g in groups.groups() {
            let quarks: Vec<i32> = g
                .members()
                .iter()
                .map(|s| s.incoming[0].abs())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            assert!(
                quarks == vec![2, 4] || quarks == vec![1, 3],
                "classes: {quarks:?}"
            );

            let ordered = |xa: f64, xb: f64| -> f64 {
                quarks
                    .iter()
                    .map(|&q| pdf.xfx_q2(q, xa, q2[0]) * pdf.xfx_q2(-q, xb, q2[1]))
                    .sum()
            };
            let [direct, mirror] = g.luminosity(&pdf, x1, x2, mu_f);
            let rel = (direct - ordered(x1, x2)).abs() / direct;
            assert!(rel < 1e-14, "class luminosity off by {rel:.3e}");
            assert_eq!(
                mirror, direct,
                "the mirror term's partons left their fractions"
            );
            let swapped = g.luminosity(&pdf, x2, x1, mu_f)[0];
            let pair = ordered(x1, x2) + ordered(x2, x1);
            assert!((direct + swapped - pair).abs() / pair < 1e-14);
            assert!(
                (direct - swapped).abs() / direct > 1e-3,
                "the two fractions read alike here, so this test cannot see them exchanged"
            );
        }
    }

    /// A `g g` initial state is one ordering, not two: its mirror carries no
    /// luminosity, while a `q q̄` group's carries the direct term's, its partons at
    /// their own fractions, which the fractions exchanged would not reproduce.
    #[test]
    fn an_identical_parton_initial_state_carries_a_single_ordering() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive("p p > t t~ QED=0", &m, &evaluated);
        assert_eq!(groups.groups().len(), 2);
        assert_eq!(groups.subprocess_count(), 5);

        let pdf = probe_pdf();
        let (x1, x2, mu_f) = (0.05, 0.004, [173.0, 173.0]);
        let mut seen_gg = false;
        let mut bases = Vec::new();
        for g in groups.groups() {
            bases.push((g.evaluator().n_flows(), g.evaluator().cf_matrix().to_vec()));
            let [direct, mirror] = g.luminosity(&pdf, x1, x2, mu_f);
            if g.members()[0].incoming == [21, 21] {
                seen_gg = true;
                assert_eq!(g.members().len(), 1);
                assert!(!g.has_mirror());
                assert_eq!(mirror, 0.0);
                assert!((g.spin_color_average() - 1.0 / 256.0).abs() < 1e-15);
            } else {
                // At `QED = 0` every quark annihilation is the same colour and
                // coupling structure, so all four flavours are one group.
                assert_eq!(g.members().len(), 4);
                assert!(g.has_mirror());
                assert!(mirror > 0.0 && mirror == direct);
                let swapped = g.luminosity(&pdf, x2, x1, mu_f)[0];
                assert!((direct - swapped).abs() / direct > 1e-3);
                assert!((g.spin_color_average() - 1.0 / 36.0).abs() < 1e-15);
            }
        }
        assert!(seen_gg, "no gluon-fusion group in p p > t t~");
        // The within-group colour-basis requirement is checked against a quantity
        // that separates real processes: gluon fusion and quark annihilation reach
        // the same final state through different colour bases. It does not fire
        // inside any group here, where the members differ by generation label alone.
        assert_ne!(bases[0], bases[1]);
    }

    /// A quark and its antiquark against a gluon are *different* groups, and the
    /// pointwise criterion is what says so.
    ///
    /// Their partonic cross sections agree within Monte-Carlo error — the banked
    /// `√ŝ = 500` runs give `0.11812 ± 0.00022 pb` for `g u > e+ e- u` against
    /// `0.11816 ± 0.00026 pb` for `g u~ > e+ e- u~` — so a criterion built on σ̂
    /// would have merged them, summing the antiquark's luminosity against the
    /// quark's matrix element. Pointwise `|M|²` separates them by more than 10%,
    /// which is also why they need separate colour structures downstream.
    #[test]
    fn a_quark_and_its_antiquark_against_a_gluon_do_not_share_a_matrix_element() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(LLJ, &m, &evaluated);
        let points = fresh_points(&groups.groups()[0].final_masses());

        let find = |beams: [i32; 2]| {
            groups
                .groups()
                .iter()
                .position(|g| g.members().iter().any(|s| s.incoming == beams))
                .unwrap_or_else(|| panic!("no group holds {beams:?}"))
        };
        let mut worst = 0.0f64;
        for quark in [2, 1] {
            let (q, qbar) = (find([21, quark]), find([21, -quark]));
            assert_ne!(q, qbar, "g q and g q̄ were merged into one group");
            let rel = worst_rel(
                &m2_trace(groups.groups()[q].evaluator(), &evaluated, &points),
                &m2_trace(groups.groups()[qbar].evaluator(), &evaluated, &points),
            );
            worst = worst.max(rel);
            assert!(
                rel > 0.1,
                "g {quark} and g -{quark} differ by only {rel:.3e}"
            );
        }
        eprintln!("g q vs g q̄ pointwise |M|² separation up to {worst:.3e}");
    }

    /// The shared-cut-filter requirement has teeth: a b-quark jet is a different
    /// filter from a light-quark jet at `maxjetflavor = 4`, where MadGraph cuts it
    /// with `ptb` instead of `ptj`.
    #[test]
    fn a_group_sharing_one_cut_filter_is_a_real_requirement() {
        let legs = |jet: i32, mass: f64| {
            vec![
                ExternalLeg::incoming(21, 0.0),
                ExternalLeg::incoming(jet, 0.0),
                ExternalLeg::outgoing(-11, 0.0),
                ExternalLeg::outgoing(11, 0.0),
                ExternalLeg::outgoing(jet, mass),
            ]
        };
        let mut card = RunCard::default();
        assert_eq!(card.maxjetflavor, 4);
        let light = Cuts::compile(&card, &legs(2, 0.0)).expect("light-jet cuts");
        let bottom = Cuts::compile(&card, &legs(5, 4.7)).expect("b-jet cuts");
        assert_ne!(
            light, bottom,
            "a b leg compiles to the same filter as a light jet, so the group check is vacuous"
        );

        card.maxjetflavor = 5;
        let bottom_as_jet = Cuts::compile(&card, &legs(5, 4.7)).expect("b-as-jet cuts");
        assert_eq!(
            light, bottom_as_jet,
            "the difference is the jet classification, not the leg's mass"
        );
    }

    /// Five-flavour `p p > j j` at `maxjetflavor = 4`: a massless b is cut with
    /// `ptb`, `etab`, `drbb` and `drbj`, which `b_cuts` sets, and a light jet
    /// with `ptj = 20`, `etaj = 5`, `drjj = 0.4`.
    fn five_flavour_dijet(b_cuts: &str) -> (Arc<UFOModel>, EvaluatedModel, RunCard) {
        let m = sm_model(SMRestrict::NoBMass);
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(&format!(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 True = fixed_ren_scale\n  True = fixed_fac_scale1\n  True = fixed_fac_scale2\n\
             \x20 91.188 = scale\n  91.188 = dsqrt_q2fact1\n  91.188 = dsqrt_q2fact2\n\
             \x20 -1 = dynamical_scale_choice\n  4 = maxjetflavor\n\
             \x20 20.0 = ptj\n  5.0 = etaj\n  0.4 = drjj\n{b_cuts}"
        ))
        .expect("run card");
        (m, evaluated, card)
    }

    const B_CUTS_APART: &str = "  30.0 = ptb\n  2.5 = etab\n  0.4 = drbb\n  0.4 = drbj\n";
    const B_CUTS_AS_JETS: &str = "  20.0 = ptb\n  5.0 = etab\n  0.4 = drbb\n  0.4 = drbj\n";

    /// The index of the group whose members include the subprocess
    /// `incoming > outgoing`.
    fn group_of(groups: &FlavorGroups, incoming: [i32; 2], outgoing: &[i32]) -> usize {
        groups
            .groups()
            .iter()
            .position(|g| {
                g.members()
                    .iter()
                    .any(|s| s.incoming == incoming && s.outgoing == outgoing)
            })
            .unwrap_or_else(|| panic!("no group holds {incoming:?} > {outgoing:?}"))
    }

    /// `p p > b b~` at `maxjetflavor = 4` with no b transverse-momentum cut
    /// (`ptb = 0`, `etab = 2.5`): nothing bounds `ŝ` from below, so
    /// `τ_min = 0`. The integrand refuses it, naming both outgoing legs, rather
    /// than drawing a point at `x = NaN`; a `ptb` cut gives the same card a
    /// floor. The rapidity maximum is what lets the card reach this check: its
    /// b quarks leave a gluon or b beam through a massless spacelike line, and
    /// without `etab` (`-1`) the cut compilation refuses that beam-collinear
    /// limit first. Two outgoing legs have no final-state splitting, and a
    /// quark has no soft limit.
    #[test]
    fn a_card_with_no_shat_floor_is_refused_naming_its_uncut_legs() {
        let pdf = probe_pdf();
        let (m, evaluated, card) = five_flavour_dijet("  0.0 = ptb\n  -1.0 = etab\n");
        let err = derive_flavor_groups(enumerate("p p > b b~", &m), &m, &evaluated, &card)
            .err()
            .expect("the uncut beam-collinear limit is refused");
        assert!(
            matches!(
                err,
                ProtonError::Cut(CutError::UncutInitialCollinear { pdg: 5 | -5, .. })
            ),
            "refused for the wrong reason: {err}"
        );

        let (m, evaluated, card) = five_flavour_dijet("  0.0 = ptb\n  2.5 = etab\n");
        let groups = derive_flavor_groups(enumerate("p p > b b~", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let err = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
            .err()
            .expect("a zero tau floor is refused");
        assert!(
            matches!(err, ProtonError::ZeroTauFloor { .. }),
            "refused for the wrong reason: {err}"
        );
        let text = err.to_string();
        assert!(
            text.contains("leg 3 (PDG 5)") && text.contains("leg 4 (PDG -5)"),
            "{text}"
        );

        let (m, evaluated, card) = five_flavour_dijet("  20.0 = ptb\n  -1.0 = etab\n");
        let groups = derive_flavor_groups(enumerate("p p > b b~", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        assert!(ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).is_ok());
    }

    /// Two subprocesses that share a matrix element but not a cut filter are two
    /// groups, each carrying its own filter, and the decomposition no longer
    /// refuses them. Under b cuts equal to the jet cuts the filters agree, and the
    /// b subprocesses stay in the light-quark groups, as they do at
    /// `maxjetflavor = 5`.
    #[test]
    fn subprocesses_cut_differently_are_grouped_apart() {
        let (m, evaluated, card) = five_flavour_dijet(B_CUTS_APART);
        let groups = derive_flavor_groups(enumerate("p p > j j", &m), &m, &evaluated, &card)
            .expect("a cut difference splits groups rather than refusing them");
        let light = group_of(&groups, [21, 21], &[2, -2]);
        let bottom = group_of(&groups, [21, 21], &[5, -5]);
        assert_ne!(light, bottom, "g g > u u~ and g g > b b~ share a group");
        let (gl, gb) = (&groups.groups()[light], &groups.groups()[bottom]);
        assert_ne!(gl.cuts(), gb.cuts());
        let points = fresh_points(&gl.final_masses());
        let rel = worst_rel(
            &m2_trace(gl.evaluator(), &evaluated, &points),
            &m2_trace(gb.evaluator(), &evaluated, &points),
        );
        assert!(
            rel < GROUP_REL_TOL,
            "the two groups' |M|² differ by {rel:e}"
        );
        // No group mixes a b with a light quark in one outgoing slot.
        for g in groups.groups() {
            let pattern = |s: &Subprocess| -> Vec<bool> {
                s.outgoing.iter().map(|&c| c.abs() == 5).collect()
            };
            let head = pattern(&g.members()[0]);
            assert!(g.members().iter().all(|s| pattern(s) == head));
        }

        let (m, evaluated, card) = five_flavour_dijet(B_CUTS_AS_JETS);
        let same = derive_flavor_groups(enumerate("p p > j j", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        assert_eq!(
            group_of(&same, [21, 21], &[2, -2]),
            group_of(&same, [21, 21], &[5, -5]),
            "equal filters split a group"
        );
        assert!(same.groups().len() < groups.groups().len());
    }

    /// A `τ` range that the pairs' masses start is part of every channel's map key,
    /// so a grid trained over the range `mmll²` alone starts has another digest and a
    /// generation refuses it. Drell–Yan under the same `mmll` starts where it did, and
    /// keeps its keys.
    #[test]
    fn a_moved_shat_floor_is_part_of_the_channel_maps() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let pdf = probe_pdf();
        let read = |process: &str| -> (f64, Vec<String>) {
            let groups = derive_flavor_groups(enumerate(process, &m), &m, &evaluated, &llj_card())
                .expect("flavour groups");
            let amps = bind_all(&groups, &evaluated);
            let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");
            (
                integ.tau_min() * SQRT_S_HAD * SQRT_S_HAD,
                integ.channel_map_keys().to_vec(),
            )
        };
        let (shat, keys) = read(LLJ);
        assert!((shat - 4900.0).abs() < 1e-9 * shat, "{shat}");
        assert!(!keys.is_empty());
        let bare: Vec<&str> = keys
            .iter()
            .map(|k| k.strip_suffix(";shat>=4.900000e3").expect("the floor"))
            .collect();
        assert_ne!(
            crate::artifact::channel_map_digest(&keys),
            crate::artifact::channel_map_digest(&bare)
        );
        let (shat, keys) = read("p p > e+ e-");
        assert!((shat - 2500.0).abs() < 1e-9 * shat, "{shat}");
        assert!(keys.iter().all(|k| !k.contains("shat")), "{keys:?}");
    }

    /// Every channel of a decomposition whose groups are cut by different filters
    /// is built under the weakest of their bounds, not under its own group's: a
    /// channel's density stays positive below the floors it was built with, and
    /// there another group's term is not zero. The b groups' `ptb = 30` gives
    /// their own channels a spacelike floor of 900 GeV² against the light groups'
    /// 400, so building them under their own cuts would give different maps.
    #[test]
    fn channels_are_built_under_bounds_every_group_shares() {
        let (m, evaluated, card) = five_flavour_dijet(B_CUTS_APART);
        let groups = derive_flavor_groups(enumerate("p p > j j", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        let (filters, _) = distinct_filters(&groups);
        assert!(filters.len() > 1);
        let keys = |own: bool| -> BTreeSet<String> {
            groups
                .groups()
                .iter()
                .flat_map(|g| {
                    channel_diagrams(g.diagrams(), &evaluated)
                        .into_iter()
                        .map(move |d| (g, d))
                })
                .map(|(g, d)| {
                    let channel = if own {
                        integ.maps().channel(d, &evaluated, SQRT_S_HAD, g.cuts())
                    } else {
                        integ
                            .maps()
                            .channel(d, &evaluated, SQRT_S_HAD, &UnionBounds(&filters))
                    };
                    channel.map_key()
                })
                .collect()
        };
        let built: BTreeSet<String> = integ.channel_map_keys().iter().cloned().collect();
        assert_eq!(built, keys(false));
        assert_ne!(
            built,
            keys(true),
            "every group's own cuts build the same maps"
        );
    }

    /// Each group's term carries its own group's cut indicator. At a dijet point
    /// both of whose partons have `20 < pT < 30` GeV, the light-jet groups' cuts
    /// accept and the b groups' (`ptb = 30`) reject: the point's value is the
    /// light groups' terms alone, which a decomposition holding only the light
    /// groups reproduces, no b group records a scale, and the event's draw never
    /// lands on one. Above 30 GeV both kinds contribute.
    #[test]
    fn a_point_carries_the_terms_of_the_groups_whose_cuts_accept_it() {
        let (m, evaluated, card) = five_flavour_dijet(B_CUTS_APART);
        let derive = || {
            derive_flavor_groups(enumerate("p p > j j", &m), &m, &evaluated, &card)
                .expect("flavour groups")
        };
        let full = derive();
        let outgoing_b = |g: &FlavorGroup| g.members()[0].outgoing.iter().any(|c| c.abs() == 5);
        let mut light = derive();
        light.groups.retain(|g| !outgoing_b(g));
        let mut bottom = derive();
        bottom.groups.retain(outgoing_b);
        assert!(!light.groups().is_empty() && !bottom.groups().is_empty());

        let pdf = probe_pdf();
        let full_amps = bind_all(&full, &evaluated);
        let light_amps = bind_all(&light, &evaluated);
        let bottom_amps = bind_all(&bottom, &evaluated);
        let integrand = |g, a| ProtonIntegrand::new(g, a, &evaluated, &pdf, BEAMS, MU_F).unwrap();
        let full_integ = integrand(&full, &full_amps);
        let light_integ = integrand(&light, &light_amps);
        let bottom_integ = integrand(&bottom, &bottom_amps);

        // Back to back in the partonic centre of mass at zero rapidity, so the
        // lab frame is the partonic one; |y| stays below `etab`.
        let sqrt_shat = 100.0;
        let tau = sqrt_shat * sqrt_shat / (SQRT_S_HAD * SQRT_S_HAD);
        let point = OuterPoint {
            x1: tau.sqrt(),
            x2: tau.sqrt(),
            sqrt_shat,
            jac: 1.0,
        };
        let dijet = |pt: f64| {
            let e = sqrt_shat / 2.0;
            let pz = (e * e - pt * pt).sqrt();
            vec![V::new(e, pt, 0.0, pz), V::new(e, -pt, 0.0, -pz)]
        };
        let shape = |integ: &ProtonIntegrand<'_>, out: &[V]| {
            integ.shape(integ.scratch(), &point, out, 0, &[])
        };

        let between = dijet(25.0);
        let value = shape(&full_integ, &between);
        let light_value = shape(&light_integ, &between);
        assert!(value > 0.0);
        assert_eq!(shape(&bottom_integ, &between), 0.0);
        assert!(
            (value - light_value).abs() <= 1e-12 * value,
            "the point carries {value:e}, the light groups alone {light_value:e}"
        );
        let sc = full_integ.scratch();
        let event = ProtonEvent {
            weight: value,
            x: [point.x1, point.x2],
            group_scales: sc.group_scales.borrow().clone(),
            group_rewgt: sc.group_rewgt.borrow().clone(),
            group_records: sc.group_records.borrow().clone(),
            group_histories: sc.group_histories.borrow().clone(),
            group_pairing_weights: sc.event_pairing_weights(),
            group_pairing_masks: sc.event_pairing_masks(),
            lab: sc.lab_buf.borrow().clone(),
            cm: sc.cm_buf.borrow().clone(),
        };
        for (g, scales) in full.groups().iter().zip(&event.group_scales) {
            assert_eq!(
                outgoing_b(g),
                scales.iter().all(Option::is_none),
                "a group records a scale exactly where its cuts accept the point"
            );
        }
        let mut stream = SubStream::from_stream(0x00B0_C075, 1);
        for _ in 0..200 {
            let u = stream.uniforms::<f64>(5);
            let drawn = full_integ
                .select_event(&event, [u[0], u[1], u[2], u[3], u[4]])
                .expect("the point carries weight");
            assert!(!outgoing_b(&full.groups()[drawn.group]));
        }

        let above = dijet(40.0);
        let value = shape(&full_integ, &above);
        let parts = shape(&light_integ, &above) + shape(&bottom_integ, &above);
        assert!(shape(&bottom_integ, &above) > 0.0);
        assert!(
            (value - parts).abs() <= 1e-12 * value,
            "the point carries {value:e}, its groups {parts:e}"
        );
    }

    /// The banked fixed-scale `p p > l+ l- j` configuration: 13 TeV proton beams,
    /// every scale fixed at `m_Z`, and the cuts the reference run was taken with.
    fn llj_card() -> RunCard {
        RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n\
             \x20 True = fixed_ren_scale\n  True = fixed_fac_scale1\n  True = fixed_fac_scale2\n\
             \x20 91.188 = scale\n  91.188 = dsqrt_q2fact1\n  91.188 = dsqrt_q2fact2\n\
             \x20 -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n",
        )
        .expect("run card")
    }

    const SQRT_S_HAD: f64 = 13000.0;
    const BEAMS: ProtonBeams = ProtonBeams::new(SQRT_S_HAD / 2.0, SQRT_S_HAD / 2.0);
    const MU_F: f64 = 91.188;

    /// `αs` knots bracketing `m_Z`, so a card that delegates the coupling to the set
    /// resolves without the fetched grid.
    fn probe_alpha_s() -> AlphaSInfo {
        AlphaSInfo {
            mz: 91.1876,
            order_qcd: 1,
            kind: "ipol".to_string(),
            qs: vec![1.0, 91.1876, 109.8541, 10000.0],
            vals: vec![0.4, 0.1300028, 0.1262725, 0.08],
            lambda4: 0.0,
            lambda5: 0.0,
        }
    }

    /// A `√ŝ`-independent channel set built exactly as the integrand builds it — the
    /// oracle's own copy of the phase-space map, so the point and weight it compares
    /// against are reproduced rather than read out of the integrand.
    fn rebuild_channels(
        groups: &FlavorGroups,
        model: &EvaluatedModel,
        floor: f64,
    ) -> ScaledMultiChannel<f64> {
        let cuts = groups.groups()[0].cuts();
        let mut channels: Vec<Box<dyn ScaledChannel<f64>>> = Vec::new();
        for g in groups.groups() {
            for d in g.diagrams() {
                channels.push(Box::new(
                    DiagramChannel::from_diagram_regulated(d, model, SQRT_S_HAD, floor)
                        .with_timelike_floors(&|slots| cuts.timelike_floor(slots)),
                ));
            }
        }
        ScaledMultiChannel::uniform(channels)
    }

    fn bind_all<'a>(
        groups: &'a FlavorGroups,
        evaluated: &'a EvaluatedModel,
    ) -> Vec<BoundAmplitude<'a, f64>> {
        groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), evaluated))
            .collect()
    }

    /// Every diagram of every group is served by a channel, the six groups' 24
    /// pairs share six distinct maps, they are pooled into one mixture, and the
    /// peripheral ones are regulated at the scale the cuts imply.
    ///
    /// The scale is what *builds* those channels: at scale zero the same diagrams
    /// give an all-timelike tree, which is why it is passed rather than defaulted.
    /// It regulates them two ways: the token pole floor the propagator map draws
    /// against, which the banked summary records and this checks, and the transverse
    /// bound on the transfer, whose effect on the drawn points the channel's own
    /// tests measure.
    #[test]
    fn every_diagram_of_every_group_becomes_a_floored_channel() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");

        assert_eq!(integ.channel_count(), 6);
        assert_eq!(integ.channel_grid_ndim(), 2 + 5);
        for j in 0..integ.channel_count() {
            let roles = integ.coordinate_roles(j);
            assert_eq!(roles.len(), integ.channel_grid_ndim(), "channel {j}");
            assert_eq!(roles[..2], [CoordRole::Tau, CoordRole::Rapidity]);
            assert!(
                !roles.contains(&CoordRole::Flat),
                "channel {j}: a diagram map's coordinate has no role: {roles:?}"
            );
        }
        let ids: Vec<ChannelId> = integ.channel_members().concat();
        assert_eq!(ids.len(), 24);
        for (g, group) in groups.groups().iter().enumerate() {
            for d in 0..channel_diagrams(group.diagrams(), &evaluated).len() {
                assert!(ids.contains(&ChannelId {
                    group: g,
                    channel: d
                }));
            }
        }
        assert_eq!(integ.spacelike_floor(), 400.0);

        let (mut floored, mut unfloored) = (0, 0);
        for g in groups.groups() {
            for d in g.diagrams() {
                let with = DiagramChannel::<f64>::from_diagram_regulated(
                    d,
                    &evaluated,
                    SQRT_S_HAD,
                    integ.spacelike_floor(),
                );
                let without =
                    DiagramChannel::<f64>::from_diagram_regulated(d, &evaluated, SQRT_S_HAD, 0.0);
                assert_eq!(
                    without.spine_poles().len(),
                    with.spine_poles().len(),
                    "the spine was built with a floor and not without one, or the reverse"
                );
                match with.spine_poles().as_slice() {
                    [] => unfloored += 1,
                    poles => {
                        assert_eq!(poles, [0.4], "an llj diagram carries one spacelike line");
                        floored += 1;
                    }
                }
            }
        }
        eprintln!("{floored} peripheral channels, {unfloored} all-timelike");
        assert!(
            floored > 0,
            "no channel carries a peripheral spine, so the floor is doing nothing here"
        );

        // The banked summary reports what the composition actually chose. Compared
        // against the channels re-derived above rather than against a hand-written
        // expectation, so it cannot pass by both sides agreeing on a default: the
        // topology, the floored pole and the propagator poles all have to line up
        // channel by channel.
        let samplers = integ.channel_samplers();
        assert_eq!(samplers.len(), integ.channel_count());
        let mut spines = 0;
        let mut resonant = 0;
        for (k, members) in integ.channel_members().iter().enumerate() {
            for id in members {
                let g = &groups.groups()[id.group];
                let d = &channel_diagrams(g.diagrams(), &evaluated)[id.channel];
                let built = DiagramChannel::<f64>::from_diagram_regulated(
                    d,
                    &evaluated,
                    SQRT_S_HAD,
                    integ.spacelike_floor(),
                );
                assert_eq!(samplers[k], ChannelSampler::of(&built), "channel {k}");
                match samplers[k].topology {
                    SamplerTopology::Spine => {
                        assert_eq!(samplers[k].spine_poles_gev2, vec![0.4]);
                        assert_eq!(samplers[k].t_channels.len(), 1);
                        spines += 1;
                    }
                    SamplerTopology::Timelike => {
                        assert!(samplers[k].spine_poles_gev2.is_empty());
                        assert!(samplers[k].t_channels.is_empty());
                    }
                }
                // Every llj channel draws one dilepton invariant, on the photon
                // pole or on the Z's; a summary that lost the widths would report
                // the Z as massless.
                assert_eq!(samplers[k].resonances.len(), 1, "channel {k}");
                let pole = samplers[k].resonances[0];
                if pole.mass != 0.0 {
                    assert_eq!(pole.mass, evaluated.mass(z_id(&m)));
                    assert_eq!(pole.width, evaluated.width(z_id(&m)));
                    resonant += 1;
                } else {
                    assert_eq!(pole.width, 0.0);
                }
            }
        }
        assert_eq!(spines, floored);
        assert!(
            resonant > 0 && resonant < ids.len(),
            "the summary reports the same pole on every channel, so it cannot be \
             distinguishing the Z exchange from the photon"
        );
    }

    /// The llj card matched at `xqcut = 20`, which rewrites `ptj`, `mmjj`, `drjj`
    /// and `drjl` as MadEvent does.
    fn matched_llj_card() -> RunCard {
        RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
         \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
         \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
         \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n\
         \x20 1 = ickkw\n  20.0 = xqcut\n",
        )
        .expect("matched run card")
    }

    /// [`probe_pdf`] with a `Q²` slope that differs per flavour too, so
    /// that the density ratios a matched card reweights by do.
    fn flavour_evolving_pdf() -> PdfMember {
        let flavors = vec![-4, -3, -2, -1, 1, 2, 3, 4, 21];
        let x = vec![1e-7, 1e-4, 1e-2, 1.0];
        let q2 = vec![1.0, 1e8];
        let mut xf = Vec::new();
        for ix in 0..x.len() {
            for iq in 0..q2.len() {
                for ifl in 0..flavors.len() {
                    let shape = 1.0 + 0.1 * (ix * (ifl + 1)) as f64;
                    let evolution = 1.0 + 0.3 * (iq * (ifl + 1)) as f64;
                    xf.push(0.01 * (ifl + 1) as f64 * shape * evolution);
                }
            }
        }
        PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
    }

    /// Two process lines whose subprocesses share every flavour group, and the
    /// run card they are integrated under.
    struct MixedLines {
        name: &'static str,
        lines: [&'static str; 2],
        card: RunCard,
    }

    /// The lines `qa qa > … u` and `qb qb > … c`, and two lines whose decays put a
    /// pairing-weighted filter on the group: each pair differs in which
    /// generation's quarks the beams bring. Two pairs also give their first line
    /// one beam ordering and their second both: an exchanged ordering carries the
    /// luminosity of the direct one, so only there does an ordering's cut or
    /// pairing weight move the lines' proportion.
    fn mixed_lines() -> Vec<MixedLines> {
        let llj = [
            "define qa = g u\ngenerate qa qa > e+ e- u",
            "define qb = g c\ngenerate qb qb > e+ e- c",
        ];
        let cuts = "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  4000.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  20.0 = ptj\n  10.0 = ptl\n\
             \x20 1.5 = etaj\n  50.0 = mmll\n  4 = maxjetflavor\n";
        let card = |more: &str| RunCard::parse(&format!("{cuts}{more}")).expect("run card");
        vec![
            MixedLines {
                name: "constant scales",
                lines: llj,
                card: card(
                    "  True = fixed_ren_scale\n  True = fixed_fac_scale1\n  \
                     True = fixed_fac_scale2\n",
                ),
            },
            MixedLines {
                name: "one beam ordering against two",
                lines: ["generate g u > e+ e- u", llj[1]],
                card: card(
                    "  True = fixed_ren_scale\n  True = fixed_fac_scale1\n  \
                     True = fixed_fac_scale2\n",
                ),
            },
            MixedLines {
                name: "clustered scales",
                lines: llj,
                card: card("  -1 = dynamical_scale_choice\n"),
            },
            MixedLines {
                name: "matched",
                lines: llj,
                card: card("  -1 = dynamical_scale_choice\n  1 = ickkw\n  20.0 = xqcut\n"),
            },
            MixedLines {
                name: "pairing weights",
                lines: [
                    "generate d d~ > z u u~, z > u u~",
                    "define qb = s s~\ngenerate qb qb > z u u~, z > u u~",
                ],
                card: card(
                    "  True = fixed_ren_scale\n  True = fixed_fac_scale1\n  \
                     True = fixed_fac_scale2\n  F = cut_decays\n  0.4 = drjj\n",
                ),
            },
        ]
    }

    /// A flavour group holding members of two process lines gives each line
    /// what an integrand built from that line alone gives at the same point of
    /// the same channel, whatever weighs the members: constant scales, scales
    /// clustered per point, a matched card's per-member reweighting, and the
    /// pairing weights of a decay's cuts. The beams differ in energy under a
    /// tight rapidity cut, so the two orderings are often cut apart. The lines
    /// add up to the value, and an integration at four lanes reports the shares
    /// one lane does.
    ///
    /// What it cannot see: a fault the one-line integrand shares, and a group's
    /// probability in the draw among several, which both lines carry alike.
    #[test]
    fn a_line_s_share_of_a_mixed_group_is_the_value_of_the_line_alone() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let pdf = flavour_evolving_pdf();
        let info = probe_alpha_s();
        for MixedLines { name, lines, card } in mixed_lines() {
            let derive = |text: &str| {
                let parsed = parse_proc_card(text, &ParsingOptions::default()).expect("proc card");
                let sets = generate_from_proc_card(&parsed, &m).expect("enumeration");
                derive_flavor_groups(sets, &m, &evaluated, &card).expect("flavour groups")
            };
            let both = derive(&format!(
                "{}\n{}",
                lines[0],
                lines[1].replace("generate", "add process")
            ));
            let all = [both, derive(lines[0]), derive(lines[1])];
            let amps: Vec<Vec<BoundAmplitude<f64>>> =
                all.iter().map(|g| bind_all(g, &evaluated)).collect();
            let build = |k: usize, width: LaneWidth| {
                let mut integ = ProtonIntegrand::new(
                    &all[k],
                    &amps[k],
                    &evaluated,
                    &pdf,
                    ProtonBeams::from_run_card(&card),
                    MU_F,
                )
                .expect("integrand");
                integ
                    .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                    .expect("the scale prescription compiles");
                integ.set_lane_width(width, &evaluated);
                if k == 0 {
                    let slots: Vec<Vec<usize>> = all[0]
                        .groups()
                        .iter()
                        .map(|g| g.members().iter().map(|m| m.process as usize - 1).collect())
                        .collect();
                    assert!(
                        slots.iter().all(|s| s.contains(&0) && s.contains(&1)),
                        "{name}: every group mixes the lines: {slots:?}"
                    );
                    integ.use_process_lines(&slots, 2);
                }
                integ
            };
            let joint = build(0, LaneWidth::One);
            let alone = [1, 2].map(|k| build(k, LaneWidth::One));
            let (n, configs) = (joint.share_count(), joint.configuration_share_count());
            assert_eq!(n, configs + 2);

            let mut s = SubStream::from_stream(0x11E5, 4);
            let (mut checked, mut uneven) = (0, 0);
            for i in 0..4000 {
                let u = s.uniforms::<f64>(joint.point_ndim());
                let channel = i % joint.channel_count();
                let mut shares = vec![0.0; n];
                let value = joint.value_in_channel_shared(channel, &u, &mut shares);
                if value == 0.0 {
                    continue;
                }
                let split = &shares[configs..];
                assert!(
                    (split[0] + split[1] - value).abs() <= 1e-12 * value.abs(),
                    "{name}: {split:?} of {value:e}"
                );
                for (line, integ) in alone.iter().enumerate() {
                    let want = integ.value_in_channel(channel, &u);
                    assert!(
                        (split[line] - want).abs() <= 1e-9 * value.abs(),
                        "{name}: line {line} carries {:e}, alone {want:e}, of {value:e}",
                        split[line]
                    );
                }
                checked += 1;
                uneven += usize::from((split[0] - split[1]).abs() > 1e-2 * value.abs());
            }
            assert!(checked > 100, "{name}: {checked} points carried weight");
            assert!(uneven > 50, "{name}: the lines differ at {uneven} points");

            let [one, four] = [LaneWidth::One, LaneWidth::Four].map(|width| {
                let integ = build(0, width);
                let (_, total, report) = integ.adapt_grids_budget(
                    Budget::Fixed {
                        neval: 2000,
                        niter: 2,
                    },
                    BlockAllocation::ByAlpha,
                    0x11E6,
                    &StopSignal::default(),
                );
                let lines = report.shares[configs..].to_vec();
                let sum: f64 = lines.iter().map(|r| r.integral).sum();
                assert!(
                    (sum - total.integral).abs() <= 1e-12 * total.integral,
                    "{name}: the lines sum to {sum:e} of {:e}",
                    total.integral
                );
                lines
            });
            for (a, b) in one.iter().zip(&four) {
                assert!(
                    (a.integral - b.integral).abs() <= 1e-9 * a.integral
                        && (a.std_dev - b.std_dev).abs() <= 1e-7 * a.std_dev,
                    "{name}: {a:?} at one lane, {b:?} at four"
                );
            }
        }
    }

    /// Each pair's production channel, rebuilt as [`ProtonIntegrand::build`]
    /// builds it, keyed by the pair.
    fn built_pairs(
        groups: &FlavorGroups,
        evaluated: &EvaluatedModel,
    ) -> Vec<(ChannelId, DiagramChannel<f64>)> {
        let cuts = groups.groups()[0].cuts();
        let maps = MapOptions::default().resolve(&process_shape(groups, evaluated, SQRT_S_HAD));
        let mut out = Vec::new();
        for (gi, g) in groups.groups().iter().enumerate() {
            for (di, d) in channel_diagrams(g.diagrams(), evaluated)
                .into_iter()
                .enumerate()
            {
                out.push((
                    ChannelId {
                        group: gi,
                        channel: di,
                    },
                    maps.channel(d, evaluated, SQRT_S_HAD, cuts),
                ));
            }
        }
        out
    }

    /// The merge key is identity of the function, measured rather than read off
    /// the structure: across every pair of `p p > l+ l- j`'s and `p p > l+ l- j j`'s
    /// channels, two with equal map identities draw bit-identical momenta and
    /// weights from the same uniforms and give bit-identical densities at points
    /// drawn from every channel, while two with different identities differ in
    /// density at some of those points. The integrand's channels are exactly the
    /// identity classes, in first-appearance order.
    #[test]
    fn pairs_with_equal_map_identities_draw_and_weigh_every_point_alike() {
        use rand::Rng;
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let pdf = probe_pdf();
        for (process, card, n_pairs, n_maps) in [
            (LLJ, llj_card(), 24, 6),
            ("p p > e+ e- j j", matched_llj_card(), 336, 30),
        ] {
            let groups = derive_flavor_groups(enumerate(process, &m), &m, &evaluated, &card)
                .expect("flavour groups");
            let built = built_pairs(&groups, &evaluated);
            assert_eq!(built.len(), n_pairs, "{process}");
            let ids: Vec<MapIdentity> = built.iter().map(|(_, c)| c.map_identity()).collect();

            let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x5EED_F8);
            let ndim = built[0].1.ndim();
            let draws: Vec<(f64, Vec<f64>)> = (0..24)
                .map(|_| {
                    let sqrt_s = 150.0 + 1850.0 * rng.random::<f64>();
                    (sqrt_s, (0..ndim).map(|_| rng.random::<f64>()).collect())
                })
                .collect();
            // Points from every channel's own draw, so each density is read where
            // some channel puts its weight.
            let points: Vec<(f64, Vec<V>)> = built
                .iter()
                .flat_map(|(_, c)| {
                    draws
                        .iter()
                        .take(3)
                        .map(|(e, u)| (*e, c.sample_at(*e, u).momenta))
                })
                .collect();
            let densities: Vec<Vec<u64>> = built
                .iter()
                .map(|(_, c)| {
                    points
                        .iter()
                        .map(|(e, p)| c.density_at(*e, p).to_bits())
                        .collect()
                })
                .collect();
            let (mut same, mut apart) = (0usize, 0usize);
            for a in 0..built.len() {
                for b in a + 1..built.len() {
                    if ids[a] == ids[b] {
                        same += 1;
                        assert_eq!(densities[a], densities[b], "{process} {a} {b}");
                        for (e, u) in &draws {
                            let (pa, pb) =
                                (built[a].1.sample_at(*e, u), built[b].1.sample_at(*e, u));
                            assert_eq!(pa.weight.to_bits(), pb.weight.to_bits());
                            for (x, y) in pa.momenta.iter().zip(&pb.momenta) {
                                assert_eq!(
                                    [x.e(), x.px(), x.py(), x.pz()].map(f64::to_bits),
                                    [y.e(), y.px(), y.py(), y.pz()].map(f64::to_bits)
                                );
                            }
                        }
                    } else {
                        apart += 1;
                        assert_ne!(
                            densities[a], densities[b],
                            "{process}: channels {a} and {b} have different identities \
                             and the same density everywhere probed"
                        );
                    }
                }
            }
            eprintln!("{process}: {same} equal pairs, {apart} distinct pairs");

            let amps = bind_all(&groups, &evaluated);
            let integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            assert_eq!(integ.channel_count(), n_maps, "{process}");
            let mut classes: Vec<(MapIdentity, Vec<ChannelId>)> = Vec::new();
            for ((id, _), key) in built.iter().zip(&ids) {
                match classes.iter_mut().find(|(k, _)| k == key) {
                    Some((_, members)) => members.push(*id),
                    None => classes.push((key.clone(), vec![*id])),
                }
            }
            let want: Vec<Vec<ChannelId>> = classes.into_iter().map(|(_, m)| m).collect();
            assert_eq!(integ.channel_members(), want.as_slice(), "{process}");
            let alphas = integ.channel_alphas();
            for (a, members) in alphas.iter().zip(&want) {
                assert_eq!(*a, members.len() as f64 / n_pairs as f64);
            }
        }
    }

    /// A merged channel's term is the sum of the unmerged terms it replaces, at
    /// the same uniforms, on a matched card whose every point clusters each
    /// group's term in a configuration drawn from its own `AMP2`: the value never
    /// reads which pair drew the point, and the mixture density is the same
    /// function at the summed weight. Agreement is to the rounding of the two
    /// density sums, which group their terms differently.
    #[test]
    fn a_merged_channel_is_the_sum_of_the_unmerged_terms_it_replaces() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = matched_llj_card();
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let groups =
            derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
        let amps = bind_all(&groups, &evaluated);
        let build = |merge: bool| {
            let mut integ = if merge {
                ProtonIntegrand::new_with_maps(
                    &groups,
                    &amps,
                    &evaluated,
                    &pdf,
                    BEAMS,
                    MU_F,
                    MapOptions::default(),
                )
            } else {
                ProtonIntegrand::new_unmerged_with_maps(
                    &groups,
                    &amps,
                    &evaluated,
                    &pdf,
                    BEAMS,
                    MU_F,
                    MapOptions::default(),
                )
            }
            .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                .expect("the matched prescription compiles");
            integ
        };
        let (merged, mut unmerged) = (build(true), build(false));
        // The group draw's calibration points run through each integrand's own
        // channels, so the two calibrate slightly differently; with the same
        // factors both draw each group with the same probability at the same
        // uniforms, which is what the identity needs.
        unmerged.group_calibration = merged.group_calibration.clone();
        assert_eq!((merged.channel_count(), unmerged.channel_count()), (6, 24));
        assert_eq!(merged.point_ndim(), unmerged.point_ndim());
        let mut stream = SubStream::from_stream(0x5EED_F8, 3);
        let (mut nonzero, mut worst) = (0usize, 0.0f64);
        for _ in 0..1000 {
            let u = stream.uniforms::<f64>(merged.point_ndim());
            for (k, members) in merged.channel_members().iter().enumerate() {
                let lhs = merged.value_in_channel(k, &u);
                let rhs: f64 = members
                    .iter()
                    .map(|id| {
                        let j = unmerged
                            .channel_ids()
                            .iter()
                            .position(|x| x == id)
                            .expect("every pair is an unmerged channel");
                        unmerged.value_in_channel(j, &u)
                    })
                    .sum();
                if lhs == 0.0 {
                    assert_eq!(rhs, 0.0);
                    continue;
                }
                nonzero += 1;
                worst = worst.max(((lhs - rhs) / rhs).abs());
            }
        }
        eprintln!("{nonzero} nonzero terms, worst relative difference {worst:.1e}");
        assert!(nonzero > 300, "{nonzero}");
        assert!(worst < 1e-12, "{worst:e}");
    }

    /// The model's own particle id for the Z, so the summary's poles are compared
    /// against the model rather than against transcribed numbers.
    fn z_id(m: &UFOModel) -> crate::ufo::particles::ParticleId {
        m.particle_id("Z").expect("the model has a Z")
    }

    /// The one-body integrand of `u u~ > z` at a point is the narrow-resonance
    /// cross section `σ̂ = 4π² Γ(Z → u ū)/(3M) · δ(ŝ − M²)` times the parton
    /// luminosity, integrated over `τ` (`1/s`) and mapped over `y`, with `Γ` from
    /// the decay integrator's own two-body phase space. Crossing ties the two to
    /// one `Σ|M|²` summed over every spin and colour, so this pins the one-body
    /// measure (`2π δ(ŝ − M²)`), the `1/(2ŝ)` flux and the initial-state average
    /// against a textbook relation that shares none of them. Every point sits at
    /// `√ŝ = M`, and the `τ` coordinate is read by nothing.
    ///
    /// What it cannot see: the densities' normalisation (both sides read the same
    /// member), and an error common to the decay and the production matrix
    /// element, such as a coupling, which moves `Γ` and `σ̂` together.
    #[test]
    fn a_one_body_point_is_the_narrow_resonance_cross_section_times_luminosity() {
        use crate::hadronic::{compile_subprocesses, DecayAtRest, FixedBeamIntegrand};

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive("u u~ > z", &m, &evaluated);
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        assert_eq!((integ.channel_count(), integ.point_ndim()), (1, 2));
        let mz = evaluated.mass(z_id(&m));

        let decay = enumerate("z > u u~", &m);
        let evals = compile_subprocesses(&decay, &m, &evaluated).expect("the decay compiles");
        let bound = BoundAmplitude::<f64>::bind(&evals[0], &evaluated);
        let legs = process_external_legs(&evals[0], &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::decay_default(), &legs).expect("decay cuts");
        let avg = initial_spin_color_average(&evals[0], &m, &evaluated);
        let decay_integ = FixedBeamIntegrand::new(
            vec![&bound],
            &cuts,
            DecayAtRest::from_legs(&legs).expect("a decay at rest"),
            vec![0.0, 0.0],
            avg,
        );
        // A vector's decay to two massless fermions, summed over spins, is
        // isotropic: one point of the two-body map is the width.
        let mut stream = SubStream::from_stream(0x0B0D_1E5, 2);
        let width = decay_integ.value(&stream.uniforms::<f64>(decay_integ.vegas_ndim()));
        let again = decay_integ.value(&stream.uniforms::<f64>(decay_integ.vegas_ndim()));
        assert!(
            (again / width - 1.0).abs() < 1e-12,
            "{again} against {width}"
        );
        assert!(width > 0.2 && width < 0.4, "Γ(Z → u ū) = {width} GeV");
        let coefficient = 4.0 * PI * PI * width / (3.0 * mz);

        let s = SQRT_S_HAD * SQRT_S_HAD;
        let tau = mz * mz / s;
        let y_max = -0.5 * tau.ln();
        let mut stream = SubStream::from_stream(0x0B0D_1E5, 3);
        for _ in 0..50 {
            let u = stream.uniforms::<f64>(2);
            let point = integ.outer_point(&u);
            assert!((point.sqrt_shat / mz - 1.0).abs() < 1e-14);
            assert!((point.x1 * point.x2 / tau - 1.0).abs() < 1e-12);
            let lumi: f64 = groups.groups()[0]
                .luminosity(&pdf, point.x1, point.x2, [MU_F, MU_F])
                .iter()
                .sum();
            // `∫ dτ δ(τ s − M²) = 1/s`, `f₁f₂ = (x₁f₁)(x₂f₂)/τ`, `dy/du₁ = 2 y_max`.
            let expected = 2.0 * y_max / (tau * s) * coefficient * lumi;
            let got = integ.value_in_channel(0, &u);
            let rel = (got - expected).abs() / expected;
            assert!(rel < 1e-10, "{got} against {expected}: rel {rel:.3e}");
            assert_eq!(integ.value_in_channel(0, &[1.0 - u[0], u[1]]), got);
        }
        // The rapidity runs over its whole range `|y| ≤ y_max`, where one parton
        // carries all of the beam: the pointwise relation above holds on any
        // sub-range, and the Jacobian is only right if this one is covered.
        let (lo, hi) = (
            integ.outer_point(&[0.5, 0.0]),
            integ.outer_point(&[0.5, 1.0]),
        );
        assert!((lo.x1 / tau - 1.0).abs() < 1e-12 && (lo.x2 - 1.0).abs() < 1e-12);
        assert!((hi.x1 - 1.0).abs() < 1e-12 && (hi.x2 / tau - 1.0).abs() < 1e-12);
    }

    /// A single outgoing particle the beams cannot make is refused when the
    /// integrand is built, naming its mass: above the collider energy here.
    #[test]
    fn a_one_body_mass_beyond_the_collider_is_refused() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive("u u~ > z", &m, &evaluated);
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let low = ProtonBeams::new(40.0, 40.0);
        let refused = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, low, MU_F).err();
        match refused {
            Some(ProtonError::OneBodyOutOfReach { mass, sqrt_s, .. }) => {
                assert_eq!(sqrt_s, 80.0);
                assert!(mass > 91.0);
            }
            Some(e) => panic!("refused for the wrong reason: {e}"),
            None => panic!("a Z at an 80 GeV collider must be refused"),
        }
    }

    /// A single outgoing particle's probe point is the collision at rest, `√ŝ`
    /// at its mass, or 1.2 times the incoming partons' threshold where the mass
    /// is below it: the beams sum to the one outgoing momentum, each on its own
    /// mass shell.
    #[test]
    fn a_one_body_probe_point_is_the_collision_at_rest() {
        for (initial, mass, sqrt_shat) in [
            ([0.0, 0.0], 91.188, 91.188),
            ([172.5, 172.5], 125.0, 1.2 * 345.0),
        ] {
            let points = probe_momenta(initial, &[mass], None, 7);
            assert_eq!(points.len(), 1);
            let [p1, p2, out] = points[0][..] else {
                panic!("a 2 → 1 point has three momenta")
            };
            let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * sqrt_shat;
            assert!(close(out.e(), sqrt_shat), "{} against {sqrt_shat}", out.e());
            assert!(close(p1.e() + p2.e(), sqrt_shat));
            assert!(close(p1.px() + p2.px(), 0.0) && close(p1.py() + p2.py(), 0.0));
            assert!(close(p1.pz() + p2.pz(), 0.0));
            for (p, m) in [p1, p2].into_iter().zip(initial) {
                assert!(close((p.e() * p.e() - p.pz() * p.pz()).sqrt(), m), "{m}");
            }
        }
    }

    /// A single outgoing particle lighter than the incoming partons' threshold
    /// cannot be made: `t t~ > h` is refused when the integrand is built, with
    /// the threshold it fell short of, and its decomposition still derives, its
    /// probe point sitting above the threshold.
    #[test]
    fn a_one_body_mass_below_the_incoming_threshold_is_refused() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive("t t~ > h", &m, &evaluated);
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let refused = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).err();
        let mt = evaluated.mass(m.particle_id("t").expect("the model has a top"));
        match refused {
            Some(ProtonError::OneBodyOutOfReach {
                mass,
                sqrt_s,
                threshold,
                ..
            }) => {
                assert!(mass < threshold, "{mass} against {threshold}");
                assert_eq!(sqrt_s, SQRT_S_HAD);
                assert!((threshold / (2.0 * mt) - 1.0).abs() < 1e-12);
            }
            Some(e) => panic!("refused for the wrong reason: {e}"),
            None => panic!("an H below the t t~ threshold must be refused"),
        }
    }

    /// The integrand's value at a point, against an assembly built from the process
    /// data alone.
    ///
    /// The oracle re-derives the `(τ, y)` map, both frames, the flux and the `2π`
    /// measure, and — decisively — takes the mirrored beam ordering from an
    /// **explicitly enumerated** `b a > …` subprocess evaluated at the event that
    /// ordering writes (every leg rotated by π about the x axis, the beams
    /// exchanged, built here by hand), cut on that event's own lab frame, with each
    /// member's `x·f` product formed directly from the parton distribution at its
    /// partons' own fractions. So it shares neither [`FlavorGroup::luminosity`] nor
    /// [`exchange_into`] with the integrand: a dropped or mis-argued mirror term, a
    /// swapped beam ordering, or a lost spin/colour average all move it.
    ///
    /// What it cannot see: the phase-space weight, which it takes from its own copy of
    /// the same channel construction, and anything the cut filter and the parton
    /// distribution agree on being wrong about.
    ///
    /// The two sides multiply the same factors in different orders over a sum whose
    /// mirror term can carry the whole of a group's contribution, so they agree only
    /// to reassociation noise: worst `2.9e-13` over a twelve-seed sweep of the point
    /// stream, the largest of them from configurations sitting on the transverse
    /// cut edge. The bound sits a few times above that and many orders below any
    /// structural defect — a dropped mirror term or a lost average moves the ratio
    /// by a finite fraction, not by an ulp.
    #[test]
    fn a_point_reproduces_an_independently_assembled_integrand() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");

        // The mirrored ordering of each group, compiled from its own proc card.
        let mirrored: Vec<BoundAmplitude<f64>> = Vec::new();
        let mirror_evals: Vec<AmplitudeEvaluator> = groups
            .groups()
            .iter()
            .map(|g| {
                let set = g.diagram_set();
                let swapped = format!(
                    "{} {} > {} QCD=2 QED=2",
                    set.particles_in[1],
                    set.particles_in[0],
                    set.particles_out.join(" ")
                );
                let mirror_set = enumerate(&swapped, &m)
                    .into_iter()
                    .find(|s| !s.diagrams.is_empty())
                    .expect("the mirrored ordering enumerates");
                compile_class(&mirror_set, &m, &evaluated).expect("mirror compiles")
            })
            .collect();
        drop(mirrored);
        let mirror_bound: Vec<BoundAmplitude<f64>> = mirror_evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let direct_bound = bind_all(&groups, &evaluated);

        let combiner = rebuild_channels(&groups, &evaluated, 400.0);
        let cuts = groups.groups()[0].cuts();
        let lips_2pi = (2.0 * PI).powi(4 - 3 * 3);
        let tau_min = cuts.shat_min() / (SQRT_S_HAD * SQRT_S_HAD);
        let q2 = [MU_F * MU_F, MU_F * MU_F];

        let mut stream = SubStream::from_stream(0xBEEF_0D1E, 7);
        let (mut worst, mut checked, mut rejected, mut mirror_weight) = (0.0f64, 0, 0, 0.0f64);
        for trial in 0..400 {
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let channel = trial % integ.channel_count();
            // The oracle's mixture is one uniform channel per pair; a merged
            // channel is its first pair's map at its pairs' summed weight.
            let members = &integ.channel_members()[channel];
            let first = members[0];
            let pair = groups.groups()[..first.group]
                .iter()
                .map(|g| g.diagrams().len())
                .sum::<usize>()
                + first.channel;

            let tau = tau_min.powf(1.0 - u[0]);
            let y_max = -0.5 * tau.ln();
            let y = (2.0 * u[1] - 1.0) * y_max;
            let (x1, x2) = (tau.sqrt() * y.exp(), tau.sqrt() * (-y).exp());
            let sqrt_shat = (tau * SQRT_S_HAD * SQRT_S_HAD).sqrt();
            let jac = (1.0 / tau_min).ln() * 2.0 * y_max;

            let point = combiner.sample_channel_at(pair, sqrt_shat, &u[2..]);
            let e_cm = sqrt_shat / 2.0;
            let mut cm = vec![V::new(e_cm, 0.0, 0.0, e_cm), V::new(e_cm, 0.0, 0.0, -e_cm)];
            cm.extend_from_slice(&point.momenta);
            let e_beam = SQRT_S_HAD / 2.0;
            let beta = (x1 - x2) / (x1 + x2);
            let mut lab = vec![
                V::new(x1 * e_beam, 0.0, 0.0, x1 * e_beam),
                V::new(x2 * e_beam, 0.0, 0.0, -x2 * e_beam),
            ];
            lab.extend(point.momenta.iter().map(|p| boost_z(*p, beta)));

            // The exchanged event: every leg rotated by π about the x axis, the
            // beams exchanged, beam 1 carrying `b` at `x₂` and beam 2 `a` at `x₁`.
            let rotate = |p: &V| V::new(p.e(), p.px(), -p.py(), -p.pz());
            let swap = |k: &[V]| {
                let mut out = vec![rotate(&k[1]), rotate(&k[0])];
                out.extend(k[2..].iter().map(rotate));
                out
            };
            let (cm_x, lab_x) = (swap(&cm), swap(&lab));
            let pass = [cuts.pass(&lab), cuts.pass(&lab_x)];
            let expected = if pass == [false, false] {
                rejected += 1;
                0.0
            } else {
                let mut acc = 0.0;
                for (gi, g) in groups.groups().iter().enumerate() {
                    let mut scratch = direct_bound[gi].scratch_space();
                    let m2_direct = direct_bound[gi].eval_m2(&cm, &mut scratch);
                    let mut mirror_scratch = mirror_bound[gi].scratch_space();
                    let m2_mirror = mirror_bound[gi].eval_m2(&cm_x, &mut mirror_scratch);
                    let mut term = 0.0;
                    for s in g.members() {
                        let [a, b] = s.incoming;
                        if pass[0] {
                            term += pdf.xfx_q2(a, x1, q2[0]) * pdf.xfx_q2(b, x2, q2[1]) * m2_direct;
                        }
                        if s.has_mirror() && pass[1] {
                            let w = pdf.xfx_q2(b, x2, q2[1]) * pdf.xfx_q2(a, x1, q2[0]);
                            term += w * m2_mirror;
                            mirror_weight = mirror_weight
                                .max(w * m2_mirror / (term).abs().max(f64::MIN_POSITIVE));
                        }
                    }
                    acc += g.spin_color_average() * term;
                }
                let flux = 1.0 / (2.0 * sqrt_shat * sqrt_shat);
                jac * flux * lips_2pi * acc * point.weight * members.len() as f64
            };

            let got = integ.value_in_channel(channel, &u);
            let rel = (got - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
            worst = worst.max(rel);
            checked += 1;
        }
        eprintln!(
            "pointwise worst {worst:.3e} over {checked} points ({rejected} cut-rejected); \
             the mirror carries up to {mirror_weight:.3} of a group's term"
        );
        assert!(
            checked - rejected > 30,
            "only {} of {checked} points landed inside the cuts",
            checked - rejected
        );
        assert!(
            rejected > 0,
            "no point was cut-rejected, so the zero branch is unchecked"
        );
        assert!(
            mirror_weight > 0.1,
            "the mirror term is worth only {mirror_weight:.3e} of a group's contribution, so \
             this oracle could not see it dropped"
        );
        assert!(worst < 2e-12, "pointwise disagreement {worst:.3e}");
    }

    /// A polarized group's matrix element is evaluated in the partonic centre of
    /// mass, which is MadGraph's default `me_frame`.
    ///
    /// The oracle assembles the integrand from the polarized matrix element at
    /// the centre-of-mass point, on a card that generates both beam orderings,
    /// with the mirrored ordering from an explicitly enumerated `u~ u > z{0} g`,
    /// and the integrand must reproduce it. The same
    /// assembly at the laboratory-frame point must not: a longitudinal Z's
    /// helicity is not boost invariant, so an integrand that handed its matrix
    /// element the laboratory momenta would sit a finite fraction away. That
    /// second half is what makes the first a statement about the frame.
    #[test]
    fn a_polarized_group_is_evaluated_in_the_partonic_centre_of_mass() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        // A line that generates both beam orderings, so the group carries the
        // mirror term the oracle assembles.
        let both = parse_proc_card(
            "define q = u u~\ngenerate q q > z{0} g QCD=1 QED=1",
            &ParsingOptions::default(),
        )
        .expect("proc card");
        let sets = generate_from_proc_card(&both, &m).expect("enumeration");
        let groups = derive_flavor_groups(sets, &m, &evaluated, &card).expect("flavour groups");
        assert_eq!(groups.groups().len(), 1);
        let g = &groups.groups()[0];
        assert!(g.evaluator().is_polarized());
        assert!(g.has_mirror(), "the card generates both orderings");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");

        let mirror_set = enumerate("u~ u > z{0} g QCD=1 QED=1", &m)
            .into_iter()
            .find(|s| !s.diagrams.is_empty())
            .expect("the mirrored ordering enumerates");
        // Unpruned: the pruned evaluator's helicity set is only valid in the
        // centre of mass, and the laboratory assembly evaluates elsewhere.
        let direct_eval = AmplitudeEvaluator::compile(g.diagram_set(), &m).expect("compiles");
        let direct = BoundAmplitude::<f64>::bind(&direct_eval, &evaluated);
        let mirror_unpruned_eval =
            AmplitudeEvaluator::compile(&mirror_set, &m).expect("mirror compiles");
        let mirror_unpruned = BoundAmplitude::<f64>::bind(&mirror_unpruned_eval, &evaluated);

        let combiner = rebuild_channels(&groups, &evaluated, 400.0);
        let cuts = g.cuts();
        let lips_2pi = (2.0 * PI).powi(4 - 3 * 2);
        let tau_min = cuts.shat_min() / (SQRT_S_HAD * SQRT_S_HAD);
        let q2 = [MU_F * MU_F, MU_F * MU_F];
        let (mut sd, mut sm) = (direct.scratch_space(), mirror_unpruned.scratch_space());

        let mut stream = SubStream::from_stream(0xF4A3_0001, 3);
        let (mut worst_cm, mut worst_lab, mut checked) = (0.0f64, 0.0f64, 0);
        for trial in 0..200 {
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let channel = trial % integ.channel_count();
            let tau = tau_min.powf(1.0 - u[0]);
            let y_max = -0.5 * tau.ln();
            let y = (2.0 * u[1] - 1.0) * y_max;
            let (x1, x2) = (tau.sqrt() * y.exp(), tau.sqrt() * (-y).exp());
            let sqrt_shat = (tau * SQRT_S_HAD * SQRT_S_HAD).sqrt();
            let jac = (1.0 / tau_min).ln() * 2.0 * y_max;
            let point = combiner.sample_channel_at(channel, sqrt_shat, &u[2..]);
            let e_cm = sqrt_shat / 2.0;
            let mut cm = vec![V::new(e_cm, 0.0, 0.0, e_cm), V::new(e_cm, 0.0, 0.0, -e_cm)];
            cm.extend_from_slice(&point.momenta);
            let e_beam = SQRT_S_HAD / 2.0;
            let beta = (x1 - x2) / (x1 + x2);
            let mut lab = vec![
                V::new(x1 * e_beam, 0.0, 0.0, x1 * e_beam),
                V::new(x2 * e_beam, 0.0, 0.0, -x2 * e_beam),
            ];
            lab.extend(point.momenta.iter().map(|p| boost_z(*p, beta)));
            if !cuts.pass(&lab) || beta.abs() < 0.1 {
                continue;
            }
            // The mirrored ordering's event is the point rotated by π about the x
            // axis with its beams exchanged: `u~` on beam 1 at `x₂`, `u` on beam 2
            // at `x₁`. The rotation is proper, so it keeps the Z's helicity.
            let exchange = |frame: &[V]| {
                let mut out = Vec::new();
                exchange_into(frame, &mut out);
                out
            };
            let assemble = |frame: &[V], sd: &mut _, sm: &mut _| {
                let (d, r) = (
                    direct.eval_m2(frame, sd),
                    mirror_unpruned.eval_m2(&exchange(frame), sm),
                );
                let term = pdf.xfx_q2(2, x1, q2[0]) * pdf.xfx_q2(-2, x2, q2[1]) * d
                    + pdf.xfx_q2(-2, x2, q2[1]) * pdf.xfx_q2(2, x1, q2[0]) * r;
                let flux = 1.0 / (2.0 * sqrt_shat * sqrt_shat);
                jac * flux * lips_2pi * g.spin_color_average() * term * point.weight
            };
            let in_cm = assemble(&cm, &mut sd, &mut sm);
            let in_lab = assemble(&lab, &mut sd, &mut sm);
            let got = integ.value_in_channel(channel, &u);
            worst_cm = worst_cm.max((got - in_cm).abs() / in_cm.abs());
            worst_lab = worst_lab.max((got - in_lab).abs() / in_lab.abs());
            checked += 1;
        }
        eprintln!(
            "{checked} points: the integrand is {worst_cm:.3e} from the centre-of-mass \
             assembly and {worst_lab:.3e} from the laboratory one"
        );
        assert!(checked > 20, "only {checked} points were checked");
        // Reassociation noise between two orders of the same products, measured
        // at 1.5e-12; a frame error moves the value by a finite fraction.
        assert!(
            worst_cm < 1e-11,
            "centre-of-mass assembly off by {worst_cm:.3e}"
        );
        assert!(
            worst_lab > 1e-2,
            "the laboratory assembly is only {worst_lab:.3e} away, so these points cannot \
             tell the frame apart"
        );
    }

    /// A polarized massive leg refuses a run card naming any frame but the
    /// partonic centre of mass; a massless polarized leg, and an unpolarized
    /// process, take any.
    #[test]
    fn a_polarized_massive_leg_refuses_another_frame() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let mut text = String::from("  3, 4 = me_frame\n");
        text.push_str("  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n");
        text.push_str("  lhapdf = pdlabel\n  247000 = lhaid\n  20.0 = ptj\n");
        let boosted = RunCard::parse(&text).expect("run card");
        assert_eq!(boosted.frame_id().unwrap(), 24);
        let groups = |process: &str, card: &RunCard| {
            derive_flavor_groups(enumerate(process, &m), &m, &evaluated, card)
        };
        assert!(matches!(
            groups("u u~ > z{0} g", &boosted),
            Err(ProtonError::Hadronic(HadronicError::PolarizedFrame {
                frame_id: 24,
                ..
            }))
        ));
        assert!(groups("u u~ > z{0} g", &llj_card()).is_ok());
        assert!(groups("u{L} u~ > a g", &boosted).is_ok());
        assert!(groups("u u~ > z g", &boosted).is_ok());
    }

    /// A bound amplitude paired with the wrong group is refused. Crossing the pairing
    /// weights one group's matrix element with another's luminosity — a smooth shift
    /// of the cross section with no other symptom — so the check is by pointer
    /// identity, not by shape.
    #[test]
    fn a_crossed_group_amplitude_pairing_is_refused() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let pdf = probe_pdf();

        let mut crossed: Vec<BoundAmplitude<f64>> = bind_all(&groups, &evaluated);
        crossed.swap(0, 1);
        let err = match ProtonIntegrand::new(&groups, &crossed, &evaluated, &pdf, BEAMS, MU_F) {
            Ok(_) => panic!("a crossed amplitude pairing must be refused"),
            Err(e) => e,
        };
        assert!(
            matches!(err, ProtonError::AmplitudeMismatch { index: 0 }),
            "unexpected refusal: {err}"
        );

        let short = &bind_all(&groups, &evaluated)[..2];
        assert!(matches!(
            ProtonIntegrand::new(&groups, short, &evaluated, &pdf, BEAMS, MU_F),
            Err(ProtonError::AmplitudeCount { amps: 2, groups: 6 })
        ));
    }

    /// A charge-conjugate pair with one `|M|²` shares one group, its member's flows
    /// reindexed by the fingerprint pairing.
    ///
    /// Each subprocess of the pair sorts the same flows into a different order, so
    /// their colour-factor matrices differ entry by entry in their own orders (the
    /// premise, asserted first) and agree only under `π`. The decomposition must
    /// hold both in one group, and the member's reindexed table must be the
    /// representative's table with both slots of every leg exchanged, flow by
    /// flow: the full-conjugation rule, derived without the fingerprints. The
    /// member's `JAMP2`, read at points the partition was not fitted on, must be
    /// the representative's under `π`. On the twelve-flow pair `π` is also pinned
    /// to its value; that is the one assertion an automorphism of the CF matrix
    /// cannot satisfy in its place, though the conjugation check fails first.
    ///
    /// What it cannot see: a pairing error inside a degenerate `JAMP2` block that
    /// the conjugation rule also misses, which full conjugates cannot have; and the
    /// crossing class, which no slot operation relates (the `p p > j j` tests).
    #[test]
    fn a_conjugate_pair_shares_one_group_under_the_flow_permutation() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        for (card, n_out, pinned) in [
            ("u d > d g u\nadd process u~ d~ > d~ g u~", 3, None),
            (
                "u u > g g u u\nadd process u~ u~ > g g u~ u~",
                4,
                Some([7, 3, 5, 1, 8, 10, 9, 11, 6, 2, 4, 0]),
            ),
        ] {
            let sets = enumerate(card, &m);
            assert_eq!(sets.len(), 2, "{card}");
            let a = compile_class(&sets[0], &m, &evaluated).expect("compile");
            let b = compile_class(&sets[1], &m, &evaluated).expect("compile");
            assert_eq!(a.n_flows(), b.n_flows(), "{card}");
            assert_ne!(
                a.cf_matrix(),
                b.cf_matrix(),
                "{card}: the orders must differ"
            );

            let groups = derive_flavor_groups(sets, &m, &evaluated, &RunCard::default())
                .expect("a conjugate pair is one group");
            assert_eq!(groups.groups().len(), 1, "{card}");
            assert_eq!(groups.subprocess_count(), 2, "{card}");
            let group = &groups.groups()[0];
            let rep = group.evaluator();
            let n = rep.n_flows();
            let [head, member] = group.members() else {
                panic!("{card}: two members");
            };
            assert_eq!(head.flow_permutation, (0..n).collect::<Vec<_>>());
            assert!(member.incoming.iter().all(|&p| p < 0), "{card}");
            let pi = &member.flow_permutation;

            let conjugate = rep.color_flow_tags().conjugated();
            for f in 0..n {
                assert_eq!(
                    connectivity(member.flows.flow(f)),
                    connectivity(conjugate.flow(f)),
                    "{card}: flow {f} of the member is not the conjugate of the representative's"
                );
            }

            let own = compile_class(group.member_diagram_set(1), &m, &evaluated).expect("compile");
            for i in 0..n {
                for j in 0..n {
                    assert_eq!(
                        rep.cf_matrix()[i * n + j],
                        own.cf_matrix()[pi[i] * n + pi[j]]
                    );
                }
            }
            let ra = BoundAmplitude::<f64>::bind(rep, &evaluated);
            let rb = BoundAmplitude::<f64>::bind(&own, &evaluated);
            let (mut sa, mut sb) = (ra.scratch_space(), rb.scratch_space());
            let mut worst = 0.0f64;
            for k in fresh_points(&vec![0.0; n_out]) {
                let (mut ja, mut jb) = (vec![0.0; n], vec![0.0; n]);
                ra.eval_jamp2(&k, &mut sa, &mut ja);
                rb.eval_jamp2(&k, &mut sb, &mut jb);
                let scale = ja.iter().sum::<f64>().max(f64::MIN_POSITIVE);
                for f in 0..n {
                    worst = worst.max((ja[f] - jb[pi[f]]).abs() / scale);
                }
            }
            assert!(
                worst < 1e-12,
                "{card}: JAMP2 under pi differs by {worst:.2e}"
            );
            if let Some(pinned) = pinned {
                assert_eq!(pi[..], pinned[..], "{card}");
            }
        }
    }

    /// A subprocess whose `|M|²` matches a group's but whose flows cannot be paired
    /// with the representative's is a group of its own, not a refusal.
    ///
    /// At the default restriction the b Yukawa is a live parameter, so
    /// `b b > b b QED=2` compiles Higgs exchanges that `d d > d d QED=2` lacks. With
    /// the card setting the b mass and Yukawa to zero, the two `|M|²` agree on every
    /// probe point, and the bases have the same flows, CF matrix and line routing,
    /// but the b flows carry the extra (zero-valued) diagrams, so no fingerprint
    /// pairing exists. The premise is asserted first. Each group is its own
    /// representative under the identity, and the two traces agree at points the
    /// partition was not fitted on.
    ///
    /// What it cannot see: whether such a pair would be better served by pruning
    /// the zero-valued diagrams and grouping it, which is a question about the
    /// card, not the colour bookkeeping.
    #[test]
    fn a_pair_whose_flows_cannot_be_paired_is_grouped_apart() {
        const PAIR: &str = "d d > d d QED=2\nadd process b b > b b QED=2";
        let m = model();
        let card: crate::ufo::slha::ParamCard = "BLOCK MASS\n  5 0.0\nBLOCK YUKAWA\n  5 0.0\n"
            .parse()
            .expect("param card");
        let evaluated =
            EvaluatedModel::from_model_card(m.clone(), &card).expect("a card without Auto widths");
        let mut run_card = RunCard::default();
        run_card.maxjetflavor = 5;

        let sets = enumerate(PAIR, &m);
        assert_eq!(sets.len(), 2);
        let a = compile_class(&sets[0], &m, &evaluated).expect("compile");
        let b = compile_class(&sets[1], &m, &evaluated).expect("compile");
        assert_eq!(a.n_flows(), b.n_flows());
        assert_eq!(a.cf_matrix(), b.cf_matrix());
        assert!(a.n_diagrams() < b.n_diagrams());
        assert!(flow_permutation(&a, &b).is_err());
        let points = probe_momenta(
            [0.0, 0.0],
            &[0.0; 2],
            s_channel_resonance(&m, &evaluated),
            PROBE_SEED,
        );
        let trace = |e: &AmplitudeEvaluator, points: &[Vec<V>]| -> Vec<f64> {
            let bound = BoundAmplitude::<f64>::bind(e, &evaluated);
            let mut scratch = bound.scratch_space();
            points
                .iter()
                .map(|k| bound.eval_m2(k, &mut scratch))
                .collect()
        };
        assert!(worst_rel(&trace(&a, &points), &trace(&b, &points)) < GROUP_REL_TOL);

        let groups = derive_flavor_groups(sets, &m, &evaluated, &run_card)
            .expect("a colour split is not a refusal");
        assert_eq!(groups.groups().len(), 2);
        assert_eq!(groups.subprocess_count(), 2);
        let mut labels = Vec::new();
        for group in groups.groups() {
            let [member] = group.members() else {
                panic!("a colour-split group holds its representative alone");
            };
            let identity: Vec<usize> = (0..group.evaluator().n_flows()).collect();
            assert_eq!(member.flow_permutation, identity);
            labels.push(group.diagram_set().label());
        }
        labels.sort();
        assert_eq!(labels, ["b b > b b", "d d > d d"]);

        let fresh = fresh_points(&[0.0; 2]);
        let [ga, gb] = groups.groups() else {
            unreachable!()
        };
        assert!(
            worst_rel(
                &trace(ga.evaluator(), &fresh),
                &trace(gb.evaluator(), &fresh)
            ) < GROUP_REL_TOL
        );
    }

    /// `|M|²` of every compiled subprocess of `sets` at `points`, evaluated in
    /// scalar precision `F`, after the slot ordering `derive_flavor_groups` gives
    /// them, so a trace here is the one the partition reads.
    fn content_traces<F: crate::helas::repr::Real + num_traits::FromPrimitive>(
        sets: &[DiagramSet],
        m: &UFOModel,
        evaluated: &EvaluatedModel,
        run_card: &RunCard,
        points: &[Vec<V>],
    ) -> Vec<Vec<f64>> {
        let at = |x: f64| F::from_f64(x).expect("an f64 converts");
        content_ordered(sets.to_vec(), m, evaluated, run_card)
            .expect("content order")
            .iter()
            .map(|(set, _)| {
                let evaluator = compile_class(set, m, evaluated).expect("compile");
                let bound = BoundAmplitude::<F>::bind(&evaluator, evaluated);
                let mut scratch = bound.scratch_space();
                points
                    .iter()
                    .map(|k| {
                        let k: Vec<LorentzVector<F>> = k
                            .iter()
                            .map(|p| {
                                LorentzVector::new(at(p.e()), at(p.px()), at(p.py()), at(p.pz()))
                            })
                            .collect();
                        bound
                            .eval_m2(&k, &mut scratch)
                            .to_f64()
                            .expect("an F converts")
                    })
                    .collect()
            })
            .collect()
    }

    /// The probe points `derive_flavor_groups` reads for massless partons and the
    /// final masses of `sets`' first subprocess.
    fn partition_points(
        sets: &[DiagramSet],
        m: &UFOModel,
        evaluated: &EvaluatedModel,
    ) -> Vec<Vec<V>> {
        let evaluator = compile_class(&sets[0], m, evaluated).expect("compile");
        let legs = process_external_legs(&evaluator, m, evaluated);
        let final_masses: Vec<f64> = legs[2..].iter().map(|l| l.mass).collect();
        probe_momenta(
            [legs[0].mass, legs[1].mass],
            &final_masses,
            s_channel_resonance(m, evaluated),
            PROBE_SEED,
        )
    }

    /// Two subprocesses whose traces differ by rounding share one group.
    ///
    /// `d c~ > w- z s d~` and `s u~ > w- z d s~` under the five-flavour CKM
    /// restriction are one matrix element computed through differently signed
    /// couplings, and the gauge cancellations of W Z scattering amplify the
    /// rounding of that arithmetic to around `1e-10`. The premise is asserted
    /// first: the separation is below [`GROUP_REL_TOL`], and in `f32` it grows by
    /// more than a factor `1e6`, which a coupling difference would not. The CMS
    /// survey's `VBS_WPMZTo4Q` card was refused on a pair separated by this same
    /// rounding, `1.5e-10`. Its size is last-ulp arithmetic and differs between
    /// machines (`1.48e-10` on one, `3.9e-11` on CI), so the test does not pin it
    /// above the old bound; the headroom assertion checks the margin instead.
    ///
    /// What it cannot see: a physical difference smaller than the rounding, which
    /// the group then sums under one member's `|M|²`, an error below
    /// [`GROUP_REL_TOL`] on that member at the probe points.
    #[test]
    fn a_pair_separated_by_rounding_shares_one_group() {
        const PAIR: &str = "d c~ > w- z s d~ QCD=0\nadd process s u~ > w- z d s~ QCD=0";
        let m = sm_model(SMRestrict::CkmNoBMass);
        let evaluated = EvaluatedModel::from_model(m.clone());
        let mut run_card = RunCard::default();
        run_card.maxjetflavor = 5;
        let sets = enumerate(PAIR, &m);
        assert_eq!(sets.len(), 2);
        let points = partition_points(&sets, &m, &evaluated);
        let [a, b] = &content_traces::<f64>(&sets, &m, &evaluated, &run_card, &points)[..] else {
            unreachable!()
        };
        let [a32, b32] = &content_traces::<f32>(&sets, &m, &evaluated, &run_card, &points)[..]
        else {
            unreachable!()
        };
        let (rel, rel32) = (worst_rel(a, b), worst_rel(a32, b32));
        eprintln!("f64 separation {rel:.3e}, f32 separation {rel32:.3e}");
        assert!(
            rel < GROUP_REL_TOL / 4.0,
            "{rel:.3e} leaves under 4x headroom"
        );
        assert!(rel32 > 1e6 * rel, "{rel32:.3e} against {rel:.3e}");

        let groups = derive_flavor_groups(sets, &m, &evaluated, &run_card).expect("flavour groups");
        let [group] = groups.groups() else {
            panic!("{} groups", groups.groups().len());
        };
        assert_eq!(group.members().len(), 2);
    }

    /// `(E, pₓ, p_y, p_z) ↦ (E, −pₓ, p_y, p_z)`: parity followed by the rotation by
    /// π about the x axis, so the beams stay on the z axis.
    fn mirror_x(points: &[Vec<V>]) -> Vec<Vec<V>> {
        points
            .iter()
            .map(|k| {
                k.iter()
                    .map(|p| V::new(p.e(), -p.px(), p.py(), p.pz()))
                    .collect()
            })
            .collect()
    }

    /// A charge-conjugate pair whose `|M|²` differ through the W width is two
    /// groups, not a refusal.
    ///
    /// Under the five-flavour CKM restriction `u b~ > a u b~` and `u~ b > a u~ b`
    /// separate by `9.1e-7` at the probe points; the CMS survey's γ + 2 jets EWK
    /// cards were refused on it. The split is not CP violation. Under CP the
    /// conjugate's `|M|²` at `p` is the subprocess's at the reflected `M p`
    /// ([`mirror_x`]), and that agreement holds to rounding on every card here,
    /// the CKM phase included. The two differ at the same `p` by twice the part
    /// of `|M|²` odd under the reflection, a Levi-Civita contraction of the
    /// momenta that needs an absorptive phase, here the W width:
    ///
    /// | card | at `p` | conjugate at `M p` |
    /// |---|---|---|
    /// | the restriction's | split, `9.1e-7` | rounding |
    /// | CKM phase `η = 0` | split, `1.2e-7` | rounding |
    /// | `η = 0`, `ρ` raised to keep `\|V_ub\|` | split, as the restriction's | rounding |
    /// | W width `0` | rounding: one group | rounding |
    ///
    /// The phase moves the split only through `|V_ub|`, which the W exchange
    /// carries; the W width alone removes it.
    ///
    /// What it cannot see: a reflection-odd part whose absorptive phase comes
    /// from another width than the W's, which no card here switches off.
    #[test]
    fn a_conjugate_pair_split_by_the_w_width_is_two_groups() {
        const PAIR: &str = "u b~ > a u b~ QCD=0\nadd process u~ b > a u~ b QCD=0";
        let m = sm_model(SMRestrict::CkmNoBMass);
        let mut run_card = RunCard::default();
        run_card.maxjetflavor = 5;
        let rounding = 1e-12;
        // `ρ² + η²` of the restriction's `ρ = 0.132`, `η = 0.341`.
        let rho_at_eta_zero = (0.132f64.powi(2) + 0.341f64.powi(2)).sqrt();
        let cards = [
            String::new(),
            "BLOCK WOLFENSTEIN\n  4 0.0\n".to_string(),
            format!("BLOCK WOLFENSTEIN\n  3 {rho_at_eta_zero}\n  4 0.0\n"),
            "DECAY 24 0.0\n".to_string(),
        ];
        let mut split = Vec::new();
        for card in &cards {
            let evaluated = if card.is_empty() {
                EvaluatedModel::from_model(m.clone())
            } else {
                let card: crate::ufo::slha::ParamCard = card.parse().expect("param card");
                EvaluatedModel::from_model_card(m.clone(), &card).expect("evaluated card")
            };
            let sets = enumerate(PAIR, &m);
            assert_eq!(sets.len(), 2);
            let points = partition_points(&sets, &m, &evaluated);
            let at = content_traces::<f64>(&sets, &m, &evaluated, &run_card, &points);
            let reflected =
                content_traces::<f64>(&sets, &m, &evaluated, &run_card, &mirror_x(&points));
            let at_p = worst_rel(&at[0], &at[1]);
            let at_mp = worst_rel(&at[0], &reflected[1]);
            eprintln!("{card:?}: at p {at_p:.3e}, conjugate at M p {at_mp:.3e}");
            assert!(at_mp < rounding, "{card:?}: CP fails by {at_mp:.3e}");

            let groups =
                derive_flavor_groups(sets, &m, &evaluated, &run_card).expect("flavour groups");
            assert_eq!(groups.subprocess_count(), 2);
            let expected = if at_p < GROUP_REL_TOL { 1 } else { 2 };
            assert_eq!(groups.groups().len(), expected, "{card:?}");
            split.push(at_p);
        }
        let [restriction, eta_zero, vub_kept, no_width] = split[..] else {
            unreachable!()
        };
        assert!(restriction > 100.0 * GROUP_REL_TOL, "{restriction:.3e}");
        assert!(eta_zero > 100.0 * GROUP_REL_TOL && eta_zero < 0.5 * restriction);
        assert!(
            (vub_kept / restriction - 1.0).abs() < 1e-2,
            "{vub_kept:.3e}"
        );
        assert!(no_width < rounding, "{no_width:.3e}");
    }

    /// The parallel channel integration reproduces the sequential one it replaced,
    /// on a process whose configuration draw carries weight.
    ///
    /// `p p > l+ l- j` under a clustering renormalisation scale is the case the
    /// fixed-beam sequential reference cannot cover: the drawn configuration picks
    /// the merge sequence the scale is read from, so the trailing uniform moves
    /// `|M|²` — checked here rather than assumed, since a `2 → 2` draws the same
    /// uniform and changes nothing. Both substreams are therefore live, and the
    /// reference consumes each point by point exactly as a serial integrator
    /// would, written out rather than shared with the implementation so the two
    /// cannot drift together.
    /// A hadronic point's value is split over every flavour group's
    /// configurations by the group's own `AMP2` fractions, and an integration's
    /// shares add up to its cross section; every member of every group is found
    /// among the enumerated sets.
    ///
    /// On `p p > l+ l- j` at a clustered scale (each group draws its own
    /// configuration), every configuration is `O(αs α²)`, so a group's fractions
    /// read at the bound coupling are the ones its term was split by at the
    /// event's. Pointwise the shares sum to the value and stand in each group in
    /// the ratios of that group's `AMP2` at the point; over the integration they
    /// sum to every channel's term and to σ, and no weight goes unattributed.
    #[test]
    fn hadronic_shares_follow_each_groups_amp2_and_sum_to_sigma() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 False = fixed_ren_scale\n  False = fixed_fac_scale1\n\
             \x20 False = fixed_fac_scale2\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n",
        )
        .expect("dynamical run card");
        let sets = enumerate(LLJ, &m);
        let groups =
            derive_flavor_groups(sets.clone(), &m, &evaluated, &card).expect("flavour groups");
        for g in groups.groups() {
            let origins = g
                .member_origins(&sets, &m)
                .expect("every member is enumerated");
            assert_eq!(origins.len(), g.members().len());
            for (o, member) in origins.iter().zip(0..) {
                assert_eq!(
                    sets[o.set]
                        .with_final_order(&o.final_order, &m)
                        .map(|r| r.label()),
                    Some(g.member_diagram_set(member).label())
                );
            }
        }
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        integ
            .use_run_card_scales(&m, &evaluated, &card, Some(&info))
            .expect("the dynamical prescription compiles");
        let n = integ.share_count();
        let n_groups = groups.groups().len();
        assert_eq!(
            n,
            groups
                .groups()
                .iter()
                .map(|g| g.evaluator().n_configs() + 1)
                .sum::<usize>()
        );

        let ndim = integ.point_ndim();
        let mut s = SubStream::from_stream(0x5EED_5D, 4);
        let mut checked = 0;
        for i in 0..600 {
            let u = s.uniforms::<f64>(ndim);
            let channel = i % integ.channel_count();
            let mut shares = vec![0.0; n];
            let value = integ.value_in_channel_shared(channel, &u, &mut shares);
            assert_eq!(
                value.to_bits(),
                integ.value_in_channel(channel, &u).to_bits()
            );
            if value == 0.0 {
                continue;
            }
            let summed: f64 = shares.iter().sum();
            assert!(
                (summed - value).abs() <= 1e-12 * value.abs(),
                "{summed} of {value}"
            );
            let cm = integ.scratch().cm_buf.borrow().clone();
            for (gi, g) in groups.groups().iter().enumerate() {
                let at = integ.share_offset(gi);
                let k = g.evaluator().n_configs();
                let part = &shares[at..at + k];
                assert_eq!(shares[at + k], 0.0, "group {gi} left weight unattributed");
                let group_total: f64 = part.iter().sum();
                if group_total == 0.0 {
                    continue;
                }
                let bound = BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated);
                let mut scratch = bound.scratch_space();
                let mut amp2 = vec![0.0; k];
                bound.eval_amp2(&cm, &mut scratch, &mut amp2);
                let amp2_total: f64 = amp2.iter().sum();
                for c in 0..k {
                    let want = group_total * amp2[c] / amp2_total;
                    assert!(
                        (part[c] - want).abs() <= 1e-11 * group_total,
                        "group {gi} configuration {c}: {} against {want}",
                        part[c]
                    );
                }
            }
            checked += 1;
        }
        assert!(checked > 20, "{checked} points carried weight");

        let (_, total, report) = integ.adapt_grids_budget(
            Budget::Fixed {
                neval: 3000,
                niter: 3,
            },
            BlockAllocation::ByAlpha,
            0x5EED_5E,
            &StopSignal::default(),
        );
        assert_eq!(report.shares.len(), n);
        let summed: Vec<f64> = report.shares.iter().map(|r| r.integral).collect();
        let sum: f64 = summed.iter().sum();
        assert!((sum - total.integral).abs() <= 1e-12 * total.integral);
        for gi in 0..n_groups {
            let at = integ.share_offset(gi);
            let k = groups.groups()[gi].evaluator().n_configs();
            assert!(
                summed[at..at + k].iter().sum::<f64>() > 0.0,
                "group {gi} carries nothing"
            );
            assert_eq!(summed[at + k], 0.0);
        }
    }

    #[test]
    fn the_parallel_integration_reproduces_a_sequential_one() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 False = fixed_ren_scale\n  False = fixed_fac_scale1\n\
             \x20 False = fixed_fac_scale2\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n",
        )
        .expect("dynamical run card");
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        integ
            .use_run_card_scales(&m, &evaluated, &card, Some(&info))
            .expect("the dynamical prescription compiles");

        // The configuration and group draws have to reach the value, or the
        // substream they run on could be addressed any way at all and this test
        // would still pass.
        assert_eq!(
            integ.scale_draw_ndim(),
            2,
            "no configuration and group draw installed"
        );
        let ndim = integ.point_ndim();
        for (draw, k) in [("configuration", ndim - 2), ("group", ndim - 1)] {
            let mut probes = 0;
            let mut moved = 0;
            let mut s = SubStream::from_stream(0x5EED_D1, 4);
            for _ in 0..400 {
                let mut u = s.uniforms::<f64>(ndim);
                u[k] = 0.02;
                let a = integ.value_in_channel(0, &u);
                if a == 0.0 {
                    continue;
                }
                probes += 1;
                u[k] = 0.98;
                moved += usize::from(a.to_bits() != integ.value_in_channel(0, &u).to_bits());
            }
            assert!(
                probes > 0,
                "every probe was cut away, so nothing was compared"
            );
            assert!(
                moved > 0,
                "{probes} probes carried weight and the {draw} draw moved none of them"
            );
        }

        let (seed, neval, niter) = (0x5EED_D2, 2_000, 3);
        let (got, _) = integ.adapt_grids(neval, niter, seed);

        let grid_ndim = integ.channel_grid_ndim();
        let point_ndim = integ.point_ndim();
        let alphas = integ.channel_alphas();
        for (j, &alpha) in alphas.iter().enumerate() {
            let share = if alphas.len() == 1 {
                neval
            } else {
                channel_share(alpha, neval)
            };
            let mut grid = VegasGrid::new(grid_ndim, VEGAS_NBINS, VEGAS_ALPHA_MAPPED);
            let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(CHANNEL_STREAM_BASE + j as u64);
            rng.set_word_pos(0);
            let mut scale_draw = SubStream::from_stream(seed, SCALE_DRAW_STREAM_BASE + j as u64);
            let mut point = vec![0.0; point_ndim];
            let (want_integral, n_j) = sequential_channel_reference(
                &mut grid,
                |u| {
                    point[..grid_ndim].copy_from_slice(u);
                    scale_draw.fill_uniforms(&mut point[grid_ndim..]);
                    integ.value_in_channel(j, &point)
                },
                share,
                niter,
                integ.min_refine_accepted(),
                &mut rng,
            );
            assert_eq!(
                got[j].result.integral.to_bits(),
                want_integral.to_bits(),
                "channel {j} term"
            );
            assert_eq!(got[j].neval, n_j, "channel {j} budget");
            for (dim, (a, b)) in got[j].grid.xi().iter().zip(grid.xi()).enumerate() {
                assert_eq!(a, b, "channel {j} grid edges of dim {dim}");
            }
        }
    }

    /// A subprocess vanishes at the card only if *every* diagram passes through a
    /// vertex whose couplings are all zero. Under the CKM restriction at
    /// `λ = 0`, `u u~ > w+ w-` keeps its `d`-exchange and `s`-channel diagrams
    /// while its `s`- and `b`-exchange diagrams vanish: it is not flagged, so
    /// neither is any group it is in. `u s~ > w+ g`, every diagram through
    /// `V_us`, is.
    #[test]
    fn a_subprocess_with_one_live_diagram_does_not_vanish() {
        let m = sm_model(SMRestrict::Ckm);
        let param: crate::ufo::slha::ParamCard =
            "Block Wolfenstein\n 1 0.0\n".parse().expect("param card");
        let evaluated = EvaluatedModel::from_model_card(m.clone(), &param).expect("the card binds");
        let one = |process: &str| {
            let sets = enumerate(process, &m);
            assert_eq!(sets.len(), 1, "{process}");
            sets.into_iter().next().expect("one subprocess")
        };
        let per_diagram = |set: &DiagramSet| -> (usize, usize) {
            let dead = set
                .diagrams
                .iter()
                .filter(|d| {
                    let mut single = set.clone();
                    single.diagrams = vec![(*d).clone()];
                    vanishes_at_card(&single, &m, &evaluated)
                })
                .count();
            (dead, set.diagrams.len())
        };

        let ww = one("u u~ > w+ w-");
        let (dead, all) = per_diagram(&ww);
        assert!(dead > 0 && dead < all, "{dead} of {all} diagrams vanish");
        assert!(!vanishes_at_card(&ww, &m, &evaluated));

        let wg = one("u s~ > w+ g");
        let (dead, all) = per_diagram(&wg);
        assert_eq!(dead, all);
        assert!(vanishes_at_card(&wg, &m, &evaluated));

        // At the restriction's own λ nothing vanishes.
        let live = EvaluatedModel::from_model(m.clone());
        assert!(!vanishes_at_card(&wg, &m, &live));
    }

    /// `p p > w+ j` under the CKM restriction at `λ = 0` (`lamWS`), matched: every
    /// subprocess through `V_us` or `V_cd` has a matrix element that vanishes
    /// identically at the card, so `g u > w+ s` and `u s~ > w+ g` agree at every
    /// probe point and share a group although their diagrams differ. The
    /// representative's clustering can merge `w+` with the outgoing quark into an
    /// `s`-channel `u`; the member `u s~ > w+ g` read onto it puts its gluon there,
    /// a `u → W⁺ g` vertex `ipartupdate` does not name. MadEvent clusters each
    /// subprocess on its own diagrams and never builds that vertex. The group
    /// carries no weight, so its terms are neither scaled nor reweighted, and no
    /// point may fail on it; the other groups are matched as usual.
    #[test]
    fn a_group_joined_on_a_vanishing_matrix_element_is_not_clustered() {
        let m = sm_model(SMRestrict::Ckm);
        let param: crate::ufo::slha::ParamCard =
            "Block Wolfenstein\n 1 0.0\n".parse().expect("param card");
        let evaluated = EvaluatedModel::from_model_card(m.clone(), &param).expect("the card binds");
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  5.0 = etaj\n  4 = maxjetflavor\n\
             \x20 1 = ickkw\n  20.0 = xqcut\n",
        )
        .expect("matched run card");
        let groups = derive_flavor_groups(enumerate("p p > w+ j", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let has = |g: &FlavorGroup, incoming: [i32; 2], outgoing: [i32; 2]| {
            g.members().iter().any(|s| {
                let mut a = s.incoming;
                let mut b = incoming;
                a.sort_unstable();
                b.sort_unstable();
                a == b && s.outgoing == outgoing
            })
        };
        let vanishing = groups
            .groups()
            .iter()
            .position(|g| has(g, [21, 2], [24, 3]) && has(g, [2, -3], [24, 21]))
            .expect("g u > w+ s and u s~ > w+ g share a group");
        assert!(groups.groups()[vanishing].vanishes());
        assert!(groups
            .groups()
            .iter()
            .enumerate()
            .all(|(gi, g)| g.vanishes() == (gi == vanishing)));

        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let amps = bind_all(&groups, &evaluated);
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        integ
            .use_run_card_scales(&m, &evaluated, &card, Some(&info))
            .expect("the matched prescription compiles");
        let mut stream = SubStream::from_stream(0x5EED_57, 3);
        let (mut events, mut matched, mut clustered) = (0usize, 0usize, 0usize);
        for trial in 0..20_000 {
            if events == 200 {
                break;
            }
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let channel = trial % integ.channel_count();
            let Some(event) = integ.event_in_channel(channel, &u) else {
                continue;
            };
            events += 1;
            clustered += usize::from(event.group_scales[vanishing] != [None, None]);
            clustered += usize::from(event.group_rewgt[vanishing] != [None, None]);
            matched += event
                .group_rewgt
                .iter()
                .flatten()
                .filter(|f| f.is_some())
                .count();
        }
        assert_eq!(integ.fault(), None);
        assert_eq!(events, 200, "too few points inside the cuts");
        assert_eq!(clustered, 0, "the vanishing group was clustered");
        assert!(matched > 0, "no other group was reweighted");

        // Clustered anyway, the group reaches the vertex: the refusal is kept as
        // the integrand's fault and the group's factors are zero, not a panic.
        let g = &groups.groups()[vanishing];
        let mut refused = 0usize;
        for trial in 0..20_000 {
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let channel = trial % integ.channel_count();
            let Some(event) = integ.event_in_channel(channel, &u) else {
                continue;
            };
            let sc = integ.scratch();
            let fallback = SampledChannel {
                group: vanishing,
                channel: 0,
            };
            let drawn = integ.scale_channel(sc, &event.cm, fallback, u[integ.channel_grid_ndim()]);
            let Some((_, Some(history), _)) = integ.term_at(sc, &event.cm, drawn) else {
                continue;
            };
            let factors = integ.member_rewgts(vanishing, g, &history, event.x);
            if integ.fault().is_some() {
                assert!(factors.iter().all(|&f| f == 0.0));
                refused += 1;
                break;
            }
        }
        assert_eq!(refused, 1, "no point reached the unnamed vertex");
        match integ.fault() {
            Some(SampledPointFault::Rewgt { member, error }) => {
                assert_eq!(member, "PDG 2 -3 > 24 21");
                assert!(matches!(error, RewgtError::UnnamedColourStructure { .. }));
            }
            other => panic!("expected the member's refusal, got {other:?}"),
        }
    }

    /// The clustering path draws one flavour group per point, `g` with
    /// probability `q_g`, and returns its term over `q_g`. Enumerating that draw
    /// at a fixed point — the group uniform set inside each group's interval in
    /// turn — gives `Σ_g q_g · (f_g / q_g)`, which has to be the sum over every
    /// group's term that the draw replaces
    /// ([`per_group_sum_reference`](ProtonIntegrand::per_group_sum_reference)),
    /// to rounding. Each drawn group's scales, matched reweighting factors,
    /// matched record and clustering have to be that sum's for the group, bit
    /// for bit, and the other groups have to carry none. What the prior
    /// changes is `q`, never the expectation.
    ///
    /// What it cannot see: the variance of the draw, which the cost × variance
    /// ladder measures, and anything about the events `generate` writes.
    #[test]
    fn the_group_draw_enumerates_to_the_sum_over_groups() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n\
             \x20 1 = ickkw\n  20.0 = xqcut\n",
        )
        .expect("matched run card");
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        assert!(groups.groups().len() > 2, "too few groups to draw among");
        let amps = bind_all(&groups, &evaluated);
        for prior in ["calibrated shared-scale prior"] {
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                .expect("the matched prescription compiles");
            let grid = integ.channel_grid_ndim();
            assert_eq!(integ.point_ndim(), grid + 2);
            let mut stream = SubStream::from_stream(0x0DE5_1C, 3);
            let (mut points, mut multi) = (0usize, 0usize);
            for trial in 0..40_000 {
                if points == 12 {
                    break;
                }
                let mut u = stream.uniforms::<f64>(integ.point_ndim());
                let channel = trial % integ.channel_count();
                integ.sum_every_group.store(true, Ordering::Relaxed);
                integ.scratch().building_event.set(true);
                let reference = integ.value_in_channel(channel, &u);
                integ.scratch().building_event.set(false);
                integ.sum_every_group.store(false, Ordering::Relaxed);
                if reference == 0.0 {
                    continue;
                }
                let sc = integ.scratch();
                let want = (
                    sc.group_scales.borrow().clone(),
                    sc.group_rewgt.borrow().clone(),
                    sc.group_records.borrow().clone(),
                    sc.group_histories.borrow().clone(),
                );
                // The draw's probabilities at this point, which no uniform of the
                // group draw moves.
                integ.value_in_channel(channel, &u);
                let q = integ.scratch().group_proposal.borrow().clone();
                assert_eq!(q.len(), groups.groups().len());
                assert!(
                    (q.iter().sum::<f64>() - 1.0).abs() < 1e-12,
                    "{prior:?}: {q:?}"
                );
                let mut enumerated = 0.0;
                let mut below = 0.0;
                let mut drawn = 0usize;
                for (gi, &qg) in q.iter().enumerate() {
                    if qg == 0.0 {
                        // A group the draw never picks has to carry no term.
                        assert!(
                            want.0[gi] == [None, None],
                            "{prior:?}: group {gi} has a term and q = 0"
                        );
                        continue;
                    }
                    u[grid + 1] = below + 0.5 * qg;
                    below += qg;
                    // A value alone keeps no record or history; an event's
                    // evaluation keeps them, at the same value.
                    let plain = integ.value_in_channel(channel, &u);
                    assert!(
                        integ.scratch().group_records.borrow()[gi] == [None, None]
                            && integ.scratch().group_histories.borrow()[gi] == [None, None],
                        "{prior:?}: a value kept group {gi}'s record"
                    );
                    integ.scratch().building_event.set(true);
                    let value = integ.value_in_channel(channel, &u);
                    integ.scratch().building_event.set(false);
                    assert_eq!(plain.to_bits(), value.to_bits(), "{prior:?}: group {gi}");
                    enumerated += qg * value;
                    drawn += usize::from(value != 0.0);
                    let sc = integ.scratch();
                    for gj in 0..q.len() {
                        if gj == gi {
                            assert_eq!(
                                sc.group_scales.borrow()[gj],
                                want.0[gj],
                                "{prior:?} scales {gj}"
                            );
                            assert_eq!(
                                sc.group_rewgt.borrow()[gj],
                                want.1[gj],
                                "{prior:?} rewgt {gj}"
                            );
                            assert_eq!(
                                sc.group_records.borrow()[gj],
                                want.2[gj],
                                "{prior:?} record {gj}"
                            );
                            assert_eq!(
                                sc.group_histories.borrow()[gj],
                                want.3[gj],
                                "{prior:?} history {gj}"
                            );
                        } else {
                            assert!(sc.group_scales.borrow()[gj] == [None, None]);
                            assert!(sc.group_rewgt.borrow()[gj] == [None, None]);
                        }
                    }
                }
                assert!(
                    (enumerated / reference - 1.0).abs() < 1e-12,
                    "{prior:?}, channel {channel}: Σ q·f/q = {enumerated:e} against the sum {reference:e}"
                );
                points += 1;
                multi += usize::from(drawn > 1);
            }
            assert_eq!(points, 12, "{prior:?}: too few points with weight");
            assert!(
                multi > 0,
                "{prior:?}: no point had more than one group with a term"
            );
        }
    }

    /// The calibration summary counts a group as calibrated only where its
    /// factor is used, every other group as drawn by the defensive share, and
    /// separately those whose term was zero at every calibration point, which
    /// a factor with a few nonzero terms or a zero ratio is not.
    #[test]
    fn the_calibration_summary_counts_the_defensive_only_groups() {
        let used = CalibrationFactor::of(&[(1.0, 2.0); GROUP_CALIBRATION_MIN_TERMS]);
        assert!(used.trusted());
        let thin = CalibrationFactor::of(&[(1.0, 2.0); GROUP_CALIBRATION_MIN_TERMS - 1]);
        assert!(!thin.trusted() && thin.nonzero > 0);
        let zero = CalibrationFactor::of(&[(0.0, 2.0); 40]);
        assert_eq!(zero.nonzero, 0);
        let no_prior = CalibrationFactor::of(&[(1.0, 0.0); 40]);
        assert!(!no_prior.trusted() && no_prior.nonzero == 40);
        assert_eq!(
            CalibrationSummary::of(&[used, thin, zero, used, no_prior, zero]),
            CalibrationSummary {
                groups: 6,
                trusted: 2,
                defensive_only: 4,
                never_nonzero: 2,
            }
        );
        assert_eq!(
            CalibrationSummary::of(&[]),
            CalibrationSummary {
                groups: 0,
                trusted: 0,
                defensive_only: 0,
                never_nonzero: 0,
            }
        );
    }

    /// The group draw's calibration factors are a function of the integrand's
    /// own inputs: two builds, one inside a one-thread pool and one inside a
    /// four-thread pool, form them bit for bit alike, so `integrate` at any
    /// `-j` and `generate` draw with the same probabilities. More than one
    /// group has to have a trusted factor, or the calibration measured nothing.
    #[test]
    fn the_group_draw_calibration_is_the_same_at_any_thread_count() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = matched_llj_card();
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let groups =
            derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
        let amps = bind_all(&groups, &evaluated);
        let calibrate = |threads: usize| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("pool")
                .install(|| {
                    let mut integ =
                        ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                            .expect("integrand");
                    integ
                        .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                        .expect("the matched prescription compiles");
                    integ.group_calibration.clone()
                })
        };
        let (one, four) = (calibrate(1), calibrate(4));
        assert_eq!(one.len(), groups.groups().len());
        let bits = |c: &[f64]| c.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&one), bits(&four), "{one:?} against {four:?}");
        assert!(one.iter().filter(|&&c| c > 0.0).count() > 1, "{one:?}");
    }

    /// The group draw's probabilities are the calibrated prior with the
    /// defensive share spread over the accepted groups, exactly: at points with
    /// weight, `q_g = (1 − d) c_g p_g / Σ c p + d / n_accepted` for every
    /// accepted group and zero for the rest, read off the same scratch.
    #[test]
    fn the_group_draw_is_the_calibrated_prior_with_its_defensive_share() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = matched_llj_card();
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let groups =
            derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
        let amps = bind_all(&groups, &evaluated);
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        integ
            .use_run_card_scales(&m, &evaluated, &card, Some(&info))
            .expect("the matched prescription compiles");
        let c = integ.group_calibration.clone();
        assert!(!c.is_empty());
        let mut stream = SubStream::from_stream(0x0DE5_1D, 5);
        let mut checked = 0;
        for trial in 0..20_000 {
            if checked == 20 {
                break;
            }
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let channel = trial % integ.channel_count();
            if integ.value_in_channel(channel, &u) == 0.0 {
                continue;
            }
            let (grid_u, _) = integ.split_point(&u);
            let mpt = integ.map_point(grid_u);
            let sc = integ.scratch();
            let cm = sc.cm_buf.borrow().clone();
            let mut prior = Vec::new();
            let accepted = integ.group_prior(sc, &mpt, &cm, &mut prior);
            let q = sc.group_proposal.borrow().clone();
            let total: f64 = prior.iter().zip(&c).map(|(p, c)| p * c).sum();
            for gi in 0..q.len() {
                let open = !groups.groups()[gi].vanishes() && integ.group_passes(sc, gi);
                let want = if open {
                    (1.0 - DEFENSIVE_GROUP_SHARE) * c[gi] * prior[gi] / total
                        + DEFENSIVE_GROUP_SHARE / accepted as f64
                } else {
                    0.0
                };
                assert!(
                    (q[gi] - want).abs() <= 1e-14 * want.max(1e-300),
                    "group {gi}: q {} against {want}",
                    q[gi]
                );
            }
            checked += 1;
        }
        assert_eq!(checked, 20, "too few points with weight");
    }

    /// Which groups take the drawn term from one evaluation, and that the power
    /// they rescale by is right.
    ///
    /// On the matched `p p → ℓℓj` card every group's diagrams carry QCD order
    /// one, so every group takes one pass with `n = 1`. On `p p → e⁺e⁻uū` at
    /// `QED ≤ 4` the quark-initiated groups add electroweak diagrams (order 0)
    /// to the QCD ones (order 2) and keep two passes, while the gluon-initiated
    /// ones (order 2 only) take one. For every single-pass group, at points
    /// that pass the cuts, `|M|²` at the bound coupling times `(αs₁/αs₀)ⁿ` has
    /// to be the matrix element evaluated at `αs₁`, to rounding.
    #[test]
    fn single_pass_groups_rescale_their_matrix_element_by_their_qcd_power() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = matched_llj_card();
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        for (process, mixed) in [(LLJ, false), ("p p > e+ e- u u~ QCD=2 QED=4", true)] {
            let groups = derive_flavor_groups(enumerate(process, &m), &m, &evaluated, &card)
                .expect("groups");
            let amps = bind_all(&groups, &evaluated);
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                .expect("the matched prescription compiles");
            let powers = integ.group_alpha_s_power.clone();
            assert_eq!(powers.len(), groups.groups().len());
            if mixed {
                assert!(powers.iter().any(Option::is_none), "{process}: {powers:?}");
                assert!(powers.contains(&Some(2)), "{process}: {powers:?}");
                for (g, power) in groups.groups().iter().zip(&powers) {
                    let gluons = g.diagram_set().label().matches(" g").count()
                        + usize::from(g.diagram_set().label().starts_with("g "));
                    assert_eq!(
                        power.is_some(),
                        gluons > 0,
                        "{}: {power:?}",
                        g.diagram_set().label()
                    );
                }
            } else {
                assert!(
                    powers.iter().all(|p| *p == Some(1)),
                    "{process}: {powers:?}"
                );
            }
            let bound = integ.amp2_alpha_s.expect("a running coupling");
            let moved = 1.37 * bound;
            let mut stream = SubStream::from_stream(0x0DE5_1E, 7);
            let mut checked = 0;
            for trial in 0..40_000 {
                if checked == 10 {
                    break;
                }
                let u = stream.uniforms::<f64>(integ.point_ndim());
                if integ.value_in_channel(trial % integ.channel_count(), &u) == 0.0 {
                    continue;
                }
                let sc = integ.scratch();
                let cm = sc.cm_buf.borrow().clone();
                for (gi, power) in powers.iter().enumerate() {
                    let Some(n) = *power else { continue };
                    let sub = &sc.subs[gi];
                    sub.set_alpha_s(bound);
                    let at_bound = sub.eval_m2(&cm);
                    sub.set_alpha_s(moved);
                    let direct = sub.eval_m2(&cm);
                    let rescaled = at_bound * (moved / bound).powi(n);
                    assert!(
                        (rescaled - direct).abs() <= 1e-12 * direct.abs(),
                        "{process} group {gi}: {rescaled:e} against {direct:e}"
                    );
                }
                checked += 1;
            }
            assert_eq!(checked, 10, "{process}: too few points with weight");
        }
    }

    /// Under matching every term of a point carries each member's own `rewgt`,
    /// computed from the clustering of the sampled point with the
    /// representative's partons at their sampled fractions `[x₁, x₂]`, in both
    /// orderings: the exchanged event is the sampled one rotated, and each parton
    /// keeps its fraction. Without matching no term carries one.
    #[test]
    fn matched_terms_carry_each_member_s_own_reweighting() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let base = "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n";
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        for ickkw in [0, 1] {
            let card = RunCard::parse(&format!("{base}  {ickkw} = ickkw\n  20.0 = xqcut\n"))
                .expect("matched run card");
            let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
                .expect("flavour groups");
            let amps = bind_all(&groups, &evaluated);
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                .expect("the matched prescription compiles");
            let settings = integ.scales.rewgt_settings();
            assert_eq!(settings.is_some(), ickkw == 1);
            let mut stream = SubStream::from_stream(0x5EED_4D, 11);
            let (mut events, mut nontrivial, mut recomputed) = (0usize, 0usize, 0usize);
            let mut order_sensitive = 0usize;
            for trial in 0..40_000 {
                if events == 8 {
                    break;
                }
                let u = stream.uniforms::<f64>(integ.point_ndim());
                let channel = trial % integ.channel_count();
                let Some(event) = integ.event_in_channel(channel, &u) else {
                    continue;
                };
                events += 1;
                assert_eq!(event.group_rewgt.len(), groups.groups().len());
                let v = u[integ.channel_grid_ndim()];
                for (gi, g) in groups.groups().iter().enumerate() {
                    for (slot, ordering) in [BeamOrdering::Direct, BeamOrdering::Exchanged]
                        .into_iter()
                        .enumerate()
                    {
                        let factors = &event.group_rewgt[gi][slot];
                        if ickkw == 0 || event.group_scales[gi][slot].is_none() {
                            assert!(factors.is_none());
                            continue;
                        }
                        let factors = factors.as_ref().expect("a matched term is reweighted");
                        assert_eq!(factors.len(), g.members().len());
                        // The clustering the term was scaled in, drawn and
                        // clustered again from the event's own momenta.
                        let sc = integ.scratch();
                        // Both orderings cluster the sampled point, with the
                        // representative's partons at their sampled fractions.
                        let (argument, fallback, x) = (
                            event.cm.clone(),
                            SampledChannel {
                                group: gi,
                                channel: integ.channel_members()[channel]
                                    .iter()
                                    .find(|id| id.group == gi)
                                    .map_or(0, |id| id.channel),
                            },
                            event.x,
                        );
                        let drawn = integ.scale_channel(sc, &argument, fallback, v);
                        let (_, history, _) = integ.term_at(sc, &argument, drawn).expect("scaled");
                        let history = history.expect("matched");
                        let colors = integ.scales.channels().expect("channels")[gi].colors();
                        let source = integ.scales.alpha_s().expect("running coupling");
                        for (i, (&factor, member)) in factors.iter().zip(g.members()).enumerate() {
                            assert!(factor.is_finite() && factor >= 0.0);
                            if ordering == BeamOrdering::Exchanged && !g.member_slots[i].mirrored {
                                assert_eq!(factor, 1.0);
                                continue;
                            }
                            let flavours: Vec<i64> = member
                                .incoming
                                .iter()
                                .chain(&member.outgoing)
                                .map(|&c| i64::from(c))
                                .collect();
                            let want = rewgt(
                                &history,
                                colors,
                                settings.as_ref().expect("matched"),
                                &flavours,
                                x,
                                |q| source.eval(q),
                                |pdg, x, q2| pdf.xfx_q2(pdg as i32, x, q2),
                            )
                            .expect("reweights");
                            assert_eq!(factor.to_bits(), want.weight.to_bits());
                            recomputed += 1;
                            // The momentum fractions in the other order give a
                            // different factor, so the match above pins the order.
                            let swapped = rewgt(
                                &history,
                                colors,
                                settings.as_ref().expect("matched"),
                                &flavours,
                                [x[1], x[0]],
                                |q| source.eval(q),
                                |pdg, x, q2| pdf.xfx_q2(pdg as i32, x, q2),
                            )
                            .expect("reweights");
                            order_sensitive += usize::from(swapped.weight != want.weight);
                            nontrivial += usize::from(factor != 1.0);
                        }
                    }
                }
            }
            assert_eq!(events, 8, "too few points inside the cuts");
            if ickkw == 1 {
                assert!(recomputed > 0);
                assert!(order_sensitive > 0, "no factor depends on the beam order");
            }
            if ickkw == 1 {
                assert!(nontrivial > 0, "every matched factor was exactly one");
            }
        }
    }

    /// A clustered term's scales are read in the partonic CM, so they are the
    /// same at every rapidity of one partonic system, and the beam an
    /// initial-state gluon is clustered onto is the one on its CM side.
    ///
    /// The point is a `q q̄ → l⁺ l⁻ g` system with the gluon slightly forward in
    /// the CM (`p_z = +3 GeV` at `p_T = 40 GeV`), evaluated at partonic
    /// rapidities `0` and `±0.3`. At `y = −0.3` the boost to the lab turns the
    /// gluon backward. `cluster.f` decides between the two beams of the
    /// initial-state merge by the sign of the gluon's `p_z`, so clustering the lab
    /// momenta there moves the gluon's scale onto the other beam: both
    /// assertions fail on such an integrand. Under matching, MadEvent's rule on
    /// the CM momenta gives the representative's first parton the gluon's `p_T`
    /// and its second the hard scale, in both orderings: the exchanged event is
    /// the sampled one rotated, so its gluon follows the first parton onto the
    /// `−z` beam, and its scales are reported in physical beam order — the
    /// gluon's on beam 2, as MadEvent's `Q2FACT(1)` rides beam 2 under
    /// `IMIRROR = 2`.
    ///
    /// What it cannot see: a frame that differs from the partonic CM by a
    /// rotation about the beam axis, or by a boost that flips no sign at this
    /// point; and the configuration draw, whose `AMP2` already reads the CM.
    #[test]
    fn a_point_with_a_massless_leg_at_rest_is_zeroed_and_counted() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        // No single-lepton cut. The pair-mass minimum is there because the card
        // is refused without a regulator on the `γ* → l+ l-` collinear limit; it
        // would reject the `s = 0` point too, so the census, not σ, is what tells
        // the guard apart from the cuts. Before the guard the point reached the
        // clustering, whose `l+ l-` measure is `ln(0/0)`.
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  0.0 = ptl\n  5.0 = etaj\n  -1 = etal\n\
             \x20 0.0 = drll\n  0.0 = drjl\n  10.0 = mmll\n  4 = maxjetflavor\n",
        )
        .expect("run card");
        let groups =
            derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card).expect("groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        integ
            .use_run_card_scales(&m, &evaluated, &card, Some(&probe_alpha_s()))
            .expect("the clustered prescription compiles");
        let sqrt_shat = 300.0_f64;
        let point = OuterPoint {
            x1: sqrt_shat / SQRT_S_HAD,
            x2: sqrt_shat / SQRT_S_HAD,
            sqrt_shat,
            jac: 1.0,
        };
        // The two leptons at an `s = 0` edge of their pair invariant, with the
        // gluon taking the energy; and the same with a non-finite boost.
        let e = 0.5 * sqrt_shat;
        let zero = V::new(0.0, 0.0, 0.0, 0.0);
        let at_rest = [zero, zero, V::new(e, 0.0, e * 0.6, e * 0.8)];
        let nan = V::new(f64::NAN, 0.0, 0.0, 0.0);
        let non_finite = [nan, zero, V::new(e, 0.0, e * 0.6, e * 0.8)];
        integ.clear_census();
        for out in [at_rest, non_finite] {
            let sc = integ.scratch();
            assert_eq!(integ.shape(sc, &point, &out, 0, &[0.5]), 0.0);
        }
        let census = integ.census();
        assert_eq!(census.evaluated, 2);
        assert_eq!(census.passed_cuts, 0);
        assert_eq!(census.degenerate, 2, "{census:?}");
    }

    /// A term takes the clustering its point's group proposal kept exactly when
    /// it clusters the same event in the same configuration, and then reads the
    /// scales, history and matched record a fresh clustering gives, bit for bit;
    /// another configuration, or momenta one bit apart, cluster afresh. With and
    /// without matching.
    #[test]
    fn a_term_takes_the_proposals_clustering_only_for_the_same_event_and_channel() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let base = "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n";
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let incoming = [[150.0, 0.0, 0.0, 150.0], [150.0, 0.0, 0.0, -150.0]];
        let outgoing: [[f64; 4]; 3] = [
            [130.0, -20.0, 127.0, -1.5],
            [130.0, -20.0, -127.0, -1.5],
            [40.11, 40.0, 0.0, 3.0],
        ];
        let mut nudged = outgoing;
        nudged[2][1] = f64::from_bits(nudged[2][1].to_bits() + 1);
        for ickkw in [1, 0] {
            let card = RunCard::parse(&format!("{base}  {ickkw} = ickkw\n  20.0 = xqcut\n"))
                .expect("clustered run card");
            let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
                .expect("flavour groups");
            let amps = bind_all(&groups, &evaluated);
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                .expect("the clustered prescription compiles");
            let source = &integ.scales;
            let here = SampledChannel {
                group: 0,
                channel: 0,
            };
            let elsewhere = SampledChannel {
                group: 0,
                channel: 1,
            };
            let fresh =
                |at: &[[f64; 4]], ch| format!("{:?}", source.point_history(incoming, at, ch, true));
            let mut kept = KeptClustering::default();
            let propose = |kept: &mut KeptClustering| {
                let proposed = source.point_scales_keeping(incoming, &outgoing, here, kept);
                assert_eq!(
                    format!("{proposed:?}"),
                    format!("{:?}", source.point_scales(incoming, &outgoing, here)),
                    "ickkw {ickkw}: the proposal's scales moved"
                );
            };

            propose(&mut kept);
            let taken = format!(
                "{:?}",
                source.point_history_keeping(incoming, &outgoing, here, &mut kept, true)
            );
            assert_eq!(
                kept.taken(),
                1,
                "ickkw {ickkw}: the same event did not take it"
            );
            assert_eq!(
                taken,
                fresh(&outgoing, here),
                "ickkw {ickkw}: the taken history"
            );

            propose(&mut kept);
            let other =
                source.point_history_keeping(incoming, &outgoing, elsewhere, &mut kept, true);
            assert_eq!(kept.taken(), 1, "ickkw {ickkw}: another channel took it");
            assert_eq!(format!("{other:?}"), fresh(&outgoing, elsewhere));

            propose(&mut kept);
            let near = source.point_history_keeping(incoming, &nudged, here, &mut kept, true);
            assert_eq!(
                kept.taken(),
                1,
                "ickkw {ickkw}: momenta one bit apart took it"
            );
            assert_eq!(format!("{near:?}"), fresh(&nudged, here));
        }
    }

    #[test]
    fn clustered_scales_are_read_in_the_partonic_centre_of_mass() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let base = "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n";
        let pdf = probe_pdf();
        let info = probe_alpha_s();

        let sqrt_shat = 300.0_f64;
        let (pt_g, pz_g) = (40.0_f64, 3.0_f64);
        let e_g = (pt_g * pt_g + pz_g * pz_g).sqrt();
        let e_l = 0.5 * (sqrt_shat - e_g);
        let (px_l, pz_l) = (-0.5 * pt_g, -0.5 * pz_g);
        let py_l = (e_l * e_l - px_l * px_l - pz_l * pz_l).sqrt();
        let out = [
            V::new(e_l, px_l, py_l, pz_l),
            V::new(e_l, px_l, -py_l, pz_l),
            V::new(e_g, pt_g, 0.0, pz_g),
        ];
        let at = |y: f64| {
            let sqrt_tau = sqrt_shat / SQRT_S_HAD;
            OuterPoint {
                x1: sqrt_tau * y.exp(),
                x2: sqrt_tau * (-y).exp(),
                sqrt_shat,
                jac: 1.0,
            }
        };
        let backward = at(-0.3);
        let beta = (backward.x1 - backward.x2) / (backward.x1 + backward.x2);
        assert!(
            boost_z(out[2], beta).pz() < 0.0,
            "the lab boost keeps the gluon forward"
        );

        for ickkw in [1, 0] {
            let card = RunCard::parse(&format!("{base}  {ickkw} = ickkw\n  20.0 = xqcut\n"))
                .expect("clustered run card");
            let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
                .expect("flavour groups");
            let amps = bind_all(&groups, &evaluated);
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &card, Some(&info))
                .expect("the clustered prescription compiles");
            // Every group's scales are read, so every group's term is formed.
            integ.sum_every_group.store(true, Ordering::Relaxed);
            let evaluate = |y: f64| {
                let sc = integ.scratch();
                let shape = integ.shape(sc, &at(y), &out, 0, &[0.5, 0.5]);
                assert!(shape > 0.0, "the point carries weight at y = {y}");
                let scales = sc.group_scales.borrow().clone();
                let records = sc.group_records.borrow().clone();
                (scales, records)
            };
            let flipped = evaluate(-0.3);
            if ickkw == 1 {
                let mut checked = 0;
                for (gi, g) in groups.groups().iter().enumerate() {
                    let rep = &g.members()[0];
                    if rep.incoming.contains(&21) {
                        continue;
                    }
                    assert_eq!(rep.outgoing[2], 21, "a quark-antiquark group emits a gluon");
                    for (slot, scales) in flipped.0[gi].iter().enumerate() {
                        let Some(scales) = scales else {
                            continue;
                        };
                        // The beam the representative's first parton rides.
                        let (gluon, hard) = if slot == 0 { (0, 1) } else { (1, 0) };
                        assert!(
                            (scales.mu_f[gluon] - pt_g).abs() < 1e-9 * pt_g,
                            "group {gi} ordering {slot}: beam {} carries the gluon's scale, \
                             got {:?}",
                            gluon + 1,
                            scales.mu_f
                        );
                        assert!(scales.mu_f[hard] > 2.0 * pt_g, "{:?}", scales.mu_f);
                        checked += 1;
                    }
                }
                assert!(
                    checked >= 2,
                    "too few quark-antiquark terms checked: {checked}"
                );
            }
            let central = evaluate(0.0);
            assert_eq!(
                flipped, central,
                "ickkw = {ickkw}: the scales moved at y = -0.3"
            );
            assert_eq!(
                evaluate(0.3),
                central,
                "ickkw = {ickkw}: the scales moved at y = 0.3"
            );
        }
    }

    /// The fixed-scale card resolves to constants and reads `αs` from the set's own
    /// tabulation; the dynamical card of the same process resolves too, over a set
    /// whose table stops below the collider.
    ///
    /// That combination is the ordinary one rather than a corner: this set
    /// tabulates `αs` to 10 TeV and a per-event scale on a 13 TeV collider can
    /// exceed it, on some events and not on all. Past its last knot LHAPDF holds
    /// the coupling at the last tabulated value, so the reading is defined
    /// wherever the clustering can land, and a run does not depend on which of its
    /// events happen to cross the top of the table.
    #[test]
    fn a_dynamical_scale_resolves_where_the_table_stops_below_the_collider() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let info = probe_alpha_s();

        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        let report = integ
            .use_run_card_scales(&m, &evaluated, &card, Some(&info))
            .expect("the fixed prescription compiles");
        let constant = report
            .constant_scales
            .expect("the reference card fixes every scale");
        assert_eq!((constant.mu_r, constant.mu_f), (MU_F, [MU_F, MU_F]));
        assert!(
            report.depends_on_alpha_s,
            "a QCD=2 matrix element must move with the strong coupling"
        );
        // The coupling is the grid's, not the parameter card's: the card's own
        // `pdlabel` is what routes it there, and a beta-function solve is refused.
        let grid_alpha_s = report.constant_alpha_s.expect("a coupling was installed");
        assert!((grid_alpha_s - 0.1300028).abs() < 1e-6, "{grid_alpha_s}");
        assert!(
            (grid_alpha_s - report.alpha_s_ref.expect("bound coupling")).abs() > 1e-4,
            "the grid coupling coincides with the parameter card's, so this cannot tell \
             which source was used"
        );
        assert!(
            integ
                .use_run_card_scales(&m, &evaluated, &card, None)
                .is_err(),
            "a card whose alpha_s lives in the set must refuse when the set is withheld"
        );

        let mut text = String::new();
        for (name, value) in [
            ("fixed_ren_scale", "False"),
            ("fixed_fac_scale1", "False"),
            ("fixed_fac_scale2", "False"),
        ] {
            text.push_str(&format!("  {value} = {name}\n"));
        }
        let dynamical = RunCard::parse(&format!(
            "{}{text}",
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n  -1 = dynamical_scale_choice\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n"
        ))
        .expect("dynamical run card");
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        let report = integ
            .use_run_card_scales(&m, &evaluated, &dynamical, Some(&info))
            .expect("the dynamical prescription compiles");
        assert!(
            report.constant_scales.is_none(),
            "the dynamical card must read the event: {report:?}"
        );
        let grid = integ
            .alpha_s_source()
            .and_then(AlphaSSource::grid)
            .expect("the set's own tabulation");

        let collider = dynamical.ebeam1 + dynamical.ebeam2;
        let (_, q_max) = grid.q_range();
        assert!(
            q_max < collider,
            "the fixture's table reaches {q_max}, so it no longer stops below the \
             {collider} GeV collider this asserts about"
        );
        let last = *info.vals.last().expect("tabulated values");
        assert_eq!(grid.eval(q_max), last);
        for q in [q_max * 1.000_001, 0.5 * (q_max + collider), collider] {
            assert_eq!(grid.eval(q), last, "at Q = {q}");
        }
    }

    /// The banked `p p > l+ l- j` configuration with `μF` scaled by `scalefact`,
    /// for the tests that exercise the factorisation floor. `scalefact` multiplies
    /// every factorisation scale uniformly, so it moves the whole distribution
    /// down against a fixed floor without touching the cuts, the flavours or the
    /// phase-space map — which is what makes the `scalefact = 1` control a
    /// controlled comparison rather than a different run.
    fn scaled_llj_card(scalefact: &str) -> RunCard {
        RunCard::parse(&format!(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 lhapdf = pdlabel\n  247000 = lhaid\n\
             \x20 -1 = dynamical_scale_choice\n  {scalefact} = scalefact\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n"
        ))
        .expect("run card")
    }

    /// `reweight.f` answers a point whose factorisation scale fell below 2 GeV by
    /// zeroing its weight and carrying on (`reweight.f:1907-1908`). This is that
    /// behaviour reaching the integrand: the vetoed points evaluate to exactly
    /// `0.0`, and the run does not stop.
    ///
    /// The `scalefact = 1` control is part of the same test and has to be — on its
    /// own a zero cannot be told from a point the cuts rejected or one where the
    /// densities returned nothing. What identifies the veto is that the *same*
    /// points carry weight when the scale is not scaled down.
    ///
    /// It cannot see a veto firing too often on an ordinary card; the banked
    /// factorisation-floor margin and the unmoved reference cross sections cover
    /// that direction.
    #[test]
    fn a_sub_threshold_factorisation_scale_gives_zero_weight() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &llj_card())
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let build = |scalefact: &str| {
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &scaled_llj_card(scalefact), Some(&info))
                .expect("a partly sub-threshold card still compiles");
            integ
        };
        let control = build("1.0");
        let vetoed = build("1e-3");

        let mut stream = SubStream::from_stream(0x00C2_A111, 3);
        let (mut carried, mut dropped) = (0usize, 0usize);
        for i in 0..300 {
            let channel = i % control.channel_count();
            let u = stream.uniforms::<f64>(control.point_ndim());
            if control.value_in_channel(channel, &u) == 0.0 {
                continue;
            }
            carried += 1;
            if vetoed.value_in_channel(channel, &u) == 0.0 {
                dropped += 1;
            }
        }
        assert!(
            carried > 0,
            "no point carried weight at scalefact = 1, so there was nothing to veto"
        );
        assert!(
            dropped > 0,
            "{carried} points carry weight at scalefact = 1 and none was vetoed at 1e-3"
        );
        eprintln!(
            "factorisation floor: {dropped} of {carried} weight-carrying points give exactly 0.0 \
             once mu_F is scaled below the floor"
        );
    }

    /// The census counts every evaluated point, the points the cuts let through
    /// and, of those, the points with weight, and tells a zero the cuts set from
    /// a zero set after them: a factorisation scale scaled below the floor zeroes
    /// points that passed the cuts, so it moves the nonzero count and leaves the
    /// cut count where it was.
    #[test]
    fn the_census_separates_cut_rejections_from_zero_weights() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &llj_card())
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let build = |scalefact: &str| {
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &scaled_llj_card(scalefact), Some(&info))
                .expect("a partly sub-threshold card still compiles");
            integ
        };
        let mut control = build("1.0");
        let mut vetoed = build("1e-3");

        let points = 400_u64;
        let mut stream = SubStream::from_stream(0x00C2_A112, 3);
        let (mut control_nonzero, mut vetoed_nonzero) = (0_u64, 0_u64);
        for i in 0..points as usize {
            let channel = i % control.channel_count();
            let u = stream.uniforms::<f64>(control.point_ndim());
            control_nonzero += u64::from(control.value_in_channel(channel, &u) != 0.0);
            vetoed_nonzero += u64::from(vetoed.value_in_channel(channel, &u) != 0.0);
        }
        let c = control.census();
        let v = vetoed.census();
        eprintln!("census at scalefact 1: {c:?}; at 1e-3: {v:?}");
        assert_eq!(c.evaluated, points);
        assert_eq!(v.evaluated, points);
        assert_eq!(c.nonzero, control_nonzero);
        assert_eq!(v.nonzero, vetoed_nonzero);
        assert!(
            c.passed_cuts < points,
            "the card's cuts rejected nothing, so the cut count is untested"
        );
        assert_eq!(
            c.passed_cuts, v.passed_cuts,
            "the scale floor acts after the cuts and cannot move their count"
        );
        assert!(
            v.nonzero < v.passed_cuts,
            "no point that passed the cuts was zeroed by the floor"
        );

        control.clear_census();
        assert_eq!(control.census(), PointCensus::default());
    }

    /// The veto reaches generation, not only the integral. `event_in_channel`
    /// evaluates `shape` first and returns `None` on a zero, so a sample and the
    /// integral it came from drop the same points — which is what keeps a
    /// sample's scales consistent with its own cross section.
    #[test]
    fn a_vetoed_point_is_dropped_from_generation_too() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &llj_card())
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let info = probe_alpha_s();
        let build = |scalefact: &str| {
            let mut integ = ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F)
                .expect("integrand");
            integ
                .use_run_card_scales(&m, &evaluated, &scaled_llj_card(scalefact), Some(&info))
                .expect("a partly sub-threshold card still compiles");
            integ
        };
        let control = build("1.0");
        let vetoed = build("1e-3");

        let mut stream = SubStream::from_stream(0x00C2_B222, 3);
        let mut dropped = 0usize;
        for i in 0..300 {
            let channel = i % control.channel_count();
            let u = stream.uniforms::<f64>(control.point_ndim());
            if control.event_in_channel(channel, &u).is_none() {
                continue;
            }
            let generated = vetoed.event_in_channel(channel, &u).is_some();
            let integrated = vetoed.value_in_channel(channel, &u) != 0.0;
            assert_eq!(
                generated, integrated,
                "generation and integration disagree about a point in channel {channel}"
            );
            if !generated {
                dropped += 1;
            }
        }
        assert!(
            dropped > 0,
            "no weight-carrying point was dropped, so generation was never exercised on a veto"
        );
        eprintln!(
            "factorisation floor: {dropped} points dropped from generation as well as from the \
             integral"
        );
    }

    /// A card whose support is *entirely* below the floor is refused at setup
    /// rather than integrated to zero. The scale probe draws 64 points to surface
    /// a refusal before the integration starts, and steps over vetoed draws
    /// instead of reporting the first one, so a partly vetoed card passes it and
    /// an entirely vetoed one does not.
    ///
    /// This is deliberately not a per-event counter: a partly vetoed run is
    /// legitimate physics with a correct cross section, so only the degenerate
    /// case is actionable — and it is actionable before anything is spent on it.
    #[test]
    fn a_wholly_sub_threshold_card_is_refused_at_setup() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &llj_card())
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let info = probe_alpha_s();

        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        let err = integ
            .use_run_card_scales(&m, &evaluated, &scaled_llj_card("1e-4"), Some(&info))
            .expect_err("a card with no support above the floor must be refused");
        assert!(
            matches!(
                err,
                ProtonError::Hadronic(HadronicError::FactorisationScaleBelowFloor { .. })
            ),
            "refused for the wrong reason: {err}"
        );
        eprintln!("factorisation floor, wholly sub-threshold card: {err}");

        // One decade up there is support left, and the same probe accepts it —
        // so the refusal tracks the support and not merely a small scalefact.
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        integ
            .use_run_card_scales(&m, &evaluated, &scaled_llj_card("1e-3"), Some(&info))
            .expect("a partly sub-threshold card integrates normally");
    }

    /// The `ŝ` window the cuts *hint* is looser than the one they impose, and the
    /// integrand's `τ` map is built on the hint. Both halves matter: a hint above the
    /// true threshold would cut real phase space, and one far below it would leave the
    /// grid to find the ridge alone.
    ///
    /// The measurement below is the second half — what the looseness actually costs,
    /// and that every draw it admits below threshold is rejected by the cuts rather
    /// than contributing.
    #[test]
    fn the_tau_map_is_loose_below_the_true_threshold_by_a_measured_margin() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");

        // A jet above `ptj` recoiling against a dilepton pair above `mmll` needs
        // `√ŝ ≥ √(mmll² + ptj²) + ptj`.
        let (mmll, ptj) = (50.0f64, 20.0f64);
        let shat_true = ((mmll * mmll + ptj * ptj).sqrt() + ptj).powi(2);
        let shat_hint = integ.tau_min() * SQRT_S_HAD * SQRT_S_HAD;
        assert!(
            shat_hint <= shat_true,
            "the hint {shat_hint} is above the true threshold {shat_true}, so the map cuts \
             physical phase space"
        );
        eprintln!(
            "shat_min hint {shat_hint:.1} vs true {shat_true:.1}: loose by {:.2}x, \
             {:.2} of ln(1/tau_min) = {:.2}",
            shat_true / shat_hint,
            (shat_true / shat_hint).ln(),
            (1.0 / integ.tau_min()).ln()
        );

        let mut stream = SubStream::from_stream(0x7A0_1111, 3);
        let (mut below, mut n) = (0usize, 4000usize);
        for i in 0..n {
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let tau = integ.tau_min().powf(1.0 - u[0]);
            if tau * SQRT_S_HAD * SQRT_S_HAD < shat_true {
                below += 1;
                let v = integ.value_in_channel(i % integ.channel_count(), &u);
                assert_eq!(
                    v, 0.0,
                    "a point below the true threshold carried weight {v}"
                );
            }
        }
        n = n.max(1);
        let share = below as f64 / n as f64;
        eprintln!(
            "{:.1}% of tau draws land below the true threshold",
            100.0 * share
        );
        assert!(
            share < 0.1,
            "{:.1}% of draws are wasted below threshold; the hint is too loose to leave alone",
            100.0 * share
        );
    }

    /// A plain-Monte-Carlo estimate of `Σⱼ ∫ duᵢ value_in_channel(j, ·)` with the two
    /// outer coordinates frozen, and its standard error.
    fn inner_integral(
        integ: &ProtonIntegrand<'_>,
        outer: [f64; 2],
        n: usize,
        seed: u64,
    ) -> [f64; 2] {
        let ndim = integ.point_ndim();
        let (mut total, mut var) = (0.0, 0.0);
        for j in 0..integ.channel_count() {
            let mut stream = SubStream::from_stream(seed, j as u64);
            let (mut sum, mut sum2) = (0.0, 0.0);
            for _ in 0..n {
                let mut u = vec![outer[0], outer[1]];
                u.extend(stream.uniforms::<f64>(ndim - 2));
                let v = integ.value_in_channel(j, &u);
                sum += v;
                sum2 += v * v;
            }
            let mean = sum / n as f64;
            total += mean;
            var += (sum2 / n as f64 - mean * mean).max(0.0) / n as f64;
        }
        [total, var.sqrt()]
    }

    /// At a frozen partonic energy and zero rapidity the integrand is the partonic
    /// cross section of every group times that group's parton luminosity — the
    /// statement that the PDF layer contributes exactly a factor of luminosity.
    ///
    /// Zero rapidity is what makes the comparison exact: the lab frame then coincides
    /// with the partonic CM, so the two sides apply one cut filter to the same
    /// configuration. The partonic side is [`FixedBeamIntegrand`], sampled through its
    /// *own* map (all-timelike per-configuration channels at fixed `√ŝ`) rather than this
    /// integrand's floored spines, so the flux, the `2π` measure, the spin/colour
    /// average and the identical-particle factor are compared across two independent
    /// phase-space maps.
    ///
    /// What it cannot see: the rapidity boost, since it is switched off, and the
    /// mirrored matrix element's *argument* — at `y = 0` the two beam orderings carry
    /// equal luminosity and `∫|M(Rq)|²Θ(q)dΦ = ∫|M(q)|²Θ(q)dΦ`, so a mirror evaluated
    /// at the wrong point would still integrate here. The pointwise oracle is what
    /// pins the argument.
    #[test]
    fn at_fixed_energy_the_integrand_is_the_partonic_cross_section_times_luminosity() {
        use crate::hadronic::{FixedBeamIntegrand, FixedBeams};

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");

        let cuts = groups.groups()[0].cuts();
        let masses = groups.groups()[0].final_masses();
        // Two energies, so the `1/(2ŝ)` flux and the `√ŝ` dependence of the map are
        // pinned as a shape and not only as one normalisation.
        for sqrt_shat in [200.0f64, 500.0] {
            let tau = sqrt_shat * sqrt_shat / (SQRT_S_HAD * SQRT_S_HAD);
            let u0 = 1.0 - tau.ln() / integ.tau_min().ln();
            let y_max = -0.5 * tau.ln();
            let jac = (1.0 / integ.tau_min()).ln() * 2.0 * y_max;
            let x = tau.sqrt();

            let seed = 0x5115_0001 + sqrt_shat as u64;
            let [hadronic, hadronic_err] = inner_integral(&integ, [u0, 0.5], 3000, seed);

            let (mut partonic, mut partonic_var) = (0.0, 0.0);
            for (g, amp) in groups.groups().iter().zip(&amps) {
                let mut fixed = FixedBeamIntegrand::new(
                    vec![amp],
                    cuts,
                    FixedBeams::massless(sqrt_shat),
                    masses.clone(),
                    g.spin_color_average(),
                );
                fixed.use_multichannel(g.diagrams(), &evaluated, 3000, 4, 0xA55E_7000);
                let (sigma, err) = fixed.integrate(20_000, 5, seed + 1);
                let [direct, mirror] = g.luminosity(&pdf, x, x, [MU_F, MU_F]);
                // Both orderings weight the same partonic cross section: `R` is a
                // rotation about the beam-perpendicular x axis, so it preserves the
                // measure and every observable this filter cuts on.
                let lum = direct + mirror;
                partonic += lum * sigma / GEV2_TO_PB;
                partonic_var += (lum * err / GEV2_TO_PB).powi(2);
            }
            let expected = jac * partonic;
            let expected_err = jac * partonic_var.sqrt();
            let combined = (hadronic_err * hadronic_err + expected_err * expected_err).sqrt();
            let pull = (hadronic - expected) / combined;
            let rel = (hadronic - expected).abs() / expected;
            eprintln!(
                "sqrt(shat) = {sqrt_shat}: hadronic {hadronic:.6e} ± {hadronic_err:.1e}, \
                 luminosity × partonic {expected:.6e} ± {expected_err:.1e}, rel {rel:.3e}, \
                 pull {pull:.2}"
            );
            assert!(
                hadronic > 0.0 && expected > 0.0,
                "one side vanished at {sqrt_shat}: {hadronic} vs {expected}"
            );
            // Both bounds are above a measured four-seed sweep (worst 1.31% and 2.73
            // combined errors) and far below anything a lost factor could produce: the
            // smallest normalisation this test exists to catch is a factor of two.
            // Raising the partonic budget five-fold brings the same seeds to
            // 0.04%-0.46%, so the residual is where the two Monte Carlos have
            // converged to, not a disagreement between them.
            assert!(
                rel < 0.03,
                "the two sides differ by {rel:.3e} at {sqrt_shat}"
            );
            assert!(
                pull.abs() < 4.0,
                "the two sides differ by {pull:.2} combined standard errors at {sqrt_shat}"
            );
        }
    }

    /// The same fixed-energy oracle on a decomposition whose groups need *different*
    /// identical-particle factors: `u ū → g g` at `1/2` beside `d d̄ → u ū` at `1`,
    /// with one outgoing mass list and one cut filter, so nothing but the outgoing
    /// flavours separates them.
    ///
    /// The two groups are measured one at a time, by a probe distribution that
    /// supports only one of them — the other's luminosity is then exactly zero while
    /// its channels keep sampling, so the mixture is the mixed one throughout and the
    /// measurement is still of a group inside it. That isolation is what makes the
    /// test fire: had the other group's factor been used, the reference would be off
    /// by a factor of two rather than by a share of the total, and the assertion
    /// below states that distance explicitly.
    ///
    /// The partonic side computes each group's `σ̂` through [`FixedBeamIntegrand`],
    /// which reads the factor off that group's own amplitude, so the comparison is
    /// between two independent readings of the factor and not one reading checked
    /// against itself.
    #[test]
    fn at_fixed_energy_each_group_carries_its_own_symmetry_factor() {
        use crate::hadronic::{FixedBeamIntegrand, FixedBeams};

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let mut sets = enumerate("u u~ > g g", &m);
        sets.extend(enumerate("d d~ > u u~", &m));
        let groups =
            derive_flavor_groups(sets, &m, &evaluated, &card).expect("mixed-factor groups");
        assert_eq!(groups.groups().len(), 2);
        let amps = bind_all(&groups, &evaluated);
        let factors: Vec<f64> = groups
            .groups()
            .iter()
            .map(|g| g.members()[0].symmetry_factor())
            .collect();
        assert_eq!(factors.iter().copied().fold(0.0, f64::max), 1.0);
        assert_eq!(factors.iter().copied().fold(1.0, f64::min), 0.5);

        let cuts = groups.groups()[0].cuts();
        let masses = groups.groups()[0].final_masses();
        let sqrt_shat = 500.0f64;
        let tau = sqrt_shat * sqrt_shat / (SQRT_S_HAD * SQRT_S_HAD);
        let x = tau.sqrt();

        for (i, alive) in [vec![2, -2], vec![1, -1]].into_iter().enumerate() {
            let pdf = probe_pdf_restricted(&alive);
            let integ = legacy_integrand(&groups, &amps, &evaluated, &pdf).expect("integrand");
            let u0 = 1.0 - tau.ln() / integ.tau_min().ln();
            let y_max = -0.5 * tau.ln();
            let jac = (1.0 / integ.tau_min()).ln() * 2.0 * y_max;

            let seed = 0x5111_0002 + i as u64;
            let [hadronic, hadronic_err] = inner_integral(&integ, [u0, 0.5], 3000, seed);

            let (mut partonic, mut partonic_var) = (0.0, 0.0);
            let mut live = Vec::new();
            for (gi, (g, amp)) in groups.groups().iter().zip(&amps).enumerate() {
                let [direct, mirror] = g.luminosity(&pdf, x, x, [MU_F, MU_F]);
                let lum = direct + mirror;
                if lum == 0.0 {
                    continue;
                }
                live.push(gi);
                let mut fixed = FixedBeamIntegrand::new(
                    vec![amp],
                    cuts,
                    FixedBeams::massless(sqrt_shat),
                    masses.clone(),
                    g.spin_color_average(),
                );
                fixed.use_multichannel(g.diagrams(), &evaluated, 3000, 4, 0xA55E_7000);
                let (sigma, err) = fixed.integrate(20_000, 5, seed + 1);
                partonic += lum * sigma / GEV2_TO_PB;
                partonic_var += (lum * err / GEV2_TO_PB).powi(2);
            }
            assert_eq!(live.len(), 1, "the probe distribution lit up {live:?}");
            let other = factors[1 - live[0]];
            let mine = factors[live[0]];

            let expected = jac * partonic;
            let expected_err = jac * partonic_var.sqrt();
            let combined = (hadronic_err * hadronic_err + expected_err * expected_err).sqrt();
            let rel = (hadronic - expected).abs() / expected;
            let pull = (hadronic - expected) / combined;
            let wrong = expected * other / mine;
            let control = (wrong - expected).abs() / expected;
            eprintln!(
                "group {} (factor {mine}): hadronic {hadronic:.6e} ± {hadronic_err:.1e}, \
                 luminosity × partonic {expected:.6e} ± {expected_err:.1e}, rel {rel:.3e}, \
                 pull {pull:.2}; the other group's factor would sit {control:.3} away",
                live[0]
            );
            assert!(
                control > 0.4,
                "the two factors are only {control:.3} apart here"
            );
            assert!(rel < 0.03, "the two sides differ by {rel:.3e}");
            assert!(
                pull.abs() < 4.0,
                "the two sides differ by {pull:.2} combined standard errors"
            );
        }
    }

    /// The mixture estimator's mean and standard error over `n` draws — the quantity
    /// the selection weights exist to make cheap.
    fn mixture_estimate(integ: &ProtonIntegrand<'_>, n: usize, seed: u64) -> [f64; 2] {
        let mut stream = SubStream::from_stream(seed, 5);
        let (mut sum, mut sum2) = (0.0, 0.0);
        for _ in 0..n {
            let u = stream.uniforms::<f64>(integ.vegas_ndim());
            let v = integ.value(&u);
            sum += v;
            sum2 += v * v;
        }
        let mean = sum / n as f64;
        [
            mean,
            ((sum2 / n as f64 - mean * mean).max(0.0) / n as f64).sqrt(),
        ]
    }

    /// The channel weights adapt jointly over the whole `(group, diagram)` space, and
    /// the adaptation moves only the sampling: the same integral, at lower variance.
    ///
    /// Both sides are measured on the *mixture* estimator at one fixed sample count,
    /// which is what the Kleiss-Pittau reallocation minimises. A per-channel VEGAS
    /// comparison would not answer the same question: the budget split `αⱼ · neval`
    /// and the `MIN_CHANNEL_NEVAL` floor make the two runs draw different numbers of
    /// points, and each grid then refines a different conditional density.
    #[test]
    fn joint_alpha_adaptation_lowers_the_variance_without_moving_the_integral() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let groups = derive_flavor_groups(enumerate(LLJ, &m), &m, &evaluated, &card)
            .expect("flavour groups");
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let mut integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");

        let [uniform, uniform_err] = mixture_estimate(&integ, 30_000, 0x9E77_0001);
        let report = integ.adapt_alphas(0xADAB_7000, 4000, 6, 0.5);
        let [adapted, adapted_err] = mixture_estimate(&integ, 30_000, 0x9E77_0001);

        let alphas = integ.channel_alphas();
        assert_eq!(alphas.len(), 6);
        assert_eq!(alphas.len(), report.variance_shares.len());
        let spread = alphas.iter().fold(0.0f64, |a, &x| a.max(x))
            / alphas.iter().fold(f64::INFINITY, |a, &x| a.min(x));
        eprintln!(
            "alpha spread {spread:.1}x after {} surveys; mixture estimate \
             {uniform:.5e} ± {uniform_err:.2e} (uniform) vs {adapted:.5e} ± {adapted_err:.2e} \
             (adapted), error ratio {:.2}",
            report.trajectory.len() - 1,
            adapted_err / uniform_err
        );
        assert!(
            spread > 10.0,
            "the weights stayed within {spread:.2}x of each other, so this run does not \
             show the adaptation doing anything"
        );
        assert!(
            (alphas.iter().sum::<f64>() - 1.0).abs() < 1e-12,
            "the selection weights stopped being a distribution"
        );
        let combined = (uniform_err * uniform_err + adapted_err * adapted_err).sqrt();
        let pull = (adapted - uniform) / combined;
        assert!(
            pull.abs() < 4.0,
            "the adaptation moved the integral by {pull:.2} combined standard errors: \
             {uniform} vs {adapted}"
        );
        assert!(
            adapted_err < uniform_err,
            "the adapted mixture is noisier ({adapted_err:.2e}) than the uniform one \
             ({uniform_err:.2e})"
        );
    }
    /// A helper for the event-side tests: the integrand, its groups and their
    /// amplitudes, kept alive together.
    fn llj_setup(m: &Arc<UFOModel>, evaluated: &EvaluatedModel) -> (FlavorGroups, PdfMember) {
        let card = llj_card();
        let groups =
            derive_flavor_groups(enumerate(LLJ, m), m, evaluated, &card).expect("flavour groups");
        (groups, probe_pdf())
    }

    /// The cut filter and the phase-space channels index the same legs in the same
    /// order.
    ///
    /// A channel's outgoing *slot* `k` is `diagram.legs[n_in + k]`, while a cut
    /// threshold names the `k`-th final-state leg of the sequence
    /// [`process_external_legs`] reads off the evaluator.
    /// [`Cuts::timelike_floor`] is consumed across that boundary — a channel asks
    /// it for the bound on the subsystem spanning a set of slots — so a
    /// permutation between the two sequences would hand a node the bound derived
    /// for different legs. That is the one way a provable bound still comes out
    /// wrong, and nothing downstream would see it: the floors would simply be the
    /// wrong sizes.
    ///
    /// The two sequences do not carry the same *particles*: `diagram.legs` is
    /// feyngraph's all-incoming convention, where an outgoing leg holds its
    /// crossed antiparticle. What has to agree is position and everything a cut
    /// reads — which is asserted at the strongest available level by compiling the
    /// filter from each sequence and requiring the two filters to be equal, since
    /// a compiled [`Cuts`] is precisely a set of leg *indices* and thresholds.
    #[test]
    fn a_channel_slot_and_a_cut_leg_are_the_same_leg() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = llj_card();
        let mut checked = 0usize;
        for process in [LLJ, JJ] {
            let groups = derive(process, &m, &evaluated);
            for g in groups.groups() {
                let from_evaluator = process_external_legs(g.evaluator(), &m, &evaluated);
                for (di, d) in g.diagrams().iter().enumerate() {
                    assert_eq!(d.n_ext(), from_evaluator.len(), "[{process}] diagram {di}");
                    let from_diagram: Vec<ExternalLeg> = d
                        .legs
                        .iter()
                        .enumerate()
                        .map(|(i, l)| {
                            assert_eq!(l.leg_idx.0, i, "[{process}] diagram {di} leg {i}");
                            assert_eq!(l.incoming, i < d.n_in, "[{process}] diagram {di} leg {i}");
                            let pdg = m.particle(l.particle).pdg_code as i32;
                            let mass = evaluated.mass(l.particle);
                            if l.incoming {
                                ExternalLeg::incoming(pdg, mass)
                            } else {
                                ExternalLeg::outgoing(pdg, mass)
                            }
                        })
                        .collect();
                    for (i, (a, b)) in from_diagram.iter().zip(&from_evaluator).enumerate() {
                        assert_eq!(a.mass, b.mass, "[{process}] diagram {di} leg {i} mass");
                        assert_eq!(
                            a.pdg.abs(),
                            b.pdg.abs(),
                            "[{process}] diagram {di} leg {i} is a different flavour"
                        );
                    }
                    assert_eq!(
                        Cuts::compile(&card, &from_diagram).expect("cuts compile"),
                        Cuts::compile(&card, &from_evaluator).expect("cuts compile"),
                        "[{process}] diagram {di}: the two leg orders compile to different \
                         filters, so a slot-indexed floor names a different leg on each side"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "no diagram was compared");
        eprintln!("{checked} diagrams share their cut filter with their evaluator's leg order");
    }

    /// The first `n` cut-passing points a fixed stream produces that `wanted`
    /// accepts. A test whose sharpness is a property of the *event* — not of the
    /// rule it checks — asks for candidates rather than pinning one, so that a
    /// change in the sampling stream costs it a candidate and not its meaning.
    fn find_events(
        integ: &ProtonIntegrand<'_>,
        seed: u64,
        wanted: impl Fn(&ProtonEvent) -> bool,
        n: usize,
    ) -> Vec<ProtonEvent> {
        let mut stream = SubStream::from_stream(seed, 11);
        let mut found = Vec::with_capacity(n);
        for trial in 0..40_000 {
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let channel = trial % integ.channel_count();
            if let Some(event) = integ.event_in_channel(channel, &u) {
                if wanted(&event) {
                    found.push(event);
                    if found.len() == n {
                        return found;
                    }
                }
            }
        }
        panic!(
            "only {} points inside the cuts met the condition",
            found.len()
        );
    }

    fn components(p: &V) -> [f64; 4] {
        [p.e(), p.px(), p.py(), p.pz()]
    }

    fn rapidity(p: &V) -> f64 {
        0.5 * ((p.e() + p.pz()) / (p.e() - p.pz())).ln()
    }

    /// The lab frame `build_frames` fills for `point` and `out`.
    fn lab_frame(integ: &ProtonIntegrand<'_>, point: &OuterPoint, out: &[V]) -> Vec<V> {
        let sc = integ.scratch();
        integ.build_frames(sc, point, out);
        let lab = sc.lab_buf.borrow().clone();
        lab
    }

    /// Equal beams collide at `E₁ + E₂` to the bit, at every beam energy a gate
    /// or a banked card uses and across a sweep of energies: `2√(E·E)` is exact
    /// because `√(fl(E·E)) = E` under round-to-nearest. A beam pair built from
    /// `√s` returns that `√s`.
    #[test]
    fn equal_beams_collide_at_the_energy_sum_to_the_bit() {
        let gate_energies = [6500.0, 4000.0, 500.0, 250.0, 100.0, 86.5, 50.0, 45.6];
        let mut stream = SubStream::from_stream(0x00BE_A350, 1);
        let swept = stream
            .uniforms::<f64>(100_000)
            .into_iter()
            .map(|u| 10f64.powf(-2.0 + 7.0 * u));
        let mut checked = 0;
        for e in gate_energies.into_iter().chain(swept) {
            let sum = e + e;
            assert_eq!(
                ProtonBeams::new(e, e).sqrt_s().to_bits(),
                sum.to_bits(),
                "beams of {e:e} GeV"
            );
            assert_eq!(ProtonBeams::equal(sum).sqrt_s().to_bits(), sum.to_bits());
            checked += 1;
        }
        assert_eq!(checked, 100_008);
    }

    /// Equal beams build the lab frame the energy-sum construction built —
    /// partons at `xᵢ(E₁ + E₂)/2`, boost `(x₁ − x₂)/(x₁ + x₂)` — to the bit, at
    /// production points in every channel.
    #[test]
    fn equal_beams_build_the_energy_sum_lab_frame_to_the_bit() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let (groups, pdf) = llj_setup(&m, &evaluated);
        let amps = bind_all(&groups, &evaluated);
        let integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");

        let e_beam = SQRT_S_HAD / 2.0;
        let mut stream = SubStream::from_stream(0x00BE_A351, 2);
        let mut asymmetric = 0;
        for trial in 0..4000 {
            let u = stream.uniforms::<f64>(integ.channel_grid_ndim());
            let point = integ.map_point(&u);
            let drawn = integ.combiner.draw_in_channel_at(
                trial % integ.channel_count(),
                point.sqrt_shat,
                &u[OUTER_NDIM..],
            );
            let lab = lab_frame(&integ, &point, &drawn.momenta);

            let beta = (point.x1 - point.x2) / (point.x1 + point.x2);
            let mut expected = vec![
                V::new(point.x1 * e_beam, 0.0, 0.0, point.x1 * e_beam),
                V::new(point.x2 * e_beam, 0.0, 0.0, -point.x2 * e_beam),
            ];
            expected.extend(drawn.momenta.iter().map(|p| boost_z(*p, beta)));
            assert_eq!(lab.len(), expected.len());
            for (leg, (got, want)) in lab.iter().zip(&expected).enumerate() {
                assert_eq!(
                    components(got).map(f64::to_bits),
                    components(want).map(f64::to_bits),
                    "trial {trial} leg {leg}"
                );
            }
            asymmetric += usize::from(point.x1 != point.x2);
        }
        assert!(asymmetric > 3900, "{asymmetric} boosted points");
    }

    /// Beams of 6500 and 4000 GeV: `√s = 2√(E₁E₂)`, partons at `xᵢEᵢ`, and the
    /// outgoing legs boosted by MadGraph's `cm_rap = ½ ln(x₁E₁/(x₂E₂))`
    /// (`genps.f`). At `x₁ = x₂` the partonic system still moves at `β = 5/21`,
    /// rapidity `½ ln(13/8)`, which carries a lepton at partonic rapidity 2.4
    /// past the card's `etal = 2.5`; the same configuration between beams of
    /// equal energy at the same `√s` stays at rest and passes.
    #[test]
    fn unequal_beams_place_and_boost_the_partons_as_madgraph_does() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let (groups, pdf) = llj_setup(&m, &evaluated);
        let amps = bind_all(&groups, &evaluated);
        let (e1, e2) = (6500.0, 4000.0);
        let beams = ProtonBeams::new(e1, e2);
        let unequal =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, beams, MU_F).expect("integrand");
        let e_even = (e1 * e2).sqrt();
        let even = ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::new(e_even, e_even),
            MU_F,
        )
        .expect("integrand");

        // √s = 2√(2.6e7) GeV, not E₁ + E₂ = 10500 GeV.
        let sqrt_s = 10_198.039_027_185_57;
        assert!(
            (beams.sqrt_s() / sqrt_s - 1.0).abs() < 1e-15,
            "{}",
            beams.sqrt_s()
        );
        assert!(
            (unequal.s_had / 1.04e8 - 1.0).abs() < 1e-15,
            "{}",
            unequal.s_had
        );
        assert!((unequal.tau_min / even.tau_min - 1.0).abs() < 1e-15);

        let legs = process_external_legs(groups.groups()[0].evaluator(), &m, &evaluated);
        let leptons: Vec<usize> = legs[2..]
            .iter()
            .enumerate()
            .filter(|(_, l)| matches!(l.pdg.abs(), 11 | 13))
            .map(|(k, _)| k)
            .collect();
        assert_eq!(leptons.len(), 2, "{legs:?}");
        let jet = (0..3).find(|k| !leptons.contains(k)).expect("a jet");
        let massless = |pt: f64, eta: f64, phi: f64| {
            V::new(
                pt * eta.cosh(),
                pt * phi.cos(),
                pt * phi.sin(),
                pt * eta.sinh(),
            )
        };
        let forward = massless(100.0, 2.4, 0.0);
        let central = massless(100.0, -1.0, std::f64::consts::FRAC_PI_2);
        let (px, py, pz) = (
            -(forward.px() + central.px()),
            -(forward.py() + central.py()),
            -(forward.pz() + central.pz()),
        );
        let mut out = vec![V::new(0.0, 0.0, 0.0, 0.0); 3];
        out[leptons[0]] = forward;
        out[leptons[1]] = central;
        out[jet] = V::new((px * px + py * py + pz * pz).sqrt(), px, py, pz);
        let sqrt_shat: f64 = out.iter().map(|p| p.e()).sum();
        let x = sqrt_shat / sqrt_s;
        let point = OuterPoint {
            x1: x,
            x2: x,
            sqrt_shat,
            jac: 1.0,
        };

        let lab = lab_frame(&unequal, &point, &out);
        assert_eq!(components(&lab[0]), [x * 6500.0, 0.0, 0.0, x * 6500.0]);
        assert_eq!(components(&lab[1]), [x * 4000.0, 0.0, 0.0, -x * 4000.0]);
        let shift = 0.5 * (13.0f64 / 8.0).ln();
        let system_beta = (lab[0].pz() + lab[1].pz()) / (lab[0].e() + lab[1].e());
        assert!((system_beta - 5.0 / 21.0).abs() < 1e-15, "{system_beta}");
        for (k, (cm, boosted)) in out.iter().zip(&lab[2..]).enumerate() {
            assert_eq!([boosted.px(), boosted.py()], [cm.px(), cm.py()], "leg {k}");
            let moved = rapidity(boosted) - rapidity(cm);
            assert!((moved - shift).abs() < 1e-12, "leg {k} moved by {moved}");
        }
        let fwd = &lab[2 + leptons[0]];
        let hand = [
            100.0 * (2.4 + shift).cosh(),
            100.0,
            0.0,
            100.0 * (2.4 + shift).sinh(),
        ];
        for (got, want) in components(fwd).into_iter().zip(hand) {
            assert!((got - want).abs() < 1e-11 * hand[0], "{got} vs {want}");
        }
        for c in 0..4 {
            let into: f64 = lab[..2].iter().map(|p| components(p)[c]).sum();
            let outof: f64 = lab[2..].iter().map(|p| components(p)[c]).sum();
            assert!((into - outof).abs() < 1e-12 * sqrt_shat, "component {c}");
        }
        assert!(
            !unequal.filters[0].pass(&lab),
            "a lepton at lab rapidity {} passed etal = 2.5",
            rapidity(fwd)
        );
        let lab_even = lab_frame(&even, &point, &out);
        assert!(
            even.filters[0].pass(&lab_even),
            "the configuration at rest fails a cut"
        );

        // Away from x₁ = x₂ every leg moves by MadGraph's cm_rap itself.
        let (x1, x2): (f64, f64) = (0.3, 0.05);
        let skewed = OuterPoint {
            x1,
            x2,
            sqrt_shat: (x1 * x2).sqrt() * sqrt_s,
            jac: 1.0,
        };
        let cm_rap = 0.5 * (x1 * e1 / (x2 * e2)).ln();
        let lab = lab_frame(&unequal, &skewed, &out);
        for (k, (cm, boosted)) in out.iter().zip(&lab[2..]).enumerate() {
            let moved = rapidity(boosted) - rapidity(cm);
            assert!(
                (moved - cm_rap).abs() < 1e-12,
                "leg {k}: {moved} vs {cm_rap}"
            );
        }
    }

    /// Exchanging the two beams' energies is a reflection `z → −z` of the whole
    /// collision, and under it each beam ordering's event at a point becomes the
    /// other ordering's event at the *same* point: the direct event of
    /// `(x₁, x₂, q)` between beams `E₁ × E₂` is the exchanged event of
    /// `(x₁, x₂, q)` between `E₂ × E₁` rotated by π about the x axis, and the
    /// other way round, with the parton luminosity and the matrix element
    /// unchanged. So at unequal energies the integrand at a point equals the
    /// integrand with the energies exchanged at the same point.
    ///
    /// The mirrored ordering's term is what this pins: its event is a different
    /// physical event from the direct one (the beams' partons exchanged, each at
    /// its own fraction), and its lab-frame cut has to be the one that event's
    /// own momenta pass. A mirrored term cut in any other frame — the sampled
    /// one, which is where MadEvent cuts it, among them — breaks the identity at
    /// points near the `etal` edge, which the sweep counts. Blind to anything
    /// symmetric under the reflection: a boost of the wrong sign in both
    /// orderings, or partons placed on the wrong beam in both, pass; the boost's
    /// direction is [`unequal_beams_place_and_boost_the_partons_as_madgraph_does`]'s.
    #[test]
    fn exchanging_unequal_beam_energies_reflects_the_integrand() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  4000.0 = ebeam2\n\
             \x20 True = fixed_ren_scale\n  True = fixed_fac_scale1\n  True = fixed_fac_scale2\n\
             \x20 91.188 = scale\n  91.188 = dsqrt_q2fact1\n  91.188 = dsqrt_q2fact2\n\
             \x20 10.0 = ptl\n  2.5 = etal\n  0.4 = drll\n  0.0 = mmll\n",
        )
        .expect("run card");
        let groups = derive_flavor_groups(enumerate("p p > e+ e-", &m), &m, &evaluated, &card)
            .expect("flavour groups");
        assert!(groups.groups().iter().any(FlavorGroup::has_mirror));
        let amps = bind_all(&groups, &evaluated);
        let pdf = beam_asymmetric_pdf();
        let build = |e1: f64, e2: f64| {
            ProtonIntegrand::new(
                &groups,
                &amps,
                &evaluated,
                &pdf,
                ProtonBeams::new(e1, e2),
                MU_F,
            )
            .expect("integrand")
        };
        let forward = build(6500.0, 4000.0);
        let backward = build(4000.0, 6500.0);
        assert_eq!(forward.point_ndim(), forward.channel_grid_ndim());

        let mut stream = SubStream::from_stream(0x00BE_A352, 3);
        let (mut nonzero, mut one_sided) = (0, 0);
        for trial in 0..20_000 {
            let u = stream.uniforms::<f64>(forward.channel_grid_ndim());
            let point = forward.map_point(&u);
            let channel = trial % forward.channel_count();
            let drawn =
                forward
                    .combiner
                    .draw_in_channel_at(channel, point.sqrt_shat, &u[OUTER_NDIM..]);
            let a = forward.shape(forward.scratch(), &point, &drawn.momenta, channel, &[]);
            let b = backward.shape(backward.scratch(), &point, &drawn.momenta, channel, &[]);
            assert!(
                (a - b).abs() <= 1e-12 * a.abs().max(b.abs()),
                "trial {trial}: {a:e} with beams 6500 x 4000, {b:e} exchanged"
            );
            nonzero += usize::from(a != 0.0);
            // A point whose two orderings' events disagree on the cuts is one where
            // a mirrored term cut on the sampled event would be wrong.
            let sc = forward.scratch();
            let lab = sc.lab_buf.borrow().clone();
            let cm = sc.cm_buf.borrow().clone();
            let mut exchanged = Vec::new();
            forward.exchanged_lab_into([point.x1, point.x2], &cm, &mut exchanged);
            one_sided +=
                usize::from(forward.filters[0].pass(&lab) != forward.filters[0].pass(&exchanged));
        }
        eprintln!("{nonzero} weighted points, {one_sided} between the two orderings' cuts");
        assert!(nonzero > 5_000, "{nonzero} points carry weight");
        assert!(
            one_sided > 500,
            "{one_sided} points sit between the two orderings' cuts"
        );
    }

    /// The Drell-Yan flavour groups on the default Drell-Yan cuts between beams of
    /// 6500 and 4000 GeV, the card of the unequal-beam reference row.
    fn unequal_beam_drell_yan(m: &UFOModel, evaluated: &EvaluatedModel) -> FlavorGroups {
        let card = RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  4000.0 = ebeam2\n\
             \x20 True = fixed_ren_scale\n  True = fixed_fac_scale1\n  True = fixed_fac_scale2\n\
             \x20 91.188 = scale\n  91.188 = dsqrt_q2fact1\n  91.188 = dsqrt_q2fact2\n\
             \x20 10.0 = ptl\n  2.5 = etal\n  0.4 = drll\n  0.0 = mmll\n",
        )
        .expect("run card");
        derive_flavor_groups(enumerate("p p > e+ e-", m), m, evaluated, &card)
            .expect("flavour groups")
    }

    /// The two outgoing leptons back to back in the partonic CM at `pT = 100` GeV,
    /// the first at rapidity `y`.
    fn back_to_back_leptons(groups: &FlavorGroups, y: f64) -> Vec<V> {
        let lepton =
            |eta: f64, sign: f64| V::new(100.0 * eta.cosh(), sign * 100.0, 0.0, 100.0 * eta.sinh());
        let legs = &groups.groups()[0].members()[0].outgoing;
        assert_eq!(legs.len(), 2, "{legs:?}");
        vec![lepton(y, 1.0), lepton(-y, -1.0)]
    }

    /// The partonic CM frame of `out`: the beams along ±z sharing `√ŝ`.
    fn cm_frame(point: &OuterPoint, out: &[V]) -> Vec<V> {
        let e = point.sqrt_shat / 2.0;
        let mut cm = vec![V::new(e, 0.0, 0.0, e), V::new(e, 0.0, 0.0, -e)];
        cm.extend_from_slice(out);
        cm
    }

    /// The cuts read the lab frame, never the partonic CM: a configuration whose
    /// leptons sit inside `etal` in the CM and outside it once boosted carries no
    /// weight, in either beam ordering.
    ///
    /// The beam-exchange test above cannot see this: cutting both orderings in the
    /// partonic CM is symmetric under the reflection it checks. Here
    /// `x₁ = x₂` at `6500 × 4000` boosts the system by `½ ln(13/8)`, carrying the
    /// first lepton from `y = 2.4` to `2.64`; the mirrored ordering's event, the
    /// configuration rotated with its leptons at `∓2.4`, is boosted the same way
    /// at `x₁ = x₂` and fails with it. Control: the same
    /// configuration between beams of equal energy at the same `√s` is at rest,
    /// passes, and carries weight, so the zero is the cut's.
    #[test]
    fn a_configuration_inside_the_cuts_only_in_the_partonic_frame_carries_no_weight() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = unequal_beam_drell_yan(&m, &evaluated);
        let amps = bind_all(&groups, &evaluated);
        let pdf = beam_asymmetric_pdf();
        let e_even = (6500.0f64 * 4000.0).sqrt();
        let build = |e1: f64, e2: f64| {
            ProtonIntegrand::new(
                &groups,
                &amps,
                &evaluated,
                &pdf,
                ProtonBeams::new(e1, e2),
                MU_F,
            )
            .expect("integrand")
        };
        let unequal = build(6500.0, 4000.0);
        let even = build(e_even, e_even);

        let out = back_to_back_leptons(&groups, 2.4);
        let sqrt_shat: f64 = out.iter().map(|p| p.e()).sum();
        let x = sqrt_shat / (2.0 * e_even);
        let point = OuterPoint {
            x1: x,
            x2: x,
            sqrt_shat,
            jac: 1.0,
        };
        assert!(
            unequal.filters[0].pass(&cm_frame(&point, &out)),
            "the configuration fails a cut in the partonic CM"
        );
        let lab = lab_frame(&unequal, &point, &out);
        assert!(
            !unequal.filters[0].pass(&lab),
            "the boosted lepton at y = {} passes etal",
            rapidity(&lab[2])
        );
        let at_rest = even.shape(even.scratch(), &point, &out, 0, &[]);
        assert!(at_rest > 0.0, "the control carries no weight: {at_rest:e}");
        let boosted = unequal.shape(unequal.scratch(), &point, &out, 0, &[]);
        assert_eq!(boosted, 0.0, "a lab-frame failure carries weight");
    }

    /// Each ordering's term is cut on its own event, and
    /// [`ProtonIntegrand::emulate_madevent_mirrored_cut`] cuts the mirrored term on
    /// the sampled configuration instead, where MadEvent cuts it.
    ///
    /// Two points at `x₁/x₂ = (E₁/E₂)^±1` with the leptons at partonic
    /// `y = ±2.4`. At `x₁/x₂ = E₁/E₂` the sampled lab frame moves the pair by
    /// `ln(E₁/E₂) = 0.486`, past `etal`, while the exchanged event (beam 1 at
    /// `x₂`, beam 2 at `x₁`) is at rest: only the mirrored term survives, and the
    /// emulation loses it. At `x₁/x₂ = E₂/E₁` the sampled frame is at rest and the
    /// exchanged event moves by `0.486`: the direct term survives alone, and the
    /// emulation keeps the mirrored term with it. Control: at equal beams the
    /// emulation is bit-identical over a sweep of production points, as the two
    /// events are one another's rotation there.
    #[test]
    fn the_emulated_madevent_mirrored_cut_reads_the_sampled_configuration() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = unequal_beam_drell_yan(&m, &evaluated);
        assert!(groups.groups().iter().any(FlavorGroup::has_mirror));
        let amps = bind_all(&groups, &evaluated);
        let pdf = beam_asymmetric_pdf();
        let build = |e1: f64, e2: f64, emulate: bool| {
            let mut integ = ProtonIntegrand::new(
                &groups,
                &amps,
                &evaluated,
                &pdf,
                ProtonBeams::new(e1, e2),
                MU_F,
            )
            .expect("integrand");
            if emulate {
                integ.emulate_madevent_mirrored_cut();
            }
            integ
        };
        let (plain, emulated) = (build(6500.0, 4000.0, false), build(6500.0, 4000.0, true));
        let out = back_to_back_leptons(&groups, 2.4);
        let sqrt_shat: f64 = out.iter().map(|p| p.e()).sum();
        let sqrt_s = 2.0 * (6500.0f64 * 4000.0).sqrt();
        let at = |ratio: f64| {
            let tau_root = sqrt_shat / sqrt_s;
            OuterPoint {
                x1: tau_root * ratio.sqrt(),
                x2: tau_root / ratio.sqrt(),
                sqrt_shat,
                jac: 1.0,
            }
        };
        let value = |integ: &ProtonIntegrand<'_>, point: &OuterPoint| {
            integ.shape(integ.scratch(), point, &out, 0, &[])
        };

        let forward = at(6500.0 / 4000.0);
        assert!(!plain.filters[0].pass(&lab_frame(&plain, &forward, &out)));
        let mirrored_only = value(&plain, &forward);
        assert!(
            mirrored_only > 0.0,
            "the mirrored term, whose event is at rest, is lost: {mirrored_only:e}"
        );
        assert_eq!(
            value(&emulated, &forward),
            0.0,
            "MadEvent cuts it on the sampled frame"
        );

        let backward = at(4000.0 / 6500.0);
        assert!(plain.filters[0].pass(&lab_frame(&plain, &backward, &out)));
        let direct_only = value(&plain, &backward);
        let both = value(&emulated, &backward);
        assert!(
            direct_only > 0.0 && direct_only < both * (1.0 - 1e-6),
            "the plain integrand kept {direct_only:e} of the emulation's {both:e}: the \
             mirrored term whose event fails the cuts survived, or the direct term went with it"
        );

        let (even, even_emulated) = (build(6500.0, 6500.0, false), build(6500.0, 6500.0, true));
        let mut stream = SubStream::from_stream(0x00ED_C0DE, 3);
        let mut nonzero = 0;
        for trial in 0..5_000 {
            let u = stream.uniforms::<f64>(even.channel_grid_ndim());
            let point = even.map_point(&u);
            let channel = trial % even.channel_count();
            let drawn =
                even.combiner
                    .draw_in_channel_at(channel, point.sqrt_shat, &u[OUTER_NDIM..]);
            let a = even.shape(even.scratch(), &point, &drawn.momenta, channel, &[]);
            let b = even_emulated.shape(
                even_emulated.scratch(),
                &point,
                &drawn.momenta,
                channel,
                &[],
            );
            assert_eq!(
                a.to_bits(),
                b.to_bits(),
                "trial {trial}: {a:e} against {b:e}"
            );
            nonzero += usize::from(a != 0.0);
        }
        assert!(nonzero > 1_000, "{nonzero} equal-beam points carry weight");
    }

    /// An accepted point has to come back as the point its weight was taken at, in
    /// both frames: the trial loop runs on `value_in_channel` and only the kept
    /// points are reconstructed, so a reconstruction at a different point would
    /// write events that carry another point's weight.
    #[test]
    fn an_accepted_point_reconstructs_the_value_it_was_drawn_at() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let (groups, pdf) = llj_setup(&m, &evaluated);
        let amps = bind_all(&groups, &evaluated);
        let integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");

        let e_beam = SQRT_S_HAD / 2.0;
        let mut stream = SubStream::from_stream(0x4E4E_7000, 3);
        let (mut kept, mut empty, mut worst_balance, mut worst_shat) = (0, 0, 0.0f64, 0.0f64);
        for trial in 0..800 {
            let u = stream.uniforms::<f64>(integ.point_ndim());
            let channel = trial % integ.channel_count();
            let value = integ.value_in_channel(channel, &u);
            let Some(event) = integ.event_in_channel(channel, &u) else {
                assert_eq!(value, 0.0, "a point with weight was not reconstructed");
                empty += 1;
                continue;
            };
            kept += 1;
            assert_eq!(
                event.weight.to_bits(),
                value.to_bits(),
                "the reconstructed point carries a different weight"
            );

            // The beams are the collider's, at this point's own momentum fractions,
            // head-on along the axis.
            for (beam, (x, sign)) in event.lab[..2]
                .iter()
                .zip([(event.x[0], 1.0), (event.x[1], -1.0)])
            {
                assert!((beam.e() - x * e_beam).abs() < 1e-9 * e_beam);
                assert!((beam.pz() - sign * x * e_beam).abs() < 1e-9 * e_beam);
                assert_eq!([beam.px(), beam.py()], [0.0, 0.0]);
            }
            for component in 0..4 {
                let of = |p: &V| [p.e(), p.px(), p.py(), p.pz()][component];
                let balance: f64 = event.lab[..2].iter().map(of).sum::<f64>()
                    - event.lab[2..].iter().map(of).sum::<f64>();
                worst_balance = worst_balance.max(balance.abs() / (event.x[0] * e_beam));
            }
            // The other frame is the partonic CM of the same event: back-to-back
            // beams carrying the whole of `ŝ = x₁ x₂ s`.
            let shat = 4.0 * event.cm[0].e() * event.cm[0].e();
            worst_shat = worst_shat
                .max((shat / (event.x[0] * event.x[1] * SQRT_S_HAD * SQRT_S_HAD) - 1.0).abs());
            assert!((event.cm[0].pz() + event.cm[1].pz()).abs() < 1e-9 * event.cm[0].e());
        }
        eprintln!(
            "{kept} reconstructed points ({empty} carrying no weight); lab balance \
             {worst_balance:.2e} of a beam, partonic invariant {worst_shat:.2e}"
        );
        assert!(kept > 30 && empty > 0, "{kept} kept, {empty} empty");
        // The lab-frame residual is set by the boost the reconstruction runs
        // through, not by the arithmetic's own width: an event at `x₁/x₂ ~ 10³`
        // is rebuilt at `γ ~ 30` and the cancellation in `E − p_z` costs the
        // corresponding digits. A ten-seed sweep of this same loop puts the worst
        // residual at `1.4e-11`, and the same events dominate it whatever the
        // invariant map does with the rest of the draw, so the bound is set an
        // order above that rather than at the width of any single seed. The
        // partonic invariant needs no such allowance — it is read off one frame.
        assert!(worst_balance < 1e-10 && worst_shat < 1e-12);
    }

    /// The per-event step with no fixed-beam counterpart: **which concrete flavour**
    /// inside a group an event is labelled with.
    ///
    /// The members of a group share their matrix element exactly, so at a fixed beam
    /// ordering the whole of what separates them is their parton luminosity at the
    /// event's own `(x₁, x₂)` — and that is what the draw has to follow. The oracle
    /// forms each member's `x·f` product straight from the parton distribution, so it
    /// shares no code with [`FlavorGroup::member_luminosity`].
    ///
    /// The uniform is *swept* rather than sampled, so the measured shares are the
    /// rule's own and carry no Monte Carlo error: the only residual is the sweep's
    /// grid, and every margin below is quoted in units of it.
    ///
    /// Under the exchanged ordering the member's partons keep their sampled fractions
    /// (`a` at `x₁`, `b` at `x₂`, on exchanged beams), so its share is the direct
    /// one; the assignment ruled out is the one that reads `a` at `x₂`.
    ///
    /// What it cannot see: which of `x₁`, `x₂` belongs to which parton is pinned only
    /// as far as the probe distribution separates them, so the margin against the
    /// exchanged assignment is measured and asserted rather than assumed. It also says
    /// nothing about *realised* frequencies over a generated sample against MadGraph's
    /// — that is the deferred validation pass's content.
    #[test]
    fn a_members_share_of_the_draw_is_its_share_of_the_parton_luminosity() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let (groups, _) = llj_setup(&m, &evaluated);
        let pdf = beam_asymmetric_pdf();
        let amps = bind_all(&groups, &evaluated);
        let integ =
            ProtonIntegrand::new(&groups, &amps, &evaluated, &pdf, BEAMS, MU_F).expect("integrand");
        // Points well off central rapidity, so the two beams sit at different
        // momentum fractions and the shares can tell them apart at all. Whether a
        // given one *resolves* those shares is a property of the event and not of
        // the rule: an ordering the luminosities make rare receives few sweep
        // steps and so a coarse resolution, which can leave its cells
        // indistinguishable from uniform. The rule is therefore checked on every
        // candidate, and the two non-vacuity margins are asked of the candidates
        // until one carries both.
        let candidates = find_events(&integ, 0x51A2_E000, |e| e.x[0] > 5.0 * e.x[1], 8);
        let q2 = [MU_F * MU_F; 2];
        const SWEEP: usize = 4_001;
        let mut sharpest: Option<(f64, f64)> = None;

        for event in &candidates {
            // A `u₀` landing in each group, so the conditional draw below is taken at
            // a known group. The group index rises with `u₀` (it is read off a
            // cumulative distribution), so each group's interval is found by
            // bisection rather than by a sweep fine enough to land inside the
            // smallest of them.
            let group_at = |u0: f64| {
                integ
                    .select_event(event, [u0, 0.5, 0.5, 0.5, 0.5])
                    .expect("an accepted point has labels")
                    .group
            };
            let mut entry: Vec<Option<f64>> = Vec::with_capacity(groups.groups().len());
            let mut floor = 0.0f64;
            for gi in 0..groups.groups().len() {
                if group_at(floor) != gi {
                    entry.push(None);
                    continue;
                }
                let (mut inside, mut outside) = (floor, 1.0);
                for _ in 0..60 {
                    let mid = 0.5 * (inside + outside);
                    if group_at(mid) <= gi {
                        inside = mid;
                    } else {
                        outside = mid;
                    }
                }
                entry.push(Some(0.5 * (floor + inside)));
                floor = outside;
            }

            let (mut worst, mut worst_uniform, mut swap_margin, mut orderings) =
                (0.0f64, f64::INFINITY, 0.0f64, [0usize; 2]);
            for (gi, g) in groups.groups().iter().enumerate() {
                let Some(u0) = entry[gi] else {
                    continue;
                };
                let mut counts = vec![[0usize; 2]; g.members().len()];
                for k in 0..SWEEP {
                    let u1 = (k as f64 + 0.5) / SWEEP as f64;
                    let s = integ
                        .select_event(event, [u0, u1, 0.5, 0.5, 0.5])
                        .expect("an accepted point has labels");
                    assert_eq!(s.group, gi, "the group draw moved with the flavour draw");
                    counts[s.member][usize::from(s.ordering == BeamOrdering::Exchanged)] += 1;
                }

                // The luminosity share, formed from the parton distribution directly,
                // and the same shares with the two fractions exchanged — the
                // assignment this test has to be able to rule out.
                let share = |swapped: bool, ordering: usize| -> Vec<f64> {
                    let (xa, xb) = if swapped {
                        (event.x[1], event.x[0])
                    } else {
                        (event.x[0], event.x[1])
                    };
                    g.members()
                        .iter()
                        .map(|s| {
                            let [a, b] = s.incoming;
                            if ordering == 1 && !s.has_mirror() {
                                return 0.0;
                            }
                            pdf.xfx_q2(a, xa, q2[0]) * pdf.xfx_q2(b, xb, q2[1])
                        })
                        .collect()
                };

                for ordering in 0..2 {
                    let drawn: usize = counts.iter().map(|c| c[ordering]).sum();
                    if drawn == 0 {
                        continue;
                    }
                    orderings[ordering] += 1;
                    let expected = share(false, ordering);
                    let total: f64 = expected.iter().sum();
                    let swapped = share(true, ordering);
                    let swapped_total: f64 = swapped.iter().sum();
                    let uniform = 1.0 / expected.len() as f64;
                    // The sweep resolves each cell to one step, and the counts are
                    // renormalised within their ordering, so a cell's share is known
                    // to about `(1 + cells)/drawn`. Everything below is measured
                    // against that resolution rather than against a flat number, so an
                    // ordering the luminosities make rare is held to its own accuracy.
                    let resolution = (1.0 + expected.len() as f64) / drawn as f64;
                    for (i, want) in expected.iter().map(|w| w / total).enumerate() {
                        let got = counts[i][ordering] as f64 / drawn as f64;
                        worst = worst.max((got - want).abs() / resolution);
                        worst_uniform = worst_uniform.min((want - uniform).abs() / resolution);
                        swap_margin =
                            swap_margin.max((swapped[i] / swapped_total - want).abs() / resolution);
                    }
                }
            }
            eprintln!(
                "flavour draw at x = [{:.3e}, {:.3e}]: worst deviation from the luminosity share \
                 {worst:.2} of the sweep's own resolution; a uniform draw would be off by at \
                 least {worst_uniform:.1} of it, an exchanged-beam one by up to {swap_margin:.1}; \
                 {} groups drew both orderings",
                event.x[0], event.x[1], orderings[1]
            );
            assert!(
                worst < 1.0,
                "the flavour draw is not the luminosity share: {worst:.2} resolutions off"
            );
            assert_eq!(
                orderings,
                [groups.groups().len(); 2],
                "every group must be reached and must draw both beam orderings"
            );
            if worst_uniform > 5.0 && swap_margin > 5.0 {
                sharpest = Some((worst_uniform, swap_margin));
                break;
            }
        }
        assert!(
            sharpest.is_some(),
            "no candidate event separated the luminosity shares from uniform and from the \
             exchanged-beam assignment by 5 resolutions at once, so the check above could not \
             tell the rule from either"
        );
    }

    /// The exchanged beam ordering carries the *same* per-leg record fields with the
    /// two incoming legs traded, and nothing else moved.
    ///
    /// The claim is that the mirror identity extends from `|M|²` to the accumulators an
    /// event record is filled from: the exchanged event is the sampled one rotated by
    /// `R` ([`exchange_into`]), which carries the representative's leg 0 onto the
    /// `−z` beam, so that leg describes the event's *second* beam.
    /// That is a convention claim about helicity labels and colour lines, which no
    /// cross-section-level check can see, so it is pinned against the mirrored
    /// subprocess compiled from **its own** proc card.
    ///
    /// What it cannot see: `p p → ℓℓj` has one colour flow per subprocess, so the flow
    /// *index* is unpermutable here and only the per-leg tags of that one flow are
    /// compared. A process whose mirrored basis reordered its flows would need the flow
    /// map pinned too.
    #[test]
    fn an_exchanged_ordering_relabels_the_beams_of_every_per_leg_field() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let (groups, _) = llj_setup(&m, &evaluated);
        let points = fresh_points(&groups.groups()[0].final_masses());

        let (mut worst_hel, mut worst_jamp, mut flows) = (0.0f64, 0.0f64, 0);
        for g in groups.groups() {
            let set = g.diagram_set();
            let swapped = format!(
                "{} {} > {} QCD=2 QED=2",
                set.particles_in[1],
                set.particles_in[0],
                set.particles_out.join(" ")
            );
            let mirror_set = enumerate(&swapped, &m)
                .into_iter()
                .find(|s| !s.diagrams.is_empty())
                .expect("the mirrored ordering enumerates");
            let mirror_eval = compile_class(&mirror_set, &m, &evaluated).expect("mirror compiles");

            // The permutation the record layer applies, taken from the group rather
            // than rebuilt, so this measures the mapping the generator uses.
            let member = g
                .members()
                .iter()
                .position(Subprocess::has_mirror)
                .expect("a mirrored ordering exists");
            let (pdg, order) = g.event_legs(member, BeamOrdering::Exchanged);
            assert_eq!(
                pdg[..2],
                [
                    g.members()[member].incoming[1],
                    g.members()[member].incoming[0]
                ],
                "the exchanged ordering did not trade the beam flavours"
            );

            let rep = BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated);
            let mut rep_scratch = rep.scratch_space();
            let mirror = BoundAmplitude::<f64>::bind(&mirror_eval, &evaluated);
            let mut mirror_scratch = mirror.scratch_space();

            // The colour lines of the exchanged ordering are the representative's on
            // permuted legs, and they must be the mirrored subprocess's own.
            let permuted = g
                .evaluator()
                .color_flow_tags()
                .permuted(&order)
                .expect("the beam exchange is a permutation");
            assert_eq!(
                permuted.n_flows(),
                mirror_eval.n_flows(),
                "{swapped} has a different number of colour flows"
            );
            for f in 0..permuted.n_flows() {
                assert_eq!(
                    connectivity(permuted.flow(f)),
                    connectivity(mirror_eval.color_flow_tags().flow(f)),
                    "{swapped}: flow {f}\u{2019}s colour lines are not the exchanged ordering\u{2019}s"
                );
                flows += 1;
            }

            // The representative at the sampled point, where the integrand reads
            // the labels; the mirrored subprocess at the exchanged event it writes.
            let mut exchanged = Vec::new();
            for k in &points {
                exchange_into(k, &mut exchanged);
                let mut rep_hel = vec![0.0; g.evaluator().helicities().len()];
                let mut rep_jamp = vec![0.0; g.evaluator().n_flows()];
                rep.eval_hel_m2(k, &mut rep_scratch, &mut rep_hel);
                rep.eval_jamp2(k, &mut rep_scratch, &mut rep_jamp);

                let mut mirror_hel = vec![0.0; mirror_eval.helicities().len()];
                let mut mirror_jamp = vec![0.0; mirror_eval.n_flows()];
                mirror.eval_hel_m2(&exchanged, &mut mirror_scratch, &mut mirror_hel);
                mirror.eval_jamp2(&exchanged, &mut mirror_scratch, &mut mirror_jamp);

                let scale: f64 = mirror_hel.iter().sum();
                for (c, combination) in g.evaluator().helicities().iter().enumerate() {
                    let physical: Vec<i32> = order.iter().map(|&leg| combination[leg]).collect();
                    let target = mirror_eval
                        .helicities()
                        .iter()
                        .position(|h| *h == physical)
                        .map(|i| mirror_hel[i])
                        .unwrap_or(0.0);
                    worst_hel = worst_hel.max((rep_hel[c] - target).abs() / scale);
                }
                for (f, &jamp) in mirror_jamp.iter().enumerate() {
                    worst_jamp = worst_jamp.max((rep_jamp[f] - jamp).abs() / scale);
                }
            }
        }
        eprintln!(
            "exchanged ordering: per-helicity {worst_hel:.2e}, per-flow {worst_jamp:.2e} relative \
             to the summed |M|\u{b2}, over {flows} colour flows"
        );
        // The bound is the probe points\u{2019}, as for the `|M|\u{b2}` mirror identity: one of the
        // RAMBO draws is far enough off the light cone that two independently compiled
        // programs route the gauge-dependent parts differently.
        assert!(
            worst_hel < 1e-11,
            "per-helicity disagreement {worst_hel:.2e}"
        );
        assert!(worst_jamp < 1e-11, "per-flow disagreement {worst_jamp:.2e}");
    }

    /// How a member's colour reps relate to its group representative's.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum RepClass {
        /// Every leg carries the representative's own rep.
        Identity,
        /// Every leg carries the conjugate, and at least one actually differs.
        GlobalConjugate,
        /// Some legs conjugated and some not — no slot operation relates the tables.
        Crossing,
    }

    fn rep_class(representative: &[ColorRep], member: &[ColorRep]) -> RepClass {
        if representative == member {
            RepClass::Identity
        } else if representative
            .iter()
            .zip(member)
            .all(|(r, m)| r.anti() == *m)
        {
            RepClass::GlobalConjugate
        } else {
            RepClass::Crossing
        }
    }

    /// Every enumerated subprocess of `process`, compiled, keyed by its PDG
    /// assignment — the member's *own* amplitude, in the enumeration's own leg order.
    fn compiled_by_assignment(
        process: &str,
        m: &Arc<UFOModel>,
        evaluated: &EvaluatedModel,
    ) -> std::collections::BTreeMap<Vec<i32>, AmplitudeEvaluator> {
        let mut out = std::collections::BTreeMap::new();
        for set in enumerate(process, m)
            .iter()
            .filter(|s| !s.diagrams.is_empty())
        {
            let evaluator = compile_class(set, m, evaluated).expect("subprocess compiles");
            let legs = process_external_legs(&evaluator, m, evaluated);
            out.insert(legs.iter().map(|l| l.pdg).collect(), evaluator);
        }
        out
    }

    /// Every member of every `p p → j j` group carries **its own** subprocess's
    /// colour flows, under both beam orderings.
    ///
    /// The record layer serves a whole group off one compiled amplitude, and the
    /// colour flows are the one thing that cannot come from it: two subprocesses can
    /// share a matrix element, a mass list and a colour-factor matrix while routing
    /// their colour lines between different pairs of legs. So each member's table is
    /// its own, put into the representative's flow indexing once by a permutation
    /// matched on the colour algebra rather than on numbers. This asserts the whole
    /// of that against the member compiled from its own enumerated diagrams.
    ///
    /// Then, per class, the statement that class alone makes. The sharpest is the
    /// crossing class's: its members' tags are **neither** the representative's nor
    /// the representative's conjugate, at any index — so no slot operation, global or
    /// per-leg, could have produced them, and a table transformed from the
    /// representative's cannot serve them. `conjugated` survives as the independent
    /// oracle for the global-conjugate class, so that class is checked twice by two
    /// derivations with different failure modes.
    ///
    /// What it cannot see: an error shared by the member's compilation and the
    /// representative's — the 73 `leshouche.inc` trials of `color_flow_tags_oracle`
    /// are what exclude that, and the two have no common blind spot.
    #[test]
    fn every_member_carries_its_own_subprocesss_colour_flows() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(JJ, &m, &evaluated);
        let owned = compiled_by_assignment(JJ, &m, &evaluated);

        let mut counts = [0usize; 3];
        let (mut non_identity_pi, mut identity_pi_rep_differs) = (0usize, 0usize);
        let mut checked = 0usize;
        for group in groups.groups() {
            let rep_colors: Vec<ColorRep> = group
                .evaluator()
                .external_colors()
                .iter()
                .map(|l| l.rep)
                .collect();
            let rep_tags = group.evaluator().color_flow_tags();
            let rep_conj = rep_tags.conjugated();
            let base = SubprocessRecord::new(group.evaluator(), &m, &evaluated).expect("record");

            for (i, member) in group.members().iter().enumerate() {
                let direct: Vec<i32> = member
                    .incoming
                    .iter()
                    .chain(member.outgoing.iter())
                    .copied()
                    .collect();
                let own = &owned[&direct];
                let pi = &member.flow_permutation;
                let class = rep_class(&rep_colors, &member.colors);
                counts[class as usize] += 1;
                if pi.iter().enumerate().any(|(f, &g)| f != g) {
                    non_identity_pi += 1;
                } else if class != RepClass::Identity {
                    identity_pi_rep_differs += 1;
                }

                for ordering in [BeamOrdering::Direct, BeamOrdering::Exchanged] {
                    if ordering == BeamOrdering::Exchanged && !member.has_mirror() {
                        continue;
                    }
                    let (pdg, order) = group.event_legs(i, ordering);
                    let legs = group.event_leg_colors(i, ordering);
                    let record = base
                        .relabelled(&order, &pdg, &legs, &member.flows)
                        .unwrap_or_else(|e| panic!("{pdg:?} {ordering:?}: {e}"));

                    // `f` walks the record's flows and reads the permutation at
                    // the same index; the count and `pi`'s length are separate
                    // values, and an iterator over `pi` truncated to the count
                    // would check fewer flows than the record has rather than
                    // failing, which is the disagreement this asserts against.
                    #[allow(clippy::needless_range_loop)]
                    for f in 0..record.n_flows() {
                        // The record's table is the member's own, at `π(f)`, with the
                        // beam exchange applied to the legs and nothing else.
                        let want = own
                            .color_flow_tags()
                            .flow(pi[f])
                            .iter()
                            .enumerate()
                            .map(|(leg, _)| own.color_flow_tags().flow(pi[f])[order[leg]])
                            .collect::<Vec<_>>();
                        assert_eq!(
                            connectivity(record.flows().flow(f)),
                            connectivity(&want),
                            "{pdg:?} {ordering:?}: record flow {f} is not the member's own \
                             flow {} on these legs",
                            pi[f]
                        );
                        checked += 1;
                    }
                }

                // Per class, on the direct ordering, where the leg order is shared.
                // The bound is the representative's flow count, which the member's
                // own tables and `pi` are being checked against; iterating `pi`
                // instead would make the count agree by construction.
                #[allow(clippy::needless_range_loop)]
                for f in 0..rep_tags.n_flows() {
                    let ours = connectivity(member.flows.flow(f));
                    match class {
                        RepClass::Identity => {
                            assert_eq!(pi[f], f, "{direct:?}: identity class with a permuted flow");
                            assert_eq!(
                                ours,
                                connectivity(rep_tags.flow(f)),
                                "{direct:?}: identity class disagrees with the representative"
                            );
                        }
                        RepClass::GlobalConjugate => {
                            assert_eq!(
                                ours,
                                connectivity(rep_conj.flow(f)),
                                "{direct:?}: conjugate class is not the representative's \
                                 conjugated table at flow {f}"
                            );
                        }
                        RepClass::Crossing => {
                            let matches_rep = (0..rep_tags.n_flows())
                                .any(|g| ours == connectivity(rep_tags.flow(g)));
                            let matches_conj = (0..rep_conj.n_flows())
                                .any(|g| ours == connectivity(rep_conj.flow(g)));
                            assert!(
                                !matches_rep && !matches_conj,
                                "{direct:?}: a crossing member's flow {f} is the representative's \
                                 table (or its conjugate) at some index, so a slot transformation \
                                 would have sufficed after all"
                            );
                        }
                    }
                }
            }
        }
        eprintln!(
            "per-member colour flows: {checked} (member, ordering, flow) tables checked; \
             classes identity/conjugate/crossing = {}/{}/{}; {non_identity_pi} members carry a \
             non-identity flow permutation, {identity_pi_rep_differs} carry the identity while \
             differing from the representative in rep",
            counts[0], counts[1], counts[2]
        );
        assert!(counts[0] > 0, "no identity-class member");
        assert!(counts[1] > 0, "no global-conjugate member");
        assert!(counts[2] > 0, "no crossing-class member");
        assert!(
            non_identity_pi > 0,
            "every flow permutation was the identity"
        );
        assert!(
            identity_pi_rep_differs > 0,
            "every rep-differing member permuted its flows, so this cannot tell the permutation \
             from the rep relation"
        );
    }

    /// The flow permutation carries the leading-colour mask, elementwise.
    ///
    /// `ICOLAMP` is reused across a group unchanged: the configuration draw, the mask
    /// and the flow draw all happen in the representative's indexing, and only the
    /// final label is the member's. That is sound only if `π` maps a diagram's
    /// reached flows onto the same diagram's reached flows, which it does by
    /// construction — `π` is matched on `(diagram, chain, nc_power)` and `reached` is
    /// a predicate on exactly those. Asserted rather than argued, because if it ever
    /// fails the mask has to be translated too and the labels would otherwise be
    /// right at the wrong frequencies.
    ///
    /// What it cannot see: whether the mask is the right mask — that is
    /// `validate_unweighting`'s job.
    #[test]
    fn the_flow_permutation_carries_the_leading_colour_mask() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(JJ, &m, &evaluated);
        let owned = compiled_by_assignment(JJ, &m, &evaluated);

        let (mut rows, mut restrictive, mut permuted) = (0usize, 0usize, 0usize);
        for group in groups.groups() {
            let rep = group.evaluator().leading_color_flows();
            for member in group.members() {
                let direct: Vec<i32> = member
                    .incoming
                    .iter()
                    .chain(member.outgoing.iter())
                    .copied()
                    .collect();
                let theirs = owned[&direct].leading_color_flows();
                let pi = &member.flow_permutation;
                if pi.iter().enumerate().any(|(f, &g)| f != g) {
                    permuted += 1;
                }
                assert_eq!(
                    rep.n_diagrams(),
                    theirs.n_diagrams(),
                    "{direct:?}: diagram count"
                );
                for d in 0..rep.n_diagrams() {
                    let (ours, other) = (rep.reached_by(d), theirs.reached_by(d));
                    assert_eq!(ours.len(), other.len(), "{direct:?}: diagram {d} row width");
                    if ours.iter().any(|&r| !r) {
                        restrictive += 1;
                    }
                    for (f, &reached) in ours.iter().enumerate() {
                        assert_eq!(
                            reached, other[pi[f]],
                            "{direct:?}: diagram {d} reaches flow {f} = {reached} in the \
                             representative but {} at the member's flow {}",
                            other[pi[f]], pi[f]
                        );
                    }
                    rows += 1;
                }
            }
        }
        eprintln!(
            "ICOLAMP invariance: {rows} diagram rows compared, {restrictive} of them actually \
             restricting, over {permuted} members with a non-identity flow permutation"
        );
        assert!(
            restrictive > 0,
            "every mask row was all-true, so the identity is trivial"
        );
        assert!(permuted > 0, "every flow permutation was the identity");
    }

    /// The exchanged beam ordering is a leg permutation of the direct one, and
    /// nothing else.
    ///
    /// The mirrored term evaluates the shared amplitude at the rotated argument, so
    /// everything the direct record says about its leg 0 describes the event's second
    /// beam. This pins that at the record layer without compiling a beam-swapped
    /// process — a second compilation in a non-canonical leg order is not a
    /// trustworthy oracle at `NCOLOR > 1`, and it is not needed: the exchange is a
    /// permutation applied to an already-resolved table.
    ///
    /// What it cannot see: whether the direct ordering's table is right at all —
    /// that is [`every_member_carries_its_own_subprocesss_colour_flows`]'s job.
    #[test]
    fn the_exchanged_ordering_is_a_leg_permutation_of_the_direct_one() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let groups = derive(JJ, &m, &evaluated);

        let mut compared = 0usize;
        for group in groups.groups() {
            let base = SubprocessRecord::new(group.evaluator(), &m, &evaluated).expect("record");
            for (i, member) in group.members().iter().enumerate() {
                if !member.has_mirror() {
                    continue;
                }
                let (pdg_d, order_d) = group.event_legs(i, BeamOrdering::Direct);
                let legs_d = group.event_leg_colors(i, BeamOrdering::Direct);
                let direct = base
                    .relabelled(&order_d, &pdg_d, &legs_d, &member.flows)
                    .expect("direct record");
                let (pdg_x, order_x) = group.event_legs(i, BeamOrdering::Exchanged);
                let legs_x = group.event_leg_colors(i, BeamOrdering::Exchanged);
                let exchanged = base
                    .relabelled(&order_x, &pdg_x, &legs_x, &member.flows)
                    .expect("exchanged record");

                let mut swap: Vec<usize> = (0..pdg_d.len()).collect();
                swap.swap(0, 1);
                assert_eq!(
                    exchanged.flows(),
                    &direct.flows().permuted(&swap).expect("beam swap"),
                    "{pdg_d:?}: the exchanged tags are not the direct ones with the beams traded"
                );
                assert_eq!(
                    exchanged.legs(),
                    {
                        let mut want = legs_d.clone();
                        want.swap(0, 1);
                        // The `incoming` flag is positional, so it does not travel.
                        for (leg, l) in want.iter_mut().enumerate() {
                            l.incoming = leg < group.n_in();
                        }
                        &want.clone()[..]
                    },
                    "{pdg_d:?}: the exchanged leg reps are not the direct ones with the beams \
                     traded"
                );
                assert_eq!(exchanged.pdg()[0], pdg_d[1]);
                assert_eq!(exchanged.pdg()[1], pdg_d[0]);
                compared += 1;
            }
        }
        eprintln!(
            "beam exchange: {compared} mirrored members compared against their direct record"
        );
        assert!(compared > 0, "no member carried a mirrored ordering");
    }

    /// The flow fingerprint identifies a flow uniquely, and the permutation it picks
    /// is the one the amplitudes agree with.
    ///
    /// The pairing is a structural decision — which diagram, through which colour
    /// chain, lands on the flow at which power of `Nc` — and this is its numeric
    /// cross-check, never its basis. `JAMP2` cannot be the decision: `g g > g g`'s
    /// colour orderings come in reversal pairs whose `|JAMP|²` agree *exactly* at
    /// every point, so a squared oracle provably cannot separate them. Where such a
    /// block exists the check weakens to "the block maps onto a block of equal
    /// multiset", which is all any numeric oracle can say there.
    ///
    /// Distinctness is required of a basis only where that basis is paired against a
    /// *different* subprocess's. A group whose only member is its representative
    /// pairs a basis with itself, where the identity is the answer by construction;
    /// `g g > g g` is that case here, and its reversal-degenerate flows are exactly
    /// the block the JAMP2 rule above covers.
    #[test]
    fn the_flow_fingerprint_identifies_a_flow_uniquely() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let (mut bases, mut degenerate_blocks, mut asserted) = (0usize, 0usize, 0usize);
        let mut worst = 0.0f64;
        let mut exempt: Vec<String> = Vec::new();

        for process in [JJ, LLJ] {
            let groups = derive(process, &m, &evaluated);
            let owned = compiled_by_assignment(process, &m, &evaluated);
            // A basis has to be pairwise distinct only where it is actually paired
            // against a *different* subprocess's, which is every basis in a group of
            // more than one member. A single-member group pairs its representative
            // with itself, where the identity is the answer by construction and no
            // fingerprint is consulted; `g g > g g`'s three reversal-degenerate pairs
            // are the one such basis here, and the block is covered instead by the
            // JAMP2 degeneracy rule below.
            for group in groups.groups() {
                if group.members().len() < 2 {
                    exempt.push(format!("{:?}", group.members()[0].incoming));
                    continue;
                }
                for member in group.members() {
                    let direct: Vec<i32> = member
                        .incoming
                        .iter()
                        .chain(member.outgoing.iter())
                        .copied()
                        .collect();
                    let keys = owned[&direct].flow_fingerprints();
                    for a in 0..keys.len() {
                        for b in a + 1..keys.len() {
                            assert_ne!(
                                keys[a], keys[b],
                                "{direct:?}: flows {a} and {b} share a fingerprint, and this \
                                 basis is paired against a different subprocess's, so the \
                                 pairing would not be unique"
                            );
                        }
                    }
                    bases += 1;
                }
            }

            for group in groups.groups() {
                let points = fresh_points(&group.final_masses());
                let rep = BoundAmplitude::<f64>::bind(group.evaluator(), &evaluated);
                let mut rep_scratch = rep.scratch_space();
                let rep_keys = group.evaluator().flow_fingerprints();
                let n_flows = group.evaluator().n_flows();

                for member in group.members() {
                    let direct: Vec<i32> = member
                        .incoming
                        .iter()
                        .chain(member.outgoing.iter())
                        .copied()
                        .collect();
                    let own = &owned[&direct];
                    let pi = &member.flow_permutation;
                    for f in 0..n_flows {
                        assert_eq!(
                            rep_keys[f],
                            own.flow_fingerprints()[pi[f]],
                            "{direct:?}: flow {f}'s fingerprint is not its image's"
                        );
                    }

                    let bound = BoundAmplitude::<f64>::bind(own, &evaluated);
                    let mut scratch = bound.scratch_space();
                    let mut rep_j = Vec::with_capacity(points.len());
                    let mut own_j = Vec::with_capacity(points.len());
                    let mut scales = Vec::with_capacity(points.len());
                    for k in &points {
                        let mut a = vec![0.0; n_flows];
                        let mut b = vec![0.0; n_flows];
                        rep.eval_jamp2(k, &mut rep_scratch, &mut a);
                        bound.eval_jamp2(k, &mut scratch, &mut b);
                        scales.push(b.iter().sum::<f64>().max(f64::MIN_POSITIVE));
                        rep_j.push(a);
                        own_j.push(b);
                    }
                    // A flow is "separated" when some probe point tells it apart from
                    // every other flow of the representative's basis by more than the
                    // stated margin; only then does a value comparison identify it.
                    for f in 0..n_flows {
                        let separated = (0..n_flows).filter(|&g| g != f).all(|g| {
                            (0..points.len()).any(|p| {
                                (rep_j[p][f] - rep_j[p][g]).abs() / scales[p] > JAMP_SEPARATION_MIN
                            })
                        });
                        if separated {
                            for p in 0..points.len() {
                                worst =
                                    worst.max((rep_j[p][f] - own_j[p][pi[f]]).abs() / scales[p]);
                            }
                            asserted += 1;
                        } else {
                            // The degenerate block: assert the multisets match instead.
                            degenerate_blocks += 1;
                            for p in 0..points.len() {
                                let mut ours: Vec<f64> = rep_j[p].clone();
                                let mut theirs: Vec<f64> =
                                    (0..n_flows).map(|g| own_j[p][pi[g]]).collect();
                                ours.sort_by(|a, b| a.partial_cmp(b).unwrap());
                                theirs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                                for (a, b) in ours.iter().zip(&theirs) {
                                    worst = worst.max((a - b).abs() / scales[p]);
                                }
                            }
                        }
                    }
                }
            }
        }
        eprintln!(
            "flow fingerprints: {bases} paired bases with pairwise-distinct keys, {} \
             self-paired bases exempt ({exempt:?}); JAMP2 identity \
             asserted directly on {asserted} separated flows and by multiset on \
             {degenerate_blocks} degenerate ones, worst {worst:.2e} of the summed |M|\u{b2}",
            exempt.len()
        );
        assert!(
            asserted > 0,
            "no flow was separated enough to compare by value"
        );
        assert!(
            worst < 1e-11,
            "JAMP2 disagreement {worst:.2e} across the permutation"
        );
    }

    /// How far apart two flows must get, relative to the summed `|M|²` at some probe
    /// point, before a value comparison can identify one of them.
    const JAMP_SEPARATION_MIN: f64 = 1e-3;

    /// The colour lines a set of tags induces: the `(leg, slot)` endpoints sharing a
    /// label, with the label itself discarded because any consistent relabelling is
    /// the same event.
    fn connectivity(tags: &[[u32; 2]]) -> BTreeSet<Vec<(usize, usize)>> {
        let mut lines: std::collections::BTreeMap<u32, Vec<(usize, usize)>> =
            std::collections::BTreeMap::new();
        for (leg, pair) in tags.iter().enumerate() {
            for (slot, &label) in pair.iter().enumerate() {
                if label != 0 {
                    lines.entry(label).or_default().push((leg, slot));
                }
            }
        }
        lines.into_values().collect()
    }

    /// A Drell-Yan card with a massive parton on both beams, `mmll` keeping the
    /// partonic energy above the lepton-pair floor.
    fn massive_parton_card() -> RunCard {
        RunCard::parse(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  4000.0 = ebeam2\n\
             \x20 True = fixed_ren_scale\n  True = fixed_fac_scale1\n  True = fixed_fac_scale2\n\
             \x20 91.188 = scale\n  91.188 = dsqrt_q2fact1\n  91.188 = dsqrt_q2fact2\n\
             \x20 0.0 = ptl\n  -1.0 = etal\n  0.0 = drll\n  12.0 = mmll\n",
        )
        .expect("run card")
    }

    /// MadGraph's `LAMBDA` (`genps.f`), in its own expanded form, so the flux is
    /// checked against the reference's arithmetic rather than this crate's.
    fn madgraph_lambda(s: f64, ma2: f64, mb2: f64) -> f64 {
        s * s + ma2 * ma2 + mb2 * mb2 - 2.0 * s * ma2 - 2.0 * ma2 * mb2 - 2.0 * s * mb2
    }

    /// `b b~ > mu+ mu-` with the default Standard Model's `MB = 4.7`: in the
    /// partonic CM each beam is on its own mass shell, they sum to `(√ŝ, 0, 0, 0)`
    /// at `ŝ = x₁x₂s`, the flux is MadGraph's `1/(2√λ(ŝ, m₁², m₂²))`, and below
    /// `√ŝ = 2MB` the point carries no flux at all. The lab frame the cuts read
    /// is the partonic one boosted by `cm_rap`, so its beams keep their masses
    /// and their sum keeps `√ŝ` at MadGraph's rapidity.
    #[test]
    fn massive_partons_sit_on_their_mass_shells_with_madgraphs_flux() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let mb = evaluated.mass(m.particle_id("b").expect("b"));
        assert_eq!(mb, 4.7, "the default Standard Model's b mass");
        let groups = derive_flavor_groups(
            enumerate("b b~ > mu+ mu-", &m),
            &m,
            &evaluated,
            &massive_parton_card(),
        )
        .expect("a massive-parton subprocess decomposes");
        assert_eq!(groups.initial_masses(), [mb, mb]);
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let (e1, e2) = (6500.0, 4000.0);
        let integ = ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::new(e1, e2),
            MU_F,
        )
        .expect("integrand");
        assert!(
            (integ.tau_min() * integ.s_had - 144.0).abs() < 1e-9,
            "the mmll floor, above 2 MB, sets the support: {}",
            integ.tau_min() * integ.s_had
        );

        for (x1, x2) in [(0.01, 0.002), (3e-4, 0.4), (0.05, 0.05)] {
            let sqrt_shat = (x1 * x2 * integ.s_had).sqrt();
            let s = sqrt_shat * sqrt_shat;
            let point = OuterPoint {
                x1,
                x2,
                sqrt_shat,
                jac: 1.0,
            };
            let out = vec![
                V::new(sqrt_shat / 2.0, sqrt_shat / 2.0, 0.0, 0.0),
                V::new(sqrt_shat / 2.0, -sqrt_shat / 2.0, 0.0, 0.0),
            ];
            let sc = integ.scratch();
            integ.build_frames(sc, &point, &out);
            let cm = sc.cm_buf.borrow().clone();
            let lab = sc.lab_buf.borrow().clone();
            for (p, sign) in cm[..2].iter().zip([1.0, -1.0]) {
                assert!(
                    (p.m2() / (mb * mb) - 1.0).abs() < 1e-10,
                    "on shell: m² = {} at √ŝ = {sqrt_shat}",
                    p.m2()
                );
                assert!(p.pz() * sign > 0.0 && p.px() == 0.0 && p.py() == 0.0);
            }
            let total = cm[0] + cm[1];
            assert!((total.e() - sqrt_shat).abs() < 1e-12 * sqrt_shat);
            assert!(total.pz().abs() < 1e-12 * sqrt_shat);
            assert!((cm[0].e() - sqrt_shat / 2.0).abs() < 1e-12 * sqrt_shat);

            let flux = integ.inverse_flux(sqrt_shat).expect("above threshold");
            let want = 1.0 / (2.0 * madgraph_lambda(s, mb * mb, mb * mb).sqrt());
            assert!(
                (flux / want - 1.0).abs() < 1e-12,
                "flux {flux:e} against MadGraph's {want:e}"
            );
            assert!(
                (flux * 2.0 * s - 1.0).abs() > 1e-6,
                "the massive flux is not the massless 1/(2ŝ) at √ŝ = {sqrt_shat}"
            );

            let cm_rap = 0.5 * (x1 * e1 / (x2 * e2)).ln();
            let lab_total = lab[0] + lab[1];
            assert!((lab_total.m2() / s - 1.0).abs() < 1e-10);
            assert!((rapidity(&lab_total) - cm_rap).abs() < 1e-10);
            for p in &lab[..2] {
                assert!((p.m2() / (mb * mb) - 1.0).abs() < 1e-6, "lab m² {}", p.m2());
            }
        }
        assert_eq!(integ.inverse_flux(2.0 * mb), None, "at threshold");
        assert_eq!(integ.inverse_flux(9.0), None, "below threshold");
        assert!(integ.inverse_flux(9.5).is_some());
    }

    /// The event record of a massive-parton event is MadEvent's `write_leshouche`
    /// frame: anchored on beam 2 when beam 1's parton is massive, so beam 2's
    /// parton has lab energy `x₂E₂`, every leg keeps its mass, and the record
    /// conserves momentum. Beam 1 anchors when its parton is massless, which
    /// under the exchanged ordering of `g b` is the other way round: there the
    /// gluon rides beam 2 at its sampled `x₁`, as MadEvent writes an
    /// `IMIRROR = 2` event, and the outgoing legs are the sampled ones rotated
    /// by π about the x axis.
    #[test]
    fn a_massive_parton_record_is_anchored_where_madevent_anchors_it() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let mb = evaluated.mass(m.particle_id("b").expect("b"));
        let groups = derive_flavor_groups(
            enumerate("g b > b a", &m),
            &m,
            &evaluated,
            &massive_parton_card(),
        )
        .expect("a massive-parton subprocess decomposes");
        assert_eq!(groups.initial_masses(), [0.0, mb]);
        let amps = bind_all(&groups, &evaluated);
        let pdf = probe_pdf();
        let (e1, e2) = (6500.0, 4000.0);
        let integ = ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::new(e1, e2),
            MU_F,
        )
        .expect("integrand");
        let (x1, x2) = (0.02, 0.003);
        let sqrt_shat = (x1 * x2 * integ.s_had).sqrt();
        let point = OuterPoint {
            x1,
            x2,
            sqrt_shat,
            jac: 1.0,
        };
        let k = 0.4 * sqrt_shat;
        let eb = (k * k + mb * mb).sqrt();
        let out = vec![
            V::new(eb, k * 0.6, 0.0, k * 0.8),
            V::new(sqrt_shat - eb, -k * 0.6, 0.0, -k * 0.8),
        ];
        let sc = integ.scratch();
        integ.build_frames(sc, &point, &out);
        let event = ProtonEvent {
            weight: 1.0,
            x: [x1, x2],
            group_scales: Vec::new(),
            group_rewgt: Vec::new(),
            group_records: Vec::new(),
            group_histories: Vec::new(),
            group_pairing_weights: Vec::new(),
            group_pairing_masks: Vec::new(),
            lab: sc.lab_buf.borrow().clone(),
            cm: sc.cm_buf.borrow().clone(),
        };
        let conserved = |rec: &[V]| {
            let into = rec[0] + rec[1];
            let outof = rec[2] + rec[3];
            for c in 0..4 {
                let (a, b) = (components(&into)[c], components(&outof)[c]);
                assert!(
                    (a - b).abs() < 1e-9 * sqrt_shat,
                    "component {c}: {a} vs {b}"
                );
            }
        };

        let direct = integ.record_momenta(&event, BeamOrdering::Direct);
        assert!(
            (direct[0].e() / (x1 * e1) - 1.0).abs() < 1e-12,
            "massless beam 1 anchors"
        );
        assert!(direct[0].m2().abs() < 1e-6 * sqrt_shat * sqrt_shat);
        assert!((direct[1].m2() / (mb * mb) - 1.0).abs() < 1e-6);
        assert!(
            (direct[1].e() / (x2 * e2) - 1.0).abs() > 1e-5,
            "the massive parton is not at x₂E₂: {} against {}",
            direct[1].e(),
            x2 * e2
        );
        conserved(&direct);

        let exchanged = integ.record_momenta(&event, BeamOrdering::Exchanged);
        assert!(
            (exchanged[1].e() / (x1 * e2) - 1.0).abs() < 1e-12,
            "massless beam 2 anchors, at the gluon's own fraction"
        );
        // Rotated, then boosted along z: every outgoing rapidity is the sampled
        // partonic one reversed, plus one common shift.
        let shifts: Vec<f64> = exchanged[2..]
            .iter()
            .zip(&event.cm[2..])
            .map(|(p, q)| {
                assert_eq!(p.px(), q.px(), "the rotation keeps p_x");
                rapidity(p) + rapidity(q)
            })
            .collect();
        assert!((shifts[0] - shifts[1]).abs() < 1e-10, "{shifts:?}");
        assert!(
            (exchanged[0].m2() / (mb * mb) - 1.0).abs() < 1e-6,
            "b on beam 1"
        );
        assert!(exchanged[1].m2().abs() < 1e-6 * sqrt_shat * sqrt_shat);
        assert!(exchanged[0].pz() > 0.0 && exchanged[1].pz() < 0.0);
        conserved(&exchanged);
    }

    /// The matrix element at massive incoming momenta, helicity by helicity,
    /// against MadGraph's standalone `SMATRIXHEL` (its `IDEN` and
    /// `HELAVGFACTOR` taken back out, so each entry is one helicity's
    /// colour-summed `|M|²`) at the
    /// same partonic-CM points: the beams built by `mom2cx` at `MB = 4.7` and at
    /// `sm-c_mass`'s `MC = 1.55`, the outgoing pair by `mom2cx` at three angles,
    /// from just above threshold to far above it. `g b > z b` puts a massive and
    /// a massless parton on the beams.
    ///
    /// Per-helicity `|M|²` is colour-summed and blind to a global phase per
    /// helicity; the per-diagram and per-flow complex values at massive incoming
    /// spinors are the banked amplitude tables' (`bbx_to_h_identity`,
    /// `tata_to_ttx_tensor4f`, `bbx_to_ccx_emmm_qcd0`).
    #[test]
    fn massive_incoming_helicity_amplitudes_match_madgraph_standalone() {
        let tables: serde_json::Value = serde_json::from_str(include_str!(
            "../tests/data/massive_incoming_standalone.json"
        ))
        .expect("standalone table");
        let mut checked = 0;
        for (name, table) in tables.as_object().expect("rows") {
            let model = match table["model"].as_str() {
                Some("sm") => sm_model(SMRestrict::Default),
                Some("sm-c_mass") => sm_model(SMRestrict::CMass),
                other => panic!("model {other:?}"),
            };
            let evaluated = EvaluatedModel::from_model(model.clone());
            let process = table["process"].as_str().expect("process");
            let sets: Vec<DiagramSet> = enumerate(process, &model)
                .into_iter()
                .filter(|s| !s.diagrams.is_empty())
                .collect();
            assert_eq!(sets.len(), 1, "{name}: one subprocess");
            let evaluator = AmplitudeEvaluator::compile(&sets[0], &model).expect("compile");
            let bound = BoundAmplitude::<f64>::bind(&evaluator, &evaluated);
            let mut scratch = bound.scratch_space();
            let mg_hels: Vec<Vec<i64>> = table["helicities"]
                .as_array()
                .expect("helicities")
                .iter()
                .map(|h| {
                    h.as_array()
                        .unwrap()
                        .iter()
                        .map(|x| x.as_i64().unwrap())
                        .collect()
                })
                .collect();
            let slot: Vec<usize> = evaluator
                .helicities()
                .iter()
                .map(|h| {
                    let h: Vec<i64> = h.iter().map(|&x| i64::from(x)).collect();
                    mg_hels
                        .iter()
                        .position(|g| *g == h)
                        .expect("a MadGraph helicity")
                })
                .collect();
            let mut hel_m2 = vec![0.0; evaluator.helicities().len()];
            let mut worst = 0.0f64;
            for point in table["points"].as_array().expect("points") {
                let momenta: Vec<V> = point["momenta"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| {
                        let c: Vec<f64> = p
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|x| x.as_f64().unwrap())
                            .collect();
                        V::new(c[0], c[1], c[2], c[3])
                    })
                    .collect();
                let mg_hel: Vec<f64> = point["hel_m2"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_f64().unwrap())
                    .collect();
                let mg_total = point["m2"].as_f64().unwrap();
                bound.eval_hel_m2(&momenta, &mut scratch, &mut hel_m2);
                let total = bound.eval_m2(&momenta, &mut scratch);
                worst = worst.max((total / mg_total - 1.0).abs());
                let scale = mg_hel.iter().copied().fold(0.0, f64::max);
                for (c, &i) in slot.iter().enumerate() {
                    worst = worst.max((hel_m2[c] - mg_hel[i]).abs() / scale);
                }
                let covered: f64 = slot.iter().map(|&i| mg_hel[i]).sum();
                assert!(
                    (covered / mg_total - 1.0).abs() < 1e-12,
                    "{name}: a MadGraph helicity this evaluator lacks carries weight"
                );
                checked += 1;
            }
            eprintln!("{name}: worst relative deviation {worst:.2e}");
            assert!(worst < 1e-10, "{name}: {worst:e}");
        }
        assert_eq!(checked, 30);
    }

    /// Subprocesses whose incoming masses differ cannot share one decomposition:
    /// its groups share the partonic-frame beams, the flux and the threshold.
    #[test]
    fn unequal_incoming_masses_are_refused_in_one_decomposition() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let mut sets = enumerate("u u~ > mu+ mu-", &m);
        sets.extend(enumerate("b b~ > mu+ mu-", &m));
        let refused = derive_flavor_groups(sets, &m, &evaluated, &massive_parton_card());
        assert!(
            matches!(refused, Err(ProtonError::UnequalInitialMasses { .. })),
            "{:?}",
            refused.err()
        );
    }

    mod calibration_terms;
    mod lane_values;
}

/// Both integrands are shared, not copied, across a parallel integration: the
/// closure a VEGAS chunk runs holds `&integrand` and must be `Sync`. That is a
/// property of the *type*, so it is asserted on the type — a field that
/// reintroduced interior mutability outside the per-thread scratch would fail
/// here rather than at the call site that eventually needed it.
#[cfg(test)]
mod thread_safety {
    fn assert_sync<T: Sync>() {}

    #[test]
    fn the_integrands_are_shareable() {
        assert_sync::<super::ProtonIntegrand<'static>>();
        assert_sync::<crate::hadronic::FixedBeamIntegrand<'static>>();
    }
}

/// The straight-line per-point helpers evaluated on a four-lane pack whose lanes
/// all differ, against the `f64` evaluation of each lane, to the vector
/// `powf`/`exp`/`ln`'s error ([`MAP_REL`]). A lane reading another lane's value
/// — a branch on a sampled value (`PartialOrd` on a pack compares the lanes in
/// order), or a value collapsed to one lane through a scalar conversion —
/// differs at order one.
#[cfg(test)]
mod lane_tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::helas::eval::LaneField;
    use crate::helas::repr::lanewise::Lanewise;
    use crate::lane_close::assert_rel;
    use crate::ufo::sm::{sm_model, SMRestrict};

    /// A lane outer point or τ draw against the scalar one, relative: `powf` and
    /// `exp` build τ and the momentum fractions. Largest difference measured:
    /// 2.4e-15.
    const MAP_REL: f64 = 1e-13;

    type L = LaneField<4>;

    /// Massless partons are never below threshold; massive ones are refused at
    /// and below `m₁ + m₂`, and a refused lane holds the filler `1`, which is
    /// finite.
    #[test]
    fn inverse_flux_lanes_match_scalar() {
        let cases: [([f64; 2], [f64; 4]); 4] = [
            ([0.0, 0.0], [91.0, 13000.0, 0.5, 2.0]),
            ([4.7, 4.7], [9.4, 9.5, 9.0, 300.0]),
            ([4.7, 4.7], [1.0, 9.4, 2.0, 9.39]),
            ([173.0, 0.0], [173.0, 173.5, 2000.0, 100.0]),
        ];
        for (masses, roots) in cases {
            let (open, flux) = inverse_flux_value(masses, LaneField::<4>::from_array(roots));
            let flux = flux.to_array();
            for k in 0..4 {
                let (want_open, want) = inverse_flux_value(masses, roots[k]);
                assert_eq!(
                    open.lane(k),
                    want_open,
                    "masses {masses:?}, sqrt_shat {}",
                    roots[k]
                );
                if want_open {
                    assert_eq!(flux[k].to_bits(), want.to_bits(), "lane {k}");
                } else {
                    assert_eq!(flux[k], 1.0, "the filler, lane {k}");
                }
            }
        }
    }

    fn assert_lanes(got: L, want: impl Fn(usize) -> f64, what: &str) {
        for (k, g) in got.to_array().into_iter().enumerate() {
            assert_rel(g, want(k), MAP_REL, format_args!("{what}, lane {k}"));
        }
    }

    fn assert_vectors(got: &[LorentzVector<L>], want: impl Fn(usize) -> Vec<V>, what: &str) {
        for k in 0..4 {
            let want = want(k);
            assert_eq!(got.len(), want.len(), "{what}: leg count");
            for (i, (g, w)) in got.iter().zip(&want).enumerate() {
                for (c, (gc, wc)) in components(g).into_iter().zip(components(w)).enumerate() {
                    assert_eq!(
                        gc.to_array()[k].to_bits(),
                        wc.to_bits(),
                        "{what}, leg {i} component {c}, lane {k}"
                    );
                }
            }
        }
    }

    fn lane_vectors(per_lane: &[[V; 4]]) -> Vec<LorentzVector<L>> {
        per_lane
            .iter()
            .map(|lanes| {
                let comp =
                    |c: usize| L::from_array(std::array::from_fn(|k| components(&lanes[k])[c]));
                LorentzVector::new(comp(0), comp(1), comp(2), comp(3))
            })
            .collect()
    }

    const U0: [f64; 4] = [0.013, 0.37, 0.61, 0.994];
    const U1: [f64; 4] = [0.82, 0.04, 0.5, 0.29];
    const TAU_MIN: f64 = 1.7e-5;
    const TAU_MAX: f64 = 0.83;
    const S_HAD: f64 = 13_000.0 * 13_000.0;

    #[test]
    fn outer_map_lanes_match_scalar() {
        let u0 = L::from_array(U0);
        let u1 = L::from_array(U1);
        let (tmin, tmax) = (L::from_array([TAU_MIN; 4]), L::from_array([TAU_MAX; 4]));
        let tau = log_tau(tmin, tmax, u0);
        assert_lanes(tau, |k| log_tau(TAU_MIN, TAU_MAX, U0[k]), "log_tau");

        let (tau_inv, d_inv) = inverse_square_tau(tmin, tmax, u0);
        assert_lanes(
            tau_inv,
            |k| inverse_square_tau(TAU_MIN, TAU_MAX, U0[k]).0,
            "inverse-square tau",
        );
        assert_lanes(
            d_inv,
            |k| inverse_square_tau(TAU_MIN, TAU_MAX, U0[k]).1,
            "inverse-square dtau/du/tau",
        );

        let s = L::from_array([S_HAD; 4]);
        let d = L::from_array([4.1, 0.3, 7.7, 1.9]);
        for (fixed, name) in [(false, "drawn tau"), (true, "fixed tau")] {
            let m = outer_point(tau, (!fixed).then_some(d), u1, s);
            let want = |k: usize| {
                let tau = log_tau(TAU_MIN, TAU_MAX, U0[k]);
                outer_point(tau, (!fixed).then_some(d.to_array()[k]), U1[k], S_HAD)
            };
            assert_lanes(m.x1, |k| want(k).x1, &format!("{name}: x1"));
            assert_lanes(m.x2, |k| want(k).x2, &format!("{name}: x2"));
            assert_lanes(
                m.sqrt_shat,
                |k| want(k).sqrt_shat,
                &format!("{name}: sqrt_shat"),
            );
            assert_lanes(m.jac, |k| want(k).jac, &format!("{name}: jac"));
        }
    }

    #[test]
    fn tau_mixture_density_lanes_match_scalar() {
        let mix = TauMixture::from_counts(
            3,
            vec![((91.1876, 2.4952), 2), ((125.0, 0.00407), 1)],
            S_HAD,
            TAU_MIN,
            TAU_MAX,
        )
        .expect("a pole in range");
        let taus: [f64; 4] = std::array::from_fn(|k| log_tau(TAU_MIN, TAU_MAX, U0[k]));
        assert_lanes(
            mix.density(L::from_array(taus)),
            |k| mix.density(taus[k]),
            "mixture density",
        );
    }

    /// Lanes in the log component, in each of three poles' segments and in the
    /// last pole's rounding remainder, beside packs that all draw from one
    /// component. The segments are the log map's `[0, 0.2)`, then `[0.2, 0.4)`,
    /// `[0.4, 0.6)` and `[0.6, 1)`.
    #[test]
    fn tau_mixture_draw_lanes_match_scalar() {
        let (s, tau_min, tau_max) = (1e8f64, 1e-4f64, 1e-2f64);
        let line = |tau0: f64, w: f64| {
            let mass = (tau0 * s).sqrt();
            (mass, w * s / mass)
        };
        let (a, m, b) = (line(1e-3, 5e-5), line(3e-3, 1.5e-4), line(8e-3, 4e-4));
        let mix = TauMixture::from_counts(1, vec![(a, 1), (m, 1), (b, 2)], s, tau_min, tau_max)
            .expect("every pole is in range");
        for u0 in [
            [0.1, 0.3, 0.5, 0.9],
            [0.25, 0.39, 0.41, 0.61],
            [0.0, 0.05, 0.15, 0.1999],
            [0.21, 0.22, 0.3, 0.35],
            [0.6, 0.7, 0.99, 1.0 - 1e-17],
        ] {
            let (tau, jac) = mix.draw(L::from_array(u0));
            assert_lanes(tau, |k| mix.draw(u0[k]).0, &format!("tau at {u0:?}"));
            assert_lanes(jac, |k| mix.draw(u0[k]).1, &format!("(dτ/du)/τ at {u0:?}"));
        }
    }

    #[test]
    fn frames_lanes_match_scalar() {
        let x1 = [0.31, 0.0042, 0.77, 0.05];
        let x2 = [0.012, 0.66, 0.2, 0.05];
        let sqrt_shat: [f64; 4] = std::array::from_fn(|k| (x1[k] * x2[k] * S_HAD).sqrt());
        let lanes_x = [L::from_array(x1), L::from_array(x2)];
        let lanes_sqrt_shat = L::from_array(sqrt_shat);
        // Two outgoing legs per lane, back to back in the partonic frame at
        // lane-dependent angles, so every component differs across the lanes.
        let outgoing: Vec<[V; 4]> = (0..2)
            .map(|leg| {
                std::array::from_fn(|k| {
                    let (e, th, ph) = (sqrt_shat[k] / 2.0, 0.3 + 0.6 * k as f64, 1.1 * k as f64);
                    let sign = if leg == 0 { 1.0 } else { -1.0 };
                    V::new(
                        e,
                        sign * e * th.sin() * ph.cos(),
                        sign * e * th.sin() * ph.sin(),
                        sign * e * th.cos(),
                    )
                })
            })
            .collect();
        let lane_out = lane_vectors(&outgoing);
        for (energies, masses) in [
            ([6500.0, 6500.0], [0.0, 0.0]),
            ([6500.0, 4000.0], [0.0, 0.0]),
            ([6500.0, 4000.0], [4.7, 0.938]),
        ] {
            let what = format!("beams {energies:?}, masses {masses:?}");
            let massless = masses == [0.0, 0.0];
            let beams = partonic_beams(lanes_sqrt_shat, masses);
            assert_vectors(
                &beams,
                |k| partonic_beams(sqrt_shat[k], masses).to_vec(),
                &format!("{what}: partonic beams"),
            );

            let mut cm = beams.to_vec();
            cm.extend_from_slice(&lane_out);
            let scalar_cm = |k: usize| {
                let mut cm = partonic_beams(sqrt_shat[k], masses).to_vec();
                cm.extend(outgoing.iter().map(|leg| leg[k]));
                cm
            };

            let mut lab = Vec::new();
            lab_frame_into(lanes_x, energies, massless, &cm[..2], &cm[2..], &mut lab);
            assert_vectors(
                &lab,
                |k| {
                    let cm = scalar_cm(k);
                    let mut lab = Vec::new();
                    lab_frame_into(
                        [x1[k], x2[k]],
                        energies,
                        massless,
                        &cm[..2],
                        &cm[2..],
                        &mut lab,
                    );
                    lab
                },
                &format!("{what}: lab frame"),
            );

            let mut exchanged = Vec::new();
            exchanged_lab_frame_into(lanes_x, energies, massless, &cm, &mut exchanged);
            assert_vectors(
                &exchanged,
                |k| {
                    let mut out = Vec::new();
                    exchanged_lab_frame_into(
                        [x1[k], x2[k]],
                        energies,
                        massless,
                        &scalar_cm(k),
                        &mut out,
                    );
                    out
                },
                &format!("{what}: exchanged lab frame"),
            );
        }
    }

    #[test]
    fn luminosity_rows_lanes_match_scalar() {
        let m = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card = parse_proc_card("generate p p > e+ e- j", &ParsingOptions::default())
            .expect("proc card");
        let sets = generate_from_proc_card(&card, &m).expect("enumeration");
        let groups = derive_flavor_groups(sets, &m, &evaluated, &RunCard::default())
            .expect("flavour groups");
        // Per lane, two flavour rows whose every slot differs from the others'.
        let row = |beam: usize, k: usize| -> FlavorRow {
            std::array::from_fn(|i| 0.01 + 0.13 * i as f64 + 0.71 * beam as f64 + 0.037 * k as f64)
        };
        let lane_row = |beam: usize| -> FlavorRow<L> {
            std::array::from_fn(|i| L::from_array(std::array::from_fn(|k| row(beam, k)[i])))
        };
        let lane_rows = [lane_row(0), lane_row(1)];
        for (gi, g) in groups.groups().iter().enumerate() {
            let n = g.members().len();
            let rewgt: Vec<[f64; 4]> = (0..n)
                .map(|i| std::array::from_fn(|k| 0.5 + 0.11 * i as f64 + 0.23 * k as f64))
                .collect();
            let lane_rewgt: Vec<L> = rewgt.iter().map(|r| L::from_array(*r)).collect();
            let scalar_rewgt = |k: usize| -> Vec<f64> { rewgt.iter().map(|r| r[k]).collect() };
            for ordering in [BeamOrdering::Direct, BeamOrdering::Exchanged] {
                let what = format!("group {gi}, {ordering:?}");
                assert_lanes(
                    term_luminosity(g, &lane_rows, ordering, None),
                    |k| term_luminosity(g, &[row(0, k), row(1, k)], ordering, None),
                    &format!("{what}: unweighted"),
                );
                assert_lanes(
                    term_luminosity(g, &lane_rows, ordering, Some(&lane_rewgt)),
                    |k| {
                        term_luminosity(
                            g,
                            &[row(0, k), row(1, k)],
                            ordering,
                            Some(&scalar_rewgt(k)),
                        )
                    },
                    &format!("{what}: reweighted"),
                );
            }
            for (i, f) in g.mirrored_rewgts(&lane_rewgt).into_iter().enumerate() {
                assert_lanes(
                    f,
                    |k| g.mirrored_rewgts(&scalar_rewgt(k))[i],
                    &format!("group {gi}: mirrored rewgt {i}"),
                );
            }
        }
    }
    fn masks(m: <L as Lanewise>::Mask) -> [bool; 4] {
        std::array::from_fn(|k| m.lane(k))
    }

    /// Lanes with a positive finite leg, a zero-energy one, a negative-energy one
    /// and one with a non-finite component: each lane's verdict is the scalar's.
    #[test]
    fn physical_outgoing_per_lane_is_the_scalar_verdict() {
        let cases = [
            [
                V::new(5.0, 1.0, 2.0, 3.0),
                V::new(0.0, 0.0, 0.0, 0.0),
                V::new(-1.0, 0.0, 0.0, 1.0),
                V::new(4.0, f64::NAN, 0.0, 1.0),
            ],
            [
                V::new(f64::INFINITY, 0.0, 0.0, 1.0),
                V::new(1e-300, 0.0, 0.0, 0.0),
                V::new(3.0, 0.0, f64::NEG_INFINITY, 0.0),
                V::new(-0.0, 1.0, 1.0, 1.0),
            ],
        ];
        for lanes in cases {
            let packed = lane_vectors(&[lanes]);
            let got = masks(physical_outgoing(&packed[0]));
            let want: [bool; 4] = std::array::from_fn(|k| physical_outgoing(&lanes[k]));
            assert_eq!(got, want, "{lanes:?}");
            assert!(want.contains(&true) && want.contains(&false));
        }
    }

    /// Pairing words, zero and not, in both orderings: each lane's indicator is
    /// the scalar's.
    #[test]
    fn cut_indicators_per_lane_are_the_scalar_indicators() {
        type B = <L as Lanewise>::Bits<u64>;
        let direct = [0u64, 1, 0b1010, 0];
        let mirrored = [0u64, 0, 4, 1 << 63];
        let got = cut_indicators::<L>([B::from_lanes(&direct), B::from_lanes(&mirrored)]);
        for k in 0..4 {
            let want = cut_indicators::<f64>([direct[k], mirrored[k]]);
            assert_eq!([got[0].lane(k), got[1].lane(k)], want, "lane {k}");
        }
    }

    /// Each lane's luminosities zeroed where its own ordering is cut.
    #[test]
    fn cut_luminosities_per_lane_are_the_scalar_luminosities() {
        let direct = [1.5, -0.0, 2.25e-3, 7.0];
        let mirrored = [0.5, 3.0, 0.0, 1e-200];
        let pass = [[true, false], [false, true], [true, true], [false, false]];
        let m = |o: usize| {
            <L as Lanewise>::Mask::from_lanes(&std::array::from_fn::<bool, 4, _>(|k| pass[k][o]))
        };
        let got = cut_ordering_luminosities::<L>(
            [m(0), m(1)],
            [L::from_array(direct), L::from_array(mirrored)],
        );
        for (o, g) in got.into_iter().enumerate() {
            assert_lanes(
                g,
                |k| cut_ordering_luminosities::<f64>(pass[k], [direct[k], mirrored[k]])[o],
                &format!("ordering {o}"),
            );
        }
    }

    /// The group term with and without pairing weights, over lanes with zero
    /// luminosity (where `|M|²` is not read) and lanes with weight: each lane is
    /// the scalar term, and a batch of zero-luminosity lanes never reads `|M|²`.
    #[test]
    fn group_term_value_per_lane_is_the_scalar_term() {
        let direct = [0.0, 1.5, 0.0, 2.0e-3];
        let mirrored = [0.0, 0.25, 3.0, -0.0];
        let wd = [0.3, 1.0, 0.0, 0.75];
        let wm = [0.7, 0.0, 1.0, 0.5];
        let m2 = [11.0, 2.5e-6, 4.0, 9.0e3];
        let avg = 1.0 / 256.0;
        for weighted in [false, true] {
            let weights = weighted.then(|| [L::from_array(wd), L::from_array(wm)]);
            let got = group_term_value(
                avg,
                [L::from_array(direct), L::from_array(mirrored)],
                weights,
                || L::from_array(m2),
            );
            assert_lanes(
                got,
                |k| {
                    group_term_value(
                        avg,
                        [direct[k], mirrored[k]],
                        weighted.then_some([wd[k], wm[k]]),
                        || m2[k],
                    )
                },
                &format!("weighted {weighted}"),
            );
        }
        let read = std::cell::Cell::new(false);
        let zero = group_term_value(
            avg,
            [L::from_array([0.0; 4]), L::from_array([-0.0; 4])],
            None,
            || {
                read.set(true);
                L::from_array(m2)
            },
        );
        assert!(!read.get(), "|M|^2 read on a batch with no luminosity");
        assert_lanes(zero, |_| 0.0, "all-dead batch");
    }
}

//! Leading-order cross-section integrands built from the compiled helicity
//! amplitude ([`crate::helas::eval`]), the run-card cut filter ([`crate::cuts`]),
//! and the VEGAS integrator ([`crate::vegas`]).
//!
//! [`FixedBeamIntegrand`] covers fixed-energy partonic beams (`lpp = 0`): an
//! arbitrary MG-validated process with no PDF convolution over any final-state
//! multiplicity, sampled with flat RAMBO or — once
//! [`FixedBeamIntegrand::use_multichannel`] has run — a resonance-aware
//! multichannel map, one channel per MadGraph configuration, that resolves
//! Breit–Wigner peaks. Proton beams
//! (`lpp = 1`) are [`crate::proton`]'s flavour-group path, which shares this
//! module's subprocess compilation, scale prescription and averaging factors.
//!
//! The initial-state flux and spin×colour averaging factors are derived per
//! process from its incoming legs ([`initial_spin_color_average`]).
//!
//! # Frames
//!
//! A matrix element is evaluated in the **partonic CM** with the beams along
//! ±z — the frame the helicity-pruned [`BoundAmplitude::eval_m2`] requires — where
//! `|M|²` is a Lorentz invariant. A cut filter operates in the **lab frame**,
//! whose rapidity/pT observables are not z-boost invariant. Some per-event scales
//! are not invariant either ([`ScaleEvent::incoming`]): the proton integrand
//! clusters in the partonic CM, as MadEvent does, and evaluates the closed-form
//! choices in the lab frame.

use std::borrow::Borrow;
use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use rand::SeedableRng;
use thiserror::Error;
use thread_local::ThreadLocal;

use crate::artifact::{ChannelSampler, SamplerTopology};
use crate::budget::adapt::Adapt;
use crate::budget::{integrate_channels, BlockAllocation, Budget, ConvergenceReport, StopSignal};
use crate::coupling::alphas::{AlphaSError, AlphaSSource};
use crate::coupling::cluster::configs::{derive_channels, DerivedChannels};
use crate::coupling::cluster::graph::{ChannelSet, ColorTable, MergeTablesByOrder};
use crate::coupling::cluster::kt::ClusterFailure;
use crate::coupling::cluster::rewgt::{RewgtHistory, RewgtSettings};
use crate::coupling::cluster::setclscales::ScaleRefusal;
use crate::coupling::scales::{
    ClosedForms, ClusterHistory, ClusterInput, EventScales, LaneScales, MatchedRecord, MemoRole,
    ScaleChoice, ScaleError, ScaleEvent,
};
use crate::cuts::{CutError, Cuts, ExternalLeg};
use crate::diagrams::diagram::Diagram;
use crate::diagrams::{DiagramError, DiagramSet};
use crate::helas::eval::{
    config_groups, AmplitudeEvaluator, BoundAmplitude, LaneField, LaneScaleAware, Lanes,
    ScaleAwareAmplitude, ScratchSpace, SupportedLanes,
};
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::Real;
use crate::lhef::build::scalup;
use crate::lhef::resonance::SubprocessResonances;
use crate::onshell::OnShellVeto;
use crate::pairing::{BoundPairings, PairingAmplitudes, PairingSplit};
use crate::pdf::grid::AlphaSInfo;
use crate::phasespace::beams;
use crate::phasespace::maps::{MapChoices, MapOptions, ProcessShape};
use crate::phasespace::rng::{SubStream, SCALE_DRAW_STREAM_BASE};
use crate::phasespace::{
    floored_alphas, identical_particle_factor, AlphaAdaptation, Channel, Combiner, DiagramChannel,
    LaneCombiner, MultiChannel, PhaseSpaceMap, PhaseSpacePoint, RamboChannel, DEFAULT_ALPHA_FLOOR,
    GEV2_TO_PB,
};
use crate::progress;
use crate::proton::SampledPointFault;
use crate::runcard::{RunCard, RunCardError};
use crate::sampler::CoordRole;
use crate::select::select_index;
use crate::support::{CensusCell, PointCensus};
use crate::ufo::{EvaluatedModel, UFOModel};
use crate::unweight::ChannelIntegrand;
use crate::vegas::{
    chi2_per_dof_about, GridRule, IterationCombination, LaneWidth, VegasConfig, VegasGrid,
    VegasResult,
};

type V = LorentzVector<f64>;

pub(crate) const VEGAS_NBINS: usize = crate::vegas::DEFAULT_NBINS;
pub(crate) const VEGAS_ALPHA: f64 = 1.5;

/// Grid-damping exponent used once a resonance-aware multichannel map is
/// installed, in place of the [`VEGAS_ALPHA`] Lepage recommends for a raw
/// integrand.
///
/// Lepage's `1.5` assumes the grid must *discover* the integrand's structure. A
/// converged multichannel map has already flattened the peaks it knows about, so
/// what remains in the unit hypercube is close to featureless and the per-bin `f²`
/// statistics are dominated by sampling noise. At `1.5` the refinement amplifies
/// that noise: the grid concentrates into a spurious bin, later iterations sample
/// a narrow region where the integrand is smooth and so report a small integral
/// with a small variance, and under a `1/σ²` combination those confident, wrong
/// iterations dominate the result. Measured on `e+ e- > mu+ mu- ta+ ta-`
/// (25 channels) with iterations combined by `1/σ²`, `1.5` collapses one seed in
/// five to 36% of the banked sigma with `chi2/dof ≈ 580`, while `0.5` is stable
/// across every seed *and* halves the error — the grid still absorbing the
/// residual structure the channel maps do not cover. Under the default unweighted
/// combination ([`crate::vegas::IterationCombination`]) the
/// value has not been re-measured.
pub(crate) const VEGAS_ALPHA_MAPPED: f64 = 0.5;

/// RNG substream index the multichannel α-adaptation survey draws on, kept distinct
/// from the VEGAS integration substreams so the survey and the integral neither
/// share nor correlate their sampling sequences.
const MULTICHANNEL_ADAPT_STREAM: u64 = 0xA1FA_5EED;

/// First `ChaCha8Rng` stream id of the per-channel integrations, offset by the
/// channel index. Channel `j` draws from stream `CHANNEL_STREAM_BASE + j`, so the
/// terms of the channel-split estimator sample structurally independent sequences
/// under one seed and each replays on its own.
pub(crate) const CHANNEL_STREAM_BASE: u64 = 0xC7A0_0000;

/// RNG seed and draw budget for the setup-time probe that resolves a dynamic scale
/// once before integration begins.
pub(crate) const SCALE_PROBE_SEED: u64 = 0x5CA1_E9E0;
pub(crate) const SCALE_PROBE_DRAWS: usize = 64;

/// Fewest probe points below the factorisation floor, with none above it, that
/// the setup probe refuses a card on ([`HadronicError::FactorisationScaleBelowFloor`]).
/// A quarter of the draws: a card whose cuts or matching reject most of what the
/// probe reaches leaves too few points to say anything about where its support
/// lies, and is integrated instead, as MadGraph integrates every card.
pub(crate) const SCALE_PROBE_MIN_FLOOR: usize = SCALE_PROBE_DRAWS / 4;

/// What the setup scale probe found on the cut-passing points it drew, and the
/// verdict it reaches: only points below the factorisation floor are evidence
/// for the floor's refusal, and fewer than [`SCALE_PROBE_MIN_FLOOR`] of them is
/// too little to refuse on. A point vetoed by `xqcut`, or met on degenerate
/// momenta, says nothing about the floor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScaleProbeTally {
    below_floor: usize,
    jet_cut: usize,
    degenerate: usize,
}

impl ScaleProbeTally {
    /// One cut-passing probe point whose scales vetoed it.
    pub(crate) fn record(&mut self, veto: ScaleVeto) {
        match veto {
            ScaleVeto::FactorisationFloor => self.below_floor += 1,
            ScaleVeto::JetCut => self.jet_cut += 1,
            ScaleVeto::Degenerate => self.degenerate += 1,
        }
    }

    /// The probe's verdict once no drawn point resolved a scale.
    pub(crate) fn verdict(&self) -> Result<(), HadronicError> {
        tracing::debug!(
            below_floor = self.below_floor,
            jet_cut = self.jet_cut,
            degenerate = self.degenerate,
            draws = SCALE_PROBE_DRAWS,
            "no scale probe point resolved a scale"
        );
        if self.below_floor >= SCALE_PROBE_MIN_FLOOR {
            return Err(HadronicError::FactorisationScaleBelowFloor {
                below_floor: self.below_floor,
                draws: SCALE_PROBE_DRAWS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum HadronicError {
    #[error("diagram enumeration failed: {0}")]
    Diagram(#[from] DiagramError),
    #[error("cut compilation failed: {0}")]
    Cut(#[from] CutError),
    #[error("amplitude compilation failed: {0}")]
    Compile(String),
    #[error("proc card generated no non-empty subprocess")]
    NoSubprocess,
    #[error(
        "fixed-energy beams require every subprocess to share the same external \
         particle content, but the generated subprocesses differ"
    )]
    InconsistentExternals,
    #[error(
        "the subprocesses of this fixed-energy card average over different numbers of \
         initial-state helicities ({first} against {other}), so no single initial-state \
         average covers their sum"
    )]
    InconsistentSpinAverage { first: f64, other: f64 },
    #[error(
        "{process} polarizes the massive leg '{particle}', so its squared amplitude depends \
         on the frame it is evaluated in, and the run card's me_frame names frame_id \
         {frame_id}; only MadGraph's default, the partonic centre of mass (me_frame = 1, 2; \
         frame_id 6), is supported"
    )]
    PolarizedFrame {
        process: String,
        particle: String,
        frame_id: i64,
    },
    #[error("run card: {0}")]
    RunCard(#[from] RunCardError),
    #[error("run card scale prescription: {0}")]
    Scale(#[from] ScaleError),
    #[error("running strong coupling: {0}")]
    AlphaS(#[from] AlphaSError),
    #[error("parameter card supplies no strong coupling to run from")]
    MissingAlphaS,
    #[error("channel forests for the clustering scale: {0}")]
    Channels(#[from] crate::coupling::cluster::configs::ConfigError),
    #[error(
        "{below_floor} of the {draws} points the setup probe drew passed the cuts with a \
         factorisation scale below the 2 GeV floor a parton density is fitted down to, and none \
         passed above it, so the scale prescription puts the support of this card below the \
         floor and the cross section it asks for is zero by construction"
    )]
    FactorisationScaleBelowFloor { below_floor: usize, draws: usize },
    #[error(
        "the decaying particle (PDG {pdg}) has pole mass {mass} GeV: a decay needs a massive \
         particle to have a rest frame to decay in"
    )]
    MasslessDecay { pdg: i32, mass: f64 },
}

/// The run card's per-event scale prescription, bound to one process.
///
/// Holds the compiled [`ScaleChoice`], the channel forests its clustering branch
/// consults, and the running coupling that turns `μR` into `αs(μR)`.
///
/// The coupling is constructed only on request, which is what lets a caller that
/// has no use for one run regardless of the label: `coupling::alphas` refuses a
/// `pdlabel` whose `αs` MadGraph delegates to LHAPDF, and only a caller holding
/// that set's tabulation can resolve it.
#[derive(Clone, Debug)]
pub struct EventScaleSource {
    kind: ScaleSourceKind,
    alpha_s: Option<AlphaSSource>,
    /// Whether the card's single-diagram enhancement weights an integration
    /// configuration by its squared amplitude alone: the
    /// [`configurations_weighted_by_amp2`] rule, which
    /// [`compile_configuration_weights`] applies to the draw itself.
    amp2_configuration_weights: bool,
}

#[derive(Clone, Debug)]
enum ScaleSourceKind {
    /// Every scale is a constant, so no event kinematics are read at all.
    Constant(EventScales),
    PerEvent {
        choice: ScaleChoice,
        /// One entry per subprocess whose diagrams a sampling channel can be
        /// drawn from — a single entry for a fixed-beam run, one per flavour
        /// group for a hadronic one. `None` for a prescription whose dynamic
        /// value is one of `setscales.f`'s closed forms, which read no merge
        /// graph.
        channels: Option<Box<[Channels]>>,
    },
}

/// Which sampling channel a phase-space point was drawn from, in the terms the
/// scale prescription reads it.
///
/// The cluster scale is a function of the event **and** of the channel being
/// integrated, so a point carries the channel that produced it all the way to
/// [`EventScaleSource::scales`]. A sampling channel is one integration
/// configuration of one subprocess, which is exactly the pair below.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SampledChannel {
    /// Which channel set the draw belongs to: the flavour group on a hadronic
    /// run, and `0` wherever one subprocess supplies every channel.
    pub group: usize,
    /// The channel within that set, indexed from zero in the order its channel
    /// forests were derived.
    pub channel: usize,
}

impl SampledChannel {
    /// The `channel`-th channel of the only channel set — a fixed-beam run,
    /// where one subprocess supplies every channel.
    pub(crate) fn sole(channel: usize) -> Self {
        SampledChannel { group: 0, channel }
    }
}

/// The clustering's static side of one subprocess.
#[derive(Clone, Debug)]
pub struct Channels {
    derived: DerivedChannels,
    colors: ColorTable,
    /// The merge lookup each coupling order clusters against, hoisted out of the
    /// per-event path: it is a function of the channel forests and the order
    /// alone, and every event of a channel asks for the same one.
    tables: MergeTablesByOrder,
}

impl Channels {
    pub(crate) fn input(&self, this_config: usize) -> ClusterInput<'_> {
        ClusterInput {
            set: &self.derived.set,
            colors: &self.colors,
            this_config,
            iproc: 1,
            tables: Some(self.tables.of(this_config)),
        }
    }

    /// The colour table the clustering and the matched reweighting read codes
    /// through.
    pub(crate) fn colors(&self) -> &ColorTable {
        &self.colors
    }

    /// The integration channel (from `1`) a point drawn from sampling channel
    /// `channel` was generated in.
    ///
    /// The sampling channels and the channel forests are one per configuration of
    /// MadGraph's channel mapping and are built from the same diagram slice, so
    /// the two numberings are the same one shifted by the Fortran origin.
    pub(crate) fn config_of_channel(&self, channel: usize) -> usize {
        assert!(
            channel < self.len(),
            "a point was drawn in channel {channel} of {}",
            self.len()
        );
        channel + 1
    }

    /// The integration channel diagram `d` belongs to, or `None` where the vertex
    /// filter dropped it. Several diagrams share a channel wherever the
    /// configuration mapping merges them.
    #[cfg(test)]
    pub(crate) fn config_of_diagram(&self, diagram: usize) -> Option<usize> {
        self.derived
            .config_of_diagram
            .get(diagram)
            .copied()
            .flatten()
    }

    /// How many integration channels the process has, which is the range
    /// [`Channels::input`] accepts and the number of sampling channels its
    /// diagrams produce.
    pub fn len(&self) -> usize {
        self.derived.set.configs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.derived.set.configs.is_empty()
    }
}

impl EventScaleSource {
    /// One constant scale on both beams and no running coupling — the prescription
    /// a caller that supplies `μF` directly is asking for.
    pub(crate) fn constant(mu: f64) -> Self {
        EventScaleSource {
            kind: ScaleSourceKind::Constant(EventScales::unmatched(mu, [mu, mu])),
            alpha_s: None,
            amp2_configuration_weights: false,
        }
    }

    /// Compile a run card's prescription. `channels` carries one channel set per
    /// subprocess a sampling channel can be drawn from and is consulted only by
    /// the clustering branch; `needs_alpha_s` decides whether a running coupling
    /// is built at all, and `param_card_as` is the `αs(M_Z)` it would run from —
    /// `None` where the model declares no strong coupling, which is a refusal
    /// rather than a default when one was asked for.
    pub(crate) fn from_run_card(
        card: &RunCard,
        param_card_as: Option<f64>,
        grid: Option<&AlphaSInfo>,
        channels: Option<Vec<Channels>>,
        needs_alpha_s: bool,
        closed: ClosedForms,
    ) -> Result<Self, HadronicError> {
        let choice = ScaleChoice::from_run_card_for(card, closed)?;
        let alpha_s = match (needs_alpha_s, param_card_as) {
            (true, Some(a_s)) => Some(AlphaSSource::from_run_card(card, a_s, grid)?),
            (true, None) => return Err(HadronicError::MissingAlphaS),
            (false, _) => None,
        };
        let kind = if choice.is_constant() {
            // A fully fixed prescription that clusters nothing returns the
            // card's constants without reading the event, so any event resolves
            // it.
            ScaleSourceKind::Constant(choice.scales(&ScaleEvent {
                incoming: [[0.0; 4]; 2],
                outgoing: &[],
            })?)
        } else {
            ScaleSourceKind::PerEvent {
                choice,
                // `setscales.f`'s closed forms read the momenta and nothing else,
                // so a prescription that is one of them is handed no channel
                // forests: keeping them would send `scales` down the clustering
                // branch, which is a different prescription entirely.
                channels: choice
                    .needs_channels()
                    .then_some(channels)
                    .flatten()
                    .map(Vec::into_boxed_slice),
            }
        };
        Ok(EventScaleSource {
            kind,
            alpha_s,
            amp2_configuration_weights: configurations_weighted_by_amp2(card)?,
        })
    }

    /// Whether a point's integration configuration is drawn per event rather than
    /// taken from the sampling channel it came from.
    ///
    /// True where the prescription reads the event at all and consults channel
    /// forests (the kT clustering, not one of `setscales.f`'s closed forms). The
    /// draw's weights are [`weights_configurations_by_amp2`] — the same rule the
    /// colour flow's configuration is drawn under.
    ///
    /// [`weights_configurations_by_amp2`]: Self::weights_configurations_by_amp2
    pub(crate) fn draws_configuration(&self) -> bool {
        matches!(
            &self.kind,
            ScaleSourceKind::PerEvent {
                channels: Some(_),
                ..
            }
        )
    }

    /// Whether MadEvent's per-configuration enhancement weight is the squared
    /// amplitude alone, which is the run card's own condition rather than anything
    /// about the prescription.
    ///
    /// This reports [`configurations_weighted_by_amp2`] for the card the source
    /// was compiled from: the rule [`compile_configuration_weights`] installs on
    /// an integrand, which both the configuration a point's cluster scale is
    /// taken in and the one its colour flow is drawn in follow.
    pub fn weights_configurations_by_amp2(&self) -> bool {
        self.amp2_configuration_weights
    }

    /// The scales, when they are the same on every event.
    pub(crate) fn constant_scales(&self) -> Option<EventScales> {
        match self.kind {
            ScaleSourceKind::Constant(scales) => Some(scales),
            ScaleSourceKind::PerEvent { .. } => None,
        }
    }

    /// The strong coupling's source, or `None` when none was asked for.
    pub fn alpha_s(&self) -> Option<&AlphaSSource> {
        self.alpha_s.as_ref()
    }

    /// The channel forests the clustering branch consults, one set per
    /// subprocess a sampling channel can be drawn from.
    pub fn channels(&self) -> Option<&[Channels]> {
        match &self.kind {
            ScaleSourceKind::Constant(_) => None,
            ScaleSourceKind::PerEvent { channels, .. } => channels.as_deref(),
        }
    }

    /// The scales for one event, from its momenta with the beams along ±z and the
    /// sampling channel the point was drawn from.
    ///
    /// The scales are those of the frame the momenta are given in, and for the
    /// clustering and closed-form choice 1 that frame changes them (see
    /// [`ScaleEvent::incoming`]).
    ///
    /// # Panics
    ///
    /// If `channel` names a group this prescription has no channel set for.
    pub fn scales(
        &self,
        incoming: [[f64; 4]; 2],
        outgoing: &[[f64; 4]],
        channel: SampledChannel,
    ) -> Result<EventScales, ScaleError> {
        match &self.kind {
            ScaleSourceKind::Constant(scales) => Ok(*scales),
            ScaleSourceKind::PerEvent { choice, channels } => {
                let event = ScaleEvent { incoming, outgoing };
                match channels {
                    Some(sets) => choice.cluster_scales(&event, &channel_input(sets, channel)),
                    None => choice.scales(&event),
                }
            }
        }
    }

    /// [`scales`](Self::scales), with the refusals that zero a point's weight
    /// separated from the errors that mean the prescription itself does not
    /// apply.
    ///
    /// This is the only place the two are told apart. `reweight.f` answers a
    /// point below the factorisation floor, and one whose clustering puts a jet
    /// vertex below `xqcut`, by zeroing its weight and carrying on, so a caller
    /// that evaluates points has to be able to say "no weight" without saying
    /// "this run cannot proceed" — and every other error means exactly the
    /// latter, so it stays an `Err` and stays fatal at the call site.
    pub(crate) fn point_scales(
        &self,
        incoming: [[f64; 4]; 2],
        outgoing: &[[f64; 4]],
        channel: SampledChannel,
    ) -> Result<PointScales, ScaleError> {
        match self.scales(incoming, outgoing, channel) {
            Ok(scales) => Ok(PointScales::Scales(scales)),
            Err(e) => match point_veto(&e) {
                Some(veto) => Ok(PointScales::Vetoed(veto)),
                None => Err(e),
            },
        }
    }

    /// The scales of each lane's event, for a prescription that reads no
    /// integration configuration: a constant one, or one of `setscales.f`'s
    /// closed forms, from the lab-frame momenta with the beams along ±z.
    /// `None` for a prescription that clusters.
    ///
    /// A lane the closed form refuses is [`LaneScales::ok`]'s false lane; its
    /// [`scales`](Self::scales) error is the scalar call's at that lane's
    /// momenta.
    pub(crate) fn closed_form_lanes<F: Real>(
        &self,
        incoming: &[[F; 4]; 2],
        outgoing: &[[F; 4]],
    ) -> Option<Result<LaneScales<F>, ScaleError>> {
        match &self.kind {
            ScaleSourceKind::Constant(scales) => Some(Ok(LaneScales {
                ok: <F::Mask as crate::helas::repr::lanewise::Mask>::splat(true),
                value: F::zero(),
                mu_r: F::splat(scales.mu_r),
                mu_f: scales.mu_f.map(F::splat),
            })),
            ScaleSourceKind::PerEvent {
                choice,
                channels: None,
            } => Some(choice.closed_form_scales(incoming, outgoing)),
            ScaleSourceKind::PerEvent {
                channels: Some(_), ..
            } => None,
        }
    }

    /// The constants the matched reweighting reads, or `None` without matching.
    pub(crate) fn rewgt_settings(&self) -> Option<RewgtSettings> {
        match &self.kind {
            ScaleSourceKind::Constant(_) => None,
            ScaleSourceKind::PerEvent { choice, .. } => choice.rewgt_settings(),
        }
    }

    /// [`point_scales`](Self::point_scales), keeping the clustering it made in
    /// `kept` for the point's term ([`point_history_keeping`](Self::point_history_keeping)).
    /// Where it makes none, or the clustering fails, `kept` is emptied.
    pub(crate) fn point_scales_keeping(
        &self,
        incoming: [[f64; 4]; 2],
        outgoing: &[[f64; 4]],
        channel: SampledChannel,
        kept: &mut KeptClustering,
    ) -> Result<PointScales, ScaleError> {
        kept.history = None;
        let ScaleSourceKind::PerEvent {
            choice,
            channels: Some(sets),
        } = &self.kind
        else {
            return self.point_scales(incoming, outgoing, channel);
        };
        if !choice.cluster_scales_clusters() {
            return self.point_scales(incoming, outgoing, channel);
        }
        let event = ScaleEvent { incoming, outgoing };
        match choice.cluster_history_as(&event, &channel_input(sets, channel), MemoRole::Proposal) {
            Ok(history) => {
                let scales = history.event_scales();
                kept.keep(channel, &incoming, outgoing, history);
                Ok(PointScales::Scales(scales))
            }
            Err(e) => match point_veto(&e) {
                Some(veto) => Ok(PointScales::Vetoed(veto)),
                None => Err(e),
            },
        }
    }

    /// [`point_history`](Self::point_history), taking the clustering from
    /// `kept` where the proposal clustered this event in this channel.
    pub(crate) fn point_history_keeping(
        &self,
        incoming: [[f64; 4]; 2],
        outgoing: &[[f64; 4]],
        channel: SampledChannel,
        kept: &mut KeptClustering,
        keep_record: bool,
    ) -> Result<PointHistory, ScaleError> {
        let Some(history) = kept.take(channel, &incoming, outgoing) else {
            return self.point_history(incoming, outgoing, channel, keep_record);
        };
        let ScaleSourceKind::PerEvent {
            channels: Some(sets),
            ..
        } = &self.kind
        else {
            unreachable!("a clustering was kept for a prescription that does not cluster")
        };
        if !history.carries_into_term(&channel_input(sets, channel)) {
            return self.point_history(incoming, outgoing, channel, keep_record);
        }
        Ok(match self.rewgt_settings() {
            Some(_) => PointHistory::Scales {
                scales: history.event_scales(),
                rewgt: history.rewgt_history(),
                record: keep_record
                    .then(|| history.matched_record(sets[channel.group].colors()))
                    .flatten(),
            },
            None => PointHistory::Scales {
                scales: history.event_scales(),
                rewgt: None,
                record: None,
            },
        })
    }

    /// [`point_scales`](Self::point_scales), and under matching the clustering
    /// `rewgt` reads, from the same two `setclscales` calls that set the
    /// scales. Without matching this is `point_scales` with no history. The
    /// event record's fields are formed only where `keep_record` asks for
    /// them: a point evaluated for its value alone reads none of them.
    ///
    /// # Panics
    ///
    /// If `channel` names a group this prescription has no channel set for.
    pub(crate) fn point_history(
        &self,
        incoming: [[f64; 4]; 2],
        outgoing: &[[f64; 4]],
        channel: SampledChannel,
        keep_record: bool,
    ) -> Result<PointHistory, ScaleError> {
        let (
            ScaleSourceKind::PerEvent {
                choice,
                channels: Some(sets),
            },
            Some(_),
        ) = (&self.kind, self.rewgt_settings())
        else {
            return Ok(match self.point_scales(incoming, outgoing, channel)? {
                PointScales::Scales(scales) => PointHistory::Scales {
                    scales,
                    rewgt: None,
                    record: None,
                },
                PointScales::Vetoed(veto) => PointHistory::Vetoed(veto),
            });
        };
        let event = ScaleEvent { incoming, outgoing };
        match choice.cluster_history(&event, &channel_input(sets, channel)) {
            Ok(history) => Ok(PointHistory::Scales {
                scales: history.event_scales(),
                rewgt: history.rewgt_history(),
                record: keep_record
                    .then(|| history.matched_record(sets[channel.group].colors()))
                    .flatten(),
            }),
            Err(e) => match point_veto(&e) {
                Some(veto) => Ok(PointHistory::Vetoed(veto)),
                None => Err(e),
            },
        }
    }
}

/// The clustering one point's group proposal made, kept so that the point's
/// term can take it where the term clusters the same event in the same channel
/// ([`EventScaleSource::point_scales_keeping`],
/// [`EventScaleSource::point_history_keeping`]).
///
/// A clustering is a function of its channel and the event's momenta alone, so
/// a kept one is the clustering the term would make exactly when the channel and
/// every momentum component's bits match; the term then reads its scales, and
/// under matching its history, off the kept clustering instead of clustering
/// again.
#[derive(Debug, Default)]
pub(crate) struct KeptClustering {
    channel: SampledChannel,
    /// The event's momenta as bits, incoming then outgoing.
    momenta: Vec<u64>,
    history: Option<ClusterHistory>,
    /// Clusterings taken by a term, for the tests.
    #[cfg(test)]
    taken: usize,
}

impl KeptClustering {
    fn same_event(
        &self,
        channel: SampledChannel,
        incoming: &[[f64; 4]; 2],
        outgoing: &[[f64; 4]],
    ) -> bool {
        self.channel == channel
            && self.momenta.len() == 4 * (2 + outgoing.len())
            && incoming
                .iter()
                .chain(outgoing)
                .flatten()
                .zip(&self.momenta)
                .all(|(x, &bits)| x.to_bits() == bits)
    }

    fn keep(
        &mut self,
        channel: SampledChannel,
        incoming: &[[f64; 4]; 2],
        outgoing: &[[f64; 4]],
        history: ClusterHistory,
    ) {
        self.channel = channel;
        self.momenta.clear();
        self.momenta.extend(
            incoming
                .iter()
                .chain(outgoing)
                .flatten()
                .map(|x| x.to_bits()),
        );
        self.history = Some(history);
    }

    /// The kept clustering, if it is this event's in this channel; taken, so a
    /// second term clusters for itself.
    fn take(
        &mut self,
        channel: SampledChannel,
        incoming: &[[f64; 4]; 2],
        outgoing: &[[f64; 4]],
    ) -> Option<ClusterHistory> {
        if self.history.is_none() || !self.same_event(channel, incoming, outgoing) {
            return None;
        }
        #[cfg(test)]
        {
            self.taken += 1;
        }
        self.history.take()
    }

    /// Clusterings a term took, for the tests.
    #[cfg(test)]
    pub(crate) fn taken(&self) -> usize {
        self.taken
    }
}

/// The clustering input of the configuration `channel` names, in its group's
/// channel set.
///
/// # Panics
///
/// If `channel` names a group `sets` has no entry for.
fn channel_input(sets: &[Channels], channel: SampledChannel) -> ClusterInput<'_> {
    let set = sets.get(channel.group).unwrap_or_else(|| {
        panic!(
            "a point was drawn in channel group {} of {}",
            channel.group,
            sets.len()
        )
    });
    set.input(set.config_of_channel(channel.channel))
}

/// Why a point's scales zero its weight instead of stopping the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScaleVeto {
    /// A beam carrying a parton density ended below the factorisation floor.
    FactorisationFloor,
    /// A jet vertex of the clustering fell below `xqcut`.
    JetCut,
    /// A clustering measure came out non-finite: the momenta are degenerate (a
    /// massless leg with no momentum, whose pseudorapidity is `ln(0/0)`), so no
    /// scale can be read off them. Such a point lies on the boundary of phase
    /// space, where its weight vanishes in the limit; it is zeroed and counted
    /// ([`PointCensus::degenerate`]) so a systematic source cannot hide.
    Degenerate,
}

/// The veto a scale error stands for: the refusals `reweight.f` answers by
/// zeroing the point's weight — the factorisation floor, or a jet vertex below
/// `xqcut` — and a clustering made on degenerate momenta, or `None` for an error
/// meaning the prescription does not apply.
fn point_veto(error: &ScaleError) -> Option<ScaleVeto> {
    match error {
        ScaleError::Clustering(ScaleRefusal::FactorisationFloor) => {
            Some(ScaleVeto::FactorisationFloor)
        }
        ScaleError::Clustering(ScaleRefusal::JetCut) => Some(ScaleVeto::JetCut),
        ScaleError::Clustering(ScaleRefusal::Clustering(ClusterFailure::NonFiniteMeasure)) => {
            Some(ScaleVeto::Degenerate)
        }
        _ => None,
    }
}

/// What resolving one point's scales produced, with the clustering the matched
/// reweighting reads.
// The scaled variant is the one nearly every point returns, and each is moved
// once into the term that reads it rather than stored in bulk, so boxing its
// history would add an allocation per term for no saving.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PointHistory {
    /// The scales to evaluate this point at; under matching, also what `rewgt`
    /// and the event record read of the event's clustering, `None` otherwise.
    Scales {
        scales: EventScales,
        rewgt: Option<RewgtHistory>,
        record: Option<MatchedRecord>,
    },
    /// As [`PointScales::Vetoed`].
    Vetoed(ScaleVeto),
}

/// What resolving one point's scales produced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PointScales {
    /// The scales to evaluate this point at.
    Scales(EventScales),
    /// The point carries no weight: a beam carrying a parton density ended below
    /// the factorisation floor, or a jet vertex of the clustering fell below
    /// `xqcut`, where MadGraph zero-weights the point and moves on rather than
    /// stopping; or the clustering met degenerate momenta.
    Vetoed(ScaleVeto),
}

/// What installing a run card's per-event scale did to one integrand.
#[derive(Clone, Debug)]
pub struct RunningCouplingReport {
    /// Whether any subprocess's matrix element moves with the strong coupling. When
    /// false no running coupling was constructed and the amplitudes are left where
    /// they were bound.
    pub depends_on_alpha_s: bool,
    /// How many integration channels the clustering branch was given, summed
    /// over its channel sets, or `None` where the prescription reads no merge
    /// graph.
    pub channels: Option<usize>,
    /// The scales, when the prescription resolves to constants — then no event
    /// kinematics are read and the coupling is applied once rather than per point.
    pub constant_scales: Option<EventScales>,
    /// The coupling at that constant renormalisation scale.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) constant_alpha_s: Option<f64>,
    /// The coupling the amplitudes were bound at.
    pub(crate) alpha_s_ref: Option<f64>,
    /// Why a subprocess must re-evaluate the whole model on each scale change
    /// instead of scaling its constant pools — roughly two orders of magnitude
    /// slower per event, so it is reported rather than absorbed.
    pub fallbacks: Vec<String>,
}

/// Components in the `[E, px, py, pz]` layout the scale prescription reads.
pub(crate) fn components<F: Real>(p: &LorentzVector<F>) -> [F; 4] {
    [p.e(), p.px(), p.py(), p.pz()]
}

/// Boost a four-momentum along z with velocity `beta` (CM → lab for `beta > 0`).
pub(crate) fn boost_z<F: Real>(p: LorentzVector<F>, beta: F) -> LorentzVector<F> {
    let gamma = F::one() / (F::one() - beta * beta).sqrt();
    let e = gamma * (p.e() + beta * p.pz());
    let pz = gamma * (p.pz() + beta * p.e());
    LorentzVector::new(e, p.px(), p.py(), pz)
}

/// Compile and helicity-prune a class amplitude from its representative
/// subprocess `DiagramSet`.
pub(crate) fn compile_class(
    set: &DiagramSet,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Result<AmplitudeEvaluator, HadronicError> {
    let mut evaluator = AmplitudeEvaluator::compile(set, model)
        .map_err(|e| HadronicError::Compile(e.to_string()))?;
    evaluator.prune_zero_helicities(evaluated);
    Ok(evaluator)
}

/// [`compile_class`] over every one of `sets`, across the rayon pool: one
/// result per set, in set order, each the evaluator the set compiles to on its
/// own, so the order and the thread a set is compiled on change nothing. It
/// reports no progress: the workers are in no progress group, so the caller
/// reports, on its own thread, as it takes the results. `sets` holds the sets
/// or references to them.
pub fn compile_classes<S: Borrow<DiagramSet> + Sync>(
    sets: &[S],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Vec<Result<AmplitudeEvaluator, HadronicError>> {
    use rayon::prelude::*;
    let span = tracing::Span::current();
    sets.par_iter()
        .map(|set| {
            let _entered = span.enter();
            compile_class(set.borrow(), model, evaluated)
        })
        .collect()
}

/// `precompiled[k]` where it holds an evaluator of `sets[k]`, compiled under
/// `evaluated`, and [`compile_class`] of `sets[k]` across the rayon pool
/// ([`compile_classes`]) where it holds none: one result per set, in set order.
pub(crate) fn complete_compiles<S: Borrow<DiagramSet> + Sync>(
    sets: &[S],
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Vec<Result<AmplitudeEvaluator, HadronicError>> {
    debug_assert_eq!(sets.len(), precompiled.len());
    let missing: Vec<&DiagramSet> = sets
        .iter()
        .zip(&precompiled)
        .filter(|(_, e)| e.is_none())
        .map(|(s, _)| s.borrow())
        .collect();
    let mut compiled = compile_classes(&missing, model, evaluated).into_iter();
    precompiled
        .into_iter()
        .map(|e| match e {
            Some(e) => Ok(e),
            None => compiled
                .next()
                .expect("one compile per set without an evaluator"),
        })
        .collect()
}

/// Number of spin (helicity / polarization) states of a particle, from its UFO
/// spin code (`2s+1`) and whether it is massless. A massless vector has no
/// longitudinal mode, so it carries two states rather than three.
fn spin_state_count(spin_code: i32, massless: bool) -> usize {
    match spin_code.abs() {
        1 => 1,                          // scalar
        2 => 2,                          // fermion
        3 => usize::from(!massless) + 2, // vector: 2 (massless) or 3 (massive)
        other => unreachable!("spin code {other} on a compiled process: AmplitudeEvaluator::compile refuses every spin code but 1, 2 and 3"),
    }
}

/// The initial-state spin×colour averaging factor `1 / Π_a (n_spin,a · n_colour,a)`
/// over the incoming legs of a compiled process.
///
/// Derived from the UFO particle data — spin code and colour-representation
/// dimension (`|color|`: singlet 1, fundamental 3, adjoint 8) — and the resolved
/// masses, so a process supplies its own averaging denominator instead of a
/// hand-coded constant (`1/(2·2·3·3) = 1/36` for a quark–antiquark initial state,
/// `1/(2·2) = 1/4` for `e⁺e⁻`, `1/(2·8·2·8) = 1/256` for `gg`).
///
/// A polarized incoming leg counts the helicities it lists, not its particle's
/// states, as MadGraph's `IDEN` does (`get_denominator_factor`,
/// `helas_objects.py:4910`): `e+ e-{L} > mu+ mu-` averages by `1/2`, and the
/// cross section is the one of a fully polarized beam.
pub fn initial_spin_color_average(
    eval: &AmplitudeEvaluator,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> f64 {
    let mut denom = 1.0f64;
    for (&id, pol) in eval
        .external_particles()
        .iter()
        .zip(eval.polarizations())
        .take(eval.n_in())
    {
        let particle = model.particle(id);
        let massless = evaluated.mass(id) == 0.0;
        let n_spin = match pol {
            Some(listed) => listed.len(),
            None => spin_state_count(particle.spin, massless),
        };
        let n_color = particle.color.unsigned_abs() as usize;
        denom *= (n_spin * n_color) as f64;
    }
    1.0 / denom
}

/// Build the [`ExternalLeg`] list (incoming legs first, then outgoing) for a
/// compiled process, reading PDG codes and pole masses from the model — the
/// input [`Cuts::compile`] classifies.
pub fn process_external_legs(
    eval: &AmplitudeEvaluator,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Vec<ExternalLeg> {
    eval.external_particles()
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            let particle = model.particle(id);
            let pdg = particle.pdg_code as i32;
            let mass = evaluated.mass(id);
            if i < eval.n_in() {
                ExternalLeg::incoming(pdg, mass)
            } else {
                let neutral = particle.charge == 0.0 && particle.color.abs() == 1;
                ExternalLeg::outgoing(pdg, mass).with_neutral_colourless(neutral)
            }
        })
        .collect()
}

/// The initial state of a fixed-energy run: two beams on their own mass shells
/// at the run card's energies, and everything that follows from them.
///
/// The partonic invariant, the centre-of-mass beam momenta, the flux and the
/// boost to the laboratory are all functions of `(E_a, m_a, E_b, m_b)`, so they
/// are derived together and travel together — the beams the amplitude is
/// evaluated at, the beams the channel maps generate against and the `√ŝ` the
/// outgoing map is built on cannot then be three different initial states.
///
/// # Kinematics
///
/// In the laboratory the beams are on shell along `±z` at the card's energies,
/// so
///
/// ```text
/// ŝ = (p_a + p_b)² = m_a² + m_b² + 2 (E_a E_b + |p_a| |p_b|),
/// ```
///
/// which is `(E_a + E_b)²` only for two massless beams of equal energy. In the
/// partonic centre of
/// mass the two share one momentum magnitude and split the energy by their
/// masses,
///
/// ```text
/// E_a* = (ŝ + m_a² − m_b²) / (2√ŝ),   |p*| = λ^{1/2}(ŝ, m_a², m_b²) / (2√ŝ),
/// ```
///
/// and the flux in `σ = (1/F) ∫ dΦ_n |M|²` is the Møller invariant
/// `F = 4√((p_a·p_b)² − m_a²m_b²) = 2 λ^{1/2}(ŝ, m_a², m_b²)`, which reduces to
/// `2ŝ` when both masses vanish.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixedBeams {
    energies: [f64; 2],
    masses: [f64; 2],
    sqrt_s: f64,
}

impl FixedBeams {
    /// The initial state a fixed-energy run card and a compiled process describe:
    /// `ebeam1`/`ebeam2` with the pole masses of the two incoming legs.
    ///
    /// # Panics
    ///
    /// If `legs` does not start with two incoming legs, which every compiled
    /// `2 → n` process does ([`process_external_legs`]).
    pub fn from_run_card(rc: &RunCard, legs: &[ExternalLeg]) -> Self {
        assert!(
            legs.len() >= 2 && !legs[0].is_final && !legs[1].is_final,
            "a fixed-energy process begins with two incoming legs"
        );
        Self::new([rc.ebeam1, rc.ebeam2], [legs[0].mass, legs[1].mass])
    }

    /// Two beams of the given laboratory energies and pole masses.
    pub(crate) fn new(energies: [f64; 2], masses: [f64; 2]) -> Self {
        FixedBeams {
            energies,
            masses,
            sqrt_s: beams::partonic_s(energies, masses).sqrt(),
        }
    }

    /// Two massless beams sharing `sqrt_s` evenly, the head-on light-cone
    /// configuration.
    #[cfg(test)]
    pub(crate) fn massless(sqrt_s: f64) -> Self {
        Self::new([sqrt_s / 2.0, sqrt_s / 2.0], [0.0, 0.0])
    }

    /// The partonic invariant mass `√ŝ`.
    pub fn sqrt_s(&self) -> f64 {
        self.sqrt_s
    }

    /// The two incoming momenta in the partonic centre of mass, beam `0` along
    /// `+z`: the frame the helicity-pruned matrix element and the channel maps
    /// both work in, and the frame MadGraph writes its event record in.
    pub fn momenta(&self) -> [V; 2] {
        beams::beam_momenta(self.sqrt_s, self.masses[0], self.masses[1])
    }

    /// The `1/F` the master formula multiplies, `1 / (2 λ^{1/2}(ŝ, m_a², m_b²))`.
    pub(crate) fn inverse_flux(&self) -> f64 {
        let s = self.sqrt_s * self.sqrt_s;
        let lambda = beams::kallen(
            s,
            self.masses[0] * self.masses[0],
            self.masses[1] * self.masses[1],
        );
        1.0 / (2.0 * lambda.max(0.0).sqrt())
    }

    /// The `z` velocity carrying a centre-of-mass momentum into the laboratory.
    /// Exactly zero for beams of equal energy and mass, where the two frames
    /// coincide.
    pub(crate) fn lab_beta(&self) -> f64 {
        beams::lab_beta_z(self.energies, self.masses)
    }
}

/// The initial state of a `1 → n` decay: one particle of pole mass `M` at rest.
///
/// The rest frame is the frame MadEvent generates a decay in (`genps.f` sets
/// `stot = M²` for one incoming particle) and the one it writes the event record
/// in, with the mother's momentum `(M, 0, 0, 0)`. The master formula's flux is
/// `1/(2M)`:
///
/// ```text
/// Γ = 1/(2M) · 1/(n_spin n_colour) · Σ ∫ dΦ_n S |M|²,
/// ```
///
/// with `dΦ_n` over the decay products at total momentum `(M, 0, 0, 0)` and `S` the
/// identical-particle factor of the final state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecayAtRest {
    mass: f64,
}

impl DecayAtRest {
    /// A particle of pole mass `mass` at rest.
    ///
    /// # Panics
    ///
    /// If `mass` is not positive: a massless or zero-mass particle has no rest
    /// frame and decays to nothing.
    pub(crate) fn new(mass: f64) -> Self {
        assert!(
            mass > 0.0,
            "a decaying particle needs a positive pole mass, got {mass}"
        );
        DecayAtRest { mass }
    }

    /// The decay a compiled process's single incoming leg describes.
    ///
    /// `Err` with the mass when the leg is massless, which no decay has.
    ///
    /// # Panics
    ///
    /// If `legs` does not start with exactly one incoming leg.
    pub fn from_legs(legs: &[ExternalLeg]) -> Result<Self, HadronicError> {
        assert!(
            legs.len() >= 2 && !legs[0].is_final && legs[1].is_final,
            "a decay begins with exactly one incoming leg"
        );
        if !(legs[0].mass > 0.0) {
            return Err(HadronicError::MasslessDecay {
                pdg: legs[0].pdg,
                mass: legs[0].mass,
            });
        }
        Ok(Self::new(legs[0].mass))
    }

    /// The pole mass `M`, which is also the invariant mass the decay products
    /// share.
    pub fn mass(&self) -> f64 {
        self.mass
    }
}

/// What an integrand's integral measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observable {
    /// A `2 → n` cross section, reported in picobarns.
    CrossSection,
    /// A `1 → n` partial width, reported in GeV — which is also what MadEvent
    /// writes in `XSECUP` and `XWGTUP` for a decay run.
    PartialWidth,
}

impl Observable {
    /// The factor from the integral's natural units (GeV⁻² for a cross section,
    /// GeV for a width) to the reported ones.
    pub fn per_natural_unit(self) -> f64 {
        match self {
            Observable::CrossSection => GEV2_TO_PB,
            Observable::PartialWidth => 1.0,
        }
    }

    /// The reported unit.
    pub fn unit(self) -> &'static str {
        match self {
            Observable::CrossSection => "pb",
            Observable::PartialWidth => "GeV",
        }
    }

    /// The quantity's usual symbol.
    pub fn symbol(self) -> &'static str {
        match self {
            Observable::CrossSection => "σ",
            Observable::PartialWidth => "Γ",
        }
    }
}

/// The fixed initial state a [`FixedBeamIntegrand`] is evaluated in: two beams at
/// fixed energies, or one particle decaying at rest.
///
/// Everything the integrand reads off the initial state is here — the invariant
/// mass the outgoing map generates at, the incoming momenta the amplitude and the
/// event record take, the flux, and the boost to the frame the cuts read — so a
/// scattering and a decay differ in nothing downstream but these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InitialState {
    Beams(FixedBeams),
    Decay(DecayAtRest),
}

impl InitialState {
    /// The initial state a compiled process and the run card describe: the
    /// decaying particle at rest for a `1 → n` process, otherwise the card's two
    /// fixed-energy beams on the incoming legs' mass shells.
    pub fn from_run_card(rc: &RunCard, legs: &[ExternalLeg]) -> Result<Self, HadronicError> {
        if legs.iter().filter(|l| !l.is_final).count() == 1 {
            Ok(DecayAtRest::from_legs(legs)?.into())
        } else {
            Ok(FixedBeams::from_run_card(rc, legs).into())
        }
    }
}

impl From<FixedBeams> for InitialState {
    fn from(beams: FixedBeams) -> Self {
        InitialState::Beams(beams)
    }
}

impl From<DecayAtRest> for InitialState {
    fn from(decay: DecayAtRest) -> Self {
        InitialState::Decay(decay)
    }
}

impl InitialState {
    /// The invariant mass of the initial state: `√ŝ` for two beams, `M` for a
    /// decay.
    pub fn sqrt_s(&self) -> f64 {
        match self {
            InitialState::Beams(b) => b.sqrt_s(),
            InitialState::Decay(d) => d.mass,
        }
    }

    /// The incoming momenta in the frame the integrand works in: the partonic
    /// centre of mass for two beams, the rest frame for a decay.
    pub(crate) fn momenta(&self) -> Vec<V> {
        match self {
            InitialState::Beams(b) => b.momenta().to_vec(),
            InitialState::Decay(d) => vec![LorentzVector::new(d.mass, 0.0, 0.0, 0.0)],
        }
    }

    /// The `1/F` the master formula multiplies: the Møller flux for two beams,
    /// `1/(2M)` for a decay.
    pub(crate) fn inverse_flux(&self) -> f64 {
        match self {
            InitialState::Beams(b) => b.inverse_flux(),
            InitialState::Decay(d) => 1.0 / (2.0 * d.mass),
        }
    }

    /// The `z` velocity from the frame the momenta are built in to the one the
    /// cuts read. A decay's cuts read its rest frame, as `cuts.f` does for one
    /// incoming particle (no boost is applied there when `nincoming = 1`).
    pub(crate) fn lab_beta(&self) -> f64 {
        match self {
            InitialState::Beams(b) => b.lab_beta(),
            InitialState::Decay(_) => 0.0,
        }
    }

    /// What the integral over this initial state measures.
    pub fn observable(&self) -> Observable {
        match self {
            InitialState::Beams(_) => Observable::CrossSection,
            InitialState::Decay(_) => Observable::PartialWidth,
        }
    }
}

/// The diagram list of every non-empty subprocess, in the order
/// [`compile_subprocesses`] compiles them: the per-subprocess input
/// [`FixedBeamIntegrand::use_running_coupling`] derives its channel forests from.
pub fn subprocess_diagrams(sets: &[DiagramSet]) -> Vec<&[Diagram]> {
    sets.iter()
        .filter(|s| !s.diagrams.is_empty())
        .map(|s| s.diagrams.as_slice())
        .collect()
}

/// Compile every non-empty subprocess of a generated proc card into a
/// helicity-pruned evaluator, requiring that they share one external-particle
/// sequence so a single RAMBO mass list and one cut filter serve them all.
pub fn compile_subprocesses(
    sets: &[DiagramSet],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Result<Vec<AmplitudeEvaluator>, HadronicError> {
    compile_subprocesses_with(sets, sets.iter().map(|_| None).collect(), model, evaluated)
}

/// [`compile_subprocesses`], taking `precompiled[k]` as the evaluator of
/// `sets[k]` where it holds one ([`complete_compiles`]): an evaluator
/// [`compile_class`] built from that set under `evaluated`.
pub fn compile_subprocesses_with(
    sets: &[DiagramSet],
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Result<Vec<AmplitudeEvaluator>, HadronicError> {
    let (kept, precompiled): (Vec<&DiagramSet>, Vec<Option<AmplitudeEvaluator>>) = sets
        .iter()
        .zip(precompiled)
        .filter(|(s, _)| !s.diagrams.is_empty())
        .unzip();
    let total = kept.len() as u64;
    let mut evals = Vec::with_capacity(kept.len());
    for evaluator in complete_compiles(&kept, precompiled, model, evaluated) {
        evals.push(evaluator?);
        progress::step(progress::stage::COMPILE, evals.len() as u64, Some(total));
    }
    if evals.is_empty() {
        return Err(HadronicError::NoSubprocess);
    }
    let first: Vec<_> = evals[0].external_particles().to_vec();
    if evals[1..]
        .iter()
        .any(|e| e.external_particles() != first.as_slice())
    {
        return Err(HadronicError::InconsistentExternals);
    }
    // The fixed-energy integrand divides the summed matrix element by one
    // initial-state average; polarized incoming legs can make it differ.
    let average = initial_spin_color_average(&evals[0], model, evaluated);
    for e in &evals[1..] {
        let other = initial_spin_color_average(e, model, evaluated);
        if other != average {
            return Err(HadronicError::InconsistentSpinAverage {
                first: 1.0 / average,
                other: 1.0 / other,
            });
        }
    }
    Ok(evals)
}

/// Refuse a run card whose `me_frame` is not the partonic centre of mass for a
/// process with a polarized massive leg.
///
/// A massive particle's helicity is not Lorentz invariant, so neither is a
/// squared amplitude restricted to some of its helicities: it is the value in
/// one frame, and MadGraph takes that frame from `me_frame`. Every evaluator
/// here is handed partonic centre-of-mass momenta, which is MadGraph's default
/// (`frame_id` 6, where MadEvent evaluates the momenta it generated
/// unboosted). A massless leg's helicity is invariant, and a sum over all of a
/// leg's helicities is too, so only a polarized massive leg makes the frame
/// matter — the same condition under which MadGraph shows the frame block in
/// its run card (`banner.py:5027`).
pub fn refuse_polarized_frame<'a>(
    card: &RunCard,
    evaluators: impl IntoIterator<Item = &'a AmplitudeEvaluator>,
    model: &UFOModel,
) -> Result<(), HadronicError> {
    let frame_id = card.frame_id()?;
    if frame_id == 6 {
        return Ok(());
    }
    for eval in evaluators {
        for (&id, pol) in eval.external_particles().iter().zip(eval.polarizations()) {
            let particle = model.particle(id);
            if pol.is_some() && particle.mass_param != "ZERO" {
                let names: Vec<&str> = eval
                    .external_particles()
                    .iter()
                    .map(|&p| model.particle(p).name.as_str())
                    .collect();
                return Err(HadronicError::PolarizedFrame {
                    process: names.join(" "),
                    particle: particle.name.clone(),
                    frame_id,
                });
            }
        }
    }
    Ok(())
}

/// `1 / Π_s n_s!` over a compiled subprocess's outgoing legs, two legs counting
/// as identical when they are the same particle with the same polarization, as
/// in MadGraph's `identical_particle_factor` (`base_objects.py:3742`, keyed on
/// `(id, polarization)`): `z{0} z{0}` is `1/2`, `z{0} z{T}` is `1`. A set holding
/// MadGraph's single pairing of identical particles across decays carries
/// MadGraph's `identical_decay_chain_factor` instead
/// ([`AmplitudeEvaluator::madgraph_symmetry`]).
pub fn outgoing_symmetry_factor(eval: &AmplitudeEvaluator) -> f64 {
    if let Some(factor) = eval.madgraph_symmetry() {
        return factor;
    }
    let n_in = eval.n_in();
    let legs: Vec<_> = eval.external_particles()[n_in..]
        .iter()
        .zip(&eval.polarizations()[n_in..])
        .collect();
    identical_particle_factor(&legs)
}

/// What one subprocess of a summed matrix element computes, carrying no
/// evaluation state.
///
/// This is the half of a subprocess an integrand shares between threads. Setup
/// configures it — turning it scale-aware, moving it to a constant prescription's
/// coupling — and every thread then [binds](Self::bind) a [`BoundSubprocess`] of
/// its own from it.
pub(crate) struct SubprocessProto<'a> {
    amp: ProtoAmplitude<'a>,
    /// `1 / Π_s n_s!` over *this* amplitude's outgoing legs
    /// ([`identical_particle_factor`]). Held per subprocess because the terms of a
    /// summed matrix element need not share an outgoing multiset even when they
    /// share a phase-space map.
    symmetry_factor: f64,
}

/// A subprocess amplitude, held at the parameter card's own strong coupling or at
/// the one each event's renormalisation scale implies.
enum ProtoAmplitude<'a> {
    Fixed(&'a BoundAmplitude<'a, f64>),
    Running(ScaleAwareAmplitude<'a, f64>),
}

/// One thread's copy of a [`SubprocessProto`]: its own evaluation arena and — where
/// the coupling runs — its own constant pools.
///
/// The scale-aware form rewrites those pools per event, so it is mutable state and
/// is never shared. Sharing one would let two threads read each other's coupling,
/// giving a silently wrong `|M|²` with no panic and no NaN. The [`RefCell`]s are
/// what let evaluation take `&self` within the one thread that owns the copy.
pub(crate) struct BoundSubprocess<'a> {
    amp: SubAmplitude<'a>,
    scratch: RefCell<ScratchSpace<f64>>,
    symmetry_factor: f64,
}

enum SubAmplitude<'a> {
    Fixed(&'a BoundAmplitude<'a, f64>),
    Running(RefCell<ScaleAwareAmplitude<'a, f64>>),
}

impl<'a> SubprocessProto<'a> {
    /// A scale-aware amplitude of `eval`, starting at the parameter card's own
    /// coupling.
    pub(crate) fn running(eval: &'a AmplitudeEvaluator, evaluated: &EvaluatedModel) -> Self {
        SubprocessProto {
            symmetry_factor: outgoing_symmetry_factor(eval),
            amp: ProtoAmplitude::Running(ScaleAwareAmplitude::new(eval, evaluated)),
        }
    }

    pub(crate) fn fixed(amp: &'a BoundAmplitude<'a, f64>) -> Self {
        let eval = amp.evaluator();
        SubprocessProto {
            symmetry_factor: outgoing_symmetry_factor(eval),
            amp: ProtoAmplitude::Fixed(amp),
        }
    }

    /// A copy for one thread to evaluate through.
    ///
    /// Copies are interchangeable, not merely equivalent: every pool value a scale
    /// change writes is recomputed from the card's own `αs`, so a subprocess's
    /// `|M|²` is a function of `(αs, momenta)` and not of the sequence of points it
    /// has already seen. Which thread evaluates a point therefore cannot move its
    /// value.
    pub(crate) fn bind(&self) -> BoundSubprocess<'a> {
        let (amp, scratch) = match &self.amp {
            ProtoAmplitude::Fixed(amp) => (SubAmplitude::Fixed(amp), amp.scratch_space()),
            ProtoAmplitude::Running(amp) => {
                let mine = amp.fork();
                let scratch = mine.amplitude().scratch_space();
                (SubAmplitude::Running(RefCell::new(mine)), scratch)
            }
        };
        BoundSubprocess {
            amp,
            scratch: RefCell::new(scratch),
            symmetry_factor: self.symmetry_factor,
        }
    }

    /// The evaluator this subprocess was built from, the input a scale-aware copy
    /// is derived from.
    pub(crate) fn evaluator(&self) -> &'a AmplitudeEvaluator {
        match &self.amp {
            ProtoAmplitude::Fixed(amp) => amp.evaluator(),
            ProtoAmplitude::Running(amp) => amp.amplitude().evaluator(),
        }
    }

    /// Replace the amplitude by a scale-aware copy of itself, bound against
    /// `evaluated`. The copy starts at the parameter card's own coupling, with
    /// pools bit-for-bit those of the amplitude it replaces.
    fn make_scale_aware(&mut self, evaluated: &EvaluatedModel) {
        self.amp =
            ProtoAmplitude::Running(ScaleAwareAmplitude::<f64>::new(self.evaluator(), evaluated));
    }

    /// Whether moving this subprocess to another strong coupling only scales
    /// its pools by powers of `G` ([`ScaleAwareAmplitude::fallback`] is `None`),
    /// or it is bound once and nothing moves: either way `|M|²` at a new `αs`
    /// is a function of `|M|²` at the old one and the diagrams' powers of `G`.
    pub(crate) fn rescales_by_powers(&self) -> bool {
        self.scale_aware().is_none_or(|a| a.fallback().is_none())
    }

    fn scale_aware(&self) -> Option<&ScaleAwareAmplitude<'a, f64>> {
        match &self.amp {
            ProtoAmplitude::Fixed(_) => None,
            ProtoAmplitude::Running(amp) => Some(amp),
        }
    }

    pub(crate) fn set_alpha_s(&mut self, alpha_s: f64) {
        if let ProtoAmplitude::Running(amp) = &mut self.amp {
            amp.set_alpha_s(alpha_s);
        }
    }
}

impl<'a> BoundSubprocess<'a> {
    /// This subprocess's own identical-particle symmetry factor.
    pub(crate) fn symmetry_factor(&self) -> f64 {
        self.symmetry_factor
    }

    /// The bound evaluator this subprocess was built from, the input a scale-aware
    /// copy is derived from.
    pub(crate) fn evaluator(&self) -> &'a AmplitudeEvaluator {
        match &self.amp {
            SubAmplitude::Fixed(amp) => amp.evaluator(),
            SubAmplitude::Running(amp) => amp.borrow().amplitude().evaluator(),
        }
    }

    pub(crate) fn set_alpha_s(&self, alpha_s: f64) {
        if let SubAmplitude::Running(amp) = &self.amp {
            amp.borrow_mut().set_alpha_s(alpha_s);
        }
    }

    /// The strong coupling a scale-aware subprocess is at; `None` for one bound
    /// once at the parameter card's own.
    pub(crate) fn alpha_s(&self) -> Option<f64> {
        match &self.amp {
            SubAmplitude::Fixed(_) => None,
            SubAmplitude::Running(amp) => Some(amp.borrow().alpha_s()),
        }
    }

    pub(crate) fn eval_m2(&self, momenta: &[V]) -> f64 {
        let scratch = &mut self.scratch.borrow_mut();
        match &self.amp {
            SubAmplitude::Fixed(amp) => amp.eval_m2(momenta, scratch),
            SubAmplitude::Running(amp) => amp.borrow().eval_m2(momenta, scratch),
        }
    }

    /// The per-configuration `AMP2` alone, at the current coupling — the weight
    /// vector MadEvent's single-diagram enhancement forms its configuration
    /// distribution from.
    pub(crate) fn eval_amp2(&self, momenta: &[V], amp2: &mut [f64]) {
        let scratch = &mut self.scratch.borrow_mut();
        match &self.amp {
            SubAmplitude::Fixed(amp) => amp.eval_amp2(momenta, scratch, amp2),
            SubAmplitude::Running(amp) => {
                amp.borrow().amplitude().eval_amp2(momenta, scratch, amp2)
            }
        }
    }

    /// The per-configuration `AMP2` at the point [`eval_m2`](Self::eval_m2)
    /// last evaluated, at the coupling it ran at, read off that evaluation
    /// ([`BoundAmplitude::filled_amp2`]) rather than repeating it.
    pub(crate) fn filled_amp2(&self, amp2: &mut [f64]) {
        let scratch = &self.scratch.borrow();
        match &self.amp {
            SubAmplitude::Fixed(amp) => amp.filled_amp2(scratch, amp2),
            SubAmplitude::Running(amp) => amp.borrow().amplitude().filled_amp2(scratch, amp2),
        }
    }

    /// The per-combination `|M_c|²`, per-configuration `AMP2` and per-flow `JAMP2`
    /// diagonals at the current coupling — the three categorical weight vectors an
    /// event record's helicity, integration configuration and colour flow are drawn
    /// from. None enters `eval_m2`, so none moves the cross section.
    pub(crate) fn eval_diagonals(
        &self,
        momenta: &[V],
        hel_m2: &mut [f64],
        amp2: &mut [f64],
        jamp2: &mut [f64],
    ) {
        let scratch = &mut self.scratch.borrow_mut();
        // The running form's own amplitude carries the pools the current scale set,
        // so every diagonal is read at the coupling `eval_m2` was taken at.
        match &self.amp {
            SubAmplitude::Fixed(amp) => {
                amp.eval_hel_m2(momenta, scratch, hel_m2);
                amp.eval_amp2(momenta, scratch, amp2);
                amp.eval_jamp2(momenta, scratch, jamp2);
            }
            SubAmplitude::Running(running) => {
                let amp = running.borrow();
                amp.amplitude().eval_hel_m2(momenta, scratch, hel_m2);
                amp.amplitude().eval_amp2(momenta, scratch, amp2);
                amp.amplitude().eval_jamp2(momenta, scratch, jamp2);
            }
        }
    }
}

/// A subprocess's amplitudes with its forbidden on-shell s-channels (`$`)
/// zeroed: one prototype per pattern of zeroed lines, evaluated at the coupling
/// the subprocess itself is bound at.
pub(crate) struct VetoedAmplitudes<'a> {
    veto: &'a OnShellVeto,
    /// Indexed by pattern; `None` at `0` (the whole amplitude, the subprocess
    /// itself) and where no diagram survives.
    protos: Vec<Option<SubprocessProto<'a>>>,
}

impl<'a> VetoedAmplitudes<'a> {
    /// Every pattern amplitude starts scale-aware at the parameter card's own
    /// coupling, and follows whatever coupling the subprocess is moved to.
    pub(crate) fn new(
        veto: &'a OnShellVeto,
        sub: &SubprocessProto<'a>,
        evaluated: &EvaluatedModel,
    ) -> Self {
        assert_eq!(
            veto.n_configs(),
            sub.evaluator().n_configs(),
            "a veto flags its own subprocess's configurations"
        );
        let protos = veto
            .amplitudes()
            .map(|eval| {
                eval.map(|eval| SubprocessProto {
                    symmetry_factor: sub.symmetry_factor,
                    amp: ProtoAmplitude::Running(ScaleAwareAmplitude::new(eval, evaluated)),
                })
            })
            .collect();
        VetoedAmplitudes { veto, protos }
    }

    fn bind(&self) -> BoundVetoed<'a> {
        BoundVetoed {
            veto: self.veto,
            subs: self
                .protos
                .iter()
                .map(|p| p.as_ref().map(SubprocessProto::bind))
                .collect(),
        }
    }
}

/// One thread's copy of a [`VetoedAmplitudes`].
pub(crate) struct BoundVetoed<'a> {
    veto: &'a OnShellVeto,
    subs: Vec<Option<BoundSubprocess<'a>>>,
}

impl<'a> BoundVetoed<'a> {
    /// The amplitude with `pattern`'s lines zeroed, moved to `main`'s coupling,
    /// or `None` where no diagram survives.
    fn part(&self, pattern: u32, main: &BoundSubprocess<'_>) -> Option<&BoundSubprocess<'a>> {
        let part = self.subs[pattern as usize].as_ref()?;
        if let Some(alpha_s) = main.alpha_s() {
            part.set_alpha_s(alpha_s);
        }
        Some(part)
    }
}

pub(crate) fn bind_vetoes<'a>(
    vetoes: &[Option<VetoedAmplitudes<'a>>],
) -> Vec<Option<BoundVetoed<'a>>> {
    vetoes
        .iter()
        .map(|v| v.as_ref().map(VetoedAmplitudes::bind))
        .collect()
}

pub(crate) fn vetoed_of<'s, 'a>(
    vetoed: &'s [Option<BoundVetoed<'a>>],
    i: usize,
) -> Option<&'s BoundVetoed<'a>> {
    vetoed.get(i).and_then(Option::as_ref)
}

/// One thread's `N`-lane copy of a [`SubprocessProto`]: the amplitude on a lane
/// pack, its own arena, and, where the coupling runs, its own pools with one
/// coupling per lane.
///
/// Lane `k` of an evaluation is the scalar copy's evaluation at lane `k`'s
/// momenta and coupling. An amplitude on the reference path has no lane form
/// ([`ScaleAwareAmplitude::lanes`]); its points are evaluated one at a time
/// through the scalar copy, and [`batched`](Self::batched) says so.
pub(crate) enum LaneSubprocess<'a, const N: usize>
where
    Lanes<N>: SupportedLanes<N>,
{
    Fixed {
        amp: BoundAmplitude<'a, LaneField<N>>,
        scratch: ScratchSpace<LaneField<N>>,
    },
    Running {
        amp: LaneScaleAware<'a, N>,
        scratch: ScratchSpace<LaneField<N>>,
    },
    Scalar,
}

impl<'a> SubprocessProto<'a> {
    /// A copy for one thread to evaluate `N` points at a time through.
    pub(crate) fn bind_lanes<const N: usize>(&self) -> LaneSubprocess<'a, N>
    where
        Lanes<N>: SupportedLanes<N>,
    {
        match &self.amp {
            ProtoAmplitude::Fixed(amp) => {
                let amp = amp.broadcast_lanes::<N>();
                let scratch = amp.scratch_space();
                LaneSubprocess::Fixed { amp, scratch }
            }
            ProtoAmplitude::Running(amp) => match amp.lanes::<N>() {
                Ok(amp) => {
                    let scratch = amp.scratch_space();
                    LaneSubprocess::Running { amp, scratch }
                }
                Err(_) => LaneSubprocess::Scalar,
            },
        }
    }
}

impl<const N: usize> LaneSubprocess<'_, N>
where
    Lanes<N>: SupportedLanes<N>,
{
    /// Whether the lanes are evaluated together; `false` on the reference
    /// path, whose points go through the scalar copy.
    pub(crate) fn batched(&self) -> bool {
        !matches!(self, LaneSubprocess::Scalar)
    }

    /// Move lane `k` to `alpha_s[k]`. An amplitude bound once at the card's
    /// own coupling has none to move.
    pub(crate) fn set_alpha_s_lanes(&mut self, alpha_s: [f64; N]) {
        if let LaneSubprocess::Running { amp, .. } = self {
            amp.set_alpha_s_lanes(alpha_s);
        }
    }

    /// The colour- and helicity-summed `|M|²` of each lane's point; the lanes'
    /// momenta must be kinematically homogeneous (every lane in its partonic
    /// centre of mass, beams along ±z).
    ///
    /// # Panics
    ///
    /// On the reference path.
    pub(crate) fn eval_m2(&mut self, momenta: &[LorentzVector<LaneField<N>>]) -> LaneField<N> {
        match self {
            LaneSubprocess::Fixed { amp, scratch } => amp.eval_m2(momenta, scratch),
            LaneSubprocess::Running { amp, scratch } => amp.amplitude().eval_m2(momenta, scratch),
            LaneSubprocess::Scalar => panic!("a reference-path amplitude has no lane form"),
        }
    }

    /// Each lane's per-configuration `AMP2` at the points
    /// [`eval_m2`](Self::eval_m2) last evaluated, read off that evaluation.
    ///
    /// # Panics
    ///
    /// On the reference path.
    pub(crate) fn filled_amp2(&self, amp2: &mut [LaneField<N>]) {
        match self {
            LaneSubprocess::Fixed { amp, scratch } => amp.filled_amp2(scratch, amp2),
            LaneSubprocess::Running { amp, scratch } => amp.amplitude().filled_amp2(scratch, amp2),
            LaneSubprocess::Scalar => panic!("a reference-path amplitude has no lane form"),
        }
    }
}

/// `main`'s `|M|²` at `ext` with its marked lines zeroed where they are on
/// their windows: the whole amplitude where none is.
pub(crate) fn vetoed_m2(
    vetoed: Option<&BoundVetoed<'_>>,
    main: &BoundSubprocess<'_>,
    ext: &[V],
) -> f64 {
    if let Some(v) = vetoed {
        let pattern = v.veto.pattern(ext);
        if pattern != 0 {
            return v.part(pattern, main).map_or(0.0, |part| part.eval_m2(ext));
        }
    }
    main.eval_m2(ext)
}

/// Zero the configurations in `weights` whose lines are zeroed at `ext`;
/// `false` where no line is and `weights` is untouched.
pub(crate) fn mask_zeroed(
    vetoed: Option<&BoundVetoed<'_>>,
    ext: &[V],
    weights: &mut [f64],
) -> bool {
    let Some(v) = vetoed else { return false };
    let pattern = v.veto.pattern(ext);
    if pattern == 0 {
        return false;
    }
    v.veto.mask(pattern, weights);
    true
}

/// MadEvent's single-diagram-enhancement weight of each of `main`'s
/// configurations at `ext`, written into `out`, for a point whose `|M|²`
/// [`vetoed_m2`] has just evaluated: the partition a configuration's share of
/// the cross section is taken in.
///
/// Under `cuts` (`sde_strategy = 2`, [`compile_configuration_weights`]) it is
/// `get_channel_cut`'s product of propagator denominators at total invariant
/// `s_tot`. Otherwise it is `AMP2_c`, read off the evaluation `vetoed_m2` just
/// ran, at the coupling that evaluation ran at, as `matrix_madevent_group_v4.inc`
/// forms it beside `ANS` from the same amplitudes; where marked lines are zeroed
/// at `ext`, the whole amplitude's `AMP2` with their configurations masked out,
/// as the configuration draw masks it.
pub(crate) fn enhancement_weights(
    vetoed: Option<&BoundVetoed<'_>>,
    main: &BoundSubprocess<'_>,
    ext: &[V],
    cuts: Option<(&ChannelSet, f64)>,
    out: &mut [f64],
) {
    if let Some((set, s_tot)) = cuts {
        let momenta: Vec<[f64; 4]> = ext.iter().map(components).collect();
        set.channel_cuts(&momenta, s_tot, out);
        return;
    }
    if let Some(v) = vetoed {
        let pattern = v.veto.pattern(ext);
        if pattern != 0 {
            main.eval_amp2(ext, out);
            v.veto.mask(pattern, out);
            return;
        }
    }
    main.filled_amp2(out);
}

/// One thread's split of a point's value over the configurations of every
/// subprocess an integrand sums: the parts each term was divided into, laid out
/// per subprocess as its configurations followed by one slot for the weight no
/// configuration carried.
///
/// Inactive until [`begin`](Self::begin), so a point evaluated for anything but
/// an integration's shares pays nothing for it.
///
/// After the configurations' parts an integrand may lay out one part per process
/// line its terms come from ([`add_to_line`](Self::add_to_line)): a second
/// partition of the same terms, scaled with the first and not counted in the
/// sum the scale is read off.
///
/// The parts are zero between points: [`finish`](Self::finish) clears what
/// [`split`](Self::split) wrote, so a point that records no term (a rejected
/// one) touches no part.
pub(crate) struct ShareSplit {
    on: Cell<bool>,
    written: Cell<bool>,
    /// How many leading parts partition the value over the configurations.
    configurations: usize,
    parts: RefCell<Vec<f64>>,
    weights: RefCell<Vec<f64>>,
}

impl ShareSplit {
    /// `configurations` parts over the configurations and `lines` over the
    /// process lines, and room for `widest` configuration weights.
    pub(crate) fn new(configurations: usize, lines: usize, widest: usize) -> Self {
        ShareSplit {
            on: Cell::new(false),
            written: Cell::new(false),
            configurations,
            parts: RefCell::new(vec![0.0; configurations + lines]),
            weights: RefCell::new(vec![0.0; widest]),
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.on.get()
    }

    /// Start a point: every part at zero, terms recorded from now on.
    pub(crate) fn begin(&self) {
        if self.written.replace(false) {
            // Parts left by a point that never reached `finish`.
            self.parts.borrow_mut().fill(0.0);
        }
        self.on.set(true);
    }

    /// Divide one subprocess's `term` over its `n_configs` configurations, in
    /// proportion to the weights `fill` writes, into the parts from `offset`.
    /// Where the weights carry nothing (every one zero, or not finite) the term
    /// goes to the slot after the configurations, so the parts still sum to the
    /// terms.
    pub(crate) fn split(
        &self,
        offset: usize,
        n_configs: usize,
        term: f64,
        fill: impl FnOnce(&mut [f64]),
    ) {
        if term == 0.0 {
            return;
        }
        let mut weights = self.weights.borrow_mut();
        let w = &mut weights[..n_configs];
        fill(w);
        let total: f64 = w.iter().sum();
        let mut parts = self.parts.borrow_mut();
        self.written.set(true);
        if total > 0.0 && total.is_finite() {
            for (p, &wc) in parts[offset..offset + n_configs].iter_mut().zip(w.iter()) {
                *p += term * (wc / total);
            }
        } else {
            parts[offset + n_configs] += term;
        }
    }

    /// Count `amount` of the terms [`split`](Self::split) records as process
    /// line slot `slot`'s.
    pub(crate) fn add_to_line(&self, slot: usize, amount: f64) {
        self.parts.borrow_mut()[self.configurations + slot] += amount;
    }

    /// End a point whose value was `value`: add each part's share of it into
    /// `out`, the parts scaled by `value` over their own sum, so the shares sum
    /// to `value` whatever constant factors stand between the terms and it.
    pub(crate) fn finish(&self, value: f64, out: &mut [f64]) {
        self.on.set(false);
        if !self.written.replace(false) {
            debug_assert!(value == 0.0, "a point of value {value} recorded no term");
            return;
        }
        let mut parts = self.parts.borrow_mut();
        add_shares(&parts, self.configurations, value, |s, share| {
            out[s] += share
        });
        parts.fill(0.0);
    }

    /// End a point whose value is not known yet: its parts moved into `saved`,
    /// for [`finish_saved`](Self::finish_saved) once the value is. Returns
    /// whether the point recorded a term; `saved` is left as it was where it
    /// did not.
    pub(crate) fn suspend(&self, saved: &mut Vec<f64>) -> bool {
        self.on.set(false);
        if !self.written.replace(false) {
            return false;
        }
        let mut parts = self.parts.borrow_mut();
        saved.clear();
        saved.extend_from_slice(&parts);
        parts.fill(0.0);
        true
    }

    /// [`finish`](Self::finish) of a point [`suspend`](Self::suspend)ed into
    /// `saved`, `written` being what that returned: each part's share of
    /// `value` handed to `add` with its index.
    pub(crate) fn finish_saved(
        &self,
        written: bool,
        saved: &[f64],
        value: f64,
        add: impl FnMut(usize, f64),
    ) {
        if !written {
            debug_assert!(value == 0.0, "a point of value {value} recorded no term");
            return;
        }
        add_shares(saved, self.configurations, value, add);
    }
}

/// Each of `parts`' share of `value`, the parts scaled by `value` over the sum
/// of the first `configurations` of them, handed to `add` with its index.
fn add_shares(parts: &[f64], configurations: usize, value: f64, mut add: impl FnMut(usize, f64)) {
    if value == 0.0 {
        return;
    }
    let total: f64 = parts[..configurations].iter().sum();
    debug_assert!(total != 0.0, "a point of value {value} recorded no term");
    if total != 0.0 {
        let scale = value / total;
        for (s, &p) in parts.iter().enumerate() {
            add(s, p * scale);
        }
    }
}

/// The layout [`ShareSplit`] reads: each subprocess's first part, for
/// subprocesses of `n_configs` configurations each, and the total.
pub(crate) fn share_offsets(n_configs: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let mut offsets = vec![0];
    for n in n_configs {
        offsets.push(offsets.last().copied().unwrap_or(0) + n + 1);
    }
    offsets
}

/// Where a marked line is zeroed at `ext`, the per-helicity `|M'_h|²` of the
/// amplitude with it removed, with that amplitude's evaluator, and its per-flow
/// `JAMP2` written into `jamp2` in the whole amplitude's flow indexing (flows it
/// does not reach at zero). `None` where no line is zeroed, leaving `jamp2` the
/// caller's.
pub(crate) fn zeroed_diagonals<'a>(
    vetoed: Option<&BoundVetoed<'a>>,
    main: &BoundSubprocess<'a>,
    ext: &[V],
    jamp2: &mut [f64],
) -> Option<(&'a AmplitudeEvaluator, Vec<f64>)> {
    let v = vetoed?;
    let pattern = v.veto.pattern(ext);
    if pattern == 0 {
        return None;
    }
    let (eval, flow_map) = v.veto.amplitude(pattern)?;
    let part = v.part(pattern, main)?;
    let mut hel_m2 = vec![0.0; eval.helicities().len()];
    let mut amp2 = vec![0.0; eval.n_configs()];
    let mut own = vec![0.0; eval.n_flows()];
    part.eval_diagonals(ext, &mut hel_m2, &mut amp2, &mut own);
    jamp2.iter_mut().for_each(|j| *j = 0.0);
    for (f, &g) in flow_map.iter().enumerate() {
        jamp2[g] = own[f];
    }
    Some((eval, hel_m2))
}

/// What turning a set of subprocesses scale-aware revealed about them.
pub(crate) struct ScaleAwareness {
    pub(crate) depends_on_alpha_s: bool,
    fallbacks: Vec<String>,
    alpha_s_ref: Option<f64>,
}

/// Replace every subprocess amplitude by a scale-aware copy of itself.
pub(crate) fn make_subs_scale_aware(
    subs: &mut [SubprocessProto<'_>],
    evaluated: &EvaluatedModel,
) -> ScaleAwareness {
    for sub in subs.iter_mut() {
        sub.make_scale_aware(evaluated);
    }
    let scale_aware = || subs.iter().filter_map(SubprocessProto::scale_aware);
    ScaleAwareness {
        depends_on_alpha_s: scale_aware().any(|a| a.depends_on_alpha_s()),
        fallbacks: scale_aware()
            .filter_map(|a| a.fallback().map(|f| f.to_string()))
            .collect(),
        alpha_s_ref: scale_aware().next().map(|a| a.alpha_s_ref()),
    }
}

/// Compile the run card's prescription for a process, deriving the channel
/// forests its clustering branch consults from the process's own diagrams.
///
/// One `(representative amplitude, diagrams)` pair per subprocess a sampling
/// channel can be drawn from, in the order the sampler pools them: a fixed-beam
/// run passes one, a hadronic run one per flavour group. The pairing is what
/// makes a drawn channel nameable to the scale — channel `j` of set `g` is
/// diagram `j` of `subprocesses[g].1`.
///
/// `needs_alpha_s` decides whether a running coupling is built beside the scales.
/// It is the caller's, because a caller that has no use for one can run against a
/// `pdlabel` whose `αs` lives in a PDF set it never loaded. `grid` is that set's
/// `AlphaS_*` metadata, for the label that demands it.
pub(crate) fn compile_scale_source(
    subprocesses: &[(&AmplitudeEvaluator, &[Diagram])],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    card: &RunCard,
    grid: Option<&AlphaSInfo>,
    needs_alpha_s: bool,
    closed: ClosedForms,
) -> Result<EventScaleSource, HadronicError> {
    let colors = ColorTable::new(
        model
            .particles
            .values()
            .map(|p| (p.pdg_code, p.color))
            .collect::<Vec<(i64, i32)>>(),
        card.maxjetflavor,
    );
    // Channel forests are MadGraph's 2 → n clustering input. A decay has none, and
    // needs none: its scales are fixed before a prescription is compiled
    // (`RunCard::for_decay`), so nothing clusters it.
    if subprocesses.iter().all(|(rep, _)| rep.n_in() == 1) {
        return EventScaleSource::from_run_card(
            card,
            evaluated.alpha_s(),
            grid,
            None,
            needs_alpha_s,
            closed,
        );
    }
    let mut sets = Vec::with_capacity(subprocesses.len());
    for (rep, diagrams) in subprocesses {
        let derived = derive_channels(
            diagrams,
            rep.external_particles(),
            rep.n_in(),
            model,
            evaluated,
        )?;
        let tables = MergeTablesByOrder::build(&derived.set);
        sets.push(Channels {
            derived,
            colors: colors.clone(),
            tables,
        });
    }
    EventScaleSource::from_run_card(
        card,
        evaluated.alpha_s(),
        grid,
        Some(sets),
        needs_alpha_s,
        closed,
    )
}

/// Whether MadEvent's per-configuration enhancement weight is the squared
/// amplitude alone (`true`) or `get_channel_cut`'s product of inverse propagator
/// denominators alone (`false`), as the run card selects it.
///
/// `matrix1.f`'s `MULTI_CHANNEL` block weights configuration `c` by
/// `AMP2_c · CC_c` at `SDE_strategy = 1` and by `CC_c` alone otherwise, where
/// `CC_c` is `genps.f`'s `get_channel_cut`. That returns `1` at
/// `SDE_strategy = 1` with `tmin_for_channel = -1`, and at `SDE_strategy = 2`
/// the denominator product [`ChannelSet::channel_cuts`] forms.
///
/// A `tmin_for_channel` off `-1` is refused here as well as by the run-card
/// parser (which a deserialised card has not been through), because neither
/// weight describes it: it multiplies `CC_c` by an
/// exponential suppression of the spacelike lines below `t/s_tot = tmin`, which
/// `channel_cuts` does not form, and at `SDE_strategy = 1` that factor reads a
/// `t` `get_channel_cut` never assigns, so there is no definite weight to
/// reproduce.
pub(crate) fn configurations_weighted_by_amp2(card: &RunCard) -> Result<bool, HadronicError> {
    let tmin = card.float("tmin_for_channel");
    if tmin != -1.0 {
        return Err(HadronicError::RunCard(RunCardError::UnsupportedField {
            name: "tmin_for_channel".to_string(),
            value: tmin.to_string(),
            default: "-1".to_string(),
            why: "no configuration weight here applies get_channel_cut's tmin \
                      suppression of spacelike lines",
        }));
    }
    Ok(card.int("SDE_strategy") == 1)
}

/// The channel forests MadEvent's enhancement weight is a product over, one set
/// per subprocess — or `None` where the run card leaves that weight the squared
/// amplitude and no forest is read at all ([`configurations_weighted_by_amp2`]).
///
/// This is derived beside the scale prescription rather than out of it: a run
/// whose matrix element carries no strong coupling compiles no prescription, and
/// its events still have a colour flow to draw in a configuration.
pub(crate) fn compile_configuration_weights(
    subprocesses: &[(&AmplitudeEvaluator, &[Diagram])],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    card: &RunCard,
) -> Result<Option<Vec<ChannelSet>>, HadronicError> {
    if configurations_weighted_by_amp2(card)? {
        return Ok(None);
    }
    let mut sets = Vec::with_capacity(subprocesses.len());
    for (rep, diagrams) in subprocesses {
        sets.push(
            derive_channels(
                diagrams,
                rep.external_particles(),
                rep.n_in(),
                model,
                evaluated,
            )?
            .set,
        );
    }
    Ok(Some(sets))
}

/// Hold every subprocess at the coupling a constant prescription implies, and
/// assemble the report describing what was installed.
pub(crate) fn constant_scale_report(
    subs: &mut [SubprocessProto<'_>],
    source: Option<&EventScaleSource>,
    awareness: ScaleAwareness,
) -> RunningCouplingReport {
    let constant_scales = source.and_then(EventScaleSource::constant_scales);
    let constant_alpha_s = match (constant_scales, source.and_then(|s| s.alpha_s())) {
        (Some(scales), Some(running)) => Some(running.eval(scales.mu_r)),
        _ => None,
    };
    // The constant coupling is reported whatever the matrix element is made of —
    // it is what a record on this run says it was evaluated at — but it is only
    // *applied* where something reads it. Rebinding an amplitude with no `αs` in
    // it would move nothing and is left undone rather than assumed harmless.
    if let (Some(alpha_s), true) = (constant_alpha_s, awareness.depends_on_alpha_s) {
        for sub in subs.iter_mut() {
            sub.set_alpha_s(alpha_s);
        }
    }
    RunningCouplingReport {
        depends_on_alpha_s: awareness.depends_on_alpha_s,
        channels: source
            .and_then(EventScaleSource::channels)
            .map(|sets| sets.iter().map(Channels::len).sum()),
        constant_scales,
        constant_alpha_s,
        alpha_s_ref: awareness.alpha_s_ref,
        fallbacks: awareness.fallbacks,
    }
}

/// A ready-to-integrate cross section for a **fixed-energy, no-PDF** beam
/// configuration (`lpp = 0`) and an arbitrary final-state multiplicity, sampled
/// under VEGAS.
///
/// The incoming particles *are* the beam particles: the run card's two energies
/// and their own pole masses fix `ŝ` ([`FixedBeams`]), so there is no `τ`/`x`
/// sampling and no PDF luminosity. The phase-space [`PhaseSpaceMap`] maps the
/// VEGAS uniforms to `n` on-shell final-state momenta summing to `(√ŝ, 0, 0, 0)`
/// and supplies the invariant-volume weight; the two beams sit on their own mass
/// shells along ±z at the same `√ŝ`, so the full external set is already the
/// partonic-CM, ±z-beam frame the helicity-pruned [`BoundAmplitude::eval_m2`]
/// requires. The cut filter reads the laboratory frame, which the beams' own
/// boost separates from that one unless they carry equal energy and mass.
///
/// The map is flat [`RamboChannel`] by default. [`use_multichannel`] swaps in a
/// resonance-aware [`MultiChannel`] combiner with one channel per configuration
/// ([`channel_diagrams`]), α-adapted to this very
/// integrand, so a narrow Breit–Wigner peak (which flat RAMBO under-samples) is
/// importance-mapped and the integral converges at far lower variance. Both maps
/// carry the *same* invariant-volume weight normalisation (`R_n`, no `2π`), so the
/// master formula below is unchanged — only the sampling density is.
///
/// [`use_multichannel`]: FixedBeamIntegrand::use_multichannel
///
/// # Master formula
///
/// ```text
/// σ̂ = 1/F · ⟨spin·colour avg⟩ · ∫ dΦ_n Σ_sub S_sub |M_sub|²
///    = 1/F · avg · (2π)^{4−3n} · ⟨weight · Σ_sub S_sub |M_sub|²⟩_uniform
/// ```
///
/// with `F = 2 λ^{1/2}(ŝ, m_a², m_b²)` the Møller flux of the two beams
/// ([`FixedBeams::inverse_flux`]), `2ŝ` when both are massless,
///
/// and where `|M_sub|²` is a subprocess's colour+helicity-summed matrix element
/// ([`eval_m2`]), the `(2π)^{4−3n}` factor turns the map's invariant volume `R_n`
/// into the full `dΦ_n` measure, and `S_sub = 1/Π_s n_s!` is that subprocess's own
/// identical-particle symmetry factor ([`identical_particle_factor`]), undoing
/// `dΦ_n`'s over-counting of the permutations of its identical outgoing legs. It
/// sits inside the sum because subprocesses sharing one map — one outgoing mass
/// list — need not share an outgoing multiset.
///
/// [`eval_m2`]: BoundAmplitude::eval_m2
pub struct FixedBeamIntegrand<'a> {
    subs: Vec<SubprocessProto<'a>>,
    cuts: &'a Cuts,
    sqrt_s: f64,
    /// Unit-hypercube → phase-space map over the outgoing legs, on the fixed `√ŝ`
    /// and masses: flat [`RamboChannel`] by default, a resonance-aware
    /// [`MultiChannel`] once [`use_multichannel`](Self::use_multichannel) has run.
    sampler: Sampler,
    /// What the composition rule chose for each channel of an installed
    /// multichannel map, read off the channels as they were built and kept
    /// because they are type-erased behind [`Channel`] afterwards. Empty under
    /// flat RAMBO, which is not a rule-based composition.
    channel_samplers: Vec<ChannelSampler>,
    /// Each channel's [`DiagramChannel::map_key`], in channel order; empty under
    /// flat RAMBO.
    channel_map_keys: Vec<String>,
    /// The outgoing pole masses in leg order, the map's targets.
    final_masses: Vec<f64>,
    /// `1 / Π_a (n_spin · n_colour)` over the incoming legs.
    spin_color_avg: f64,
    /// The `(2π)^{4−3n}` measure factor.
    lips_2pi: f64,
    /// The initial state the integrand was built on: two beams, or one particle
    /// decaying at rest.
    initial: InitialState,
    /// The incoming momenta ([`InitialState::momenta`]): two beams in the partonic
    /// centre of mass, or the decaying particle at rest — the configuration every
    /// evaluation, scale and event record in this integrand is made in.
    incoming: Vec<V>,
    /// The master formula's `1/F` ([`InitialState::inverse_flux`]): the Møller
    /// flux `1 / (2 λ^{1/2}(ŝ, m_a², m_b²))` of two beams, `1/(2M)` for a decay.
    inverse_flux: f64,
    /// The `z` velocity that carries a centre-of-mass momentum into the laboratory
    /// frame the cut filter reads. Exactly zero whenever the two frames coincide,
    /// where the boost is skipped entirely.
    lab_beta: f64,
    /// How a per-channel adaptation builds and refines the channels' grids. Its
    /// damping exponent follows the active sampler: [`VEGAS_ALPHA`] over the raw
    /// flat map, [`VEGAS_ALPHA_MAPPED`] once a multichannel map has already
    /// flattened the integrand's known peaks.
    vegas: VegasConfig,
    /// The run card's per-event renormalisation scale, once
    /// [`use_running_coupling`](Self::use_running_coupling) has installed it.
    /// `None`, or a prescription that resolves to a constant, leaves every
    /// subprocess at one coupling and costs nothing per point.
    scales: Option<EventScaleSource>,
    /// One evaluation context per thread that has evaluated a point, forked from
    /// `subs` on first use. See [`FixedBeamScratch`].
    scratch: ThreadLocal<FixedBeamScratch<'a>>,
    /// Length the configuration draw's `AMP2` buffer is sized to, zero where no
    /// draw runs. Held on the integrand because a per-thread scratch is built
    /// after the prescription that decides it.
    amp2_len: usize,
    /// The coupling the configuration draw forms `AMP2` at, so the drawn
    /// configuration is a function of the momenta and not of whatever scale the
    /// previous point left bound. `None` where no draw runs.
    amp2_alpha_s: Option<f64>,
    /// Points whose `AMP2` carried no probability at all, where the draw kept the
    /// sampling channel instead. Such a point's every diagram amplitude vanishes,
    /// so it carries no weight either — the count is here to say so rather than to
    /// absorb it.
    scale_draw_fallbacks: AtomicU64,
    /// The channel forests MadEvent's enhancement weight is a product over, where
    /// the run card makes that weight something other than the squared amplitude.
    /// `None` leaves every configuration draw on `AMP2`. Otherwise one set per
    /// subprocess, each derived from that subprocess's own diagrams, so a
    /// subprocess indexes its own configurations.
    config_weights: Option<Vec<ChannelSet>>,
    /// Whether any subprocess's matrix element moves with the strong coupling.
    ///
    /// The prescription is compiled whatever the answer, because a run card that
    /// asks for a per-event scale gets one in the event record either way. What
    /// this decides is whether the *integrand* reads it: with no `αs` in the
    /// amplitude a point's value is the same at every scale, so the per-point
    /// clustering and coupling solve are skipped and the integral is what it
    /// would be with no prescription installed at all.
    alpha_s_dependent: bool,
    /// The first refusal a sampled point ran into ([`FixedBeamIntegrand::fault`]).
    fault: OnceLock<SampledPointFault>,
    /// Raised with the first fault ([`stop_at_fault`](Self::stop_at_fault)); a
    /// signal nobody reads until a caller installs its own.
    fault_stop: StopSignal,
    /// Whether no leg of any subprocess is polarized, so the matrix element is
    /// summed over every helicity of every external state.
    unpolarized: bool,
    /// What the caller asked of the phase-space maps; read when the multichannel
    /// map is built, every unnamed choice settled by the rule then.
    map_options: MapOptions,
    /// The maps the installed multichannel map was built under, or `None` under
    /// flat RAMBO.
    maps: Option<MapChoices>,
    /// The floor every selection weight is raised to after the α survey
    /// ([`floored_alphas`]), or `None` to install the survey's weights as they
    /// came out.
    alpha_floor: Option<f64>,
    /// Per subprocess, the amplitudes with forbidden on-shell s-channels (`$`)
    /// zeroed ([`use_onshell_veto`](Self::use_onshell_veto)). Empty, or `None`
    /// for a subprocess, leaves its matrix element whole.
    vetoes: Vec<Option<VetoedAmplitudes<'a>>>,
    /// Per subprocess, its per-pairing amplitudes under a pairing-weighted
    /// filter ([`use_pairing_weights`](Self::use_pairing_weights)); empty
    /// otherwise.
    pairings: Vec<Option<PairingAmplitudes<'a>>>,
    /// Per subprocess, the timelike lines of every configuration
    /// ([`use_resonances`](Self::use_resonances)). Empty leaves the event
    /// configuration draw on `AMP2` alone.
    resonances: &'a [SubprocessResonances],
    /// The fewest accepted points an iteration must give a channel before its
    /// grid is refined on them.
    min_refine_accepted: usize,
    /// How many points an integration evaluates at once.
    lane_width: LaneWidth,
    /// The multichannel map at the lane width, under the scalar one's selection
    /// weights; none at one lane or under the flat map.
    lane_combiner: LaneCombiner,
    /// Per subprocess, the process line its term belongs to, below
    /// `line_count`; empty where values are not split over lines
    /// ([`use_process_lines`](Self::use_process_lines)).
    line_of: Vec<usize>,
    line_count: usize,
    /// Per subprocess, its first part of a point's split over configurations
    /// ([`ShareSplit`]), and the total last.
    share_offsets: Vec<usize>,
}

/// One thread's private half of a [`FixedBeamIntegrand`].
///
/// Everything a point evaluation writes lives here, so the integrand itself is
/// immutable while an integration runs and can be shared across a rayon pool.
/// Nothing in it carries information from one point to the next that changes a
/// value: the amplitudes rescale from the card's own `αs` rather than from the
/// previous point's, and the coupling memo returns what a recomputation would.
/// A point's value is therefore the same whichever thread takes it.
struct FixedBeamScratch<'a> {
    /// This thread's own amplitudes ([`SubprocessProto::bind`]).
    subs: Vec<BoundSubprocess<'a>>,
    /// Reused marshalling buffer for the outgoing momenta the scale reads.
    scale_buf: RefCell<Vec<[f64; 4]>>,
    /// The last `(μR, αs(μR))` pair, so a repeated scale does not repeat the
    /// coupling's Newton solve. The prescription can be dynamic and still land on
    /// one value every event — a fixed-beam `2 → 2` clusters to `√ŝ/2` whatever the
    /// point — and that case is only visible per event, not from the run card.
    last_coupling: Cell<(f64, f64)>,
    /// Reused `AMP2` buffer for the configuration draw, one entry per integration
    /// configuration of the subprocess the channel forests were derived from.
    amp2_buf: RefCell<Vec<f64>>,
    /// This thread's copies of [`FixedBeamIntegrand::vetoes`], per subprocess.
    vetoed: Vec<Option<BoundVetoed<'a>>>,
    /// This thread's copies of [`FixedBeamIntegrand::pairings`], per
    /// subprocess.
    pairings: Vec<Option<BoundPairings<'a>>>,
    /// This thread's count of the points it evaluated
    /// ([`FixedBeamIntegrand::census`]).
    census: CensusCell,
    /// This thread's split of a point's value over configurations.
    shares: ShareSplit,
    /// This thread's buffers for windows of lane packs, per width.
    lanes: lanes::LaneScratches<'a>,
}

/// The phase-space map a [`FixedBeamIntegrand`] draws through.
///
/// Held as a closed set rather than a trait object because the two arms are
/// integrated differently: the flat map is one integral over one grid, while the
/// combiner's integral splits into one term — and one grid — per channel.
enum Sampler {
    Flat(RamboChannel<f64>),
    Multi(MultiChannel<f64>),
}

impl Sampler {
    fn ndim(&self) -> usize {
        match self {
            Sampler::Flat(c) => c.ndim(),
            Sampler::Multi(c) => c.ndim(),
        }
    }

    /// One draw, with the channel it was made in, carrying that channel's own
    /// weight rather than the mixture's. The flat map has a single channel and so
    /// always reports `0`.
    fn draw_from(&self, u: &[f64]) -> (usize, PhaseSpacePoint<f64>) {
        match self {
            Sampler::Flat(c) => (0, c.sample(u)),
            Sampler::Multi(c) => c.draw_from(u),
        }
    }

    /// The point channel `channel` maps `u` to, with that channel's own weight.
    fn draw_in_channel(&self, channel: usize, u: &[f64]) -> PhaseSpacePoint<f64> {
        match self {
            Sampler::Flat(c) => {
                assert_eq!(channel, 0, "the flat map has a single channel");
                c.sample(u)
            }
            Sampler::Multi(c) => c.draw_in_channel(channel, u),
        }
    }

    /// The mixture weight `1/g` at `momenta`, completing a
    /// [`draw_from`](Self::draw_from). `own` is the weight the drawing channel
    /// gave the point, which under the single-channel flat map already is it.
    ///
    /// Split from the draw because it costs a density evaluation in every
    /// channel, which a point the cuts reject never needs.
    fn mixture_weight(&self, momenta: &[V], own: f64) -> f64 {
        match self {
            Sampler::Flat(_) => own,
            Sampler::Multi(c) => c.mixture_weight(momenta),
        }
    }

    /// The channel-split weight `αⱼ/g` at `momenta`, completing a
    /// [`draw_in_channel`](Self::draw_in_channel); `own` as in
    /// [`mixture_weight`](Self::mixture_weight).
    fn channel_weight(&self, channel: usize, momenta: &[V], own: f64) -> f64 {
        match self {
            Sampler::Flat(_) => own,
            Sampler::Multi(c) => c.channel_weight(channel, momenta),
        }
    }
}

/// One channel's share of a per-channel integration
/// ([`FixedBeamIntegrand::adapt_grids`]).
///
/// The integral is estimated as `Σⱼ ∫ dΦ f·αⱼgⱼ/g` — one VEGAS pass per term,
/// each over its channel's own `channel_ndim` coordinates — so every channel
/// carries its own trained grid, its own σⱼ ± Δσⱼ, and the sample budget it was
/// given. A run sampled by the flat map is the one-term case: `alpha = 1` and the
/// whole budget on a single grid.
#[derive(Debug, Clone)]
pub struct ChannelIntegration<G = VegasGrid> {
    /// The channel's selection weight `αⱼ`, the weight in its term's integrand.
    /// On a single mixture it is also the share of the sample budget the channel
    /// was allocated; a sum over final-state multiplicities scales that share by
    /// its part's ([`MultiplicitySum`](crate::multiplicity::MultiplicitySum)).
    pub alpha: f64,
    /// Points this channel drew in the run's last iteration (drawn, not
    /// accepted).
    pub neval: usize,
    /// The grid trained on this channel's term.
    pub grid: G,
    /// This term's integral and error, in natural units (GeV⁻²).
    pub result: VegasResult,
    /// Each kept iteration's own `(integral, variance)` for this term, in
    /// iteration order: the quoted variance exactly as measured, zero included.
    /// Every channel of a run keeps the same iterations, so the `k`th entries
    /// over the channels sum to the run's `k`th iteration total.
    pub kept: Vec<(f64, f64)>,
}

/// One share's part of a run's term ([`ConvergenceReport::shares`](crate::budget::ConvergenceReport::shares)):
/// its integral and standard deviation over the kept iterations, summed over
/// every channel. A share's iterations are never compared, so it has no χ²/dof.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShareResult {
    pub integral: f64,
    pub std_dev: f64,
}

/// The uniforms [`FixedBeamIntegrand::select_event`] draws an event's labels from:
/// the subprocess, the helicity, the integration configuration and the colour flow.
pub const SELECT_EVENT_DRAWS: usize = 4;

/// The discrete labels an accepted event carries besides its momenta, drawn by
/// [`FixedBeamIntegrand::select_event`].
///
/// Every one of them is summed over in the cross section, so none of them is a
/// sampling channel: they are read off diagonal accumulators after the fact, to
/// fill in an event record.
#[derive(Debug, Clone, PartialEq)]
pub struct EventSelection {
    /// Index into the integrand's subprocesses, in the order of the amplitudes
    /// it was built from.
    pub subprocess: usize,
    /// The helicity of each external leg, in process order.
    pub helicity: Vec<i32>,
    /// The `|M|²` of that helicity combination alone, off the diagonal it was
    /// drawn from, at the event's coupling.
    pub helicity_m2: f64,
    /// Index into the subprocess's colour-flow basis, and so into its
    /// [`ColorFlowTags`](crate::helas::color::flow_tags::ColorFlowTags) table.
    pub flow: usize,
    /// The integration configuration the flow was drawn in, `None` where none
    /// carried weight.
    pub config: Option<usize>,
    /// Whether that configuration reaches the flow at leading colour.
    pub leading: bool,
    /// The drawn subprocess's `|M|²` as this integrand evaluated it for the point,
    /// at the event's own coupling: what any other evaluation of the event's
    /// subprocess at the model's own parameters must reproduce.
    pub m2: f64,
    /// The point's [`Cuts::pass_pairings`] mask where the filter is
    /// pairing-weighted, the mask each subprocess's pairing weight was taken
    /// from; `None` elsewhere.
    pub pairings: Option<u64>,
    /// The drawn subprocess's pairing weight under that mask, the share of its
    /// `|M|²` its term of the point carried; one where the filter is not
    /// pairing-weighted.
    pub pairing_weight: f64,
}

/// The diagrams the integration channels are built from: one per configuration of
/// MadGraph's channel mapping ([`config_groups`]), written from the configuration's
/// lowest-numbered diagram.
///
/// A configuration's members share every propagator its channel map reads, up to
/// the substitution the mapping makes on a spacelike line — where MadGraph's own
/// `configs.inc` records the same representative's propagator.
pub fn channel_diagrams<'d>(diagrams: &'d [Diagram], model: &EvaluatedModel) -> Vec<&'d Diagram> {
    config_groups(diagrams, model.model())
        .into_iter()
        .map(|group| &diagrams[group[0]])
        .collect()
}

/// The phase-space maps the channels were built from: how many there are, how many
/// carry a peripheral spine, and — in detail — what each one draws against.
pub(crate) fn report_channel_maps(samplers: &[ChannelSampler]) {
    let spine = samplers
        .iter()
        .filter(|s| s.topology == SamplerTopology::Spine)
        .count();
    tracing::info!(
        "phase space: {} channels, {spine} peripheral, {} all-timelike",
        samplers.len(),
        samplers.len() - spine
    );
    if tracing::enabled!(tracing::Level::DEBUG) {
        for (j, sampler) in samplers.iter().enumerate() {
            tracing::debug!(
                "channel {j}: {:?}, {} resonances, {} spacelike lines",
                sampler.topology,
                sampler.resonances.len(),
                sampler.t_channels.len()
            );
        }
    }
}

/// Sum the per-channel terms: integrals add and errors add in quadrature.
///
/// The χ²/dof is the run-level statistic over the kept iterations: each
/// iteration's own total `Iₖ = Σⱼ Iⱼₖ ± (Σⱼ σ²ⱼₖ)^½` tested against the summed
/// estimate ([`iteration_totals`], [`chi2_per_dof_about`]). It reads whether the
/// iterations of the whole sum agree, and no channel whose iteration measured
/// no variance can set it, as a mean of the channels' own values would.
pub(crate) fn combine_channels<G>(per_channel: &[ChannelIntegration<G>]) -> VegasResult {
    let integral: f64 = per_channel.iter().map(|c| c.result.integral).sum();
    let variance: f64 = per_channel
        .iter()
        .map(|c| c.result.std_dev * c.result.std_dev)
        .sum();
    let totals = iteration_totals(per_channel.iter().map(|c| c.kept.as_slice()));
    VegasResult {
        integral,
        std_dev: variance.sqrt(),
        chi2_per_dof: chi2_per_dof_about(&totals, integral),
    }
}

/// Each kept iteration's own total over `channels`' kept iterations: the
/// integrals summed and the variances summed, iteration by iteration.
pub(crate) fn iteration_totals<'k>(
    channels: impl IntoIterator<Item = &'k [(f64, f64)]>,
) -> Vec<(f64, f64)> {
    let mut totals: Vec<(f64, f64)> = Vec::new();
    for kept in channels {
        if totals.is_empty() {
            totals = vec![(0.0, 0.0); kept.len()];
        }
        debug_assert_eq!(
            totals.len(),
            kept.len(),
            "every channel keeps every iteration"
        );
        for (t, &(i, v)) in totals.iter_mut().zip(kept) {
            t.0 += i;
            t.1 += v;
        }
    }
    totals
}

/// A channel's share `αⱼ · neval` of the per-iteration budget, before any floor.
pub(crate) fn channel_share(alpha: f64, neval: usize) -> usize {
    let share = (alpha * neval as f64).round();
    if share.is_finite() && share > 0.0 {
        share as usize
    } else {
        0
    }
}

impl<'a> FixedBeamIntegrand<'a> {
    /// Build the integrand from one or more bound subprocess amplitudes sharing
    /// the same external state.
    ///
    /// * `amps` — bound amplitudes whose colour+helicity-summed |M|² are added
    ///   (a single subprocess for a fully-specified initial state), each weighted
    ///   by its own identical-particle symmetry factor.
    /// * `cuts` — the compiled cut filter.
    /// * `initial` — the initial state: two beams from the run card's energies and
    ///   the incoming legs' pole masses ([`FixedBeams::from_run_card`]), or a
    ///   particle decaying at rest ([`DecayAtRest::from_legs`]), which makes the
    ///   integral a partial width.
    /// * `final_masses` — outgoing pole masses in leg order (the RAMBO targets).
    /// * `spin_color_avg` — the initial-state average ([`initial_spin_color_average`]).
    pub fn new(
        amps: Vec<&'a BoundAmplitude<'a, f64>>,
        cuts: &'a Cuts,
        initial: impl Into<InitialState>,
        final_masses: Vec<f64>,
        spin_color_avg: f64,
    ) -> Self {
        let initial = initial.into();
        let n = final_masses.len();
        let sqrt_s = initial.sqrt_s();
        let unpolarized = amps.iter().all(|a| !a.evaluator().is_polarized());
        let share_offsets = share_offsets(amps.iter().map(|a| a.evaluator().n_configs()));
        let subs = amps.into_iter().map(SubprocessProto::fixed).collect();
        let sampler = Sampler::Flat(RamboChannel::new(sqrt_s, final_masses.clone()));
        FixedBeamIntegrand {
            subs,
            cuts,
            sqrt_s,
            sampler,
            channel_samplers: Vec::new(),
            channel_map_keys: Vec::new(),
            final_masses,
            spin_color_avg,
            lips_2pi: (2.0 * PI).powi(4 - 3 * n as i32),
            initial,
            incoming: initial.momenta(),
            inverse_flux: initial.inverse_flux(),
            lab_beta: initial.lab_beta(),
            vegas: VegasConfig::new(VEGAS_ALPHA),
            scales: None,
            scratch: ThreadLocal::new(),
            amp2_len: 0,
            amp2_alpha_s: None,
            scale_draw_fallbacks: AtomicU64::new(0),
            config_weights: None,
            alpha_s_dependent: false,
            fault: OnceLock::new(),
            fault_stop: StopSignal::new(),
            unpolarized,
            map_options: MapOptions::default(),
            maps: None,
            alpha_floor: Some(DEFAULT_ALPHA_FLOOR),
            vetoes: Vec::new(),
            pairings: Vec::new(),
            resonances: &[],
            min_refine_accepted: crate::budget::MIN_REFINE_ACCEPTED,
            lane_width: LaneWidth::One,
            lane_combiner: LaneCombiner::none(),
            share_offsets,
            line_of: Vec::new(),
            line_count: 0,
        }
    }

    /// Draw an event's configuration only among those whose forced
    /// Breit–Wigner lines are inside their windows at the event's momenta
    /// ([`SubprocessResonances::mask_unadmitted`]), as MadEvent writes an event
    /// from a channel whose `cut_bw` passed. The configuration names the
    /// resonances [`select_event`](Self::select_event)'s caller writes.
    ///
    /// `resonances` holds one entry per subprocess, in subprocess order; empty
    /// leaves the draw unrestricted, and so does a subprocess with no forced
    /// line.
    ///
    /// # Panics
    ///
    /// If `resonances` is neither empty nor one entry per subprocess.
    pub fn use_resonances(&mut self, resonances: &'a [SubprocessResonances]) {
        assert!(
            resonances.is_empty() || resonances.len() == self.subs.len(),
            "one resonance table per subprocess"
        );
        self.resonances = resonances;
    }

    /// Evaluate each subprocess's matrix element as MadEvent does under a
    /// forbidden on-shell s-channel (`$`): with every marked propagator zeroed
    /// on its window ([`OnShellVeto`]). The configuration a point's scale is
    /// clustered in, and the one an event's colour flow is drawn in, are drawn
    /// from that matrix element's own `AMP2`, which leaves out the configurations
    /// carrying a zeroed line.
    ///
    /// `vetoes` holds one entry per subprocess, in subprocess order.
    ///
    /// # Panics
    ///
    /// If `vetoes` is neither empty nor one entry per subprocess, or a veto's
    /// configuration count is not its subprocess's. Under pairing weights
    /// ([`use_pairing_weights`](Self::use_pairing_weights)), if a veto was built
    /// without [`with_pairing_vetoes`](crate::onshell::with_pairing_vetoes).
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
            self.subs.len(),
            "one on-shell veto entry per subprocess"
        );
        self.vetoes = vetoes
            .iter()
            .zip(&self.subs)
            .map(|(veto, sub)| {
                veto.as_ref()
                    .map(|v| VetoedAmplitudes::new(v, sub, evaluated))
            })
            .collect();
        self.veto_pairings(evaluated);
        self.reset_scratch();
    }

    /// Form the pairing weights from the vetoed amplitudes, once both the
    /// pairing amplitudes and the vetoes are installed, in either order.
    fn veto_pairings(&mut self, evaluated: &EvaluatedModel) {
        for (pairings, veto) in self.pairings.iter_mut().zip(&self.vetoes) {
            if let (Some(pairings), Some(veto)) = (pairings, veto) {
                pairings.use_onshell_veto(veto.veto, evaluated);
            }
        }
    }

    /// Weight each subprocess's term by the share of its `|M|²` carried by the
    /// pairings whose filters accept the point, under a pairing-weighted
    /// `cut_decays` exemption ([`crate::pairing`]). `splits` holds one entry
    /// per subprocess, in subprocess order ([`subprocess_pairing_splits`]); an
    /// empty slice, for a filter that is not pairing-weighted, changes nothing.
    ///
    /// [`subprocess_pairing_splits`]: crate::pairing::subprocess_pairing_splits
    ///
    /// # Panics
    ///
    /// If `splits` is neither empty nor one entry per subprocess, or a veto in
    /// force ([`use_onshell_veto`](Self::use_onshell_veto)) was built without
    /// [`with_pairing_vetoes`](crate::onshell::with_pairing_vetoes).
    pub fn use_pairing_weights(
        &mut self,
        splits: &'a [Option<PairingSplit>],
        evaluated: &EvaluatedModel,
    ) {
        if splits.is_empty() {
            return;
        }
        assert_eq!(
            splits.len(),
            self.subs.len(),
            "one pairing entry per subprocess"
        );
        self.pairings = splits
            .iter()
            .map(|s| s.as_ref().map(|s| PairingAmplitudes::new(s, evaluated)))
            .collect();
        self.veto_pairings(evaluated);
        self.reset_scratch();
    }

    /// Ask for particular phase-space maps before a multichannel map is built;
    /// every choice left unnamed is settled by [`MapOptions::resolve`] from the
    /// diagrams then. Has no effect on a map already installed.
    pub fn set_map_options(&mut self, options: MapOptions) {
        self.map_options = options;
    }

    /// Raise every selection weight the α survey of
    /// [`use_multichannel`](Self::use_multichannel) settles on to at least
    /// `floor` and renormalise ([`floored_alphas`]); [`DEFAULT_ALPHA_FLOOR`]
    /// unless set, and `None` installs the survey's weights as they are. A
    /// survey that leaves no weight below the floor installs its weights bit
    /// for bit either way. Weights installed from a completed integration
    /// ([`use_multichannel_with_alphas`](Self::use_multichannel_with_alphas))
    /// are taken as given.
    pub fn set_alpha_floor(&mut self, floor: Option<f64>) {
        self.alpha_floor = floor;
    }

    /// The floor [`use_multichannel`](Self::use_multichannel) raises the
    /// surveyed weights to ([`set_alpha_floor`](Self::set_alpha_floor)).
    pub fn alpha_floor(&self) -> Option<f64> {
        self.alpha_floor
    }

    /// Refine the channels' grids under `rule` in every per-channel adaptation:
    /// [`adapt_grids`](Self::adapt_grids), [`adapt_grids_with`](Self::adapt_grids_with)
    /// and [`adapt_grids_budget`](Self::adapt_grids_budget).
    pub fn set_grid_rule(&mut self, rule: GridRule) {
        self.vegas.rule = rule;
    }

    /// The rule the channels' grids refine under ([`set_grid_rule`](Self::set_grid_rule)).
    pub fn grid_rule(&self) -> GridRule {
        self.vegas.rule
    }

    /// Refine a channel's grid in every per-channel adaptation only after an
    /// iteration in which it accepted at least `n` points; `0` refines every
    /// iteration.
    pub fn set_min_refine_accepted(&mut self, n: usize) {
        self.min_refine_accepted = n;
    }

    /// Evaluate an integration's points `width` at a time ([`LaneWidth`]).
    ///
    /// # Panics
    ///
    /// On a new width once a multichannel map is installed: the lane combiner
    /// is built with the map, from its diagrams, so the width is set first.
    pub fn set_lane_width(&mut self, width: LaneWidth) {
        assert!(
            width == self.lane_width || matches!(self.sampler, Sampler::Flat(_)),
            "set the lane width before installing the multichannel map"
        );
        self.lane_width = width;
    }

    /// Build [`lane_combiner`](Self::lane_combiner) for the multichannel map
    /// [`build_channels`](Self::build_channels) just built from `diagrams`, at
    /// the scalar combiner's selection weights.
    fn install_lane_combiner(&mut self, diagrams: &[Diagram], model: &EvaluatedModel) {
        let Sampler::Multi(combiner) = &self.sampler else {
            return;
        };
        let maps = self
            .maps
            .as_ref()
            .expect("the multichannel map records its choices");
        let lane_combiner = LaneCombiner::new(
            self.lane_width.lanes(),
            combiner.alphas(),
            &lanes::FixedBeamChannels {
                diagrams,
                model,
                maps,
                sqrt_s: self.sqrt_s,
                cuts: self.cuts,
            },
        );
        self.lane_combiner = lane_combiner;
    }

    /// The maps the installed multichannel map was built under — what an artifact
    /// banks so a generator rebuilds the same channels — or `None` under flat RAMBO.
    pub fn maps(&self) -> Option<MapChoices> {
        self.maps
    }

    /// One channel per integration configuration under the map options, settling the unnamed
    /// choices from the diagrams themselves and recording what was settled on.
    fn build_channels(
        &mut self,
        diagrams: &[Diagram],
        model: &EvaluatedModel,
    ) -> Vec<DiagramChannel<f64>> {
        let channels = channel_diagrams(diagrams, model);
        let shape = ProcessShape::of(channels.iter().copied(), model, self.sqrt_s, self.cuts);
        let choices = self.map_options.resolve(&shape);
        let built: Vec<DiagramChannel<f64>> = channels
            .into_iter()
            .map(|d| choices.channel(d, model, self.sqrt_s, self.cuts))
            .collect();
        if !built.is_empty() {
            tracing::info!(
                "phase-space maps: {} ({} soft-emission splits, chains of up to {} rungs, \
                 {} resonant pairs)",
                choices.describe(&self.map_options),
                shape.soft_emission_splits,
                shape.max_rungs,
                shape.resonant_pair_splits
            );
            self.maps = Some(choices);
        }
        built
    }

    /// This thread's evaluation context, forked from the integrand's own
    /// subprocesses the first time the thread evaluates a point.
    ///
    /// Setup takes `&mut self` and so runs before any of these exist; a fork
    /// therefore starts from the fully configured amplitudes.
    fn scratch(&self) -> &FixedBeamScratch<'a> {
        self.scratch.get_or(|| FixedBeamScratch {
            subs: self.subs.iter().map(SubprocessProto::bind).collect(),
            scale_buf: RefCell::new(Vec::with_capacity(self.final_masses.len())),
            last_coupling: Cell::new((f64::NAN, f64::NAN)),
            amp2_buf: RefCell::new(vec![0.0; self.amp2_len]),
            vetoed: bind_vetoes(&self.vetoes),
            pairings: self
                .pairings
                .iter()
                .map(|p| p.as_ref().map(PairingAmplitudes::bind))
                .collect(),
            census: CensusCell::default(),
            shares: ShareSplit::new(
                self.configuration_share_count(),
                self.line_count,
                self.subs
                    .iter()
                    .map(|s| s.evaluator().n_configs())
                    .max()
                    .unwrap_or(0),
            ),
            lanes: lanes::LaneScratches::default(),
        })
    }

    /// The parts [`value_in_channel_shared`](Self::value_in_channel_shared)
    /// splits a value into: per subprocess, in subprocess order, one per
    /// integration configuration of its evaluator (the order `AMP2` takes) and
    /// one for the weight no configuration carried; then, under
    /// [`use_process_lines`](Self::use_process_lines), one per process line.
    pub fn share_count(&self) -> usize {
        self.configuration_share_count() + self.line_count
    }

    /// The leading parts of [`share_count`](Self::share_count) that partition a
    /// value over the configurations.
    pub fn configuration_share_count(&self) -> usize {
        self.share_offsets.last().copied().unwrap_or(0)
    }

    /// Split every value over the process lines as well: `line_of[i]` is the
    /// line, in `0..lines`, subprocess `i`'s term belongs to.
    ///
    /// # Panics
    ///
    /// Unless `line_of` holds one line below `lines` per subprocess.
    pub fn use_process_lines(&mut self, line_of: Vec<usize>, lines: usize) {
        assert_eq!(line_of.len(), self.subs.len(), "one line per subprocess");
        assert!(line_of.iter().all(|&l| l < lines), "a line below {lines}");
        self.line_of = line_of;
        self.line_count = lines;
        self.reset_scratch();
    }

    /// Subprocess `i`'s first part in [`share_count`](Self::share_count)'s
    /// layout.
    pub fn share_offset(&self, i: usize) -> usize {
        self.share_offsets[i]
    }

    /// [`value_in_channel`](Self::value_in_channel), its value split over the
    /// configurations of every subprocess and added into `shares`
    /// ([`share_count`](Self::share_count) long).
    ///
    /// Each subprocess's term `S |M|²` is divided by MadEvent's enhancement
    /// weights at the point ([`enhancement_weights`]), `w_c / Σ_c w_c`: the
    /// factor `matrix_madevent_group_v4.inc` multiplies channel `c`'s integrand
    /// by. Over every configuration those factors sum to one, so the shares sum
    /// to the value.
    pub fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let sc = self.scratch();
        sc.shares.begin();
        let value = self.value_in_channel(channel, u);
        sc.shares.finish(value, shares);
        value
    }

    /// The points [`value`](Self::value) and
    /// [`value_in_channel`](Self::value_in_channel) evaluated since the integrand
    /// was built or the census last cleared: how many, how many passed the cuts,
    /// and how many of those had weight.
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

    /// Discard every thread's evaluation context, so the next point forks a fresh
    /// one from the integrand's own subprocesses.
    ///
    /// Setup that changes what a subprocess evaluates — installing a scale
    /// prescription, moving the coupling — must run this, or a thread that has
    /// already evaluated a point would keep the amplitudes it forked before.
    fn reset_scratch(&mut self) {
        self.scratch.clear();
    }

    /// Evaluate the matrix element at the strong coupling the run card's per-event
    /// renormalisation scale implies, instead of at the parameter card's own.
    ///
    /// Each subprocess is replaced by a scale-aware copy owning its constant pools;
    /// the channel forests the `-1` scale clusters against are derived from
    /// `subprocess_diagrams` (one list per subprocess, in order) rather than
    /// declared per process. The clustering reads the first subprocess's
    /// configurations over the union of every list, whose leading configurations
    /// are the first subprocess's own; the enhancement weights are each
    /// subprocess's own.
    /// A fixed-beam run has no parton distributions, so only `μR` is consumed here —
    /// the per-beam `μF` the same prescription produces has nothing to feed.
    ///
    /// Call this **before** [`use_multichannel`](Self::use_multichannel), so the
    /// α-adaptation survey sees the integrand the integration will see.
    ///
    /// The scale is resolved once here on a sampled, cut-passing phase-space point,
    /// so a prescription this crate refuses — an unimplemented clustering above all —
    /// stops the run at setup instead of at the first VEGAS point.
    ///
    /// On a decay the card is read as MadEvent reads it for one incoming particle
    /// ([`RunCard::for_decay`]): the renormalisation scale is the decaying
    /// particle's mass unless the card fixes it, and the factorisation scales are
    /// the card's constants, so no event is ever clustered.
    pub fn use_running_coupling(
        &mut self,
        subprocess_diagrams: &[&[Diagram]],
        model: &UFOModel,
        evaluated: &EvaluatedModel,
        card: &RunCard,
    ) -> Result<RunningCouplingReport, HadronicError> {
        assert_eq!(
            subprocess_diagrams.len(),
            self.subs.len(),
            "one diagram list per subprocess"
        );
        let diagrams: Vec<Diagram> = subprocess_diagrams
            .iter()
            .flat_map(|d| d.iter().cloned())
            .collect();
        let diagrams = diagrams.as_slice();
        let decay_card;
        let card = match self.initial {
            InitialState::Beams(_) => card,
            InitialState::Decay(decay) => {
                decay_card = card.for_decay(decay.mass());
                &decay_card
            }
        };
        let awareness = make_subs_scale_aware(&mut self.subs, evaluated);
        // The enhancement weight the configuration draws follow is a property of
        // the run card, not of the scale, so it is installed whether or not a
        // prescription is.
        let per_subprocess: Vec<(&AmplitudeEvaluator, &[Diagram])> = self
            .subs
            .iter()
            .zip(subprocess_diagrams)
            .map(|(sub, d)| (sub.evaluator(), *d))
            .collect();
        self.config_weights =
            compile_configuration_weights(&per_subprocess, model, evaluated, card)?;
        self.alpha_s_dependent = awareness.depends_on_alpha_s;
        // A fixed-beam run has no parton distributions, so `pdlabel` never reaches
        // the branch that would want a set's alpha_s tabulation, and the coupling
        // is the parameter card's own run at two loops — `setrun.f`'s `lpp = 0`
        // branch. It is built whether or not the matrix element moves with it,
        // because the event record reports `αs(μR)` on every run that has a strong
        // coupling to report. A model declaring no `aS` has none to run from and
        // gets the scales without one.
        let needs_alpha_s = evaluated.alpha_s().is_some() || awareness.depends_on_alpha_s;
        let source = compile_scale_source(
            &[(self.subs[0].evaluator(), diagrams)],
            model,
            evaluated,
            card,
            None,
            needs_alpha_s,
            ClosedForms::FixedBeams,
        )?;
        if source.constant_scales().is_none() {
            self.probe_scale(&source)?;
        }
        let report = constant_scale_report(&mut self.subs, Some(&source), awareness);
        if source.draws_configuration() {
            self.amp2_len = self.subs[0].evaluator().n_configs();
            self.amp2_alpha_s = report.alpha_s_ref;
        }
        self.scales = Some(source);
        self.reset_scratch();
        Ok(report)
    }

    /// Resolve the scale on the cut-passing points of a fixed pseudo-random draw,
    /// so a refusal that would otherwise surface mid-integration surfaces at setup.
    ///
    /// The draw goes through the cut filter because the scale is only ever asked for
    /// on points that pass it: an unphysical configuration — a leg carrying no
    /// energy, say — has no beam measure to compare, and refusing on one would say
    /// nothing about the process.
    ///
    /// A vetoed point is not a refusal — it is one ordinary zero-weight point — so
    /// the probe steps over it and keeps drawing. The one degenerate case reported
    /// is the factorisation floor's, on the evidence
    /// [`SCALE_PROBE_MIN_FLOOR`] asks for; a point vetoed by `xqcut` says nothing
    /// about the floor. Fixed-energy beams carry no parton density, so the floor
    /// is never applied here and the refusal is the proton integrand's in
    /// practice; the rule is the same on both so that neither reports a cause
    /// it did not observe.
    fn probe_scale(&self, source: &EventScaleSource) -> Result<(), HadronicError> {
        use rand::Rng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(SCALE_PROBE_SEED);
        let mut tally = ScaleProbeTally::default();
        for _ in 0..SCALE_PROBE_DRAWS {
            let u: Vec<f64> = (0..self.sampler.ndim())
                .map(|_| rng.random::<f64>())
                .collect();
            let (channel, point) = self.sampler.draw_from(&u);
            let ext = self.externals(&point.momenta);
            if self.passes_cuts(&ext) {
                match self.point_scales_of(self.scratch(), source, &point.momenta, channel)? {
                    PointScales::Scales(_) => return Ok(()),
                    PointScales::Vetoed(veto) => tally.record(veto),
                }
            }
        }
        tally.verdict()
    }

    /// The scales at one phase-space point, from the beams, the outgoing momenta
    /// and the sampling channel the point was drawn in.
    fn event_scales_of(
        &self,
        sc: &FixedBeamScratch<'a>,
        source: &EventScaleSource,
        momenta: &[V],
        channel: usize,
    ) -> Result<EventScales, ScaleError> {
        Ok(match self.point_scales_of(sc, source, momenta, channel)? {
            PointScales::Scales(scales) => scales,
            // The floor applies only to a beam carrying a parton density, and
            // `ScaleChoice::from_run_card` reads that off the card as
            // `lpp != 0`. A fixed-energy card gives `false` on both beams, so
            // the comparison is short-circuited and the refusal is never built.
            PointScales::Vetoed(_) => unreachable!(
                "the factorisation floor was applied on beams carrying no parton density"
            ),
        })
    }

    /// [`event_scales_of`](Self::event_scales_of) keeping the floor refusal,
    /// which only the setup probe has a use for.
    fn point_scales_of(
        &self,
        sc: &FixedBeamScratch<'a>,
        source: &EventScaleSource,
        momenta: &[V],
        channel: usize,
    ) -> Result<PointScales, ScaleError> {
        if let Some(scales) = source.constant_scales() {
            return Ok(PointScales::Scales(scales));
        }
        // A decay's scales are fixed when the prescription is installed
        // (`RunCard::for_decay`), so a prescription that reads the event only ever
        // meets two beams.
        let [a, b] = self.incoming[..] else {
            unreachable!("a per-event scale prescription on a decay")
        };
        let mut buf = sc.scale_buf.borrow_mut();
        buf.clear();
        buf.extend(momenta.iter().map(components));
        source.point_scales(
            [components(&a), components(&b)],
            &buf,
            SampledChannel::sole(channel),
        )
    }

    /// The scales this integrand evaluates a point at, when a prescription was
    /// installed by [`use_running_coupling`](Self::use_running_coupling).
    ///
    /// An event record has to report the scale its matrix element actually ran
    /// at, so it reads it from here rather than compiling a second prescription
    /// off the same run card and hoping the two agree. `None` only where no
    /// prescription was installed at all, which is a caller that never asked for
    /// one.
    ///
    /// `channel` is the configuration the clustering prescription reads the point
    /// in. With the configuration draw live that is not the sampling channel the
    /// point came from but the one drawn from the point's trailing uniform;
    /// [`event_scales_at`](Self::event_scales_at) makes that draw, and is what an
    /// event record reads.
    pub fn event_scales(
        &self,
        momenta: &[V],
        channel: usize,
    ) -> Option<Result<EventScales, ScaleError>> {
        let source = self.scales.as_ref()?;
        Some(self.event_scales_of(self.scratch(), source, momenta, channel))
    }

    /// The source an event record's `AQCDUP` is evaluated from, when one was built.
    pub fn alpha_s_source(&self) -> Option<&AlphaSSource> {
        self.scales.as_ref()?.alpha_s()
    }

    /// The compiled per-event prescription, once
    /// [`use_running_coupling`](Self::use_running_coupling) installed one.
    pub fn scale_source(&self) -> Option<&EventScaleSource> {
        self.scales.as_ref()
    }

    /// Move every subprocess to the coupling this point's renormalisation scale
    /// implies. A constant prescription was applied once at installation, and a
    /// matrix element with no strong coupling in it has no coupling to move, so
    /// both return here without touching the momenta.
    ///
    /// The second case is what keeps a run card's per-event scale out of the
    /// cross section on a process with no `αs` in it: the scale is still resolved
    /// per event for the record, but nothing the integral is built from reads it,
    /// so no clustering runs on the integration path and no point's value moves.
    ///
    /// `false` where the prescription refused the point: the refusal is kept as
    /// the integrand's [`fault`](Self::fault), the subprocesses stay at their
    /// previous coupling, and the caller gives the point no weight.
    fn apply_scale(&self, sc: &FixedBeamScratch<'a>, momenta: &[V], channel: usize) -> bool {
        if !self.alpha_s_dependent {
            return true;
        }
        let Some(source) = &self.scales else {
            return true;
        };
        if source.constant_scales().is_some() {
            return true;
        }
        let Some(running) = source.alpha_s() else {
            return true;
        };
        let scales = match self.event_scales_of(sc, source, momenta, channel) {
            Ok(scales) => scales,
            Err(e) => {
                self.record_fault(SampledPointFault::Scale(e));
                return false;
            }
        };
        let (last_mu_r, last_alpha_s) = sc.last_coupling.get();
        let alpha_s = if scales.mu_r == last_mu_r {
            last_alpha_s
        } else {
            let alpha_s = running.eval(scales.mu_r);
            sc.last_coupling.set((scales.mu_r, alpha_s));
            alpha_s
        };
        for sub in &sc.subs {
            sub.set_alpha_s(alpha_s);
        }
        true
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

    /// The uniforms the active phase-space map consumes as one mixture: `4n` for
    /// flat RAMBO, and `3n − 3` for the multichannel combiner (one
    /// channel-selection coordinate plus the `3n − 4` invariant/angle
    /// coordinates).
    ///
    /// This is the dimensionality of the single grid
    /// [`adapt_grid`](Self::adapt_grid) builds. The per-channel grids
    /// [`adapt_grids`](Self::adapt_grids) builds are over
    /// [`channel_grid_ndim`](Self::channel_grid_ndim) instead.
    pub fn vegas_ndim(&self) -> usize {
        self.sampler.ndim() + self.scale_draw_ndim()
    }

    /// The colour+helicity-summed `Σ_sub S_sub |M_sub|²` at the outgoing momenta
    /// `momenta`, in the partonic-CM frame, with the beams prepended and the cut
    /// filter applied — the matrix-element part of the integrand as a function of the
    /// phase-space point. A configuration failing a cut returns exactly `0.0`, so it
    /// drops out of both the cross section and the α-adaptation survey.
    ///
    /// Each subprocess enters weighted by its own identical-particle factor, so a
    /// summed matrix element whose terms have different outgoing multisets is right
    /// term by term. The survey sees the same weighting the integral does.
    fn matrix_element(
        &self,
        sc: &FixedBeamScratch<'a>,
        momenta: &[V],
        channel: usize,
        scale_u: &[f64],
    ) -> f64 {
        let ext = self.externals(momenta);
        if !self.passes_cuts(&ext) {
            return 0.0;
        }
        let scale_channel = self.evaluation_channel(sc, &ext, channel, scale_u);
        self.matrix_element_at(sc, &ext, momenta, scale_channel)
    }

    /// [`matrix_element`](Self::matrix_element) for a point whose externals
    /// already passed the cut filter, so it neither rebuilds `ext` nor re-checks
    /// it — the seam that lets a caller share the cut verdict with a
    /// configuration draw taken on the same point.
    fn matrix_element_at(
        &self,
        sc: &FixedBeamScratch<'a>,
        ext: &[V],
        momenta: &[V],
        channel: usize,
    ) -> f64 {
        if !self.apply_scale(sc, momenta, channel) {
            return 0.0;
        }

        let weights = self.pairing_weights(sc, ext);
        let mut m2 = 0.0;
        for (i, sub) in sc.subs.iter().enumerate() {
            let mut term = sub.symmetry_factor() * vetoed_m2(vetoed_of(&sc.vetoed, i), sub, ext);
            if let Some(w) = &weights {
                term *= w[i];
            }
            if sc.shares.active() {
                self.split_term(sc, i, sub, ext, term);
            }
            m2 += term;
        }
        m2
    }

    /// Record subprocess `i`'s term at `ext` in the thread's [`ShareSplit`].
    ///
    /// Under `sde_strategy = 2` the term is split by the subprocess's own
    /// channel-cut forests.
    fn split_term(
        &self,
        sc: &FixedBeamScratch<'a>,
        i: usize,
        sub: &BoundSubprocess<'a>,
        ext: &[V],
        term: f64,
    ) {
        let n = sub.evaluator().n_configs();
        let offset = self.share_offsets[i];
        match &self.config_weights {
            Some(sets) => sc.shares.split(offset, n, term, |w| {
                enhancement_weights(
                    None,
                    sub,
                    ext,
                    Some((&sets[i], self.sqrt_s * self.sqrt_s)),
                    w,
                )
            }),
            None => sc.shares.split(offset, n, term, |w| {
                enhancement_weights(vetoed_of(&sc.vetoed, i), sub, ext, None, w)
            }),
        }
        self.count_in_line(sc, i, term);
    }

    /// Count subprocess `i`'s `term`, already split over its configurations, as
    /// its process line's, where the integrand keeps lines
    /// ([`use_process_lines`](Self::use_process_lines)).
    fn count_in_line(&self, sc: &FixedBeamScratch<'a>, i: usize, term: f64) {
        if let Some(&line) = self.line_of.get(i) {
            sc.shares.add_to_line(line, term);
        }
    }

    /// The integrand value at a VEGAS point `u ∈ [0,1]^ndim`, in natural units
    /// (GeV⁻²); its VEGAS integral is the partonic cross section. Points whose
    /// momenta fail a cut contribute exactly zero and return before the
    /// configuration draw runs, so a rejected point never pays for it — nor for
    /// the mixture density, which only a point that keeps its weight needs.
    pub fn value(&self, u: &[f64]) -> f64 {
        let map_ndim = self.sampler.ndim();
        assert_eq!(
            u.len(),
            map_ndim + self.scale_draw_ndim(),
            "a mixture point is {map_ndim} map coordinates and {} scale-draw uniforms",
            self.scale_draw_ndim()
        );
        let (map_u, scale_u) = u.split_at(map_ndim);
        let (channel, point) = self.sampler.draw_from(map_u);
        let ext = self.externals(&point.momenta);
        let sc = self.scratch();
        if !self.passes_cuts(&ext) {
            sc.census.rejected();
            return 0.0;
        }
        let scale_channel = self.evaluation_channel(sc, &ext, channel, scale_u);
        let m2 = self.matrix_element_at(sc, &ext, &point.momenta, scale_channel);
        let value = if m2 == 0.0 {
            0.0
        } else {
            let weight = self.sampler.mixture_weight(&point.momenta, point.weight);
            self.prefactor() * weight * m2
        };
        sc.census.passed(value);
        self.inject_fault();
        value
    }

    /// The constants in front of `weight · Σ_sub S_sub |M_sub|²`: the Møller flux
    /// `1/(2 λ^{1/2}(ŝ, m_a², m_b²))`, the initial-state spin×colour average, and the
    /// `(2π)^{4−3n}` measure factor.
    /// The identical-particle factors are not among them — they are per subprocess,
    /// applied inside the sum.
    fn prefactor(&self) -> f64 {
        self.inverse_flux * self.spin_color_avg * self.lips_2pi
    }

    /// Replace flat RAMBO with a resonance-aware [`MultiChannel`] built from
    /// `diagrams` (one [`DiagramChannel`] per MadGraph configuration, written from
    /// its representative diagram by [`channel_diagrams`], its propagator poles
    /// read from `model`), then α-adapt the channel mixture to *this* integrand and
    /// install the adapted combiner as the sampler.
    ///
    /// The α-adaptation surveys the combiner under the process's own `Σ|M|²` (the
    /// [`matrix_element`](Self::matrix_element) shape, cut included), so weight
    /// flows to the channels that carry the integrand's variance. Constant
    /// prefactors (flux, spin/colour average, the `2π` measure) are omitted from
    /// the survey integrand: they scale every channel's variance share equally and
    /// so leave the Kleiss–Pittau reallocation unchanged, while keeping the survey
    /// cheaper. The combiner shares RAMBO's `R_n` weight normalisation, so the
    /// master formula and every prefactor are untouched — only the sampling density
    /// changes, and the estimator stays unbiased for the same `σ̂`.
    ///
    /// The peripheral channels are regulated at [`Cuts::spacelike_floor`], the scale
    /// this integrand's own cuts imply — the same input
    /// [`ProtonIntegrand`](crate::proton::ProtonIntegrand) passes, read off the cuts
    /// rather than taken from the caller so a run cannot regulate at a scale its
    /// cuts do not have. Without one, every peripheral spine is still built, its
    /// transfer unbounded and its pole floored at the default scale.
    ///
    /// The surveyed weights are then raised to the α floor
    /// ([`set_alpha_floor`](Self::set_alpha_floor), [`DEFAULT_ALPHA_FLOOR`] unless
    /// set) where any lies below it, and the floored set is installed as the
    /// path's last entry.
    ///
    /// Returns the α refinement path, or `None` if `diagrams` is empty (the flat
    /// sampler is then left in place).
    pub fn use_multichannel(
        &mut self,
        diagrams: &[Diagram],
        model: &EvaluatedModel,
        n_survey: usize,
        n_iter: usize,
        seed: u64,
    ) -> Option<AlphaAdaptation<f64>> {
        let built = self.build_channels(diagrams, model);
        if built.is_empty() {
            return None;
        }
        self.assert_channels_match_the_scale_source(built.len());
        let samplers: Vec<ChannelSampler> = built.iter().map(ChannelSampler::of).collect();
        let map_keys: Vec<String> = built.iter().map(DiagramChannel::map_key).collect();
        report_channel_maps(&samplers);
        let channels: Vec<Box<dyn Channel<f64>>> = built
            .into_iter()
            .map(|c| Box::new(c) as Box<dyn Channel<f64>>)
            .collect();
        let mut combiner = MultiChannel::uniform(channels);
        // The survey has to see the integrand the integration will, so it draws
        // the scale configuration too — off a stream of its own, leaving the
        // survey's own point sequence untouched.
        let scale_draw = RefCell::new(SubStream::from_stream(seed, SCALE_DRAW_STREAM_BASE));
        let scale_ndim = self.scale_draw_ndim();
        let report = combiner.adapt_alphas(
            |momenta, channel| {
                let scale_u: Vec<f64> = (0..scale_ndim)
                    .map(|_| scale_draw.borrow_mut().next_uniform::<f64>())
                    .collect();
                // Past a fault the run is refused, whatever the survey finds: a
                // survey of zeros ends at its next iteration.
                if self.fault().is_some() {
                    return 0.0;
                }
                let m2 = self.matrix_element(self.scratch(), momenta, channel, &scale_u);
                if m2 != 0.0 {
                    self.inject_fault();
                }
                m2
            },
            seed,
            MULTICHANNEL_ADAPT_STREAM,
            n_survey,
            n_iter,
            0.5,
        );
        let mut report = report;
        if let Some(floored) = self
            .alpha_floor
            .and_then(|floor| floored_alphas(combiner.alphas(), floor))
        {
            combiner.set_alphas(floored.clone());
            *report
                .trajectory
                .last_mut()
                .expect("a survey reports its starting weights") = floored;
        }
        self.sampler = Sampler::Multi(combiner);
        self.channel_samplers = samplers;
        self.channel_map_keys = map_keys;
        self.vegas.alpha = VEGAS_ALPHA_MAPPED;
        self.install_lane_combiner(diagrams, model);
        Some(report)
    }

    /// Install the same per-configuration [`MultiChannel`] with selection weights taken
    /// from a completed integration instead of re-surveyed.
    ///
    /// A sampling phase that replays trained grids has to reproduce the *exact*
    /// integrand those grids were trained on, and `αⱼ` enters a channel's weight —
    /// so re-running the α-adaptation would reproduce it only by accident, and
    /// would silently stop doing so the moment the survey budget changed. Reading
    /// the converged weights back is exact by construction and costs no survey.
    ///
    /// `Err` carries the channel count actually built when it disagrees with
    /// `alphas` — which is what a proc card describing a different process looks
    /// like from here. `None` if `diagrams` is empty, leaving the flat sampler in
    /// place.
    ///
    /// # Panics
    ///
    /// If `alphas` are not a normalised set of positive selection weights.
    pub fn use_multichannel_with_alphas(
        &mut self,
        diagrams: &[Diagram],
        model: &EvaluatedModel,
        alphas: &[f64],
    ) -> Option<Result<(), usize>> {
        let built = self.build_channels(diagrams, model);
        if built.is_empty() {
            return None;
        }
        self.assert_channels_match_the_scale_source(built.len());
        let samplers: Vec<ChannelSampler> = built.iter().map(ChannelSampler::of).collect();
        let map_keys: Vec<String> = built.iter().map(DiagramChannel::map_key).collect();
        let channels: Vec<Box<dyn Channel<f64>>> = built
            .into_iter()
            .map(|c| Box::new(c) as Box<dyn Channel<f64>>)
            .collect();
        if channels.len() != alphas.len() {
            return Some(Err(channels.len()));
        }
        report_channel_maps(&samplers);
        let mut combiner = MultiChannel::uniform(channels);
        combiner.set_alphas(alphas.to_vec());
        self.sampler = Sampler::Multi(combiner);
        self.channel_samplers = samplers;
        self.channel_map_keys = map_keys;
        self.vegas.alpha = VEGAS_ALPHA_MAPPED;
        self.install_lane_combiner(diagrams, model);
        Some(Ok(()))
    }

    /// A sampling channel names an integration channel by its diagram index, so
    /// the two sides have to be built from one diagram slice. A caller that
    /// installed a clustering prescription from different diagrams than it
    /// sampled would silently cluster every point in the wrong channel; the
    /// count is what says so.
    fn assert_channels_match_the_scale_source(&self, built: usize) {
        let Some(sets) = self.scales.as_ref().and_then(EventScaleSource::channels) else {
            return;
        };
        assert_eq!(
            sets.len(),
            1,
            "a fixed-beam run draws every channel from one subprocess"
        );
        assert_eq!(
            built,
            sets[0].len(),
            "the multichannel map and the cluster scale were built from different diagrams, \
             so a sampled channel would name the wrong integration channel"
        );
    }

    /// The channels the integral is split across: one per MadGraph configuration
    /// once a multichannel combiner is installed, and `1` under the flat map.
    pub fn channel_count(&self) -> usize {
        match &self.sampler {
            Sampler::Flat(_) => 1,
            Sampler::Multi(c) => c.channels().len(),
        }
    }

    /// What the rule-based composition chose for each channel, in channel order.
    /// Empty under flat RAMBO, whose single channel is not composed from a
    /// diagram's propagator structure.
    pub fn channel_samplers(&self) -> &[ChannelSampler] {
        &self.channel_samplers
    }

    /// Each channel's [`DiagramChannel::map_key`], in channel order. Empty under
    /// flat RAMBO.
    pub fn channel_map_keys(&self) -> &[String] {
        &self.channel_map_keys
    }

    /// Whether the integrand is a constant over the unit hypercube, decided from
    /// the structure of the process.
    ///
    /// The conditions, each necessary for the argument and together sufficient:
    ///
    /// * a decay at rest into two bodies, so the final state's only kinematic
    ///   freedom is the direction of one daughter, and the two-body phase-space
    ///   weight is the same at every direction;
    /// * every external leg unpolarized, so `Σ|M|²` is summed over all helicities
    ///   including the decaying particle's, and rotation invariance of the rest
    ///   frame makes it direction-independent;
    /// * a single sampling channel, so the integrand is that channel's term and
    ///   not a ratio of channel densities;
    /// * cuts that admit every point (`Cuts::admits_every_point`);
    /// * no configuration draw, so the coupling scale a point is evaluated at is a
    ///   function of its rotation-invariant kinematics alone.
    ///
    /// A two-body decay at rest has no other variable, so none of the integrand's
    /// factors (flux, averages, symmetry factor, phase-space weight, `|M|²`,
    /// coupling scale) can depend on the point. The condition is not detected from
    /// sampled values, so it cannot fire on an integrand that merely looked flat.
    ///
    /// A decay of the Standard Model satisfies the single-channel and
    /// no-configuration-draw conditions whenever it satisfies the others (one
    /// diagram, and no channel forest to draw a configuration from), so they guard
    /// a model with a second diagram for a `1 → 2` vertex, or a scale source
    /// installed from outside; the unit tests reach them by installing those on the
    /// integrand directly.
    pub fn has_constant_integrand(&self) -> bool {
        matches!(self.initial, InitialState::Decay(_))
            && self.final_masses.len() == 2
            && self.unpolarized
            && self.channel_count() == 1
            && self.cuts.admits_every_point()
            && self.scale_draw_ndim() == 0
    }

    /// The converged channel selection weights, or `[1.0]` under the flat map.
    pub fn channel_alphas(&self) -> Vec<f64> {
        match &self.sampler {
            Sampler::Flat(_) => vec![1.0],
            Sampler::Multi(c) => c.alphas().to_vec(),
        }
    }

    /// The uniforms one channel's grid is built over: `channel_ndim` for the
    /// combiner (no channel-selection coordinate — the channel is frozen), and the
    /// full map dimension under flat RAMBO.
    pub fn channel_grid_ndim(&self) -> usize {
        match &self.sampler {
            Sampler::Flat(c) => c.ndim(),
            Sampler::Multi(c) => c.channel_ndim(),
        }
    }

    /// The roles of channel `channel`'s grid coordinates.
    pub fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        match &self.sampler {
            Sampler::Flat(c) => c.coordinate_roles(),
            Sampler::Multi(c) => c.channel_roles(channel),
        }
    }

    /// The uniforms a point carries beyond its channel's grid coordinates: one for
    /// the scale prescription's configuration draw where that draw is live, and
    /// none otherwise.
    ///
    /// It is not a grid coordinate. The grids stay over
    /// [`channel_grid_ndim`](Self::channel_grid_ndim) exactly, so installing the
    /// draw leaves every trained grid, every channel weight and every point
    /// sequence what it was.
    pub fn scale_draw_ndim(&self) -> usize {
        self.scales
            .as_ref()
            .map_or(0, |s| usize::from(s.draws_configuration()))
    }

    /// The full length of the coordinate slice a point is evaluated at:
    /// its channel's grid coordinates followed by
    /// [`scale_draw_ndim`](Self::scale_draw_ndim) trailing uniforms.
    pub fn point_ndim(&self) -> usize {
        self.channel_grid_ndim() + self.scale_draw_ndim()
    }

    /// The `j`-th term of the channel-split estimator at `u ∈ [0,1]^point_ndim`,
    /// in natural units (GeV⁻²): the point is drawn from channel `j` alone and
    /// weighted by `αⱼ/g`, so the sum over channels of these terms' integrals is
    /// the same cross section [`value`](Self::value) integrates from the mixture.
    ///
    /// Under the flat map there is one channel and this is [`value`](Self::value).
    ///
    /// # Panics
    ///
    /// If `channel` is not a channel index ([`channel_count`](Self::channel_count)),
    /// or if `u` is not [`point_ndim`](Self::point_ndim) long. The length is
    /// asserted rather than tolerated: a driver that handed over only the grid's
    /// coordinates would silently drop the scale draw and evaluate every point in
    /// the sampler's own channel, which is a difference no cross section announces.
    pub fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let (grid_u, scale_u) = self.split_point(u);
        let point = self.sampler.draw_in_channel(channel, grid_u);
        let ext = self.externals(&point.momenta);
        let sc = self.scratch();
        if !self.passes_cuts(&ext) {
            sc.census.rejected();
            return 0.0;
        }
        let scale_channel = self.evaluation_channel(sc, &ext, channel, scale_u);
        let m2 = self.matrix_element_at(sc, &ext, &point.momenta, scale_channel);
        let value = if m2 == 0.0 {
            0.0
        } else {
            let weight = self
                .sampler
                .channel_weight(channel, &point.momenta, point.weight);
            self.prefactor() * weight * m2
        };
        sc.census.passed(value);
        self.inject_fault();
        value
    }

    /// Which of the process's channels names the integration configuration this
    /// point's scale is clustered in.
    ///
    /// Without the draw it is the sampling channel the point came from. With it,
    /// the configuration is drawn `∝ AMP2_c(p)` — MadEvent's single-diagram
    /// enhancement weight under the card condition
    /// [`EventScaleSource::draws_configuration`] tests. The evaluator's
    /// configurations and the sampling channels are the same partition of the
    /// diagrams in the same order, so the drawn index needs no translation.
    ///
    /// `AMP2` is formed at the coupling the amplitudes were bound at rather than
    /// at the one the previous point left, which is what makes the drawn
    /// configuration a function of the momenta alone: the scale is not known until
    /// after the draw, so evaluating "at the event's coupling" would be circular.
    /// The configuration a point's *evaluation* names, which is the sampling
    /// channel wherever no coupling moves with the scale.
    ///
    /// The draw costs an `AMP2` evaluation per point and the configuration it
    /// returns is read by nothing but the coupling, so a matrix element with no
    /// `αs` in it skips it. The record takes
    /// [`scale_channel`](Self::scale_channel) directly and so still draws.
    fn evaluation_channel(
        &self,
        sc: &FixedBeamScratch<'a>,
        ext: &[V],
        channel: usize,
        scale_u: &[f64],
    ) -> usize {
        if !self.alpha_s_dependent {
            return channel;
        }
        self.scale_channel(sc, ext, channel, scale_u)
    }

    fn scale_channel(
        &self,
        sc: &FixedBeamScratch<'a>,
        ext: &[V],
        channel: usize,
        scale_u: &[f64],
    ) -> usize {
        let [v] = scale_u else { return channel };
        let sub = &sc.subs[0];
        let mut amp2 = sc.amp2_buf.borrow_mut();
        self.configuration_weights(sub, ext, &mut amp2);
        // A configuration whose marked line is on its window rejected this point
        // in MadEvent, so its scale is never clustered there. Where every one of
        // them did, the subprocess carries no weight here and any channel serves.
        if self.config_weights.is_none()
            && mask_zeroed(vetoed_of(&sc.vetoed, 0), ext, &mut amp2)
            && amp2.iter().all(|&w| w == 0.0)
        {
            return channel;
        }
        match select_index(&amp2, *v) {
            Some(c) => c,
            // Every diagram amplitude vanished here, so the coherent sum does too
            // and this point carries no weight whichever channel names its scale.
            None => {
                self.scale_draw_fallbacks.fetch_add(1, Ordering::Relaxed);
                channel
            }
        }
    }

    /// MadEvent's per-configuration enhancement weight at one point, filled into
    /// `out` (one entry per configuration).
    ///
    /// It is `AMP2_c` under the run card's default `SDE_strategy`, and
    /// `get_channel_cut`'s product of inverse propagator denominators — carrying no
    /// amplitude at all — where the card replaces it. `AMP2` is formed at the
    /// coupling the amplitudes were bound at rather than at the one the previous
    /// point left, which is what makes the drawn configuration a function of the
    /// momenta alone.
    fn configuration_weights(&self, sub: &BoundSubprocess<'a>, ext: &[V], out: &mut [f64]) {
        match &self.config_weights {
            None => {
                if let Some(alpha_s) = self.amp2_alpha_s {
                    sub.set_alpha_s(alpha_s);
                }
                sub.eval_amp2(ext, out);
            }
            Some(sets) => {
                let momenta: Vec<[f64; 4]> = ext.iter().map(components).collect();
                sets[0].channel_cuts(&momenta, self.sqrt_s * self.sqrt_s, out);
            }
        }
    }

    /// Points on which the configuration draw found no probability and kept the
    /// sampling channel. Expected to be zero on a run that produces anything.
    pub fn scale_draw_fallbacks(&self) -> u64 {
        self.scale_draw_fallbacks.load(Ordering::Relaxed)
    }

    /// [`value_in_channel`](Self::value_in_channel) with the outgoing momenta kept:
    /// `momenta` is overwritten with the point the value was taken at, in
    /// outgoing-leg order and in the partonic-CM frame.
    ///
    /// An accept/reject pass needs the momenta only for the points it keeps, so the
    /// trial loop runs on `value_in_channel` and reconstructs an accepted point
    /// through this — the same map at the same `u`, hence the same weight.
    pub fn event_in_channel(&self, channel: usize, u: &[f64], momenta: &mut Vec<V>) -> f64 {
        let (grid_u, scale_u) = self.split_point(u);
        let point = self.sampler.draw_in_channel(channel, grid_u);
        momenta.clear();
        momenta.extend_from_slice(&point.momenta);
        let ext = self.externals(momenta);
        if !self.passes_cuts(&ext) {
            return 0.0;
        }
        let sc = self.scratch();
        let scale_channel = self.scale_channel(sc, &ext, channel, scale_u);
        let m2 = self.matrix_element_at(sc, &ext, momenta, scale_channel);
        if m2 == 0.0 {
            return 0.0;
        }
        let weight = self
            .sampler
            .channel_weight(channel, &point.momenta, point.weight);
        self.prefactor() * weight * m2
    }

    /// The scales a point drawn at `u` in `channel` was evaluated at — the scales
    /// an event record must report, since they are the ones its own weight was
    /// computed with.
    ///
    /// Takes the whole coordinate slice rather than the channel alone because
    /// with the configuration draw live the scale is a function of the trailing
    /// uniform too. A caller replaying an accepted point hands over that point's
    /// own `u`, which is what makes the recorded scale the one the accept/reject
    /// weight was taken at.
    pub fn event_scales_at(
        &self,
        momenta: &[V],
        channel: usize,
        u: &[f64],
    ) -> Option<Result<EventScales, ScaleError>> {
        let (_, scale_u) = self.split_point(u);
        let ext = self.externals(momenta);
        self.event_scales(
            momenta,
            self.scale_channel(self.scratch(), &ext, channel, scale_u),
        )
    }

    /// The `SCALUP` and `AQCDUP` a record assembled from the point drawn at `u`
    /// in `channel` reports.
    ///
    /// The scales come from the run card's own prescription, so the record says
    /// what that card asked for rather than what some second prescription
    /// compiled off it would give. A card asking for a per-event scale gets one
    /// here whether or not the matrix element moves with `αs` — MadGraph's
    /// `setclscales` runs on the same condition, and a record that reported the
    /// card's constant instead would differ from the reference on a field the
    /// card decides. Where the amplitude carries no `αs` the value is still the
    /// coupling that scale implies; nothing in the cross section read it.
    ///
    /// The fallback arm is a caller that installed no prescription at all, which
    /// leaves the run card's own factorisation scale and no strong coupling.
    ///
    /// `Err` on a point the prescription rejects — it has no scale to report, and
    /// inventing one would put a number in the record that no weight was taken
    /// at.
    pub fn record_scales(
        &self,
        momenta: &[V],
        channel: usize,
        u: &[f64],
        card: &RunCard,
    ) -> Result<(f64, f64), ScaleError> {
        match self.event_scales_at(momenta, channel, u) {
            Some(Ok(scales)) => {
                let alpha_s = self
                    .alpha_s_source()
                    .map(|source| source.eval(scales.mu_r))
                    .unwrap_or(0.0);
                Ok((scalup(&scales), alpha_s))
            }
            Some(Err(refusal)) => Err(refusal),
            None => Ok((card.dsqrt_q2fact1.max(card.dsqrt_q2fact2), 0.0)),
        }
    }

    /// Split a point's coordinates into the ones its channel's map consumes and
    /// the trailing ones the scale prescription does.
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

    /// The incoming momenta every evaluation in this integrand is made in, and the
    /// ones an event record carries: two beams in the partonic centre of mass, on
    /// their own mass shells along ±z, or the decaying particle at rest.
    pub fn incoming(&self) -> &[V] {
        &self.incoming
    }

    /// What the integral measures, and so the unit it is reported in.
    pub fn observable(&self) -> Observable {
        self.initial.observable()
    }

    /// Whether an external configuration passes the compiled cuts.
    ///
    /// The cuts read the **laboratory** frame, which differs from the partonic
    /// centre of mass the momenta are built in by a boost along `z` whenever the
    /// beams do not carry equal energy and mass. Rapidity is not invariant under
    /// it — MadGraph shifts every rapidity by the same boost's rapidity before a
    /// cut compares it (`genps.f`'s `cm_rap`, applied in `kin_functions.f`'s
    /// `rap`) — so the configuration is carried into that frame first. Where the
    /// two frames coincide the boost is the identity and is skipped.
    fn passes_cuts<F: Real>(&self, ext: &[LorentzVector<F>]) -> F::Mask {
        if self.lab_beta == 0.0 {
            return self.cuts.pass(ext);
        }
        let beta = F::splat(self.lab_beta);
        let lab: Vec<LorentzVector<F>> = ext.iter().map(|p| boost_z(*p, beta)).collect();
        self.cuts.pass(&lab)
    }

    /// [`Cuts::pass_pairings`] in the frame [`passes_cuts`](Self::passes_cuts)
    /// reads.
    fn passed_pairings(&self, ext: &[V]) -> u64 {
        if self.lab_beta == 0.0 {
            return self.cuts.pass_pairings(ext);
        }
        let lab: Vec<V> = ext.iter().map(|p| boost_z(*p, self.lab_beta)).collect();
        self.cuts.pass_pairings(&lab)
    }

    /// Per subprocess, its pairing weight at `ext` ([`crate::pairing`]), each
    /// bound at its subprocess's current coupling; `None` where the filter is not
    /// pairing-weighted.
    ///
    /// # Panics
    ///
    /// If the filter is pairing-weighted and no pairing amplitudes were
    /// installed ([`use_pairing_weights`](Self::use_pairing_weights)): the
    /// integrand would otherwise integrate the union of the pairings' filters
    /// unweighted, an IR-divergent observable.
    fn pairing_weights(&self, sc: &FixedBeamScratch<'a>, ext: &[V]) -> Option<Vec<f64>> {
        if !self.cuts.is_pairing_weighted() {
            return None;
        }
        assert!(
            !sc.pairings.is_empty(),
            "a pairing-weighted cut filter needs its pairing amplitudes installed"
        );
        let passed = self.passed_pairings(ext);
        Some(
            sc.pairings
                .iter()
                .zip(&sc.subs)
                .map(|(p, sub)| match p {
                    Some(p) => p.weights([passed], sub, ext)[0],
                    None => 1.0,
                })
                .collect(),
        )
    }

    /// The external momenta an amplitude is evaluated at: the beams, then the
    /// outgoing legs.
    fn externals<F: Real>(&self, momenta: &[LorentzVector<F>]) -> Vec<LorentzVector<F>> {
        let cast = |x: f64| F::from(x).expect("a beam component fits the scalar field");
        let mut ext = Vec::with_capacity(self.incoming.len() + momenta.len());
        ext.extend(
            self.incoming
                .iter()
                .map(|p| LorentzVector::new(cast(p.e()), cast(p.px()), cast(p.py()), cast(p.pz()))),
        );
        ext.extend_from_slice(momenta);
        ext
    }

    /// Fill in an accepted event's discrete labels: which subprocess produced it,
    /// which helicity combination, and which colour flow.
    ///
    /// `momenta` are the outgoing momenta of the point drawn at `point` in `channel`
    /// and `u` four independent uniforms. Every weight is read at the coupling that
    /// point was evaluated at, whose scale `point`'s trailing uniform names the
    /// configuration of ([`scale_draw_ndim`](Self::scale_draw_ndim)): the one
    /// [`record_scales`](Self::record_scales) reports.
    ///
    /// The subprocess is drawn `∝ |M_s|²` (the incoherent sum this integrand forms),
    /// then within it the helicity `∝ |M_c|²` (MadGraph's
    /// `SELECT_HEL`), and finally the colour flow through
    /// [`AmplitudeEvaluator::select_config_and_flow`] — the integration configuration
    /// from `u[2]` and the flow `∝ JAMP2(i)` within that configuration's admitted
    /// set from `u[3]` (`SELECT_COLOR`).
    ///
    /// MadEvent hands `SELECT_COLOR` the `ICONFIG` its point was generated in, so
    /// the written flow's marginal is the multichannel weight share — which at a
    /// fixed point is the enhancement weight share, `AMP2_c` under the card's
    /// default and `get_channel_cut`'s propagator-denominator product where
    /// `SDE_strategy` replaces it. Drawing that share here reproduces the same
    /// conditional distribution from a sampler whose own channel weights are
    /// adapted rather than single-diagram-enhanced.
    ///
    /// All of them are *selections*, not sampling channels: the cross section sums
    /// over subprocesses, helicities, configurations and flows, and this reads
    /// accumulators that decomposition already contains. It enters no integrand and
    /// moves no cross section — a caller may skip it entirely and integrate the same
    /// number.
    ///
    /// `None` when the point carries no weight at all (outside the cuts, or a
    /// vanishing matrix element), where no label is defined.
    pub fn select_event(
        &self,
        momenta: &[V],
        channel: usize,
        point: &[f64],
        u: [f64; SELECT_EVENT_DRAWS],
    ) -> Option<EventSelection> {
        let (_, scale_u) = self.split_point(point);
        let ext = self.externals(momenta);
        let sc = self.scratch();
        let scale_channel = self.evaluation_channel(sc, &ext, channel, scale_u);
        if !self.apply_scale(sc, momenta, scale_channel) {
            return None;
        }

        let m2: Vec<f64> = sc
            .subs
            .iter()
            .enumerate()
            .map(|(i, s)| vetoed_m2(vetoed_of(&sc.vetoed, i), s, &ext))
            .collect();
        // Under the pairing-weighted exemption each subprocess carries its
        // weighted share of the point; the record keeps its whole `|M|²`.
        let weights = self.pairing_weights(sc, &ext);
        let subprocess = match &weights {
            Some(w) => {
                let shares: Vec<f64> = m2.iter().zip(w).map(|(m, w)| m * w).collect();
                select_index(&shares, u[0])?
            }
            None => select_index(&m2, u[0])?,
        };
        let pairing_weight = weights.map_or(1.0, |w| w[subprocess]);
        let sub = &sc.subs[subprocess];
        let eval = sub.evaluator();

        let mut hel_m2 = vec![0.0; eval.helicities().len()];
        let mut amp2 = vec![0.0; eval.n_configs()];
        let mut jamp2 = vec![0.0; eval.n_flows()];
        sub.eval_diagonals(&ext, &mut hel_m2, &mut amp2, &mut jamp2);
        match &self.config_weights {
            Some(sets) => {
                let momenta: Vec<[f64; 4]> = ext.iter().map(components).collect();
                sets[subprocess].channel_cuts(&momenta, self.sqrt_s * self.sqrt_s, &mut amp2);
            }
            None => {
                mask_zeroed(vetoed_of(&sc.vetoed, subprocess), &ext, &mut amp2);
            }
        }
        if let Some(table) = self.resonances.get(subprocess) {
            let outgoing: Vec<[f64; 4]> = momenta.iter().map(components).collect();
            table.mask_unadmitted(&mut amp2, &outgoing);
        }
        let (helicity, helicity_m2) =
            match zeroed_diagonals(vetoed_of(&sc.vetoed, subprocess), sub, &ext, &mut jamp2) {
                Some((part, part_hel_m2)) => part.select_helicity(&part_hel_m2, u[1])?,
                None => eval.select_helicity(&hel_m2, u[1])?,
            };
        let helicity = helicity.to_vec();
        // Matching is refused at fixed beams, so the configuration is always drawn.
        let color = eval.select_config_and_flow(&amp2, &jamp2, [u[2], u[3]], None)?;

        Some(EventSelection {
            subprocess,
            helicity,
            helicity_m2,
            flow: color.flow,
            config: color.config,
            leading: color.leading,
            m2: m2[subprocess],
            pairings: self
                .cuts
                .is_pairing_weighted()
                .then(|| self.passed_pairings(&ext)),
            pairing_weight,
        })
    }

    /// The final-state pole masses in outgoing-leg order.
    pub fn final_masses(&self) -> &[f64] {
        &self.final_masses
    }

    /// Integrate with VEGAS, returning `(σ, Δσ)` in picobarns — or, on a decay,
    /// `(Γ, ΔΓ)` in GeV ([`Observable::per_natural_unit`]).
    #[cfg(test)]
    pub(crate) fn integrate(&self, neval: usize, niter: usize, seed: u64) -> (f64, f64) {
        let result = self.adapt_grids(neval, niter, seed).1;
        let unit = self.observable().per_natural_unit();
        (result.integral * unit, result.std_dev * unit)
    }

    /// Run VEGAS adaptation over the mixture map as a single integral, returning
    /// the one trained grid alongside the result.
    ///
    /// The combiner's channel selection then occupies a coordinate of that grid.
    /// [`adapt_grids`](Self::adapt_grids) is what the cross section is taken
    /// from; this is the undivided comparison point.
    pub fn adapt_grid(&self, neval: usize, niter: usize, seed: u64) -> (VegasGrid, VegasResult) {
        let mut grid = VegasGrid::new(self.vegas_ndim(), self.vegas.nbins, self.vegas.alpha);
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let result = grid.adapt(|u| self.value(u), neval, niter, &mut rng);
        (grid, result)
    }

    /// Run one VEGAS adaptation **per channel**, returning each channel's trained
    /// grid and term alongside their sum — the primitive the `integrate` CLI
    /// command serializes into its artifact.
    ///
    /// Channel `j` is integrated over its own `channel_ndim` coordinates with the
    /// channel frozen ([`value_in_channel`](Self::value_in_channel)), on a sample
    /// budget of `αⱼ · neval` per iteration and its own RNG substream. The terms sum
    /// to the same cross section the mixture integrates, but each grid now refines a
    /// density *conditional* on its channel — the correlation a single separable
    /// grid over the mixture cannot represent, since the useful shape of the
    /// remaining coordinates depends on which channel was selected.
    ///
    /// Under the flat map this is a single full-budget pass, identical to
    /// [`adapt_grid`](Self::adapt_grid).
    pub fn adapt_grids(
        &self,
        neval: usize,
        niter: usize,
        seed: u64,
    ) -> (Vec<ChannelIntegration>, VegasResult) {
        self.adapt_grids_with(neval, niter, seed, self.vegas.alpha)
    }

    /// [`adapt_grids`](Self::adapt_grids) with the VEGAS grid-damping exponent
    /// supplied instead of taken from the active sampler — the seam a study of the
    /// refinement's own stability drives.
    pub fn adapt_grids_with(
        &self,
        neval: usize,
        niter: usize,
        seed: u64,
        vegas_alpha: f64,
    ) -> (Vec<ChannelIntegration>, VegasResult) {
        let (per_channel, total, _) = integrate_channels(
            self,
            &self.channel_alphas(),
            &VegasConfig {
                alpha: vegas_alpha,
                ..self.vegas.clone()
            },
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
}

/// The seam an accept/reject pass drives this integrand through: the channels its
/// integral is split across, and one term's value at a point of that channel's own
/// grid.
impl ChannelIntegrand for FixedBeamIntegrand<'_> {
    fn channel_count(&self) -> usize {
        FixedBeamIntegrand::channel_count(self)
    }

    fn channel_grid_ndim(&self, _channel: usize) -> usize {
        FixedBeamIntegrand::channel_grid_ndim(self)
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        FixedBeamIntegrand::coordinate_roles(self, channel)
    }

    fn scale_draw_ndim(&self) -> usize {
        FixedBeamIntegrand::scale_draw_ndim(self)
    }

    fn is_constant(&self) -> bool {
        self.has_constant_integrand()
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        FixedBeamIntegrand::value_in_channel(self, channel, u)
    }

    fn share_count(&self) -> usize {
        FixedBeamIntegrand::share_count(self)
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        FixedBeamIntegrand::value_in_channel_shared(self, channel, u, shares)
    }

    fn min_refine_accepted(&self) -> usize {
        self.min_refine_accepted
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
        let point = u.len() / out.len();
        self.value_lanes(channel, u, (point, 0), live, None, out);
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
        let (point, share) = (u.len() / out.len(), shares.len() / out.len());
        self.value_lanes(channel, u, (point, share), live, Some(shares), out);
    }

    fn lane_width(&self) -> LaneWidth {
        self.lane_width
    }
}

mod lanes;

#[cfg(test)]
mod tail_probe;

#[cfg(test)]
mod event_coupling_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Only points below the factorisation floor are evidence for its refusal,
    /// and a quarter of the draws is the least it refuses on. The probe used to
    /// refuse whenever every cut-passing point was vetoed for any reason, so a
    /// card whose one cut-passing probe point fell below `xqcut` was refused
    /// with the floor's message, though no point had a scale below the floor.
    #[test]
    fn the_scale_probe_refuses_only_on_floor_evidence() {
        let tally = |vetoes: &[(ScaleVeto, usize)]| {
            let mut t = ScaleProbeTally::default();
            for &(veto, n) in vetoes {
                (0..n).for_each(|_| t.record(veto));
            }
            t.verdict()
        };
        assert!(tally(&[]).is_ok());
        assert!(tally(&[(ScaleVeto::JetCut, 1)]).is_ok());
        assert!(tally(&[(ScaleVeto::JetCut, SCALE_PROBE_DRAWS)]).is_ok());
        assert!(tally(&[(ScaleVeto::Degenerate, SCALE_PROBE_DRAWS)]).is_ok());
        let few = SCALE_PROBE_MIN_FLOOR - 1;
        assert!(tally(&[
            (ScaleVeto::FactorisationFloor, few),
            (ScaleVeto::JetCut, 40)
        ])
        .is_ok());
        let refused = tally(&[
            (ScaleVeto::FactorisationFloor, SCALE_PROBE_MIN_FLOOR),
            (ScaleVeto::JetCut, 3),
        ])
        .unwrap_err();
        assert!(
            matches!(
                refused,
                HadronicError::FactorisationScaleBelowFloor { below_floor, .. }
                    if below_floor == SCALE_PROBE_MIN_FLOOR
            ),
            "{refused}"
        );
        eprintln!("{refused}");
    }
    use crate::budget::sequential_channel_reference;
    use crate::diagrams::diagram::{LegIdx, Ray};
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::runcard::RunCard;
    use crate::ufo::sm::{sm_model, SMRestrict};

    fn model() -> std::sync::Arc<UFOModel> {
        sm_model(SMRestrict::Default)
    }

    /// Partonic-CM external momenta `[q, q̄, e⁺, e⁻]` of a back-to-back dilepton
    /// configuration, beams along ±z. `cos_theta` is the CM polar angle of `e⁺`
    /// and the azimuth is fixed, which the total cross section is symmetric in.
    fn dilepton_cm(sqrt_shat: f64, cos_theta: f64) -> Vec<V> {
        let half = sqrt_shat / 2.0;
        let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
        vec![
            V::new(half, 0.0, 0.0, half),
            V::new(half, 0.0, 0.0, -half),
            V::new(half, half * sin_theta, 0.0, half * cos_theta),
            V::new(half, -half * sin_theta, 0.0, -half * cos_theta),
        ]
    }

    #[test]
    fn class_matrix_element_is_flavor_independent_within_class() {
        // The "one σ̂ per class" premise: c c̄ must give the same |M|² as u ū at
        // identical partonic-CM kinematics (massless quarks, same couplings). A
        // convention/coupling regression that made them differ would fail here.
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let build = |proc: &str| {
            let card = parse_proc_card(&format!("generate {proc}"), &opts).unwrap();
            let sets = generate_from_proc_card(&card, &m).unwrap();
            let set = sets.into_iter().find(|s| !s.diagrams.is_empty()).unwrap();
            compile_class(&set, &m, &evaluated).unwrap()
        };
        let uu = build("u u~ > e+ e-");
        let cc = build("c c~ > e+ e-");
        let b_uu = BoundAmplitude::<f64>::bind(&uu, &evaluated);
        let b_cc = BoundAmplitude::<f64>::bind(&cc, &evaluated);
        let mut s_uu = b_uu.scratch_space();
        let mut s_cc = b_cc.scratch_space();

        let sqrt_shat = 200.0;
        for &cos in &[-0.7, -0.2, 0.3, 0.85] {
            let cm = dilepton_cm(sqrt_shat, cos);
            let a = b_uu.eval_m2(&cm, &mut s_uu);
            let b = b_cc.eval_m2(&cm, &mut s_cc);
            let rel = (a - b).abs() / a.abs().max(1e-30);
            assert!(
                rel < 1e-12,
                "u ū vs c c̄ |M|² differ: {a} vs {b} (rel {rel:.2e})"
            );
        }
    }

    fn build_evaluator(proc: &str, m: &UFOModel, evaluated: &EvaluatedModel) -> AmplitudeEvaluator {
        let opts = ParsingOptions::default();
        let card = parse_proc_card(&format!("generate {proc}"), &opts).unwrap();
        let sets = generate_from_proc_card(&card, m).unwrap();
        let set = sets.into_iter().find(|s| !s.diagrams.is_empty()).unwrap();
        compile_class(&set, m, evaluated).unwrap()
    }

    /// Two bodies in the final state and no cut that bites are not enough: two
    /// beams make the angular distribution of `e+ e- > mu+ mu-` the `1 + cos²θ` of
    /// its propagator structure, and only a particle at rest has none.
    #[test]
    fn two_beams_into_two_bodies_are_not_a_constant_integrand() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let eval = build_evaluator("e+ e- > mu+ mu-", &m, &evaluated);
        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
        let legs = process_external_legs(&eval, &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::decay_default(), &legs).unwrap();
        assert!(cuts.admits_every_point(), "no cut can bite");
        let masses = vec![0.0, 0.0];
        let avg = initial_spin_color_average(&eval, &m, &evaluated);
        let integ = FixedBeamIntegrand::new(
            vec![&bound],
            &cuts,
            FixedBeams::massless(500.0),
            masses,
            avg,
        );
        assert!(!integ.has_constant_integrand());
        assert!(!ChannelIntegrand::is_constant(&integ));
    }

    /// Only an outgoing leg the model gives neither charge nor colour is marked so.
    #[test]
    fn the_legs_carry_which_are_neutral_and_colourless() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        for (process, marked) in [
            ("u d~ > e+ ve g", [false, true, false]),
            ("u u~ > z h g", [true, true, false]),
        ] {
            let eval = build_evaluator(process, &m, &evaluated);
            let legs = process_external_legs(&eval, &m, &evaluated);
            for (leg, &neutral) in legs[2..].iter().zip(&marked) {
                let bare = ExternalLeg::outgoing(leg.pdg, leg.mass);
                assert_eq!(*leg, bare.with_neutral_colourless(neutral), "{process}");
            }
        }
    }

    /// `Z → e+ e-` under a card with every threshold off satisfies every condition
    /// of the declaration; withdrawing the single-channel condition or the
    /// no-configuration-draw condition alone withdraws the declaration.
    ///
    /// Neither can be reached by a decay the Standard Model offers: a tree-level
    /// `1 → 2` has one diagram and so one channel, and a decay compiles no channel
    /// forest, so it draws no configuration. Both are installed on the integrand
    /// directly: two flat channels, and the scale source of a `2 → 3` process.
    #[test]
    fn a_second_channel_or_a_configuration_draw_withdraws_the_declaration() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let eval = build_evaluator("z > e+ e-", &m, &evaluated);
        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
        let legs = process_external_legs(&eval, &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::decay_default(), &legs).unwrap();
        let avg = initial_spin_color_average(&eval, &m, &evaluated);
        let build = || {
            FixedBeamIntegrand::new(
                vec![&bound],
                &cuts,
                DecayAtRest::from_legs(&legs).unwrap(),
                vec![0.0, 0.0],
                avg,
            )
        };

        let integ = build();
        assert_eq!(
            (integ.channel_count(), integ.scale_draw_ndim()),
            (1, 0),
            "the unmodified decay is one channel with no draw"
        );
        assert!(integ.has_constant_integrand(), "the positive control");

        let mut two_channels = build();
        let flat = || Box::new(RamboChannel::new(91.1876, vec![0.0, 0.0])) as Box<dyn Channel<f64>>;
        two_channels.sampler = Sampler::Multi(MultiChannel::uniform(vec![flat(), flat()]));
        assert_eq!(two_channels.channel_count(), 2);
        assert!(!two_channels.has_constant_integrand());

        let proc = parse_proc_card("generate u u~ > e+ e- g", &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let source = compile_scale_source(
            &[(&evals[0], &diagrams)],
            &m,
            &evaluated,
            &RunCard::parse("1 = ickkw\n30 = xqcut\n").unwrap(),
            None,
            false,
            ClosedForms::Refuse,
        )
        .expect("the prescription compiles");
        assert!(source.draws_configuration());
        let mut drawing = build();
        drawing.scales = Some(source);
        assert_eq!(drawing.scale_draw_ndim(), 1);
        assert!(!drawing.has_constant_integrand());
    }

    #[test]
    fn spin_color_average_is_process_derived() {
        // The averaging denominator must fall out of the incoming legs' spin code
        // and colour dimension — not a hand-coded constant. These pin that
        // hypothesis: a miscount of spin states or colour dimension fails here.
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());

        // q q̄: 2 spin × 3 colour, twice.
        let uu = build_evaluator("u u~ > e+ e-", &m, &evaluated);
        assert_eq!(initial_spin_color_average(&uu, &m, &evaluated), 1.0 / 36.0);
        // e⁺e⁻: 2 spin, colour singlet, twice.
        let ee = build_evaluator("e+ e- > mu+ mu-", &m, &evaluated);
        assert_eq!(initial_spin_color_average(&ee, &m, &evaluated), 1.0 / 4.0);
        // gg: massless vector (2 spin) × adjoint colour (8), twice.
        let gg = build_evaluator("g g > t t~", &m, &evaluated);
        assert_eq!(initial_spin_color_average(&gg, &m, &evaluated), 1.0 / 256.0);
    }

    /// The identical-particle factor must fall out of a compiled process's own
    /// outgoing legs, not out of a table: `g g → g g` is the only MG-validated
    /// process with a repeated outgoing particle, and it is exactly the row whose
    /// cross section comes out twice MadGraph's without the factor.
    ///
    /// `u ū → g g` and `u ū → d d̄` are the pair that says the outgoing *mass* list
    /// cannot own the factor: both are `[0, 0]` and they need `1/2` and `1`.
    #[test]
    fn subprocess_symmetry_factor_counts_its_own_outgoing_legs() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let factor = |proc: &str| {
            let eval = build_evaluator(proc, &m, &evaluated);
            outgoing_symmetry_factor(&eval)
        };
        assert_eq!(factor("g g > g g"), 0.5);
        assert_eq!(factor("g g > t t~"), 1.0);
        assert_eq!(factor("u u~ > u u~"), 1.0);
        assert_eq!(factor("e+ e- > mu+ mu-"), 1.0);
        assert_eq!(factor("u u~ > g g"), 0.5);
        assert_eq!(factor("u u~ > d d~"), 1.0);
        // Polarization tells two legs of one particle apart, as in MadGraph's
        // IDEN (`polarization_census` pins the same against MadGraph itself).
        assert_eq!(factor("e+ e- > z{0} z{0}"), 0.5);
        assert_eq!(factor("e+ e- > z{0} z{T}"), 1.0);
        assert_eq!(factor("e+ e- > z{L} z{R}"), 1.0);
    }

    /// A summed matrix element weights each subprocess by *its own* factor.
    ///
    /// `u ū → g g` (`1/2`) and `u ū → d d̄` (`1`) share a phase-space map — same
    /// outgoing masses, same cut filter — and differ in the factor, so an integrand
    /// that derived one factor from its first subprocess and applied it to all of
    /// them would halve the `d d̄` term. The reference is the two subprocesses
    /// integrated separately over the same map and seed, whose sum the combined
    /// integrand must reproduce to the identity of the sampling, not to Monte Carlo
    /// error: both sides draw the same points.
    #[test]
    fn a_summed_matrix_element_weights_each_subprocess_by_its_own_factor() {
        use crate::phasespace::rng::SubStream;

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let gg = build_evaluator("u u~ > g g", &m, &evaluated);
        let ddx = build_evaluator("u u~ > d d~", &m, &evaluated);
        let b_gg = BoundAmplitude::<f64>::bind(&gg, &evaluated);
        let b_ddx = BoundAmplitude::<f64>::bind(&ddx, &evaluated);

        let legs = process_external_legs(&gg, &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let avg = initial_spin_color_average(&gg, &m, &evaluated);
        let masses = vec![0.0, 0.0];
        let sqrt_s = 400.0;
        let both = FixedBeamIntegrand::new(
            vec![&b_gg, &b_ddx],
            &cuts,
            FixedBeams::massless(sqrt_s),
            masses.clone(),
            avg,
        );
        let only_gg = FixedBeamIntegrand::new(
            vec![&b_gg],
            &cuts,
            FixedBeams::massless(sqrt_s),
            masses.clone(),
            avg,
        );
        let only_ddx = FixedBeamIntegrand::new(
            vec![&b_ddx],
            &cuts,
            FixedBeams::massless(sqrt_s),
            masses,
            avg,
        );

        let mut stream = SubStream::from_stream(0x5111_5EED, 3);
        let mut nonzero = 0;
        for _ in 0..64 {
            let u = stream.uniforms::<f64>(both.vegas_ndim());
            let sum = only_gg.value(&u) + only_ddx.value(&u);
            let combined = both.value(&u);
            if combined == 0.0 {
                continue;
            }
            nonzero += 1;
            let rel = (combined - sum).abs() / sum.abs();
            assert!(
                rel < 1e-14,
                "summed integrand {combined:.17e} vs term sum {sum:.17e} (rel {rel:.2e})"
            );
            // The two terms must actually be comparable in size, or the `d d̄` term
            // could be halved without moving the sum enough to see.
            let share = only_ddx.value(&u) / combined;
            assert!(
                share > 1e-3,
                "the d d̄ term is {share:.2e} of the sum; a lost factor would hide"
            );
        }
        assert!(nonzero > 32, "only {nonzero} points passed the cuts");
    }

    /// Permutations of identical outgoing legs are not enumerated as extra sampling
    /// channels, on the claim that the per-diagram set is already closed under them:
    /// the image of a diagram under a swap of two identical outgoing legs is another
    /// diagram of the same process. That claim is testable at the level of the
    /// mixture it licenses — under uniform selection weights the combined density of
    /// `g g → g g`'s channels must be invariant under exchanging the two outgoing
    /// momenta, since a channel whose image were missing would peak on one
    /// assignment only.
    ///
    /// The control is the second half: dropping a single channel has to break the
    /// symmetry, or the invariance is a property of the density formula rather than
    /// of the set and the first half sees nothing. The channels are built at the
    /// spacelike floor a hadronic run gives them, which is what makes the peripheral
    /// ones peak on one leg assignment each; at floor zero they collapse to a common
    /// all-timelike map whose density is symmetric one channel at a time, and the
    /// control refuses that configuration.
    #[test]
    fn the_channel_set_of_identical_outgoing_legs_is_permutation_closed() {
        use crate::phasespace::rng::SubStream;

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let card = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let diagrams: Vec<_> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let sqrt_s = 500.0;
        let floor = 400.0;
        let build = |skip: Option<usize>| {
            let channels: Vec<Box<dyn Channel<f64>>> = diagrams
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != skip)
                .map(|(_, d)| {
                    Box::new(DiagramChannel::from_diagram_regulated(
                        d, &evaluated, sqrt_s, floor,
                    )) as Box<dyn Channel<f64>>
                })
                .collect();
            MultiChannel::uniform(channels)
        };

        let full = build(None);
        let mut stream = SubStream::from_stream(0xC105_ED, 1);
        let points: Vec<Vec<V>> = (0..32)
            .map(|_| full.sample(&stream.uniforms::<f64>(full.ndim())).momenta)
            .collect();
        let asymmetry = |mc: &MultiChannel<f64>, p: &[V]| {
            let swapped = vec![p[1], p[0]];
            let (a, b) = (mc.density(p), mc.density(&swapped));
            (a - b).abs() / a.abs().max(b.abs())
        };

        for p in &points {
            let rel = asymmetry(&full, p);
            assert!(
                rel < 1e-12,
                "the channel set is not permutation closed: {rel:.2e}"
            );
        }

        let broken = (0..diagrams.len()).any(|k| {
            let short = build(Some(k));
            points.iter().any(|p| asymmetry(&short, p) > 1e-6)
        });
        assert!(
            broken,
            "no single channel carries the symmetry, so the closure check sees nothing"
        );
    }

    /// The flat-RAMBO fixed-energy path reproduces the closed-form tree-level
    /// `σ(e⁺e⁻ → μ⁺μ⁻)` at `√s = 500` GeV, `γ` and `Z` exchange with their
    /// interference, inside the default card's lepton cuts.
    ///
    /// The photon couples a fermion of charge `Q` as `e Q γ^μ` and the `Z` a
    /// chirality `i` as `(e / s_W c_W) g_i γ^μ`, with `g_L = T₃ − Q s_W²` and
    /// `g_R = −Q s_W²`: for a charged lepton `g_L = −1/2 + s_W²`, `g_R = s_W²`.
    /// Massless fermions keep their chirality along each line, so the two
    /// s-channel propagators add per chirality pair into
    /// `A_ij = Q_e Q_μ + g_i g_j χ`, `χ = s / ((s − M_Z²) + i M_Z Γ_Z) / (s_W² c_W²)`,
    /// times QED's helicity amplitude, whose square averaged over the four
    /// incoming helicities gives
    /// `dσ/dΩ = α²/(16 s) · Σ_ij |A_ij|² (1 ± cos θ)²`, `+` for equal chiralities.
    /// At `χ → 0` that is QED's `α²/(4s)(1 + cos²θ)`. `|η| < etal` is
    /// `|cos θ| < tanh(etal)` for back-to-back massless legs, stricter here than
    /// the `p_T` cut and making `ΔR = √(Δη² + π²)` pass `drll` everywhere, and
    /// each `(1 ± c)²` integrates to `2c₀ + 2c₀³/3` over `|c| < c₀`. The
    /// parameters are the model's own (`aEW`, `MZ`, `WZ`, `sw2`), so the
    /// comparison is of the integrand's normalisation and kinematics, not of a
    /// parameter scheme.
    ///
    /// The bound is five times the run's own quoted error, which is required to
    /// be below 1% so the bound cannot go vacuous. The pruned evaluator also
    /// asserts its ±z-beam frame contract on every point.
    #[test]
    fn fixed_beam_integrand_matches_the_closed_form_2to2() {
        use num_complex::Complex64;

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let card = parse_proc_card("generate e+ e- > mu+ mu-", &opts).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();

        let run_card = RunCard::default();
        let legs = process_external_legs(&evals[0], &m, &evaluated);
        let cuts = Cuts::compile(&run_card, &legs).unwrap();
        assert!(
            evals[0]
                .external_particles()
                .iter()
                .all(|&id| evaluated.mass(id) == 0.0),
            "the closed form is for massless leptons"
        );
        let masses: Vec<f64> = evals[0].external_particles()[evals[0].n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(&evals[0], &m, &evaluated);

        let sqrt_s = 500.0;
        let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
        let integ = FixedBeamIntegrand::new(amps, &cuts, FixedBeams::massless(sqrt_s), masses, avg);
        assert_eq!(integ.vegas_ndim(), 8);
        let (sigma, err) = integ.integrate(20_000, 4, 0x5EED);

        let param = |name: &str| evaluated.param_values[name].re;
        let (alpha, mz, wz, sw2) = (param("aEW"), param("MZ"), param("WZ"), param("sw2"));
        let s = sqrt_s * sqrt_s;
        let chi =
            Complex64::new(s, 0.0) / Complex64::new(s - mz * mz, mz * wz) / (sw2 * (1.0 - sw2));
        let (g_l, g_r) = (-0.5 + sw2, sw2);
        let squared = |a: f64, b: f64| (1.0 + a * b * chi).norm_sqr();
        let helicity_sum =
            squared(g_l, g_l) + squared(g_r, g_r) + squared(g_l, g_r) + squared(g_r, g_l);
        let c0 = run_card.float("etal").tanh();
        assert!(
            2.0 * run_card.float("ptl") / sqrt_s < (1.0 - c0 * c0).sqrt(),
            "the pT cut is looser than the rapidity cut"
        );
        assert!(
            run_card.float("drll") < PI,
            "back-to-back leptons pass drll"
        );
        let closed_form = GEV2_TO_PB * 2.0 * PI * alpha * alpha / (16.0 * s)
            * helicity_sum
            * (2.0 * c0 + 2.0 * c0.powi(3) / 3.0);

        assert!(
            err.is_finite() && err > 0.0 && err < 0.01 * sigma,
            "sigma = {sigma} ± {err}"
        );
        assert!(
            (sigma - closed_form).abs() < 5.0 * err,
            "sigma = {sigma} ± {err} pb against the closed form {closed_form} pb \
             ({:+.2} sigma)",
            (sigma - closed_form) / err
        );
    }

    /// Build the fixed-energy integrand builder + diagram list for a fixed-energy
    /// process at `sqrt_s`, holding the amplitude/cut/model state the closure borrows.
    fn fixed_energy_case(
        proc: &str,
    ) -> (
        std::sync::Arc<UFOModel>,
        EvaluatedModel,
        Vec<DiagramSet>,
        Vec<Diagram>,
    ) {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let card = parse_proc_card(&format!("generate {proc}"), &opts).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        (m, evaluated, sets, diagrams)
    }

    /// Diagnostic: does the `from_diagram` multichannel reproduce the *phase-space
    /// volume* (integrand ≡ 1) for a real process? An unbiased combiner must, for
    /// any channel set — so a volume that departs from the analytic massless `V_n`
    /// localises a density/reciprocity bug in the per-diagram tree, independent of
    /// |M|². Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn probe_from_diagram_volume() {
        use crate::phasespace::rambo::massless_volume;
        use crate::phasespace::rng::SubStream;
        use crate::phasespace::{PhaseSpaceMap, RamboChannel};

        for proc in [
            "e+ e- > mu+ mu-",
            "e+ e- > ta+ ta- H",
            "e+ e- > mu+ mu- a",
            "e+ e- > mu+ mu- ta+ ta-",
        ] {
            let (m, evaluated, _sets, diagrams) = fixed_energy_case(proc);
            let rep_set = crate::diagrams::generate_from_proc_card(
                &parse_proc_card(&format!("generate {proc}"), &ParsingOptions::default()).unwrap(),
                &m,
            )
            .unwrap();
            let n_out = rep_set[0].particles_out.len();
            let sqrt_s = 500.0;
            let masses: Vec<f64> = vec![0.0; n_out];

            let channels: Vec<Box<dyn Channel<f64>>> = diagrams
                .iter()
                .map(|d| {
                    Box::new(DiagramChannel::from_diagram(d, &evaluated, sqrt_s))
                        as Box<dyn Channel<f64>>
                })
                .collect();
            let multi = MultiChannel::uniform(channels);
            let flat = RamboChannel::new(sqrt_s, masses.clone());
            let analytic = massless_volume(sqrt_s, n_out);

            let mc_vol = |map: &dyn PhaseSpaceMap<f64>, stream: u64| -> (f64, f64) {
                let mut s = SubStream::from_stream(0x5107, stream);
                let (mut sum, mut sq) = (0.0, 0.0);
                let nsamp = 2_000_000usize;
                for _ in 0..nsamp {
                    let u = s.uniforms::<f64>(map.ndim());
                    let w = map.sample(&u).weight;
                    sum += w;
                    sq += w * w;
                }
                let mean = sum / nsamp as f64;
                let err = ((sq / nsamp as f64 - mean * mean).max(0.0) / nsamp as f64).sqrt();
                (mean, err)
            };

            let (v_multi, e_multi) = mc_vol(&multi, 1);
            let (v_flat, e_flat) = mc_vol(&flat, 2);
            eprintln!(
                "[{proc}] n={n_out} {} diag | analytic V={analytic:.6e} | \
                 multi {v_multi:.6e} ± {e_multi:.2e} (dev {:+.2e}) | \
                 flat {v_flat:.6e} ± {e_flat:.2e} (dev {:+.2e})",
                diagrams.len(),
                v_multi / analytic - 1.0,
                v_flat / analytic - 1.0,
            );
        }
    }

    /// A floor no surveyed weight lies below installs the survey's weights bit for
    /// bit, its trajectory with them, so the default floor leaves a process whose
    /// survey keeps every channel above it exactly where no floor would. A floor
    /// that raises a weight installs [`floored_alphas`]' set in place of the
    /// trajectory's last entry, so the entry before it is still the weights the
    /// final survey drew with.
    #[test]
    fn an_alpha_floor_moves_nothing_unless_it_raises_a_weight() {
        let (m, evaluated, sets, diagrams) = fixed_energy_case("e+ e- > ta+ ta- h");
        assert!(diagrams.len() >= 2, "a floor needs channels to share");
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let survey = |floor: Option<f64>| {
            let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
            let mut integ = FixedBeamIntegrand::new(
                amps,
                &cuts,
                FixedBeams::massless(500.0),
                masses.clone(),
                avg,
            );
            assert_eq!(integ.alpha_floor(), Some(DEFAULT_ALPHA_FLOOR));
            integ.set_alpha_floor(floor);
            let report = integ
                .use_multichannel(&diagrams, &evaluated, 2_000, 3, 0x5EED_F2)
                .expect("resonant process yields channels");
            (report.trajectory, integ.channel_alphas())
        };
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        let bits_all = |t: &[Vec<f64>]| t.iter().map(|v| bits(v)).collect::<Vec<_>>();

        let (off, off_alphas) = survey(None);
        assert_eq!(off.len(), 4, "three surveys, each followed by a step");
        let lowest = off_alphas.iter().copied().fold(f64::INFINITY, f64::min);

        let (under, under_alphas) = survey(Some(lowest / 2.0));
        assert_eq!(bits(&under_alphas), bits(&off_alphas));
        assert_eq!(bits_all(&under), bits_all(&off));

        let raised =
            floored_alphas(&off_alphas, 2.0 * lowest).expect("the lowest weight is raised");
        let (over, over_alphas) = survey(Some(2.0 * lowest));
        assert_eq!(bits(&over_alphas), bits(&raised));
        assert_eq!(over.len(), off.len());
        assert_eq!(
            bits_all(&over[..off.len() - 1]),
            bits_all(&off[..off.len() - 1])
        );
        assert_eq!(bits(over.last().unwrap()), bits(&raised));
    }

    /// The production wiring's efficiency win: on a genuinely resonant fixed-energy
    /// process (`e+ e- > ta+ ta- h` at √s = 500 GeV, a Z → τ⁺τ⁻ pole in the τ-pair
    /// invariant) the per-configuration α-adapted [`MultiChannel`] sampler converges to a
    /// sharp σ̂ at a budget where flat RAMBO cannot resolve the pole at all.
    ///
    /// Flat RAMBO is the known-wrong baseline kept running alongside: because it
    /// almost never lands on the narrow peak, at an equal budget it under-counts σ̂ by
    /// orders of magnitude *and* its relative error stays large — the exact failure
    /// that lists this process SKIP for the flat sampler. The load-bearing figure of
    /// merit is therefore *relative* precision at equal budget (a peak-missing flat
    /// run has a small absolute error precisely because its samples are all ≈ 0), and
    /// the multichannel is orders of magnitude more precise. A wrong multichannel
    /// density would show up as a σ̂ that fails to match the (independently
    /// MG-banked) value in the σ gate, not here.
    #[test]
    fn multichannel_resolves_resonant_pole_flat_rambo_misses() {
        let (m, evaluated, sets, diagrams) = fixed_energy_case("e+ e- > ta+ ta- h");
        assert!(!diagrams.is_empty(), "process must enumerate diagrams");

        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let sqrt_s = 500.0;

        let build = || {
            let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
            FixedBeamIntegrand::new(
                amps,
                &cuts,
                FixedBeams::massless(sqrt_s),
                masses.clone(),
                avg,
            )
        };

        // Flat RAMBO (the known-wrong baseline for a narrow pole) at a matched budget.
        let flat = build();
        let (sigma_flat, err_flat) = flat.integrate(60_000, 8, 0x5EED_1);

        // Per-configuration multichannel, α-adapted to this integrand, at the same budget.
        let mut multi = build();
        let report = multi
            .use_multichannel(&diagrams, &evaluated, 20_000, 6, 0x5EED_2)
            .expect("resonant process yields channels");
        let (sigma_mc, err_mc) = multi.integrate(60_000, 8, 0x5EED_3);

        let rel_flat = err_flat / sigma_flat.abs().max(1e-300);
        let rel_mc = err_mc / sigma_mc.abs().max(1e-300);
        eprintln!(
            "resonant σ̂(e+e- > ta+ ta- h): flat RAMBO {sigma_flat:.6e} ± {err_flat:.2e} pb \
             ({} dim, rel {rel_flat:.2e}) | multichannel {sigma_mc:.6e} ± {err_mc:.2e} pb \
             ({} dim, {} channels, rel {rel_mc:.2e}) | α = {:?}",
            flat.vegas_ndim(),
            multi.vegas_ndim(),
            diagrams.len(),
            report.trajectory.last().unwrap(),
        );

        assert!(
            sigma_mc.is_finite() && sigma_mc > 0.0,
            "multichannel σ̂ finite positive: {sigma_mc}"
        );
        // The multichannel converged to a sharp estimate.
        assert!(
            rel_mc < 1e-2,
            "multichannel did not converge: rel error {rel_mc:.2e}"
        );
        // The efficiency win at equal budget: the multichannel is far more precise
        // relative to its own estimate than flat RAMBO, which fails to resolve the pole.
        assert!(
            rel_mc < 0.1 * rel_flat,
            "multichannel not decisively more precise than flat RAMBO: \
             rel_mc {rel_mc:.2e} vs rel_flat {rel_flat:.2e}"
        );
        // And flat RAMBO visibly under-counts by missing the peak — the known-wrong
        // baseline firing.
        assert!(
            sigma_flat < 0.5 * sigma_mc,
            "flat RAMBO did not under-count the resonant σ̂ as expected: \
             flat {sigma_flat:.6e} vs multichannel {sigma_mc:.6e}"
        );
    }

    /// The production wiring's unbiasedness: on a fixed-energy process where flat
    /// RAMBO *does* converge (`e+ e- > mu+ mu-` at √s = 200 GeV, smooth and
    /// off-resonance), the per-configuration multichannel sampler integrates to the same
    /// σ̂ within the combined Monte-Carlo error. Swapping the flat map for the
    /// resonance-aware combiner must not move the cross section.
    #[test]
    fn multichannel_unbiased_vs_flat_where_both_converge() {
        let (m, evaluated, sets, diagrams) = fixed_energy_case("e+ e- > mu+ mu-");
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let sqrt_s = 200.0;

        let build = || {
            let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
            FixedBeamIntegrand::new(
                amps,
                &cuts,
                FixedBeams::massless(sqrt_s),
                masses.clone(),
                avg,
            )
        };

        let flat = build();
        let (sigma_flat, err_flat) = flat.integrate(60_000, 8, 0x5EED_4);

        let mut multi = build();
        multi
            .use_multichannel(&diagrams, &evaluated, 20_000, 6, 0x5EED_5)
            .expect("process yields channels");
        let (sigma_mc, err_mc) = multi.integrate(60_000, 8, 0x5EED_6);

        eprintln!(
            "convergent σ̂(e+e- > mu+ mu- @200): flat RAMBO {sigma_flat:.6e} ± {err_flat:.2e} pb | \
             multichannel {sigma_mc:.6e} ± {err_mc:.2e} pb ({} channels)",
            diagrams.len(),
        );

        let comb = (err_flat * err_flat + err_mc * err_mc).sqrt();
        assert!(
            (sigma_flat - sigma_mc).abs() < 5.0 * comb,
            "multichannel σ̂ {sigma_mc:.6e} ± {err_mc:.2e} disagrees with flat RAMBO \
             {sigma_flat:.6e} ± {err_flat:.2e} (5σ = {:.2e})",
            5.0 * comb
        );
    }

    /// Build the flat-map fixed-energy integrand for a coloured `2 → 2` process,
    /// returning it alongside the amplitude the selections are checked against.
    fn colored_2to2_case(
        m: &UFOModel,
        evaluated: &EvaluatedModel,
        sqrt_s: f64,
    ) -> (Vec<AmplitudeEvaluator>, Cuts, Vec<f64>, f64) {
        let opts = ParsingOptions::default();
        let card = parse_proc_card("generate u u~ > u u~", &opts).unwrap();
        let sets = generate_from_proc_card(&card, m).unwrap();
        let evals = compile_subprocesses(&sets, m, evaluated).unwrap();
        let rep = &evals[0];
        let legs = process_external_legs(rep, m, evaluated);
        // The default card's jet cuts keep the t-channel singularity out of the
        // sampled region, so the probe point below is an ordinary phase-space point.
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, m, evaluated);
        let _ = sqrt_s;
        (evals, cuts, masses, avg)
    }

    /// A per-event scale the prescription refuses on a sampled point is kept as
    /// the integrand's fault and the point carries no weight: the matrix element
    /// is zero, no event is selected, and the first refusal is the one kept.
    ///
    /// The refusal is built by handing the sampled-point seam momenta with no
    /// transverse energy under a scale that is a sum of transverse energies,
    /// which [`ScaleError::DegenerateKinematics`] answers; a sampled point does
    /// not reach it, so the seam is driven directly. A point with scales is the
    /// control: it is weighted and records nothing.
    #[test]
    fn a_refused_scale_on_a_sampled_point_is_a_fault_and_not_a_panic() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let card = RunCard::parse(
            "  0 = lpp1\n  0 = lpp2\n  250.0 = ebeam1\n  250.0 = ebeam2\n\
             \x20 False = fixed_ren_scale\n  False = fixed_fac_scale1\n\
             \x20 False = fixed_fac_scale2\n  3 = dynamical_scale_choice\n\
             \x20 4 = maxjetflavor\n",
        )
        .expect("run card");
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::massless(500.0),
            masses,
            avg,
        );
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &m, &evaluated, &card)
            .expect("the closed-form scale compiles");

        let half = 250.0;
        let sampled = [
            V::new(half, 0.0, 0.0, half),
            V::new(half, 0.0, 0.0, -half),
            V::new(half, half * 0.6, 0.0, half * 0.8),
            V::new(half, -half * 0.6, 0.0, -half * 0.8),
        ];
        let (beams, point) = sampled.split_at(2);
        let sc = integ.scratch();
        let ext = integ.externals(point);
        assert_eq!(beams.len(), 2);
        assert!(integ.matrix_element_at(sc, &ext, point, 0) > 0.0);
        assert_eq!(integ.fault(), None);

        let at_rest = vec![V::new(0.0, 0.0, 0.0, 0.0); 2];
        let ext = integ.externals(&at_rest);
        assert_eq!(integ.matrix_element_at(sc, &ext, &at_rest, 0), 0.0);
        assert!(integ
            .select_event(&at_rest, 0, &vec![0.5; integ.point_ndim()], [0.5; 4])
            .is_none());
        let first = integ.fault().expect("the refusal is kept");
        assert!(
            matches!(
                first,
                SampledPointFault::Scale(ScaleError::DegenerateKinematics { choice: 3, .. })
            ),
            "{first:?}"
        );
        let kept = first.to_string();
        assert!(
            kept.starts_with("per-event scale on a sampled point"),
            "{kept}"
        );

        // A later refusal does not replace the first.
        let _ = integ.matrix_element_at(sc, &ext, &at_rest, 0);
        assert_eq!(integ.fault().map(ToString::to_string), Some(kept));
    }

    /// Diagrams and integration configurations are one numbering apart, and this
    /// is where the sampler and the scale prescription meet.
    ///
    /// `g g → g g` is the process where they provably differ: four diagrams and
    /// three integration configurations, one per MadGraph configuration, because
    /// the four-gluon contact has no propagator to enhance and gets none. So
    /// a diagram's index is not its configuration's: the contact maps to no
    /// configuration and the other three number theirs from one.
    ///
    /// What this pins that `configs`' own test cannot is the *wiring*: that the
    /// integrand hands the scale source the same diagram slice its sampler is
    /// built from, and that the sampler builds one channel per configuration, so
    /// a sampling channel and an integration configuration share one index.
    #[test]
    fn a_sampled_channel_names_the_integration_channel_of_its_own_diagram() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let sqrt_s = 500.0;
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        assert_eq!(diagrams.len(), 4);

        // Both scales free at `dynamical_scale_choice = -1`, which is the branch
        // that reads a channel at all.
        let card = RunCard::parse(
            "  0 = lpp1
  0 = lpp2
  250.0 = ebeam1
  250.0 = ebeam2
             \x20 False = fixed_ren_scale
  False = fixed_fac_scale1
             \x20 False = fixed_fac_scale2
  -1 = dynamical_scale_choice
             \x20 4 = maxjetflavor
",
        )
        .expect("run card");

        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::massless(sqrt_s),
            masses,
            avg,
        );
        let report = integ
            .use_running_coupling(&subprocess_diagrams(&sets), &m, &evaluated, &card)
            .expect("the clustering scale compiles for g g > g g");
        assert_eq!(report.channels, Some(3));

        let (n_channels, of_diagram, of_channel) = {
            let sets = integ
                .scale_source()
                .and_then(EventScaleSource::channels)
                .expect("the clustering branch carries channel forests");
            assert_eq!(sets.len(), 1, "one subprocess, one channel set");
            let channels = &sets[0];
            (
                channels.len(),
                (0..4)
                    .map(|j| channels.config_of_diagram(j))
                    .collect::<Vec<_>>(),
                (0..3)
                    .map(|j| channels.config_of_channel(j))
                    .collect::<Vec<_>>(),
            )
        };
        // The four-gluon contact diagram has no propagator to enhance, so it gets
        // no channel at all and the remaining three number from one.
        assert_eq!(of_diagram, vec![None, Some(1), Some(2), Some(3)]);
        assert_eq!(of_channel, vec![1, 2, 3]);

        // And the sampler is built over the same configurations, so `j` means the
        // same thing on both sides.
        integ.use_multichannel(&diagrams, &evaluated, 512, 1, 0x5EED_C6);
        assert_eq!(integ.channel_count(), n_channels);
    }

    /// A point's value is split over the integration configurations by MadEvent's
    /// enhancement weight, `AMP2_c / Σ AMP2`, and an integration's shares add up to
    /// its cross section.
    ///
    /// `g g → g g` at a running coupling: three configurations and the
    /// four-gluon contact, which carries none but feeds `|M|²`. Pointwise, each
    /// share is the value times the configuration's `AMP2` fraction recomputed
    /// here from a separate evaluation at the bound coupling (every configuration
    /// is `O(αs²)`, so the fraction does not move with the coupling), so a share
    /// read off the wrong configuration, a configuration dropped or one counted
    /// twice reads off by a whole fraction. Over the integration the shares sum
    /// to every channel's term and to σ to rounding, and the slot for weight no
    /// configuration carried stays empty.
    #[test]
    fn configuration_shares_split_each_point_by_amp2_and_sum_to_sigma() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let card = RunCard::parse(
            "  0 = lpp1\n  0 = lpp2\n  250.0 = ebeam1\n  250.0 = ebeam2\n\
             False = fixed_ren_scale\n  False = fixed_fac_scale1\n\
             False = fixed_fac_scale2\n  -1 = dynamical_scale_choice\n\
             4 = maxjetflavor\n  20.0 = ptj\n",
        )
        .expect("run card");
        let rep = &evals[0];
        assert_eq!(rep.n_configs(), 3);
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::massless(500.0),
            masses,
            avg,
        );
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &m, &evaluated, &card)
            .expect("the clustering scale compiles for g g > g g");
        integ.use_multichannel(&diagrams, &evaluated, 2048, 2, 0x5EED_5A);
        assert_eq!(
            integ.share_count(),
            4,
            "three configurations and the unattributed slot"
        );

        let reference = BoundAmplitude::<f64>::bind(rep, &evaluated);
        let mut scratch = reference.scratch_space();
        let mut amp2 = vec![0.0; 3];
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x5EED_5B);
        let mut checked = 0;
        for i in 0..400 {
            use rand::Rng;
            let channel = i % integ.channel_count();
            let u: Vec<f64> = (0..integ.point_ndim()).map(|_| rng.random()).collect();
            let mut shares = vec![0.0; 4];
            let value = integ.value_in_channel_shared(channel, &u, &mut shares);
            assert_eq!(
                value.to_bits(),
                integ.value_in_channel(channel, &u).to_bits(),
                "splitting a point moves its value"
            );
            if value == 0.0 {
                assert!(shares.iter().all(|&s| s == 0.0));
                continue;
            }
            let point = integ
                .sampler
                .draw_in_channel(channel, &u[..integ.channel_grid_ndim()]);
            let ext = integ.externals(&point.momenta);
            reference.eval_amp2(&ext, &mut scratch, &mut amp2);
            let total: f64 = amp2.iter().sum();
            for c in 0..3 {
                let want = value * amp2[c] / total;
                assert!(
                    (shares[c] - want).abs() <= 1e-12 * value.abs(),
                    "configuration {c}: share {} against {want} of {value}",
                    shares[c]
                );
            }
            assert_eq!(shares[3], 0.0);
            checked += 1;
        }
        assert!(checked > 100, "{checked} points passed the cuts");

        let (_, total, report) = integ.adapt_grids_budget(
            Budget::Fixed {
                neval: 4000,
                niter: 4,
            },
            BlockAllocation::ByAlpha,
            0x5EED_5C,
            &StopSignal::default(),
        );
        assert_eq!(report.shares.len(), 4);
        let summed: Vec<f64> = report.shares.iter().map(|r| r.integral).collect();
        let sum: f64 = summed.iter().sum();
        assert!(
            (sum - total.integral).abs() <= 1e-12 * total.integral,
            "the shares sum to {sum:e}, σ is {:e}",
            total.integral
        );
        assert!(summed[..3].iter().all(|&s| s > 0.0), "{summed:?}");
        assert_eq!(summed[3], 0.0);
    }

    /// The enhancement weights a share is split by are `AMP2` at the coupling the
    /// point's `|M|²` ran at, as MadEvent forms both from one set of amplitudes,
    /// and not at the bound one the configuration draw uses. `u u~ → u u~` with
    /// `QED <= 2` has gluon (`O(αs)`) and photon/Z (`O(α)`) configurations, so its `AMP2`
    /// fractions move with the coupling: at `αs = 0.3` the read-off weights are
    /// the evaluation's own, bit for bit, and differ from those at the card's
    /// coupling.
    #[test]
    fn enhancement_weights_are_read_at_the_evaluated_coupling() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let card =
            parse_proc_card("generate u u~ > u u~ QED<=2", &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&card, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let rep = &evals[0];
        let n = rep.n_configs();
        assert!(n >= 2);
        let bound = BoundAmplitude::<f64>::bind(rep, &evaluated);
        let mut subs = vec![SubprocessProto::fixed(&bound)];
        let awareness = make_subs_scale_aware(&mut subs, &evaluated);
        assert!(awareness.depends_on_alpha_s);
        let sub = subs[0].bind();
        let ext = dilepton_cm(500.0, 0.3);

        let mut at_card = vec![0.0; n];
        sub.eval_m2(&ext);
        enhancement_weights(None, &sub, &ext, None, &mut at_card);

        sub.set_alpha_s(0.3);
        sub.eval_m2(&ext);
        let mut read = vec![0.0; n];
        enhancement_weights(None, &sub, &ext, None, &mut read);
        let mut evaluated_again = vec![0.0; n];
        sub.eval_amp2(&ext, &mut evaluated_again);
        assert_eq!(
            read, evaluated_again,
            "the weights are not the evaluation's own"
        );

        let fraction = |w: &[f64]| w[0] / w.iter().sum::<f64>();
        assert!(
            (fraction(&read) - fraction(&at_card)).abs() > 1e-3 * fraction(&at_card),
            "the AMP2 fractions do not move with the coupling here, so the test sees nothing"
        );
    }

    /// The final legs of a point with outgoing legs `pair` collinear (`pT = 30`
    /// each, `ΔR = sep`, at zero rapidity) and every other leg balancing them in
    /// the partonic centre of mass: one massless leg opposite the pair, or two
    /// back to back in the rest frame of what the pair leaves. Returns the beams
    /// and the outgoing momenta.
    fn collinear_point(
        n_out: usize,
        pair: (usize, usize),
        sep: f64,
    ) -> ([[f64; 4]; 2], Vec<[f64; 4]>) {
        let jet = |phi: f64| [30.0, 30.0 * phi.cos(), 30.0 * phi.sin(), 0.0];
        let (j1, j2) = (jet(0.3), jet(0.3 + sep));
        let jv = [j1[1] + j2[1], j1[2] + j2[2], j1[3] + j2[3]];
        let jmag = (jv[0] * jv[0] + jv[1] * jv[1] + jv[2] * jv[2]).sqrt();
        let rest: Vec<[f64; 4]> = match n_out {
            3 => vec![[jmag, -jv[0], -jv[1], -jv[2]]],
            4 => {
                let q = [150.0, -jv[0], -jv[1], -jv[2]];
                let m = (q[0] * q[0] - jmag * jmag).sqrt();
                let b = [q[1] / q[0], q[2] / q[0], q[3] / q[0]];
                let g = q[0] / m;
                let b2 = b[0] * b[0] + b[1] * b[1] + b[2] * b[2];
                let boost = |k: [f64; 4]| {
                    let bp = b[0] * k[1] + b[1] * k[2] + b[2] * k[3];
                    let f = (g - 1.0) * bp / b2 + g * k[0];
                    [
                        g * (k[0] + bp),
                        k[1] + f * b[0],
                        k[2] + f * b[1],
                        k[3] + f * b[2],
                    ]
                };
                let h = m / 2.0;
                let (c, s) = (0.6f64, 0.8f64);
                vec![
                    boost([h, h * c, 0.0, h * s]),
                    boost([h, -h * c, 0.0, -h * s]),
                ]
            }
            _ => unreachable!("three or four outgoing legs"),
        };
        let mut out = Vec::with_capacity(n_out);
        let mut others = rest.into_iter();
        for k in 0..n_out {
            out.push(if k == pair.0 {
                j1
            } else if k == pair.1 {
                j2
            } else {
                others.next().expect("enough balancing legs")
            });
        }
        let e: f64 = out.iter().map(|p| p[0]).sum::<f64>() / 2.0;
        ([[e, 0.0, 0.0, e], [e, 0.0, 0.0, -e]], out)
    }

    /// MLM's `xqcut` veto is what lets the cut compilation accept a matched card
    /// with no jet–jet separation or mass cut (`cuts::kt_veto_regulates`), so this
    /// pins it per event on `auto_ptj_mjj = F`, `xqcut = ptj = 20`,
    /// `mmjj = drjj = 0`. Two jets `ΔR = 0.05` apart at `pT = 30` (kT about
    /// 1.5 GeV) are vetoed in every configuration whose diagram splits them off
    /// a coloured line at one vertex (`g* → q q̄`, `q → q g`, `g → g g`), and in
    /// no configuration once they are `ΔR = 2` apart.
    ///
    /// A configuration whose diagram has no such vertex clusters the pair
    /// elsewhere and does not veto; the integrand draws the configuration it
    /// clusters with from `AMP2`, whose share for those configurations vanishes
    /// with the pair's invariant as fast as `|M|²` grows, so they leave the limit
    /// integrable. A photon collinear with a quark is vetoed in no
    /// configuration: `q → q γ` is not a jet vertex, so that limit stays with
    /// `draj`.
    #[test]
    fn the_xqcut_veto_fails_every_event_near_a_coloured_jet_splitting() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let card = RunCard::parse(
            "0 = ickkw\n20 = xqcut\nFalse = auto_ptj_mjj\n20 = ptj\n0 = mmjj\n0 = drjj\n",
        )
        .unwrap();
        let cases: [(&str, (usize, usize), bool); 4] = [
            ("u u~ > e+ e- d d~", (2, 3), true),
            ("u g > e+ e- u g", (2, 3), true),
            ("u u~ > g g g", (0, 1), true),
            ("u u~ > a u u~", (0, 1), false),
        ];
        for (process, pair, jets) in cases {
            let proc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&proc, &m).unwrap();
            let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
            let diagrams: Vec<Diagram> = sets
                .iter()
                .flat_map(|s| s.diagrams.iter().cloned())
                .collect();
            let source = compile_scale_source(
                &[(&evals[0], &diagrams)],
                &m,
                &evaluated,
                &card,
                None,
                false,
                ClosedForms::Refuse,
            )
            .expect("the prescription compiles");
            let n_in = evals[0].n_in();
            let n_out = evals[0].external_particles().len() - n_in;
            let reps = channel_diagrams(&diagrams, &evaluated);
            assert_eq!(reps.len(), evals[0].n_configs(), "{process}");
            let (a, b) = (pair.0 + n_in, pair.1 + n_in);
            let mut splitting_configs = 0;
            for (channel, diagram) in reps.iter().enumerate() {
                let splits = diagram.vertices.iter().any(|v| {
                    let legs: Vec<usize> = v
                        .rays
                        .iter()
                        .filter_map(|r| match r {
                            Ray::Leg(LegIdx(i)) => Some(*i),
                            _ => None,
                        })
                        .collect();
                    legs.contains(&a) && legs.contains(&b)
                });
                splitting_configs += usize::from(splits);
                let at = SampledChannel::sole(channel);
                let (incoming, near) = collinear_point(n_out, pair, 0.05);
                let got = source.point_scales(incoming, &near, at);
                let vetoed = got == Ok(PointScales::Vetoed(ScaleVeto::JetCut));
                if !jets {
                    assert!(!vetoed, "{process}, configuration {channel}: {got:?}");
                } else if splits {
                    assert!(vetoed, "{process}, configuration {channel}: {got:?}");
                }
                let (incoming, apart) = collinear_point(n_out, pair, 2.0);
                let got = source.point_scales(incoming, &apart, at);
                assert!(
                    matches!(got, Ok(PointScales::Scales(_))),
                    "{process}, configuration {channel}, the pair 2 apart: {got:?}"
                );
            }
            assert!(
                splitting_configs > 0,
                "{process}: no configuration splits the pair"
            );
        }
    }

    /// The evaluator's `AMP2` configuration order and the channel forests' agree,
    /// over a process where the two are known to be derived independently.
    ///
    /// `AMP2` index `c` names a configuration in the evaluator's order;
    /// `ClusterInput::this_config`
    /// names one in `derive_channels`' order. Both are derived from the same
    /// diagram slice, by different code. Production does not assume they coincide
    /// — the configuration draw composes through the diagram index, which is the
    /// pair's common ground — so this is not a correctness requirement. It exists
    /// so that a reorder on either side becomes a named finding here instead of a
    /// silent reshuffle of every event's scale.
    ///
    /// `g g → g g` is the case worth pinning: four diagrams give three
    /// configurations, so the diagram→configuration map is not the identity and
    /// an off-by-one would survive a process where it is.
    /// A point whose clustering puts a jet vertex below `xqcut` is zero-weighted,
    /// not an error; above it the point is scaled, and only under matching does
    /// it carry the clustered configuration.
    #[test]
    fn the_xqcut_cut_vetoes_a_point_and_matching_names_its_configuration() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate u u~ > e+ e- g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let incoming = [[100.0, 0.0, 0.0, 100.0], [100.0, 0.0, 0.0, -100.0]];
        let event = |pt: f64| {
            let half = (200.0 - pt) / 2.0;
            let py = (half * half - pt * pt / 4.0).sqrt();
            vec![
                [half, -pt / 2.0, py, 0.0],
                [half, -pt / 2.0, -py, 0.0],
                [pt, pt, 0.0, 0.0],
            ]
        };
        for ickkw in [0, 1] {
            let card = RunCard::parse(&format!("{ickkw} = ickkw\n30 = xqcut\n")).unwrap();
            let source = compile_scale_source(
                &[(&evals[0], &diagrams)],
                &m,
                &evaluated,
                &card,
                None,
                false,
                ClosedForms::Refuse,
            )
            .expect("the prescription compiles");
            assert!(source.draws_configuration());
            for channel in 0..evals[0].n_configs() {
                let at = SampledChannel::sole(channel);
                assert_eq!(
                    source.point_scales(incoming, &event(20.0), at),
                    Ok(PointScales::Vetoed(ScaleVeto::JetCut))
                );
                let Ok(PointScales::Scales(scales)) =
                    source.point_scales(incoming, &event(40.0), at)
                else {
                    panic!("a point above xqcut is scaled");
                };
                match ickkw {
                    0 => {
                        assert_eq!(scales.clustered_config, None);
                        assert_eq!(scales.mu_f_record, scales.mu_f);
                    }
                    _ => assert!(scales.clustered_config.expect("matched") < evals[0].n_configs()),
                }
            }
        }
        // A card fixing every scale still has a per-event prescription once
        // `xqcut` is set, because the clustering is a cut.
        let fixed = RunCard::parse(
            "30 = xqcut\nTrue = fixed_ren_scale\nTrue = fixed_fac_scale\n91.188 = scale\n\
             91.188 = dsqrt_q2fact1\n91.188 = dsqrt_q2fact2\n",
        )
        .unwrap();
        let source = compile_scale_source(
            &[(&evals[0], &diagrams)],
            &m,
            &evaluated,
            &fixed,
            None,
            false,
            ClosedForms::Refuse,
        )
        .expect("the prescription compiles");
        assert!(source.constant_scales().is_none());
        assert_eq!(
            source.point_scales(incoming, &event(20.0), SampledChannel::sole(0)),
            Ok(PointScales::Vetoed(ScaleVeto::JetCut))
        );
    }

    #[test]
    fn the_amp2_configuration_order_matches_the_forest_order() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let card = RunCard::parse(
            "  0 = lpp1
  0 = lpp2
  250.0 = ebeam1
  250.0 = ebeam2
  False = fixed_ren_scale
  False = fixed_fac_scale1
  False = fixed_fac_scale2
  -1 = dynamical_scale_choice
  4 = maxjetflavor
",
        )
        .expect("run card");
        let source = compile_scale_source(
            &[(&evals[0], &diagrams)],
            &m,
            &evaluated,
            &card,
            None,
            true,
            ClosedForms::FixedBeams,
        )
        .expect("the clustering scale compiles");
        let channels = &source.channels().expect("channel forests")[0];
        let eval = &evals[0];

        assert_eq!(
            eval.n_configs(),
            channels.len(),
            "the evaluator and the channel forests disagree about how many \
             integration configurations this process has"
        );
        let mut at = 0;
        for (c, &span) in eval.config_amp_counts().iter().enumerate() {
            for &diagram in &eval.config_amp_diagrams()[at..at + span] {
                assert_eq!(
                    channels.config_of_diagram(diagram),
                    Some(c + 1),
                    "AMP2 configuration {c} holds diagram {diagram}, which the channel \
                     forests number differently"
                );
            }
            at += span;
        }
    }

    /// MadEvent's configuration weight is the squared amplitude alone only at
    /// `SDE_strategy = 1`, and only with `tmin_for_channel` at its default.
    ///
    /// `matrix1.f`'s enhancement block weights configuration `c` by
    /// `AMP2_c · CC_c` at `SDE_strategy = 1` and by `CC_c` alone at `2`;
    /// `genps.f`'s `get_channel_cut` makes `CC_c = 1` at `1` only when
    /// `tmin_for_channel == -1`, and off that default its tmin factor is formed by
    /// neither weight here, so such a card is refused.
    ///
    /// The assertions read [`compile_configuration_weights`], the function the
    /// integrands install their draw from, and check that the scale source
    /// reports the same rule. Every banked run whose scale clusters *and* whose
    /// matrix element carries the strong coupling sits at `SDE_strategy = 1`, so
    /// no gate reaches the other side of the rule. The `tmin_for_channel` card is
    /// built by deserialisation, the one route to a [`RunCard`] that bypasses the
    /// parser's own refusal of the field.
    #[test]
    fn the_configuration_draw_needs_both_run_card_fields() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let subprocesses = [(&evals[0], diagrams.as_slice())];

        let card_for = |extra: &str| {
            RunCard::parse(&format!(
                "  0 = lpp1
  0 = lpp2
  250.0 = ebeam1
  250.0 = ebeam2
  False = fixed_ren_scale
  False = fixed_fac_scale1
  False = fixed_fac_scale2
  -1 = dynamical_scale_choice
  4 = maxjetflavor
{extra}"
            ))
            .expect("run card")
        };
        let source_for = |card: &RunCard| {
            compile_scale_source(
                &subprocesses,
                &m,
                &evaluated,
                card,
                None,
                true,
                ClosedForms::FixedBeams,
            )
        };
        let weights_for =
            |card: &RunCard| compile_configuration_weights(&subprocesses, &m, &evaluated, card);

        for (extra, by_amp2) in [
            ("  1 = sde_strategy\n", true),
            ("", true),
            ("  2 = sde_strategy\n", false),
        ] {
            let card = card_for(extra);
            let weights = weights_for(&card).expect("the configuration weights compile");
            assert_eq!(
                weights.is_none(),
                by_amp2,
                "card {extra:?}: the draw follows AMP2 exactly at sde_strategy = 1"
            );
            if let Some(sets) = &weights {
                assert_eq!(sets.len(), 1, "one channel set per subprocess");
                assert!(
                    !sets[0].configs.is_empty(),
                    "the channel set has configurations"
                );
            }
            let source = source_for(&card).expect("the clustering scale compiles");
            assert_eq!(
                source.weights_configurations_by_amp2(),
                by_amp2,
                "card {extra:?}: the scale source reports the rule the draw follows"
            );
            // The draw itself runs either way: the rule decides only which weight
            // it follows.
            assert!(source.draws_configuration(), "card {extra:?}");
        }

        // The parser refuses `tmin_for_channel` off its default; a deserialised
        // card has not been through it, and the weight rule refuses it again at
        // either `SDE_strategy`.
        assert!(RunCard::parse(
            "  0 = lpp1
  0 = lpp2
  250.0 = ebeam1
  250.0 = ebeam2
  10.0 = tmin_for_channel
"
        )
        .is_err());
        for sde in ["1", "2"] {
            let mut json = serde_json::to_value(card_for(&format!("  {sde} = sde_strategy\n")))
                .expect("a run card serialises");
            json["values"]["tmin_for_channel"] = serde_json::json!({ "Float": 0.1 });
            let card: RunCard = serde_json::from_value(json).expect("the card deserialises");
            assert_eq!(card.float("tmin_for_channel"), 0.1);
            assert!(
                matches!(
                    weights_for(&card),
                    Err(HadronicError::RunCard(
                        RunCardError::UnsupportedField { .. }
                    ))
                ),
                "sde_strategy = {sde} with tmin_for_channel set has no weight to draw by"
            );
            assert!(
                source_for(&card).is_err(),
                "sde_strategy = {sde}: the scale source refuses the same card"
            );
        }

        // A card that fixes every scale resolves to a constant before any event is
        // seen, so there is no configuration to draw whatever the two fields say.
        let fixed = RunCard::parse(
            "  0 = lpp1
  0 = lpp2
  250.0 = ebeam1
  250.0 = ebeam2
  True = fixed_ren_scale
  True = fixed_fac_scale1
  True = fixed_fac_scale2
  -1 = dynamical_scale_choice
  1 = sde_strategy
",
        )
        .expect("run card");
        assert!(!source_for(&fixed)
            .expect("a fixed prescription compiles")
            .draws_configuration());
    }

    /// The parallel channel integration reproduces the sequential one it replaced,
    /// point for point.
    ///
    /// A pool-size comparison cannot see this: an addressing error in the
    /// grid's substream is the same error on every thread, so both arms of a
    /// thread-count test agree on the wrong answer. What pins it is a sequential
    /// reference — one generator, consumed point by point, exactly as a serial
    /// integrator would — written out here rather than shared with the
    /// implementation, so the two cannot drift together.
    ///
    /// This covers the grid coordinates and the per-channel budgets. It says
    /// nothing about the *configuration-draw* substream: a fixed-beam `2 → 2`
    /// clusters to one scale whichever configuration is drawn, so the trailing
    /// uniform is inert here and both sides would agree however it were addressed.
    /// The proton path's `the_parallel_integration_reproduces_a_sequential_one`
    /// is where that stream carries weight.
    #[test]
    fn adapt_grids_reproduces_a_sequential_integration() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let sqrt_s = 500.0;
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let card = RunCard::parse(
            "  0 = lpp1\n  0 = lpp2\n  250.0 = ebeam1\n  250.0 = ebeam2\n\
             \x20 False = fixed_ren_scale\n  -1 = dynamical_scale_choice\n\
             \x20 4 = maxjetflavor\n",
        )
        .expect("run card");
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::massless(sqrt_s),
            masses,
            avg,
        );
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &m, &evaluated, &card)
            .expect("a fixed-beam card is never refused for the factorisation floor");
        integ.use_multichannel(&diagrams, &evaluated, 2_000, 3, 0x5EED_9C);

        let (seed, neval, niter) = (0x5EED_9D, 3_000, 4);
        let (got, _) = integ.adapt_grids(neval, niter, seed);

        let ndim = integ.channel_grid_ndim();
        let point_ndim = integ.point_ndim();
        let alphas = integ.channel_alphas();
        for (j, &alpha) in alphas.iter().enumerate() {
            let share = if alphas.len() == 1 {
                neval
            } else {
                channel_share(alpha, neval)
            };
            let mut grid = VegasGrid::new(ndim, VEGAS_NBINS, VEGAS_ALPHA_MAPPED);
            let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(CHANNEL_STREAM_BASE + j as u64);
            rng.set_word_pos(0);
            let mut scale_draw = SubStream::from_stream(seed, SCALE_DRAW_STREAM_BASE + j as u64);
            let mut point = vec![0.0; point_ndim];
            let (want_integral, n_j) = sequential_channel_reference(
                &mut grid,
                |u| {
                    point[..ndim].copy_from_slice(u);
                    scale_draw.fill_uniforms(&mut point[ndim..]);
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

    /// Two decay-chain lines that reach one ordered final state through different
    /// forced resonances give two subprocesses with different diagram content, and
    /// a fixed-energy `sde_strategy = 2` run must derive each one's channel-cut
    /// forests from its own diagrams.
    ///
    /// `z z` and `h z` (each Z and the Higgs decaying to `b b~`) share the
    /// ordered externals `e+ e- > b b~ b b~` and the initial-state average, so
    /// the card clears every refusal in front of the integrand; the first has
    /// t- and u-channel electron exchange, the second one s-channel configuration,
    /// and the diagrams of the pair together make more configurations than either
    /// subprocess has.
    #[test]
    fn fixed_energy_sde_strategy_two_draws_each_subprocess_from_its_own_forest() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let proc = parse_proc_card(
            "generate e+ e- > z z, z > b b~, z > b b~\n\
             add process e+ e- > h z, h > b b~, z > b b~",
            &ParsingOptions::default(),
        )
        .unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        assert_eq!(evals.len(), 2, "one subprocess per decay-chain line");
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let card = RunCard::parse(
            "  0 = lpp1\n  0 = lpp2\n  500.0 = ebeam1\n  500.0 = ebeam2\n\
             \x20 2 = sde_strategy\n",
        )
        .expect("run card");
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::massless(1000.0),
            masses,
            avg,
        );
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &m, &evaluated, &card)
            .expect("the card's scales compile");
        let forests = integ
            .config_weights
            .as_ref()
            .expect("sde_strategy 2 forests");
        assert_eq!(forests.len(), evals.len(), "one channel set per subprocess");
        for (set, eval) in forests.iter().zip(&evals) {
            assert_eq!(set.configs.len(), eval.n_configs());
        }
        integ.use_multichannel(&diagrams, &evaluated, 2_000, 2, 0x5EED_9C);
        let (grids, _) = integ.adapt_grids(1_000, 2, 0x5EED_9D);
        assert!(!grids.is_empty());
    }

    /// The channel-split integration is the same numbers at any pool size — the
    /// property the parallel CLI rests on, checked on the integrand rather than on
    /// a plain closure.
    ///
    /// `g g > g g` with a per-event renormalisation scale is the case a shared
    /// integrand would corrupt: every point moves the amplitude's constant pools,
    /// so two threads sharing one would read each other's coupling and return a
    /// wrong `|M|²` with no panic and no NaN. The trained grid edges are compared
    /// as well as the estimate, because a refinement fed differently-rounded
    /// histograms agrees on the first iteration and diverges after it.
    #[test]
    fn adapt_grids_does_not_depend_on_the_pool_size() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let sqrt_s = 500.0;
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let card = RunCard::parse(
            "  0 = lpp1\n  0 = lpp2\n  250.0 = ebeam1\n  250.0 = ebeam2\n\
             \x20 False = fixed_ren_scale\n  -1 = dynamical_scale_choice\n\
             \x20 4 = maxjetflavor\n",
        )
        .expect("run card");
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::massless(sqrt_s),
            masses,
            avg,
        );
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &m, &evaluated, &card)
            .expect("a fixed-beam card is never refused for the factorisation floor");
        integ.use_multichannel(&diagrams, &evaluated, 2_000, 3, 0x5EED_9A);

        let run = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            pool.install(|| integ.adapt_grids(4_000, 4, 0x5EED_9B))
        };
        let (one_channels, one) = run(1);
        let (many_channels, many) = run(8);

        assert_eq!(one.integral.to_bits(), many.integral.to_bits(), "integral");
        assert_eq!(one.std_dev.to_bits(), many.std_dev.to_bits(), "std_dev");
        assert!(one.integral > 0.0, "the test integrated nothing");
        assert_eq!(one_channels.len(), many_channels.len());
        for (j, (a, b)) in one_channels.iter().zip(&many_channels).enumerate() {
            assert_eq!(
                a.result.integral.to_bits(),
                b.result.integral.to_bits(),
                "channel {j} term"
            );
            for (dim, (ea, eb)) in a.grid.xi().iter().zip(b.grid.xi()).enumerate() {
                assert_eq!(ea, eb, "channel {j} grid edges of dim {dim}");
            }
        }
    }

    /// The factorisation floor is unreachable on fixed-energy beams, and a
    /// `scalefact` that would put a proton run entirely below it changes nothing
    /// here.
    ///
    /// `ScaleChoice::from_run_card` reads the floor's applicability off the card
    /// as `lpp != 0`, so a fixed-energy card gives `false` on both beams and
    /// `setclscales` short-circuits before the comparison — the refusal is never
    /// constructed. That argument is upstream of how a refusal is routed, which is
    /// why the routing carries an `unreachable!` rather than a branch; this is
    /// what would fail if the `beam_has_pdf` guard were dropped or inverted.
    ///
    /// It says nothing about proton runs.
    #[test]
    fn the_factorisation_floor_is_unreachable_on_fixed_beams() {
        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let sqrt_s = 500.0;
        let opts = ParsingOptions::default();
        let proc = parse_proc_card("generate g g > g g", &opts).unwrap();
        let sets = generate_from_proc_card(&proc, &m).unwrap();
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let diagrams: Vec<Diagram> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();

        // The same scalefact that leaves a proton run with no support above the
        // floor at all, with `μR` pinned to the card so the comparison is about
        // the factorisation scale alone: `scalefact` scales both, and a `μR` of
        // order 0.01 GeV would leave the strong coupling below its own table
        // long before any factorisation floor came into it.
        let card = RunCard::parse(
            "  0 = lpp1\n  0 = lpp2\n  250.0 = ebeam1\n  250.0 = ebeam2\n\
             \x20 True = fixed_ren_scale\n  91.188 = scale\n\
             \x20 False = fixed_fac_scale1\n  False = fixed_fac_scale2\n\
             \x20 -1 = dynamical_scale_choice\n  1e-4 = scalefact\n  4 = maxjetflavor\n",
        )
        .expect("run card");

        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let mut integ = FixedBeamIntegrand::new(
            bounds.iter().collect(),
            &cuts,
            FixedBeams::massless(sqrt_s),
            masses,
            avg,
        );
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &m, &evaluated, &card)
            .expect("a fixed-beam card is never refused for the factorisation floor");
        integ.use_multichannel(&diagrams, &evaluated, 512, 1, 0x5EED_C7);

        let mut stream = crate::phasespace::rng::SubStream::from_stream(0x00C2_C333, 3);
        let mut carried = 0usize;
        let draws = 200usize;
        for i in 0..draws {
            let u = stream.uniforms::<f64>(integ.point_ndim());
            if FixedBeamIntegrand::value_in_channel(&integ, i % integ.channel_count(), &u) > 0.0 {
                carried += 1;
            }
        }
        assert!(
            carried > 0,
            "no fixed-beam point carried weight, so the floor's absence was never exercised"
        );
        eprintln!(
            "factorisation floor: {carried} of {draws} fixed-beam points carry weight at \
             scalefact = 1e-4, where a proton run has no support above the floor"
        );
    }

    /// The per-event helicity and colour-flow draws must reproduce the diagonals
    /// they read — the property `SELECT_HEL` and `SELECT_COLOR` rest on, and the one
    /// a wrong accumulator or a mis-indexed draw would break while still returning
    /// perfectly plausible labels.
    #[test]
    fn selected_helicity_and_flow_frequencies_follow_the_diagonals() {
        use crate::phasespace::rng::SubStream;

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let sqrt_s = 500.0;
        let (evals, cuts, masses, avg) = colored_2to2_case(&m, &evaluated, sqrt_s);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
        let integ = FixedBeamIntegrand::new(amps, &cuts, FixedBeams::massless(sqrt_s), masses, avg);

        // One ordinary phase-space point of the flat map.
        let u: Vec<f64> = (0..integ.point_ndim())
            .map(|k| 0.11 + 0.07 * (k as f64 % 7.0))
            .collect();
        let mut momenta = Vec::new();
        let value = integ.event_in_channel(0, &u, &mut momenta);
        assert!(value > 0.0, "the probe point must pass the cuts");

        // The diagonals the draws are supposed to follow, taken directly.
        let eval = bounds[0].evaluator();
        let mut scratch = bounds[0].scratch_space();
        let mut ext = integ.incoming().to_vec();
        ext.extend_from_slice(&momenta);
        let mut hel_m2 = vec![0.0; eval.helicities().len()];
        let mut amp2 = vec![0.0; eval.n_configs()];
        let mut jamp2 = vec![0.0; eval.n_flows()];
        bounds[0].eval_hel_m2(&ext, &mut scratch, &mut hel_m2);
        bounds[0].eval_amp2(&ext, &mut scratch, &mut amp2);
        bounds[0].eval_jamp2(&ext, &mut scratch, &mut jamp2);
        assert!(
            eval.n_flows() > 1,
            "a single flow makes the colour draw vacuous"
        );
        assert!(
            eval.n_configs() > 1,
            "a single configuration makes the conditioning vacuous"
        );

        // The colour law the draw is supposed to follow, composed here rather than
        // read off one accumulator: the configuration share times that
        // configuration's own admitted-flow share.
        let flow_law = {
            let total: f64 = amp2.iter().sum();
            let mut p = vec![0.0; jamp2.len()];
            for (c, &w) in amp2.iter().enumerate() {
                let reached = eval.config_flows(c);
                let masked: Vec<f64> = jamp2
                    .iter()
                    .zip(reached)
                    .map(|(&j, &ok)| if ok { j } else { 0.0 })
                    .collect();
                // `select_flow_reached_by` drops a mask that carries no probability.
                let admitted: f64 = masked.iter().sum();
                let (weights, norm) = if admitted > 0.0 {
                    (&masked, admitted)
                } else {
                    (&jamp2, jamp2.iter().sum::<f64>())
                };
                for (acc, &j) in p.iter_mut().zip(weights.iter()) {
                    *acc += (w / total) * (j / norm);
                }
            }
            p
        };
        assert!(
            hel_m2.iter().filter(|&&w| w > 0.0).count() > 1,
            "a single contributing helicity makes the helicity draw vacuous"
        );

        let n = 200_000;
        let mut hel_counts = vec![0usize; hel_m2.len()];
        let mut flow_counts = vec![0usize; jamp2.len()];
        let mut s = SubStream::from_stream(0x5E1E_C701, 4);
        for _ in 0..n {
            let sel = integ
                .select_event(
                    &momenta,
                    0,
                    &u,
                    [
                        s.next_uniform::<f64>(),
                        s.next_uniform::<f64>(),
                        s.next_uniform::<f64>(),
                        s.next_uniform::<f64>(),
                    ],
                )
                .expect("a point with weight carries labels");
            let c = eval
                .helicities()
                .iter()
                .position(|h| h.as_slice() == sel.helicity.as_slice())
                .expect("a selected helicity is one of the combinations");
            hel_counts[c] += 1;
            flow_counts[sel.flow] += 1;
        }

        let check = |counts: &[usize], weights: &[f64], what: &str| {
            let total: f64 = weights.iter().sum();
            for (i, (&c, &w)) in counts.iter().zip(weights).enumerate() {
                let p = w / total;
                let f = c as f64 / n as f64;
                let sigma = (p * (1.0 - p) / n as f64).sqrt();
                assert!(
                    (f - p).abs() <= 5.0 * sigma + 1e-12,
                    "{what} {i}: frequency {f:.5} vs {p:.5} (5σ = {:.5})",
                    5.0 * sigma
                );
            }
        };
        check(&hel_counts, &hel_m2, "helicity");
        check(&flow_counts, &flow_law, "flow");
    }

    /// Selection must be provably neutral, not neutral by construction: the same
    /// accept/reject pass, driven from the same RNG, must produce bit-for-bit the
    /// same trials, the same accepted points and the same cross section whether or
    /// not every accepted event is labelled along the way.
    ///
    /// This fires on the two ways a selection can leak — consuming from the
    /// sampling stream, and leaving the amplitude's per-event state (its coupling,
    /// its scratch) different from how the integrand left it.
    #[test]
    fn labelling_events_moves_neither_the_trials_nor_the_cross_section() {
        use crate::phasespace::rng::SubStream;
        use crate::unweight::Unweighter;

        let m = model();
        let evaluated = EvaluatedModel::from_model(m.clone());
        let sqrt_s = 500.0;
        let (evals, cuts, masses, avg) = colored_2to2_case(&m, &evaluated, sqrt_s);
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
        let mut integ =
            FixedBeamIntegrand::new(amps, &cuts, FixedBeams::massless(sqrt_s), masses, avg);
        let card = parse_proc_card("generate u u~ > u u~", &ParsingOptions::default()).unwrap();
        let diagrams: Vec<Diagram> = generate_from_proc_card(&card, &m)
            .unwrap()
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        integ.use_multichannel(&diagrams, &evaluated, 5_000, 4, 0x5EED_0);

        let (channels, _) = integ.adapt_grids(4_000, 3, 0x5EED);
        let build = || {
            Unweighter::scan(
                &integ,
                channels.iter().map(|c| (&c.grid, 20_000)),
                0x5CA7_0FF1,
            )
        };

        let mut labelled = build();
        let mut plain = build();
        let mut rng_a = rand_chacha::ChaCha8Rng::seed_from_u64(0xE7E7);
        let mut rng_b = rand_chacha::ChaCha8Rng::seed_from_u64(0xE7E7);
        // The labels ride on their own stream, the discipline a generator follows.
        let mut labels = SubStream::from_stream(0x5E1E_C702, 4);
        let mut momenta = Vec::new();
        let mut seen_helicities = std::collections::BTreeSet::new();
        let mut seen_flows = std::collections::BTreeSet::new();

        for _ in 0..20_000 {
            let a = labelled.trial(&integ, &mut rng_a);
            let b = plain.trial(&integ, &mut rng_b);
            match (&a, &b) {
                (Some(x), Some(y)) => {
                    assert_eq!(x.channel, y.channel);
                    assert_eq!(x.u, y.u);
                    assert_eq!(x.weight, y.weight);
                }
                (None, None) => {}
                _ => panic!("labelling changed which trials were accepted"),
            }
            if let Some(point) = a {
                integ.event_in_channel(point.channel, &point.u, &mut momenta);
                let sel = integ
                    .select_event(
                        &momenta,
                        point.channel,
                        &point.u,
                        [
                            labels.next_uniform::<f64>(),
                            labels.next_uniform::<f64>(),
                            labels.next_uniform::<f64>(),
                            labels.next_uniform::<f64>(),
                        ],
                    )
                    .expect("an accepted point carries labels");
                seen_helicities.insert(sel.helicity.clone());
                seen_flows.insert(sel.flow);
            }
        }

        let (sa, sb) = (labelled.stats(), plain.stats());
        assert_eq!(sa.trials, sb.trials);
        assert_eq!(sa.accepted, sb.accepted);
        assert_eq!(sa.ratio_sum, sb.ratio_sum, "the weight sum moved");
        assert_eq!(
            labelled.sigma_from_events(),
            plain.sigma_from_events(),
            "labelling moved the cross section"
        );
        assert!(
            sa.accepted > 100,
            "too few events for the check to mean much"
        );
        // A run that only ever produced one label would satisfy the above
        // vacuously. Only the helicities carry that check: conditioning the colour
        // draw on the integration configuration puts 99.96% of this process's
        // events on one flow, so a sample of this size seeing a single flow is the
        // rule working rather than a dead label — the law itself is checked at
        // 200k draws by `selected_helicity_and_flow_frequencies_follow_the_diagonals`.
        assert!(seen_helicities.len() > 1);
        assert!(!seen_flows.is_empty());
    }

    /// Replaying banked channel weights must rebuild the *same* integrand, not a
    /// similar one: a sampling phase draws against grids trained on it, and `αⱼ`
    /// enters every channel's weight. Bit-for-bit is the right bar — anything
    /// looser would let a re-survey pass while the grids no longer fit.
    #[test]
    fn banked_channel_weights_rebuild_the_integrand_bit_for_bit() {
        // A resonant multi-channel process, so the adaptation converges somewhere
        // far from uniform. On a two-channel process it converges *to* uniform,
        // where `αⱼ` cancels between a channel's weight and the mixture density and
        // the comparison below cannot see whether the weights were installed at all.
        let (m, evaluated, sets, diagrams) = fixed_energy_case("e+ e- > ta+ ta- h");
        let evals = compile_subprocesses(&sets, &m, &evaluated).unwrap();
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let legs = process_external_legs(rep, &m, &evaluated);
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &m, &evaluated);
        let build = || {
            let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
            FixedBeamIntegrand::new(
                amps,
                &cuts,
                FixedBeams::massless(500.0),
                masses.clone(),
                avg,
            )
        };

        let mut adapted = build();
        adapted
            .use_multichannel(&diagrams, &evaluated, 3_000, 4, 0x5EED_A)
            .expect("channels");
        let alphas = adapted.channel_alphas();
        let uniform = 1.0 / alphas.len() as f64;
        assert!(
            alphas.iter().any(|a| (a - uniform).abs() > 0.05),
            "the adaptation left the weights uniform ({alphas:?}), where they cancel out of the \
             mixture and the comparison below would be blind to them"
        );

        let mut replayed = build();
        replayed
            .use_multichannel_with_alphas(&diagrams, &evaluated, &alphas)
            .expect("channels")
            .expect("one weight per channel");

        assert_eq!(replayed.channel_count(), adapted.channel_count());
        assert_eq!(replayed.channel_grid_ndim(), adapted.channel_grid_ndim());
        let ndim = adapted.point_ndim();
        let mut compared = 0;
        for channel in 0..adapted.channel_count() {
            for step in 1..=7 {
                let u: Vec<f64> = (0..ndim)
                    .map(|d| ((step * (d + 3) + channel) % 9) as f64 / 10.0 + 0.05)
                    .collect();
                let a = adapted.value_in_channel(channel, &u);
                let b = replayed.value_in_channel(channel, &u);
                assert_eq!(
                    a.to_bits(),
                    b.to_bits(),
                    "channel {channel} at {u:?}: {a} vs {b}"
                );
                compared += usize::from(a > 0.0);
            }
        }
        assert!(
            compared > 0,
            "every probe was cut away, so nothing was compared"
        );

        // The comparison above is only evidence if the weights reach the mixture:
        // installing different ones has to move the same probes.
        let mut skewed = build();
        let mut other = vec![0.1 / (alphas.len() - 1) as f64; alphas.len()];
        other[0] = 0.9;
        skewed
            .use_multichannel_with_alphas(&diagrams, &evaluated, &other)
            .expect("channels")
            .expect("one weight per channel");
        let mut moved = 0;
        for channel in 0..adapted.channel_count() {
            for step in 1..=7 {
                let u: Vec<f64> = (0..ndim)
                    .map(|d| ((step * (d + 3) + channel) % 9) as f64 / 10.0 + 0.05)
                    .collect();
                let a = adapted.value_in_channel(channel, &u);
                moved += usize::from(a.to_bits() != skewed.value_in_channel(channel, &u).to_bits());
            }
        }
        assert!(
            moved > 0,
            "the selection weights are not reaching the mixture, so replaying them proves nothing"
        );

        // A weight list of the wrong length is what a proc card for a different
        // process looks like from here, and is reported rather than installed.
        let mut wrong = build();
        let short = &alphas[..alphas.len() - 1];
        assert_eq!(
            wrong.use_multichannel_with_alphas(&diagrams, &evaluated, short),
            Some(Err(diagrams.len()))
        );
    }

    /// Two beams of unequal mass, the configuration `p3 r3` collides in: the
    /// integrand's own beams are on their own mass shells, sum to the invariant
    /// at rest, and are the same `√ŝ` the outgoing map is built on — so the
    /// external set the amplitude sees conserves four-momentum.
    ///
    /// Under a light-cone construction at `√ŝ/2` the incoming energy would be the
    /// run card's `E₁ + E₂` while the outgoing state summed to `√ŝ`, and the two
    /// differ here by 7.3 MeV.
    #[test]
    fn the_integrands_beams_and_its_outgoing_map_share_one_invariant() {
        let legs = [
            ExternalLeg::incoming(9_000_051, 60.0),
            ExternalLeg::incoming(9_000_052, 70.0),
            ExternalLeg::outgoing(9_000_051, 60.0),
            ExternalLeg::outgoing(9_000_052, 70.0),
        ];
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let final_masses = vec![60.0, 70.0];
        let beams = FixedBeams::new([250.0, 250.0], [60.0, 70.0]);
        assert!((beams.sqrt_s() - 499.99275).abs() < 5e-6);
        let integ = FixedBeamIntegrand::new(Vec::new(), &cuts, beams, final_masses.clone(), 1.0);

        let &[a, b] = integ.incoming() else {
            panic!("two beams");
        };
        assert!((a.m2() - 3600.0).abs() < 1e-6, "beam 0 off its mass shell");
        assert!((b.m2() - 4900.0).abs() < 1e-6, "beam 1 off its mass shell");

        let map = RamboChannel::new(beams.sqrt_s(), final_masses);
        let u: Vec<f64> = (0..map.ndim())
            .map(|i| 0.13 + 0.0731 * (i as f64 % 11.0))
            .map(|x| x - x.floor())
            .collect();
        let out = map.sample(&u).momenta;
        let total = out.iter().fold(a + b, |acc, p| acc - *p);
        assert!(
            total.e().abs() < 1e-9 && total.pz().abs() < 1e-9,
            "the external set does not conserve four-momentum: {total:?}"
        );
    }

    /// The flux is the Møller invariant `2λ^{1/2}(ŝ, m_a², m_b²)`, which is `2ŝ`
    /// for massless beams and 3.46% *below* it for two 60/70 GeV beams at
    /// 250 + 250 — a deficit of `(m_a² + m_b²)/ŝ` to leading order, which a
    /// massless flux would take straight off the cross section.
    #[test]
    fn the_prefactor_carries_the_moller_flux() {
        let legs = [
            ExternalLeg::incoming(9_000_051, 60.0),
            ExternalLeg::incoming(9_000_052, 70.0),
            ExternalLeg::outgoing(9_000_051, 60.0),
            ExternalLeg::outgoing(9_000_052, 70.0),
        ];
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let masses = vec![60.0, 70.0];

        let massless = FixedBeams::massless(500.0);
        assert_eq!(massless.inverse_flux(), 1.0 / (2.0 * 500.0 * 500.0));
        let flat =
            FixedBeamIntegrand::new(Vec::new(), &cuts, massless, masses.clone(), 1.0).prefactor();
        assert_eq!(flat, 1.0 / (2.0 * 500.0 * 500.0) * (2.0 * PI).powi(4 - 6));

        let on_shell = FixedBeams::new([250.0, 250.0], [60.0, 70.0]);
        let [a, _] = on_shell.momenta();
        // F = 4 |p*| sqrt(s-hat), the third form of the same invariant.
        let expected = 1.0 / (4.0 * a.pz() * on_shell.sqrt_s());
        assert!((on_shell.inverse_flux() / expected - 1.0).abs() < 1e-12);
        let ratio = (1.0 / on_shell.inverse_flux()) / (2.0 * on_shell.sqrt_s().powi(2));
        assert!((ratio - 0.965414).abs() < 1e-6, "flux ratio {ratio}");
        // Leading order in m²/ŝ, the form the deficit takes on a row that escapes
        // the convention by scale alone.
        let leading = (60.0f64.powi(2) + 70.0f64.powi(2)) / on_shell.sqrt_s().powi(2);
        assert!(((1.0 - ratio) / leading - 1.0).abs() < 0.02);
    }

    /// The cut filter reads the laboratory frame, which the beams' own boost
    /// separates from the partonic centre of mass whenever they carry unequal
    /// mass: a leg at centre-of-mass rapidity `−0.998` sits at `−0.9926` in the
    /// laboratory and passes an `|y| ≤ 1` cut, while its mirror at `+0.998` sits
    /// at `+1.0034` and does not. Without the shift both verdicts are the same.
    #[test]
    fn the_cut_filter_reads_the_laboratory_rapidity() {
        let legs = [
            ExternalLeg::incoming(9_000_051, 60.0),
            ExternalLeg::incoming(9_000_052, 70.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
        ];
        let card = RunCard::parse(
            "  0 = lpp1\n  0 = lpp2\n  250.0 = ebeam1\n  250.0 = ebeam2\n  1.0 = etal\n",
        )
        .unwrap();
        let cuts = Cuts::compile(&card, &legs).unwrap();
        let beams = FixedBeams::new([250.0, 250.0], [60.0, 70.0]);
        let y_cm = beams.lab_beta().atanh();
        assert!((y_cm - 5.386e-3).abs() < 1e-6, "beam rapidity {y_cm}");
        let integ = FixedBeamIntegrand::new(Vec::new(), &cuts, beams, vec![0.0, 0.0], 1.0);
        // Both legs at one rapidity, separated in azimuth so no pair cut fires:
        // the boost then moves the whole final state the same way.
        let leg = |y: f64, phi: f64| {
            let pt = 100.0;
            V::new(pt * y.cosh(), pt * phi.cos(), pt * phi.sin(), pt * y.sinh())
        };
        let &[a, b] = integ.incoming() else {
            panic!("two beams");
        };
        for (y, lab_pass) in [(-0.998, true), (0.998, false)] {
            let ext = vec![a, b, leg(y, 0.0), leg(y, PI / 2.0)];
            assert_eq!(
                integ.passes_cuts(&ext),
                lab_pass,
                "a leg at centre-of-mass rapidity {y} is at {} in the laboratory",
                y + y_cm
            );
            // The same configuration read without the boost is accepted either way,
            // so the verdict above is the shift and not the cut.
            assert!(cuts.pass(&ext));
        }
    }
}

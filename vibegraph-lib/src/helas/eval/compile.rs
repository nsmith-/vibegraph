//! Compilation: DiagramSet + UFOModel → a card-independent [`AmplitudeEvaluator`].
//!
//! This module orchestrates the compile-time phase of amplitude evaluation:
//! - pass 1+2: root each `DiagramView` into a [`DiagramEval`] (topology + Lorentz
//!   structures, still model-bound; see `root_diagram` / `root_lorentz`),
//! - pass 3a: [`lower`] inlines every diagram into one whole-amplitude `Ast<Sym>`,
//! - pass 3b: [`Folded::build`] interns the constants into a card-independent skeleton.
//!
//! The result is independent of both the parameter card and the scalar field `F`.
//! Resolving a card (and choosing `F`) happens in
//! [`BoundAmplitude::bind`](super::run::BoundAmplitude::bind), which produces the
//! runtime [`BoundAmplitude`].

use std::collections::HashMap;
use std::sync::OnceLock;

use num_rational::Ratio;
use rand::rngs::StdRng;
use rand::SeedableRng;
use tracing::{debug, info, info_span, trace};

use crate::diagrams::squared::SquaredOrders;
use crate::diagrams::{Diagram, DiagramSet};
use crate::helas::color::flow_tags::{
    color_flow_tags, select_flow, select_flow_reached_by, ColorFlowTags, LeadingColorFlows,
    LegColor,
};
use crate::helas::color::{
    colorize_process, ColorBasis, ColorCorrelationError, ColorCorrelations, ImmutableString,
};
use crate::helas::repr::color::ColorRep;
use crate::helas::repr::lorentz::LorentzVector;
use crate::phasespace::rambo_massive;
use crate::select::select_index;
use crate::ufo::particles::ParticleId;
use crate::ufo::{EvaluatedModel, UFOModel};

use super::error::{EvalError, SpinLine};
use super::fold::{Folded, OperandFilter};
use super::lower;
use super::root_diagram::{compile_single_diagram, DiagramEval};
use super::run::BoundAmplitude;
use super::spin_correlation::{SpinCorrelatedLeg, SpinCorrelationError};

/// What one colour flow is made of, as a structural key: per contribution to its
/// JAMP, the `(diagram, colour-index chain, power of Nc, |rational coefficient|)`,
/// sorted so the key does not depend on the order the contributions were collected.
///
/// The coefficient's **sign and its `i` phase are deliberately excluded**. Charge
/// conjugation flips a contribution's sign — `T^a → −T^{aᵀ}` puts a `(−1)ⁿ` on a
/// diagram with `n` gluon vertices — so two subprocesses that are each other's
/// conjugate carry the same flows with some signs flipped. What identifies a flow
/// across such a pair is which diagram lands on it at which power of `Nc`, and that
/// phase does not move it.
pub(crate) type FlowFingerprint = Vec<(usize, Vec<u8>, i32, Ratio<i64>)>;

/// Compiled amplitude evaluator for a whole process (card- and `F`-independent).
///
/// Built once into a [`Folded`] skeleton (pass 1+2 rooting → `lower` → `fold`).
/// [`BoundAmplitude::bind`](super::run::BoundAmplitude::bind) resolves a
/// `&EvaluatedModel` at a chosen scalar precision `F` into a runtime
/// [`BoundAmplitude`], so the same evaluator works with any
/// parameter card and any precision.
#[derive(Debug)]
pub struct AmplitudeEvaluator {
    /// Folded whole-amplitude AST + constant-pool specs.
    folded: Folded,
    /// Helicity-expanded arena (every combination baked in under an `Op::Hels` root,
    /// hash-consed across combinations), built on first use — `eval_m2` is its only
    /// consumer, so compile-only and single-helicity users never pay the expansion.
    /// Shares the numeric pools with `folded`, so one `bind` serves both.
    folded_hel: OnceLock<Folded>,
    /// Number of external particles
    n_ext: usize,
    /// Number of incoming external particles
    n_in: usize,
    /// Number of diagrams folded into the amplitude
    n_diagrams: usize,
    /// External particle ids in process order (incoming first, then outgoing)
    ext_particle_ids: Vec<ParticleId>,
    /// All valid helicity combinations (precomputed)
    helicities: Vec<Vec<i32>>,
    /// Per external leg, the helicities a polarized leg is restricted to, or
    /// `None` for a leg summed over all its states.
    polarizations: Vec<Option<Vec<i32>>>,
    /// Number of color flows (NCOLOR): the JAMP count. `1` for color-free and
    /// single-color-structure processes.
    n_flows: usize,
    /// Exact color-factor matrix `CF_{ij}` (row-major, `cf_matrix[i*n_flows + j]`),
    /// evaluated at `Nc = 3`.
    cf_matrix: Vec<Ratio<i64>>,
    /// Per flow, the reduced colour structure that is its basis key.
    flow_structures: Vec<ImmutableString>,
    /// The squared-order split of the JAMPs, when the subprocess's squared-order
    /// selection keeps some interference terms out of |M|²; `None` when |M|² is
    /// the whole amplitude squared.
    split: Option<OrderSplit>,
    /// Per JAMP of the compiled root, its `(order class, colour flow)`: one per
    /// flow, class 0, without a split.
    jamp_slots: Vec<(usize, usize)>,
    /// The weights `|M|²` contracts the root's JAMPs with (row-major over
    /// `jamp_slots`): `CF` of the two JAMPs' flows where the squared-order
    /// selection keeps their classes' term, zero where it does not. Without a
    /// split it is `cf_matrix`. `BoundAmplitude::bind` resolves it to the scalar
    /// field.
    jamp_cf: Vec<Ratio<i64>>,
    /// Per colour flow `i`, the JAMP pairs `(x, y)` of that flow whose classes'
    /// term is selected: MadGraph's `JAMP2(i) = Σ_{M,N} |Re JAMP(i,M)·JAMP(i,N)*|`
    /// over the selected class pairs. Empty without a split.
    jamp2_pairs: Vec<Jamp2Pair>,
    /// The colour rep and direction of every external leg, in process order — the
    /// legs `color_flow_tags` was derived and checked against.
    leg_colors: Vec<LegColor>,
    /// Per flow, a sorted fingerprint of the contributions summing into its JAMP.
    /// See [`Self::flow_fingerprints`].
    flow_fingerprints: Vec<FlowFingerprint>,
    /// Per-flow Les Houches `(color, anticolor)` line labels for every external leg,
    /// derived from the same basis keys the flows are indexed by.
    color_flow_tags: ColorFlowTags,
    /// Which flows each diagram reaches at leading order in `Nc` (MadGraph's
    /// `ICOLAMP`), read off the same basis as the flow tags.
    leading_color_flows: LeadingColorFlows,
    /// The diagram behind each `(diagram, color chain)` amplitude of every
    /// integration configuration, flattened in the layout `config_spans` describes.
    /// Indexes [`Self::leading_color_flows`].
    config_amp_diagrams: Vec<usize>,
    /// How many `(diagram, color chain)` amplitudes each configuration owns, one
    /// entry per configuration; the sum is the width of the compiled program's
    /// configuration-amplitude row.
    config_spans: Vec<usize>,
    /// Per position of the configuration-amplitude row, the configuration whose
    /// last amplitude it is, or [`u32::MAX`] where the configuration goes on:
    /// `config_spans` as the flat row's `AMP2` read-out walks it.
    config_ends: Vec<u32>,
    /// Which colour flows each configuration admits — the union of its member
    /// diagrams' rows of [`Self::leading_color_flows`], configuration-major with
    /// `n_flows` entries each (MadGraph's `ICOLAMP` column).
    config_flows: Vec<bool>,
    /// Set by [`prune_zero_helicities`](Self::prune_zero_helicities) once it has
    /// actually dropped combinations. `eval_m2` on a pruned evaluator only sums the
    /// survivors, so it is correct only under that method's kinematic contract
    /// (partonic-CM momenta, beams along ±z) — see [`Self::is_pruned`].
    pruned: bool,
    /// The set's [`DiagramSet::madgraph_symmetry`]: MadGraph's identical-particle
    /// factor where the set holds its single pairing of identical particles across
    /// decays, `None` for the full final state's.
    madgraph_symmetry: Option<f64>,
}

impl AmplitudeEvaluator {
    /// Compile from a DiagramSet + UFO model (symbolic, no param card needed).
    pub fn compile(set: &DiagramSet, model: &UFOModel) -> Result<Self, EvalError> {
        let subprocess = format!(
            "{} > {}",
            set.particles_in.join(" "),
            set.particles_out.join(" ")
        );
        let _span = info_span!("compile", process = %subprocess).entered();
        let started = std::time::Instant::now();
        let ext_particle_ids = external_particle_ids(set, model)?;
        refuse_unsupported_spins(set, model, &ext_particle_ids)?;

        // Pass C: factorize color into a basis of flows + the exact CF matrix. Each
        // contribution names an amplitude by `(diagram, color-index chain)`.
        let basis = colorize_process(model, &set.diagrams)?;
        let n_flows = basis.ncolor();
        info!("{n_flows} colour flows, CF matrix {n_flows}×{n_flows}");
        report_cf_matrix(n_flows, &basis.cf_matrix);

        let evals = root_amplitudes(&basis, set, model)?;
        let n_ext = ext_particle_ids.len();

        // Compile phase should preserve process external-leg count consistency.
        if let Some(eval) = evals.values().next() {
            if eval.n_ext != n_ext {
                return Err(EvalError::TopologyError(format!(
                    "process has {n_ext}, AST has {}",
                    eval.n_ext
                )));
            }
        }

        let polarizations = set.polarizations.clone();
        let helicity_states = helicity_states(model, &ext_particle_ids, &polarizations)?;
        let helicities = cartesian_helicity_product(&helicity_states);

        // Pass 3: inline the color-factorized diagrams into one whole-amplitude AST
        // (one JAMP per flow under a `Flows` root, or a single scalar root when
        // `NCOLOR = 1`), then intern the constants into the folded skeleton. The
        // configuration amplitudes ride under the same root.
        let n_diagrams = set.diagrams.len();
        let Configurations {
            members: config_members,
            amp_diagrams: config_amp_diagrams,
            amps: configs,
        } = Configurations::group(set, model, &evals);
        let config_spans: Vec<usize> = configs.iter().map(Vec::len).collect();
        let config_ends = config_ends(&config_spans);
        let split = OrderSplit::of(set, model);
        let (lowered, jamp_slots) = lower::lower_flows(
            &basis,
            &evals,
            &configs,
            split.as_ref().map(|s| &s.class_of[..]),
        );
        let symbolic = lower::optimize(lowered);
        let (jamp_cf, jamp2_pairs) = match &split {
            None => (basis.cf_matrix.clone(), Vec::new()),
            Some(split) => split.weights(&basis.cf_matrix, n_flows, &jamp_slots),
        };
        if let Some(split) = &split {
            info!(
                "{}: |M|² split into {} coupling-order classes ({} JAMPs), {} of {} class \
                 pairs selected",
                split.selection,
                split.classes.len(),
                jamp_slots.len(),
                split.selected.iter().filter(|&&s| s).count(),
                split.selected.len()
            );
        }
        let folded = Folded::build(&symbolic);
        let program = folded.program();
        info!("compiled evaluator: {} ops", program.instrs.len());
        debug!(
            arena_nodes = folded.ast.len(),
            arena_slots = program.arena_sizes.iter().sum::<u32>(),
            amplitudes = evals.len(),
            configurations = configs.len(),
            helicities = helicities.len(),
            "compiled program"
        );

        // Read each flow's basis key back as color lines, giving the Les Houches
        // `(color, anticolor)` labels an event record carries per leg.
        let n_in = set.particles_in.len();
        let leg_colors = leg_colors(model, &ext_particle_ids, n_in)?;
        let color_flow_tags = color_flow_tags(&basis, &leg_colors)?;
        report_flow_tags(&color_flow_tags);
        let leading_color_flows = LeadingColorFlows::of(&basis, n_diagrams);
        let config_flows = config_flow_masks(&config_members, &leading_color_flows, n_flows);
        let flow_fingerprints = flow_fingerprints(&basis);

        debug!("compiled in {:.3} s", started.elapsed().as_secs_f64());

        Ok(Self {
            folded,
            folded_hel: OnceLock::new(),
            n_ext,
            n_in,
            n_diagrams,
            ext_particle_ids,
            helicities,
            polarizations,
            n_flows,
            cf_matrix: basis.cf_matrix,
            flow_structures: basis.elements.into_iter().map(|e| e.structure).collect(),
            split,
            jamp_slots,
            jamp_cf,
            jamp2_pairs,
            leg_colors,
            flow_fingerprints,
            color_flow_tags,
            leading_color_flows,
            config_amp_diagrams,
            config_spans,
            config_ends,
            config_flows,
            pruned: false,
            madgraph_symmetry: set.madgraph_symmetry,
        })
    }

    /// MadGraph's identical-particle factor `1 / identical_decay_chain_factor` where
    /// the compiled set holds its single pairing of identical particles across decays
    /// ([`DiagramSet::madgraph_symmetry`]); `None` where the full final state's
    /// `1/Π_s n_s!` applies.
    pub fn madgraph_symmetry(&self) -> Option<f64> {
        self.madgraph_symmetry
    }

    /// The folded whole-amplitude skeleton (arena + pool specs).
    pub(super) fn folded(&self) -> &Folded {
        &self.folded
    }

    /// The helicity-expanded skeleton (see [`Folded::expand_helicities`]), built on
    /// first use and cached.
    pub(super) fn folded_hel(&self) -> &Folded {
        self.folded_hel
            .get_or_init(|| self.folded.expand_helicities(&self.helicities))
    }

    /// Return the number of external legs.
    pub fn n_ext(&self) -> usize {
        self.n_ext
    }

    /// Return the number of incoming external legs.
    pub fn n_in(&self) -> usize {
        self.n_in
    }

    /// Return external particle ids in process order (incoming, then outgoing).
    pub fn external_particles(&self) -> &[ParticleId] {
        &self.ext_particle_ids
    }

    /// Return the number of compiled diagrams.
    pub fn n_diagrams(&self) -> usize {
        self.n_diagrams
    }

    /// Return the valid helicity combinations.
    pub fn helicities(&self) -> &[Vec<i32>] {
        &self.helicities
    }

    /// Per external leg in process order, the helicities a polarized leg is
    /// restricted to, or `None` for a leg summed over all its states.
    ///
    /// A polarized squared amplitude is not Lorentz invariant: it is the value
    /// in the frame the momenta are given in, which for every caller here is
    /// the partonic centre-of-mass frame, MadGraph's default `me_frame`.
    pub fn polarizations(&self) -> &[Option<Vec<i32>>] {
        &self.polarizations
    }

    /// Whether any leg is polarized.
    pub fn is_polarized(&self) -> bool {
        self.polarizations.iter().any(Option::is_some)
    }

    /// The helicity combination drawn with probability
    /// `|M_c(p)|² / Σ_d |M_d(p)|²` from a uniform variate `u ∈ [0, 1)`, off the
    /// per-combination diagonal
    /// [`BoundAmplitude::eval_hel_m2`](super::run::BoundAmplitude::eval_hel_m2)
    /// fills: the combination and its entry in `hel_m2`, or `None` when the
    /// weights carry no probability.
    ///
    /// This is MadGraph's `SELECT_HEL`: a categorical draw that fills in an event
    /// record's helicities once a phase-space point has been accepted. It has no
    /// effect on the cross section, which sums over the combinations.
    pub(crate) fn select_helicity(&self, hel_m2: &[f64], u: f64) -> Option<(&[i32], f64)> {
        // Asserted rather than debug-asserted: a short weight vector would draw from
        // a prefix of the combinations and return a helicity that looks valid, which
        // nothing downstream can detect.
        assert_eq!(
            hel_m2.len(),
            self.helicities.len(),
            "helicity weights must cover the surviving combinations"
        );
        let c = if self.is_signed() {
            // MadGraph draws `∝ DABS(TS(I))` (`matrix_madevent_group_v4.inc:198-207`),
            // the only distribution a signed per-combination |M_c|² defines.
            let moduli: Vec<f64> = hel_m2.iter().map(|t| t.abs()).collect();
            select_index(&moduli, u)?
        } else {
            select_index(hel_m2, u)?
        };
        Some((self.helicities[c].as_slice(), hel_m2[c]))
    }

    /// The colour flow an accepted event is written with, and the configuration it
    /// was drawn in, from two uniform variates — MadEvent's `SELECT_COLOR`.
    ///
    /// `u[0]` draws the integration configuration `∝ amp2[c]`, and `u[1]` then
    /// draws the flow `∝ JAMP2(i)` over the flows *that configuration reaches at
    /// leading colour* — the union of its members' `ICOLAMP` rows. Both steps are
    /// selections: the cross section sums over configurations and over flows, and
    /// this reads accumulators that decomposition already contains.
    ///
    /// The configuration is drawn rather than taken from the sampler's channel
    /// because MadEvent's is not a sampling label either: under single-diagram
    /// enhancement configuration `j`'s integrand carries `AMP2_j / Σ_i AMP2_i`, so
    /// the configurations of the events a run writes follow that share whatever the
    /// sampler did. Conditioning on our own sampled channel instead is measurably
    /// not the same thing: for a process whose propagators are all massless the
    /// per-diagram channel maps degenerate onto one another, so the channel index
    /// carries no information about which diagram produced the point.
    ///
    /// The configurations are MadGraph's own: [`config_groups`] merges the diagrams
    /// its channel mapping calls one topology, and each group's amplitudes are summed
    /// coherently into one accumulator
    /// ([`BoundAmplitude::eval_amp2`](super::run::BoundAmplitude::eval_amp2)). What
    /// `amp2` carries is the caller's choice of MadEvent's channel weight: the
    /// amplitude share under the default integration strategy, or, at the run card's
    /// `sde_strategy = 2`, the configuration's propagator product `GET_CHANNEL_CUT`
    /// in its place, which carries no coupling and no amplitude at all.
    ///
    /// The configuration is MadEvent's `ICONFIG` for the record: besides masking
    /// the flow draw, it is the diagram whose s-channel propagators `addmothers`
    /// writes as intermediate records, so an event's colour flow and its
    /// resonance structure come from the same configuration.
    ///
    /// `clustered` is the configuration a matched run's clustering chose
    /// (`igraphs(1)`): under `ickkw > 0` `SELECT_COLOR` masks the flows with that
    /// configuration's column instead of the integration channel's, and
    /// `addmothers` writes from it (`super_auto_dsig_group_v4.inc`'s
    /// `select_color`, `addmothers.f`'s `lconfig`). Given, it replaces the `amp2`
    /// draw and `u[0]` goes unread; `None` is the draw above.
    ///
    /// A process whose colour basis has one flow reduces to a no-op: every diagram
    /// reaches the single flow, so the mask admits everything and the draw returns
    /// flow 0 for any variate. When no configuration carries weight the flow is
    /// drawn over every flow, with no configuration; `None` when no flow carries
    /// weight at all.
    pub(crate) fn select_config_and_flow(
        &self,
        amp2: &[f64],
        jamp2: &[f64],
        u: [f64; 2],
        clustered: Option<usize>,
    ) -> Option<ColorSelection> {
        // Asserted rather than debug-asserted for the reason `select_helicity`
        // gives: a short weight vector draws from a prefix and returns a label that
        // looks valid.
        assert_eq!(
            amp2.len(),
            self.n_configs(),
            "amp2 weights must cover the integration configurations"
        );
        assert_eq!(
            jamp2.len(),
            self.n_flows,
            "jamp2 weights must cover the color flows"
        );
        let config = match clustered {
            Some(c) => {
                assert!(
                    c < self.n_configs(),
                    "the clustering chose configuration {c} of {}",
                    self.n_configs()
                );
                Some(c)
            }
            None => select_index(amp2, u[0]),
        };
        match config {
            Some(c) => {
                let reached = self.config_flows(c);
                let flow = select_flow_reached_by(jamp2, reached, u[1])?;
                Some(ColorSelection {
                    config: Some(c),
                    flow,
                    leading: reached.get(flow).copied().unwrap_or(false),
                })
            }
            // No configuration carries weight here (or the process has none), so
            // there is nothing to condition on and the draw runs over every flow —
            // the same fallback `SELECT_COLOR` takes when its masked cumulant ends
            // at zero.
            None => select_flow(jamp2, u[1]).map(|flow| ColorSelection {
                config: None,
                flow,
                leading: false,
            }),
        }
    }

    /// The diagram an integration configuration is written from: the first of
    /// its members, as an index into the diagram set the evaluator was compiled
    /// from — the representative MadGraph's `configs.inc` writes.
    pub(crate) fn config_diagram(&self, config: usize) -> Option<usize> {
        let start: usize = self.config_spans.get(..config)?.iter().sum();
        self.config_amp_diagrams.get(start).copied()
    }

    /// Return the number of color flows (NCOLOR).
    pub fn n_flows(&self) -> usize {
        self.n_flows
    }

    /// Return the exact color-factor matrix `CF_{ij}` (row-major,
    /// `cf_matrix[i*n_flows + j]`, evaluated at `Nc = 3`).
    pub fn cf_matrix(&self) -> &[Ratio<i64>] {
        &self.cf_matrix
    }

    /// The reduced colour structure of every flow, in the order of the flows: what a
    /// diagram outside this evaluator is projected on to interfere with it.
    pub(crate) fn flow_structures(&self) -> &[ImmutableString] {
        &self.flow_structures
    }

    /// Build the exact matrices `⟨f|T_i·T_k|f'⟩` of every pair of coloured external
    /// legs, over this evaluator's colour flows in JAMP order.
    ///
    /// They are computed here, on each call, and not at compile time: only a
    /// colour-correlated squared amplitude
    /// ([`BoundAmplitude::eval_color_correlated_m2`](super::run::BoundAmplitude::eval_color_correlated_m2))
    /// reads them. Refused for a subprocess whose squared-order selection splits
    /// `|M|²`, for a pruned evaluator, and for sextet or baryonic colour.
    pub fn color_correlations(&self) -> Result<ColorCorrelations, ColorCorrelationError> {
        self.check_correlatable()?;
        ColorCorrelations::build(&self.flow_structures, &self.leg_colors)
    }

    /// Whether correlated squared amplitudes can be read off this evaluator at all:
    /// `|M|²` is one colour vector squared, and every helicity combination is there.
    pub(super) fn check_correlatable(&self) -> Result<(), ColorCorrelationError> {
        if let Some(split) = &self.split {
            return Err(ColorCorrelationError::SquaredOrderSplit(
                split.selection.to_string(),
            ));
        }
        if self.pruned {
            return Err(ColorCorrelationError::PrunedHelicities);
        }
        Ok(())
    }

    /// Prepare the external gluon at position `leg` (incoming first, from 0) for
    /// [`BoundAmplitude::eval_spin_correlated_m2`](super::run::BoundAmplitude::eval_spin_correlated_m2).
    ///
    /// Refused where [`color_correlations`](Self::color_correlations) refuses the
    /// evaluator, for a leg that is not a gluon, and for a polarized gluon.
    pub fn spin_correlated_leg(
        &self,
        leg: usize,
    ) -> Result<SpinCorrelatedLeg, SpinCorrelationError> {
        SpinCorrelatedLeg::build(self, leg)
    }

    /// The number of JAMPs the compiled root carries: [`n_flows`](Self::n_flows)
    /// without a squared-order split, one per `(order class, flow)` pair with a
    /// contribution under one.
    pub fn n_jamps(&self) -> usize {
        self.jamp_slots.len()
    }

    /// Per JAMP of the compiled root, its `(order class, colour flow)`.
    pub fn jamp_slots(&self) -> &[(usize, usize)] {
        &self.jamp_slots
    }

    /// The exact weights |M|² contracts the root's JAMPs with, row-major over
    /// [`jamp_slots`](Self::jamp_slots): the colour factor of the two JAMPs'
    /// flows where the squared-order selection keeps their classes' term, zero
    /// where it drops it. [`cf_matrix`](Self::cf_matrix) without a split.
    pub fn jamp_cf(&self) -> &[Ratio<i64>] {
        &self.jamp_cf
    }

    /// The JAMP pairs `(x, y, flow)` MadGraph's split `JAMP2(flow)` sums
    /// `|Re J_x J_y*|` over; empty without a squared-order split.
    pub(crate) fn jamp2_pairs(&self) -> &[Jamp2Pair] {
        &self.jamp2_pairs
    }

    /// The squared-order selection and the order classes the JAMPs are split
    /// into (per class, its orders in the selection's names), when |M|² keeps
    /// only some of the interference terms.
    pub fn order_classes(&self) -> Option<(&SquaredOrders, &[Vec<i64>])> {
        self.split.as_ref().map(|s| (&s.selection, &s.classes[..]))
    }

    /// Whether |M|² can be negative: the squared-order selection keeps an
    /// interference term without both squares that bound it.
    pub fn is_signed(&self) -> bool {
        self.split.as_ref().is_some_and(|s| s.signed)
    }

    /// Return the per-flow Les Houches `(color, anticolor)` line labels, in the
    /// same flow order as the JAMPs and the CF matrix.
    pub fn color_flow_tags(&self) -> &ColorFlowTags {
        &self.color_flow_tags
    }

    /// Return the colour rep and direction of every external leg, in process order.
    ///
    /// These are the legs [`Self::color_flow_tags`] was derived on, so a consumer
    /// carrying that table somewhere else reads the reps it has to compare against
    /// from the compiled amplitude rather than from a PDG table of its own.
    pub(crate) fn external_colors(&self) -> &[LegColor] {
        &self.leg_colors
    }

    /// Return each flow's structural fingerprint ([`FlowFingerprint`]), in the same
    /// flow order as the JAMPs and the CF matrix.
    ///
    /// Two subprocesses that share a matrix element carry the same flows in
    /// generally different orders, and this is what pairs them up: the flow of one
    /// that corresponds to flow `f` of the other is the one built from the same
    /// contributions. Matching on it is a statement about the colour algebra rather
    /// than about numbers that happen to agree at a probe point.
    pub(crate) fn flow_fingerprints(&self) -> &[FlowFingerprint] {
        &self.flow_fingerprints
    }

    /// Return which colour flows each diagram reaches at leading order in `Nc`
    /// (MadGraph's `ICOLAMP`), in the same diagram order as the compiled
    /// diagrams and the same flow order as the JAMPs.
    pub fn leading_color_flows(&self) -> &LeadingColorFlows {
        &self.leading_color_flows
    }

    /// The diagram behind each configuration amplitude, in the order
    /// [`BoundAmplitude::run_config_amps`](super::run::BoundAmplitude::run_config_amps)
    /// returns them and the layout [`Self::config_amp_counts`] describes. Indexes
    /// [`Self::leading_color_flows`].
    pub fn config_amp_diagrams(&self) -> &[usize] {
        &self.config_amp_diagrams
    }

    /// Configuration `c`'s admitted colour flows — MadGraph's `ICOLAMP` column, one
    /// flag per flow.
    ///
    /// MadGraph writes the column of the configuration's *first* diagram
    /// (`get_icolamp_lines` takes one representative per config); this is the union
    /// over the configuration's diagrams, which is the same column wherever the
    /// members agree, and the amplitude gate asserts that they do.
    pub fn config_flows(&self, c: usize) -> &[bool] {
        let start = c * self.n_flows;
        self.config_flows
            .get(start..start + self.n_flows)
            .unwrap_or(&[])
    }

    /// Each integration configuration's member diagrams, in `AMP2` order, as
    /// indices into the diagram set the evaluator was compiled from: the
    /// [`config_groups`] group's diagrams that carry an amplitude the colour
    /// basis references.
    pub fn config_members(&self) -> Vec<Vec<usize>> {
        let mut at = 0;
        self.config_spans
            .iter()
            .map(|&span| {
                let mut members: Vec<usize> = self.config_amp_diagrams[at..at + span].to_vec();
                members.dedup();
                at += span;
                members
            })
            .collect()
    }

    /// The number of integration configurations — the length of an `AMP2` vector.
    pub fn n_configs(&self) -> usize {
        self.config_spans.len()
    }

    /// How many `(diagram, color chain)` amplitudes each configuration owns —
    /// the grouping MadGraph's `AMP2(k)` accumulator lines carry, and the layout
    /// [`BoundAmplitude::run_config_amps`](super::run::BoundAmplitude::run_config_amps)
    /// returns its values in.
    pub fn config_amp_counts(&self) -> &[usize] {
        &self.config_spans
    }

    /// [`config_amp_counts`](Self::config_amp_counts) per amplitude: at each
    /// position of the configuration-amplitude row, the configuration it closes,
    /// or [`u32::MAX`] where the configuration goes on.
    pub(super) fn config_ends(&self) -> &[u32] {
        &self.config_ends
    }

    /// Whether [`prune_zero_helicities`](Self::prune_zero_helicities) has dropped
    /// any combinations. `eval_m2` on a pruned evaluator only sums the survivors
    /// and is correct only for partonic-CM momenta with beams along ±z (see that
    /// method's doc for why: some survivors are frame-bound zeros, not identities).
    pub(super) fn is_pruned(&self) -> bool {
        self.pruned
    }

    /// MadGraph-style helicity filtering: drop the helicity combinations whose
    /// amplitude is identically zero, so `eval_m2` never evaluates them. Returns
    /// the number of combinations dropped.
    ///
    /// MadGraph filters numerically: its runtime `GOODHEL` loop evaluates every
    /// combination for the first phase-space points and keeps the contributing
    /// ones, and its helicity-recycling codegen bakes the same filter into the
    /// generated source via an init-mode survey (criterion
    /// `DABS(TS(I)) .GT. ANS*LIMHEL/NCOMB`, `LIMHEL = 1e-8`), emitting only the
    /// surviving `NHEL` rows. This method reproduces that filter against this
    /// parameter card: it probes the full helicity expansion on a deterministic
    /// set of generic on-shell partonic-CM points (two energy scales), keeps
    /// every combination over threshold at any point, and re-expands the arena
    /// over the survivors.
    ///
    /// The threshold ([`HEL_PRUNE_REL`]) is far below MadGraph's `LIMHEL`, in the
    /// gap of the strongly bimodal per-combination spectrum: identically-zero
    /// combinations sit at exact `0.0` (chirality-forbidden ones propagate the
    /// structural zeros of the massless-spinor components) or below ~1e-30 of the
    /// helicity sum (MHV-type zeros cancel across diagrams, leaving O(ε²)
    /// residues), while the smallest genuine contributions observed are ≳1e-12
    /// even for doubly mass-suppressed combinations. A combination that
    /// contributes anywhere on the on-shell manifold is (almost surely, over
    /// random probe momenta) over threshold at every probe point. Because every
    /// dropped term is ≲1e-30 of the sum — far below half an ulp of any partial
    /// sum it enters — the pruned helicity sum is bit-for-bit the unpruned one.
    ///
    /// A pruned evaluator adopts MadGraph's kinematic contract: `eval_m2` momenta
    /// must be **partonic-CM kinematics with the beams along ±z** — the frame
    /// madevent, the VEGAS driver, and the validation samples all evaluate in.
    /// Some pruned combinations (e.g. same-helicity gluons with opposite-helicity
    /// massive quarks in `g g > t t~`) vanish by J_z conservation about the beam
    /// axis in that frame rather than identically: massive-particle helicity is
    /// not boost invariant (even under z-boosts), so those combinations contribute
    /// in any other frame and the pruned helicity sum would come out low there.
    /// The probe set is therefore pure-CM, matching MadGraph's survey.
    ///
    /// Filtering is skipped (returning 0) when `n_ext ≤ 3` (MadGraph disables the
    /// filter there too — near-degenerate 2→1 kinematics), when the process is not
    /// 2→n, and when no combination survives (a degenerate card zeroing the whole
    /// amplitude should stay visible rather than be pruned away).
    pub fn prune_zero_helicities(&mut self, evaluated: &EvaluatedModel) -> usize {
        if self.n_ext <= 3 || self.n_in != 2 {
            return 0;
        }
        let points = self.generic_probe_points(evaluated);

        let mut good = vec![false; self.helicities.len()];
        {
            let bound = BoundAmplitude::<f64>::bind(self, evaluated);
            let mut scratch = bound.scratch_space();
            for p in &points {
                bound.mark_contributing_helicities(
                    p,
                    &self.helicities,
                    HEL_PRUNE_REL,
                    &mut scratch,
                    &mut good,
                );
            }
        }

        let n_good = good.iter().filter(|&&g| g).count();
        if n_good == 0 || n_good == self.helicities.len() {
            return 0;
        }
        let dropped = self.helicities.len() - n_good;
        self.helicities = self
            .helicities
            .iter()
            .zip(&good)
            .filter(|(_, &g)| g)
            .map(|(h, _)| h.clone())
            .collect();
        self.folded_hel = OnceLock::new();
        self.pruned = true;

        // Second helicity-filter layer: within the surviving combinations, reclaim the
        // per-diagram amplitudes that are still identically zero (MadGraph's `ZEROAMP`).
        self.prune_zero_amplitudes(evaluated, &points);
        dropped
    }

    /// Per helicity combination this evaluator carries, whether it contributes at
    /// `evaluated`: over threshold at some point of the probe set
    /// [`prune_zero_helicities`](Self::prune_zero_helicities) reads, by its
    /// criterion. `None` where that method does not prune (a process that is not
    /// 2 → n with `n ≥ 2`), which has no probe set to read.
    pub(crate) fn contributing_helicities(&self, evaluated: &EvaluatedModel) -> Option<Vec<bool>> {
        if self.n_ext <= 3 || self.n_in != 2 {
            return None;
        }
        let mut good = vec![false; self.helicities.len()];
        let bound = BoundAmplitude::<f64>::bind(self, evaluated);
        let mut scratch = bound.scratch_space();
        for p in &self.generic_probe_points(evaluated) {
            bound.mark_contributing_helicities(
                p,
                &self.helicities,
                HEL_PRUNE_REL,
                &mut scratch,
                &mut good,
            );
        }
        Some(good)
    }

    /// A deterministic set of generic on-shell partonic-CM probe points: two incoming
    /// legs along ±z at two energy scales, the outgoing legs from seeded massive RAMBO.
    /// Two scales guard against a kinematic coincidence at one energy; the non-round
    /// multipliers avoid special mass ratios. Shared by both helicity-filter layers so
    /// they probe identical kinematics.
    fn generic_probe_points(&self, evaluated: &EvaluatedModel) -> Vec<Vec<LorentzVector<f64>>> {
        let masses: Vec<f64> = self
            .ext_particle_ids
            .iter()
            .map(|&pid| evaluated.mass(pid))
            .collect();
        let (m_in, m_out) = masses.split_at(self.n_in);
        let mut rng = StdRng::seed_from_u64(0x600D_4E15);
        let threshold = (m_in.iter().sum::<f64>())
            .max(m_out.iter().sum::<f64>())
            .max(1.0);
        let mut points = Vec::with_capacity(10);
        for scale in [3.7, 11.3] {
            let sqrt_s = scale * threshold;
            let s = sqrt_s * sqrt_s;
            let e1 = (s + m_in[0] * m_in[0] - m_in[1] * m_in[1]) / (2.0 * sqrt_s);
            let pz = (e1 * e1 - m_in[0] * m_in[0]).max(0.0).sqrt();
            for _ in 0..5 {
                let mut p = vec![
                    LorentzVector::new(e1, 0.0, 0.0, pz),
                    LorentzVector::new(sqrt_s - e1, 0.0, 0.0, -pz),
                ];
                p.extend(rambo_massive(sqrt_s, m_out, &mut rng));
                points.push(p);
            }
        }
        points
    }

    /// Reclaim the identically-zero per-diagram amplitude contributions inside the
    /// surviving helicity combinations (see
    /// [`Folded::zero_operand_filter`](super::fold::Folded::zero_operand_filter)),
    /// and build the helicity expansion without them. The removal is byte-for-byte with
    /// the full expansion (only structural zeros drop), so `eval_m2` is unchanged. Only
    /// meaningful after the combination filter has run (`pruned`), under whose
    /// partonic-CM contract the probe points sit.
    ///
    /// Each combination's cuts are decided on the unexpanded arena, so the full
    /// expansion is never built and the probe holds one unexpanded arena's values per
    /// thread.
    fn prune_zero_amplitudes(
        &mut self,
        evaluated: &EvaluatedModel,
        points: &[Vec<LorentzVector<f64>>],
    ) {
        let filters = self.zero_operand_filters(evaluated, points);
        let pruned = self
            .folded
            .expand_helicities_filtered(&self.helicities, &filters);
        drop(filters);
        self.folded_hel = OnceLock::new();
        let _ = self.folded_hel.set(pruned);
    }

    /// Per carried helicity combination, its `ZEROAMP` cuts at `points` (see
    /// [`Folded::zero_operand_filter`](super::fold::Folded::zero_operand_filter)),
    /// decided in parallel across combinations.
    pub(super) fn zero_operand_filters(
        &self,
        evaluated: &EvaluatedModel,
        points: &[Vec<LorentzVector<f64>>],
    ) -> Vec<OperandFilter> {
        use rayon::prelude::*;
        let (consts_c, consts_f) = self.folded.pools::<f64>(evaluated);
        self.helicities
            .par_iter()
            .map(|hel| {
                self.folded
                    .zero_operand_filter(&consts_c, &consts_f, points, hel)
            })
            .collect()
    }

    /// Helicity-expanded arena node counts `(before, after)` the zero-amplitude
    /// elimination, or `(0, 0)` if [`prune_zero_helicities`](Self::prune_zero_helicities)
    /// has not pruned. A diagnostic for the per-`(helicity, diagram)` skipping headroom;
    /// the count before builds the unfiltered expansion of the surviving combinations.
    #[cfg(test)]
    pub(crate) fn zeroamp_node_reduction(&self) -> (usize, usize) {
        if !self.pruned {
            return (0, 0);
        }
        let before = self.folded.expand_helicities(&self.helicities).ast.len();
        (before, self.folded_hel().ast.len())
    }
}

/// Two JAMPs `(x, y)` of one colour flow whose term `JAMP2(flow)` sums.
type Jamp2Pair = (usize, usize, usize);

/// How a subprocess's JAMPs are split by coupling order, and which class pairs
/// its |M|² keeps: MadGraph's split-order matrix element
/// (`get_split_orders_mapping` and `set_chosen_SO_index`, `export_v4.py:1171`).
#[derive(Debug, Clone)]
struct OrderSplit {
    selection: SquaredOrders,
    /// Per class, the orders in the selection's names, ascending.
    classes: Vec<Vec<i64>>,
    /// Per diagram, its class.
    class_of: Vec<usize>,
    /// Row-major over the classes: whether the term of the two is kept.
    selected: Vec<bool>,
    signed: bool,
}

impl OrderSplit {
    /// The split of `set`'s amplitude, or `None` when it needs none: no
    /// squared-order selection, or one that keeps every term, whose |M|² is the
    /// whole amplitude squared and is formed as such.
    fn of(set: &DiagramSet, model: &UFOModel) -> Option<Self> {
        let selection = set.squared_orders.clone()?;
        let (class_of, classes) = selection.classes(&set.diagrams, model);
        let selected = selection.selected_pairs(&classes);
        if selected.iter().all(|&s| s) {
            return None;
        }
        let signed = selection.is_signed(&classes);
        Some(OrderSplit {
            selection,
            classes,
            class_of,
            selected,
            signed,
        })
    }

    /// The JAMP contraction weights and the `JAMP2` pairs for JAMPs laid out as
    /// `slots`, from the colour basis's `cf` over `n_flows` flows.
    fn weights(
        &self,
        cf: &[Ratio<i64>],
        n_flows: usize,
        slots: &[(usize, usize)],
    ) -> (Vec<Ratio<i64>>, Vec<Jamp2Pair>) {
        let n = self.classes.len();
        let keep = |a: usize, b: usize| self.selected[a * n + b];
        let mut weights = Vec::with_capacity(slots.len() * slots.len());
        let mut pairs = Vec::new();
        for (x, &(ca, fa)) in slots.iter().enumerate() {
            for (y, &(cb, fb)) in slots.iter().enumerate() {
                weights.push(if keep(ca, cb) {
                    cf[fa * n_flows + fb]
                } else {
                    Ratio::from_integer(0)
                });
                if fa == fb && keep(ca, cb) {
                    pairs.push((x, y, fa));
                }
            }
        }
        (weights, pairs)
    }
}

/// The external legs' particle ids, incoming then outgoing.
fn external_particle_ids(set: &DiagramSet, model: &UFOModel) -> Result<Vec<ParticleId>, EvalError> {
    set.particles_in
        .iter()
        .chain(set.particles_out.iter())
        .map(|name| {
            model
                .particle_id(name)
                .ok_or_else(|| EvalError::ParticleNotFound(name.clone()))
        })
        .collect()
}

/// Whether the evaluator has an external wavefunction and a propagator for a UFO
/// spin code (`2s+1`, negative for ghosts): spin 0, 1/2 and 1.
fn evaluable_spin(spin: i32) -> bool {
    matches!(spin.abs(), 1..=3)
}

/// Refuse a process any of whose lines, external or internal, carries a spin with
/// no wavefunction or propagator here (spin 3/2, spin 2), naming the particle.
///
/// Every later stage — Lorentz rooting, lowering, the external-wavefunction and
/// node-type matches, the spin average — assumes spin codes 1–3, so this runs
/// before any of them. It looks at the process's diagrams only, so a model that
/// declares such a particle still compiles every process the particle takes no
/// part in.
fn refuse_unsupported_spins(
    set: &DiagramSet,
    model: &UFOModel,
    ext_particle_ids: &[ParticleId],
) -> Result<(), EvalError> {
    let refuse = |pid: ParticleId, line: SpinLine| {
        let particle = model.particle(pid);
        if evaluable_spin(particle.spin) {
            Ok(())
        } else {
            Err(EvalError::UnsupportedSpin {
                particle: particle.name.clone(),
                spin: particle.spin,
                line,
            })
        }
    };
    for &pid in ext_particle_ids {
        refuse(pid, SpinLine::External)?;
    }
    for diagram in &set.diagrams {
        for prop in &diagram.props {
            refuse(prop.particle, SpinLine::Internal)?;
        }
    }
    Ok(())
}

/// Root each distinct `(diagram, chain)` amplitude the colour flows reference. A chain
/// selects one colour structure per vertex; for single-structure vertices this is the
/// all-zero chain and matches the colour-free rooting exactly.
pub(super) fn root_amplitudes(
    basis: &ColorBasis,
    set: &DiagramSet,
    model: &UFOModel,
) -> Result<HashMap<(usize, Vec<u8>), DiagramEval>, EvalError> {
    let mut evals: HashMap<(usize, Vec<u8>), DiagramEval> = HashMap::new();
    for elem in &basis.elements {
        for contrib in &elem.contributions {
            let key = (contrib.diagram, contrib.chain.clone());
            if let std::collections::hash_map::Entry::Vacant(slot) = evals.entry(key) {
                let eval =
                    compile_single_diagram(&set.diagrams[contrib.diagram], model, &contrib.chain)?;
                slot.insert(eval);
            }
        }
    }
    Ok(evals)
}

/// The helicity states each external leg sums over. A polarized leg sums over its
/// listed helicities only, in the order the card listed them; every other leg over
/// all of its states.
pub(crate) fn helicity_states(
    model: &UFOModel,
    ext_particle_ids: &[ParticleId],
    polarizations: &[Option<Vec<i32>>],
) -> Result<Vec<Vec<i32>>, EvalError> {
    if polarizations.len() != ext_particle_ids.len() {
        return Err(EvalError::TopologyError(format!(
            "{} polarizations for {} external legs",
            polarizations.len(),
            ext_particle_ids.len()
        )));
    }
    ext_particle_ids
        .iter()
        .zip(polarizations)
        .enumerate()
        .map(|(leg, (&pid, pol))| {
            let particle = model.particle(pid);
            let states = particle
                .helicity_states()
                .ok_or_else(|| EvalError::UnsupportedSpin {
                    particle: particle.name.clone(),
                    spin: particle.spin,
                    line: SpinLine::External,
                })?;
            match pol {
                None => Ok(states),
                Some(listed) if !listed.is_empty() && listed.iter().all(|h| states.contains(h)) => {
                    Ok(listed.clone())
                }
                Some(listed) => Err(EvalError::Polarization {
                    leg: leg + 1,
                    particle: particle.name.clone(),
                    listed: listed.clone(),
                }),
            }
        })
        .collect()
}

/// The integration configurations, one per [`config_groups`] group that carries an
/// amplitude the colour basis references.
pub(super) struct Configurations {
    /// Each configuration's member diagrams.
    pub(super) members: Vec<Vec<usize>>,
    /// The diagram of every configuration amplitude, configurations concatenated.
    pub(super) amp_diagrams: Vec<usize>,
    /// Each configuration's `(diagram, chain)` amplitudes, summed coherently.
    pub(super) amps: Vec<Vec<(usize, Vec<u8>)>>,
}

impl Configurations {
    pub(super) fn group(
        set: &DiagramSet,
        model: &UFOModel,
        evals: &HashMap<(usize, Vec<u8>), DiagramEval>,
    ) -> Configurations {
        let mut out = Configurations {
            members: Vec::new(),
            amp_diagrams: Vec::new(),
            amps: Vec::new(),
        };
        for group in config_groups(&set.diagrams, model) {
            let mut amps: Vec<(usize, Vec<u8>)> = Vec::new();
            let mut members: Vec<usize> = Vec::new();
            for &d in &group {
                let mut chains: Vec<Vec<u8>> = evals
                    .keys()
                    .filter(|(diagram, _)| *diagram == d)
                    .map(|(_, chain)| chain.clone())
                    .collect();
                chains.sort();
                // A diagram the color basis never references contributes nothing to
                // any flow, so it has no amplitude in the group's coherent sum.
                if chains.is_empty() {
                    continue;
                }
                members.push(d);
                amps.extend(chains.into_iter().map(|chain| (d, chain)));
            }
            if amps.is_empty() {
                continue;
            }
            out.amp_diagrams.extend(amps.iter().map(|(d, _)| *d));
            out.members.push(members);
            out.amps.push(amps);
        }
        out
    }
}

/// Each external leg's colour representation and direction.
fn leg_colors(
    model: &UFOModel,
    ext_particle_ids: &[ParticleId],
    n_in: usize,
) -> Result<Vec<LegColor>, EvalError> {
    ext_particle_ids
        .iter()
        .enumerate()
        .map(|(leg, &pid)| {
            let charge = model.particle(pid).color;
            ColorRep::from_ufo(charge)
                .map(|rep| LegColor {
                    rep,
                    incoming: leg < n_in,
                })
                .ok_or_else(|| {
                    EvalError::TopologyError(format!(
                        "external leg {} has unsupported color charge {charge}",
                        leg + 1
                    ))
                })
        })
        .collect()
}

/// The flows each configuration reaches at leading colour, row-major
/// (`masks[c * n_flows + i]`): the union of its member diagrams' `ICOLAMP` rows.
fn config_flow_masks(
    members: &[Vec<usize>],
    leading: &LeadingColorFlows,
    n_flows: usize,
) -> Vec<bool> {
    let mut masks = vec![false; members.len() * n_flows];
    for (c, members) in members.iter().enumerate() {
        for &d in members {
            for (slot, &reached) in masks[c * n_flows..][..n_flows]
                .iter_mut()
                .zip(leading.reached_by(d))
            {
                *slot |= reached;
            }
        }
    }
    masks
}

/// Every flow's [`FlowFingerprint`], in basis order.
fn flow_fingerprints(basis: &ColorBasis) -> Vec<FlowFingerprint> {
    basis
        .elements
        .iter()
        .map(|elem| {
            let mut key: FlowFingerprint = elem
                .contributions
                .iter()
                .map(|c| {
                    (
                        c.diagram,
                        c.chain.clone(),
                        c.coeff.nc_power,
                        if c.coeff.q < Ratio::from_integer(0) {
                            -c.coeff.q
                        } else {
                            c.coeff.q
                        },
                    )
                })
                .collect();
            key.sort();
            key
        })
        .collect()
}

/// The colour-factor matrix, one row per line.
///
/// The entries are exact rationals at `Nc = 3`, so this is the whole colour
/// algebra of a process in a form another implementation's matrix can be compared
/// against term by term. A wide process's matrix is quadratic in the flow count,
/// which is why it is rendered only when someone asked for that much detail.
fn report_cf_matrix(n_flows: usize, cf_matrix: &[Ratio<i64>]) {
    if !tracing::enabled!(tracing::Level::TRACE) {
        return;
    }
    for i in 0..n_flows {
        let row: Vec<String> = cf_matrix[i * n_flows..(i + 1) * n_flows]
            .iter()
            .map(|entry| entry.to_string())
            .collect();
        trace!("CF row {i}: {}", row.join(" "));
    }
}

/// Each flow's Les Houches `(colour, anticolour)` label per external leg.
fn report_flow_tags(tags: &ColorFlowTags) {
    if !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    for f in 0..tags.n_flows() {
        let legs: Vec<String> = tags
            .flow(f)
            .iter()
            .map(|[c, a]| format!("({c},{a})"))
            .collect();
        debug!("flow {f} legs: {}", legs.join(" "));
    }
}

/// The processes these library-level sweeps compile, all of them gated against
/// MadGraph by `tests/amplitude_oracle.rs`.
///
/// It is every concrete subprocess that gate covers, the four `p p > l+ l- j`
/// rows included, so a sweep driven by this list reaches a coloured `2 -> 3`
/// amplitude and not only colourless ones and `2 -> 2`s. A process added to the
/// amplitude gate belongs here too; the cost is another full re-rooting sweep to
/// re-verify.
#[cfg(test)]
pub(crate) const MG_VALIDATED_PROCESSES: [&str; 19] = [
    "e+ e- > mu+ mu-",
    "u u~ > mu+ mu-",
    "e+ e- > e+ e-",
    "e+ e- > mu+ mu- a",
    "e+ e- > t t~",
    "e+ e- > W+ W-",
    "e+ e- > Z H",
    "e+ e- > ta+ ta- H",
    "e+ e- > mu+ mu- ta+ ta- QCD=0",
    "u u~ > c c~ e+ e- mu+ mu- QCD=0",
    "b b~ > c c~ e+ e- mu+ mu- QCD=0",
    "u u~ > u u~",
    "g g > t t~",
    "g g > g g",
    "u u~ > e+ e- g QCD=2 QED=2",
    "d d~ > e+ e- g QCD=2 QED=2",
    "g u > e+ e- u QCD=2 QED=2",
    "g u~ > e+ e- u~ QCD=2 QED=2",
    "u d > e+ e- u d QCD=0",
];

/// What [`AmplitudeEvaluator::select_config_and_flow`] draws for one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColorSelection {
    /// The integration configuration drawn `∝ AMP2`, `None` where no
    /// configuration carried weight and the flow was drawn unmasked.
    pub(crate) config: Option<usize>,
    /// The colour flow.
    pub(crate) flow: usize,
    /// Whether the configuration reaches the flow at leading colour: MadEvent's
    /// `SELECT_COLOR` returns a negative `ICOL` otherwise, and `addmothers`
    /// then writes no intermediate record for the event.
    pub(crate) leading: bool,
}

/// The diagrams MadGraph gives an integration configuration — and therefore an
/// `AMP2` accumulator and an `ICOLAMP` column — as indices into `diagrams`.
///
/// The rule is `get_amp2_lines` (`madgraph/iolibs/export_v4.py`): over the diagrams
/// that have vertices at all, take the smallest of their largest vertex arities, and
/// drop every diagram whose largest vertex exceeds it. In practice that keeps the
/// diagrams built from three-point vertices only and drops the four-point contact
/// ones — `g g > g g`'s four-gluon diagram gets no `AMP2` and no configuration, so
/// nothing can be drawn to it and its colour structures never mask a flow.
///
/// A contact diagram still contributes to `|M|²` and to every JAMP it reaches; what
/// it does not get is a *channel*, because it has no propagator to enhance.
fn config_carrying_diagrams(diagrams: &[Diagram]) -> Vec<usize> {
    let widest = |d: &Diagram| d.vertices.iter().map(|v| v.rays.len()).max();
    let minvert = diagrams.iter().filter_map(widest).min();
    (0..diagrams.len())
        .filter(|&i| match (widest(&diagrams[i]), minvert) {
            (Some(w), Some(m)) => w <= m,
            _ => true,
        })
        .collect()
}

/// [`config_carrying_diagrams`] partitioned the way MadGraph's channel mapping
/// partitions them: each entry holds the diagrams sharing one `AMP2` accumulator, in
/// diagram order, and the entries are in the order their opening diagram appears —
/// the numbering `get_amp2_lines` gives them.
///
/// The rule is `IdentifyConfigTag` (`madgraph/iolibs/group_subprocs.py`), the
/// `DiagramTag` `find_mapping_diagrams` keys `diagram_maps` by. It identifies an
/// external leg by its leg number and an internal line by the propagating particle's
/// `(colour, mass, width)`; the interaction at each vertex is looked up and then
/// discarded. Two diagrams that differ only in which interaction joins the same
/// particles are therefore **one** configuration. No Standard-Model process can show
/// that — the SM never puts two different interactions between the same three
/// particles — but a scalar carrying an `Identity` and a `Gamma5` bilinear does, and
/// its four combinations across one s-channel exchange are one accumulator, not four.
///
/// The tag is built from the baked momenta rather than by walking the tree: a tree is
/// determined by the bipartitions of its external legs, so a propagator's signed
/// external-momentum combination *is* its position, and the sorted multiset over the
/// internal lines settles both the topology and the propagators on it.
///
/// This is the partition [`AmplitudeEvaluator`] integrates over: each group is one
/// configuration, and its accumulator is the coherent `|Σ AMP|²` over the group's
/// amplitudes, as MadGraph's is. `amplitude_oracle` asserts the partition derived
/// here against the `AMP2` grouping in MadGraph's generated `matrix1.f`.
pub fn config_groups(diagrams: &[Diagram], model: &UFOModel) -> Vec<Vec<usize>> {
    let mut tags: Vec<ConfigTag> = Vec::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for index in config_carrying_diagrams(diagrams) {
        let tag = config_tag(&diagrams[index], model);
        match tags.iter().position(|seen| *seen == tag) {
            Some(config) => groups[config].push(index),
            None => {
                tags.push(tag);
                groups.push(vec![index]);
            }
        }
    }
    groups
}

/// Per position of a row holding `spans[c]` amplitudes of each configuration
/// `c` in turn, the configuration closed there, or [`u32::MAX`].
fn config_ends(spans: &[usize]) -> Vec<u32> {
    let mut ends = Vec::with_capacity(spans.iter().sum());
    for (c, &span) in spans.iter().enumerate() {
        if span > 0 {
            ends.extend(std::iter::repeat_n(u32::MAX, span - 1));
            ends.push(u32::try_from(c).expect("configuration index fits u32"));
        }
    }
    ends
}

/// One diagram's `IdentifyConfigTag`: per internal line, where it sits (its external
/// bipartition, signed to a canonical direction) and what propagates on it.
pub(crate) type ConfigTag = Vec<(Vec<i8>, i32, String, String)>;

pub(crate) fn config_tag(diagram: &Diagram, model: &UFOModel) -> ConfigTag {
    // `IdentifyConfigTag` substitutes the photon's mass and width for a `Z` or an
    // `H` on a line whose leg is initial-state — which, on a 2 → n tree, is exactly
    // a spacelike line. It is what makes a t-channel γ and a t-channel Z one
    // configuration while the s-channel pair stays two.
    let photon = model
        .particles
        .values()
        .find(|p| p.pdg_code == 22)
        .map(|p| (p.mass_param.clone(), p.width_param.clone()));

    let mut tag: ConfigTag = diagram
        .props
        .iter()
        .map(|prop| {
            let mut split = prop.momentum.clone();
            if split.iter().find(|&&c| c != 0).is_some_and(|&c| c < 0) {
                split.iter_mut().for_each(|c| *c = -*c);
            }
            let particle = model.particle(prop.particle);
            let (mass, width) = match &photon {
                Some(zero)
                    if prop.is_spacelike(diagram.n_in)
                        && matches!(particle.pdg_code.abs(), 23 | 25) =>
                {
                    zero.clone()
                }
                _ => (particle.mass_param.clone(), particle.width_param.clone()),
            };
            (split, particle.color, mass, width)
        })
        .collect();
    tag.sort();
    tag
}

/// Helicity-filter threshold: a combination whose CF-contracted |M_c|² stays below
/// `Σ_c |M_c|² · HEL_PRUNE_REL / NCOMB` at every probe point is dropped (MadGraph's
/// `LIMHEL` criterion, tightened from its 1e-8 into the bimodal gap between
/// cancellation residues (≲1e-30 of the sum) and the smallest genuine
/// contributions (≳1e-12), so pruning provably cannot touch a contributing
/// combination and the pruned sum stays bit-for-bit; see
/// [`AmplitudeEvaluator::prune_zero_helicities`]).
const HEL_PRUNE_REL: f64 = 1e-24;

pub(crate) fn cartesian_helicity_product(states: &[Vec<i32>]) -> Vec<Vec<i32>> {
    let mut out = vec![Vec::new()];
    for leg_states in states {
        let mut next = Vec::with_capacity(out.len() * leg_states.len());
        for partial in &out {
            for &h in leg_states {
                let mut combo = partial.clone();
                combo.push(h);
                next.push(combo);
            }
        }
        out = next;
    }
    out
}

// ── Per-model op-coverage census ──────────────────────────────────────────────

/// Every `Op` the compiled arenas of `processes` under `model` contain, with
/// counts, printing one line per process.
///
/// A model's gated process list is its coverage instrument: an evaluator
/// primitive no gated process compiles to is unexercised by the reference, and
/// the census is what says so. Reused per model rather than written once for the
/// SM, so a second model's list carries its own allowlist.
pub(crate) fn op_census(
    label: &str,
    model: &UFOModel,
    processes: &[&str],
) -> std::collections::BTreeMap<&'static str, usize> {
    use super::tree::Tree;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};

    let opts = ParsingOptions::default();
    let mut counts = std::collections::BTreeMap::new();
    for process in processes {
        let pc = parse_proc_card(&format!("generate {process}"), &opts)
            .unwrap_or_else(|e| panic!("[{label}] parse '{process}': {e}"));
        let sets = generate_from_proc_card(&pc, model)
            .unwrap_or_else(|e| panic!("[{label}] enumerate '{process}': {e}"));
        assert!(
            sets.iter().any(|s| !s.diagrams.is_empty()),
            "[{label}] no diagrams for '{process}'"
        );
        let mut per_process = std::collections::BTreeMap::new();
        for set in &sets {
            if set.diagrams.is_empty() {
                continue;
            }
            let eval = AmplitudeEvaluator::compile(set, model)
                .unwrap_or_else(|e| panic!("[{label}] compile '{process}': {e}"));
            let ast = &eval.folded().ast;
            for id in ast.iter() {
                *per_process.entry(ast.value(id).op.name()).or_insert(0) += 1;
            }
        }
        println!("[{label}] [{process}] {per_process:?}");
        for (name, n) in per_process {
            *counts.entry(name).or_insert(0usize) += n;
        }
    }
    counts
}

/// Assert that the ops *missing* from `model`'s census over `processes` are
/// exactly `known_uncovered` — two-way, so an op the list newly covers must be
/// removed from the allowlist rather than left standing.
#[cfg(test)]
pub(crate) fn assert_op_coverage(
    label: &str,
    model: &UFOModel,
    processes: &[&str],
    known_uncovered: &[super::op::Op],
) {
    assert_op_coverage_across(&[(label, model, processes)], known_uncovered);
}

/// The same over several `(label, model, processes)` instances at once.
///
/// A model whose gated processes are generated under different restrict cards is
/// one coverage instrument spread over several loaded models — the cards prune
/// different vertices out of the same UFO — so what it leaves unreached is what
/// none of them reaches.
pub fn assert_op_coverage_across(
    instances: &[(&str, &UFOModel, &[&str])],
    known_uncovered: &[super::op::Op],
) {
    use super::op::Op;

    let mut counts = std::collections::BTreeMap::new();
    for (label, model, processes) in instances {
        for (name, n) in op_census(label, model, processes) {
            *counts.entry(name).or_insert(0usize) += n;
        }
    }
    let missing: Vec<&str> = <Op as strum::VariantArray>::VARIANTS
        .iter()
        .map(|op| op.name())
        .filter(|name| !counts.contains_key(name))
        .collect();
    let expected_missing: Vec<&str> = known_uncovered.iter().map(|op| op.name()).collect();
    let labels: Vec<&str> = instances.iter().map(|(label, _, _)| *label).collect();
    assert_eq!(
        missing, expected_missing,
        "[{labels:?}] op coverage changed (left: actually missing, right: the allowlist)\nop counts: {counts:#?}"
    );
}

#[cfg(test)]
mod tests {
    use super::super::lower;
    use super::{root_amplitudes, AmplitudeEvaluator, Configurations, MG_VALIDATED_PROCESSES};
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::helas::color::colorize_process;
    use crate::helas::eval::op::Op;
    use crate::helas::eval::tree::Tree;
    use crate::ufo::sm::{sm_model, SMRestrict};

    /// Ops absent from the *compiled* (`folded().ast`) arenas of the SM census.
    /// `IdentityAmp` needs a UFO model with an `Identity` scalar bilinear; the SM has
    /// none (its Yukawas are `ProjM + ProjP`). Its kernel is pinned algebraically
    /// against MG-covered ops in `kernel::tests`, and process-level coverage belongs
    /// to the models that have the bilinear — SMEFTsim's `bbx_to_h_identity` and the
    /// toy model's `ll_to_qqx_toy_yukawa`, whose censuses run in
    /// `tests/smeftsim.rs` and `tests/toy_models.rs`. `Hels` is never emitted at compile time at all — it
    /// is the root the helicity expansion (`Folded::expand_helicities`) derives from
    /// every one of these arenas, and `eval_m2` reads it on every MG-gated |M|²
    /// comparison, so it is exercised by the same net through a different door.
    /// `Flows` and `CoeffRat` are only emitted for processes whose color basis has
    /// more than one flow (multi-flow color algebra); `uux_to_uux` (`NCOLOR=2`),
    /// `gg_to_ttx` (`NCOLOR=2`) and `gg_to_gg` (`NCOLOR=6`) now bit-validate both.
    /// The `Gamma5` and `Epsilon` ops need a model that writes those structures: the
    /// Standard Model's UFO expands γ⁵ into `ProjP − ProjM` and has no Levi-Civita
    /// vertex at all, so their coverage belongs to the SMEFTsim census. So do the
    /// tensor-tensor ops: they exist for a four-fermion structure whose two lines
    /// share two summed Lorentz indices, and no Standard Model structure has a cyclic
    /// index graph at all. The `Sigma` ops need a model that writes `Sigma` literally,
    /// which no FeynRules-generated UFO does — FeynRules expands `σ^{μν}` into gamma
    /// chains before it emits the model — so their coverage is the toy models',
    /// censused in `tests/toy_models.rs`: `ll_to_qqx_toy_dipole` reaches `SigmaVout`
    /// and `ll_to_qqx_toy_tensor` reaches `SigmaOut`, and that file's allowlist records
    /// why the other three are pinned hermetically instead.
    const SM_KNOWN_UNCOVERED: [Op; 16] = [
        Op::Hels,
        Op::IdentityAmp,
        Op::Gamma5,
        Op::Gamma5Amp,
        Op::EpsilonVout,
        Op::EpsilonAmp,
        Op::FierzOut,
        Op::FierzOutRev,
        Op::MultivectorIout,
        Op::MultivectorOout,
        Op::FierzPair,
        Op::SigmaVout,
        Op::SigmaVoutRev,
        Op::SigmaMv,
        Op::SigmaOut,
        Op::SigmaOutRev,
    ];

    /// Every `Op` outside [`SM_KNOWN_UNCOVERED`] appears in the compiled AST of at
    /// least one MG-validated SM process — the bit-for-bit `amplitude_oracle` net
    /// exercises the whole primitive set. Two-way: an op newly covered by the suite
    /// must be removed from the allowlist.
    #[test]
    fn mg_validated_suite_exercises_every_op() {
        super::assert_op_coverage(
            "sm",
            &sm_model(SMRestrict::Default),
            &MG_VALIDATED_PROCESSES,
            &SM_KNOWN_UNCOVERED,
        );
    }

    /// Every `Add`/`Mul` node in the symbolic
    /// [`lower_flows`](crate::helas::eval::lower::lower_flows) output — the lowering
    /// [`AmplitudeEvaluator::compile`] runs — has exactly two children: the
    /// static-arity form an egg rewrite stage requires. Checked across the full
    /// MG-validated suite. (`optimize` then re-n-aryfies the sums for evaluation, so
    /// the folded arena is intentionally *not* binary.)
    #[test]
    fn lowered_add_mul_are_binary() {
        let model = sm_model(SMRestrict::Default);
        let opts = ParsingOptions::default();
        for process in MG_VALIDATED_PROCESSES {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            assert!(!sets.is_empty(), "no diagrams for '{process}'");
            for set in &sets {
                let basis = colorize_process(&model, &set.diagrams).unwrap();
                let evals = root_amplitudes(&basis, set, &model).unwrap();
                let configs = Configurations::group(set, &model, &evals);
                let (ast, _) = lower::lower_flows(&basis, &evals, &configs.amps, None);
                for id in ast.iter() {
                    let op = ast.value(id).op;
                    if matches!(op, Op::Add | Op::Mul) {
                        assert_eq!(
                            ast.children_ids(id).len(),
                            2,
                            "[{process}] {op:?} node {id} is not binary"
                        );
                    }
                }
            }
        }
    }

    /// The zero-amplitude elimination pass is bit-for-bit: on colored processes that
    /// carry per-diagram structural zeros inside their surviving helicity combinations,
    /// the pruned evaluator's helicity-summed |M|² equals the unpruned one to the byte
    /// at generic partonic-CM points, and the pass actually reclaims arena nodes.
    #[test]
    fn zeroamp_pass_is_bit_exact_and_fires() {
        use crate::helas::eval::BoundAmplitude;
        use crate::helas::LorentzVector;
        use crate::phasespace::rambo_massless;
        use crate::ufo::EvaluatedModel;
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        let mut rng = StdRng::seed_from_u64(0x2E20_A11F);
        let sqrt_s = 500.0;

        // Colored 2→2s carry ZEROAMP contributions within surviving combinations; the
        // color-singlet 2→3 exercises a single-flow amplitude sum.
        let processes = ["u u~ > u u~", "g g > g g", "e+ e- > mu+ mu- a"];
        let mut any_fired = false;
        for process in processes {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            assert!(!sets.is_empty(), "no diagrams for '{process}'");

            let unpruned = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            let bound = BoundAmplitude::<f64>::bind(&unpruned, &evaluated);
            let mut scratch = bound.scratch_space();

            let mut pruned = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            pruned.prune_zero_helicities(&evaluated);
            let bound_pruned = BoundAmplitude::<f64>::bind(&pruned, &evaluated);
            let mut scratch_pruned = bound_pruned.scratch_space();

            let (before, after) = pruned.zeroamp_node_reduction();
            assert!(
                after <= before,
                "[{process}] node count grew: {before} -> {after}"
            );
            any_fired |= after < before;

            for _ in 0..32 {
                let mut p = vec![
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0),
                    LorentzVector::new(sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0),
                ];
                p.extend(rambo_massless(sqrt_s, unpruned.n_ext() - 2, &mut rng));
                let m2 = bound.eval_m2(&p, &mut scratch);
                let m2_pruned = bound_pruned.eval_m2(&p, &mut scratch_pruned);
                assert_eq!(
                    m2.to_bits(),
                    m2_pruned.to_bits(),
                    "[{process}] zeroamp pruning changed |M|²: {m2:e} vs {m2_pruned:e}"
                );
            }
        }
        assert!(
            any_fired,
            "zero-amplitude pass reclaimed no nodes on any probed process — it is inert"
        );
    }

    /// The four-gluon contact diagram carries no integration configuration, and
    /// every other diagram carries exactly one — MadGraph's `get_amp2_lines` rule,
    /// on the process it is visible in. `u u~ > u u~` is the control: no contact
    /// diagram, so both of its diagrams are configurations.
    #[test]
    fn the_four_point_contact_diagram_carries_no_configuration() {
        let model = sm_model(SMRestrict::Default);
        let opts = ParsingOptions::default();
        for (process, n_diagrams, configs) in [
            ("u u~ > u u~", 2, vec![0, 1]),
            ("g g > t t~", 3, vec![0, 1, 2]),
            // Diagram 0 is the four-gluon vertex; the s/t/u gluon exchanges follow.
            ("g g > g g", 4, vec![1, 2, 3]),
        ] {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            assert_eq!(eval.n_diagrams(), n_diagrams, "[{process}] diagram count");
            assert_eq!(
                eval.config_amp_diagrams(),
                configs,
                "[{process}] configuration-carrying diagrams"
            );
            // The contact diagram's three colour structures are three amplitudes; a
            // configuration diagram has one apiece.
            assert!(
                eval.config_amp_counts().iter().all(|&n| n == 1),
                "[{process}] configuration amplitude counts {:?}",
                eval.config_amp_counts()
            );
        }
    }

    /// The colour draw is conditioned on the configuration, not merely masked by
    /// something: on `u u~ > u u~` each configuration's `ICOLAMP` row admits exactly
    /// one flow — the *other* one — so the drawn flow is fixed by the configuration
    /// alone, and swapping the two configurations swaps the flow. A draw that
    /// ignored the configuration, or that read the rows off by one, cannot
    /// reproduce both rows.
    #[test]
    fn the_flow_is_decided_by_the_drawn_configuration() {
        let model = sm_model(SMRestrict::Default);
        let opts = ParsingOptions::default();
        let pc = parse_proc_card("generate u u~ > u u~", &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();

        // Lopsided weights so the configuration draw is decided by u[0] alone, and
        // JAMP2 weights that would send an unconditioned draw to flow 0 nine times
        // in ten.
        let jamp2 = [9.0, 1.0];
        for (amp2, u0, want) in [
            ([1.0, 0.0], 0.5, 1),
            ([0.0, 1.0], 0.5, 0),
            ([1.0, 1.0], 0.25, 1),
            ([1.0, 1.0], 0.75, 0),
        ] {
            for u1 in [0.0, 0.5, 0.99] {
                assert_eq!(
                    eval.select_config_and_flow(&amp2, &jamp2, [u0, u1], None)
                        .map(|selection| selection.flow),
                    Some(want),
                    "amp2 {amp2:?} at u = [{u0}, {u1}]"
                );
                // The configuration the flow was drawn in comes back with it, the
                // other one of the two, and reaches the flow at leading colour.
                let drawn = eval
                    .select_config_and_flow(&amp2, &jamp2, [u0, u1], None)
                    .expect("a draw");
                assert_eq!(drawn.flow, want);
                assert_eq!(drawn.config, Some(1 - want));
                assert!(drawn.leading);

                // A matched run's clustered configuration overrides the draw:
                // the flow follows the named configuration whatever `AMP2` and
                // `u[0]` say, and reads `u[1]` exactly as the draw does.
                for forced in 0..2 {
                    let matched = eval
                        .select_config_and_flow(&amp2, &jamp2, [u0, u1], Some(forced))
                        .expect("a draw");
                    assert_eq!(matched.config, Some(forced));
                    assert_eq!(matched.flow, 1 - forced);
                    assert!(matched.leading);
                    let reference = eval
                        .select_config_and_flow(
                            &[
                                if forced == 0 { 1.0 } else { 0.0 },
                                if forced == 1 { 1.0 } else { 0.0 },
                            ],
                            &jamp2,
                            [u0, u1],
                            None,
                        )
                        .expect("a draw");
                    assert_eq!(matched, reference);
                }
            }
        }
        // Without a clustered configuration the selection is the `AMP2` draw
        // itself, flow and configuration both, over a sweep of variates.
        use crate::helas::color::flow_tags::select_flow_reached_by;
        use crate::select::select_index;
        for amp2 in [[1.0, 0.0], [0.0, 1.0], [1.0, 1.0], [0.3, 2.0]] {
            for k in 0..50 {
                let u = [(k as f64 + 0.5) / 50.0, ((k * 7) % 50) as f64 / 50.0];
                let drawn = eval
                    .select_config_and_flow(&amp2, &jamp2, u, None)
                    .expect("a draw");
                let c = select_index(&amp2, u[0]).expect("a configuration");
                assert_eq!(drawn.config, Some(c));
                assert_eq!(
                    Some(drawn.flow),
                    select_flow_reached_by(&jamp2, eval.config_flows(c), u[1])
                );
            }
        }
        // Each configuration is written from its first diagram.
        for c in 0..eval.n_configs() {
            let first: usize = eval.config_amp_counts()[..c].iter().sum();
            assert_eq!(
                eval.config_diagram(c),
                Some(eval.config_amp_diagrams()[first])
            );
        }
        assert_eq!(eval.config_diagram(eval.n_configs()), None);
    }

    /// A colourless process reduces the rule to a no-op: one flow, one all-admitting
    /// `ICOLAMP` row, so every configuration draw lands on flow 0 and Drell-Yan
    /// events are labelled exactly as they were before the rule existed.
    #[test]
    fn a_single_flow_process_always_selects_its_only_flow() {
        let model = sm_model(SMRestrict::Default);
        let opts = ParsingOptions::default();
        let pc = parse_proc_card("generate e+ e- > mu+ mu-", &opts).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        let eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
        assert_eq!(eval.n_flows(), 1);
        assert_eq!(eval.n_configs(), 2, "both diagrams carry a configuration");
        for u0 in [0.0, 0.3, 0.999] {
            for u1 in [0.0, 0.3, 0.999] {
                assert_eq!(
                    eval.select_config_and_flow(&[1.0, 3.0], &[7.0], [u0, u1], None)
                        .map(|selection| selection.flow),
                    Some(0)
                );
            }
        }
        // Even with no configuration carrying weight, the event still gets its flow.
        assert_eq!(
            eval.select_config_and_flow(&[0.0, 0.0], &[7.0], [0.5, 0.5], None)
                .map(|selection| selection.flow),
            Some(0)
        );
    }

    /// Diagnostic (run with `--ignored --nocapture`): per-process helicity-expanded node
    /// count before and after the zero-amplitude elimination pass.
    #[test]
    #[ignore = "diagnostic table; run with --nocapture"]
    fn zeroamp_node_reduction_table() {
        use crate::ufo::EvaluatedModel;

        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let opts = ParsingOptions::default();
        println!(
            "{:<34} {:>10} {:>10} {:>8}",
            "process", "before", "after", "drop%"
        );
        for process in MG_VALIDATED_PROCESSES {
            let pc = parse_proc_card(&format!("generate {process}"), &opts).unwrap();
            let sets = generate_from_proc_card(&pc, &model).unwrap();
            let mut eval = AmplitudeEvaluator::compile(&sets[0], &model).unwrap();
            eval.prune_zero_helicities(&evaluated);
            let (before, after) = eval.zeroamp_node_reduction();
            let pct = if before > 0 {
                100.0 * (before - after) as f64 / before as f64
            } else {
                0.0
            };
            println!("{process:<34} {before:>10} {after:>10} {pct:>7.2}%");
        }
    }
}

/// The helicity filters decided one combination at a time on the unexpanded arena,
/// against the same filters decided on the full helicity expansion — the reference
/// that materializes every combination at once.
#[cfg(test)]
mod per_combination_filters {
    use super::{AmplitudeEvaluator, MG_VALIDATED_PROCESSES};
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::helas::eval::fold::zero_operand_survivors;
    use crate::helas::eval::op::NodeId;
    use crate::helas::eval::run::BoundAmplitude;
    use crate::helas::repr::C;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::EvaluatedModel;

    /// The coloured multi-gluon processes the MG list stops short of; `ZEROAMP` cuts
    /// and MHV-type zero combinations are densest there.
    const GLUON_PROCESSES: [&str; 2] = ["g g > g g g", "u u~ > g g g"];

    fn compiled(process: &str) -> (AmplitudeEvaluator, EvaluatedModel) {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pc =
            parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&pc, &model).unwrap();
        (
            AmplitudeEvaluator::compile(&sets[0], &model).unwrap(),
            evaluated,
        )
    }

    /// Per probe point and combination, `T_c` from one unexpanded pass per combination
    /// equals the expanded program's to the bit — the quantity the combination filter
    /// thresholds, so both keep the same combinations. Returns the combinations kept.
    fn weights_match(process: &str) -> usize {
        let (eval, evaluated) = compiled(process);
        if eval.n_ext() <= 3 || eval.n_in() != 2 {
            return 0;
        }
        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
        let mut scratch = bound.scratch_space();
        let mut expanded_scratch = bound.scratch_space();
        for p in &eval.generic_probe_points(&evaluated) {
            let per_combo = bound.combination_weights(p, eval.helicities(), &mut scratch);
            let expanded = bound.combination_weights_expanded(p, &mut expanded_scratch);
            assert_eq!(per_combo.len(), expanded.len(), "[{process}]");
            for (c, (a, b)) in per_combo.iter().zip(&expanded).enumerate() {
                assert_eq!(
                    a.to_bits(),
                    b.to_bits(),
                    "[{process}] combination {c}: T_c {a:e} per combination, {b:e} expanded"
                );
            }
        }
        let good = eval.contributing_helicities(&evaluated).unwrap();
        good.iter().filter(|&&g| g).count()
    }

    /// Per surviving combination and unexpanded node, the operands the per-combination
    /// `ZEROAMP` filter keeps are, mapped into the full expansion, the ones the pass
    /// over the full expansion keeps for that combination's specialization of the
    /// node. Returns the number of cut sums, so a sweep can check it is not vacuous.
    fn cuts_match(process: &str) -> usize {
        let (mut eval, evaluated) = compiled(process);
        if eval.prune_zero_helicities(&evaluated) == 0 && !eval.is_pruned() {
            return 0;
        }
        let points = eval.generic_probe_points(&evaluated);
        let hels = eval.helicities().to_vec();
        let filters = eval.zero_operand_filters(&evaluated, &points);

        let (expanded, remaps) = eval.folded().expand_helicities_traced(&hels);
        let (consts_c, consts_f) = expanded.pools::<f64>(&evaluated);
        let reference = zero_operand_survivors(
            &expanded.ast,
            expanded.ext_legs(),
            &consts_c,
            &consts_f,
            &points,
            &[],
        );

        let n = eval.folded().ast.len();
        let mut cuts = 0;
        for (c, (filter, remap)) in filters.iter().zip(&remaps).enumerate() {
            let mut kept: Vec<Option<&[NodeId]>> = vec![None; n];
            for (id, survivors) in filter.0.iter() {
                kept[*id as usize] = Some(survivors);
            }
            cuts += filter.0.len();
            for (u, kept_u) in kept.iter().enumerate() {
                let mapped: Option<Vec<NodeId>> =
                    kept_u.map(|s| s.iter().map(|&k| remap[k as usize]).collect());
                assert_eq!(
                    mapped.as_deref(),
                    reference[remap[u] as usize].as_deref(),
                    "[{process}] combination {c} ({:?}), node {u}: cut differs",
                    hels[c]
                );
            }
        }
        cuts
    }

    /// The evaluator built from the per-combination decisions returns, per combination,
    /// JAMPs bitwise equal to one unexpanded pass at that combination, and the
    /// helicity sum bitwise equal to the unpruned expansion's.
    fn evaluator_matches(process: &str) {
        let (mut pruned, evaluated) = compiled(process);
        let (unpruned, _) = compiled(process);
        pruned.prune_zero_helicities(&evaluated);
        let bound = BoundAmplitude::<f64>::bind(&pruned, &evaluated);
        let bound_unpruned = BoundAmplitude::<f64>::bind(&unpruned, &evaluated);
        let mut scratch = bound.scratch_space();
        let mut single = bound.scratch_space();
        let mut scratch_unpruned = bound_unpruned.scratch_space();
        for p in &pruned.generic_probe_points(&evaluated) {
            let jamps = bound.hel_jamps(p, &mut scratch);
            assert_eq!(jamps.len(), pruned.helicities().len(), "[{process}]");
            for (hel, got) in pruned.helicities().iter().zip(&jamps) {
                let want: Vec<C<f64>> = if pruned.n_flows() > 1 {
                    bound.run_flows(p, hel, &mut single)
                } else {
                    vec![bound.eval_amplitude(p, hel, &mut single)]
                };
                let bits = |v: &[C<f64>]| -> Vec<(u64, u64)> {
                    v.iter().map(|z| (z.re.to_bits(), z.im.to_bits())).collect()
                };
                assert_eq!(bits(got), bits(&want), "[{process}] combination {hel:?}");
            }
            let m2 = bound.eval_m2(p, &mut scratch);
            let m2_unpruned = bound_unpruned.eval_m2(p, &mut scratch_unpruned);
            assert_eq!(m2.to_bits(), m2_unpruned.to_bits(), "[{process}] |M|²");
        }
    }

    #[test]
    fn the_combination_filter_keeps_what_the_expanded_one_keeps() {
        let kept: usize = MG_VALIDATED_PROCESSES
            .iter()
            .chain(&GLUON_PROCESSES)
            .map(|p| weights_match(p))
            .sum();
        assert!(kept > 0, "no process reached the combination filter");
    }

    #[test]
    fn the_zeroamp_cuts_are_the_expanded_pass_cuts() {
        let cuts: usize = MG_VALIDATED_PROCESSES
            .iter()
            .chain(&GLUON_PROCESSES)
            .map(|p| cuts_match(p))
            .sum();
        assert!(
            cuts > 0,
            "no ZEROAMP cut on any process: the comparison is vacuous"
        );
    }

    #[test]
    fn the_pruned_evaluator_reproduces_each_combination() {
        for process in MG_VALIDATED_PROCESSES.iter().chain(&GLUON_PROCESSES) {
            evaluator_matches(process);
        }
    }

    /// The same three checks on the seven-gluon process whose expansion this
    /// construction exists for (about 5 GB of memory for the reference side, and
    /// minutes): run with `--ignored`.
    #[test]
    #[ignore = "g g > 5g: minutes and ~5 GB for the expanded reference"]
    fn the_seven_gluon_filters_match_the_expanded_ones() {
        let process = "g g > g g g g g";
        assert!(weights_match(process) > 0);
        assert!(cuts_match(process) > 0);
        evaluator_matches(process);
    }
}

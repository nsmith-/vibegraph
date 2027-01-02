//! `vibegraph integrate` — compute a leading-order cross section for an
//! MG-validated process and persist the adapted VEGAS grids for a later sampling
//! phase, or, for a `[QCD]` proc card, a fixed-order next-to-leading-order one
//! ([`nlo`]).
//!
//! The process, model, beams, scales, and cuts are driven by the proc card
//! (`import model` + `generate`) and the run card, so the same card files drive
//! both this integration and a MadGraph reference run. Two beam modes are
//! supported, selected by the run card's `lpp1`/`lpp2`:
//!
//! * `lpp = 1` (proton beams) — an arbitrary process, PDF-convolved over a
//!   `(τ, y)` outer map with a per-diagram multichannel inner map pooled across
//!   the process's flavour groups, one VEGAS grid per `(group, diagram)` channel.
//!   A card whose lines differ in final-state multiplicity, or in outgoing
//!   masses, is one such integrand per multiplicity and set of masses, their
//!   channels integrated together ([`MultiplicitySum`]).
//! * `lpp = 0` (fixed-energy partonic beams) — an arbitrary process with no PDF
//!   convolution over any final multiplicity, sampled by a resonance-aware
//!   per-diagram multichannel map whose integral is split channel by channel, one
//!   VEGAS grid each.
//!
//! A `1 → n` proc card (`generate t > b e+ ve`) is a third mode, whatever the
//! beams say: the partial width of the decaying particle at rest, in GeV, through
//! the same multichannel map as a fixed-energy run. MadEvent reads the run card
//! of a decay run its own way — no parton densities, the renormalisation scale at
//! the particle's mass, every cut applied in the rest frame, and with no card a
//! default that has every cut removed — and so does this command
//! ([`RunCard::decay_default`], [`RunCard::for_decay`]).

mod choice;
pub(crate) mod loop_induced;
pub(crate) mod matched;
pub(crate) mod nlo;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Args;
use tracing::{info, warn};
use vibegraph::amplitude_probe;
use vibegraph::artifact::{
    channel_map_digest, ChannelGrid, ChannelKey, ChannelMember, ChannelSampler, ConfigShare,
    EmbeddedModel, IntegrateArtifact, MovedParam, MultiplicityTotal, PdfInput, RunInputs,
    StoredMaxima, FORMAT_VERSION,
};
use vibegraph::config::{process_facts, GlobalConfig, LoadRunCardError};
use vibegraph::config_share;
use vibegraph::coupling::scales::{ClosedForms, ScaleChoice};
use vibegraph::cuts::{detect_unimplemented, Cuts, ForcedResonances};
use vibegraph::diagrams::artifact::{diagram_set_digest, DiagramArtifact, ENUMERATION_VERSION};
use vibegraph::diagrams::decay_pairing::select_pairing;
use vibegraph::diagrams::{
    enumerate_lines_in, forbidden_onshell_ids, generate_from_proc_card_in, parse_proc_card,
    DiagramSet, ParsingOptions, PerturbativeOrder, SupportedCard,
};
use vibegraph::generate::{
    default_max_rule, refuse_single_particle_et, scan_maxima, GenerateAssets, GenerateError,
    Strategy as SampleStrategy,
};
use vibegraph::hadronic::{
    compile_classes, compile_subprocesses_with, initial_spin_color_average, process_external_legs,
    refuse_polarized_frame, subprocess_diagrams, ChannelIntegration, FixedBeamIntegrand,
    InitialState, Observable,
};
use vibegraph::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use vibegraph::lhef::write::InputsRead;
use vibegraph::multiplicity::{
    multiplicity_groups_of_with, multiplicity_maps, refuse_exchanged_beam_orderings,
    refuse_mixed_multiplicity, refuse_one_body_final_state, sole_group, MultiplicityGroups,
    MultiplicitySum,
};
use vibegraph::nlo::virtuals::quark_loops::quark_loops;
use vibegraph::onshell::{refuse_vetoed_pairing_weights, subprocess_vetoes};
use vibegraph::pairing::subprocess_pairing_splits;
use vibegraph::pdf::select::{load_for_run_card, LoadedPdf};
use vibegraph::pdf::{PdfMember, PdfSet};
use vibegraph::phasespace::maps::{
    MapChoices, MapOptions, PairOrder, RungOrder, SplitAngle, TauMap,
};
use vibegraph::phasespace::{parse_alpha_floor, DEFAULT_ALPHA_FLOOR};
use vibegraph::progress;
use vibegraph::proton::{FlavorGroups, ProtonBeams, ProtonIntegrand, SampledPointFault};
use vibegraph::runcard::amcatnlo::NloRunCard;
use vibegraph::runcard::process_defaults::ProcessFacts;
use vibegraph::runcard::{BeamMode, RunCard};
use vibegraph::support::{check_support, zero_coupling_subprocesses, PointCensus, SupportError};
use vibegraph::systematics::request::VariationRequest;
use vibegraph::ufo::bind::{bind_card_under, IgnoredBecause};
use vibegraph::ufo::loaded::LoadedModel;
use vibegraph::ufo::loop_model::LoopModel;
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::{EvaluatedModel, UFOModel};
use vibegraph::unweight::{ChannelIntegrand, ScanBudget};
use vibegraph::vegas::{BinWeight, Chi2PerDof, GridRule, LaneWidth, VegasResult};
use vibegraph::widths::{resolved_card_text, ComputedWidth};

use vibegraph::budget::{
    BlockAllocation, Budget, ConvergenceReport, StopReason, StopSignal, SurveyEstimate,
};

use crate::assets;
use crate::error::{err, pdf_error_kind, CliError, ErrorKind};
use crate::network::NetworkPolicy;
use crate::output::{
    self, ChannelKeyObject, ChannelResult, CheckResult, ConfigurationResult, IntegrateResult,
    IterationResult, ModelRef, MuF, MultiplicityResult, PilotResult, StopDenominator, SurveyResult,
};
use crate::parallel::ParallelArgs;
use crate::phase::{self, Phase, PhaseName};
use crate::si::{fmt_si_measured, GEV, PICOBARN};
use crate::signals;
use crate::tui;

use choice::{ModeObject, Source};

/// Artifact filename written inside the output directory.
const GRID_FILENAME: &str = "grid.bin.zst";

/// Points per survey iteration when α-adapting the multichannel combiner — the
/// hadronic one and the fixed-energy one alike — clamped to `[MIN, MAX]` around
/// the integration budget.
///
/// The cap is measured rather than asserted. Over `n_survey ∈ {10 000, 40 000,
/// 160 000, 640 000}` at [`ADAPT_ITERS`] iterations and [`ADAPT_DAMPING`], each
/// rung's converged α driving five independent integration seeds at the row's own
/// budget, the five-seed cross section is flat across the whole sixty-four-fold
/// range: inside `0.6%` of the banked MadGraph value at every rung on the 579- and
/// 615-channel `2 → 6` rows bar the single-draw excursion below, and inside
/// `0.04%` on the 24-channel `p p > l+ l- j`, against a five-seed `sd/σ` of
/// `0.21%` within a rung at the cap and the validation layer's own `0.8%` median
/// run-to-run spread. Points above the cap buy nothing the cross section can see.
///
/// Why they cannot: α itself is not resolved at any budget in that range. Surveyed
/// from three independent seeds at one budget, the 579-channel row's converged α
/// vectors sit `L1 0.15`–`0.74` apart out of a possible `2` — as far apart as the
/// budgets sit from each other — and one such draw moves that rung's five-seed σ
/// to `1.0%` where its two siblings read `0.05%` and `0.18%`. What limits a
/// several-hundred-channel split is the iteration count, not the points each
/// iteration spends; σ is insensitive to which draw it runs under, which is what
/// makes the cap free.
///
/// The floor is not free. `10 000` is measurably worse than `40 000` on both wide
/// rows — five-seed `sd/σ` of `0.52%` and `0.39%` against `0.21%` and `0.21%`,
/// a gap wider than the survey-seed noise on the means — so it is what keeps the
/// channel split from being the dominant noise in a small `--neval` run.
const MIN_ADAPT_SURVEY: usize = 10_000;
const MAX_ADAPT_SURVEY: usize = 40_000;
/// Survey→refine iterations for the α-adaptation.
const ADAPT_ITERS: usize = 6;
/// Kleiss–Pittau exponent the α-reallocation is damped by.
const ADAPT_DAMPING: f64 = 0.5;

/// Points the α-survey spends per iteration for an integration budget of
/// `neval`, warning when the clamp means `neval` did not decide it.
fn survey_points(neval: usize) -> usize {
    let n = neval.clamp(MIN_ADAPT_SURVEY, MAX_ADAPT_SURVEY);
    if n != neval {
        let direction = if n > neval { "raised" } else { "capped" };
        warn!(
            "α-survey neval {direction} from {neval} to {n} \
             (survey range {MIN_ADAPT_SURVEY}–{MAX_ADAPT_SURVEY})"
        );
    }
    n
}

/// Relative uncertainty a run converges to when no budget mode is asked for.
///
/// Below the Monte-Carlo error of every banked MadGraph reference this command is
/// compared against (0.048% on `p p > e+ e-`, 0.43% on `p p > l+ l- j`), so a
/// default run resolves more finely than the reference — and stops there rather
/// than spending points no comparison can see. Reaching it costs a `p p > l+ l- j`
/// run about what MadGraph spends for its own accuracy and a `p p > e+ e-` run
/// several times less.
const DEFAULT_TARGET_REL: f64 = 1.0e-3;

/// How the per-iteration budget is split across the phase-space channels.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Allocation {
    /// `Nⱼ ∝ αⱼ`, the split the channel weights imply.
    ByAlpha,
    /// Neyman: `Nⱼ ∝ αⱼ σⱼ`, driven by the variance each channel measures.
    Neyman,
}

impl From<Allocation> for BlockAllocation {
    fn from(a: Allocation) -> Self {
        match a {
            Allocation::ByAlpha => BlockAllocation::ByAlpha,
            Allocation::Neyman => BlockAllocation::Neyman,
        }
    }
}

/// How a 2-body split of the decay tree draws its decay angle
/// ([`SplitAngle`]); `auto` lets the rule read the process.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum SplitAngleArg {
    /// `soft-all`.
    Auto,
    /// Flat in `cos θ` and `φ` against the collision-CM axes.
    Isotropic,
    /// Flat in `cos θ*` from the parent's flight direction, confined to the
    /// window the cut-implied energy floors admit, on every split.
    Windowed,
    /// Density `∝ 1/(E₁E₂)` — a splitting kernel's `1/(z(1−z))` — on the
    /// splits with a single gluon or photon daughter.
    SoftEmission,
    /// The `1/(E₁E₂)` map on every split.
    SoftAll,
}

/// How a hadronic run draws `τ = ŝ/s` ([`TauMap`]); `auto` is MadEvent's rule
/// plus the log map on HT-bounded multi-jet cards.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum TauMapArg {
    /// `inverse-square`; `log` where a resonance spans the whole final state, or
    /// where the run card bounds the jets' HT from above below the collider
    /// energy (`0 < htjmax < √s`) on a part with two or more jets; and
    /// `breit-wigner` where the resonance is too narrow for the log map.
    Auto,
    /// Density `∝ 1/τ` above the cut-implied `τ_min`.
    Log,
    /// Density `∝ 1/τ²`, MadEvent's map for a hadronic run with no resonance
    /// spanning the whole final state.
    InverseSquare,
    /// The channel average of MadEvent's per-channel maps: a Breit–Wigner at each
    /// channel's whole-state pole, the log map on channels without one.
    BreitWigner,
}

/// The order a peripheral chain draws its rungs in ([`RungOrder`]); `auto` is
/// `derived`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum RungOrderArg {
    Auto,
    /// Outward from beam 0, as the diagram's spacelike lines nest.
    Derived,
    /// The same rungs in reverse — a control, not a recommendation.
    Reversed,
}

/// The order a split with two resonant daughters draws their invariants in
/// ([`PairOrder`]); `auto` is `symmetric`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum PairOrderArg {
    Auto,
    /// The left daughter first, on its pole.
    Ordered,
    /// Either daughter first with probability ½.
    Symmetric,
}

/// The phase-space map flags, shared by the integrator and anything that
/// re-derives channels from a process.
#[derive(Args, Debug, Clone, Copy)]
pub(crate) struct MapArgs {
    /// How each 2-body split of the decay tree draws its decay angle.
    ///
    /// Every choice is a parametrisation of the same phase space — none moves the
    /// cross section, only the evaluations needed to reach an accuracy. `auto` is
    /// `soft-all`, which measures half the evaluations of `isotropic` on
    /// `p p > l+ l- j`, 0.85× on `g u > e+ e- u` and 0.67× on `u u~ > g g g`,
    /// where every moving split has a gluon daughter and it is the
    /// `soft-emission` map. On a `2 → 2` process no split moves and every choice
    /// is the same map. The choice is recorded in the artifact and replayed by
    /// `vibegraph generate`.
    #[arg(long = "map-split-angle", value_enum, default_value_t = SplitAngleArg::Auto)]
    pub(crate) split_angle: SplitAngleArg,

    /// How a proton-beam run draws `τ = ŝ/s` above the cut-implied minimum.
    ///
    /// `auto` is MadEvent's rule: `inverse-square` unless a finite-width resonance
    /// spans the whole final state, and `log` where one does. `inverse-square`
    /// measures better where it applies (0.77× the evaluations on `p p > j j`,
    /// 0.65× on `p p > b b~`) and worse on Drell–Yan (1.06×), where the
    /// resonance's peak sits in the `τ` draw. Where that peak is narrower than
    /// one draw in a thousand of the log map, `auto` is `breit-wigner`: each
    /// channel with a whole-state pole in range draws `τ` on that pole's
    /// Breit–Wigner, as MadEvent does, and the others on the log map. `auto` also
    /// takes `log` where the run card bounds the jets' HT from above below the
    /// collider energy (`0 < htjmax < √s`) on a part with two or more jets: such
    /// a bound forces high-`ŝ` events into forward jets, a tail `inverse-square`
    /// reaches only through rare heavy weights.
    #[arg(long = "map-tau", value_enum, default_value_t = TauMapArg::Auto)]
    pub(crate) tau: TauMapArg,

    /// The order a peripheral (t-channel) chain draws its rungs in.
    ///
    /// `auto` is `derived`; `reversed` reads 1.01 ± 0.02 of it on `u u~ > g g g`.
    #[arg(long = "map-rung-order", value_enum, default_value_t = RungOrderArg::Auto)]
    pub(crate) rung_order: RungOrderArg,

    /// The order a split whose two daughters both carry a finite-width resonance
    /// draws their invariants in.
    ///
    /// `auto` is `symmetric`: either daughter first with probability ½. `ordered`
    /// draws one daughter on its pole first, which below the two poles' sum
    /// (`H → ZZ*`) leaves the half of the peak with the other daughter on shell
    /// in a Breit–Wigner tail.
    #[arg(long = "map-pair-order", value_enum, default_value_t = PairOrderArg::Auto)]
    pub(crate) pair_order: PairOrderArg,
}

impl MapArgs {
    /// The options the flags spell, `auto` left to the rule.
    pub(crate) fn options(&self) -> MapOptions {
        MapOptions {
            split_angle: match self.split_angle {
                SplitAngleArg::Auto => None,
                SplitAngleArg::Isotropic => Some(SplitAngle::Isotropic),
                SplitAngleArg::Windowed => Some(SplitAngle::Windowed),
                SplitAngleArg::SoftEmission => Some(SplitAngle::SoftEmission),
                SplitAngleArg::SoftAll => Some(SplitAngle::SoftAll),
            },
            tau: match self.tau {
                TauMapArg::Auto => None,
                TauMapArg::Log => Some(TauMap::Log),
                TauMapArg::InverseSquare => Some(TauMap::InverseSquare),
                TauMapArg::BreitWigner => Some(TauMap::BreitWigner),
            },
            rung_order: match self.rung_order {
                RungOrderArg::Auto => None,
                RungOrderArg::Derived => Some(RungOrder::Derived),
                RungOrderArg::Reversed => Some(RungOrder::Reversed),
            },
            pair_order: match self.pair_order {
                PairOrderArg::Auto => None,
                PairOrderArg::Ordered => Some(PairOrder::Ordered),
                PairOrderArg::Symmetric => Some(PairOrder::Symmetric),
            },
        }
    }
}

/// What a point adds to its bins of a VEGAS grid's refinement histogram
/// ([`BinWeight`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum BinWeightArg {
    /// The point's squared weight `(f·w)²`.
    Squared,
    /// The point's weight `|f·w|`, as MadEvent accumulates it.
    Absolute,
}

/// A bin-width bound as the command line spells it: a multiple of the uniform
/// width, or `none` for no bound.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct MaxBinWidthArg(pub(crate) Option<f64>);

impl std::str::FromStr for MaxBinWidthArg {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.eq_ignore_ascii_case("none") {
            return Ok(MaxBinWidthArg(None));
        }
        s.parse::<f64>()
            .map(|k| MaxBinWidthArg(Some(k)))
            .map_err(|_| format!("expected a number or `none`, got `{s}`"))
    }
}

impl std::fmt::Display for MaxBinWidthArg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(k) => write!(f, "{k}"),
            None => f.write_str("none"),
        }
    }
}

/// `--alpha-floor`: a floor in `(0, 1)`, or `off`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AlphaFloorArg(pub(crate) Option<f64>);

impl std::str::FromStr for AlphaFloorArg {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_alpha_floor(s).map(AlphaFloorArg)
    }
}

impl std::fmt::Display for AlphaFloorArg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(floor) => write!(f, "{floor:e}"),
            None => write!(f, "off"),
        }
    }
}

/// `--lanes`: a [`LaneWidth`] given as its point count.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LanesArg(pub(crate) LaneWidth);

/// The width `integrate` evaluates at when `--lanes` is not given: the build's
/// `VIBEGRAPH_DEFAULT_LANES` (1 or 4) at compile time, one point at a time
/// when it is unset or empty. The release assets set it to 4; any other value
/// fails the build.
pub(crate) const DEFAULT_LANES: LaneWidth = default_lanes(option_env!("VIBEGRAPH_DEFAULT_LANES"));

const fn default_lanes(build: Option<&str>) -> LaneWidth {
    match build {
        None => LaneWidth::One,
        Some(width) => match width.as_bytes() {
            b"" | b"1" => LaneWidth::One,
            b"4" => LaneWidth::Four,
            _ => panic!("VIBEGRAPH_DEFAULT_LANES is not a lane width: give 1 or 4"),
        },
    }
}

impl std::str::FromStr for LanesArg {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<usize>()
            .ok()
            .and_then(LaneWidth::from_lanes)
            .map(LanesArg)
            .ok_or_else(|| format!("`{s}` is not a lane width: give 1 or 4"))
    }
}

impl std::fmt::Display for LanesArg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.lanes())
    }
}

/// The VEGAS grid-refinement flags ([`GridRule`]). The defaults are
/// [`GridRule::default`]; the rule a run used is recorded in its artifact.
#[derive(Args, Debug, Clone, Copy)]
pub(crate) struct GridRuleArgs {
    /// What each point adds to its bins of the refinement histogram.
    #[arg(long = "grid-bin-weight", value_enum, default_value_t = BinWeightArg::Squared)]
    pub(crate) bin_weight: BinWeightArg,

    /// Credit each bin with the mean of its accepted points: multiply its
    /// histogram entry by the iteration's accepted points over the bin's, capped
    /// at 10⁴, as MadEvent does while its grid adapts.
    #[arg(long = "grid-acceptance-rescale")]
    pub(crate) acceptance_rescale: bool,

    /// Bound every refined bin's width at this multiple of the uniform width,
    /// which must exceed 1; `none` leaves the width unbounded.
    #[arg(
        long = "grid-max-bin-width",
        value_name = "K",
        default_value_t = MaxBinWidthArg(GridRule::default().max_bin_width)
    )]
    pub(crate) max_bin_width: MaxBinWidthArg,

    /// Refine a channel's grid only after an iteration in which it accepted at
    /// least N points; until then it keeps the grid it sampled with. The default
    /// is the bin count, about one accepted point per bin of each coordinate;
    /// `0` refines every channel after every iteration, as v0.2 did.
    #[arg(
        long = "min-refine-accepted",
        value_name = "N",
        default_value_t = vibegraph::budget::MIN_REFINE_ACCEPTED
    )]
    pub(crate) min_refine_accepted: usize,
}

impl GridRuleArgs {
    /// The rule the flags spell.
    pub(crate) fn rule(&self) -> Result<GridRule, CliError> {
        if let Some(k) = self.max_bin_width.0 {
            if !(k > 1.0 && k.is_finite()) {
                return Err(err(
                    ErrorKind::Usage,
                    format!(
                    "--grid-max-bin-width is a multiple of the uniform bin width above 1; got {k}"
                ),
                ));
            }
        }
        Ok(GridRule {
            weight: match self.bin_weight {
                BinWeightArg::Squared => BinWeight::Squared,
                BinWeightArg::Absolute => BinWeight::Absolute,
            },
            acceptance_rescale: self.acceptance_rescale,
            max_bin_width: self.max_bin_width.0,
        })
    }
}

#[derive(Args, Debug)]
pub(crate) struct IntegrateArgs {
    /// Process card selecting the model and process (`import model` +
    /// `generate`), or a diagram artifact (`diagrams.bin.zst`) a `vibegraph
    /// enumerate` run wrote, told apart by content; `-` reads a proc card from
    /// stdin. From a diagram artifact the card and the restricted model are the
    /// ones it embeds, and nothing is enumerated again.
    #[arg(value_name = "PROC_CARD|DIAGRAMS")]
    pub(crate) input: PathBuf,

    /// MadGraph `run_card.dat`; absent → the card MadGraph's `output` writes
    /// for the process: the LO defaults, with every cut removed for a decay and
    /// `maxjetflavor` raised to 5 when a subprocess has an incoming b.
    #[arg(long)]
    pub(crate) run_card: Option<PathBuf>,

    /// SLHA `param_card.dat` to evaluate the model at; absent → the model's
    /// defaults under its restriction. The artifact records every parameter
    /// the card moves, and `generate` evaluates at those values. A width given
    /// as `Auto` is computed, as MadGraph computes it at launch, at tree level
    /// from the open two-body channels, and the artifact banks the card with the
    /// computed width in place of `Auto` (in the SM, t and W bind). Refused: an
    /// `Auto` width of a particle with a three-body mode through a closed
    /// channel (in the SM, Z and H) or that cannot otherwise be computed as
    /// MadGraph would, a non-zero value for a parameter the restriction fixed to
    /// zero, a value other than one for a parameter it fixed to one, and a move
    /// that splits parameters the restriction merged. A mass or width the model
    /// computes (MW in the SM) is ignored, with a warning when it disagrees. An
    /// entry the model has no parameter for is ignored with a warning naming
    /// it, as MadGraph reads only the model's own parameters: one in a block
    /// the model does not define, one at a code the model lacks inside a block
    /// it does define (a mistyped code among them), and a `MASS` or `DECAY`
    /// entry (with its decay table or `Auto` width) at a code no particle of the
    /// model has.
    #[arg(long)]
    pub(crate) param_card: Option<PathBuf>,

    /// Output directory for the grid artifact (`<out>/grid.bin.zst`).
    #[arg(long, default_value = ".")]
    pub(crate) out: PathBuf,

    /// Overwrite an existing artifact.
    #[arg(long)]
    pub(crate) force: bool,

    /// Bank the artifact without scanning its unweighting maxima.
    ///
    /// The scan costs about one more iteration, and only `generate` reads what
    /// it stores; a generation from an artifact without them scans them itself.
    /// For a run that will not generate. A stop request (`q`, the first SIGTERM
    /// or SIGINT) skips the scan too, or abandons it part-way.
    #[arg(long)]
    pub(crate) no_maxima_scan: bool,

    /// Check the run and stop before sampling: read every card, resolve the
    /// model and the parton densities, enumerate, build the flavour groups, the
    /// cuts and the phase-space guards, then print `check ok` or fail with the refusal
    /// the full run would have ended in. No point is drawn and no artifact is
    /// written. The refusal is the same object `integrate` emits, so a run that
    /// passes the check is not refused later for any reason the check looks at.
    #[arg(long)]
    pub(crate) check: bool,

    /// Directory containing the proc card's UFO model directory; defaults to
    /// `$VIBEGRAPH_UFO_DIR`, then the `~/.vibegraph` cache, then the current
    /// directory. Unused for the built-in Standard Model, and refused with a
    /// diagram artifact, which embeds its model. The built-in `loop_sm` is used
    /// where none of the defaults has a directory of that name.
    #[arg(long)]
    pub(crate) ufo_dir: Option<PathBuf>,

    /// Source of the one-loop amplitudes, for a `[QCD]` process card.
    ///
    /// Without the option it is `analytic` where that covers every subprocess, and
    /// `loops` elsewhere. Where both cover a process the cross sections agree. A
    /// subprocess the chosen one does not cover is refused by name. The result object
    /// and `nlo.json` record which was used and why, which massive quarks its loops
    /// leave out, at how many points it was asked, and at how many it had no value,
    /// with a warning.
    #[arg(long = "virtual", value_enum, value_name = "SOURCE")]
    pub(crate) virtuals: Option<VirtualArg>,

    /// Match a next-to-leading-order cross section to this shower, for events.
    ///
    /// For a process card with `[QCD]` at proton beams. The cross section is
    /// integrated as MC@NLO's S and H events, which `generate` then draws from the
    /// artifact, `matched.bin.zst`. Without the option the run card decides: a
    /// `parton_shower` line, as aMC@NLO's card has, asks for that shower, of which only
    /// PYTHIA8 is implemented, and `ickkw = 3` for an FxFx-merged run. A card with
    /// neither, and `none`, give a fixed-order cross section, which has no events.
    #[arg(long, value_enum, value_name = "SHOWER")]
    pub(crate) matched: Option<ShowerArg>,

    /// VEGAS evaluations per adaptation iteration.
    ///
    /// Split across the channels by their selection weights, but every channel
    /// draws at least 512 points so none stops covering its own region: a
    /// process with many channels spends `512 × channels` per iteration however
    /// small this is. Also sets the α-survey's points per iteration, clamped to
    /// `[10000, 40000]`.
    #[arg(long, default_value_t = 120_000)]
    pub(crate) neval: usize,

    /// VEGAS adaptation iterations under `--fixed-budget`. The default
    /// convergence mode decides its own iteration count, capped by
    /// `--max-iters`.
    #[arg(long, default_value_t = 12)]
    pub(crate) niter: usize,

    /// Integrate until σ's relative uncertainty reaches this.
    ///
    /// The uncertainty the stop reads is the quoted one with each channel's
    /// variance widened to the scatter its iterations actually show, where that
    /// is larger, so a run whose iterations disagree by more than their error
    /// bars keeps going. It is relative to `Σ|w|`, the integral of the weight's
    /// modulus, which is σ itself unless an interference term makes weights
    /// negative; a signed σ near zero then still converges. `--neval` sets the points an
    /// iteration spends; how many iterations run is what the target decides,
    /// bounded by `--min-iters`, `--max-iters` and `--max-points`.
    ///
    /// The run has two stages. A pilot iterates until the target is met and
    /// decides how many iterations the result needs; the result is then that
    /// many fresh iterations from the pilot's grids. The stop reads the
    /// iterations it stops on, so the pilot's own estimate is biased low where
    /// iterations that miss a rare region also quote small errors; the result,
    /// whose count is fixed before it is drawn, is not. Its quoted error meets
    /// the target in expectation rather than on every run: a run whose result
    /// quotes an error above the target warns and stops as `target_forecast`,
    /// not `target_met`, since adding iterations after seeing it would bring
    /// the bias back. A run costs about twice the pilot.
    #[arg(long, value_name = "REL", default_value_t = DEFAULT_TARGET_REL, conflicts_with = "fixed_budget")]
    pub(crate) target_rel: f64,

    /// Spend a fixed `--neval × --niter` and stop, instead of converging to
    /// `--target-rel`.
    ///
    /// The mode a banked run is reproducible under: a fixed budget draws the
    /// same points from the same seed every time, where a convergence run's
    /// length depends on the variance it measures.
    #[arg(long)]
    pub(crate) fixed_budget: bool,

    /// Iterations that must run before the convergence target may stop a run.
    #[arg(long, default_value_t = 6)]
    pub(crate) min_iters: usize,

    /// Iteration cap for `--target-rel`, for each of its two stages.
    ///
    /// A safety bound, not a budget: a run that reaches its target stops there,
    /// so the cap only ever binds on a run whose iterations keep disagreeing.
    /// Sized so that the widest gated process needing ~156 iterations at the
    /// default `--neval` converges with headroom; `--max-points` still bounds
    /// the total spend.
    #[arg(long, default_value_t = 500)]
    pub(crate) max_iters: usize,

    /// Evaluation cap for `--target-rel`, over all channels, iterations and
    /// both stages.
    ///
    /// The pilot may spend half of it and the result the rest, so a run whose
    /// pilot would have converged between half the cap and the cap stops at
    /// half the cap and reports the iterations the rest affords.
    #[arg(long, default_value_t = 400_000_000)]
    pub(crate) max_points: u64,

    /// How the per-iteration budget is split across channels.
    ///
    /// Defaults to `by-alpha` under `--fixed-budget` — the split a banked run is
    /// reproducible under — and to `neyman` under a convergence target, where it
    /// reaches the same accuracy in somewhat fewer evaluations on a multichannel
    /// process (`p p > l+ l- j`, 6 channels, 20 seeds: 1.49M evaluations against
    /// 1.58M at a 0.179% target, the same σ) and is the same run on a
    /// single-channel one (`p p > e+ e-`).
    #[arg(long, value_enum)]
    pub(crate) allocate: Option<Allocation>,

    /// Raise every channel's selection weight to at least this after the
    /// α-survey, and renormalise; `off` installs the survey's weights as they
    /// came out.
    ///
    /// A channel whose peak the survey's draws never reach measures no variance,
    /// and its weight falls geometrically over the survey to `1e-11` and below;
    /// the integration's rare points in that peak then carry a mixture density
    /// set by channels that do not follow it. A survey that leaves every weight
    /// above the floor installs its weights unchanged. The floor a run used is
    /// recorded in its artifact.
    #[arg(long, value_name = "FLOOR", default_value_t = AlphaFloorArg(Some(DEFAULT_ALPHA_FLOOR)))]
    pub(crate) alpha_floor: AlphaFloorArg,

    /// Evaluate the integration's points N at a time: 1 or 4.
    ///
    /// Every point is drawn, and its value accumulated, in the same order
    /// whatever N, and a point's value depends on that point alone, so N
    /// changes which evaluation code runs and not which points are evaluated.
    /// Collider (proton-beam) and fixed-beam integrands both evaluate a
    /// group's points together. The
    /// run reports the N it used in its result object and records it in the
    /// artifact; `generate` reads the record and evaluates one point at a
    /// time whatever it says. The default is the build's: one point at a time
    /// unless the build was compiled with `VIBEGRAPH_DEFAULT_LANES` set.
    #[arg(long, value_name = "N", default_value_t = LanesArg(DEFAULT_LANES))]
    pub(crate) lanes: LanesArg,

    /// RNG seed for the integration; defaults to the run card's `iseed` when it
    /// is not 0, and to 20260719 otherwise. The seed used is recorded in the
    /// artifact.
    #[arg(long)]
    pub(crate) seed: Option<u64>,

    #[command(flatten)]
    pub(crate) parallel: ParallelArgs,

    #[command(flatten)]
    pub(crate) maps: MapArgs,

    #[command(flatten)]
    pub(crate) grid: GridRuleArgs,
}

/// The shower whose emissions a matched cross section leaves out, or none.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum ShowerArg {
    /// Pythia 8, with the shower settings aMC@NLO asks for.
    Pythia8,
    /// No shower: the fixed-order cross section, whatever the run card asks for.
    None,
}

/// Where the one-loop amplitudes of a next-to-leading-order run come from.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum VirtualArg {
    /// The closed form of the one vertex correction on a massless quark line, for a
    /// process whose coloured legs are one quark and one antiquark.
    Analytic,
    /// The loop diagrams, generated and reduced numerically, over a model with one-loop
    /// counterterms. `sm` stands for `loop_sm`, as in MadGraph, and `loop_sm` is built in.
    /// Slower. Every quark of the model runs in the closed loops, a massive one with its
    /// mass, unless the process line excludes the massive ones (`/ b t`).
    Loops,
}

/// The card's forbidden on-shell s-channels (`$`) as PDG codes, empty for a card
/// without them.
pub(crate) fn forbidden_onshell(
    parsed: &SupportedCard,
    model: &UFOModel,
) -> Result<Vec<i64>, CliError> {
    forbidden_onshell_ids(parsed, model).map_err(|e| err(ErrorKind::Card, e.to_string()))
}

impl IntegrateArgs {
    /// The channel-allocation rule, defaulted by mode where the flag is absent.
    fn allocation(&self) -> BlockAllocation {
        match self.allocate {
            Some(a) => a.into(),
            None if self.fixed_budget => BlockAllocation::ByAlpha,
            None => BlockAllocation::Neyman,
        }
    }

    /// What this invocation asks the integrator to spend: however many
    /// iterations it takes to reach `--target-rel`, or the fixed
    /// `--neval × --niter` of `--fixed-budget`.
    fn budget(&self) -> Result<Budget, CliError> {
        if self.fixed_budget {
            return Ok(Budget::Fixed {
                neval: self.neval,
                niter: self.niter,
            });
        }
        if !(self.target_rel > 0.0 && self.target_rel < 1.0) {
            return Err(err(
                ErrorKind::Usage,
                format!(
                    "--target-rel must be a relative uncertainty in (0, 1); got {}",
                    self.target_rel
                ),
            ));
        }
        Ok(Budget::Target {
            target_rel: self.target_rel,
            neval: self.neval,
            min_iters: self.min_iters,
            max_iters: self.max_iters,
            max_points: self.max_points,
        })
    }
}

/// The run card a run over `parsed` reads: the `--run-card` file, or without one
/// MadGraph's own default for the process, which for a decay has every cut
/// removed and for a scattering process takes `maxjetflavor` from the incoming
/// partons of its subprocesses ([`GlobalConfig::load_run_card`]), which
/// `facts` supplies and is called for only then. A card that activates a cut
/// no stage applies is refused here, ahead of every stage that costs anything.
pub(crate) fn load_run_card(
    config: &GlobalConfig,
    parsed: &SupportedCard,
    model: &UFOModel,
    facts: impl FnOnce() -> Result<ProcessFacts, CliError>,
) -> Result<RunCard, CliError> {
    load_any_run_card(config, parsed, model, facts).map(|read| read.card)
}

/// [`load_run_card`], with what aMC@NLO's card of a `[QCD]` process says beside its
/// settings, and a warning for each thing it asks for that is not done.
fn load_any_run_card(
    config: &GlobalConfig,
    parsed: &SupportedCard,
    model: &UFOModel,
    facts: impl FnOnce() -> Result<ProcessFacts, CliError>,
) -> Result<NloRunCard, CliError> {
    /// A failure of the card itself, or one `facts` reported in its own terms.
    enum Failure {
        Load(LoadRunCardError),
        Facts(CliError),
    }
    impl From<LoadRunCardError> for Failure {
        fn from(e: LoadRunCardError) -> Self {
            Failure::Load(e)
        }
    }
    let loaded = config.load_any_run_card(parsed, model, || facts().map_err(Failure::Facts));
    let read = loaded.map_err(|failure| match (failure, &config.run_card_path) {
        (Failure::Facts(e), _) => e,
        (Failure::Load(e), Some(path)) => err(
            ErrorKind::Card,
            format!("cannot load the run card {}: {e}", path.display()),
        ),
        (Failure::Load(e), None) => default_card_error(e),
    })?;
    detect_unimplemented(&read.card).map_err(|e| err(ErrorKind::Card, e.to_string()))?;
    for warning in &read.warnings {
        warn!("run card: {warning}");
    }
    Ok(read)
}

fn default_card_error(e: impl std::fmt::Display) -> CliError {
    err(
        ErrorKind::Card,
        format!("cannot build the default run card: {e}"),
    )
}

/// The first bytes of every zstd frame, and so of every diagram artifact.
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// Whether `path` holds a diagram artifact rather than a proc card, read off its
/// first four bytes: a proc card is text, and no text starts with the zstd
/// magic. Stdin (`-`) is always a proc card.
fn is_diagram_artifact(path: &Path) -> bool {
    use std::io::Read;
    if path == Path::new("-") {
        return false;
    }
    let mut head = Vec::with_capacity(ZSTD_MAGIC.len());
    // A file that cannot be opened is left to the proc-card reader, whose
    // refusal names it as the proc card it most likely is.
    let read = std::fs::File::open(path)
        .and_then(|f| f.take(ZSTD_MAGIC.len() as u64).read_to_end(&mut head));
    read.is_ok() && head == ZSTD_MAGIC
}

/// What an integration starts from: the proc card, the model it resolves to,
/// and, from a diagram artifact, the sets it banks.
struct Input {
    parsed: SupportedCard,
    /// The proc card's text, as given or as the diagram artifact records it.
    proc_card: String,
    loaded: LoadedModel,
    /// The one-loop counterterms over the same model, with `--virtual loops`.
    loops: Option<LoopModel>,
    /// The diagram artifact's sets; `None` from a proc card, which is enumerated
    /// once, either for the default run card's facts or after a given run card
    /// is read.
    sets: Option<Vec<DiagramSet>>,
    /// The process facts the diagram artifact banks (`None` for a decay, and
    /// from a proc card).
    facts: Option<ProcessFacts>,
    config: GlobalConfig,
}

/// Read `args.input` as a proc card or a diagram artifact.
///
/// From a diagram artifact the model is the one it embeds, so `--ufo-dir` is
/// refused rather than ignored, and the card it records must parse, in this
/// build, to the process it records.
fn read_input(args: &IntegrateArgs) -> Result<Input, CliError> {
    let path = &args.input;
    if !is_diagram_artifact(path) {
        let (parsed, proc_card) = crate::read_proc_card_text(path, &ParsingOptions::default())?;
        if args.virtuals == Some(VirtualArg::Loops)
            && parsed.perturbative_order() == PerturbativeOrder::Lo
        {
            return Err(err(
                ErrorKind::Usage,
                "--virtual loops asks for one-loop amplitudes, and the process card is at \
                 leading order; write the process with [QCD], or drop the option",
            ));
        }
        let config = GlobalConfig {
            ufo_search_path: assets::resolve_ufo_search_path(
                parsed.model.as_ref(),
                args.ufo_dir.as_deref(),
            )
            .map_err(|e| err(ErrorKind::Model, e))?,
            restrict_path_override: None,
            run_card_path: args.run_card.clone(),
        };
        let failed =
            |e: &dyn std::fmt::Display| err(ErrorKind::Model, format!("failed to load model: {e}"));
        let loop_induced = parsed.perturbative_order() == PerturbativeOrder::LoopInduced;
        let (loaded, loops) = if loop_induced || args.virtuals == Some(VirtualArg::Loops) {
            let (loaded, loops) = config
                .load_loop_model(&parsed.model)
                .map_err(|e| failed(&e))?;
            (loaded, Some(loops))
        } else {
            let loaded = config.load_model(&parsed.model).map_err(|e| failed(&e))?;
            (loaded, None)
        };
        return Ok(Input {
            parsed,
            proc_card,
            loaded,
            loops,
            sets: None,
            facts: None,
            config,
        });
    }
    if let Some(dir) = &args.ufo_dir {
        return Err(err(
            ErrorKind::Usage,
            format!(
                "--ufo-dir {} with the diagram artifact {}: the artifact embeds the restricted \
                 model its diagrams were enumerated against, and no UFO directory is read; drop \
                 --ufo-dir, or integrate the proc card itself to use another model",
                dir.display(),
                path.display()
            ),
        ));
    }
    if args.virtuals == Some(VirtualArg::Loops) {
        return Err(err(
            ErrorKind::Usage,
            format!(
                "--virtual loops with the diagram artifact {}: the model it embeds has no \
                 one-loop counterterms; integrate the proc card itself",
                path.display()
            ),
        ));
    }
    let (artifact, loaded) = DiagramArtifact::read_from_path(path).map_err(|e| {
        err(
            ErrorKind::Artifact,
            format!("cannot read the diagram artifact {}: {e}", path.display()),
        )
        .with_reason(&e)
    })?;
    let parsed = parse_proc_card(&artifact.proc_card, &ParsingOptions::default()).map_err(|e| {
        err(
            ErrorKind::Artifact,
            format!(
                "cannot parse the proc card recorded in {}: {e}; enumerate it again",
                path.display()
            ),
        )
    })?;
    let reparsed = process_string(&parsed)?;
    if reparsed != artifact.process {
        return Err(err(
            ErrorKind::Artifact,
            format!(
                "the proc card recorded in {} parses to `{reparsed}`, but the artifact records \
                 the process `{}`: this build reads the card differently from the one that \
                 enumerated it; enumerate it again",
                path.display(),
                artifact.process
            ),
        ));
    }
    tracing::info!(
        "diagrams: {} ({} sets, digest {})",
        path.display(),
        artifact.sets.len(),
        artifact.diagram_set_digest
    );
    Ok(Input {
        parsed,
        proc_card: artifact.proc_card,
        loaded,
        loops: None,
        sets: Some(artifact.sets),
        facts: artifact.process_facts,
        config: GlobalConfig {
            ufo_search_path: PathBuf::new(),
            restrict_path_override: None,
            run_card_path: args.run_card.clone(),
        },
    })
}

/// The canonical string of the proc card's processes, for artifact metadata
/// ([`SupportedCard::process_string`]).
pub(crate) fn process_string(parsed: &SupportedCard) -> Result<String, CliError> {
    parsed
        .process_string()
        .ok_or_else(|| err(ErrorKind::Card, "proc card has no process"))
}

/// The factorization scale a run read its parton densities at, as the summary
/// names it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FactorizationScale {
    /// The beams read no parton densities: fixed-energy beams, or a decay.
    NoDensities,
    /// The run card's constant, the same on both beams.
    Constant(f64),
    /// A constant on each beam, the two different.
    PerBeam([f64; 2]),
    /// Read off each event, on one beam or both, under the run card's
    /// `dynamical_scale_choice`.
    PerEvent { choice: i64 },
}

impl FactorizationScale {
    /// The scale a run card's prescription reads the densities at. A beam's
    /// fixed scale holds on every event whatever the renormalisation scale or
    /// the clustering does, so the constant cases are read from the fixed
    /// flags alone.
    fn of(card: &RunCard) -> Result<Self, CliError> {
        let closed = match card.beam_mode() {
            BeamMode::FixedEnergy => ClosedForms::FixedBeams,
            _ => ClosedForms::HadronBeams,
        };
        let choice = ScaleChoice::from_run_card_for(card, closed)
            .map_err(|e| err(ErrorKind::Card, format!("run card scale prescription: {e}")))?;
        Ok(match choice.fixed_factorisation_scales() {
            [Some(a), Some(b)] if a == b => FactorizationScale::Constant(a),
            [Some(a), Some(b)] => FactorizationScale::PerBeam([a, b]),
            _ => FactorizationScale::PerEvent {
                choice: choice.choice().as_i64(),
            },
        })
    }

    /// The scale a saved run read its densities at, from the inputs and run
    /// card it records: none where it read no density, and otherwise what
    /// [`FactorizationScale::of`] makes of its card, as the run itself did.
    pub(crate) fn recorded_in(artifact: &IntegrateArtifact) -> Result<Self, CliError> {
        match artifact.inputs.pdf {
            PdfInput::None => Ok(FactorizationScale::NoDensities),
            PdfInput::Lhapdf { .. } => Self::of(&artifact.run_card),
        }
    }

    /// What the artifact records: the constant where one describes the whole
    /// run, and `None` where none does.
    fn recorded(self) -> Option<f64> {
        match self {
            FactorizationScale::Constant(mu) => Some(mu),
            _ => None,
        }
    }

    fn object(self) -> MuF {
        match self {
            FactorizationScale::NoDensities => MuF::NoDensities,
            FactorizationScale::Constant(gev) => MuF::Constant { gev },
            FactorizationScale::PerBeam(gev) => MuF::PerBeam { gev },
            FactorizationScale::PerEvent { choice } => MuF::PerEvent {
                dynamical_scale_choice: choice,
            },
        }
    }
}

impl std::fmt::Display for FactorizationScale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FactorizationScale::NoDensities => f.write_str("no parton densities"),
            FactorizationScale::Constant(mu) => write!(f, "μF = {mu} GeV"),
            FactorizationScale::PerBeam([a, b]) => write!(f, "μF = {a} GeV, {b} GeV by beam"),
            FactorizationScale::PerEvent { choice } => {
                write!(f, "μF dynamical, choice {choice}")
            }
        }
    }
}

/// `value ± error` of `observable` in its reported unit (pb, or GeV for a
/// width), printed by [`fmt_si_measured`] under one SI-prefixed barn or
/// electronvolt unit: a 9e-6 pb cross section is `8.6812 ± 0.0023 ab`, a
/// 2e-7 GeV width `200.1 ± 1.2 eV`.
pub(crate) fn measurement(observable: Observable, value: f64, error: f64) -> String {
    let (base, unit) = match observable {
        Observable::CrossSection => (PICOBARN, "b"),
        Observable::PartialWidth => (GEV, "eV"),
    };
    fmt_si_measured(value * base, error * base, unit)
}

/// What the stored unweighting maxima's scan seed is derived from the
/// integration seed by.
const MAXIMA_SCAN_SEED_OFFSET: u64 = 0x5CA7_1A7E;

/// The scan budget the stored maxima are scanned under: `generate`'s default
/// `--scan-points`, so a default generation reads them.
const STORED_SCAN_BUDGET: ScanBudget = ScanBudget::IntegrationShare;

/// Scan every channel's unweighting maximum on the artifact's frozen grids, as
/// `generate` would under its default `--scan-points` and `--max-truncation`,
/// so that every generation asking for those reads them instead of scanning.
/// The scan's wall time is logged: `integrate` pays it once, where each
/// `generate` job would pay it again.
///
/// A card whose squared-order selection keeps signed interference has no
/// unweighting to scan for ([`GenerateError::SignedMatrixElement`]): its
/// artifact stores no maxima, the reason is logged, and `generate` refuses it
/// with that same message.
///
/// A stop request raised during the scan abandons it, and the artifact stores
/// no maxima: what `generate` then scans for itself. Every other scan error is
/// the run's.
fn scan_stored_maxima(
    artifact: &IntegrateArtifact,
    parsed: &SupportedCard,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    densities: Option<&(PdfSet, PdfMember)>,
    seed: u64,
    stop: &StopSignal,
) -> Result<Option<StoredMaxima>, CliError> {
    let clock = std::time::Instant::now();
    // The scan runs `generate`'s stages, whose progress would restart this
    // run's positions and group counts.
    let _quiet = progress::mute();
    let inputs = InputsRead {
        pdf: None,
        grid_sha256: String::new(),
        systematics: Vec::new(),
    };
    let assets = GenerateAssets {
        card: parsed,
        model,
        evaluated,
        pdf: densities.map(|(set, member)| (set, member)),
        inputs: &inputs,
        systematics: None,
    };
    let maxima = match scan_maxima(
        artifact,
        &assets,
        &artifact.generate,
        STORED_SCAN_BUDGET,
        default_max_rule(SampleStrategy::Quota),
        seed ^ MAXIMA_SCAN_SEED_OFFSET,
        Some(stop),
    ) {
        Ok(maxima) => maxima,
        Err(signed @ GenerateError::SignedMatrixElement { .. }) => {
            tracing::info!("maxima:   not stored: {signed}");
            return Ok(None);
        }
        Err(GenerateError::ScanStopped) => {
            tracing::warn!(
                "maxima:   not stored: the scan was stopped after {:.2} s; generate scans them",
                clock.elapsed().as_secs_f64()
            );
            return Ok(None);
        }
        Err(e) => {
            return Err(err(
                ErrorKind::Run,
                format!("cannot scan the unweighting maxima: {e}"),
            ))
        }
    };
    tracing::info!(
        "maxima:   scanned for generate in {:.2} s ({} channels, scan seed {})",
        clock.elapsed().as_secs_f64(),
        maxima.channels.len(),
        maxima.seed
    );
    Ok(Some(maxima))
}

/// The metadata printed and banked for a completed run, independent of beam mode.
struct RunOutput {
    process: String,
    /// What the integral measures: a cross section, or a decay's partial width.
    observable: Observable,
    /// The parton densities the run read.
    pdf: PdfInput,
    mu_f: FactorizationScale,
    sqrt_s: f64,
    /// One trained grid per phase-space channel, in channel order.
    channels: Vec<ChannelGrid>,
    /// The phase-space maps the run integrated under, every choice settled.
    maps: MapChoices,
    /// [`channel_map_digest`] of the channels the grids were trained through.
    channel_map_digest: String,
    /// The rule the integrand refined its grids under.
    grid_rule: GridRule,
    /// The fewest accepted points a channel's iteration needed before its grid
    /// was refined on them.
    min_refine_accepted: usize,
    /// How many points the integration evaluated at once.
    lane_width: LaneWidth,
    /// The floor the surveyed selection weights were raised to.
    alpha_floor: Option<f64>,
    result: VegasResult,
    convergence: ConvergenceReport,
    /// The integrand's own count over the integration's points.
    census: PointCensus,
    /// Each final-state phase space's total, at proton beams.
    multiplicities: Vec<MultiplicityTotal>,
    /// Each final-state phase space's α-survey estimate, in part order; empty
    /// for fixed-energy beams and decays.
    surveys: Vec<Option<SurveyEstimate>>,
    /// Every integrated evaluator's configuration shares.
    configurations: Vec<ConfigShare>,
    /// The parton densities' set and member, at proton beams: the unweighting
    /// scan reads them again.
    densities: Option<(PdfSet, PdfMember)>,
}

/// Convert one channel's integration into the artifact record, with its term's
/// integral and error in the observable's reported unit (picobarns, or GeV for a
/// decay) and the composition its map was built by.
fn bank_channel(
    key: ChannelKey,
    c: &ChannelIntegration,
    sampler: Option<ChannelSampler>,
    members: Vec<ChannelMember>,
    observable: Observable,
) -> ChannelGrid {
    let unit = observable.per_natural_unit();
    ChannelGrid {
        key,
        alpha: c.alpha,
        neval: c.neval,
        grid: c.grid.clone(),
        sigma_pb: c.result.integral * unit,
        sigma_err_pb: c.result.std_dev * unit,
        chi2_per_dof: c.result.chi2_per_dof,
        sampler,
        members,
    }
}

/// Report the configurations the cross section is spread over and check that
/// their shares sum to it: the weights partition every point's value, so a
/// difference past rounding is a configuration dropped or counted twice.
fn report_configurations(configurations: &[ConfigShare], sigma: f64, observable: Observable) {
    let summed: f64 = configurations.iter().map(|c| c.sigma).sum();
    let carried = configurations
        .iter()
        .filter(|c| c.configuration.is_some() && c.sigma != 0.0)
        .count();
    info!(
        "configs:  {} configurations carry the {} (`vibegraph inspect` lists them)",
        carried,
        observable.symbol(),
    );
    if (summed - sigma).abs() > 1e-9 * sigma.abs() {
        warn!(
            "the configuration shares sum to {summed:e}, the {} is {sigma:e}",
            observable.symbol()
        );
    }
}

fn enumeration_error(e: impl std::fmt::Display) -> CliError {
    err(
        ErrorKind::Process,
        format!("failed to enumerate process: {e}"),
    )
}

/// What a run of a `[QCD]` process card starts from, its run card read.
struct NextToLeading {
    mode: ModeObject,
    read: NloRunCard,
    parsed: SupportedCard,
    process: String,
    proc_card: String,
    loaded: LoadedModel,
    /// With `--virtual loops`.
    loops: Option<LoopModel>,
    /// Whether the input is a diagram artifact, whose model has no counterterms.
    from_artifact: bool,
    /// The Born diagrams, where they are enumerated already.
    sets: Option<Vec<DiagramSet>>,
    config: GlobalConfig,
}

/// The fixed-order or the matched run of a `[QCD]` process card.
///
/// Without `--virtual` the one-loop amplitudes are the closed form where it covers every
/// subprocess. Elsewhere the model is loaded again with its counterterms, and the Born
/// diagrams are enumerated again over that load, which is the one the loops answer for.
fn run_next_to_leading(
    args: &IntegrateArgs,
    inputs: NextToLeading,
    out_path: &Path,
    network: NetworkPolicy,
) -> Result<(), CliError> {
    let NextToLeading {
        mode,
        read,
        parsed,
        process,
        proc_card,
        mut loaded,
        mut loops,
        from_artifact,
        sets,
        config,
    } = inputs;
    mode.log();
    let spelling = read.spelling();
    let (rc, generate_settings) =
        (read.card.split()).map_err(|e| err(ErrorKind::Card, e.to_string()))?;
    let seed = rc.integration_seed(args.seed);
    let proton = rc.beam_mode() == BeamMode::Proton;
    phase::plan(&phase::nlo_phases(!from_artifact, proton, args.check));
    tui::state::describe_process(&process, observable_of(&parsed));

    let bind = |loaded: &LoadedModel| {
        let (model, model_id) = (&loaded.model, &loaded.identity);
        tui::state::describe_model(
            &model_id.label(),
            &model_id.digest,
            model.particles.len(),
            model.vertices.len(),
            model.couplings.len(),
        );
        bind_param_card(args.param_card.as_deref(), model, &model_id.restrict)
    };
    let enumerate = |model: &UFOModel| {
        generate_from_proc_card_in(&parsed, model, args.parallel.enumeration())
            .map_err(enumeration_error)
    };
    let mut bound = bind(&loaded)?;
    let mut sets = match sets {
        Some(sets) => sets,
        None => {
            let mut enumeration = phase::start(PhaseName::Enumerate);
            let sets = enumerate(&loaded.model)?;
            size_sets(&mut enumeration, &sets);
            enumeration.end();
            sets
        }
    };
    let source = match args.virtuals {
        Some(option) => Source::of_option(option),
        None => match Source::closed_form(&sets, &bound.evaluated) {
            Ok(source) => source,
            Err(closed_form) => {
                let none = |why: &str| {
                    err(
                        ErrorKind::Process,
                        format!("no next-to-leading-order cross section: {closed_form}, and {why}"),
                    )
                };
                if from_artifact {
                    return Err(none(
                        "the model that the diagram artifact embeds has no one-loop counterterms \
                         to compute the loop diagrams with; integrate the proc card itself",
                    ));
                }
                let (reloaded, counterterms) = config
                    .load_loop_model(&parsed.model)
                    .map_err(|e| none(&format!("the loop diagrams need a model with them: {e}")))?;
                loaded = reloaded;
                loops = Some(counterterms);
                bound = bind(&loaded)?;
                sets = enumerate(&loaded.model)?;
                Source::loops_for_want_of(&closed_form)
            }
        },
    };
    source.log();
    let quarks = quark_loops(&parsed, &sets, &bound.evaluated)
        .map_err(|e| err(ErrorKind::Process, e.to_string()))?;

    let BoundParamCard {
        evaluated,
        moved,
        text: param_card,
        ..
    } = bound;
    let spelled = |e: CliError| match spelling {
        Some(spelling) => e.noting(ErrorKind::Card, spelling),
        None => e,
    };
    if mode.is_matched() {
        let setup = matched::Setup {
            mode,
            source,
            process,
            proc_card,
            param_card,
            loaded: &loaded,
            loops,
            quarks,
            sets: &sets,
            evaluated: &evaluated,
            moved,
            run_card: rc,
            generate: generate_settings,
            seed,
        };
        return matched::run(args, setup, out_path, network).map_err(spelled);
    }
    let inputs = nlo::NloInputs {
        mode,
        source,
        process,
        proc_card,
        param_card,
        model: ModelRef {
            label: loaded.identity.label(),
            digest: loaded.identity.digest.clone(),
        },
        ufo: &loaded.model,
        sets: &sets,
        evaluated: &evaluated,
        loops,
        quarks,
        rc: &rc,
        seed,
    };
    nlo::run(args, inputs, network).map_err(spelled)
}

pub(crate) fn run(args: &IntegrateArgs, network: NetworkPolicy) -> Result<(), CliError> {
    args.parallel
        .install()
        .map_err(|e| err(ErrorKind::Usage, e))?;
    let grid_rule = args.grid.rule()?;
    if !grid_rule.is_default() {
        info!("VEGAS grid rule: {grid_rule:?}");
    }

    let input_phase = phase::start(PhaseName::Input);
    let Input {
        parsed,
        proc_card,
        loaded,
        loops,
        sets,
        facts,
        config,
    } = read_input(args)?;
    input_phase.end();
    let next_to_leading = parsed.perturbative_order() == PerturbativeOrder::NloQcd;
    let loop_induced = parsed.perturbative_order() == PerturbativeOrder::LoopInduced;
    // Refuse to clobber an existing artifact before spending the integration.
    let refuse_existing = |file: &str| {
        let out_path = args.out.join(file);
        if !args.force && out_path.exists() {
            return Err(err(
                ErrorKind::Io,
                format!(
                    "{} already exists (pass --force to overwrite)",
                    out_path.display()
                ),
            ));
        }
        Ok(out_path)
    };
    if args.matched == Some(ShowerArg::Pythia8) {
        matched::refuse_options(args, next_to_leading)?;
    }
    if next_to_leading {
        nlo::refuse_lo_options(args, "[QCD]")?;
    }
    if loop_induced {
        nlo::refuse_lo_options(args, "[noborn=QCD]")?;
        loop_induced::require_run_card(args)?;
    }
    let process = process_string(&parsed)?;
    let (model, model_id) = (loaded.model.clone(), loaded.identity.clone());
    let pool = args.parallel.enumeration();
    let leading_order_path = (!next_to_leading)
        .then(|| {
            refuse_existing(if loop_induced {
                loop_induced::RECORD_FILENAME
            } else {
                GRID_FILENAME
            })
        })
        .transpose()?;
    // From a proc card, the default run card's facts are read off the card's
    // own enumeration, which the run then integrates.
    let mut enumerated = None;
    let read = load_any_run_card(&config, &parsed, &model, || {
        if sets.is_some() {
            return facts.clone().ok_or_else(|| {
                err(
                    ErrorKind::Artifact,
                    format!(
                        "the diagram artifact {} records no process facts for a scattering \
                         card; enumerate it again",
                        args.input.display()
                    ),
                )
            });
        }
        let mut enumeration = phase::start(PhaseName::Enumerate);
        let lines = enumerate_lines_in(&parsed, &model, pool).map_err(enumeration_error)?;
        let facts = process_facts(&parsed, &model, &lines, pool).map_err(default_card_error)?;
        size_sets(&mut enumeration, &lines.sets);
        enumeration.end();
        enumerated = Some(lines.sets);
        Ok(facts)
    })?;
    let out_path = match leading_order_path {
        Some(path) => path,
        None => {
            let mode = ModeObject::of(args.matched, &read)?;
            if mode.is_matched() {
                matched::refuse_options(args, next_to_leading)?;
                read.refuse_for_events()
                    .map_err(|e| err(ErrorKind::Card, e.to_string()))?;
            }
            let out_path = refuse_existing(if mode.is_matched() {
                matched::ARTIFACT_FILENAME
            } else {
                nlo::RECORD_FILENAME
            })?;
            let inputs = NextToLeading {
                mode,
                read,
                parsed,
                process,
                proc_card,
                loaded,
                loops,
                from_artifact: sets.is_some(),
                sets: sets.or(enumerated),
                config,
            };
            return run_next_to_leading(args, inputs, &out_path, network);
        }
    };
    let card = read.card;
    let split = if parsed.is_decay() {
        card.split_decay()
    } else {
        card.split()
    };
    let (rc, generate_settings) = split.map_err(|e| err(ErrorKind::Card, e.to_string()))?;
    rc.refuse_next_to_leading_settings()
        .map_err(|e| err(ErrorKind::Card, e.to_string()))?;
    let seed = rc.integration_seed(args.seed);
    let proton = !parsed.is_decay() && rc.beam_mode() == BeamMode::Proton;
    phase::plan(&if loop_induced {
        phase::loop_induced_phases(args.check)
    } else {
        phase::integrate_phases(sets.is_none(), proton, args.check)
    });
    tui::state::describe_model(
        &model_id.label(),
        &model_id.digest,
        model.particles.len(),
        model.vertices.len(),
        model.couplings.len(),
    );
    tui::state::describe_process(&process, observable_of(&parsed));

    let BoundParamCard {
        evaluated,
        moved,
        text: param_card,
        ..
    } = bind_param_card(args.param_card.as_deref(), &model, &model_id.restrict)?;
    if loop_induced {
        let inputs = loop_induced::Inputs {
            process,
            card: &parsed,
            proc_card,
            param_card,
            model: ModelRef {
                label: model_id.label(),
                digest: model_id.digest,
            },
            evaluated: &evaluated,
            loops: &loops.expect("a loop-induced card loads its model with counterterms"),
            rc: &rc,
            seed,
        };
        return loop_induced::run(args, inputs, network);
    }
    let sets = match sets.or(enumerated) {
        Some(sets) => sets,
        None => {
            let mut enumeration = phase::start(PhaseName::Enumerate);
            let sets =
                generate_from_proc_card_in(&parsed, &model, pool).map_err(enumeration_error)?;
            size_sets(&mut enumeration, &sets);
            enumeration.end();
            sets
        }
    };
    // `identical_decay_pairing = single` reduces each decay-chain set to MadGraph's
    // one pairing before anything reads it, so the cuts, windows, integrand and
    // artifact all see the same diagrams.
    let sets = select_pairing(sets, rc.identical_decay_pairing());
    // Each set is compiled once, across the pool, for the probe and the integrand
    // alike, so the probe's phase holds the run's compiles.
    let mut probe_phase = phase::start(PhaseName::AmplitudeProbe);
    let compiled = compile_classes(&sets, &model, &evaluated);
    let (amplitude_probe, evaluators) =
        amplitude_probe::measure_compiled(&sets, compiled, &evaluated)
            .map_err(|e| err(ErrorKind::Process, e.to_string()))?;
    let precompiled: Vec<Option<AmplitudeEvaluator>> = evaluators.into_iter().map(Some).collect();
    probe_phase.size("diagram_sets", sets.len());
    probe_phase.end();

    let process_label = process.clone();
    let output = match rc.beam_mode() {
        _ if parsed.is_decay() => integrate_fixed_energy(
            args,
            &parsed,
            &sets,
            precompiled,
            &model,
            &evaluated,
            &rc,
            process,
            seed,
        )?,
        BeamMode::Proton => integrate_proton(
            args,
            &parsed,
            &sets,
            precompiled,
            &model,
            &evaluated,
            &rc,
            process,
            seed,
            network,
            generate_settings
                .systematics
                .request
                .as_ref()
                .filter(|_| generate_settings.systematics.enabled),
        )?,
        BeamMode::FixedEnergy => integrate_fixed_energy(
            args,
            &parsed,
            &sets,
            precompiled,
            &model,
            &evaluated,
            &rc,
            process,
            seed,
        )?,
    };

    let Some(output) = output else {
        output::text_line(format_args!("check ok: {process_label}"));
        output::result(&CheckResult {
            check: "ok",
            process: process_label,
            model: ModelRef {
                label: model_id.label(),
                digest: model_id.digest.clone(),
            },
            seed,
        });
        return Ok(());
    };

    // A run stopped before its warm-up finished kept no iteration, so its terms
    // are combined over nothing and its grids were never refined past the ones
    // the discard exists to throw away. There is no cross section to print and
    // no artifact worth banking; refusing is what keeps a stopped run from
    // reading downstream as a completed one.
    if output.convergence.kept_iterations == 0 {
        return Err(err(
            ErrorKind::Support,
            "stopped before any iteration was kept: nothing was measured, and no artifact \
             was written",
        ));
    }
    let conv = &output.convergence;
    info!(
        "support:  {} of {} kept points carry weight (effective sample size {:.0}); {} of {} \
         integration points passed the cuts",
        conv.nonzero_points,
        conv.kept_points,
        conv.effective_points,
        output.census.passed_cuts,
        output.census.evaluated,
    );
    if output.census.degenerate > 0 {
        warn!(
            "{} of {} integration points were zeroed as degenerate (an outgoing momentum with no \
             energy or not finite, or a scale clustering with a non-finite measure): points on \
             the boundary of phase space, reached through rounding; a share beyond a handful \
             points at a map that draws outside its range",
            output.census.degenerate, output.census.evaluated,
        );
    }
    // A cross section no point carries, or only a handful do, is not a result:
    // refused before it is printed or banked, so nothing downstream reads it.
    check_support(conv, output.census).map_err(|e| {
        let zero = zero_coupling_subprocesses(&sets, &model, &evaluated);
        let cause = if matches!(e, SupportError::MatrixElementZero { .. }) && !zero.is_empty() {
            format!(" ({})", zero.join("; "))
        } else {
            String::new()
        };
        err(
            ErrorKind::Support,
            format!("{e}{cause}; no artifact was written"),
        )
    })?;

    let observable = output.observable;
    let sigma_pb = output.result.integral * observable.per_natural_unit();
    let sigma_err_pb = output.result.std_dev * observable.per_natural_unit();

    info!("process:  {}", output.process);
    info!("model:    {} ({})", model_id.label(), model_id.digest);
    if !moved.is_empty() {
        info!(
            "params:   {}",
            moved
                .iter()
                .map(|m| format!("{} = {}", m.name, m.value))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    match observable {
        Observable::CrossSection => {
            if let PdfInput::Lhapdf {
                lhaid, set, member, ..
            } = &output.pdf
            {
                info!("PDF set:  {set} (member {member}, lhaid {lhaid})");
            }
            info!("√s:       {} GeV,  {}", output.sqrt_s, output.mu_f);
        }
        Observable::PartialWidth => {
            info!(
                "decay:    at rest, M = {} GeV, no parton densities",
                output.sqrt_s
            );
        }
    }
    info!(
        "VEGAS:    {} evals over {} iters, seed {} (χ²/dof = {:.3})",
        conv.points,
        conv.iterations,
        seed,
        Chi2PerDof(output.result.chi2_per_dof)
    );
    if output.channels.len() > 1 {
        let total_neval: usize = output.channels.iter().map(|c| c.neval).sum();
        info!(
            "channels: {} grids, {} evals in the last iteration, allocated {}",
            output.channels.len(),
            total_neval,
            match args.allocation() {
                BlockAllocation::ByAlpha => "by α",
                BlockAllocation::Neyman => "by αⱼσⱼ (Neyman)",
            }
        );
    }
    if let Some(target) = conv.target_rel {
        // Price the caps at what an iteration really costs rather than at
        // `--neval`: on a process with more channels than the per-channel floor
        // leaves room for, the two differ by a factor, and both caps then bind
        // somewhere the flags on the command line do not suggest.
        if conv.points_per_iteration > args.neval {
            info!(
                "budget:   an iteration spends {} evaluations against the {} asked for, so \
                 --max-points {} allows {} iterations and --max-iters {} would cost {}",
                conv.points_per_iteration,
                args.neval,
                args.max_points,
                args.max_points / conv.points_per_iteration.max(1) as u64,
                args.max_iters,
                args.max_iters as u64 * conv.points_per_iteration as u64,
            );
        }
        info!(
            "target:   {:.4}% relative to Σ|w| = {}, {} after {} iterations and {} \
             evaluations (quoted {:.4}% of |σ|, consistency-scaled {:.4}% of Σ|w|)",
            100.0 * target,
            measurement(
                observable,
                conv.sigma_abs * observable.per_natural_unit(),
                sigma_err_pb
            ),
            match conv.stop {
                StopReason::TargetMet => "met",
                StopReason::TargetForecast => {
                    "met by the pilot and FORECAST for the reported stage, whose own error is above it"
                }
                StopReason::MaxIters => "GAVE UP on the iteration cap",
                StopReason::MaxPoints => "GAVE UP on the evaluation cap",
                StopReason::Aborted => "ABANDONED at the operator's request",
                StopReason::Budget => "unreachable",
                StopReason::Constant => "met exactly (constant integrand, drawn once)",
            },
            conv.iterations,
            conv.points,
            100.0 * conv.achieved_rel,
            100.0 * conv.scaled_rel,
        );
        if let Some(pilot) = &conv.pilot {
            let unit = observable.per_natural_unit();
            info!(
                "pilot:    {} over {} kept iterations and {} evaluations chose the iteration \
                 count; the result is {} fresh iterations from its grids, and the pilot's own \
                 estimate is not reported",
                measurement(observable, pilot.integral * unit, pilot.std_dev * unit),
                pilot.kept_iterations,
                pilot.points,
                conv.kept_iterations,
            );
        }
    }
    // The command's result, and the reason `stdout` carries nothing else: a
    // caller pipes this to read the cross section, at any verbosity. A cross
    // section or a partial width spans many decades — `h > e+ e- mu+ mu-` is
    // `2e-7` GeV — so its digits are set by its error, not by a decimal count.
    output::text_line(format_args!(
        "{} = {}",
        observable.symbol(),
        measurement(observable, sigma_pb, sigma_err_pb)
    ));

    report_configurations(&output.configurations, sigma_pb, observable);

    let bank = phase::start(PhaseName::Bank);
    let mut artifact = IntegrateArtifact {
        format_version: FORMAT_VERSION,
        enumeration_version: ENUMERATION_VERSION,
        model_reader_version: vibegraph::ufo::reader_version::MODEL_READER_VERSION,
        writer_version: Some(vibegraph::artifact::WRITER_VERSION.to_string()),
        stored_maxima: None,
        min_refine_accepted: Some(u32::try_from(output.min_refine_accepted).unwrap_or(u32::MAX)),
        lanes: match output.lane_width.lanes() {
            1 => None,
            n => Some(u32::try_from(n).expect("a lane width fits a u32")),
        },
        process: output.process,
        proc_card,
        model: model_id,
        inputs: RunInputs {
            pdf: output.pdf,
            params: moved,
            decays: evaluated.decay_tables().to_vec(),
        },
        mu_f: output.mu_f.recorded(),
        sqrt_s_had: output.sqrt_s,
        neval: args.neval,
        niter: output.convergence.iterations,
        seed,
        run_card: rc,
        generate: generate_settings,
        channels: output.channels,
        sigma_pb,
        sigma_err_pb,
        sigma_abs_pb: Some(conv.sigma_abs * observable.per_natural_unit()),
        chi2_per_dof: output.result.chi2_per_dof,
        multiplicities: output.multiplicities,
        maps: output.maps,
        grid_rule: Some(output.grid_rule),
        channel_map_digest: output.channel_map_digest,
        alpha_floor: output.alpha_floor,
        embedded: EmbeddedModel::of(&loaded),
        param_card,
        diagram_set_digest: diagram_set_digest(&sets),
        sets,
        amplitude_probe,
        configurations: output.configurations,
    };
    // A stopped run banks what it has now: the batch system's kill follows
    // its stop request by minutes, and the scan costs about an iteration.
    let stop = tui::stop_signal();
    artifact.stored_maxima = if args.no_maxima_scan {
        info!("maxima:   not stored: --no-maxima-scan; generate scans them");
        None
    } else if stop.requested() {
        warn!("maxima:   not stored: the run was stopped; generate scans them");
        None
    } else {
        scan_stored_maxima(
            &artifact,
            &parsed,
            &model,
            &evaluated,
            output.densities.as_ref(),
            seed,
            &stop,
        )?
    };

    std::fs::create_dir_all(&args.out).map_err(|e| {
        err(
            ErrorKind::Io,
            format!("cannot create output directory {}: {e}", args.out.display()),
        )
    })?;
    artifact
        .write_to_path(&out_path, args.force)
        .map_err(|e| err(ErrorKind::Io, e.to_string()))?;
    bank.end();
    output::text_line(format_args!("wrote {}", out_path.display()));
    output::result(&result_object(
        &artifact,
        &out_path,
        observable,
        Some(RunRecord {
            convergence: conv,
            lanes: output.lane_width.lanes(),
            surveys: &output.surveys,
        }),
    )?);

    Ok(())
}

/// What a run measured that its artifact does not record: how the integration
/// spent its iterations, and each part's α-survey estimate.
pub(crate) struct RunRecord<'a> {
    pub(crate) convergence: &'a ConvergenceReport,
    /// How many points the integration evaluated at once.
    pub(crate) lanes: usize,
    /// Per multiplicity part, in part order; empty where nothing was surveyed
    /// per part.
    pub(crate) surveys: &'a [Option<SurveyEstimate>],
}

/// What a saved integration of `observable` measured, as the `result` object
/// `integrate` emits for the artifact it wrote at `path` and `inspect` emits for
/// the one it reads there.
pub(crate) fn result_object(
    artifact: &IntegrateArtifact,
    path: &Path,
    observable: Observable,
    record: Option<RunRecord<'_>>,
) -> Result<IntegrateResult, CliError> {
    let run = record.as_ref().map(|r| r.convergence);
    let unit = observable.per_natural_unit();
    Ok(IntegrateResult {
        process: artifact.process.clone(),
        model: ModelRef {
            label: artifact.model.label(),
            digest: artifact.model.digest.clone(),
        },
        observable: observable.into(),
        unit: observable.unit(),
        sigma: artifact.sigma_pb,
        sigma_err: artifact.sigma_err_pb,
        sigma_abs: artifact.sigma_abs_pb,
        chi2_per_dof: artifact.chi2_per_dof,
        mu_f: FactorizationScale::recorded_in(artifact)?.object(),
        seed: artifact.seed,
        stop_reason: run.map(|r| r.stop.into()),
        target_rel: run.and_then(|r| r.target_rel),
        rel_err_quoted: run.map(|r| r.achieved_rel),
        lanes: Some(
            record
                .as_ref()
                .map_or_else(|| artifact.lanes.map_or(1, |n| n as usize), |r| r.lanes),
        ),
        rel_err_scaled: run.map(|r| r.scaled_rel),
        stop_denominator: run
            .and_then(|r| r.target_rel)
            .map(|_| StopDenominator::SigmaAbs),
        min_wall_s_lower_bound: run.and_then(|r| r.min_wall_s_lower_bound),
        first_iteration_below_target: run.and_then(|r| r.first_iteration_below_target),
        projected_wall_s: run.and_then(|r| r.projected_wall_s),
        projected_cap_hit: run.and_then(|r| r.projected_cap_hit),
        pilot: run.and_then(|r| r.pilot).map(|p| PilotResult {
            stop_reason: p.stop.into(),
            iterations: p.iterations,
            kept_iterations: p.kept_iterations,
            points: p.points,
            sigma: p.integral * unit,
            sigma_err: p.std_dev * unit,
            rel_err_scaled: p.scaled_rel,
        }),
        iterations: run
            .map(|r| {
                r.per_iteration
                    .iter()
                    .map(|i| IterationResult::of(i, unit))
                    .collect()
            })
            .unwrap_or_default(),
        surveys: record
            .as_ref()
            .map(|r| {
                r.surveys
                    .iter()
                    .zip(&artifact.multiplicities)
                    .filter_map(|(survey, part)| {
                        survey
                            .as_ref()
                            .map(|s| SurveyResult::of(s, part.final_state, unit))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        multiplicities: artifact
            .multiplicities
            .iter()
            .map(|m| MultiplicityResult {
                final_state: m.final_state,
                process_ids: m.process_ids.clone(),
                final_masses: m.final_masses.clone(),
                channels: m.channels,
                sigma: m.sigma_pb,
                sigma_err: m.sigma_err_pb,
                chi2_per_dof: m.chi2_per_dof,
            })
            .collect(),
        channels: artifact
            .channels
            .iter()
            .map(|c| ChannelResult {
                key: channel_key_object(c.key),
                alpha: c.alpha,
                neval: c.neval,
                sigma: c.sigma_pb,
                sigma_err: c.sigma_err_pb,
                chi2_per_dof: c.chi2_per_dof,
            })
            .collect(),
        artifact: path.display().to_string(),
        format_version: artifact.format_version,
        enumeration_version: artifact.enumeration_version,
        model_reader_version: artifact.model_reader_version,
        writer_version: artifact.writer_version.clone(),
        vibegraph_version: run.is_some().then_some(env!("VIBEGRAPH_VERSION")),
        diagram_set_digest: artifact.diagram_set_digest.clone(),
        param_card: artifact.param_card.is_some(),
        configurations: artifact
            .configurations
            .iter()
            .map(|c| ConfigurationResult {
                set: c.set,
                label: artifact
                    .sets
                    .get(c.set)
                    .map(DiagramSet::label)
                    .unwrap_or_default(),
                configuration: c.configuration,
                diagrams: c.diagrams.clone(),
                contact_diagrams: c.contact_diagrams.clone(),
                members: c.members.iter().map(|m| m.set).collect(),
                sigma: c.sigma,
                sigma_err: c.sigma_err,
                share: if artifact.sigma_pb != 0.0 {
                    c.sigma / artifact.sigma_pb
                } else {
                    0.0
                },
            })
            .collect(),
    })
}

/// What a card's integral measures: a decay's partial width, or a cross
/// section.
pub(crate) fn observable_of(parsed: &SupportedCard) -> Observable {
    if parsed.is_decay() {
        Observable::PartialWidth
    } else {
        Observable::CrossSection
    }
}

/// What a saved run's integral measures, as the proc card it records says.
pub(crate) fn recorded_observable(artifact: &IntegrateArtifact) -> Result<Observable, CliError> {
    let parsed = parse_proc_card(&artifact.proc_card, &ParsingOptions::default()).map_err(|e| {
        err(
            ErrorKind::Artifact,
            format!("cannot parse the proc card the artifact records: {e}"),
        )
    })?;
    Ok(observable_of(&parsed))
}

pub(crate) fn channel_key_object(key: ChannelKey) -> ChannelKeyObject {
    match key {
        ChannelKey::Whole => ChannelKeyObject::Whole,
        ChannelKey::Channel { channel } => ChannelKeyObject::Channel { channel },
        ChannelKey::GroupChannel { group, channel } => {
            ChannelKeyObject::GroupChannel { group, channel }
        }
        ChannelKey::MultiplicityChannel {
            final_state,
            group,
            channel,
        } => ChannelKeyObject::MultiplicityChannel {
            final_state,
            group,
            channel,
        },
        ChannelKey::MergedChannel {
            final_state,
            group,
            channel,
            pairs,
        } => ChannelKeyObject::MergedChannel {
            final_state,
            group,
            channel,
            pairs,
        },
    }
}

/// A `--param-card` bound to the model.
pub(crate) struct BoundParamCard {
    pub(crate) evaluated: EvaluatedModel,
    /// The parameters the card moved off the restricted defaults.
    pub(crate) moved: Vec<MovedParam>,
    /// The card's text, with each `Auto` width written as computed
    /// ([`resolved_card_text`]); `None` without a card.
    pub(crate) text: Option<String>,
    /// The widths the card set to `Auto`, as computed.
    pub(crate) auto_widths: Vec<ComputedWidth>,
}

/// The model evaluated at `--param-card`: the defaults, none moved and no text
/// without a card. The defaults are bound like a card, so what binding refuses
/// of them (a negative mass) is refused without a card too.
pub(crate) fn bind_param_card(
    path: Option<&Path>,
    model: &Arc<UFOModel>,
    restriction: &str,
) -> Result<BoundParamCard, CliError> {
    let Some(path) = path else {
        let bound =
            bind_card_under(model.clone(), &ParamCard::default(), restriction).map_err(|e| {
                err(
                    ErrorKind::Model,
                    format!("the model's default parameters: {e}"),
                )
            })?;
        return Ok(BoundParamCard {
            evaluated: bound.evaluated,
            moved: bound.moved,
            text: None,
            auto_widths: Vec::new(),
        });
    };
    let text = std::fs::read_to_string(path).map_err(|e| {
        err(
            ErrorKind::Card,
            format!("cannot read the param card {}: {e}", path.display()),
        )
    })?;
    let card: ParamCard = text.parse().map_err(|e| {
        err(
            ErrorKind::Card,
            format!("cannot read the param card {}: {e}", path.display()),
        )
    })?;
    let bound = bind_card_under(model.clone(), &card, restriction)
        .map_err(|e| err(ErrorKind::Card, format!("{}: {e}", path.display())))?;
    for ignored in &bound.ignored {
        match &ignored.why {
            IgnoredBecause::Computed { param, computed } => warn!(
                "{}: {} {} sets {} to {}, which the model computes as {}; the card's value is \
                 ignored",
                path.display(),
                ignored.block,
                ignored.code,
                param,
                ignored.card,
                computed,
            ),
            IgnoredBecause::NoParticleTable { channels } => warn!(
                "{}: the decay table ({} channels) below DECAY {} is for a particle the model does \
                 not have, so the table is ignored",
                path.display(),
                channels,
                ignored.code,
            ),
            IgnoredBecause::NoParticleAuto => warn!(
                "{}: DECAY {} Auto is for a particle the model does not have, so the entry is \
                 ignored",
                path.display(),
                ignored.code,
            ),
            IgnoredBecause::NoParameter => warn!(
                "{}: {} {} sets {}, and the model has no parameter there; MadGraph reads only \
                 the model's own parameters, so the entry is ignored",
                path.display(),
                ignored.block,
                ignored.code,
                ignored.card,
            ),
        }
    }
    for width in &bound.auto_widths {
        info!(
            "{}: DECAY {} Auto: {} = {} GeV, the tree-level two-body width over {} open \
             channels",
            path.display(),
            width.pdg,
            width.param,
            width.bound,
            width.channels.len(),
        );
    }
    let text = if bound.auto_widths.is_empty() {
        text
    } else {
        resolved_card_text(&text, &bound.auto_widths)
    };
    Ok(BoundParamCard {
        evaluated: bound.evaluated,
        moved: bound.moved,
        text: Some(text),
        auto_widths: bound.auto_widths,
    })
}

/// Proton beams (`lpp = 1`): load the PDF set and integrate over the flavour
/// decomposition.
#[allow(clippy::too_many_arguments)]
fn integrate_proton(
    args: &IntegrateArgs,
    parsed: &SupportedCard,
    sets: &[DiagramSet],
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
    process: String,
    seed: u64,
    network: NetworkPolicy,
    systematics: Option<&VariationRequest>,
) -> Result<Option<RunOutput>, CliError> {
    let pdf_phase = phase::start(PhaseName::Pdf);
    let tiers = assets::pdf_tiers();
    let fetch = assets::pdf_fetch(network);
    let loaded = load_for_run_card(rc, &tiers, &fetch)
        .map_err(|e| err(pdf_error_kind(&e), e.to_string()))?
        .expect("a proton-beam card reads a density or is refused");
    pdf_phase.end();
    let LoadedPdf {
        set,
        member,
        input,
        tier,
    } = loaded;
    tracing::debug!(tier = tier.name(), dir = %set.dir().display(), "PDF set located");

    let output = integrate_hadronic(
        args,
        parsed,
        sets,
        precompiled,
        model,
        evaluated,
        rc,
        &set,
        &member,
        input,
        process,
        seed,
        systematics,
    )?;
    Ok(output.map(|output| RunOutput {
        densities: Some((set, member)),
        ..output
    }))
}

/// Proton beams over an arbitrary process (`lpp = 1`): the proc card's enumeration
/// is split by final-state multiplicity and outgoing masses, each part partitioned into
/// flavour groups, each group's summed parton-distribution luminosity multiplying
/// one compiled matrix element, and the pooled per-diagram channels of every
/// group of every multiplicity are integrated one grid at a time.
///
/// The channel selection weights are adapted on the *hadronic* mixture before the
/// grids are trained, so the survey sees the integrand the integration will and
/// weight goes to the channels carrying variance of the cross section rather than
/// of a partonic one at some representative energy.
// Every argument is an independently-loaded piece of the run's setup, and the
// two callers hold them separately; bundling them into a struct here would only
// move the same list one level out.
#[allow(clippy::too_many_arguments)]
fn integrate_hadronic(
    args: &IntegrateArgs,
    parsed: &SupportedCard,
    sets: &[DiagramSet],
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
    set: &PdfSet,
    pdf: &PdfMember,
    pdf_input: PdfInput,
    process: String,
    seed: u64,
    systematics: Option<&VariationRequest>,
) -> Result<Option<RunOutput>, CliError> {
    let beams = ProtonBeams::from_run_card(rc);
    let sqrt_s_had = beams.sqrt_s();

    let mut compile = phase::start(PhaseName::Compile);
    let MultiplicityGroups { groups, vetoes } = multiplicity_groups_of_with(
        sets.to_vec(),
        precompiled,
        &forbidden_onshell(parsed, model)?,
        model,
        evaluated,
        rc,
    )
    .map_err(|e| err(ErrorKind::Process, e))?;
    if let Some(request) = systematics {
        refuse_single_particle_et(request, &groups).map_err(|e| {
            err(
                ErrorKind::Card,
                format!("systematics request refused at integrate: {e}"),
            )
        })?;
    }
    compile.size("parts", groups.len());
    compile.size(
        "flavour_groups",
        groups.iter().map(|part| part.groups().len()).sum(),
    );
    compile.size(
        "subprocesses",
        groups.iter().map(FlavorGroups::subprocess_count).sum(),
    );
    size_evaluators(
        &mut compile,
        groups
            .iter()
            .flat_map(|part| part.groups().iter().map(|g| g.evaluator())),
    );
    compile.end();
    let mut channels_phase = phase::start(PhaseName::Channels);
    let amps: Vec<Vec<BoundAmplitude<f64>>> = groups
        .iter()
        .map(|part| {
            part.groups()
                .iter()
                .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), evaluated))
                .collect()
        })
        .collect();
    let maps = multiplicity_maps(&groups, evaluated, sqrt_s_had, args.maps.options());

    let mut parts = Vec::with_capacity(groups.len());
    for ((part_groups, part_amps), part_vetoes) in groups.iter().zip(&amps).zip(&vetoes) {
        let mut integ = ProtonIntegrand::new_with_maps(
            part_groups,
            part_amps,
            evaluated,
            pdf,
            beams,
            rc.dsqrt_q2fact1,
            maps,
        )
        .map_err(|e| {
            err(
                ErrorKind::Process,
                format!("failed to build the hadronic integrand: {e}"),
            )
        })?;
        integ.use_onshell_veto(part_vetoes, evaluated);
        // Both scales and the strong coupling come from the run card; the coupling
        // is the PDF member's own tabulation, which is what the densities were
        // fitted with.
        integ
            .use_run_card_scales(
                model,
                evaluated,
                rc,
                Some(pdf.alpha_s_info().unwrap_or(&set.info.alpha_s)),
            )
            .map_err(|e| err(ErrorKind::Card, format!("run card scale prescription: {e}")))?;
        parts.push(integ);
    }
    let mut integ = MultiplicitySum::new(parts);
    integ.set_grid_rule(args.grid.rule()?);
    integ.set_min_refine_accepted(args.grid.min_refine_accepted);
    integ.set_lane_width(args.lanes.0, evaluated);
    integ.set_alpha_floor(args.alpha_floor.0);

    tui::state::note_channels(integ.channel_count());
    channels_phase.size("channels", integ.channel_count());
    channels_phase.end();

    let budget = args.budget()?;
    if args.check {
        return Ok(None);
    }
    let n_survey = survey_points(args.neval);
    let mut survey = phase::start(PhaseName::AlphaSurvey);
    survey.size("points_per_iteration", n_survey);
    survey.size("iterations", ADAPT_ITERS);
    integ.adapt_alphas(seed, n_survey, ADAPT_ITERS, ADAPT_DAMPING);
    refuse_sampled_fault(integ.fault())?;
    survey.end();

    integ.clear_census();
    signals::sampling_started();
    let vegas = phase::start(PhaseName::Vegas);
    let (per_channel, result, convergence) =
        integ.adapt_grids_budget(budget, args.allocation(), seed, &tui::stop_signal());
    refuse_sampled_fault(integ.fault())?;
    end_vegas(vegas, &convergence);
    let configurations_phase = phase::start(PhaseName::Configurations);
    let census = integ.census();
    let multiplicities = multiplicity_totals(&integ, &per_channel, &groups);
    if multiplicities.len() > 1 {
        report_multiplicities(&multiplicities);
    }
    let surveys = compare_surveys(&integ, &multiplicities);
    let (configurations, members) = config_share::hadronic(
        sets,
        &groups,
        &integ,
        model,
        per_channel.len(),
        &convergence.shares,
        Observable::CrossSection.per_natural_unit(),
    )
    .map_err(|e| err(ErrorKind::Process, e))?;
    let channels = integ
        .channel_keys()
        .into_iter()
        .zip(integ.channel_samplers())
        .zip(&per_channel)
        .zip(members)
        .map(|(((key, sampler), c), members)| {
            bank_channel(key, c, Some(sampler), members, Observable::CrossSection)
        })
        .collect();
    configurations_phase.end();
    Ok(Some(RunOutput {
        densities: None,
        process,
        observable: Observable::CrossSection,
        pdf: pdf_input,
        mu_f: FactorizationScale::of(rc)?,
        sqrt_s: sqrt_s_had,
        channels,
        maps: integ.maps(),
        channel_map_digest: channel_map_digest(&integ.channel_map_keys()),
        grid_rule: integ.grid_rule(),
        min_refine_accepted: integ.min_refine_accepted(),
        lane_width: integ.lane_width(),
        alpha_floor: integ.alpha_floor(),
        result,
        convergence,
        census,
        multiplicities,
        surveys,
        configurations,
    }))
}

/// Record the subprocess and diagram counts of `sets` on `phase`.
fn size_sets(phase: &mut Phase, sets: &[DiagramSet]) {
    phase.size(
        "subprocesses",
        sets.iter().filter(|s| !s.diagrams.is_empty()).count(),
    );
    phase.size("diagrams", sets.iter().map(|s| s.diagrams.len()).sum());
}

/// Record the compiled diagrams, helicity combinations and colour flows summed
/// over `evaluators` on `phase`.
fn size_evaluators<'a>(
    phase: &mut Phase,
    evaluators: impl Iterator<Item = &'a vibegraph::helas::eval::AmplitudeEvaluator>,
) {
    let (mut diagrams, mut helicities, mut flows) = (0, 0, 0);
    for e in evaluators {
        diagrams += e.n_diagrams();
        helicities += e.helicities().len();
        flows += e.n_flows();
    }
    phase.size("compiled_diagrams", diagrams);
    phase.size("helicities", helicities);
    phase.size("colour_flows", flows);
}

/// End the VEGAS phase with the iterations and points it spent.
fn end_vegas(mut phase: Phase, convergence: &ConvergenceReport) {
    phase.size("iterations", convergence.iterations);
    phase.size("points", convergence.points as usize);
    phase.end();
}

/// The refusal a sampled point of an integrand ran into, if any: the points it
/// weighted zero were ones MadEvent stops on, so the run holds no estimate.
fn refuse_sampled_fault(fault: Option<&SampledPointFault>) -> Result<(), CliError> {
    match fault {
        Some(fault) => Err(err(
            ErrorKind::Process,
            format!("{fault}; the run is refused"),
        )),
        None => Ok(()),
    }
}

/// Each part's own cross section, from its channels' terms.
fn multiplicity_totals(
    integ: &MultiplicitySum<'_>,
    per_channel: &[ChannelIntegration],
    groups: &[FlavorGroups],
) -> Vec<MultiplicityTotal> {
    let unit = Observable::CrossSection.per_natural_unit();
    integ
        .part_results(per_channel)
        .iter()
        .enumerate()
        .map(|(k, part)| MultiplicityTotal {
            final_state: integ.final_state_count(k),
            process_ids: groups[k].process_ids(),
            final_masses: groups[k].groups()[0].final_masses(),
            channels: integ.offsets()[k + 1] - integ.offsets()[k],
            sigma_pb: part.integral * unit,
            sigma_err_pb: part.std_dev * unit,
            chi2_per_dof: part.chi2_per_dof,
        })
        .collect()
}

/// The line `integrate` reports a part's total on, and `inspect` repeats.
pub(crate) fn multiplicity_line(part: &MultiplicityTotal) -> String {
    let ids: Vec<String> = part.process_ids.iter().map(|id| format!("@{id}")).collect();
    let masses: Vec<String> = part.final_masses.iter().map(|m| format!("{m}")).collect();
    format!(
        "{} outgoing legs ({}; masses {} GeV): σ = {} over {} channels",
        part.final_state,
        ids.join(" "),
        masses.join(", "),
        measurement(Observable::CrossSection, part.sigma_pb, part.sigma_err_pb),
        part.channels,
    )
}

fn report_multiplicities(parts: &[MultiplicityTotal]) {
    for part in parts {
        info!("{}", multiplicity_line(part));
    }
}

/// Each part's α-survey estimate, set against its trained cross section: said
/// for every part, and warned on where the two differ by more than their
/// combined errors. The survey drew on untrained grids, so a trained σ well
/// below it is the signature of grids that adapted away from a region the
/// survey reached.
fn compare_surveys(
    integ: &MultiplicitySum<'_>,
    parts: &[MultiplicityTotal],
) -> Vec<Option<SurveyEstimate>> {
    let unit = Observable::CrossSection.per_natural_unit();
    integ
        .parts()
        .iter()
        .zip(parts)
        .map(|(p, part)| {
            let survey = p.survey_estimate()?;
            let trained = VegasResult {
                integral: part.sigma_pb / unit,
                std_dev: part.sigma_err_pb / unit,
                chi2_per_dof: None,
            };
            let line = format!(
                "{} outgoing legs: α-survey {} over {} iterations, trained {}",
                part.final_state,
                measurement(
                    Observable::CrossSection,
                    survey.integral * unit,
                    survey.std_dev * unit
                ),
                survey.iterations.len(),
                measurement(Observable::CrossSection, part.sigma_pb, part.sigma_err_pb),
            );
            match survey.pull(&trained) {
                Some(pull) if survey.disagrees_with(&trained) => warn!(
                    "{line}: they differ by {pull:+.2} combined standard deviations; a trained \
                     σ below its survey can be grids that adapted away from a region the survey \
                     sampled"
                ),
                Some(pull) => info!("{line} (pull {pull:+.2})"),
                None => info!("{line}"),
            }
            Some(survey)
        })
        .collect()
}

/// Fixed-energy partonic beams (`lpp = 0`), or a `1 → n` decay at rest:
/// resonance-aware multichannel integration with no PDF. The subprocess(es) and
/// their external state are generated from the caller's proc card, and a
/// per-diagram [`MultiChannel`] combiner — α-adapted to the process's own `Σ|M|²`
/// — replaces flat RAMBO as the VEGAS integrand map so narrow Breit–Wigner peaks
/// converge (unbiased, same σ̂; flat RAMBO under-samples them).
///
/// [`MultiChannel`]: vibegraph::phasespace::MultiChannel
#[allow(clippy::too_many_arguments)]
fn integrate_fixed_energy(
    args: &IntegrateArgs,
    parsed: &SupportedCard,
    sets: &[DiagramSet],
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
    process: String,
    seed: u64,
) -> Result<Option<RunOutput>, CliError> {
    refuse_mixed_multiplicity(sets).map_err(|e| err(ErrorKind::Process, e))?;
    refuse_one_body_final_state(sets).map_err(|e| err(ErrorKind::Process, e))?;
    refuse_exchanged_beam_orderings(sets).map_err(|e| err(ErrorKind::Process, e))?;
    let mut compile = phase::start(PhaseName::Compile);
    let evals = {
        let _group = progress::enter_group(sole_group(sets, None));
        compile_subprocesses_with(sets, precompiled, model, evaluated)
    }
    .map_err(|e| {
        err(
            ErrorKind::Process,
            format!("failed to compile subprocesses: {e}"),
        )
    })?;
    let vetoes = subprocess_vetoes(
        sets,
        &evals,
        &forbidden_onshell(parsed, model)?,
        evaluated,
        rc,
    )
    .map_err(|e| err(ErrorKind::Process, e.to_string()))?;
    refuse_polarized_frame(rc, &evals, model)
        .map_err(|e| err(ErrorKind::Process, e.to_string()))?;
    let bounds: Vec<_> = evals
        .iter()
        .map(|e| BoundAmplitude::<f64>::bind(e, evaluated))
        .collect();

    let rep = &evals[0];
    let legs = process_external_legs(rep, model, evaluated);
    let initial =
        InitialState::from_run_card(rc, &legs).map_err(|e| err(ErrorKind::Card, e.to_string()))?;
    let sqrt_s = initial.sqrt_s();
    let diagrams: Vec<_> = sets
        .iter()
        .flat_map(|s| s.diagrams.iter().cloned())
        .collect();
    let cuts = Cuts::compile_with(rc, &legs, &ForcedResonances::of(&diagrams, evaluated))
        .map_err(|e| err(ErrorKind::Card, format!("failed to compile cuts: {e}")))?;
    refuse_vetoed_pairing_weights(sets, &vetoes, &cuts)
        .map_err(|e| err(ErrorKind::Card, e.to_string()))?;
    let final_masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
        .iter()
        .map(|&id| evaluated.mass(id))
        .collect();
    let spin_color_avg = initial_spin_color_average(rep, model, evaluated);

    let pairing_splits = subprocess_pairing_splits(sets, &cuts, model, evaluated).map_err(|e| {
        err(
            ErrorKind::Process,
            format!("failed to compile the pairing amplitudes: {e}"),
        )
    })?;
    compile.size("subprocesses", evals.len());
    size_evaluators(&mut compile, evals.iter());
    compile.end();
    let mut channels_phase = phase::start(PhaseName::Channels);
    let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
    let mut integ = FixedBeamIntegrand::new(amps, &cuts, initial, final_masses, spin_color_avg);
    integ.use_onshell_veto(&vetoes, evaluated);
    integ.use_pairing_weights(&pairing_splits, evaluated);
    integ.set_map_options(args.maps.options());
    integ.set_grid_rule(args.grid.rule()?);
    integ.set_min_refine_accepted(args.grid.min_refine_accepted);
    integ.set_lane_width(args.lanes.0);
    integ.set_alpha_floor(args.alpha_floor.0);
    // The strong coupling follows the run card's per-event renormalisation scale.
    // Installed before the α-adaptation so the survey sees the same integrand the
    // integration will.
    integ
        .use_running_coupling(&subprocess_diagrams(sets), model, evaluated, rc)
        .map_err(|e| err(ErrorKind::Card, format!("run card scale prescription: {e}")))?;
    tui::state::note_channels(diagrams.len());
    channels_phase.size("channels", diagrams.len());
    channels_phase.end();
    let budget = args.budget()?;
    if args.check {
        return Ok(None);
    }
    let n_survey = survey_points(args.neval);
    let mut survey = phase::start(PhaseName::AlphaSurvey);
    survey.size("points_per_iteration", n_survey);
    survey.size("iterations", ADAPT_ITERS);
    {
        let _group = progress::enter_group(sole_group(sets, Some(diagrams.len())));
        integ.use_multichannel(&diagrams, evaluated, n_survey, ADAPT_ITERS, seed);
    }
    survey.end();
    // A process with no diagram to map keeps flat RAMBO, which draws its angles
    // isotropically and has no chain: the legacy choices describe it exactly.
    let maps = integ.maps().unwrap_or(MapChoices::LEGACY);

    integ.clear_census();
    signals::sampling_started();
    let vegas = phase::start(PhaseName::Vegas);
    let (per_channel, result, convergence) =
        integ.adapt_grids_budget(budget, args.allocation(), seed, &tui::stop_signal());
    refuse_sampled_fault(integ.fault())?;
    end_vegas(vegas, &convergence);
    let configurations_phase = phase::start(PhaseName::Configurations);
    let census = integ.census();
    let (configurations, members) = config_share::fixed_energy(
        sets,
        &evals,
        model,
        per_channel.len(),
        &convergence.shares,
        initial.observable().per_natural_unit(),
    );
    configurations_phase.end();
    Ok(Some(RunOutput {
        densities: None,
        process,
        observable: initial.observable(),
        pdf: PdfInput::None,
        // No parton distributions, so no factorisation scale enters the integral.
        mu_f: FactorizationScale::NoDensities,
        sqrt_s,
        channels: per_channel
            .iter()
            .zip(members)
            .enumerate()
            .map(|(j, (c, members))| {
                bank_channel(
                    ChannelKey::Channel { channel: j },
                    c,
                    integ.channel_samplers().get(j).cloned(),
                    members,
                    initial.observable(),
                )
            })
            .collect(),
        maps,
        channel_map_digest: channel_map_digest(integ.channel_map_keys()),
        grid_rule: integ.grid_rule(),
        min_refine_accepted: integ.min_refine_accepted(),
        lane_width: integ.lane_width(),
        // Flat RAMBO surveys nothing, so no floor raised anything.
        alpha_floor: integ.maps().and(integ.alpha_floor()),
        result,
        convergence,
        census,
        multiplicities: Vec::new(),
        surveys: Vec::new(),
        configurations,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Args;
    use vibegraph::runcard::DEFAULT_INTEGRATION_SEED;

    /// An unset or empty `VIBEGRAPH_DEFAULT_LANES` evaluates one point at a
    /// time, and each lane width is read as its point count.
    #[test]
    fn the_build_default_width_reads_the_build_variable() {
        assert_eq!(default_lanes(None), LaneWidth::One);
        assert_eq!(default_lanes(Some("")), LaneWidth::One);
        for width in [LaneWidth::One, LaneWidth::Four] {
            assert_eq!(default_lanes(Some(&width.lanes().to_string())), width);
        }
    }

    #[test]
    #[should_panic(expected = "VIBEGRAPH_DEFAULT_LANES is not a lane width")]
    fn a_build_default_that_is_not_a_width_is_refused() {
        default_lanes(Some("3"));
    }

    /// Two and eight are widths the lane code runs at in the library's tests,
    /// and no build of the binary evaluates at them.
    #[test]
    #[should_panic(expected = "VIBEGRAPH_DEFAULT_LANES is not a lane width")]
    fn a_build_default_of_eight_is_refused() {
        default_lanes(Some("8"));
    }

    #[test]
    fn only_one_and_four_are_lane_widths() {
        for (given, accepted) in [("1", true), ("2", false), ("4", true), ("8", false)] {
            assert_eq!(
                given.parse::<LanesArg>().is_ok(),
                accepted,
                "--lanes {given}"
            );
        }
    }

    /// A cross section in pb is printed under a barn prefix and a width in GeV
    /// under an electronvolt one, each aligned to its error.
    #[test]
    fn a_measurement_is_printed_in_its_observables_prefixed_unit() {
        for (observable, value, error, printed) in [
            (
                Observable::CrossSection,
                8.681_234_567e-6,
                2.345e-9,
                "8.6812 ± 0.0023 ab",
            ),
            (Observable::CrossSection, 802.94, 3.11, "802.9 ± 3.1 pb"),
            (
                Observable::PartialWidth,
                2.001_23e-7,
                1.234e-9,
                "200.1 ± 1.2 eV",
            ),
            (
                Observable::PartialWidth,
                2.495_23,
                0.001_23,
                "2.4952 ± 0.0012 GeV",
            ),
        ] {
            assert_eq!(
                measurement(observable, value, error),
                printed,
                "{value} ± {error} {}",
                observable.unit()
            );
        }
    }

    fn scale_of(card: &str) -> FactorizationScale {
        FactorizationScale::of(&RunCard::parse(card).expect("the card parses"))
            .expect("the prescription compiles")
    }

    /// The factorization scale is read from the fixed flags alone: a fixed μF
    /// is the run's constant whatever μR does, and a per-event or per-beam one
    /// is recorded as no constant at all.
    #[test]
    fn the_factorization_scale_is_named_by_its_fixed_flags() {
        let fixed = "True = fixed_ren_scale\nTrue = fixed_fac_scale\n91.188 = scale\n\
                     91.188 = dsqrt_q2fact1\n91.188 = dsqrt_q2fact2\n";
        assert_eq!(scale_of(fixed), FactorizationScale::Constant(91.188));
        assert_eq!(scale_of(fixed).recorded(), Some(91.188));
        assert_eq!(scale_of(fixed).to_string(), "μF = 91.188 GeV");

        let running_ren = fixed.replace("True = fixed_ren_scale", "False = fixed_ren_scale");
        assert_eq!(scale_of(&running_ren), FactorizationScale::Constant(91.188));

        let per_beam = fixed.replace("91.188 = dsqrt_q2fact2", "50 = dsqrt_q2fact2");
        assert_eq!(
            scale_of(&per_beam),
            FactorizationScale::PerBeam([91.188, 50.0])
        );
        assert_eq!(scale_of(&per_beam).recorded(), None);
        assert_eq!(
            scale_of(&per_beam).to_string(),
            "μF = 91.188 GeV, 50 GeV by beam"
        );

        let dynamical = "False = fixed_ren_scale\nFalse = fixed_fac_scale\n\
                         -1 = dynamical_scale_choice\n";
        assert_eq!(
            scale_of(dynamical),
            FactorizationScale::PerEvent { choice: -1 }
        );
        assert_eq!(scale_of(dynamical).recorded(), None);
        assert_eq!(scale_of(dynamical).to_string(), "μF dynamical, choice -1");
        let one_beam = format!("{dynamical}True = fixed_fac_scale1\n30 = dsqrt_q2fact1\n");
        assert_eq!(
            scale_of(&one_beam),
            FactorizationScale::PerEvent { choice: -1 }
        );

        assert_eq!(FactorizationScale::NoDensities.recorded(), None);
    }

    /// `--seed`'s help spells the default seed out, since a doc comment cannot
    /// name a constant; this keeps the two equal.
    #[test]
    fn the_seed_help_names_the_default_integration_seed() {
        let command = IntegrateArgs::augment_args(clap::Command::new("integrate"));
        let help = command
            .get_arguments()
            .find(|arg| arg.get_id() == "seed")
            .and_then(|arg| arg.get_help())
            .expect("--seed has help")
            .to_string();
        assert!(
            help.contains(&format!("to {DEFAULT_INTEGRATION_SEED} otherwise")),
            "{help}"
        );
    }
}

//! On-disk artifact for a completed `vibegraph integrate` run: the adapted
//! VEGAS grids plus everything the run was integrated from (the proc card, the
//! restricted model itself, the param card, the enumerated diagram sets, the
//! PDF set, the integration's run card and the generation settings it
//! recorded), so a later step reads them back rather than asking for them
//! again. Only the PDF files are read from outside it.
//!
//! Encoding is bincode, zstd-compressed — the same pairing already used for
//! the interned SM model blob ([`crate::ufo::sm`]).

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::amplitude_probe::SetProbe;
use crate::diagrams::artifact::{diagram_set_digest, ENUMERATION_VERSION};
use crate::diagrams::DiagramSet;
use crate::generate::GenerateSettings;
use crate::phasespace::maps::MapChoices;
use crate::runcard::RunCard;
use crate::ufo::identity::{model_digest, ModelIdentity};
use crate::ufo::loaded::{LoadedModel, ModelNaming};
use crate::ufo::reader_version::MODEL_READER_VERSION;
use crate::ufo::{ParsedModel, UfoError};
use crate::vegas::{GridRule, VegasGrid};

/// Bumped whenever [`IntegrateArtifact`]'s shape or meaning changes. Every
/// artifact is written at this version.
///
/// `14` records the run's external inputs as [`IntegrateArtifact::inputs`]:
/// the PDF set and member by LHAPDF id, with the SHA-256 of every PDF file the
/// integration parsed. A version-13 file names its PDF set but records no
/// checksum, so a generation could not tell whether the densities it reads are
/// the ones the grid was trained on.
///
/// `15` records the systematics request typed
/// ([`crate::generate::Systematics`]): the variations MadGraph's module would
/// compute, with every default filled in, in place of the card's text for
/// them. A version-14 file recorded the fields' values but not whether the
/// card wrote `systematics_arguments` on a line of its own, and MadGraph reads
/// the request from that list or from the `sys_*` fields according to exactly
/// that, so a version-14 file cannot be upgraded.
///
/// `16` banks the pair order ([`PairOrder`](crate::phasespace::maps::PairOrder))
/// among the map choices, and the α floor the survey's weights were raised to
/// ([`IntegrateArtifact::alpha_floor`]). A version-15 file has neither field, so
/// it cannot decode into this shape.
///
/// `17` changes which phase-space map a stored channel grid is replayed
/// through: a peripheral diagram's channel is built on its t-channel spine
/// whether or not the run card gives a fiducial scale, with the spine's
/// massless poles floored at a default scale when it does not. A version-16
/// file integrated with no spacelike floor holds grids adapted to other maps:
/// the all-timelike tree for a final state past two legs (a decay chain and an
/// on-shell-veto run included), an unfloored pole for a `2 → 2` exchange. Its
/// `(group, diagram)` keys and grid dimensions match the new channels', so it
/// would replay silently against maps it was not trained on. The same version
/// adds [`IntegrateArtifact::channel_map_digest`], which a generation compares
/// against the maps it rebuilds, so a later change to which map a channel
/// gets (its topology, poles, floors, transfer bounds) refuses the artifacts
/// trained on the old maps without a version bump. A change to how a map
/// with an unchanged key draws or weighs a point is invisible to it and still
/// needs one.
///
/// `18` records the param card's decay tables ([`RunInputs::decays`]), which a
/// generation writes into the event file's `<slha>` header. A version-17 file
/// has no such field, so it cannot decode into this shape, and an integration
/// that version-17 builds ran refused a card with a table, so nothing is lost by
/// refusing the file.
///
/// `19` records the factorization scale and the iteration χ²/dof as
/// `Option<f64>` ([`IntegrateArtifact::mu_f`],
/// [`IntegrateArtifact::chi2_per_dof`], [`ChannelGrid::chi2_per_dof`]): `None`
/// where no constant scale applies or fewer than two iterations entered the
/// result. A version-18 file wrote `0` for both, which a reader cannot tell from
/// a value, and its `f64` fields do not decode into this shape.
///
/// `20` records each final-state phase space's total of a proton-beam run
/// ([`IntegrateArtifact::multiplicities`]), so a reader of the file gets the
/// per-multiplicity results `integrate` reported without re-deriving them from
/// the channel keys. A version-19 file has no such field, so it cannot decode
/// into this shape.
///
/// `21` bounds a hadronic run's `τ` draw from above where a decay chain forces
/// a line carrying the whole final state (`p p > z, z > e+ e-`): both `τ` maps
/// span that line's `bwcutoff` window rather than reaching `τ = 1`. A
/// version-20 grid of such a process was adapted to the unbounded draw and has
/// the same keys, dimensions and channel maps, so it would replay against a
/// `τ` map it was not trained on.
///
/// `22` makes the artifact self-contained but for the PDF files. It embeds the
/// restricted model and its particle naming ([`IntegrateArtifact::embedded`]),
/// the param card's text ([`IntegrateArtifact::param_card`]), the enumerated
/// diagram sets with their digest ([`IntegrateArtifact::sets`],
/// [`IntegrateArtifact::diagram_set_digest`]), and |M|² at fixed phase-space
/// points per set ([`IntegrateArtifact::amplitude_probe`]). A generation
/// rebuilds the model from the embedded bytes and reads the diagrams instead of
/// reading a UFO directory and enumerating again, and refuses a build that no
/// longer reproduces the probe. A version-21 file has none of these fields; it
/// could be replayed only through the UFO lookup and re-enumeration this build
/// no longer has, and with no probe to tell whether the build computes the
/// matrix element it was integrated with.
///
/// `23` banks each configuration's share of the cross section
/// ([`IntegrateArtifact::configurations`]) and every `(diagram set,
/// configuration)` a channel serves ([`ChannelGrid::members`]). A version-22
/// file has neither: its run accumulated no share, and the shares cannot be
/// recovered from its grids without integrating again, so it is refused rather
/// than read with an empty ranking that would look like a measured one.
///
/// `24` records the [`ENUMERATION_VERSION`] of the build that enumerated the
/// banked sets ([`IntegrateArtifact::enumeration_version`]), and a reader
/// refuses any other. A version-23 file does not say which enumeration produced
/// its sets, and its amplitude probe recompiles those sets, so it agrees with
/// itself whatever enumeration wrote them; only integrating again can tell, so
/// it is refused. [`OLDEST_READABLE_VERSION`] is this version.
///
/// `25` appends the release of the vibegraph that wrote the file
/// ([`IntegrateArtifact::writer_version`]): the crate version, which tells a
/// stale artifact from a current one across releases. A commit hash is left out
/// on purpose: it would make the bytes of two artifacts differ between commits
/// even when the physics is identical, which defeats comparing artifact digests
/// bit for bit between a branch and main. The only change is that one trailing
/// field: a version-24 file is read as it always was, with no writer recorded,
/// and a version-24 reader refuses a version-25 file by its version.
///
/// `26` records the [`MODEL_READER_VERSION`] of the build that read the
/// embedded model ([`IntegrateArtifact::model_reader_version`]), third, after
/// the enumeration version, and a reader refuses any other. A version-24 or
/// version-25 file records none and is read as reader version
/// [`UNRECORDED_MODEL_READER_VERSION`]: every such file that passes the
/// enumeration-version check was written by a build reading UFOs as version 1
/// does. A version-25 reader refuses a version-26 file by its version.
///
/// `27` appends the unweighting maxima `integrate` scanned for every channel
/// ([`IntegrateArtifact::stored_maxima`]), with the recipe they were scanned
/// under, so a `generate` that asks for the same recipe reads them instead of
/// scanning again. The only change is that one trailing field: a version-24,
/// -25 or -26 file is read with none recorded, and `generate` scans for it as
/// it always did. A version-26 reader refuses a version-27 file by its version.
///
/// `28` appends the refinement guard the grids were trained under
/// ([`IntegrateArtifact::min_refine_accepted`]): a channel's grid was refined
/// only after an iteration in which it accepted at least that many points. The
/// only change is that one trailing field: a file of version 27 or older is read
/// with none recorded, which is how every such run refined (every iteration). A
/// version-27 reader refuses a version-28 file by its version.
///
/// `29` appends how many points at a time the run's integration evaluated
/// ([`IntegrateArtifact::lanes`]): `None` for a run that evaluated one point at a
/// time, `Some(N)` for one that evaluated lane groups of `N`. A lane group's
/// values agree with the scalar evaluation's to the algorithm's own error, not
/// bit for bit, so a grid trained at `N` is a different file from one trained
/// at `1`. The only change is that one trailing field: a file of version 28 or
/// older is read with none recorded, which is how every such run evaluated. A
/// version-28 reader refuses a version-29 file by its version.
///
/// `30` appends the integral of the weight's modulus,
/// [`IntegrateArtifact::sigma_abs_pb`], which the convergence target measures
/// its relative error against. The only change is that one trailing field: a
/// file of version 29 or older is read with none recorded. A version-29 reader
/// refuses a version-30 file by its version.
///
/// `31` appends how the stored maxima came to be
/// ([`IntegrateArtifact::maxima_scan`]) and each process line's own cross
/// section ([`IntegrateArtifact::process_lines`]), and adds a stored scan
/// budget, [`StoredScanBudget::ScaledShare`], after the two there were. A file
/// of version 30 or older is read with neither field recorded: its maxima, if
/// any, are `integrate`'s own. A version-30 reader refuses a version-31 file by
/// its version.
pub const FORMAT_VERSION: u32 = 31;

/// The release recorded as the writer of an artifact this build writes.
pub const WRITER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The oldest schema version [`IntegrateArtifact::read_from_path`] decodes.
pub(crate) const OLDEST_READABLE_VERSION: u32 = 24;

/// The last format version that records no writer.
const WRITERLESS_VERSION: u32 = 24;

/// The last format version that records no model-reader version.
const READERLESS_VERSION: u32 = 25;

/// The last format version that records no unweighting maxima.
const MAXIMALESS_VERSION: u32 = 26;

/// The last format version that records no refinement guard.
const GUARDLESS_VERSION: u32 = 27;

/// The last format version that records no lane width.
const LANELESS_VERSION: u32 = 28;

/// The last format version that records no `Σ|w|`.
const ABSLESS_VERSION: u32 = 29;

/// The last format version that records neither how its maxima were scanned nor
/// a cross section per process line.
const SCAN_RECORDLESS_VERSION: u32 = 30;

/// The [`MODEL_READER_VERSION`] a file of format [`READERLESS_VERSION`] or
/// older is read as: the reader of every build that wrote such a file and
/// enumerated as [`ENUMERATION_VERSION`] 4.
pub(crate) const UNRECORDED_MODEL_READER_VERSION: u32 = 1;

const ZSTD_LEVEL: i32 = 19;

#[derive(Debug, Error)]
pub enum ArtifactError {
    #[error("{path}: {source}")]
    Io { path: String, source: io::Error },
    #[error("{path} already exists (pass --force to overwrite)")]
    AlreadyExists { path: String },
    #[error("failed to encode artifact: {0}")]
    Encode(bincode::Error),
    #[error("failed to decode artifact: {0}")]
    Decode(bincode::Error),
    #[error(
        "artifact format version {found}, but this build reads versions {oldest}..={expected} \
         (regenerate it with `vibegraph integrate`)"
    )]
    UnsupportedVersion {
        found: u32,
        oldest: u32,
        expected: u32,
    },
    #[error(
        "refusing to write artifact format version {found}: this build writes only version \
         {expected} (it reads {oldest}..={expected})"
    )]
    UnwritableVersion {
        found: u32,
        oldest: u32,
        expected: u32,
    },
    #[error("zstd (de)compression failed: {0}")]
    Zstd(io::Error),
    #[error(
        "the model embedded in the artifact digests to {embedded}, but the artifact records \
         {label} with digest {recorded}; the file is corrupt or was edited (regenerate it with \
         `vibegraph integrate`)"
    )]
    ModelDigestMismatch {
        label: String,
        recorded: String,
        embedded: String,
    },
    #[error(
        "the diagram sets in the artifact digest to {computed}, but the artifact records \
         {recorded}; the file is corrupt or was edited (regenerate it with `vibegraph integrate`)"
    )]
    DiagramDigestMismatch { recorded: String, computed: String },
    #[error(
        "the artifact's diagram sets were enumerated by enumeration version {found}, but this \
         build enumerates as version {expected}: its diagrams, Fermi signs or symmetry factors \
         may differ from what this build computes (integrate again from the proc card with \
         `vibegraph integrate`)"
    )]
    EnumerationVersion { found: u32, expected: u32 },
    #[error(
        "the model embedded in the artifact was read from its UFO by model-reader version \
         {found}, but this build reads models as version {expected}: the same model directory \
         may now read as different particles, parameters, couplings or vertices (integrate \
         again from the proc card with `vibegraph integrate`)"
    )]
    ModelReaderVersion { found: u32, expected: u32 },
    #[error("cannot rebuild the model embedded in the artifact: {0}")]
    Model(#[from] UfoError),
    /// The recorded proc card cannot be read back into the squared-order
    /// selection its diagram sets were formed with.
    #[error("the artifact's diagram sets: {0}")]
    Diagrams(#[from] crate::diagrams::DiagramError),
    /// The recorded run card's `identical_decay_pairing` does not describe the
    /// recorded diagram sets.
    #[error("{0}")]
    DecayPairing(String),
}

/// A restricted model as an artifact carries it: the parsed model with its
/// restriction applied, and the particle naming it was built with, from which
/// [`LoadedModel::from_restricted`] rebuilds exactly the model the run used.
#[derive(Clone, Serialize, Deserialize)]
pub struct EmbeddedModel {
    pub parsed: ParsedModel,
    pub naming: ModelNaming,
}

impl EmbeddedModel {
    /// The parts of `model` an artifact embeds.
    pub fn of(model: &LoadedModel) -> Self {
        EmbeddedModel {
            parsed: (*model.parsed).clone(),
            naming: model.naming.clone(),
        }
    }
}

impl std::fmt::Debug for EmbeddedModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddedModel")
            .field("digest", &model_digest(&self.parsed))
            .field("naming", &self.naming)
            .finish()
    }
}

/// One file a run read, by its name in the set directory, and the lowercase-hex
/// SHA-256 of exactly the bytes that were parsed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDigest {
    pub name: String,
    pub sha256: String,
}

/// The parton densities an integration read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfInput {
    /// Fixed-energy beams, or a decay: no density was read.
    None,
    /// LHAPDF id `lhaid`, which is member `member` of set `set`
    /// (`SetIndex + member = lhaid`). `files` are the set's `.info` and the
    /// member's `.dat`, in the order they were loaded.
    Lhapdf {
        lhaid: i64,
        set: String,
        member: u32,
        files: Vec<FileDigest>,
    },
}

/// A model parameter an integration bound away from the restricted model's
/// default: its name, its parameter-card block and code, and the value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovedParam {
    pub name: String,
    pub block: String,
    pub code: Vec<i32>,
    pub value: f64,
}

/// One decay channel of a param card's decay table: the branching ratio and the
/// daughters' PDG codes as the card lists them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecayChannel {
    pub branching_ratio: f64,
    pub daughters: Vec<i32>,
}

/// The decay table a param card gives particle `pdg` below its `DECAY` line,
/// its channels in card order. Nothing in an integration reads it: it is carried
/// to the event file's `<slha>` header, where a shower reads the decays of the
/// states it treats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecayTable {
    pub pdg: i32,
    pub channels: Vec<DecayChannel>,
}

/// What an integration read besides its cards: the parton densities, the model
/// parameters that differ from the model's defaults, and the param card's decay
/// tables.
///
/// `params` and `decays` are the only record of the parameter card an
/// integration bound (`ufo::bind::bind_card`): every external parameter whose
/// value differs from the restricted model's default, in the model's external
/// order, and every decay table in card order. A run with no card, an empty card
/// or a card restating the defaults records no parameter.
/// `ufo::bind::bind_recorded` rebinds the model from them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunInputs {
    pub pdf: PdfInput,
    pub params: Vec<MovedParam>,
    pub decays: Vec<DecayTable>,
}

impl RunInputs {
    /// The inputs of a run that read `pdf` and no param card.
    pub fn with_pdf(pdf: PdfInput) -> Self {
        RunInputs {
            pdf,
            params: Vec::new(),
            decays: Vec::new(),
        }
    }
}

/// Which channel of which decomposition a banked grid was trained on.
///
/// A grid's coordinate count does not identify its channel space. A hadronic run
/// prepends the two outer `(τ, y)` coordinates to each channel's own `3n − 4`, so
/// its per-channel grids can carry the same number of coordinates as a
/// fixed-energy run's at a different final multiplicity, and a channel index alone
/// does not say whether the channels came from one subprocess's diagrams or from
/// the pooled diagrams of several flavour groups. The key is banked so a reader
/// takes that from the file instead of inferring it from a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelKey {
    /// The whole map, undecomposed: one grid carrying the entire integral.
    Whole,
    /// One integration channel of a multichannel over a single subprocess
    /// (fixed-energy beams).
    Channel { channel: usize },
    /// One integration channel of one flavour group of a hadronic decomposition,
    /// whose channels are pooled across groups into a single mixture.
    GroupChannel { group: usize, channel: usize },
    /// One integration channel of one flavour group of the hadronic
    /// decomposition of the processes with `final_state` outgoing legs, in a sum
    /// over phase spaces: each multiplicity, or each set of outgoing masses
    /// within one, pools its own groups' channels into a mixture of its own.
    /// `group` counts the multiplicity's groups across its sets of outgoing
    /// masses, in part order.
    MultiplicityChannel {
        final_state: usize,
        group: usize,
        channel: usize,
    },
    /// One hadronic integration channel whose map is shared by `pairs`
    /// `(group, diagram)` pairs of the processes with `final_state` outgoing
    /// legs, named by the first of them. The channel draws its points once for
    /// all of them, at their summed selection weight.
    MergedChannel {
        final_state: usize,
        group: usize,
        channel: usize,
        pairs: usize,
    },
}

/// The map a channel's coordinates are drawn through, as the rule-based
/// composition derived it from the channel's diagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SamplerTopology {
    /// An all-timelike decay tree: every drawn invariant is a subsystem mass.
    Timelike,
    /// A peripheral t-channel spine: an ordered chain of spacelike rungs with a
    /// timelike subsystem hanging off each, and one left as the recoil.
    Spine,
}

/// One propagator pole a channel's map is shaped by, in GeV.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct SamplerPole {
    pub(crate) mass: f64,
    pub(crate) width: f64,
}

/// What the rule-based channel composition chose for one sampling channel.
///
/// The composition is derived from the channel's diagram rather than declared, so
/// a process whose poles or topology move — a changed width in the model, a
/// spacelike floor the cuts imply differently, a diagram that stopped being
/// peripheral — samples differently while still reporting the same cross section.
/// Recording the choice makes that visible in the run's own record instead of
/// only in a re-derivation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelSampler {
    pub(crate) topology: SamplerTopology,
    /// The timelike poles the drawn subsystem invariants sit on, driving each
    /// invariant's Breit-Wigner importance map.
    pub(crate) resonances: Vec<SamplerPole>,
    /// The spacelike lines of the channel's diagram.
    pub(crate) t_channels: Vec<SamplerPole>,
    /// The pole locations `t_mass²` (GeV²) a peripheral channel draws its rungs'
    /// momentum transfers against, in chain order away from the first beam and
    /// *after* the regulating floor — so they differ from the corresponding
    /// `t_channels` entries wherever the floor bound, and `t_channels`' order,
    /// which is the diagram's, carries no kinematic meaning where this one does.
    /// Empty for an all-timelike tree.
    pub(crate) spine_poles_gev2: Vec<f64>,
}

impl ChannelSampler {
    /// Read the composition off a built channel.
    pub fn of(channel: &crate::phasespace::DiagramChannel<f64>) -> Self {
        let spine_poles_gev2 = channel.spine_poles();
        ChannelSampler {
            topology: if spine_poles_gev2.is_empty() {
                SamplerTopology::Timelike
            } else {
                SamplerTopology::Spine
            },
            resonances: channel
                .resonances()
                .iter()
                .map(|r| SamplerPole {
                    mass: r.mass,
                    width: r.width,
                })
                .collect(),
            t_channels: channel
                .t_channels()
                .iter()
                .map(|t| SamplerPole {
                    mass: t.mass,
                    width: t.width,
                })
                .collect(),
            spine_poles_gev2,
        }
    }
}

/// One phase-space channel's trained grid and its share of the integral.
///
/// The cross section is estimated as `Σⱼ ∫ dΦ f·αⱼgⱼ/g`, one VEGAS pass per
/// channel, so a channel's grid is meaningful only together with the `alpha` its
/// term is weighted by. A run with no multichannel decomposition banks a single
/// entry with `alpha = 1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelGrid {
    /// The channel this grid belongs to, in its own decomposition's terms.
    pub key: ChannelKey,
    /// The channel selection weight `αⱼ` its term carries.
    pub alpha: f64,
    /// Points this channel drew in the run's last iteration — drawn, not
    /// accepted: the allocation that iteration's floor and split set. Earlier
    /// iterations' allocations are in the run's per-iteration record.
    pub neval: usize,
    /// The grid trained on this channel's term, over the channel's own
    /// coordinates (no channel-selection coordinate).
    pub grid: VegasGrid,
    /// This term's contribution to the cross section, in picobarns.
    pub sigma_pb: f64,
    pub sigma_err_pb: f64,
    /// The term's χ²/dof over the iterations that entered it, `None` where fewer
    /// than two did.
    pub chi2_per_dof: Option<f64>,
    /// What the rule-based composition chose for this channel, where the writer
    /// knew it.
    pub sampler: Option<ChannelSampler>,
    /// Every `(diagram set, configuration)` this channel's map serves: one entry
    /// per pair of a merged channel, and per member set of a flavour group, in
    /// the order the channel's pairs were derived. Empty for a channel no
    /// diagram built (flat phase space).
    pub members: Vec<ChannelMember>,
}

/// A diagram set as one term of an integration reads it: the set at index
/// `set` of [`IntegrateArtifact::sets`], its outgoing legs put in
/// `final_order` (outgoing leg `i` of the term is outgoing leg
/// `final_order[i]` of the enumerated set). Reordering keeps every diagram's
/// index, so a diagram index of the term is one of the enumerated set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetRef {
    pub set: usize,
    pub final_order: Vec<usize>,
}

/// One `(diagram set, configuration)` pair a channel serves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelMember {
    /// The set, as the integration reads it.
    pub set: SetRef,
    /// The set's diagrams that make up the configuration, in its own diagram
    /// indexing. Empty where the set's own configurations could not be paired
    /// with the integrated evaluator's.
    pub diagrams: Vec<usize>,
    /// The entry of [`IntegrateArtifact::configurations`] whose cross section
    /// this pair's configuration is counted in, `None` where the channel's
    /// diagrams carry no integration configuration of the evaluator (a
    /// configuration whose diagrams the colour basis never references).
    pub share: Option<usize>,
}

/// One integration configuration's share of the cross section: MadEvent's
/// single-diagram-enhancement partition of the integrand.
///
/// At every point the integrated term of one evaluator (a fixed-energy
/// subprocess, or a hadronic flavour group with every member's luminosity and
/// both beam orderings) is divided over that evaluator's configurations in
/// proportion to `w_c / Σ w`, with `w_c = AMP2_c` (the coherent squared sum of
/// the configuration's diagram amplitudes, at the coupling the point's `|M|²`
/// was evaluated at) under `sde_strategy = 1`, and `get_channel_cut`'s
/// propagator product under `sde_strategy = 2`. This is the factor
/// `matrix_madevent_group_v4.inc` multiplies MadEvent's channel `c` by, so
/// [`sigma`](Self::sigma) is what MadEvent's `G` directory for the
/// configuration integrates (summed with the configurations MadEvent folds into
/// it by symmetry). It is accumulated from the points and weights the cross
/// section is, during the iterations that enter it, and combined over them and
/// over channels exactly as the cross section is, so the shares of a run sum to
/// [`IntegrateArtifact::sigma_pb`] to rounding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigShare {
    /// The set whose evaluator was integrated: a fixed-energy subprocess, or a
    /// flavour group's representative.
    pub set: usize,
    /// The configuration's index among the evaluator's (the order `AMP2` takes),
    /// or `None` for the evaluator's weight at points where no configuration
    /// carried any (every enhancement weight zero), which contact diagrams alone
    /// can give. Every evaluator banks one such entry.
    pub configuration: Option<usize>,
    /// The configuration's diagrams, in [`set`](Self::set)'s indexing; empty
    /// for `configuration: None`.
    pub diagrams: Vec<usize>,
    /// The set's diagrams no configuration carries: contact diagrams, and
    /// diagrams the colour basis never references. They enter every share
    /// through `|M|²`.
    pub contact_diagrams: Vec<usize>,
    /// Every set whose term this share includes: the subprocess itself at fixed
    /// energy, every member of the flavour group (the representative first) at
    /// proton beams. A group's members share one matrix element and one
    /// configuration partition, so the share is the group's, not split by
    /// member.
    pub members: Vec<SetRef>,
    /// The share in the run's observable unit (pb, or GeV for a decay).
    pub sigma: f64,
    pub sigma_err: f64,
}

/// One final-state phase space's share of a proton-beam integration: the
/// processes with `final_state` outgoing legs and one set of outgoing masses,
/// integrated as one part of the sum over phase spaces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiplicityTotal {
    /// Outgoing legs.
    pub final_state: usize,
    /// The process numbers (`@N`) of the part's subprocesses, each once, in
    /// increasing order.
    pub process_ids: Vec<u32>,
    /// The outgoing masses (GeV) the part's phase space is built for, in leg
    /// order.
    pub final_masses: Vec<f64>,
    /// How many of [`IntegrateArtifact::channels`] belong to the part. The
    /// parts' channels are contiguous and in part order.
    pub channels: usize,
    /// The part's cross section in picobarns: its channels' terms summed, their
    /// errors in quadrature.
    pub sigma_pb: f64,
    pub sigma_err_pb: f64,
    /// The part's χ²/dof: its own iteration totals over the iterations that
    /// entered it, tested against its cross section, each iteration whose
    /// total quotes no variance left out; `None` where fewer than two remain.
    pub chi2_per_dof: Option<f64>,
}

/// The result of one `vibegraph integrate` run: the trained [`VegasGrid`]s plus
/// the inputs that produced them.
///
/// # A compiled-program cache would key on `(model, process)`
///
/// [`model`](Self::model) and [`process`](Self::process) together are the whole
/// input to amplitude compilation: model assets → diagram enumeration → HELAS
/// evaluator. A cache that let `generate` load a compiled
/// [`AmplitudeEvaluator`](crate::helas::eval::AmplitudeEvaluator) instead of
/// recompiling would key on exactly `(model.digest, process, compiler schema
/// version)` — the first two banked here, the third belonging to the cache entry
/// (it says which compiler wrote the program, which this artifact cannot know).
/// So no field is reserved for it: the key is already derivable, and adding the
/// cache needs no schema bump.
///
/// Nothing loads such a cache today, and the measurement says not to build one
/// yet: compilation costs 0.05–0.29 s for every process the CLI can run, against
/// ~13 s for a 20k-event `generate`. Three things would have to be settled first,
/// and none is a `derive`:
///
/// * **Nothing in `helas::eval` is serde-serialisable.** `Op`, `Node<T>`, `Sym`,
///   `Const`, `Folded` and the layout/constant-pool specs would all need it, and
///   their own schema version — the arena's encoding is an internal representation
///   that has changed repeatedly for performance, so it cannot ride the artifact's
///   version.
/// * **"The compiled program" is not one fixed object.** `folded_hel` is an
///   `OnceLock` built lazily on first `eval_m2`, and it is the large part. Whether
///   the expanded arena travels with a cached program, or is rebuilt on load, is a
///   decision about what the cache is even for.
/// * **A pruned evaluator carries a kinematic contract.** `prune_zero_helicities`
///   mutates the evaluator and is correct only for partonic-CM momenta with beams
///   along ±z; replayed under other kinematics it is silently wrong. The pruned
///   flag must not travel unless the contract travels with it and is rechecked on
///   load.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrateArtifact {
    pub format_version: u32,
    /// The [`ENUMERATION_VERSION`] of the build that enumerated
    /// [`sets`](Self::sets). Second, so it is checked before the body is
    /// decoded.
    pub enumeration_version: u32,
    /// The [`MODEL_READER_VERSION`] of the build that read the embedded model
    /// from its UFO. Third, so it is checked before the body is decoded.
    pub model_reader_version: u32,
    /// The process string this artifact was integrated for (`"p p > e+ e-"`).
    pub process: String,
    /// The proc card the run was integrated from, as its text: the process
    /// string is what this build made of it, and the card is what was asked for.
    pub proc_card: String,
    /// The model the amplitudes were compiled from. A process string is not a
    /// model: `import model sm` and `import model sm-no_b_mass` spell the same
    /// `generate` line while giving different physics, so the model is banked and
    /// compared rather than assumed.
    pub model: ModelIdentity,
    /// The parton densities and parameters the integration read.
    pub inputs: RunInputs,
    /// Factorization scale μF (GeV) where one constant applies to the whole
    /// run. `None` where none does: the beams read no parton densities, the
    /// scale is chosen per event, or the two beams' fixed scales differ. The
    /// [`run_card`](Self::run_card) records which.
    pub mu_f: Option<f64>,
    /// Total hadronic collision energy √s (GeV).
    pub sqrt_s_had: f64,
    /// Evaluations per iteration the run was asked for; a multichannel run splits
    /// this across its channels by `αⱼ` (see [`ChannelGrid::neval`]).
    pub neval: usize,
    pub niter: usize,
    /// The seed the integration ran at.
    pub seed: u64,
    /// The run card's integration fields, as resolved.
    pub run_card: RunCard,
    /// The run card's generation fields, recorded for a generation to replay.
    /// Nothing in the integration reads them.
    pub generate: GenerateSettings,
    /// One entry per phase-space channel, in the combiner's channel order.
    pub channels: Vec<ChannelGrid>,
    /// The summed cross section: `Σⱼ σⱼ`, with the channel errors in quadrature.
    pub sigma_pb: f64,
    pub sigma_err_pb: f64,
    /// The run's iteration χ²/dof, `None` where fewer than two iterations
    /// entered the result.
    pub chi2_per_dof: Option<f64>,
    /// Each final-state phase space's total, in part order, for a run at
    /// proton beams; empty for fixed-energy beams and decays, which integrate a
    /// single phase space and record its total as [`sigma_pb`](Self::sigma_pb).
    pub multiplicities: Vec<MultiplicityTotal>,
    /// The phase-space maps the run integrated under, every choice settled. A
    /// generator rebuilds its channels from these.
    pub maps: MapChoices,
    /// The rule every channel's [`VegasGrid`] was refined under, recorded for
    /// provenance: replaying a trained grid does not refine it, so no reader
    /// needs the rule to sample. `None` is an artifact whose channels were
    /// trained by no VEGAS grid; no writer produces one yet.
    pub grid_rule: Option<GridRule>,
    /// The floor the α survey's selection weights were raised to before the
    /// grids were trained, or `None` for weights installed as surveyed.
    /// Recorded for provenance: the channels' [`ChannelGrid::alpha`] are the
    /// weights as installed, which is all a replay reads.
    pub alpha_floor: Option<f64>,
    /// [`channel_map_digest`] of the channels the grids were trained through,
    /// in [`channels`](Self::channels) order. A generation recomputes it from
    /// the channels it rebuilds and refuses a mismatch: equal `(group, diagram)`
    /// keys and grid dimensions do not make two maps the same function. The
    /// key encodes a map's parameters, not the code that samples it.
    pub channel_map_digest: String,
    /// The restricted model the amplitudes were compiled from, whose
    /// [`model_digest`] is [`model`](Self::model)'s digest. A generation
    /// rebuilds its model from these bytes and reads no UFO directory, and
    /// [`inputs`](Self::inputs)' parameter moves are relative to its defaults.
    pub embedded: EmbeddedModel,
    /// The param card's text, verbatim, or `None` for a run that read none.
    /// For the record: a generation binds from [`RunInputs::params`] and
    /// [`RunInputs::decays`].
    pub param_card: Option<String>,
    /// Every diagram set the run integrated, in enumeration order, which a
    /// generation reads instead of enumerating the proc card again.
    pub sets: Vec<DiagramSet>,
    /// [`diagram_set_digest`] of [`sets`](Self::sets): the digest a
    /// `vibegraph enumerate` run of the same card records.
    pub diagram_set_digest: String,
    /// One entry per diagram set, in set order: |M|² at fixed phase-space
    /// points under the bound param card ([`crate::amplitude_probe`]). A
    /// generation recomputes every point and refuses a build that moved one.
    pub amplitude_probe: Vec<SetProbe>,
    /// Every integrated evaluator's configuration shares ([`ConfigShare`]), in
    /// evaluator order (subprocess or flavour group, part by part), each
    /// evaluator's configurations in `AMP2` order followed by its unattributed
    /// entry.
    pub configurations: Vec<ConfigShare>,
    /// The vibegraph release ([`WRITER_VERSION`]) that wrote the file. Last, so a
    /// version-24 payload decodes by appending the absent value. `None` for a
    /// version-24 file, which records no writer.
    pub writer_version: Option<String>,
    /// Every channel's unweighting maximum as the run scanned it, with the
    /// recipe of that scan. Last, so an older payload decodes by appending the
    /// absent value. `None` for a file of version 26 or older, and for a run
    /// that stored none.
    pub stored_maxima: Option<StoredMaxima>,
    /// The fewest points a channel had to accept in an iteration for its grid to
    /// be refined on them (`integrate --min-refine-accepted`). Last, so an older
    /// payload decodes by appending the absent value. `None` for a file of
    /// version 27 or older, whose runs refined every channel every iteration.
    pub min_refine_accepted: Option<u32>,
    /// How many points at a time the integration evaluated
    /// (`integrate --lanes`): `None` for one at a time. Last, so an older
    /// payload decodes by appending the absent value. `None` for a file of
    /// version 28 or older, every one of which was integrated a point at a
    /// time.
    pub lanes: Option<u32>,
    /// `Σ|w|` beside [`sigma_pb`](Self::sigma_pb): the integral of the weight's
    /// modulus, in the same unit, its iterations combined as σ's are. Equal to
    /// σ where no weight was negative; larger where an interference term
    /// cancels. A convergence target's relative error is measured against it.
    /// Last, so an older payload decodes by appending the absent value. `None`
    /// for a file of version 29 or older.
    pub sigma_abs_pb: Option<f64>,
    /// How [`stored_maxima`](Self::stored_maxima) came to be. `None` where the
    /// file stores none, and for a file of version 30 or older, whose stored
    /// maxima are `integrate`'s own.
    pub maxima_scan: Option<MaximaScanRecord>,
    /// Each process line's own cross section, in card order. Last, so an older
    /// payload decodes by appending the absent values. `None` for a file of
    /// version 30 or older.
    pub process_lines: Option<Vec<ProcessLineTotal>>,
}

/// Who chose the recipe the stored maxima were scanned under, and what the scan
/// predicts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaximaScanRecord {
    pub origin: ScanOrigin,
    /// The vibegraph version that ran the scan, which for a `scan-maxima` need
    /// not be the one that ran the integration.
    pub writer_version: String,
    /// Accepted events per trial the maxima predict
    /// ([`expected_acceptance`](crate::generate::expected_acceptance)), before
    /// any `--max-scale`.
    pub expected_acceptance: f64,
}

/// Which command scanned the stored maxima.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ScanOrigin {
    /// `integrate`'s own scan, under its default recipe. A generation reads it
    /// only where its own recipe is the same.
    Integration,
    /// `vibegraph scan-maxima`, at a recipe somebody chose: a generation that
    /// names no recipe takes this one.
    Command {
        /// SHA-256 of the artifact file the scan read.
        scanned_sha256: String,
    },
}

/// One process line's cross section, or that of the neighbouring lines a run
/// could not tell apart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessLineTotal {
    /// The lines, counted from 0 among the card's `generate` and `add process`
    /// lines. Several only for a run started from a diagram artifact, where
    /// neighbouring lines carry one process number.
    pub lines: Vec<usize>,
    /// Their cross section together, in the run's observable unit (pb, or GeV
    /// for a decay).
    pub sigma: f64,
    pub sigma_err: f64,
    /// Why the cross section is zero, where it is.
    pub zeroed_by: Option<LineZero>,
}

/// Why a process line's cross section is zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineZero {
    /// The cuts rejected every point: `cut` is the run-card parameter that alone
    /// does so, where one was found, and `why` says it in words.
    Cuts { cut: Option<String>, why: String },
    /// Every subprocess passes through a coupling that is zero at the card.
    VanishingMatrixElement,
    /// Points passed the cuts and none carried weight.
    NoWeight,
}

/// The unweighting maxima `integrate` or `scan-maxima` scanned on the
/// artifact's frozen grids, the scan `generate` would otherwise repeat in every
/// job. [`IntegrateArtifact::maxima_scan`] says which.
///
/// The scan is `generate`'s own ([`crate::generate::scan_maxima`]): the same
/// integrand built from the artifact, the same [`Unweighter`](crate::unweight::Unweighter)
/// scan, on a seed derived from the integration's. So a `generate` scan under
/// the same budget, rule and seed reproduces these maxima exactly, and a
/// `generate` asking for the same budget and rule reads them instead. The final
/// integration iteration's points cannot stand in for the scan: the grid is
/// refined once more after them, so they were drawn from a grid other than the
/// frozen one `generate` samples.
///
/// One entry per channel, in [`IntegrateArtifact::channels`] order, which
/// covers every part of a multi-multiplicity run: a part's maxima are its
/// channels'.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredMaxima {
    /// The scan budget, as `generate --scan-points` spells it.
    pub budget: StoredScanBudget,
    /// The share of each channel's scanned weight left above its maximum: `0`
    /// for the largest weight seen (`--max-truncation 0`).
    pub excess_share: f64,
    /// The seed the scan ran on.
    pub seed: u64,
    /// One entry per channel, in channel order.
    pub channels: Vec<StoredChannelMaximum>,
}

/// A stored scan's budget: [`ScanBudget`](crate::unweight::ScanBudget) as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoredScanBudget {
    /// Every channel scanned on this many points.
    PerChannel(u64),
    /// Each channel scanned on the points the integration spent on it per
    /// iteration.
    IntegrationShare,
    /// Each channel scanned on this many times the points the integration spent
    /// on it per iteration. Last, so the encodings of the other two stand.
    ScaledShare(u64),
}

/// What one channel's stored scan found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredChannelMaximum {
    /// The maximum the accept/reject pass normalises the channel against.
    pub w_max: f64,
    /// The largest weight the scan saw.
    pub w_peak: f64,
    /// Scanned points with a non-zero weight.
    pub nonzero: u64,
    /// The weight tail's Hill index, where the scan kept enough weights.
    pub tail_index: Option<f64>,
}

/// SHA-256 over every channel's
/// [`DiagramChannel::map_key`](crate::phasespace::DiagramChannel::map_key), in
/// channel order, each key terminated by a newline. A key is printable ASCII
/// with no newline, so the encoding is injective on the ordered list: no
/// reordering or re-splitting of keys gives the same bytes.
pub fn channel_map_digest<S: AsRef<str>>(keys: &[S]) -> String {
    let mut bytes = Vec::new();
    for key in keys {
        let key = key.as_ref();
        debug_assert!(!key.contains('\n'), "a map key holds a newline: {key:?}");
        bytes.extend_from_slice(key.as_bytes());
        bytes.push(b'\n');
    }
    crate::ufo::identity::digest_bytes(&bytes)
}

/// The temporary name `out` is written under: a hidden sibling, so the rename
/// that completes it stays on one filesystem and is atomic.
pub(crate) fn partial_path(out: &Path) -> PathBuf {
    let name = out
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    out.with_file_name(format!(".{name}.{}.partial", std::process::id()))
}

/// Prefix of the encoded artifact, decoded on its own so a file written by a
/// different schema version is refused before its body is interpreted.
#[derive(Debug, Deserialize)]
struct VersionHeader {
    format_version: u32,
}

impl IntegrateArtifact {
    /// The single trained grid of a run that was not split across channels.
    #[cfg(test)]
    pub(crate) fn sole_grid(&self) -> Option<&VegasGrid> {
        match self.channels.as_slice() {
            [only] => Some(&only.grid),
            _ => None,
        }
    }

    /// Serialize and write to `path`, refusing to overwrite an existing file
    /// unless `force` is set, and refusing any
    /// [`format_version`](Self::format_version) but [`FORMAT_VERSION`], the only
    /// layout this struct serializes.
    ///
    /// The file is written under a hidden name beside `path` and renamed once
    /// complete, so `path` holds what it held or the whole new artifact, and a
    /// reader that has the old one open goes on reading it.
    pub fn write_to_path(&self, path: &Path, force: bool) -> Result<(), ArtifactError> {
        // Only the current layout is written: an older version's bytes lack the
        // trailing writer field this struct serializes.
        if self.format_version != FORMAT_VERSION {
            return Err(ArtifactError::UnwritableVersion {
                found: self.format_version,
                oldest: OLDEST_READABLE_VERSION,
                expected: FORMAT_VERSION,
            });
        }
        if !force && path.exists() {
            return Err(ArtifactError::AlreadyExists {
                path: path.display().to_string(),
            });
        }
        let raw = bincode::serialize(self).map_err(ArtifactError::Encode)?;
        let compressed =
            zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).map_err(ArtifactError::Zstd)?;
        let partial = partial_path(path);
        let failed = |at: &Path| {
            let path = at.display().to_string();
            move |source| ArtifactError::Io { path, source }
        };
        // `create_new`, so another writer's partial file is never written into,
        // nor removed below.
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial)
            .map_err(failed(&partial))?;
        let written = file
            .write_all(&compressed)
            .and_then(|()| file.sync_all())
            .and_then(|()| std::fs::rename(&partial, path));
        written.map_err(|e| {
            let _ = std::fs::remove_file(&partial);
            failed(path)(e)
        })
    }

    /// Read and decode a previously written artifact.
    ///
    /// The format version is read from the payload's prefix before the body is
    /// decoded, so a file written by another schema version is refused by name —
    /// never misread into whatever the current field order happens to accept —
    /// and then the enumeration and model-reader versions, so a file whose
    /// sets another enumeration produced, or whose model another reader read,
    /// is refused by name before anything reads them.
    pub fn read_from_path(path: &Path) -> Result<Self, ArtifactError> {
        Self::read_hashed(path).map(|(artifact, _)| artifact)
    }

    /// [`read_from_path`](Self::read_from_path), with the SHA-256 of the file's
    /// bytes as read: the digest and the decoded artifact come from one read.
    pub fn read_hashed(path: &Path) -> Result<(Self, String), ArtifactError> {
        let compressed = std::fs::read(path).map_err(|source| ArtifactError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let sha256 = crate::ufo::identity::digest_bytes(&compressed);
        let mut raw = zstd::decode_all(compressed.as_slice()).map_err(ArtifactError::Zstd)?;
        let header: VersionHeader = bincode::deserialize(&raw).map_err(ArtifactError::Decode)?;
        let artifact: Self = match header.format_version {
            version @ OLDEST_READABLE_VERSION..=FORMAT_VERSION => {
                let (_, enumeration_version): (u32, u32) =
                    bincode::deserialize(&raw).map_err(ArtifactError::Decode)?;
                if enumeration_version != ENUMERATION_VERSION {
                    return Err(ArtifactError::EnumerationVersion {
                        found: enumeration_version,
                        expected: ENUMERATION_VERSION,
                    });
                }
                if version <= READERLESS_VERSION {
                    // The reader version's place, after the format and
                    // enumeration versions' eight bytes.
                    raw.splice(8..8, UNRECORDED_MODEL_READER_VERSION.to_le_bytes());
                }
                let (_, _, model_reader_version): (u32, u32, u32) =
                    bincode::deserialize(&raw).map_err(ArtifactError::Decode)?;
                if model_reader_version != MODEL_READER_VERSION {
                    return Err(ArtifactError::ModelReaderVersion {
                        found: model_reader_version,
                        expected: MODEL_READER_VERSION,
                    });
                }
                if version == WRITERLESS_VERSION {
                    // The trailing `Option` tag of an absent writer.
                    raw.push(0);
                }
                if version <= MAXIMALESS_VERSION {
                    // The trailing `Option` tag of absent maxima.
                    raw.push(0);
                }
                if version <= GUARDLESS_VERSION {
                    // The trailing `Option` tag of an absent refinement guard.
                    raw.push(0);
                }
                if version <= LANELESS_VERSION {
                    // The trailing `Option` tag of an absent lane width.
                    raw.push(0);
                }
                if version <= ABSLESS_VERSION {
                    // The trailing `Option` tag of an absent `Σ|w|`.
                    raw.push(0);
                }
                if version <= SCAN_RECORDLESS_VERSION {
                    // The trailing `Option` tags of an absent scan record and
                    // absent process-line totals.
                    raw.extend([0, 0]);
                }
                bincode::deserialize(&raw).map_err(ArtifactError::Decode)?
            }
            found => {
                return Err(ArtifactError::UnsupportedVersion {
                    found,
                    oldest: OLDEST_READABLE_VERSION,
                    expected: FORMAT_VERSION,
                })
            }
        };
        artifact.check_embedded()?;
        let mut artifact = artifact;
        artifact.annotate_squared_orders()?;
        crate::diagrams::decay_pairing::annotate_pairing(
            &mut artifact.sets,
            artifact.run_card.identical_decay_pairing(),
        )
        .map_err(ArtifactError::DecayPairing)?;
        Ok((artifact, sha256))
    }

    /// Refuse an artifact whose embedded model does not digest to the recorded
    /// identity, or whose diagram sets do not digest to the recorded
    /// [`diagram_set_digest`](Self::diagram_set_digest).
    fn check_embedded(&self) -> Result<(), ArtifactError> {
        let embedded = model_digest(&self.embedded.parsed);
        if embedded != self.model.digest {
            return Err(ArtifactError::ModelDigestMismatch {
                label: self.model.label(),
                recorded: self.model.digest.clone(),
                embedded,
            });
        }
        let computed = diagram_set_digest(&self.sets);
        if computed != self.diagram_set_digest {
            return Err(ArtifactError::DiagramDigestMismatch {
                recorded: self.diagram_set_digest.clone(),
                computed,
            });
        }
        Ok(())
    }

    /// Derive the sets' squared-order selections again from the recorded card
    /// ([`DiagramSet::squared_orders`] is not serialized). Only a card with
    /// squared-order constraints needs the model for it, so only such a card
    /// rebuilds it here.
    fn annotate_squared_orders(&mut self) -> Result<(), ArtifactError> {
        let card = crate::diagrams::parse_proc_card(
            &self.proc_card,
            &crate::diagrams::ParsingOptions::default(),
        )?;
        if card.processes.iter().all(|p| p.squared_orders.is_empty()) {
            return Ok(());
        }
        let model = self.loaded_model()?;
        crate::diagrams::squared::annotate_sets(&mut self.sets, &card, &model.model)?;
        Ok(())
    }

    /// The model the run used, rebuilt from the embedded bytes under the
    /// recorded identity.
    pub fn loaded_model(&self) -> Result<LoadedModel, ArtifactError> {
        Ok(LoadedModel::from_restricted(
            self.embedded.parsed.clone(),
            self.embedded.naming.clone(),
            &self.model.name,
            &self.model.restrict,
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::adapt::Adapt;
    use crate::ufo::sm::SMRestrict;
    use crate::vegas::VegasGrid;

    fn one_channel(grid: VegasGrid) -> ChannelGrid {
        ChannelGrid {
            key: ChannelKey::Whole,
            alpha: 1.0,
            neval: 1000,
            grid,
            sigma_pb: 934.42,
            sigma_err_pb: 0.87,
            chi2_per_dof: Some(1.02),
            sampler: None,
            members: vec![ChannelMember {
                set: SetRef {
                    set: 0,
                    final_order: vec![0, 1],
                },
                diagrams: vec![0],
                share: Some(0),
            }],
        }
    }

    fn sample_artifact() -> IntegrateArtifact {
        IntegrateArtifact {
            format_version: FORMAT_VERSION,
            enumeration_version: ENUMERATION_VERSION,
            model_reader_version: MODEL_READER_VERSION,
            writer_version: Some(WRITER_VERSION.to_string()),
            stored_maxima: None,
            min_refine_accepted: None,
            lanes: None,
            sigma_abs_pb: None,
            maxima_scan: None,
            process_lines: None,
            process: "p p > e+ e-".to_string(),
            proc_card: "import model sm\ngenerate p p > e+ e-\n".to_string(),
            model: ModelIdentity::interned_sm(SMRestrict::Default),
            inputs: RunInputs::with_pdf(PdfInput::Lhapdf {
                lhaid: 247000,
                set: "NNPDF23_lo_as_0130_qed".to_string(),
                member: 0,
                files: vec![
                    FileDigest {
                        name: "NNPDF23_lo_as_0130_qed.info".to_string(),
                        sha256: "f961a1".to_string(),
                    },
                    FileDigest {
                        name: "NNPDF23_lo_as_0130_qed_0000.dat".to_string(),
                        sha256: "5ac949".to_string(),
                    },
                ],
            }),
            mu_f: Some(91.1880),
            sqrt_s_had: 13000.0,
            neval: 1000,
            niter: 2,
            seed: 42,
            run_card: RunCard::default()
                .split()
                .expect("the default card splits")
                .0,
            generate: RunCard::default()
                .split()
                .expect("the default card splits")
                .1,
            channels: vec![one_channel(VegasGrid::new(3, 64, 1.5))],
            sigma_pb: 934.42,
            sigma_err_pb: 0.87,
            chi2_per_dof: Some(1.02),
            multiplicities: vec![MultiplicityTotal {
                final_state: 2,
                process_ids: vec![1],
                final_masses: vec![0.0, 0.0],
                channels: 1,
                sigma_pb: 934.42,
                sigma_err_pb: 0.87,
                chi2_per_dof: Some(1.02),
            }],
            maps: MapChoices::LEGACY,
            grid_rule: Some(GridRule::UNBOUNDED),
            channel_map_digest: channel_map_digest(&["n=2;T"]),
            alpha_floor: Some(crate::phasespace::DEFAULT_ALPHA_FLOOR),
            embedded: EmbeddedModel::of(&LoadedModel::interned_sm(SMRestrict::Default)),
            param_card: Some("BLOCK MASS\n 23 9.118800e+01\n".to_string()),
            sets: Vec::new(),
            diagram_set_digest: diagram_set_digest(&[]),
            amplitude_probe: Vec::new(),
            configurations: vec![ConfigShare {
                set: 0,
                configuration: Some(0),
                diagrams: vec![0],
                contact_diagrams: Vec::new(),
                members: vec![SetRef {
                    set: 0,
                    final_order: vec![0, 1],
                }],
                sigma: 934.42,
                sigma_err: 0.87,
            }],
        }
    }

    /// Version 21's fields, in order: this build's fields up to
    /// [`IntegrateArtifact::channel_map_digest`], without the embedded model,
    /// param card, diagram sets, their digest and the amplitude probe. Its
    /// channels are this build's records, whose member lists version 21 did not
    /// have; the tests built on it refuse by version before any channel is read.
    #[derive(Serialize)]
    struct V21Artifact<'a> {
        format_version: u32,
        process: &'a String,
        proc_card: &'a String,
        model: &'a ModelIdentity,
        inputs: &'a RunInputs,
        mu_f: Option<f64>,
        sqrt_s_had: f64,
        neval: usize,
        niter: usize,
        seed: u64,
        run_card: &'a RunCard,
        generate: &'a GenerateSettings,
        channels: &'a Vec<ChannelGrid>,
        sigma_pb: f64,
        sigma_err_pb: f64,
        chi2_per_dof: Option<f64>,
        multiplicities: &'a Vec<MultiplicityTotal>,
        maps: MapChoices,
        grid_rule: Option<GridRule>,
        alpha_floor: Option<f64>,
        channel_map_digest: &'a String,
    }

    /// `a`'s values in version 21's shape, stamped `version`.
    fn v21_bytes(a: &IntegrateArtifact, version: u32) -> Vec<u8> {
        bincode::serialize(&V21Artifact {
            format_version: version,
            process: &a.process,
            proc_card: &a.proc_card,
            model: &a.model,
            inputs: &a.inputs,
            mu_f: a.mu_f,
            sqrt_s_had: a.sqrt_s_had,
            neval: a.neval,
            niter: a.niter,
            seed: a.seed,
            run_card: &a.run_card,
            generate: &a.generate,
            channels: &a.channels,
            sigma_pb: a.sigma_pb,
            sigma_err_pb: a.sigma_err_pb,
            chi2_per_dof: a.chi2_per_dof,
            multiplicities: &a.multiplicities,
            maps: a.maps,
            grid_rule: a.grid_rule,
            alpha_floor: a.alpha_floor,
            channel_map_digest: &a.channel_map_digest,
        })
        .unwrap()
    }

    /// Version 22's channel record: this build's without
    /// [`ChannelGrid::members`].
    #[derive(Serialize)]
    struct V22ChannelGrid<'a> {
        key: ChannelKey,
        alpha: f64,
        neval: usize,
        grid: &'a VegasGrid,
        sigma_pb: f64,
        sigma_err_pb: f64,
        chi2_per_dof: Option<f64>,
        sampler: &'a Option<ChannelSampler>,
    }

    /// Version 22's real shape, field for field: version 21's, then the
    /// embedded model, the param card, the diagram sets, their digest and the
    /// amplitude probe; its channels without members and no configuration
    /// shares.
    #[derive(Serialize)]
    struct V22Artifact<'a> {
        format_version: u32,
        process: &'a String,
        proc_card: &'a String,
        model: &'a ModelIdentity,
        inputs: &'a RunInputs,
        mu_f: Option<f64>,
        sqrt_s_had: f64,
        neval: usize,
        niter: usize,
        seed: u64,
        run_card: &'a RunCard,
        generate: &'a GenerateSettings,
        channels: Vec<V22ChannelGrid<'a>>,
        sigma_pb: f64,
        sigma_err_pb: f64,
        chi2_per_dof: Option<f64>,
        multiplicities: &'a Vec<MultiplicityTotal>,
        maps: MapChoices,
        grid_rule: Option<GridRule>,
        alpha_floor: Option<f64>,
        channel_map_digest: &'a String,
        embedded: &'a EmbeddedModel,
        param_card: &'a Option<String>,
        sets: &'a Vec<DiagramSet>,
        diagram_set_digest: &'a String,
        amplitude_probe: &'a Vec<SetProbe>,
    }

    /// `a`'s values in version 22's shape, stamped 22.
    fn v22_bytes(a: &IntegrateArtifact) -> Vec<u8> {
        bincode::serialize(&V22Artifact {
            format_version: 22,
            process: &a.process,
            proc_card: &a.proc_card,
            model: &a.model,
            inputs: &a.inputs,
            mu_f: a.mu_f,
            sqrt_s_had: a.sqrt_s_had,
            neval: a.neval,
            niter: a.niter,
            seed: a.seed,
            run_card: &a.run_card,
            generate: &a.generate,
            channels: a
                .channels
                .iter()
                .map(|c| V22ChannelGrid {
                    key: c.key,
                    alpha: c.alpha,
                    neval: c.neval,
                    grid: &c.grid,
                    sigma_pb: c.sigma_pb,
                    sigma_err_pb: c.sigma_err_pb,
                    chi2_per_dof: c.chi2_per_dof,
                    sampler: &c.sampler,
                })
                .collect(),
            sigma_pb: a.sigma_pb,
            sigma_err_pb: a.sigma_err_pb,
            chi2_per_dof: a.chi2_per_dof,
            multiplicities: &a.multiplicities,
            maps: a.maps,
            grid_rule: a.grid_rule,
            alpha_floor: a.alpha_floor,
            channel_map_digest: &a.channel_map_digest,
            embedded: &a.embedded,
            param_card: &a.param_card,
            sets: &a.sets,
            diagram_set_digest: &a.diagram_set_digest,
            amplitude_probe: &a.amplitude_probe,
        })
        .unwrap()
    }

    /// A version-22 file is refused by its version, with the re-integrate
    /// remedy. The payload is version 22's real shape: this build's values with
    /// no channel members and no configuration shares. Stamped with this
    /// build's version it would misread the first channel's missing member
    /// list out of the next channel's bytes; stamped 22 it is never decoded.
    #[test]
    fn a_version_22_artifact_is_refused() {
        let a = sample_artifact();
        assert!(!a.channels[0].members.is_empty() && !a.configurations.is_empty());
        let raw = v22_bytes(&a);
        let current = bincode::serialize(&a).unwrap();
        assert_ne!(
            current[4..],
            raw[4..],
            "version 22's shape is not this build's"
        );

        let dir = scratch_dir("v22");
        let path = dir.join("v22.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-22 file");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion {
                    found: 22,
                    oldest: 24,
                    expected: FORMAT_VERSION
                }
            ),
            "{err}"
        );
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-23 file is refused by its version, with the re-integrate
    /// remedy. The payload is version 23's real shape: the current encoding
    /// with the enumeration and model-reader versions' eight bytes removed,
    /// which is exactly version 23's field order.
    #[test]
    fn a_version_23_artifact_is_refused() {
        let a = sample_artifact();
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(
            current[4..8],
            ENUMERATION_VERSION.to_le_bytes(),
            "the enumeration version is the second field"
        );
        assert_eq!(
            current[8..12],
            MODEL_READER_VERSION.to_le_bytes(),
            "the model-reader version is the third field"
        );
        let mut raw = 23u32.to_le_bytes().to_vec();
        raw.extend_from_slice(&current[12..]);

        let dir = scratch_dir("v23");
        let path = dir.join("v23.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-23 file");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion {
                    found: 23,
                    oldest: 24,
                    expected: FORMAT_VERSION
                }
            ),
            "{err}"
        );
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An artifact recording another enumeration version is refused on read by
    /// name, naming both versions and the remedy, although its model and sets
    /// pass every digest check: the sets digest to what they hold, whatever
    /// enumeration computed them, and the amplitude probe recompiles those
    /// same sets.
    ///
    /// Cannot detect an enumeration change made without bumping
    /// [`ENUMERATION_VERSION`]; the known-answer test in
    /// [`crate::diagrams::artifact`] is what sees that.
    #[test]
    fn another_enumeration_version_is_refused_by_name() {
        let dir = scratch_dir("enumeration");
        for version in [ENUMERATION_VERSION - 1, ENUMERATION_VERSION + 1] {
            let mut a = sample_artifact();
            a.enumeration_version = version;
            let path = dir.join(format!("e{version}.bin.zst"));
            a.write_to_path(&path, true).unwrap();
            let err = IntegrateArtifact::read_from_path(&path)
                .expect_err("another enumeration version must be refused");
            assert!(
                matches!(
                    err,
                    ArtifactError::EnumerationVersion { found, expected }
                        if found == version && expected == ENUMERATION_VERSION
                ),
                "{err}"
            );
            let message = err.to_string();
            assert!(
                message.contains(&format!("enumeration version {version}")),
                "{message}"
            );
            assert!(
                message.contains(&format!("version {ENUMERATION_VERSION}:")),
                "{message}"
            );
            assert!(message.contains("`vibegraph integrate`"), "{message}");
        }
        let path = dir.join("same.bin.zst");
        sample_artifact().write_to_path(&path, true).unwrap();
        IntegrateArtifact::read_from_path(&path).unwrap();
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An artifact recording another model-reader version is refused on read by
    /// name, naming both versions and the remedy, although its embedded model
    /// digests to the identity it records: the digest is taken over the model
    /// as its writer read it.
    ///
    /// Cannot detect a reader change made without bumping
    /// [`MODEL_READER_VERSION`]; the known-answer test in
    /// [`crate::ufo::reader_version`] is what sees that.
    #[test]
    fn another_model_reader_version_is_refused_by_name() {
        let dir = scratch_dir("reader");
        for version in [MODEL_READER_VERSION - 1, MODEL_READER_VERSION + 1] {
            let mut a = sample_artifact();
            a.model_reader_version = version;
            let path = dir.join(format!("r{version}.bin.zst"));
            a.write_to_path(&path, true).unwrap();
            let err = IntegrateArtifact::read_from_path(&path)
                .expect_err("another model-reader version must be refused");
            assert!(
                matches!(
                    err,
                    ArtifactError::ModelReaderVersion { found, expected }
                        if found == version && expected == MODEL_READER_VERSION
                ),
                "{err}"
            );
            let message = err.to_string();
            assert!(
                message.contains(&format!("model-reader version {version}")),
                "{message}"
            );
            assert!(message.contains("`vibegraph integrate`"), "{message}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-25 file, which records no model-reader version, is read as
    /// [`UNRECORDED_MODEL_READER_VERSION`]: the payload is version 25's real
    /// shape, this build's encoding with the reader version's four bytes and
    /// the trailing tags of the absent maxima, refinement guard and lane width
    /// removed, and it reads back to the same artifact but for the version.
    #[test]
    fn a_version_25_artifact_is_read_as_reader_version_1() {
        let a = sample_artifact();
        assert!(a.stored_maxima.is_none());
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(
            current[current.len() - 6..],
            [0; 6],
            "the absent maxima's, refinement guard's, lane width's and Σ|w|'s tags, then the scan record's and the process lines', are last"
        );
        let mut raw = READERLESS_VERSION.to_le_bytes().to_vec();
        raw.extend_from_slice(&current[4..8]);
        raw.extend_from_slice(&current[12..current.len() - 6]);

        let dir = scratch_dir("v25");
        let path = dir.join("v25.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.format_version, READERLESS_VERSION);
        assert_eq!(b.model_reader_version, UNRECORDED_MODEL_READER_VERSION);
        let mut restamped = b.clone();
        restamped.format_version = FORMAT_VERSION;
        assert_eq!(bincode::serialize(&restamped).unwrap(), current);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-26 file, which records no maxima, is read with none: the
    /// payload is version 26's real shape, this build's encoding of an artifact
    /// without maxima less the trailing tags of the maxima, the refinement guard
    /// and the lane width, and it reads back to the same bytes but for the
    /// version.
    #[test]
    fn a_version_26_artifact_is_read_with_no_stored_maxima() {
        let a = sample_artifact();
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(
            current[current.len() - 6..],
            [0; 6],
            "the absent maxima's, refinement guard's, lane width's and Σ|w|'s tags, then the scan record's and the process lines', are last"
        );
        let mut raw = MAXIMALESS_VERSION.to_le_bytes().to_vec();
        raw.extend_from_slice(&current[4..current.len() - 6]);

        let dir = scratch_dir("v26");
        let path = dir.join("v26.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.format_version, MAXIMALESS_VERSION);
        assert_eq!(b.stored_maxima, None);
        let mut restamped = b.clone();
        restamped.format_version = FORMAT_VERSION;
        assert_eq!(bincode::serialize(&restamped).unwrap(), current);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-27 file, which records no refinement guard, is read with none:
    /// the payload is this build's encoding of an artifact without a guard less
    /// the trailing tags of the guard and the lane width, and it reads back to
    /// the same bytes but for the version. A recorded guard survives the round
    /// trip.
    #[test]
    fn a_version_27_artifact_is_read_with_no_refinement_guard() {
        let a = sample_artifact();
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(
            current[current.len() - 5..],
            [0; 5],
            "the absent guard's, lane width's and Σ|w|'s tags, then the scan record's and the process lines', are last"
        );
        let mut raw = GUARDLESS_VERSION.to_le_bytes().to_vec();
        raw.extend_from_slice(&current[4..current.len() - 5]);

        let dir = scratch_dir("v27");
        let path = dir.join("v27.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.format_version, GUARDLESS_VERSION);
        assert_eq!(b.min_refine_accepted, None);
        let mut restamped = b.clone();
        restamped.format_version = FORMAT_VERSION;
        assert_eq!(bincode::serialize(&restamped).unwrap(), current);

        let mut guarded = sample_artifact();
        guarded.min_refine_accepted = Some(64);
        let path = dir.join("v28.bin.zst");
        guarded.write_to_path(&path, true).unwrap();
        let back = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(back.min_refine_accepted, Some(64));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-28 file, which records no lane width, is read as a run that
    /// evaluated one point at a time: the payload is this build's encoding of
    /// such an artifact less the trailing tag, and it reads back to the same
    /// bytes but for the version. A recorded width survives the round trip.
    #[test]
    fn a_version_28_artifact_is_read_as_evaluated_one_point_at_a_time() {
        let a = sample_artifact();
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(
            current[current.len() - 4..],
            [0; 4],
            "the absent lane width's and Σ|w|'s tags, then the scan record's and the process lines', are last"
        );
        let mut raw = LANELESS_VERSION.to_le_bytes().to_vec();
        raw.extend_from_slice(&current[4..current.len() - 4]);

        let dir = scratch_dir("v28");
        let path = dir.join("v28.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.format_version, LANELESS_VERSION);
        assert_eq!(b.lanes, None);
        let mut restamped = b.clone();
        restamped.format_version = FORMAT_VERSION;
        assert_eq!(bincode::serialize(&restamped).unwrap(), current);

        let mut batched = sample_artifact();
        batched.lanes = Some(4);
        let path = dir.join("v29.bin.zst");
        batched.write_to_path(&path, true).unwrap();
        let back = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(back.lanes, Some(4));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-29 file, which records no `Σ|w|`, is read with none: the
    /// payload is this build's encoding of such an artifact less the trailing
    /// tag, and it reads back to the same bytes but for the version. A recorded
    /// `Σ|w|` survives the round trip to the bit.
    #[test]
    fn a_version_29_artifact_is_read_with_no_sigma_abs() {
        let a = sample_artifact();
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(
            current[current.len() - 3..],
            [0; 3],
            "the absent Σ|w|'s tag, then the scan record's and the process lines', are last"
        );
        let mut raw = ABSLESS_VERSION.to_le_bytes().to_vec();
        raw.extend_from_slice(&current[4..current.len() - 3]);

        let dir = scratch_dir("v29");
        let path = dir.join("v29.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.format_version, ABSLESS_VERSION);
        assert_eq!(b.sigma_abs_pb, None);
        let mut restamped = b.clone();
        restamped.format_version = FORMAT_VERSION;
        assert_eq!(bincode::serialize(&restamped).unwrap(), current);

        let mut signed = sample_artifact();
        signed.sigma_abs_pb = Some(0.1 + 0.2);
        let path = dir.join("v30.bin.zst");
        signed.write_to_path(&path, true).unwrap();
        let back = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(
            back.sigma_abs_pb.map(f64::to_bits),
            Some((0.1_f64 + 0.2).to_bits())
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-30 file is read with no scan record and no process-line totals,
    /// its stored maxima as they were: the payload is this build's encoding of
    /// such an artifact less the two trailing tags, and it reads back to the same
    /// bytes but for the version. Both records survive the round trip.
    #[test]
    fn a_version_30_artifact_is_read_with_no_scan_record() {
        let mut a = sample_artifact();
        a.stored_maxima = Some(StoredMaxima {
            budget: StoredScanBudget::IntegrationShare,
            excess_share: 0.003,
            seed: 9,
            channels: vec![StoredChannelMaximum {
                w_max: 2.0,
                w_peak: 3.0,
                nonzero: 900,
                tail_index: Some(1.9),
            }],
        });
        a.sigma_abs_pb = Some(a.sigma_pb);
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(current[current.len() - 2..], [0; 2]);
        let mut raw = SCAN_RECORDLESS_VERSION.to_le_bytes().to_vec();
        raw.extend_from_slice(&current[4..current.len() - 2]);

        let dir = scratch_dir("v30");
        let path = dir.join("v30.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.format_version, SCAN_RECORDLESS_VERSION);
        assert_eq!(b.stored_maxima, a.stored_maxima);
        assert_eq!(b.maxima_scan, None);
        assert_eq!(b.process_lines, None);
        let mut restamped = b.clone();
        restamped.format_version = FORMAT_VERSION;
        assert_eq!(bincode::serialize(&restamped).unwrap(), current);

        a.maxima_scan = Some(MaximaScanRecord {
            origin: ScanOrigin::Command {
                scanned_sha256: "ab12".to_string(),
            },
            writer_version: "0.6.0".to_string(),
            expected_acceptance: 0.1 + 0.2,
        });
        a.process_lines = Some(vec![
            ProcessLineTotal {
                lines: vec![0],
                sigma: 0.0,
                sigma_err: 0.0,
                zeroed_by: Some(LineZero::Cuts {
                    cut: Some("ptj2min".to_string()),
                    why: "too few jets".to_string(),
                }),
            },
            ProcessLineTotal {
                lines: vec![1, 2],
                sigma: 934.42,
                sigma_err: 0.87,
                zeroed_by: None,
            },
        ]);
        a.write_to_path(&path, true).unwrap();
        let back = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(back.maxima_scan, a.maxima_scan);
        assert_eq!(back.process_lines, a.process_lines);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The scan budgets' encodings: the two older ones keep the tags every
    /// written file holds, and the scaled share round-trips under the next.
    #[test]
    fn the_stored_budgets_keep_their_tags() {
        for (budget, tag) in [
            (StoredScanBudget::PerChannel(5), 0u32),
            (StoredScanBudget::IntegrationShare, 1),
            (StoredScanBudget::ScaledShare(7), 2),
        ] {
            let bytes = bincode::serialize(&budget).unwrap();
            assert_eq!(bytes[..4], tag.to_le_bytes(), "{budget:?}");
            let back: StoredScanBudget = bincode::deserialize(&bytes).unwrap();
            assert_eq!(back, budget);
        }
    }

    /// Stored maxima survive the round trip bit for bit, recipe included.
    #[test]
    fn stored_maxima_round_trip() {
        let mut a = sample_artifact();
        a.stored_maxima = Some(StoredMaxima {
            budget: StoredScanBudget::PerChannel(20_000),
            excess_share: 0.01,
            seed: 0xDEAD_BEEF,
            channels: vec![StoredChannelMaximum {
                w_max: 1.25e-3,
                w_peak: 7.5e-3,
                nonzero: 19_873,
                tail_index: Some(2.1),
            }],
        });
        let dir = scratch_dir("maxima");
        let path = dir.join("maxima.bin.zst");
        a.write_to_path(&path, true).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.stored_maxima, a.stored_maxima);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The configuration shares and every channel's members survive the round
    /// trip.
    #[test]
    fn configuration_shares_and_channel_members_round_trip() {
        let a = sample_artifact();
        let dir = scratch_dir("shares");
        let path = dir.join("shares.bin.zst");
        a.write_to_path(&path, true).unwrap();
        let b = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(b.configurations, a.configurations);
        assert_eq!(b.channels[0].members, a.channels[0].members);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn round_trips_through_bincode_zstd() {
        let artifact = sample_artifact();
        let dir =
            std::env::temp_dir().join(format!("vibegraph-artifact-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.bin.zst");
        let _ = std::fs::remove_file(&path);

        artifact.write_to_path(&path, false).expect("write");
        let reloaded = IntegrateArtifact::read_from_path(&path).expect("read");

        assert_eq!(reloaded.format_version, artifact.format_version);
        assert_eq!(reloaded.process, artifact.process);
        assert_eq!(reloaded.proc_card, artifact.proc_card);
        assert_eq!(reloaded.generate, artifact.generate);
        assert_eq!(reloaded.model, artifact.model);
        assert_eq!(reloaded.inputs, artifact.inputs);
        assert_eq!(
            reloaded.mu_f.map(f64::to_bits),
            artifact.mu_f.map(f64::to_bits)
        );
        assert_eq!(reloaded.sqrt_s_had.to_bits(), artifact.sqrt_s_had.to_bits());
        assert_eq!(reloaded.neval, artifact.neval);
        assert_eq!(reloaded.niter, artifact.niter);
        assert_eq!(reloaded.seed, artifact.seed);
        assert_eq!(reloaded.channels.len(), artifact.channels.len());
        for (rc, ac) in reloaded.channels.iter().zip(&artifact.channels) {
            assert_eq!(rc.alpha.to_bits(), ac.alpha.to_bits());
            assert_eq!(rc.neval, ac.neval);
            assert_eq!(rc.sigma_pb.to_bits(), ac.sigma_pb.to_bits());
            assert_eq!(rc.grid.ndim(), ac.grid.ndim());
            assert_eq!(rc.grid.nbins(), ac.grid.nbins());
            for (a, b) in rc.grid.xi().iter().zip(ac.grid.xi().iter()) {
                for (x, y) in a.iter().zip(b.iter()) {
                    assert_eq!(x.to_bits(), y.to_bits());
                }
            }
        }
        let card = |a: &IntegrateArtifact| -> Vec<(String, crate::runcard::ParamValue)> {
            a.run_card
                .iter()
                .map(|(n, v)| (n.to_string(), v.clone()))
                .collect()
        };
        assert_eq!(card(&reloaded), card(&artifact));
        assert!(reloaded.run_card.get("nevents").is_none());
        assert_eq!(reloaded.sigma_pb.to_bits(), artifact.sigma_pb.to_bits());
        assert_eq!(reloaded.chi2_per_dof, artifact.chi2_per_dof);
        assert_eq!(reloaded.alpha_floor, artifact.alpha_floor);

        std::fs::remove_file(&path).ok();
        std::fs::remove_dir(&dir).ok();
    }

    #[test]
    fn refuses_to_overwrite_without_force() {
        let artifact = sample_artifact();
        let dir = std::env::temp_dir().join(format!(
            "vibegraph-artifact-test-force-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("existing.bin.zst");
        let _ = std::fs::remove_file(&path);

        artifact.write_to_path(&path, false).expect("first write");
        let err = artifact
            .write_to_path(&path, false)
            .expect_err("second write without --force must fail");
        assert!(matches!(err, ArtifactError::AlreadyExists { .. }));

        // --force overwrites cleanly.
        artifact
            .write_to_path(&path, true)
            .expect("forced overwrite");

        std::fs::remove_file(&path).ok();
        std::fs::remove_dir(&dir).ok();
    }

    /// A write that cannot complete leaves the file that was there as it was: one
    /// whose temporary name another writer holds, whose partial file it does not
    /// touch either, and one that fails at the rename, which takes its own
    /// partial file away. A completed write leaves no partial file.
    #[test]
    fn a_failed_write_leaves_the_old_file() {
        let dir = scratch_dir("atomic");
        let a = sample_artifact();
        let path = dir.join("grid.bin.zst");
        std::fs::write(&path, b"the old grid").unwrap();
        let partial = partial_path(&path);
        std::fs::write(&partial, b"another writer's").unwrap();
        let err = a.write_to_path(&path, true).expect_err("the name is taken");
        assert!(
            err.to_string().contains(&partial.display().to_string()),
            "{err}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"the old grid");
        assert_eq!(std::fs::read(&partial).unwrap(), b"another writer's");
        std::fs::remove_file(&partial).unwrap();

        a.write_to_path(&path, true).unwrap();
        assert!(IntegrateArtifact::read_from_path(&path).is_ok());

        // A directory in the way of the rename.
        let blocked = dir.join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        a.write_to_path(&blocked, true)
            .expect_err("a file cannot replace a directory");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["blocked", "grid.bin.zst"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The grid survives the bincode+zstd round trip bit-for-bit, so a frozen
    /// sampling pass on the reloaded grid reproduces the in-memory grid's
    /// estimate exactly under the same seed — the property a later
    /// distributed sampling phase relies on.
    #[test]
    fn reloaded_grid_sample_frozen_reproduces() {
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        // Adapt a grid on a smooth synthetic integrand (no PDF dependency).
        let integrand = |u: &[f64]| 3.0 * u[0] * u[0] + 2.0 * u[1];
        let mut grid = VegasGrid::new(2, 48, 1.5);
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        grid.adapt(integrand, 5000, 6, &mut rng);

        let mut artifact = sample_artifact();
        artifact.channels = vec![one_channel(grid.clone())];

        let dir = std::env::temp_dir().join(format!(
            "vibegraph-artifact-test-frozen-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("frozen.bin.zst");
        let _ = std::fs::remove_file(&path);
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();

        // Same seed, in-memory vs reloaded grid → bit-identical estimate.
        let sample = |g: &VegasGrid| {
            let mut r = ChaCha8Rng::seed_from_u64(99);
            g.sample_frozen(integrand, 4000, &mut r)
        };
        let before = sample(&grid);
        let after = sample(reloaded.sole_grid().expect("single-channel run"));
        assert_eq!(before.integral.to_bits(), after.integral.to_bits());
        assert_eq!(before.std_dev.to_bits(), after.std_dev.to_bits());

        std::fs::remove_file(&path).ok();
        std::fs::remove_dir(&dir).ok();
    }

    /// Every channel's grid survives the round trip in channel order, and a
    /// multichannel artifact reports no sole grid — so a reader cannot silently
    /// take one channel's grid for the whole map.
    #[test]
    fn multichannel_artifact_round_trips_every_grid() {
        let mut artifact = sample_artifact();
        artifact.channels = (0..4)
            .map(|j| ChannelGrid {
                key: ChannelKey::GroupChannel {
                    group: j / 2,
                    channel: j % 2,
                },
                alpha: 0.1 * (j + 1) as f64,
                neval: 1000 * (j + 1),
                grid: VegasGrid::new(2 + j, 16, 0.5),
                sigma_pb: 1.5 * (j + 1) as f64,
                sigma_err_pb: 0.01 * (j + 1) as f64,
                chi2_per_dof: Some(0.9),
                sampler: Some(ChannelSampler {
                    topology: SamplerTopology::Spine,
                    resonances: vec![SamplerPole {
                        mass: 91.1876,
                        width: 2.4952,
                    }],
                    t_channels: vec![SamplerPole {
                        mass: 0.0,
                        width: 0.0,
                    }],
                    spine_poles_gev2: vec![100.0, 25.0],
                }),
                members: (0..=j)
                    .map(|k| ChannelMember {
                        set: SetRef {
                            set: j / 2,
                            final_order: vec![1, 0],
                        },
                        diagrams: vec![k, k + 1],
                        share: (k % 2 == 0).then_some(k),
                    })
                    .collect(),
            })
            .collect();
        assert!(artifact.sole_grid().is_none());

        let dir = std::env::temp_dir().join(format!(
            "vibegraph-artifact-test-multi-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.bin.zst");
        let _ = std::fs::remove_file(&path);
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();

        assert_eq!(reloaded.channels.len(), 4);
        for (j, (rc, ac)) in reloaded.channels.iter().zip(&artifact.channels).enumerate() {
            assert_eq!(rc.alpha.to_bits(), ac.alpha.to_bits(), "channel {j}");
            assert_eq!(rc.neval, ac.neval, "channel {j}");
            assert_eq!(rc.grid.ndim(), ac.grid.ndim(), "channel {j}");
            assert_eq!(rc.sigma_pb.to_bits(), ac.sigma_pb.to_bits(), "channel {j}");
            assert_eq!(rc.sampler, ac.sampler, "channel {j}");
            assert_eq!(rc.members, ac.members, "channel {j}");
        }

        std::fs::remove_file(&path).ok();
        std::fs::remove_dir(&dir).ok();
    }

    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vibegraph-artifact-test-{tag}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_refuses_every_version_but_the_current_one() {
        let dir = scratch_dir("unwritable");
        // The writerless version is readable but not writable: its layout lacks
        // the trailing writer field.
        for version in [
            OLDEST_READABLE_VERSION - 1,
            WRITERLESS_VERSION,
            FORMAT_VERSION + 1,
        ] {
            let mut artifact = sample_artifact();
            artifact.format_version = version;
            let path = dir.join(format!("v{version}.bin.zst"));
            let err = artifact
                .write_to_path(&path, true)
                .expect_err("only the current version is written");
            assert!(
                matches!(
                    err,
                    ArtifactError::UnwritableVersion { found, oldest, expected }
                        if found == version
                            && oldest == OLDEST_READABLE_VERSION
                            && expected == FORMAT_VERSION
                ),
                "{err}"
            );
            assert!(!path.exists(), "version {version} left a file");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An artifact written under a schema version with no reader is refused by
    /// version, not decoded into whatever the current field order accepts. The
    /// payload here is version 2's shape — no `model`, so every field after
    /// `process` sits one slot early — which is exactly the shape a silent misread
    /// would consume: a positional decode would take the PDF set's bytes for a
    /// model name and carry on.
    #[test]
    fn read_refuses_a_format_version_with_no_reader() {
        #[derive(Serialize)]
        struct V3ChannelGrid {
            alpha: f64,
            neval: usize,
            grid: VegasGrid,
            sigma_pb: f64,
            sigma_err_pb: f64,
            chi2_per_dof: f64,
        }
        #[derive(Serialize)]
        struct V2Artifact {
            format_version: u32,
            process: String,
            pdf_set: String,
            pdf_member: u32,
            mu_f: f64,
            sqrt_s_had: f64,
            neval: usize,
            niter: usize,
            seed: u64,
            run_card: RunCard,
            channels: Vec<V3ChannelGrid>,
            sigma_pb: f64,
            sigma_err_pb: f64,
            chi2_per_dof: f64,
        }

        let legacy = V2Artifact {
            format_version: OLDEST_READABLE_VERSION - 1,
            process: "p p > e+ e-".to_string(),
            pdf_set: "NNPDF23_lo_as_0130_qed".to_string(),
            pdf_member: 0,
            mu_f: 91.1880,
            sqrt_s_had: 13000.0,
            neval: 1000,
            niter: 2,
            seed: 42,
            run_card: RunCard::default(),
            channels: vec![V3ChannelGrid {
                alpha: 1.0,
                neval: 1000,
                grid: VegasGrid::new(3, 64, 1.5),
                sigma_pb: 934.42,
                sigma_err_pb: 0.87,
                chi2_per_dof: 1.02,
            }],
            sigma_pb: 934.42,
            sigma_err_pb: 0.87,
            chi2_per_dof: 1.02,
        };

        let dir = scratch_dir("version");
        let path = dir.join("legacy.bin.zst");
        let raw = bincode::serialize(&legacy).unwrap();
        let compressed = zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap();
        std::fs::write(&path, compressed).unwrap();

        let err = IntegrateArtifact::read_from_path(&path)
            .expect_err("a format version with no reader must not decode");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion { found, oldest, expected }
                    if found == OLDEST_READABLE_VERSION - 1
                        && oldest == OLDEST_READABLE_VERSION
                        && expected == FORMAT_VERSION
            ),
            "expected a version refusal, got {err}"
        );

        std::fs::remove_file(&path).ok();
        std::fs::remove_dir(&dir).ok();
    }

    /// The file with its version stamped down to `version`, its body otherwise
    /// this build's own, so a reader that decoded by shape would accept it.
    fn stamped(artifact: &IntegrateArtifact, dir: &Path, version: u32) -> PathBuf {
        let path = dir.join(format!("v{version}.bin.zst"));
        artifact.write_to_path(&path, true).unwrap();
        let mut raw = zstd::decode_all(std::fs::read(&path).unwrap().as_slice()).unwrap();
        raw[..4].copy_from_slice(&version.to_le_bytes());
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        path
    }

    /// A version-14 file is refused by its version, with the message that says
    /// to re-integrate, however well its bytes would decode. Version 23 does
    /// not record which enumeration produced its diagram sets; version 22 banks no
    /// configuration share or channel membership; version 21 embeds
    /// no model, diagrams or amplitude probe to replay from; version 20 holds
    /// grids of a whole-state decay chain trained on a `τ` draw reaching
    /// `τ = 1`, which this build bounds by the chain's window; version 16 holds
    /// grids trained through maps this build no longer builds for the same
    /// keys; version 15 does not record the pair order its grids were trained
    /// under; version 14 records the systematics fields' values but not whether
    /// the card wrote `systematics_arguments`, which decides MadGraph's request;
    /// version 13 records no checksum of its PDF files. A version newer than
    /// this build's is refused the same way.
    #[test]
    fn a_version_14_artifact_is_refused() {
        let dir = scratch_dir("v14");
        for version in [
            13,
            14,
            15,
            16,
            17,
            18,
            19,
            20,
            21,
            22,
            23,
            FORMAT_VERSION + 1,
        ] {
            let path = stamped(&sample_artifact(), &dir, version);
            let err = IntegrateArtifact::read_from_path(&path).expect_err("another version");
            assert!(
                matches!(
                    err,
                    ArtifactError::UnsupportedVersion {
                        found,
                        oldest: 24,
                        expected: FORMAT_VERSION
                    } if found == version
                ),
                "{err}"
            );
        }
        let path = stamped(&sample_artifact(), &dir, 14);
        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-14 file");
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-16 file is refused by its version, with the re-integrate
    /// remedy. The payload is version 21's shape with the field version 16
    /// lacked, the trailing `channel_map_digest`, taken out. Its grids were
    /// adapted to channel maps that version 17 builds differently for the same
    /// `(group, diagram)` keys.
    #[test]
    fn a_version_16_artifact_is_refused() {
        let dir = scratch_dir("v16");
        let artifact = sample_artifact();
        let mut raw = v21_bytes(&artifact, 16);
        let digest_field = 8 + artifact.channel_map_digest.len();
        let tail = raw.split_off(raw.len() - digest_field);
        assert_eq!(
            tail[8..],
            *artifact.channel_map_digest.as_bytes(),
            "the digest is the last field"
        );
        let path = dir.join("v16.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();

        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-16 file");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion {
                    found: 16,
                    oldest: 24,
                    expected: FORMAT_VERSION
                }
            ),
            "{err}"
        );
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-17 file is refused by its version, with the re-integrate
    /// remedy. The payload is version 21's shape with the field version 17
    /// lacked, the decay tables' (empty) length in the run inputs, taken out, so
    /// every later field sits eight bytes early.
    #[test]
    fn a_version_17_artifact_is_refused() {
        let dir = scratch_dir("v17");
        let artifact = sample_artifact();
        assert!(artifact.inputs.decays.is_empty());
        let mut raw = v21_bytes(&artifact, 17);
        let inputs = bincode::serialize(&artifact.inputs).unwrap();
        let at = raw
            .windows(inputs.len())
            .position(|w| w == inputs.as_slice())
            .expect("the run inputs are encoded in place");
        let decays_len = at + inputs.len() - 8;
        assert_eq!(raw[decays_len..decays_len + 8], [0u8; 8]);
        raw.drain(decays_len..decays_len + 8);
        let path = dir.join("v17.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();

        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-17 file");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion {
                    found: 17,
                    oldest: 24,
                    expected: FORMAT_VERSION
                }
            ),
            "{err}"
        );
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-18 file is refused by its version, with the re-integrate
    /// remedy. The payload is version 18's real shape, field for field: this
    /// build's values with `mu_f` and both χ²/dof fields as the bare `f64`s it
    /// wrote, `0` standing for "no constant scale" and "undefined". Its bytes
    /// differ from a version-19 file's only by the missing `Option` tags.
    #[test]
    fn a_version_18_artifact_is_refused() {
        #[derive(Serialize)]
        struct V18ChannelGrid {
            key: ChannelKey,
            alpha: f64,
            neval: usize,
            grid: VegasGrid,
            sigma_pb: f64,
            sigma_err_pb: f64,
            chi2_per_dof: f64,
            sampler: Option<ChannelSampler>,
        }
        #[derive(Serialize)]
        struct V18Artifact {
            format_version: u32,
            process: String,
            proc_card: String,
            model: ModelIdentity,
            inputs: RunInputs,
            mu_f: f64,
            sqrt_s_had: f64,
            neval: usize,
            niter: usize,
            seed: u64,
            run_card: RunCard,
            generate: GenerateSettings,
            channels: Vec<V18ChannelGrid>,
            sigma_pb: f64,
            sigma_err_pb: f64,
            chi2_per_dof: f64,
            maps: MapChoices,
            grid_rule: Option<GridRule>,
            alpha_floor: Option<f64>,
            channel_map_digest: String,
        }

        let a = sample_artifact();
        let legacy = V18Artifact {
            format_version: 18,
            process: a.process.clone(),
            proc_card: a.proc_card.clone(),
            model: a.model.clone(),
            inputs: a.inputs.clone(),
            mu_f: 0.0,
            sqrt_s_had: a.sqrt_s_had,
            neval: a.neval,
            niter: a.niter,
            seed: a.seed,
            run_card: a.run_card.clone(),
            generate: a.generate.clone(),
            channels: a
                .channels
                .iter()
                .map(|c| V18ChannelGrid {
                    key: c.key,
                    alpha: c.alpha,
                    neval: c.neval,
                    grid: c.grid.clone(),
                    sigma_pb: c.sigma_pb,
                    sigma_err_pb: c.sigma_err_pb,
                    chi2_per_dof: 0.0,
                    sampler: c.sampler.clone(),
                })
                .collect(),
            sigma_pb: a.sigma_pb,
            sigma_err_pb: a.sigma_err_pb,
            chi2_per_dof: 0.0,
            maps: a.maps,
            grid_rule: a.grid_rule,
            alpha_floor: a.alpha_floor,
            channel_map_digest: a.channel_map_digest.clone(),
        };
        let raw = bincode::serialize(&legacy).unwrap();
        let mut current = a.clone();
        current.mu_f = Some(0.0);
        current.chi2_per_dof = Some(0.0);
        for c in &mut current.channels {
            c.chi2_per_dof = Some(0.0);
            c.members.clear();
        }
        current.multiplicities.clear();
        let tags = 2 + current.channels.len();
        assert_eq!(
            v21_bytes(&current, current.format_version).len(),
            raw.len() + tags + EMPTY_VEC * (1 + current.channels.len()),
            "the legacy shape differs from this one by exactly its Option tags, the \
             multiplicities list and the channels' member lists"
        );

        let dir = scratch_dir("v18");
        let path = dir.join("v18.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-18 file");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion {
                    found: 18,
                    oldest: 24,
                    expected: FORMAT_VERSION
                }
            ),
            "{err}"
        );
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The bytes bincode spends on an empty `Vec`: its `u64` length.
    const EMPTY_VEC: usize = 8;

    /// A version-19 file is refused by its version, with the re-integrate
    /// remedy. The payload is version 19's real shape, field for field: this
    /// build's values without [`IntegrateArtifact::multiplicities`]. Its bytes
    /// differ from a version-20 file with no multiplicities only by that empty
    /// list's length.
    #[test]
    fn a_version_19_artifact_is_refused() {
        #[derive(Serialize)]
        struct V19Artifact {
            format_version: u32,
            process: String,
            proc_card: String,
            model: ModelIdentity,
            inputs: RunInputs,
            mu_f: Option<f64>,
            sqrt_s_had: f64,
            neval: usize,
            niter: usize,
            seed: u64,
            run_card: RunCard,
            generate: GenerateSettings,
            channels: Vec<ChannelGrid>,
            sigma_pb: f64,
            sigma_err_pb: f64,
            chi2_per_dof: Option<f64>,
            maps: MapChoices,
            grid_rule: Option<GridRule>,
            alpha_floor: Option<f64>,
            channel_map_digest: String,
        }

        let a = sample_artifact();
        let legacy = V19Artifact {
            format_version: 19,
            process: a.process.clone(),
            proc_card: a.proc_card.clone(),
            model: a.model.clone(),
            inputs: a.inputs.clone(),
            mu_f: a.mu_f,
            sqrt_s_had: a.sqrt_s_had,
            neval: a.neval,
            niter: a.niter,
            seed: a.seed,
            run_card: a.run_card.clone(),
            generate: a.generate.clone(),
            channels: a.channels.clone(),
            sigma_pb: a.sigma_pb,
            sigma_err_pb: a.sigma_err_pb,
            chi2_per_dof: a.chi2_per_dof,
            maps: a.maps,
            grid_rule: a.grid_rule,
            alpha_floor: a.alpha_floor,
            channel_map_digest: a.channel_map_digest.clone(),
        };
        let raw = bincode::serialize(&legacy).unwrap();
        let mut current = a.clone();
        current.format_version = 19;
        current.multiplicities.clear();
        assert_eq!(
            v21_bytes(&current, current.format_version).len(),
            raw.len() + EMPTY_VEC,
            "the legacy shape differs from this one by exactly the multiplicities list"
        );

        let dir = scratch_dir("v19");
        let path = dir.join("v19.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-19 file");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion {
                    found: 19,
                    oldest: 24,
                    expected: FORMAT_VERSION
                }
            ),
            "{err}"
        );
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-21 file is refused by its version, with the re-integrate
    /// remedy. The payload is version 21's real shape: this build's values
    /// without the embedded model, the param card, the diagram sets, their
    /// digest and the amplitude probe, which a positional decode would read out
    /// of the end of the buffer.
    #[test]
    fn a_version_21_artifact_is_refused() {
        let a = sample_artifact();
        let raw = v21_bytes(&a, 21);
        let current = bincode::serialize(&a).unwrap();
        assert_eq!(
            current[12..raw.len() + 8],
            raw[4..],
            "version 21's fields after the format version are a prefix of this build's after \
             the model-reader version"
        );
        assert!(current.len() > raw.len());

        let dir = scratch_dir("v21");
        let path = dir.join("v21.bin.zst");
        std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let err = IntegrateArtifact::read_from_path(&path).expect_err("a version-21 file");
        assert!(
            matches!(
                err,
                ArtifactError::UnsupportedVersion {
                    found: 21,
                    oldest: 24,
                    expected: FORMAT_VERSION
                }
            ),
            "{err}"
        );
        assert!(err
            .to_string()
            .contains("regenerate it with `vibegraph integrate`"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An artifact carrying diagram sets, a param card and a probe round-trips
    /// them, and its embedded model rebuilds to the recorded identity.
    #[test]
    fn the_embedded_model_sets_and_probe_round_trip() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        let dir = scratch_dir("embedded");
        let mut artifact = sample_artifact();
        let model = LoadedModel::interned_sm(SMRestrict::Default);
        let card =
            parse_proc_card("generate e+ e- > mu+ mu-\n", &ParsingOptions::default()).unwrap();
        artifact.sets = generate_from_proc_card(&card, &model.model).unwrap();
        artifact.diagram_set_digest = diagram_set_digest(&artifact.sets);
        artifact.amplitude_probe = vec![SetProbe {
            points: vec![crate::amplitude_probe::ProbePoint {
                momenta: vec![[1.0, 0.0, 0.0, 1.0]; 4],
                m2: 0.1 + f64::EPSILON,
            }],
        }];
        let path = dir.join("embedded.bin.zst");
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(reloaded.param_card, artifact.param_card);
        assert_eq!(reloaded.diagram_set_digest, artifact.diagram_set_digest);
        assert_eq!(
            format!("{:?}", reloaded.sets),
            format!("{:?}", artifact.sets)
        );
        assert_eq!(reloaded.amplitude_probe, artifact.amplitude_probe);
        assert_eq!(reloaded.embedded.naming, artifact.embedded.naming);
        let rebuilt = reloaded.loaded_model().unwrap();
        assert_eq!(rebuilt.identity, model.identity);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An artifact whose embedded model was altered (one external parameter's
    /// default, by a relative 1e-12) is refused on read: it no longer digests to
    /// the identity recorded beside it. So are altered diagram sets.
    ///
    /// Cannot detect an alteration made consistently to the model and its
    /// recorded digest; that is a different model, correctly identified.
    #[test]
    fn an_altered_embedded_model_or_sets_are_refused() {
        use crate::ufo::parameters::ParamNature;
        let dir = scratch_dir("altered");
        let encode = |a: &IntegrateArtifact, name: &str| {
            let path = dir.join(name);
            let raw = bincode::serialize(a).unwrap();
            std::fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
            path
        };
        let mut artifact = sample_artifact();
        IntegrateArtifact::read_from_path(&encode(&artifact, "clean.bin.zst")).unwrap();
        let ParamNature::External { default_value, .. } = &mut artifact
            .embedded
            .parsed
            .params
            .externals
            .iter_mut()
            .find(|p| p.name == "MZ")
            .expect("the SM has MZ")
            .nature
        else {
            panic!("MZ is external");
        };
        *default_value *= 1.0 + 1e-12;
        let err = IntegrateArtifact::read_from_path(&encode(&artifact, "model.bin.zst"))
            .expect_err("an altered model must be refused");
        assert!(
            matches!(err, ArtifactError::ModelDigestMismatch { .. }),
            "{err}"
        );
        assert!(err.to_string().contains("sm-default"), "{err}");

        let mut artifact = sample_artifact();
        artifact.diagram_set_digest = "0".repeat(64);
        let err = IntegrateArtifact::read_from_path(&encode(&artifact, "sets.bin.zst"))
            .expect_err("altered sets must be refused");
        assert!(
            matches!(err, ArtifactError::DiagramDigestMismatch { .. }),
            "{err}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The per-multiplicity totals survive the file, entry for entry.
    #[test]
    fn the_multiplicity_totals_round_trip() {
        let dir = scratch_dir("multiplicities");
        let mut artifact = sample_artifact();
        artifact.multiplicities.push(MultiplicityTotal {
            final_state: 3,
            process_ids: vec![2, 3],
            final_masses: vec![0.0, 0.0, 172.5],
            channels: 4,
            sigma_pb: 1.25e-3,
            sigma_err_pb: 2.5e-5,
            chi2_per_dof: None,
        });
        let path = dir.join("multiplicities.bin.zst");
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(reloaded.multiplicities, artifact.multiplicities);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An undefined χ²/dof and an absent constant scale round-trip as `None`,
    /// not as a zero a reader would take for a value.
    #[test]
    fn an_undefined_chi2_and_an_absent_scale_round_trip_as_none() {
        let dir = scratch_dir("none");
        let mut artifact = sample_artifact();
        artifact.mu_f = None;
        artifact.chi2_per_dof = None;
        artifact.channels[0].chi2_per_dof = None;
        let path = dir.join("none.bin.zst");
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(reloaded.mu_f, None);
        assert_eq!(reloaded.chi2_per_dof, None);
        assert_eq!(reloaded.channels[0].chi2_per_dof, None);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Decay tables round-trip in card order, each channel's branching ratio
    /// bit for bit.
    #[test]
    fn decay_tables_round_trip() {
        let dir = scratch_dir("decays");
        let mut artifact = sample_artifact();
        artifact.inputs.decays = vec![
            DecayTable {
                pdg: 6,
                channels: vec![DecayChannel {
                    branching_ratio: 1.0 - f64::EPSILON,
                    daughters: vec![5, 24],
                }],
            },
            DecayTable {
                pdg: 25,
                channels: vec![
                    DecayChannel {
                        branching_ratio: 0.577,
                        daughters: vec![-5, 5],
                    },
                    DecayChannel {
                        branching_ratio: 0.215,
                        daughters: vec![12, -24, 11],
                    },
                ],
            },
        ];
        let path = dir.join("decays.bin.zst");
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(reloaded.inputs, artifact.inputs);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The digest reads every key, in order, with each key's boundary: moving a
    /// character across a boundary changes it.
    #[test]
    fn the_channel_map_digest_reads_order_and_boundaries() {
        let d = |keys: &[&str]| channel_map_digest(keys);
        assert_eq!(d(&["a", "b"]), d(&["a", "b"]));
        assert_ne!(d(&["a", "b"]), d(&["b", "a"]));
        assert_ne!(d(&["ab", "c"]), d(&["a", "bc"]));
        assert_ne!(d(&["a"]), d(&["a", ""]));
        assert_eq!(
            d(&["a", "b"]),
            crate::ufo::identity::digest_bytes(b"a\nb\n")
        );
    }

    /// The fixed-energy record round-trips too, as `PdfInput::None`.
    #[test]
    fn an_artifact_that_read_no_density_records_none() {
        let dir = scratch_dir("nopdf");
        let mut artifact = sample_artifact();
        artifact.inputs = RunInputs::with_pdf(PdfInput::None);
        let path = dir.join("nopdf.bin.zst");
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(reloaded.inputs, artifact.inputs);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Moved parameters round-trip in order and bit for bit.
    #[test]
    fn moved_parameters_round_trip() {
        let dir = scratch_dir("params");
        let mut artifact = sample_artifact();
        artifact.inputs.params = vec![
            MovedParam {
                name: "MZ".to_string(),
                block: "MASS".to_string(),
                code: vec![23],
                value: 91.0 + f64::EPSILON * 64.0,
            },
            MovedParam {
                name: "ymt".to_string(),
                block: "YUKAWA".to_string(),
                code: vec![6],
                value: 250.0,
            },
        ];
        let path = dir.join("params.bin.zst");
        artifact.write_to_path(&path, true).unwrap();
        let reloaded = IntegrateArtifact::read_from_path(&path).unwrap();
        assert_eq!(reloaded.inputs, artifact.inputs);
        assert_eq!(
            reloaded.inputs.params[0].value.to_bits(),
            artifact.inputs.params[0].value.to_bits()
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

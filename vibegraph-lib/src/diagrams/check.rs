//! The one check between a parsed proc card and everything downstream of it.
//!
//! [`super::parse`] reads every construct MadGraph's process language has;
//! [`check_supported`] decides, in one pass over the whole card, which of them
//! this generator can honour, and reports *every* one it cannot rather than the
//! first. What it hands on is a [`SupportedCard`], a narrower type with no field
//! for a refused feature: code downstream cannot read a loop specification or a
//! propagator projection, because the type it is given has nowhere to hold one.
//! Supporting a feature means giving it a field here, and removing its
//! [`Unsupported`] variant, in the same change as the code that honours it.
//!
//! # MadGraph features this generator refuses
//!
//! [`Unsupported`] is the list of MadGraph leading-order process features this
//! generator does not implement yet, each with the work that would lift it.
//!
//! | Variant | MadGraph feature | Lifted by |
//! |---|---|---|
//! | [`ChainOrders`](Unsupported::ChainOrders) | `A > B C QED>0, B > D E @1 QED=2` | a meaning for an overall order a part also constrains other than from above |
//! | [`DecayedPolarization`](Unsupported::DecayedPolarization) | `p p > w+{0} w-, w+ > e+ ve` | a helicity-projected propagator at the resonance |
//! | [`DecayOnShellVeto`](Unsupported::DecayOnShellVeto) | `e+ e- > z h, h > e+ e- mu+ mu- $ z` | marking a decay's own propagators, per decay |
//! | [`PropagatorPolarization`](Unsupported::PropagatorPolarization) | `{A}`, `{G}`, `{H}`, `{Q}`, `{W}`, `{S}` | helicity-projected propagators |
//! | [`NegativeSquaredOrder`](Unsupported::NegativeSquaredOrder) | `QCD^2==-1`, `QCD^2>-1` | the resolved target recorded in the artifacts |
//! | [`LoopSpec`](Unsupported::LoopSpec) | `[QED]`, `[QCD QED]` | electroweak one-loop amplitudes and subtraction |
//! | | `[real=QCD]`, `[virt=QCD]`, `[LOonly=QCD]`, `[sqrvirt=QCD]`, `[tree=QCD]`, `[only=QCD]` | a run that integrates part of a correction |
//! | | `t > w+ b [QCD]` | a next-to-leading-order width |
//! | [`NloSelection`](Unsupported::NloSelection) | `e+ e- > z > j j [QCD]`, `$ z`, `$$ z` | the same selection applied to the loop and real-emission diagrams |
//! | [`MixedPerturbativeOrders`](Unsupported::MixedPerturbativeOrders) | a `[QCD]` line beside one without | a run that adds the two |
//! | [`InducedSelection`](Unsupported::InducedSelection) | `g g > z > a a [noborn=QCD]`, `$ z`, `g{+} g > a a [noborn=QCD]`, `QCD==2`, `QCD^2<=4` | the same selection applied to loop diagrams |
//! | [`MixedLoopInduced`](Unsupported::MixedLoopInduced) | a `[noborn=QCD]` line beside one of another kind | a run that adds the two |
//! | [`PhotonTag`](Unsupported::PhotonTag) | `!a!` | NLO |
//! | [`ProcessOption`](Unsupported::ProcessOption) | `--diagram_filter`, `--optimize`, `--standalone` | not planned |
//! | [`SetOption`](Unsupported::SetOption) | a physics-bearing `set` off its default | per option |
//! | [`LaunchDialogue`](Unsupported::LaunchDialogue) | run-card edits after `launch` | not planned: the run card is its own file |
//! | [`ModelOption`](Unsupported::ModelOption) | `import model X --noprefix`, `add model` | not planned |
//! | [`Command`](Unsupported::Command) | any other command that could change the card | not planned |
//!
//! Three variants are not missing features but MadGraph errors this check is the natural
//! place to report: [`MixedInitialStates`](Unsupported::MixedInitialStates),
//! [`InitialState`](Unsupported::InitialState) and
//! [`ChainSquaredOrder`](Unsupported::ChainSquaredOrder).
//!
//! `[QCD]`, and `[all=QCD]`, its long spelling, are supported: they give the process
//! [`PerturbativeOrder::NloQcd`]. So is `[noborn=QCD]`, the loop-induced process, with
//! `/ X` applied to the lines of its loops too: [`PerturbativeOrder::LoopInduced`]. On a
//! `[QCD]` line `/ X` passes this check as well, and the only `X` that
//! [`quark_loops`](crate::nlo::virtuals::quark_loops::quark_loops) then accepts are the
//! massive quarks, which it takes out of the closed loops.
//!
//! Squared-order constraints (`NP^2==1`, `QCD^2<=4`, `aEW=2`, `aS=2`) are supported:
//! the amplitude is split by coupling order and only the interference terms the
//! constraint selects enter |M|² ([`SquaredOrder`]).
//!
//! What the check cannot decide without a model — names that resolve to no
//! particle, order names the model does not define, and the same subprocess
//! reached from two process lines — is refused where the model is, during
//! enumeration.

use std::fmt::Display;

use thiserror::Error;

use super::alias::AliasTable;
use super::parse::{
    Command, CouplingConstraint, CouplingOp, LegParticle, LegState, LoopSpec, ModelImport,
    ProcCardAst, ProcessDefinition, ProcessLine,
};

// ── The narrow type ───────────────────────────────────────────────────────────

/// A proc card every feature of which this generator honours.
#[derive(Debug, Clone)]
pub struct SupportedCard {
    /// The last `import model`, if any.
    pub model: Option<ModelImport>,
    /// The card's processes after `generate` resets, in card order.
    pub processes: Vec<SupportedProcess>,
}

impl SupportedCard {
    /// Whether the card's processes are `1 → n` decays, which the check
    /// guarantees all of them are when the first is.
    pub fn is_decay(&self) -> bool {
        self.processes.first().is_some_and(|p| p.initial.len() == 1)
    }

    /// The order every process of the card is computed to, which the check
    /// guarantees is one order.
    pub fn perturbative_order(&self) -> PerturbativeOrder {
        self.processes
            .first()
            .map_or(PerturbativeOrder::Lo, |p| p.perturbative_order)
    }

    /// The canonical string of the card's processes, as artifacts record it: the
    /// line itself on a one-line card, every line with its process number
    /// otherwise, joined by `; `. `None` for a card with no process.
    pub fn process_string(&self) -> Option<String> {
        match self.processes.as_slice() {
            [] => None,
            [spec] => Some(format!("{spec}")),
            // Every line, with its process number: the lines are what an
            // integration's cross section sums, and the numbers are what the
            // event file's `<init>` entries and `IDPRUP`s refer to.
            many => Some(
                many.iter()
                    .map(|p| {
                        // A line with overall orders already spells its number before them.
                        if p.chain_orders.is_empty() {
                            format!("{p} @{}", p.id)
                        } else {
                            format!("{p}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
        }
    }
}

/// The order in `αs`, relative to the Born, a process is computed to.
///
/// The diagram enumeration reads the process line's legs and constraints and not
/// this: for every order it returns the tree diagrams of the line, which at next to
/// leading order are the Born's, and for a loop-induced process are none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PerturbativeOrder {
    /// The line has no loop specification.
    Lo,
    /// `[QCD]`: the Born and its whole first correction in `αs`.
    NloQcd,
    /// `[noborn=QCD]`: the one-loop amplitude squared, of a process that has no tree
    /// diagram at its coupling orders.
    LoopInduced,
}

/// One process line of a [`SupportedCard`].
#[derive(Debug, Clone)]
pub struct SupportedProcess {
    /// MadGraph's process number: the `@N` if the line gives one, otherwise the
    /// line's position among the process lines since the last `generate`.
    pub id: u32,
    pub initial: Vec<SupportedLeg>,
    pub(crate) final_state: Vec<SupportedLeg>,
    /// `/ A B`, as written.
    pub(crate) forbidden_particles: Vec<String>,
    /// `> A B | C >`, as written: alternatives, each a list of names that must
    /// all be s-channel propagators of a kept diagram.
    pub(crate) required_s_channels: Vec<Vec<String>>,
    /// `$$ A B`, as written: names no s-channel propagator of a kept diagram
    /// may carry.
    pub(crate) forbidden_s_channels: Vec<String>,
    /// `$ A B`, as written: names whose s-channel propagators every diagram
    /// keeps, but whose Breit–Wigner window is vetoed in the integration
    /// configurations that carry them.
    pub(crate) forbidden_onshell_s_channels: Vec<String>,
    /// Amplitude-level coupling-order constraints, left to right.
    pub(crate) orders: Vec<AmplitudeOrder>,
    /// Squared-order constraints, left to right, as written: bounds on the order
    /// of the terms of |M|², not of any one diagram.
    pub(crate) squared_orders: Vec<SquaredOrder>,
    /// The order the line asks for: `[QCD]`, `[noborn=QCD]` or none.
    pub perturbative_order: PerturbativeOrder,
    /// The labels as defined when the line was read.
    pub aliases: AliasTable,
    /// The overall orders of a decay-chain line (`@1 QED=2`), as upper bounds on
    /// every stitched diagram's orders; each part's [`orders`](Self::orders)
    /// already carries them folded in. Empty on a decay and on a line without
    /// overall orders.
    pub chain_orders: Vec<AmplitudeOrder>,
    /// The decays of a decay-chain line, each with its own decays, in the order written
    /// (`p p > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~` has `t > w+ b`, holding
    /// `w+ > e+ ve`, then `t~ > w- b~`). Empty on a line without decays.
    pub decays: Vec<SupportedProcess>,
}

/// One external leg of a [`SupportedProcess`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportedLeg {
    pub(crate) particle: LegParticle,
    /// The token as written (`2e+` for a leg from a repeat count).
    pub(crate) token: String,
    /// The text between `{` and `}` of a polarized leg (`0`, `T`, `L`, `+1`),
    /// as written. Its helicity codes need the particle's spin, so they are
    /// read where the model is.
    pub(crate) polarization: Option<String>,
}

impl Display for SupportedLeg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.particle)?;
        if let Some(pol) = &self.polarization {
            write!(f, "{{{pol}}}")?;
        }
        Ok(())
    }
}

/// An amplitude-level coupling-order constraint: a bound on the order of each
/// diagram, not of a product of two.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AmplitudeOrder {
    pub(crate) name: String,
    pub(crate) op: CouplingOp,
    pub(crate) value: i64,
}

impl Display for AmplitudeOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}{}", self.name, self.op, self.value)
    }
}

/// A squared-order constraint as written: a bound on the coupling order of a
/// term `A_i A_j*` of |M|², the sum of the two diagrams' orders, rather than on
/// any one diagram.
///
/// `aEW=n` and `aS=n` are MadGraph's spellings of `QED^2=2n` (or `EW^2`) and
/// `QCD^2=2n`; which order they name depends on the model, so they are kept as
/// written and resolved where the model is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SquaredOrder {
    /// The order name without `^2` (`NP`, `QCD`, `WEIGHTED`), or the alias
    /// (`aEW`, `aS`) when [`alias`](Self::alias) is set.
    pub(crate) name: String,
    pub(crate) op: CouplingOp,
    pub(crate) value: i64,
    /// Written as one of MadGraph's `aEW` / `aS` aliases, with no `^2`.
    pub(crate) alias: bool,
}

impl Display for SquaredOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let power = if self.alias { "" } else { "^2" };
        write!(f, "{}{power}{}{}", self.name, self.op, self.value)
    }
}

impl Display for SupportedProcess {
    /// The legs, the s-channel restrictions, the coupling-order constraints, the
    /// perturbative order and the decays, spelled the way MadGraph's own generate
    /// line spells them. Carrying everything that selects diagrams is what keeps
    /// two processes that differ only in a constraint from printing identically.
    /// The forbidden particles are printed on a line with loops only, and the process
    /// number only before a decay chain's overall orders, so this is not a round trip.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let side = |legs: &[SupportedLeg]| {
            legs.iter()
                .map(|l| l.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        write!(f, "{} > ", side(&self.initial))?;
        if !self.required_s_channels.is_empty() {
            let alternatives: Vec<String> = self
                .required_s_channels
                .iter()
                .map(|a| a.join(" "))
                .collect();
            write!(f, "{} > ", alternatives.join(" | "))?;
        }
        write!(f, "{}", side(&self.final_state))?;
        if !self.forbidden_onshell_s_channels.is_empty() {
            write!(f, " $ {}", self.forbidden_onshell_s_channels.join(" "))?;
        }
        if !self.forbidden_s_channels.is_empty() {
            write!(f, " $$ {}", self.forbidden_s_channels.join(" "))?;
        }
        for order in &self.orders {
            write!(f, " {order}")?;
        }
        for order in &self.squared_orders {
            write!(f, " {order}")?;
        }
        // Two lines that differ in the particles of their loops are two processes.
        if self.perturbative_order != PerturbativeOrder::Lo && !self.forbidden_particles.is_empty()
        {
            write!(f, " / {}", self.forbidden_particles.join(" "))?;
        }
        match self.perturbative_order {
            PerturbativeOrder::Lo => {}
            PerturbativeOrder::NloQcd => write!(f, " [QCD]")?,
            PerturbativeOrder::LoopInduced => write!(f, " [noborn=QCD]")?,
        }
        for decay in &self.decays {
            if decay.decays.is_empty() {
                write!(f, ", {decay}")?;
            } else {
                write!(f, ", ({decay})")?;
            }
        }
        if !self.chain_orders.is_empty() {
            write!(f, " @{}", self.id)?;
            for order in &self.chain_orders {
                write!(f, " {}={}", order.name, order.value)?;
            }
        }
        Ok(())
    }
}

// ── The refusals ──────────────────────────────────────────────────────────────

/// A feature of a card that this generator does not honour. See the module
/// documentation for the table of variants and what lifts each.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Unsupported {
    /// An overall coupling order on a decay-chain line (`@1 QED=2` after the process
    /// number) that one of the chain's parts also constrains with `==` or `>`.
    /// MadGraph folds an overall order into each part's own orders as the lesser of
    /// the two upper bounds (`diagram_generation.py:570`); a part's lower or exact
    /// bound on the same order has no counterpart there.
    #[error(
        "'{process}': the overall order '{order}' is also constrained by '{constraint}' in \
         a part of the chain; an overall order caps each part's upper bound, and a lower \
         or exact bound on the same order has no meaning beside it"
    )]
    ChainOrders {
        process: String,
        order: String,
        constraint: String,
    },
    /// More than two initial particles: no phase space or flux here or in
    /// MadEvent describes one.
    #[error("'{process}': {n} initial-state particles; a process has one or two")]
    InitialState { process: String, n: usize },
    /// A polarization on a leg a decay chain decays, `p p > w+{0} w-, w+ >
    /// e+ ve`: the resonance is then a propagator, and MadGraph replaces its
    /// numerator by the projection on the named helicities. Also a polarized
    /// decaying particle of a `1 → n` process, `t{L} > w+ b`: at rest its
    /// helicity is a spin projection on an axis the wavefunction routine
    /// chooses, which nothing here pins against MadGraph.
    #[error(
        "'{process}': polarization '{leg}' is on a particle the line decays, which is not \
         supported: a decay chain's resonance would need a helicity-projected propagator, and \
         a decaying particle at rest a spin axis pinned against MadGraph"
    )]
    DecayedPolarization { process: String, leg: String },
    /// A forbidden on-shell s-channel (`$ A`) on a decay of a decay chain,
    /// `e+ e- > z h, h > e+ e- mu+ mu- $ z`. MadGraph marks the decay
    /// amplitude's own propagators; the veto here is installed from one list per
    /// card and marks the core's propagators only, so a decay's list would go
    /// unread. A `$` on the core of a chain is supported.
    #[error(
        "'{process}': the forbidden on-shell s-channel '$ {names}' is on the decay \
         '{decay}', which is not supported: the veto marks the core process's propagators \
         only. A '$' on the core of the chain is supported"
    )]
    DecayOnShellVeto {
        process: String,
        decay: String,
        names: String,
    },
    /// The propagator-only polarization codes (`{A}` auxiliary, `{G}` metric,
    /// `{H}`, `{Q}`, `{W}`, `{S}`), which replace a resonance's propagator
    /// numerator by a projection.
    #[error(
        "'{process}': polarization '{leg}' names a propagator projection, which is not \
         supported"
    )]
    PropagatorPolarization { process: String, leg: String },
    /// A squared-order constraint on a decay-chain line, in its core or in any
    /// of its decays. A MadGraph error: `do_add` refuses it ("Decay processes
    /// cannot specify squared orders constraints").
    #[error(
        "'{process}': the squared-order constraint '{constraint}' is on a decay-chain line; \
         MadGraph refuses squared-order constraints in decay chains"
    )]
    ChainSquaredOrder { process: String, constraint: String },
    /// A negative squared-order value under `==` or `>`. MadGraph resolves a
    /// negative value against each subprocess's diagrams (`QCD^2<=-1`: up to one
    /// power past the lowest). Under `<=` the resolution is a fixed point of the
    /// diagrams it keeps, so an artifact reader derives the same target again;
    /// under `==` or `>` the lowest-order diagram can be among those dropped,
    /// and the target is then not recoverable from the recorded diagrams.
    #[error(
        "'{process}': the squared-order constraint '{constraint}' has a negative value under \
         '==' or '>', which is not supported; a negative value is supported under '<='"
    )]
    NegativeSquaredOrder { process: String, constraint: String },
    /// A loop specification other than `[QCD]` and `[noborn=QCD]` on a scattering process. One line can
    /// be refused for more than one reason.
    #[error("'{process}': {reason}")]
    LoopSpec {
        process: String,
        reason: LoopSpecRefusal,
    },
    /// An s-channel selection on a `[QCD]` line. The selection
    /// would act on the Born diagrams alone, and the poles of a correction cancel only
    /// between whole amplitudes.
    #[error(
        "'{process}': '{selection}' selects among the Born diagrams, which has no \
         counterpart in the loop and the real emission of a [QCD] line; remove it"
    )]
    NloSelection { process: String, selection: String },
    /// A `[QCD]` line and a line without in one card.
    #[error(
        "'{nlo}' is at next-to-leading order and '{lo}' is not; a card has one order, so \
         run the two separately"
    )]
    MixedPerturbativeOrders { nlo: String, lo: String },
    /// Something on a `[noborn=QCD]` line that acts on the diagrams, the legs or the
    /// interference of a tree-level process and is not read for loops.
    #[error(
        "'{process}': '{selection}' is not supported on a [noborn=QCD] line, whose diagrams \
         are loops; remove it (bounds 'QCD<=n' and 'QED<=n' and the excluded particles of \
         '/ X' are read)"
    )]
    InducedSelection { process: String, selection: String },
    /// A `[noborn=QCD]` line and a line of another kind in one card.
    #[error("'{induced}' is a loop-induced process and '{other}' is not; run the two separately")]
    MixedLoopInduced { induced: String, other: String },
    /// A tagged photon, `!a!`, which exists for NLO electroweak corrections.
    #[error("'{process}': tagged photons ('!a!') are an NLO feature, not supported")]
    PhotonTag { process: String },
    /// A `--` option on a process line other than `--no_warning=duplicate`.
    #[error("'{process}': process option '{flag}' is not supported")]
    ProcessOption { process: String, flag: String },
    /// Processes with different numbers of initial particles in one card. A
    /// MadGraph error too.
    #[error("'{first}' and '{other}' have different numbers of initial-state particles")]
    MixedInitialStates { first: String, other: String },
    /// A `set` of an interface option this generator does not honour, moved
    /// off MadGraph's default.
    #[error("'set {option} {value}': {why}")]
    SetOption {
        option: String,
        value: String,
        why: &'static str,
    },
    /// Lines a script feeds to `launch`'s questions: run-card and param-card
    /// edits, which this generator reads from its own card files.
    #[error(
        "'launch' is followed by card edits ({lines}); put them in the run card or param \
         card this generator reads instead"
    )]
    LaunchDialogue { lines: String },
    /// Options on `import model` other than `-modelname`/`--modelname` (which
    /// [`ModelImport::particle_naming`] honours), or a second model merged in
    /// with `add model`.
    #[error("'{command}': model options and model merging are not supported")]
    ModelOption { command: String },
    /// Any other command that could change what the card means.
    #[error("'{command}' is not a command this generator reads")]
    Command { command: String },
}

/// What a loop specification asks for that is neither the next-to-leading-order QCD cross
/// section of a scattering process nor the leading-order one of a loop-induced process.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LoopSpecRefusal {
    /// The orders between the brackets are not `QCD` alone.
    #[error(
        "the perturbed order '{orders}' is not supported; the only correction computed is \
         the one in QCD, '[QCD]'"
    )]
    Orders { orders: String },
    /// A mode other than `all` and `noborn`.
    #[error(
        "the mode '{mode}' asks for part of a correction; only the complete correction is \
         computed, '[QCD]', and a process without a tree diagram, '[noborn=QCD]'"
    )]
    Mode { mode: String },
    /// The line has one initial particle.
    #[error(
        "'[...]' is on a decay, whose width is computed at leading order only; remove the \
         brackets"
    )]
    Decay,
}

/// Every [`Unsupported`] feature of a card, in the order they appear.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub struct UnsupportedCard(pub Vec<Unsupported>);

impl Display for UnsupportedCard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the proc card uses {} unsupported feature{}:",
            self.0.len(),
            if self.0.len() == 1 { "" } else { "s" }
        )?;
        for u in &self.0 {
            write!(f, "\n  - {u}")?;
        }
        Ok(())
    }
}

// ── `set` options ─────────────────────────────────────────────────────────────

/// Where a MadGraph interface option goes.
enum SetClass {
    /// Cannot reach the processes, the diagrams or the cross section.
    Benign,
    /// Changes what MadGraph generates. Accepted only at MadGraph's default.
    Physics {
        default: &'static str,
        why: &'static str,
    },
}

const S_TOOLING: &[&str] = &[
    "stdout_level",
    "fortran_compiler",
    "cpp_compiler",
    "f2py_compiler",
    "f2py_compiler_py2",
    "f2py_compiler_py3",
    "timeout",
    "web_browser",
    "eps_viewer",
    "text_editor",
    "use_pigz",
    "automatic_html_opening",
    "notification_center",
    "run_mode",
    "nb_core",
    "cluster_type",
    "cluster_queue",
    "cluster_status_update",
    "cluster_walltime",
    "cluster_requirement",
    "cluster_vacatetime",
    "cluster_temp_path",
    "cluster_local_path",
    "cluster_size",
    "cluster_retry_wait",
    "cluster_nb_retry",
    "checkpointing",
    "enforce_shared_disk",
    "auto_update",
    "auto_convert_model",
    "crash_on_error",
    "output_dependencies",
    "acknowledged_v3.1_syntax",
    "lhapdf",
    "lhapdf_py2",
    "lhapdf_py3",
    "pineappl",
    "fastjet",
    "eMELA",
    "golem",
    "samurai",
    "ninja",
    "collier",
    "dmtcp",
    "pythia8_path",
    "hwpp_path",
    "thepeg_path",
    "hepmc_path",
    "madanalysis_path",
    "madanalysis5_path",
    "pythia-pgs_path",
    "rivet_path",
    "yoda_path",
    "contur_path",
    "td_path",
    "delphes_path",
    "exrootanalysis_path",
    "syscalc_path",
    "mg5amc_py8_interface_path",
    "low_mem_multicore_nlo_generation",
];

/// MadGraph's own grouping of subprocesses and choice of integration
/// channels: both change how MadEvent organises the work and none changes a
/// cross section, and this generator makes those choices itself.
const S_ORGANISATION: &[&str] = &[
    "group_subprocesses",
    "max_npoint_for_channel",
    "max_t_for_channel",
];

/// Read only by loop / NLO generation, which the check refuses on its own.
const S_NLO: &[&str] = &[
    "loop_optimized_output",
    "loop_color_flows",
    "nlo_mixed_expansion",
];

fn set_class(option: &str) -> Option<SetClass> {
    if S_TOOLING.contains(&option) || S_ORGANISATION.contains(&option) || S_NLO.contains(&option) {
        return Some(SetClass::Benign);
    }
    let physics = |default, why| Some(SetClass::Physics { default, why });
    match option {
        "complex_mass_scheme" => physics(
            "false",
            "the complex-mass scheme changes every massive propagator and coupling",
        ),
        "gauge" => physics(
            "unitary",
            "this generator works in unitary gauge; another gauge changes the diagram set",
        ),
        "zerowidth_tchannel" => physics(
            "true",
            "MadGraph's default removes widths from t-channel propagators; the other setting \
             changes the amplitude",
        ),
        "default_unset_couplings" => physics(
            "99",
            "it bounds every coupling order a process line leaves unconstrained",
        ),
        "ignore_six_quark_processes" => {
            physics("false", "it removes subprocesses from the enumeration")
        }
        "include_lepton_initiated_processes" => physics(
            "false",
            "it adds lepton-initiated subprocesses to proton beams",
        ),
        "EWscheme" => physics(
            "",
            "it changes the electroweak input scheme the couplings are derived from",
        ),
        _ => None,
    }
}

/// Whether a `set` value spells MadGraph's default.
fn is_default(value: &str, default: &str) -> bool {
    let v = value.to_lowercase();
    match default {
        "true" => matches!(v.as_str(), "true" | "t" | "1" | "on" | ".true."),
        "false" => matches!(v.as_str(), "false" | "f" | "0" | "off" | ".false." | "none"),
        "" => false,
        d => v == d,
    }
}

/// Commands that cannot change which processes a card describes or how they
/// are computed.
const BENIGN_COMMANDS: &[&str] = &[
    "output", "display", "help", "history", "exit", "quit", "save", "open", "check", "done",
    "tutorial", "info",
];

// ── The check ─────────────────────────────────────────────────────────────────

/// Check every feature of a card at once, and narrow it to what is supported.
pub fn check_supported(ast: &ProcCardAst) -> Result<SupportedCard, UnsupportedCard> {
    let mut refused = Vec::new();

    for command in &ast.commands {
        match command {
            Command::ImportModel { import, options } if !options.is_empty() => {
                refused.push(Unsupported::ModelOption {
                    command: format!(
                        "import model {}{} {}",
                        import.name,
                        import
                            .restrict_variant
                            .as_deref()
                            .map(|r| format!("-{r}"))
                            .unwrap_or_default(),
                        options.join(" ")
                    ),
                })
            }
            Command::AddModel(args) => refused.push(Unsupported::ModelOption {
                command: format!("add model {}", args.join(" ")),
            }),
            Command::Import { kind, args } => refused.push(Unsupported::Command {
                command: format!("import {kind} {}", args.join(" ")),
            }),
            Command::Set { option, args } => {
                let value = args.join(" ");
                match set_class(option) {
                    Some(SetClass::Benign) => {}
                    Some(SetClass::Physics { default, why }) => {
                        if !is_default(&value, default) {
                            refused.push(Unsupported::SetOption {
                                option: option.clone(),
                                value,
                                why,
                            })
                        }
                    }
                    None => refused.push(Unsupported::SetOption {
                        option: option.clone(),
                        value,
                        why: "not a MadGraph interface option this generator knows",
                    }),
                }
            }
            Command::Launch { dialogue, .. } if !dialogue.is_empty() => {
                refused.push(Unsupported::LaunchDialogue {
                    lines: dialogue.join("; "),
                })
            }
            Command::Other { verb, args } if !BENIGN_COMMANDS.contains(&verb.as_str()) => refused
                .push(Unsupported::Command {
                    command: format!("{verb} {args}").trim().to_owned(),
                }),
            _ => {}
        }
    }

    // Lines of different final-state multiplicities are one sample summed over
    // its multiplicities, as MadGraph sums its `P<n>` directories; matching them
    // is the run card's business (`ickkw`, `xqcut`), not the process card's.
    let mut processes = Vec::new();
    let mut first: Option<(usize, String)> = None;
    let mut nlo_line: Option<&str> = None;
    let mut lo_line: Option<&str> = None;
    let mut induced_line: Option<&str> = None;
    for card_process in ast.processes() {
        let line = card_process.line;
        let before = refused.len();
        check_line(line, &mut refused);
        let def = &line.definition;
        let n_in = def.initial().count();
        match &first {
            None => first = Some((n_in, line.text.clone())),
            Some((i, first)) if *i != n_in => refused.push(Unsupported::MixedInitialStates {
                first: first.clone(),
                other: line.text.clone(),
            }),
            Some(_) => {}
        }
        let same_order = match order_of(def) {
            PerturbativeOrder::Lo => &mut lo_line,
            PerturbativeOrder::NloQcd => &mut nlo_line,
            PerturbativeOrder::LoopInduced => &mut induced_line,
        };
        same_order.get_or_insert(&line.text);
        if refused.len() == before {
            let mut process = narrow(
                def,
                card_process.id,
                card_process.aliases,
                &def.overall_orders,
            );
            process.chain_orders = overall_orders(&def.overall_orders);
            processes.push(process);
        }
    }

    if let (Some(nlo), Some(lo)) = (nlo_line, lo_line) {
        refused.push(Unsupported::MixedPerturbativeOrders {
            nlo: nlo.to_owned(),
            lo: lo.to_owned(),
        });
    }

    if let (Some(induced), Some(other)) = (induced_line, nlo_line.or(lo_line)) {
        refused.push(Unsupported::MixedLoopInduced {
            induced: induced.to_owned(),
            other: other.to_owned(),
        });
    }

    if refused.is_empty() {
        Ok(SupportedCard {
            model: ast.model().cloned(),
            processes,
        })
    } else {
        Err(UnsupportedCard(refused))
    }
}

/// The unsupported features of one process line.
fn check_line(line: &ProcessLine, refused: &mut Vec<Unsupported>) {
    let process = || line.text.clone();
    for flag in &line.flags {
        if flag != "--no_warning=duplicate" {
            refused.push(Unsupported::ProcessOption {
                process: process(),
                flag: flag.clone(),
            });
        }
    }
    let def = &line.definition;
    for (name, value) in &def.overall_orders {
        if let Some(constraint) = part_bound_other_than_above(def, name) {
            refused.push(Unsupported::ChainOrders {
                process: process(),
                order: format!("{name}={value}"),
                constraint,
            });
        }
    }
    match def.initial().count() {
        1 | 2 => {}
        n => refused.push(Unsupported::InitialState {
            process: process(),
            n,
        }),
    }
    // The initial leg of a 1 -> n line is the decaying particle, as it is in a
    // decay chain's own decay.
    let decay = def.initial().count() == 1;
    let in_chain = !def.decay_chains.is_empty();
    check_definition(def, &process(), decay, in_chain, refused);
}

/// A constraint on the order `name`, in `def` or any of its decays, that is not an
/// upper bound, as written.
fn part_bound_other_than_above(def: &ProcessDefinition, name: &str) -> Option<String> {
    def.orders
        .iter()
        .find(|o| o.name == name && !matches!(o.op, CouplingOp::Le | CouplingOp::Eq))
        .map(|o| o.to_string())
        .or_else(|| {
            def.decay_chains
                .iter()
                .find_map(|d| part_bound_other_than_above(d, name))
        })
}

/// The features of a definition and of its decays. The number of initial
/// particles is checked on the line only: a decay has one by construction.
/// `decay` marks a decay's own definition, whose initial leg is the resonance;
/// `in_chain` marks the core and the decays of a decay-chain line.
fn check_definition(
    def: &ProcessDefinition,
    text: &str,
    decay: bool,
    in_chain: bool,
    refused: &mut Vec<Unsupported>,
) {
    let process = || text.to_owned();
    if let Some(spec) = &def.loop_spec {
        let reasons = loop_spec_refusals(spec, decay);
        let supported = reasons.is_empty();
        refused.extend(reasons.into_iter().map(|reason| Unsupported::LoopSpec {
            process: process(),
            reason,
        }));
        if supported && order_of(def) == PerturbativeOrder::LoopInduced {
            refused.extend(induced_selections(def).into_iter().map(|selection| {
                Unsupported::InducedSelection {
                    process: process(),
                    selection,
                }
            }));
        } else if supported {
            let selections = diagram_selections(def).into_iter();
            refused.extend(selections.filter(|s| !is_exclusion(s)).map(|selection| {
                Unsupported::NloSelection {
                    process: process(),
                    selection,
                }
            }));
        }
    }
    if def.legs.iter().any(|l| l.tagged) {
        refused.push(Unsupported::PhotonTag { process: process() });
    }
    let decayed: Vec<&LegParticle> = def
        .decay_chains
        .iter()
        .filter_map(|d| d.initial().next())
        .map(|l| &l.particle)
        .collect();
    for leg in &def.legs {
        if let Some(pol) = &leg.polarization {
            let leg_text = format!("{}{{{pol}}}", leg.token);
            let projection = pol
                .chars()
                .any(|c| matches!(c.to_ascii_uppercase(), 'A' | 'G' | 'H' | 'Q' | 'W' | 'S'));
            if projection {
                refused.push(Unsupported::PropagatorPolarization {
                    process: process(),
                    leg: leg_text,
                });
            } else if (leg.state == LegState::Final && decayed.contains(&&leg.particle))
                || (decay && leg.state == LegState::Initial)
            {
                refused.push(Unsupported::DecayedPolarization {
                    process: process(),
                    leg: leg_text,
                });
            }
        }
    }
    for order in def.orders.iter().filter(|o| is_squared(o)) {
        if order.value < 0 && matches!(order.op, CouplingOp::ExactEq | CouplingOp::Gt) {
            refused.push(Unsupported::NegativeSquaredOrder {
                process: process(),
                constraint: order.to_string(),
            });
        }
    }
    if in_chain {
        for order in def.orders.iter().filter(|o| is_squared(o)) {
            refused.push(Unsupported::ChainSquaredOrder {
                process: process(),
                constraint: order.to_string(),
            });
        }
    }
    for decay in &def.decay_chains {
        if !decay.forbidden_onsh_s_channels.is_empty() {
            refused.push(Unsupported::DecayOnShellVeto {
                process: process(),
                decay: decay_text(decay),
                names: decay.forbidden_onsh_s_channels.join(" "),
            });
        }
        check_definition(decay, text, true, true, refused);
    }
}

/// The order a definition's loop specification asks for, whatever else is wrong with it.
fn order_of(def: &ProcessDefinition) -> PerturbativeOrder {
    match &def.loop_spec {
        None => PerturbativeOrder::Lo,
        Some(spec) if spec.option.as_deref() == Some("noborn") => PerturbativeOrder::LoopInduced,
        Some(_) => PerturbativeOrder::NloQcd,
    }
}

/// Every reason `spec` is neither `[QCD]` nor `[noborn=QCD]` on a scattering process.
fn loop_spec_refusals(spec: &LoopSpec, decay: bool) -> Vec<LoopSpecRefusal> {
    let mut reasons = Vec::new();
    if spec.orders != ["QCD"] {
        reasons.push(LoopSpecRefusal::Orders {
            orders: spec.orders.join(" "),
        });
    }
    if let Some(mode) = spec
        .option
        .as_ref()
        .filter(|mode| !matches!(mode.as_str(), "all" | "noborn"))
    {
        reasons.push(LoopSpecRefusal::Mode { mode: mode.clone() });
    }
    if decay {
        reasons.push(LoopSpecRefusal::Decay);
    }
    reasons
}

/// The parts of a line that keep some of its diagrams and drop, or veto, others,
/// as written.
fn diagram_selections(def: &ProcessDefinition) -> Vec<String> {
    let mut found = Vec::new();
    if !def.required_s_channels.is_empty() {
        let alternatives: Vec<String> = (def.required_s_channels.iter())
            .map(|names| names.join(" "))
            .collect();
        found.push(format!("> {} >", alternatives.join(" | ")));
    }
    for (sign, names) in [
        ("$", &def.forbidden_onsh_s_channels),
        ("$$", &def.forbidden_s_channels),
        ("/", &def.forbidden_particles),
    ] {
        if !names.is_empty() {
            found.push(format!("{sign} {}", names.join(" ")));
        }
    }
    found
}

/// Whether an entry of [`diagram_selections`] is the line's `/ X`.
fn is_exclusion(selection: &str) -> bool {
    selection.starts_with("/ ")
}

/// The parts of a loop-induced line that are not read for loops, as written: every
/// selection but `/ X`, polarizations, and bounds on coupling orders other than from
/// above.
fn induced_selections(def: &ProcessDefinition) -> Vec<String> {
    let mut found = diagram_selections(def);
    found.retain(|selection| !is_exclusion(selection));
    let polarized = def.legs.iter().filter_map(|l| {
        let pol = l.polarization.as_ref()?;
        Some(format!("{}{{{pol}}}", l.token))
    });
    found.extend(polarized);
    let from_above = |o: &&CouplingConstraint| {
        !is_squared(o) && matches!(o.op, CouplingOp::Le | CouplingOp::Eq) && o.name != "WEIGHTED"
    };
    let others = def.orders.iter().filter(|o| !from_above(o));
    found.extend(others.map(|o| o.to_string()));
    found
}

/// Whether a written constraint is a squared-order one: `NAME^2`, or one of
/// MadGraph's `aEW` / `aS` aliases for `QED^2` / `QCD^2`
/// (`madgraph_interface.py:4893-4907`).
fn is_squared(order: &CouplingConstraint) -> bool {
    order.squared || order.name == "aEW" || order.name == "aS"
}

/// A decay as its legs spell it, `h > e+ e- mu+ mu-`.
fn decay_text(def: &ProcessDefinition) -> String {
    let side = |state: LegState| {
        def.legs
            .iter()
            .filter(|l| l.state == state)
            .map(|l| l.token.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!("{} > {}", side(LegState::Initial), side(LegState::Final))
}

/// A checked definition as the narrow type.
/// Overall orders as upper bounds.
fn overall_orders(overall: &[(String, i64)]) -> Vec<AmplitudeOrder> {
    overall
        .iter()
        .map(|(name, value)| AmplitudeOrder {
            name: name.clone(),
            op: CouplingOp::Le,
            value: *value,
        })
        .collect()
}

/// A part's own orders with each overall order folded in as MadGraph folds it
/// (`diagram_generation.py:570`): the lesser of the part's upper bound and the
/// overall one, or the overall one where the part has none. A part carrying any
/// order then skips the lowest-order search, as MadGraph's does
/// (`diagram_generation.py:1972`).
fn capped_by_overall(orders: &mut Vec<AmplitudeOrder>, overall: &[(String, i64)]) {
    for (name, value) in overall {
        match orders.iter_mut().find(|o| &o.name == name) {
            Some(o) => o.value = o.value.min(*value),
            None => orders.push(AmplitudeOrder {
                name: name.clone(),
                op: CouplingOp::Le,
                value: *value,
            }),
        }
    }
}

fn narrow(
    def: &ProcessDefinition,
    id: u32,
    aliases: AliasTable,
    overall: &[(String, i64)],
) -> SupportedProcess {
    let legs = |legs: &mut dyn Iterator<Item = &super::parse::Leg>| {
        legs.map(|l| SupportedLeg {
            particle: l.particle.clone(),
            token: l.token.clone(),
            polarization: l.polarization.clone(),
        })
        .collect()
    };
    let mut orders: Vec<AmplitudeOrder> = def
        .orders
        .iter()
        .filter(|o| !is_squared(o))
        .map(|o| AmplitudeOrder {
            name: o.name.clone(),
            op: o.op,
            value: o.value,
        })
        .collect();
    let squared_orders = def
        .orders
        .iter()
        .filter(|o| is_squared(o))
        .map(|o| SquaredOrder {
            name: o.name.clone(),
            op: o.op,
            value: o.value,
            alias: !o.squared,
        })
        .collect();
    capped_by_overall(&mut orders, overall);
    SupportedProcess {
        id,
        initial: legs(&mut def.initial()),
        final_state: legs(&mut def.final_state()),
        forbidden_particles: def.forbidden_particles.clone(),
        required_s_channels: def.required_s_channels.clone(),
        forbidden_s_channels: def.forbidden_s_channels.clone(),
        forbidden_onshell_s_channels: def.forbidden_onsh_s_channels.clone(),
        orders,
        squared_orders,
        perturbative_order: order_of(def),
        chain_orders: Vec::new(),
        decays: def
            .decay_chains
            .iter()
            .map(|decay| narrow(decay, id, aliases.clone(), overall))
            .collect(),
        aliases,
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::parse::parse_proc_card_ast;
    use crate::ufo::names::ParticleNaming;

    fn check(card: &str) -> Result<SupportedCard, UnsupportedCard> {
        check_supported(&parse_proc_card_ast(card).expect("the card parses"))
    }

    fn refused(card: &str) -> Vec<Unsupported> {
        check(card).expect_err("the card is refused").0
    }

    /// A `$` on a decay of a chain is refused, at any depth, while one on the
    /// chain's core, and one on a `1 → n` process line, are supported.
    #[test]
    fn a_forbidden_onshell_line_on_a_decay_is_refused() {
        for card in [
            "generate e+ e- > z h, h > e+ e- mu+ mu- $ z",
            "generate p p > t t~, (t > w+ b, w+ > e+ ve $ a), t~ > w- b~",
        ] {
            let all = refused(card);
            assert!(
                matches!(all.as_slice(), [Unsupported::DecayOnShellVeto { .. }]),
                "{card}: {all:?}"
            );
        }
        for card in [
            "generate e+ e- > mu+ mu- z $ z, z > e+ e-",
            "generate t > b e+ ve $ w+",
        ] {
            assert!(check(card).is_ok(), "{card}");
        }
    }

    #[test]
    fn a_plain_card_is_supported_and_keeps_its_numbers() {
        let card =
            check("import model sm\ngenerate p p > e+ e- @3\nadd process p p > mu+ mu- QCD=0\n")
                .unwrap();
        assert_eq!(card.model.unwrap().name, "sm");
        let ids: Vec<u32> = card.processes.iter().map(|p| p.id).collect();
        assert_eq!(ids, [3, 2]);
        assert_eq!(card.processes[1].to_string(), "p p > mu+ mu- QCD=0");
    }

    /// Every refused feature of a card is reported, not just the first.
    #[test]
    fn every_unsupported_feature_is_reported_at_once() {
        let all = refused(
            "set complex_mass_scheme True\n\
             generate p p > z > e+ e- $ a / h\n\
             add process p p > w+{0} w- [real=QCD] QED^2<=4\n\
             add process t > w+ b\n\
             add process p p > t t~, t > w+ b\n\
             add process p p > e+ e- j\n\
             output x\nlaunch\nset ebeam1 45\ndone\n",
        );
        let kinds: Vec<&str> = all
            .iter()
            .map(|u| match u {
                Unsupported::SetOption { .. } => "set",
                Unsupported::LoopSpec { .. } => "[]",
                Unsupported::MixedInitialStates { .. } => "mixed",
                Unsupported::LaunchDialogue { .. } => "launch",
                Unsupported::MixedPerturbativeOrders { .. } => "orders",
                Unsupported::InducedSelection { .. } => "induced",
                Unsupported::MixedLoopInduced { .. } => "induced beside others",
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(kinds, ["set", "launch", "[]", "mixed", "orders"]);
    }

    /// `[QCD]` and `[all=QCD]` are one order, carried to the narrow type and printed,
    /// so a next-to-leading-order process and its Born have different names.
    ///
    /// Catches a bracket that is read and dropped, which would answer an NLO card with
    /// the leading-order cross section.
    #[test]
    fn a_qcd_correction_is_carried() {
        for card in [
            "generate p p > e+ e- QED<=2 [QCD]",
            "generate p p > e+ e- QED<=2 [all=QCD]",
        ] {
            let card = check(card).unwrap();
            assert_eq!(card.perturbative_order(), PerturbativeOrder::NloQcd);
            assert_eq!(card.process_string().unwrap(), "p p > e+ e- QED<=2 [QCD]");
        }
        let lo = check("generate p p > e+ e-").unwrap();
        assert_eq!(lo.perturbative_order(), PerturbativeOrder::Lo);
        assert_eq!(lo.process_string().unwrap(), "p p > e+ e-");
    }

    /// Every other loop specification is refused for its own reason, and for each of
    /// them when it has several.
    ///
    /// Catches a mode or an order accepted as `[QCD]`: `[real=QCD]` answered with the
    /// whole correction, or `[QCD QED]` with half of the one asked for.
    #[test]
    fn other_loop_specifications_are_refused_with_their_reason() {
        use LoopSpecRefusal::{Decay, Mode, Orders};
        let reasons = |spec: &str| -> Vec<LoopSpecRefusal> {
            refused(&format!("generate {spec}"))
                .into_iter()
                .map(|u| match u {
                    Unsupported::LoopSpec { reason, .. } => reason,
                    other => panic!("{spec}: {other}"),
                })
                .collect()
        };
        for orders in ["QED", "QCD QED"] {
            let orders = orders.to_owned();
            assert_eq!(
                reasons(&format!("p p > e+ e- [{orders}]")),
                [Orders { orders }]
            );
        }
        for mode in ["real", "virt", "LOonly", "sqrvirt", "tree", "only"] {
            let mode = mode.to_owned();
            assert_eq!(
                reasons(&format!("p p > e+ e- [{mode}=QCD]")),
                [Mode { mode }]
            );
        }
        assert_eq!(reasons("t > w+ b [QCD]"), [Decay]);
        assert_eq!(reasons("h > a a [noborn=QCD]"), [Decay]);
        assert_eq!(
            reasons("t > w+ b [virt=QED]"),
            [
                Orders {
                    orders: "QED".to_owned()
                },
                Mode {
                    mode: "virt".to_owned()
                },
                Decay
            ]
        );
    }

    /// A loop-induced line is an order of its own, printed with the particles it excludes,
    /// which are excluded from its loops.
    ///
    /// Catches `/ t` dropped from the recorded process, whose cross section it changes.
    #[test]
    fn a_loop_induced_process_is_carried() {
        for (line, printed) in [
            ("p p > a a [noborn=QCD]", "p p > a a [noborn=QCD]"),
            (
                "g g > h g / b c QED<=1 [noborn = QCD]",
                "g g > h g QED<=1 / b c [noborn=QCD]",
            ),
        ] {
            let card = check(&format!("generate {line}")).unwrap();
            assert_eq!(card.perturbative_order(), PerturbativeOrder::LoopInduced);
            assert_eq!(card.process_string().unwrap(), printed);
        }
    }

    /// What a tree-level line may say about its diagrams, legs and interference and a
    /// loop-induced line may not is refused by name, and the line does not mix with others.
    ///
    /// Catches each of them read and dropped, which would answer with the cross section
    /// without it.
    #[test]
    fn what_has_no_meaning_for_loops_is_refused_on_a_loop_induced_line() {
        for (line, written) in [
            ("g g > h > a a [noborn=QCD]", "> h >"),
            ("g g > a a $ h [noborn=QCD]", "$ h"),
            ("g g > a a $$ h [noborn=QCD]", "$$ h"),
            ("g{+} g > a a [noborn=QCD]", "g{+}"),
            ("g g > a a QCD==2 [noborn=QCD]", "QCD==2"),
            ("g g > a a WEIGHTED<=4 [noborn=QCD]", "WEIGHTED<=4"),
            ("g g > a a QED^2<=4 [noborn=QCD]", "QED^2<=4"),
        ] {
            let all = refused(&format!("generate {line}"));
            assert!(
                matches!(&all[..], [Unsupported::InducedSelection { selection, .. }] if selection == written),
                "{line}: {all:?}"
            );
        }
        for other in ["g g > a a", "u u~ > a a [QCD]"] {
            let all = refused(&format!(
                "generate g g > a a [noborn=QCD]\nadd process {other}"
            ));
            assert!(
                matches!(&all[..], [Unsupported::MixedLoopInduced { induced, other: o }]
                    if induced.contains("noborn") && o == other),
                "{all:?}"
            );
        }
    }

    /// A line that selects among its Born diagrams has no next-to-leading order, and a
    /// card has one order for all its lines.
    ///
    /// Catches `$ z`, which leaves every diagram in place and would otherwise go
    /// unread. An exclusion passes and is printed: what it may name depends on the model.
    #[test]
    fn selections_and_mixed_orders_are_refused_beside_a_qcd_correction() {
        for (line, written) in [
            ("e+ e- > z > j j [QCD]", "> z >"),
            ("e+ e- > j j $ z [QCD]", "$ z"),
            ("e+ e- > j j $$ z [QCD]", "$$ z"),
        ] {
            let all = refused(&format!("generate {line}"));
            assert!(
                matches!(&all[..], [Unsupported::NloSelection { selection, .. }] if selection == written),
                "{line}: {all:?}"
            );
        }
        let card = check("generate e+ e- > j j j / b t [QCD]").unwrap();
        assert_eq!(card.process_string().unwrap(), "e+ e- > j j j / b t [QCD]");
        for card in [
            "generate e+ e- > j j [QCD]\nadd process e+ e- > mu+ mu-",
            "generate e+ e- > mu+ mu-\nadd process e+ e- > j j [QCD]",
        ] {
            let all = refused(card);
            assert!(
                matches!(&all[..], [Unsupported::MixedPerturbativeOrders { nlo, lo }]
                    if nlo.contains("j j") && lo.contains("mu+ mu-")),
                "{all:?}"
            );
        }
    }

    /// A decay chain's overall orders fold into every part as the lesser upper
    /// bound, and ride on the line as the bound on the stitched diagrams.
    #[test]
    fn overall_orders_cap_every_part_and_bound_the_chain() {
        let card =
            check("generate p p > t t~ QED=1, (t > w+ b, w+ > e+ ve) @3 QED=2 QCD=2").unwrap();
        let p = &card.processes[0];
        let bounds = |orders: &[AmplitudeOrder]| {
            orders
                .iter()
                .map(|o| (o.name.clone(), o.op, o.value))
                .collect::<Vec<_>>()
        };
        use CouplingOp::{Eq, Le};
        // The core's own `QED=1` is the lesser bound and keeps its spelling.
        assert_eq!(
            bounds(&p.orders),
            [("QED".into(), Eq, 1), ("QCD".into(), Le, 2)]
        );
        assert_eq!(
            bounds(&p.decays[0].orders),
            [("QED".into(), Le, 2), ("QCD".into(), Le, 2)]
        );
        assert_eq!(
            bounds(&p.decays[0].decays[0].orders),
            [("QED".into(), Le, 2), ("QCD".into(), Le, 2)]
        );
        assert_eq!(
            bounds(&p.chain_orders),
            [("QED".into(), Le, 2), ("QCD".into(), Le, 2)]
        );
        assert!(p.decays[0].chain_orders.is_empty());
        assert!(p.to_string().ends_with(" @3 QED=2 QCD=2"), "{p}");
        // A part's lower bound on an overall order has no meaning beside it.
        let refusal = refused("generate p p > t t~ QED>0, t > w+ b @1 QED=2");
        assert!(matches!(
            &refusal[..],
            [Unsupported::ChainOrders { constraint, .. }] if constraint == "QED>0"
        ));
    }

    /// `>`, `$` and `$$` reach the narrow type as written, and print in
    /// MadGraph's spelling and order (`Process.nice_string` writes `$` before
    /// `$$`).
    #[test]
    fn s_channel_restrictions_are_carried() {
        let card = check("define v = z | a\ngenerate e+ e- > v h | z > mu+ mu- h $$ t t~").unwrap();
        let p = &card.processes[0];
        assert_eq!(p.required_s_channels, [vec!["v", "h"], vec!["z"]]);
        assert_eq!(p.forbidden_s_channels, ["t", "t~"]);
        assert_eq!(p.to_string(), "e+ e- > v h | z > mu+ mu- h $$ t t~");

        let card = check("generate u u~ > w+ b w- b~ $ t t~ $$ h").unwrap();
        let p = &card.processes[0];
        assert_eq!(p.forbidden_onshell_s_channels, ["t", "t~"]);
        assert_eq!(p.to_string(), "u u~ > w+ b w- b~ $ t t~ $$ h");
    }

    #[test]
    fn a_second_generate_discards_the_first_processes() {
        let card = check("generate t > w+ b\ngenerate e+ e- > mu+ mu-\n").unwrap();
        assert_eq!(card.processes.len(), 1);
        assert_eq!(card.processes[0].to_string(), "e+ e- > mu+ mu-");
    }

    #[test]
    fn mixed_initial_states_are_refused() {
        let all = refused("generate e+ e- > mu+ mu-\nadd process e+ e- e+ > mu+ mu-\n");
        assert!(all
            .iter()
            .any(|u| matches!(u, Unsupported::InitialState { n: 3, .. })));
        assert!(all
            .iter()
            .any(|u| matches!(u, Unsupported::MixedInitialStates { .. })));
    }

    /// Lines of different final-state multiplicities pass the check, each with
    /// its own process number: the run card, not the process card, decides
    /// whether the sum is matched.
    #[test]
    fn mixed_multiplicities_are_accepted_with_their_process_numbers() {
        let card = check(
            "generate p p > e+ e- @0\n\
             add process p p > e+ e- j @1\n\
             add process p p > e+ e- j j @2\n",
        )
        .expect("a mixed-multiplicity card is supported");
        let shape: Vec<(u32, usize)> = card
            .processes
            .iter()
            .map(|p| (p.id, p.final_state.len()))
            .collect();
        assert_eq!(shape, [(0, 2), (1, 3), (2, 4)]);
    }

    #[test]
    fn set_options_are_classified_against_their_defaults() {
        assert!(check("set group_subprocesses False\nset complex_mass_scheme F\n").is_ok());
        assert!(check("set gauge unitary\nset zerowidth_tchannel True\n").is_ok());
        assert!(matches!(
            refused("set gauge Feynman")[..],
            [Unsupported::SetOption { .. }]
        ));
        assert!(matches!(
            refused("set ebeam1 45")[..],
            [Unsupported::SetOption { .. }]
        ));
    }

    /// A tagged photon and the model commands MadGraph's import options drive
    /// are refused by name.
    #[test]
    fn photon_tags_and_model_options_are_refused() {
        assert!(matches!(
            refused("generate !a! e- > e- a")[..],
            [Unsupported::PhotonTag { .. }]
        ));
        for card in [
            "import model sm --noprefix\ngenerate e+ e- > mu+ mu-",
            "import model sm --modelname --noprefix\ngenerate e+ e- > mu+ mu-",
            "add model taudecay_UFO\ngenerate e+ e- > mu+ mu-",
        ] {
            assert!(
                matches!(refused(card)[..], [Unsupported::ModelOption { .. }]),
                "{card}"
            );
        }
    }

    /// `--modelname` is the one `import model` option the check passes, and the
    /// card's model carries it.
    #[test]
    fn modelname_is_accepted() {
        for card in [
            "import model sm --modelname\ngenerate e+ e- > mu+ mu-",
            "import model sm-no_b_mass -modelname\ngenerate e+ e- > mu+ mu-",
            "import model --modelname sm-no_b_mass\ngenerate e+ e- > mu+ mu-",
            "import model --modelname HAHM_MG5model_v3/HAHM_variableMW_v3_UFO\ngenerate e+ e- > mu+ mu-",
        ] {
            let checked = check(card).unwrap_or_else(|e| panic!("{card}: {e}"));
            assert_eq!(
                checked.model.map(|m| m.particle_naming),
                Some(ParticleNaming::Model),
                "{card}"
            );
        }
    }

    #[test]
    fn benign_and_unknown_commands() {
        assert!(
            check("generate e+ e- > mu+ mu-\noutput x -nojpeg\ndisplay diagrams\nlaunch\n").is_ok()
        );
        assert!(matches!(
            refused("Generate e+ e- > mu+ mu-")[..],
            [Unsupported::Command { .. }]
        ));
        assert!(matches!(
            refused("generate e+ e- > mu+ mu- --optimize")[..],
            [Unsupported::ProcessOption { .. }]
        ));
        assert!(check(
            "generate e+ e- > mu+ mu-\nadd process e+ e- > mu+ mu- --no_warning=duplicate"
        )
        .is_ok());
    }

    /// An external leg's polarization reaches the narrow type as written; a
    /// propagator projection, and a polarization on a resonance a decay chain
    /// decays, do not.
    #[test]
    fn polarizations_on_external_legs_are_carried_and_on_propagators_refused() {
        let card = check("generate e+ e-{L} > w+{0} w-{T}").unwrap();
        let p = &card.processes[0];
        assert_eq!(p.initial[1].polarization.as_deref(), Some("L"));
        assert_eq!(p.final_state[0].polarization.as_deref(), Some("0"));
        assert_eq!(p.final_state[1].polarization.as_deref(), Some("T"));
        assert_eq!(p.initial[0].polarization, None);
        assert_eq!(p.to_string(), "e+ e-{L} > w+{0} w-{T}");
        assert!(matches!(
            refused("generate e+ e- > z{A} a")[..],
            [Unsupported::PropagatorPolarization { .. }]
        ));
        let decayed = refused("generate p p > w+{0} w-, w+ > e+ ve");
        assert!(decayed
            .iter()
            .any(|u| matches!(u, Unsupported::DecayedPolarization { leg, .. } if leg == "w+{0}")));
        assert!(matches!(
            refused("generate t{L} > w+ b")[..],
            [Unsupported::DecayedPolarization { .. }]
        ));
        assert!(check("generate t > w+{0} b").is_ok());
        let resonance = refused("generate p p > w+ w-, w+{0} > e+ ve");
        assert!(resonance
            .iter()
            .any(|u| matches!(u, Unsupported::DecayedPolarization { leg, .. } if leg == "w+{0}")));
    }

    /// `WEIGHTED` under every operator, the squared-order constraints and their
    /// `aEW` / `aS` aliases reach the narrow type, the squared ones apart from the
    /// amplitude orders and spelled as written.
    #[test]
    fn weighted_squared_and_alias_orders() {
        for op in ["<=", "=", "==", ">"] {
            let card = check(&format!("generate e+ e- > mu+ mu- WEIGHTED{op}4")).unwrap();
            assert_eq!(card.processes[0].orders.len(), 1, "{op}");
        }
        let card = check("generate e+ e- > mu+ mu- QED<=2 NP^2==1 aEW=2 aS>1").unwrap();
        let p = &card.processes[0];
        assert_eq!(p.orders.len(), 1);
        let written: Vec<String> = p.squared_orders.iter().map(|o| o.to_string()).collect();
        assert_eq!(written, ["NP^2==1", "aEW=2", "aS>1"]);
        assert_eq!(p.to_string(), "e+ e- > mu+ mu- QED<=2 NP^2==1 aEW=2 aS>1");
    }

    /// MadGraph refuses a squared-order constraint anywhere on a decay-chain line
    /// (`do_add`), and so does the check; a `1 → n` line is not a chain and keeps
    /// its constraint.
    #[test]
    fn a_squared_order_in_a_decay_chain_is_refused() {
        for card in [
            "generate e+ e- > t t~ NP^2==1, t > w+ b",
            "generate e+ e- > t t~, t > w+ b NP^2==1",
            "generate e+ e- > t t~, t > w+ b aEW=1",
        ] {
            assert!(
                matches!(refused(card)[..], [Unsupported::ChainSquaredOrder { .. }]),
                "{card}"
            );
        }
        assert!(check("generate t > w+ b NP^2==1").is_ok());
    }

    /// A negative squared-order value is supported under `<=` and refused under
    /// `==` and `>`.
    #[test]
    fn a_negative_squared_order_is_supported_under_le_only() {
        assert!(check("generate u u~ > u u~ QCD^2<=-1").is_ok());
        assert!(check("generate u u~ > u u~ QCD^2=-1").is_ok());
        for card in [
            "generate u u~ > u u~ QCD^2==-1",
            "generate u u~ > u u~ QCD^2>-1",
        ] {
            assert!(
                matches!(
                    refused(card)[..],
                    [Unsupported::NegativeSquaredOrder { .. }]
                ),
                "{card}"
            );
        }
    }
}

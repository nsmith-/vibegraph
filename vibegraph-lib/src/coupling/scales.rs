//! Per-event renormalisation and factorisation scales, as MadGraph chooses them.
//!
//! # Two scales, three numbers
//!
//! A run card asks for one renormalisation scale `μR` and, separately, a
//! factorisation scale *per beam*: `Source/run.inc` carries `q2fact(1)` and
//! `q2fact(2)`, and `SubProcesses/setscales.f` guards them with independent
//! `fixed_fac_scale1` / `fixed_fac_scale2` flags. [`EventScales`] therefore
//! reports three numbers, not two.
//!
//! # Where the numbers come from
//!
//! `SubProcesses/cuts.f:1220` calls `set_ren_scale` only when
//! `fixed_ren_scale` is false, and `set_fac_scale` only when at least one beam is
//! dynamic — so a fixed scale is the run card's value untouched, and in
//! particular **`scalefact` never multiplies a fixed scale**. It multiplies
//! `set_ren_scale`'s result once, and `set_fac_scale` then squares that already
//! multiplied value into `q2fact`, so a dynamic `μF` carries exactly one factor
//! too. The one exception is the clustering branch, where `reweight.f` applies it
//! itself; see [`ScaleChoice::scales`].
//!
//! `dynamical_scale_choice` 1–5 are the closed forms of `setscales.f`
//! ([`DynamicalChoice`]). Choice `0` is a user-edited Fortran function and has no
//! meaning here. The **default, `-1`, is not in that file at all**: it is the
//! clustering scale of `SubProcesses/reweight.f:551 setclscales`, which runs the
//! event through the kT clustering of `SubProcesses/cluster.f` and reads the
//! scale off the resulting 2 → 2 core. That path lives in
//! [`cluster`](super::cluster) and is reached through
//! [`ScaleChoice::cluster_scales`], which the caller supplies the process's
//! channel forests to.
//!
//! # Refusal, not fallback
//!
//! Every configuration outside the implemented set returns [`ScaleError`]. A
//! wrong scale is a smooth shift of the cross section with no other symptom, so a
//! plausible guess — `√ŝ` for an unreached branch, say — is strictly worse than a
//! stopped run.

use std::collections::HashMap;

use thiserror::Error;

use crate::coupling::cluster::graph::{ChannelSet, ColorTable, MergeTable};
use crate::coupling::cluster::kt::{mg_dot, Channel, ClusterSettings};
use crate::coupling::cluster::rewgt::{RewgtHistory, RewgtMerge, RewgtSettings};
use crate::coupling::cluster::setclscales::{
    ptclus, setclscales, setclscales_after, ClusterScales, JetMemo, ScaleRefusal, ScaleSettings,
};
use crate::helas::repr::lanewise::Mask;
use crate::helas::repr::Real;
use crate::runcard::RunCard;

/// The scales for one event: MadGraph's `scale` and `sqrt(q2fact(1:2))`.
///
/// Under MLM matching (`ickkw = 1`) MadEvent's `q2fact` holds two different
/// values in one event: the densities in `DSIG` are read at the lowered scale
/// `setclscales` leaves on its first call, and `rewgt` then restores the central
/// scale `q2bck` before `unwgt.f` writes `SCALUP` from it. [`mu_f`](Self::mu_f)
/// is the first, [`mu_f_record`](Self::mu_f_record) the second. Without matching
/// the two are the same number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EventScales {
    /// Renormalisation scale `μR`, the argument of the running coupling.
    pub mu_r: f64,
    /// Factorisation scale per beam at which the matrix element's parton
    /// densities are read, `mu_f[0]` for beam 1.
    pub mu_f: [f64; 2],
    /// Factorisation scale per beam as `q2fact` holds it when the event is
    /// written, which is what `SCALUP` reports.
    pub mu_f_record: [f64; 2],
    /// Under matching, the integration configuration the clustering chose
    /// (`igraphs(1)`), indexed from zero like the evaluator's configurations:
    /// MadEvent draws the event's colour flow and writes its mothers in it
    /// instead of in the channel the point was integrated in. `None` without
    /// matching.
    pub clustered_config: Option<usize>,
    /// The configuration the event's last clustering names first
    /// (`igraphs(1)`), indexed from zero, wherever the prescription clusters
    /// the event, matched or not; `None` where the scale is a closed form or
    /// fixed. MadEvent's `<mgrwt>` takes the event's QCD power from it
    /// (`nqcd(igraphs(1))`, `reweight.f:1276`). Under matching it is
    /// [`clustered_config`](Self::clustered_config).
    pub graph: Option<usize>,
}

impl EventScales {
    /// Scales with one factorisation scale per beam serving both the densities
    /// and the record, and no clustered configuration: every prescription
    /// without matching.
    pub(crate) fn unmatched(mu_r: f64, mu_f: [f64; 2]) -> Self {
        EventScales {
            mu_r,
            mu_f,
            mu_f_record: mu_f,
            clustered_config: None,
            graph: None,
        }
    }
}

/// MadGraph's `dynamical_scale_choice`, for the values that name a scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicalChoice {
    /// `-1`: cluster the event to a 2 → 2 core and take that core's scale.
    Clustered,
    /// `1`: total transverse energy of the final state, `Σ E_T`.
    TotalTransverseEnergy,
    /// `2`: sum of final-state transverse masses, `Σ √((E + p_z)(E − p_z))`.
    SumTransverseMass,
    /// `3`: half the sum of final-state transverse masses.
    HalfSumTransverseMass,
    /// `4`: partonic energy `√ŝ`.
    PartonicEnergy,
    /// `5`: invariant mass of the first incoming leg, for decay processes.
    DecayingMass,
    /// [`FIRST_TRANSVERSE_MASS`]: transverse mass `√((E + p_z)(E − p_z))` of the first
    /// outgoing leg, in the order of the process line.
    FirstTransverseMass,
}

/// The `dynamical_scale_choice` of [`DynamicalChoice::FirstTransverseMass`], which a run
/// card may also give as the word [`FIRST_TRANSVERSE_MASS_WORD`].
///
/// It is no value of MadGraph's, whose `setscales.f` stops on it: there the same scale is a
/// `user_dynamical_scale`, such as `validation/nlo/loop_induced/higgs_mt_scale.f`, under
/// `dynamical_scale_choice = 0`.
pub const FIRST_TRANSVERSE_MASS: i64 = 101;

/// How a run card names [`FIRST_TRANSVERSE_MASS`].
pub const FIRST_TRANSVERSE_MASS_WORD: &str = "first_transverse_mass";

impl DynamicalChoice {
    /// The run-card integer, or `None` for `0` (a user-edited Fortran function)
    /// and for values `setscales.f` stops on.
    pub(crate) fn from_i64(choice: i64) -> Option<Self> {
        match choice {
            -1 => Some(DynamicalChoice::Clustered),
            1 => Some(DynamicalChoice::TotalTransverseEnergy),
            2 => Some(DynamicalChoice::SumTransverseMass),
            3 => Some(DynamicalChoice::HalfSumTransverseMass),
            4 => Some(DynamicalChoice::PartonicEnergy),
            5 => Some(DynamicalChoice::DecayingMass),
            FIRST_TRANSVERSE_MASS => Some(DynamicalChoice::FirstTransverseMass),
            _ => None,
        }
    }

    /// The run-card integer this choice is spelled as.
    pub fn as_i64(self) -> i64 {
        match self {
            DynamicalChoice::Clustered => -1,
            DynamicalChoice::TotalTransverseEnergy => 1,
            DynamicalChoice::SumTransverseMass => 2,
            DynamicalChoice::HalfSumTransverseMass => 3,
            DynamicalChoice::PartonicEnergy => 4,
            DynamicalChoice::DecayingMass => 5,
            DynamicalChoice::FirstTransverseMass => FIRST_TRANSVERSE_MASS,
        }
    }

    /// Whether a cross section may be taken under this choice by a caller of
    /// the kind `closed` names.
    ///
    /// Choice 3 is measured per event by banked runs at both kinds of beams:
    /// `gg_to_gg_cg` at fixed beams, and `pp_to_ttx_dsc3` and `pp_to_zj_dsc3`
    /// at proton beams, the second with unequal final-state masses so that the
    /// sum over legs is pinned. Choice 4 is `√ŝ`, which at fixed beams is the
    /// collider energy, a constant of the run checkable by inspection; at
    /// hadron beams it varies per event and no run selects it. Choices 1, 2
    /// and 5 have value tests and no reference run, so a cross section under
    /// one has nothing on the other side of it. [`FIRST_TRANSVERSE_MASS`] is measured at
    /// proton beams, by the Higgs-plus-jet runs of
    /// `validation/nlo/loop_induced_sigma_reference.json`.
    fn has_oracle(self, closed: ClosedForms) -> bool {
        match closed {
            ClosedForms::FixedBeams => matches!(
                self,
                DynamicalChoice::Clustered
                    | DynamicalChoice::HalfSumTransverseMass
                    | DynamicalChoice::PartonicEnergy
            ),
            ClosedForms::HadronBeams => matches!(
                self,
                DynamicalChoice::Clustered
                    | DynamicalChoice::HalfSumTransverseMass
                    | DynamicalChoice::FirstTransverseMass
            ),
            ClosedForms::Refuse => self == DynamicalChoice::Clustered,
        }
    }
}

/// One event's kinematics, in the frame the scale is defined in.
#[derive(Clone, Copy, Debug)]
pub struct ScaleEvent<'a> {
    /// Incoming momenta `[E, px, py, pz]`, beams along ±z, in whichever
    /// longitudinal frame the caller chooses.
    ///
    /// MadEvent evaluates every prescription on the partonic-CM momenta its
    /// matrix element reads. Not every one is invariant under a longitudinal
    /// boost, so the frame matters: the transverse masses of choices 2 and 3,
    /// `√ŝ`, and the clustering's `p_T`-type measures are, but choice 1's
    /// `E_T = E·p_T/|p|` is not, and neither is the clustering, whose beam
    /// tie-break reads the sign of the merged leg's `p_z` and whose measure for a
    /// pair of massive legs reads their pseudorapidities.
    pub incoming: [[f64; 4]; 2],
    /// Outgoing momenta, matrix-element level — resonances that a Les Houches
    /// record lists as intermediate are not among them.
    pub outgoing: &'a [[f64; 4]],
}

/// The channel data the clustering path reads, alongside one event's momenta.
///
/// The cluster scale is not a function of the momenta and the process alone: the
/// merge table is selected by the integration channel's QCD order, the resonance
/// tagging reads that channel's own timelike lines, and the jet-count memo is
/// keyed on it. A caller that sampled a channel names it.
#[derive(Clone, Copy, Debug)]
pub struct ClusterInput<'a> {
    /// The process's channel forests, as
    /// [`configs`](super::cluster::configs) derives them from its diagrams.
    pub set: &'a ChannelSet,
    pub colors: &'a ColorTable,
    /// The channel being integrated, from `1`.
    pub this_config: usize,
    /// The subprocess of the group, from `1`.
    pub iproc: usize,
    /// The merge tables for `this_config`'s coupling order, when the caller
    /// keeps them. They are a function of the channel set and that order alone,
    /// so a caller clustering many events builds them once; `None` builds them
    /// from `set` on each call.
    pub tables: Option<&'a [MergeTable]>,
}

/// Which of a point's clusterings a carried jet memo belongs to.
///
/// A term's clustering is the one MadEvent makes for the event, and carries
/// `reweight.f`'s memo. A proposal's clustering only sets the scales a flavour
/// group is drawn at, so it carries a memo of its own: the lane evaluation runs
/// every proposal of a window before any of its terms, and two memos keep each
/// role's clusterings in point order at every lane width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemoRole {
    Term,
    Proposal,
}

/// The jet memos carried through one share tile, per role and per channel.
#[derive(Default)]
struct TileMemos {
    term: HashMap<MemoKey, JetMemo>,
    proposal: HashMap<MemoKey, JetMemo>,
    #[cfg(test)]
    probes: usize,
}

/// A channel of a channel set: the set's address, the subprocess and the
/// configuration. A set lives as long as the integrand that clusters with it,
/// so its address names it for the length of any tile.
type MemoKey = (usize, usize, usize);

fn memo_key(input: &ClusterInput<'_>) -> MemoKey {
    (
        std::ptr::from_ref(input.set) as usize,
        input.iproc,
        input.this_config,
    )
}

impl TileMemos {
    fn role(&mut self, role: MemoRole) -> &mut HashMap<MemoKey, JetMemo> {
        match role {
            MemoRole::Term => &mut self.term,
            MemoRole::Proposal => &mut self.proposal,
        }
    }
}

thread_local! {
    static TILE_MEMOS: std::cell::RefCell<Option<TileMemos>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `f` with jet memos that start empty and carry from one clustering of a
/// channel to the next, as MadEvent's `njetstore` carries through a job.
///
/// Outside such a scope every clustering starts from an empty memo. An
/// integration opens one per share tile ([`SHARE_TILE`](crate::vegas) points
/// of one channel, in draw order), so which point fills a channel's memo is
/// fixed by the draw alone, whatever the thread count, chunk size or lane
/// width. Scopes nest: the inner one is fresh, and the outer one is back when
/// it ends.
pub(crate) fn with_tile_memos<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(Option<TileMemos>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let outer = self.0.take();
            TILE_MEMOS.with_borrow_mut(|t| *t = outer);
        }
    }
    let _restore = Restore(TILE_MEMOS.with_borrow_mut(|t| t.replace(TileMemos::default())));
    f()
}

/// How many times this has been called in the innermost tile scope, this call
/// included; `None` outside one. A driver's test reads it at every point to see
/// which points share a scope.
#[cfg(test)]
pub(crate) fn tile_probe() -> Option<usize> {
    TILE_MEMOS.with_borrow_mut(|t| {
        t.as_mut().map(|t| {
            t.probes += 1;
            t.probes
        })
    })
}

/// The memo `role` carries for `input`'s channel: empty outside a tile scope
/// and on the channel's first clustering in the tile.
fn carried_memo(role: MemoRole, input: &ClusterInput<'_>) -> JetMemo {
    TILE_MEMOS.with_borrow_mut(|t| {
        t.as_mut()
            .and_then(|t| t.role(role).get(&memo_key(input)).copied())
            .unwrap_or_default()
    })
}

/// Keep `memo` as the one `role` carries for `input`'s channel, inside a tile
/// scope; outside one there is nothing to carry it in.
fn carry_memo(role: MemoRole, input: &ClusterInput<'_>, memo: JetMemo) {
    TILE_MEMOS.with_borrow_mut(|t| {
        if let Some(t) = t.as_mut() {
            t.role(role).insert(memo_key(input), memo);
        }
    });
}

#[derive(Debug, Error, PartialEq)]
pub enum ScaleError {
    #[error(
        "run card selects dynamical_scale_choice = {choice}: setscales.f implements 0 as a \
         user-edited Fortran function and stops on every other value (the transverse mass of \
         the first outgoing particle, sqrt(m^2 + pT^2), is first_transverse_mass here)"
    )]
    UnsupportedChoice { choice: i64 },
    #[error(
        "run card selects ickkw = {ickkw}: MadGraph admits only 0 and 1 (banner.py declares \
         ickkw with allowed = [0, 1])"
    )]
    UnsupportedMatching { ickkw: i64 },
    #[error(
        "run card selects ickkw = {ickkw}, xqcut = {xqcut} on fixed-energy beams (or a decay): \
         matching and the xqcut clustering cut are implemented for proton beams only, where a \
         point the clustering rejects is zero-weighted per term; no fixed-beam reference \
         exercises them"
    )]
    FixedBeamMatching { ickkw: i64, xqcut: f64 },
    #[error(
        "run card selects ickkw = 1 with exactly one factorisation scale fixed: reweight.f:1138 \
         then reads '.not.fixed_fac_scale1.or.fixed_fac_scale2' without the parentheses the \
         surrounding branches imply, so scalefact and q2bck are applied to one beam and not the \
         other; the combination is refused rather than reproduced"
    )]
    MatchingWithOneFixedFactorisationScale,
    #[error("scalefact must be positive, got {scalefact}")]
    NonPositiveScaleFact { scalefact: f64 },
    #[error("fixed {name} must be positive, got {value}")]
    NonPositiveFixedScale { name: &'static str, value: f64 },
    #[error(
        "dynamical_scale_choice = -1 is a clustering scale: the caller must supply the process's \
         channel forests and the integration channel through ScaleChoice::cluster_scales"
    )]
    MissingChannels,
    #[error("the event carries no cluster scale: {0:?}")]
    Clustering(ScaleRefusal),
    #[error(
        "dynamical_scale_choice = -1 with one factorisation scale fixed and the other dynamic: \
         reweight.f then fills the dynamic one from the fixed one in a way no reference run \
         exercises"
    )]
    MixedFixedFactorisationScales,
    #[error("scale choice {choice} needs at least {needs} outgoing momenta, got {got}")]
    TooFewOutgoing {
        choice: i64,
        needs: usize,
        got: usize,
    },
    #[error("scale choice {choice} gives a non-positive scale {value} on these momenta")]
    DegenerateKinematics { choice: i64, value: f64 },
    #[error(
        "run card selects dynamical_scale_choice = {choice}: of the closed forms 1-5, only 3 \
         (measured by banked runs at fixed and at proton beams) and, at fixed beams, 4 (the \
         collider energy) are evaluated; no reference run selects 1, 2 or 5, or 4 at hadron \
         beams, or 101 (first_transverse_mass) at fixed beams"
    )]
    UnhonouredScaleChoice { choice: i64 },
}

/// Which of `setscales.f`'s closed-form choices `1`–`5` a caller may take a
/// number under: the beams it runs at, each honouring the choices a banked run
/// checks there.
///
/// The formulas are transcribed and unit-tested either way; what this decides is
/// whether a *cross section* may be computed under one. A choice with no banked
/// run behind it would produce a plausible cross section with nothing on the
/// other side of it, so [`ScaleError::UnhonouredScaleChoice`] is returned
/// rather than a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosedForms {
    /// Fixed beams: choice 3, which `gg_to_gg_cg`'s banked run selects for
    /// itself and checks with a cross section, a sample and a per-event
    /// `SCALUP`, and choice 4, the collider energy there. 1, 2 and 5 are
    /// refused.
    FixedBeams,
    /// Proton beams: choice 3, checked by `pp_to_ttx_dsc3` and `pp_to_zj_dsc3`
    /// (cross sections over five seeds and the per-event `SCALUP`, `<rscale>`
    /// and `<pdfrwt>` of every banked event), and [`FIRST_TRANSVERSE_MASS`], checked by
    /// cross sections of Higgs plus jet. 1, 2, 4 and 5 are refused: `√ŝ`
    /// is no constant there, and no banked run selects any of them.
    HadronBeams,
    /// Every closed form refused, for a caller with no oracle for any.
    Refuse,
}

/// A run card's scale prescription, compiled once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleChoice {
    choice: DynamicalChoice,
    /// `Some(μR)` when `fixed_ren_scale` is set.
    fixed_ren: Option<f64>,
    /// `Some(μF)` per beam when that beam's `fixed_fac_scale` is set.
    fixed_fac: [Option<f64>; 2],
    scalefact: f64,
    /// A parton density on each beam, which is what the clustering's measures
    /// switch on and what puts the factorisation floor under that beam.
    beam_has_pdf: [bool; 2],
    /// The run-card constants the clustering itself reads.
    cluster: ClusterSettings,
    /// `xmtcentral`, the floor `setclscales` puts under the central vertex.
    xmtc: f64,
    pdfwgt: bool,
    /// `ickkw`: `1` switches MLM matching on, `0` leaves it off.
    ickkw: i64,
    /// `xqcut`, the minimum clustering scale of a vertex with a jet daughter.
    /// Positive, it is a cut applied through the clustering whether or not
    /// matching is on.
    xqcut: f64,
    /// `alpsfact`, the factor on the clustering scale at which the matched
    /// α_s reweighting evaluates each vertex's coupling; already forced to `1`
    /// under `use_syst` when the card was resolved.
    alpsfact: f64,
    /// `asrwgtflavor`, the heaviest quark flavour the matched α_s reweighting
    /// counts as a parton.
    asrwgtflavor: i64,
    /// `√stot`, the collider energy: the scale `ptclus` gives a final-state leg
    /// no jet vertex reaches.
    sqrt_stot: f64,
}

impl ScaleChoice {
    /// Compile the scale prescription from a run card.
    ///
    /// `fixed_fac_scale1` / `fixed_fac_scale2` take precedence over the older
    /// single `fixed_fac_scale`, which fills in for whichever of them the card
    /// leaves alone (`banner.py:post_set_fixed_fac_scale`). MadGraph tracks which
    /// names the card actually set; a card that sets all three inconsistently
    /// gets a warning there and the per-beam values, while the disjunction below
    /// would keep the single flag — the only combination where the two readings
    /// differ, and one MadGraph itself calls out.
    pub fn from_run_card(card: &RunCard) -> Result<Self, ScaleError> {
        Self::from_run_card_for(card, ClosedForms::Refuse)
    }

    /// [`from_run_card`](Self::from_run_card) with the caller saying whether it
    /// has an oracle for `setscales.f`'s closed-form choices.
    ///
    /// The choice is only read where a scale is derived from the event: both
    /// `scales` and `cluster_scales` short-circuit on `is_fully_fixed` before
    /// reaching it, so on a card that fixes every scale the value provably
    /// cannot change a number and refusing it would be a refusal the code cannot
    /// justify. That short-circuit is why the refusal below is conditioned on
    /// `is_fully_fixed` and not on the choice alone.
    pub fn from_run_card_for(card: &RunCard, closed: ClosedForms) -> Result<Self, ScaleError> {
        let compiled = Self::compile(card)?;
        let closed_form =
            !compiled.is_fully_fixed() && compiled.choice != DynamicalChoice::Clustered;
        let honoured = compiled.choice.has_oracle(closed);
        if closed_form && !honoured {
            return Err(ScaleError::UnhonouredScaleChoice {
                choice: compiled.choice.as_i64(),
            });
        }
        Ok(compiled)
    }

    /// The prescription a card spells, before any caller's decision about which
    /// of them it has an oracle for.
    fn compile(card: &RunCard) -> Result<Self, ScaleError> {
        let choice_int = card.int("dynamical_scale_choice");
        let choice = DynamicalChoice::from_i64(choice_int)
            .ok_or(ScaleError::UnsupportedChoice { choice: choice_int })?;

        let ickkw = card.int("ickkw");
        let xqcut = card.float("xqcut");
        if !matches!(ickkw, 0 | 1) {
            return Err(ScaleError::UnsupportedMatching { ickkw });
        }
        if (ickkw != 0 || xqcut > 0.0) && (card.lpp1 == 0 || card.lpp2 == 0) {
            return Err(ScaleError::FixedBeamMatching { ickkw, xqcut });
        }

        let scalefact = card.float("scalefact");
        if !(scalefact > 0.0) {
            return Err(ScaleError::NonPositiveScaleFact { scalefact });
        }

        let fixed_ren = card
            .fixed_ren_scale
            .then_some(card.scale)
            .map(|value| positive("scale", value))
            .transpose()?;

        let fac_flags = [
            card.fixed_fac_scale || card.get("fixed_fac_scale1").expect("known").as_bool(),
            card.fixed_fac_scale || card.get("fixed_fac_scale2").expect("known").as_bool(),
        ];
        let fac_values = [card.dsqrt_q2fact1, card.dsqrt_q2fact2];
        let names = ["dsqrt_q2fact1", "dsqrt_q2fact2"];
        let mut fixed_fac = [None, None];
        for beam in 0..2 {
            if fac_flags[beam] {
                fixed_fac[beam] = Some(positive(names[beam], fac_values[beam])?);
            }
        }

        if ickkw == 1 && fixed_fac[0].is_some() != fixed_fac[1].is_some() {
            return Err(ScaleError::MatchingWithOneFixedFactorisationScale);
        }

        let beam_has_pdf = [card.lpp1 != 0, card.lpp2 != 0];
        Ok(ScaleChoice {
            choice,
            fixed_ren,
            fixed_fac,
            scalefact,
            beam_has_pdf,
            cluster: ClusterSettings {
                hadronic: beam_has_pdf[0] || beam_has_pdf[1],
                d_parameter: card.float("d"),
                bwcutoff: card.float("bwcutoff"),
                small_width_treatment: 1e-6,
            },
            xmtc: card.float("xmtcentral"),
            pdfwgt: card.get("pdfwgt").expect("known").as_bool(),
            ickkw,
            xqcut,
            alpsfact: card.float("alpsfact"),
            asrwgtflavor: card.int("asrwgtflavor"),
            sqrt_stot: collider_energy(card),
        })
    }

    /// `ickkw`: whether MLM matching is on.
    #[cfg(test)]
    pub(crate) fn ickkw(&self) -> i64 {
        self.ickkw
    }

    /// `xqcut`, zero when the clustering cut is off.
    #[cfg(test)]
    pub(crate) fn xqcut(&self) -> f64 {
        self.xqcut
    }

    /// `alpsfact`, as the card resolved it.
    pub fn alpsfact(&self) -> f64 {
        self.alpsfact
    }

    /// `asrwgtflavor`.
    pub fn asrwgtflavor(&self) -> i64 {
        self.asrwgtflavor
    }

    /// The constants `rewgt` reads, or `None` without matching, where it
    /// returns `1` (`reweight.f:1421`).
    pub fn rewgt_settings(&self) -> Option<RewgtSettings> {
        (self.ickkw > 0).then_some(RewgtSettings {
            ickkw: self.ickkw,
            alpsfact: self.alpsfact,
            asrwgtflavor: self.asrwgtflavor,
            pdfwgt: self.pdfwgt,
        })
    }

    /// Every event is clustered, whatever the scale prescription: matching is
    /// on, or `xqcut` is a cut. `setclscales` returns before clustering only
    /// when neither holds and every scale is already set (`reweight.f:643`).
    pub(crate) fn clusters_every_event(&self) -> bool {
        self.ickkw > 0 || self.xqcut > 0.0
    }

    /// The scales are the same on every event and no event is ever rejected
    /// by the prescription, so a caller may resolve them once.
    pub(crate) fn is_constant(&self) -> bool {
        self.is_fully_fixed() && !self.clusters_every_event()
    }

    /// Whether [`cluster_scales`](Self::cluster_scales) reads its scales off
    /// [`cluster_history`](Self::cluster_history): it neither refuses the
    /// prescription outright nor returns its constant scales.
    pub(crate) fn cluster_scales_clusters(&self) -> bool {
        self.fixed_fac[0].is_some() == self.fixed_fac[1].is_some() && !self.is_constant()
    }

    /// The clustering's own run-card constants, for a caller that drives
    /// [`setclscales`](crate::coupling::cluster::setclscales::setclscales)
    /// itself.
    pub fn cluster_settings(&self) -> &ClusterSettings {
        &self.cluster
    }

    pub fn choice(&self) -> DynamicalChoice {
        self.choice
    }

    /// Each beam's factorisation scale (GeV) where the card fixes it, and `None`
    /// on a beam whose scale is read off each event. A fixed value holds on
    /// every path a scale is taken by, the clustering included.
    pub fn fixed_factorisation_scales(&self) -> [Option<f64>; 2] {
        self.fixed_fac
    }

    /// The renormalisation scale (GeV) where the card fixes it, and `None` where it is read
    /// off each event.
    pub fn fixed_renormalisation_scale(&self) -> Option<f64> {
        self.fixed_ren
    }

    pub fn scalefact(&self) -> f64 {
        self.scalefact
    }

    /// Every scale is a run-card constant, so no event kinematics are consulted.
    /// A fixed-beam run can hoist the coupling out of its integration loop on the
    /// strength of this.
    pub fn is_fully_fixed(&self) -> bool {
        self.fixed_ren.is_some() && self.fixed_fac.iter().all(Option::is_some)
    }

    /// A [`ClusterInput`] must be supplied with each event, through
    /// [`ScaleChoice::cluster_scales`].
    pub fn needs_channels(&self) -> bool {
        (self.choice == DynamicalChoice::Clustered && !self.is_fully_fixed())
            || self.clusters_every_event()
    }

    /// The scales for one event.
    ///
    /// The dynamic value is computed once and shared: `set_fac_scale` calls
    /// `set_ren_scale` for it (`setscales.f:181`), so a run with a fixed `μR` and
    /// a dynamic `μF` still evaluates the dynamical choice — the fixed value
    /// simply does not come from it.
    pub fn scales(&self, event: &ScaleEvent<'_>) -> Result<EventScales, ScaleError> {
        let lanes = self.closed_form_scales(&event.incoming, event.outgoing)?;
        if !lanes.ok {
            return Err(ScaleError::DegenerateKinematics {
                choice: self.choice.as_i64(),
                value: lanes.value,
            });
        }
        Ok(EventScales::unmatched(lanes.mu_r, lanes.mu_f))
    }

    /// [`scales`](Self::scales) per lane, for a prescription that is fixed or a
    /// closed form.
    ///
    /// The prescription is the card's, so a clustered one is refused for the
    /// whole batch ([`ScaleError::MissingChannels`]). The closed form's refusal of
    /// a non-positive value is per lane: [`LaneScales::ok`] is the lanes it
    /// accepts, and a refused lane's scales hold [`REFUSED_LANE_SCALE`] rather
    /// than the value it refused.
    pub fn closed_form_scales<F: Real>(
        &self,
        incoming: &[[F; 4]; 2],
        outgoing: &[[F; 4]],
    ) -> Result<LaneScales<F>, ScaleError> {
        let fixed = |v: Option<f64>| v.map(F::splat);
        if self.is_fully_fixed() {
            let mu_f = [
                F::splat(self.fixed_fac[0].expect("fully fixed")),
                F::splat(self.fixed_fac[1].expect("fully fixed")),
            ];
            return Ok(LaneScales {
                ok: <F::Mask as Mask>::splat(true),
                value: F::zero(),
                mu_r: F::splat(self.fixed_ren.expect("fully fixed")),
                mu_f,
            });
        }

        let (ok, value) = match self.choice {
            DynamicalChoice::Clustered => return Err(ScaleError::MissingChannels),
            other => {
                let value = closed_form_value(other, incoming, outgoing);
                // `gt_mask` is false on a NaN, so a NaN is refused with the
                // non-positive values.
                (value.gt_mask(F::zero()), value)
            }
        };
        let mu = F::splat(self.scalefact) * value;
        let mu = if ok.all() {
            mu
        } else {
            F::select(ok, mu, F::splat(REFUSED_LANE_SCALE))
        };
        Ok(LaneScales {
            ok,
            value,
            mu_r: fixed(self.fixed_ren).unwrap_or(mu),
            mu_f: [
                fixed(self.fixed_fac[0]).unwrap_or(mu),
                fixed(self.fixed_fac[1]).unwrap_or(mu),
            ],
        })
    }

    /// The scales `reweight.f`'s `setclscales` reads off the clustered event.
    ///
    /// This is the whole of `dynamical_scale_choice = -1`: the event is
    /// clustered down to a `2 → 2` core against the merge graph the channel
    /// forests imply, and the scales are read off the vertices a colour line
    /// passes through. Every branch of the two scale formulas, the two rewrites
    /// before them, and the one power of `scalefact` each of the three results
    /// carries live in
    /// [`setclscales`](crate::coupling::cluster::setclscales::setclscales); what
    /// is here is the run card's side of the call and the squared-to-linear
    /// conversion of the factorisation scales.
    ///
    /// With `xqcut > 0` or matching on, every event is clustered even where the
    /// card fixes every scale, because the clustering is also a cut; see
    /// [`cluster_history`](Self::cluster_history) for the two calls matching
    /// makes.
    ///
    /// The jet memo is MadEvent's `njetstore`: a channel's first clustering
    /// stores the jet count of the event clustered restricted to the channel,
    /// and a later event whose unrestricted count differs is clustered again
    /// restricted (`reweight.f:662-679, 985-1030`). MadEvent keeps it per job;
    /// here it lives for one share tile ([`with_tile_memos`]) and starts empty
    /// on every event outside one. Where a channel's restricted count is one
    /// value, as MadEvent's `stop 4` requires of every channel it runs, the
    /// memo's lifetime changes no scale; where it is not, an event whose count
    /// the restricted clustering cannot reach is refused with
    /// [`ScaleRefusal::JetCountUnreachable`], which stops the run.
    pub fn cluster_scales(
        &self,
        event: &ScaleEvent<'_>,
        input: &ClusterInput<'_>,
    ) -> Result<EventScales, ScaleError> {
        if self.fixed_fac[0].is_some() != self.fixed_fac[1].is_some() {
            return Err(ScaleError::MixedFixedFactorisationScales);
        }
        if self.is_constant() {
            return self.scales(event);
        }
        Ok(self.cluster_history(event, input)?.event_scales())
    }

    /// Both of MadEvent's `setclscales` calls on one event, as far as the
    /// prescription makes them.
    ///
    /// The first call (`keepq2bck = .false.`, from `update_scale_coupling`) sets
    /// `μR` and the factorisation scales the densities are read at, and — under
    /// matching — stores the central factorisation scale in `q2bck`. Under
    /// matching `rewgt` calls it a second time (`keepq2bck = .true.`,
    /// `reweight.f:1465`) with the first call's scales still set: the central
    /// vertices take those scales (`:1114-1119`), `scalefact` multiplies the
    /// factorisation scales once more (`:1138-1140`), and `q2bck` keeps the first
    /// call's value. The second call can reject the event (the factorisation
    /// floor), which zeroes its weight as the first call's rejection does. Its
    /// merge scales are what the matched reweighting reads; its clustering is the
    /// one `select_color` and `addmothers` take the configuration from.
    ///
    /// Both calls share one jet memo, as MadEvent's calls within an event do:
    /// the one a term carries ([`MemoRole::Term`]).
    pub fn cluster_history(
        &self,
        event: &ScaleEvent<'_>,
        input: &ClusterInput<'_>,
    ) -> Result<ClusterHistory, ScaleError> {
        self.cluster_history_as(event, input, MemoRole::Term)
    }

    /// The run-card constants `setclscales` branches on.
    fn scale_settings(&self) -> ScaleSettings {
        ScaleSettings {
            scalefact: self.scalefact,
            fixed_ren: self.fixed_ren.is_some(),
            fixed_fac: [self.fixed_fac[0].is_some(), self.fixed_fac[1].is_some()],
            beam_has_pdf: self.beam_has_pdf,
            ickkw: self.ickkw,
            xqcut: self.xqcut,
            xmtc: self.xmtc,
            pdfwgt: self.pdfwgt,
        }
    }

    /// [`cluster_history`](Self::cluster_history) with the memo `role` carries.
    pub(crate) fn cluster_history_as(
        &self,
        event: &ScaleEvent<'_>,
        input: &ClusterInput<'_>,
        role: MemoRole,
    ) -> Result<ClusterHistory, ScaleError> {
        let mut p: Vec<[f64; 4]> = Vec::with_capacity(input.set.n_external);
        p.extend_from_slice(&event.incoming);
        p.extend_from_slice(event.outgoing);
        if p.len() != input.set.n_external {
            return Err(ScaleError::TooFewOutgoing {
                choice: -1,
                needs: input.set.n_external - 2,
                got: event.outgoing.len(),
            });
        }
        let settings = self.scale_settings();
        let built;
        let tables = match input.tables {
            Some(tables) => tables,
            None => {
                built = input.set.merge_tables(input.this_config);
                &built
            }
        };
        let channel = Channel {
            set: input.set,
            table: &tables[input.iproc - 1],
            colors: input.colors,
            this_config: input.this_config,
            iproc: input.iproc,
        };
        let fixed_q2 = [
            self.fixed_fac[0].map(|mu| mu * mu),
            self.fixed_fac[1].map(|mu| mu * mu),
        ];
        let incoming = (
            self.fixed_ren.unwrap_or(0.0),
            [fixed_q2[0].unwrap_or(0.0), fixed_q2[1].unwrap_or(0.0)],
        );
        let memo_on_entry = carried_memo(role, input);
        let mut memo = memo_on_entry;
        let first = setclscales(
            &channel,
            &self.cluster,
            &settings,
            &p,
            &mut memo,
            false,
            &[],
            incoming,
            false,
        );
        carry_memo(role, input, memo);
        let first = first.map_err(ScaleError::Clustering)?;
        if self.ickkw == 0 {
            return Ok(ClusterHistory {
                memo_on_entry,
                memo_left: memo,
                first,
                second: None,
                q2bck: None,
                momenta: p,
                fixed_fac: self.fixed_fac,
                pdfwgt: self.pdfwgt,
                sqrt_stot: self.sqrt_stot,
            });
        }
        let q2bck = [0, 1].map(|beam| {
            fixed_q2[beam].unwrap_or_else(|| {
                first.q2central[beam]
                    .expect("under matching a dynamic beam always reaches the central assignment")
            })
        });
        // The second call starts from the memo the first left, which the first
        // either stored or already held, so it takes the first's clustering
        // instead of repeating it.
        let second = setclscales_after(&first, &channel, &settings, &p, (first.mu_r, first.q2fact))
            .map_err(ScaleError::Clustering)?;
        Ok(ClusterHistory {
            memo_on_entry,
            memo_left: memo,
            first,
            second: Some(second),
            q2bck: Some(q2bck),
            momenta: p,
            fixed_fac: self.fixed_fac,
            pdfwgt: self.pdfwgt,
            sqrt_stot: self.sqrt_stot,
        })
    }
}

/// What [`ScaleChoice::closed_form_scales`] gives per lane.
#[derive(Clone, Copy, Debug)]
pub struct LaneScales<F: Real> {
    /// The lanes whose scale the prescription accepts.
    pub ok: F::Mask,
    /// The closed form's value before `scalefact`, the value a refused lane
    /// was refused for; zero under a fully fixed prescription.
    pub value: F,
    /// Renormalisation scale `μR`; [`REFUSED_LANE_SCALE`] on a refused lane.
    pub mu_r: F,
    /// Factorisation scale per beam; [`REFUSED_LANE_SCALE`] on a refused lane.
    pub mu_f: [F; 2],
}

/// The scale a lane the closed form refused holds: finite, positive and inside
/// the running coupling's reach, so a batch that evaluates it before zeroing
/// that lane neither panics nor carries a NaN.
pub const REFUSED_LANE_SCALE: f64 = 91.188;

/// `set_ren_scale` for `dynamical_scale_choice` 1–5, before `scalefact`, per
/// lane. A non-positive value, which the prescription refuses, is returned as
/// it is.
///
/// The sums start from `-0.0`, as `f64`'s `Sum` does, so the scalar value is
/// the one `Iterator::sum` gives.
fn closed_form_value<F: Real>(
    choice: DynamicalChoice,
    incoming: &[[F; 4]; 2],
    outgoing: &[[F; 4]],
) -> F {
    let sum = |f: fn(&[F; 4]) -> F| outgoing.iter().map(f).fold(F::splat(-0.0), |a, b| a + b);
    match choice {
        DynamicalChoice::TotalTransverseEnergy => sum(transverse_energy),
        DynamicalChoice::SumTransverseMass => sum(transverse_mass),
        DynamicalChoice::HalfSumTransverseMass => sum(transverse_mass) / F::splat(2.0),
        DynamicalChoice::PartonicEnergy => {
            let total = add(&incoming[0], &incoming[1]);
            mg_dot(&total, &total).max(F::zero()).sqrt()
        }
        DynamicalChoice::DecayingMass => {
            let p = &incoming[0];
            mg_dot(p, p).max(F::zero()).sqrt()
        }
        DynamicalChoice::FirstTransverseMass => transverse_mass(&outgoing[0]),
        DynamicalChoice::Clustered => unreachable!("handled by the caller"),
    }
}

/// What [`ScaleChoice::cluster_history`] recorded of one event's clustering.
#[derive(Clone, Debug)]
pub struct ClusterHistory {
    /// The jet memo the first call was entered with, and the one it left.
    pub(crate) memo_on_entry: JetMemo,
    pub(crate) memo_left: JetMemo,
    /// The call `update_scale_coupling` makes.
    pub first: ClusterScales,
    /// The call `rewgt` makes under matching; `None` without it.
    pub second: Option<ClusterScales>,
    /// `q2bck`, the central factorisation scale per beam, squared; `None`
    /// without matching, where MadEvent never reads it.
    pub q2bck: Option<[f64; 2]>,
    /// The external momenta both calls clustered, beams first.
    pub(crate) momenta: Vec<[f64; 4]>,
    fixed_fac: [Option<f64>; 2],
    pdfwgt: bool,
    sqrt_stot: f64,
}

/// What a matched event's record reads of its clustering besides the scales:
/// the `<scales pt_clust_N>` values and the resonances `addmothers` writes.
///
/// Both come from the second `setclscales` call, the last clustering MadEvent
/// runs before `unwgt.f` writes the event: its `ptclus`, and its `isbw` table,
/// which `checkbw` fills from the integration channel's timelike propagators
/// that `cut_bw` puts on their Breit–Wigner at the clustered momenta.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchedRecord {
    /// `ptclus` per external leg, in the clustering's leg order (beams `0`).
    pub ptclus: Vec<f64>,
    /// The leg sets (bit `k` for leg `k + 1`) of the integration channel's
    /// propagators on their Breit–Wigner. `addmothers` writes a status-2 line
    /// for a propagator of the clustered configuration exactly when its leg set
    /// is one of these.
    pub on_shell: Vec<u32>,
    /// The second call's factorisation scales, GeV², per clustering beam:
    /// `q2fact` when `rewgt` seeds each beam's `<pdfrwt>` chain
    /// (`reweight.f:1475-1482`), before it restores `q2bck`.
    pub q2fact: [f64; 2],
    /// The second call's `μR`, which `<rscale>` writes (`s_scale`,
    /// `reweight.f:1275`).
    pub mu_r: f64,
}

impl ClusterHistory {
    /// Whether a term in `input`'s channel may take this history, a proposal's
    /// of the same event in the same channel, instead of clustering again. It
    /// may where the term's carried memo is the one the proposal was entered
    /// with: the clustering is a function of the event and the memo, so the
    /// term's would be this one. The term's memo then becomes the one the
    /// proposal left.
    pub(crate) fn carries_into_term(&self, input: &ClusterInput<'_>) -> bool {
        if carried_memo(MemoRole::Term, input) != self.memo_on_entry {
            return false;
        }
        carry_memo(MemoRole::Term, input, self.memo_left);
        true
    }

    /// What `rewgt` reads of this event: the second call's clustering and scales,
    /// `q2bck`, and the first call's `μR`. `None` without matching, where
    /// `rewgt` returns `1` before reading anything.
    pub fn rewgt_history(&self) -> Option<RewgtHistory> {
        let (Some(second), Some(q2bck)) = (&self.second, self.q2bck) else {
            return None;
        };
        let n_external = self.momenta.len();
        let mut pdg = vec![0i64; 1usize << n_external];
        for line in &second.lines {
            pdg[line.mask as usize] = line.pdg;
        }
        Some(RewgtHistory {
            n_external,
            merges: second
                .clustering
                .merges
                .iter()
                .map(|m| RewgtMerge {
                    daughters: m.daughters,
                    mother: m.mother,
                    z: m.z,
                })
                .collect(),
            pt2: second.pt2.clone(),
            jlast: second.jlast,
            iqjets: second.iqjets.clone(),
            pdg,
            q2bck,
            mu_r: self.first.mu_r,
            momenta: self.momenta.clone(),
        })
    }

    /// The record fields of a matched event, `None` without matching, where
    /// MadEvent writes neither.
    pub fn matched_record(&self, colors: &ColorTable) -> Option<MatchedRecord> {
        let second = self.second.as_ref()?;
        Some(MatchedRecord {
            ptclus: ptclus(second, colors, self.sqrt_stot),
            on_shell: second
                .clustering
                .tagged
                .iter()
                .map(|&(mask, _)| mask)
                .collect(),
            q2fact: second.q2fact,
            mu_r: second.mu_r,
        })
    }

    /// The scales the matrix element and the event record read.
    ///
    /// `μR` and the densities' factorisation scales are the first call's. The
    /// record's are `q2fact` as `unwgt.f` finds it: `rewgt` restores `q2bck`
    /// when `pdfwgt` is set (`reweight.f:1789-1791`) and otherwise leaves the
    /// second call's value. A fixed beam reports the card's value throughout.
    pub fn event_scales(&self) -> EventScales {
        let first = &self.first;
        let mu_f = [0, 1].map(|beam| first.q2fact[beam].sqrt());
        let (Some(second), Some(q2bck)) = (&self.second, self.q2bck) else {
            return EventScales {
                graph: Some(first.clustering.graphs[0] - 1),
                ..EventScales::unmatched(first.mu_r, mu_f)
            };
        };
        let recorded = if self.pdfwgt { q2bck } else { second.q2fact };
        let graph = second.clustering.graphs[0] - 1;
        EventScales {
            mu_r: first.mu_r,
            mu_f: [0, 1].map(|beam| self.fixed_fac[beam].unwrap_or(mu_f[beam])),
            mu_f_record: [0, 1]
                .map(|beam| self.fixed_fac[beam].unwrap_or_else(|| recorded[beam].sqrt())),
            clustered_config: Some(graph),
            graph: Some(graph),
        }
    }
}

/// `√stot` as `genps.f:653-676` sets it for proton beams: the invariant mass
/// of two beams of mass `0.938`. At equal beams the mass cancels analytically,
/// `stot = 4 E₁ E₂`, but not in floating point; at unequal beams it does not
/// cancel, `stot = 4 E₁ E₂ − m² (√r − 1/√r)² + O(m⁴/E²)` with `r = E₁/E₂`
/// (a relative `−2.0e-9` in `stot` at 6500 × 4000). This is the formula's own
/// value, which is what MadGraph records. Only proton
/// beams reach the clustering scale's record fields (matching refuses fixed
/// beams), so any other beam is taken as massless.
fn collider_energy(card: &RunCard) -> f64 {
    let mass = |lpp: i64| {
        if matches!(lpp.abs(), 1 | 2) {
            0.938
        } else {
            0.0
        }
    };
    let (m1, m2) = (mass(card.lpp1), mass(card.lpp2));
    let (e1, e2) = (card.ebeam1.max(m1), card.ebeam2.max(m2));
    let p1 = (e1 * e1 - m1 * m1).max(0.0).sqrt();
    let p2 = -(e2 * e2 - m2 * m2).max(0.0).sqrt();
    (m1 * m1 + m2 * m2 + 2.0 * (e1 * e2 - p1 * p2)).sqrt()
}

fn positive(name: &'static str, value: f64) -> Result<f64, ScaleError> {
    if value > 0.0 {
        Ok(value)
    } else {
        Err(ScaleError::NonPositiveFixedScale { name, value })
    }
}

/// `et` (`Source/kin_functions.f:186`): `E · p_T / |p⃗|`, zero for a leg with no
/// transverse momentum.
fn transverse_energy<F: Real>(p: &[F; 4]) -> F {
    let pt = (p[1] * p[1] + p[2] * p[2]).sqrt();
    let moving = pt.gt_mask(F::zero());
    if !moving.any() {
        return F::zero();
    }
    F::select(
        moving,
        p[0] * pt / (pt * pt + p[3] * p[3]).sqrt(),
        F::zero(),
    )
}

/// `√((E + p_z)(E − p_z))`, spelled as `setscales.f` spells it: the factored form
/// keeps the cancellation out of the difference of squares.
fn transverse_mass<F: Real>(p: &[F; 4]) -> F {
    ((p[0] + p[3]) * (p[0] - p[3])).max(F::zero()).sqrt()
}

fn add<F: Real>(a: &[F; 4], b: &[F; 4]) -> [F; 4] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}

/// The straight-line kinematic helpers on a four-lane pack whose lanes all
/// differ, against each lane's `f64` evaluation, bit for bit.
#[cfg(test)]
mod lane_tests {
    use super::*;
    use crate::helas::eval::LaneField;

    #[test]
    fn transverse_mass_and_sum_lanes_match_scalar() {
        let p: [[f64; 4]; 4] = [
            [91.0, 12.5, -3.25, 40.0],
            [250.0, -70.0, 31.0, -199.5],
            [7.5, 0.25, 0.5, 7.6],
            [1300.0, 410.0, -380.0, 1100.0],
        ];
        let q: [[f64; 4]; 4] = std::array::from_fn(|k| p[(k + 1) % 4].map(|c| 0.75 * c));
        let pack = |v: &[[f64; 4]; 4]| -> [LaneField<4>; 4] {
            std::array::from_fn(|c| LaneField::from_array(std::array::from_fn(|k| v[k][c])))
        };
        let (lp, lq) = (pack(&p), pack(&q));
        let mt = transverse_mass(&lp).to_array();
        let sum = add(&lp, &lq).map(LaneField::to_array);
        for k in 0..4 {
            assert_eq!(
                mt[k].to_bits(),
                transverse_mass(&p[k]).to_bits(),
                "transverse mass, lane {k}"
            );
            let want = add(&p[k], &q[k]);
            for c in 0..4 {
                assert_eq!(
                    sum[c][k].to_bits(),
                    want[c].to_bits(),
                    "sum component {c}, lane {k}"
                );
            }
        }
    }

    /// Choice 1's `E_T` per lane, with a lane on the beam axis (no transverse
    /// momentum, so `0`) and a lane at rest beside lanes that move.
    #[test]
    fn transverse_energy_lanes_match_scalar() {
        let packs: [[[f64; 4]; 4]; 2] = [
            [
                [91.0, 12.5, -3.25, 40.0],
                [250.0, 0.0, 0.0, -249.0],
                [7.5, 0.25, 0.5, 7.4],
                [1300.0, 410.0, -380.0, 1100.0],
            ],
            [
                [5.0, 0.0, 0.0, 0.0],
                [5.0, 0.0, 0.0, 3.0],
                [5.0, -3.0, 0.0, 0.0],
                [5.0, 0.0, 1e-170, 4.0],
            ],
        ];
        for p in packs {
            let lp: [LaneField<4>; 4] =
                std::array::from_fn(|c| LaneField::from_array(std::array::from_fn(|k| p[k][c])));
            let got = transverse_energy(&lp).to_array();
            for k in 0..4 {
                assert_eq!(
                    got[k].to_bits(),
                    transverse_energy(&p[k]).to_bits(),
                    "lane {k}: {:?}",
                    p[k]
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coupling::cluster::configs::derive_channels;
    use crate::coupling::cluster::graph::MergeTablesByOrder;
    use crate::coupling::cluster::setclscales::MufBranch;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::ufo::particles::ParticleId;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::EvaluatedModel;

    fn card(extra: &str) -> RunCard {
        RunCard::parse(extra).expect("run card")
    }

    /// MadGraph's default beams are protons; the fixed-beam cases below have to
    /// say so, since the clustering's measures switch on it.
    fn partonic_card(extra: &str) -> RunCard {
        card(&format!("0 = lpp1\n0 = lpp2\n{extra}"))
    }

    fn event(outgoing: &[[f64; 4]]) -> ScaleEvent<'_> {
        ScaleEvent {
            incoming: [[250.0, 0.0, 0.0, 250.0], [250.0, 0.0, 0.0, -250.0]],
            outgoing,
        }
    }

    /// The channel forests and colour table of a fully concrete process, which
    /// is what the clustering branch has to be handed.
    struct Process {
        derived: crate::coupling::cluster::configs::DerivedChannels,
        colors: ColorTable,
    }

    fn process(spec: &str) -> Process {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(&format!("generate {spec}"), &ParsingOptions::default())
            .expect("proc card parses");
        let sets = generate_from_proc_card(&parsed, model.as_ref()).expect("enumerate");
        let set = sets
            .iter()
            .find(|s| !s.diagrams.is_empty())
            .expect("a non-empty subprocess");
        let externals: Vec<ParticleId> = set
            .particles_in
            .iter()
            .chain(set.particles_out.iter())
            .map(|name| model.particle_id(name).expect("external in model"))
            .collect();
        Process {
            derived: derive_channels(
                &set.diagrams,
                &externals,
                set.particles_in.len(),
                model.as_ref(),
                &evaluated,
            )
            .expect("channel forests"),
            colors: ColorTable::new(
                model
                    .particles
                    .values()
                    .map(|p| (p.pdg_code, p.color))
                    .collect::<Vec<(i64, i32)>>(),
                4,
            ),
        }
    }

    impl Process {
        fn input(&self, config: usize) -> ClusterInput<'_> {
            ClusterInput {
                set: &self.derived.set,
                colors: &self.colors,
                this_config: config,
                iproc: 1,
                tables: None,
            }
        }
    }

    /// On the processes the clustering actually runs on, the hoisted tables are
    /// the ones the per-event build produces, channel by channel.
    ///
    /// The keying itself — one table set per coupling order rather than per
    /// channel — is pinned in `graph.rs` on a set that carries two orders; every
    /// process here carries one, which is the common case and not the
    /// interesting one.
    #[test]
    fn hoisted_merge_tables_reproduce_the_per_event_build() {
        for spec in [
            "u u~ > u u~",
            "e+ e- > e+ e-",
            "g g > g g",
            "u u~ > e+ e- g",
        ] {
            let proc = process(spec);
            let set = &proc.derived.set;
            let hoisted = MergeTablesByOrder::build(set);
            for config in 1..=set.configs.len() {
                assert_eq!(
                    hoisted.of(config),
                    set.merge_tables(config).as_slice(),
                    "{spec} channel {config}"
                );
            }
        }
    }

    /// The cluster scales themselves are unmoved by where the tables came from.
    #[test]
    fn the_hoisted_tables_leave_the_cluster_scale_alone() {
        let choice = ScaleChoice::from_run_card(&partonic_card("")).expect("compiled");
        let out = [[250.0, 30.0, 0.0, -100.0], [250.0, -30.0, 0.0, 100.0]];
        let quarks = process("u u~ > u u~");
        let hoisted = MergeTablesByOrder::build(&quarks.derived.set);
        for config in 1..=quarks.derived.set.configs.len() {
            let mut input = quarks.input(config);
            let built = choice.cluster_scales(&event(&out), &input);
            input.tables = Some(hoisted.of(config));
            assert_eq!(choice.cluster_scales(&event(&out), &input), built);
        }
    }

    /// A fixed scale is the card's value, and `scalefact` does not touch it —
    /// `cuts.f` never calls `set_ren_scale` on that path.
    #[test]
    fn scalefact_leaves_fixed_scales_alone() {
        let choice = ScaleChoice::from_run_card(&card(
            "True = fixed_ren_scale\nTrue = fixed_fac_scale\n\
             80.0 = scale\n70.0 = dsqrt_q2fact1\n60.0 = dsqrt_q2fact2\n2.0 = scalefact\n",
        ))
        .expect("compiled");
        assert!(choice.is_fully_fixed());
        assert!(!choice.needs_channels());
        let out = [[125.0, 10.0, 0.0, 124.0], [125.0, -10.0, 0.0, -124.0]];
        let scales = choice.scales(&event(&out)).expect("scales");
        assert_eq!(scales.mu_r, 80.0);
        assert_eq!(scales.mu_f, [70.0, 60.0]);
    }

    /// `scalefact` multiplies a dynamic scale exactly once, and the factorisation
    /// scale inherits it through `tempscale**2` rather than picking up a second.
    ///
    /// Built through [`ScaleChoice::compile`] because `from_run_card` refuses a
    /// closed-form choice on a card that does not fix every scale; this pins the
    /// transcribed arithmetic, not a reachable configuration.
    #[test]
    fn scalefact_multiplies_a_dynamic_scale_once() {
        let choice = ScaleChoice::compile(&card("3 = dynamical_scale_choice\n2.0 = scalefact"))
            .expect("compiled");
        let out = [[125.0, 0.0, 0.0, 0.0], [125.0, 0.0, 0.0, 0.0]];
        let scales = choice.scales(&event(&out)).expect("scales");
        assert_eq!(scales.mu_r, 2.0 * 125.0);
        assert_eq!(scales.mu_f, [250.0, 250.0]);
    }

    /// A fixed `μR` with a dynamic `μF`: `set_fac_scale` calls `set_ren_scale`
    /// for its own value regardless of `fixed_ren_scale`.
    ///
    /// Built through [`ScaleChoice::compile`] for the same reason as the test
    /// above — a card selecting choice 4 without fixing every scale is refused.
    #[test]
    fn a_fixed_renormalisation_scale_leaves_the_factorisation_scale_dynamic() {
        let choice = ScaleChoice::compile(&card(
            "True = fixed_ren_scale\n91.188 = scale\n4 = dynamical_scale_choice\n",
        ))
        .expect("compiled");
        let out = [[250.0, 0.0, 0.0, 0.0], [250.0, 0.0, 0.0, 0.0]];
        let scales = choice.scales(&event(&out)).expect("scales");
        assert_eq!(scales.mu_r, 91.188);
        assert_eq!(scales.mu_f, [500.0, 500.0]);
    }

    /// The closed-form scale choices are refused for a caller that has no oracle
    /// for them, and only where they would be read.
    ///
    /// A prescription with no reference run behind it produces a plausible,
    /// smooth, wrong cross section with nothing to notice it by, so it is named
    /// rather than approximated. [`ClosedForms::FixedBeams`] compiles choice 3
    /// (`gg_to_gg_cg`'s banked run measures it per event) and choice 4 (the
    /// collider energy there); [`ClosedForms::HadronBeams`] compiles choice 3
    /// (`pp_to_ttx_dsc3` and `pp_to_zj_dsc3`) and the transverse mass of the
    /// first outgoing leg; both refuse 1, 2 and 5,
    /// which rest on this module's value tests alone, and
    /// [`ClosedForms::Refuse`] refuses all five.
    ///
    /// The `fully_fixed` half is the accuracy of the gate, not leniency: both
    /// scale entry points short-circuit on `is_fully_fixed` before the choice is
    /// read, so there the value cannot reach a number and refusing it would be a
    /// refusal the code cannot justify.
    #[test]
    fn an_unhonoured_scale_choice_is_refused() {
        for choice in [1, 2, 3, 4, 5, FIRST_TRANSVERSE_MASS] {
            let text = format!("{choice} = dynamical_scale_choice");
            assert_eq!(
                ScaleChoice::from_run_card(&card(&text)),
                Err(ScaleError::UnhonouredScaleChoice { choice }),
                "choice {choice} on a dynamical card"
            );
            // The same card at fixed and at hadron beams: compiled to the
            // card's own choice where an oracle stands behind it, refused where
            // none does.
            for (closed, honoured_choices) in [
                (ClosedForms::FixedBeams, &[3, 4][..]),
                (ClosedForms::HadronBeams, &[3, FIRST_TRANSVERSE_MASS][..]),
            ] {
                let compiled = ScaleChoice::from_run_card_for(&card(&text), closed);
                if honoured_choices.contains(&choice) {
                    let honoured = compiled
                        .unwrap_or_else(|e| panic!("choice {choice} honoured at {closed:?}: {e}"));
                    assert_eq!(honoured.choice().as_i64(), choice);
                    assert!(
                        !honoured.needs_channels(),
                        "a closed form reads no channels"
                    );
                } else {
                    assert_eq!(
                        compiled,
                        Err(ScaleError::UnhonouredScaleChoice { choice }),
                        "choice {choice} at {closed:?}"
                    );
                }
            }

            // The same choice where every scale is a run-card constant is
            // accepted, and yields those constants.
            let fixed = format!(
                "{choice} = dynamical_scale_choice\nTrue = fixed_ren_scale\n80.0 = scale\n\
                 True = fixed_fac_scale\n70.0 = dsqrt_q2fact1\n60.0 = dsqrt_q2fact2\n"
            );
            let compiled = ScaleChoice::from_run_card(&card(&fixed))
                .unwrap_or_else(|e| panic!("choice {choice} on a fully fixed card: {e}"));
            assert!(compiled.is_fully_fixed());
            let out = [[125.0, 10.0, 0.0, 124.0], [125.0, -10.0, 0.0, -124.0]];
            let scales = compiled.scales(&event(&out)).expect("scales");
            assert_eq!(scales.mu_r, 80.0);
            assert_eq!(scales.mu_f, [70.0, 60.0]);
        }

        // The clustered default is never touched by the gate.
        assert_eq!(
            ScaleChoice::from_run_card(&card("-1 = dynamical_scale_choice"))
                .expect("the clustering default is honoured")
                .choice(),
            DynamicalChoice::Clustered
        );
        assert_eq!(
            ScaleChoice::from_run_card(&card(""))
                .expect("an empty card is the clustering default")
                .choice(),
            DynamicalChoice::Clustered
        );
    }

    /// Two outgoing legs whose transverse energy, transverse mass and transverse
    /// momentum all differ: `[14, 3, 4, 12]` (`m² = 27`, `p_T = 5`) and
    /// `[13, −3, −4, 0]` (`m² = 144`), so a closed form reading the wrong one of
    /// the three moves its value.
    const CLOSED_FORM_LEGS: [[f64; 4]; 2] = [[14.0, 3.0, 4.0, 12.0], [13.0, -3.0, -4.0, 0.0]];

    /// The prescription a fixed-beam card compiles to, before the decision on
    /// which closed forms are honoured: the value tests pin every transcription,
    /// the refused ones included.
    fn compiled(choice: i64) -> ScaleChoice {
        ScaleChoice::compile(&partonic_card(&format!(
            "{choice} = dynamical_scale_choice"
        )))
        .unwrap_or_else(|e| panic!("choice {choice} compiled: {e}"))
    }

    fn assert_dynamic(scales: EventScales, expected: f64, what: &str) {
        assert!(
            (scales.mu_r / expected - 1.0).abs() < 1e-14,
            "{what}: mu_r = {}, expected {expected}",
            scales.mu_r
        );
        assert_eq!(scales.mu_f, [scales.mu_r, scales.mu_r], "{what}: mu_f");
    }

    /// [`ScaleChoice::closed_form_scales`] on four-lane packs, against
    /// [`ScaleChoice::scales`] on each lane's point, for every closed form, a
    /// `scalefact`, a fixed `μR` beside a dynamic `μF`, and a fully fixed card.
    /// Each choice's pack holds a lane the closed form refuses: that lane's mask
    /// is clear, its value is the one the scalar refusal reports, and its scales
    /// are the finite filler.
    #[test]
    fn closed_form_scales_per_lane_are_the_scalar_scales() {
        use crate::helas::eval::LaneField;
        use crate::helas::repr::lanewise::Lanewise;
        type L = LaneField<4>;

        let beam = |e1: f64, e2: f64| [[e1, 0.0, 0.0, e1], [e2, 0.0, 0.0, -e2]];
        // The incoming pair and two outgoing legs, per lane.
        type Point = ([[f64; 4]; 2], [[f64; 4]; 2]);
        let points: [Point; 4] = [
            (beam(250.0, 250.0), CLOSED_FORM_LEGS),
            (
                [[200.0, 0.0, 0.0, 100.0], [90.0, 0.0, 0.0, -40.0]],
                [[120.0, 30.0, -50.0, 100.0], [170.0, -30.0, 50.0, -60.0]],
            ),
            // At rest: no transverse energy, and an incoming pair with no mass.
            (
                [[0.0; 4], [0.0; 4]],
                [[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]],
            ),
            (
                beam(6500.0, 30.0),
                [[900.0, 400.0, 0.0, 800.0], [5630.0, -400.0, 0.0, 5000.0]],
            ),
        ];
        let pack = |f: &dyn Fn(usize) -> [f64; 4]| -> [L; 4] {
            std::array::from_fn(|c| L::from_array(std::array::from_fn(|k| f(k)[c])))
        };
        let incoming = [pack(&|k| points[k].0[0]), pack(&|k| points[k].0[1])];
        let outgoing = [pack(&|k| points[k].1[0]), pack(&|k| points[k].1[1])];

        let cards = [
            "1 = dynamical_scale_choice",
            "2 = dynamical_scale_choice",
            "3 = dynamical_scale_choice\n0.5 = scalefact",
            "4 = dynamical_scale_choice",
            "5 = dynamical_scale_choice",
            "3 = dynamical_scale_choice\nTrue = fixed_ren_scale\n80.0 = scale",
            "True = fixed_ren_scale\nTrue = fixed_fac_scale\n80.0 = scale\n60.0 = dsqrt_q2fact1\n70.0 = dsqrt_q2fact2",
        ];
        let mut refused = 0;
        for text in cards {
            let choice = ScaleChoice::compile(&partonic_card(text))
                .unwrap_or_else(|e| panic!("{text}: {e}"));
            let got = choice
                .closed_form_scales(&incoming, &outgoing)
                .expect("closed form");
            for (k, (inc, out)) in points.iter().enumerate() {
                let event = ScaleEvent {
                    incoming: *inc,
                    outgoing: out,
                };
                let what = format!("{text:?}, lane {k}");
                match choice.scales(&event) {
                    Ok(want) => {
                        assert!(got.ok.lane(k), "{what}: accepted");
                        assert_eq!(
                            got.mu_r.lane(k).to_bits(),
                            want.mu_r.to_bits(),
                            "{what}: mu_r"
                        );
                        for b in 0..2 {
                            assert_eq!(
                                got.mu_f[b].lane(k).to_bits(),
                                want.mu_f[b].to_bits(),
                                "{what}: mu_f[{b}]"
                            );
                        }
                    }
                    Err(ScaleError::DegenerateKinematics { value, .. }) => {
                        refused += 1;
                        assert!(!got.ok.lane(k), "{what}: refused");
                        assert_eq!(
                            got.value.lane(k).to_bits(),
                            value.to_bits(),
                            "{what}: value"
                        );
                        for mu in [got.mu_r, got.mu_f[0], got.mu_f[1]] {
                            let mu = mu.lane(k);
                            assert!(
                                mu == REFUSED_LANE_SCALE || mu == 80.0,
                                "{what}: a refused lane's scale is the filler or the fixed one, got {mu}"
                            );
                            assert!(mu.is_finite() && mu > 0.0, "{what}: filler {mu}");
                        }
                    }
                    Err(other) => panic!("{what}: {other}"),
                }
            }
        }
        assert!(
            refused >= 5,
            "every closed form must refuse a lane, {refused} did"
        );
    }

    /// Choice 1, `setscales.f`'s total transverse energy `Σ et(p)`, with
    /// `kin_functions.f`'s `et = E·p_T/|p|`: `14·5/13 + 13`.
    #[test]
    fn choice_1_is_the_summed_transverse_energy() {
        let scales = compiled(1)
            .scales(&event(&CLOSED_FORM_LEGS))
            .expect("scales");
        assert_dynamic(scales, 70.0 / 13.0 + 13.0, "choice 1");
    }

    /// Choice 2, the summed transverse mass `Σ √((E + p_z)(E − p_z))`, not halved:
    /// `√52 + 13`.
    #[test]
    fn choice_2_is_the_summed_transverse_mass() {
        let scales = compiled(2)
            .scales(&event(&CLOSED_FORM_LEGS))
            .expect("scales");
        assert_dynamic(scales, 52f64.sqrt() + 13.0, "choice 2");
    }

    /// [`FIRST_TRANSVERSE_MASS`], by its word as by its number: the transverse mass
    /// `√(m² + p_T²)` of the first leg alone, `√52`.
    #[test]
    fn the_first_transverse_mass_is_that_of_the_first_outgoing_leg() {
        let by_number = compiled(FIRST_TRANSVERSE_MASS);
        let by_word = ScaleChoice::compile(&partonic_card(
            "first_transverse_mass = dynamical_scale_choice",
        ))
        .expect("the word is read");
        assert_eq!(by_number, by_word);
        assert_eq!(by_word.choice(), DynamicalChoice::FirstTransverseMass);
        let scales = by_word.scales(&event(&CLOSED_FORM_LEGS)).expect("scales");
        assert_dynamic(scales, 52f64.sqrt(), "the first transverse mass");
        assert!((52f64.sqrt() - (27f64 + 25.0).sqrt()).abs() < 1e-15);
    }

    /// Choice 5, the invariant mass of the first incoming leg, read off a moving
    /// one: `[√(175² + 100²), 0, 0, 100]` is `175`, while the second incoming
    /// slot holds a different mass the choice must not read.
    #[test]
    fn choice_5_is_the_first_incoming_legs_mass() {
        let event = ScaleEvent {
            incoming: [
                [(175f64.powi(2) + 100f64.powi(2)).sqrt(), 0.0, 0.0, 100.0],
                [50.0, 0.0, 0.0, 0.0],
            ],
            outgoing: &CLOSED_FORM_LEGS,
        };
        let scales = compiled(5).scales(&event).expect("scales");
        assert!(
            (scales.mu_r / 175.0 - 1.0).abs() < 1e-12,
            "choice 5: mu_r = {}",
            scales.mu_r
        );
        assert_eq!(scales.mu_f, [scales.mu_r, scales.mu_r], "choice 5: mu_f");
    }

    /// The unimplemented choices are named, not approximated.
    #[test]
    fn unsupported_choices_are_refused() {
        for choice in [0, 6, -2] {
            let text = format!("{choice} = dynamical_scale_choice");
            assert_eq!(
                ScaleChoice::from_run_card(&card(&text)),
                Err(ScaleError::UnsupportedChoice { choice })
            );
        }
    }

    /// `u ū → e⁺ e⁻ g` in the lab at `√ŝ = 200` GeV, the gluon at transverse
    /// momentum `pt_g` along x and central, the pair recoiling against it.
    fn llj_event(pt_g: f64) -> ([[f64; 4]; 2], Vec<[f64; 4]>) {
        let e_pair = 200.0 - pt_g;
        let half = e_pair / 2.0;
        let py = (half * half - (pt_g / 2.0) * (pt_g / 2.0)).sqrt();
        (
            [[100.0, 0.0, 0.0, 100.0], [100.0, 0.0, 0.0, -100.0]],
            vec![
                [half, -pt_g / 2.0, py, 0.0],
                [half, -pt_g / 2.0, -py, 0.0],
                [pt_g, pt_g, 0.0, 0.0],
            ],
        )
    }

    /// The run-card side of matching: `ickkw ∈ {0, 1}` at proton beams, and the
    /// three refusals around it.
    #[test]
    fn matching_cards_compile_or_are_refused_by_name() {
        let matched = ScaleChoice::from_run_card(&card(
            "1 = ickkw
20 = xqcut",
        ))
        .expect("ickkw = 1 compiles at proton beams");
        assert_eq!(matched.ickkw(), 1);
        assert_eq!(matched.xqcut(), 20.0);
        assert!(matched.clusters_every_event() && matched.needs_channels());

        // `ickkw = 2` never reaches the prescription: the card itself is refused.
        assert!(matches!(
            RunCard::parse("2 = ickkw"),
            Err(crate::runcard::RunCardError::UnsupportedIckkw { ickkw: 2 })
        ));

        for text in ["1 = ickkw", "20 = xqcut"] {
            let refused =
                ScaleChoice::from_run_card_for(&partonic_card(text), ClosedForms::FixedBeams);
            assert!(
                matches!(refused, Err(ScaleError::FixedBeamMatching { .. })),
                "{text} at fixed beams: {refused:?}"
            );
        }

        let one_fixed = "True = fixed_fac_scale1\n30.0 = dsqrt_q2fact1\n";
        assert_eq!(
            ScaleChoice::from_run_card(&card(&format!("{one_fixed}1 = ickkw\n"))),
            Err(ScaleError::MatchingWithOneFixedFactorisationScale)
        );
        // Without matching the same card compiles, and is refused per event by
        // the clustering instead.
        assert!(ScaleChoice::from_run_card(&card(one_fixed)).is_ok());
    }

    /// `xqcut` is a cut applied through the clustering, so a card fixing every
    /// scale still clusters every event once it is set.
    #[test]
    fn xqcut_clusters_a_fully_fixed_card() {
        let fixed = "True = fixed_ren_scale\nTrue = fixed_fac_scale\n91.188 = scale\n\
                     91.188 = dsqrt_q2fact1\n91.188 = dsqrt_q2fact2\n";
        let plain = ScaleChoice::from_run_card(&card(fixed)).expect("compiled");
        assert!(plain.is_constant() && !plain.needs_channels());
        let cut =
            ScaleChoice::from_run_card(&card(&format!("{fixed}30 = xqcut\n"))).expect("compiled");
        assert!(cut.is_fully_fixed());
        assert!(!cut.is_constant());
        assert!(cut.needs_channels());

        let proc = process("u u~ > e+ e- g");
        let (incoming, outgoing) = llj_event(40.0);
        let ev = ScaleEvent {
            incoming,
            outgoing: &outgoing,
        };
        let passed = cut
            .cluster_scales(&ev, &proc.input(1))
            .expect("above xqcut");
        // The scales are the card's; the clustering's graph is kept.
        assert_eq!(
            EventScales {
                graph: None,
                ..passed
            },
            EventScales::unmatched(91.188, [91.188, 91.188])
        );
        assert!(passed.graph.is_some());
        let (incoming, outgoing) = llj_event(20.0);
        let soft = ScaleEvent {
            incoming,
            outgoing: &outgoing,
        };
        assert_eq!(
            cut.cluster_scales(&soft, &proc.input(1)),
            Err(ScaleError::Clustering(ScaleRefusal::JetCut))
        );
        // The same event without the cut is ordinary.
        assert!(plain.scales(&soft).is_ok());
    }

    /// A `pdfwgt` switched off behind `# hidden_parameter` reaches the scale
    /// setup, as it does when written without the comment.
    #[test]
    fn hidden_pdfwgt_line_reaches_the_scale_setup() {
        let on = ScaleChoice::compile(&card("")).expect("compiled");
        let hidden =
            ScaleChoice::compile(&card("False = pdfwgt # hidden_parameter\n")).expect("compiled");
        let plain = ScaleChoice::compile(&card("False = pdfwgt")).expect("compiled");
        assert!(on.pdfwgt);
        assert!(!hidden.pdfwgt);
        assert!(!plain.pdfwgt);
    }

    /// Without matching, the record's factorisation scale is the densities' and
    /// no configuration is carried, on every channel and every branch the
    /// processes below reach: this is what keeps `SCALUP`, the colour draw and so
    /// every existing event file where they were.
    #[test]
    fn without_matching_the_record_scale_is_the_density_scale() {
        let cards = [
            card(""),
            card("2.0 = scalefact"),
            card("False = pdfwgt"),
            card("30 = xqcut"),
            card("True = fixed_ren_scale\n80.0 = scale\n"),
            partonic_card(""),
        ];
        for spec in ["u u~ > e+ e- g", "u u~ > u u~", "g g > g g"] {
            let proc = process(spec);
            for c in &cards {
                let choice = ScaleChoice::compile(c).expect("compiled");
                for pt in [35.0, 60.0, 90.0] {
                    let (incoming, outgoing) = if spec == "u u~ > e+ e- g" {
                        llj_event(pt)
                    } else {
                        (
                            [[100.0, 0.0, 0.0, 100.0], [100.0, 0.0, 0.0, -100.0]],
                            vec![
                                [100.0, pt, 0.0, (1e4 - pt * pt).sqrt()],
                                [100.0, -pt, 0.0, -(1e4 - pt * pt).sqrt()],
                            ],
                        )
                    };
                    let ev = ScaleEvent {
                        incoming,
                        outgoing: &outgoing,
                    };
                    for config in 1..=proc.derived.set.configs.len() {
                        let Ok(scales) = choice.cluster_scales(&ev, &proc.input(config)) else {
                            continue;
                        };
                        assert_eq!(scales.mu_f_record, scales.mu_f, "{spec} {c:?}");
                        assert_eq!(scales.clustered_config, None);
                        let history = choice.cluster_history(&ev, &proc.input(config));
                        if let Ok(history) = history {
                            assert!(history.second.is_none() && history.q2bck.is_none());
                        }
                    }
                }
            }
        }
    }

    /// Matching's two `setclscales` calls on one clustered event, checked
    /// arithmetically against the first call's own merge scales.
    ///
    /// The first call lowers each beam's density scale to the first vertex's
    /// scale where that is below the central one (`reweight.f:1195-1203`) and
    /// keeps the central one as `q2bck`; the second call overwrites the central
    /// vertices with the first call's scales, applies `scalefact` again, and
    /// leaves `q2bck` alone. `scalefact = 2` makes each power of it visible.
    #[test]
    // `beam` indexes the unmatched run's, the first call's and `q2bck`'s
    // per-beam arrays together, so an iterator over one would keep the index.
    #[allow(clippy::needless_range_loop)]
    fn matching_makes_two_calls_and_keeps_q2bck_from_the_first() {
        let proc = process("u u~ > e+ e- g");
        for (sf, pdfwgt) in [(1.0, true), (2.0, true), (1.0, false), (2.0, false)] {
            let text = format!(
                "{sf} = scalefact\n{} = pdfwgt\n",
                if pdfwgt { "T" } else { "F" }
            );
            let plain = ScaleChoice::from_run_card(&card(&text)).expect("compiled");
            let matched =
                ScaleChoice::from_run_card(&card(&format!("{text}1 = ickkw\n10 = xqcut\n")))
                    .expect("compiled");
            let (incoming, outgoing) = llj_event(40.0);
            let ev = ScaleEvent {
                incoming,
                outgoing: &outgoing,
            };
            for config in 1..=proc.derived.set.configs.len() {
                let input = proc.input(config);
                let unmatched = plain.cluster_history(&ev, &input).expect("clustered");
                let history = matched.cluster_history(&ev, &input).expect("clustered");
                let first = &history.first;
                let second = history
                    .second
                    .as_ref()
                    .expect("a second call under matching");
                let q2bck = history.q2bck.expect("q2bck under matching");

                // The central scale is the unmatched run's factorisation scale,
                // and μR is untouched by matching.
                assert_eq!(first.mu_r, unmatched.first.mu_r);
                for beam in 0..2 {
                    assert_eq!(q2bck[beam], unmatched.first.q2fact[beam], "config {config}");
                    assert_eq!(first.q2central[beam], Some(q2bck[beam]));
                }
                assert!(
                    first.jcentral[0] > 0 && first.jcentral[1] > 0,
                    "a colour line to both beams"
                );
                assert_eq!(first.muf_branch == MufBranch::MatchingWeight, pdfwgt);
                for beam in 0..2 {
                    let lowered = if pdfwgt
                        && first.jlast[beam] > 0
                        && first.jfirst[beam] <= first.jlast[beam]
                    {
                        sf * sf * first.pt2[first.jfirst[beam] - 1].min(q2bck[beam])
                    } else {
                        q2bck[beam]
                    };
                    assert_eq!(first.q2fact[beam], lowered, "config {config} beam {beam}");
                }

                // The second call: central vertices overwritten, one more power of
                // scalefact on the central assignment, μR carried over.
                assert_eq!(second.mu_r, first.mu_r);
                assert_eq!(second.pt2[first.jcentral[0] - 1], first.q2fact[0]);
                if first.jcentral[1] != first.jcentral[0] {
                    assert_eq!(second.pt2[first.jcentral[1] - 1], first.q2fact[1]);
                }
                for beam in 0..2 {
                    assert_eq!(second.q2central[beam], Some(sf * sf * first.q2fact[beam]));
                }
                assert_eq!(second.clustering.graphs, first.clustering.graphs);

                let scales = history.event_scales();
                assert_eq!(scales.mu_r, first.mu_r);
                assert_eq!(
                    scales.mu_f,
                    [first.q2fact[0].sqrt(), first.q2fact[1].sqrt()]
                );
                let recorded = if pdfwgt { q2bck } else { second.q2fact };
                assert_eq!(scales.mu_f_record, [recorded[0].sqrt(), recorded[1].sqrt()]);
                assert_eq!(
                    scales.clustered_config,
                    Some(second.clustering.graphs[0] - 1)
                );
                assert_eq!(matched.cluster_scales(&ev, &input), Ok(scales));
            }
        }
    }

    /// With fixed factorisation scales on both beams, matching's first call
    /// already carries them on entry: the central vertices take them, and the
    /// scales stay the card's in both calls and in the record.
    #[test]
    fn matching_with_fixed_factorisation_scales_keeps_them() {
        let proc = process("u u~ > e+ e- g");
        let choice = ScaleChoice::from_run_card(&card(
            "1 = ickkw\n10 = xqcut\nTrue = fixed_fac_scale\n50.0 = dsqrt_q2fact1\n\
             60.0 = dsqrt_q2fact2\n",
        ))
        .expect("compiled");
        let (incoming, outgoing) = llj_event(40.0);
        let ev = ScaleEvent {
            incoming,
            outgoing: &outgoing,
        };
        let history = choice
            .cluster_history(&ev, &proc.input(1))
            .expect("clustered");
        assert_eq!(history.q2bck, Some([2500.0, 3600.0]));
        assert_eq!(history.first.pt2[history.first.jcentral[0] - 1], 2500.0);
        let scales = history.event_scales();
        assert_eq!(scales.mu_f, [50.0, 60.0]);
        assert_eq!(scales.mu_f_record, [50.0, 60.0]);
        assert!(scales.clustered_config.is_some());
    }

    /// MadEvent's `njetstore` lifetime inside a tile scope, and a fresh memo per
    /// event outside one. Inside, the channel's first event stores its
    /// restricted count and clusters restricted and then unrestricted; the next
    /// event enters with that count and skips the restricted clustering, one
    /// attempt fewer than the same event outside a scope, with the same scales,
    /// because this channel's restricted count is one value. A nested scope
    /// starts empty and the outer memo is back after it, and a proposal's memo
    /// is not a term's.
    ///
    /// The scales of the second event are the same either way, so a memo that
    /// was never carried would fail only on `memo_on_entry` and the attempt
    /// count, which is what this pins; that the lifetime moves no scale on a
    /// real row is the byte-identity runs' to show.
    #[test]
    fn the_jet_memo_carries_through_a_tile_scope_and_starts_empty_outside_one() {
        use crate::coupling::cluster::setclscales::MemoStep;
        let proc = process("u u~ > e+ e- g");
        let choice = ScaleChoice::from_run_card(&card("")).expect("compiled");
        let input = proc.input(1);
        let (in1, out1) = llj_event(40.0);
        let (in2, out2) = llj_event(60.0);
        let first = ScaleEvent {
            incoming: in1,
            outgoing: &out1,
        };
        let second = ScaleEvent {
            incoming: in2,
            outgoing: &out2,
        };
        let alone = |ev: &ScaleEvent<'_>| choice.cluster_history(ev, &input).expect("clustered");
        let (a1, a2) = (alone(&first), alone(&second));
        for h in [&a1, &a2] {
            assert_eq!(h.memo_on_entry, JetMemo(None), "outside a scope");
            assert_eq!(h.first.attempts[0].memo, MemoStep::Stored);
        }
        assert_eq!(a1.memo_left, a2.memo_left, "the channel's restricted count");

        with_tile_memos(|| {
            let c1 = alone(&first);
            assert_eq!(c1.memo_on_entry, JetMemo(None), "the tile's first event");
            assert_eq!(c1.first.attempts, a1.first.attempts);
            let c2 = alone(&second);
            assert_eq!(c2.memo_on_entry, c1.memo_left, "carried from the first");
            assert_ne!(c2.first.attempts[0].memo, MemoStep::Stored);
            assert_eq!(c2.first.attempts.len(), a2.first.attempts.len() - 1);
            assert_eq!(c2.first.attempts[..], a2.first.attempts[1..]);
            let (carried, fresh) = (c2.event_scales(), a2.event_scales());
            assert_eq!(carried.mu_r.to_bits(), fresh.mu_r.to_bits());
            assert_eq!(carried.mu_f.map(f64::to_bits), fresh.mu_f.map(f64::to_bits));

            let inner = with_tile_memos(|| alone(&second));
            assert_eq!(
                inner.memo_on_entry,
                JetMemo(None),
                "a nested scope is fresh"
            );
            assert_eq!(
                alone(&second).memo_on_entry,
                c1.memo_left,
                "the outer is back"
            );
        });

        with_tile_memos(|| {
            let proposal = choice
                .cluster_history_as(&first, &input, MemoRole::Proposal)
                .expect("clustered");
            assert_eq!(proposal.memo_on_entry, JetMemo(None));
            assert_eq!(
                alone(&second).memo_on_entry,
                JetMemo(None),
                "a term's own memo"
            );
            let again = choice
                .cluster_history_as(&second, &input, MemoRole::Proposal)
                .expect("clustered");
            assert_eq!(
                again.memo_on_entry, proposal.memo_left,
                "a proposal's own memo"
            );
        });

        // Under matching, `rewgt`'s second call starts from the memo the first
        // left: after a storing first call that is the first's state after its
        // storing attempt, and after a carried one it is the first's own.
        let matched =
            ScaleChoice::from_run_card(&card("1 = ickkw\n10 = xqcut\n")).expect("compiled");
        with_tile_memos(|| {
            let m1 = matched.cluster_history(&first, &input).expect("clustered");
            let second_call = m1.second.as_ref().expect("matched");
            assert_eq!(second_call.attempts[..], m1.first.attempts[1..]);
            let m2 = matched.cluster_history(&second, &input).expect("clustered");
            let second_call = m2.second.as_ref().expect("matched");
            assert_ne!(m2.first.attempts[0].memo, MemoStep::Stored);
            assert_eq!(second_call.attempts, m2.first.attempts);
        });
    }

    /// Matching's second call takes the first call's walk rather than walking
    /// the clustering again. It must be the call `setclscales` itself makes on
    /// the same momenta from the state the first left: the memo it stored or
    /// held, and its scales on entry. Every field is compared bit for bit, on
    /// every configuration of a matched `u u~ > e+ e- g` at several jet
    /// momenta, so a walk taken from the wrong attempt, or a table read stale,
    /// shows in the indices, the jet tags, the lines or the scales.
    #[test]
    fn the_second_call_is_setclscales_from_the_state_the_first_left() {
        use crate::helas::repr::lorentz::LorentzVector;
        use crate::phasespace::rambo::rambo_massless;
        use rand::SeedableRng;
        let matched =
            ScaleChoice::from_run_card(&card("1 = ickkw\n10 = xqcut\n")).expect("compiled");
        let settings = matched.scale_settings();
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x5EC0_4D);
        let (mut compared, mut central_apart, mut rewritten) = (0, 0, 0);
        for spec in [
            "u u~ > e+ e-",
            "u u~ > e+ e- g",
            "u u~ > e+ e- g g",
            "u g > e+ e- u g",
        ] {
            let proc = process(spec);
            let n_out = proc.derived.set.n_external - 2;
            for _ in 0..60 {
                let sqrt_s = 400.0;
                let outgoing: Vec<[f64; 4]> = rambo_massless(sqrt_s, n_out, &mut rng)
                    .iter()
                    .map(|&p: &LorentzVector<f64>| [p.e(), p.px(), p.py(), p.pz()])
                    .collect();
                let half = sqrt_s / 2.0;
                let ev = ScaleEvent {
                    incoming: [[half, 0.0, 0.0, half], [half, 0.0, 0.0, -half]],
                    outgoing: &outgoing,
                };
                for config in 1..=proc.derived.set.configs.len() {
                    let input = proc.input(config);
                    let Ok(history) = matched.cluster_history(&ev, &input) else {
                        continue;
                    };
                    let second = history.second.as_ref().expect("matched");
                    let tables = input.set.merge_tables(config);
                    let channel = Channel {
                        set: input.set,
                        table: &tables[input.iproc - 1],
                        colors: input.colors,
                        this_config: config,
                        iproc: input.iproc,
                    };
                    let mut memo = history.memo_left;
                    let direct = setclscales(
                        &channel,
                        &matched.cluster,
                        &settings,
                        &history.momenta,
                        &mut memo,
                        false,
                        &[],
                        (history.first.mu_r, history.first.q2fact),
                        false,
                    )
                    .expect("the second call clustered");
                    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                    let at = format!("{spec}, configuration {config}");
                    assert_eq!(second.mu_r.to_bits(), direct.mu_r.to_bits(), "{at}");
                    assert_eq!(bits(&second.q2fact), bits(&direct.q2fact), "{at}");
                    assert_eq!(second.q2central, direct.q2central, "{at}");
                    assert_eq!(
                        (
                            second.jfirst_raw,
                            second.jfirst,
                            second.jlast,
                            second.jcentral
                        ),
                        (
                            direct.jfirst_raw,
                            direct.jfirst,
                            direct.jlast,
                            direct.jcentral
                        ),
                        "{at}"
                    );
                    assert_eq!(
                        (second.mur_branch, second.muf_branch),
                        (direct.mur_branch, direct.muf_branch),
                        "{at}"
                    );
                    assert_eq!(
                        (second.overrides, second.jcode),
                        (direct.overrides, direct.jcode),
                        "{at}"
                    );
                    assert_eq!(second.iqjets, direct.iqjets, "{at}");
                    assert_eq!(bits(&second.pt2), bits(&direct.pt2), "{at}");
                    assert_eq!(second.lines, direct.lines, "{at}");
                    assert_eq!(second.attempts, direct.attempts, "{at}");
                    assert_eq!(second.clustering.merges, direct.clustering.merges, "{at}");
                    compared += 1;
                    central_apart += usize::from(second.jcentral != second.jlast);
                    rewritten += usize::from(second.overrides.iter().any(|&o| o));
                }
            }
        }
        // Fields the reused walk could get wrong only matter where they differ
        // from one another and steer a rewrite; the sample must reach both.
        // `jfirst` and `jfirst_raw` cannot differ: the walk sets `jlast` only on
        // a step that has set `jfirst`, so the fill from `jlast` writes zero
        // over zero.
        println!(
            "{compared} compared, {central_apart} with jcentral != jlast, {rewritten} rewritten"
        );
        assert!(compared >= 100, "only {compared} matched events clustered");
        assert!(central_apart > 0, "no event with jcentral apart from jlast");
        assert!(rewritten > 0, "no event with a rewritten vertex scale");
    }

    /// A term takes a proposal's kept clustering only where the term's memo is
    /// the one the proposal was entered with, and then carries the memo the
    /// proposal left: that is when its own clustering would be the proposal's.
    #[test]
    fn a_term_takes_a_proposal_s_clustering_only_from_the_memo_it_entered_with() {
        let proc = process("u u~ > e+ e- g");
        let choice = ScaleChoice::from_run_card(&card("")).expect("compiled");
        let input = proc.input(1);
        let (in1, out1) = llj_event(40.0);
        let (in2, out2) = llj_event(60.0);
        let first = ScaleEvent {
            incoming: in1,
            outgoing: &out1,
        };
        let second = ScaleEvent {
            incoming: in2,
            outgoing: &out2,
        };
        let propose = |ev: &ScaleEvent<'_>| {
            choice
                .cluster_history_as(ev, &input, MemoRole::Proposal)
                .expect("clustered")
        };
        let later = with_tile_memos(|| {
            let p1 = propose(&first);
            assert!(p1.carries_into_term(&input), "both memos empty");
            assert_eq!(carried_memo(MemoRole::Term, &input), p1.memo_left);
            let p2 = propose(&second);
            assert!(p2.carries_into_term(&input), "both memos hold the count");
            p2
        });
        with_tile_memos(|| {
            assert!(
                !later.carries_into_term(&input),
                "an empty term memo is not the count the proposal entered with"
            );
            assert_eq!(carried_memo(MemoRole::Term, &input), JetMemo(None));
        });
        assert!(
            !later.carries_into_term(&input),
            "outside a scope the term's memo is empty"
        );
    }

    /// `-1` reached through the generic entry point is an error, not a guess:
    /// the clustering needs the process's channels and that call site has none.
    #[test]
    fn the_clustering_branch_demands_channels() {
        let choice = ScaleChoice::from_run_card(&card("")).expect("compiled");
        assert_eq!(choice.choice(), DynamicalChoice::Clustered);
        assert!(choice.needs_channels());
        let out = [[125.0, 10.0, 0.0, 124.0], [125.0, -10.0, 0.0, -124.0]];
        assert_eq!(
            choice.scales(&event(&out)),
            Err(ScaleError::MissingChannels)
        );
    }

    /// `cluster.f` inflates a beam–leg candidate whose legs point in opposite
    /// directions by `1 + 1e-6`, so that a leg following the beam it came from
    /// wins an otherwise exact tie. It reaches the scale only when a colour line
    /// runs from beam to beam and every allowed candidate is crossed — which is
    /// what `u ū → u ū` does: there the scale is `250·√(1 + 1e-6) ≈ 250.0001`
    /// rather than the beams' `250`.
    #[test]
    fn the_cluster_tie_break_moves_the_scale() {
        let choice = ScaleChoice::from_run_card(&partonic_card("")).expect("compiled");
        let out = [[250.0, 30.0, 0.0, -100.0], [250.0, -30.0, 0.0, 100.0]];
        let quarks = process("u u~ > u u~");
        let crossed = choice
            .cluster_scales(&event(&out), &quarks.input(1))
            .expect("scales");
        assert!(
            (crossed.mu_r / (250.0 * (1.0f64 + 1e-6).sqrt()) - 1.0).abs() < 1e-12,
            "{}",
            crossed.mu_r
        );
        assert_eq!(crossed.mu_f, [crossed.mu_r, crossed.mu_r]);

        // Uncrossed, the inflation never fires and the scale is the beams' own.
        let aligned = [[250.0, 30.0, 0.0, 100.0], [250.0, -30.0, 0.0, -100.0]];
        let straight = choice
            .cluster_scales(&event(&aligned), &quarks.input(1))
            .expect("scales");
        assert_eq!(straight.mu_r, 250.0);
        assert!(crossed.mu_r > straight.mu_r);
    }

    /// The negative control: with colourless beams the colour line stops before
    /// it reaches them, so the inflated candidate drops out of the scale
    /// altogether and the same crossed kinematics gives the uninflated value.
    #[test]
    fn colourless_beams_keep_the_tie_break_out_of_the_scale() {
        let choice = ScaleChoice::from_run_card(&partonic_card("")).expect("compiled");
        let out = [[250.0, 30.0, 0.0, -100.0], [250.0, -30.0, 0.0, 100.0]];
        let leptons = process("e+ e- > e+ e-");
        let scales = choice
            .cluster_scales(&event(&out), &leptons.input(1))
            .expect("scales");
        assert_eq!(scales.mu_r, 250.0);
    }

    /// The beam measure has no beam to measure against without a parton density,
    /// and says so by switching from transverse mass to energy — the reason a
    /// fixed-beam 2 → 2 sits at a constant scale while the same process at a
    /// hadron collider does not.
    #[test]
    fn the_beam_measure_follows_the_beam_configuration() {
        let out = [[250.0, 30.0, 0.0, 200.0], [250.0, -30.0, 0.0, -200.0]];
        let gluons = process("g g > g g");
        let partonic = ScaleChoice::from_run_card(&partonic_card("")).expect("compiled");
        assert_eq!(
            partonic
                .cluster_scales(&event(&out), &gluons.input(1))
                .expect("scales")
                .mu_r,
            250.0
        );
        let hadronic = ScaleChoice::from_run_card(&card("1 = lpp1\n1 = lpp2")).expect("compiled");
        let mt2 = (250.0f64 + 200.0) * (250.0 - 200.0);
        assert_eq!(
            hadronic
                .cluster_scales(&event(&out), &gluons.input(1))
                .expect("scales")
                .mu_r,
            mt2.sqrt()
        );
    }

    /// On 3.7.1 every reachable branch multiplies `μR` and each `μF` by exactly
    /// one power of `scalefact`. 3.5.7 built beam 2's
    /// factorisation scale from an already-scaled beam 1 in the branch where no
    /// colour line reaches the beams, and picked the factor up twice there; this
    /// is that branch, and it now carries one power like every other.
    #[test]
    fn scalefact_reaches_every_scale_exactly_once() {
        let one = ScaleChoice::from_run_card(&partonic_card("")).expect("compiled");
        let three =
            ScaleChoice::from_run_card(&partonic_card("3.0 = scalefact")).expect("compiled");
        let out = [[250.0, 10.0, 0.0, 0.0], [250.0, -10.0, 0.0, 0.0]];
        // A colour-singlet final state off colourless beams: `jcentral` is zero
        // on both, which is the branch the two versions disagreed in.
        let leptons = process("e+ e- > mu+ mu-");
        let base = one
            .cluster_scales(&event(&out), &leptons.input(1))
            .expect("scales");
        let scaled = three
            .cluster_scales(&event(&out), &leptons.input(1))
            .expect("scales");
        assert_eq!(scaled.mu_r, 3.0 * base.mu_r);
        assert_eq!(scaled.mu_f[0], 3.0 * base.mu_f[0]);
        assert_eq!(scaled.mu_f[1], 3.0 * base.mu_f[1]);
        assert_eq!(scaled.mu_f[0], scaled.mu_f[1]);
    }

    /// A single `fixed_fac_scale` fills both beams; the per-beam names override it.
    #[test]
    fn per_beam_factorisation_flags_override_the_single_one() {
        let both = ScaleChoice::from_run_card(&card(
            "True = fixed_fac_scale\n30.0 = dsqrt_q2fact1\n40.0 = dsqrt_q2fact2",
        ))
        .expect("compiled");
        assert_eq!(both.fixed_fac, [Some(30.0), Some(40.0)]);
        let beam1 = ScaleChoice::from_run_card(&card(
            "True = fixed_fac_scale1\n30.0 = dsqrt_q2fact1\n40.0 = dsqrt_q2fact2",
        ))
        .expect("compiled");
        assert_eq!(beam1.fixed_fac, [Some(30.0), None]);
    }

    /// One beam fixed and the other dynamic reaches a corner of `reweight.f`
    /// where beam 2 never picks up `scalefact` at all; it is refused rather than
    /// guessed, and no banked run exercises it.
    #[test]
    fn a_half_fixed_factorisation_scale_is_refused_under_clustering() {
        let choice = ScaleChoice::from_run_card(&partonic_card(
            "True = fixed_fac_scale1\n30.0 = dsqrt_q2fact1\n-1 = dynamical_scale_choice",
        ))
        .expect("compiled");
        let out = [[250.0, 10.0, 0.0, 0.0], [250.0, -10.0, 0.0, 0.0]];
        let leptons = process("e+ e- > mu+ mu-");
        assert_eq!(
            choice.cluster_scales(&event(&out), &leptons.input(1)),
            Err(ScaleError::MixedFixedFactorisationScales)
        );
    }
}

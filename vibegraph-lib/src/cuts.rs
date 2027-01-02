//! Compiled per-process phase-space cut filter, matching the conventions of
//! MadGraph's generated `SubProcesses/cuts.f` (LO template).
//!
//! [`Cuts::compile`] classifies each final-state leg into MadGraph's letter
//! classes and bakes the active thresholds into a flat check list;
//! [`Cuts::pass`] is the phase-space indicator used by the integrand.
//!
//! ## Conventions pinned against the LO `cuts.f` / `kin_functions.f`
//!
//! - **Rapidity, not pseudorapidity.** The single-leg `eta{j,b,a,l}` cut and the
//!   ΔR separation both use `rap(p) = ½·ln((E+pz)/(E−pz))`
//!   (`kin_functions.f:95` `rap`; `cuts.f:426` applies `abs(rap)`). For massless
//!   legs this equals pseudorapidity, but the enforced definition is rapidity.
//!   The lab-frame boost of the partonic CM (`cm_rap` in `rap`) is assumed
//!   already applied to the momenta passed to [`Cuts::pass`].
//! - **ΔR² = Δφ² + Δy²** (`kin_functions.f:42` `R2`), with
//!   `Δφ = acos(clamp((px₁px₂+py₁py₂)/(|pt₁||pt₂|), ±0.99999999))`
//!   (`kin_functions.f:164` `DELTA_PHI`, the clamp at `:181-182`) — the azimuthal opening angle in
//!   `[0, π]`, so wrap-around is intrinsic. `setcuts.f:346` stores the raw `dr`
//!   value, but the `cuts.f` FIRSTTIME block squares it once
//!   (`r2min = r2min·|r2min|`, `cuts.f:225` in `passcuts`, "Since r2 returns distance
//!   squared") before the `r2(...) < r2min` comparison (`cuts.f:443`), so the
//!   effective bound is the standard `ΔR ≥ dr`. Stored here as a signed square
//!   `dr·|dr|`, exactly like the mass/ptll thresholds.
//! - **Invariant-mass / ptll thresholds are signed squares.** `mm{...}` is
//!   stored as `mm·|mm|` and compared against `(p_i+p_j)²`
//!   (`setcuts.f:399`, `cuts.f:485`); `ptll` as `ptll·|ptll|` against
//!   `(Σpx)²+(Σpy)²` (`setcuts.f:479`, `cuts.f:462`).
//! - **ŝ window** compares `(p₁+p₂)²` against `dsqrt_shat²` /
//!   `dsqrt_shatmax²` (`cuts.f:310`), on a process with two incoming legs only:
//!   `cuts.f` guards it with `nincoming.eq.2`, so a decay, whose `ŝ` is its pole
//!   mass squared, never reads it.
//! - **Class membership** (`setcuts.f:217`): a final leg is a jet if
//!   `|pdg| ≤ min(maxjetflavor,6)` or `|pdg| = 21`; a b if
//!   `maxjetflavor < |pdg| ≤ 5`; a charged lepton if `|pdg| ∈ {11,13,15}`; a
//!   photon if `pdg = 22`; a neutrino if `|pdg| ∈ {12,14,16}`. A leg is heavy
//!   if its mass exceeds 10 GeV. Single-leg cuts are skipped (`do_cuts = false`)
//!   for neutrinos and for masses above 20 GeV (`setcuts.f:212`).
//!
//! - **Decay-chain windows** (`cut_bw`, `myamp.f:76`): a propagator a decay
//!   chain forces on shell (`gForceBW = 1`) rejects the point unless
//!   `|√(p²) − M| < bwcutoff·Γ`, with `Γ` the width the line's propagator
//!   carries; a line of zero width is never tested (`myamp.f:164`). MadEvent
//!   floors a width below `M·small_width_treatment` at that value in both the
//!   propagator (`fk_` widths, `export_v4.py:4820`) and the window
//!   (`myamp.f:170`), yet its σ scales as `1/Γ`: what it integrates is the
//!   narrow-width rate times the Breit–Wigner fraction inside `bwcutoff` widths
//!   of the width its propagator carries. The propagator here carries the true
//!   width, so the window is measured in the true width too; a window floored
//!   while the propagator is not admits `(2/π)·atan(2·bwcutoff·Γ_floor/Γ)` of the
//!   lineshape instead of `(2/π)·atan(2·bwcutoff)`, 1.9% more σ at
//!   `Γ/M = 1/7 · 10⁻⁶` and `bwcutoff = 15`. The
//!   test is MadEvent's `this_config`'s forced lines. Every configuration of a
//!   decay chain without identical particles across its decays forces the same
//!   lines, so the cut is a property of the subprocess; where identical particles
//!   let different diagrams force different leg sets, a point passes when every
//!   forced line of *some* diagram is inside its window ([`ForcedResonances`]).
//! - **`cut_decays`** (`setcuts.f:192`): at `F`, a final-state leg descending
//!   from a forced line gets `do_cuts = false`, which switches off its single-leg
//!   cuts and every pairwise `ΔR` and invariant-mass cut it takes part in; `ptll`
//!   and `mmnl` are set without reading `do_cuts` (`setcuts.f:431`, `:473`) and
//!   stay on. MadEvent reads the forced lines of configuration 1
//!   (`check_decay`, `setcuts.f:995`), one pairing of identical particles
//!   across decays, on a matrix element that keeps only that pairing. Here every
//!   pairing is kept coherently. On a card without identical particles across
//!   its decays, or where they are decay products in every pairing, the exempt
//!   legs are those that descend from a forced line in every diagram, the set
//!   MadEvent exempts. Where identical particles sit in a decay in some pairing
//!   and in the core in another (`g g > z u u~, z > u u~`), each pairing exempts
//!   its own decay products and the integrand weights each pairing's indicator
//!   by its share of `|M|²` ([`Cuts::compile_with`], [`crate::pairing`]); the
//!   σ is not MadEvent's, which drops the other pairings. A fixed-beam process
//!   compiles one filter over every subprocess's diagrams, so there the
//!   weighting also applies where subprocesses' decays carry different legs,
//!   each subprocess's own pairing exempting its own products. An exemption that
//!   would leave uncut a massless coloured leg descending from no forced line in
//!   some diagram of the pairings it serves is refused
//!   ([`CutError::IrUnsafeExemption`]): that leg's collinear region is
//!   divergent.
//! - **Massless soft and collinear limits**: a card whose diagrams reach a
//!   [`MasslessLimit`] that its compiled cuts leave open is refused, because σ
//!   diverges logarithmically there and a run reports how far its sampler
//!   reached. A final-state splitting of two massless legs off a massless
//!   propagator (`q → q g`, `g → g g`, `q → q γ`, `ℓ → ℓ γ`, `γ* → f f̄`) needs a
//!   ΔR or invariant-mass minimum on the pair, which transverse-momentum cuts
//!   cannot replace, or for two jets split off a coloured line MLM's `xqcut`
//!   clustering veto ([`CutError::UncutCollinearSplitting`], and
//!   [`CutError::UncutPhotonSplitting`] for a photon and a parton). Photon isolation
//!   regulates the limits between a photon and the partners it is isolated from
//!   ([`Isolation::regulates`]). A soft massless
//!   vector boson needs its own `pT` or energy minimum, which a ΔR cut cannot
//!   replace ([`CutError::UncutSoftEmission`]). An emission collinear with a
//!   beam through a massless spacelike propagator needs the leg's `pT` minimum or
//!   a rapidity maximum ([`CutError::UncutInitialCollinear`]), whatever the
//!   exchanged line: through a t-channel photon off a massless quark it is the
//!   equivalent-photon limit, whose `∫ dt/t` reaches `t = 0`. Partons above
//!   `maxjetflavor` take the b-class cuts and are read
//!   the same way. Only diagram-aware compilation ([`Cuts::compile_with`] with
//!   [`ForcedResonances::of`]) sees the limits.
//!
//! - **HT** (`cuts.f:874-913`): `htj` is the scalar sum of the transverse
//!   momenta of the jet-class legs, `iht` that sum plus the b-class legs, so
//!   which partons each counts moves with `maxjetflavor`. No pT or rapidity
//!   preselection applies, and `do_cuts` is not read: decay products and heavy
//!   jet-class legs count. A sum below its minimum fails (`<`), above a maximum
//!   `≥ 0` fails (`>`). Transverse momenta are boost-invariant along the beam,
//!   so the frame does not matter.
//!
//! - **`pt_min_pdg`** (`banner.py:4700-4760`, `setcuts.f:318-334`): every
//!   outgoing leg whose `|PDG|` is listed gets `pT ≥ threshold` and no other
//!   single-leg cut, whatever its class, mass or flavour; only `cut_decays = F`
//!   exempts a decay product. Its `smin` term (`setcuts.f:678-690`) is not
//!   reproduced: the ŝ floor here is derived from the thresholds, see
//!   [`Cuts::shat_min`]. That term reads the wrong loop index and can raise
//!   the scale of MadEvent's `τ` map past the cuts on some cards, which are
//!   refused. The
//!   codes `mxx_only_part_antipart` lists join the same list at `pT ≥ 0`
//!   (`banner.py:4711`), so they too replace a listed leg's class cuts.
//!
//! - **pT-ranked cuts** (`ptj1min`–`ptj4max`, `ptl1min`–`ptl4max`,
//!   `cuts.f:816-871`, `:916-972`): the `n`-th hardest jet-class leg or charged
//!   lepton between its bounds, `do_cuts` not read, with `cutuse = 0` ([`RankCut`]).
//!   MadEvent folds the minima into the scale of its `τ` map (`setcuts.f:534-566`,
//!   `:639-670`); the floor here derives its own bound from them
//!   ([`Cuts::shat_min`]). Two cases are refused: `cutuse = 1` with a jet bound
//!   on, a rule not applied here, and a ranked class that mixes cut and uncut
//!   members under a single-leg minimum, where MadEvent's scale can exceed what
//!   the cuts imply.
//!
//! - **Missing transverse momentum** (`misset`, `missetmax`, `cuts.f:346-383`): the
//!   vector sum of the neutrinos' transverse momenta, and of the particles the
//!   card lists in `pdgs_as_neutrinos`; see [`missing_et`].
//!
//! - **Photon isolation** (`ptgmin`, `R0gamma`, `xn`, `epsgamma`, `isoEM`,
//!   `cuts.f:1104-1222`): Frixione's cone; see [`isolation`].
//!
//! - **MadEvent's `smin`** (`setcuts.f:525-708`) is the scale of its `τ` map and
//!   removes no phase space: `genps.f:1659` draws `τ` from zero, `myamp.f:568-582`
//!   passes `smin/s` to the `1/τ²` map as its width, and `transpole.f:99-101`
//!   leaves a draw below the width where it is, with unit Jacobian. An `smin` above
//!   what the cuts imply leaves the cross section the same integral; the region
//!   between the two is drawn with probability about `smin/s`, so a run of finite
//!   length has few events there or none.
//!
//! Cut families implemented here: ŝ window, single-leg pT/E/η (classes
//! j/b/a/l), the per-PDG pT minimum, pairwise ΔR and invariant mass, `ptll`,
//! `mmnl`, `misset` and `missetmax`, photon isolation, `htj` and `iht`, the jet and lepton pT ranks,
//! and the decay-chain Breit–Wigner windows. Every other
//! `cut=`-tagged parameter is parse-and-detect: [`Cuts::compile`] hard-errors
//! with [`CutError::UnimplementedCutActive`] if its value deviates from the MG
//! default, so an active but unimplemented cut is never silently ignored.

use thiserror::Error;

use crate::diagrams::diagram::{Diagram, LegIdx, OnShell, PropIdx, Ray};
use crate::helas::repr::lanewise::{LaneBits, Mask};
use crate::helas::repr::lorentz::LorentzVector;
use crate::helas::repr::{debug_assert_log_domain, Real};
use crate::runcard::{decay_cut_reset, param_default, ParamValue, RunCard};
use crate::ufo::particles::ParticleId;
use crate::ufo::EvaluatedModel;

mod isolation;
mod missing_et;

use isolation::Isolation;
pub use missing_et::{missing_et_has_no_leg, missing_et_is_set};
use missing_et::{CountedCodes, MissingEtCut};

/// MadGraph's `small_width_treatment` default, the floor on every width as a
/// fraction of its mass. The run card cannot move it: a value off the default is
/// refused at parse.
pub(crate) const SMALL_WIDTH_TREATMENT: f64 = 1e-6;

/// One propagator a decay chain forces on shell: the final-state legs whose
/// momenta it carries, and the pole it is kept near.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ForcedLine {
    /// The outgoing legs the line carries, bit `k` naming the `k`-th final-state
    /// leg.
    pub(crate) slots: u64,
    pub(crate) mass: f64,
    pub(crate) width: f64,
}

impl ForcedLine {
    /// The width the window is measured in: the width the line's propagator
    /// carries, unfloored (see the module notes on decay-chain windows), or zero
    /// for a line without width.
    pub(crate) fn window_width(&self) -> f64 {
        self.width.max(0.0)
    }

    /// The window `(M − bwcutoff·Γ, M + bwcutoff·Γ)` on the line's invariant
    /// mass (GeV), or `None` for a line of zero width, which is never cut.
    pub(crate) fn mass_window(&self, bwcutoff: f64) -> Option<(f64, f64)> {
        let width = self.window_width();
        (width > 0.0).then_some((self.mass - bwcutoff * width, self.mass + bwcutoff * width))
    }
}

/// The lines a subprocess's diagrams force on shell, one set per diagram.
///
/// A decay chain without identical particles across its decays forces the same
/// lines in every diagram, and this holds one set. With identical particles the
/// stitched diagrams are closed under their permutation, so different diagrams
/// force different leg sets (`e+ e- > z z, z > e+ e-` forces `{e+₁ e-₁}{e+₂ e-₂}`
/// in two diagrams and `{e+₁ e-₂}{e+₂ e-₁}` in the other two); each distinct set
/// is kept once. The collection is closed under the same permutations, so a
/// predicate reading it symmetrically — "every line of some set" — is symmetric
/// under exchange of identical particles, as the identical-particle factor
/// requires.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForcedResonances {
    patterns: Vec<Vec<ForcedLine>>,
    /// The outgoing legs, bit `k` naming the `k`-th, that are massless and
    /// coloured and descend from no forced line in at least one diagram.
    massless_coloured_core: u64,
    /// The soft and collinear limits of massless legs that some diagram
    /// reaches, each once, sorted.
    massless_limits: Vec<MasslessLimit>,
    /// The diagrams grouped by the lines they force, one entry per distinct set
    /// (including the empty set, for diagrams that force none), in the order of
    /// `patterns`.
    pairings: Vec<Pairing>,
}

/// The diagrams of a subprocess that force one set of lines: with identical
/// particles across decays, one assignment of those particles to the decays.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pairing {
    /// The forced lines, sorted as [`diagram_forced_lines`] sorts them; empty for
    /// diagrams that force none.
    lines: Vec<ForcedLine>,
    /// The outgoing legs the lines carry, bit `k` naming the `k`-th.
    products: u64,
    /// [`ForcedResonances`]'s field of the same name, over these diagrams.
    massless_coloured_core: u64,
    /// [`ForcedResonances`]'s field of the same name, over these diagrams.
    massless_limits: Vec<MasslessLimit>,
}

impl Pairing {
    /// The lines this pairing's diagrams force.
    pub(crate) fn lines(&self) -> &[ForcedLine] {
        &self.lines
    }

    /// The outgoing legs that descend from a forced line in this pairing.
    pub(crate) fn products(&self) -> u64 {
        self.products
    }
}

/// The forced lines of `diagram` in a canonical order (by slots, then mass and
/// width), so two diagrams that force the same lines give equal lists.
pub(crate) fn diagram_forced_lines(diagram: &Diagram, model: &EvaluatedModel) -> Vec<ForcedLine> {
    let mut lines = forced_lines(diagram, model);
    lines.sort_by(|a, b| {
        a.slots
            .cmp(&b.slots)
            .then(a.mass.total_cmp(&b.mass))
            .then(a.width.total_cmp(&b.width))
    });
    lines
}

impl ForcedResonances {
    /// No forced line: a process without decay chains.
    pub(crate) fn none() -> Self {
        ForcedResonances::default()
    }

    /// The forced lines of `diagrams`, which share one external-leg order.
    pub fn of(diagrams: &[Diagram], model: &EvaluatedModel) -> Self {
        let mut patterns: Vec<Vec<ForcedLine>> = Vec::new();
        let mut massless_coloured_core = 0u64;
        let mut massless_limits: Vec<MasslessLimit> = Vec::new();
        let mut pairings: Vec<Pairing> = Vec::new();
        for diagram in diagrams {
            let limits = diagram_massless_limits(diagram, model);
            for &limit in &limits {
                if !massless_limits.contains(&limit) {
                    massless_limits.push(limit);
                }
            }
            let lines = diagram_forced_lines(diagram, model);
            let products = lines.iter().fold(0u64, |m, l| m | l.slots);
            let core = massless_coloured_finals(diagram, model) & !products;
            massless_coloured_core |= core;
            let k = pairings
                .iter()
                .position(|p| p.lines == lines)
                .unwrap_or_else(|| {
                    pairings.push(Pairing {
                        lines: lines.clone(),
                        products,
                        ..Pairing::default()
                    });
                    pairings.len() - 1
                });
            let pairing = &mut pairings[k];
            pairing.massless_coloured_core |= core;
            for limit in limits {
                if !pairing.massless_limits.contains(&limit) {
                    pairing.massless_limits.push(limit);
                }
            }
            if !lines.is_empty() && !patterns.contains(&lines) {
                patterns.push(lines);
            }
        }
        let key = |p: &[ForcedLine]| p.iter().map(|l| l.slots).collect::<Vec<_>>();
        patterns.sort_by_key(|p| key(p));
        pairings.sort_by_key(|p| key(&p.lines));
        for p in &mut pairings {
            p.massless_limits.sort_unstable();
        }
        massless_limits.sort_unstable();
        ForcedResonances {
            patterns,
            massless_coloured_core,
            massless_limits,
            pairings,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// The distinct sets of forced lines, one per group of diagrams that force
    /// the same lines.
    pub(crate) fn patterns(&self) -> &[Vec<ForcedLine>] {
        &self.patterns
    }

    /// The outgoing legs that descend from a forced line in every diagram, bit
    /// `k` naming the `k`-th final-state leg: the legs `cut_decays = F` leaves
    /// uncut.
    pub(crate) fn decay_products(&self) -> u64 {
        self.patterns
            .iter()
            .map(|p| p.iter().fold(0u64, |m, l| m | l.slots))
            .reduce(|a, b| a & b)
            .unwrap_or(0)
    }

    /// The groups of diagrams that force the same lines, one per pairing of
    /// identical particles across decays.
    pub(crate) fn pairings(&self) -> &[Pairing] {
        &self.pairings
    }

    /// Whether the diagrams that force lines do not all have the same decay
    /// products, so `cut_decays = F` exempts a different leg set per group
    /// ([`Cuts::compile_with`]): identical particles sit in a decay in some
    /// pairing and in the core in another, or, over the diagrams of several
    /// subprocesses, their decays carry different legs.
    pub(crate) fn exemption_varies(&self) -> bool {
        let mut products = self
            .pairings
            .iter()
            .filter(|p| !p.lines.is_empty())
            .map(|p| p.products);
        products
            .next()
            .is_some_and(|first| products.any(|m| m != first))
    }

    /// The distinct decay-product sets of the pairings, sorted: the exemptions
    /// of the pairing-weighted cut.
    fn distinct_exemptions(&self) -> Vec<u64> {
        let mut out: Vec<u64> = self.pairings.iter().map(|p| p.products).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// These lines, with the limits and core legs of the pairings whose decay
    /// products are `products` only: what the limit guards read for the filter
    /// that exempts those products.
    fn of_exemption(&self, products: u64) -> ForcedResonances {
        let mut massless_coloured_core = 0u64;
        let mut massless_limits: Vec<MasslessLimit> = Vec::new();
        for p in self.pairings.iter().filter(|p| p.products == products) {
            massless_coloured_core |= p.massless_coloured_core;
            for &limit in &p.massless_limits {
                if !massless_limits.contains(&limit) {
                    massless_limits.push(limit);
                }
            }
        }
        massless_limits.sort_unstable();
        ForcedResonances {
            patterns: self.patterns.clone(),
            massless_coloured_core,
            massless_limits,
            pairings: Vec::new(),
        }
    }
}

/// The outgoing legs of `diagram` that are massless and carry colour, bit `k`
/// naming the `k`-th final-state leg.
fn massless_coloured_finals(diagram: &Diagram, model: &EvaluatedModel) -> u64 {
    diagram.legs[diagram.n_in..]
        .iter()
        .enumerate()
        .filter(|(k, _)| *k < 64)
        .filter(|(_, leg)| {
            model.model().particle(leg.particle).color.abs() != 1 && model.mass(leg.particle) == 0.0
        })
        .fold(0u64, |m, (k, _)| m | (1u64 << k))
}

/// A soft or collinear limit of massless legs in which a propagator of a kept
/// diagram goes on shell. The integrand grows without bound there, and σ
/// diverges logarithmically unless a cut keeps every accepted point away from
/// the limit. Outgoing legs are named by position among the final-state legs
/// (the `k`-th is `k`), incoming legs by their index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MasslessLimit {
    /// Massless outgoing legs `a < b` meet at a vertex whose third line is a
    /// massless propagator: `q → q g`, `g → g g`, `g → q q̄`, `q → q γ`,
    /// `ℓ → ℓ γ`, `γ* → f f̄`. The propagator goes as
    /// `1/s_ab = 1/(2 pT_a pT_b (cosh Δy − cos Δφ))`, which vanishes as the two
    /// become collinear whatever their transverse momenta, so only a cut on the
    /// pair itself (a ΔR or invariant-mass minimum) regulates it, or, for two
    /// jets split off a coloured propagator, MLM's `xqcut` clustering veto
    /// ([`kt_veto_regulates`]), or for a photon its isolation
    /// ([`Isolation::regulates`]). `coloured` says whether the propagator carries
    /// colour; a pair that one diagram splits off a coloured line and another
    /// off a colourless one is two limits.
    FinalCollinear { a: usize, b: usize, coloured: bool },
    /// A massless outgoing leg meets massless incoming leg `beam` at a vertex
    /// whose third line is a massless spacelike propagator: `t → 0` as the leg
    /// becomes collinear with the beam. Its transverse-momentum minimum
    /// regulates it, and so does a rapidity maximum at fixed ŝ (a leg at bounded
    /// rapidity reaches `t → 0` only by becoming soft, which is integrable for a
    /// fermion and is [`MasslessLimit::Soft`] for a vector boson).
    InitialCollinear { beam: usize, leg: usize },
    /// A massless outgoing vector boson leaves an external line through a
    /// propagator of that line's mass, which goes as `1/(2p·k)` and diverges as
    /// the boson's energy vanishes, at any angle. Its transverse-momentum or
    /// energy minimum regulates it.
    Soft { leg: usize },
}

/// The [`MasslessLimit`]s `diagram` reaches.
///
/// Only three-point vertices with one propagator and two external legs are
/// read: a propagator between two vertices of that shape is the only line whose
/// invariant is a function of two external momenta alone. A splitting of the
/// whole final state of a 2 → 2 process is not a collinear limit (its
/// invariant is ŝ), and neither is a soft boson whose only partner in the final
/// state is massless (it drives ŝ to zero): both are limits of the ŝ floor.
fn diagram_massless_limits(diagram: &Diagram, model: &EvaluatedModel) -> Vec<MasslessLimit> {
    let n_in = diagram.n_in;
    let n_final = diagram.legs.len() - n_in;
    let particle = |i: usize| diagram.legs[i].particle;
    let massless = |id: ParticleId| model.mass(id) == 0.0;
    let is_vector = |id: ParticleId| model.model().particle(id).spin == 3;
    let mut limits = Vec::new();
    for vertex in &diagram.vertices {
        if vertex.rays.len() != 3 {
            continue;
        }
        let mut external: Vec<usize> = Vec::new();
        let mut props: Vec<ParticleId> = Vec::new();
        for ray in &vertex.rays {
            match *ray {
                Ray::Leg(LegIdx(i)) => external.push(i),
                Ray::Prop { prop, .. } => props.push(diagram.props[prop.0].particle),
            }
        }
        let (&[prop], &[x, y]) = (props.as_slice(), external.as_slice()) else {
            continue;
        };
        let all_massless = massless(prop) && massless(particle(x)) && massless(particle(y));
        match (x >= n_in, y >= n_in) {
            (true, true) if n_final >= 3 && all_massless => {
                let (a, b) = (x.min(y) - n_in, x.max(y) - n_in);
                let coloured = model.model().particle(prop).color.abs() != 1;
                limits.push(MasslessLimit::FinalCollinear { a, b, coloured });
            }
            (true, false) | (false, true) if all_massless => {
                let (beam, out) = if x < n_in { (x, y) } else { (y, x) };
                limits.push(MasslessLimit::InitialCollinear {
                    beam,
                    leg: out - n_in,
                });
            }
            _ => {}
        }
        for (k, emitter) in [(x, y), (y, x)] {
            if k < n_in || !massless(particle(k)) || !is_vector(particle(k)) {
                continue;
            }
            if model.mass(prop) != model.mass(particle(emitter)) {
                continue;
            }
            let lone_massless_partner = n_final == 2
                && (n_in..diagram.legs.len())
                    .filter(|&i| i != k)
                    .all(|i| massless(particle(i)));
            if !lone_massless_partner {
                limits.push(MasslessLimit::Soft { leg: k - n_in });
            }
        }
    }
    limits
}

/// Whether a run on `rc` applies MLM's `xqcut` clustering veto to every event:
/// `xqcut > 0` on two hadron beams, whatever `ickkw`.
///
/// MadEvent runs `setclscales` on every event (`update_scale_coupling_vec`,
/// `reweight.f:1907`, under matching also from `rewgt`), and it fails an event
/// whose clustering merges an external final-state jet (`iqjets > 0`) at
/// `√pt2ijcl < xqcut` (`reweight.f:1063-1077`); `setclscales.rs` vetoes the
/// same. A card that sets `xqcut` on a fixed-energy beam is refused by the scale
/// prescription.
fn kt_veto_applies(rc: &RunCard) -> bool {
    rc.float("xqcut") > 0.0 && rc.lpp1 != 0 && rc.lpp2 != 0
}

/// Whether MLM's clustering veto, where it applies ([`kt_veto_applies`]), keeps
/// every accepted point away from `limit`.
///
/// Only a final-state splitting of two jet-class legs off a coloured propagator
/// qualifies. The integrand clusters each event in a configuration it draws
/// from `AMP2` (or the propagator products at `sde_strategy = 2`). In a
/// configuration whose diagram splits the pair at one vertex, the pair's kT
/// measure vanishes in the collinear limit while the others stay finite, so it
/// is merged first, at a jet vertex (QCD mother and daughters, a jet daughter
/// and a jet mother) that tags its jet daughters, and `√pt2 < xqcut` fails the
/// event; the first merge is never one whose `pt2` a transverse-mass override
/// replaces. A configuration without that vertex clusters the pair elsewhere
/// and keeps the event, but its share of the draw vanishes with the pair's
/// invariant as fast as `|M|²` grows, which leaves that region integrable.
/// `hadronic`'s `the_xqcut_veto_fails_every_event_near_a_coloured_jet_splitting`
/// pins the per-configuration behaviour on `g* → q q̄`, `q → q g` and `g → g g`.
///
/// The veto does not reach a pair split off a colourless line (`γ* → q q̄` is
/// not a jet vertex), a b-class or other non-jet leg, a photon or a lepton, or a
/// decay product `cut_decays = F` exempts. Beam-collinear and soft limits need
/// no clause: an `xqcut` card that compiles has `ptj = xqcut` (the run card
/// refuses every other resolved jet threshold), which regulates both.
fn kt_veto_regulates(limit: MasslessLimit, infos: &[LegInfo]) -> bool {
    let jet = |k: usize| infos[k].letter == Some(Letter::Jet) && !infos[k].uncut_decay;
    matches!(limit, MasslessLimit::FinalCollinear { a, b, coloured: true } if jet(a) && jet(b))
}

/// What can keep the accepted points away from a [`MasslessLimit`].
struct Regulators<'a> {
    /// The final-state legs in order.
    infos: &'a [LegInfo],
    single: &'a [SingleLegCut],
    pairs: &'a [PairCut],
    ranks: &'a [&'a RankCut],
    isolation: Option<&'a Isolation>,
    /// Every external leg.
    legs: &'a [ExternalLeg],
}

/// Whether the compiled cuts keep every accepted point away from `limit`, or,
/// with `kt_veto` set ([`kt_veto_applies`]), MLM's clustering veto does
/// ([`kt_veto_regulates`]).
///
/// A leg the filter does not cut at all (an uncut decay product, a leg in no
/// class) regulates nothing, except that photon isolation reads decay products
/// too.
fn limit_regulated(limit: MasslessLimit, by: &Regulators, kt_veto: bool) -> bool {
    let &Regulators {
        infos,
        single,
        pairs,
        ranks,
        isolation,
        legs,
    } = by;
    if kt_veto && kt_veto_regulates(limit, infos) {
        return true;
    }
    let single_of = |k: usize| single.iter().find(|s| s.idx == infos[k].idx);
    // A rank minimum that holds every member of the leg's class above it.
    let rank_floor = |k: usize| {
        ranks
            .iter()
            .filter(|r| r.members.contains(&infos[k].idx))
            .any(|r| r.every_member_floor() > 0.0)
    };
    let pair_of = |i: usize, j: usize| {
        pairs
            .iter()
            .find(move |pc| (pc.i, pc.j) == (i, j) || (pc.i, pc.j) == (j, i))
    };
    match limit {
        MasslessLimit::FinalCollinear { a, b, .. } => {
            let (a, b) = (infos[a].idx, infos[b].idx);
            pair_of(a, b).is_some_and(|pc| pc.dr2_min > 0.0 || pc.m2_min > 0.0)
                || isolation.is_some_and(|iso| iso.regulates(a, b))
        }
        MasslessLimit::InitialCollinear { leg, .. } => {
            single_of(leg).is_some_and(|s| s.pt_min > 0.0 || s.eta_max >= 0.0) || rank_floor(leg)
        }
        MasslessLimit::Soft { leg } => {
            let idx = infos[leg].idx;
            single_of(leg).is_some_and(|s| s.pt_min > 0.0 || s.e_min > 0.0)
                || rank_floor(leg)
                || pairs
                    .iter()
                    .filter(|pc| pc.i == idx || pc.j == idx)
                    .any(|pc| {
                        let partner = if pc.i == idx { pc.j } else { pc.i };
                        pc.m2_min > legs[partner].mass * legs[partner].mass
                    })
        }
    }
}

/// Refuse a card whose compiled cuts leave one of `forced`'s
/// [`MasslessLimit`]s uncut.
///
/// The run would otherwise report a number set by how far its sampler happens
/// to reach into the logarithm, growing with the budget. MadGraph returns such a
/// number too, its own phase space's effective cutoff. `ptheavy`, which could
/// regulate too, is refused before this check ([`detect_unimplemented`]). MLM's
/// `xqcut` regulates in two ways: through the `ptj` and `mmjj` it rewrites, which
/// reach the compiled cuts, and through its per-event clustering veto
/// ([`kt_veto_applies`], [`kt_veto_regulates`]).
fn refuse_unregulated_limits(
    rc: &RunCard,
    forced: &ForcedResonances,
    by: &Regulators,
) -> Result<(), CutError> {
    let kt_veto = kt_veto_applies(rc);
    match forced
        .massless_limits
        .iter()
        .find(|&&limit| !limit_regulated(limit, by, kt_veto))
    {
        Some(&limit) => Err(unregulated_limit_error(rc, limit, by)),
        None => Ok(()),
    }
}

/// What the user can set to regulate the collinear limit of a photon with a leg of
/// class `partner`, given the isolation settings of the card. A positive `ptgmin`
/// drops `draj`, so that separation is no remedy beside it.
fn photon_regulator(rc: &RunCard, partner: Letter) -> String {
    let separation = format!(
        "dr{}",
        pair_tag(partner, Letter::Photon).unwrap_or_default()
    );
    let on = rc.float("ptgmin") != 0.0;
    let covered = match partner {
        Letter::Jet => true,
        Letter::Lepton | Letter::Photon => rc.get("isoem") == Some(&ParamValue::Bool(true)),
        Letter::B => false,
    };
    match (on, partner) {
        (true, _) if covered => {
            let isolation = "R0gamma > 0 and xn > 0, the isolation cone being empty or its limit \
                             not vanishing at the photon";
            if partner == Letter::Jet && rc.float("ptgmin") > 0.0 {
                isolation.to_string()
            } else {
                format!("{separation} > 0, or {isolation}")
            }
        }
        (true, Letter::B) => format!(
            "{separation} > 0, or maxjetflavor = 5, since the isolation reads partons of the jet \
             class alone"
        ),
        (true, _) => format!("{separation} > 0, or isoEM = T"),
        (false, Letter::Jet) => format!("{separation} > 0, or photon isolation (ptgmin > 0)"),
        (false, Letter::B) => format!("{separation} > 0"),
        (false, _) => {
            format!("{separation} > 0, or photon isolation (ptgmin > 0) with isoEM = T")
        }
    }
}

/// The refusal of an uncut `limit`, naming its legs and the run-card cuts that
/// would regulate it.
fn unregulated_limit_error(rc: &RunCard, limit: MasslessLimit, by: &Regulators) -> CutError {
    let (infos, legs) = (by.infos, by.legs);
    let decay_note = |k: usize| {
        infos[k]
            .uncut_decay
            .then_some("cut_decays = T (cut_decays = F leaves this decay product uncut)")
    };
    let single_regulator = |k: usize, pt_or: &str| -> String {
        if let Some(note) = decay_note(k) {
            return note.to_string();
        }
        match infos[k].letter {
            Some(l) => {
                let c = letter_char(l);
                format!("pt{c} > 0 or {pt_or}{c}")
            }
            None => "no run-card cut, since the leg is in no cut class".to_string(),
        }
    };
    match limit {
        MasslessLimit::FinalCollinear { a, b, coloured } => {
            let (la, lb) = (infos[a].letter, infos[b].letter);
            let parton = |l: Option<Letter>| matches!(l, Some(Letter::Jet | Letter::B));
            if la == Some(Letter::Photon) && parton(lb) || lb == Some(Letter::Photon) && parton(la)
            {
                let (photon, parton) = if la == Some(Letter::Photon) {
                    (a, b)
                } else {
                    (b, a)
                };
                return CutError::UncutPhotonSplitting {
                    photon,
                    parton,
                    pdg: infos[parton].pdg,
                    regulator: decay_note(a).or(decay_note(b)).map_or_else(
                        || photon_regulator(rc, infos[parton].letter.expect("a parton")),
                        str::to_string,
                    ),
                };
            }
            let regulator = match (decay_note(a).or(decay_note(b)), la.zip(lb)) {
                (Some(note), _) => note.to_string(),
                (None, Some((x, y))) => {
                    let tag = pair_tag(x, y).unwrap_or_default();
                    if x == Letter::Jet && y == Letter::Jet && coloured {
                        format!("dr{tag} > 0, mm{tag} > 0 or xqcut > 0")
                    } else if x == y {
                        format!("dr{tag} > 0 or mm{tag} > 0")
                    } else if y == Letter::Photon {
                        photon_regulator(rc, x)
                    } else if x == Letter::Photon {
                        photon_regulator(rc, y)
                    } else {
                        format!("dr{tag} > 0")
                    }
                }
                (None, None) => "no run-card cut, since a leg is in no cut class".to_string(),
            };
            CutError::UncutCollinearSplitting {
                a,
                b,
                pdg_a: infos[a].pdg,
                pdg_b: infos[b].pdg,
                regulator,
            }
        }
        MasslessLimit::InitialCollinear { beam, leg } => CutError::UncutInitialCollinear {
            beam,
            beam_pdg: legs[beam].pdg,
            leg,
            pdg: infos[leg].pdg,
            regulator: single_regulator(leg, "a rapidity maximum eta"),
        },
        MasslessLimit::Soft { leg } => CutError::UncutSoftEmission {
            leg,
            pdg: infos[leg].pdg,
            regulator: single_regulator(leg, "e"),
        },
    }
}

/// Refuse a `cut_decays` exemption, `uncut` naming the exempt outgoing legs,
/// that leaves uncut a massless coloured leg which descends from no forced line
/// in some diagram of `forced`.
///
/// In that diagram the leg is a core parton, whose emission off a beam or
/// another parton is collinear-singular: the integrand grows as `1/pT²` on the
/// uncut region and σ diverges logarithmically. The channels would not show it,
/// because [`Cuts::spacelike_floor`] caps every spacelike transfer at the
/// hardest `pT` threshold, which bounds the accepted region only while every such
/// leg is cut; the run would report a finite, wrong σ. An exemption of legs that
/// are decay products in every diagram never trips this.
fn refuse_ir_unsafe_exemption(
    uncut: u64,
    forced: &ForcedResonances,
    legs: &[ExternalLeg],
) -> Result<(), CutError> {
    let unsafe_legs = uncut & forced.massless_coloured_core;
    if unsafe_legs == 0 {
        return Ok(());
    }
    let leg = unsafe_legs.trailing_zeros() as usize;
    let pdg = legs
        .iter()
        .filter(|l| l.is_final)
        .nth(leg)
        .map_or(0, |l| l.pdg);
    Err(CutError::IrUnsafeExemption { leg, pdg })
}

/// The forced lines of one diagram.
pub(crate) fn forced_lines(diagram: &Diagram, model: &EvaluatedModel) -> Vec<ForcedLine> {
    let n_in = diagram.n_in;
    diagram
        .props
        .iter()
        .enumerate()
        .filter(|(_, p)| p.onshell == OnShell::Forced)
        .filter_map(|(i, p)| {
            let side = diagram.final_state_side(PropIdx(i))?;
            let slots = side
                .iter()
                .filter(|l| l.0 >= n_in)
                .fold(0u64, |m, l| m | (1u64 << (l.0 - n_in)));
            Some(ForcedLine {
                slots,
                mass: model.mass(p.particle),
                width: model.width(p.particle),
            })
        })
        .collect()
}

/// One forced line as the compiled filter tests it.
#[derive(Clone, Debug, PartialEq)]
struct WindowCut {
    /// Indices into the momentum slice given to [`Cuts::pass`].
    members: Vec<usize>,
    mass: f64,
    /// `bwcutoff` times the line's window width.
    half_width: f64,
}

/// One external leg's identity, the classification input for [`Cuts::compile`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExternalLeg {
    /// PDG code (signed).
    pub(crate) pdg: i32,
    /// Pole mass in GeV.
    pub mass: f64,
    /// True for final-state legs (cuts apply); false for incoming beams.
    pub is_final: bool,
    /// No electric charge and no colour, by the model. Only the missing-momentum
    /// cut reads it, to refuse an unseen particle it would not count; false unless
    /// [`ExternalLeg::with_neutral_colourless`] says otherwise.
    neutral_colourless: bool,
}

impl ExternalLeg {
    pub fn incoming(pdg: i32, mass: f64) -> Self {
        Self {
            pdg,
            mass,
            is_final: false,
            neutral_colourless: false,
        }
    }
    pub fn outgoing(pdg: i32, mass: f64) -> Self {
        Self {
            pdg,
            mass,
            is_final: true,
            neutral_colourless: false,
        }
    }
    /// The leg, marked as carrying neither electric charge nor colour or not.
    pub fn with_neutral_colourless(self, neutral_colourless: bool) -> Self {
        Self {
            neutral_colourless,
            ..self
        }
    }
}

#[derive(Debug, Error)]
pub enum CutError {
    #[error(
        "run card activates cut '{name}' (= {value}, MG default {default}) which is not implemented; \
         implement it or restore the default before integrating"
    )]
    UnimplementedCutActive {
        name: String,
        value: String,
        default: String,
    },
    #[error("run card's {field} = {value} is refused: {reason}")]
    PdgCutRefused {
        field: &'static str,
        value: String,
        reason: String,
    },
    /// A missing-momentum bound beside an unseen particle that it would not count.
    #[error(
        "the run card cuts on missing transverse momentum (misset or missetmax) and the final \
         state has a neutral colourless particle from outside the Standard Model (PDG {pdg}), \
         which the cut would leave out: like MadGraph's, it sums the neutrinos alone. If the \
         particle is invisible, add '{} = pdgs_as_neutrinos' to the run card (a comma-separated \
         list of PDG codes), which counts it as a neutrino in misset, missetmax, mmnl, ptllmin \
         and ptllmax; if it is not, take the cut off",
        .pdg.unsigned_abs()
    )]
    UncountedInvisible { pdg: i32 },
    /// A value of an implemented cut parameter whose MadGraph treatment is not
    /// reproduced at the card's other settings.
    #[error("run card's {field} = {value} is refused: {reason}")]
    ValueRefused {
        field: &'static str,
        value: String,
        reason: String,
    },
    #[error(
        "cut_decays = F would leave final-state leg {leg} (PDG {pdg}) uncut, but it is a \
         massless coloured core parton in a kept diagram: the exemption is IR-unsafe, its \
         collinear region diverges, and the channels' spacelike floor would cap it silently"
    )]
    IrUnsafeExemption { leg: usize, pdg: i32 },
    #[error(
        "cut_decays = F gives this subprocess's pairings of identical particles across decays \
         {count} distinct sets of exempt decay products; at most 64 are supported"
    )]
    TooManyPairingExemptions { count: usize },
    #[error(
        "final-state photon (outgoing leg {photon}) and massless coloured parton (outgoing leg \
         {parton}, PDG {pdg}) meet at a vertex of a kept diagram, and the run card leaves their \
         collinear limit uncut: no ΔR minimum between them and no photon isolation that covers the \
         parton. The q → qγ splitting then diverges logarithmically and any cross section reported \
         is set by how far the sampler reaches into it; regulate it with {regulator}"
    )]
    UncutPhotonSplitting {
        photon: usize,
        parton: usize,
        pdg: i32,
        regulator: String,
    },
    #[error(
        "final-state legs {a} (PDG {pdg_a}) and {b} (PDG {pdg_b}) split off one massless \
         propagator in a kept diagram, and the run card leaves their collinear limit uncut: the \
         propagator diverges as the two become collinear whatever their transverse momenta, σ \
         diverges logarithmically, and any cross section reported is set by how far the sampler \
         reaches into it; regulate it with {regulator}"
    )]
    UncutCollinearSplitting {
        a: usize,
        b: usize,
        pdg_a: i32,
        pdg_b: i32,
        regulator: String,
    },
    #[error(
        "final-state leg {leg} (PDG {pdg}) leaves incoming leg {beam} (PDG {beam_pdg}) through a \
         massless spacelike propagator in a kept diagram, and the run card leaves its collinear \
         limit with the beam uncut: the propagator diverges as the leg becomes collinear with \
         the beam, σ diverges logarithmically, and any cross section reported is set by how far \
         the sampler reaches into it; regulate it with {regulator}"
    )]
    UncutInitialCollinear {
        beam: usize,
        beam_pdg: i32,
        leg: usize,
        pdg: i32,
        regulator: String,
    },
    #[error(
        "final-state massless vector boson (outgoing leg {leg}, PDG {pdg}) is emitted off an \
         external line in a kept diagram, and the run card leaves its soft limit uncut: the \
         emitting propagator diverges as the boson's energy vanishes, σ diverges \
         logarithmically, and any cross section reported is set by how far the sampler reaches \
         into it; regulate it with {regulator}"
    )]
    UncutSoftEmission {
        leg: usize,
        pdg: i32,
        regulator: String,
    },
}

/// The MadGraph letter class of a final-state leg used for pairwise cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Letter {
    Jet,
    B,
    Lepton,
    Photon,
}

#[derive(Clone, Copy, Debug)]
struct LegInfo {
    /// Index into the momentum slice given to [`Cuts::pass`].
    idx: usize,
    pdg: i32,
    letter: Option<Letter>,
    /// Counts as missing momentum: a neutrino, or a code the card's
    /// `pdgs_as_neutrinos` lists (`is_a_nu`, `setcuts.f:235`).
    counts_as_neutrino: bool,
    /// Single-leg and pairwise dr/mass cuts apply (mass ≤ 20 GeV, not a neutrino,
    /// and not a decay product under `cut_decays = F`).
    do_cuts: bool,
    /// A decay product under `cut_decays = F`: the one exclusion the per-PDG
    /// cuts read (`setcuts.f:322`), where `do_cuts` also covers mass and
    /// neutrino flavour.
    uncut_decay: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SingleLegCut {
    idx: usize,
    pt_min: f64,
    pt_max: f64,
    e_min: f64,
    e_max: f64,
    eta_min: f64,
    eta_max: f64,
}

impl SingleLegCut {
    /// Every threshold at a value no momentum fails.
    fn inactive(idx: usize) -> Self {
        SingleLegCut {
            idx,
            pt_min: 0.0,
            pt_max: -1.0,
            e_min: 0.0,
            e_max: -1.0,
            eta_min: 0.0,
            eta_max: -1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PairCut {
    i: usize,
    j: usize,
    /// signed-square ΔR lower bound (`dr·|dr|`); 0 = inactive.
    dr2_min: f64,
    /// signed-square ΔR upper bound (`dr·|dr|`); < 0 = inactive.
    dr2_max: f64,
    /// signed-square invariant-mass lower bound; 0 = inactive.
    m2_min: f64,
    /// signed-square invariant-mass upper bound; < 0 = inactive.
    m2_max: f64,
    /// signed-square pair-pT lower bound; 0 = inactive.
    ptll2_min: f64,
    /// signed-square pair-pT upper bound; < 0 = inactive.
    ptll2_max: f64,
}

impl PairCut {
    fn is_active(&self) -> bool {
        self.dr2_min > 0.0
            || self.dr2_max >= 0.0
            || self.m2_min != 0.0
            || self.m2_max >= 0.0
            || self.ptll2_min > 0.0
            || self.ptll2_max >= 0.0
    }
}

/// Combined-lepton-plus-neutrino invariant-mass window (`mmnl`).
#[derive(Clone, Debug, PartialEq)]
struct MmnlCut {
    min: f64,
    max: f64,
    /// Indices of final-state leptons and neutrinos whose momenta are summed.
    members: Vec<usize>,
}

/// The scalar-sum transverse-momentum cuts (`cuts.f:874-913`): `htj`, the sum
/// over the jet-class legs, and the inclusive `iht`, that sum plus the b-class
/// legs. Membership is the leg's class alone, not its `do_cuts` flag, because
/// `cuts.f:524-534` fills the sums from `is_a_j` / `is_a_b` without reading it:
/// decay products under `cut_decays = F` and legs above 20 GeV count.
#[derive(Clone, Debug, PartialEq)]
struct HtCut {
    /// Indices of the jet-class final legs.
    jets: Vec<usize>,
    /// Indices of the b-class final legs.
    bjets: Vec<usize>,
    /// `htjmin`; a sum below it fails (`<`, so the threshold itself passes).
    htj_min: f64,
    /// `htjmax`; < 0 = inactive.
    htj_max: f64,
    /// `ihtmin`.
    iht_min: f64,
    /// `ihtmax`; < 0 = inactive.
    iht_max: f64,
}

impl HtCut {
    /// The minimum no point can pass: a sum over no leg is zero.
    fn unmet(&self) -> Option<UnmetMinimum> {
        let (no_jet, no_b) = (self.jets.is_empty(), self.bjets.is_empty());
        let (cut, value, class) = if self.htj_min > 0.0 && no_jet {
            ("htjmin", self.htj_min, "jet")
        } else if self.iht_min > 0.0 && no_jet && no_b {
            ("ihtmin", self.iht_min, "jet or b quark")
        } else {
            return None;
        };
        Some(UnmetMinimum {
            cut,
            value,
            needed: 1,
            members: 0,
            class,
        })
    }
}

/// The transverse-momentum cuts on the pT-ranked members of one class: the
/// jets (`ptj1min`–`ptj4min`, `ptj1max`–`ptj4max`, `cuts.f:816-871`) or the
/// charged leptons (`ptl1min`–`ptl4min`, `ptl1max`–`ptl4max`, `cuts.f:916-972`),
/// copied unchanged into `ptjmin4`/`ptjmax4` and `ptlmin4`/`ptlmax4`
/// (`setcuts.f:488-496`, `:514-522`).
///
/// - **Members** are the jet-class legs (`is_a_j`, `cuts.f:525-529`: gluons and
///   quarks up to `maxjetflavor`, so a b-class leg is not ranked) or the charged
///   leptons (`is_a_l`, `cuts.f:925-930`). Neither block reads `do_cuts`: decay
///   products under `cut_decays = F` and legs above 20 GeV are ranked and cut,
///   as the run-card template says ("sorted cuts always apply",
///   `Cards/run_card.dat:102`).
/// - **Ordering** is by transverse momentum, hardest first (`cuts.f:826-835`,
///   `:943-952`).
/// - **Existence**: a positive `pt{N}min` fails every point with fewer than `N`
///   members (`cuts.f:817-820`, `:934-937`). A maximum alone requires nothing.
/// - **Bounds**: the `N`-th hardest member, `N ≤ min(members, 4)`, fails below
///   `pt{N}min` (`<`) and, when `pt{N}max ≥ 0`, above it (`>`); a point fails
///   when any ranked member fails (`cuts.f:848-864` with `jetor`, which
///   `setcuts.f:509` sets from `cutuse = 0`, and `:957-965`, where the leptons
///   have no `cutuse` and always take "any"). `cutuse = 1` with an active jet
///   bound is refused ([`cutuse_refusal`]).
#[derive(Clone, Debug, PartialEq)]
struct RankCut {
    /// Indices of the class's final legs.
    members: Vec<usize>,
    /// `pt1min`–`pt4min`; at or below zero a rank has no minimum.
    min: [f64; 4],
    /// `pt1max`–`pt4max`; < 0 = inactive.
    max: [f64; 4],
}

impl RankCut {
    /// The rank cuts of one class, or `None` when no bound is active: the guard
    /// `cuts.f:920-922` reads before the lepton block. The jet block runs
    /// unguarded, and with no bound active it rejects nothing.
    fn of(members: Vec<usize>, min: [f64; 4], max: [f64; 4]) -> Option<RankCut> {
        let active = min.iter().any(|&m| m > 0.0) || max.iter().any(|&m| m >= 0.0);
        active.then_some(RankCut { members, min, max })
    }

    /// Whether some minimum is positive, which also rejects every point at which
    /// the members carry no transverse momentum.
    fn has_min(&self) -> bool {
        self.min.iter().any(|&m| m > 0.0)
    }

    /// The transverse-momentum minimum every member is held above: of `n ≤ 4`
    /// members the softest is the `n`-th hardest, held above `pt{n}min`, and a
    /// positive minimum on a higher rank leaves no point at all. Zero for more
    /// than four members.
    fn every_member_floor(&self) -> f64 {
        let n = self.members.len();
        if n == 0 || n > 4 {
            return 0.0;
        }
        self.min[n - 1..].iter().fold(0.0f64, |a, &m| a.max(m))
    }

    /// A lower bound on the members' summed transverse momentum, given each
    /// member's own transverse-momentum minimum in `own` (one per member, any
    /// order, `0` for none). The `k`-th hardest member is held above `pt{k}min`
    /// and above every higher rank's minimum, whose member must exist and be no
    /// harder; and since every member is above its own minimum, the `k`-th
    /// hardest is above the `k`-th largest of those minima.
    fn pt_sum_floor(&self, own: &[f64]) -> f64 {
        let mut own = own.to_vec();
        own.sort_by(|a, b| b.total_cmp(a));
        own.iter()
            .enumerate()
            .map(|(k, &a)| {
                let rank = self
                    .min
                    .get(k..)
                    .map_or(0.0, |m| m.iter().fold(0.0f64, |x, &y| x.max(y)));
                a.max(rank)
            })
            .sum()
    }
}

/// The rank cuts of `class`'s members as the card sets them.
fn rank_cut(rc: &RunCard, infos: &[LegInfo], class: Letter) -> Option<RankCut> {
    let c = letter_char(class);
    let bound = |n: usize, side: &str| rc.float(&format!("pt{c}{n}{side}"));
    let members = infos
        .iter()
        .filter(|i| i.letter == Some(class))
        .map(|i| i.idx)
        .collect();
    RankCut::of(
        members,
        [1, 2, 3, 4].map(|n| bound(n, "min")),
        [1, 2, 3, 4].map(|n| bound(n, "max")),
    )
}

/// A transverse-momentum minimum, of one ranked leg or of a scalar sum, that no
/// point of a final state can pass for want of legs ([`Cuts::unmet_minimum`]).
#[derive(Clone, Debug, PartialEq)]
pub struct UnmetMinimum {
    /// The run-card parameter, `ptj2min` or `htjmin`.
    pub cut: &'static str,
    /// Its value (GeV).
    pub value: f64,
    /// How many legs of its class it asks for.
    pub needed: usize,
    /// How many the final state has.
    pub members: usize,
    /// The class, `jet`, `charged lepton`, `jet or b quark`, or for `misset` a
    /// particle that does not count as missing.
    pub class: &'static str,
}

impl std::fmt::Display for UnmetMinimum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} = {} needs {} {}{} and the final state has {}",
            self.cut,
            self.value,
            self.needed,
            self.class,
            if self.needed == 1 { "" } else { "s" },
            self.members
        )
    }
}

/// The name of the `n`-th rank minimum of class `c` (`'j'` or `'l'`).
fn rank_min_name(c: char, n: usize) -> &'static str {
    const JET: [&str; 4] = ["ptj1min", "ptj2min", "ptj3min", "ptj4min"];
    const LEPTON: [&str; 4] = ["ptl1min", "ptl2min", "ptl3min", "ptl4min"];
    if c == 'j' {
        JET[n - 1]
    } else {
        LEPTON[n - 1]
    }
}

/// The lepton term of MadEvent's `smin` (`setcuts.f:632-675`) without
/// its `misset²` argument, `max(smin_p², smin_m, mmnl², ptllmin²)`, or `None`
/// when the subprocess has no charged lepton among the legs that loop reads (every
/// final-state leg but the last).
///
/// The arithmetic is the Fortran's, leg by leg in process order: each lepton adds
/// its transverse floor to `smin_p` (the cut ones the larger of `el`, `ptl` and,
/// by position, `xptl` and the `ptl<n>min`; the uncut ones only the rank
/// minima), subtracts its mass squared from `smin_m`, and the cut ones add
/// `mmll²` per pair.
fn lepton_floor_term(rc: &RunCard, legs: &[ExternalLeg], infos: &[LegInfo]) -> Option<f64> {
    let counted = infos.split_last().map_or(&[][..], |(_, rest)| rest);
    let rank_min = |from: usize| {
        (from..=4)
            .map(|n| rc.float(&format!("ptl{n}min")))
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let (el, ptl, xptl) = (rc.float("el"), rc.float("ptl"), rc.float("xptl"));
    let (mut smin_p, mut smin_m) = (0.0_f64, 0.0_f64);
    let (mut nb_l, mut nb_nocut) = (0usize, 0usize);
    for info in counted.iter().filter(|i| i.letter == Some(Letter::Lepton)) {
        nb_l += 1;
        smin_m -= legs[info.idx].mass.powi(2);
        let floor = if info.do_cuts {
            match nb_l {
                1 => el.max(ptl).max(xptl).max(0.0).max(rank_min(1)),
                2 | 3 => el.max(ptl).max(0.0).max(rank_min(nb_l)),
                4 => el.max(ptl).max(rc.float("ptl4min")).max(0.0),
                _ => el.max(ptl).max(0.0),
            }
        } else {
            nb_nocut += 1;
            match nb_l {
                1 => xptl.max(0.0).max(rank_min(1)),
                2 | 3 => rank_min(nb_l).max(0.0),
                4 => rc.float("ptl4min").max(0.0),
                _ => 0.0,
            }
        };
        smin_p += floor;
    }
    if nb_l == 0 {
        return None;
    }
    let cut = (nb_l - nb_nocut) as f64;
    if cut > 0.0 {
        smin_m += cut * (cut - 1.0) / 2.0 * rc.float("mmll").powi(2);
    }
    Some(
        smin_p
            .powi(2)
            .max(smin_m)
            .max(rc.float("mmnl").powi(2))
            .max(rc.float("ptllmin").powi(2)),
    )
}

/// Refuse a negative `misset` on a subprocess where `setcuts.f:675` makes
/// `misset²` the lepton term of MadEvent's `smin`.
///
/// `smin = max(smin_p², smin_m, mmnl², ptllmin², misset²)` is added, with the
/// other classes' terms, to the scale of MadEvent's `τ` map, so at `misset = -1`
/// (the older template's off value) a process whose lepton cuts all sit below
/// 1 GeV has that scale raised by up to 1 GeV² over what the cuts allow. The
/// scale removes no phase space (module notes, "MadEvent's `smin`"): as a cut a
/// negative `misset` is off, and the cross section is the one of the other cuts.
/// What changes is MadEvent's sampling of the interval between the cuts' own
/// floor and the raised scale, which a run of ordinary length draws next to
/// nothing in. The card is refused because the two programs then sample that
/// interval differently and no reference run has measured by how much a quoted
/// cross section or an event sample moves; it is not refused for want of a
/// definite cross section.
///
/// Where a lepton cut puts any other argument above `misset²` the term drops out
/// of the max and the negative value is inert. The default `ptl = 10` is one.
fn refuse_misset_floor(
    rc: &RunCard,
    legs: &[ExternalLeg],
    infos: &[LegInfo],
) -> Result<(), CutError> {
    let misset = rc.float("misset");
    if misset >= 0.0 {
        return Ok(());
    }
    match lepton_floor_term(rc, legs, infos) {
        Some(term) if misset * misset > term => Err(CutError::ValueRefused {
            field: "misset",
            value: misset.to_string(),
            reason: format!(
                "setcuts.f:675 squares it into the scale MadEvent's τ map starts from, and on \
                 this process the lepton cuts leave that term at {term} GeV², below misset² = \
                 {} GeV², so MadEvent samples the ŝ between the two with almost no points, \
                 which is not reproduced; set misset = 0, which cuts the same, or raise a \
                 lepton cut so that its term exceeds misset²",
                misset * misset
            ),
        }),
        _ => Ok(()),
    }
}

/// Refuse the card on which the scale of MadEvent's `τ` map from a ranked class
/// can rise above the cuts.
///
/// `setcuts.f:534-566` (jets) and `:639-670` (leptons) add one term per member,
/// in leg order, to the class's transverse sum: a cut member (`do_cuts`) takes
/// `max(e{c}, pt{c}, …, pt{k}min, …)` and an uncut one only the rank minima.
/// With every member cut, or none, that sum is a lower bound on the members'
/// summed transverse momentum, which `√ŝ` bounds.
/// Where a class mixes the two (decay products under `cut_decays = F`, or a jet
/// above 20 GeV, beside cut members) with a positive rank minimum and a
/// positive single-leg minimum, the rank minimum can land on an uncut member's
/// term while the hardest member is a cut one, counting the hardest member's
/// bound twice: MadEvent then draws almost no point between what the cuts allow
/// and that scale, though its cross section includes the interval (module notes,
/// "MadEvent's `smin`").
fn refuse_rank_smin_overcount(
    rc: &RunCard,
    infos: &[LegInfo],
    r: &RankCut,
) -> Result<(), CutError> {
    if !r.has_min() {
        return Ok(());
    }
    let members: Vec<&LegInfo> = infos
        .iter()
        .filter(|i| r.members.contains(&i.idx))
        .collect();
    let Some(letter) = members.first().and_then(|i| i.letter) else {
        return Ok(());
    };
    let cut = members.iter().filter(|i| i.do_cuts).count();
    if cut == 0 || cut == members.len() {
        return Ok(());
    }
    let c = letter_char(letter);
    let single = rc.float(&format!("pt{c}")).max(rc.float(&format!("e{c}")));
    if single <= 0.0 {
        return Ok(());
    }
    let n = (1..=4).find(|&n| r.min[n - 1] > 0.0).unwrap_or(1);
    Err(CutError::ValueRefused {
        field: rank_min_name(c, n),
        value: r.min[n - 1].to_string(),
        reason: format!(
            "this subprocess ranks {cut} cut and {} uncut {} (decay products under \
             cut_decays = F, or legs above 20 GeV) together, and with pt{c} or e{c} positive \
             the scale of MadGraph's tau map (setcuts.f smin) can count the hardest one's bound \
             twice and leave points that pass every cut almost unsampled, which is not reproduced",
            members.len() - cut,
            if c == 'j' { "jets" } else { "charged leptons" }
        ),
    })
}

/// The rank cuts on one point ([`RankCut`]).
fn rank_ok<F: Real>(r: &RankCut, momenta: &[LorentzVector<F>]) -> F::Mask {
    let n = r.members.len();
    if r.min[n.min(4)..].iter().any(|&m| m > 0.0) {
        return F::Mask::splat(false);
    }
    // The four hardest transverse momenta in descending order, by insertion: the
    // new value enters at slot `min(k, 4)` and moves up past every value it
    // exceeds. `moving` is the lanes whose value has not yet stopped, so each
    // lane makes exactly the moves a scalar insertion of its own value makes.
    let mut top = [F::zero(); 4];
    for (k, &i) in r.members.iter().enumerate() {
        let pt = transverse(momenta[i]);
        let mut moving = F::Mask::splat(true);
        for j in (0..k.min(4)).rev() {
            if !moving.any() {
                break;
            }
            let up = moving & pt.gt_mask(top[j]);
            if j + 1 < 4 {
                let stop = moving & !up;
                top[j + 1] = F::select(up, top[j], F::select(stop, pt, top[j + 1]));
            }
            moving = up;
        }
        if k < 4 || moving.any() {
            top[0] = F::select(moving, pt, top[0]);
        }
    }
    let mut ok = F::Mask::splat(true);
    for (k, &t) in top.iter().enumerate().take(n.min(4)) {
        let low = t.lt_mask(c::<F>(r.min[k]));
        let out = if r.max[k] >= 0.0 {
            low | t.gt_mask(c::<F>(r.max[k]))
        } else {
            low
        };
        ok = ok & !out;
        if !ok.any() {
            break;
        }
    }
    ok
}

/// A compiled, process-specific cut filter.
///
/// Equality is equality of the filter, not of the process it was compiled for:
/// every field is a leg *index* and a threshold, with the PDG codes and the
/// [`Letter`] classes already consumed by [`Cuts::compile`]. Two processes whose
/// legs classify the same way therefore compile to equal filters, which is what
/// lets a caller check that a set of subprocesses shares one cut indicator.
#[derive(Clone, Debug, PartialEq)]
pub struct Cuts {
    /// Indices of incoming legs (their momentum sum defines ŝ).
    incoming: Vec<usize>,
    /// Indices of final-state legs, in the order given to [`Cuts::compile`]. Bit
    /// `k` of a [`Cuts::timelike_floor`] subsystem names `finals[k]`.
    finals: Vec<usize>,
    shat_min_sq: f64,
    shat_max_sq: f64,
    single: Vec<SingleLegCut>,
    pairs: Vec<PairCut>,
    mmnl: Option<MmnlCut>,
    ht: Option<HtCut>,
    /// The missing-transverse-momentum cut, `None` when it is off or no outgoing
    /// leg counts.
    missing_et: Option<MissingEtCut>,
    /// Photon isolation, `None` when it is off or no outgoing leg is a photon.
    isolation: Option<Isolation>,
    /// The jets' pT-ranked cuts, `None` when none is active.
    jet_rank: Option<RankCut>,
    /// The charged leptons' pT-ranked cuts, `None` when none is active.
    lepton_rank: Option<RankCut>,
    shat_min_hint: f64,
    /// An upper bound on ŝ (GeV²) the decay-chain windows imply, infinite where
    /// they imply none ([`Cuts::shat_max`]).
    shat_max_hint: f64,
    /// The decay-chain windows, one list per set of lines some diagram forces; a
    /// point passes when every window of one list holds. Empty without a decay
    /// chain.
    windows: Vec<Vec<WindowCut>>,
    /// `bwcutoff`, the window half-width in widths.
    bwcutoff: f64,
    /// Under the pairing-weighted `cut_decays = F` exemption, one complete filter
    /// per distinct exemption, bit `k` of [`Cuts::pass_pairings`] naming the
    /// `k`-th; empty otherwise. The fields above are then the filter that exempts
    /// every leg some pairing exempts: it accepts every point a pairing filter
    /// accepts, so every bound read off it holds over their union.
    pairings: Vec<PairingFilter>,
}

/// The filter of the pairings whose decay products are `exempt`: the run card's
/// cuts with those legs exempt and every other leg cut.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PairingFilter {
    exempt: u64,
    cuts: Cuts,
}

/// Cut parameters implemented by [`Cuts::compile`]; every other `cut=`-tagged
/// parameter is parse-and-detect.
const UNIMPLEMENTED_CUTS: &[&str] = &[
    "ptheavy",
    "xptj",
    "xptb",
    "xpta",
    "xptl",
    "ht2min",
    "ht3min",
    "ht4min",
    "ht2max",
    "ht3max",
    "ht4max",
    "xetamin",
    "deltaeta",
    "ktdurham",
    "dparameter",
    "ptlund",
    "pt_max_pdg",
    "E_min_pdg",
    "E_max_pdg",
    "eta_min_pdg",
    "eta_max_pdg",
    "mxx_min_pdg",
];

/// Cut parameters that read as off at any value at or below zero, so only a
/// positive value is refused.
///
/// `xptj`, `xptb`, `xpta`, `xptl` are "at least one jet (photon, b, lepton) with
/// `pT > xpt*`". Every MadGraph read of them is guarded by `> 0` or folded
/// through `max(·, 0)`: the cut itself (`cuts.f:981`, `:994`, `:1007`,
/// `:1020`), the `smin` hint (`setcuts.f:540`, `:584`, `:591`, `:613`, `:622`,
/// `:645`, `:659`), the grouped-subprocess consistency report (`setcuts.f:752`,
/// `:760`, `:763`, `:772`) and the reset for a process without the class
/// (`setcuts.f:835-879`). `reweight.f`, `setscales.f` and `initcluster.f`
/// declare the common block and read none of the four.
///
/// `ptheavy` is guarded `> 0` at `cuts.f:390` and `setcuts.f:781`.
const NONPOSITIVE_IS_OFF: &[&str] = &["xptj", "xptb", "xpta", "xptl", "ptheavy"];

/// `ht2max`–`ht4max`: an upper bound on the summed pT of the two, three or four
/// hardest jets, tested as `htjmax4(i).ge.0d0.and.htj.gt.htjmax4(i)`
/// (`cuts.f:883-884`), so any negative value is off. The sum of
/// `n` jets' transverse momenta cannot exceed their total energy, which cannot
/// exceed `sqrt(s_hat)`, and head-on beams collide at `sqrt(s_hat) <= ebeam1 +
/// ebeam2`: a bound at or above that sum cannot exclude any point either. The
/// templates that write the "off" value as 100000 land there at any collider
/// below 50 TeV per beam. `setcuts.f` only copies the bounds (`:502-504`) and
/// reports them in the grouped-subprocess consistency check when `>= 0`
/// (`:752-772`); the `smin` hint reads the minima alone.
const HT_MAXIMA: &[&str] = &["ht2max", "ht3max", "ht4max"];

/// The PDG codes `banner.py:4722` means to refuse a per-PDG cut on: the light
/// quarks, the b, the charged leptons, the gluon and the photon, whose class
/// cuts the per-PDG block would replace. The pinned `banner.py` compares the
/// card's string keys against these integers, so the test never fires and
/// MadEvent applies the cut, replacing the class's pT, energy and rapidity
/// cuts with the per-PDG ones; refusing the card is what MadGraph intends and
/// keeps both sides out of that path.
const PDG_CUT_LIGHT: &[u32] = &[1, 2, 3, 4, 5, 11, 13, 15, 21, 22];

/// `run.inc`'s `pdg_cut(0:25)`: at most 25 distinct PDG codes
/// (`banner.py:4714`).
const PDG_CUT_MAX_ENTRIES: usize = 25;

/// MadGraph's per-PDG transverse-momentum minimum, `pt_min_pdg`, as
/// `banner.py:4700-4760` turns it into `pdg_cut` / `ptmin4pdg`: one threshold
/// per listed `|PDG|`, applied to particle and antiparticle alike.
#[derive(Clone, Debug, Default, PartialEq)]
struct PdgPtMin {
    entries: Vec<(u32, f64)>,
}

impl PdgPtMin {
    /// MadGraph's `pdg_cut` list as `banner.py:4708-4750` builds it from the
    /// card: the codes of `pt_min_pdg` with their thresholds, and the codes
    /// `mxx_only_part_antipart` lists, whatever value it gives them, at the
    /// per-PDG defaults (`pT ≥ 0`). A listed leg's class cuts are replaced by
    /// its per-PDG cuts either way (`setcuts.f:318-334`).
    ///
    /// Both fields share MadGraph's refusals: a negative code (`banner.py:4717`),
    /// more than 25 codes in all (`:4714`), and the light codes MadGraph means to
    /// refuse ([`PDG_CUT_LIGHT`]). Code 0 is refused too: it names no particle,
    /// and listed first it would read as the empty list (`setcuts.f:318` tests
    /// `pdg_cut(1).ne.0`) and drop every other entry. An `mxx_only_part_antipart`
    /// with no `default` key that leaves a `pt_min_pdg` code without a value is
    /// refused as `banner.py:4749` refuses it, and so is a value that is not a
    /// boolean.
    fn from_card(rc: &RunCard) -> Result<Self, CutError> {
        let mut entries: Vec<(u32, f64)> = Vec::new();
        let pt_text = rc
            .get("pt_min_pdg")
            .map(|v| v.as_str().to_string())
            .unwrap_or_default();
        let refuse_pt = |reason: String| CutError::PdgCutRefused {
            field: "pt_min_pdg",
            value: format!("'{pt_text}'"),
            reason,
        };
        for (key, value) in parse_pdg_dict(&pt_text).map_err(refuse_pt)? {
            let Some(pdg) = pdg_cut_code(&key).map_err(refuse_pt)? else {
                continue;
            };
            let pt: f64 = value
                .parse()
                .map_err(|_| refuse_pt(format!("'{value}' is not a number")))?;
            match entries.iter_mut().find(|(p, _)| *p == pdg) {
                Some(entry) => entry.1 = pt,
                None => entries.push((pdg, pt)),
            }
        }

        let mxx_text = rc
            .get("mxx_only_part_antipart")
            .map(|v| v.as_str().to_string())
            .unwrap_or_default();
        let refuse_mxx = |reason: String| CutError::PdgCutRefused {
            field: "mxx_only_part_antipart",
            value: format!("'{mxx_text}'"),
            reason,
        };
        // A braced dict replaces MadGraph's `{'default': False}` outright; any
        // other spelling adds one key to it (`banner.py:1218-1260`).
        let replaces_default = mxx_text.trim().is_empty() || mxx_text.trim().starts_with('{');
        let mut has_default = !replaces_default;
        let mut mxx_codes: Vec<u32> = Vec::new();
        for (key, value) in parse_pdg_dict(&mxx_text).map_err(refuse_mxx)? {
            if !is_python_bool(&value) {
                return Err(refuse_mxx(format!("'{value}' is not a boolean")));
            }
            if key == "default" {
                has_default = true;
            }
            let Some(pdg) = pdg_cut_code(&key).map_err(refuse_mxx)? else {
                continue;
            };
            mxx_codes.push(pdg);
            if !entries.iter().any(|(p, _)| *p == pdg) {
                entries.push((pdg, 0.0));
            }
        }
        if !has_default {
            if let Some((pdg, _)) = entries.iter().find(|(p, _)| !mxx_codes.contains(p)) {
                return Err(refuse_mxx(format!(
                    "it has no 'default' key and no value for PDG {pdg}, which pt_min_pdg \
                     lists; MadGraph raises on that card (banner.py:4749)"
                )));
            }
        }

        if entries.len() > PDG_CUT_MAX_ENTRIES {
            return Err(CutError::PdgCutRefused {
                field: "pt_min_pdg and mxx_only_part_antipart",
                value: format!("'{pt_text}' and '{mxx_text}'"),
                reason: format!(
                    "{} PDG codes are listed and MadGraph allows at most \
                     {PDG_CUT_MAX_ENTRIES} (banner.py:4714)",
                    entries.len()
                ),
            });
        }
        Ok(Self { entries })
    }

    /// Refuse the cards on which MadEvent's `smin` from the per-PDG cuts can
    /// exceed what the cuts allow, and so leave phase space almost unsampled.
    ///
    /// `setcuts.f:678-690` counts the legs of the `i`-th listed code with
    /// `abs(idup(i,1,iproc)).eq.pdg_cut(i)` and `do_cuts(i)`, the list index
    /// where the leg index `j` is meant. The test then does not depend on `j`:
    /// it fails on every iteration, adding nothing, or passes on all
    /// `nexternal − nincoming + 1` of them, adding that many times
    /// `pmass(nexternal)² + ptmin²` to `smin`, the scale of its
    /// `τ` map. Legs 1 and 2 are incoming partons, whose
    /// codes are refused here, so the overcount needs at least three listed
    /// codes and a listed outgoing leg with `do_cuts` set: at most 20 GeV, not
    /// a neutrino, not an uncut decay product. Which code is `i`-th is the
    /// iteration order of a Python set of strings (`banner.py:4726`), so
    /// whether a given run overcounts depends on its hash seed and cannot be
    /// reproduced; such a card is refused, whatever leg position it lists.
    fn refuse_smin_overcount(&self, infos: &[LegInfo]) -> Result<(), CutError> {
        if self.entries.len() < 3 {
            return Ok(());
        }
        let Some(leg) = infos
            .iter()
            .find(|i| i.do_cuts && self.threshold(i.pdg).is_some())
        else {
            return Ok(());
        };
        Err(CutError::PdgCutRefused {
            field: "pt_min_pdg and mxx_only_part_antipart",
            value: format!("{:?}", self.entries),
            reason: format!(
                "it lists {} codes and the outgoing PDG {} at or below 20 GeV, which \
                 setcuts.f:681 counts once per leg of the process when the code's place in \
                 MadGraph's hash-ordered pdg_cut list matches the leg's: its smin then \
                 exceeds what the cut allows and leaves phase space almost unsampled, in a \
                 run-dependent way",
                self.entries.len(),
                leg.pdg
            ),
        })
    }

    /// The threshold for an outgoing leg of code `pdg`, if its `|PDG|` is listed.
    fn threshold(&self, pdg: i32) -> Option<f64> {
        let a = pdg.unsigned_abs();
        self.entries
            .iter()
            .find(|(p, _)| *p == a)
            .map(|(_, pt)| *pt)
    }
}

/// A `pdg_cut` key as a code: `None` for the two bookkeeping keys
/// `banner.py:4712` drops, otherwise the code or the reason MadGraph refuses it.
fn pdg_cut_code(key: &str) -> Result<Option<u32>, String> {
    if key == "__type__" || key == "default" {
        return Ok(None);
    }
    let pdg: i64 = key
        .parse()
        .map_err(|_| format!("'{key}' is not a PDG code"))?;
    if pdg < 0 {
        return Err(format!(
            "PDG {pdg} is negative; MadGraph applies a per-PDG cut to particle and \
             antiparticle alike and refuses a negative code (banner.py:4717)"
        ));
    }
    if pdg == 0 {
        return Err("PDG 0 names no particle".to_string());
    }
    let pdg = u32::try_from(pdg).map_err(|_| format!("PDG {pdg} is out of range"))?;
    if PDG_CUT_LIGHT.contains(&pdg) {
        return Err(format!(
            "PDG {pdg} is a light quark, b, charged lepton, gluon or photon, whose class \
             cuts apply instead; banner.py:4722 means to refuse it, and its test never \
             fires because it compares string keys with integers"
        ));
    }
    Ok(Some(pdg))
}

/// The spellings `banner.py:1449-1455` reads as a boolean.
fn is_python_bool(value: &str) -> bool {
    matches!(
        value.trim().to_lowercase().as_str(),
        "0" | ".false." | "f" | "false" | "off" | "1" | ".true." | "t" | "true" | "on"
    )
}

/// The `(key, value)` pairs of a dict-valued run-card entry, read as
/// `banner.py:1220-1251` reads one: `{k1: v1, k2: v2}` (a trailing comma ends
/// the list, quotes around a key are dropped, later keys overwrite earlier
/// ones) or a single `k : v`, `k, v` or `k v`. The empty string is the empty
/// dict.
fn parse_pdg_dict(text: &str) -> Result<Vec<(String, String)>, String> {
    let text = text.trim();
    let unquote = |x: &str| -> String {
        let x = x.trim();
        let quoted =
            x.len() >= 2 && (x.starts_with('"') || x.starts_with('\'')) && x.ends_with(&x[..1]);
        if quoted {
            x[1..x.len() - 1].to_string()
        } else {
            x.to_string()
        }
    };
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let malformed = || format!("'{text}' is not a dict of PDG codes to thresholds");
    if let Some(body) = text.strip_prefix('{').and_then(|b| b.strip_suffix('}')) {
        let mut pairs = Vec::new();
        for pair in body.split(',') {
            if pair.trim().is_empty() {
                break;
            }
            let (k, v) = pair.rsplit_once(':').ok_or_else(malformed)?;
            pairs.push((unquote(k), v.trim().to_string()));
        }
        return Ok(pairs);
    }
    let (k, v) = if text.contains(',') {
        text.split_once(',').ok_or_else(malformed)?
    } else if text.contains(':') {
        text.split_once(':').ok_or_else(malformed)?
    } else {
        text.split_once(char::is_whitespace).ok_or_else(malformed)?
    };
    if v.contains([',', ':']) {
        return Err(malformed());
    }
    Ok(vec![(unquote(k), v.trim().to_string())])
}

/// signed square used by MadGraph for mass/ptll thresholds: `x·|x|`.
fn signed_sq(x: f64) -> f64 {
    x * x.abs()
}

/// Upper bound on the azimuthal separation `DELTA_PHI`'s cosine clamp can invent:
/// `acos(0.99999999)`, rounded up. A pair at zero true separation is reported this
/// far apart, so a `ΔR` threshold accepts pairs whose true separation is smaller
/// than it by up to this much; every derived separation bound is taken at the
/// correspondingly relaxed radius.
const DELTA_PHI_CLAMP_SLACK: f64 = 1.5e-4;

/// `min(cosh Δy − cos Δφ)` over the separations a `ΔR ≥ R` threshold accepts,
/// given as the stored signed square `R·|R|`. The minimisation is derived in
/// [`Cuts::timelike_floor`].
fn min_separation_gap(dr2_min: f64) -> f64 {
    let r2 = (dr2_min - DELTA_PHI_CLAMP_SLACK * DELTA_PHI_CLAMP_SLACK).max(0.0);
    let r = r2.sqrt();
    if r <= std::f64::consts::PI {
        1.0 - r.cos()
    } else {
        let dy2 = r2 - std::f64::consts::PI * std::f64::consts::PI;
        dy2.sqrt().cosh() + 1.0
    }
}

/// The decay-chain window cuts, one list per pattern of `forced` lines: each line
/// of non-zero window width becomes a cut over the final legs (indexed by
/// `finals`) it decays to, `bwcutoff` widths either side of its pole.
fn decay_windows(
    forced: &ForcedResonances,
    finals: &[usize],
    bwcutoff: f64,
) -> Vec<Vec<WindowCut>> {
    forced
        .patterns()
        .iter()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| {
                    let width = line.window_width();
                    (width > 0.0).then(|| WindowCut {
                        members: finals
                            .iter()
                            .enumerate()
                            .filter(|(k, _)| *k < 64 && line.slots & (1u64 << k) != 0)
                            .map(|(_, &idx)| idx)
                            .collect(),
                        mass: line.mass,
                        half_width: bwcutoff * width,
                    })
                })
                .collect()
        })
        .collect()
}

/// Single-leg pT / E / η cuts: the j/b/a/l class cuts on every final leg whose
/// `do_cuts` is set, and the per-PDG cut on every final leg whose `|PDG|` it
/// lists.
///
/// The per-PDG block (`setcuts.f:318-334`) runs after the class block and
/// overwrites all six of a listed leg's thresholds, the ones `pt_min_pdg` does
/// not set at their inactive values. It reads `do_cuts` only through
/// `cut_decays`: a leg above 20 GeV or a neutrino is cut, a decay product under
/// `cut_decays = F` is not.
///
/// `ptgmin` is a minimum on every photon, a decay product too (`cuts.f:1121-1129`
/// reads no `do_cuts`).
fn single_leg_cuts(rc: &RunCard, infos: &[LegInfo], pdg: &PdgPtMin) -> Vec<SingleLegCut> {
    let mut single = Vec::new();
    for info in infos {
        if !info.uncut_decay {
            if let Some(pt_min) = pdg.threshold(info.pdg) {
                // At `pT ≥ 0` the listed leg is left with no single-leg cut at all.
                if pt_min <= 0.0 {
                    continue;
                }
                single.push(SingleLegCut {
                    pt_min,
                    ..SingleLegCut::inactive(info.idx)
                });
                continue;
            }
        }
        let Some(letter) = info.letter else { continue };
        if !info.do_cuts {
            let pt_min = rc.float("ptgmin");
            if letter == Letter::Photon && pt_min > 0.0 {
                single.push(SingleLegCut {
                    pt_min,
                    ..SingleLegCut::inactive(info.idx)
                });
            }
            continue;
        }
        let c = letter_char(letter);
        let pt_min = if letter == Letter::Photon {
            rc.float("pta").max(rc.float("ptgmin"))
        } else {
            rc.float(&format!("pt{c}"))
        };
        single.push(SingleLegCut {
            idx: info.idx,
            pt_min,
            pt_max: rc.float(&format!("pt{c}max")),
            e_min: rc.float(&format!("e{c}")),
            e_max: rc.float(&format!("e{c}max")),
            eta_min: rc.float(&format!("eta{c}min")),
            eta_max: rc.float(&format!("eta{c}")),
        });
    }
    single
}

/// Pairwise ΔR / invariant-mass / ptll cuts over every unordered pair of final
/// legs, keeping the pairs with at least one active threshold.
fn pair_cuts(rc: &RunCard, infos: &[LegInfo]) -> Vec<PairCut> {
    let mut pairs = Vec::new();
    for a in 0..infos.len() {
        for b in (a + 1)..infos.len() {
            let li = infos[a];
            let lj = infos[b];
            let (dr2_min, dr2_max) = pair_dr(rc, li, lj);
            let (m2_min, m2_max) = pair_mass(rc, li, lj);
            let (ptll2_min, ptll2_max) = pair_ptll(rc, li, lj);
            let pc = PairCut {
                i: li.idx,
                j: lj.idx,
                dr2_min,
                dr2_max,
                m2_min,
                m2_max,
                ptll2_min,
                ptll2_max,
            };
            if pc.is_active() {
                pairs.push(pc);
            }
        }
    }
    pairs
}

/// The `mmnl` cut on the invariant mass of the summed lepton + neutrino system,
/// or `None` when it is inactive or the process has no such leg.
fn mmnl_cut(rc: &RunCard, infos: &[LegInfo]) -> Option<MmnlCut> {
    let mmnl = rc.float("mmnl");
    let mmnlmax = rc.float("mmnlmax");
    if !(mmnl > 0.0 || mmnlmax >= 0.0) {
        return None;
    }
    let members: Vec<usize> = infos
        .iter()
        .filter(|i| i.letter == Some(Letter::Lepton) || i.counts_as_neutrino)
        .map(|i| i.idx)
        .collect();
    (!members.is_empty()).then_some(MmnlCut {
        min: mmnl,
        max: mmnlmax,
        members,
    })
}

/// The HT cuts, or `None` when every threshold is at a value no event fails:
/// `htjmin` and `ihtmin` at or below zero (a sum of transverse momenta is never
/// negative) and `htjmax` and `ihtmax` negative (`cuts.f` reads a maximum only
/// when it is `≥ 0`). The MadGraph defaults `0, -1, 0, -1` are that case.
fn ht_cut(rc: &RunCard, infos: &[LegInfo]) -> Option<HtCut> {
    let htj_min = rc.float("htjmin");
    let htj_max = rc.float("htjmax");
    let iht_min = rc.float("ihtmin");
    let iht_max = rc.float("ihtmax");
    if !(htj_min > 0.0 || htj_max >= 0.0 || iht_min > 0.0 || iht_max >= 0.0) {
        return None;
    }
    let of = |letter: Letter| -> Vec<usize> {
        infos
            .iter()
            .filter(|i| i.letter == Some(letter))
            .map(|i| i.idx)
            .collect()
    };
    Some(HtCut {
        jets: of(Letter::Jet),
        bjets: of(Letter::B),
        htj_min,
        htj_max,
        iht_min,
        iht_max,
    })
}

impl Cuts {
    /// Compile the run card's cuts for a specific external-leg assignment of a
    /// process without decay chains.
    pub fn compile(rc: &RunCard, legs: &[ExternalLeg]) -> Result<Cuts, CutError> {
        Self::compile_with(rc, legs, &ForcedResonances::none())
    }

    /// Compile the run card's cuts for an external-leg assignment whose diagrams
    /// force the lines of `forced` on shell: [`Cuts::compile`] plus the
    /// decay-chain windows, and `cut_decays` read against the decay products.
    ///
    /// At `cut_decays = F`, where the diagrams that force lines do not all have
    /// the same decay products ([`ForcedResonances::exemption_varies`]), each
    /// group of diagrams forcing one set of lines exempts its own decay products.
    /// Within one subprocess that is identical particles sitting in a decay in
    /// some pairing and in the core in another; over the diagrams of several
    /// subprocesses compiled into one filter (a fixed-beam process) it is also
    /// subprocesses whose decays carry different legs. The filter holds one filter per
    /// distinct exemption ([`Cuts::pass_pairings`]), and the integrand weights each
    /// pairing's indicator by that pairing's share of the squared amplitude,
    /// `Σ_p w_p Θ_p |M|²` with `w_p = |M_p|² / Σ_q |M_q|²`
    /// ([`crate::pairing`]). The limit guards then run per exemption, over the
    /// diagrams of the pairings that exempt it: `w_p Θ_p |M|² ≤ N Θ_p |M_p|²` for
    /// `N` pairings, so σ is finite where each pairing's own `|M_p|²` is
    /// integrable over its own filter. The decay-chain windows are the same in
    /// every filter, the union over pairings that `cut_decays = T` applies.
    /// Everywhere else a leg is exempt when it is a decay product in every
    /// diagram.
    pub fn compile_with(
        rc: &RunCard,
        legs: &[ExternalLeg],
        forced: &ForcedResonances,
    ) -> Result<Cuts, CutError> {
        if !cut_decays(rc) && forced.exemption_varies() {
            return Self::compile_pairing_weighted(rc, legs, forced);
        }
        let uncut_products = if cut_decays(rc) {
            0
        } else {
            forced.decay_products()
        };
        Self::compile_exempting(rc, legs, forced, uncut_products, true)
    }

    /// The pairing-weighted filter of [`Cuts::compile_with`]: one filter per
    /// distinct exemption, each guarded against the limits of its own pairings,
    /// and around them the unguarded filter exempting their union.
    fn compile_pairing_weighted(
        rc: &RunCard,
        legs: &[ExternalLeg],
        forced: &ForcedResonances,
    ) -> Result<Cuts, CutError> {
        let exemptions = forced.distinct_exemptions();
        if exemptions.len() > 64 {
            return Err(CutError::TooManyPairingExemptions {
                count: exemptions.len(),
            });
        }
        let pairings = exemptions
            .iter()
            .map(|&exempt| {
                let own = forced.of_exemption(exempt);
                Self::compile_exempting(rc, legs, &own, exempt, true)
                    .map(|cuts| PairingFilter { exempt, cuts })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let union = exemptions.iter().fold(0u64, |m, &e| m | e);
        let mut cuts = Self::compile_exempting(rc, legs, forced, union, false)?;
        cuts.pairings = pairings;
        Ok(cuts)
    }

    /// The filter with the outgoing legs `uncut_products` exempt from the
    /// `do_cuts` cuts, refusing an exemption or a [`MasslessLimit`] of `forced`
    /// that leaves a divergence uncut when `guard` is set.
    fn compile_exempting(
        rc: &RunCard,
        legs: &[ExternalLeg],
        forced: &ForcedResonances,
        uncut_products: u64,
        guard: bool,
    ) -> Result<Cuts, CutError> {
        detect_unimplemented(rc)?;
        let pdg_pt_min = PdgPtMin::from_card(rc)?;
        let counted = CountedCodes::from_card(rc)?;
        if guard {
            refuse_ir_unsafe_exemption(uncut_products, forced, legs)?;
        }

        let maxjetflavor = rc.maxjetflavor;
        let incoming: Vec<usize> = legs
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.is_final)
            .map(|(i, _)| i)
            .collect();

        let infos: Vec<LegInfo> = legs
            .iter()
            .enumerate()
            .filter(|(_, l)| l.is_final)
            .enumerate()
            .map(|(k, (idx, l))| {
                let mut info = classify(idx, l, maxjetflavor, &counted);
                if k < 64 && uncut_products & (1u64 << k) != 0 {
                    info.do_cuts = false;
                    info.uncut_decay = true;
                }
                info
            })
            .collect();
        pdg_pt_min.refuse_smin_overcount(&infos)?;
        refuse_misset_floor(rc, legs, &infos)?;
        let finals: Vec<usize> = infos.iter().map(|i| i.idx).collect();
        let bwcutoff = rc.float("bwcutoff");
        let windows = decay_windows(forced, &finals, bwcutoff);

        let single = single_leg_cuts(rc, &infos, &pdg_pt_min);
        let pairs = pair_cuts(rc, &infos);
        let jet_rank = rank_cut(rc, &infos, Letter::Jet);
        let lepton_rank = rank_cut(rc, &infos, Letter::Lepton);
        let ranks: Vec<&RankCut> = jet_rank.iter().chain(lepton_rank.iter()).collect();
        for r in &ranks {
            refuse_rank_smin_overcount(rc, &infos, r)?;
        }
        let isolation = Isolation::compile(rc, &incoming, &infos);
        if guard {
            let by = Regulators {
                infos: &infos,
                single: &single,
                pairs: &pairs,
                ranks: &ranks,
                isolation: isolation.as_ref(),
                legs,
            };
            refuse_unregulated_limits(rc, forced, &by)?;
        }
        let mmnl_cut = mmnl_cut(rc, &infos);
        let ht = ht_cut(rc, &infos);
        let missing_et = MissingEtCut::compile(rc, legs, &infos)?;

        let dsqrt_shat = rc.float("dsqrt_shat");
        let dsqrt_shatmax = rc.float("dsqrt_shatmax");
        let two_incoming = incoming.len() == 2;
        let shat_min_hint = shat_min_hint(rc, legs, &infos, &single, &ranks)
            .max(ht_shat_floor(ht.as_ref()))
            .max(mmnl_shat_floor(mmnl_cut.as_ref()))
            .max(missing_et.as_ref().map_or(0.0, |m| m.shat_floor(legs)))
            .max(forced_shat_floor(legs, forced, bwcutoff));
        let shat_max_hint = forced_shat_ceiling(finals.len(), forced, bwcutoff);

        tracing::debug!(
            single_leg = single.len(),
            pairs = pairs.len(),
            mmnl = mmnl_cut.is_some(),
            ht = ht.is_some(),
            missing_et = missing_et.is_some(),
            isolation = isolation.is_some(),
            jet_rank = jet_rank.is_some(),
            lepton_rank = lepton_rank.is_some(),
            sqrt_shat_min = dsqrt_shat,
            sqrt_shat_max = dsqrt_shatmax,
            "compiled cuts"
        );

        Ok(Cuts {
            incoming,
            finals,
            shat_min_sq: if two_incoming {
                dsqrt_shat * dsqrt_shat
            } else {
                0.0
            },
            shat_max_sq: if dsqrt_shatmax == -1.0 || !two_incoming {
                -1.0
            } else {
                dsqrt_shatmax * dsqrt_shatmax
            },
            single,
            pairs,
            mmnl: mmnl_cut,
            ht,
            missing_et,
            isolation,
            jet_rank,
            lepton_rank,
            shat_min_hint,
            shat_max_hint,
            windows,
            bwcutoff,
            pairings: Vec::new(),
        })
    }

    /// `bwcutoff`: how many widths either side of its pole a forced line's mass
    /// may lie.
    pub(crate) fn bwcutoff(&self) -> f64 {
        self.bwcutoff
    }

    /// Whether any line of the process is forced on shell.
    #[cfg(test)]
    pub(crate) fn has_windows(&self) -> bool {
        !self.windows.is_empty()
    }

    /// Whether leg `idx` (a position in the leg list [`Cuts::compile`] was given)
    /// carries a positive transverse-momentum minimum.
    pub fn has_pt_floor(&self, idx: usize) -> bool {
        self.single.iter().any(|c| c.idx == idx && c.pt_min > 0.0)
    }

    /// A conservative lower bound on ŝ implied by the active cuts, for a
    /// hadronic x-integration mapping (`x_min = shat_min / s`). Never exceeds the
    /// true ŝ of a surviving point.
    pub fn shat_min(&self) -> f64 {
        self.union_bound(|c| c.shat_min_hint, f64::min)
    }

    /// A conservative upper bound on ŝ (GeV²) implied by the decay-chain windows,
    /// for the upper end of a hadronic `τ` map: a forced line carrying the whole
    /// final state holds `√ŝ` inside its window, so no surviving point lies above
    /// it. Infinite where no window bounds the whole final state. Never below the
    /// true ŝ of a surviving point.
    pub(crate) fn shat_max(&self) -> f64 {
        self.union_bound(|c| c.shat_max_hint, f64::max)
    }

    /// The lowest energy or mass (GeV) some active cut holds the event, a pair of
    /// its legs or one leg under, infinite without one: the smallest scale an
    /// upper cut can put into the distribution of `√ŝ`. A scale, not a bound on ŝ.
    pub(crate) fn lowest_upper_bound(&self) -> f64 {
        self.union_bound(
            |c| {
                let ht = c.ht.iter().flat_map(|h| [h.htj_max, h.iht_max]);
                let ranks = c.jet_rank.iter().chain(&c.lepton_rank).flat_map(|r| r.max);
                let single = c.single.iter().flat_map(|s| [s.pt_max, s.e_max]);
                let pairs = c.pairs.iter().flat_map(|p| [p.m2_max, p.ptll2_max]);
                pairs
                    .chain([c.shat_max_sq])
                    .filter(|&m2| m2 > 0.0)
                    .map(f64::sqrt)
                    .chain(c.mmnl.iter().map(|m| m.max))
                    .chain(c.missing_et.iter().map(|m| m.max))
                    .chain(ht)
                    .chain(ranks)
                    .chain(single)
                    .filter(|&m| m > 0.0)
                    .fold(c.shat_max_hint.sqrt(), f64::min)
            },
            f64::min,
        )
    }

    /// `bound` of this filter, or under the pairing-weighted exemption the
    /// `combine` of the pairing filters' bounds: the one that holds over the
    /// union of their accepted regions.
    fn union_bound(&self, bound: impl Fn(&Cuts) -> f64, combine: fn(f64, f64) -> f64) -> f64 {
        self.pairings
            .iter()
            .map(|p| bound(&p.cuts))
            .reduce(combine)
            .unwrap_or_else(|| bound(self))
    }

    /// Whether the integrand weights each pairing of identical particles across
    /// decays by its share of `|M|²` ([`Cuts::compile_with`]).
    pub(crate) fn is_pairing_weighted(&self) -> bool {
        !self.pairings.is_empty()
    }

    /// Under the pairing-weighted exemption, the bit of [`Cuts::pass_pairings`]
    /// that names the filter exempting `products`; `None` for any other set, or
    /// on a filter without pairings.
    pub(crate) fn pairing_bit(&self, products: u64) -> Option<u64> {
        self.pairings
            .iter()
            .position(|p| p.exempt == products)
            .map(|k| 1u64 << k)
    }

    /// Which filters accept `momenta`: under the pairing-weighted exemption bit
    /// `k` for the `k`-th pairing filter, otherwise bit `0` for this one. Zero
    /// exactly where [`Cuts::pass`] is `false`.
    pub(crate) fn pass_pairings<F: Real>(&self, momenta: &[LorentzVector<F>]) -> F::Bits<u64> {
        let none = <F::Bits<u64>>::splat(0);
        let own = self.pass_own(momenta);
        if !own.any() {
            return none;
        }
        if self.pairings.is_empty() {
            return <F::Bits<u64>>::select(own, <F::Bits<u64>>::splat(1), none);
        }
        self.pairings.iter().enumerate().fold(none, |bits, (k, p)| {
            let kept = own & p.cuts.pass_own(momenta);
            bits | <F::Bits<u64>>::select(kept, <F::Bits<u64>>::splat(1u64 << k), none)
        })
    }

    /// A regulator scale (GeV²) for the spacelike propagator pole of a peripheral
    /// phase-space channel: the square of the largest single-leg transverse-momentum
    /// threshold the active cuts impose on a final-state leg, or `0` when no such
    /// threshold is active.
    ///
    /// A peripheral emission off a massless beam that puts a massless system at
    /// transverse momentum `pT` transfers `|t| = 2E_beam(m² + pT²)/(E + p_z) ≥ pT²`,
    /// so a leg held above `pT_min` holds the transfer of the rung that produced it
    /// above `pT_min²`. Transverse balance carries the same scale to the *other*
    /// side of the rung whenever the recoil is the only thing balancing that leg,
    /// which for a three-body final state is always: the system opposite the jet
    /// carries the jet's own `pT`. Past three outgoing legs a partition can balance
    /// internally, so this stops being a bound and stays a scale.
    ///
    /// The floor does two things in a channel built by
    /// [`DiagramChannel::from_diagram_regulated`]. As a *density regulator* it
    /// sets each rung's propagator pole, entering the `t` draw and the `t` measure
    /// alike, so its size moves only the efficiency — and the well-posedness of a
    /// draw whose pole would otherwise sit on the transfer's own rounding noise.
    /// As a *support bound* it also caps each rung's transfer at `t ≤ −floor`,
    /// above which the channel's density is exactly zero, lowered per rung to what
    /// a single-leg side of its line proves ([`Cuts::single_leg_transfer_bound`]).
    /// The estimator is then unbiased only while the channel set as a whole covers
    /// every point the cuts accept: past three outgoing legs, where the floor is a
    /// scale rather than a bound, that is what the coverage gates check, not
    /// something the floor guarantees. A run with no active single-leg `pT` cut gets `0`: its
    /// peripheral channels are still built, unbounded, with the pole floored at
    /// the channel's own default scale rather than at one read off other cuts.
    ///
    /// [`DiagramChannel::from_diagram_regulated`]:
    ///     crate::phasespace::diagram_channel::DiagramChannel::from_diagram_regulated
    /// The run card's upper bound on the jets' scalar `pT` sum (`htjmax`) where
    /// it is set (`> 0`) on a process with at least two jet-class final legs,
    /// `None` otherwise: the cut that, with no bound on `ŝ`, forces a high-`ŝ`
    /// event into forward–backward jets.
    pub fn upper_multijet_ht_bound(&self) -> Option<f64> {
        self.ht
            .as_ref()
            .filter(|h| h.htj_max > 0.0 && h.jets.len() >= 2)
            .map(|h| h.htj_max)
    }

    pub fn spacelike_floor(&self) -> f64 {
        if self.is_pairing_weighted() {
            return self.union_bound(Cuts::spacelike_floor, f64::min);
        }
        let pt_min = self
            .single
            .iter()
            .map(|c| c.pt_min)
            .fold(0.0f64, f64::max)
            .max(0.0);
        pt_min * pt_min
    }

    /// A lower bound (GeV²) on the invariant mass² of the final-state subsystem
    /// `slots` — bit `k` naming the `k`-th final-state leg in [`Cuts::compile`]'s
    /// leg order — holding at every configuration [`Cuts::pass`] accepts. Zero when
    /// the active cuts imply none.
    ///
    /// This is the timelike counterpart of [`spacelike_floor`](Self::spacelike_floor),
    /// and unlike it, it is a *kinematic* statement rather than a regulator scale: a
    /// channel that draws a subsystem's invariant from this floor upward loses only
    /// configurations the cuts reject, so the estimator stays unbiased — but only
    /// while the bound is provable, which is what the derivation below is for. An
    /// over-tight bound cuts into the accepted region and biases σ silently.
    ///
    /// ## Adding legs cannot lower the bound
    ///
    /// Every bound below is read off a *sub*-multiset `T ⊆ S` of the subsystem's
    /// legs, and `m²(S) ≥ m²(T)`: writing `A = Σ_{T} p`, `B = Σ_{S∖T} p`,
    /// `(A+B)² = A² + B² + 2A·B` with `B² ≥ 0` and
    /// `A·B = E_A E_B − p⃗_A·p⃗_B ≥ E_A E_B − |p⃗_A||p⃗_B| ≥ 0`, since a sum of
    /// on-shell final-state momenta is future-pointing with `E ≥ |p⃗|`. So a bound
    /// on a pair inside `S` is a bound on `S`.
    ///
    /// ## The pair bounds
    ///
    /// An explicit pairwise invariant-mass threshold (`mmll` and friends) is the
    /// bound itself, taken only from a *normal* window — an inverted one
    /// (`m2_max < m2_min`, a veto band) admits masses below `m2_min` and implies
    /// nothing.
    ///
    /// The transverse-momentum and separation thresholds imply one too. With
    /// rapidity `y` (what `cuts.f` cuts on) and `m_T = √(m² + p_T²)`,
    ///
    /// ```text
    ///   (p_i + p_j)² = m_i² + m_j² + 2(m_Ti m_Tj cosh Δy − p_Ti p_Tj cos Δφ)
    ///               ≥ 2 p_Ti p_Tj (cosh Δy − cos Δφ),
    /// ```
    ///
    /// using `m_T ≥ p_T ≥ 0` and `cosh ≥ 0`. The accepted region has
    /// `p_Ti ≥ p_Ti^min`, `p_Tj ≥ p_Tj^min` and `Δy² + Δφ² ≥ R²`, so with both
    /// thresholds positive the bound is `2 p_Ti^min p_Tj^min · g_min(R)`, where
    /// `g(Δy, Δφ) = cosh Δy − cos Δφ` is minimised over the accepted separations.
    ///
    /// `g` increases in `|Δy|` and in `Δφ` on `[0, π]`, so shrinking any point of
    /// the region radially toward the origin lowers `g` until it reaches the circle
    /// `Δy² + Δφ² = R²`: the minimum sits there. On the circle, with `Δy = a` and
    /// `Δφ = b = √(R² − a²)`,
    /// `d/da [cosh a − cos b] = sinh a − a·sin(b)/b ≥ 0` for `a ≥ 0`, since
    /// `sinh a ≥ a` and `sin b ≤ b`. So the minimum is at `Δy = 0, Δφ = R` and
    /// `g_min = 1 − cos R` — for `R ≤ π`. A larger `R` puts that point outside the
    /// strip `Δφ ≤ π` the opening angle lives in, and the minimum moves to the
    /// strip's corner `Δφ = π, |Δy| = √(R² − π²)`, giving `cosh√(R² − π²) + 1`.
    ///
    /// `R` is taken a hair below the nominal threshold ([`DELTA_PHI_CLAMP_SLACK`]),
    /// because `DELTA_PHI` clamps its cosine and so *reports* a pair at zero
    /// azimuthal separation as being that far apart: a point whose true separation
    /// is `√(R² − slack²)` can be accepted.
    ///
    /// The bound needs both legs held above a positive `p_T`, which also disposes of
    /// the rapidity sentinel: `E ≤ |p_z|` — which `rapidity` reports as `−1e99` and
    /// which would let a pair pass `ΔR` at an arbitrary true separation — needs
    /// `m² ≤ −p_T²`, impossible for an on-shell leg carrying `p_T ≥ p_T^min > 0`.
    ///
    /// ## `mmnl`
    ///
    /// The combined lepton-plus-neutrino mass threshold bounds its own member set,
    /// hence any subsystem containing it.
    pub fn timelike_floor(&self, slots: u64) -> f64 {
        if self.is_pairing_weighted() {
            return self.union_bound(|c| c.timelike_floor(slots), f64::min);
        }
        let holds = |idx: usize| -> bool {
            self.finals
                .iter()
                .position(|&f| f == idx)
                .is_some_and(|k| k < 64 && slots & (1u64 << k) != 0)
        };
        let mut floor = 0.0f64;
        for pc in &self.pairs {
            if holds(pc.i) && holds(pc.j) {
                floor = floor.max(self.pair_mass2_floor(pc));
            }
        }
        if let Some(m) = &self.mmnl {
            if m.min > 0.0 && !m.members.is_empty() && m.members.iter().all(|&i| holds(i)) {
                floor = floor.max(m.min * m.min);
            }
        }
        floor
    }

    /// A lower bound (GeV) on the energy, in any frame reached from the lab by a
    /// boost along the beam axis, of the final-state subsystem `slots` (bit `k`
    /// naming the `k`-th final-state leg in [`Cuts::compile`]'s leg order), holding
    /// at every configuration [`Cuts::pass`] accepts. Zero when the active cuts
    /// imply none.
    ///
    /// Each leg's energy is at least its transverse momentum in every such frame,
    /// `E² = p_T² + p_z² + m²` with `p_T` invariant under the boost, and at least
    /// the `emin` threshold in the lab; a subsystem's energy is the sum of its legs'.
    /// The bound is what regulates a soft-shaped angular draw at the cuts
    /// ([`DiagramChannel::with_split_angles`]), so that a map built for a
    /// `1/E` rise does not spend its draws below the threshold that rejects them.
    ///
    /// [`DiagramChannel::with_split_angles`]:
    ///     crate::phasespace::diagram_channel::DiagramChannel::with_split_angles
    pub(crate) fn energy_floor(&self, slots: u64) -> f64 {
        if self.is_pairing_weighted() {
            return self.union_bound(|c| c.energy_floor(slots), f64::min);
        }
        self.finals
            .iter()
            .enumerate()
            .filter(|(k, _)| *k < 64 && slots & (1u64 << k) != 0)
            .map(|(_, &idx)| {
                self.single
                    .iter()
                    .find(|c| c.idx == idx)
                    .map_or(0.0, |c| c.pt_min.max(c.e_min).max(0.0))
            })
            .sum()
    }

    /// The transfer (GeV²) a peripheral line provably carries when `slots`, one
    /// side of it, is a single final-state leg: the square of that leg's
    /// single-leg transverse-momentum threshold, zero for a leg with none.
    /// `None` for a side of several legs (or of none), whose transverse
    /// momentum no single-leg cut holds up.
    ///
    /// `products` are the legs the channel's own diagram puts inside its forced
    /// decays. Under the pairing-weighted exemption the integrand is a sum of one
    /// term per pairing, each cut by its own filter, and a diagram's channel is
    /// the map for its own pairing's term; so the bound is read off the filter
    /// exempting exactly `products`, where one does. A leg that is a decay
    /// product only in *another* pairing is cut in this one, and that pairing's
    /// own channels carry the configurations where it is soft. Where no filter
    /// exempts `products`, the bound is the weakest of the filters'.
    pub(crate) fn single_leg_transfer_bound(&self, slots: u64, products: u64) -> Option<f64> {
        if slots.count_ones() != 1 {
            return None;
        }
        if self.is_pairing_weighted() {
            if let Some(own) = self.pairings.iter().find(|p| p.exempt == products) {
                return own.cuts.single_leg_transfer_bound(slots, products);
            }
            return self
                .pairings
                .iter()
                .map(|p| p.cuts.single_leg_transfer_bound(slots, products))
                .reduce(|a, b| Some(a?.min(b?)))
                .flatten();
        }
        let k = slots.trailing_zeros() as usize;
        let idx = *self.finals.get(k)?;
        let pt = self.pt_min_of(idx);
        Some(pt * pt)
    }

    /// The lower bound on one pair's invariant mass², from its own thresholds.
    /// See [`timelike_floor`](Self::timelike_floor) for the derivation.
    fn pair_mass2_floor(&self, pc: &PairCut) -> f64 {
        let mut floor = 0.0f64;
        // A normal window's lower edge is the bound; an inverted one (a veto band)
        // admits everything below `m2_min` and implies nothing.
        if pc.m2_min > 0.0 && (pc.m2_max < 0.0 || pc.m2_min <= pc.m2_max) {
            floor = floor.max(pc.m2_min);
        }
        let (pt_i, pt_j) = (self.pt_min_of(pc.i), self.pt_min_of(pc.j));
        if pc.dr2_min > 0.0 && pt_i > 0.0 && pt_j > 0.0 {
            floor = floor.max(2.0 * pt_i * pt_j * min_separation_gap(pc.dr2_min));
        }
        floor
    }

    /// The transverse-momentum threshold the compiled single-leg cuts hold leg
    /// `idx` above, or `0` when it has none.
    fn pt_min_of(&self, idx: usize) -> f64 {
        self.single
            .iter()
            .find(|c| c.idx == idx)
            .map_or(0.0, |c| c.pt_min.max(0.0))
    }

    /// Whether the filter rejects every configuration in which the outgoing legs
    /// carry no transverse momentum: some outgoing leg has a positive `pT`
    /// minimum, or the missing momentum has one, which [`Cuts::pass`] fails at
    /// `pT = 0` (`pt < pt_min`, as `cuts.f` compares it).
    ///
    /// A `2 → 1` subprocess at collinear beams puts its single outgoing particle
    /// at exactly `pT = 0`, so for one this is the statement that the cuts zero
    /// it outright. A sufficient condition read off the thresholds: `false` does
    /// not mean such a configuration passes.
    pub fn rejects_zero_transverse_momentum(&self) -> bool {
        self.single.iter().any(|s| s.pt_min > 0.0)
            || self
                .jet_rank
                .iter()
                .chain(&self.lepton_rank)
                .any(RankCut::has_min)
            || self.missing_et.as_ref().is_some_and(MissingEtCut::has_min)
    }

    /// The transverse-momentum minimum no point of this final state can pass: a
    /// positive `pt{N}min` whose class has fewer than `N` legs ([`RankCut`]), or a
    /// positive `htjmin` or `ihtmin` with no leg in its sum ([`HtCut`]), or a
    /// positive `misset` with no leg for the missing momentum to recoil against. `None`
    /// where there is none, which does not mean some point passes. Under a
    /// pairing-weighted filter every pairing's own filter has to hold one, and the
    /// first's is named.
    pub fn unmet_minimum(&self) -> Option<UnmetMinimum> {
        if let Some((first, rest)) = self.pairings.split_first() {
            let unmet = first.cuts.unmet_minimum()?;
            return rest
                .iter()
                .all(|p| p.cuts.unmet_minimum().is_some())
                .then_some(unmet);
        }
        [('j', &self.jet_rank), ('l', &self.lepton_rank)]
            .into_iter()
            .find_map(|(class, rank)| {
                let rank = rank.as_ref()?;
                let members = rank.members.len();
                let n = (members + 1..=4).find(|&n| rank.min[n - 1] > 0.0)?;
                Some(UnmetMinimum {
                    cut: rank_min_name(class, n),
                    value: rank.min[n - 1],
                    needed: n,
                    members,
                    class: if class == 'j' {
                        "jet"
                    } else {
                        "charged lepton"
                    },
                })
            })
            .or_else(|| self.ht.as_ref()?.unmet())
            .or_else(|| self.missing_et.as_ref()?.unmet())
    }

    /// Whether the compiled filter admits every point of every phase space: no ŝ
    /// window, no decay-chain window, no lepton-plus-neutrino mass window, no HT
    /// threshold, no missing-momentum bound, no photon isolation, no pairwise threshold, and every single-leg threshold at a value no momentum
    /// fails.
    ///
    /// A sufficient condition, read off the thresholds and not off any sample: a
    /// leg's transverse momentum and absolute rapidity are non-negative and its
    /// energy is positive wherever its momentum is on a mass shell with a massive
    /// parent, so a lower bound at or below zero and an absent upper bound reject
    /// nothing. A filter for which this is `false` may still admit everything.
    pub(crate) fn admits_every_point(&self) -> bool {
        // Both structs are destructured in full, so a threshold added to either
        // does not compile until this method has decided whether it can reject.
        let Cuts {
            incoming: _,
            finals: _,
            shat_min_sq,
            shat_max_sq,
            single,
            pairs,
            mmnl,
            ht,
            missing_et,
            isolation,
            jet_rank,
            lepton_rank,
            // A sampling aid derived from the thresholds above; it rejects nothing.
            shat_min_hint: _,
            shat_max_hint: _,
            windows,
            // The width of the decay-chain windows, which `windows` already covers.
            bwcutoff: _,
            pairings,
        } = self;
        if !pairings.is_empty() {
            return pairings.iter().all(|p| p.cuts.admits_every_point());
        }
        *shat_min_sq <= 0.0
            && *shat_max_sq < 0.0
            && pairs.is_empty()
            && mmnl.is_none()
            && ht.is_none()
            && missing_et.is_none()
            && isolation.is_none()
            && jet_rank.is_none()
            && lepton_rank.is_none()
            && windows.is_empty()
            && single.iter().all(|s| {
                let SingleLegCut {
                    idx: _,
                    pt_min,
                    pt_max,
                    e_min,
                    e_max,
                    eta_min,
                    eta_max,
                } = s;
                *pt_min <= 0.0
                    && *pt_max < 0.0
                    && *e_min <= 0.0
                    && *e_max < 0.0
                    && *eta_min <= 0.0
                    && *eta_max < 0.0
            })
    }

    /// Phase-space indicator: `true` iff `momenta` (all external legs, in the
    /// order given to [`Cuts::compile`]) pass every compiled cut. Under the
    /// pairing-weighted exemption, `true` iff some pairing's filter accepts them:
    /// the support of the weighted integrand, whose value also needs which ones
    /// ([`Cuts::pass_pairings`]).
    pub fn pass<F: Real>(&self, momenta: &[LorentzVector<F>]) -> F::Mask {
        !self.pass_pairings(momenta).eq_zero()
    }

    /// [`Cuts::pass`] on this filter's own thresholds, without its pairing
    /// filters.
    fn pass_own<F: Real>(&self, momenta: &[LorentzVector<F>]) -> F::Mask {
        // Each lane's verdict, narrowed cut by cut. A lane that fails stays failed;
        // the walk stops once no lane is left, which at `f64` is the first failure.
        let mut ok = F::Mask::splat(true);
        macro_rules! reject {
            ($bad:expr) => {
                ok = ok & !($bad);
                if !ok.any() {
                    return ok;
                }
            };
        }

        // ŝ window.
        if self.shat_min_sq > 0.0 || self.shat_max_sq >= 0.0 {
            let mut sum = LorentzVector::<F>::new(F::zero(), F::zero(), F::zero(), F::zero());
            for &i in &self.incoming {
                sum = sum + momenta[i];
            }
            let shat = sum.m2();
            reject!(shat.lt_mask(c::<F>(self.shat_min_sq)));
            if self.shat_max_sq >= 0.0 {
                reject!(shat.gt_mask(c::<F>(self.shat_max_sq)));
            }
        }

        // Single-leg pT / E / η.
        for s in &self.single {
            let p = momenta[s.idx];
            let pt = transverse(p);
            reject!(pt.lt_mask(c::<F>(s.pt_min)));
            if s.pt_max >= 0.0 {
                reject!(pt.gt_mask(c::<F>(s.pt_max)));
            }
            let e = p.e();
            // MG uses a strict lower bound on energy (`p(0) .le. emin` fails).
            reject!(e.le_mask(c::<F>(s.e_min)));
            if s.e_max >= 0.0 {
                reject!(e.gt_mask(c::<F>(s.e_max)));
            }
            let absrap = rapidity(p).abs();
            if s.eta_max >= 0.0 {
                reject!(absrap.gt_mask(c::<F>(s.eta_max)));
            }
            reject!(absrap.lt_mask(c::<F>(s.eta_min)));
        }

        // Pairwise ΔR / invariant mass / ptll.
        for pc in &self.pairs {
            let pi = momenta[pc.i];
            let pj = momenta[pc.j];
            if pc.dr2_min > 0.0 || pc.dr2_max >= 0.0 {
                let r2 = delta_r2(pi, pj);
                reject!(r2.lt_mask(c::<F>(pc.dr2_min)));
                if pc.dr2_max >= 0.0 {
                    reject!(r2.gt_mask(c::<F>(pc.dr2_max)));
                }
            }
            if pc.m2_min != 0.0 || pc.m2_max >= 0.0 {
                let m2 = (pi + pj).m2();
                reject!(!mass_window_ok(m2, pc.m2_min, pc.m2_max));
            }
            if pc.ptll2_min > 0.0 || pc.ptll2_max >= 0.0 {
                let pt2 = pair_pt2(pi, pj);
                reject!(pt2.lt_mask(c::<F>(pc.ptll2_min)));
                if pc.ptll2_max >= 0.0 {
                    reject!(pt2.gt_mask(c::<F>(pc.ptll2_max)));
                }
            }
        }

        if !self.windows.is_empty() {
            // Some set of windows holds: an `any` over the sets, stopped once every
            // lane still in play has found one.
            let mut inside = F::Mask::splat(false);
            for w in &self.windows {
                inside = inside | inside_windows(w, momenta);
                if (inside | !ok).all() {
                    break;
                }
            }
            reject!(!inside);
        }

        // mmnl: mass of the combined lepton + neutrino system.
        if let Some(m) = &self.mmnl {
            let mut sum = LorentzVector::<F>::new(F::zero(), F::zero(), F::zero(), F::zero());
            for &i in &m.members {
                sum = sum + momenta[i];
            }
            let mass = sum.m2().sqrt();
            reject!(mass.lt_mask(c::<F>(m.min)));
            if m.max >= 0.0 {
                reject!(mass.gt_mask(c::<F>(m.max)));
            }
        }

        if let Some(h) = &self.ht {
            reject!(!ht_ok(h, momenta));
        }

        if let Some(m) = &self.missing_et {
            reject!(!m.ok(momenta));
        }

        // Two explicit checks rather than a loop over the pair: with `rank_ok`
        // inlined, the loop is not unrolled and costs every passing point a
        // dozen instructions even when neither rank cut is set.
        if let Some(r) = &self.jet_rank {
            reject!(!rank_ok(r, momenta));
        }
        if let Some(r) = &self.lepton_rank {
            reject!(!rank_ok(r, momenta));
        }

        if let Some(iso) = &self.isolation {
            reject!(!iso.ok(momenta));
        }
        ok
    }
}

/// The HT cuts on one point (`cuts.f:874-913`). With no jet-class leg `htj` is
/// zero, which reproduces `cuts.f`'s separate branch: `htjmin > 0` rejects
/// (`cuts.f:817`) and the `htj` maximum is never read (`:842`). The inclusive sum
/// is checked whether or not a jet is present (`:908`).
fn ht_ok<F: Real>(h: &HtCut, momenta: &[LorentzVector<F>]) -> F::Mask {
    let sum = |legs: &[usize]| {
        legs.iter()
            .fold(F::zero(), |acc, &i| acc + transverse(momenta[i]))
    };
    let outside = |x: F, min: f64, max: f64| {
        let low = x.lt_mask(c::<F>(min));
        if max >= 0.0 {
            low | x.gt_mask(c::<F>(max))
        } else {
            low
        }
    };
    let htj = sum(&h.jets);
    let ok = !outside(htj, h.htj_min, h.htj_max);
    if !ok.any() {
        return ok;
    }
    let iht = htj + sum(&h.bjets);
    ok & !outside(iht, h.iht_min, h.iht_max)
}

/// A lower bound on ŝ from the HT minima. In the partonic centre of mass
/// `√ŝ = Σ E ≥ Σ p_T` over any subset of the final legs, since `E ≥ p_T` for each
/// and `p_T` is invariant under the boost along the beam; an accepted point has
/// `iht ≥ htj ≥ htjmin` and `iht ≥ ihtmin`. A minimum whose sum has no leg to run
/// over rejects every point and is left out, so the bound never exceeds what an
/// empty sum would let through. Zero without HT cuts.
fn ht_shat_floor(ht: Option<&HtCut>) -> f64 {
    let Some(h) = ht else { return 0.0 };
    let mut floor = 0.0f64;
    if !h.jets.is_empty() {
        floor = floor.max(h.htj_min);
    }
    if !h.jets.is_empty() || !h.bjets.is_empty() {
        floor = floor.max(h.iht_min);
    }
    floor * floor
}

/// A lower bound on ŝ from the `mmnl` minimum: the cut holds the invariant mass
/// of every charged lepton and neutrino of the final state together above it,
/// decay products under `cut_decays = F` included, and adding the other outgoing
/// legs cannot lower that mass ([`Cuts::timelike_floor`]). Zero without one.
fn mmnl_shat_floor(mmnl: Option<&MmnlCut>) -> f64 {
    mmnl.map_or(0.0, |m| m.min.max(0.0).powi(2))
}

/// Whether every forced line of one set sits inside its window,
/// `|√(p²) − M| < bwcutoff·Γ` (`myamp.f:179`).
fn inside_windows<F: Real>(windows: &[WindowCut], momenta: &[LorentzVector<F>]) -> F::Mask {
    let mut inside = F::Mask::splat(true);
    for w in windows {
        let mut sum = LorentzVector::<F>::new(F::zero(), F::zero(), F::zero(), F::zero());
        for &i in &w.members {
            sum = sum + momenta[i];
        }
        let xmass = sum.m2().max(F::zero()).sqrt();
        inside = inside & (xmass - c::<F>(w.mass)).abs().lt_mask(c::<F>(w.half_width));
        if !inside.any() {
            break;
        }
    }
    inside
}

/// `cut_decays`: whether decay products receive the run card's cuts.
fn cut_decays(rc: &RunCard) -> bool {
    matches!(rc.get("cut_decays"), Some(ParamValue::Bool(true)))
}

/// A lower bound on ŝ from the decay-chain windows: in the partonic centre of
/// mass `√ŝ = Σ E ≥ Σ m` over any partition of the final state into systems, so
/// the outermost forced lines of a set, each at least `M − bwcutoff·Γ`, and the
/// remaining legs at their pole masses bound it. A point passes on some set, so
/// the bound is the least over the sets. Zero without forced lines.
fn forced_shat_floor(legs: &[ExternalLeg], forced: &ForcedResonances, bwcutoff: f64) -> f64 {
    if forced.is_empty() {
        return 0.0;
    }
    let finals: Vec<f64> = legs.iter().filter(|l| l.is_final).map(|l| l.mass).collect();
    forced
        .patterns()
        .iter()
        .map(|lines| {
            let mut covered = 0u64;
            let mut sum = 0.0f64;
            // Widest first, so a line nested inside a cut one is skipped.
            let mut outer: Vec<&ForcedLine> = lines.iter().collect();
            outer.sort_by_key(|l| std::cmp::Reverse(l.slots.count_ones()));
            for line in outer {
                if line.slots & covered != 0 {
                    continue;
                }
                let own: f64 = (0..finals.len())
                    .filter(|&k| k < 64 && line.slots & (1u64 << k) != 0)
                    .map(|k| finals[k].max(0.0))
                    .sum();
                let window = line
                    .mass_window(bwcutoff)
                    .map_or(0.0, |(lo, _)| lo.max(0.0));
                sum += own.max(window);
                covered |= line.slots;
            }
            sum += (0..finals.len())
                .filter(|&k| k >= 64 || covered & (1u64 << k) == 0)
                .map(|k| finals[k].max(0.0))
                .sum::<f64>();
            sum * sum
        })
        .fold(f64::INFINITY, f64::min)
}

/// An upper bound on ŝ from the decay-chain windows: a set whose forced lines
/// include one carrying all `n_final` final-state legs holds `√ŝ` below that
/// line's `M + bwcutoff·Γ`; a set without one leaves ŝ unbounded. A point passes
/// on some set, so the bound is the greatest over the sets. Infinite without
/// forced lines.
fn forced_shat_ceiling(n_final: usize, forced: &ForcedResonances, bwcutoff: f64) -> f64 {
    if forced.is_empty() || n_final == 0 || n_final > 64 {
        return f64::INFINITY;
    }
    let all = if n_final == 64 {
        u64::MAX
    } else {
        (1u64 << n_final) - 1
    };
    forced
        .patterns()
        .iter()
        .map(|lines| {
            lines
                .iter()
                .filter(|l| l.slots == all)
                .filter_map(|l| l.mass_window(bwcutoff))
                .map(|(_, hi)| hi * hi)
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0f64, f64::max)
}

/// The refusal of `cutuse` at a value other than 0 while a jet rank bound would
/// cut, `None` otherwise.
///
/// `cutuse = 1` sets `jetor` false (`setcuts.f:509`), and `cuts.f:858-861` then
/// rejects a point only when every ranked jet fails its bound. With every bound
/// off no ranked jet fails, so no point is rejected and the value is inert. With
/// one on, the "all fail" rule decides, which is not applied here; and
/// `setcuts.f:539-562` still folds `ptj1min`–`ptj4min` into the scale of MadEvent's
/// `τ` map (`smin`) as though each had to hold, so MadEvent leaves points the rule
/// keeps almost unsampled. A bound is on when its minimum
/// is positive or its maximum lies in `[0, (ebeam1 + ebeam2) / 2)`.
///
/// No jet's transverse momentum reaches half the partonic centre-of-mass energy:
/// in the partonic rest frame its momentum balances the rest of the final state, so
/// `|p| <= E_jet` and `|p| <= E_rest` give `|p| <= sqrt(s_hat)/2`, and the
/// transverse momentum is boost-invariant along the beam. Head-on beams collide at
/// `sqrt(s_hat) <= ebeam1 + ebeam2` whatever their masses, so a maximum at or above
/// half that sum excludes no point.
pub(crate) fn cutuse_refusal(rc: &RunCard) -> Option<CutError> {
    let cutuse = rc.get("cutuse")?;
    if *cutuse == ParamValue::Int(0) {
        return None;
    }
    let ceiling = 0.5 * (rc.ebeam1 + rc.ebeam2);
    let active: Vec<String> = (1..=4)
        .flat_map(|n| [format!("ptj{n}min"), format!("ptj{n}max")])
        .filter(|name| {
            let x = rc.float(name);
            if name.ends_with("min") {
                x > 0.0
            } else {
                (0.0..ceiling).contains(&x)
            }
        })
        .collect();
    (!active.is_empty()).then(|| CutError::ValueRefused {
        field: "cutuse",
        value: describe(cutuse),
        reason: format!(
            "with the jet rank cuts on ({}), MadGraph rejects a point only when every ranked \
             jet fails its bound, a rule not applied here, and samples with almost no points \
             where not each of them holds; set cutuse = 0 or turn the jet rank cuts off",
            active.join(", ")
        ),
    })
}

/// Refuse a run card that activates a cut this crate parses but does not apply,
/// a `pt_min_pdg` MadGraph refuses, or a `pdgs_as_neutrinos` naming a particle that
/// is seen. Reads the run card alone, so callers run
/// it before any process enumeration. A value MadGraph's `cuts.f` provably
/// ignores reads as the default ([`unimplemented_cut_refusal`]).
pub fn detect_unimplemented(rc: &RunCard) -> Result<(), CutError> {
    PdgPtMin::from_card(rc)?;
    CountedCodes::from_card(rc)?;
    let beam_sum = rc.ebeam1 + rc.ebeam2;
    for &name in UNIMPLEMENTED_CUTS {
        if let Some(cur) = rc.get(name) {
            if let Some(refusal) = unimplemented_cut_refusal(name, cur, beam_sum) {
                return Err(refusal);
            }
        }
    }
    cutuse_refusal(rc).map_or(Ok(()), Err)
}

/// The refusal for one cut parameter in [`UNIMPLEMENTED_CUTS`] at value `cur`,
/// `None` when the value is one `cuts.f` ignores: the default, the value
/// `remove_all_cut` resets it to, a [`NONPOSITIVE_IS_OFF`] parameter at or below zero, an
/// [`HT_MAXIMA`] bound that is negative or at or above `ebeam1 + ebeam2`.
/// `beam_sum` is `ebeam1 + ebeam2`.
pub(crate) fn unimplemented_cut_refusal(
    name: &str,
    cur: &ParamValue,
    beam_sum: f64,
) -> Option<CutError> {
    if !UNIMPLEMENTED_CUTS.contains(&name) {
        return None;
    }
    let def = param_default(name)?;
    // `remove_all_cut`'s reset value is off too: `ktdurham = 0`, `ptlund = 0`
    // and `deltaeta = -1` fail the `> 0` guards `cuts.f` reads them through,
    // exactly as their LO defaults do.
    if *cur == def || Some(cur) == decay_cut_reset(name).as_ref() {
        return None;
    }
    let value = match cur {
        ParamValue::Float(x) => Some(*x),
        _ => None,
    };
    let inert = value.is_some_and(|x| {
        (NONPOSITIVE_IS_OFF.contains(&name) && x <= 0.0)
            || (HT_MAXIMA.contains(&name) && (x < 0.0 || x >= beam_sum))
    });
    if inert {
        return None;
    }
    Some(CutError::UnimplementedCutActive {
        name: name.to_string(),
        value: describe(cur),
        default: describe(&def),
    })
}

/// The values of a parameter in [`UNIMPLEMENTED_CUTS`] that compile to the
/// default cuts, in words; `None` for a name that is not one.
pub(crate) fn inert_values(name: &str) -> Option<String> {
    if !UNIMPLEMENTED_CUTS.contains(&name) {
        return None;
    }
    let mut parts = vec!["MadGraph's default".to_string()];
    if let Some(reset) = decay_cut_reset(name) {
        parts.push(format!("{} (a decay's reset)", describe(&reset)));
    }
    if NONPOSITIVE_IS_OFF.contains(&name) {
        parts.push("at or below 0".to_string());
    }
    if HT_MAXIMA.contains(&name) {
        parts.push("below 0, or at or above ebeam1 + ebeam2".to_string());
    }
    Some(parts.join("; "))
}

/// The refusal of a `pt_min_pdg` or `mxx_only_part_antipart` MadGraph refuses, or of
/// a `pdgs_as_neutrinos` that lists a particle which is seen.
pub(crate) fn pdg_cut_refusal(rc: &RunCard) -> Option<CutError> {
    PdgPtMin::from_card(rc)
        .err()
        .or_else(|| CountedCodes::from_card(rc).err())
}

/// The names of the cut parameters parsed and detected rather than applied.
pub(crate) fn unimplemented_cut_names() -> &'static [&'static str] {
    UNIMPLEMENTED_CUTS
}

pub(crate) fn describe(v: &ParamValue) -> String {
    match v {
        ParamValue::Float(x) => x.to_string(),
        ParamValue::Int(i) => i.to_string(),
        ParamValue::Bool(b) => b.to_string(),
        ParamValue::Str(s) | ParamValue::Opaque(s) => format!("'{s}'"),
    }
}

/// The cut class `cuts.f` files an outgoing particle under — `j`, `b`, `l` or
/// `a` — or `None` for one no class-keyed cut reads.
pub(crate) fn cut_class(pdg: i32, maxjetflavor: i64) -> Option<char> {
    letter_of(pdg, maxjetflavor).map(letter_char)
}

fn letter_of(pdg: i32, maxjetflavor: i64) -> Option<Letter> {
    let a = pdg.unsigned_abs() as i64;
    if a == 21 || a <= maxjetflavor.min(6) {
        Some(Letter::Jet)
    } else if a > maxjetflavor && a <= 5 {
        Some(Letter::B)
    } else if matches!(a, 11 | 13 | 15) {
        Some(Letter::Lepton)
    } else if pdg == 22 {
        Some(Letter::Photon)
    } else {
        None
    }
}

fn classify(idx: usize, leg: &ExternalLeg, maxjetflavor: i64, counted: &CountedCodes) -> LegInfo {
    // Neutrinos and heavy (> 20 GeV) resonances receive no single-leg / dr / mass cuts.
    // A particle the card counts as missing beside the neutrinos does not change this.
    let do_cuts = !matches!(leg.pdg.unsigned_abs(), 12 | 14 | 16) && leg.mass <= 20.0;
    LegInfo {
        idx,
        pdg: leg.pdg,
        letter: letter_of(leg.pdg, maxjetflavor),
        counts_as_neutrino: counted.contains(leg.pdg),
        do_cuts,
        uncut_decay: false,
    }
}

fn letter_char(l: Letter) -> char {
    match l {
        Letter::Jet => 'j',
        Letter::B => 'b',
        Letter::Lepton => 'l',
        Letter::Photon => 'a',
    }
}

/// The unordered class-pair tag (e.g. "jl") for two letters, in the order
/// MadGraph names its `dr`/`mm` parameters.
fn pair_tag(a: Letter, b: Letter) -> Option<&'static str> {
    use Letter::*;
    let key = |x: Letter| match x {
        Jet => 0,
        B => 1,
        Lepton => 2,
        Photon => 3,
    };
    let (lo, hi) = if key(a) <= key(b) { (a, b) } else { (b, a) };
    Some(match (lo, hi) {
        (Jet, Jet) => "jj",
        (B, B) => "bb",
        (Lepton, Lepton) => "ll",
        (Photon, Photon) => "aa",
        (Jet, B) => "bj",
        (Jet, Lepton) => "jl",
        (Jet, Photon) => "aj",
        (B, Lepton) => "bl",
        (B, Photon) => "ab",
        (Lepton, Photon) => "al",
        // `lo` has the not-greater class key, so the transposed pairs never occur.
        _ => unreachable!("class pair ordered by key"),
    })
}

fn pair_dr(rc: &RunCard, li: LegInfo, lj: LegInfo) -> (f64, f64) {
    if !(li.do_cuts && lj.do_cuts) {
        return (0.0, -1.0);
    }
    let (Some(la), Some(lb)) = (li.letter, lj.letter) else {
        return (0.0, -1.0);
    };
    let Some(tag) = pair_tag(la, lb) else {
        return (0.0, -1.0);
    };
    // MG stores the raw `dr` value (setcuts.f:346) then squares it once in the
    // cuts.f FIRSTTIME block (`r2min = r2min*dabs(r2min)`, cuts.f:225) before
    // comparing against the distance-squared `r2`. Mirror that as a signed square,
    // which also preserves the -1 disabled sentinel for the `max` threshold.
    (
        signed_sq(rc.float(&format!("dr{tag}"))),
        signed_sq(rc.float(&format!("dr{tag}max"))),
    )
}

fn pair_mass(rc: &RunCard, li: LegInfo, lj: LegInfo) -> (f64, f64) {
    if !(li.do_cuts && lj.do_cuts) {
        return (0.0, -1.0);
    }
    let (Some(la), Some(lb)) = (li.letter, lj.letter) else {
        return (0.0, -1.0);
    };
    // The ll invariant-mass cut only applies to same-flavour opposite-charge
    // lepton pairs (setcuts.f:396); other same-class pairs apply unconditionally.
    let applies = match (la, lb) {
        (Letter::Lepton, Letter::Lepton) => {
            li.pdg.unsigned_abs() == lj.pdg.unsigned_abs() && li.pdg * lj.pdg < 0
        }
        _ => la == lb, // jj / bb / aa
    };
    if !applies {
        return (0.0, -1.0);
    }
    let Some(tag) = pair_tag(la, lb) else {
        return (0.0, -1.0);
    };
    (
        signed_sq(rc.float(&format!("mm{tag}"))),
        signed_sq(rc.float(&format!("mm{tag}max"))),
    )
}

fn pair_ptll(rc: &RunCard, li: LegInfo, lj: LegInfo) -> (f64, f64) {
    // ptll applies to same-flavour opposite-charge lepton pairs, lepton-neutrino
    // pairs, and neutrino-neutrino pairs (setcuts.f:473), regardless of do_cuts.
    let is_ll = li.letter == Some(Letter::Lepton)
        && lj.letter == Some(Letter::Lepton)
        && li.pdg.unsigned_abs() == lj.pdg.unsigned_abs()
        && li.pdg * lj.pdg < 0;
    let is_nl = (li.counts_as_neutrino && lj.letter == Some(Letter::Lepton))
        || (li.letter == Some(Letter::Lepton) && lj.counts_as_neutrino);
    let is_nn = li.counts_as_neutrino && lj.counts_as_neutrino;
    if is_ll || is_nl || is_nn {
        (
            signed_sq(rc.float("ptllmin")),
            signed_sq(rc.float("ptllmax")),
        )
    } else {
        (0.0, -1.0)
    }
}

/// Conservative lower bound on ŝ from the active cuts:
/// `max(dsqrt_shat², min dilepton-mass², (Σ pT threshold)², (Σ final mass)²)`.
///
/// The last two are the general bounds, and they are general because they are
/// read off the partonic centre of mass, where `√ŝ = Σᵢ Eᵢ` over the final state.
/// A boost along the beam leaves each leg's transverse momentum alone, so the
/// `pT` a lab-frame cut holds a leg above bounds that leg's energy in *that*
/// frame too, and `Eᵢ ≥ max(mᵢ, pTᵢ)` gives one bound per branch of the max:
///
///   `√ŝ ≥ Σᵢ pTᵢ^min`      and      `√ŝ ≥ Σᵢ mᵢ`.
///
/// Both hold for any number of outgoing legs — no back-to-back argument and no
/// two-body assumption enters — and they are the two `setcuts.f` derives as
/// `smin_p**2` (its per-letter-class transverse sum, `setcuts.f:527-676`) and
/// `smin = max(smin, (Σ pmass(i))**2, dsqrt_shat**2)` (`setcuts.f:702-707`).
/// Two departures from its arithmetic, both in the direction of the derivation:
/// MadGraph sums the transverse term per letter class and *adds* the classes,
/// where summing over all classes at once is the same bound when one class is
/// cut and a tighter one when several are; and its per-leg term is
/// `max(e_X, pt_X, …)`, where only the transverse threshold is used here,
/// because an energy cut is a lab-frame quantity and the sum is taken in the
/// partonic centre of mass.
///
/// A run whose final state is massless and uncut still gets `0` here, which is
/// what `dsqrt_shat` is for: no cut implies no threshold.
///
/// The cuts compiled on their own, `HT` ([`ht_shat_floor`]) and `mmnl`
/// ([`mmnl_shat_floor`]), `misset`, and the forced lines ([`forced_shat_floor`]) bound ŝ
/// separately; the caller takes the largest.
fn shat_min_hint(
    rc: &RunCard,
    legs: &[ExternalLeg],
    infos: &[LegInfo],
    single: &[SingleLegCut],
    ranks: &[&RankCut],
) -> f64 {
    let dsqrt_shat = rc.float("dsqrt_shat");
    let mut hint = dsqrt_shat * dsqrt_shat;

    // A same-flavour opposite-charge lepton pair carries the mmll bound;
    // m_pair ≤ √ŝ makes mmll² a valid lower bound on ŝ.
    let mmll = rc.float("mmll");
    if mmll > 0.0 {
        let has_ll_pair = infos.iter().enumerate().any(|(a, li)| {
            infos.iter().skip(a + 1).any(|lj| {
                li.do_cuts
                    && lj.do_cuts
                    && li.letter == Some(Letter::Lepton)
                    && lj.letter == Some(Letter::Lepton)
                    && li.pdg.unsigned_abs() == lj.pdg.unsigned_abs()
                    && li.pdg * lj.pdg < 0
            })
        });
        if has_ll_pair {
            hint = hint.max(mmll * mmll);
        }
    }

    // Σ over the legs a single-leg cut holds above a transverse threshold. Legs
    // without one contribute nothing, which is what makes the sum a bound rather
    // than an estimate.
    let mut pt_sum: f64 = single.iter().map(|c| c.pt_min.max(0.0)).sum();
    // A ranked class's members sum to at least its rank floor, which also reads
    // their single-leg thresholds, so it replaces their share of the sum.
    for r in ranks {
        let own: Vec<f64> = r
            .members
            .iter()
            .map(|&idx| {
                single
                    .iter()
                    .find(|c| c.idx == idx)
                    .map_or(0.0, |c| c.pt_min.max(0.0))
            })
            .collect();
        let own_sum: f64 = own.iter().sum();
        pt_sum += (r.pt_sum_floor(&own) - own_sum).max(0.0);
    }
    hint = hint.max(pt_sum * pt_sum);

    // Σ over every final-state mass, cut or not: the production threshold.
    let mass_sum: f64 = legs
        .iter()
        .filter(|l| l.is_final)
        .map(|l| l.mass.max(0.0))
        .sum();
    hint = hint.max(mass_sum * mass_sum);

    hint
}

// ── kinematic helpers (mirroring kin_functions.f) ───────────────────────────

#[inline]
fn c<F: Real>(x: f64) -> F {
    F::from(x).expect("f64 threshold representable in F")
}

/// Transverse momentum `√(px² + py²)` (`kin_functions.f:212` `pt`).
fn transverse<F: Real>(p: LorentzVector<F>) -> F {
    (p.px() * p.px() + p.py() * p.py()).sqrt()
}

/// Rapidity `½·ln((E+pz)/(E−pz))` (`kin_functions.f:95` `rap`). When `E ≤ |pz|`
/// MadGraph returns a large negative sentinel so `|rap|` overflows any active η
/// window; we mirror that so such legs fail an active cut.
fn rapidity<F: Real>(p: LorentzVector<F>) -> F {
    let e = p.e();
    let pz = p.pz();
    let timelike = e.le_mask(pz.abs());
    F::select_with(
        timelike,
        || c::<F>(-1e99),
        || {
            // (E+pz)/(E−pz) = (m² + pT²)/(E−pz)² ≥ (pT/2E)²: a subnormal needs
            // pT/E below 3e-154, far finer than the 2⁻⁵³ steps the phase space
            // draws its angles in; a leg exactly on the axis gives 0 and `−∞`.
            let ratio = (e + pz) / (e - pz);
            debug_assert_log_domain(ratio, !timelike);
            c::<F>(0.5) * ratio.ln()
        },
    )
}

/// Azimuthal opening angle in `[0, π]` (`kin_functions.f:164` `DELTA_PHI`).
fn delta_phi<F: Real>(pi: LorentzVector<F>, pj: LorentzVector<F>) -> F {
    let denom = (pi.px() * pi.px() + pi.py() * pi.py()).sqrt()
        * (pj.px() * pj.px() + pj.py() * pj.py()).sqrt();
    let cos = (pi.px() * pj.px() + pi.py() * pj.py()) / denom;
    let cos = cos.max(c::<F>(-0.99999999)).min(c::<F>(0.99999999));
    cos.acos()
}

/// ΔR² = Δφ² + Δy² (`kin_functions.f:42` `R2`).
fn delta_r2<F: Real>(pi: LorentzVector<F>, pj: LorentzVector<F>) -> F {
    let dphi = delta_phi(pi, pj);
    let dy = rapidity(pi) - rapidity(pj);
    dphi * dphi + dy * dy
}

/// Squared transverse momentum of the pair sum (`kin_functions.f:76` `PtDot`).
fn pair_pt2<F: Real>(pi: LorentzVector<F>, pj: LorentzVector<F>) -> F {
    let px = pi.px() + pj.px();
    let py = pi.py() + pj.py();
    px * px + py * py
}

/// Invariant-mass² window test replicating the normal/inverted branches of
/// `cuts.f:486`. `m2_min`/`m2_max` are signed squares; `m2_max < 0` disables the
/// upper bound.
fn mass_window_ok<F: Real>(m2: F, m2_min: f64, m2_max: f64) -> F::Mask {
    if m2_min <= m2_max || m2_max < 0.0 {
        // Normal window: reject below min or above max.
        let low = m2.lt_mask(c::<F>(m2_min));
        if m2_max >= 0.0 {
            !(low | m2.gt_mask(c::<F>(m2_max)))
        } else {
            !low
        }
    } else {
        // Inverted window (veto band): reject strictly between max and min.
        !(m2.gt_mask(c::<F>(m2_max)) & m2.lt_mask(c::<F>(m2_min)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type V = LorentzVector<f64>;

    fn card(text: &str) -> RunCard {
        RunCard::parse(text).unwrap()
    }

    /// Massless four-momentum from transverse momentum, rapidity, azimuth.
    /// For a massless leg rapidity equals the `y` argument exactly.
    fn lep(pt: f64, y: f64, phi: f64) -> V {
        V::new(pt * y.cosh(), pt * phi.cos(), pt * phi.sin(), pt * y.sinh())
    }

    fn beams(e: f64) -> (V, V) {
        (V::new(e, 0.0, 0.0, e), V::new(e, 0.0, 0.0, -e))
    }

    fn dy_legs() -> Vec<ExternalLeg> {
        vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
        ]
    }

    /// [in1, in2, e-, e+] with the two leptons back-to-back, well clear of the
    /// default lepton cuts, and beams giving a comfortable ŝ.
    fn dy_momenta(l1: V, l2: V) -> Vec<V> {
        let (b1, b2) = beams(500.0);
        vec![b1, b2, l1, l2]
    }

    // ── filters that admit every point ──────────────────────────────────

    fn z_decay_legs() -> Vec<ExternalLeg> {
        vec![
            ExternalLeg::incoming(23, 91.1876),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
        ]
    }

    /// Every lepton threshold the card has, switched off.
    const LEPTON_CUTS_OFF: &str = "0 = ptl\n-1 = ptlmax\n0 = el\n-1 = elmax\n-1 = etal\n\
                                   0 = etalmin\n0 = drll\n-1 = drllmax\n0 = mmll\n-1 = mmllmax\n";

    #[test]
    fn a_filter_with_every_threshold_off_admits_every_point() {
        let legs = z_decay_legs();
        let off = Cuts::compile(&card(LEPTON_CUTS_OFF), &legs).unwrap();
        assert!(off.admits_every_point());
        let decay = Cuts::compile(&RunCard::decay_default(), &legs).unwrap();
        assert!(decay.admits_every_point());
        let lo_default = Cuts::compile(&card(""), &legs).unwrap();
        assert!(!lo_default.admits_every_point());
    }

    /// Each family of threshold, switched on alone against an otherwise empty
    /// filter, withdraws the claim.
    #[test]
    fn each_threshold_withdraws_the_claim_that_nothing_is_rejected() {
        let legs = z_decay_legs();
        for on in [
            "1 = ptl",
            "50 = ptlmax",
            "1 = el",
            "50 = elmax",
            "2.5 = etal",
            "0.5 = etalmin",
            "0.4 = drll",
            "3 = drllmax",
            "1 = mmll",
            "50 = mmllmax",
            "1 = mmnl",
            "50 = mmnlmax",
            "1 = htjmin",
            "50 = htjmax",
            "1 = ihtmin",
            "50 = ihtmax",
            "1 = ptl1min",
            "50 = ptl2max",
            "1 = ptj1min",
            "50 = ptj1max",
        ] {
            let cuts = Cuts::compile(&card(&format!("{LEPTON_CUTS_OFF}{on}\n")), &legs).unwrap();
            assert!(!cuts.admits_every_point(), "{on}");
        }
    }

    /// The ŝ window and the decay-chain windows are thresholds too.
    #[test]
    fn a_shat_window_or_a_decay_window_withdraws_the_claim() {
        let off = |extra: &str| card(&format!("{LEPTON_CUTS_OFF}{extra}"));
        let open = Cuts::compile(&off(""), &dy_legs()).unwrap();
        assert!(open.admits_every_point());
        for on in ["100 = dsqrt_shat\n", "1000 = dsqrt_shatmax\n"] {
            let cuts = Cuts::compile(&off(on), &dy_legs()).unwrap();
            assert!(!cuts.admits_every_point(), "{on}");
        }

        let lines = forced(vec![vec![z_line(0b0011), z_line(0b1100)]]);
        let legs = four_lepton_legs();
        let unforced = Cuts::compile(&off(""), &legs).unwrap();
        assert!(unforced.admits_every_point());
        let windowed = Cuts::compile_with(&off(""), &legs, &lines).unwrap();
        assert!(windowed.has_windows() && !windowed.admits_every_point());
    }

    // ── single-leg pT ───────────────────────────────────────────────────
    #[test]
    fn pt_min_boundary() {
        // Isolate ptl: disable eta and dr.
        let cuts = Cuts::compile(&card("-1 = etal\n0 = drll\n"), &dy_legs()).unwrap();
        let other = lep(50.0, 0.0, std::f64::consts::PI);
        // ptl default = 10; pt < 10 fails, pt == 10 passes (strict `<`).
        assert!(!cuts.pass(&dy_momenta(lep(9.9, 0.0, 0.0), other)));
        assert!(cuts.pass(&dy_momenta(lep(10.0, 0.0, 0.0), other)));
        assert!(cuts.pass(&dy_momenta(lep(10.1, 0.0, 0.0), other)));
    }

    #[test]
    fn pt_max_boundary() {
        let cuts = Cuts::compile(&card("-1 = etal\n0 = drll\n40 = ptlmax\n"), &dy_legs()).unwrap();
        let other = lep(30.0, 0.0, std::f64::consts::PI);
        assert!(cuts.pass(&dy_momenta(lep(40.0, 0.0, 0.0), other)));
        assert!(!cuts.pass(&dy_momenta(lep(40.1, 0.0, 0.0), other)));
    }

    // ── single-leg E ────────────────────────────────────────────────────
    #[test]
    fn e_min_boundary_is_strict() {
        // el = 15; energy of a y=0 lepton is its pT. E <= el fails (strict).
        let cuts =
            Cuts::compile(&card("0 = ptl\n-1 = etal\n0 = drll\n15 = el\n"), &dy_legs()).unwrap();
        let other = lep(50.0, 0.0, std::f64::consts::PI);
        assert!(!cuts.pass(&dy_momenta(lep(14.0, 0.0, 0.0), other)));
        assert!(!cuts.pass(&dy_momenta(lep(15.0, 0.0, 0.0), other))); // equality fails
        assert!(cuts.pass(&dy_momenta(lep(16.0, 0.0, 0.0), other)));
    }

    #[test]
    fn e_max_boundary() {
        let cuts = Cuts::compile(
            &card("0 = ptl\n-1 = etal\n0 = drll\n30 = elmax\n"),
            &dy_legs(),
        )
        .unwrap();
        let other = lep(20.0, 0.0, std::f64::consts::PI);
        assert!(cuts.pass(&dy_momenta(lep(30.0, 0.0, 0.0), other)));
        assert!(!cuts.pass(&dy_momenta(lep(31.0, 0.0, 0.0), other)));
    }

    // ── single-leg η (rapidity) + sign symmetry ─────────────────────────
    #[test]
    fn eta_max_boundary_and_sign_symmetry() {
        // etal default 2.5; |y| > 2.5 fails, symmetric in sign.
        let cuts = Cuts::compile(&card("0 = ptl\n0 = drll\n"), &dy_legs()).unwrap();
        let other = lep(50.0, 0.0, std::f64::consts::PI);
        assert!(cuts.pass(&dy_momenta(lep(20.0, 2.4, 0.0), other)));
        assert!(!cuts.pass(&dy_momenta(lep(20.0, 2.6, 0.0), other)));
        assert!(cuts.pass(&dy_momenta(lep(20.0, -2.4, 0.0), other)));
        assert!(!cuts.pass(&dy_momenta(lep(20.0, -2.6, 0.0), other)));
    }

    #[test]
    fn eta_min_boundary() {
        // etalmin = 1.0; |y| < 1.0 fails.
        let cuts = Cuts::compile(
            &card("0 = ptl\n5 = etal\n0 = drll\n1.0 = etalmin\n"),
            &dy_legs(),
        )
        .unwrap();
        let other = lep(50.0, 3.0, std::f64::consts::PI);
        assert!(!cuts.pass(&dy_momenta(lep(20.0, 0.9, 0.0), other)));
        assert!(cuts.pass(&dy_momenta(lep(20.0, 1.1, 0.0), other)));
    }

    // ── pairwise ΔR incl. φ wrap-around ─────────────────────────────────
    #[test]
    fn delta_r_boundary() {
        // drll defaults to 0.4; the stored bound is the signed square dr·|dr| =
        // 0.16, compared against ΔR² (cuts.f FIRSTTIME squaring). With Δy = 0 the
        // effective cut is the standard ΔR ≥ 0.4: Δφ = 0.3 ⇒ ΔR² = 0.09 < 0.16
        // fails; Δφ = 0.5 ⇒ ΔR² = 0.25 > 0.16 passes.
        let cuts = Cuts::compile(&card("0 = ptl\n-1 = etal\n"), &dy_legs()).unwrap();
        assert!(!cuts.pass(&dy_momenta(lep(30.0, 0.0, 0.0), lep(30.0, 0.0, 0.3))));
        assert!(cuts.pass(&dy_momenta(lep(30.0, 0.0, 0.0), lep(30.0, 0.0, 0.5))));
    }

    #[test]
    fn delta_r_phi_wraparound() {
        // Two leptons straddling the 2π seam are actually close in azimuth
        // (opening angle ≈ 0.18 rad), so the drll cut must reject them.
        let cuts = Cuts::compile(&card("0 = ptl\n-1 = etal\n"), &dy_legs()).unwrap();
        let a = lep(30.0, 0.0, 0.1);
        let b = lep(30.0, 0.0, 6.2); // ≈ 2π − 0.083
        assert!(!cuts.pass(&dy_momenta(a, b)));
        // Sanity: the true opening angle ≈ 0.18 gives ΔR² well below the drll=0.4
        // bound (0.4² = 0.16), so it is rejected; the naive |Δφ| ≈ 6.1 would not.
        assert!(delta_r2(a, b) < 0.4 * 0.4);
    }

    // ── pairwise invariant mass ─────────────────────────────────────────
    #[test]
    fn mass_min_max_window() {
        // Back-to-back leptons at y=0: m_ll = 2·pT.
        let cuts = Cuts::compile(
            &card("0 = ptl\n-1 = etal\n0 = drll\n50 = mmll\n120 = mmllmax\n"),
            &dy_legs(),
        )
        .unwrap();
        let pair = |pt: f64| dy_momenta(lep(pt, 0.0, 0.0), lep(pt, 0.0, std::f64::consts::PI));
        assert!(!cuts.pass(&pair(24.0))); // m = 48 < 50
        assert!(cuts.pass(&pair(30.0))); // m = 60
        assert!(cuts.pass(&pair(60.0))); // m = 120 (== max, passes)
        assert!(!cuts.pass(&pair(61.0))); // m = 122 > 120
    }

    #[test]
    fn mass_cut_only_same_flavor_opposite_charge() {
        // Two same-charge leptons (e-, e-) are not an mmll pair → no mass cut.
        let legs = vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(11, 0.0),
        ];
        let cuts =
            Cuts::compile(&card("0 = ptl\n-1 = etal\n0 = drll\n1000 = mmll\n"), &legs).unwrap();
        // m = 60 would fail an active mmll, but the cut does not apply here.
        assert!(cuts.pass(&dy_momenta(
            lep(30.0, 0.0, 0.0),
            lep(30.0, 0.0, std::f64::consts::PI)
        )));
    }

    // ── ŝ window ────────────────────────────────────────────────────────
    #[test]
    fn shat_window() {
        let cuts =
            Cuts::compile(&card("100 = dsqrt_shat\n200 = dsqrt_shatmax\n"), &dy_legs()).unwrap();
        // Final-state leptons chosen to pass default single-leg + dr cuts.
        let l1 = lep(40.0, 0.0, 0.0);
        let l2 = lep(40.0, 0.0, std::f64::consts::PI);
        let with = |e: f64| {
            let (b1, b2) = beams(e);
            vec![b1, b2, l1, l2]
        };
        assert!(!cuts.pass(&with(40.0))); // √ŝ = 80 < 100
        assert!(cuts.pass(&with(75.0))); // √ŝ = 150 ∈ [100,200]
        assert!(!cuts.pass(&with(120.0))); // √ŝ = 240 > 200
    }

    // ── ptll (dilepton-system pT) ───────────────────────────────────────
    #[test]
    fn ptll_window() {
        // Both leptons at φ = 0: pair pT = pt1 + pt2.
        let cuts = Cuts::compile(
            &card("0 = ptl\n-1 = etal\n0 = drll\n20 = ptllmin\n"),
            &dy_legs(),
        )
        .unwrap();
        let pair = |pt: f64| dy_momenta(lep(pt, 0.0, 0.0), lep(pt, 0.0, 0.0));
        assert!(!cuts.pass(&pair(5.0))); // pair pT = 10 < 20
        assert!(cuts.pass(&pair(15.0))); // pair pT = 30 > 20
    }

    // ── mmnl (lepton + neutrino system) ─────────────────────────────────
    #[test]
    fn mmnl_window() {
        // e- + ν_e; the mmnl cut is on the mass of their sum.
        let legs = vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-1, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(12, 0.0),
        ];
        let cuts =
            Cuts::compile(&card("0 = ptl\n-1 = etal\n0 = drll\n50 = mmnl\n"), &legs).unwrap();
        let sys = |pt: f64| {
            let (b1, b2) = beams(500.0);
            vec![
                b1,
                b2,
                lep(pt, 0.0, 0.0),
                lep(pt, 0.0, std::f64::consts::PI),
            ]
        };
        assert!(!cuts.pass(&sys(24.0))); // m = 48 < 50
        assert!(cuts.pass(&sys(30.0))); // m = 60 > 50
    }

    // ── shat_min hint ───────────────────────────────────────────────────
    #[test]
    fn shat_min_hint_combinations() {
        // Default DY: only the 2·ptl bound is active ⇒ (2·10)² = 400.
        let c0 = Cuts::compile(&RunCard::default(), &dy_legs()).unwrap();
        assert_eq!(c0.shat_min(), 400.0);

        // dsqrt_shat dominates.
        let c1 = Cuts::compile(&card("50 = dsqrt_shat\n"), &dy_legs()).unwrap();
        assert_eq!(c1.shat_min(), 2500.0);

        // mmll dominates.
        let c2 = Cuts::compile(&card("60 = mmll\n"), &dy_legs()).unwrap();
        assert_eq!(c2.shat_min(), 3600.0);

        // ptl bound when the others are small.
        let c3 = Cuts::compile(&card("25 = ptl\n"), &dy_legs()).unwrap();
        assert_eq!(c3.shat_min(), 2500.0); // (2·25)²
    }

    /// `p p > b b~` external legs at `maxjetflavor = 4`, so both b quarks
    /// classify as the `b` letter and carry `ptb` rather than `ptj`.
    fn bb_legs(mass: f64) -> Vec<ExternalLeg> {
        vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(5, mass),
            ExternalLeg::outgoing(-5, mass),
        ]
    }

    /// The floor a purely hadronic final state gets, against the number
    /// MadGraph's own `setcuts.f` computes for the same card.
    ///
    /// For the banked `pp_to_bb_fixed` card — `ptb = 20`, `mb = 4.7`,
    /// `mmbb = dsqrt_shat = 0` — `setcuts.f`'s b-class branch accumulates
    /// `smin_p = max(eb,ptb,xptb,0) + max(eb,ptb,0) = 40` and takes
    /// `max(smin_p**2, -2·mb**2, 0) = 1600`, then `max(smin, (2·mb)**2, 0)`
    /// leaves it at 1600. Nothing here may exceed that: the banked run
    /// integrated `τ` from `1600/s` up, so a higher floor would clip a region
    /// its cross section covers.
    #[test]
    fn a_hadronic_final_state_gets_a_floor_from_its_pt_cut() {
        let bb = card("4 = maxjetflavor\n20.0 = ptb\n5.0 = etab\n0.0 = mmbb\n0.0 = dsqrt_shat\n");
        let cuts = Cuts::compile(&bb, &bb_legs(4.7)).unwrap();
        assert_eq!(cuts.shat_min(), 1600.0);

        // The mass sum takes over once it beats the transverse sum: two 100 GeV
        // legs cannot be made below (2·100)² whatever the pT threshold says.
        let heavy = Cuts::compile(&bb, &bb_legs(100.0)).unwrap();
        assert_eq!(heavy.shat_min(), 40000.0);
    }

    /// The `(τ, y)` map divides by `ln(1/τ_min)`, so `shat_min = 0` is not a
    /// loose floor but an unusable one. Every final state with a mass or a
    /// transverse threshold has to give a positive value, whatever its flavour
    /// content — that is the property, not the individual numbers.
    #[test]
    fn every_massive_or_pt_cut_final_state_has_a_positive_floor() {
        let cases: [(&str, Vec<ExternalLeg>); 5] = [
            // b quarks: a pT cut and a mass, no lepton anywhere.
            ("4 = maxjetflavor\n20.0 = ptb\n", bb_legs(4.7)),
            // Massless jets: the pT cut alone.
            (
                "4 = maxjetflavor\n20.0 = ptj\n",
                vec![
                    ExternalLeg::incoming(21, 0.0),
                    ExternalLeg::incoming(21, 0.0),
                    ExternalLeg::outgoing(21, 0.0),
                    ExternalLeg::outgoing(21, 0.0),
                ],
            ),
            // Photons.
            (
                "10.0 = pta\n",
                vec![
                    ExternalLeg::incoming(2, 0.0),
                    ExternalLeg::incoming(-2, 0.0),
                    ExternalLeg::outgoing(22, 0.0),
                    ExternalLeg::outgoing(22, 0.0),
                ],
            ),
            // Top pairs: `do_cuts` is off above 20 GeV, so the mass sum is the
            // only bound left and it has to be the one that fires.
            (
                "4 = maxjetflavor\n",
                vec![
                    ExternalLeg::incoming(21, 0.0),
                    ExternalLeg::incoming(21, 0.0),
                    ExternalLeg::outgoing(6, 173.0),
                    ExternalLeg::outgoing(-6, 173.0),
                ],
            ),
            // Leptons, the case that already worked.
            ("", dy_legs()),
        ];
        for (text, legs) in cases {
            let cuts = Cuts::compile(&card(text), &legs).unwrap();
            let shat_min = cuts.shat_min();
            assert!(
                shat_min > 0.0 && shat_min.is_finite(),
                "legs {legs:?} under card {text:?} left shat_min = {shat_min}"
            );
            assert!(
                (1.0f64 / (shat_min / (13000.0 * 13000.0))).ln().is_finite(),
                "legs {legs:?} under card {text:?} leave ln(1/tau_min) unusable"
            );
        }
    }

    // ── spacelike floor ─────────────────────────────────────────────────

    /// `p p > l+ l- j` external legs: `[u, u~, e+, e-, g]`.
    fn llj_legs() -> Vec<ExternalLeg> {
        vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(21, 0.0),
        ]
    }

    /// The energy floor of a subsystem is the sum of its legs' transverse-momentum
    /// thresholds, the `emin` threshold where it is the larger one, and nothing for
    /// a leg the cuts leave free.
    #[test]
    fn energy_floor_sums_the_legs_thresholds() {
        // llj final-state order: l+, l-, j ⇒ ptl + ptl + ptj = 10 + 10 + 20.
        let llj = Cuts::compile(&RunCard::default(), &llj_legs()).unwrap();
        assert_eq!(llj.energy_floor(0b001), 10.0);
        assert_eq!(llj.energy_floor(0b100), 20.0);
        assert_eq!(llj.energy_floor(0b011), 20.0);
        assert_eq!(llj.energy_floor(0b111), 40.0);
        assert_eq!(llj.energy_floor(0), 0.0);

        // `ej` above `ptj` takes over for the jet and only for the jet.
        let energetic = Cuts::compile(&card("50 = ej\n"), &llj_legs()).unwrap();
        assert_eq!(energetic.energy_floor(0b100), 50.0);
        assert_eq!(energetic.energy_floor(0b011), 20.0);

        // A card that switches the thresholds off implies nothing.
        let free = Cuts::compile(&card("0 = ptj\n0 = ptl\n"), &llj_legs()).unwrap();
        assert_eq!(free.energy_floor(0b111), 0.0);
    }

    /// With `xqcut` set the resolved card carries `setcuts.f`'s rewrites, and the
    /// filter applies them: the jet threshold is `xqcut`, the lepton–jet
    /// separation is gone, and the jet–jet mass threshold is `xqcut`, each only
    /// on legs `do_cuts` admits.
    #[test]
    fn an_xqcut_card_cuts_with_the_rewritten_jet_thresholds() {
        let rc = card("30 = xqcut\n");
        let llj = Cuts::compile(&rc, &llj_legs()).unwrap();
        assert_eq!(llj.spacelike_floor(), 900.0);
        let (b1, b2) = beams(500.0);
        let lp = lep(50.0, 0.0, 0.0);
        let lm = lep(50.0, 0.3, std::f64::consts::PI);
        // A jet at 29 GeV fails, at 31 passes, and passes 0.1 away from a lepton.
        assert!(!llj.pass(&[b1, b2, lp, lm, lep(29.0, 1.0, 1.0)]));
        assert!(llj.pass(&[b1, b2, lp, lm, lep(31.0, 1.0, 1.0)]));
        assert!(llj.pass(&[b1, b2, lp, lm, lep(31.0, 0.1, 0.0)]));
        let plain = Cuts::compile(&RunCard::default(), &llj_legs()).unwrap();
        assert!(!plain.pass(&[b1, b2, lp, lm, lep(31.0, 0.1, 0.0)]));

        // Two jets: `mmjj = 30` and `drjj = 0`.
        let jj = vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(21, 0.0),
            ExternalLeg::outgoing(21, 0.0),
        ];
        let jj_cuts = Cuts::compile(&rc, &jj).unwrap();
        // Close together: pair mass ≈ 40 · 0.3 = 12 < 30, refused by mmjj alone.
        assert!(!jj_cuts.pass(&[b1, b2, lep(40.0, 0.0, 0.0), lep(40.0, 0.3, 0.0)]));
        assert!(jj_cuts.pass(&[b1, b2, lep(40.0, 0.0, 0.0), lep(40.0, 0.9, 0.0)]));

        // `do_cuts`: a leg above 20 GeV of mass is exempt from every jet cut.
        let heavy = vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(1, 25.0),
            ExternalLeg::outgoing(-1, 25.0),
        ];
        let heavy_cuts = Cuts::compile(&rc, &heavy).unwrap();
        assert_eq!(heavy_cuts.spacelike_floor(), 0.0);
    }

    /// The phase-space floors MadEvent derives from `xqcut` (`setcuts.f`
    /// `setxqcuts`, read in `myamp.f` `set_peaks`) are a jet's energy floor
    /// `√(xqcut² − m²)` and an s-channel jet pair's mass floor `xqcut`. After the
    /// `ptj = mmjj = xqcut` rewrite the compiled cuts carry both, so the channels
    /// the maps build from `energy_floor`, `timelike_floor` and `spacelike_floor`
    /// already start there: a massless jet's energy floor is its `pT` threshold
    /// `xqcut`, a jet pair's mass floor is `mmjj = xqcut`, and the spacelike
    /// regulator is `xqcut²`. A rewrite that stopped reaching any of the three
    /// would show here.
    #[test]
    fn madevents_xqcut_floors_reach_the_maps_through_the_rewritten_cuts() {
        let rc = card("30 = xqcut\n50 = mmll\n");
        let lljj = vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
            ExternalLeg::outgoing(21, 0.0),
            ExternalLeg::outgoing(2, 0.0),
        ];
        let cuts = Cuts::compile(&rc, &lljj).unwrap();
        let (leptons, jet, other_jet) = (0b0011, 0b0100, 0b1000);
        assert_eq!(cuts.energy_floor(jet), 30.0);
        assert_eq!(cuts.energy_floor(other_jet), 30.0);
        assert_eq!(cuts.timelike_floor(jet | other_jet), 900.0);
        assert_eq!(cuts.timelike_floor(leptons), 2500.0);
        assert_eq!(cuts.spacelike_floor(), 900.0);
        // Without `xqcut` the same card's jets keep `ptj = 20`, and their pair
        // floor is only the one `drjj = 0.4` implies, `2·20²·(1 − cos 0.4) ≈ 63`.
        let plain = Cuts::compile(&card("50 = mmll\n"), &lljj).unwrap();
        assert_eq!(plain.energy_floor(jet), 20.0);
        assert!(plain.timelike_floor(jet | other_jet) < 64.0);
    }

    /// MadEvent's lower limit on τ under `xqcut` is `(Σ xe)²/s` with a jet's
    /// floor `max(ptj, sqrt(xqcut² − m²))` (`myamp.f`, `setxqcuts`). With `ptj`
    /// rewritten to `xqcut` that limit is implied by the cuts: no accepted point
    /// sits below it, so it moves no cross section. A limit that did cut would
    /// show here as an accepted point below it.
    #[test]
    fn madevents_xqcut_tau_floor_is_implied_by_the_rewritten_cuts() {
        use rand::{Rng, SeedableRng};
        let rc = card("30 = xqcut\n");
        let cuts = Cuts::compile(&rc, &llj_legs()).unwrap();
        // Leptons at `ptl`, the jet at `max(ptj, xqcut)`.
        let etot: f64 = rc.float("ptl") * 2.0 + rc.float("ptj").max(30.0);
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x5EED_41);
        let mut accepted = 0;
        for _ in 0..200_000 {
            let l1 = lep(
                rng.random_range(5.0..80.0),
                rng.random_range(-3.0..3.0),
                rng.random_range(0.0..6.3),
            );
            let l2 = lep(
                rng.random_range(5.0..80.0),
                rng.random_range(-3.0..3.0),
                rng.random_range(0.0..6.3),
            );
            let (px, py) = (-(l1.px() + l2.px()), -(l1.py() + l2.py()));
            let pt = (px * px + py * py).sqrt();
            let y: f64 = rng.random_range(-4.0..4.0);
            let j = V::new(pt * y.cosh(), px, py, pt * y.sinh());
            let (e, pz) = (l1.e() + l2.e() + j.e(), l1.pz() + l2.pz() + j.pz());
            let b1 = V::new((e + pz) / 2.0, 0.0, 0.0, (e + pz) / 2.0);
            let b2 = V::new((e - pz) / 2.0, 0.0, 0.0, -(e - pz) / 2.0);
            if cuts.pass(&[b1, b2, l1, l2, j]) {
                accepted += 1;
                let shat = e * e - pz * pz;
                assert!(
                    shat >= etot * etot,
                    "ŝ = {shat} below the τ floor {}",
                    etot * etot
                );
            }
        }
        assert!(accepted > 1000, "only {accepted} accepted points");
    }

    #[test]
    fn a_single_leg_side_bounds_the_transfer_at_its_own_threshold() {
        // llj final-state order: l+, l-, j at ptl = 10, ptj = 20.
        let llj = Cuts::compile(&RunCard::default(), &llj_legs()).unwrap();
        assert_eq!(llj.single_leg_transfer_bound(0b100, 0), Some(400.0));
        assert_eq!(llj.single_leg_transfer_bound(0b001, 0), Some(100.0));
        assert_eq!(llj.single_leg_transfer_bound(0b011, 0), None);
        assert_eq!(llj.single_leg_transfer_bound(0, 0), None);

        // A leg with no threshold proves nothing, and says so with a zero.
        let free = Cuts::compile(&card("0 = ptl\n"), &llj_legs()).unwrap();
        assert_eq!(free.single_leg_transfer_bound(0b010, 0), Some(0.0));
        assert_eq!(free.single_leg_transfer_bound(0b100, 0), Some(400.0));
    }

    #[test]
    fn spacelike_floor_is_the_hardest_single_leg_pt_squared() {
        // The banked llj card: ptj = 20 over ptl = 10 ⇒ |t| ≳ 400 GeV².
        let llj = Cuts::compile(&RunCard::default(), &llj_legs()).unwrap();
        assert_eq!(llj.spacelike_floor(), 400.0);

        // The jet is what carries it: raise the lepton threshold past the jet's
        // and the floor follows the leptons instead.
        let leptonic = Cuts::compile(&card("30 = ptl\n"), &llj_legs()).unwrap();
        assert_eq!(leptonic.spacelike_floor(), 900.0);

        // Drell-Yan has no jet, so its floor is the lepton threshold.
        let dy = Cuts::compile(&RunCard::default(), &dy_legs()).unwrap();
        assert_eq!(dy.spacelike_floor(), 100.0);
    }

    /// A run with no active single-leg `pT` cut has no scale to bound the transfer
    /// with, and says so rather than inventing one: a zero floor leaves every
    /// peripheral channel's support whole, and the channel floors its pole from a
    /// default scale of its own.
    #[test]
    fn spacelike_floor_is_zero_without_an_active_pt_cut() {
        let none = Cuts::compile(&card("0 = ptj\n0 = ptl\n"), &llj_legs()).unwrap();
        assert_eq!(none.spacelike_floor(), 0.0);
    }

    /// The floor is read off the *compiled* cuts, so a leg that MadGraph exempts
    /// from single-leg cuts contributes no scale. A `pdg = 5` final leg is a b at
    /// `maxjetflavor = 4` (`ptb = 0`) and a jet at `5` (`ptj = 20`).
    #[test]
    fn spacelike_floor_follows_class_membership() {
        let legs = vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(5, 0.0),
            ExternalLeg::outgoing(-5, 0.0),
        ];
        let as_b = Cuts::compile(&card("4 = maxjetflavor\n"), &legs).unwrap();
        assert_eq!(as_b.spacelike_floor(), 0.0);
        let as_jet = Cuts::compile(&card("5 = maxjetflavor\n"), &legs).unwrap();
        assert_eq!(as_jet.spacelike_floor(), 400.0);
    }

    /// The transfer bound the floor is derived from: a massless beam emitting a
    /// massless leg at transverse momentum `pT` transfers at least `pT²`. Checked
    /// against `t` computed from the momenta, over a spread of rapidities and
    /// collision energies, so the derivation is pinned rather than asserted.
    #[test]
    fn a_transverse_momentum_threshold_bounds_the_transfer_it_implies() {
        let pt = 20.0;
        for &sqrt_s in &[100.0, 500.0, 13000.0] {
            let (b1, _) = beams(0.5 * sqrt_s);
            for i in 0..40 {
                let y = -4.0 + 0.2 * f64::from(i);
                let emitted = lep(pt, y, 0.7);
                // Only rapidities the collision energy can actually reach.
                if emitted.e() > 0.5 * sqrt_s {
                    continue;
                }
                let t = (b1 - emitted).m2();
                assert!(t <= 0.0, "the rung is spacelike: t = {t}");
                assert!(
                    -t >= pt * pt - 1e-9,
                    "sqrt_s = {sqrt_s}, y = {y}: |t| = {} below pT² = {}",
                    -t,
                    pt * pt
                );
            }
        }
    }

    // ── class membership via maxjetflavor boundary ──────────────────────
    #[test]
    fn maxjetflavor_moves_b_to_jet() {
        // A pdg=5 final leg: b-class at maxjetflavor=4 (ptb=0, no cut) but a
        // jet at maxjetflavor=5 (ptj=20 applies).
        let legs = vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(5, 0.0),
            ExternalLeg::outgoing(-5, 0.0),
        ];
        let low_pt = |pt: f64| {
            let (b1, b2) = beams(500.0);
            // Large ΔR (back-to-back) so no dr cut interferes; drll only fires
            // for leptons anyway.
            vec![
                b1,
                b2,
                lep(pt, 0.0, 0.0),
                lep(pt, 0.0, std::f64::consts::PI),
            ]
        };
        let c_mjf4 = Cuts::compile(&card("20 = ptj\n"), &legs).unwrap();
        assert!(c_mjf4.pass(&low_pt(5.0))); // b-class, no pt cut

        let c_mjf5 = Cuts::compile(&card("20 = ptj\n5 = maxjetflavor\n"), &legs).unwrap();
        assert!(!c_mjf5.pass(&low_pt(5.0))); // jet-class, ptj=20 rejects
        assert!(c_mjf5.pass(&low_pt(25.0)));
    }

    #[test]
    fn photon_class_and_neutrino_suppression() {
        // Photon (pdg=22) gets the 'a' cuts (pta=10 default); neutrino (pdg=12)
        // receives no single-leg cut.
        let legs = vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(22, 0.0),
            ExternalLeg::outgoing(12, 0.0),
        ];
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let (b1, b2) = beams(500.0);
        // Photon pT below pta=10 fails; neutrino pT is irrelevant.
        assert!(!cuts.pass(&[
            b1,
            b2,
            lep(5.0, 0.0, 0.0),
            lep(0.01, 0.0, std::f64::consts::PI)
        ]));
        assert!(cuts.pass(&[
            b1,
            b2,
            lep(15.0, 0.0, 0.0),
            lep(0.01, 0.0, std::f64::consts::PI)
        ]));
    }

    #[test]
    fn heavy_leg_gets_no_single_leg_cut() {
        // A Z (pdg=23, mass 91 > 20) is do_cuts=false.
        let legs = vec![
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::incoming(-2, 0.0),
            ExternalLeg::outgoing(23, 91.1876),
        ];
        let cuts = Cuts::compile(&RunCard::default(), &legs).unwrap();
        let (b1, b2) = beams(500.0);
        // Even a tiny-pT, high-rapidity Z passes (no single-leg cut applies).
        assert!(cuts.pass(&[b1, b2, lep(0.5, 6.0, 0.0)]));
    }

    // ── parse-and-detect of unimplemented active cuts ───────────────────
    #[test]
    fn default_card_compiles() {
        assert!(Cuts::compile(&RunCard::default(), &dy_legs()).is_ok());
    }

    #[test]
    fn unimplemented_active_cut_errors() {
        let err = Cuts::compile(&card("30 = ht2min\n"), &dy_legs()).unwrap_err();
        match err {
            CutError::UnimplementedCutActive { name, .. } => assert_eq!(name, "ht2min"),
            other => panic!("{other}"),
        }
    }

    #[test]
    fn unimplemented_cut_at_default_is_ok() {
        // ht2min at its default (0) does not trip the detector.
        assert!(Cuts::compile(&card("0 = ht2min\n"), &dy_legs()).is_ok());
    }

    /// The legs of `outgoing` with the masses `mass` gives each.
    fn massive_legs(incoming: [i32; 2], outgoing: &[(i32, f64)]) -> Vec<ExternalLeg> {
        incoming
            .iter()
            .map(|&p| ExternalLeg::incoming(p, 0.0))
            .chain(outgoing.iter().map(|&(p, m)| ExternalLeg::outgoing(p, m)))
            .collect()
    }

    const TAU: f64 = 1.777;

    /// The lepton term without `misset²` is the one `setcuts.f:675` computes:
    /// the loop at `:632` stops one leg short of the last, so a lepton pair
    /// counts its first lepton alone. The values are the `smin` MadEvent printed
    /// for the banked runs below, each the maximum of the lepton term, the
    /// production threshold and `dsqrt_shat²`, and here the lepton term.
    ///
    /// The oracle shares the leg-by-leg arithmetic with the code under test, so it
    /// cannot tell a card whose other classes (jets, photons) add to `smin` from
    /// one that does not: each run has only leptons.
    #[test]
    fn the_lepton_floor_term_is_the_smin_madevent_prints() {
        let lhc = |extra: &str| card(&format!("{LHC}{extra}"));
        let term = |text: &str, legs: &[ExternalLeg]| {
            let rc = lhc(text);
            let infos = lepton_infos(&rc, legs);
            lepton_floor_term(&rc, legs, &infos)
        };
        // `pp_to_ll_qcd0` (`SubProcesses/P1_qq_ll/G*/run_01_log.txt`):
        // `Define smin to 100`, at ptl = 10.
        assert_eq!(term("", &dy_legs()), Some(100.0));
        // `bbx_to_tapta_ckm_no_b_mass`: `Define smin to 100`, massive taus.
        let tautau = massive_legs([5, -5], &[(15, TAU), (-15, TAU)]);
        assert_eq!(term("", &tautau), Some(100.0));
        // `ee_to_mumu_tata_qcd0_control_20260801`: `Define smin to 900`, the
        // first three of four leptons at ptl = 10.
        let four = massive_legs([11, -11], &[(13, 0.0), (-13, 0.0), (15, TAU), (-15, TAU)]);
        assert_eq!(term("", &four), Some(900.0));
        // The branches the banked runs do not take, from the Fortran.
        assert_eq!(term("0 = ptl\n", &dy_legs()), Some(0.0));
        assert_eq!(term("3 = ptl\n2 = el\n", &four), Some(81.0));
        assert_eq!(
            term("0 = ptl\n50 = mmll\n", &four),
            Some(3.0 * 2500.0 - TAU * TAU)
        );
        assert_eq!(term("0 = ptl\n20 = ptl1min\n", &dy_legs()), Some(400.0));
        // One counted lepton reads the largest of the four rank minima.
        assert_eq!(term("0 = ptl\n20 = ptl2min\n", &dy_legs()), Some(400.0));
        assert_eq!(term("0 = ptl\n7 = mmnl\n", &dy_legs()), Some(49.0));
        assert_eq!(term("0 = ptl\n-6 = ptllmin\n", &dy_legs()), Some(36.0));
        // No charged lepton before the last leg, no term.
        assert_eq!(term("", &legs([2, -2], &[21, 21])), None);
        assert_eq!(term("", &legs([2, 1], &[21, 11])), None);
    }

    /// The leg classification `Cuts::compile` hands the floor.
    fn lepton_infos(rc: &RunCard, legs: &[ExternalLeg]) -> Vec<LegInfo> {
        let counted = CountedCodes::from_card(rc).unwrap();
        legs.iter()
            .enumerate()
            .filter(|(_, l)| l.is_final)
            .map(|(idx, l)| classify(idx, l, rc.maxjetflavor, &counted))
            .collect()
    }

    /// At `misset = -1` the term is refused exactly where `misset²` is the
    /// maximum of the lepton term: a tie (`ptl = 1` on one counted lepton)
    /// leaves the floor where it was, and every card at or above zero, every
    /// card with a lepton cut of a GeV or more, and every process with no lepton
    /// before its last leg compiles as before.
    #[test]
    fn a_negative_misset_is_refused_where_its_square_is_the_lepton_floor() {
        let compile = |extra: &str, legs: &[ExternalLeg]| Cuts::compile(&lhc(extra), legs);
        let refused = |extra: &str, legs: &[ExternalLeg]| {
            matches!(
                compile(extra, legs),
                Err(CutError::ValueRefused {
                    field: "misset",
                    ..
                })
            )
        };
        let dy = dy_legs();
        // Where the term is the maximum.
        assert!(refused("-1 = misset\n0 = ptl\n", &dy));
        assert!(refused("-1 = misset\n0.9 = ptl\n", &dy));
        assert!(refused("-2 = misset\n1.5 = ptl\n", &dy));
        // Where something else is, or it ties.
        assert!(compile("-1 = misset\n", &dy).is_ok());
        assert!(compile("-1 = misset\n1 = ptl\n", &dy).is_ok());
        // `mmll` pairs only the counted leptons, and the loop at `:632` counts
        // the first of two.
        assert!(refused("-1 = misset\n0 = ptl\n50 = mmll\n", &dy));
        let four = massive_legs([11, -11], &[(13, 0.0), (-13, 0.0), (15, TAU), (-15, TAU)]);
        assert!(compile("-1 = misset\n0 = ptl\n50 = mmll\n", &four).is_ok());
        assert!(compile("-1 = misset\n0 = ptl\n1.01 = mmnl\n", &dy).is_ok());
        assert!(compile("-1 = misset\n0 = ptl\n3 = ptl1min\n", &dy).is_ok());
        assert!(compile("-1 = misset\n0 = ptl\n2 = ptllmin\n", &dy).is_ok());
        // Off at zero, and where there is no lepton term.
        assert!(compile("0 = misset\n0 = ptl\n", &dy).is_ok());
        assert!(compile("-1 = misset\n0 = ptl\n", &legs([2, -2], &[21, 21])).is_ok());
        assert!(compile("-1 = misset\n0 = ptl\n", &legs([2, 1], &[21, 11])).is_ok());
        // The refusal names the term and how to leave it.
        let message = compile("-1 = misset\n0 = ptl\n", &dy)
            .unwrap_err()
            .to_string();
        assert!(message.contains("setcuts.f:675"), "{message}");
        assert!(message.contains("set misset = 0"), "{message}");
    }

    /// Cards at 13 TeV (`ebeam = 6500`): the beams sum to 13000.
    const LHC: &str = "6500 = ebeam1\n6500 = ebeam2\n";

    fn lhc(extra: &str) -> RunCard {
        card(&format!("{LHC}{extra}"))
    }

    #[test]
    fn detection_needs_no_legs() {
        assert!(detect_unimplemented(&card("")).is_ok());
        assert!(matches!(
            detect_unimplemented(&card("30 = ht2min\n")),
            Err(CutError::UnimplementedCutActive { name, .. }) if name == "ht2min"
        ));
    }

    /// Every other unimplemented cut stays refused at a value no collider can
    /// bind, so the no-op rule covers exactly `HT_MAXIMA`.
    #[test]
    fn no_other_unimplemented_cut_reads_an_unbindable_value_as_default() {
        let mut refused = 0;
        for &name in UNIMPLEMENTED_CUTS {
            if HT_MAXIMA.contains(&name) {
                continue;
            }
            let Ok(cut) = RunCard::parse(&format!("{LHC}1e5 = {name}\n")) else {
                continue;
            };
            assert!(
                matches!(
                    detect_unimplemented(&cut),
                    Err(CutError::UnimplementedCutActive { .. })
                ),
                "{name} at 1e5"
            );
            refused += 1;
        }
        assert_eq!(refused, UNIMPLEMENTED_CUTS.len() - HT_MAXIMA.len());
    }

    #[test]
    fn unbindable_value_does_not_excuse_other_cuts() {
        match detect_unimplemented(&lhc("1e5 = ht2max\n1e5 = ptheavy\n")) {
            Err(CutError::UnimplementedCutActive { name, .. }) => assert_eq!(name, "ptheavy"),
            Ok(()) => panic!("ptheavy = 1e5 is an active cut"),
            Err(other) => panic!("{other}"),
        }
        assert!(detect_unimplemented(&lhc("1e5 = ht2min\n")).is_err());
    }

    /// MadGraph never applies `ptonium` or `etaonium` (`banner.py` registers
    /// them as legacy, out of `run_card.inc`), so no value is refused and none
    /// changes the compiled cuts. The values are the ones CMS cards ship
    /// (`0 = ptonium`, `-1 = etaonium`), MadGraph's defaults, and two that
    /// would bind if anything read them.
    #[test]
    fn onium_cuts_are_accepted_at_any_value_and_change_nothing() {
        let reference = Cuts::compile(&lhc(""), &dy_legs()).unwrap();
        for extra in [
            "0 = ptonium\n-1 = etaonium\n",
            "1 = ptonium\n0.6 = etaonium\n",
            "500 = ptonium\n0.01 = etaonium\n",
        ] {
            let rc = lhc(extra);
            assert!(detect_unimplemented(&rc).is_ok(), "{extra}");
            assert_eq!(
                Cuts::compile(&rc, &dy_legs()).unwrap(),
                reference,
                "{extra}"
            );
        }
    }

    // ── cut-implied timelike floors ─────────────────────────────────────

    /// The slack allowed for `DELTA_PHI`'s cosine clamp has to cover the angle the
    /// clamp actually invents, or a bound derived at the relaxed radius is not a
    /// bound at all.
    #[test]
    fn the_clamp_slack_covers_the_angle_the_clamp_invents() {
        assert!(DELTA_PHI_CLAMP_SLACK >= (0.99999999f64).acos());
    }

    /// The `ptl`/`ΔR` pair bound at `p p > l+ l- j`'s thresholds, against the value
    /// worked out by hand: `2·10·10·(1 − cos 0.4) = 15.79 GeV²`, so `m_ll ≥ 3.97`.
    #[test]
    fn the_llj_lepton_pair_floor_is_the_ptl_and_dr_minimum() {
        let cuts = Cuts::compile(&card("10 = ptl\n0.4 = drll\n"), &dy_legs()).unwrap();
        let floor = cuts.timelike_floor(0b11);
        let hand = 2.0 * 10.0 * 10.0 * (1.0 - 0.4f64.cos());
        assert!(
            (floor - hand).abs() < 1e-5 * hand,
            "floor {floor} against {hand} by hand"
        );
        assert!(
            (floor.sqrt() - 3.9734).abs() < 1e-3,
            "m_ll floor {}",
            floor.sqrt()
        );
    }

    /// An explicit pair-mass threshold is the bound where it is the tighter one,
    /// and a subsystem no threshold speaks about gets none.
    #[test]
    fn an_explicit_pair_mass_threshold_takes_over_from_the_derived_one() {
        let cuts = Cuts::compile(&card("10 = ptl\n0.4 = drll\n50 = mmll\n"), &dy_legs()).unwrap();
        assert_eq!(cuts.timelike_floor(0b11), 2500.0);
        // One leg alone is bounded by nothing pairwise.
        assert_eq!(cuts.timelike_floor(0b01), 0.0);
        assert_eq!(cuts.timelike_floor(0b10), 0.0);
    }

    /// An **inverted** mass window is a veto band, not a lower bound: it accepts
    /// everything below `mmll`, so the floor must fall back to the derived bound —
    /// and a point inside the accepted low-mass region proves the window really is
    /// the inverted one.
    #[test]
    fn a_veto_band_implies_no_mass_floor() {
        let cuts = Cuts::compile(
            &card("10 = ptl\n0.4 = drll\n-1 = etal\n50 = mmll\n20 = mmllmax\n"),
            &dy_legs(),
        )
        .unwrap();
        let derived = 2.0 * 10.0 * 10.0 * (1.0 - 0.4f64.cos());
        let floor = cuts.timelike_floor(0b11);
        assert!(
            floor < derived * 1.001 && floor > derived * 0.999,
            "floor {floor}"
        );

        // A pair below the band, separated widely enough to clear `drll`: accepted,
        // and well below the `2500` an inverted window's lower edge would have
        // imposed.
        let (l1, l2) = (lep(48.0, 0.0, 0.0), lep(48.0, 0.0, 0.41));
        let m2 = (l1 + l2).m2();
        assert!(m2 < 400.0, "m2 {m2} is not below the veto band");
        assert!(cuts.pass(&dy_momenta(l1, l2)), "m2 {m2} was rejected");
        assert!(m2 >= floor, "m2 {m2} below the floor {floor}");
    }

    /// The minimisation behind the `p_T`/`ΔR` bound, sampled on the boundary it is
    /// taken over.
    ///
    /// Both legs sit at the transverse threshold and the pair at the separation
    /// threshold, swept around the `(Δy, Δφ)` circle and boosted along the beam.
    /// Every such configuration is accepted, so every one of them has to lie at or
    /// above the floor — and the sweep's own minimum has to come back down to it,
    /// or the bound is loose enough to be cutting into the accepted region
    /// somewhere else.
    #[test]
    fn the_pair_floor_is_attained_on_the_accepted_boundary() {
        let cuts = Cuts::compile(&card("10 = ptl\n0.4 = drll\n-1 = etal\n"), &dy_legs()).unwrap();
        let floor = cuts.timelike_floor(0b11);
        // A hair outside the threshold circle, so the sweep is inside the accepted
        // region rather than on its numerical edge.
        let r = 0.4 * (1.0 + 1e-9);

        let mut lowest = f64::INFINITY;
        let mut accepted = 0;
        for k in 0..=64 {
            let theta = 0.5 * std::f64::consts::PI * k as f64 / 64.0;
            let (dy, dphi) = (r * theta.cos(), r * theta.sin());
            for &boost in &[0.0f64, 0.7, -1.9, 4.0] {
                for &extra in &[0.0f64, 5.0, 40.0] {
                    // A hair above the transverse threshold too: `pt` is rebuilt
                    // from the components and a leg placed exactly at `ptl` can
                    // round below it.
                    let l1 = lep(10.0 * (1.0 + 1e-9), boost, 0.0);
                    let l2 = lep((10.0 + extra) * (1.0 + 1e-9), boost + dy, dphi);
                    assert!(
                        cuts.pass(&dy_momenta(l1, l2)),
                        "the boundary configuration (θ {theta}, boost {boost}, extra {extra}) \
                         is not accepted, so the sweep is not sampling the accepted region"
                    );
                    accepted += 1;
                    let m2 = (l1 + l2).m2();
                    assert!(
                        m2 >= floor,
                        "an accepted pair at m² {m2} sits below the floor {floor} \
                         (θ {theta}, boost {boost}, extra {extra})"
                    );
                    lowest = lowest.min(m2);
                }
            }
        }
        assert!(accepted > 100, "{accepted} boundary configurations");
        assert!(
            lowest < floor * 1.000_01,
            "the sweep's minimum {lowest} stands well above the floor {floor}, so the \
             minimisation is not the one the bound claims"
        );
    }

    /// The bound over a whole final state, against configurations drawn rather than
    /// constructed: no point the cuts accept may sit below any subsystem's floor.
    ///
    /// This is the bias falsifier. The floors narrow where each channel puts its
    /// invariant draws, and the estimator survives that only because the region
    /// given up is entirely outside the cuts — which is this test's claim, taken
    /// over every subsystem of the final state at once.
    /// The energy floor is a bound, not a scale: no configuration the cuts accept
    /// puts any subsystem below it, in the partonic frame or in a frame boosted
    /// along the beam axis. A shaped angular draw confines itself to the window
    /// the floor admits, so an accepted point outside it would be a region that
    /// channel can never generate while its density still reports it — a bias,
    /// not a variance. Uses `g u > e+ e- u`'s legs and its banked card thresholds.
    #[test]
    fn no_accepted_configuration_sits_below_an_energy_floor() {
        use crate::phasespace::channel::PhaseSpaceMap;
        use crate::phasespace::rng::SubStream;
        use crate::phasespace::RamboChannel;

        let legs = vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(2, 0.0),
        ];
        let cuts = Cuts::compile(
            &card("20 = ptj\n10 = ptl\n5 = etaj\n2.5 = etal\n0.4 = drll\n0.4 = drjl\n"),
            &legs,
        )
        .unwrap();
        let floors: Vec<f64> = (0u64..8).map(|m| cuts.energy_floor(m)).collect();
        assert_eq!(
            floors[0b111], 40.0,
            "every leg must carry a floor for this to check anything"
        );

        let rambo = RamboChannel::<f64>::new(500.0, vec![0.0; 3]);
        let mut stream = SubStream::from_stream(0xE_F100, 3);
        let (mut accepted, mut tightest) = (0usize, f64::INFINITY);
        for _ in 0..200_000 {
            let u = stream.uniforms::<f64>(rambo.ndim());
            let out = rambo.sample(&u).momenta;
            let (b1, b2) = beams(250.0);
            let momenta = vec![b1, b2, out[0], out[1], out[2]];
            if !cuts.pass(&momenta) {
                continue;
            }
            accepted += 1;
            // A longitudinal boost moves no pT, so the bound must survive one; the
            // rapidity is the widest a 13 TeV collision gives a 500 GeV system.
            for y in [0.0f64, 1.5, -2.5] {
                let (ch, sh) = (y.cosh(), y.sinh());
                for (mask, &floor) in floors.iter().enumerate().skip(1) {
                    let e: f64 = (0..3)
                        .filter(|slot| mask & (1 << slot) != 0)
                        .map(|slot| {
                            let p = momenta[2 + slot];
                            ch * p.e() + sh * p.pz()
                        })
                        .sum();
                    assert!(
                        e >= floor,
                        "an accepted point puts subsystem {mask:03b} at E {e} (y = {y}), below \
                         its floor {floor}"
                    );
                    tightest = tightest.min(e / floor);
                }
            }
        }
        assert!(accepted > 5_000, "only {accepted} accepted points");
        eprintln!("{accepted} accepted, closest approach to an energy floor {tightest:.4}");
    }

    #[test]
    fn no_accepted_configuration_sits_below_a_subsystem_floor() {
        use crate::phasespace::channel::PhaseSpaceMap;
        use crate::phasespace::rng::SubStream;
        use crate::phasespace::RamboChannel;

        // `p p > l+ l- j` thresholds, and the same with the lepton pair held off the
        // photon pole — the two cards the weight-tail probe compares.
        for text in [
            "20 = ptj\n10 = ptl\n5 = etaj\n2.5 = etal\n0.4 = drll\n0.4 = drjl\n0 = mmll\n",
            "20 = ptj\n10 = ptl\n5 = etaj\n2.5 = etal\n0.4 = drll\n0.4 = drjl\n50 = mmll\n",
        ] {
            let legs = vec![
                ExternalLeg::incoming(2, 0.0),
                ExternalLeg::incoming(-2, 0.0),
                ExternalLeg::outgoing(-11, 0.0),
                ExternalLeg::outgoing(11, 0.0),
                ExternalLeg::outgoing(21, 0.0),
            ];
            let cuts = Cuts::compile(&card(text), &legs).unwrap();
            let floors: Vec<f64> = (0u64..8).map(|m| cuts.timelike_floor(m)).collect();
            assert!(
                floors.iter().any(|&f| f > 0.0),
                "no floor is active, so this card checks nothing"
            );

            let rambo = RamboChannel::<f64>::new(300.0, vec![0.0; 3]);
            let mut stream = SubStream::from_stream(0x7F_1005, 3);
            let (mut accepted, mut tightest) = (0usize, f64::INFINITY);
            for _ in 0..40_000 {
                let u = stream.uniforms::<f64>(rambo.ndim());
                let out = rambo.sample(&u).momenta;
                let (b1, b2) = beams(150.0);
                let momenta = vec![b1, b2, out[0], out[1], out[2]];
                if !cuts.pass(&momenta) {
                    continue;
                }
                accepted += 1;
                for (mask, &floor) in floors.iter().enumerate().skip(1) {
                    if floor <= 0.0 {
                        continue;
                    }
                    let mut sum = V::new(0.0, 0.0, 0.0, 0.0);
                    for slot in 0..3 {
                        if mask & (1 << slot) != 0 {
                            sum = sum + momenta[2 + slot];
                        }
                    }
                    let m2 = sum.m2();
                    assert!(
                        m2 >= floor,
                        "[{text}] an accepted point puts subsystem {mask:03b} at m² {m2}, \
                         below its floor {floor}"
                    );
                    tightest = tightest.min(m2 / floor);
                }
            }
            assert!(accepted > 500, "[{text}] only {accepted} accepted points");
            eprintln!(
                "[mmll {}] {accepted} accepted, closest approach to a floor {tightest:.4}",
                cuts.timelike_floor(0b011).sqrt(),
            );
        }
    }

    /// `mmnl` floors ŝ at its square, and no accepted configuration lies below: on
    /// one lepton–neutrino pair, where the floor is the cut's own edge; on two
    /// pairs, whose four legs the cut sums as one system, so the floor is `mmnl²`
    /// and not one `mmnl²` a pair; beside a jet, which the cut does not sum; on
    /// decay products exempt under `cut_decays = F`, which it still reads; and
    /// beside a `pT` floor above and below it. RAMBO at energies on both sides of
    /// the floor draws the configurations.
    #[test]
    fn no_accepted_configuration_sits_below_the_mmnl_shat_floor() {
        use crate::phasespace::channel::PhaseSpaceMap;
        use crate::phasespace::rng::SubStream;
        use crate::phasespace::RamboChannel;

        let w = |slots| ForcedLine {
            slots,
            mass: 80.4,
            width: 2.1,
        };
        let free = || forced(vec![vec![]]);
        let off = "-1 = etal\n0 = drll\n-1 = etaj\n0 = drjl\n500 = bwcutoff\n120 = mmnl\n";
        let cases: [(&str, &[i32], ForcedResonances, f64); 6] = [
            ("0 = ptl\n", &[-11, 12], free(), 120.0),
            (
                "0 = ptl\n200 = mmnlmax\n",
                &[-11, 12, 13, -14],
                free(),
                120.0,
            ),
            ("0 = ptl\n20 = ptj\n", &[-11, 12, 21], free(), 120.0),
            (
                "10 = ptl\nF = cut_decays\n",
                &[-11, 12, 13, -14],
                forced(vec![vec![w(0b0011), w(0b1100)]]),
                120.0,
            ),
            ("30 = ptl\n", &[-11, 12], free(), 120.0),
            ("0 = ptl\n150 = ptj\n", &[-11, 12, 21], free(), 150.0),
        ];
        let mut stream = SubStream::from_stream(0x7F_1006, 3);
        for (text, out, forced, root) in cases {
            // A 150 GeV jet recoiling from a 120 GeV pair needs 342 GeV.
            let span = if root > 120.0 { 6.0 } else { 2.0 };
            let text = format!("{off}{text}");
            let set = legs([2, -1], out);
            let cuts = Cuts::compile_with(&card(&text), &set, &forced).unwrap();
            assert_eq!(cuts.shat_min(), root * root, "[{text}] on {out:?}");
            let (mut accepted, mut lowest) = (0usize, f64::INFINITY);
            for k in 0..20_000 {
                let sqrt_s = root * (0.5 + span * f64::from(k) / 20_000.0);
                let rambo = RamboChannel::<f64>::new(sqrt_s, vec![0.0; out.len()]);
                let u = stream.uniforms::<f64>(rambo.ndim());
                let (b1, b2) = beams(0.5 * sqrt_s);
                let mut momenta = vec![b1, b2];
                momenta.extend(rambo.sample(&u).momenta.iter().cloned());
                if cuts.pass(&momenta) {
                    accepted += 1;
                    lowest = lowest.min(sqrt_s);
                }
            }
            assert!(accepted > 500, "[{text}] only {accepted} accepted points");
            assert!(
                lowest >= root * (1.0 - 1e-12),
                "[{text}] accepted at {lowest} GeV"
            );
            // Where the cut reads the whole final state the floor is its edge.
            if out.len() == 2 {
                assert!(lowest < 1.01 * root, "[{text}] the lowest is {lowest} GeV");
            }
        }

        // No lepton and no neutrino: the cut reads nothing, and neither does the floor.
        let jets = Cuts::compile(&card("20 = ptj\n120 = mmnl\n"), &legs([21, 21], &[21, 21]));
        assert_eq!(jets.unwrap().shat_min(), 1600.0);
    }

    // ── decay-chain windows and cut_decays ────────────────────────────────

    const MZ: f64 = 91.188;
    const WZ: f64 = 2.441404;

    /// `e+ e- > e+ e- mu+ mu-`, legs 2..6.
    fn four_lepton_legs() -> Vec<ExternalLeg> {
        vec![
            ExternalLeg::incoming(-11, 0.0),
            ExternalLeg::incoming(11, 0.0),
            ExternalLeg::outgoing(-11, 0.0),
            ExternalLeg::outgoing(11, 0.0),
            ExternalLeg::outgoing(-13, 0.0),
            ExternalLeg::outgoing(13, 0.0),
        ]
    }

    fn z_line(slots: u64) -> ForcedLine {
        ForcedLine {
            slots,
            mass: MZ,
            width: WZ,
        }
    }

    /// Forced lines with one pairing per set of lines and no massless limit.
    fn forced(patterns: Vec<Vec<ForcedLine>>) -> ForcedResonances {
        let pairings = patterns
            .iter()
            .map(|lines| Pairing {
                lines: lines.clone(),
                products: lines.iter().fold(0u64, |m, l| m | l.slots),
                ..Pairing::default()
            })
            .collect();
        ForcedResonances {
            patterns,
            massless_coloured_core: 0,
            massless_limits: Vec::new(),
            pairings,
        }
    }

    /// Outgoing legs `(a, b, c, d)` with `m(a b) = m1`, `m(c d) = m2`, `m(a d)`
    /// and `m(c b)` far from the pole, and every leg at `pT = m/2` in the
    /// transverse plane.
    fn two_pairs(m1: f64, m2: f64) -> Vec<V> {
        let (b1, b2) = beams(250.0);
        vec![
            b1,
            b2,
            V::new(m1 / 2.0, m1 / 2.0, 0.0, 0.0),
            V::new(m1 / 2.0, -m1 / 2.0, 0.0, 0.0),
            V::new(m2 / 2.0, 0.0, m2 / 2.0, 0.0),
            V::new(m2 / 2.0, 0.0, -m2 / 2.0, 0.0),
        ]
    }

    /// `|m − M| < bwcutoff·Γ` on every forced line, strictly, at the run card's
    /// `bwcutoff`.
    #[test]
    fn a_forced_line_is_cut_outside_its_window() {
        let lines = forced(vec![vec![z_line(0b0011), z_line(0b1100)]]);
        for bwcutoff in [15.0, 5.0] {
            let rc = card(&format!("{bwcutoff} = bwcutoff\n"));
            let cuts = Cuts::compile_with(&rc, &four_lepton_legs(), &lines).unwrap();
            let edge = bwcutoff * WZ;
            assert!(cuts.pass(&two_pairs(MZ + 0.999 * edge, MZ - 0.999 * edge)));
            assert!(!cuts.pass(&two_pairs(MZ + 1.001 * edge, MZ)));
            assert!(!cuts.pass(&two_pairs(MZ, MZ - 1.001 * edge)));
        }
    }

    /// A line without width is never cut (`myamp.f` tests only `prwidth > 0`), and
    /// a width below `small_width_treatment · M` is measured as it is, not at
    /// that floor: the propagator carries the unfloored width.
    #[test]
    fn the_window_is_measured_in_the_propagators_width() {
        let rc = card("");
        let zero = forced(vec![vec![ForcedLine {
            slots: 0b0011,
            mass: MZ,
            width: 0.0,
        }]]);
        // The muons are not decay products here, and sit above the default `ptl`.
        let cuts = Cuts::compile_with(&rc, &four_lepton_legs(), &zero).unwrap();
        assert!(cuts.pass(&two_pairs(10.0, 91.0)));
        let narrow = ForcedLine {
            slots: 0b0011,
            mass: MZ,
            width: 1e-6,
        };
        assert!(narrow.width < MZ * SMALL_WIDTH_TREATMENT);
        assert_eq!(narrow.window_width(), narrow.width);
        let cuts =
            Cuts::compile_with(&rc, &four_lepton_legs(), &forced(vec![vec![narrow]])).unwrap();
        let edge = 15.0 * 1e-6;
        assert!(cuts.pass(&two_pairs(MZ + 0.99 * edge, 91.0)));
        assert!(!cuts.pass(&two_pairs(MZ + 1.01 * edge, 91.0)));
    }

    /// Where different diagrams force different leg sets, a point passes when every
    /// line of *one* set is inside its window.
    #[test]
    fn a_point_passes_on_any_one_set_of_forced_lines() {
        let rc = card("");
        let both = forced(vec![
            vec![z_line(0b0011), z_line(0b1100)],
            vec![z_line(0b1001), z_line(0b0110)],
        ]);
        let cuts = Cuts::compile_with(&rc, &four_lepton_legs(), &both).unwrap();
        // Two back-to-back pairs on the pole along one axis, so the crossed pairs
        // are collinear and massless.
        let (b1, b2) = beams(250.0);
        let h = MZ / 2.0;
        let straight = vec![
            b1,
            b2,
            V::new(h, h, 0.0, 0.0),
            V::new(h, -h, 0.0, 0.0),
            V::new(h, -h, 0.0, 0.0),
            V::new(h, h, 0.0, 0.0),
        ];
        assert!(cuts.pass(&straight));
        // The second and fourth legs exchanged: now only the crossed pairs sit on
        // the pole.
        let mut crossed = straight.clone();
        crossed.swap(3, 5);
        assert!(cuts.pass(&crossed));
        let only_first = Cuts::compile_with(
            &rc,
            &four_lepton_legs(),
            &forced(vec![vec![z_line(0b0011), z_line(0b1100)]]),
        )
        .unwrap();
        assert!(!only_first.pass(&crossed));
        assert!(!cuts.pass(&two_pairs(MZ, 20.0)));
    }

    /// `cut_decays = F` leaves a decay product uncut — single-leg and pair cuts
    /// alike — while a leg no forced line produces keeps its cuts; `T` cuts both.
    /// The forced line has no width here, so its window cuts nothing and only the
    /// run card's cuts act.
    #[test]
    fn cut_decays_selects_whether_decay_products_are_cut() {
        let widthless = forced(vec![vec![ForcedLine {
            slots: 0b0011,
            mass: MZ,
            width: 0.0,
        }]]);
        let compiled =
            |text: &str| Cuts::compile_with(&card(text), &four_lepton_legs(), &widthless).unwrap();
        let pt_off = compiled("10 = ptl\n-1 = etal\n0 = drll\nFalse = cut_decays\n");
        let pt_on = compiled("10 = ptl\n-1 = etal\n0 = drll\nTrue = cut_decays\n");
        let hard = two_pairs(MZ, MZ);
        assert!(pt_off.pass(&hard) && pt_on.pass(&hard));
        // A decay product below `ptl`.
        let mut soft_product = two_pairs(MZ, MZ);
        soft_product[2] = V::new(5.0, 5.0, 0.0, 0.0);
        assert!(pt_off.pass(&soft_product));
        assert!(!pt_on.pass(&soft_product));
        // A leg no forced line produces, below `ptl`: cut either way.
        let mut soft_other = two_pairs(MZ, MZ);
        soft_other[4] = V::new(5.0, 0.0, 5.0, 0.0);
        assert!(!pt_off.pass(&soft_other) && !pt_on.pass(&soft_other));
        // `drll` between the two products, nearly collinear.
        let dr_off = compiled("0 = ptl\n-1 = etal\n0.4 = drll\nFalse = cut_decays\n");
        let dr_on = compiled("0 = ptl\n-1 = etal\n0.4 = drll\nTrue = cut_decays\n");
        let mut collinear = two_pairs(MZ, MZ);
        collinear[2] = V::new(30.0, 30.0, 0.0, 0.0);
        collinear[3] = V::new(20.0, 20.0, 0.1, 0.0);
        assert!(dr_off.pass(&collinear));
        assert!(!dr_on.pass(&collinear));
    }

    /// The legs `cut_decays = F` leaves uncut are the products of a forced line in
    /// every set.
    #[test]
    fn decay_products_are_those_of_every_set() {
        let paired = forced(vec![
            vec![z_line(0b0011), z_line(0b1100)],
            vec![z_line(0b1001), z_line(0b0110)],
        ]);
        assert_eq!(paired.decay_products(), 0b1111);
        let partial = forced(vec![vec![z_line(0b0011)], vec![z_line(0b0110)]]);
        assert_eq!(partial.decay_products(), 0b0010);
        assert_eq!(ForcedResonances::none().decay_products(), 0);
    }

    /// Each outermost forced line holds its system above `M − bwcutoff·Γ`, so their
    /// sum bounds `√ŝ` from below, as the pole masses of the undecayed legs do.
    #[test]
    fn forced_lines_bound_shat() {
        let rc = card("0 = ptl\n0 = drll\n");
        let lines = forced(vec![vec![z_line(0b0011), z_line(0b1100)]]);
        let cuts = Cuts::compile_with(&rc, &four_lepton_legs(), &lines).unwrap();
        let expected = 2.0 * (MZ - 15.0 * WZ);
        assert!((cuts.shat_min() - expected * expected).abs() < 1e-9 * expected * expected);
        let unforced = Cuts::compile(&rc, &four_lepton_legs()).unwrap();
        assert_eq!(unforced.shat_min(), 0.0);
        assert!(!unforced.has_windows() && cuts.has_windows());
    }

    /// A forced line carrying the whole final state holds `√ŝ` below
    /// `M + bwcutoff·Γ`, with `Γ` unfloored below `M·small_width_treatment`; a line
    /// carrying only part of it, a set without such a line, and a process without
    /// forced lines leave ŝ unbounded.
    #[test]
    fn a_whole_state_forced_line_bounds_shat_from_above() {
        let rc = card("0 = ptl\n0 = drll\n");
        let whole = forced(vec![vec![z_line(0b0011), z_line(0b1111)]]);
        let cuts = Cuts::compile_with(&rc, &four_lepton_legs(), &whole).unwrap();
        let ceiling = MZ + 15.0 * WZ;
        assert!((cuts.shat_max() - ceiling * ceiling).abs() < 1e-9 * ceiling * ceiling);
        assert!(cuts.shat_min() < cuts.shat_max());

        let line = ForcedLine {
            slots: 0b1111,
            mass: 3500.0,
            width: 1e-3,
        };
        assert!(line.width < line.mass * SMALL_WIDTH_TREATMENT);
        let narrow =
            Cuts::compile_with(&rc, &four_lepton_legs(), &forced(vec![vec![line]])).unwrap();
        let ceiling = line.mass + 15.0 * line.width;
        assert!((narrow.shat_max() - ceiling * ceiling).abs() < 1e-9 * ceiling * ceiling);

        let partial = forced(vec![vec![z_line(0b0011), z_line(0b1100)]]);
        let either = forced(vec![vec![z_line(0b1111)], vec![z_line(0b0011)]]);
        for lines in [partial, either, ForcedResonances::none()] {
            let cuts = Cuts::compile_with(&rc, &four_lepton_legs(), &lines).unwrap();
            assert_eq!(cuts.shat_max(), f64::INFINITY, "{lines:?}");
        }
    }

    /// The forced lines read off stitched diagrams: one set on a chain without
    /// identical particles across its decays, two on one with, and the nested `W`
    /// inside its top. The slots are the positions of the decay products in the
    /// subprocess's own final state, which is also the evaluator's leg order.
    #[test]
    fn forced_lines_of_stitched_diagrams() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::ufo::sm::{sm_model, SMRestrict};
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let sets = |text: &str| {
            let card = parse_proc_card(text, &ParsingOptions::default()).unwrap();
            generate_from_proc_card(&card, &model).unwrap()
        };
        let slots_of = |names: &[String], wanted: &[&str]| {
            names
                .iter()
                .enumerate()
                .filter(|(_, n)| wanted.contains(&n.as_str()))
                .fold(0u64, |m, (k, _)| m | (1 << k))
        };

        let emu = sets("generate e+ e- > z z, z > e+ e-, z > mu+ mu-");
        assert_eq!(emu.len(), 1);
        let set = &emu[0];
        // An outgoing leg carries its crossed antiparticle (`Leg::particle`), so
        // the leg order is read against the conjugates.
        for d in &set.diagrams {
            let names: Vec<&str> = d.legs[2..]
                .iter()
                .map(|l| {
                    let crossed = crate::diagrams::diagram::antiparticle(&model, l.particle);
                    model.particle(crossed).name.as_str()
                })
                .collect();
            assert_eq!(
                names,
                set.particles_out
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            );
        }
        let f = ForcedResonances::of(&set.diagrams, &evaluated);
        assert_eq!(f.patterns().len(), 1);
        let mut got: Vec<u64> = f.patterns()[0].iter().map(|l| l.slots).collect();
        got.sort();
        let mut want = vec![
            slots_of(&set.particles_out, &["e+", "e-"]),
            slots_of(&set.particles_out, &["mu+", "mu-"]),
        ];
        want.sort();
        assert_eq!(got, want);
        assert_eq!(f.decay_products(), 0b1111);

        let ee = sets("generate e+ e- > z z, z > e+ e-");
        let f = ForcedResonances::of(&ee[0].diagrams, &evaluated);
        assert_eq!(f.patterns().len(), 2);
        assert_eq!(f.decay_products(), 0b1111);

        let nested = sets("generate e+ e- > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~");
        let set = &nested[0];
        let f = ForcedResonances::of(&set.diagrams, &evaluated);
        assert_eq!(f.patterns().len(), 1);
        let lines = &f.patterns()[0];
        assert_eq!(lines.len(), 3);
        let w = slots_of(&set.particles_out, &["e+", "ve"]);
        let t = w | slots_of(&set.particles_out, &["b"]);
        assert!(lines
            .iter()
            .any(|l| l.slots == w && (l.mass - 80.419).abs() < 1.0));
        assert!(lines
            .iter()
            .any(|l| l.slots == t && (l.mass - 173.0).abs() < 1.0));
        assert_eq!(f.decay_products(), (1 << set.particles_out.len()) - 1);
    }

    /// The stitched diagrams of one proc-card line's single subprocess under
    /// the default SM, with its external legs.
    fn stitched_subprocess(text: &str) -> (ForcedResonances, Vec<ExternalLeg>) {
        stitched_subprocess_in(text, crate::ufo::sm::SMRestrict::Default)
    }

    /// [`stitched_subprocess`] under the SM restriction `restrict`.
    pub(super) fn stitched_subprocess_in(
        text: &str,
        restrict: crate::ufo::sm::SMRestrict,
    ) -> (ForcedResonances, Vec<ExternalLeg>) {
        use crate::diagrams::diagram::antiparticle;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::ufo::sm::sm_model;
        let model = sm_model(restrict);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let card = parse_proc_card(text, &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&card, &model).unwrap();
        assert_eq!(sets.len(), 1, "{text}");
        let diagrams = &sets[0].diagrams;
        let first = &diagrams[0];
        let legs = first
            .legs
            .iter()
            .enumerate()
            .map(|(i, l)| {
                if i < first.n_in {
                    let pdg = model.particle(l.particle).pdg_code as i32;
                    ExternalLeg::incoming(pdg, evaluated.mass(l.particle))
                } else {
                    let crossed = antiparticle(&model, l.particle);
                    let pdg = model.particle(crossed).pdg_code as i32;
                    ExternalLeg::outgoing(pdg, evaluated.mass(crossed))
                }
            })
            .collect();
        (ForcedResonances::of(diagrams, &evaluated), legs)
    }

    /// Where identical quarks sit in the decay in some pairing and in the core
    /// in another, `cut_decays = F` compiles one filter per pairing, each
    /// exempting that pairing's two decay quarks and cutting the other two, and
    /// the filter accepts a point where some pairing's does.
    #[test]
    fn identical_quarks_across_a_decay_compile_one_filter_per_pairing() {
        let (forced, legs) = stitched_subprocess("generate g g > z u u~, z > u u~");
        assert!(forced.exemption_varies());
        assert_eq!(forced.pairings().len(), 4);
        let rc = card("F = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n");
        let cuts = Cuts::compile_with(&rc, &legs, &forced).unwrap();
        assert!(cuts.is_pairing_weighted());
        assert_eq!(cuts.pairings.len(), 4);
        for p in forced.pairings() {
            let bit = cuts.pairing_bit(p.products()).unwrap();
            let filter = &cuts.pairings[bit.trailing_zeros() as usize].cuts;
            assert_eq!(p.products().count_ones(), 2);
            for k in 0..4 {
                let cut = filter.has_pt_floor(2 + k);
                assert_eq!(cut, p.products() & (1 << k) == 0, "leg {k}");
            }
        }
        // The union filter's bounds are the pairings' weakest, which each cut two
        // quarks at `ptj`.
        assert_eq!(cuts.spacelike_floor(), 400.0);

        // Quark legs `a`, `b` of one pairing at `pT = 0.5` near the two beams, at
        // the pair mass of the pole, the other two hard: only the filter
        // exempting `a` and `b` accepts it.
        let p = &forced.pairings()[0];
        let (b1, b2) = beams(300.0);
        let pi = std::f64::consts::PI;
        let dy = (MZ * MZ / (2.0 * 0.25) - 1.0).acosh();
        let mut out = [V::new(0.0, 0.0, 0.0, 0.0); 4];
        let mut hard = [lep(80.0, 0.3, 0.0), lep(80.0, -0.3, pi)].into_iter();
        let mut soft = [lep(0.5, 0.5 * dy, 0.5 * pi), lep(0.5, -0.5 * dy, 1.5 * pi)].into_iter();
        for (k, slot) in out.iter_mut().enumerate() {
            *slot = if p.products() & (1 << k) != 0 {
                soft.next().unwrap()
            } else {
                hard.next().unwrap()
            };
        }
        let point = [b1, b2, out[0], out[1], out[2], out[3]];
        let mask = cuts.pass_pairings(&point);
        assert_eq!(mask, cuts.pairing_bit(p.products()).unwrap());
        assert!(cuts.pass(&point));
    }

    /// A filter without a varying exemption is the one `cut_decays` compiled to
    /// before pairings were weighted: the legs that are decay products in every
    /// diagram exempt (none at `cut_decays = T`), no pairing filter, and
    /// [`Cuts::pass_pairings`] the indicator itself.
    #[test]
    fn a_filter_without_a_varying_exemption_is_unweighted() {
        let f = card("F = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n20 = ptl\n");
        let t = card("T = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n20 = ptl\n");
        for (text, rc) in [
            ("generate g g > z u u~, z > d d~", &f),
            ("generate g g > z u u~, z > u u~", &t),
            ("generate e+ e- > z z, z > e+ e-", &f),
            ("generate e+ e- > z z, z > e+ e-", &t),
        ] {
            let (forced, legs) = stitched_subprocess(text);
            let cuts = Cuts::compile_with(rc, &legs, &forced).unwrap();
            assert!(!cuts.is_pairing_weighted(), "{text}");
            let mask = if cut_decays(rc) {
                0
            } else {
                forced.decay_products()
            };
            let before = Cuts::compile_exempting(rc, &legs, &forced, mask, true).unwrap();
            assert_eq!(cuts, before, "{text}");
            let (b1, b2) = beams(300.0);
            let n = legs.len() - 2;
            let mut point = vec![b1, b2];
            point.extend(
                (0..n).map(|k| lep(15.0 + 10.0 * k as f64, 0.4 * k as f64, 1.3 * k as f64)),
            );
            assert_eq!(
                cuts.pass_pairings(&point),
                u64::from(cuts.pass(&point)),
                "{text}"
            );
        }
    }

    /// A fixed-beam process compiles one filter over every subprocess's
    /// diagrams. Two subprocesses with no identical particle across a decay, whose
    /// decays carry different legs (`e+ e- > d d~ z, z > u u~` with
    /// `e+ e- > z u u~, z > d d~`), each have one exemption, but together two:
    /// the shared filter is pairing-weighted, each subprocess's own pairing
    /// exempting its own decay products where the rule without weights cut every
    /// leg.
    #[test]
    fn subprocesses_whose_decays_carry_different_legs_weight_one_shared_filter() {
        use crate::diagrams::diagram::antiparticle;
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        use crate::ufo::sm::{sm_model, SMRestrict};
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let proc_card = parse_proc_card(
            "generate e+ e- > d d~ z, z > u u~\nadd process e+ e- > z u u~, z > d d~",
            &ParsingOptions::default(),
        )
        .unwrap();
        let sets: Vec<_> = generate_from_proc_card(&proc_card, &model)
            .unwrap()
            .into_iter()
            .filter(|s| !s.diagrams.is_empty())
            .collect();
        assert_eq!(sets.len(), 2);
        for set in &sets {
            assert!(!ForcedResonances::of(&set.diagrams, &evaluated).exemption_varies());
        }
        let diagrams: Vec<Diagram> = sets.iter().flat_map(|s| s.diagrams.clone()).collect();
        let first = &diagrams[0];
        let legs: Vec<ExternalLeg> = first
            .legs
            .iter()
            .enumerate()
            .map(|(i, l)| {
                if i < first.n_in {
                    let pdg = model.particle(l.particle).pdg_code as i32;
                    ExternalLeg::incoming(pdg, evaluated.mass(l.particle))
                } else {
                    let crossed = antiparticle(&model, l.particle);
                    let pdg = model.particle(crossed).pdg_code as i32;
                    ExternalLeg::outgoing(pdg, evaluated.mass(crossed))
                }
            })
            .collect();
        let forced = ForcedResonances::of(&diagrams, &evaluated);
        assert!(forced.exemption_varies());
        assert_eq!(forced.decay_products(), 0);
        let rc = card("F = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n");
        let cuts = Cuts::compile_with(&rc, &legs, &forced).unwrap();
        assert!(cuts.is_pairing_weighted());
        let exempt: Vec<u64> = cuts.pairings.iter().map(|p| p.exempt).collect();
        assert_eq!(exempt.len(), 2, "{exempt:?}");
        assert!(exempt.iter().all(|m| m.count_ones() == 2), "{exempt:?}");
        // A channel reads the transfer bound off its own pairing's filter: its
        // decay products are uncut there and its core partons carry `ptj`.
        // Without a matching filter it takes the weakest, and every leg here is
        // a decay product in some pairing.
        for &own in &exempt {
            for k in 0..4 {
                let leg = 1u64 << k;
                let expected = if own & leg != 0 { 0.0 } else { 400.0 };
                assert_eq!(cuts.single_leg_transfer_bound(leg, own), Some(expected));
                assert_eq!(cuts.single_leg_transfer_bound(leg, 0), Some(0.0));
            }
        }
        let t = card("T = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n");
        assert!(!Cuts::compile_with(&t, &legs, &forced)
            .unwrap()
            .is_pairing_weighted());
    }

    /// A multi-body decay whose massless products are identical to core
    /// partons: in the pairing that decays `u u~ u u~`, the decay's own
    /// `g* → u u~` splitting is collinear-singular among exempt legs, so
    /// `|M_p|²` is not integrable over that pairing's filter and the weighted
    /// cut is refused. The rule that cuts every leg that is not a decay product
    /// in every pairing accepted the card.
    #[test]
    fn a_pairing_whose_own_decay_is_collinear_singular_is_refused() {
        let (forced, legs) = stitched_subprocess("generate e+ e- > z u u~, z > u u~ u u~");
        assert!(forced.exemption_varies());
        assert_eq!(forced.decay_products(), 0);
        let rc = card("F = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n");
        Cuts::compile_exempting(&rc, &legs, &forced, forced.decay_products(), true)
            .expect("the every-pairing rule cuts every quark and compiles");
        let err = Cuts::compile_with(&rc, &legs, &forced).unwrap_err();
        let CutError::UncutCollinearSplitting { regulator, .. } = &err else {
            panic!("{err}");
        };
        assert!(regulator.starts_with("cut_decays = T"), "{err}");
        let t = card("T = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n");
        Cuts::compile_with(&t, &legs, &forced).unwrap();
    }

    /// On `g g > z u u~, z > u u~` every quark is a core parton in some kept
    /// pairing, so exempting MadEvent's configuration-1 decay legs is refused,
    /// as is any single quark; the exemption `cut_decays = F` compiles to (the
    /// legs that are decay products in every pairing, none here) passes, and so
    /// does the non-empty one of the distinct-flavour chain.
    #[test]
    fn an_exemption_of_a_massless_coloured_core_leg_is_refused() {
        let (forced, legs) = stitched_subprocess("generate g g > z u u~, z > u u~");
        assert_eq!(forced.patterns().len(), 4);
        assert_eq!(forced.decay_products(), 0);
        assert_eq!(forced.massless_coloured_core, 0b1111);
        for mask in [0b0011u64, 0b1100, 0b0001, 0b1000] {
            let err = refuse_ir_unsafe_exemption(mask, &forced, &legs).unwrap_err();
            let CutError::IrUnsafeExemption { leg, pdg } = err else {
                panic!("{err}");
            };
            assert_eq!(leg, mask.trailing_zeros() as usize);
            assert_eq!(pdg.abs(), 2);
        }
        refuse_ir_unsafe_exemption(forced.decay_products(), &forced, &legs).unwrap();
        let rc = card("F = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n");
        let cuts = Cuts::compile_with(&rc, &legs, &forced).unwrap();
        assert_eq!(cuts.spacelike_floor(), 400.0);

        let (forced, legs) = stitched_subprocess("generate g g > z u u~, z > d d~");
        assert_eq!(forced.patterns().len(), 1);
        let products = forced.decay_products();
        assert_eq!(products.count_ones(), 2);
        assert_eq!(forced.massless_coloured_core, 0b1111 & !products);
        Cuts::compile_with(&rc, &legs, &forced).unwrap();
        let core = forced.massless_coloured_core;
        assert!(refuse_ir_unsafe_exemption(products | core, &forced, &legs).is_err());
    }

    /// `u d > a u d` radiates the photon off a final-state quark, so at
    /// `draj = 0` with isolation off (`ptgmin = 0`) its `q → q γ` collinear
    /// limit is uncut and the card is refused; the MadGraph default `draj = 0.4`
    /// regulates it and compiles, and so does isolation in place of it.
    ///
    /// A photon that meets no final-state quark at a vertex is not refused as
    /// this at `draj = 0`: with a gluon as the only parton (`u u~ > a g`), or
    /// beside quarks that come from a decay the photon is not part of
    /// (`u u~ > z a, z > d d~`).
    #[test]
    fn an_uncut_photon_quark_splitting_is_refused() {
        let (forced, legs) = stitched_subprocess("generate u d > a u d");
        let photon_pairs: Vec<MasslessLimit> = forced
            .massless_limits
            .iter()
            .copied()
            .filter(|l| matches!(l, MasslessLimit::FinalCollinear { a: 0, .. }))
            .collect();
        assert_eq!(
            photon_pairs,
            [
                MasslessLimit::FinalCollinear {
                    a: 0,
                    b: 1,
                    coloured: true
                },
                MasslessLimit::FinalCollinear {
                    a: 0,
                    b: 2,
                    coloured: true
                }
            ],
            "the photon meets both quarks"
        );
        let err = Cuts::compile_with(&card("0 = draj\n"), &legs, &forced).unwrap_err();
        let CutError::UncutPhotonSplitting {
            photon,
            parton,
            pdg,
            ref regulator,
        } = err
        else {
            panic!("refused for the wrong reason: {err}");
        };
        assert_eq!(regulator, "draj > 0, or photon isolation (ptgmin > 0)");
        assert_eq!((photon, parton), (0, 1));
        assert_eq!(pdg, 2);
        eprintln!("u d > a u d at draj = 0: {err}");
        Cuts::compile_with(&card(""), &legs, &forced).expect("draj = 0.4 regulates it");
        Cuts::compile_with(&card("0.01 = draj\n"), &legs, &forced).expect("any draj > 0 does");
        for on in ["20 = ptgmin\n", "-1 = ptgmin\n0 = draj\n"] {
            Cuts::compile_with(&card(on), &legs, &forced).expect("isolation regulates it");
        }

        for text in ["generate u u~ > a g", "generate u u~ > z a, z > d d~"] {
            let (forced, legs) = stitched_subprocess(text);
            Cuts::compile_with(&card("0 = draj\n"), &legs, &forced)
                .unwrap_or_else(|e| panic!("{text}: {e}"));
        }
    }

    /// `u u~ > d d~ g` splits `g* → d d̄` and `q → q g` in the final state. At
    /// `drjj = 0` with the default `ptj = 20` the collinear limits are open,
    /// because a transverse-momentum cut does not keep two legs apart, and the
    /// card is refused naming the pair and its cuts; a `ΔR` or a mass minimum
    /// on the pair compiles, and so does `xqcut`, which reaches the filter as
    /// `mmjj = xqcut`. `g g > g g g` (`g → g g`) is refused the same way.
    #[test]
    fn an_uncut_final_state_parton_splitting_is_refused() {
        let (forced, legs) = stitched_subprocess("generate u u~ > d d~ g");
        let err = Cuts::compile_with(&card("0 = drjj\n"), &legs, &forced).unwrap_err();
        let CutError::UncutCollinearSplitting {
            a,
            b,
            pdg_a,
            pdg_b,
            ref regulator,
        } = err
        else {
            panic!("refused for the wrong reason: {err}");
        };
        assert_eq!((a, b, pdg_a, pdg_b), (0, 1, 1, -1), "{err}");
        assert_eq!(regulator, "drjj > 0, mmjj > 0 or xqcut > 0");
        eprintln!("u u~ > d d~ g at drjj = 0: {err}");
        for regulated in ["", "0.1 = drjj\n", "0 = drjj\n5 = mmjj\n", "30 = xqcut\n"] {
            Cuts::compile_with(&card(regulated), &legs, &forced)
                .unwrap_or_else(|e| panic!("{regulated:?}: {e}"));
        }

        let (forced, legs) = stitched_subprocess("generate g g > g g g");
        let err = Cuts::compile_with(&card("0 = drjj\n"), &legs, &forced).unwrap_err();
        assert!(
            matches!(
                err,
                CutError::UncutCollinearSplitting {
                    pdg_a: 21,
                    pdg_b: 21,
                    ..
                }
            ),
            "{err}"
        );
        Cuts::compile_with(&card(""), &legs, &forced).expect("drjj = 0.4 regulates g → g g");
    }

    /// A gluon off a quark line is soft-divergent at any angle: `u u~ > d d~ g`
    /// at `ptj = 0` keeps `drjj = 0.4` and `etaj = 5`, which regulate its
    /// collinear limits, and is refused for the soft one; an energy minimum
    /// regulates it. `u u~ > z g` (the gluon's only partner massive) is
    /// refused the same way.
    #[test]
    fn an_uncut_soft_gluon_is_refused() {
        for (text, leg) in [("generate u u~ > d d~ g", 2), ("generate u u~ > z g", 1)] {
            let (forced, legs) = stitched_subprocess(text);
            let err = Cuts::compile_with(&card("0 = ptj\n"), &legs, &forced).unwrap_err();
            let CutError::UncutSoftEmission {
                leg: got,
                pdg,
                ref regulator,
            } = err
            else {
                panic!("{text}: refused for the wrong reason: {err}");
            };
            assert_eq!((got, pdg), (leg, 21), "{text}");
            assert_eq!(regulator, "ptj > 0 or ej");
            eprintln!("{text} at ptj = 0: {err}");
            Cuts::compile_with(&card("0 = ptj\n1 = ej\n"), &legs, &forced)
                .unwrap_or_else(|e| panic!("{text}: {e}"));
        }
    }

    /// `g u > z u` emits the quark off the incoming gluon through a quark
    /// propagator: at `ptj = 0` and no rapidity cut (`etaj = -1`) its collinear
    /// limit with the beam is open and the card is refused. A rapidity maximum
    /// alone regulates it: at bounded rapidity the quark reaches the limit only
    /// by becoming soft, which a fermion does integrably.
    #[test]
    fn an_uncut_initial_state_splitting_is_refused() {
        let (forced, legs) = stitched_subprocess("generate g u > z u");
        let err = Cuts::compile_with(&card("0 = ptj\n-1 = etaj\n"), &legs, &forced).unwrap_err();
        let CutError::UncutInitialCollinear {
            beam,
            beam_pdg,
            leg,
            pdg,
            ref regulator,
        } = err
        else {
            panic!("refused for the wrong reason: {err}");
        };
        assert_eq!((beam, beam_pdg, leg, pdg), (0, 21, 1, 2), "{err}");
        assert_eq!(regulator, "ptj > 0 or a rapidity maximum etaj");
        eprintln!("g u > z u at ptj = 0, etaj = -1: {err}");
        Cuts::compile_with(&card("0 = ptj\n"), &legs, &forced).expect("etaj = 5 regulates it");
        Cuts::compile_with(&card("-1 = etaj\n"), &legs, &forced).expect("ptj = 20 regulates it");
    }

    /// MLM's per-event clustering veto regulates a coloured splitting of two
    /// jets: on `auto_ptj_mjj = F`, where the run card leaves `ptj = xqcut` and
    /// zeroes `drjj` and `mmjj` stays at the card's `0`, `u u~ > e+ e- d d~`
    /// (`g* → d d̄`), `u g > e+ e- u g` (`q → q g`) and `u u~ > g g g`
    /// (`g → g g`) compile at `xqcut = 20`, and the same cuts without `xqcut` are
    /// refused, naming it. Such a card's jet threshold cannot sit below `xqcut`:
    /// the run card refuses `ptj = 0` there.
    #[test]
    fn the_xqcut_veto_regulates_a_coloured_jet_splitting() {
        let matched = "20 = xqcut\nFalse = auto_ptj_mjj\n20 = ptj\n0 = mmjj\n0 = drjj\n";
        let rc = card(matched);
        assert!(kt_veto_applies(&rc));
        assert_eq!(
            (rc.float("ptj"), rc.float("mmjj"), rc.float("drjj")),
            (20.0, 0.0, 0.0)
        );
        assert!(RunCard::parse("20 = xqcut\nFalse = auto_ptj_mjj\n0 = ptj\n").is_err());
        let unmatched = card("20 = ptj\n0 = mmjj\n0 = drjj\n");
        assert!(!kt_veto_applies(&unmatched));
        for text in [
            "generate u u~ > e+ e- d d~",
            "generate u g > e+ e- u g",
            "generate u u~ > g g g",
        ] {
            let (forced, legs) = stitched_subprocess(text);
            Cuts::compile_with(&rc, &legs, &forced)
                .unwrap_or_else(|e| panic!("{text} at xqcut = 20: {e}"));
            let err = Cuts::compile_with(&unmatched, &legs, &forced).unwrap_err();
            let CutError::UncutCollinearSplitting { ref regulator, .. } = err else {
                panic!("{text}: refused for the wrong reason: {err}");
            };
            assert_eq!(regulator, "drjj > 0, mmjj > 0 or xqcut > 0", "{text}");
        }
    }

    /// The clustering veto does not reach a photon: `q → q γ` is not a jet
    /// vertex, so `u d > a u d` at `draj = 0` is refused on the matched card
    /// that regulates its jets, and so is a `γ* → q q̄` splitting, which is not
    /// one either (`u u~ > e+ e- d d~ QED=4` at `mmjj = drjj = 0`).
    #[test]
    fn the_xqcut_veto_leaves_photon_and_colourless_splittings_to_their_cuts() {
        let matched = "20 = xqcut\nFalse = auto_ptj_mjj\n20 = ptj\n0 = mmjj\n0 = drjj\n";
        let (forced, legs) = stitched_subprocess("generate u d > a u d");
        let err =
            Cuts::compile_with(&card(&format!("{matched}0 = draj\n")), &legs, &forced).unwrap_err();
        assert!(
            matches!(
                err,
                CutError::UncutPhotonSplitting {
                    photon: 0,
                    parton: 1,
                    pdg: 2,
                    ..
                }
            ),
            "{err}"
        );
        Cuts::compile_with(&card(matched), &legs, &forced).expect("draj = 0.4 regulates it");

        let (forced, legs) = stitched_subprocess("generate u u~ > e+ e- d d~ QED=4");
        assert!(forced
            .massless_limits
            .contains(&MasslessLimit::FinalCollinear {
                a: 2,
                b: 3,
                coloured: false
            }));
        let err = Cuts::compile_with(&card(matched), &legs, &forced).unwrap_err();
        let CutError::UncutCollinearSplitting {
            a,
            b,
            ref regulator,
            ..
        } = err
        else {
            panic!("refused for the wrong reason: {err}");
        };
        assert_eq!((a, b), (2, 3), "{err}");
        assert_eq!(regulator, "drjj > 0 or mmjj > 0");
    }

    /// The initial-state limit through an exchanged massless vector boson, the
    /// equivalent-photon limit, is refused like any other: `u d > e+ e- u d
    /// QCD=0` on the cuts of the electroweak `p p > e+ e- j j` card (`ptj = ptl =
    /// 0`, no rapidity or ΔR cut, `mmjj = 4`, `mmll = 50`) emits each outgoing
    /// quark off its beam through a t-channel photon, whose `1/t` pole no cut of
    /// that card keeps away. A rapidity maximum regulates it; with `mmll = 0` the
    /// card is refused first for its `γ* → e+ e-` splitting.
    #[test]
    fn the_equivalent_photon_limit_is_refused() {
        let ewk = |mmll: f64, etaj: f64| {
            format!(
                "0 = ptj\n0 = ptl\n{etaj} = etaj\n-1 = etal\n0 = drjj\n0 = drll\n0 = drjl\n\
                 4 = mmjj\n{mmll} = mmll\n5 = maxjetflavor\n"
            )
        };
        let (forced, legs) = stitched_subprocess("generate u d > e+ e- u d QCD=0");
        let err = Cuts::compile_with(&card(&ewk(50.0, -1.0)), &legs, &forced).unwrap_err();
        let CutError::UncutInitialCollinear {
            beam,
            beam_pdg,
            leg,
            pdg,
            ref regulator,
        } = err
        else {
            panic!("refused for the wrong reason: {err}");
        };
        assert_eq!((beam, beam_pdg, leg, pdg), (0, 2, 2, 2), "{err}");
        assert_eq!(regulator, "ptj > 0 or a rapidity maximum etaj");
        eprintln!("u d > e+ e- u d QCD=0 on the electroweak card: {err}");
        Cuts::compile_with(&card(&ewk(50.0, 5.0)), &legs, &forced)
            .expect("etaj = 5 regulates the beam-collinear limits");
        let err = Cuts::compile_with(&card(&ewk(0.0, 5.0)), &legs, &forced)
            .expect_err("γ* → e+ e- at mmll = drll = 0 is refused");
        assert!(
            matches!(
                err,
                CutError::UncutCollinearSplitting {
                    pdg_a: -11,
                    pdg_b: 11,
                    ..
                }
            ),
            "{err}"
        );
    }

    /// A `cut_decays = F` exemption of a massless colourless leg that is a core
    /// leg of a splitting is refused through the leg's own limits, not through
    /// [`refuse_ir_unsafe_exemption`], which reads coloured legs only. On
    /// `e+ e- > mu+ mu- a` with a synthetic forced line over the photon, the
    /// exempt photon loses `dral` and `pta`, which leaves the `μ → μ γ`
    /// collinear limit uncut; with one over the muon pair, the muons lose `drll`
    /// and `dral`, which leaves the `γ* → μ⁺ μ⁻` limit uncut first. Each refusal
    /// names `cut_decays`, and the same lines compile at `cut_decays = T`.
    #[test]
    fn an_exemption_of_a_massless_colourless_core_leg_is_refused() {
        let (mut forced, legs) = stitched_subprocess("generate e+ e- > mu+ mu- a");
        assert_eq!(forced.massless_coloured_core, 0);
        for (slots, pair) in [(0b100u64, (0, 2, -13, 22)), (0b011, (0, 1, -13, 13))] {
            forced.patterns = vec![vec![z_line(slots)]];
            assert_eq!(forced.decay_products(), slots);
            refuse_ir_unsafe_exemption(slots, &forced, &legs)
                .expect("the coloured-leg guard does not see a photon or a lepton");
            let err = Cuts::compile_with(&card("F = cut_decays\n"), &legs, &forced).unwrap_err();
            let CutError::UncutCollinearSplitting {
                a,
                b,
                pdg_a,
                pdg_b,
                ref regulator,
            } = err
            else {
                panic!("exempting {slots:#b}: refused for the wrong reason: {err}");
            };
            assert_eq!((a, b, pdg_a, pdg_b), pair, "{err}");
            assert!(regulator.starts_with("cut_decays = T"), "{err}");
            eprintln!("e+ e- > mu+ mu- a exempting {slots:#b}: {err}");
            Cuts::compile_with(&card("T = cut_decays\n"), &legs, &forced)
                .unwrap_or_else(|e| panic!("exempting nothing at cut_decays = T: {e}"));
        }
    }

    /// `e+ e- > mu+ mu- a` has massless muons in the default SM: at `dral = 0`
    /// its `μ → μ γ` collinear limit is open and the card is refused, and at
    /// `pta = 0` the photon's soft limit is; the defaults (`dral = 0.4`,
    /// `pta = 10`) regulate both.
    #[test]
    fn an_uncut_lepton_photon_splitting_is_refused() {
        let (forced, legs) = stitched_subprocess("generate e+ e- > mu+ mu- a");
        let err = Cuts::compile_with(&card("0 = dral\n"), &legs, &forced).unwrap_err();
        let CutError::UncutCollinearSplitting {
            a,
            b,
            pdg_a,
            pdg_b,
            ref regulator,
        } = err
        else {
            panic!("refused for the wrong reason: {err}");
        };
        assert_eq!((a, b, pdg_a, pdg_b), (0, 2, -13, 22), "{err}");
        assert_eq!(
            regulator,
            "dral > 0, or photon isolation (ptgmin > 0) with isoEM = T"
        );
        eprintln!("e+ e- > mu+ mu- a at dral = 0: {err}");
        let err = Cuts::compile_with(&card("0 = pta\n"), &legs, &forced).unwrap_err();
        assert!(
            matches!(
                err,
                CutError::UncutSoftEmission {
                    leg: 2,
                    pdg: 22,
                    ..
                }
            ),
            "{err}"
        );
        Cuts::compile_with(&card(""), &legs, &forced).expect("the defaults regulate both");
    }

    /// Under `sm-no_b_mass` with `maxjetflavor = 4` the massless b is in the b
    /// class, whose separations default to zero: `g g > b b~ g` is refused for
    /// its `g* → b b̄` splitting, naming the b-class cuts. At
    /// `maxjetflavor = 5` the b is a jet and the jet defaults regulate it; with
    /// a massive b (the default SM) there is no collinear limit to cut.
    #[test]
    fn an_uncut_splitting_above_maxjetflavor_is_refused() {
        use crate::ufo::sm::SMRestrict;
        let (forced, legs) = stitched_subprocess_in("generate g g > b b~ g", SMRestrict::NoBMass);
        let err = Cuts::compile_with(&card(""), &legs, &forced).unwrap_err();
        let CutError::UncutCollinearSplitting {
            pdg_a,
            pdg_b,
            ref regulator,
            ..
        } = err
        else {
            panic!("refused for the wrong reason: {err}");
        };
        assert_eq!((pdg_a, pdg_b), (5, -5), "{err}");
        assert_eq!(regulator, "drbb > 0 or mmbb > 0");
        eprintln!("g g > b b~ g, massless b, maxjetflavor = 4: {err}");
        Cuts::compile_with(&card("5 = maxjetflavor\n"), &legs, &forced)
            .expect("the b is a jet at maxjetflavor = 5");
        let (forced, legs) = stitched_subprocess("generate g g > b b~ g");
        Cuts::compile_with(&card(""), &legs, &forced).expect("a massive b has no collinear limit");
    }

    // ── HT ──────────────────────────────────────────────────────────────

    // The HT tests place massless legs with `lep` at azimuth 0, π/2 or π, where
    // the computed `p_T` is `pt` to the bit, so a sum can sit exactly on a
    // threshold.
    use std::f64::consts::{FRAC_PI_2, PI};

    fn legs(incoming: [i32; 2], outgoing: &[i32]) -> Vec<ExternalLeg> {
        incoming
            .iter()
            .map(|&p| ExternalLeg::incoming(p, 0.0))
            .chain(outgoing.iter().map(|&p| ExternalLeg::outgoing(p, 0.0)))
            .collect()
    }

    fn with_beams(finals: &[V]) -> Vec<V> {
        let (b1, b2) = beams(3000.0);
        [b1, b2].into_iter().chain(finals.iter().copied()).collect()
    }

    /// The upper multi-jet HT bound is the set `htjmax` of a final state with at
    /// least two jet-class legs: none at the default (`-1`), at `0`, with a
    /// single jet, or where the b quarks are not jets (`maxjetflavor = 4`).
    #[test]
    fn the_upper_multijet_ht_bound_needs_a_set_maximum_and_two_jets() {
        let jj = legs([21, 21], &[21, 21]);
        let bound = |text: &str, legs: &[ExternalLeg]| {
            Cuts::compile(&card(text), legs)
                .unwrap()
                .upper_multijet_ht_bound()
        };
        assert_eq!(bound("70 = htjmax\n", &jj), Some(70.0));
        assert_eq!(bound("", &jj), None);
        assert_eq!(bound("0 = htjmax\n", &jj), None);
        assert_eq!(bound("70 = htjmin\n", &jj), None);
        assert_eq!(bound("70 = htjmax\n", &legs([21, 21], &[21, 22])), None);
        let gbb = legs([21, 21], &[21, 5, -5]);
        assert_eq!(bound("4 = maxjetflavor\n70 = htjmax\n", &gbb), None);
        assert_eq!(bound("5 = maxjetflavor\n70 = htjmax\n", &gbb), Some(70.0));
    }

    /// `htj` is a scalar sum: two jets of `p_T = 150` at right angles sum to 300,
    /// where their vector sum would be 212. The minimum passes at equality and
    /// the maximum at equality (`cuts.f:892`'s `<` and `>`).
    #[test]
    fn htj_is_the_scalar_jet_sum_with_inclusive_edges() {
        let jj = legs([21, 21], &[21, 21]);
        let point = |a: f64, b: f64| with_beams(&[lep(a, -1.0, 0.0), lep(b, 1.0, FRAC_PI_2)]);
        let min = Cuts::compile(&card("300 = htjmin\n"), &jj).unwrap();
        assert!(min.pass(&point(150.0, 150.0)));
        assert!(!min.pass(&point(150.0, 149.99)));
        assert!(min.pass(&point(150.0, 150.01)));
        let max = Cuts::compile(&card("300 = htjmax\n"), &jj).unwrap();
        assert!(max.pass(&point(150.0, 150.0)));
        assert!(max.pass(&point(150.0, 149.99)));
        assert!(!max.pass(&point(150.0, 150.01)));
    }

    /// The same edges for the inclusive sum, here over jets alone.
    #[test]
    fn iht_has_the_same_edges() {
        let jj = legs([21, 21], &[21, 21]);
        let point = |a: f64, b: f64| with_beams(&[lep(a, -1.0, 0.0), lep(b, 1.0, FRAC_PI_2)]);
        let min = Cuts::compile(&card("300 = ihtmin\n"), &jj).unwrap();
        assert!(min.pass(&point(150.0, 150.0)));
        assert!(!min.pass(&point(150.0, 149.99)));
        let max = Cuts::compile(&card("300 = ihtmax\n"), &jj).unwrap();
        assert!(max.pass(&point(150.0, 150.0)));
        assert!(!max.pass(&point(150.0, 150.01)));
    }

    /// `g g > g b b~`, each leg at `p_T = 100`. At `maxjetflavor = 4` the b quarks
    /// are b-class: `htj = 100` and `iht = 300`, so they count for the inclusive
    /// sum and not for the jet sum. At `maxjetflavor = 5` they are jets and both
    /// sums are 300.
    #[test]
    fn b_quarks_count_for_iht_and_for_htj_only_as_jets() {
        let gbb = legs([21, 21], &[21, 5, -5]);
        let point = |pt_g: f64, pt_b: f64| {
            with_beams(&[
                lep(pt_g, 0.0, 0.0),
                lep(pt_b, -1.5, 0.0),
                lep(pt_b, 1.5, 0.0),
            ])
        };
        let at = |mjf: i32, cut: &str| {
            Cuts::compile(&card(&format!("{mjf} = maxjetflavor\n{cut}\n")), &gbb).unwrap()
        };

        assert!(at(4, "100 = htjmin").pass(&point(100.0, 100.0)));
        assert!(!at(4, "100.01 = htjmin").pass(&point(100.0, 100.0)));
        assert!(!at(4, "300 = htjmin").pass(&point(100.0, 100.0)));
        assert!(at(4, "300 = ihtmin").pass(&point(100.0, 100.0)));
        assert!(!at(4, "300 = ihtmin").pass(&point(100.0, 99.99)));
        assert!(at(4, "100 = htjmax").pass(&point(100.0, 400.0)));
        assert!(!at(4, "300 = ihtmax").pass(&point(100.0, 100.01)));

        assert!(at(5, "300 = htjmin").pass(&point(100.0, 100.0)));
        assert!(!at(5, "300 = htjmin").pass(&point(100.0, 99.99)));
        assert!(!at(5, "100 = htjmax").pass(&point(100.0, 100.0)));
        assert!(at(5, "300 = ihtmin").pass(&point(100.0, 100.0)));
    }

    /// `maxjetflavor = 3` files the charm quark under the b class too, so it
    /// leaves the jet sum and stays in the inclusive one.
    #[test]
    fn charm_leaves_htj_below_maxjetflavor_four() {
        let gcc = legs([21, 21], &[4, -4]);
        let point = with_beams(&[lep(150.0, -1.0, 0.0), lep(150.0, 1.0, 0.0)]);
        let at = |mjf: i32, cut: &str| {
            Cuts::compile(&card(&format!("{mjf} = maxjetflavor\n{cut}\n")), &gcc).unwrap()
        };
        assert!(at(4, "300 = htjmin").pass(&point));
        assert!(!at(3, "300 = htjmin").pass(&point));
        assert!(at(3, "300 = ihtmin").pass(&point));
    }

    /// Leptons and photons are in neither sum: the inclusive HT is over jets and
    /// b's, not over every visible leg.
    #[test]
    fn leptons_and_photons_are_in_neither_sum() {
        let lla = legs([2, -2], &[11, -11, 22, 21]);
        let point = with_beams(&[
            lep(200.0, -1.0, 0.0),
            lep(200.0, 1.0, FRAC_PI_2),
            lep(200.0, 2.0, 0.0),
            lep(50.0, 0.0, 0.0),
        ]);
        assert!(Cuts::compile(&card("50 = ihtmin\n"), &lla)
            .unwrap()
            .pass(&point));
        assert!(!Cuts::compile(&card("50.01 = ihtmin\n"), &lla)
            .unwrap()
            .pass(&point));
        assert!(!Cuts::compile(&card("50.01 = htjmin\n"), &lla)
            .unwrap()
            .pass(&point));
    }

    /// Without a jet the jet sum is zero: a positive `htjmin` rejects every point
    /// (`cuts.f:817`), a maximum rejects none, and the inclusive minimum still
    /// applies (`cuts.f:908` sits outside the `njets > 0` branch).
    #[test]
    fn a_process_without_jets_fails_every_positive_minimum() {
        let point = dy_momenta(lep(40.0, 0.5, 0.0), lep(40.0, -0.5, 3.0));
        let dy = |cut: &str| Cuts::compile(&card(&format!("{cut}\n")), &dy_legs()).unwrap();
        assert!(dy("").pass(&point));
        assert!(!dy("1e-9 = htjmin").pass(&point));
        assert!(!dy("1e-9 = ihtmin").pass(&point));
        assert!(dy("0 = htjmax").pass(&point));
        assert!(dy("0 = ihtmax").pass(&point));
        assert!(dy("-5 = htjmin").pass(&point));
    }

    /// The sums read the leg's class and not its `do_cuts` flag (`cuts.f:524-534`):
    /// the two jets of a forced `W` under `cut_decays = F` take no `ptj` cut, yet
    /// count for HT.
    #[test]
    fn decay_products_count_for_ht() {
        let udx = legs([2, -1], &[2, -1]);
        let forced = ForcedResonances {
            patterns: vec![vec![ForcedLine {
                slots: 0b11,
                mass: 80.4,
                width: 2.0,
            }]],
            massless_coloured_core: 0,
            massless_limits: Vec::new(),
            pairings: Vec::new(),
        };
        // Back to back at y = 0, so m(jj) = 80.4 sits on the pole.
        let half = 40.2;
        let point = with_beams(&[lep(half, 0.0, 0.0), lep(half, 0.0, PI)]);
        let compile = |cut: &str| {
            Cuts::compile_with(
                &card(&format!("F = cut_decays\n50 = ptj\n{cut}\n")),
                &udx,
                &forced,
            )
            .unwrap()
        };
        assert!(compile("").pass(&point), "ptj is off on the decay products");
        assert!(compile("80 = htjmin").pass(&point));
        assert!(!compile("81 = htjmin").pass(&point));
        assert!(!compile("81 = ihtmin").pass(&point));
    }

    /// A jet-class leg above 20 GeV gets no single-leg cut and still counts:
    /// a top quark at `maxjetflavor = 6`.
    #[test]
    fn a_heavy_jet_class_leg_counts_for_ht() {
        let tt = vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(6, 173.0),
            ExternalLeg::outgoing(-6, 173.0),
        ];
        let top = |px: f64| {
            let e = (px * px + 173.0f64 * 173.0).sqrt();
            V::new(e, px, 0.0, 0.0)
        };
        let point = with_beams(&[top(150.0), top(-150.0)]);
        let at = |cut: &str| {
            Cuts::compile(&card(&format!("6 = maxjetflavor\n200 = ptj\n{cut}\n")), &tt).unwrap()
        };
        assert!(at("").pass(&point), "ptj is off on a leg above 20 GeV");
        assert!(at("300 = htjmin").pass(&point));
        assert!(!at("300.01 = htjmin").pass(&point));
    }

    /// The defaults, and any minimum at or below zero with any negative maximum,
    /// compile no HT cut: the filter is the one a card without the four names
    /// compiles to.
    #[test]
    fn ht_defaults_compile_no_cut() {
        let jj = legs([21, 21], &[21, 21]);
        let bare = Cuts::compile(&card(""), &jj).unwrap();
        assert!(bare.ht.is_none());
        for off in [
            "0 = htjmin\n-1 = htjmax\n0 = ihtmin\n-1 = ihtmax\n",
            "-10 = htjmin\n-0.5 = htjmax\n-3 = ihtmin\n-2 = ihtmax\n",
        ] {
            assert_eq!(Cuts::compile(&card(off), &jj).unwrap(), bare, "{off}");
        }
        for on in ["1 = htjmin", "0 = htjmax", "1 = ihtmin", "0 = ihtmax"] {
            assert!(Cuts::compile(&card(&format!("{on}\n")), &jj)
                .unwrap()
                .ht
                .is_some());
        }
    }

    /// The four HT names are compiled, not refused; the partial sums `ht2min`..
    /// `ht4max` still are.
    #[test]
    fn ht_minima_and_maxima_are_not_refused() {
        for on in [
            "300 = htjmin",
            "900 = htjmax",
            "300 = ihtmin",
            "900 = ihtmax",
        ] {
            assert!(
                detect_unimplemented(&lhc(&format!("{on}\n"))).is_ok(),
                "{on}"
            );
        }
        for name in ["ht2min", "ht3min", "ht4min", "ht2max", "ht3max", "ht4max"] {
            assert!(
                detect_unimplemented(&lhc(&format!("100 = {name}\n"))).is_err(),
                "{name}"
            );
        }
    }

    /// `√ŝ ≥ Σ p_T`, so the larger HT minimum bounds ŝ, and the bound is reached:
    /// two jets back to back at `y = 0` with `htj = htjmin` have `ŝ = htjmin²`. A
    /// minimum with no leg to sum over contributes nothing.
    #[test]
    fn ht_minima_bound_shat() {
        let jj = legs([21, 21], &[21, 21]);
        let cuts = Cuts::compile(&card("300 = htjmin\n400 = ihtmin\n"), &jj).unwrap();
        assert_eq!(cuts.shat_min(), 400.0 * 400.0);
        let tight = Cuts::compile(&card("300 = htjmin\n"), &jj).unwrap();
        assert_eq!(tight.shat_min(), 300.0 * 300.0);
        let finals = [lep(150.0, 0.0, 0.0), lep(150.0, 0.0, PI)];
        assert!(tight.pass(&with_beams(&finals)));
        assert_eq!((finals[0] + finals[1]).m2(), 300.0 * 300.0);

        let bb = legs([21, 21], &[5, -5]);
        let only_b = Cuts::compile(&card("300 = htjmin\n400 = ihtmin\n"), &bb).unwrap();
        assert_eq!(only_b.shat_min(), 400.0 * 400.0);
        let none = Cuts::compile(&card("300 = htjmin\n400 = ihtmin\n"), &dy_legs()).unwrap();
        let bare = Cuts::compile(&card(""), &dy_legs()).unwrap();
        assert_eq!(none.shat_min(), bare.shat_min());
    }

    // ── xpt* at or below zero ─────────────────────────────────────────────

    /// Final states that give each `xpt*` class a leg: jets, b quarks, a
    /// photon and leptons.
    fn xpt_leg_sets() -> Vec<Vec<ExternalLeg>> {
        vec![
            legs([21, 21], &[21, 21]),
            legs([21, 21], &[5, -5]),
            legs([2, -2], &[22, 21]),
            dy_legs(),
        ]
    }

    /// Whether a lepton comes before the last final-state leg, the legs the
    /// lepton term of the ŝ floor reads.
    fn has_counted_lepton(set: &[ExternalLeg]) -> bool {
        let finals: Vec<&ExternalLeg> = set.iter().filter(|l| l.is_final).collect();
        finals[..finals.len() - 1]
            .iter()
            .any(|l| matches!(l.pdg.abs(), 11 | 13 | 15))
    }

    /// `value = name` passes detection and compiles to the default cuts on every
    /// leg set of [`xpt_leg_sets`]. The one exception is `misset = -100`: its
    /// square, 10⁴ GeV², exceeds the default lepton term, so a set with a
    /// counted lepton is refused by name and any other set compiles as default.
    fn assert_compiles_to_default(name: &str, value: &str) {
        let rc = lhc(&format!("{value} = {name}\n"));
        assert!(detect_unimplemented(&rc).is_ok(), "{name} = {value}");
        for set in xpt_leg_sets() {
            let compiled = Cuts::compile(&rc, &set);
            if name == "misset" && value == "-100" && has_counted_lepton(&set) {
                assert!(
                    matches!(
                        compiled,
                        Err(CutError::ValueRefused {
                            field: "misset",
                            ..
                        })
                    ),
                    "{name} = {value}: {compiled:?}"
                );
                continue;
            }
            let default = Cuts::compile(&lhc(""), &set).unwrap();
            assert_eq!(compiled.unwrap(), default, "{name} = {value}");
        }
    }

    /// `cuts.f` reads each `xpt*` behind `> 0` and `setcuts.f` through
    /// `max(·, 0)`, so a value at or below zero is the default: it passes
    /// detection and compiles to the default's filter on every class.
    #[test]
    fn a_nonpositive_xpt_compiles_to_the_default_cuts() {
        for name in NONPOSITIVE_IS_OFF {
            for value in ["-1", "0", "-0.5", "-100"] {
                assert_compiles_to_default(name, value);
            }
        }
    }

    #[test]
    fn a_positive_xpt_is_refused() {
        for name in NONPOSITIVE_IS_OFF {
            for value in ["1e-9", "10", "1e5"] {
                match Cuts::compile(&lhc(&format!("{value} = {name}\n")), &dy_legs()) {
                    Err(CutError::UnimplementedCutActive { name: n, .. }) => assert_eq!(n, *name),
                    other => panic!("{name} = {value}: {other:?}"),
                }
            }
        }
    }

    // ── pT-ranked jet and lepton cuts ──────────────────────────────────────

    /// Every jet, b and lepton threshold of the LO card, switched off, at 13 TeV.
    fn rank_base(extra: &str) -> RunCard {
        lhc(&format!(
            "{LEPTON_CUTS_OFF}0 = ptj\n-1 = etaj\n0 = drjj\n0 = drjl\n0 = ptb\n-1 = etab\n\
             0 = drbb\n0 = drbj\n0 = drbl\n{extra}"
        ))
    }

    /// The point `[b1, b2, finals…]` with each final a massless leg at the
    /// given transverse momentum, spread in azimuth and rapidity.
    fn ranked_point(pts: &[f64]) -> Vec<V> {
        let (b1, b2) = beams(3000.0);
        let finals = pts
            .iter()
            .enumerate()
            .map(|(k, &pt)| lep(pt, 0.3 * k as f64 - 0.5, 1.1 * k as f64));
        [b1, b2].into_iter().chain(finals).collect()
    }

    fn three_jets() -> Vec<ExternalLeg> {
        legs([21, 21], &[21, 2, 21])
    }

    #[test]
    fn the_rank_base_card_admits_every_point() {
        for set in [three_jets(), dy_legs(), legs([21, 21], &[5, -5])] {
            let cuts = Cuts::compile(&rank_base(""), &set).unwrap();
            assert!(cuts.admits_every_point());
        }
    }

    /// The `n`-th bound reads the `n`-th hardest jet, whatever leg carries it.
    #[test]
    fn jet_rank_cuts_read_the_pt_ordering_not_the_leg_order() {
        let rc = rank_base("100 = ptj1min\n50 = ptj2min\n80 = ptj2max\n");
        let cuts = Cuts::compile(&rc, &three_jets()).unwrap();
        for pts in [
            [60.0, 150.0, 30.0],
            [150.0, 60.0, 30.0],
            [30.0, 60.0, 150.0],
            [100.0, 80.0, 0.5],
        ] {
            assert!(cuts.pass(&ranked_point(&pts)), "{pts:?}");
        }
        for pts in [
            // The hardest below ptj1min.
            [60.0, 99.9, 30.0],
            // The second above ptj2max.
            [150.0, 30.0, 80.1],
            // The second below ptj2min.
            [150.0, 49.9, 30.0],
        ] {
            assert!(!cuts.pass(&ranked_point(&pts)), "{pts:?}");
        }
    }

    /// A positive minimum on a rank the process has no member for fails every
    /// point; a maximum on one requires nothing.
    #[test]
    fn fewer_members_than_the_rank() {
        let set = legs([21, 21], &[21, 21]);
        let point = ranked_point(&[300.0, 200.0]);
        let min3 = Cuts::compile(&rank_base("10 = ptj3min\n"), &set).unwrap();
        assert!(!min3.pass(&point));
        assert!(!min3.pass(&ranked_point(&[1e3, 1e3])));
        assert!(min3.rejects_zero_transverse_momentum());
        let max3 = Cuts::compile(&rank_base("10 = ptj3max\n"), &set).unwrap();
        assert!(max3.pass(&point));
        // `e+ e- > mu+ mu-` has no jet: ptj1min rejects all of it.
        let no_jet = Cuts::compile(&rank_base("30 = ptj1min\n"), &dy_legs()).unwrap();
        assert!(!no_jet.pass(&ranked_point(&[100.0, 100.0])));
    }

    /// The fifth and later jets are ranked but carry no bound.
    #[test]
    fn only_four_ranks_carry_bounds() {
        let set = legs([21, 21], &[21, 21, 21, 21, 21]);
        let cuts = Cuts::compile(&rank_base("20 = ptj4min\n"), &set).unwrap();
        assert!(cuts.pass(&ranked_point(&[90.0, 1.0, 50.0, 40.0, 30.0])));
        assert!(!cuts.pass(&ranked_point(&[90.0, 1.0, 50.0, 19.0, 30.0])));
    }

    /// The jet family is the jet class: a b above `maxjetflavor` is not ranked,
    /// and nor is a lepton or a photon.
    #[test]
    fn the_jet_family_follows_maxjetflavor() {
        let set = legs([21, 21], &[5, -5]);
        let point = ranked_point(&[300.0, 200.0]);
        let four = Cuts::compile(&rank_base("4 = maxjetflavor\n50 = ptj1min\n"), &set).unwrap();
        assert!(
            !four.pass(&point),
            "no jet-class leg: the existence test fails"
        );
        let five = Cuts::compile(&rank_base("5 = maxjetflavor\n50 = ptj1min\n"), &set).unwrap();
        assert!(five.pass(&point));
        assert!(!five.pass(&ranked_point(&[40.0, 30.0])));
        let mixed = legs([21, 21], &[22, 11, 21]);
        let cuts = Cuts::compile(&rank_base("50 = ptj1min\n0 = pta\n-1 = etaa\n"), &mixed).unwrap();
        assert!(cuts.pass(&ranked_point(&[10.0, 10.0, 60.0])));
        assert!(!cuts.pass(&ranked_point(&[100.0, 100.0, 40.0])));
    }

    /// The lepton family is the charged leptons, ranked with the same rule and
    /// no `cutuse`.
    #[test]
    fn lepton_rank_cuts() {
        let set = legs([2, -2], &[11, -11, 12, 21]);
        let rc = rank_base("40 = ptl1min\n10 = ptl2min\n35 = ptl2max\n");
        let cuts = Cuts::compile(&rc, &set).unwrap();
        assert!(cuts.pass(&ranked_point(&[20.0, 50.0, 500.0, 500.0])));
        assert!(cuts.pass(&ranked_point(&[40.0, 35.0, 0.1, 0.1])));
        // Hardest below 40, whatever the neutrino and the jet carry.
        assert!(!cuts.pass(&ranked_point(&[39.0, 30.0, 500.0, 500.0])));
        // Second above 35.
        assert!(!cuts.pass(&ranked_point(&[50.0, 36.0, 1.0, 1.0])));
        // Second below 10.
        assert!(!cuts.pass(&ranked_point(&[50.0, 9.0, 1.0, 1.0])));
        // One charged lepton fails a second-rank minimum outright.
        let one = legs([2, -1], &[11, -12]);
        let cuts = Cuts::compile(&rank_base("10 = ptl2min\n"), &one).unwrap();
        assert!(!cuts.pass(&ranked_point(&[100.0, 100.0])));
        // `cutuse` reads the jets only.
        let rc = rank_base("40 = ptl1min\n1 = cutuse\n");
        assert!(detect_unimplemented(&rc).is_ok());
        assert_eq!(
            Cuts::compile(&rc, &set).unwrap(),
            Cuts::compile(&rank_base("40 = ptl1min\n"), &set).unwrap()
        );
    }

    /// `do_cuts` is not read: a decay product `cut_decays = F` exempts from its
    /// single-leg cuts is still ranked.
    #[test]
    fn rank_cuts_apply_to_exempt_decay_products() {
        let set = legs([2, -2], &[11, -11]);
        let rc = rank_base("20 = ptl\n30 = ptl1min\n");
        let exempt =
            Cuts::compile_exempting(&rc, &set, &ForcedResonances::none(), 0b11, false).unwrap();
        // Both below ptl, which the exemption lifts; the hardest above ptl1min.
        assert!(exempt.pass(&ranked_point(&[5.0, 31.0])));
        assert!(!exempt.pass(&ranked_point(&[5.0, 29.0])));
        let cut = Cuts::compile(&rc, &set).unwrap();
        assert!(!cut.pass(&ranked_point(&[5.0, 31.0])));
    }

    /// A rank minimum on a class whose members the exemption splits, with a
    /// single-leg minimum on the cut ones, is refused: the scale of
    /// MadEvent's τ map can exceed the cuts there. Without the single-leg minimum
    /// it is a bound and the card compiles.
    #[test]
    fn a_rank_minimum_over_a_split_exemption_is_refused() {
        let set = legs([21, 21], &[21, 21]);
        let forced = ForcedResonances::none();
        let rc = rank_base("20 = ptj\n50 = ptj1min\n");
        match Cuts::compile_exempting(&rc, &set, &forced, 0b01, false) {
            Err(CutError::ValueRefused { field, .. }) => assert_eq!(field, "ptj1min"),
            other => panic!("{other:?}"),
        }
        for mask in [0b00, 0b11] {
            assert!(Cuts::compile_exempting(&rc, &set, &forced, mask, false).is_ok());
        }
        let no_ptj = rank_base("50 = ptj1min\n");
        assert!(Cuts::compile_exempting(&no_ptj, &set, &forced, 0b01, false).is_ok());
        let lepton = rank_base("20 = ptl\n50 = ptl2min\n");
        match Cuts::compile_exempting(&lepton, &legs([2, -2], &[11, -11]), &forced, 0b10, false) {
            Err(CutError::ValueRefused { field, .. }) => assert_eq!(field, "ptl2min"),
            other => panic!("{other:?}"),
        }
    }

    /// `cutuse = 1` is inert with every jet bound off, and refused by name with
    /// one on.
    #[test]
    fn cutuse_is_refused_only_with_a_jet_rank_bound_on() {
        let set = three_jets();
        let default = Cuts::compile(&rank_base(""), &set).unwrap();
        for extra in ["", "-1 = ptj1min\n", "6500 = ptj1max\n", "1e5 = ptj4max\n"] {
            let rc = rank_base(&format!("1 = cutuse\n{extra}"));
            assert!(detect_unimplemented(&rc).is_ok(), "{extra}");
            if extra.is_empty() || extra.starts_with('-') {
                assert_eq!(Cuts::compile(&rc, &set).unwrap(), default);
            }
        }
        for extra in [
            "30 = ptj1min\n",
            "0 = ptj2max\n",
            "6499 = ptj3max\n",
            "1e-9 = ptj4min\n",
        ] {
            let rc = rank_base(&format!("1 = cutuse\n{extra}"));
            match detect_unimplemented(&rc) {
                Err(CutError::ValueRefused { field, value, .. }) => {
                    assert_eq!((field, value.as_str()), ("cutuse", "1"), "{extra}");
                }
                other => panic!("{extra}: {other:?}"),
            }
            let rc = rank_base(&format!("0 = cutuse\n{extra}"));
            assert!(detect_unimplemented(&rc).is_ok(), "{extra}");
        }
    }

    /// A rank floor that holds every member of the leg's class regulates the
    /// leg's soft and beam-collinear limits; one that holds only the hardest of
    /// several does not.
    #[test]
    fn a_rank_floor_on_every_member_regulates_its_limits() {
        let limits = [
            MasslessLimit::InitialCollinear { beam: 0, leg: 2 },
            MasslessLimit::Soft { leg: 2 },
        ];
        for limit in limits {
            let forced = ForcedResonances {
                massless_limits: vec![limit],
                ..ForcedResonances::default()
            };
            let one_jet = llj_legs();
            assert!(Cuts::compile_with(&rank_base(""), &one_jet, &forced).is_err());
            assert!(Cuts::compile_with(&rank_base("70 = ptj1min\n"), &one_jet, &forced).is_ok());
            assert!(Cuts::compile_with(&rank_base("70 = ptj1max\n"), &one_jet, &forced).is_err());
            let two_jets = legs([2, -2], &[-11, 11, 21, 21]);
            assert!(Cuts::compile_with(&rank_base("70 = ptj1min\n"), &two_jets, &forced).is_err());
            assert!(Cuts::compile_with(&rank_base("10 = ptj2min\n"), &two_jets, &forced).is_ok());
        }
    }

    /// With one jet, the first rank's bounds are that jet's single-leg pT
    /// bounds: the two cards accept exactly the same points, boundaries
    /// included (`<` for a minimum, `>` for a maximum on both paths).
    #[test]
    fn a_single_jet_rank_cut_is_its_single_leg_cut() {
        let set = llj_legs();
        let rank = Cuts::compile(&rank_base("70 = ptj1min\n100 = ptj1max\n"), &set).unwrap();
        let single = Cuts::compile(&rank_base("70 = ptj\n100 = ptjmax\n"), &set).unwrap();
        assert_ne!(rank, single);
        for k in 0..=400 {
            let pt = 50.0 + 0.125 * k as f64;
            for lep_pt in [0.5, 30.0, 200.0] {
                let point = ranked_point(&[lep_pt, lep_pt, pt]);
                assert_eq!(rank.pass(&point), single.pass(&point), "jet pT {pt}");
            }
        }
        assert!(rank.pass(&ranked_point(&[1.0, 1.0, 70.0])));
        assert!(rank.pass(&ranked_point(&[1.0, 1.0, 100.0])));
        assert_eq!(rank.shat_min(), single.shat_min());
    }

    /// The minimum a final state has too few legs for is named, and where one is,
    /// no point passes: a ranked minimum beyond the class's legs, `htjmin` without
    /// a jet (a `b` quark at `maxjetflavor = 4` is none), `ihtmin` without a jet or
    /// a `b`. Each has a final state beside it that meets it, where some point does
    /// pass.
    #[test]
    fn an_unmet_minimum_is_named_and_rejects_every_point() {
        let cases: [(&str, &[i32], Option<&str>); 9] = [
            ("50 = htjmin\n", &[12, -12], Some("htjmin")),
            ("50 = htjmin\n", &[5, -5], Some("htjmin")),
            ("50 = htjmin\n", &[12, -12, 21], None),
            ("50 = ihtmin\n", &[12, -12], Some("ihtmin")),
            ("50 = ihtmin\n", &[5, -5], None),
            ("0 = htjmin\n", &[12, -12], None),
            ("50 = htjmax\n", &[12, -12], None),
            ("50 = ptj2min\n", &[12, -12, 21], Some("ptj2min")),
            ("50 = ptj2min\n", &[12, -12, 21, 21], None),
        ];
        for (text, out, want) in cases {
            let cuts = Cuts::compile(&rank_base(text), &legs([2, -2], out)).unwrap();
            let unmet = cuts.unmet_minimum();
            assert_eq!(unmet.as_ref().map(|u| u.cut), want, "[{text}] on {out:?}");
            let pts = vec![200.0; out.len()];
            let low = vec![10.0; out.len()];
            let passes = [pts, low].iter().any(|pt| cuts.pass(&ranked_point(pt)));
            assert_eq!(passes, want.is_none(), "[{text}] on {out:?}");
        }
        let both = Cuts::compile(&rank_base("50 = ihtmin\n"), &legs([2, -2], &[12, -12]));
        assert_eq!(
            both.unwrap().unmet_minimum().unwrap().to_string(),
            "ihtmin = 50 needs 1 jet or b quark and the final state has 0"
        );
    }

    /// The ŝ floor gains the rank sum where it exceeds the single-leg sum, and
    /// stays below the ŝ of a configuration that passes. The DY1j bin card
    /// `ptj = 0.01`, `ptj1min = 100`, `ptj1max = 200` floors at `100²`, the
    /// `max(ptj, ptj1min)²` of `setcuts.f:540-541`.
    #[test]
    fn the_shat_floor_reads_the_rank_minima() {
        let rc = rank_base("0.01 = ptj\n100 = ptj1min\n200 = ptj1max\n");
        let cuts = Cuts::compile(&rc, &llj_legs()).unwrap();
        assert_eq!(cuts.shat_min(), 100.0 * 100.0);
        let rc = rank_base("40 = ptj\n100 = ptj1min\n");
        let cuts = Cuts::compile(&rc, &legs([21, 21], &[21, 21])).unwrap();
        assert_eq!(cuts.shat_min(), 140.0 * 140.0);
        let rc = rank_base("50 = ptl1min\n30 = ptl2min\n");
        let cuts = Cuts::compile(&rc, &dy_legs()).unwrap();
        assert_eq!(cuts.shat_min(), 80.0 * 80.0);
        // Back to back at 50 and 30 GeV cannot balance; at 50 and 50 the point
        // passes with ŝ = 100² above the floor.
        let p = [lep(50.0, 0.0, 0.0), lep(50.0, 0.0, PI)];
        let point = ranked_point(&[50.0, 50.0]);
        assert!(cuts.pass(&point));
        assert!((p[0] + p[1]).m2() >= cuts.shat_min());
    }

    // ── off sentinels of the rank, missing-energy and HT parameters ───────

    /// The rank minima, `misset` and `ptheavy`: the minima `cuts.f` reads
    /// behind `> 0` or as a `<` comparison against a transverse momentum.
    const SENTINEL_MINIMA: [&str; 10] = [
        "ptj1min", "ptj2min", "ptj3min", "ptj4min", "ptl1min", "ptl2min", "ptl3min", "ptl4min",
        "misset", "ptheavy",
    ];

    /// The one of [`SENTINEL_MINIMA`] that is not implemented.
    const UNIMPLEMENTED_MINIMA: [&str; 1] = ["ptheavy"];

    /// A value at or below zero is the default's filter on every class.
    #[test]
    fn a_nonpositive_rank_minimum_compiles_to_the_default_cuts() {
        for name in SENTINEL_MINIMA {
            assert_eq!(
                NONPOSITIVE_IS_OFF.contains(&name),
                UNIMPLEMENTED_MINIMA.contains(&name),
                "{name}"
            );
            for value in ["-1", "-0.5", "-100"] {
                assert_compiles_to_default(name, value);
            }
        }
    }

    /// A positive minimum would cut, and is refused by name.
    #[test]
    fn a_positive_unimplemented_minimum_is_refused_by_name() {
        for name in UNIMPLEMENTED_MINIMA {
            for value in ["1e-9", "10", "1e5"] {
                match Cuts::compile(&lhc(&format!("{value} = {name}\n")), &dy_legs()) {
                    Err(CutError::UnimplementedCutActive { name: n, .. }) => assert_eq!(n, name),
                    other => panic!("{name} = {value}: {other:?}"),
                }
            }
        }
    }

    /// The template's off value 100000 sits above `ebeam1 + ebeam2` at any
    /// collider below 50 TeV per beam; a negative value is `cuts.f`'s own off.
    #[test]
    fn an_unbindable_or_negative_ht_maximum_compiles_to_the_default_cuts() {
        for name in HT_MAXIMA {
            for value in ["100000", "13000", "-1", "-7"] {
                assert_compiles_to_default(name, value);
            }
        }
    }

    /// A bound a pair of beams can reach, down to zero, would cut and stays
    /// refused; the threshold is the beam energy sum, not half of it.
    #[test]
    fn a_bindable_ht_maximum_is_refused_by_name() {
        for name in HT_MAXIMA {
            for value in ["0", "500", "6500", "12999.9"] {
                match detect_unimplemented(&lhc(&format!("{value} = {name}\n"))) {
                    Err(CutError::UnimplementedCutActive { name: n, .. }) => assert_eq!(n, *name),
                    other => panic!("{name} = {value}: {other:?}"),
                }
            }
        }
        let beams = "100 = ebeam1\n50 = ebeam2\n";
        assert!(detect_unimplemented(&card(&format!("{beams}150 = ht2max\n"))).is_ok());
        assert!(detect_unimplemented(&card(&format!("{beams}149.9 = ht2max\n"))).is_err());
    }

    /// The other `ht*` parameters share no rule: `ht2min`–`ht4min` read as
    /// minima against a sum of transverse momenta, and stay refused when
    /// negative or large.
    #[test]
    fn the_ht_minima_stay_refused() {
        for name in ["ht2min", "ht3min", "ht4min"] {
            for value in ["-1", "10"] {
                assert!(
                    matches!(
                        detect_unimplemented(&lhc(&format!("{value} = {name}\n"))),
                        Err(CutError::UnimplementedCutActive { .. })
                    ),
                    "{name} = {value}"
                );
            }
        }
    }

    /// The inert-value description names a rule exactly for the parameters that
    /// have one.
    #[test]
    fn the_inert_value_description_follows_the_rules() {
        for name in NONPOSITIVE_IS_OFF.iter().chain(HT_MAXIMA) {
            assert!(UNIMPLEMENTED_CUTS.contains(name), "{name}");
            assert!(inert_values(name).unwrap().contains("default"));
        }
        assert!(inert_values("ptheavy").unwrap().contains("at or below 0"));
        assert!(inert_values("ht3max").unwrap().contains("ebeam1 + ebeam2"));
        assert_eq!(
            inert_values("eta_max_pdg").as_deref(),
            Some("MadGraph's default")
        );
        assert_eq!(inert_values("ptj1"), None);
    }

    // ── pt_min_pdg ─────────────────────────────────────────────────────────

    /// `g u > z u`, the Z at its pole mass.
    fn zj_legs() -> Vec<ExternalLeg> {
        vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(2, 0.0),
            ExternalLeg::outgoing(23, MZ),
            ExternalLeg::outgoing(2, 0.0),
        ]
    }

    /// A leg of mass `m` at transverse momentum `pt`, rapidity `y`, azimuth `phi`.
    fn massive(m: f64, pt: f64, y: f64, phi: f64) -> V {
        let mt = (m * m + pt * pt).sqrt();
        V::new(mt * y.cosh(), pt * phi.cos(), pt * phi.sin(), mt * y.sinh())
    }

    /// A Z and a jet balanced in the transverse plane, the Z at `pt` and a
    /// rapidity no class cut would accept.
    fn zj_point(pt: f64) -> Vec<V> {
        with_beams(&[massive(MZ, pt, 6.0, 0.0), lep(pt, 0.0, PI)])
    }

    /// The Z is above 20 GeV, so no class cut reaches it, and the per-PDG minimum
    /// does: `pT < threshold` fails (`cuts.f:333`), the threshold itself passes,
    /// and no rapidity or energy cut comes with it.
    #[test]
    fn pt_min_pdg_cuts_a_listed_heavy_leg() {
        let bare = Cuts::compile(&lhc(""), &zj_legs()).unwrap();
        let cut = Cuts::compile(&lhc("{23: 100} = pt_min_pdg\n"), &zj_legs()).unwrap();
        assert_ne!(bare, cut);
        for pt in [20.0, 99.9, 100.0, 100.1, 400.0] {
            assert!(bare.pass(&zj_point(pt)), "unlisted at {pt}");
            assert_eq!(cut.pass(&zj_point(pt)), pt >= 100.0, "listed at {pt}");
        }
        // The jet keeps its class cuts: |y| = 6 fails etaj = 5.
        let far_jet = with_beams(&[massive(MZ, 150.0, 0.0, 0.0), lep(150.0, 6.0, PI)]);
        assert!(!cut.pass(&far_jet));
    }

    /// One threshold per `|PDG|`: an antiparticle is cut like its particle, and
    /// a code the process does not carry compiles to the default filter.
    #[test]
    fn pt_min_pdg_reads_the_absolute_code() {
        let w = |pdg: i32| {
            vec![
                ExternalLeg::incoming(1, 0.0),
                ExternalLeg::incoming(-2, 0.0),
                ExternalLeg::outgoing(pdg, 80.4),
                ExternalLeg::outgoing(21, 0.0),
            ]
        };
        let rc = lhc("{24: 50} = pt_min_pdg\n");
        let point = |pt: f64| with_beams(&[massive(80.4, pt, 0.0, 0.0), lep(pt, 0.0, PI)]);
        for pdg in [24, -24] {
            let cuts = Cuts::compile(&rc, &w(pdg)).unwrap();
            assert!(!cuts.pass(&point(49.0)), "{pdg}");
            assert!(cuts.pass(&point(51.0)), "{pdg}");
        }
        for set in [dy_legs(), zj_legs(), legs([21, 21], &[21, 21])] {
            assert_eq!(
                Cuts::compile(&rc, &set).unwrap(),
                Cuts::compile(&lhc(""), &set).unwrap()
            );
        }
    }

    /// `setcuts.f:318-334` overwrites every single-leg threshold of a listed
    /// leg, ignoring `do_cuts` but for `cut_decays`: a neutrino, uncut by
    /// class, gets the minimum and nothing else.
    #[test]
    fn pt_min_pdg_reaches_a_neutrino() {
        let set = legs([2, -2], &[12, -12]);
        let cuts = Cuts::compile(&lhc("{12: 30} = pt_min_pdg\n"), &set).unwrap();
        let point = |pt: f64, y: f64| with_beams(&[lep(pt, y, 0.0), lep(pt, -y, PI)]);
        assert!(!cuts.pass(&point(29.0, 0.0)));
        assert!(cuts.pass(&point(31.0, 0.0)));
        assert!(cuts.pass(&point(31.0, 8.0)));
    }

    /// A decay product is exempt under `cut_decays = F` and cut under
    /// `cut_decays = T`, though above 20 GeV it has no class cut either way.
    #[test]
    fn pt_min_pdg_follows_cut_decays() {
        let set = legs([21, 21], &[23, 23]);
        let parent = forced(vec![vec![ForcedLine {
            slots: 0b11,
            mass: 500.0,
            width: 0.0,
        }]]);
        let point = |pt: f64| with_beams(&[massive(MZ, pt, 0.0, 0.0), massive(MZ, pt, 0.0, PI)]);
        let exempt = Cuts::compile_with(
            &lhc("{23: 100} = pt_min_pdg\nF = cut_decays\n"),
            &set,
            &parent,
        )
        .unwrap();
        assert!(exempt.pass(&point(50.0)));
        let cut = Cuts::compile_with(
            &lhc("{23: 100} = pt_min_pdg\nT = cut_decays\n"),
            &set,
            &parent,
        )
        .unwrap();
        assert!(!cut.pass(&point(50.0)));
        assert!(cut.pass(&point(150.0)));
        let undecayed =
            Cuts::compile(&lhc("{23: 100} = pt_min_pdg\nF = cut_decays\n"), &set).unwrap();
        assert!(!undecayed.pass(&point(50.0)));
    }

    /// The ŝ floor counts the per-PDG minimum with the class cuts, `√ŝ ≥ Σ pT`,
    /// and stays below the least ŝ an accepted point can have: a Z at
    /// `pT = 100` recoiling against a jet needs `√ŝ ≥ m_T(Z) + 100`.
    #[test]
    fn pt_min_pdg_enters_the_shat_floor_as_a_bound() {
        let cuts = Cuts::compile(&lhc("{23: 100} = pt_min_pdg\n"), &zj_legs()).unwrap();
        assert_eq!(cuts.shat_min(), (100.0f64 + 20.0).powi(2));
        let at_threshold = zj_point(100.0);
        let shat = (at_threshold[2] + at_threshold[3]).m2();
        assert!(cuts.pass(&at_threshold));
        assert!(cuts.shat_min() < shat);
        assert!(cuts.spacelike_floor() == 100.0 * 100.0);
    }

    /// The `setcuts.f:681` overcount needs three listed codes and a listed
    /// outgoing leg with `do_cuts`; anything short of both compiles.
    #[test]
    fn pt_min_pdg_refuses_the_cards_madevent_overcounts_smin_on() {
        let light = |mass: f64| {
            vec![
                ExternalLeg::incoming(21, 0.0),
                ExternalLeg::incoming(21, 0.0),
                ExternalLeg::outgoing(1023, mass),
                ExternalLeg::outgoing(21, 0.0),
                ExternalLeg::outgoing(21, 0.0),
            ]
        };
        let three = lhc("{1023: 100, 23: 0, 24: 0} = pt_min_pdg\n");
        let two = lhc("{1023: 100, 23: 0} = pt_min_pdg\n");
        assert!(matches!(
            Cuts::compile(&three, &light(1.0)),
            Err(CutError::PdgCutRefused { .. })
        ));
        assert!(Cuts::compile(&two, &light(1.0)).is_ok());
        assert!(Cuts::compile(&three, &light(30.0)).is_ok());
        assert!(Cuts::compile(&three, &zj_legs()).is_ok());
        assert!(detect_unimplemented(&three).is_ok());
        let decayed = forced(vec![vec![ForcedLine {
            slots: 0b001,
            mass: 1.0,
            width: 0.0,
        }]]);
        let uncut = lhc("{1023: 100, 23: 0, 24: 0} = pt_min_pdg\nF = cut_decays\n");
        assert!(Cuts::compile_with(&uncut, &light(1.0), &decayed).is_ok());
    }

    #[test]
    fn pt_min_pdg_spellings_read_as_banner_py_reads_them() {
        let threshold = |text: &str| {
            let rc = lhc(&format!("{text} = pt_min_pdg\n"));
            PdgPtMin::from_card(&rc).unwrap().entries
        };
        assert_eq!(threshold("{23: 100}"), vec![(23, 100.0)]);
        assert_eq!(threshold("{'23': 100.0}"), vec![(23, 100.0)]);
        assert_eq!(
            threshold("{23: 100, 1023: 50.5,}"),
            vec![(23, 100.0), (1023, 50.5)]
        );
        assert_eq!(threshold("{23: 10, 23: 20}"), vec![(23, 20.0)]);
        assert_eq!(threshold("23 : 100"), vec![(23, 100.0)]);
        assert_eq!(threshold("{}"), vec![]);
        assert_eq!(PdgPtMin::from_card(&lhc("")).unwrap().entries, vec![]);
    }

    /// MadGraph's refusals: a negative code, more than 25 codes, and the light
    /// codes `banner.py:4722` means to refuse; plus code 0 and a malformed entry.
    #[test]
    fn pt_min_pdg_refusals() {
        let mut refused = vec![
            "{-23: 100}".to_string(),
            "{0: 10}".to_string(),
            "{z: 10}".to_string(),
            "{23: many}".to_string(),
        ];
        refused.extend(PDG_CUT_LIGHT.iter().map(|p| format!("{{{p}: 10}}")));
        refused.push(format!("{{23: 100, {}: 10}}", PDG_CUT_LIGHT[0]));
        let many: Vec<String> = (0..26).map(|k| format!("{}: 10", 9000001 + k)).collect();
        refused.push(format!("{{{}}}", many.join(", ")));
        for text in &refused {
            let rc = lhc(&format!("{text} = pt_min_pdg\n"));
            assert!(
                matches!(
                    detect_unimplemented(&rc),
                    Err(CutError::PdgCutRefused { .. })
                ),
                "{text}"
            );
            assert!(
                matches!(
                    Cuts::compile(&rc, &zj_legs()),
                    Err(CutError::PdgCutRefused { .. })
                ),
                "{text}"
            );
        }
        let at_cap: Vec<String> = (0..25).map(|k| format!("{}: 10", 9000001 + k)).collect();
        let rc = lhc(&format!("{{{}}} = pt_min_pdg\n", at_cap.join(", ")));
        assert!(detect_unimplemented(&rc).is_ok());
        for allowed in ["{6: 10}", "{12: 10}", "{16: 10}", "{1023: 100}", "{25: 0}"] {
            let rc = lhc(&format!("{allowed} = pt_min_pdg\n"));
            assert!(detect_unimplemented(&rc).is_ok(), "{allowed}");
        }
    }

    // ── mxx_only_part_antipart ─────────────────────────────────────────────

    fn mxx(text: &str) -> RunCard {
        lhc(&format!("{text} = mxx_only_part_antipart\n"))
    }

    /// MadGraph's own default lists no code and leaves every cut as it was.
    #[test]
    fn mxx_only_part_antipart_default_lists_no_code() {
        for text in ["{'default': False}", "{'default': True}", "{default: F}"] {
            assert_eq!(
                PdgPtMin::from_card(&mxx(text)).unwrap().entries,
                vec![],
                "{text}"
            );
        }
        assert_eq!(
            Cuts::compile(&mxx("{'default': False}"), &dy_legs()).unwrap(),
            Cuts::compile(&lhc(""), &dy_legs()).unwrap()
        );
    }

    /// A light code would strip that class's cuts from the leg in MadEvent
    /// (`setcuts.f:318-334`, reached because `banner.py:4722` compares string
    /// keys with integers); it is refused, as on `pt_min_pdg`, whatever value
    /// the key carries.
    #[test]
    fn mxx_only_part_antipart_refuses_a_light_code() {
        for text in [
            "{'default': False, 11: True}",
            "{'default': False, 22: True}",
            "{'default': False, 11: False}",
            "11 : True",
        ] {
            let rc = mxx(text);
            for result in [
                detect_unimplemented(&rc),
                Cuts::compile(&rc, &dy_legs()).map(|_| ()),
            ] {
                let err = result.expect_err(text);
                assert!(
                    matches!(
                        err,
                        CutError::PdgCutRefused {
                            field: "mxx_only_part_antipart",
                            ..
                        }
                    ),
                    "{text}: {err}"
                );
                assert!(err.to_string().contains("mxx_only_part_antipart"), "{err}");
            }
        }
    }

    /// A heavy code joins `pdg_cut` at `pT ≥ 0`: no class cut reaches the leg,
    /// so the compiled cuts are those of the default card.
    #[test]
    fn mxx_only_part_antipart_heavy_code_joins_pdg_cut_and_cuts_nothing() {
        let rc = mxx("{'default': False, 23: True}");
        assert_eq!(PdgPtMin::from_card(&rc).unwrap().entries, vec![(23, 0.0)]);
        assert_eq!(
            Cuts::compile(&rc, &zj_legs()).unwrap(),
            Cuts::compile(&lhc(""), &zj_legs()).unwrap()
        );
        let both =
            lhc("{23: 100} = pt_min_pdg\n{'default': False, 23: True} = mxx_only_part_antipart\n");
        assert_eq!(
            PdgPtMin::from_card(&both).unwrap().entries,
            vec![(23, 100.0)]
        );
    }

    /// The other refusals `pdg_cut` carries: a negative code, a non-boolean
    /// value, more than 25 codes across both fields, the `setcuts.f:681`
    /// overcount counted over both fields, and `banner.py:4749`'s missing
    /// `default`.
    #[test]
    fn mxx_only_part_antipart_shares_pdg_cuts_refusals() {
        for text in [
            "{'default': False, -23: True}",
            "{'default': False, 23: maybe}",
        ] {
            assert!(
                matches!(
                    detect_unimplemented(&mxx(text)),
                    Err(CutError::PdgCutRefused { .. })
                ),
                "{text}"
            );
        }
        let pt: Vec<String> = (0..13).map(|k| format!("{}: 10", 9000001 + k)).collect();
        let part: Vec<String> = (13..26).map(|k| format!("{}: True", 9000001 + k)).collect();
        let over = lhc(&format!(
            "{{{}}} = pt_min_pdg\n{{'default': False, {}}} = mxx_only_part_antipart\n",
            pt.join(", "),
            part.join(", ")
        ));
        assert!(matches!(
            detect_unimplemented(&over),
            Err(CutError::PdgCutRefused { .. })
        ));

        let light = vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::outgoing(1023, 1.0),
            ExternalLeg::outgoing(21, 0.0),
            ExternalLeg::outgoing(21, 0.0),
        ];
        let three = lhc(
            "{1023: 100} = pt_min_pdg\n{'default': False, 23: True, 24: True} = mxx_only_part_antipart\n",
        );
        assert!(matches!(
            Cuts::compile(&three, &light),
            Err(CutError::PdgCutRefused { .. })
        ));

        let no_default = lhc("{23: 100} = pt_min_pdg\n{24: True} = mxx_only_part_antipart\n");
        assert!(matches!(
            detect_unimplemented(&no_default),
            Err(CutError::PdgCutRefused {
                field: "mxx_only_part_antipart",
                ..
            })
        ));
        let covered = lhc("{23: 100} = pt_min_pdg\n{23: True} = mxx_only_part_antipart\n");
        assert!(detect_unimplemented(&covered).is_ok());
        assert!(detect_unimplemented(&mxx("{24: True}")).is_ok());
    }

    // ── lane-batched evaluation ─────────────────────────────────────────

    use crate::helas::repr::lanewise::Lanewise;
    use rand::Rng;

    type L = crate::helas::eval::LaneField<4>;
    type LV = LorentzVector<L>;

    fn lane(xs: [f64; 4]) -> L {
        L::from_array(xs)
    }

    /// Four points, one per lane, packed leg by leg.
    fn pack(points: &[Vec<V>; 4]) -> Vec<LV> {
        (0..points[0].len())
            .map(|i| {
                let c = |f: fn(&V) -> f64| lane(std::array::from_fn(|k| f(&points[k][i])));
                LV::new(c(|p| p.e()), c(|p| p.px()), c(|p| p.py()), c(|p| p.pz()))
            })
            .collect()
    }

    fn mask_lanes(m: <L as Lanewise>::Mask) -> [bool; 4] {
        std::array::from_fn(|k| m.lane(k))
    }

    /// Rapidity per lane: the `E ≤ |pz|` sentinel in two lanes, ordinary legs in
    /// the others, bit for bit the scalar value.
    #[test]
    fn rapidity_per_lane_is_the_scalar_rapidity() {
        let legs = [
            lep(20.0, 1.3, 0.2),
            V::new(5.0, 0.0, 0.0, 5.0),
            V::new(4.0, 1.0, 0.0, -6.0),
            lep(7.0, -2.9, 2.0),
        ];
        let packed = pack(&std::array::from_fn(|k| vec![legs[k]]))[0];
        let got = rapidity(packed);
        for (k, leg) in legs.into_iter().enumerate() {
            assert_eq!(got.lane(k).to_bits(), rapidity(leg).to_bits(), "lane {k}");
        }
        assert_eq!(rapidity(legs[1]), -1e99, "the sentinel lane is exercised");
    }

    #[test]
    fn delta_r2_per_lane_is_the_scalar_delta_r2() {
        let a = [
            lep(20.0, 1.3, 0.2),
            V::new(5.0, 0.0, 0.0, 5.0),
            lep(3.0, 0.0, 3.0),
            lep(7.0, -2.9, 2.0),
        ];
        let b = [
            lep(10.0, -0.4, 2.2),
            lep(8.0, 0.1, 0.0),
            lep(3.0, 0.0, -3.0),
            V::new(9.0, 0.0, 0.0, -9.5),
        ];
        let pa = pack(&std::array::from_fn(|k| vec![a[k], b[k]]));
        let got = delta_r2(pa[0], pa[1]);
        for k in 0..4 {
            assert_eq!(
                got.lane(k).to_bits(),
                delta_r2(a[k], b[k]).to_bits(),
                "lane {k}"
            );
        }
    }

    /// Normal, open-ended and inverted windows, each with lanes below, inside,
    /// on the edges and above.
    #[test]
    fn mass_window_ok_per_lane_is_the_scalar_verdict() {
        let m2s = [
            [50.0, 100.0, 400.0, 900.0],
            [99.0, 100.0, 900.0, 901.0],
            [-5.0, 0.0, f64::NAN, 1e9],
        ];
        for (min, max) in [
            (100.0, 900.0),
            (100.0, -1.0),
            (900.0, 100.0),
            (-50.0, 10.0),
            (0.0, 0.0),
        ] {
            for m2 in m2s {
                let got = mask_lanes(mass_window_ok(lane(m2), min, max));
                let want: [bool; 4] = std::array::from_fn(|k| mass_window_ok(m2[k], min, max));
                assert_eq!(got, want, "window ({min}, {max}) at {m2:?}");
            }
        }
    }

    /// A random sweep: four points per batch through `filter`, each lane's
    /// verdict and pairing word against the scalar call on its own point. Returns
    /// how many batches had lanes of both verdicts, so a caller can require that
    /// the sweep straddled the cuts.
    fn sweep(filter: &Cuts, draw: &mut dyn FnMut() -> Vec<V>, batches: usize) -> usize {
        let mut mixed = 0;
        for _ in 0..batches {
            let points: [Vec<V>; 4] = std::array::from_fn(|_| draw());
            let packed = pack(&points);
            let own = mask_lanes(filter.pass_own(&packed));
            let pass = mask_lanes(filter.pass(&packed));
            let bits = filter.pass_pairings(&packed);
            for k in 0..4 {
                assert_eq!(
                    own[k],
                    filter.pass_own(&points[k]),
                    "pass_own lane {k}: {:?}",
                    points[k]
                );
                assert_eq!(
                    pass[k],
                    filter.pass(&points[k]),
                    "pass lane {k}: {:?}",
                    points[k]
                );
                assert_eq!(
                    bits.lane(k),
                    filter.pass_pairings(&points[k]),
                    "pass_pairings lane {k}"
                );
            }
            if pass.iter().any(|&p| p) && !pass.iter().all(|&p| p) {
                mixed += 1;
            }
        }
        mixed
    }

    fn rng() -> rand_chacha::ChaCha8Rng {
        use rand::SeedableRng;
        rand_chacha::ChaCha8Rng::seed_from_u64(0x1A_4E5)
    }

    fn random_leg(rng: &mut impl rand::Rng, pt_max: f64) -> V {
        let pi = std::f64::consts::PI;
        lep(
            rng.random_range(0.0..pt_max),
            rng.random_range(-3.5..3.5),
            rng.random_range(-pi..pi),
        )
    }

    /// Every single-leg, pair, ŝ and mmnl threshold the card sets, one card at a
    /// time on the Drell–Yan legs: `pass`, `pass_own` and `pass_pairings` per lane
    /// are the scalar verdicts, on batches that straddle each threshold.
    #[test]
    fn dilepton_cuts_per_lane_are_the_scalar_cuts() {
        let mut rng = rng();
        for on in [
            "15 = ptl\n",
            "40 = ptlmax\n",
            "20 = el\n",
            "60 = elmax\n",
            "2.5 = etal\n",
            "0.5 = etalmin\n",
            "0.4 = drll\n",
            "3 = drllmax\n",
            "40 = mmll\n",
            "60 = mmllmax\n",
            "60 = mmll\n40 = mmllmax\n",
            "20 = ptllmin\n",
            "50 = ptllmax\n",
            "200 = dsqrt_shat\n",
            "600 = dsqrt_shatmax\n",
        ] {
            let filter =
                Cuts::compile(&card(&format!("{LEPTON_CUTS_OFF}{on}")), &dy_legs()).unwrap();
            let mut draw = || {
                let (b1, b2) = beams(rng.random_range(50.0..400.0));
                vec![
                    b1,
                    b2,
                    random_leg(&mut rng, 60.0),
                    random_leg(&mut rng, 60.0),
                ]
            };
            assert!(
                sweep(&filter, &mut draw, 200) > 0,
                "{on}: no batch straddled the cut"
            );
        }
    }

    fn jet_legs(n: usize) -> Vec<ExternalLeg> {
        let mut legs = vec![
            ExternalLeg::incoming(21, 0.0),
            ExternalLeg::incoming(21, 0.0),
        ];
        legs.extend((0..n).map(|_| ExternalLeg::outgoing(21, 0.0)));
        legs
    }

    /// The HT and pT-ranked cuts on five jets, so the rank insertion runs past
    /// its four slots. A fifth of the draws reuse one jet's pT for another, so
    /// ties in the ranking are exercised too.
    #[test]
    fn ht_and_rank_cuts_per_lane_are_the_scalar_cuts() {
        let jets_off = "0 = ptj\n-1 = etaj\n0 = drjj\n0 = mmjj\n";
        let mut rng = rng();
        for on in [
            "120 = htjmin\n",
            "150 = htjmax\n",
            "120 = ihtmin\n",
            "150 = ihtmax\n",
            "40 = ptj1min\n",
            "30 = ptj2min\n25 = ptj4max\n",
            "45 = ptj1max\n10 = ptj3min\n",
        ] {
            let legs = jet_legs(5);
            let filter = Cuts::compile(&card(&format!("{jets_off}{on}")), &legs).unwrap();
            let mut draw = || {
                let (b1, b2) = beams(500.0);
                let mut out: Vec<V> = (0..5).map(|_| random_leg(&mut rng, 50.0)).collect();
                if rng.random_range(0..5) == 0 {
                    out[3] = lep(transverse(out[1]), 0.7, 1.0);
                }
                let mut p = vec![b1, b2];
                p.extend(out);
                p
            };
            assert!(
                sweep(&filter, &mut draw, 200) > 0,
                "{on}: no batch straddled the cut"
            );
            for r in filter.jet_rank.iter() {
                let points: [Vec<V>; 4] = std::array::from_fn(|_| draw());
                let got = mask_lanes(rank_ok(r, &pack(&points)));
                let want: [bool; 4] = std::array::from_fn(|k| rank_ok(r, &points[k]));
                assert_eq!(got, want, "rank_ok under {on}");
            }
            if let Some(h) = &filter.ht {
                let points: [Vec<V>; 4] = std::array::from_fn(|_| draw());
                let got = mask_lanes(ht_ok(h, &pack(&points)));
                let want: [bool; 4] = std::array::from_fn(|k| ht_ok(h, &points[k]));
                assert_eq!(got, want, "ht_ok under {on}");
            }
        }
    }

    /// The decay-chain windows: two sets of Z lines over four leptons, with legs
    /// drawn as pairs near the pole so some lanes fall inside a set and some
    /// outside every set.
    #[test]
    fn decay_windows_per_lane_are_the_scalar_windows() {
        let lines = forced(vec![
            vec![z_line(0b0011), z_line(0b1100)],
            vec![z_line(0b0110), z_line(0b1001)],
        ]);
        let rc = card(LEPTON_CUTS_OFF);
        let filter = Cuts::compile_with(&rc, &four_lepton_legs(), &lines).unwrap();
        let mut rng = rng();
        let mut draw = || {
            let (b1, b2) = beams(400.0);
            let pair = |rng: &mut rand_chacha::ChaCha8Rng| {
                let m = MZ + rng.random_range(-60.0..60.0) * WZ;
                let y: f64 = rng.random_range(-1.0..1.0);
                let phi: f64 = rng.random_range(0.0..3.0);
                // Back-to-back in the pair's frame, boosted along z by y.
                let half = 0.5 * m;
                let (ch, sh) = (y.cosh(), y.sinh());
                let a = V::new(half * ch, half * phi.cos(), half * phi.sin(), half * sh);
                let b = V::new(half * ch, -half * phi.cos(), -half * phi.sin(), half * sh);
                (a, b)
            };
            let (l1, l2) = pair(&mut rng);
            let (l3, l4) = pair(&mut rng);
            vec![b1, b2, l1, l2, l3, l4]
        };
        assert!(
            sweep(&filter, &mut draw, 300) > 0,
            "no batch straddled the windows"
        );
        for set in &filter.windows {
            let points: [Vec<V>; 4] = std::array::from_fn(|_| draw());
            let got = mask_lanes(inside_windows(set, &pack(&points)));
            let want: [bool; 4] = std::array::from_fn(|k| inside_windows(set, &points[k]));
            assert_eq!(got, want);
        }
    }

    /// The pairing-weighted exemption: each lane's pairing word is the one its
    /// own point gets, including lanes whose words differ.
    #[test]
    fn pairing_words_per_lane_are_the_scalar_words() {
        let (forced, legs) = stitched_subprocess("generate g g > z u u~, z > u u~");
        let rc = card("F = cut_decays\n20 = ptj\n5 = etaj\n0.4 = drjj\n");
        let filter = Cuts::compile_with(&rc, &legs, &forced).unwrap();
        assert!(filter.is_pairing_weighted());
        let mut rng = rng();
        let mut words = std::collections::HashSet::new();
        let mut draw = || {
            let (b1, b2) = beams(300.0);
            let mut p = vec![b1, b2];
            p.extend((0..4).map(|_| random_leg(&mut rng, 45.0)));
            words.insert(filter.pass_pairings(&p));
            p
        };
        assert!(
            sweep(&filter, &mut draw, 400) > 0,
            "no batch straddled the cuts"
        );
        assert!(
            words.len() > 2,
            "the sweep must reach several pairing words: {words:?}"
        );
    }
}

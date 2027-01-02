//! A proton-beam cross section summed over final-state multiplicities.
//!
//! A proc card whose process lines differ in their number of outgoing legs
//! (`p p > e+ e- @0`, `add process p p > e+ e- j @1`, …) describes one sample
//! over several phase spaces of different dimension. MadEvent integrates each
//! `P<n>` directory on its own and unweights every channel of every directory
//! together. [`MultiplicitySum`] is the same arrangement: one [`ProtonIntegrand`]
//! per multiplicity, each keeping its own channels, grids of its own dimension
//! and channel selection weights, exposed as one list of channels offset by
//! multiplicity. The channel-split estimator is a sum of terms either way, so
//! the cross section is the sum of every part's terms and the unweighting pass
//! draws a channel `∝ w_maxⱼ` whatever multiplicity it belongs to.
//!
//! Padding every channel to the widest dimension would need no composite, but it
//! would give most grids axes nothing depends on and change the uniform stream
//! every channel draws.
//!
//! # Outgoing masses
//!
//! A part is one phase space, and the outgoing pole masses fix a phase space as
//! much as the leg count does: `p p > l+ l-` with `l` holding `ta` puts `ta+ ta-`
//! on the `m = 1.777` GeV mass shell and `e+ e-` on the light cone. A
//! [`ProtonIntegrand`] evaluates every group's `|M|²` at every point its channels
//! draw, and weighs the point by the density of every channel, so its groups must
//! share their outgoing masses, slot by slot. A multiplicity whose subprocesses
//! differ in them is therefore split further, one part per list of outgoing
//! masses ([`split_by_external_masses`]). Equal masses in different slots are
//! two phase spaces when no pairing of the legs by content lines them up: a
//! decay chain whose `l+` and `l-` both hold `ta` puts the τ after the `t` in
//! one subprocess and after the `t~` in another. MadGraph separates them the
//! same way: its subprocess-group class (`group_subprocs.py`,
//! `find_process_classes`) carries every leg's mass in leg order, so such
//! subprocesses never share a `P` directory, and each directory is integrated
//! over its own channels.
//!
//! The incoming masses split a multiplicity the same way. A massive parton in
//! the proton (`b` at `MB`, `c` at `MC`) sits on its mass shell in the partonic
//! frame and changes the flux and the threshold, all of which a
//! [`ProtonIntegrand`] shares across its groups.

use crate::artifact::{ChannelKey, ChannelSampler};
use crate::budget::{integrate_channels, BlockAllocation, Budget, ConvergenceReport, StopSignal};
use crate::diagrams::{
    forbidden_onshell_lists, generate_from_proc_card_in, DiagramSet, EnumerationPool, OnShellLists,
    SupportedCard,
};
use crate::hadronic::{combine_channels, ChannelIntegration};
use crate::helas::eval::{AmplitudeEvaluator, Lanes, SupportedLanes};
use crate::onshell::{group_vetoes, OnShellVeto};
use crate::phasespace::channel::AlphaAdaptation;
use crate::phasespace::maps::{MapChoices, MapOptions, ProcessShape};
use crate::process_lines::part_unmet_minimum;
use crate::progress::{self, Group};
use crate::proton::{
    derive_flavor_groups_with, final_masses_against, lacks_shat_floor, process_shape, FlavorGroups,
    PointAnatomy, ProtonError, ProtonEvent, ProtonIntegrand, SampledPointFault, WindowLayout,
};
use crate::runcard::RunCard;
use crate::sampler::CoordRole;
use crate::support::PointCensus;
use crate::ufo::{EvaluatedModel, UFOModel};
use crate::unweight::ChannelIntegrand;
use crate::vegas::{GridRule, IterationCombination, LaneWidth, VegasConfig, VegasResult};

/// Split a proc card's enumeration by final-state multiplicity, in increasing
/// order of outgoing legs, each part keeping the enumeration's own order.
///
/// Empty sets are dropped, as [`derive_flavor_groups`](crate::proton::derive_flavor_groups)
/// drops them; an enumeration with no diagram at all comes back whole, as one
/// part, for that function to refuse by name.
///
/// More than one part without matching (`ickkw = 0`) is accepted, as MadGraph
/// accepts it, and warned about: the higher multiplicities then overlap the
/// lower ones' radiation and the sum double counts it.
pub fn split_by_multiplicity(sets: Vec<DiagramSet>, card: &RunCard) -> Vec<Vec<DiagramSet>> {
    split_by_multiplicity_of(sets, |s| s, card)
}

/// [`split_by_multiplicity`] over items that each carry a set, `set_of` reading
/// it.
fn split_by_multiplicity_of<T>(
    sets: Vec<T>,
    set_of: impl Fn(&T) -> &DiagramSet,
    card: &RunCard,
) -> Vec<Vec<T>> {
    let mut parts: Vec<(usize, Vec<T>)> = Vec::new();
    let mut empty = Vec::new();
    for item in sets {
        let set = set_of(&item);
        if set.diagrams.is_empty() {
            empty.push(item);
            continue;
        }
        let n_out = set.particles_out.len();
        match parts.iter_mut().find(|(n, _)| *n == n_out) {
            Some((_, part)) => part.push(item),
            None => parts.push((n_out, vec![item])),
        }
    }
    if parts.is_empty() {
        return vec![empty];
    }
    parts.sort_by_key(|(n, _)| *n);
    if parts.len() > 1 && card.int("ickkw") == 0 {
        let counts: Vec<String> = parts.iter().map(|(n, _)| n.to_string()).collect();
        tracing::warn!(
            "the processes have {} different final-state multiplicities ({} outgoing legs) and \
             ickkw = 0: each multiplicity is integrated and the samples are summed with no \
             matching, which double counts the radiation the higher multiplicities share with \
             the lower ones. MadGraph runs such a card the same way; set ickkw = 1 and xqcut > \
             0 for an MLM-matched sample",
            parts.len(),
            counts.join(", ")
        );
    }
    parts.into_iter().map(|(_, part)| part).collect()
}

/// Split one multiplicity's subprocesses by their external pole masses: one part
/// per pair of incoming masses and list of outgoing ones, in the order the
/// enumeration first reaches each, every part keeping the enumeration's own
/// order.
///
/// A subprocess joins the first part whose leading subprocess has its incoming
/// masses, in beam order, and its outgoing masses slot by slot once its legs are
/// paired with the leader's by content ([`final_masses_against`]), which is the
/// pairing [`derive_flavor_groups`](crate::proton::derive_flavor_groups) applies. So two lines listing the same final
/// state in different orders (`p p > w+ j` and `add process p p > j w-`) share a
/// part, while two whose massive legs sit in slots the content pairing cannot
/// line up do not: `u u~ > ta+ vt d u~` and `u u~ > e+ ve ta- vt~` hold the same
/// masses, but the τ sits in a slot of its own in each and the light legs of the
/// two differ in cut class, so no slot order puts the two on one map. The
/// incoming key is the pair in beam order, since the partonic-frame beams, the
/// flux and the threshold are functions of it: a massive `b` or `c` in the proton
/// puts `b b~ > l+ l-` in a part of its own, apart from `u u~ > l+ l-`.
///
/// MadGraph draws the same line: its subprocess-group class
/// (`group_subprocs.py`, `find_process_classes`) lists every leg's mass in the
/// process's own leg order, so such subprocesses never share a `P` directory.
///
/// Masses are compared exactly, with no tolerance, as [`derive_flavor_groups`](crate::proton::derive_flavor_groups)
/// compares them: two subprocesses share a part only when every outgoing mass is
/// the same value, which it is when the legs read equal parameters. So no part
/// this returns is one the decomposition refuses for its masses. A name the model
/// does not know keys as NaN, apart from every mass the model has, for the
/// decomposition to refuse by name, and an empty part comes back whole, as one
/// part, for the same reason.
///
/// The items of `part` each carry a set, which `set_of` reads, so whatever
/// travels with a set (its evaluator) is split with it.
pub(crate) fn split_by_external_masses<T>(
    part: Vec<T>,
    set_of: impl Fn(&T) -> &DiagramSet,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    card: &RunCard,
) -> Vec<Vec<T>> {
    let mass = |name: &String| {
        model
            .particle_id(name)
            .map_or(f64::NAN, |id| evaluated.mass(id))
    };
    let incoming = |set: &DiagramSet| -> Vec<u64> {
        set.particles_in.iter().map(|n| mass(n).to_bits()).collect()
    };
    let outgoing = |leader: &DiagramSet, set: &DiagramSet| {
        final_masses_against(leader, set, model, evaluated, card)
    };
    if part.is_empty() {
        return vec![part];
    }
    let mut parts: Vec<(Vec<u64>, Vec<u64>, Vec<T>)> = Vec::new();
    for item in part {
        let set = set_of(&item);
        let k_in = incoming(set);
        match parts.iter_mut().find(|(lead_in, lead_out, p)| {
            *lead_in == k_in && *lead_out == outgoing(set_of(&p[0]), set)
        }) {
            Some((_, _, p)) => p.push(item),
            None => {
                let k_out = outgoing(set, set);
                parts.push((k_in, k_out, vec![item]));
            }
        }
    }
    parts.into_iter().map(|(_, _, p)| p).collect()
}

/// A proton-beam card's flavour decomposition, one per phase space: per
/// final-state multiplicity in increasing order ([`split_by_multiplicity`]), and
/// within one, per set of outgoing masses ([`split_by_external_masses`]), each
/// with its groups' on-shell vetoes.
pub struct MultiplicityGroups {
    pub groups: Vec<FlavorGroups>,
    pub vetoes: Vec<Vec<Option<OnShellVeto>>>,
    /// The phase spaces left out of the sum: each has a minimum no point of it
    /// passes ([`Cuts::unmet_minimum`](crate::cuts::Cuts::unmet_minimum)) and no
    /// lower bound on `ŝ` to draw it over.
    pub left_out: Vec<FlavorGroups>,
}

/// Why a card has no decomposition to integrate.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum DecompositionError {
    /// The cuts remove every phase space of the card.
    #[error("the cuts reject every point of every process: {0}")]
    CutsRejectAll(String),
    #[error("{0}")]
    Refused(String),
}

impl From<String> for DecompositionError {
    fn from(text: String) -> Self {
        DecompositionError::Refused(text)
    }
}

/// Enumerate the card and decompose each of its phase spaces into flavour
/// groups ([`multiplicity_groups_of`]).
pub fn multiplicity_groups(
    parsed: &SupportedCard,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
    enumeration: EnumerationPool,
) -> Result<MultiplicityGroups, DecompositionError> {
    let sets = generate_from_proc_card_in(parsed, model, enumeration)
        .map_err(|e| format!("failed to enumerate process: {e}"))?;
    let forbidden = forbidden_onshell_lists(parsed, model).map_err(|e| e.to_string())?;
    multiplicity_groups_of(sets, &forbidden, model, evaluated, rc)
}

/// Decompose each phase space of a card's enumerated `sets` — a final-state
/// multiplicity and a set of outgoing masses — into flavour groups, with the
/// on-shell vetoes of the card's `forbidden` s-channels, each process line's list
/// on its own subprocesses ([`forbidden_onshell_lists`]).
///
/// A phase space of single-particle final states (`p p > z`) whose cuts zero
/// every one of its subprocesses outright ([`ProtonError::OneBodyCutToZero`])
/// contributes nothing, as in MadGraph, and is left out of the sum with a
/// warning. A card left with no phase space at all is refused.
pub fn multiplicity_groups_of(
    sets: Vec<DiagramSet>,
    forbidden: &OnShellLists,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
) -> Result<MultiplicityGroups, DecompositionError> {
    let precompiled = sets.iter().map(|_| None).collect();
    multiplicity_groups_of_with(sets, precompiled, forbidden, model, evaluated, rc)
}

/// [`multiplicity_groups_of`], with `precompiled[k]` the evaluator of `sets[k]`
/// where the caller compiled one already: an evaluator
/// [`compile_class`](crate::hadronic::compile_class) built from that set under
/// `evaluated`. A set whose outgoing legs a flavour group reorders is compiled
/// again in its new order.
pub fn multiplicity_groups_of_with(
    sets: Vec<DiagramSet>,
    precompiled: Vec<Option<AmplitudeEvaluator>>,
    forbidden: &OnShellLists,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
) -> Result<MultiplicityGroups, DecompositionError> {
    debug_assert_eq!(sets.len(), precompiled.len());
    let items: Vec<(DiagramSet, Option<AmplitudeEvaluator>)> =
        sets.into_iter().zip(precompiled).collect();
    fn set_of(item: &(DiagramSet, Option<AmplitudeEvaluator>)) -> &DiagramSet {
        &item.0
    }
    let mut out = MultiplicityGroups {
        groups: Vec::new(),
        vetoes: Vec::new(),
        left_out: Vec::new(),
    };
    let mut removed: Vec<String> = Vec::new();
    let mut dropped_one_body: Option<String> = None;
    let mut all_parts = Vec::new();
    for multiplicity in split_by_multiplicity_of(items, set_of, rc) {
        let parts = split_by_external_masses(multiplicity, set_of, model, evaluated, rc);
        if parts.len() > 1 {
            tracing::info!(
                "the {}-leg final states have {} different sets of external masses; each is \
                 integrated over channels of its own and the cross sections are summed",
                parts[0][0].0.particles_out.len(),
                parts.len()
            );
        }
        all_parts.extend(parts);
    }
    let numbered = numbered_groups(
        &all_parts
            .iter()
            .map(|part| {
                (
                    set_process_ids(part.iter().map(|(s, _)| s)),
                    part[0].0.particles_out.len(),
                )
            })
            .collect::<Vec<_>>(),
    );
    for (part, group) in all_parts.into_iter().zip(numbered) {
        let _group = progress::enter_group(group);
        let groups = match derive_flavor_groups_with(part, forbidden, model, evaluated, rc) {
            Ok(groups) => groups,
            Err(ProtonError::OneBodyCutToZero { process }) => {
                tracing::warn!(
                    "{process} and the other single-particle final states of its phase \
                     space contribute nothing: the outgoing particle has zero transverse \
                     momentum and the run card's pT minimum on it rejects every such \
                     point, as it does in MadGraph; the part is left out of the sum"
                );
                dropped_one_body.get_or_insert(process);
                continue;
            }
            Err(e) => return Err(format!("failed to decompose into flavour groups: {e}").into()),
        };
        // Where the part has a floor to draw from, its zero is measured like any
        // other.
        if let (true, Some(unmet)) = (lacks_shat_floor(&groups), part_unmet_minimum(&groups)) {
            let named = part_name(&groups);
            tracing::info!("{named} left out of the sum: the cuts reject every point, {unmet}");
            removed.push(format!("{named} cut: {unmet}"));
            out.left_out.push(groups);
            continue;
        }
        let vetoes = group_vetoes(&groups, forbidden, evaluated, rc).map_err(|e| e.to_string())?;
        out.groups.push(groups);
        out.vetoes.push(vetoes);
    }
    if out.groups.is_empty() && !removed.is_empty() {
        if let Some(process) = dropped_one_body {
            removed.push(format!(
                "{process} and its like are cut by the pT minimum on a single particle"
            ));
        }
        return Err(DecompositionError::CutsRejectAll(removed.join("; ")));
    }
    if let (true, Some(process)) = (out.groups.is_empty(), dropped_one_body) {
        return Err(format!(
            "every final state of the card is a single particle the run card's pT minimum cuts \
             to zero ({process} is one), so the cross section it asks for is zero by \
             construction"
        )
        .into());
    }
    Ok(out)
}

/// A phase space named by its first subprocess, how many more it holds and the process
/// numbers they carry, with the verb that follows it: `u u~ > ve ve~ and 14 more
/// subprocesses (process @0) are`.
pub fn part_name(part: &FlavorGroups) -> String {
    let ids: Vec<String> = set_process_ids(part.groups().iter().map(|g| g.diagram_set()))
        .iter()
        .map(|id| format!("@{id}"))
        .collect();
    let first = part.groups()[0].diagram_set().label();
    let ids = ids.join(" ");
    match part.subprocess_count() - 1 {
        0 => format!("{first} (process {ids}) is"),
        1 => format!("{first} and 1 more subprocess (process {ids}) are"),
        n => format!("{first} and {n} more subprocesses (process {ids}) are"),
    }
}

/// The process numbers (`@N`) the diagrams of `sets` carry, each once, in
/// increasing order.
fn set_process_ids<'a>(sets: impl IntoIterator<Item = &'a DiagramSet>) -> Vec<u32> {
    let mut ids: Vec<u32> = sets
        .into_iter()
        .flat_map(|s| s.diagrams.iter().map(|d| d.provenance.process))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// What each group of a card is called in progress reports, given each group's
/// process numbers and outgoing-leg count: its tags (`@1`, or `@1 @2`), or its
/// leg count (`3 legs`) when another group carries the same tags and they do
/// not tell the two apart.
fn group_labels(groups: &[(Vec<u32>, usize)]) -> Vec<String> {
    groups
        .iter()
        .map(|(ids, legs)| {
            let tagged = !ids.is_empty() && groups.iter().filter(|(o, _)| o == ids).count() == 1;
            if tagged {
                ids.iter()
                    .map(|id| format!("@{id}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                format!("{legs} leg{}", if *legs == 1 { "" } else { "s" })
            }
        })
        .collect()
}

/// A card's groups, given each one's process numbers and outgoing-leg count:
/// numbered from 1 in that order, labelled by [`group_labels`], and with no
/// channel count yet.
fn numbered_groups(keys: &[(Vec<u32>, usize)]) -> Vec<Group> {
    let count = keys.len() as u64;
    group_labels(keys)
        .into_iter()
        .zip(1..)
        .map(|(label, index)| Group {
            index,
            count,
            label,
            channels: None,
        })
        .collect()
}

/// The one group of a card that is not split: `sets` as a single group, with
/// `channels` once they are known.
pub fn sole_group(sets: &[DiagramSet], channels: Option<usize>) -> Group {
    let legs = sets.first().map_or(0, |s| s.particles_out.len());
    Group {
        channels: channels.map(|n| n as u64),
        ..numbered_groups(&[(set_process_ids(sets), legs)]).remove(0)
    }
}

/// The maps every part is built under: `options` as given for a card of one
/// part (one multiplicity and one set of outgoing masses), and for several,
/// `options` settled once over the union of their shapes ([`union_shape`]), since an artifact banks one set of choices.
pub fn multiplicity_maps(
    groups: &[FlavorGroups],
    evaluated: &EvaluatedModel,
    sqrt_s_had: f64,
    options: MapOptions,
) -> MapOptions {
    if groups.len() == 1 {
        return options;
    }
    let shape = union_shape(
        groups
            .iter()
            .map(|g| process_shape(g, evaluated, sqrt_s_had)),
    );
    MapOptions::fixed(options.resolve(&shape))
}

/// Refuse a card of several final-state multiplicities on a path that has one
/// phase space: fixed-energy beams and decays. Only proton beams sum
/// multiplicities ([`MultiplicitySum`]).
pub fn refuse_mixed_multiplicity(sets: &[DiagramSet]) -> Result<(), String> {
    let mut counts: Vec<usize> = sets
        .iter()
        .filter(|s| !s.diagrams.is_empty())
        .map(|s| s.particles_out.len())
        .collect();
    counts.sort_unstable();
    counts.dedup();
    if counts.len() > 1 {
        return Err(format!(
            "the processes have different final-state multiplicities ({} outgoing legs); a sum \
             over multiplicities is integrated at proton beams (lpp = 1) only, and this run has \
             fixed-energy beams or is a decay",
            counts
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(())
}

/// Refuse a subprocess with a single outgoing particle on a path that has one
/// phase space: fixed-energy beams and decays.
///
/// At a fixed `√s` the one-body phase space is `2π δ(s − M²)`, a distribution
/// in the beam energy and not a number: the cross section is infinite at
/// `√s = M` and zero elsewhere, and only a sum over a spread of `s` (parton
/// densities, a beam spectrum) integrates it. MadEvent has no answer either: its
/// grid has `3·1 − 4 = −1` dimensions there, the survey's first iteration is
/// `NaN` and the run reports a zero cross section. A `1 → 1` decay has no
/// phase space either.
pub fn refuse_one_body_final_state(sets: &[DiagramSet]) -> Result<(), String> {
    match sets
        .iter()
        .find(|s| !s.diagrams.is_empty() && s.particles_out.len() < 2)
    {
        Some(set) => Err(format!(
            "{} -> {} has a single outgoing particle, whose phase space at a fixed beam energy \
             is 2π δ(s − M²): the cross section is a distribution in the beam energy, not a \
             number. Proton beams (lpp = 1) integrate it over the parton densities",
            set.particles_in.join(" "),
            set.particles_out.join(" ")
        )),
        None => Ok(()),
    }
}

/// Refuse, on fixed-energy beams, two subprocesses that are one initial state in
/// its two beam orderings (`e+ e- > mu+ mu-` with `add process e- e+ > mu- mu+`).
///
/// At proton beams the two orderings are two physical initial states, each with
/// its own luminosity, and the enumeration keeps both. Fixed-energy beams carry
/// one particle each, and both subprocesses would integrate the same collision,
/// counting it twice.
pub fn refuse_exchanged_beam_orderings(sets: &[DiagramSet]) -> Result<(), String> {
    let populated: Vec<&DiagramSet> = sets.iter().filter(|s| !s.diagrams.is_empty()).collect();
    for (i, a) in populated.iter().enumerate() {
        let [a1, a2] = a.particles_in.as_slice() else {
            continue;
        };
        let mut a_out = a.particles_out.clone();
        a_out.sort();
        for b in &populated[i + 1..] {
            let [b1, b2] = b.particles_in.as_slice() else {
                continue;
            };
            let mut b_out = b.particles_out.clone();
            b_out.sort();
            if a1 != a2 && (a1, a2) == (b2, b1) && a_out == b_out {
                return Err(format!(
                    "'{}' and '{}' are one initial state in its two beam orderings; at fixed-energy \
                     beams both would integrate the same collision, so the card is refused rather \
                     than counting it twice",
                    a.label(),
                    b.label()
                ));
            }
        }
    }
    Ok(())
}

/// The shape the map rule settles its choices on for a card of several
/// multiplicities: every part's shape, summed as if one channel set.
///
/// The choices are one per run, and an artifact banks one. The only choice the
/// rule reads off the shape is the `τ` map, which keeps the log map wherever any
/// part carries a resonance spanning its whole final state, and takes the
/// Breit–Wigner mixture wherever such a resonance is narrow in some part: a
/// Drell–Yan part keeps the map its peak needs, and the parts above it take that
/// map with it. Without one, the part with the most final-state legs decides.
/// Under the mixture, a part with no whole-state pole in its range draws on the
/// log map.
pub fn union_shape(shapes: impl IntoIterator<Item = ProcessShape>) -> ProcessShape {
    shapes
        .into_iter()
        .fold(ProcessShape::default(), |acc, s| ProcessShape {
            soft_emission_splits: acc.soft_emission_splits + s.soft_emission_splits,
            max_rungs: acc.max_rungs.max(s.max_rungs),
            resonant_pair_splits: acc.resonant_pair_splits + s.resonant_pair_splits,
            whole_state_resonance: acc.whole_state_resonance || s.whole_state_resonance,
            narrow_whole_state_resonance: acc.narrow_whole_state_resonance
                || s.narrow_whole_state_resonance,
            bounded_multijet_ht: acc.bounded_multijet_ht || s.bounded_multijet_ht,
            open_shat: acc.open_shat || s.open_shat,
            core_legs: acc.core_legs.max(s.core_legs),
        })
}

/// A hadronic cross section summed over phase spaces: one [`ProtonIntegrand`]
/// per final-state multiplicity and set of outgoing masses, their channels
/// exposed as one list.
///
/// Channel `c` is channel `c − offset(k)` of part `k`, where the parts are in
/// non-decreasing multiplicity and `offset(k)` counts the channels of the parts
/// before it. Each part keeps its own channel selection weights, normalised over
/// its own channels — a term's `αⱼ` is its own mixture's, so the terms of each
/// part sum to that part's cross section and all of them to the total.
///
/// With one part this is that part: every channel, value and allocation is the
/// part's own, bit for bit.
pub struct MultiplicitySum<'a> {
    parts: Vec<ProtonIntegrand<'a>>,
    /// `offsets[k]` is part `k`'s first channel; the last entry is the total.
    offsets: Vec<usize>,
    /// Each part's share of the per-iteration budget, summing to one.
    budget_shares: Vec<f64>,
    /// How a per-channel adaptation refines the channels' grids.
    grid_rule: GridRule,
    /// The fewest accepted points an iteration must give a channel before its
    /// grid is refined on them.
    min_refine_accepted: usize,
    /// How many points an integration evaluates at once.
    lane_width: LaneWidth,
}

impl<'a> MultiplicitySum<'a> {
    /// Compose the parts, which must be in non-decreasing final-state
    /// multiplicity, one per phase space.
    ///
    /// # Panics
    ///
    /// If there is no part, if the parts are out of multiplicity order, if two
    /// parts share a multiplicity and every external mass, or if the
    /// parts were built under different maps — the artifact banks one set of
    /// choices, and a replay rebuilds every part under it.
    pub fn new(parts: Vec<ProtonIntegrand<'a>>) -> Self {
        assert!(!parts.is_empty(), "a multiplicity sum needs a part");
        for (i, a) in parts.iter().enumerate() {
            for b in &parts[i + 1..] {
                assert!(
                    external_mass_key(a) != external_mass_key(b),
                    "the parts are one per phase space"
                );
            }
        }
        for pair in parts.windows(2) {
            assert!(
                final_state_count(&pair[0]) <= final_state_count(&pair[1]),
                "the parts are in non-decreasing multiplicity"
            );
            assert_eq!(
                pair[0].maps(),
                pair[1].maps(),
                "every part samples under the same maps"
            );
        }
        let mut offsets = Vec::with_capacity(parts.len() + 1);
        let mut total = 0;
        for part in &parts {
            offsets.push(total);
            total += part.channel_count();
        }
        offsets.push(total);
        let n = parts.len();
        MultiplicitySum {
            parts,
            offsets,
            budget_shares: vec![1.0 / n as f64; n],
            grid_rule: GridRule::default(),
            min_refine_accepted: crate::budget::MIN_REFINE_ACCEPTED,
            lane_width: LaneWidth::One,
        }
    }

    /// Refine the channels' grids under `rule` in
    /// [`adapt_grids_budget`](Self::adapt_grids_budget).
    pub fn set_grid_rule(&mut self, rule: GridRule) {
        self.grid_rule = rule;
    }

    /// The rule the channels' grids refine under ([`set_grid_rule`](Self::set_grid_rule)).
    pub fn grid_rule(&self) -> GridRule {
        self.grid_rule
    }

    /// Refine a channel's grid in
    /// [`adapt_grids_budget`](Self::adapt_grids_budget) only after an iteration
    /// in which it accepted at least `n` points; `0` refines every iteration.
    pub fn set_min_refine_accepted(&mut self, n: usize) {
        self.min_refine_accepted = n;
    }

    /// Evaluate an integration's points `width` at a time ([`LaneWidth`]),
    /// each part's channels built at that width from `model`, the model the
    /// parts were built against ([`ProtonIntegrand::set_lane_width`]).
    pub fn set_lane_width(&mut self, width: LaneWidth, model: &EvaluatedModel) {
        self.lane_width = width;
        for part in &mut self.parts {
            part.set_lane_width(width, model);
        }
    }

    /// Raise every part's surveyed selection weights to at least `floor`
    /// ([`ProtonIntegrand::set_alpha_floor`]); `None` installs the surveys'
    /// weights as they are.
    pub fn set_alpha_floor(&mut self, floor: Option<f64>) {
        for part in &mut self.parts {
            part.set_alpha_floor(floor);
        }
    }

    /// The floor the parts' surveys raise their weights to, which
    /// [`set_alpha_floor`](Self::set_alpha_floor) keeps common to every part.
    ///
    /// # Panics
    ///
    /// If the parts were given different floors before they were composed.
    pub fn alpha_floor(&self) -> Option<f64> {
        let floor = self.parts[0].alpha_floor();
        assert!(
            self.parts.iter().all(|p| p.alpha_floor() == floor),
            "every part surveys under the same α floor"
        );
        floor
    }

    /// The parts, in non-decreasing multiplicity.
    pub fn parts(&self) -> &[ProtonIntegrand<'a>] {
        &self.parts
    }

    /// The number of outgoing legs of part `k`.
    pub fn final_state_count(&self, k: usize) -> usize {
        final_state_count(&self.parts[k])
    }

    /// The first channel of every part, and the total channel count last.
    pub fn offsets(&self) -> &[usize] {
        &self.offsets
    }

    /// The part a channel belongs to and its index among that part's channels.
    ///
    /// # Panics
    ///
    /// If `channel` is not a channel index.
    pub(crate) fn locate(&self, channel: usize) -> (usize, usize) {
        assert!(
            channel < self.channel_count(),
            "channel {channel} of {}",
            self.channel_count()
        );
        let k = self.offsets.partition_point(|&o| o <= channel) - 1;
        (k, channel - self.offsets[k])
    }

    /// Every part's channels, in order.
    pub fn channel_count(&self) -> usize {
        self.offsets[self.parts.len()]
    }

    /// The coordinates channel `channel`'s grid is built over: its part's.
    pub fn channel_grid_ndim(&self, channel: usize) -> usize {
        let (k, _) = self.locate(channel);
        self.parts[k].channel_grid_ndim()
    }

    /// The roles of channel `channel`'s grid coordinates, its part's.
    pub fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        let (k, j) = self.locate(channel);
        self.parts[k].coordinate_roles(j)
    }

    /// The trailing uniforms a point carries past its grid coordinates: the
    /// most any part consumes. A part that consumes fewer reads the leading ones.
    pub(crate) fn scale_draw_ndim(&self) -> usize {
        self.parts
            .iter()
            .map(ProtonIntegrand::scale_draw_ndim)
            .max()
            .unwrap_or(0)
    }

    /// The coordinates part `k` reads of a point drawn in one of its channels.
    fn part_point<'u>(&self, k: usize, u: &'u [f64]) -> &'u [f64] {
        &u[..self.parts[k].point_ndim()]
    }

    /// The `channel`-th term at `u ∈ [0,1]^(channel_grid_ndim(channel) +
    /// scale_draw_ndim)`: that of the part it belongs to.
    pub(crate) fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let (k, j) = self.locate(channel);
        self.parts[k].value_in_channel(j, self.part_point(k, u))
    }

    /// The parts [`value_in_channel_shared`](Self::value_in_channel_shared)
    /// splits a value into: every part's
    /// [`ProtonIntegrand::share_count`], in part order.
    pub fn share_count(&self) -> usize {
        self.parts.iter().map(ProtonIntegrand::share_count).sum()
    }

    /// Part `k`'s first share in [`share_count`](Self::share_count)'s layout.
    pub fn share_offset(&self, k: usize) -> usize {
        self.parts[..k]
            .iter()
            .map(ProtonIntegrand::share_count)
            .sum()
    }

    /// [`value_in_channel`](Self::value_in_channel), split over the
    /// configurations of the channel's own part
    /// ([`ProtonIntegrand::value_in_channel_shared`]) into its slice of
    /// `shares`.
    pub(crate) fn value_in_channel_shared(
        &self,
        channel: usize,
        u: &[f64],
        shares: &mut [f64],
    ) -> f64 {
        let (k, j) = self.locate(channel);
        let at = self.share_offset(k);
        let n = self.parts[k].share_count();
        self.parts[k].value_in_channel_shared(j, self.part_point(k, u), &mut shares[at..at + n])
    }

    /// [`value_in_channel`](Self::value_in_channel) with the point kept, and the
    /// part it belongs to: [`ProtonIntegrand::event_in_channel`] of that part.
    pub fn event_in_channel(&self, channel: usize, u: &[f64]) -> Option<(usize, ProtonEvent)> {
        let (k, j) = self.locate(channel);
        self.parts[k]
            .event_in_channel(j, self.part_point(k, u))
            .map(|event| (k, event))
    }

    /// [`ProtonIntegrand::point_anatomy`] at a channel of the sum, with the part
    /// it belongs to; the anatomy's channel indices are that part's own.
    pub(crate) fn point_anatomy(&self, channel: usize, u: &[f64]) -> Option<(usize, PointAnatomy)> {
        let (k, j) = self.locate(channel);
        self.parts[k]
            .point_anatomy(j, self.part_point(k, u))
            .map(|anatomy| (k, anatomy))
    }

    /// The key each channel's grid is banked under, in channel order. A single
    /// part keeps its own [`ChannelKey::GroupChannel`] keys, so its artifact is
    /// the one a single-multiplicity card has always written. A channel whose map
    /// serves several `(group, diagram)` pairs is a [`ChannelKey::MergedChannel`]
    /// whatever the part count.
    ///
    /// A key's group counts every group of its multiplicity, across the parts
    /// that multiplicity is split into by outgoing masses, in part order, so two
    /// parts of one multiplicity never bank a channel under the same key.
    pub fn channel_keys(&self) -> Vec<ChannelKey> {
        let single = self.parts.len() == 1;
        let group_offsets: Vec<usize> = self
            .parts
            .iter()
            .enumerate()
            .map(|(k, part)| {
                let final_state = final_state_count(part);
                self.parts[..k]
                    .iter()
                    .filter(|p| final_state_count(p) == final_state)
                    .map(|p| p.groups().groups().len())
                    .sum()
            })
            .collect();
        self.parts
            .iter()
            .zip(group_offsets)
            .flat_map(|(part, group_offset)| {
                let final_state = final_state_count(part);
                part.channel_ids()
                    .iter()
                    .zip(part.channel_members())
                    .map(move |(id, members)| {
                        let group = group_offset + id.group;
                        if members.len() > 1 {
                            ChannelKey::MergedChannel {
                                final_state,
                                group,
                                channel: id.channel,
                                pairs: members.len(),
                            }
                        } else if single {
                            ChannelKey::GroupChannel {
                                group,
                                channel: id.channel,
                            }
                        } else {
                            ChannelKey::MultiplicityChannel {
                                final_state,
                                group,
                                channel: id.channel,
                            }
                        }
                    })
            })
            .collect()
    }

    /// What the composition chose for each channel, in channel order.
    pub fn channel_samplers(&self) -> Vec<ChannelSampler> {
        self.parts
            .iter()
            .flat_map(|p| p.channel_samplers().iter().cloned())
            .collect()
    }

    /// Every channel's [`map_key`](crate::phasespace::DiagramChannel::map_key), in
    /// channel order.
    pub fn channel_map_keys(&self) -> Vec<String> {
        self.parts
            .iter()
            .flat_map(|p| p.channel_map_keys().iter().cloned())
            .collect()
    }

    /// Every channel's selection weight in its own part's mixture, in channel
    /// order — the `αⱼ` each term carries. They sum to one per part.
    pub(crate) fn channel_alphas(&self) -> Vec<f64> {
        self.parts.iter().flat_map(|p| p.channel_alphas()).collect()
    }

    /// Install every part's selection weights from one list in channel order, as
    /// [`channel_alphas`](Self::channel_alphas) returns it.
    ///
    /// # Panics
    ///
    /// If `alphas` is not one weight per channel, or a part's slice is not a
    /// normalised set of positive weights.
    pub fn set_channel_alphas(&mut self, alphas: Vec<f64>) {
        assert_eq!(alphas.len(), self.channel_count(), "one weight per channel");
        for (k, part) in self.parts.iter_mut().enumerate() {
            part.set_channel_alphas(alphas[self.offsets[k]..self.offsets[k + 1]].to_vec());
        }
    }

    /// The maps every part samples under.
    pub fn maps(&self) -> MapChoices {
        self.parts[0].maps()
    }

    /// Each part's share of the per-iteration budget, summing to one.
    #[cfg(test)]
    pub(crate) fn budget_shares(&self) -> &[f64] {
        &self.budget_shares
    }

    /// Adapt every part's selection weights on its own hadronic mixture
    /// ([`ProtonIntegrand::adapt_alphas`], each part's weights raised to the α
    /// floor of [`set_alpha_floor`](Self::set_alpha_floor)), and split the budget
    /// across the parts by what the final surveys measured.
    ///
    /// For independent terms estimated from `nₖ` points each, the summed variance
    /// `Σ sₖ²/nₖ` is least at `nₖ ∝ sₖ`, so a part's share is `∝ sₖ`, the standard
    /// deviation of its mixture's per-point estimator `f/g`: `√(E[(f/g)²] − σₖ²)`,
    /// with the second moment from the survey's variance shares (`Σⱼ αⱼ Wⱼ` under
    /// the weights the survey drew with) and `σₖ` the survey's own mean. It is
    /// the spread of the undivided mixture, which the per-channel grids then
    /// reduce, so it ranks the parts rather than predicting their errors. A
    /// Neyman allocation re-splits by every channel's measured spread from the
    /// second iteration on, so there it sets the first iteration only.
    pub fn adapt_alphas(
        &mut self,
        seed: u64,
        n_survey: usize,
        n_iter: usize,
        damping: f64,
    ) -> Vec<AlphaAdaptation<f64>> {
        let numbered = numbered_groups(
            &self
                .parts
                .iter()
                .map(|p| (p.groups().process_ids(), final_state_count(p)))
                .collect::<Vec<_>>(),
        );
        let mut faulted = false;
        let adaptations: Vec<AlphaAdaptation<f64>> = self
            .parts
            .iter_mut()
            .zip(numbered)
            .map(|(p, group)| {
                let _group = progress::enter_group(Group {
                    channels: Some(p.channel_count() as u64),
                    ..group
                });
                // A part after one that ran into a fault keeps its starting
                // weights: the run is refused.
                let n_iter = if faulted { 0 } else { n_iter };
                let adaptation = p.adapt_alphas(seed, n_survey, n_iter, damping);
                faulted |= p.fault().is_some();
                adaptation
            })
            .collect();
        if faulted {
            return adaptations;
        }
        if self.parts.len() > 1 {
            let means: Vec<f64> = self.parts.iter().map(|p| p.survey_mean()).collect();
            let sd: Vec<f64> = adaptations
                .iter()
                .zip(&means)
                .map(|(a, &mean)| survey_sd(a, mean))
                .collect();
            let channels: Vec<usize> = self.parts.iter().map(|p| p.channel_count()).collect();
            let split = part_budget_shares(&means, &sd, &channels);
            for &k in &split.dead {
                tracing::info!(
                    "{} outgoing legs (masses {:?} GeV): the survey found nothing in this \
                     part (mean and spread both zero), so its {} channels share, with any \
                     other such part's, the {:.0}% of the budget kept for parts the survey \
                     may have missed",
                    self.final_state_count(k),
                    self.parts[k].groups().groups()[0].final_masses(),
                    self.parts[k].channel_count(),
                    100.0 * DEAD_PART_SHARE,
                );
            }
            if !split.unusable.is_empty() {
                tracing::warn!(
                    "the survey measured no usable spread for {} (a part with a nonzero mean \
                     and a zero or non-finite spread), so every part takes an equal share of \
                     the budget",
                    split
                        .unusable
                        .iter()
                        .map(|&k| format!("{} outgoing legs", self.final_state_count(k)))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            self.budget_shares = split.shares;
            for (k, share) in self.budget_shares.iter().enumerate() {
                tracing::info!(
                    "{} outgoing legs (masses {:?} GeV): {} channels, survey mean {:.3e}, \
                     estimator spread {:.3e}, {:.1}% of the budget",
                    self.final_state_count(k),
                    self.parts[k].groups().groups()[0].final_masses(),
                    self.parts[k].channel_count(),
                    self.parts[k].survey_mean(),
                    sd[k],
                    100.0 * share
                );
            }
        }
        adaptations
    }

    /// The per-channel shares the budget is split by: each channel's `αⱼ` times
    /// its part's budget share. With one part, the part's own weights.
    pub(crate) fn allocation_alphas(&self) -> Vec<f64> {
        if self.parts.len() == 1 {
            return self.parts[0].channel_alphas();
        }
        self.parts
            .iter()
            .zip(&self.budget_shares)
            .flat_map(|(p, &w)| p.channel_alphas().into_iter().map(move |a| a * w))
            .collect()
    }

    /// Every part's [`ProtonIntegrand::census`], added.
    pub fn census(&mut self) -> PointCensus {
        self.parts.iter_mut().map(|p| p.census()).sum()
    }

    /// The first part's [`ProtonIntegrand::fault`], in part order: a refusal a
    /// sampled point ran into, which voids the run.
    pub fn fault(&self) -> Option<&SampledPointFault> {
        self.parts.iter().find_map(ProtonIntegrand::fault)
    }

    /// Per part and flavour group, whether the group's cuts accepted any point
    /// evaluated so far ([`ProtonIntegrand::groups_passed_cuts`]). A part whose
    /// values are not split over process lines keeps no count per group, and
    /// every group of it takes the part's [`census`](Self::census), which
    /// [`clear_census`](Self::clear_census) restarts.
    pub fn groups_passed_cuts(&mut self) -> Vec<Vec<bool>> {
        self.parts
            .iter_mut()
            .map(|p| {
                if p.line_slot_count() > 0 {
                    p.groups_passed_cuts()
                } else {
                    vec![p.census().passed_cuts > 0; p.groups().groups().len()]
                }
            })
            .collect()
    }

    /// Raise `stop` at the first fault a point of any part runs into
    /// ([`ProtonIntegrand::stop_at_fault`]).
    pub fn stop_at_fault(&mut self, stop: &StopSignal) {
        for p in &mut self.parts {
            p.stop_at_fault(stop.clone());
        }
    }

    /// Start every part's census over from zero.
    pub fn clear_census(&mut self) {
        for p in &mut self.parts {
            p.clear_census();
        }
    }

    /// Integrate every channel of every part under `budget`, one grid per
    /// channel at its part's dimension, allocated by
    /// [`allocation_alphas`](Self::allocation_alphas) (or re-split by the channels'
    /// measured spread under a Neyman allocation).
    ///
    /// Each returned [`ChannelIntegration::alpha`] is the channel's weight in its
    /// own part's mixture — the one its term carries, which a replay installs —
    /// not the allocation share it was integrated under.
    pub fn adapt_grids_budget(
        &self,
        budget: Budget,
        allocation: BlockAllocation,
        seed: u64,
        stop: &StopSignal,
    ) -> (Vec<ChannelIntegration>, VegasResult, ConvergenceReport) {
        let vegas_alpha = self.parts[0].vegas_alpha();
        assert!(
            self.parts.iter().all(|p| p.vegas_alpha() == vegas_alpha),
            "every part's grids are damped alike"
        );
        let (mut per_channel, total, report) = integrate_channels(
            self,
            &self.allocation_alphas(),
            &VegasConfig::new(vegas_alpha).with_rule(self.grid_rule),
            IterationCombination::default(),
            budget,
            allocation,
            seed,
            stop,
        );
        if self.parts.len() > 1 {
            for (c, alpha) in per_channel.iter_mut().zip(self.channel_alphas()) {
                c.alpha = alpha;
            }
        }
        (per_channel, total, report)
    }

    /// Each part's cross section from a completed integration's channel terms:
    /// its terms summed, their errors in quadrature, and the χ²/dof of its own
    /// iteration totals ([`combine_channels`]).
    pub fn part_results(&self, per_channel: &[ChannelIntegration]) -> Vec<VegasResult> {
        assert_eq!(
            per_channel.len(),
            self.channel_count(),
            "one term per channel"
        );
        (0..self.parts.len())
            .map(|k| combine_channels(&per_channel[self.offsets[k]..self.offsets[k + 1]]))
            .collect()
    }
}

impl ChannelIntegrand for MultiplicitySum<'_> {
    fn channel_count(&self) -> usize {
        MultiplicitySum::channel_count(self)
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        MultiplicitySum::channel_grid_ndim(self, channel)
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        MultiplicitySum::coordinate_roles(self, channel)
    }

    fn scale_draw_ndim(&self) -> usize {
        MultiplicitySum::scale_draw_ndim(self)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        MultiplicitySum::value_in_channel(self, channel, u)
    }

    fn share_count(&self) -> usize {
        MultiplicitySum::share_count(self)
    }

    /// A channel's points write only its own part's shares.
    fn share_window(&self, channel: usize) -> std::ops::Range<usize> {
        let (k, _) = self.locate(channel);
        let at = self.share_offset(k);
        at..at + self.parts[k].share_count()
    }

    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        MultiplicitySum::value_in_channel_shared(self, channel, u, shares)
    }

    /// The group's channel is one part's, so the group is that part's.
    fn value_in_channel_lanes<const N: usize>(
        &self,
        channel: usize,
        u: &[[f64; N]],
        live: usize,
        out: &mut [[f64; N]],
    ) where
        Lanes<N>: SupportedLanes<N>,
    {
        let (k, j) = self.locate(channel);
        let layout = WindowLayout {
            point: u.len() / out.len(),
            share: 0,
            at: 0,
        };
        self.parts[k].value_lanes(j, u, layout, live, None, out);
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
        let (k, j) = self.locate(channel);
        let layout = WindowLayout {
            point: u.len() / out.len(),
            share: shares.len() / out.len(),
            at: self.share_offset(k),
        };
        self.parts[k].value_lanes(j, u, layout, live, Some(shares), out);
    }

    fn min_refine_accepted(&self) -> usize {
        self.min_refine_accepted
    }

    fn lane_width(&self) -> LaneWidth {
        self.lane_width
    }
}

fn final_state_count(part: &ProtonIntegrand<'_>) -> usize {
    part.groups().groups()[0].final_masses().len()
}

/// A part's incoming pole masses in beam order and its outgoing ones in slot
/// order, compared exactly: the phase space it was split off for
/// ([`split_by_external_masses`]).
fn external_mass_key(part: &ProtonIntegrand<'_>) -> Vec<u64> {
    let groups = part.groups();
    let mut key: Vec<u64> = groups.initial_masses().map(f64::to_bits).to_vec();
    key.extend(
        groups.groups()[0]
            .final_masses()
            .into_iter()
            .map(f64::to_bits),
    );
    key
}

/// The standard deviation of the mixture estimator `f/g` over an adaptation's
/// final survey, `√(Σⱼ αⱼ Wⱼ − mean²)`, where `Σⱼ αⱼ Wⱼ = E[(f/g)²]` under the
/// weights that survey drew with.
///
/// A survey that carried variance was followed by a step, so it was drawn under
/// the next-to-last entry of the trajectory. One that carried none has every
/// `Wⱼ = 0` and a zero mean, which gives zero whichever weights it was drawn
/// under.
fn survey_sd(adaptation: &AlphaAdaptation<f64>, mean: f64) -> f64 {
    let t = &adaptation.trajectory;
    let surveyed = &t[t.len().saturating_sub(2)];
    let second: f64 = surveyed
        .iter()
        .zip(&adaptation.variance_shares)
        .map(|(a, w)| a * w)
        .sum();
    (second - mean * mean).max(0.0).sqrt()
}

/// How the budget is split across parts, from each part's survey.
#[derive(Debug, Clone, PartialEq)]
struct PartShares {
    /// Each part's share, summing to one.
    shares: Vec<f64>,
    /// Parts whose survey found nothing: mean and spread both exactly zero.
    dead: Vec<usize>,
    /// Live parts whose spread was zero or not finite.
    unusable: Vec<usize>,
}

/// The share of the budget the parts a survey found nothing in keep between
/// them, split by channel count.
///
/// A survey that reads a part as exactly zero may have missed it, and under
/// `ByAlpha` a part's share is fixed for the run: one starved on survey
/// evidence alone would report a confidently wrong σ. So the dead parts keep
/// `δ` as insurance, in the spirit of the group draw's
/// `DEFENSIVE_GROUP_SHARE` (`proton.rs`), and the live parts split `1 − δ`
/// by spread.
///
/// - Its cost where the part really is dead: the live parts' variance grows by
///   `1/(1 − δ)`, about 5% (card 232's γ+4j part goes from 85.5% to about 81%
///   of the budget).
/// - Its protection where the survey was wrong: under `ByAlpha` the missed
///   part's error contribution scales like `1/√δ` instead of the floor's.
/// - It acts only where it buys more than the floor already gives. In the
///   first iteration every channel's floor is `MIN_CHANNEL_NEVAL`: card
///   232's 3-channel dead part gets 1536 points from the floor and 6000 from
///   5% of a 120 000-point budget. From the second iteration a channel that
///   accepted nothing is floored at the acceptance cap,
///   `MIN_CHANNEL_NEVAL × MAX_FLOOR_ACCEPTANCE_SCALE` (2048 points), so a
///   dead part's share matters there only where it exceeds 2048 points per
///   channel (on 232, `δ · 120 000 / 3 = 2000`, so it does not). What
///   protects a dead part after the first iteration is that cap.
/// - Under `Neyman` it acts in warm-up 1 only: from the second iteration the
///   split follows each channel's measured spread.
pub const DEAD_PART_SHARE: f64 = 0.05;

/// Each part's share of the budget, `∝ sₖ` over the parts the survey found
/// something in, after [`DEAD_PART_SHARE`] for the parts it did not.
///
/// A part whose survey mean and spread are both exactly zero drew no point
/// the integrand did not reject: the dead parts together take
/// [`DEAD_PART_SHARE`], split by their `channels`, and the live parts the rest
/// by spread. Where every part is dead the shares are equal. A live part with a
/// zero or non-finite spread gives no usable ranking, and then every part, dead
/// ones included, takes an equal share.
fn part_budget_shares(means: &[f64], sd: &[f64], channels: &[usize]) -> PartShares {
    let n = sd.len();
    let dead: Vec<usize> = (0..n)
        .filter(|&k| means[k] == 0.0 && sd[k] == 0.0)
        .collect();
    let live = |k: &usize| !dead.contains(k);
    let unusable: Vec<usize> = (0..n)
        .filter(live)
        .filter(|&k| !(sd[k] > 0.0 && sd[k].is_finite()))
        .collect();
    let total: f64 = (0..n).filter(live).map(|k| sd[k]).sum();
    let dead_channels: usize = dead.iter().map(|&k| channels[k]).sum();
    let shares = if dead.len() == n || !unusable.is_empty() || !(total > 0.0 && total.is_finite()) {
        vec![1.0 / n as f64; n]
    } else if dead.is_empty() {
        (0..n).map(|k| sd[k] / total).collect()
    } else {
        (0..n)
            .map(|k| {
                if live(&k) {
                    (1.0 - DEAD_PART_SHARE) * sd[k] / total
                } else {
                    DEAD_PART_SHARE * channels[k] as f64 / dead_channels.max(1) as f64
                }
            })
            .collect()
    };
    PartShares {
        shares,
        dead,
        unusable,
    }
}

#[cfg(test)]
mod tests {
    /// The parts whose survey found nothing (mean and spread both exactly
    /// zero) keep `DEAD_PART_SHARE` between them, by channel count, and the
    /// live parts split the rest by spread; the shares sum to one;
    /// with every part dead the shares are equal; a live part with no usable
    /// spread sends every part, dead ones included, to an equal share; and with
    /// no dead part the shares are the spreads normalised, as before.
    #[test]
    fn a_part_the_survey_found_nothing_in_keeps_the_dead_part_share() {
        let split = part_budget_shares(
            &[0.0, 2.0, 5.0, 0.0],
            &[0.0, 1.0, 3.0, 0.0],
            &[1, 10, 20, 3],
        );
        let d = DEAD_PART_SHARE;
        let want = [d * 0.25, (1.0 - d) * 0.25, (1.0 - d) * 0.75, d * 0.75];
        for (got, want) in split.shares.iter().zip(want) {
            assert!((got - want).abs() < 1e-15, "{:?}", split.shares);
        }
        assert!((split.shares.iter().sum::<f64>() - 1.0).abs() < 1e-15);
        let dead_total = split.shares[0] + split.shares[3];
        assert!((dead_total - DEAD_PART_SHARE).abs() < 1e-15);
        assert_eq!(split.dead, vec![0, 3]);
        assert!(split.unusable.is_empty());

        let split = part_budget_shares(&[0.0; 3], &[0.0; 3], &[1, 2, 3]);
        assert_eq!(split.shares, vec![1.0 / 3.0; 3]);
        assert_eq!(split.dead, vec![0, 1, 2]);

        // A nonzero mean with a zero spread is not a dead part.
        let split = part_budget_shares(&[0.0, 2.0, 5.0], &[0.0, 0.0, 3.0], &[1, 1, 1]);
        assert_eq!(split.shares, vec![1.0 / 3.0; 3]);
        assert_eq!(split.dead, vec![0]);
        assert_eq!(split.unusable, vec![1]);
        let split = part_budget_shares(&[1.0, 2.0], &[f64::INFINITY, 3.0], &[1, 1]);
        assert_eq!(split.shares, vec![0.5; 2]);
        assert_eq!(split.unusable, vec![0]);

        let sd = [0.3, 1.7, 0.9];
        let split = part_budget_shares(&[1.0, 1.0, 1.0], &sd, &[5, 5, 5]);
        let total: f64 = sd.iter().sum();
        assert_eq!(
            split.shares,
            sd.iter().map(|&v| v / total).collect::<Vec<_>>()
        );
    }

    /// A part at share 0 is still sampled: each of its channels is allocated the
    /// accepted-point floor every iteration, whatever the split, so a part the
    /// survey missed cannot be starved to nothing.
    #[test]
    fn a_zero_share_part_still_draws_the_floor_in_every_channel() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pdf = pdf();
        let groups = part_groups(TWO_MULTIPLICITIES, &model, &evaluated);
        let amps: Vec<_> = groups.iter().map(|g| bind_all(g, &evaluated)).collect();
        let mut sum = MultiplicitySum::new(
            groups
                .iter()
                .zip(&amps)
                .map(|(g, a)| part(g, a, &evaluated, &pdf))
                .collect(),
        );
        sum.budget_shares = vec![1.0, 0.0];
        let dead = sum.offsets()[1]..sum.offsets()[2];
        assert!(!dead.is_empty());
        assert!(sum.allocation_alphas()[dead.clone()]
            .iter()
            .all(|&a| a == 0.0));
        for allocation in [BlockAllocation::ByAlpha, BlockAllocation::Neyman] {
            let (per_channel, _, report) = sum.adapt_grids_budget(
                Budget::Fixed {
                    neval: 4_000,
                    niter: 3,
                },
                allocation,
                3,
                &StopSignal::default(),
            );
            for c in dead.clone() {
                assert!(
                    per_channel[c].neval >= MIN_CHANNEL_NEVAL,
                    "{allocation:?}: channel {c} drew {}",
                    per_channel[c].neval
                );
                assert!(
                    report.channel_points[c] >= 3 * MIN_CHANNEL_NEVAL as u64,
                    "{allocation:?}: channel {c} drew {} over the run",
                    report.channel_points[c]
                );
            }
        }
    }

    /// Groups with distinct tags are named by them; groups whose tags
    /// coincide fall back to their leg counts, so the names tell the groups
    /// apart wherever the tags can.
    #[test]
    fn group_labels_are_tags_unless_the_tags_repeat() {
        assert_eq!(
            group_labels(&[(vec![1], 2), (vec![2], 3), (vec![3, 4], 4)]),
            ["@1", "@2", "@3 @4"]
        );
        assert_eq!(
            group_labels(&[(vec![1], 2), (vec![1], 3)]),
            ["2 legs", "3 legs"]
        );
        assert_eq!(group_labels(&[(vec![], 1)]), ["1 leg"]);
    }

    use super::*;
    use crate::budget::{StopSignal, MIN_CHANNEL_NEVAL};
    use crate::diagrams::{
        generate_from_proc_card, parse_proc_card, EnumerationPool, ParsingOptions,
    };
    use crate::helas::eval::BoundAmplitude;
    use crate::pdf::grid::SubGrid;
    use crate::pdf::PdfMember;
    use crate::phasespace::maps::{MapOptions, TauMap};
    use crate::phasespace::rng::SubStream;
    use crate::proton::{derive_flavor_groups, FlavorGroups, ProtonBeams, ProtonError};
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::{EvaluatedModel, UFOModel};
    use crate::unweight::{MaxRule, Unweighter};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    const SQRT_S_HAD: f64 = 13000.0;
    const MU_F: f64 = 91.188;

    /// A narrow whole-state resonance in any part puts the whole card on the
    /// Breit–Wigner mixture: the union keeps that flag as it keeps the wider one.
    #[test]
    fn the_union_of_shapes_keeps_a_part_s_narrow_resonance() {
        let narrow = ProcessShape {
            whole_state_resonance: true,
            narrow_whole_state_resonance: true,
            ..ProcessShape::default()
        };
        let union = union_shape([ProcessShape::default(), narrow, ProcessShape::default()]);
        assert!(union.whole_state_resonance && union.narrow_whole_state_resonance);
        assert_eq!(
            MapOptions::default().resolve(&union).tau,
            TauMap::BreitWigner
        );
    }

    /// The card takes the `τ` map of its highest multiplicity: two legs beside
    /// three read as three, in either order.
    #[test]
    fn the_union_of_shapes_keeps_the_highest_leg_count() {
        let legs = |core_legs| ProcessShape {
            core_legs,
            ..ProcessShape::default()
        };
        let tau =
            |shapes: [ProcessShape; 2]| MapOptions::default().resolve(&union_shape(shapes)).tau;
        assert_eq!(tau([legs(2), legs(2)]), TauMap::InverseSquare);
        assert_eq!(tau([legs(2), legs(3)]), TauMap::Log);
        assert_eq!(tau([legs(3), legs(2)]), TauMap::Log);
    }

    /// Drell–Yan with no jet and with one: two multiplicities whose channels are
    /// over `2 + 2` and `2 + 5` coordinates.
    const TWO_MULTIPLICITIES: &str = "generate p p > e+ e- j @1\nadd process p p > e+ e- @0\n";

    fn card() -> RunCard {
        card_with("")
    }

    fn card_with(cuts: &str) -> RunCard {
        let text = "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 True = fixed_ren_scale\n  True = fixed_fac_scale1\n  True = fixed_fac_scale2\n\
             \x20 91.188 = scale\n  91.188 = dsqrt_q2fact1\n  91.188 = dsqrt_q2fact2\n\
             \x20 20.0 = ptj\n  10.0 = ptl\n  5.0 = etaj\n  2.5 = etal\n\
             \x20 0.4 = drll\n  0.4 = drjl\n  50.0 = mmll\n  4 = maxjetflavor\n";
        RunCard::parse(&format!("{text}{cuts}")).expect("run card")
    }

    /// A synthetic parton distribution with a different `x·f` per flavour, flat
    /// enough that every channel carries weight.
    fn pdf() -> PdfMember {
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

    fn enumerate(card: &str, model: &UFOModel) -> Vec<DiagramSet> {
        let parsed = parse_proc_card(card, &ParsingOptions::default()).expect("proc card");
        generate_from_proc_card(&parsed, model).expect("enumeration")
    }

    fn labels(sets: &[DiagramSet]) -> Vec<String> {
        sets.iter().map(DiagramSet::label).collect()
    }

    fn part_groups(
        card_text: &str,
        model: &UFOModel,
        evaluated: &EvaluatedModel,
    ) -> Vec<FlavorGroups> {
        let card = card();
        split_by_multiplicity(enumerate(card_text, model), &card)
            .into_iter()
            .map(|part| derive_flavor_groups(part, model, evaluated, &card).expect("groups"))
            .collect()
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

    fn part<'a>(
        groups: &'a FlavorGroups,
        amps: &'a [BoundAmplitude<'a, f64>],
        evaluated: &EvaluatedModel,
        pdf: &'a PdfMember,
    ) -> ProtonIntegrand<'a> {
        ProtonIntegrand::new_with_maps(
            groups,
            amps,
            evaluated,
            pdf,
            ProtonBeams::equal(SQRT_S_HAD),
            MU_F,
            MapOptions::fixed(MapChoices::LEGACY),
        )
        .expect("integrand")
    }

    /// The parts come in increasing multiplicity whatever order the card lists
    /// them in, each keeping the enumeration's own order, and a card of one
    /// multiplicity comes back as it went in.
    #[test]
    fn the_enumeration_splits_by_multiplicity_in_increasing_order() {
        let model = sm_model(SMRestrict::Default);
        let sets = enumerate(TWO_MULTIPLICITIES, &model);
        let all: Vec<String> = sets
            .iter()
            .filter(|s| !s.diagrams.is_empty())
            .map(DiagramSet::label)
            .collect();
        let parts = split_by_multiplicity(sets, &card());
        assert_eq!(parts.len(), 2);
        assert!(parts[0].iter().all(|s| s.particles_out.len() == 2));
        assert!(parts[1].iter().all(|s| s.particles_out.len() == 3));
        for part in &parts {
            let order: Vec<usize> = labels(part)
                .iter()
                .map(|l| all.iter().position(|a| a == l).expect("a set of the card"))
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        }
        assert_eq!(parts.iter().map(Vec::len).sum::<usize>(), all.len());

        let single = enumerate("generate p p > e+ e- j\n", &model);
        let before: Vec<String> = single
            .iter()
            .filter(|s| !s.diagrams.is_empty())
            .map(DiagramSet::label)
            .collect();
        let parts = split_by_multiplicity(single, &card());
        assert_eq!(parts.len(), 1);
        assert_eq!(labels(&parts[0]), before);
    }

    /// Channel `c` of the sum is channel `c − offset(k)` of part `k`: its grid
    /// dimension, its value at every point bit for bit, its key and its weight.
    #[test]
    fn the_sum_s_channels_are_its_parts_channels_offset() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pdf = pdf();
        let groups = part_groups(TWO_MULTIPLICITIES, &model, &evaluated);
        let amps: Vec<_> = groups.iter().map(|g| bind_all(g, &evaluated)).collect();
        let sum = MultiplicitySum::new(
            groups
                .iter()
                .zip(&amps)
                .map(|(g, a)| part(g, a, &evaluated, &pdf))
                .collect(),
        );
        let n0 = sum.parts()[0].channel_count();
        let n1 = sum.parts()[1].channel_count();
        assert_eq!(sum.offsets(), [0, n0, n0 + n1]);
        assert_eq!(sum.channel_count(), n0 + n1);
        assert_eq!((sum.final_state_count(0), sum.final_state_count(1)), (2, 3));
        assert_eq!(sum.locate(0), (0, 0));
        assert_eq!(sum.locate(n0 - 1), (0, n0 - 1));
        assert_eq!(sum.locate(n0), (1, 0));
        assert_eq!(sum.locate(n0 + n1 - 1), (1, n1 - 1));

        let keys = sum.channel_keys();
        let samplers = sum.channel_samplers();
        assert_eq!((keys.len(), samplers.len()), (n0 + n1, n0 + n1));
        let mut stream = SubStream::from_stream(0x3_7A1, 1);
        for c in 0..sum.channel_count() {
            let (k, j) = sum.locate(c);
            let ndim = sum.channel_grid_ndim(c);
            assert_eq!(ndim, if k == 0 { 2 + 2 } else { 2 + 5 });
            assert_eq!(ChannelIntegrand::channel_grid_ndim(&sum, c), ndim);
            let id = sum.parts()[k].channel_ids()[j];
            let pairs = sum.parts()[k].channel_members()[j].len();
            let final_state = sum.final_state_count(k);
            assert_eq!(
                keys[c],
                if pairs > 1 {
                    ChannelKey::MergedChannel {
                        final_state,
                        group: id.group,
                        channel: id.channel,
                        pairs,
                    }
                } else {
                    ChannelKey::MultiplicityChannel {
                        final_state,
                        group: id.group,
                        channel: id.channel,
                    }
                }
            );
            assert_eq!(samplers[c], sum.parts()[k].channel_samplers()[j]);
            for _ in 0..16 {
                let u = stream.uniforms::<f64>(ndim + sum.scale_draw_ndim());
                assert_eq!(
                    sum.value_in_channel(c, &u).to_bits(),
                    sum.parts()[k].value_in_channel(j, &u).to_bits()
                );
            }
        }

        // Every part's weights are its own mixture's, normalised over its own
        // channels; the budget split scales them into one allocation.
        let alphas = sum.channel_alphas();
        let part_sum =
            |k: usize| -> f64 { alphas[sum.offsets()[k]..sum.offsets()[k + 1]].iter().sum() };
        assert!((part_sum(0) - 1.0).abs() < 1e-12 && (part_sum(1) - 1.0).abs() < 1e-12);
        let allocation: f64 = sum.allocation_alphas().iter().sum();
        assert!((allocation - 1.0).abs() < 1e-12, "{allocation}");
    }

    /// A sum of one part is that part: the same keys, the same allocation, and an
    /// integration that is the part's own bit for bit — grids and terms.
    #[test]
    fn a_sum_of_one_multiplicity_is_that_multiplicity() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pdf = pdf();
        let groups = part_groups("generate p p > e+ e- j\n", &model, &evaluated);
        assert_eq!(groups.len(), 1);
        let amps = bind_all(&groups[0], &evaluated);
        let alone = part(&groups[0], &amps, &evaluated, &pdf);
        let sum = MultiplicitySum::new(vec![part(&groups[0], &amps, &evaluated, &pdf)]);

        assert!(sum
            .channel_keys()
            .iter()
            .zip(alone.channel_ids().iter().zip(alone.channel_members()))
            .all(|(key, (id, members))| *key
                == if members.len() > 1 {
                    ChannelKey::MergedChannel {
                        final_state: 3,
                        group: id.group,
                        channel: id.channel,
                        pairs: members.len(),
                    }
                } else {
                    ChannelKey::GroupChannel {
                        group: id.group,
                        channel: id.channel,
                    }
                }));
        assert_eq!(sum.allocation_alphas(), alone.channel_alphas());

        let budget = Budget::Fixed {
            neval: 4_000,
            niter: 3,
        };
        let stop = StopSignal::default();
        let (ours, total, _) = sum.adapt_grids_budget(budget, BlockAllocation::ByAlpha, 7, &stop);
        let (theirs, alone_total, _) =
            alone.adapt_grids_budget(budget, BlockAllocation::ByAlpha, 7, &stop);
        assert_eq!(total.integral.to_bits(), alone_total.integral.to_bits());
        assert_eq!(total.std_dev.to_bits(), alone_total.std_dev.to_bits());
        for (a, b) in ours.iter().zip(&theirs) {
            assert_eq!(a.alpha.to_bits(), b.alpha.to_bits());
            assert_eq!(a.neval, b.neval);
            assert_eq!(a.result.integral.to_bits(), b.result.integral.to_bits());
            assert_eq!(
                bincode_bytes(&a.grid),
                bincode_bytes(&b.grid),
                "a trained grid differs"
            );
        }
    }

    /// Drell–Yan over three lepton flavours: `ta` is massive in the default
    /// Standard Model (1.777 GeV), `e` and `mu` are not, so one multiplicity
    /// holds two phase spaces.
    const MIXED_MASSES: &str =
        "define l+ = e+ mu+ ta+\ndefine l- = e- mu- ta-\ngenerate p p > l+ l-\n";

    fn mixed_mass_groups(model: &UFOModel, evaluated: &EvaluatedModel) -> MultiplicityGroups {
        let parsed = parse_proc_card(MIXED_MASSES, &ParsingOptions::default()).expect("proc card");
        multiplicity_groups(&parsed, model, evaluated, &card(), EnumerationPool::Serial)
            .expect("a card of mixed outgoing masses decomposes")
    }

    /// A multiplicity whose subprocesses differ in outgoing masses comes back as
    /// one decomposition per set of masses: every group of a part shares its
    /// masses, the parts hold every subprocess once between them, and each part
    /// holds exactly the flavours its masses admit.
    ///
    /// Handed the same subprocesses unsplit, the decomposition still refuses them:
    /// one decomposition is one phase space, since every group of it is evaluated
    /// at every point its channels draw.
    #[test]
    fn mixed_outgoing_masses_split_into_one_decomposition_per_mass_set() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let mta = evaluated.mass(model.particle_id("ta-").expect("ta-"));
        assert!(
            mta > 1.0,
            "the default Standard Model's tau is massive: {mta}"
        );

        let MultiplicityGroups { groups, vetoes, .. } = mixed_mass_groups(&model, &evaluated);
        assert_eq!(groups.len(), 2, "one part per set of outgoing masses");
        assert_eq!(vetoes.len(), 2);
        let counts: Vec<usize> = groups.iter().map(|g| g.groups().len()).collect();
        eprintln!("groups per part: {counts:?}");
        assert_eq!(
            counts,
            [2, 2],
            "up-type and down-type initial states per part"
        );
        for (part, want) in groups.iter().zip([[0.0, 0.0], [mta, mta]]) {
            for g in part.groups() {
                assert_eq!(g.final_masses(), want);
                for m in g.members() {
                    let tau = m.outgoing.iter().all(|p| p.abs() == 15);
                    let light = m.outgoing.iter().all(|p| matches!(p.abs(), 11 | 13));
                    assert!(
                        if want[0] == 0.0 { light } else { tau },
                        "{:?} in the part of masses {want:?}",
                        m.outgoing
                    );
                }
            }
        }
        let members: usize = groups
            .iter()
            .flat_map(FlavorGroups::groups)
            .map(|g| g.members().len())
            .sum();
        let enumerated = enumerate(MIXED_MASSES, &model)
            .iter()
            .filter(|s| !s.diagrams.is_empty())
            .count();
        assert_eq!(members, enumerated);

        let unsplit = split_by_multiplicity(enumerate(MIXED_MASSES, &model), &card());
        assert_eq!(unsplit.len(), 1);
        let refused = derive_flavor_groups(
            unsplit.into_iter().next().expect("one multiplicity"),
            &model,
            &evaluated,
            &card(),
        );
        assert!(
            matches!(refused, Err(ProtonError::UnequalFinalMasses { .. })),
            "an unsplit mixed-mass multiplicity must be refused"
        );
    }

    /// `W+ W-` with the `W+` to a lepton and the `W-` to jets on one line, and
    /// both to leptons on another, `l` holding `ta`. Every final state is four
    /// legs, and `u u~ > ta+ vt d u~` and `u u~ > e+ ve ta- vt~` hold the same
    /// masses, but the τ sits after the `W+` in one and after the `W-` in the
    /// other, and the light legs differ in cut class, so no pairing by content
    /// lines the two up: the same masses in different slots.
    const SLOTTED_MASSES: &str = "define l+ = e+ mu+ ta+\ndefine l- = e- mu- ta-\n\
         define vl = ve vm vt\ndefine vl~ = ve~ vm~ vt~\n\
         generate p p > w+ w-, w+ > l+ vl, w- > j j\n\
         add process p p > w+ w-, w+ > l+ vl, w- > l- vl~\n";

    /// Outgoing masses as bit patterns, in slot order and sorted.
    fn slot_and_multiset(masses: &[f64]) -> (Vec<u64>, Vec<u64>) {
        let slots: Vec<u64> = masses.iter().map(|m| m.to_bits()).collect();
        let mut sorted = slots.clone();
        sorted.sort_unstable();
        (slots, sorted)
    }

    /// Equal outgoing masses in slots the content pairing cannot line up are
    /// two phase spaces: the multiplicity comes back as one part per list of
    /// slot masses, the parts holding every enumerated subprocess exactly once
    /// and each in the enumeration's order, and each part decomposes. Two of the
    /// parts hold the same masses in different slots, and a sum over the parts
    /// accepts them as two phase spaces.
    ///
    /// Handed the whole multiplicity, the decomposition still refuses it.
    ///
    /// Blind to whether the parts integrate to the right cross sections: the
    /// split only moves subprocesses between decompositions, each of which is
    /// the one a single-part card gets; σ against MadGraph on a card of this
    /// structure is what sees the sum.
    #[test]
    fn equal_masses_in_different_slots_split_into_parts_of_their_own() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let mta = evaluated.mass(model.particle_id("ta-").expect("ta-"));
        assert!(mta > 1.0, "the default Standard Model's tau is massive");

        let enumerated: Vec<String> = enumerate(SLOTTED_MASSES, &model)
            .iter()
            .filter(|s| !s.diagrams.is_empty())
            .map(DiagramSet::label)
            .collect();
        let multiplicities = split_by_multiplicity(enumerate(SLOTTED_MASSES, &model), &card());
        assert_eq!(multiplicities.len(), 1, "every final state is four legs");
        let whole = multiplicities.into_iter().next().expect("one multiplicity");

        let parts = split_by_external_masses(whole.clone(), |s| s, &model, &evaluated, &card());
        let split: Vec<Vec<String>> = parts.iter().map(|p| labels(p)).collect();
        eprintln!(
            "parts: {:?}",
            split.iter().map(Vec::len).collect::<Vec<_>>()
        );
        let mut union: Vec<String> = split.iter().flatten().cloned().collect();
        let mut original = enumerated.clone();
        union.sort();
        original.sort();
        assert_eq!(union, original, "the parts are the enumeration, once each");
        for part in &split {
            let order: Vec<usize> = part
                .iter()
                .map(|l| enumerated.iter().position(|a| a == l).expect("enumerated"))
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        }

        let decomposed: Vec<FlavorGroups> = parts
            .into_iter()
            .map(|p| {
                derive_flavor_groups(p, &model, &evaluated, &card()).expect("a part decomposes")
            })
            .collect();
        let keys: Vec<(Vec<u64>, Vec<u64>)> = decomposed
            .iter()
            .map(|g| {
                let masses = g.groups()[0].final_masses();
                for other in g.groups() {
                    assert_eq!(other.final_masses(), masses, "one part, one list of masses");
                }
                slot_and_multiset(&masses)
            })
            .collect();
        let zero = 0.0f64.to_bits();
        let tau = mta.to_bits();
        let want = [
            vec![zero, zero, zero, zero],
            vec![tau, zero, zero, zero],
            vec![zero, zero, tau, zero],
            vec![tau, zero, tau, zero],
        ];
        let mut slots: Vec<Vec<u64>> = keys.iter().map(|(s, _)| s.clone()).collect();
        slots.sort();
        let mut want_sorted = want.to_vec();
        want_sorted.sort();
        assert_eq!(slots, want_sorted, "one part per list of slot masses");
        let one_tau: Vec<&(Vec<u64>, Vec<u64>)> = keys
            .iter()
            .filter(|(s, _)| s.iter().filter(|&&m| m == tau).count() == 1)
            .collect();
        assert_eq!(one_tau.len(), 2);
        assert_eq!(one_tau[0].1, one_tau[1].1, "the same masses");
        assert_ne!(one_tau[0].0, one_tau[1].0, "in different slots");

        let pdf = pdf();
        let amps: Vec<_> = decomposed.iter().map(|g| bind_all(g, &evaluated)).collect();
        let sum = MultiplicitySum::new(
            decomposed
                .iter()
                .zip(&amps)
                .map(|(g, a)| part(g, a, &evaluated, &pdf))
                .collect(),
        );
        assert_eq!(sum.parts().len(), 4);
        let channel_keys = sum.channel_keys();
        let distinct: std::collections::HashSet<_> =
            channel_keys.iter().map(|k| format!("{k:?}")).collect();
        assert_eq!(
            distinct.len(),
            channel_keys.len(),
            "two channels share a key"
        );

        assert!(
            matches!(
                derive_flavor_groups(whole, &model, &evaluated, &card()),
                Err(ProtonError::UnequalFinalMasses { .. })
            ),
            "the whole multiplicity is two phase spaces and more"
        );
    }

    /// `p p > z` and `p p > z j`: one multiplicity whose phase space is the
    /// one-body `δ(ŝ − M²)`, beside one with a continuous phase space.
    const ONE_BODY_AND_JET: &str = "generate p p > z\nadd process p p > z j\n";

    fn one_body_groups(
        card_text: &str,
        run_card: &RunCard,
    ) -> Result<MultiplicityGroups, DecompositionError> {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(card_text, &ParsingOptions::default()).expect("proc card");
        multiplicity_groups(
            &parsed,
            &model,
            &evaluated,
            run_card,
            EnumerationPool::Serial,
        )
    }

    /// [`card`] with a `pT` minimum on the `Z` alone.
    fn z_pt_card(pt_min: f64) -> RunCard {
        RunCard::parse(&format!(
            "  1 = lpp1\n  1 = lpp2\n  6500.0 = ebeam1\n  6500.0 = ebeam2\n\
             \x20 True = fixed_ren_scale\n  True = fixed_fac_scale1\n  True = fixed_fac_scale2\n\
             \x20 91.188 = scale\n  91.188 = dsqrt_q2fact1\n  91.188 = dsqrt_q2fact2\n\
             \x20 20.0 = ptj\n  5.0 = etaj\n  4 = maxjetflavor\n\
             \x20 {{'23': {pt_min}}} = pt_min_pdg\n"
        ))
        .expect("run card")
    }

    /// A single outgoing particle decomposes like any other final state, at the
    /// one configuration it can reach, and a card that sums it with a jet keeps
    /// both parts: `p p > z` with no cut on the `Z` contributes, so nothing is
    /// left out of the sum.
    #[test]
    fn a_single_outgoing_particle_decomposes_and_joins_the_sum() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let groups = derive_flavor_groups(
            enumerate("generate p p > z\n", &model),
            &model,
            &evaluated,
            &card(),
        )
        .expect("a 2 -> 1 decomposes");
        // Up- and down-type quarks couple to the Z differently: two groups.
        assert_eq!(groups.groups().len(), 2);
        for g in groups.groups() {
            assert_eq!(g.final_masses().len(), 1);
        }
        let MultiplicityGroups { groups, .. } =
            one_body_groups(ONE_BODY_AND_JET, &card()).expect("both parts decompose");
        let legs: Vec<usize> = groups
            .iter()
            .map(|part| part.groups()[0].final_masses().len())
            .collect();
        assert_eq!(legs, [1, 2]);
    }

    /// A massless single outgoing particle sits at `ŝ = 0`, where no density is
    /// defined, and is refused by name where no `pT` minimum on it zeroes it
    /// first.
    #[test]
    fn a_massless_single_outgoing_particle_is_refused() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let uncut = RunCard::parse("  1 = lpp1\n  1 = lpp2\n  0.0 = pta\n").expect("run card");
        match derive_flavor_groups(
            enumerate("generate u u~ > a\n", &model),
            &model,
            &evaluated,
            &uncut,
        ) {
            Err(ProtonError::MasslessOneBody { .. }) => {}
            Err(e) => panic!("refused for the wrong reason: {e}"),
            Ok(_) => panic!("a massless 2 -> 1 must be refused"),
        }
    }

    /// A `pT` minimum on the lone particle zeroes the one-body part outright —
    /// at collinear beams it has `pT = 0` exactly — so the part contributes
    /// nothing, as in MadGraph (`pt_min_pdg` on a lone `zp`), and the card keeps
    /// its other multiplicities. A card that is nothing but such a part is
    /// refused: its cross section is zero by construction.
    #[test]
    fn a_one_body_part_the_cuts_zero_is_left_out_of_the_sum() {
        let MultiplicityGroups { groups, .. } = one_body_groups(ONE_BODY_AND_JET, &z_pt_card(10.0))
            .expect("the cut-to-zero one-body part is dropped");
        assert!(!groups.is_empty());
        for part in &groups {
            for g in part.groups() {
                assert_eq!(g.final_masses().len(), 2, "only the z j part is kept");
            }
        }
        match one_body_groups("generate p p > z\n", &z_pt_card(10.0)) {
            Err(e) => assert!(e.to_string().contains("zero by construction"), "{e}"),
            Ok(_) => panic!("a card of nothing but a cut-to-zero part is refused"),
        }
        // `pT > 0` is no cut on a `pT = 0` particle only when the minimum is zero.
        let MultiplicityGroups { groups, .. } = one_body_groups(ONE_BODY_AND_JET, &z_pt_card(0.0))
            .expect("an uncut one-body part is kept");
        assert_eq!(groups.len(), 2);
    }

    /// The paths with one phase space (fixed-energy beams, decays) refuse a
    /// single outgoing particle by name: its cross section there is a `δ` in the
    /// beam energy.
    #[test]
    fn fixed_energy_refuses_a_single_outgoing_particle() {
        let model = sm_model(SMRestrict::Default);
        let sets = enumerate("generate e+ e- > z\n", &model);
        let e = refuse_one_body_final_state(&sets).expect_err("e+ e- > z is refused");
        assert!(e.contains("single outgoing particle"), "{e}");
        assert!(
            refuse_one_body_final_state(&enumerate("generate e+ e- > mu+ mu-\n", &model)).is_ok()
        );
    }

    /// A five-flavour proton with the default Standard Model's `MB = 4.7`: the
    /// `b b~` initial states sit on their own mass shell, so they come back as a
    /// decomposition of their own, apart from the massless quarks, as MadGraph
    /// gives them a `P` directory of their own.
    #[test]
    fn massive_incoming_partons_split_into_a_decomposition_of_their_own() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let mb = evaluated.mass(model.particle_id("b").expect("b"));
        assert!(mb > 4.0, "the default Standard Model's b is massive: {mb}");
        let parsed = parse_proc_card(
            "define p = g u c d s b u~ c~ d~ s~ b~\ngenerate p p > mu+ mu-\n",
            &ParsingOptions::default(),
        )
        .expect("proc card");
        let MultiplicityGroups { groups, .. } = multiplicity_groups(
            &parsed,
            &model,
            &evaluated,
            &card(),
            EnumerationPool::Serial,
        )
        .expect("a five-flavour card with a massive b decomposes");
        let masses: Vec<[f64; 2]> = groups.iter().map(FlavorGroups::initial_masses).collect();
        assert_eq!(
            masses,
            [[0.0, 0.0], [mb, mb]],
            "one part per pair of incoming masses"
        );
        for g in groups[1].groups() {
            for m in g.members() {
                assert_eq!(m.incoming.map(i32::abs), [5, 5], "{:?}", m.incoming);
            }
        }
    }

    /// Each part draws `ŝ` from its own floor: a jet-pair minimum bounds the two-jet
    /// part (`50 + 200` GeV) and leaves the parts with one jet (`50 + 20`) and none
    /// (`50`) where their own cuts put them.
    #[test]
    fn a_jet_pair_minimum_bounds_the_two_jet_part_alone() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pdf = pdf();
        let run = card_with("200.0 = mmjj\n");
        let lines = "generate u u~ > e+ e- @0\nadd process u u~ > e+ e- g @1\n\
                     add process u u~ > e+ e- g g @2\n";
        let groups: Vec<FlavorGroups> = split_by_multiplicity(enumerate(lines, &model), &run)
            .into_iter()
            .map(|sets| derive_flavor_groups(sets, &model, &evaluated, &run).expect("groups"))
            .collect();
        let amps: Vec<_> = groups.iter().map(|g| bind_all(g, &evaluated)).collect();
        let floors: Vec<f64> = groups
            .iter()
            .zip(&amps)
            .map(|(g, a)| part(g, a, &evaluated, &pdf).tau_min().sqrt() * SQRT_S_HAD)
            .collect();
        assert_eq!(floors.len(), 3);
        for (floor, expected) in floors.iter().zip([50.0, 70.0, 250.0]) {
            assert!((floor - expected).abs() < 1e-9 * expected, "{floors:?}");
        }
    }

    /// Two parts of one phase space (one multiplicity, one set of outgoing masses)
    /// are refused: the sum would integrate that phase space twice.
    #[test]
    #[should_panic(expected = "the parts are one per phase space")]
    fn a_sum_refuses_two_parts_of_one_phase_space() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pdf = pdf();
        let groups = part_groups("generate p p > e+ e-\n", &model, &evaluated);
        let amps = bind_all(&groups[0], &evaluated);
        MultiplicitySum::new(vec![
            part(&groups[0], &amps, &evaluated, &pdf),
            part(&groups[0], &amps, &evaluated, &pdf),
        ]);
    }

    /// The two phase spaces integrate as two parts of one sum, banking every
    /// channel under a key of its own, and the massive part carries the cross
    /// section one lepton flavour of the massless part does.
    ///
    /// `ta+ ta-` against `e+ e-` plus `mu+ mu-` at `m_ll > 50 GeV` is a ratio of
    /// one half up to the tau mass, under the lepton cuts all three share. A part
    /// dropped or counted twice moves the ratio to zero, a quarter or one, far
    /// outside its bound; two parts banking a channel under one key fail the key
    /// check.
    ///
    /// Blind to the tau mass itself: the ratio's error at this budget is about
    /// 0.004 and its bound `5σ + 0.002` about ±0.024, while the tau mass moves σ by
    /// about 1% (−1.15% on the dy13 default card), so an error of that size, such
    /// as the tau part read on the massless channels, passes here. The banked
    /// mixed-mass gate's known-wrong control is what sees it.
    #[test]
    fn mixed_mass_parts_integrate_to_one_flavour_each() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pdf = pdf();
        let MultiplicityGroups { groups, .. } = mixed_mass_groups(&model, &evaluated);
        let amps: Vec<_> = groups.iter().map(|g| bind_all(g, &evaluated)).collect();
        let sum = MultiplicitySum::new(
            groups
                .iter()
                .zip(&amps)
                .map(|(g, a)| part(g, a, &evaluated, &pdf))
                .collect(),
        );
        assert_eq!((sum.final_state_count(0), sum.final_state_count(1)), (2, 2));

        let keys = sum.channel_keys();
        let distinct: std::collections::HashSet<_> =
            keys.iter().map(|k| format!("{k:?}")).collect();
        assert_eq!(
            distinct.len(),
            keys.len(),
            "two channels share a key: {keys:?}"
        );

        let budget = Budget::Fixed {
            neval: 30_000,
            niter: 5,
        };
        let stop = StopSignal::default();
        let (per_channel, total, _) =
            sum.adapt_grids_budget(budget, BlockAllocation::ByAlpha, 5, &stop);
        let parts = sum.part_results(&per_channel);
        let summed: f64 = parts.iter().map(|p| p.integral).sum();
        assert!((summed / total.integral - 1.0).abs() < 1e-12);
        let (light, tau) = (&parts[0], &parts[1]);
        let ratio = tau.integral / light.integral;
        let err = ratio
            * ((tau.std_dev / tau.integral).powi(2) + (light.std_dev / light.integral).powi(2))
                .sqrt();
        eprintln!(
            "e/mu part {:.6e} ± {:.1e}, tau part {:.6e} ± {:.1e}, ratio {ratio:.5} ± {err:.5}",
            light.integral, light.std_dev, tau.integral, tau.std_dev
        );
        assert!(
            (ratio - 0.5).abs() < 5.0 * err + 0.002,
            "ratio {ratio} ± {err}"
        );
    }

    fn bincode_bytes(grid: &crate::vegas::VegasGrid) -> Vec<u8> {
        bincode::serialize(grid).expect("a grid serialises")
    }

    /// The sum's cross section is the sum of its parts' — each integrated alone,
    /// on streams of its own — and an unweighted sample drawn across every channel
    /// splits between the multiplicities as their cross sections do.
    ///
    /// Blind to an error both sides share (a part's own integrand), which the
    /// single-multiplicity gates cover; what it sees is the composition: a channel
    /// offset, a dimension or a weight crossed between parts moves one of the two
    /// comparisons by many standard deviations.
    #[test]
    fn the_sum_s_cross_section_and_sample_split_are_its_parts() {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let pdf = pdf();
        let groups = part_groups(TWO_MULTIPLICITIES, &model, &evaluated);
        let amps: Vec<_> = groups.iter().map(|g| bind_all(g, &evaluated)).collect();
        let mut sum = MultiplicitySum::new(
            groups
                .iter()
                .zip(&amps)
                .map(|(g, a)| part(g, a, &evaluated, &pdf))
                .collect(),
        );
        let adaptations = sum.adapt_alphas(11, 4_000, 2, 0.5);
        assert_eq!(adaptations.len(), 2);
        let shares = sum.budget_shares().to_vec();
        assert!(
            shares.iter().all(|&s| s > 0.0) && (shares.iter().sum::<f64>() - 1.0).abs() < 1e-12
        );

        let budget = Budget::Fixed {
            neval: 30_000,
            niter: 5,
        };
        let stop = StopSignal::default();
        let (per_channel, total, _) =
            sum.adapt_grids_budget(budget, BlockAllocation::ByAlpha, 5, &stop);
        for (c, term) in per_channel.iter().enumerate() {
            assert_eq!(term.grid.ndim(), sum.channel_grid_ndim(c));
        }
        // The banked weights are the terms' own, not the allocation's.
        assert_eq!(
            per_channel.iter().map(|c| c.alpha).collect::<Vec<_>>(),
            sum.channel_alphas()
        );
        let parts = sum.part_results(&per_channel);
        let summed: f64 = parts.iter().map(|p| p.integral).sum();
        assert!((summed / total.integral - 1.0).abs() < 1e-12);

        for (k, (p, from_sum)) in sum.parts().iter().zip(&parts).enumerate() {
            let (_, alone, _) =
                p.adapt_grids_budget(budget, BlockAllocation::ByAlpha, 99 + k as u64, &stop);
            let pull = (from_sum.integral - alone.integral)
                / (from_sum.std_dev.powi(2) + alone.std_dev.powi(2)).sqrt();
            eprintln!(
                "part {k}: {:.6e} ± {:.1e} in the sum, {:.6e} ± {:.1e} alone (pull {pull:+.2})",
                from_sum.integral, from_sum.std_dev, alone.integral, alone.std_dev
            );
            assert!(pull.abs() < 5.0, "part {k}: pull {pull}");
        }

        let grids: Vec<_> = per_channel.iter().map(|c| c.grid.clone()).collect();
        let mut unweighter =
            Unweighter::scan_with(&sum, grids.iter().map(|g| (g, 1_500)), 3, MaxRule::Extremum);
        let mut rng = ChaCha8Rng::seed_from_u64(17);
        let n = 4_000;
        let mut weight = [0.0f64; 2];
        for _ in 0..n {
            let point = unweighter
                .next_event(&sum, &mut rng, 1_000_000)
                .expect("an event");
            let (k, _) = sum.locate(point.channel);
            assert_eq!(
                point.u.len(),
                sum.channel_grid_ndim(point.channel) + sum.scale_draw_ndim()
            );
            weight[k] += point.weight;
        }
        let f = weight[0] / (weight[0] + weight[1]);
        let expected = parts[0].integral / total.integral;
        let sd = (expected * (1.0 - expected) / n as f64).sqrt();
        eprintln!("multiplicity 2 carries {f:.4} of the sample, {expected:.4} of σ (sd {sd:.4})");
        assert!(
            (f - expected).abs() < 5.0 * sd,
            "sample share {f} against {expected} ± {sd}"
        );
    }
}

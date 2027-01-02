//! Decay-chain enumeration by stitching: `p p > t t~, (t > w+ b, w+ > e+ ve), t~ > w- b~`.
//!
//! MadGraph generates the core and each decay as separate amplitudes
//! (`DecayChainAmplitude`, `diagram_generation.py:1337`) and joins them into one matrix
//! element per combination of decays (`HelasDecayChainProcess.combine_decay_chain_processes`,
//! `helas_objects.py:5427`). Here the core and each decay are enumerated on their own —
//! every decay a `1 → n` process with its own lowest-order search, recursively for a
//! decay with decays of its own — and each decay's diagrams are glued onto the matching
//! final-state leg of each core diagram. The leg becomes a propagator, flagged
//! [`OnShell::Forced`], from the core vertex it attached to into the decay vertex the
//! decaying particle entered, and the decay's products take the leg's place in the final
//! state, in the decay's order (`Process.get_legs_with_decays`, `base_objects.py:3667`).
//!
//! **Which decay goes to which leg** follows `combine_decay_chain_processes`, per core
//! subprocess, over its final-state legs that some decay applies to:
//!
//! - as many such legs as decays, each decay applying to the leg at its position: decay
//!   `i` to leg `i`;
//! - otherwise, as many legs as decays, each decay one concrete process, and the same
//!   particles on both sides: the decays of each particle to its legs, in order;
//! - otherwise every combination, with repetition, of all the decays of each particle
//!   over its legs, an unordered combination once (`z z, z > l+ l-` gives `ee ee`,
//!   `ee μμ`, `μμ μμ`).
//!
//! **A decay whose particle the process one level up does not have** is dropped first, with
//! its own decays and a warning, as MadGraph drops it ([`drop_absent`]): in
//! `p p > t t~, t > w+ b, w+ > e+ ve` the W stays undecayed.
//!
//! **Identical particles from different decays** are where this differs from MadGraph by
//! design. MadGraph keeps each decay's products on the legs it put them on and divides by
//! a factor for identical decay chains (`identical_decay_chain_factor`,
//! `helas_objects.py:4581`), dropping the interference between assignments
//! (`e+ e- > z z, z > e+ e-`: two diagrams, factor 2). Here the stitched diagrams are
//! closed under every permutation of identical final-state particles, as the diagrams of
//! the undecayed final state are (four diagrams, and the usual 2!·2! for the identical
//! final state), so a stitched set is exactly the diagrams of the full final state in
//! which every chain resonance is an s-channel line with its stated products.
//!
//! A permutation can reach a graph already stitched with only the lines on a vertex's
//! slots of one particle exchanged: in `h > z z, z > e+ e-, z > e+ e-`, moving both
//! electrons and both positrons between the decays rebuilds the same diagram with the two
//! `Z` lines swapped between the `h Z Z` vertex's two `Z` slots. That is one Feynman
//! diagram — the vertex's rule is symmetric under exchanging its identical bosons, or the
//! two ends of one Majorana bilinear — so each graph is kept once by a key that orders
//! such lines ([`slot_symmetric_key`]); kept twice, it would double the amplitude and
//! quadruple |M|².
//!
//! **One subprocess from two decay assignments** follows MadGraph.
//! `g g > z j j, z > j j` reaches `g g > u u~ c c~` as Z → cc̄ on the uū core and as
//! Z → uū on the cc̄ core. MadGraph combines each core matrix element with each decay
//! assignment separately, so the two land in different matrix elements, or as two PDF
//! terms of one where their tags agree, and the cross section is the incoherent sum
//! `|M_a|²Θ_a + |M_b|²Θ_b`. Here they are two [`DiagramSet`]s with the same particles,
//! each with its own forced lines, and so its own windows and, under `cut_decays = F`,
//! its own cut legs. Their interference is not kept: it measures 10⁻³ of the cross
//! section or less, inside the narrow-width approximation's own accuracy, while one coherent set
//! would need a cut rule for legs that are decay products in one assignment and core
//! particles in the other. Identical particles are different: there every pairing is one
//! set, since every pairing cuts the same particles.
//!
//! **What is rebuilt from the graph.** A stitched diagram's propagator momenta
//! ([`Diagram::tree_momentum`]), the direction each of its fermion lines is read in
//! ([`Diagram::orient_fermion_lines`]) and its sign (the fermion-pairing parity times the
//! line sign) are recomputed from the stitched graph, not combined from the parts: all are
//! functions of the whole graph (the momentum representative drops the last external leg,
//! the orientation of a line without a fermion-number arrow and the pairing parity read
//! the global leg order), and all reproduce the enumeration on every diagram it produces.

use std::collections::{BTreeSet, HashMap, HashSet};

use itertools::Itertools;
use tracing::{debug, info, warn};

use super::check::{AmplitudeOrder, SupportedProcess};
use super::diagram::{
    CanonicalDiagram, ChainNode, DecayOrigin, Diagram, Leg, LegIdx, OnShell, Prop, PropIdx, Ray,
    VtxIdx,
};
use super::LineLists;
use super::{generate_from_process, DiagramError, DiagramSet, LinePosition, ProcessRole};
use crate::onshell::{final_side_legs, marked_lines};
use crate::ufo::particles::ParticleId;
use crate::ufo::weighted::order_weight;
use crate::ufo::UFOModel;

/// Enumerate a decay-chain process by stitching: one [`DiagramSet`] per core subprocess
/// and combination of decays, its final state with each decayed particle replaced by its
/// products.
pub(super) fn generate_chain(
    process: &SupportedProcess,
    model: &UFOModel,
    position: LinePosition,
) -> Result<Vec<DiagramSet>, DiagramError> {
    let sets = chain_sets(process, ChainNode(0), model, position, &mut Merges(None))?;
    Ok(sets.into_iter().map(|s| s.set).collect())
}

/// [`generate_chain`], together with every stitched diagram that was dropped as a
/// second way to reach one already kept.
#[cfg(test)]
pub(crate) fn generate_chain_with_merges(
    process: &SupportedProcess,
    model: &UFOModel,
) -> Result<(Vec<DiagramSet>, Vec<Merge>), DiagramError> {
    let mut dropped = Vec::new();
    let mut collect = |particles_in: &[String],
                       particles_out: &[String],
                       polarizations: &[Option<Vec<i32>>],
                       kept: &Diagram,
                       merged: &Diagram| {
        dropped.push(Merge {
            particles_in: particles_in.to_vec(),
            particles_out: particles_out.to_vec(),
            polarizations: polarizations.to_vec(),
            kept: kept.clone(),
            merged: merged.clone(),
        });
    };
    let position = LinePosition {
        line: 1,
        lines: 1,
        diagrams_before: 0,
        pool: super::EnumerationPool::Serial,
    };
    let sets = chain_sets(
        process,
        ChainNode(0),
        model,
        position,
        &mut Merges(Some(&mut collect)),
    )?;
    Ok((sets.into_iter().map(|s| s.set).collect(), dropped))
}

/// A stitched diagram dropped because its graph is one already kept, with the
/// subprocess both belong to.
#[cfg(test)]
pub(crate) struct Merge {
    pub(crate) particles_in: Vec<String>,
    pub(crate) particles_out: Vec<String>,
    pub(crate) polarizations: Vec<Option<Vec<i32>>>,
    pub(crate) kept: Diagram,
    pub(crate) merged: Diagram,
}

/// Told of each stitched diagram dropped as a second way to reach one already kept:
/// the subprocess's incoming particles, outgoing particles and polarizations, then the
/// kept diagram and the dropped one.
type OnMerge<'a> = dyn FnMut(&[String], &[String], &[Option<Vec<i32>>], &Diagram, &Diagram) + 'a;

/// Where dropped stitched diagrams are reported, when anything asks for them.
struct Merges<'a>(Option<&'a mut OnMerge<'a>>);

impl Merges<'_> {
    fn record(
        &mut self,
        core: &DiagramSet,
        particles_out: &[String],
        polarizations: &[Option<Vec<i32>>],
        kept: &Diagram,
        merged: &Diagram,
    ) {
        if let Some(on_merge) = &mut self.0 {
            on_merge(
                &core.particles_in,
                particles_out,
                polarizations,
                kept,
                merged,
            );
        }
    }
}

/// One stitched subprocess, with what identifies its decays among the others.
struct ChainSet {
    set: DiagramSet,
    /// The concrete process with its decays, as MadGraph's `Process` equality tells two
    /// decay processes apart: the particles and the definition they came from, without
    /// its `$` lists.
    key: String,
    /// The `$` lists of the definitions in `key`, its own and its decays'.
    vetoes: String,
}

/// The number of chain nodes in `process`'s tree, itself included.
fn node_count(process: &SupportedProcess) -> usize {
    1 + process.decays.iter().map(node_count).sum::<usize>()
}

/// The stitched subprocesses of `process`, whose chain node is `node`.
fn chain_sets(
    process: &SupportedProcess,
    node: ChainNode,
    model: &UFOModel,
    position: LinePosition,
    merges: &mut Merges,
) -> Result<Vec<ChainSet>, DiagramError> {
    let refuse = |reason: String| DiagramError::DecayChain {
        process: process.to_string(),
        reason,
    };
    let core_process = SupportedProcess {
        decays: Vec::new(),
        ..process.clone()
    };
    // Only the chain's own core can be a top-level one-particle process.
    let role = if node.0 == 0 {
        ProcessRole::TopLevel
    } else {
        ProcessRole::ChainDecay
    };
    let core_sets: Vec<DiagramSet> = generate_from_process(&core_process, model, role, position)?
        .into_iter()
        .filter(|s| !s.diagrams.is_empty())
        .collect();
    // A core without diagrams has nothing to decay: the caller reports the empty line.
    if core_sets.is_empty() {
        return Ok(Vec::new());
    }
    if process.decays.is_empty() {
        return Ok(undecayed(core_sets, core_process));
    }

    // Each decay, with the chain node it is: numbered in the order written, a decay's own
    // decays straight after it.
    let mut elements: Vec<(ChainNode, Vec<ChainSet>)> = Vec::new();
    let mut next = node.0 + 1;
    for decay in &process.decays {
        if decay.initial.len() != 1 {
            return Err(DiagramError::NotADecay {
                process: decay.to_string(),
                n_in: decay.initial.len(),
            });
        }
        let sets = chain_sets(decay, ChainNode(next), model, position, merges)?;
        if sets.is_empty() {
            return Err(DiagramError::NoDiagrams {
                process: decay.to_string(),
            });
        }
        elements.push((ChainNode(next), sets));
        next += node_count(decay);
    }
    let lists = LineLists::rooted_at(process, node, model)?;
    drop_absent(process, &core_sets, &mut elements);
    let initial_of = |c: &ChainSet| c.set.particles_in[0].clone();
    let is_ids: Vec<Vec<String>> = elements
        .iter()
        .map(|(_, sets)| sets.iter().map(initial_of).collect())
        .collect();
    let decaying: HashSet<&String> = is_ids.iter().flatten().collect();
    if !core_sets
        .iter()
        .flat_map(|s| &s.particles_out)
        .any(|p| decaying.contains(p))
    {
        return Ok(undecayed(core_sets, core_process));
    }

    let mut out = Vec::new();
    for core in &core_sets {
        let fs: Vec<(usize, &String)> = core
            .particles_out
            .iter()
            .enumerate()
            .filter(|(_, p)| decaying.contains(p))
            .collect();
        if fs.is_empty() {
            return Err(refuse(format!(
                "no decay applies to the subprocess {} > {}; MadGraph would keep it undecayed, \
                 beside decayed subprocesses of another multiplicity",
                core.particles_in.join(" "),
                core.particles_out.join(" ")
            )));
        }
        for assignment in assignments(&fs, &elements, &is_ids).map_err(refuse)? {
            let mut set =
                stitch_set(core, &assignment, node, &lists, model, merges).map_err(refuse)?;
            set.vetoes = format!("{} [{}]", own_veto(process), set.vetoes);
            out.push(set);
        }
    }

    if !process.chain_orders.is_empty() {
        for s in &mut out {
            s.set
                .diagrams
                .retain(|d| within_orders(d, &process.chain_orders, model));
        }
    }

    let n_out = out[0].set.particles_out.len();
    if let Some(other) = out.iter().find(|s| s.set.particles_out.len() != n_out) {
        return Err(refuse(format!(
            "its decays give final states of {n_out} and of {} particles, which only make \
             sense merged",
            other.set.particles_out.len()
        )));
    }
    // Each (core, assignment) is stitched once, so two sets of one subprocess are two
    // different decay assignments: MadGraph's two combined matrix elements (or two PDF
    // terms of one), summed incoherently, each with its own windows and cuts.
    debug_assert!(
        out.iter().map(|s| &s.key).all_unique(),
        "one (core, assignment) stitched twice"
    );
    if node.0 == 0 {
        let mut assignments_of: HashMap<(Vec<&String>, Vec<&String>), usize> = HashMap::new();
        for s in out.iter().filter(|s| !s.set.diagrams.is_empty()) {
            let key = (
                s.set.particles_in.iter().sorted().collect(),
                s.set.particles_out.iter().sorted().collect(),
            );
            *assignments_of.entry(key).or_default() += 1;
        }
        let shared = assignments_of.values().filter(|&&n| n > 1).count();
        if shared > 0 {
            info!(
                "{shared} subprocess{} of '{process}' {} reached by more than one decay \
                 assignment; each assignment is its own subprocess and they are summed \
                 incoherently, as MadGraph does",
                if shared == 1 { "" } else { "es" },
                if shared == 1 { "is" } else { "are" },
            );
        }
    }
    Ok(out)
}

/// The `$` list written on `process` itself.
fn own_veto(process: &SupportedProcess) -> String {
    let names = process.forbidden_onshell_s_channels.iter().sorted();
    format!("$ {}", names.dedup().join(" "))
}

/// The lines of `diagram` that `lists` veto, each as its particle and the outgoing legs
/// it carries.
fn vetoed_lines(
    diagram: &Diagram,
    lists: &LineLists,
    model: &UFOModel,
) -> BTreeSet<(Vec<usize>, ParticleId)> {
    marked_lines(diagram, lists, model)
        .map(|p| {
            let mut legs = final_side_legs(&p.momentum, diagram.n_in);
            legs.sort_unstable();
            (legs, p.particle)
        })
        .collect()
}

/// The subprocesses of a process none of whose final-state particles decays.
fn undecayed(core_sets: Vec<DiagramSet>, process: SupportedProcess) -> Vec<ChainSet> {
    // MadGraph's identity leaves the `$` list out: `Process.__eq__` compares the number
    // and the legs (`base_objects.py:3795`).
    let vetoes = own_veto(&process);
    let process = SupportedProcess {
        forbidden_onshell_s_channels: Vec::new(),
        ..process
    };
    core_sets
        .into_iter()
        .map(|set| ChainSet {
            key: format!(
                "{} > {} [{process}]",
                set.particles_in.join(" "),
                set.particles_out.join(" ")
            ),
            vetoes: vetoes.clone(),
            set,
        })
        .collect()
}

/// Drop from `elements`, the concrete decays of each of `process`'s decays, those whose
/// particle is an external leg of no core subprocess, with a warning, as MadGraph does
/// (`diagram_generation.py:1396`–`1431`): one particle of a label at a time, a decay with
/// its own decays, and before the decays are assigned to legs.
///
/// MadGraph counts the incoming legs too. A decay of a particle only they hold is kept,
/// decays nothing, and still counts in [`assignments`]; MadGraph says nothing about it,
/// this warns.
fn drop_absent(
    process: &SupportedProcess,
    core_sets: &[DiagramSet],
    elements: &mut Vec<(ChainNode, Vec<ChainSet>)>,
) {
    let outgoing: HashSet<&String> = core_sets.iter().flat_map(|s| &s.particles_out).collect();
    let incoming: HashSet<&String> = core_sets.iter().flat_map(|s| &s.particles_in).collect();
    // Per decay: the particles of it that decay nothing, and what it decays into.
    let unused: Vec<Vec<String>> = elements
        .iter()
        .map(|(_, sets)| {
            sets.iter()
                .map(|s| &s.set.particles_in[0])
                .filter(|p| !outgoing.contains(p))
                .unique()
                .cloned()
                .collect()
        })
        .collect();
    let products: Vec<HashSet<String>> = elements
        .iter()
        .map(|(_, sets)| {
            sets.iter()
                .flat_map(|s| &s.set.particles_out)
                .cloned()
                .collect()
        })
        .collect();
    for (k, particles) in unused.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
        let parent = (0..products.len())
            .find(|&j| j != k && particles.iter().any(|p| products[j].contains(p)));
        let fix = parent.map_or_else(String::new, |j| {
            format!(
                "; to decay the {} of '{}', nest the decay in its parentheses: ({}, {})",
                particles.iter().join(", "),
                process.decays[j],
                process.decays[j],
                parenthesised(&process.decays[k]),
            )
        });
        warn!(
            "the decay '{}' in '{process}' is dropped for {}: no final state of '{}' has {}. \
             MadGraph {}, and the cross section is the one without it{fix}",
            process.decays[k],
            particles.iter().join(", "),
            SupportedProcess {
                decays: Vec::new(),
                chain_orders: Vec::new(),
                ..process.clone()
            },
            if particles.len() == 1 { "it" } else { "them" },
            if particles.iter().all(|p| incoming.contains(p)) {
                "ignores it too, without saying so"
            } else {
                "drops it too"
            },
        );
    }
    elements.retain_mut(|(_, sets)| {
        sets.retain(|s| {
            let p = &s.set.particles_in[0];
            outgoing.contains(p) || incoming.contains(p)
        });
        !sets.is_empty()
    });
}

/// The decays of `process` that no diagram of `sets`, its enumeration, holds, each with
/// its own decays: the ones [`drop_absent`] found nothing to decay for, whole.
pub(super) fn dropped_decays<'a>(
    process: &'a SupportedProcess,
    sets: &[DiagramSet],
) -> Vec<&'a SupportedProcess> {
    fn walk<'a>(
        process: &'a SupportedProcess,
        node: usize,
        used: &HashSet<usize>,
        out: &mut Vec<&'a SupportedProcess>,
    ) {
        let mut next = node + 1;
        for decay in &process.decays {
            if used.contains(&next) {
                walk(decay, next, used, out);
            } else {
                out.push(decay);
            }
            next += node_count(decay);
        }
    }
    let used: HashSet<usize> = sets
        .iter()
        .flat_map(|s| &s.diagrams)
        .flat_map(|d| &d.provenance.decays)
        .map(|o| o.node.0)
        .collect();
    let mut out = Vec::new();
    walk(process, 0, &used, &mut out);
    out
}

/// A decay as it is written inside a decay chain: in parentheses when it has decays of
/// its own.
fn parenthesised(decay: &SupportedProcess) -> String {
    if decay.decays.is_empty() {
        decay.to_string()
    } else {
        format!("({decay})")
    }
}

/// Whether a stitched diagram's coupling orders — the sum over its vertices, and
/// `WEIGHTED` as the model's hierarchy weighs them — stay within a decay chain's
/// overall orders. MadGraph removes a combined diagram exceeding any of them
/// (`HelasMatrixElement.insert_decay_chains`, `helas_objects.py:3986`).
fn within_orders(diagram: &Diagram, bounds: &[AmplitudeOrder], model: &UFOModel) -> bool {
    let orders = diagram.coupling_orders(model);
    let weighted = order_weight(&orders, &model.order_hierarchy);
    bounds.iter().all(|b| {
        let have = if b.name == "WEIGHTED" {
            weighted
        } else {
            orders.get(&b.name).copied().unwrap_or(0)
        };
        have <= b.value
    })
}

/// One assignment of decays to decaying legs: `(final-state position, node, decay)` per leg.
type Assignment<'a> = Vec<(usize, ChainNode, &'a ChainSet)>;

/// Every assignment of decays to the decaying final-state legs `fs` (position in the
/// final state, particle) of one core subprocess, per `combine_decay_chain_processes`
/// (`helas_objects.py:5510`–`5566`): a list of `(position, node, decay)`. Refused where
/// MadGraph takes two combinations for one although their `$` lists differ: it keeps the
/// veto of whichever it meets first.
fn assignments<'a>(
    fs: &[(usize, &String)],
    elements: &'a [(ChainNode, Vec<ChainSet>)],
    is_ids: &[Vec<String>],
) -> Result<Vec<Assignment<'a>>, String> {
    let fs_ids: Vec<&String> = fs.iter().map(|(_, p)| *p).collect();
    let in_order =
        fs.len() == elements.len() && fs_ids.iter().zip(is_ids).all(|(id, ids)| ids.contains(*id));
    let reordered = fs.len() == elements.len()
        && is_ids.iter().all(|ids| ids.len() == 1)
        && fs_ids.iter().copied().sorted().collect::<Vec<_>>()
            == is_ids
                .iter()
                .map(|ids| &ids[0])
                .sorted()
                .collect::<Vec<_>>();

    let of = |index: usize, id: &String| -> Vec<(ChainNode, &'a ChainSet)> {
        let (node, sets) = &elements[index];
        sets.iter()
            .filter(|s| &s.set.particles_in[0] == id)
            .map(|s| (*node, s))
            .collect()
    };

    // Per particle: every combination of decays over its legs, as (position, node, decay).
    let mut decay_lists: Vec<Vec<Assignment<'a>>> = Vec::new();
    for fs_id in fs_ids.iter().copied().unique() {
        let positions: Vec<usize> = fs
            .iter()
            .filter(|(_, p)| *p == fs_id)
            .map(|(i, _)| *i)
            .collect();
        let mut chains: Vec<Vec<(ChainNode, &'a ChainSet)>> = Vec::new();
        if in_order {
            for (index, (_, p)) in fs.iter().enumerate() {
                if *p == fs_id {
                    chains.push(of(index, fs_id));
                }
            }
        } else if reordered {
            for index in 0..elements.len() {
                let out = of(index, fs_id);
                if !out.is_empty() {
                    chains.push(out);
                }
            }
        }
        if fs.len() != elements.len() || chains.is_empty() || chains[0].is_empty() {
            let chain: Vec<(ChainNode, &'a ChainSet)> =
                (0..elements.len()).flat_map(|i| of(i, fs_id)).collect();
            chains = vec![chain; positions.len()];
        }
        let mut used: HashMap<Vec<&str>, Vec<(&str, &str)>> = HashMap::new();
        let mut list = Vec::new();
        for product in chains.into_iter().multi_cartesian_product() {
            let unordered: Vec<&str> = product
                .iter()
                .map(|(_, s)| s.key.as_str())
                .sorted()
                .collect();
            let vetoes: Vec<(&str, &str)> = product
                .iter()
                .map(|(_, s)| (s.key.as_str(), s.vetoes.as_str()))
                .sorted()
                .collect();
            if let Some(first) = used.get(&unordered) {
                if *first != vetoes {
                    return Err(format!(
                        "two decays of {fs_id} to the same particles have different '$' lists \
                         and no leg of their own; MadGraph takes them for one decay and drops \
                         one of the lists. Give both the same '$' list"
                    ));
                }
                continue;
            }
            used.insert(unordered, vetoes);
            list.push(
                positions
                    .iter()
                    .zip(product)
                    .map(|(&pos, (node, set))| (pos, node, set))
                    .collect(),
            );
        }
        decay_lists.push(list);
    }
    Ok(decay_lists
        .into_iter()
        .multi_cartesian_product()
        .map(|parts| {
            let mut all: Vec<(usize, ChainNode, &ChainSet)> = parts.into_iter().flatten().collect();
            all.sort_by_key(|(pos, _, _)| *pos);
            all
        })
        .collect())
}

/// One core subprocess with one decay per decaying leg: every core diagram glued to every
/// combination of the decays' diagrams, closed under permutations of identical final-state
/// particles, each diagram once.
fn stitch_set(
    core: &DiagramSet,
    assignment: &[(usize, ChainNode, &ChainSet)],
    node: ChainNode,
    lists: &LineLists,
    model: &UFOModel,
    merges: &mut Merges,
) -> Result<ChainSet, String> {
    let n_in = core.particles_in.len();

    // The final state with every decayed particle replaced by its products, each with its
    // polarization, and which block each final-state position belongs to: 0 for a core
    // leg, `i + 1` for the products of the `i`-th decay.
    let mut particles_out = Vec::new();
    let mut polarizations = core.polarizations[..n_in].to_vec();
    let mut block = Vec::new();
    for (pos, name) in core.particles_out.iter().enumerate() {
        match assignment.iter().position(|a| a.0 == pos) {
            Some(index) => {
                let decay = &assignment[index].2.set;
                for (product, pol) in decay.particles_out.iter().zip(&decay.polarizations[1..]) {
                    particles_out.push(product.clone());
                    polarizations.push(pol.clone());
                    block.push(index + 1);
                }
            }
            None => {
                particles_out.push(name.clone());
                polarizations.push(core.polarizations[n_in + pos].clone());
                block.push(0);
            }
        }
    }
    // Particles are identical only with the same polarization.
    let species: Vec<String> = particles_out
        .iter()
        .zip(&polarizations[n_in..])
        .map(|(name, pol)| format!("{name}{pol:?}"))
        .collect();
    let permutations = block_permutations(&species, &block);

    let decay_diagrams: Vec<&[Diagram]> = assignment
        .iter()
        .map(|(_, _, s)| s.set.diagrams.as_slice())
        .collect();
    let mut diagrams = Vec::new();
    // Each graph once. Two ways to reach one graph must agree on its sign, which is a
    // property of the graph; they can disagree on which of its lines is forced on shell
    // only where the core itself holds a line that could be the resonance, with the
    // identical products — then no one line is the decay's.
    let mut seen: HashMap<CanonicalDiagram, (usize, i8, CanonicalDiagram)> = HashMap::new();
    let tuples: Vec<Vec<&Diagram>> = decay_diagrams
        .iter()
        .map(|d| d.iter())
        .multi_cartesian_product()
        .collect();
    for core_diagram in &core.diagrams {
        for tuple in &tuples {
            let parts: Vec<(usize, ChainNode, &Diagram)> = assignment
                .iter()
                .zip(tuple)
                .map(|(&(pos, node, _), &d)| (n_in + pos, node, d))
                .collect();
            let glued = glue(core_diagram, &parts);
            for permutation in &permutations {
                let d = relabelled(&glued, permutation, n_in, model);
                let mut unsigned = d.clone();
                unsigned.sign = 1;
                let flagged = slot_symmetric_key(&unsigned, model);
                for p in &mut unsigned.props {
                    p.onshell = OnShell::Free;
                }
                let graph = slot_symmetric_key(&unsigned, model);
                match seen.get(&graph) {
                    None => {
                        seen.insert(graph, (diagrams.len(), d.sign, flagged));
                        diagrams.push(d);
                    }
                    Some((kept, sign, first)) => {
                        if *sign != d.sign {
                            return Err(opposite_signs_refusal(core, &particles_out));
                        }
                        if *first != flagged {
                            return Err(format!(
                                "in {} > {}, one diagram holds two lines either of which is the \
                                 decay's resonance with its products, identical particles \
                                 between the decay and the rest of the process; which of \
                                 them is on shell is ambiguous",
                                core.particles_in.join(" "),
                                particles_out.join(" ")
                            ));
                        }
                        // The forced lines agree, but which decay each belongs to can
                        // still differ: two decays of one particle that trade all their
                        // products, and with them the lines their `$` lists mark.
                        if !lists.is_empty()
                            && vetoed_lines(&diagrams[*kept], lists, model)
                                != vetoed_lines(&d, lists, model)
                        {
                            return Err(format!(
                                "in {} > {}, two decays of one particle give the same \
                                 products under different '$' lists; exchanging those \
                                 identical particles leaves one diagram with two sets of \
                                 vetoed lines. Give both decays the same '$' list",
                                core.particles_in.join(" "),
                                particles_out.join(" ")
                            ));
                        }
                        merges.record(core, &particles_out, &polarizations, &diagrams[*kept], &d);
                    }
                }
            }
        }
    }

    let subprocess = format!(
        "{} > {}",
        core.particles_in.join(" "),
        particles_out.join(" ")
    );
    let decays = assignment.iter().map(|(_, _, s)| s.key.as_str()).join(", ");
    let unpermuted = core.diagrams.len() * tuples.len();
    if node.0 == 0 {
        info!(
            "{} diagrams for {subprocess} ({} > {} with {decays})",
            diagrams.len(),
            core.particles_in.join(" "),
            core.particles_out.join(" ")
        );
    }
    debug!(
        "{subprocess}: {unpermuted} glued diagrams, {} after permuting identical particles \
         between decays ({} permutations)",
        diagrams.len(),
        permutations.len()
    );
    Ok(ChainSet {
        key: format!(
            "{} > {} [{}]",
            core.particles_in.join(" "),
            core.particles_out.join(" "),
            decays
        ),
        vetoes: assignment
            .iter()
            .map(|(_, _, s)| s.vetoes.as_str())
            .join(", "),
        set: DiagramSet {
            particles_in: core.particles_in.clone(),
            particles_out,
            polarizations,
            diagrams,
            mirrored: core.mirrored,
            squared_orders: core.squared_orders.clone(),
            madgraph_symmetry: None,
        },
    })
}

/// The refusal for one stitched graph reached by two routes whose signs differ: the sign is
/// a property of the graph, so no single amplitude can be assigned to it.
fn opposite_signs_refusal(core: &DiagramSet, particles_out: &[String]) -> String {
    format!(
        "in {} > {}, one stitched diagram is reached by two routes with opposite signs; \
         its amplitude sign is ambiguous",
        core.particles_in.join(" "),
        particles_out.join(" ")
    )
}

/// `core` with each `(leg, node, decay)` glued in: the core's leg `leg` and the decay's
/// incoming leg become one propagator, flagged forced on shell, from the core vertex to the
/// decay vertex; the decay's products take the leg's place in the final state.
///
/// Momenta and sign are left for [`relabelled`] to rebuild.
fn glue(core: &Diagram, parts: &[(usize, ChainNode, &Diagram)]) -> Diagram {
    let n_in = core.n_in;
    // New index of every core leg that stays, and of every decay's products.
    let mut core_leg = vec![None; core.legs.len()];
    let mut product_leg: Vec<Vec<LegIdx>> = vec![Vec::new(); parts.len()];
    let mut legs: Vec<Leg> = Vec::new();
    for (k, leg) in core.legs.iter().enumerate() {
        match parts.iter().position(|(at, _, _)| *at == k) {
            Some(i) => {
                let decay = parts[i].2;
                for product in &decay.legs[decay.n_in..] {
                    let idx = LegIdx(legs.len());
                    product_leg[i].push(idx);
                    legs.push(Leg {
                        leg_idx: idx,
                        incoming: false,
                        ..product.clone()
                    });
                }
            }
            None => {
                let idx = LegIdx(legs.len());
                core_leg[k] = Some(idx);
                legs.push(Leg {
                    leg_idx: idx,
                    incoming: k < n_in,
                    ..leg.clone()
                });
            }
        }
    }

    let n_ext = legs.len();
    let placeholder = vec![0i8; n_ext];
    let n_core_props = core.props.len();
    let n_decay_props: usize = parts.iter().map(|(_, _, d)| d.props.len()).sum();
    let glue_prop = |i: usize| PropIdx(n_core_props + n_decay_props + i);

    let mut props: Vec<Prop> = core
        .props
        .iter()
        .map(|p| Prop {
            momentum: placeholder.clone(),
            ..p.clone()
        })
        .collect();
    let mut vertices: Vec<super::diagram::Vertex> = core
        .vertices
        .iter()
        .map(|v| super::diagram::Vertex {
            rays: v
                .rays
                .iter()
                .map(|&ray| match ray {
                    Ray::Leg(k) => match parts.iter().position(|(at, _, _)| *at == k.0) {
                        Some(i) => Ray::Prop {
                            prop: glue_prop(i),
                            end: 0,
                        },
                        None => Ray::Leg(core_leg[k.0].expect("a kept core leg")),
                    },
                    ray => ray,
                })
                .collect(),
            ..v.clone()
        })
        .collect();

    let mut provenance = core.provenance.clone();
    let mut glue_ends = Vec::with_capacity(parts.len());
    for (i, &(at, node, decay)) in parts.iter().enumerate() {
        let vertex_offset = vertices.len();
        let prop_offset = props.len();
        let shift = |(v, s): (VtxIdx, super::diagram::RaySlot)| (VtxIdx(v.0 + vertex_offset), s);
        props.extend(decay.props.iter().map(|p| Prop {
            endpoints: p.endpoints.map(shift),
            momentum: placeholder.clone(),
            ..p.clone()
        }));
        vertices.extend(decay.vertices.iter().map(|v| {
            super::diagram::Vertex {
                rays: v
                    .rays
                    .iter()
                    .map(|&ray| match ray {
                        Ray::Leg(LegIdx(0)) => Ray::Prop {
                            prop: glue_prop(i),
                            end: 1,
                        },
                        Ray::Leg(LegIdx(l)) => Ray::Leg(product_leg[i][l - decay.n_in]),
                        Ray::Prop { prop, end } => Ray::Prop {
                            prop: PropIdx(prop.0 + prop_offset),
                            end,
                        },
                    })
                    .collect(),
                ..v.clone()
            }
        }));
        // A product's bit in the stitched final state, from its outgoing position
        // in the decay.
        let bit = |j: usize| 1u64 << (product_leg[i][j].0 - n_in);
        provenance.decays.push(DecayOrigin {
            node,
            prop: glue_prop(i),
            layout: (0..product_leg[i].len()).fold(0u64, |m, j| m | bit(j)),
        });
        provenance
            .decays
            .extend(decay.provenance.decays.iter().map(|o| {
                DecayOrigin {
                    node: o.node,
                    prop: PropIdx(o.prop.0 + prop_offset),
                    layout: (0..product_leg[i].len())
                        .filter(|&j| o.layout >> j & 1 == 1)
                        .fold(0u64, |m, j| m | bit(j)),
                }
            }));
        let core_end = core.leg_attachment(LegIdx(at));
        let (decay_vertex, decay_slot) = decay.leg_attachment(LegIdx(0));
        glue_ends.push((
            decay.legs[0].particle,
            [
                core_end,
                (VtxIdx(decay_vertex.0 + vertex_offset), decay_slot),
            ],
        ));
    }
    for (particle, endpoints) in glue_ends {
        props.push(Prop {
            particle,
            endpoints,
            momentum: placeholder.clone(),
            onshell: OnShell::Forced,
        });
    }
    provenance.decays.sort_by_key(|o| o.node);

    Diagram {
        legs,
        props,
        vertices,
        sign: 1,
        symmetry_factor: core.symmetry_factor
            * parts
                .iter()
                .map(|(_, _, d)| d.symmetry_factor)
                .product::<usize>(),
        n_in,
        provenance,
    }
}

/// The identity of a stitched graph: its [`Diagram::canonical`] form after the lines at
/// every vertex's interchangeable slots are put in a fixed order, the line whose far side
/// holds the lowest-numbered external leg in the first of those slots.
///
/// Two lines on slots of the same particle, flowing the same way, can trade places
/// without changing the Feynman diagram: the vertex's rule is symmetric under exchanging
/// identical bosons. `canonical` keeps slot order as part of the identity, so without
/// this ordering one diagram would be stitched once per arrangement. Only slots of one
/// particle are ordered: slots of different particles are not interchangeable. Of a
/// fermion, only the two slots one fermion line joins are (`n n Z` for a Majorana `n`,
/// whose two ends are one particle): exchanging them reads the same line from its other
/// end, where exchanging fermions of two lines moves them between the vertex's spinor
/// pairings, which is a different diagram. The far sides of a vertex's lines share no
/// leg in a tree, so the order is fixed and the same for every arrangement.
fn slot_symmetric_key(diagram: &Diagram, model: &UFOModel) -> CanonicalDiagram {
    let mut d = diagram.clone();
    for v in 0..d.vertices.len() {
        let def = model.vertex_def(d.vertices[v].interaction);
        let slot_particles = def.particles.clone();
        let pairing = crate::ufo::topo::flow_groups(def, &model.lorentz)
            .swap_remove(d.vertices[v].flow_group);
        let fermion_pairs = slot_particles
            .iter()
            .enumerate()
            .filter(|(_, &p)| model.particle(p).spin.abs() == 2)
            .map(|(slot, _)| vec![slot, pairing.partner(slot)])
            .filter(|pair| pair[0] < pair[1] && slot_particles[pair[0]] == slot_particles[pair[1]]);
        let groups: Vec<Vec<usize>> = slot_particles
            .iter()
            .enumerate()
            .filter(|(_, &p)| model.particle(p).spin % 2 == 1)
            .into_group_map_by(|(_, &p)| p)
            .into_values()
            .filter(|slots| slots.len() > 1)
            .map(|slots| slots.into_iter().map(|(slot, _)| slot).sorted().collect())
            .chain(fermion_pairs)
            .collect();
        for slots in groups {
            let rays: Vec<Ray> = slots
                .iter()
                .map(|&slot| d.vertices[v].rays[slot])
                .sorted_by_key(|&ray| lowest_leg_beyond(&d, ray))
                .collect();
            for (&slot, ray) in slots.iter().zip(rays) {
                d.vertices[v].rays[slot] = ray;
                if let Ray::Prop { prop, end } = ray {
                    d.props[prop.0].endpoints[end] = (VtxIdx(v), super::diagram::RaySlot(slot));
                }
            }
        }
    }
    d.canonical(model)
}

/// The lowest-numbered external leg on the far side of `ray`: the leg itself, or the
/// lowest leg on the side of the propagator at its other endpoint.
fn lowest_leg_beyond(d: &Diagram, ray: Ray) -> usize {
    match ray {
        Ray::Leg(l) => l.0,
        Ray::Prop { prop, end } => {
            // `legs_on_start_side` marks the side at `endpoints[0]`; the far side of a ray
            // at `endpoints[end]` is the one at `endpoints[1 - end]`.
            let far_is_start = end == 1;
            d.legs_on_start_side(prop)
                .iter()
                .position(|&on_start| on_start == far_is_start)
                .unwrap_or(usize::MAX)
        }
    }
}

/// `diagram` with its final-state legs relabelled, final-state position `i` moving to
/// `permutation[i]`, and its fermion-line orientations, momenta and sign rebuilt from the
/// graph.
pub(super) fn relabelled(
    diagram: &Diagram,
    permutation: &[usize],
    n_in: usize,
    model: &UFOModel,
) -> Diagram {
    let map = |l: LegIdx| {
        if l.0 < n_in {
            l
        } else {
            LegIdx(n_in + permutation[l.0 - n_in])
        }
    };
    let mut legs = diagram.legs.clone();
    for leg in &diagram.legs {
        let to = map(leg.leg_idx);
        legs[to.0] = Leg {
            leg_idx: to,
            ..leg.clone()
        };
    }
    let mut d = Diagram {
        legs,
        vertices: diagram
            .vertices
            .iter()
            .map(|v| super::diagram::Vertex {
                rays: v
                    .rays
                    .iter()
                    .map(|&ray| match ray {
                        Ray::Leg(l) => Ray::Leg(map(l)),
                        ray => ray,
                    })
                    .collect(),
                ..v.clone()
            })
            .collect(),
        ..diagram.clone()
    };
    for p in 0..d.props.len() {
        d.props[p].momentum = d.tree_momentum(PropIdx(p));
    }
    d.orient_fermion_lines(model);
    d.sign = d.fermion_pairing_sign(model) * d.fermion_line_sign(model);
    d
}

/// Every relabelling of the final state that moves identical particles between blocks: per
/// particle, every distinct arrangement of its positions over the blocks that keeps each
/// block's count, a block's own positions kept in order. The identity comes first.
///
/// Permutations inside one block are left out: a core's or a decay's enumeration already
/// holds every diagram they reach.
fn block_permutations(particles: &[String], block: &[usize]) -> Vec<Vec<usize>> {
    let species: Vec<&String> = particles.iter().unique().collect();
    // Per particle: its positions, and every arrangement of their blocks.
    let per_species: Vec<(Vec<usize>, Vec<Vec<usize>>)> = species
        .iter()
        .map(|&s| {
            let positions: Vec<usize> = (0..particles.len())
                .filter(|&i| &particles[i] == s)
                .collect();
            let blocks: Vec<usize> = positions.iter().map(|&i| block[i]).collect();
            (positions, arrangements(&blocks))
        })
        .collect();
    per_species
        .iter()
        .map(|(_, arrangements)| arrangements.iter())
        .multi_cartesian_product()
        .map(|choice| {
            let mut permutation: Vec<usize> = (0..particles.len()).collect();
            for ((positions, _), arrangement) in per_species.iter().zip(choice) {
                let original: Vec<usize> = positions.iter().map(|&i| block[i]).collect();
                for b in original.iter().unique() {
                    let from = positions
                        .iter()
                        .zip(&original)
                        .filter(|(_, ob)| *ob == b)
                        .map(|(&p, _)| p);
                    let to = positions
                        .iter()
                        .zip(arrangement)
                        .filter(|(_, nb)| *nb == b)
                        .map(|(&p, _)| p);
                    for (f, t) in from.zip(to) {
                        permutation[f] = t;
                    }
                }
            }
            permutation
        })
        .collect()
}

/// Every distinct ordering of the multiset `items`, `items` itself first.
fn arrangements(items: &[usize]) -> Vec<Vec<usize>> {
    fn extend(
        counts: &mut [(usize, usize)],
        current: &mut Vec<usize>,
        out: &mut Vec<Vec<usize>>,
        n: usize,
    ) {
        if current.len() == n {
            out.push(current.clone());
            return;
        }
        for i in 0..counts.len() {
            if counts[i].1 == 0 {
                continue;
            }
            counts[i].1 -= 1;
            current.push(counts[i].0);
            extend(counts, current, out, n);
            current.pop();
            counts[i].1 += 1;
        }
    }
    let mut out = Vec::new();
    let mut counts: Vec<(usize, usize)> = items
        .iter()
        .unique()
        .map(|&v| (v, items.iter().filter(|&&w| w == v).count()))
        .collect();
    extend(&mut counts, &mut Vec::new(), &mut out, items.len());
    let identity = out
        .iter()
        .position(|a| a == items)
        .expect("the multiset's own order is among its arrangements");
    out.swap(0, identity);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrangements_are_distinct_and_start_with_the_identity() {
        let a = arrangements(&[1, 2, 1, 2]);
        assert_eq!(a.len(), 6);
        assert_eq!(a[0], [1, 2, 1, 2]);
        assert_eq!(a.iter().unique().count(), 6);
    }

    #[test]
    fn opposite_sign_routes_to_one_graph_refuse_by_name() {
        let core = DiagramSet {
            particles_in: vec!["u".into(), "u~".into()],
            particles_out: vec!["t".into(), "t~".into()],
            polarizations: Vec::new(),
            diagrams: Vec::new(),
            mirrored: false,
            squared_orders: None,
            madgraph_symmetry: None,
        };
        let msg = opposite_signs_refusal(&core, &["b".into(), "W+".into()]);
        assert!(msg.contains("u u~ > b W+"), "{msg}");
        assert!(msg.contains("opposite signs"), "{msg}");
    }

    #[test]
    fn block_permutations_move_identical_particles_between_blocks_only() {
        let names = |s: &[&str]| s.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        // e+ e- | e+ e-: 2 ways for the e+, 2 for the e-.
        let p = block_permutations(&names(&["e+", "e-", "e+", "e-"]), &[1, 1, 2, 2]);
        assert_eq!(p.len(), 4);
        assert_eq!(p[0], [0, 1, 2, 3]);
        // Two identical particles inside one block: nothing to move.
        let p = block_permutations(&names(&["u", "u", "g"]), &[1, 1, 0]);
        assert_eq!(p, [vec![0, 1, 2]]);
    }
}

//! The subprocesses of a process line that no tree diagram has to exist for.
//!
//! The enumeration of a line names its subprocesses by the diagrams it finds
//! ([`generate_from_proc_card`](super::generate_from_proc_card)). A loop-induced process
//! has none, so its subprocesses are read off the legs here, by the same rules: the labels
//! expanded, one subprocess for each unordered content of the two sides, its exchanged beam
//! ordering recorded on it, and nothing that breaks a conserved number.

use std::collections::{BTreeMap, HashMap};

use itertools::Itertools;

use super::check::{AmplitudeOrder, SupportedLeg, SupportedProcess};
use super::parse::CouplingOp;
use super::resolve::{check_order_name, forbidden_propagator_names, leg_names, model_aliases};
use super::schannel::SChannelFilter;
use super::{
    flavour_balanced, generate_sets_inner, generate_topologies, is_exchanged_ordering,
    subprocess_key, DiagramError, DiagramSet, EnumerationPool, ExpandedProcess,
};
use crate::ufo::UFOModel;

/// A process line resolved against a model, without diagrams.
#[derive(Clone, Debug)]
pub(crate) struct LineLegs {
    /// The subprocesses, with no diagram in any.
    pub(crate) subprocesses: Vec<DiagramSet>,
    /// The particles of the line's `/ X`, with their antiparticles.
    pub(crate) forbidden: Vec<String>,
    /// The upper bounds on the coupling orders, as the line has them.
    pub(crate) bounds: BTreeMap<String, i64>,
}

/// The subprocesses of `process`, every leg of it unpolarized.
pub(crate) fn expand_legs(
    process: &SupportedProcess,
    model: &UFOModel,
) -> Result<LineLegs, DiagramError> {
    let aliases = model_aliases(&process.aliases, model);
    let mut bounds = BTreeMap::new();
    for AmplitudeOrder { name, value, .. } in &process.orders {
        check_order_name(model, name)?;
        // The leftmost constraint on an order is the one that holds.
        bounds.entry(name.clone()).or_insert(*value);
    }
    let combinations = |legs: &[SupportedLeg]| -> Result<Vec<Vec<String>>, DiagramError> {
        let names = legs
            .iter()
            .map(|l| leg_names(model, &l.particle, &l.token, &aliases))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(names.into_iter().multi_cartesian_product().collect())
    };
    let charge = |names: &[String]| -> f64 {
        let particles = names.iter().filter_map(|n| model.particles.get(n));
        particles.map(|p| p.charge).sum()
    };
    let (incoming, outgoing) = (
        combinations(&process.initial)?,
        combinations(&process.final_state)?,
    );
    let mut subprocesses: Vec<DiagramSet> = Vec::new();
    let mut seen = HashMap::new();
    for (particles_in, particles_out) in itertools::iproduct!(incoming, outgoing) {
        let polarizations = vec![None; particles_in.len() + particles_out.len()];
        let key = subprocess_key(&particles_in, &particles_out, &polarizations);
        if let Some(&at) = seen.get(&key) {
            let set: &mut DiagramSet = &mut subprocesses[at];
            if is_exchanged_ordering(
                &set.particles_in,
                &set.polarizations,
                &particles_in,
                &polarizations,
            ) {
                set.mirrored = true;
            }
            continue;
        }
        if (charge(&particles_in) - charge(&particles_out)).abs() > 1e-6
            || !flavour_balanced(model, &particles_in, &particles_out)
        {
            continue;
        }
        seen.insert(key, subprocesses.len());
        subprocesses.push(DiagramSet {
            particles_in,
            particles_out,
            polarizations,
            diagrams: Vec::new(),
            mirrored: false,
            squared_orders: None,
            madgraph_symmetry: None,
        });
    }
    Ok(LineLegs {
        subprocesses,
        forbidden: forbidden_propagator_names(model, &process.forbidden_particles, &aliases)?,
        bounds,
    })
}

/// Whether the subprocess `legs` has a tree diagram with exactly the powers `orders` of the
/// coupling orders and no propagator of `forbidden`.
pub(crate) fn has_tree(
    legs: &DiagramSet,
    orders: &BTreeMap<String, i64>,
    forbidden: &[String],
    model: &UFOModel,
) -> Result<bool, DiagramError> {
    let each = |names: &[String]| names.iter().map(|n| vec![n.clone()]).collect::<Vec<_>>();
    let exactly = model.order_hierarchy.keys().map(|name| AmplitudeOrder {
        name: name.clone(),
        op: CouplingOp::ExactEq,
        value: orders.get(name).copied().unwrap_or(0),
    });
    let n_ext = legs.particles_in.len() + legs.particles_out.len();
    let process = ExpandedProcess {
        initial: each(&legs.particles_in),
        final_state: each(&legs.particles_out),
        polarizations: (0..n_ext).map(|_| None).collect(),
        forbidden_particles: forbidden.to_vec(),
        orders: exactly.collect(),
        weighted_constraint: None,
        schannels: SChannelFilter::default(),
        squared: None,
    };
    let topologies = generate_topologies(n_ext, &model.topo);
    let sets = generate_sets_inner(
        &process,
        model,
        None,
        &topologies,
        None,
        EnumerationPool::Serial,
    )?;
    Ok(sets.iter().any(|set| !set.diagrams.is_empty()))
}

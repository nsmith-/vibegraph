//! The subprocesses of a loop-induced process card, with their squared amplitudes.
//!
//! # The coupling orders
//!
//! A one-loop diagram with `E` external legs of a theory of three- and four-point couplings
//! has `E` powers of them together. They are shared between `QCD` and the other orders in
//! more than one way, and the leading one is the one of least weight in the model's order
//! hierarchy, as MadGraph chooses it, among those that have a loop of coloured lines. A
//! bound on an order holds for the amplitude, and one on `QCD` for the tree the loop would
//! correct, as in MadGraph: two powers fewer.
//!
//! # Subprocesses with a tree
//!
//! A subprocess that has a tree diagram at these orders with two powers of `QCD` fewer, such
//! as `u u~ > a a` beside `g g > a a`, is not loop-induced: its loops correct the tree, and
//! squared by themselves they diverge. It is left out and named in
//! [`InducedProcess::with_tree`]; its leading order is the one of a card without brackets.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::diagrams::check::{SupportedCard, SupportedProcess};
use crate::diagrams::expand::{expand_legs, has_tree, LineLegs};
use crate::diagrams::{DiagramError, DiagramSet};
use crate::helas::repr::lorentz::LorentzVector;
use crate::oneloop::amplitude::induced::{
    orders_text, InducedAmplitude, InducedPointError, InducedRefusal,
};
use crate::oneloop::diagrams::induced::enumerate_induced;
use crate::oneloop::LoopContent;
use crate::ufo::loop_model::LoopModel;
use crate::ufo::particles::ParticleId;
use crate::ufo::{EvaluatedModel, UFOModel};

type Momentum = LorentzVector<f64>;

const QCD: &str = "QCD";

/// Two subprocesses whose averaged squared amplitudes agree to this at every probe are
/// evaluated as one. The probes are central, where the amplitudes are accurate to far below
/// it.
const SAME: f64 = 1e-9;

/// The cosines of the probes' scattering angle, without a symmetry that hides a crossing.
const PROBES: [f64; 2] = [0.31, -0.57];

/// Why a card has no loop-induced cross section here.
#[derive(Debug, Error)]
pub enum InducedProcessError {
    #[error(transparent)]
    Diagrams(#[from] DiagramError),
    #[error(transparent)]
    Amplitude(#[from] InducedRefusal),
    #[error("'{0}' has no subprocess that conserves the charges of the model")]
    NoSubprocess(String),
    /// Every subprocess has a tree, so there is a leading order without a loop.
    #[error(
        "'{process}' is not loop-induced: {with_tree} has a tree diagram; for its leading-order \
         cross section, remove the brackets"
    )]
    OnlyTrees { process: String, with_tree: String },
    #[error("'{process}' has no one-loop diagram in QCD{within} for {subprocesses}")]
    NoLoops {
        process: String,
        /// The bounds of the line, as part of the sentence.
        within: String,
        subprocesses: String,
    },
    /// The diagrams exist, and the quarks in their loops are not among those allowed there.
    #[error(
        "the loops of '{subprocess}' at {orders} are of {quarks} alone, which {} left out: only \
         massless quarks are in the loops",
        if .quarks.contains(',') { "are" } else { "is" }
    )]
    OnlyMassiveLoops {
        subprocess: String,
        orders: String,
        quarks: String,
    },
    #[error("'{0}' and '{1}' are one subprocess, which two process lines would count twice")]
    Duplicate(String, String),
    /// The phase space has one channel, drawn from the transverse momentum and the rapidity
    /// of a pair.
    #[error(
        "'{subprocess}' has {n} outgoing particles, and a loop-induced process is integrated \
         over the phase space of two; more need channels that follow the propagators outside \
         the loops"
    )]
    Multiplicity { subprocess: String, n: usize },
    #[error("'{subprocess}' has no amplitude at a central point: {source}")]
    Probe {
        subprocess: String,
        source: InducedPointError,
    },
}

/// One subprocess: the partons and the final state, and nothing of its amplitude.
#[derive(Clone, Debug, PartialEq)]
pub struct InducedSubprocess {
    pub label: String,
    /// The PDG codes of the external legs, the two incoming first.
    pub pdg: Vec<i64>,
    /// Whether the card has it with the incoming legs exchanged too.
    pub mirrored: bool,
    /// One over the permutations of the identical outgoing particles.
    pub symmetry: f64,
}

/// Subprocesses with one squared amplitude.
#[derive(Debug)]
pub struct InducedGroup {
    amplitude: InducedAmplitude,
    subprocesses: Vec<InducedSubprocess>,
    /// The masses of the two outgoing particles.
    masses: [f64; 2],
}

impl InducedGroup {
    /// The amplitude of the first subprocess, and up to a phase of each.
    pub fn amplitude(&self) -> &InducedAmplitude {
        &self.amplitude
    }

    pub fn subprocesses(&self) -> &[InducedSubprocess] {
        &self.subprocesses
    }

    /// The masses of the outgoing particles, in the order of the legs.
    pub fn masses(&self) -> [f64; 2] {
        self.masses
    }
}

/// A loop-induced card at one parameter card.
#[derive(Debug)]
pub struct InducedProcess {
    groups: Vec<InducedGroup>,
    with_tree: Vec<String>,
    without_loops: Vec<String>,
    quarks_left_out: Vec<String>,
    /// `αs` of the parameter card, which the amplitudes are evaluated at.
    alpha_s: f64,
}

/// The coupling orders a subprocess is computed at, or why there are none.
enum Leading {
    Orders(BTreeMap<String, i64>),
    /// There is a tree at two powers of `QCD` fewer.
    Tree,
    /// There is no loop of coloured lines at any.
    NoLoops,
    /// The loops are of these quarks, which are not allowed.
    NotAllowed(BTreeMap<String, i64>, Vec<String>),
}

impl InducedProcess {
    /// The subprocesses of `card`, all of whose lines must be loop-induced, with loops of
    /// `content` less what each line excludes.
    ///
    /// `model` must be an evaluation of `counterterms.model()`.
    pub fn new(
        card: &SupportedCard,
        counterterms: &LoopModel,
        model: &EvaluatedModel,
        content: &LoopContent,
    ) -> Result<Self, InducedProcessError> {
        let ufo = model.model().as_ref();
        let mut found = InducedProcess {
            groups: Vec::new(),
            with_tree: Vec::new(),
            without_loops: Vec::new(),
            quarks_left_out: Vec::new(),
            alpha_s: model.alpha_s().ok_or(InducedRefusal::from(
                crate::oneloop::amplitude::LoopAmplitudeRefusal::NoStrongCoupling,
            ))?,
        };
        let mut lines: Vec<(DiagramSet, usize)> = Vec::new();
        for (n, process) in card.processes.iter().enumerate() {
            let legs = expand_legs(process, ufo)?;
            for set in &legs.subprocesses {
                let same = |other: &&(DiagramSet, usize)| other.1 != n && one_state(&other.0, set);
                if let Some((earlier, _)) = lines.iter().find(same) {
                    return Err(InducedProcessError::Duplicate(earlier.label(), set.label()));
                }
                lines.push((set.clone(), n));
            }
            found.add_line(process, &legs, counterterms, model, content)?;
        }
        for names in [&mut found.with_tree, &mut found.quarks_left_out] {
            names.sort();
            names.dedup();
        }
        Ok(found)
    }

    fn add_line(
        &mut self,
        process: &SupportedProcess,
        legs: &LineLegs,
        counterterms: &LoopModel,
        model: &EvaluatedModel,
        content: &LoopContent,
    ) -> Result<(), InducedProcessError> {
        let ufo = model.model().as_ref();
        let forbidden = legs
            .forbidden
            .iter()
            .filter_map(|name| ufo.particle_id(name));
        let content = content.clone().forbidding(ufo, forbidden);
        if legs.subprocesses.is_empty() {
            return Err(InducedProcessError::NoSubprocess(process.to_string()));
        }
        let (mut with_tree, mut empty, mut computed) = (Vec::new(), Vec::new(), 0);
        let mut not_allowed = None;
        for set in &legs.subprocesses {
            match leading_orders(set, legs, ufo, &content)? {
                Leading::Tree => with_tree.push(set.label()),
                Leading::NoLoops => empty.push(set.label()),
                Leading::NotAllowed(orders, quarks) => {
                    not_allowed.get_or_insert(InducedProcessError::OnlyMassiveLoops {
                        subprocess: set.label(),
                        orders: orders_text(&orders),
                        quarks: quarks.join(", "),
                    });
                }
                Leading::Orders(orders) => {
                    if set.particles_out.len() != 2 {
                        return Err(InducedProcessError::Multiplicity {
                            subprocess: set.label(),
                            n: set.particles_out.len(),
                        });
                    }
                    let amplitude =
                        InducedAmplitude::compile(set, &orders, counterterms, model, &content)?;
                    if amplitude.omitted().not_allowed > 0 {
                        self.quarks_left_out
                            .extend(quarks_outside(&content, legs, model));
                    }
                    self.insert(set, amplitude)?;
                    computed += 1;
                }
            }
        }
        // A subprocess whose loops are all left out has a cross section that would be
        // missing from the sum without a word.
        if let Some(error) = not_allowed {
            return Err(error);
        }
        if computed == 0 && empty.is_empty() {
            return Err(InducedProcessError::OnlyTrees {
                process: process.to_string(),
                with_tree: with_tree.join(", "),
            });
        }
        if computed == 0 {
            let bounds = legs.bounds.iter().map(|(name, n)| format!("{name}<={n}"));
            let within = match &bounds.collect::<Vec<_>>()[..] {
                [] => String::new(),
                bounds => format!(" within {}", bounds.join(" ")),
            };
            return Err(InducedProcessError::NoLoops {
                process: process.to_string(),
                within,
                subprocesses: empty.join(", "),
            });
        }
        self.with_tree.extend(with_tree);
        self.without_loops.extend(empty);
        Ok(())
    }

    /// Add a subprocess to the group that has its squared amplitude, or to one of its own.
    fn insert(
        &mut self,
        set: &DiagramSet,
        amplitude: InducedAmplitude,
    ) -> Result<(), InducedProcessError> {
        let model = amplitude.model();
        let ufo = model.model();
        let external = amplitude.external_particles();
        let pdg: Vec<i64> = external.iter().map(|&p| ufo.particle(p).pdg_code).collect();
        let masses = [external[2], external[3]].map(|p| model.mass(p));
        let subprocess = InducedSubprocess {
            label: set.label(),
            symmetry: if pdg[2] == pdg[3] { 0.5 } else { 1.0 },
            mirrored: set.mirrored,
            pdg,
        };
        let value = |amplitude: &InducedAmplitude| -> Result<[f64; 2], InducedPointError> {
            let shat = 4.0 * (masses[0] + masses[1] + 250.0).powi(2);
            let at = |cosine| -> Result<f64, InducedPointError> {
                let momenta = two_body(shat, masses, cosine).expect("above the threshold");
                Ok(amplitude.average() * amplitude.squared(&momenta)?)
            };
            Ok([at(PROBES[0])?, at(PROBES[1])?])
        };
        let own = value(&amplitude).map_err(|source| InducedProcessError::Probe {
            subprocess: subprocess.label.clone(),
            source,
        })?;
        for group in &mut self.groups {
            let same = group.masses == masses
                && group.amplitude.alpha_s_power() == amplitude.alpha_s_power()
                && value(&group.amplitude).is_ok_and(|other| {
                    let pairs = own.iter().zip(&other);
                    pairs.into_iter().all(|(a, b)| (a - b).abs() <= SAME * a)
                });
            if same {
                group.subprocesses.push(subprocess);
                return Ok(());
            }
        }
        self.groups.push(InducedGroup {
            amplitude,
            subprocesses: vec![subprocess],
            masses,
        });
        Ok(())
    }

    pub fn groups(&self) -> &[InducedGroup] {
        &self.groups
    }

    /// The subprocesses left out because they have a tree diagram: see [the module](self).
    pub fn with_tree(&self) -> &[String] {
        &self.with_tree
    }

    /// The subprocesses without a one-loop diagram in QCD, which the line's labels give.
    pub fn without_loops(&self) -> &[String] {
        &self.without_loops
    }

    /// The massive quarks that some loop diagrams were left out for.
    pub fn quarks_left_out(&self) -> &[String] {
        &self.quarks_left_out
    }

    /// The coupling the amplitudes are evaluated at.
    pub fn alpha_s(&self) -> f64 {
        self.alpha_s
    }
}

/// The momenta of a two-body event in its centre of mass, the incoming legs massless and
/// along `±z`, the outgoing ones with `masses` in the plane of `x` and `z`. `None` below the
/// threshold.
pub(crate) fn two_body(shat: f64, masses: [f64; 2], cosine: f64) -> Option<[Momentum; 4]> {
    let p = breakup_momentum(shat, masses)?;
    let half = 0.5 * shat.sqrt();
    let (x, z) = (p * (1.0 - cosine * cosine).max(0.0).sqrt(), p * cosine);
    Some([
        Momentum::new(half, 0.0, 0.0, half),
        Momentum::new(half, 0.0, 0.0, -half),
        Momentum::new(p.hypot(masses[0]), x, 0.0, z),
        Momentum::new(p.hypot(masses[1]), -x, 0.0, -z),
    ])
}

/// The momentum of either particle of `masses` in the centre of mass at `shat`, or `None`
/// at and below the threshold.
pub(crate) fn breakup_momentum(shat: f64, [a, b]: [f64; 2]) -> Option<f64> {
    let (sum, difference) = ((a + b).powi(2), (a - b).powi(2));
    (shat > sum).then(|| ((shat - sum) * (shat - difference) / (4.0 * shat)).sqrt())
}

/// Whether the two subprocesses have a point in common: the same outgoing particles, and the
/// same incoming ones in an ordering both have.
fn one_state(a: &DiagramSet, b: &DiagramSet) -> bool {
    let sorted = |names: &[String]| {
        let mut names = names.to_vec();
        names.sort();
        names
    };
    let reversed: Vec<String> = b.particles_in.iter().rev().cloned().collect();
    sorted(&a.particles_out) == sorted(&b.particles_out)
        && (a.particles_in == b.particles_in
            || (a.particles_in == reversed && (a.mirrored || b.mirrored)))
}

/// The coupling orders of the leading one-loop amplitude of `set`.
fn leading_orders(
    set: &DiagramSet,
    line: &LineLegs,
    model: &UFOModel,
    content: &LoopContent,
) -> Result<Leading, InducedProcessError> {
    let n_ext = set.particles_in.len() + set.particles_out.len();
    for orders in assignments(n_ext as i64, &line.bounds, model) {
        let mut tree = orders.clone();
        *tree.entry(QCD.to_owned()).or_default() -= 2;
        if has_tree(set, &tree, &line.forbidden, model)? {
            return Ok(Leading::Tree);
        }
        let loops = enumerate_induced(set, &orders, model, content).map_err(|e| {
            InducedRefusal::from(crate::oneloop::amplitude::LoopAmplitudeRefusal::from(e))
        })?;
        if !loops.diagrams.is_empty() {
            return Ok(Leading::Orders(orders));
        }
        if loops.omitted.not_allowed > 0 {
            let quarks: Vec<String> = coloured_fermions(model)
                .filter(|&p| !content.allows(p) && !is_forbidden(line, model, p))
                .map(|p| model.particle(p).name.clone())
                .collect();
            // With none the loops are of what the line excludes, as it asks.
            if !quarks.is_empty() {
                return Ok(Leading::NotAllowed(orders, quarks));
            }
        }
    }
    Ok(Leading::NoLoops)
}

/// Every way to share `total` powers between the coupling orders of `model`, with at least
/// two of `QCD`, within `bounds`, by ascending weight.
fn assignments(
    total: i64,
    bounds: &BTreeMap<String, i64>,
    model: &UFOModel,
) -> Vec<BTreeMap<String, i64>> {
    let mut all = vec![BTreeMap::<String, i64>::new()];
    for name in model.order_hierarchy.keys() {
        let (least, extra) = if name == QCD { (2, 2) } else { (0, 0) };
        let most = bounds.get(name).map_or(total, |n| (n + extra).min(total));
        all = all
            .iter()
            .flat_map(|partial| {
                (least..=most).map(move |n| {
                    let mut next = partial.clone();
                    next.insert(name.clone(), n);
                    next
                })
            })
            .collect();
    }
    all.retain(|orders| orders.values().sum::<i64>() == total);
    let weight = |orders: &BTreeMap<String, i64>| -> i64 {
        let hierarchy = &model.order_hierarchy;
        orders
            .iter()
            .map(|(o, n)| n * i64::from(hierarchy[o]))
            .sum()
    };
    all.sort_by_key(weight);
    all
}

fn coloured_fermions(model: &UFOModel) -> impl Iterator<Item = ParticleId> + '_ {
    (0..model.particles.len())
        .map(ParticleId::from)
        .filter(|&p| {
            let particle = model.particle(p);
            particle.color == 3 && particle.spin.abs() == 2
        })
}

fn is_forbidden(line: &LineLegs, model: &UFOModel, particle: ParticleId) -> bool {
    line.forbidden.contains(&model.particle(particle).name)
}

/// The quarks that are neither in `content` nor excluded by the line.
fn quarks_outside(content: &LoopContent, line: &LineLegs, model: &EvaluatedModel) -> Vec<String> {
    let ufo = model.model().as_ref();
    coloured_fermions(ufo)
        .filter(|&p| !content.allows(p) && !is_forbidden(line, ufo, p))
        .map(|p| ufo.particle(p).name.clone())
        .collect()
}

#[cfg(test)]
pub(in crate::loop_induced) mod tests;

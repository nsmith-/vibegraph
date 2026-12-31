//! Jets by sequential recombination: the inclusive generalised-`kT` algorithms.
//!
//! Every object `i` has a transverse momentum `kT_i`, a rapidity `y_i` and an azimuth
//! `φ_i` about the beam axis `z`. With
//!
//! ```text
//! d_ij = min(kT_i^{2p}, kT_j^{2p}) Δ_ij²/R²,    Δ_ij² = (y_i − y_j)² + (φ_i − φ_j)²,
//! d_iB = kT_i^{2p}
//! ```
//!
//! (equation `eq:genkt` of the LaTeX source of arXiv:0802.1189) the smallest distance
//! decides each step: if it is a `d_ij`, objects `i` and `j` are replaced by one, if it is
//! a `d_iB`, object `i` is a jet. The clustering ends when no object is left. `p = 1` is
//! the `kT` algorithm, `p = 0` Cambridge/Aachen, `p = −1` anti-`kT` ([`Algorithm`]).
//!
//! Two objects are replaced by the sum of their four-momenta (the `E` scheme), so a jet
//! of massless particles has a mass, and its [rapidity](Jet::rapidity) and
//! [pseudorapidity](Jet::pseudorapidity) differ.
//!
//! [`JetDefinition::cluster`] is exhaustive, at a cost of the cube of the number of
//! particles: it is meant for the handful of partons of a matrix element.
//!
//! # Infrared safety
//!
//! An object of vanishing `kT` changes no other object's momentum, and two collinear ones
//! are merged first or are not told apart by anything else, so the jets above a fixed
//! transverse momentum are infrared safe. The number of all jets is not: a soft particle
//! can be a jet of its own.

use std::f64::consts::PI;

use thiserror::Error;

use crate::helas::repr::lorentz::LorentzVector;

type Momentum = LorentzVector<f64>;

/// Which power `p` of the squared transverse momentum weighs the distances.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Algorithm {
    /// `p = 1`: soft and collinear pairs first. The distances are squared relative
    /// transverse momenta, in GeV².
    Kt,
    /// `p = 0`: the closest pair first.
    CambridgeAachen,
    /// `p = −1`: around the hardest objects first.
    AntiKt,
}

impl Algorithm {
    /// `kT^{2p}` from `kT²`.
    fn weight(self, kt2: f64) -> f64 {
        match self {
            Self::Kt => kt2,
            Self::CambridgeAachen => 1.0,
            Self::AntiKt => 1.0 / kt2,
        }
    }
}

/// A radius with no meaning.
#[derive(Clone, Copy, Debug, PartialEq, Error)]
#[error("a jet radius is a positive number, not {0}")]
pub struct BadRadius(pub f64);

/// A jet algorithm and its radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JetDefinition {
    algorithm: Algorithm,
    radius: f64,
}

/// `kT²`, `y` and `φ` of a momentum.
#[derive(Clone, Copy, Debug)]
struct Transverse {
    kt2: f64,
    rapidity: f64,
    azimuth: f64,
}

impl Transverse {
    fn of(p: &Momentum) -> Self {
        Self {
            kt2: kt2(p),
            rapidity: rapidity(p),
            azimuth: p.py().atan2(p.px()),
        }
    }

    /// `Δ²`, infinite where a momentum along the beam has no direction to measure it to.
    fn separation2(&self, other: &Self) -> f64 {
        let dy = self.rapidity - other.rapidity;
        let dphi = (self.azimuth - other.azimuth).abs();
        let dphi = if dphi > PI { 2.0 * PI - dphi } else { dphi };
        let delta2 = dy * dy + dphi * dphi;
        if delta2.is_nan() {
            f64::INFINITY
        } else {
            delta2
        }
    }
}

fn kt2(p: &Momentum) -> f64 {
    p.px() * p.px() + p.py() * p.py()
}

/// `y = ½ ln((E + p_z)/(E − p_z))`, written with the transverse mass so that a massless
/// momentum close to the beam keeps its digits, and a squared mass that rounds to below
/// zero counts as zero.
fn rapidity(p: &Momentum) -> f64 {
    let along = p.pz().abs();
    let kt2 = kt2(p);
    let mass2 = ((p.e() + along) * (p.e() - along) - kt2).max(0.0);
    let y = ((p.e() + along) / (kt2 + mass2).sqrt()).ln();
    y.copysign(p.pz())
}

impl JetDefinition {
    /// # Errors
    ///
    /// A radius that is not positive and finite.
    pub fn new(algorithm: Algorithm, radius: f64) -> Result<Self, BadRadius> {
        if radius > 0.0 && radius.is_finite() {
            Ok(Self { algorithm, radius })
        } else {
            Err(BadRadius(radius))
        }
    }

    pub fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Cluster `particles` completely. Their energies are positive; the beam is the `z`
    /// axis of their frame.
    pub fn cluster(&self, particles: &[Momentum]) -> ClusterSequence {
        let n = particles.len();
        let mut momenta = particles.to_vec();
        momenta.reserve(n);
        let mut steps = Vec::with_capacity(n);
        let mut left: Vec<(usize, Transverse)> = (particles.iter().enumerate())
            .map(|(i, p)| (i, Transverse::of(p)))
            .collect();
        let inverse_r2 = 1.0 / (self.radius * self.radius);
        while !left.is_empty() {
            // Positions in `left`. At equal distances the beam comes first.
            let (mut beam, mut pair) = (0, None);
            let mut least = f64::INFINITY;
            for (i, (_, a)) in left.iter().enumerate() {
                let distance = self.algorithm.weight(a.kt2);
                if distance < least {
                    (least, beam) = (distance, i);
                }
            }
            for (i, (_, a)) in left.iter().enumerate() {
                for (j, (_, b)) in left.iter().enumerate().skip(i + 1) {
                    let delta2 = a.separation2(b);
                    if delta2.is_infinite() {
                        continue;
                    }
                    let weight = self.algorithm.weight(a.kt2);
                    let weight = weight.min(self.algorithm.weight(b.kt2));
                    let distance = weight * delta2 * inverse_r2;
                    if distance < least {
                        (least, pair) = (distance, Some((i, j)));
                    }
                }
            }
            if let Some((i, j)) = pair {
                // `j > i`, so removing it leaves `i` in place.
                let (second, _) = left.remove(j);
                let (first, _) = left.remove(i);
                let sum = momenta[first] + momenta[second];
                let into = momenta.len();
                momenta.push(sum);
                left.push((into, Transverse::of(&sum)));
                steps.push(Step {
                    distance: least,
                    kind: StepKind::Merge {
                        first,
                        second,
                        into,
                    },
                });
            } else {
                let (object, _) = left.remove(beam);
                steps.push(Step {
                    distance: least,
                    kind: StepKind::Beam { object },
                });
            }
        }
        ClusterSequence {
            definition: *self,
            particles: n,
            momenta,
            steps,
        }
    }
}

/// What one step of the clustering did. Objects are numbered as in
/// [`ClusterSequence::momentum`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    /// Two objects are replaced by their sum.
    Merge {
        first: usize,
        second: usize,
        into: usize,
    },
    /// The object is a jet.
    Beam { object: usize },
}

/// One step of the clustering, and the smallest distance that decided it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// `d_ij` or `d_iB`, with the `R²` in `d_ij`: GeV² for `kT`, a pure number for
    /// Cambridge/Aachen, GeV⁻² for anti-`kT`.
    pub distance: f64,
    pub kind: StepKind,
}

/// A completed clustering: every object there was, and how it ended.
#[derive(Clone, Debug)]
pub struct ClusterSequence {
    definition: JetDefinition,
    particles: usize,
    momenta: Vec<Momentum>,
    steps: Vec<Step>,
}

impl ClusterSequence {
    pub fn definition(&self) -> JetDefinition {
        self.definition
    }

    /// The steps in their order, as many as there were particles: each leaves one
    /// object less.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The momentum of an object. The particles come first, in the order they were
    /// given, then what each merging produced.
    pub fn momentum(&self, object: usize) -> &Momentum {
        &self.momenta[object]
    }

    /// The distance of the step from `n + 1` objects to `n`; zero if there never were so
    /// many.
    ///
    /// For the `kT` algorithm this is the resolution at which the event changes from `n + 1`
    /// jets to `n`, and a merging with the beam counts as a step like any other.
    pub fn distance_to(&self, n: usize) -> f64 {
        match self.particles.checked_sub(n + 1) {
            Some(step) => self.steps[step].distance,
            None => 0.0,
        }
    }

    /// The largest distance up to and including the step from `n + 1` objects to `n`; zero
    /// if there never were so many. It is [`distance_to`](Self::distance_to) where the
    /// distances grow monotonically, which those of the `kT` algorithm need not.
    pub fn max_distance_to(&self, n: usize) -> f64 {
        let taken = self.particles.saturating_sub(n);
        self.steps[..taken]
            .iter()
            .fold(0.0, |max, step| step.distance.max(max))
    }

    /// The jets with a transverse momentum of at least `pt_min`, the hardest first.
    pub fn jets(&self, pt_min: f64) -> Vec<Jet> {
        let mut jets: Vec<Jet> = self
            .beam_objects()
            .map(|object| Jet {
                momentum: self.momenta[object],
                constituents: self.constituents(object),
            })
            .filter(|jet| jet.pt() >= pt_min)
            .collect();
        jets.sort_by(|a, b| b.pt().total_cmp(&a.pt()));
        jets
    }

    /// The momenta of all jets, in the order they were completed: what a cut needs,
    /// without the constituents.
    pub fn jet_momenta(&self) -> impl Iterator<Item = &Momentum> + '_ {
        self.beam_objects().map(|object| &self.momenta[object])
    }

    fn beam_objects(&self) -> impl Iterator<Item = usize> + '_ {
        self.steps.iter().filter_map(|step| match step.kind {
            StepKind::Beam { object } => Some(object),
            StepKind::Merge { .. } => None,
        })
    }

    /// The particles merged into `object`, in the order they were given.
    pub fn constituents(&self, object: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut open = vec![object];
        while let Some(object) = open.pop() {
            if object < self.particles {
                found.push(object);
                continue;
            }
            let parents = self.steps.iter().find_map(|step| match step.kind {
                StepKind::Merge {
                    first,
                    second,
                    into,
                } if into == object => Some([first, second]),
                _ => None,
            });
            open.extend(parents.expect("an object that is no particle was produced by a merging"));
        }
        found.sort_unstable();
        found
    }
}

/// A jet and the particles in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Jet {
    pub momentum: Momentum,
    /// Positions among the clustered particles, ascending.
    pub constituents: Vec<usize>,
}

impl Jet {
    pub fn pt(&self) -> f64 {
        transverse_momentum(&self.momentum)
    }

    pub fn rapidity(&self) -> f64 {
        rapidity(&self.momentum)
    }

    pub fn pseudorapidity(&self) -> f64 {
        pseudorapidity(&self.momentum)
    }
}

pub(crate) fn transverse_momentum(p: &Momentum) -> f64 {
    p.px().hypot(p.py())
}

/// `η = arsinh(p_z/p_T)`: the rapidity of a massless momentum in the same direction.
pub(crate) fn pseudorapidity(p: &Momentum) -> f64 {
    (p.pz() / transverse_momentum(p)).asinh()
}

#[cfg(test)]
mod tests;

//! The loop diagrams of a Born subprocess summed into its interference with the Born.
//!
//! [`LoopAmplitude`] holds one subprocess: the Born's colour flows and, for every loop
//! diagram, its [walk](super::numerator) and the [overlaps](super::color) of its colour
//! with the flows. With the Born amplitude `Σ_f J_f(λ) C_f` and the loop diagrams
//! `d`, each a sum over its chains `c` of colour structures, the one quantity everything
//! here is made of is the loop amplitude projected on a Born flow,
//!
//! ```text
//! a_f(λ) = Σ_colours C_f* A_loop(λ) = i/(16π²) Σ_d Σ_c ⟨C_f|C_c⟩ ∫ N_c(q; λ) / (D_0 ⋯ D_{N−1})
//! ```
//!
//! as a Laurent series that multiplies `(4π)^ε/Γ(1−ε)`, and
//!
//! ```text
//! 2 Re Σ_colours M_0* M_1 = 2 Re Σ_λ Σ_f J_f(λ)* a_f(λ).
//! ```
//!
//! [`FlowAmplitudes`] is the table of the `a_f(λ)`. Any other part of the one-loop
//! amplitude, one without a loop integral included, enters the interference as such a
//! table: what it needs is its own overlaps with the same flows and the prefactor above,
//! and [`LoopAmplitude::interfere`] does the rest.
//!
//! # What is and is not in the sum
//!
//! [`LoopAmplitude`] is the bare part: the diagrams of
//! [`enumerate_loops`](super::diagrams::enumerate_loops) with four-dimensional numerators
//! and `D`-dimensional integrals, so neither the rational terms of the numerators' other
//! dimensions nor any counterterm. The self-energies on the external legs, which the
//! enumeration leaves out, vanish in dimensional regularisation on massless legs: their
//! ultraviolet and infrared poles cancel. Those of a massive quark's loop on a gluon do not,
//! and are in the gluon's wavefunction constant. With both kinds of pole in the one `ε`, and
//! in the normalisation of [`crate::nlo::virtuals`],
//!
//! ```text
//! 2 Re⟨M_0|M_1^bare⟩ = −⟨I⟩ + n γ_g/ε · B + O(ε⁰),   γ_g = 11/6 C_A − 2/3 T_R n_f,
//! ```
//!
//! where `⟨I⟩` is [`i_operator`](crate::nlo::insertion::BornPoint::i_operator), the Born
//! squared is of order `αs^n`, and `n_f` counts the massless quark flavours of the loops. A
//! massive flavour adds `(n_g − n) 2/3 T_R/ε · B` for `n_g` external gluons: what the
//! coupling's counterterm and the gluons' wavefunction constants take away. The second term
//! is what the MS-bar renormalisation of the coupling subtracts: the Born
//! amplitude is of order `g^n` and `δg/g = −(αs/2π) γ_g/(2ε)`.
//!
//! [`RenormalisedAmplitude`](renormalised::RenormalisedAmplitude) adds the rational terms and
//! the counterterms, and has the poles `−⟨I⟩`. [`provider`] offers it to the subtraction.
//!
//! The poles of a helicity configuration without a Born vanish; its finite part need not,
//! and does not interfere.
//!
//! # Where the integrals are done
//!
//! The integral is linear in the numerator and the reduction depends on the propagators
//! alone, so numerators are added before they are integrated: over the chains always,
//! over the helicities for [`interference`](LoopAmplitude::interference), and over the
//! diagrams with the same trees and the same masses round the loop in the same order, which
//! have the same propagators. The first two sums are done [inside the walk](super::numerator::sum), and
//! the third there too for diagrams with the same lines round the loop, so that a point
//! costs one trace per kind of loop and not one per diagram, chain and configuration.
//!
//! One integral that is inaccurate relative to its own size is kept, with
//! its bound: only the bound on the sum says whether the sum is any good.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

use num_complex::Complex64;
use thiserror::Error;

use super::color::{BornColor, BoundColorProjection, LoopColorError};
use super::counterterm::CountertermError;
use super::diagrams::{LoopDiagram, LoopRefusal, Omitted};
use super::integrate_numerator;
use super::laurent::Laurent;
use super::numerator::sum::WalkSum;
use super::numerator::{LoopWalk, NumeratorError, LOOP_PREFACTOR};
use super::tensor::contraction::Numerator;
use super::tensor::reduction::{Propagators, TensorError};
use super::tensor::rotation::{Accuracy, IntegrationError};
use super::tensor::Estimate;
use crate::diagrams::DiagramSet;
use crate::helas::eval::vertex_layer::WaveformSlot;
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude, EvalError};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::insertion::LaurentCoefficients;
use crate::ufo::EvaluatedModel;

mod anomaly;
pub mod induced;
pub mod provider;
pub mod renormalised;
#[cfg(test)]
mod tests;

/// What each integral is asked for. The bound is wanted well below the accuracy of the
/// sum, because a second reduction is cheap and few integrals need one. An integral
/// above the cut is used all the same, with its bound.
const ACCURACY: Accuracy = Accuracy {
    target: 1e-9,
    cut: 1e-2,
};

/// A Born flow vector this much smaller than the largest of the point is rounding of an
/// exact zero, and its helicity configuration does not enter the interference.
const VANISHING_BORN: f64 = 1e-13;

/// Why a Born subprocess has no one-loop amplitude here.
#[derive(Debug, Error)]
pub enum LoopAmplitudeRefusal {
    #[error(transparent)]
    Enumeration(#[from] LoopRefusal),
    #[error(transparent)]
    Born(#[from] EvalError),
    #[error("the model has no strong coupling 'aS'")]
    NoStrongCoupling,
    #[error("in one-loop diagram {} of '{subprocess}': {source}", .diagram + 1)]
    Numerator {
        subprocess: String,
        diagram: usize,
        source: NumeratorError,
    },
    #[error("in one-loop diagram {} of '{subprocess}': {source}", .diagram + 1)]
    Colour {
        subprocess: String,
        diagram: usize,
        source: LoopColorError,
    },
    #[error("in the counterterms of '{subprocess}': {source}")]
    Counterterm {
        subprocess: String,
        source: CountertermError,
    },
    /// See [`anomaly`].
    #[error(
        "'{subprocess}' has closed loops of the massless quarks {quarks} with a '{boson}' \
         attached, whose axial couplings to it do not cancel: the missing partner of a quark is \
         massive, its loops are left out, and without them the result is anomalous"
    )]
    AxialAnomaly {
        subprocess: String,
        boson: String,
        /// The names of the quarks, separated by commas.
        quarks: String,
    },
}

/// A loop diagram ready to be evaluated.
#[derive(Clone, Debug)]
struct Term {
    walk: Arc<LoopWalk>,
    colour: BoundColorProjection<f64>,
    /// Per chain of the walk, the choice of `colour` with the same chain.
    choices: Vec<usize>,
}

/// Diagrams that share their propagators at every phase-space point.
#[derive(Clone, Debug)]
struct Topology {
    /// The diagrams by index, in groups with the same lines round the loop.
    groups: Vec<(Vec<usize>, WalkSum)>,
    /// The highest degree of their numerators.
    rank: usize,
}

impl Topology {
    /// The diagrams `diagrams` of `terms`, over the configurations `helicities`.
    fn new(
        diagrams: &[usize],
        terms: &[Term],
        helicities: &[Vec<i32>],
        model: &EvaluatedModel,
    ) -> Topology {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for &d in diagrams {
            let same =
                |group: &&mut Vec<usize>| terms[group[0]].walk.lines() == terms[d].walk.lines();
            match groups.iter_mut().find(same) {
                Some(group) => group.push(d),
                None => groups.push(vec![d]),
            }
        }
        let groups: Vec<_> = (groups.into_iter())
            .map(|group| {
                let walks = group.iter().map(|&d| terms[d].walk.clone()).collect();
                let sum = WalkSum::compile(walks, helicities, model);
                (group, sum)
            })
            .collect();
        Topology {
            rank: groups.iter().map(|(_, sum)| sum.rank()).max().unwrap_or(0),
            groups,
        }
    }

    /// The first of the diagrams.
    fn first(&self) -> usize {
        self.groups[0].0[0]
    }
}

/// The one-loop diagrams of one Born subprocess at one parameter card.
pub struct LoopAmplitude {
    model: EvaluatedModel,
    born: AmplitudeEvaluator,
    terms: Vec<Term>,
    topologies: Vec<Topology>,
    omitted: Omitted,
    /// `αs/2π`, the factor the subtraction's coefficients are given without.
    unit: f64,
}

/// One value per helicity configuration and Born colour flow, the configurations in the
/// order of [`LoopAmplitude::helicities`].
#[derive(Clone, Debug, PartialEq)]
pub struct FlowTable<T> {
    n_flows: usize,
    values: Vec<T>,
}

/// The Born's colour amplitudes `J_f(λ)`.
pub type BornFlows = FlowTable<Complex64>;

/// The overlaps `a_f(λ)` of a part of the one-loop amplitude with the Born's flows, as
/// coefficients of `(4π)^ε/Γ(1−ε)`: see [the module](self).
pub type FlowAmplitudes = FlowTable<Estimate>;

impl<T> FlowTable<T> {
    /// # Panics
    ///
    /// If `values` is not a whole number of rows of `n_flows`.
    fn new(n_flows: usize, values: Vec<T>) -> Self {
        assert!(
            n_flows > 0 && values.len().is_multiple_of(n_flows),
            "{} values in rows of {n_flows}",
            values.len()
        );
        FlowTable { n_flows, values }
    }

    pub fn n_flows(&self) -> usize {
        self.n_flows
    }

    /// The number of helicity configurations.
    pub fn n_helicities(&self) -> usize {
        self.values.len() / self.n_flows
    }

    /// The flows of one helicity configuration.
    pub fn flows(&self, helicity: usize) -> &[T] {
        &self.values[helicity * self.n_flows..(helicity + 1) * self.n_flows]
    }
}

/// `2 Re⟨M_0|M_1⟩` in the normalisation of [`crate::nlo::virtuals`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Interference {
    pub value: LaurentCoefficients,
    /// A bound on the rounding error of each coefficient. It is `NaN` if a value is.
    pub error: f64,
}

impl Interference {
    /// Whether the bound is below `cut` times the largest of the coefficients. `false`
    /// if the bound is `NaN`.
    pub fn is_accurate_to(&self, cut: f64) -> bool {
        let LaurentCoefficients {
            double_pole,
            single_pole,
            finite,
        } = self.value;
        let size = double_pole.abs().max(single_pole.abs()).max(finite.abs());
        self.error <= cut * size
    }
}

fn add(sum: &mut Estimate, term: Estimate) {
    sum.value = sum.value + term.value;
    sum.error += term.error;
}

fn scaled(estimate: Estimate, factor: Complex64) -> Estimate {
    Estimate {
        value: estimate.value * factor,
        error: estimate.error * factor.norm(),
    }
}

impl std::fmt::Debug for LoopAmplitude {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoopAmplitude")
            .field("diagrams", &self.terms.len())
            .field("topologies", &self.topologies.len())
            .field("flows", &self.born.n_flows())
            .field("helicities", &self.born.helicities().len())
            .field("omitted", &self.omitted)
            .finish_non_exhaustive()
    }
}

impl LoopAmplitude {
    fn of_diagrams(
        born: &DiagramSet,
        model: &EvaluatedModel,
        diagrams: &[LoopDiagram],
        omitted: Omitted,
    ) -> Result<Self, LoopAmplitudeRefusal> {
        let ufo = model.model().as_ref();
        let subprocess = born.label();
        let evaluator = AmplitudeEvaluator::compile(born, ufo)?;
        assert!(
            evaluator.order_classes().is_none(),
            "a Born of one set of coupling orders has nothing for a squared-order selection to split"
        );
        let alpha_s = model
            .alpha_s()
            .ok_or(LoopAmplitudeRefusal::NoStrongCoupling)?;

        let mut flows = BornColor::new(evaluator.flow_structures().to_vec());
        let mut terms = Vec::with_capacity(diagrams.len());
        let mut topologies: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (d, diagram) in diagrams.iter().enumerate() {
            let walk = LoopWalk::compile(diagram, model).map_err(|source| {
                LoopAmplitudeRefusal::Numerator {
                    subprocess: subprocess.clone(),
                    diagram: d,
                    source,
                }
            })?;
            let projection = flows.loop_diagram(ufo, diagram).map_err(|source| {
                LoopAmplitudeRefusal::Colour {
                    subprocess: subprocess.clone(),
                    diagram: d,
                    source,
                }
            })?;
            let choices = walk.chains().iter().map(|chain| {
                projection
                    .choice(chain)
                    .expect("the colour walk visits the structures the vertices have couplings for")
            });
            let masses: Vec<u64> = walk.masses().map(f64::to_bits).collect();
            let shape = (legs_by_vertex(diagram), masses);
            let topology = topologies.entry(shape).or_default();
            topology.push(d);
            terms.push(Term {
                choices: choices.collect(),
                colour: projection.bind(),
                walk: Arc::new(walk),
            });
        }
        let topologies = topologies
            .values()
            .map(|diagrams| Topology::new(diagrams, &terms, evaluator.helicities(), model));
        Ok(LoopAmplitude {
            model: model.clone(),
            topologies: topologies.collect(),
            born: evaluator,
            terms,
            omitted,
            unit: alpha_s / (2.0 * PI),
        })
    }

    /// The helicity configurations of the external legs, the rows of every
    /// [`FlowTable`].
    pub fn helicities(&self) -> &[Vec<i32>] {
        self.born.helicities()
    }

    /// The number of loop diagrams.
    pub fn n_diagrams(&self) -> usize {
        self.terms.len()
    }

    /// The Born's colour amplitudes at `momenta`: physical, incoming first, in any frame.
    ///
    /// # Panics
    ///
    /// Here and in every other method, if there is not one momentum per leg.
    pub fn born_flows(&self, momenta: &[LorentzVector<f64>]) -> BornFlows {
        assert_eq!(momenta.len(), self.born.n_ext(), "one momentum per leg");
        let bound = BoundAmplitude::<f64>::bind(&self.born, &self.model);
        let mut flows = Vec::new();
        bound.eval_hel_jamps(momenta, &mut bound.scratch_space(), &mut flows);
        FlowTable::new(self.born.n_flows(), flows)
    }

    /// `2 Re⟨M_0|M_1⟩` of the loop diagrams, summed over colours and helicities, at
    /// `μR² = mu_r2`.
    pub fn interference(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<Interference, TensorError> {
        let born = self.born_flows(momenta);
        let rows = interfering(&born);
        let mut sum = Estimate::default();
        for topology in &self.topologies {
            let term = self.integral(topology, momenta, mu_r2, &rows, |h, colour, choice| {
                colour.against_born(choice, |f| born.flows(h)[f])
            })?;
            add(&mut sum, term);
        }
        Ok(self.normalised(sum))
    }

    /// The contribution of each loop diagram to [`interference`](Self::interference), in
    /// the order of the enumeration.
    ///
    /// For comparisons: the walks are prepared anew and every diagram is reduced by itself,
    /// where `interference` prepares once and reduces once per topology.
    pub fn interference_by_diagram(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<Vec<Interference>, TensorError> {
        let born = self.born_flows(momenta);
        let rows = interfering(&born);
        (0..self.terms.len())
            .map(|d| {
                let term = self.integral(
                    &self.alone(d),
                    momenta,
                    mu_r2,
                    &rows,
                    |h, colour, choice| colour.against_born(choice, |f| born.flows(h)[f]),
                )?;
                Ok(self.normalised(term))
            })
            .collect()
    }

    /// The overlaps `a_f(λ)` of the sum of the loop diagrams with every flow, for every
    /// helicity configuration, those whose Born vanishes included.
    ///
    /// For comparisons: one tensor reduction per topology, configuration and flow, where
    /// [`interference`](Self::interference) has one per topology.
    pub fn flow_amplitudes(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<FlowAmplitudes, TensorError> {
        let all: Vec<usize> = (0..self.helicities().len()).collect();
        self.flow_amplitudes_of(&all, momenta, mu_r2)
    }

    /// [`flow_amplitudes`](Self::flow_amplitudes) of the helicity configurations `rows`,
    /// the other rows zero.
    fn flow_amplitudes_of(
        &self,
        rows: &[usize],
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<FlowAmplitudes, TensorError> {
        self.projected(&self.topologies, rows, momenta, mu_r2, &|walk, h| {
            walk.external_wavefunctions(&self.model, momenta, &self.helicities()[h])
        })
    }

    /// The contribution of each helicity configuration to
    /// [`interference`](Self::interference), in the order of
    /// [`helicities`](Self::helicities).
    ///
    /// For comparisons: it costs what [`flow_amplitudes`](Self::flow_amplitudes) does for
    /// the configurations with a Born.
    pub fn interference_by_helicity(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<Vec<Interference>, TensorError> {
        let born = self.born_flows(momenta);
        let flows = self.flow_amplitudes_of(&interfering(&born), momenta, mu_r2)?;
        Ok(self.interfere_by_helicity(&born, &flows))
    }

    /// The part `amplitudes` of the one-loop amplitude interfered with the Born,
    /// summed over the helicities.
    ///
    /// # Panics
    ///
    /// If the tables differ in shape.
    pub fn interfere(&self, born: &BornFlows, amplitudes: &FlowAmplitudes) -> Interference {
        assert_eq!(born.n_helicities(), amplitudes.n_helicities());
        let mut sum = Estimate::default();
        for h in 0..born.n_helicities() {
            add(&mut sum, projection(born.flows(h), amplitudes.flows(h)));
        }
        self.normalised(sum)
    }

    /// [`interfere`](Self::interfere) for one helicity configuration at a time.
    pub fn interfere_by_helicity(
        &self,
        born: &BornFlows,
        amplitudes: &FlowAmplitudes,
    ) -> Vec<Interference> {
        assert_eq!(born.n_helicities(), amplitudes.n_helicities());
        (0..born.n_helicities())
            .map(|h| self.normalised(projection(born.flows(h), amplitudes.flows(h))))
            .collect()
    }

    /// `Σ_colours M_0* M_1` over `(4π)^ε/Γ(1−ε)` as the subtraction's coefficients.
    fn normalised(&self, sum: Estimate) -> Interference {
        let factor = 2.0 / self.unit;
        let value = LaurentCoefficients {
            double_pole: factor * sum.value.double_pole.re,
            single_pole: factor * sum.value.single_pole.re,
            finite: factor * sum.value.finite.re,
        };
        Interference {
            value,
            error: factor * sum.error,
        }
    }

    fn alone(&self, diagram: usize) -> Topology {
        Topology::new(&[diagram], &self.terms, self.helicities(), &self.model)
    }

    /// The overlaps of the sum over `topologies` with every flow for the helicity
    /// configurations `rows`, with `external` giving the external wavefunctions of one. The
    /// other rows are zero.
    fn projected(
        &self,
        topologies: &[Topology],
        rows: &[usize],
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
        external: &dyn Fn(&LoopWalk, usize) -> Vec<WaveformSlot<f64>>,
    ) -> Result<FlowAmplitudes, TensorError> {
        let n_flows = self.born.n_flows();
        let mut values = vec![Estimate::default(); self.helicities().len() * n_flows];
        for topology in topologies {
            let denominators = self.denominators(topology, momenta);
            let bound: Vec<_> = (topology.groups.iter())
                .map(|(group, sum)| (group, sum.bind(&self.model, momenta, rows, external)))
                .collect();
            for &h in rows {
                for f in 0..n_flows {
                    let mut numerator = Numerator::zero(topology.rank);
                    for (group, sum) in &bound {
                        let weighted = sum.sum(&[h], |_, walk, chain| {
                            let term = &self.terms[group[walk]];
                            term.colour.flows(term.choices[chain])[f]
                        });
                        numerator.add_scaled(Complex64::ONE, &weighted);
                    }
                    let term = integral(mu_r2, &denominators, &numerator)?;
                    add(&mut values[h * n_flows + f], term);
                }
            }
        }
        Ok(FlowTable::new(n_flows, values))
    }

    /// The propagators of the diagrams of `topology`, and their offsets.
    fn denominators(&self, topology: &Topology, momenta: &[LorentzVector<f64>]) -> Denominators {
        let walk = &self.terms[topology.first()].walk;
        walk.denominators(&self.model, momenta)
    }

    /// The sum of the numerators of `topology`, weighted, over the helicity configurations
    /// `rows`.
    fn numerator(
        &self,
        topology: &Topology,
        momenta: &[LorentzVector<f64>],
        rows: &[usize],
        weight: impl Fn(usize, &BoundColorProjection<f64>, usize) -> Complex64,
    ) -> Numerator {
        let mut numerator = Numerator::zero(topology.rank);
        for (group, sum) in &topology.groups {
            let bound = sum.bind(&self.model, momenta, rows, &|walk, h| {
                walk.external_wavefunctions(&self.model, momenta, &self.helicities()[h])
            });
            let weighted = bound.sum(rows, |h, walk, chain| {
                let term = &self.terms[group[walk]];
                weight(h, &term.colour, term.choices[chain])
            });
            numerator.add_scaled(Complex64::ONE, &weighted);
        }
        numerator
    }

    /// The integral of the [`numerator`](Self::numerator) of `topology`.
    fn integral(
        &self,
        topology: &Topology,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
        rows: &[usize],
        weight: impl Fn(usize, &BoundColorProjection<f64>, usize) -> Complex64,
    ) -> Result<Estimate, TensorError> {
        let numerator = self.numerator(topology, momenta, rows, weight);
        integral(mu_r2, &self.denominators(topology, momenta), &numerator)
    }
}

/// The propagators of a loop, and the offsets `p_1 … p_{N−1}` behind their invariants.
type Denominators = (Propagators, Vec<LorentzVector<f64>>);

/// The external legs that enter at each loop vertex, in the order of the cycle: what
/// fixes the loop's propagators, but for their masses, and the offsets.
fn legs_by_vertex(diagram: &LoopDiagram) -> Vec<Vec<usize>> {
    let legs = diagram.cycle().iter().map(|vertex| {
        let mut legs: Vec<usize> = vertex
            .trees
            .iter()
            .flat_map(|t| &t.legs)
            .map(|leg| leg.0)
            .collect();
        legs.sort_unstable();
        legs
    });
    legs.collect()
}

/// The configurations whose Born flows are not all rounding.
fn interfering(born: &BornFlows) -> Vec<usize> {
    let size = |h: usize| born.flows(h).iter().map(|j| j.norm()).fold(0.0, f64::max);
    let largest = (0..born.n_helicities()).map(size).fold(0.0, f64::max);
    (0..born.n_helicities())
        .filter(|&h| size(h) > VANISHING_BORN * largest)
        .collect()
}

/// `Σ_f J_f* a_f`.
fn projection(born: &[Complex64], amplitudes: &[Estimate]) -> Estimate {
    let mut sum = Estimate::default();
    for (jamp, &a) in born.iter().zip(amplitudes) {
        add(&mut sum, scaled(a, jamp.conj()));
    }
    sum
}

/// `i/(16π²)` times the integral of `numerator` over the propagators.
fn integral(
    mu_r2: f64,
    (propagators, offsets): &Denominators,
    numerator: &Numerator,
) -> Result<Estimate, TensorError> {
    let estimate = match integrate_numerator(mu_r2, propagators, offsets, numerator, ACCURACY) {
        Ok(integral) => integral.estimate,
        Err(IntegrationError::Unstable { best, .. }) => best.estimate,
        Err(IntegrationError::Tensor(error)) => return Err(error),
    };
    Ok(scaled(estimate, Complex64::new(0.0, LOOP_PREFACTOR)))
}

impl From<Laurent> for Estimate {
    /// A value known to the last bit.
    fn from(value: Laurent) -> Self {
        Estimate { value, error: 0.0 }
    }
}

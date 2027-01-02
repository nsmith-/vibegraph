//! The squared amplitude of a process whose first diagrams are one-loop diagrams.
//!
//! Without a tree at the same coupling orders there is nothing for the loops to interfere
//! with: the leading contribution to the cross section is the loop amplitude squared. It
//! needs what the interference does not, the whole amplitude of every helicity
//! configuration, with a colour basis of its own.
//!
//! # Colour
//!
//! The reduced colour structures of the diagrams, `C_f`, made linearly independent, are the
//! basis. With the overlaps `a_f(λ) = ⟨C_f|A(λ)⟩` and the Gram matrix `G_fg = ⟨C_f|C_g⟩`,
//! which is real,
//!
//! ```text
//! Σ_colours |A(λ)|² = Σ_fg a_f(λ)* (G⁻¹)_fg a_g(λ).
//! ```
//!
//! # Poles
//!
//! Every diagram has poles in `ε`, and the amplitude has none: with no tree there is no
//! counterterm to cancel an ultraviolet pole and no soft or collinear emission from a lower
//! order to cancel an infrared one. That is a property of the sum and not of its terms, so
//! it is checked at every point: [`InducedAmplitude::squared`] gives no value where
//! the poles are more than rounding. A set of coupling orders at which the process does have
//! a tree fails there. Without poles the amplitude does not depend on the scale of the
//! integrals, nor on the normalisation of the poles.
//!
//! The rational terms of the numerators' other dimensions are the `R2` vertices of the loop
//! model, as in the [renormalised amplitude](super::renormalised).
//!
//! # Where the integrals are done
//!
//! The diagrams with the same propagators are one topology, whose tensor integrals are
//! reduced once at a point and contracted with one numerator for each helicity
//! configuration and colour structure ([`integrate_all`]).

use std::collections::BTreeMap;

use num_complex::Complex64;
use num_rational::Ratio;
use num_traits::{CheckedMul, CheckedSub, One, Zero};
use thiserror::Error;

use super::anomaly::refuse_uncancelled;
use super::{
    add, legs_by_vertex, provider, scaled, Estimate, FlowAmplitudes, FlowTable,
    LoopAmplitudeRefusal, Term, Topology,
};
use crate::diagrams::DiagramSet;
use crate::helas::color::colorize::try_cf_entry;
use crate::helas::color::ImmutableString;
use crate::helas::eval::vertex_layer::WaveformSlot;
use crate::helas::eval::{cartesian_helicity_product, helicity_states};
use crate::helas::repr::lorentz::LorentzVector;
use crate::oneloop::color::{BornColor, BoundColorProjection};
use crate::oneloop::counterterm::{CountertermError, Counterterms};
use crate::oneloop::diagrams::induced::enumerate_induced;
use crate::oneloop::diagrams::{LoopContent, LoopDiagram, LoopDiagramSet, Omitted};
use crate::oneloop::numerator::{LoopWalk, LOOP_PREFACTOR};
use crate::oneloop::scalar::ClosedForm;
use crate::oneloop::tensor::batch::integrate_all;
use crate::oneloop::tensor::contraction::Numerator;
use crate::oneloop::tensor::reduction::TensorError;
use crate::ufo::loop_model::{LoopInputs, LoopModel, RegularisationScheme};
use crate::ufo::particles::ParticleId;
use crate::ufo::EvaluatedModel;

/// The bound asked of the integrals of a topology, relative to the largest of them. As for
/// the interference, it is the bound on the sum that decides whether a value is used.
const TARGET: f64 = 1e-9;

/// A squared amplitude is given if its relative rounding error is below this, and its poles
/// are.
const CUT: f64 = 1e-2;

/// How many times the differences it is measured by the error of a value is taken to be:
/// they are draws of the rounding error, not bounds on it.
const SAFETY: f64 = 10.0;

/// Why a process has no loop-induced amplitude here.
#[derive(Debug, Error)]
pub enum InducedRefusal {
    /// The same refusals as those of an amplitude with a Born.
    #[error(transparent)]
    Loops(#[from] LoopAmplitudeRefusal),
    #[error(
        "'{subprocess}' has no one-loop diagram with the coupling orders {orders} among the \
         particles allowed in the loops ({} left out for their particles, {} as electroweak)",
        .omitted.not_allowed, .omitted.electroweak
    )]
    NoDiagrams {
        subprocess: String,
        orders: String,
        omitted: Omitted,
    },
    #[error("the colour structures of '{subprocess}' have a Gram matrix outside the range of the exact arithmetic")]
    Gram { subprocess: String },
    #[error(
        "the colour contraction of two structures of '{subprocess}' leaves {rest} uncontracted"
    )]
    Uncontracted { subprocess: String, rest: String },
}

/// Why there is no squared amplitude at a point.
#[derive(Debug, Error)]
pub enum InducedPointError {
    #[error(transparent)]
    Integral(#[from] TensorError),
    #[error(transparent)]
    Counterterm(#[from] CountertermError),
    /// The poles exceed the rounding error: the amplitude is not finite, and its finite part
    /// means nothing by itself.
    #[error("the amplitude has poles of relative size {poles:.1e}, above the rounding bound {error:.1e}")]
    Divergent { poles: f64, error: f64 },
    #[error("the rounding error of the squared amplitude is {error:.1e} of it")]
    Inaccurate { error: f64 },
}

/// The one-loop diagrams of one process at one set of coupling orders and one parameter
/// card, to be squared.
pub struct InducedAmplitude {
    model: EvaluatedModel,
    subprocess: String,
    external: Vec<ParticleId>,
    n_in: usize,
    helicities: Vec<Vec<i32>>,
    terms: Vec<Term>,
    topologies: Vec<Topology>,
    counterterms: Counterterms,
    /// Per counterterm diagram.
    colours: Vec<BoundColorProjection<f64>>,
    #[cfg(test)]
    basis: Vec<ImmutableString>,
    /// The inverse of the Gram matrix of the colour structures, row-major.
    inverse_gram: Vec<f64>,
    n_flows: usize,
    average: f64,
    alpha_s_power: i64,
    omitted: Omitted,
}

impl std::fmt::Debug for InducedAmplitude {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InducedAmplitude")
            .field("subprocess", &self.subprocess)
            .field("diagrams", &self.terms.len())
            .field("topologies", &self.topologies.len())
            .field("flows", &self.n_flows)
            .field("helicities", &self.helicities.len())
            .field("omitted", &self.omitted)
            .finish_non_exhaustive()
    }
}

impl InducedAmplitude {
    /// The amplitude of `process`, of which only the external legs and their polarizations
    /// are read, with the powers `orders` of the coupling orders and loops of `content`.
    ///
    /// `model` must be an evaluation of `counterterms.model()`. Nothing here looks for a tree
    /// diagram at these orders; see [the module](self) for what becomes of one.
    pub fn compile(
        process: &DiagramSet,
        orders: &BTreeMap<String, i64>,
        counterterms: &LoopModel,
        model: &EvaluatedModel,
        content: &LoopContent,
    ) -> Result<Self, InducedRefusal> {
        let loops = enumerate_induced(process, orders, model.model(), content)
            .map_err(LoopAmplitudeRefusal::from)?;
        if loops.diagrams.is_empty() {
            return Err(InducedRefusal::NoDiagrams {
                subprocess: process.label(),
                orders: orders_text(orders),
                omitted: loops.omitted,
            });
        }
        refuse_uncancelled(process, model, &loops.diagrams)?;
        let power = orders.get("QCD").copied().unwrap_or(0);
        Self::of_diagrams(process, power, counterterms, model, content, loops)
    }

    /// Prepare `loops`, whose diagrams have the power `alpha_s_power` of `g`, and their
    /// counterterms.
    fn of_diagrams(
        process: &DiagramSet,
        alpha_s_power: i64,
        counterterms: &LoopModel,
        model: &EvaluatedModel,
        content: &LoopContent,
        loops: LoopDiagramSet,
    ) -> Result<Self, InducedRefusal> {
        let ufo = model.model().as_ref();
        let subprocess = process.label();
        let process = &DiagramSet {
            diagrams: Vec::new(),
            ..process.clone()
        };
        let LoopDiagramSet { diagrams, omitted } = loops;
        let in_diagram = |diagram, source| LoopAmplitudeRefusal::Colour {
            subprocess: subprocess.clone(),
            diagram,
            source,
        };
        let in_counterterms = |source| LoopAmplitudeRefusal::Counterterm {
            subprocess: subprocess.clone(),
            source,
        };
        // Everything that can fail in the couplings at a point fails here, except the scale.
        counterterms
            .evaluate(model, inputs(1.0))
            .map_err(|error| in_counterterms(error.into()))?;

        // What is projected on no structure only collects the structures there are.
        let species = content.species(ufo);
        let mut met = BornColor::new(Vec::new());
        for (d, diagram) in diagrams.iter().enumerate() {
            met.loop_diagram(ufo, diagram)
                .map_err(|source| in_diagram(d, source))?;
        }
        Counterterms::compile(process, &diagrams, counterterms, &species, &mut met)
            .map_err(in_counterterms)?;
        let (basis, inverse_gram) = independent(&subprocess, met.structures())?;

        let mut flows = BornColor::new(basis.clone());
        let external = diagrams[0]
            .legs()
            .iter()
            .map(|leg| leg.particle)
            .collect::<Vec<_>>();
        let states = helicity_states(ufo, &external, &process.polarizations)
            .map_err(LoopAmplitudeRefusal::from)?;
        let n_in = process.particles_in.len();
        let average: f64 = states[..n_in]
            .iter()
            .zip(&external)
            .map(|(states, &p)| states.len() as f64 * f64::from(ufo.particle(p).color.abs()))
            .product();
        let helicities = cartesian_helicity_product(&states);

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
            let projection = flows
                .loop_diagram(ufo, diagram)
                .map_err(|source| in_diagram(d, source))?;
            let choices = walk.chains().iter().map(|chain| {
                projection
                    .choice(chain)
                    .expect("the colour walk visits the structures the vertices have couplings for")
            });
            topologies
                .entry(propagators_of(diagram, model))
                .or_default()
                .push(d);
            terms.push(Term {
                choices: choices.collect(),
                colour: projection.bind(),
                walk: walk.into(),
            });
        }
        let topologies = topologies
            .values()
            .map(|diagrams| Topology::new(diagrams, &terms, &helicities, model))
            .collect();
        let counterterms =
            Counterterms::compile(process, &diagrams, counterterms, &species, &mut flows)
                .map_err(in_counterterms)?;
        Ok(InducedAmplitude {
            model: model.clone(),
            colours: (counterterms.diagrams().iter())
                .map(|d| d.projection.bind())
                .collect(),
            n_flows: flows.n_flows(),
            #[cfg(test)]
            basis,
            subprocess,
            external,
            n_in,
            helicities,
            terms,
            topologies,
            counterterms,
            inverse_gram,
            average: 1.0 / average,
            alpha_s_power,
            omitted,
        })
    }

    /// The external particles, incoming first.
    pub fn external_particles(&self) -> &[ParticleId] {
        &self.external
    }

    /// The number of incoming legs.
    pub fn n_in(&self) -> usize {
        self.n_in
    }

    /// The parameter values the amplitude is evaluated at.
    pub fn model(&self) -> &EvaluatedModel {
        &self.model
    }

    /// The helicity configurations of the external legs.
    pub fn helicities(&self) -> &[Vec<i32>] {
        &self.helicities
    }

    /// The number of loop diagrams.
    pub fn n_diagrams(&self) -> usize {
        self.terms.len()
    }

    /// The number of sets of diagrams that share their propagators, each of them one tensor
    /// reduction at a point.
    pub fn n_topologies(&self) -> usize {
        self.topologies.len()
    }

    /// The number of independent colour structures.
    pub fn n_flows(&self) -> usize {
        self.n_flows
    }

    /// The loop diagrams that were left out.
    pub fn omitted(&self) -> &Omitted {
        &self.omitted
    }

    /// The power `n` of the coupling in `Σ|A|² ∝ αs^n`: the power of `g` in the amplitude,
    /// which holds the couplings of the loop.
    pub fn alpha_s_power(&self) -> i64 {
        self.alpha_s_power
    }

    /// One over the number of spin and colour states of the incoming legs, by which
    /// [`squared`](Self::squared) is to be multiplied. It holds no factor for identical
    /// outgoing particles.
    pub fn average(&self) -> f64 {
        self.average
    }

    /// The overlaps `a_f(λ)` of the amplitude with its colour structures, one row per
    /// helicity configuration, with the integrals at the scale `μ² = mu2`.
    pub fn flow_amplitudes(
        &self,
        momenta: &[LorentzVector<f64>],
        mu2: f64,
    ) -> Result<FlowAmplitudes, InducedPointError> {
        self.altered_flow_amplitudes(momenta, mu2, &|_| {})
    }

    /// [`flow_amplitudes`](Self::flow_amplitudes) with the external wavefunctions, by leg,
    /// changed by `alter` first.
    fn altered_flow_amplitudes(
        &self,
        momenta: &[LorentzVector<f64>],
        mu2: f64,
        alter: &dyn Fn(&mut [WaveformSlot<f64>]),
    ) -> Result<FlowAmplitudes, InducedPointError> {
        let n_flows = self.n_flows;
        let mut values = self.loop_flows(momenta, mu2, alter)?;
        let bound = self.counterterms.bind(&self.model, inputs(mu2.sqrt()))?;
        for (row, helicities) in values.chunks_mut(n_flows).zip(&self.helicities) {
            let diagrams = bound.evaluate(momenta, helicities, alter);
            for (colour, chains) in self.colours.iter().zip(diagrams) {
                for (chain, amplitude) in chains.into_iter().enumerate() {
                    for (sum, &overlap) in row.iter_mut().zip(colour.flows(chain)) {
                        add(sum, Estimate::from(amplitude * overlap));
                    }
                }
            }
        }
        Ok(FlowTable::new(n_flows, values))
    }

    /// The part of the diagrams with a loop, without the rational terms.
    fn loop_flows(
        &self,
        momenta: &[LorentzVector<f64>],
        mu2: f64,
        alter: &dyn Fn(&mut [WaveformSlot<f64>]),
    ) -> Result<Vec<Estimate>, TensorError> {
        assert_eq!(momenta.len(), self.external.len(), "one momentum per leg");
        let rows: Vec<usize> = (0..self.helicities.len()).collect();
        let external = |walk: &LoopWalk, h: usize| {
            let mut external =
                walk.external_wavefunctions(&self.model, momenta, &self.helicities[h]);
            alter(&mut external);
            external
        };
        let prefactor = Complex64::new(0.0, LOOP_PREFACTOR);
        let mut values = vec![Estimate::default(); rows.len() * self.n_flows];
        for topology in &self.topologies {
            let walk = &self.terms[topology.first()].walk;
            let (propagators, offsets) = walk.denominators(&self.model, momenta);
            let bound: Vec<_> = (topology.groups.iter())
                .map(|(group, sum)| (group, sum.bind(&self.model, momenta, &rows, &external)))
                .collect();
            let mut numerators = Vec::with_capacity(values.len());
            for &h in &rows {
                for f in 0..self.n_flows {
                    let mut numerator = Numerator::zero(topology.rank);
                    for (group, sum) in &bound {
                        let weighted = sum.sum(&[h], |_, walk, chain| {
                            let term = &self.terms[group[walk]];
                            term.colour.flows(term.choices[chain])[f]
                        });
                        numerator.add_scaled(Complex64::ONE, &weighted);
                    }
                    numerators.push(numerator);
                }
            }
            let integrals = integrate_all(
                &ClosedForm::new(mu2),
                ClosedForm::PRECISION,
                &propagators,
                &offsets,
                &numerators,
                TARGET,
            )?;
            for (value, integral) in values.iter_mut().zip(integrals) {
                add(value, scaled(integral, prefactor));
            }
        }
        Ok(values)
    }

    /// `Σ_colours |A(λ)|²` of one row of a table, for the coefficient of it that `part`
    /// picks.
    fn colour_sum(&self, row: &[Estimate], part: impl Fn(&Estimate) -> Complex64) -> f64 {
        let n = self.n_flows;
        let mut sum = 0.0;
        for (f, a) in row.iter().enumerate() {
            for (g, b) in row.iter().enumerate() {
                sum += (part(a).conj() * part(b)).re * self.inverse_gram[f * n + g];
            }
        }
        sum
    }

    /// `Σ_colours |A(λ)|²` of every helicity configuration, in the order of
    /// [`helicities`](Self::helicities), where the amplitude is finite and accurate.
    ///
    /// The average over the initial states is not in it.
    pub fn squared_by_helicity(
        &self,
        momenta: &[LorentzVector<f64>],
    ) -> Result<Vec<f64>, InducedPointError> {
        self.squared_by_helicity_at(momenta, invariant_mass_squared(&momenta[..self.n_in]))
    }

    /// [`squared_by_helicity`](Self::squared_by_helicity) with the scale of the integrals
    /// given, on which the result does not depend.
    ///
    /// The running bound on the rounding is a guarantee, and towards a collinear limit it
    /// can be a billion times the error. Where it is above the cut the error is
    /// measured instead, by what the poles are, which would be zero, and by the change when
    /// all the momenta turn, which would be none.
    fn squared_by_helicity_at(
        &self,
        momenta: &[LorentzVector<f64>],
        mu2: f64,
    ) -> Result<Vec<f64>, InducedPointError> {
        let found = self.evaluated(momenta, mu2)?;
        // A bound that is no number is no bound, so the comparisons are made this way round.
        if found.bound <= CUT * found.norm.max(found.poles) {
            return if found.poles <= CUT * found.norm {
                Ok(found.squared)
            } else {
                Err(InducedPointError::Divergent {
                    poles: found.poles / found.norm,
                    error: found.bound / found.norm,
                })
            };
        }
        let other = self.evaluated(&provider::turned(momenta), mu2)?;
        let changes = found.squared.iter().zip(&other.squared);
        let change = changes.map(|(a, b)| (a - b).abs()).sum::<f64>() / found.norm.powi(2);
        let error = SAFETY * (change + 2.0 * (found.poles + other.poles) / found.norm);
        if error <= CUT {
            Ok(found.squared)
        } else {
            Err(InducedPointError::Inaccurate { error })
        }
    }

    fn evaluated(
        &self,
        momenta: &[LorentzVector<f64>],
        mu2: f64,
    ) -> Result<Evaluated, InducedPointError> {
        let flows = self.flow_amplitudes(momenta, mu2)?;
        let rows = || (0..flows.n_helicities()).map(|h| flows.flows(h));
        let squared: Vec<f64> = rows()
            .map(|row| self.colour_sum(row, |a| a.value.finite))
            .collect();
        let pole = |part: fn(&Estimate) -> Complex64| -> f64 {
            let squares = rows().map(|row| self.colour_sum(row, part));
            squares.sum::<f64>().sqrt()
        };
        let errors = rows().map(|row| {
            let n = self.n_flows;
            let of = |f: usize, g: usize| {
                row[f].error * self.inverse_gram[f * n + g].abs() * row[g].error
            };
            (0..n)
                .flat_map(|f| (0..n).map(move |g| (f, g)))
                .map(|(f, g)| of(f, g))
                .sum::<f64>()
        });
        Ok(Evaluated {
            norm: squared.iter().sum::<f64>().sqrt(),
            poles: pole(|a| a.value.double_pole) + pole(|a| a.value.single_pole),
            // Twice, for the square.
            bound: 2.0 * errors.sum::<f64>().sqrt(),
            squared,
        })
    }

    /// `Σ_λ Σ_colours |A(λ)|²` at the model's `αs`, where the amplitude is finite and
    /// accurate. At another coupling it is `(αs'/αs)^n` times this, with the
    /// [power](Self::alpha_s_power) `n`.
    pub fn squared(&self, momenta: &[LorentzVector<f64>]) -> Result<f64, InducedPointError> {
        Ok(self.squared_by_helicity(momenta)?.iter().sum())
    }
}

/// The amplitude at a point, with what its accuracy is judged by. The last three are norms
/// over colours and helicities, in which the norm of a sum is at most the sum of the norms.
struct Evaluated {
    /// `Σ_colours |A(λ)|²` of the finite parts.
    squared: Vec<f64>,
    norm: f64,
    poles: f64,
    /// A bound on twice the rounding error of the amplitude.
    bound: f64,
}

/// `QCD=2 QED=2` and the like.
pub(crate) fn orders_text(orders: &BTreeMap<String, i64>) -> String {
    let powers: Vec<String> = orders
        .iter()
        .filter(|(_, &n)| n != 0)
        .map(|(order, n)| format!("{order}={n}"))
        .collect();
    powers.join(" ")
}

fn invariant_mass_squared(momenta: &[LorentzVector<f64>]) -> f64 {
    let sum = |component: fn(&LorentzVector<f64>) -> f64| momenta.iter().map(component).sum();
    let [e, x, y, z]: [f64; 4] = [
        sum(|p| p.e()),
        sum(|p| p.px()),
        sum(|p| p.py()),
        sum(|p| p.pz()),
    ];
    e * e - x * x - y * y - z * z
}

/// What fixes the propagators of `diagram` at every point: the external legs that enter at
/// each loop vertex, and the masses of the loop's lines.
fn propagators_of(diagram: &LoopDiagram, model: &EvaluatedModel) -> (Vec<Vec<usize>>, Vec<u64>) {
    let masses = diagram.loop_props().iter();
    let masses = masses.map(|p| model.mass(p.particle).to_bits());
    (legs_by_vertex(diagram), masses.collect())
}

/// The first of `structures` that are linearly independent, and the inverse of their Gram
/// matrix, row-major. Exact up to the conversion of the inverse.
fn independent(
    subprocess: &str,
    structures: Vec<ImmutableString>,
) -> Result<(Vec<ImmutableString>, Vec<f64>), InducedRefusal> {
    let overflow = || InducedRefusal::Gram {
        subprocess: subprocess.to_owned(),
    };
    let overlap = |a: &ImmutableString, b: &ImmutableString| {
        try_cf_entry(a, b)
            .map(|q| Ratio::new(i128::from(*q.numer()), i128::from(*q.denom())))
            .map_err(|rest| InducedRefusal::Uncontracted {
                subprocess: subprocess.to_owned(),
                rest: format!("{rest:?}"),
            })
    };
    let mut basis: Vec<ImmutableString> = Vec::new();
    let mut inverse: Vec<Vec<Ratio<i128>>> = Vec::new();
    for structure in structures {
        // The inverse of a matrix bordered by one more row, from its Schur complement: the
        // squared norm of the part of the new structure that the basis does not span.
        let row = basis
            .iter()
            .map(|b| overlap(b, &structure))
            .collect::<Result<Vec<_>, _>>()?;
        let components = inverse
            .iter()
            .map(|line| dot(line, &row))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(overflow)?;
        let norm = overlap(&structure, &structure)?;
        let rest = dot(&components, &row)
            .and_then(|spanned| norm.checked_sub(&spanned))
            .ok_or_else(overflow)?;
        if rest.is_zero() {
            continue;
        }
        let scale = Ratio::<i128>::one() / rest;
        let bordered = || -> Option<Vec<Vec<Ratio<i128>>>> {
            let scaled: Vec<_> = (components.iter())
                .map(|c| c.checked_mul(&scale))
                .collect::<Option<_>>()?;
            let mut larger = Vec::with_capacity(inverse.len() + 1);
            for (line, c) in inverse.iter().zip(&components) {
                let mut next = Vec::with_capacity(line.len() + 1);
                for (entry, s) in line.iter().zip(&scaled) {
                    next.push(entry.checked_sub(&-c.checked_mul(s)?)?);
                }
                next.push(-c.checked_mul(&scale)?);
                larger.push(next);
            }
            let mut last: Vec<_> = scaled.iter().map(|s| -*s).collect();
            last.push(scale);
            larger.push(last);
            Some(larger)
        };
        inverse = bordered().ok_or_else(overflow)?;
        basis.push(structure);
    }
    let inverse = inverse
        .iter()
        .flatten()
        .map(|q| *q.numer() as f64 / *q.denom() as f64)
        .collect();
    Ok((basis, inverse))
}

fn dot(a: &[Ratio<i128>], b: &[Ratio<i128>]) -> Option<Ratio<i128>> {
    a.iter().zip(b).try_fold(Ratio::zero(), |sum, (x, y)| {
        sum.checked_sub(&-x.checked_mul(y)?)
    })
}

fn inputs(mu_r: f64) -> LoopInputs {
    LoopInputs {
        mu_r,
        scheme: RegularisationScheme::THooftVeltman,
    }
}

#[cfg(test)]
pub(crate) mod tests;

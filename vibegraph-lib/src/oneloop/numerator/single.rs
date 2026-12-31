//! The numerators of one diagram by itself: its walk through the vertices' kernels, one
//! chain and one helicity assignment at a time, with nothing shared between two of them.
//!
//! The amplitude takes its numerators from [`sum`](super::sum), which visits an equal step
//! of several diagrams once. This is what that sum is compared with, and what the tests of
//! a single diagram read.

use num_complex::Complex64;

use super::affine::Affine;
use super::walk::{entering, propagator_operator, scale_of, Line, Passage};
use super::LoopWalk;
use crate::helas::eval::vertex_layer::WaveformSlot;
use crate::helas::repr::lorentz::LorentzVector;
use crate::oneloop::tensor::contraction::{below, Numerator, RAISED};
use crate::oneloop::tensor::reduction::Propagators;
use crate::ufo::EvaluatedModel;

/// The integrand of one diagram at one phase-space point and helicity assignment.
#[derive(Clone, Debug)]
pub struct LoopIntegrand {
    /// The loop propagators, all massless, with the invariants `(p_j − p_k)²`. One that
    /// is the squared momentum of a single external leg is that leg's squared mass
    /// exactly, so it is `0.0` for a massless leg.
    pub propagators: Propagators,
    /// The offset momenta `p_1 … p_{N−1}`; `p_0 = 0`.
    pub offsets: Vec<LorentzVector<f64>>,
    /// The numerators, in the order of [`LoopWalk::chains`].
    pub numerators: Vec<Numerator>,
}

impl LoopWalk {
    /// The degree of the numerators in the loop momentum.
    pub(super) fn rank(&self) -> usize {
        self.powers.iter().sum()
    }

    /// The integrand at external `momenta` (physical, energies positive) and
    /// `helicities`, in the order of the diagram's legs.
    ///
    /// # Panics
    ///
    /// If either list does not have one entry per external leg.
    pub fn evaluate(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
        helicities: &[i32],
    ) -> LoopIntegrand {
        let external = self.external_wavefunctions(model, momenta, helicities);
        self.evaluate_external(model, momenta, &external)
    }

    /// [`evaluate`](Self::evaluate) with these wavefunctions on the external legs, in
    /// the legs' order; `momenta` must be the ones they carry.
    pub(in crate::oneloop) fn evaluate_external(
        &self,
        model: &EvaluatedModel,
        momenta: &[LorentzVector<f64>],
        external: &[WaveformSlot<f64>],
    ) -> LoopIntegrand {
        let (propagators, offsets) = self.denominators(model, momenta);
        let from_first = self.offsets(momenta);
        let numerators = self
            .chains
            .iter()
            .map(|chain| {
                let attached = self.attached_currents(model, external, chain);
                self.numerator(model, chain, &attached, &from_first)
            })
            .collect();
        LoopIntegrand {
            propagators,
            offsets,
            numerators,
        }
    }

    /// The currents attached at each loop vertex, as [`attached_at`](Self::attached_at)
    /// gives them.
    pub(super) fn attached_currents(
        &self,
        model: &EvaluatedModel,
        external: &[WaveformSlot<f64>],
        chain: &[u8],
    ) -> Vec<Vec<WaveformSlot<f64>>> {
        (0..self.lines.len())
            .map(|k| self.attached_at(model, external, chain, k))
            .collect()
    }

    /// The vertices and propagator numerators the walk meets, `V_0, D_1, V_1, …, D_0`,
    /// with `attached` at the loop vertices and `offsets` `p_0 … p_{N−1}`.
    pub(super) fn operators(
        &self,
        model: &EvaluatedModel,
        chain: &[u8],
        attached: &[Vec<WaveformSlot<f64>>],
        offsets: &[LorentzVector<f64>],
    ) -> Vec<Affine> {
        let n = self.lines.len();
        let currents = attached.iter().flatten().map(entering);
        let unit = scale_of(currents.chain(offsets.iter().copied()));
        (0..n)
            .flat_map(|k| {
                let next = (k + 1) % n;
                let plan = &self.vertices[k];
                let passage = Passage {
                    vertex: plan.at_colour(chain[k]),
                    position: plan.loop_position(),
                    line_in: self.lines[k],
                };
                [
                    passage.vertex_operator(model, &attached[k], offsets[k], unit),
                    propagator_operator(self.lines[next], offsets[next], unit),
                ]
            })
            .collect()
    }

    pub(super) fn numerator(
        &self,
        model: &EvaluatedModel,
        chain: &[u8],
        attached: &[Vec<WaveformSlot<f64>>],
        offsets: &[LorentzVector<f64>],
    ) -> Numerator {
        let operators = self.operators(model, chain, attached, offsets);
        let mut numerator = trace(self.lines[0], &operators, self.rank());
        let constant = self.constant(chain);
        for coefficient in numerator.coefficients_mut() {
            *coefficient *= constant;
        }
        numerator
    }
}

impl Affine {
    /// The operator applied to a line's value, one polynomial per component, of degree
    /// at most `degree`.
    pub(super) fn apply(&self, value: &[Numerator; 4], degree: usize) -> [Numerator; 4] {
        std::array::from_fn(|out| {
            let mut sum = Numerator::zero(value[0].rank());
            for (i, component) in value.iter().enumerate() {
                let slope = self.linear.map(|l| l.map(|m| m[out][i]));
                add_product(&mut sum, component, degree, self.constant[out][i], slope);
            }
            sum
        })
    }
}

/// `sum += p · (constant + Σ_μ slope[μ] q^μ)`, for `p` of degree at most `degree`.
///
/// # Panics
///
/// If the product has a monomial of higher degree than `sum` has room for.
fn add_product(
    sum: &mut Numerator,
    p: &Numerator,
    degree: usize,
    constant: Complex64,
    slope: Option<[Complex64; 4]>,
) {
    let from = &p.coefficients()[..below(degree + 1)];
    let to = sum.coefficients_mut();
    if constant != Complex64::ZERO {
        for (to, &c) in to.iter_mut().zip(from) {
            *to += c * constant;
        }
    }
    for (mu, &a) in slope.iter().flatten().enumerate() {
        if a != Complex64::ZERO {
            for (raised, &c) in RAISED.iter().zip(from) {
                to[raised[mu]] += c * a;
            }
        }
    }
}

/// The trace of the product of `operators`, the first acting first, over the index of
/// `line`, on which the product begins and ends.
fn trace(line: Line, operators: &[Affine], rank: usize) -> Numerator {
    let mut total = Numerator::zero(rank);
    for i in 0..line.dimension() {
        let mut value = [Numerator::zero(rank); 4];
        *value[i].coefficient_mut(&[]) = Complex64::ONE;
        let mut degree = 0;
        for operator in operators {
            value = operator.apply(&value, degree);
            degree += usize::from(operator.linear.is_some());
        }
        total.add_scaled(Complex64::ONE, &value[i]);
    }
    total
}

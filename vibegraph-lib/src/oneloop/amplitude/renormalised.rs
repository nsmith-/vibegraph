//! The loop diagrams with their rational terms and counterterms.

use num_complex::Complex64;
use thiserror::Error;

use super::{
    add, interfering, BornFlows, FlowAmplitudes, FlowTable, Interference, LoopAmplitude,
    LoopAmplitudeRefusal,
};
use crate::diagrams::DiagramSet;
use crate::helas::eval::vertex_layer::WaveformSlot;
use crate::helas::eval::BoundAmplitude;
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::insertion::{BornPoint, LaurentCoefficients};
use crate::oneloop::color::{BornColor, BoundColorProjection};
use crate::oneloop::counterterm::{CountertermError, Counterterms};
use crate::oneloop::diagrams::{enumerate_loops, LoopContent, LoopDiagramSet};
use crate::oneloop::laurent::Laurent;
use crate::oneloop::tensor::reduction::TensorError;
use crate::oneloop::tensor::Estimate;
use crate::ufo::loop_model::{LoopInputs, LoopModel, RegularisationScheme};
use crate::ufo::EvaluatedModel;

/// Why there is no value at a point.
#[derive(Debug, Error)]
pub enum PointError {
    #[error(transparent)]
    Integral(#[from] TensorError),
    #[error(transparent)]
    Counterterm(#[from] CountertermError),
    /// The value is there, with its bound, for a caller that has a use for it.
    #[error("the rounding bound {:.1e} is above {cut:.0e} of the result {:?}", .best.error, .best.value)]
    Inaccurate { best: Interference, cut: f64 },
}

/// The renormalised one-loop amplitude of one Born subprocess at one parameter card.
///
/// It is the sum of a [`LoopAmplitude`] and the [`Counterterms`] of the same loop content:
/// the rational terms of the 't Hooft–Veltman scheme, the coupling in MS-bar with the quark
/// flavours of the content, and the external legs' wavefunction constants. Quarks that are
/// not in the content are in none of the three; `αs` is that of the theory without them. A
/// massive quark of the content is subtracted at zero momentum, so `αs` is that of the
/// massless flavours either way.
///
/// The tables follow the conventions of [`LoopAmplitude`], whose methods
/// [`interfere`](LoopAmplitude::interfere) and
/// [`interfere_by_helicity`](LoopAmplitude::interfere_by_helicity) take them.
pub struct RenormalisedAmplitude {
    loops: LoopAmplitude,
    counterterms: Counterterms,
    /// Per counterterm diagram.
    colours: Vec<BoundColorProjection<f64>>,
    /// Massless quark flavours in the loops.
    n_f: u32,
    /// `⟨C_f|C_g⟩`, row-major.
    overlaps: Vec<f64>,
}

impl std::fmt::Debug for RenormalisedAmplitude {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenormalisedAmplitude")
            .field("loops", &self.loops)
            .field("counterterms", &self.counterterms)
            .finish_non_exhaustive()
    }
}

impl RenormalisedAmplitude {
    /// The loop diagrams of `born` with lines of `content`, for
    /// [`of_diagrams`](Self::of_diagrams) with the same arguments.
    ///
    /// `model` must be an evaluation of `counterterms.model()`, and `born` enumerated over
    /// it.
    pub(super) fn diagrams(
        born: &DiagramSet,
        counterterms: &LoopModel,
        model: &EvaluatedModel,
        content: &LoopContent,
    ) -> Result<LoopDiagramSet, LoopAmplitudeRefusal> {
        // Everything that can fail in the couplings at a point fails here, except the scale.
        counterterms.evaluate(model, inputs(1.0)).map_err(|error| {
            LoopAmplitudeRefusal::Counterterm {
                subprocess: born.label(),
                source: error.into(),
            }
        })?;
        Ok(enumerate_loops(born, model, content)?)
    }

    /// Prepare `diagrams` and their counterterms.
    pub(super) fn of_diagrams(
        born: &DiagramSet,
        counterterms: &LoopModel,
        model: &EvaluatedModel,
        content: &LoopContent,
        diagrams: LoopDiagramSet,
    ) -> Result<Self, LoopAmplitudeRefusal> {
        let refused = |source| LoopAmplitudeRefusal::Counterterm {
            subprocess: born.label(),
            source,
        };
        let loops = LoopAmplitude::of_diagrams(born, model, &diagrams.diagrams, diagrams.omitted)?;
        let mut flows = BornColor::new(loops.born.flow_structures().to_vec());
        let counterterms = Counterterms::compile(
            born,
            &diagrams.diagrams,
            counterterms,
            &content.species(model.model()),
            &mut flows,
        )
        .map_err(refused)?;
        let overlaps = loops.born.cf_matrix().iter();
        Ok(RenormalisedAmplitude {
            colours: (counterterms.diagrams().iter())
                .map(|d| d.projection.bind())
                .collect(),
            overlaps: overlaps
                .map(|r| *r.numer() as f64 / *r.denom() as f64)
                .collect(),
            loops,
            counterterms,
            n_f: content.massless_flavours(model),
        })
    }

    /// The amplitude of any `content`, one with an axial anomaly included.
    #[cfg(test)]
    pub(crate) fn compile(
        born: &DiagramSet,
        counterterms: &LoopModel,
        model: &EvaluatedModel,
        content: &LoopContent,
    ) -> Result<Self, LoopAmplitudeRefusal> {
        let diagrams = Self::diagrams(born, counterterms, model, content)?;
        Self::of_diagrams(born, counterterms, model, content, diagrams)
    }

    /// The bare part.
    pub fn loops(&self) -> &LoopAmplitude {
        &self.loops
    }

    /// `⟨C_f|M_0(λ)⟩` for each flow `f` of a row of `born`.
    fn overlaps_with_born(&self, born: &[Complex64]) -> impl Iterator<Item = Complex64> + '_ {
        let born = born.to_vec();
        let rows = self.overlaps.chunks(born.len());
        rows.map(move |row| row.iter().zip(&born).map(|(&c, &j)| j * c).sum())
    }

    /// `Σ_colours Σ_λ |M_0|²`.
    pub fn born_squared(&self, born: &BornFlows) -> f64 {
        let of_row = |h: usize| -> f64 {
            let row = born.flows(h);
            let overlaps = self.overlaps_with_born(row);
            row.iter()
                .zip(overlaps)
                .map(|(j, o)| (j.conj() * o).re)
                .sum()
        };
        (0..born.n_helicities()).map(of_row).sum()
    }

    /// The overlaps of the rational terms, the counterterms and the wavefunction constants
    /// with every Born flow, for every helicity configuration, at `μR² = mu_r2`.
    pub fn counterterm_flows(
        &self,
        momenta: &[LorentzVector<f64>],
        born: &BornFlows,
        mu_r2: f64,
    ) -> Result<FlowAmplitudes, CountertermError> {
        self.altered_counterterm_flows(momenta, born, mu_r2, &|_| {})
    }

    /// The part of [`counterterm_flows`](Self::counterterm_flows) that interferes with the
    /// Born, the other rows zero.
    pub(super) fn interfering_counterterm_flows(
        &self,
        momenta: &[LorentzVector<f64>],
        born: &BornFlows,
        mu_r2: f64,
    ) -> Result<FlowAmplitudes, CountertermError> {
        self.counterterm_flows_of(&interfering(born), momenta, born, mu_r2, &|_| {})
    }

    /// [`counterterm_flows`](Self::counterterm_flows) with the external wavefunctions, by
    /// leg, changed by `alter` first. `born` is taken as it is.
    pub(super) fn altered_counterterm_flows(
        &self,
        momenta: &[LorentzVector<f64>],
        born: &BornFlows,
        mu_r2: f64,
        alter: &dyn Fn(&mut [WaveformSlot<f64>]),
    ) -> Result<FlowAmplitudes, CountertermError> {
        let all: Vec<usize> = (0..born.n_helicities()).collect();
        self.counterterm_flows_of(&all, momenta, born, mu_r2, alter)
    }

    /// The rows `rows` of [`altered_counterterm_flows`](Self::altered_counterterm_flows),
    /// the others zero.
    fn counterterm_flows_of(
        &self,
        rows: &[usize],
        momenta: &[LorentzVector<f64>],
        born: &BornFlows,
        mu_r2: f64,
        alter: &dyn Fn(&mut [WaveformSlot<f64>]),
    ) -> Result<FlowAmplitudes, CountertermError> {
        let bound = (self.counterterms).bind(&self.loops.model, inputs(mu_r2.sqrt()))?;
        let legs = bound.wavefunction_constant();
        let n_flows = born.n_flows();
        let mut values = vec![Estimate::default(); born.n_helicities() * n_flows];
        for &h in rows {
            let helicities = &self.loops.helicities()[h];
            let mut row: Vec<Laurent> = (self.overlaps_with_born(born.flows(h)))
                .map(|overlap| legs * overlap)
                .collect();
            let diagrams = bound.evaluate(momenta, helicities, alter);
            for (colour, chains) in self.colours.iter().zip(diagrams) {
                for (chain, amplitude) in chains.into_iter().enumerate() {
                    for (sum, &overlap) in row.iter_mut().zip(colour.flows(chain)) {
                        *sum = *sum + amplitude * overlap;
                    }
                }
            }
            for (value, a) in values[h * n_flows..].iter_mut().zip(row) {
                *value = Estimate::from(a);
            }
        }
        Ok(FlowTable::new(n_flows, values))
    }

    /// The overlaps `a_f(λ)` of the whole one-loop amplitude with every Born flow, for every
    /// helicity configuration, those whose Born vanishes included.
    ///
    /// The finite part of a configuration without a Born is complete as well.
    ///
    /// For comparisons: see [`LoopAmplitude::flow_amplitudes`] for what it costs.
    pub fn flow_amplitudes(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<FlowAmplitudes, PointError> {
        let born = self.loops.born_flows(momenta);
        let mut sum = self.counterterm_flows(momenta, &born, mu_r2)?;
        let loops = self.loops.flow_amplitudes(momenta, mu_r2)?;
        for (sum, term) in sum.values.iter_mut().zip(loops.values) {
            add(sum, term);
        }
        Ok(sum)
    }

    /// `2 Re⟨M_0|M_1⟩`, summed over colours and helicities, at `μR² = mu_r2`, in the
    /// normalisation of [`crate::nlo::virtuals`].
    pub fn interference(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<Interference, PointError> {
        self.interference_and_born(momenta, mu_r2).map(|(i, _)| i)
    }

    /// [`interference`](Self::interference), or [`PointError::Inaccurate`] where its bound is
    /// not below `cut` times the largest coefficient.
    pub fn interference_to(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
        cut: f64,
    ) -> Result<Interference, PointError> {
        let best = self.interference(momenta, mu_r2)?;
        if best.is_accurate_to(cut) {
            Ok(best)
        } else {
            Err(PointError::Inaccurate { best, cut })
        }
    }

    /// [`interference`](Self::interference), and [`born_squared`](Self::born_squared) at the
    /// same couplings.
    pub(super) fn interference_and_born(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<(Interference, f64), PointError> {
        let born = self.loops.born_flows(momenta);
        let counterterms = self.interfering_counterterm_flows(momenta, &born, mu_r2)?;
        let counterterms = self.loops.interfere(&born, &counterterms);
        let loops = self.loops.interference(momenta, mu_r2)?;
        Ok((plus(loops, counterterms), self.born_squared(&born)))
    }

    /// The double and the single pole that [`interference`](Self::interference) has, from the
    /// insertion operator on the colour-correlated Borns: accurate wherever the Born is.
    /// `None` if the Born's colours have no correlations.
    pub(super) fn exact_poles(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Option<[f64; 2]> {
        let born = BoundAmplitude::<f64>::bind(&self.loops.born, &self.loops.model);
        let correlations = self.loops.born.color_correlations().ok()?;
        let mut correlated = vec![0.0; correlations.pairs().len()];
        let b = born.eval_color_correlated_m2(
            &correlations.bind(),
            momenta,
            &mut born.scratch_space(),
            &mut correlated,
        );
        let i = BornPoint {
            pairs: correlations.pairs(),
            momenta,
            born: b,
            correlated: &correlated,
        }
        .i_operator(mu_r2, self.n_f);
        Some([-i.double_pole, -i.single_pole])
    }

    /// The contribution of each helicity configuration to
    /// [`interference`](Self::interference), in the order of [`LoopAmplitude::helicities`].
    ///
    /// For comparisons: see [`LoopAmplitude::interference_by_helicity`] for what it costs.
    pub fn interference_by_helicity(
        &self,
        momenta: &[LorentzVector<f64>],
        mu_r2: f64,
    ) -> Result<Vec<Interference>, PointError> {
        let born = self.loops.born_flows(momenta);
        let counterterms = self.interfering_counterterm_flows(momenta, &born, mu_r2)?;
        let counterterms = self.loops.interfere_by_helicity(&born, &counterterms);
        let loops = self.loops.interference_by_helicity(momenta, mu_r2)?;
        Ok(loops
            .into_iter()
            .zip(counterterms)
            .map(|(l, c)| plus(l, c))
            .collect())
    }
}

fn plus(a: Interference, b: Interference) -> Interference {
    Interference {
        value: LaurentCoefficients {
            double_pole: a.value.double_pole + b.value.double_pole,
            single_pole: a.value.single_pole + b.value.single_pole,
            finite: a.value.finite + b.value.finite,
        },
        error: a.error + b.error,
    }
}

fn inputs(mu_r: f64) -> LoopInputs {
    LoopInputs {
        mu_r,
        scheme: RegularisationScheme::THooftVeltman,
    }
}

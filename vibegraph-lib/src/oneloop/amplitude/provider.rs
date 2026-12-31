//! The one-loop amplitudes as a [`VirtualProvider`].

use super::anomaly::refuse_uncancelled;
use super::renormalised::RenormalisedAmplitude;
use super::LoopAmplitudeRefusal;
use crate::diagrams::DiagramSet;
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::insertion::LaurentCoefficients;
use crate::nlo::virtuals::{OutsideClass, VirtualAmplitude, VirtualProvider, VirtualRefusal};
use crate::oneloop::diagrams::LoopContent;
use crate::ufo::loop_model::LoopModel;
use crate::ufo::EvaluatedModel;

/// A value whose bound is above this fraction of its largest coefficient is not returned.
const CUT: f64 = 1e-2;

/// One-loop QCD amplitudes from their diagrams, with every massless coloured particle of
/// the model in the loops.
///
/// Massive quarks are left out of the loops, of the counterterms and of the running of
/// `αs`, so that the `n_f` of the result is the number of massless flavours.
///
/// Leaving a quark out breaks its doublet. If the partner stays (a massless `b` without the
/// `t`), a closed loop with a `Z` attached keeps an axial anomaly in the current of the `Z`,
/// which in the Standard Model the partner cancels: a finite part such as that of
/// `u u~ > z g` would then lack the partner's share. A subprocess with such loops is refused
/// ([`LoopAmplitudeRefusal::AxialAnomaly`]); one without them, such as `e+ e- > u u~`, is
/// not.
///
/// It answers only for evaluations of [`LoopModel::model`] itself: a UFO model without
/// counterterms, another load of the same directory included, is refused.
///
/// # Scheme
///
/// The rational terms are those of the 't Hooft–Veltman scheme. The finite parts are those of
/// conventional dimensional regularisation, which [`crate::nlo::virtuals`] asks for: the two
/// schemes differ in the `O(ε)` terms of the Born only, and those are dropped.
#[derive(Clone)]
pub struct OneLoopProvider {
    model: LoopModel,
}

impl OneLoopProvider {
    pub fn new(model: LoopModel) -> Self {
        OneLoopProvider { model }
    }

    /// The amplitude, or the typed reason why there is none.
    pub fn admit(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<RenormalisedAmplitude, LoopAmplitudeRefusal> {
        let content = LoopContent::massless_coloured(model);
        let diagrams = RenormalisedAmplitude::diagrams(born, &self.model, model, &content)?;
        refuse_uncancelled(born, model, &diagrams.diagrams)?;
        RenormalisedAmplitude::of_diagrams(born, &self.model, model, &content, diagrams)
    }
}

impl VirtualProvider for OneLoopProvider {
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        match self.admit(born, model) {
            Ok(amplitude) => Ok(Box::new(amplitude)),
            Err(refusal) => Err(VirtualRefusal {
                subprocess: born.label(),
                reason: OutsideClass::OneLoop(refusal.to_string()),
            }),
        }
    }
}

impl VirtualAmplitude for RenormalisedAmplitude {
    /// The ratio to the Born, which does not depend on `αs`, times `born`.
    ///
    /// The three coefficients are `NaN` where an integral has no value or the result no two
    /// certain digits: there is no better answer, and a number would be taken for one.
    /// [`interference_to`](RenormalisedAmplitude::interference_to) says which it is.
    fn interference(
        &self,
        momenta: &[LorentzVector<f64>],
        born: f64,
        mu_r2: f64,
    ) -> LaurentCoefficients {
        let (value, factor) = match self.accurate_interference_and_born(momenta, mu_r2, CUT) {
            // Without coloured legs there is no correction, whatever the Born is.
            Ok((i, _)) if i.value == LaurentCoefficients::default() => return i.value,
            Ok((i, own)) => (i.value, born / own),
            Err(_) => (LaurentCoefficients::default(), f64::NAN),
        };
        LaurentCoefficients {
            double_pole: factor * value.double_pole,
            single_pole: factor * value.single_pole,
            finite: factor * value.finite,
        }
    }

    fn rounding_bound(&self, momenta: &[LorentzVector<f64>], born: f64, mu_r2: f64) -> f64 {
        match self.accurate_interference_and_born(momenta, mu_r2, CUT) {
            Ok((i, _)) if i.value == LaurentCoefficients::default() => 0.0,
            Ok((i, own)) => (born / own * i.error).abs(),
            Err(_) => f64::INFINITY,
        }
    }
}

//! The one-loop amplitudes as a [`VirtualProvider`].

use serde::{Deserialize, Serialize};

use super::anomaly::refuse_uncancelled;
use super::renormalised::RenormalisedAmplitude;
use super::{Interference, LoopAmplitudeRefusal};
use crate::diagrams::DiagramSet;
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::insertion::LaurentCoefficients;
use crate::nlo::virtuals::{OutsideClass, VirtualAmplitude, VirtualProvider, VirtualRefusal};
use crate::oneloop::diagrams::LoopContent;
use crate::ufo::loop_model::LoopModel;
use crate::ufo::particles::ParticleId;
use crate::ufo::EvaluatedModel;

/// A value whose error is above this fraction of its largest coefficient is not returned.
const CUT: f64 = 1e-2;

/// How many times the differences it is measured by the error of a value is taken to be:
/// they are draws of the rounding error, not bounds on it.
const SAFETY: f64 = 10.0;

/// The least error, relative to the coefficients, stated for a measured value. The rounding
/// of the finite part that two evaluations have in common shows in neither difference.
const FLOOR: f64 = 1e-6;

/// The angles of that rotation, about `y` and then `x`. They have no simple relation to an
/// axis, so that every component of every momentum is rounded anew.
const TURN: [f64; 2] = [1.1, 0.7];

pub(super) fn turned(momenta: &[LorentzVector<f64>]) -> Vec<LorentzVector<f64>> {
    let [(s1, c1), (s2, c2)] = TURN.map(f64::sin_cos);
    momenta
        .iter()
        .map(|p| {
            let (x, z) = (c1 * p.px() + s1 * p.pz(), c1 * p.pz() - s1 * p.px());
            let (y, z) = (c2 * p.py() + s2 * z, c2 * z - s2 * p.py());
            LorentzVector::new(p.e(), x, y, z)
        })
        .collect()
}

/// Which quarks run in closed loops.
///
/// Both choices are the same theory of the massless flavours with the same `αs`: the massive
/// quarks are decoupled from its running either way ([`crate::ufo::loop_model`]). They differ
/// by what the massive loops leave, which falls with the squared mass at energies far below
/// it, apart from the axial part of a doublet left incomplete.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuarkLoops {
    /// Every quark of the model, a massive one with its mass.
    Every,
    /// The massless quarks alone: the theory with the heavy quarks decoupled, MadGraph's
    /// `/ b t`. Massive quarks are left out of the loops and of the counterterms.
    MasslessOnly,
}

/// One-loop QCD amplitudes from their diagrams, with every gluon, ghost and massless-quark
/// loop, and the loops of massive quarks where [`QuarkLoops`] has them.
///
/// The `n_f` of the result's poles is the number of massless flavours. A massive quark runs
/// in closed loops only: a process with one on an external leg, or on an open line through
/// the loop, is refused.
///
/// Leaving a quark out breaks its doublet. If the partner stays (a massless `b` without the
/// `t`), a closed loop with a `Z` attached keeps an axial anomaly in the current of the `Z`,
/// which in the Standard Model the partner cancels: a finite part such as that of
/// `u u~ > z g` would then lack the partner's share. A subprocess with such loops is refused
/// ([`LoopAmplitudeRefusal::AxialAnomaly`]); one without them, such as `e+ e- > u u~`, is
/// not. With [`QuarkLoops::Every`] the doublets are whole.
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
    quarks: QuarkLoops,
}

impl OneLoopProvider {
    /// The amplitudes with the massless quarks alone in closed loops,
    /// [`QuarkLoops::MasslessOnly`].
    pub fn new(model: LoopModel) -> Self {
        OneLoopProvider::with_quark_loops(model, QuarkLoops::MasslessOnly)
    }

    /// The amplitudes with the closed loops of `quarks`.
    pub fn with_quark_loops(model: LoopModel, quarks: QuarkLoops) -> Self {
        OneLoopProvider { model, quarks }
    }

    /// The amplitude, or the typed reason why there is none.
    pub fn admit(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<RenormalisedAmplitude, LoopAmplitudeRefusal> {
        let content = match self.quarks {
            QuarkLoops::Every => LoopContent::every_coloured(model.model()),
            QuarkLoops::MasslessOnly => LoopContent::massless_coloured(model),
        };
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

impl RenormalisedAmplitude {
    /// The interference with its error, and the Born squared at the same couplings, where
    /// the error is below [`CUT`].
    ///
    /// The running bound on the rounding is a guarantee, but with loops of five propagators
    /// it can be ten million times the error. Where it is above the cut the error is
    /// measured instead, in two ways: the poles are known, and the exact result does not
    /// change when all the momenta turn. Neither is enough. The poles say nothing of the
    /// finite part's own terms, and closest to a collinear limit a value can be wrong in all
    /// its digits and the same after a rotation.
    fn accurate(&self, momenta: &[LorentzVector<f64>], mu_r2: f64) -> Option<(Interference, f64)> {
        let (found, born) = self.interference_and_born(momenta, mu_r2).ok()?;
        if found.is_accurate_to(CUT) {
            return Some((found, born));
        }
        let poles = self.exact_poles(momenta, mu_r2)?;
        let (other, other_born) = self.interference_and_born(&turned(momenta), mu_r2).ok()?;
        let error = measured_error(&found.value, poles, &other.value, born / other_born);
        let measured = Interference {
            value: found.value,
            error,
        };
        measured.is_accurate_to(CUT).then_some((measured, born))
    }
}

/// The error of `a`, by what its poles are and by `ratio` times `b`, its value at turned
/// momenta. `NaN` if any of them is.
fn measured_error(
    a: &LaurentCoefficients,
    [double, single]: [f64; 2],
    b: &LaurentCoefficients,
    ratio: f64,
) -> f64 {
    let change = [
        (a.double_pole, b.double_pole),
        (a.single_pole, b.single_pole),
        (a.finite, b.finite),
    ]
    .map(|(a, b)| (a - ratio * b).abs());
    let off = (a.double_pole - double).abs() + (a.single_pole - single).abs();
    let size = a.double_pole.abs() + a.single_pole.abs() + a.finite.abs();
    SAFETY * (off + change.iter().sum::<f64>()) + FLOOR * size
}

impl VirtualAmplitude for RenormalisedAmplitude {
    /// The ratio to the Born, which does not depend on `αs`, times `born`.
    ///
    /// The three coefficients are `NaN` where an integral has no value or the result no two
    /// digits, by its rounding bound and then by its poles and a second evaluation:
    /// there is no better answer, and a number would be taken for one.
    fn interference(
        &self,
        momenta: &[LorentzVector<f64>],
        born: f64,
        mu_r2: f64,
    ) -> LaurentCoefficients {
        let (value, factor) = match self.accurate(momenta, mu_r2) {
            // Without coloured legs there is no correction, whatever the Born is.
            Some((i, _)) if i.value == LaurentCoefficients::default() => return i.value,
            Some((i, own)) => (i.value, born / own),
            None => (LaurentCoefficients::default(), f64::NAN),
        };
        LaurentCoefficients {
            double_pole: factor * value.double_pole,
            single_pole: factor * value.single_pole,
            finite: factor * value.finite,
        }
    }

    /// The bound, or where that is above the cut an estimate from the poles and the change
    /// under a rotation.
    fn rounding_bound(&self, momenta: &[LorentzVector<f64>], born: f64, mu_r2: f64) -> f64 {
        match self.accurate(momenta, mu_r2) {
            Some((i, _)) if i.value == LaurentCoefficients::default() => 0.0,
            Some((i, own)) => (born / own * i.error).abs(),
            None => f64::INFINITY,
        }
    }

    fn quarks_left_out(&self) -> Vec<ParticleId> {
        let particles = &self.loops().omitted.particles_not_allowed;
        particles.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An error of a tenth in any coefficient is seen: in the finite part by the rotation
    /// alone, as the poles are exact there, and in a pole that is the same at both by its
    /// value alone.
    #[test]
    fn each_half_of_the_measured_error_sees_what_the_other_does_not() {
        let value = |double_pole, single_pole, finite| LaurentCoefficients {
            double_pole,
            single_pole,
            finite,
        };
        let size = 10.0;
        let (right, poles) = (value(-2.0, 3.0, 5.0), [-2.0, 3.0]);
        let half = value(-1.0, 1.5, 2.5);
        let good = measured_error(&right, poles, &half, 2.0);
        assert!(good <= 1e-5 * size, "{good}");
        for (a, b) in [
            (value(-2.0, 3.0, 5.5), right),
            (right, value(-2.0, 3.0, 5.5)),
            (value(-2.2, 3.0, 5.0), value(-2.2, 3.0, 5.0)),
            (value(-2.0, 3.3, 5.0), value(-2.0, 3.3, 5.0)),
        ] {
            let error = measured_error(&a, poles, &b, 1.0);
            assert!(error > CUT * size, "{error}");
        }
        assert!(measured_error(&right, poles, &value(-2.0, 3.0, f64::NAN), 1.0).is_nan());
    }
}

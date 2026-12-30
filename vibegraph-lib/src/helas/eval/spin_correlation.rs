//! Which helicity combinations differ only in one external gluon, for contracting that
//! gluon's spin with a given four-vector.
//!
//! The evaluator computes amplitudes at definite helicities. An infrared splitting of a
//! gluon correlates its two spin states, so a subtraction term needs the amplitude with
//! the gluon's polarisation vector replaced by a real vector `q`. For `q` orthogonal to
//! the gluon's momentum that amplitude is a linear combination of the two helicity
//! amplitudes, and
//! [`BoundAmplitude::eval_spin_correlated_m2`](super::run::BoundAmplitude::eval_spin_correlated_m2)
//! forms it from the pairs listed here.

use super::compile::AmplitudeEvaluator;
use crate::helas::color::ColorCorrelationError;
use crate::helas::repr::color::ColorRep;
use crate::ufo::particles::ParticleId;
use thiserror::Error;

/// Why an external leg has no spin-correlated squared amplitude here.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SpinCorrelationError {
    /// The evaluator itself supports no correlated squared amplitude: its helicities
    /// are pruned, or a squared-order selection splits its `|M|²`.
    #[error(transparent)]
    Evaluator(#[from] ColorCorrelationError),
    /// The leg is not an external massless colour-octet vector.
    #[error("external leg {} is not a gluon", .leg + 1)]
    NotAGluon {
        /// The leg's position in the process, from 0.
        leg: usize,
    },
    /// The gluon is polarized, so one of the two amplitudes to combine is missing.
    #[error("external gluon {} is polarized: a spin correlation needs both helicities", .leg + 1)]
    Polarized {
        /// The leg's position in the process, from 0.
        leg: usize,
    },
}

/// One external gluon of a subprocess, with the helicity combinations of its evaluator
/// paired by the helicities of all the other legs.
///
/// Built once per subprocess and gluon by [`AmplitudeEvaluator::spin_correlated_leg`].
#[derive(Clone, Debug)]
pub struct SpinCorrelatedLeg {
    leg: usize,
    /// The external particles of the subprocess it was built for.
    external: Vec<ParticleId>,
    /// Per helicity assignment of the other legs, the positions in
    /// [`AmplitudeEvaluator::helicities`] at which the gluon has helicity −1 and +1.
    combinations: Vec<[usize; 2]>,
}

impl SpinCorrelatedLeg {
    pub(super) fn build(
        eval: &AmplitudeEvaluator,
        leg: usize,
    ) -> Result<Self, SpinCorrelationError> {
        eval.check_correlatable()?;
        let octet = eval
            .external_colors()
            .get(leg)
            .is_some_and(|c| c.rep == ColorRep::Octet);
        const VECTOR: i32 = 3;
        let vector = eval
            .folded()
            .ext_legs()
            .iter()
            .any(|l| l.leg_idx as usize == leg && l.spin == VECTOR);
        let states = |helicity: i32| {
            eval.helicities()
                .iter()
                .filter(move |h| h[leg] == helicity)
                .count()
        };
        // The longitudinal state is what tells a massive octet from a gluon.
        if !octet || !vector || states(0) > 0 {
            return Err(SpinCorrelationError::NotAGluon { leg });
        }
        if eval.polarizations()[leg].is_some() {
            return Err(SpinCorrelationError::Polarized { leg });
        }

        let mut combinations = Vec::with_capacity(states(-1));
        for (minus, helicities) in eval.helicities().iter().enumerate() {
            if helicities[leg] != -1 {
                continue;
            }
            let mut partner = helicities.clone();
            partner[leg] = 1;
            let plus = eval
                .helicities()
                .iter()
                .position(|h| *h == partner)
                .expect("an unpruned evaluator lists every helicity combination");
            combinations.push([minus, plus]);
        }
        Ok(SpinCorrelatedLeg {
            leg,
            external: eval.external_particles().to_vec(),
            combinations,
        })
    }

    /// The gluon's position in the process, incoming legs first, from 0.
    pub fn leg(&self) -> usize {
        self.leg
    }

    pub(super) fn combinations(&self) -> &[[usize; 2]] {
        &self.combinations
    }

    /// Whether this is a leg of `eval`'s subprocess, with as many helicity combinations.
    pub(super) fn belongs_to(&self, eval: &AmplitudeEvaluator) -> bool {
        self.external == eval.external_particles()
            && 2 * self.combinations.len() == eval.helicities().len()
    }
}

#[cfg(test)]
#[path = "spin_correlation_tests.rs"]
mod tests;

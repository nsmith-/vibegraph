//! The integrals of many numerators over the same propagators.
//!
//! The reduction to scalar integrals does not see the numerator, so numerators that share
//! their propagators (the helicity configurations and colour structures of one loop) share
//! the reduction too, and the covariants built from the offset momenta. Each costs one linear
//! form per covariant more.

use super::contraction::{Covariants, Integrand, Numerator};
use super::reduction::{reduce, Propagators, TensorError};
use super::{magnitude, Estimate};
use crate::helas::repr::lorentz::LorentzVector;
use crate::oneloop::ScalarIntegrals;

/// The integral of each of `numerators` over `propagators`, all reduced from the same first
/// propagator.
///
/// The choices of it are tried as [`integrate`](super::rotation::integrate) tries them,
/// until every error bound is below `target` times the largest value of the batch, and the
/// choice whose largest bound is smallest is returned if none gets there. Nothing is
/// refused for being inaccurate: the bounds say so. The error of a value that is not finite
/// is `NaN`.
///
/// # Panics
///
/// If the number of offsets is not `N − 1`.
pub fn integrate_all(
    scalars: &dyn ScalarIntegrals,
    scalar_precision: f64,
    propagators: &Propagators,
    offsets: &[LorentzVector<f64>],
    numerators: &[Numerator],
    target: f64,
) -> Result<Vec<Estimate>, TensorError> {
    assert_eq!(
        offsets.len() + 1,
        propagators.count(),
        "one offset momentum per propagator but the first"
    );
    let rank = numerators.iter().map(Numerator::rank).max().unwrap_or(0);
    let mut best: Option<(f64, Vec<Estimate>)> = None;
    let mut singular = None;
    for first in 0..propagators.count() {
        let rotated = propagators.beginning_with(first);
        let coefficients = match reduce(scalars, scalar_precision, &rotated, rank) {
            Ok(coefficients) => coefficients,
            Err(error @ TensorError::SingularGram { .. }) => {
                singular.get_or_insert(error);
                continue;
            }
            Err(error) => return Err(error),
        };
        let highest = Integrand::measured_from(offsets, &Numerator::zero(rank), first);
        let covariants = Covariants::new(&coefficients, &highest);
        let (mut largest, mut worst) = (0.0f64, 0.0f64);
        let values: Vec<Estimate> = numerators
            .iter()
            .map(|numerator| {
                let integrand = Integrand::measured_from(offsets, numerator, first);
                let mut estimate = covariants.fold(&integrand);
                let size = magnitude(estimate.value);
                if size.is_finite() {
                    largest = largest.max(size);
                } else {
                    estimate.error = f64::NAN;
                }
                let error = if estimate.error.is_nan() {
                    f64::INFINITY
                } else {
                    estimate.error
                };
                worst = worst.max(error);
                estimate
            })
            .collect();
        if worst <= target * largest {
            return Ok(values);
        }
        if best.as_ref().is_none_or(|(error, _)| worst < *error) {
            best = Some((worst, values));
        }
    }
    match (best, singular) {
        (Some((_, values)), _) => Ok(values),
        (None, Some(error)) => Err(error),
        (None, None) => unreachable!("an integral has at least one propagator"),
    }
}

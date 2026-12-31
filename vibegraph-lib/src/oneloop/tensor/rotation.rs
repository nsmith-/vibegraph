//! The integral of a numerator, reduced from the best choice of first
//! propagator.
//!
//! The reduction measures the loop momentum from the first propagator. The
//! integral does not depend on which one that is, but its accuracy does: at
//! rank four, for a box half a per cent above the threshold of a massive leg,
//! the bounds of the four choices range from `1e-10` to more than one. The
//! running error bound tells them apart, so they are tried in turn.
//!
//! Beginning with propagator `f` means the loop momentum `l = q + p_f`, the
//! offsets `p_k − p_f` and the numerator `l ↦ N(l − p_f)`. The cyclic order of
//! the propagators is kept.

use super::contraction::{fold, Integrand, Numerator};
use super::reduction::{reduce, Propagators, TensorError};
use super::Estimate;
use crate::helas::repr::lorentz::LorentzVector;
use crate::oneloop::ScalarIntegrals;

/// What is asked of a result's [`relative_error`](Estimate::relative_error),
/// the bound on its error and not the error itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accuracy {
    /// No further choice of first propagator is tried once the bound is below
    /// this. Zero tries all of them, unless one gives an exact zero.
    pub target: f64,
    /// A result is refused as unstable unless its bound is below this.
    pub cut: f64,
}

/// An integral, and the propagator it was reduced from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StableIntegral {
    /// The value with its error bound. The error is `NaN` if the value is not
    /// finite.
    pub estimate: Estimate,
    /// The index, in the caller's numbering, of the first propagator.
    pub first: usize,
}

/// Why [`integrate`] vouches for no value.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum IntegrationError {
    #[error(transparent)]
    Tensor(#[from] TensorError),
    /// No choice of first propagator has an error bound below the cut.
    ///
    /// `best` is what the best choice gave. It is of use to a caller that adds
    /// several integrals, one of which may be inaccurate only relative to its
    /// own small size: the sum's error is what counts.
    #[error(
        "the error bound {:e} of the integral, relative to its size, is not below {cut:e} for any first propagator (best: {})",
        .best.estimate.relative_error(),
        .best.first
    )]
    Unstable { best: StableIntegral, cut: f64 },
}

/// The integral of `numerator` over `propagators`, reduced from the first
/// propagator with the smallest error bound.
///
/// The choices are tried in order, beginning with propagator 0, until one has a
/// bound below both limits of `accuracy`; a well-conditioned integral therefore costs
/// one reduction. If none has, the one with the smallest bound is returned, or
/// refused as [`Unstable`](IntegrationError::Unstable) if that bound is not
/// below the cut.
///
/// A choice whose Gram matrix has no inverse in floating point is passed over,
/// and is an error only if they all are. A refusal by `scalars` ends the search:
/// it concerns the integral, not the choice.
///
/// `offsets` are the momenta `p_1 … p_{N−1}` behind the invariants of
/// `propagators`, and `scalar_precision` is that of [`reduce`]. The bound
/// includes the rounding of the shifted numerator, but not a mismatch of offsets
/// and invariants beyond the rounding of the components.
///
/// # Panics
///
/// If the number of offsets is not `N − 1`.
pub fn integrate(
    scalars: &dyn ScalarIntegrals,
    scalar_precision: f64,
    propagators: &Propagators,
    offsets: &[LorentzVector<f64>],
    numerator: &Numerator,
    accuracy: Accuracy,
) -> Result<StableIntegral, IntegrationError> {
    let passes = |integral: &StableIntegral| integral.estimate.relative_error() < accuracy.cut;
    // The choices estimate one number, so the absolute bound ranks those on the
    // same side of the cut. The relative one would favour a wrong value for
    // being large.
    let badness = |integral: &StableIntegral| {
        let error = integral.estimate.error;
        let error = if error.is_nan() { f64::INFINITY } else { error };
        (!passes(integral), error)
    };
    let mut best: Option<StableIntegral> = None;
    let mut singular = None;
    for first in 0..propagators.count() {
        let reduced = integrate_from(
            scalars,
            scalar_precision,
            propagators,
            offsets,
            numerator,
            first,
        );
        let estimate = match reduced {
            Ok(estimate) => estimate,
            Err(error @ TensorError::SingularGram { .. }) => {
                // Rounding decides which choices find a singular matrix, not which
                // propagators it belongs to, so one error speaks for all.
                singular.get_or_insert(error);
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        let candidate = StableIntegral { estimate, first };
        if passes(&candidate) && estimate.relative_error() < accuracy.target {
            return Ok(candidate);
        }
        if best
            .as_ref()
            .is_none_or(|best| badness(&candidate) < badness(best))
        {
            best = Some(candidate);
        }
    }
    match (best, singular) {
        (Some(best), _) if passes(&best) => Ok(best),
        (Some(best), _) => Err(IntegrationError::Unstable {
            best,
            cut: accuracy.cut,
        }),
        (None, Some(error)) => Err(error.into()),
        (None, None) => unreachable!("an integral has at least one propagator"),
    }
}

/// The integral of `numerator` over `propagators`, reduced from propagator
/// `first` whatever the error bound.
///
/// Arguments as for [`integrate`]. A [`TensorError::SingularGram`] names the
/// propagators in the caller's numbering.
///
/// # Panics
///
/// If the number of offsets is not `N − 1`, or `first` not below `N`.
pub fn integrate_from(
    scalars: &dyn ScalarIntegrals,
    scalar_precision: f64,
    propagators: &Propagators,
    offsets: &[LorentzVector<f64>],
    numerator: &Numerator,
    first: usize,
) -> Result<Estimate, TensorError> {
    let count = propagators.count();
    assert_eq!(
        offsets.len() + 1,
        count,
        "one offset momentum per propagator but the first"
    );
    let rotated = propagators.beginning_with(first);
    let coefficients = reduce(scalars, scalar_precision, &rotated, numerator.rank()).map_err(
        |error| match error {
            TensorError::SingularGram { propagators } => {
                let mut propagators: Vec<_> =
                    propagators.iter().map(|k| (first + k) % count).collect();
                propagators.sort_unstable();
                TensorError::SingularGram { propagators }
            }
            other => other,
        },
    )?;
    let mut estimate = fold(
        &coefficients,
        &Integrand::measured_from(offsets, numerator, first),
    );
    let value = estimate.value;
    let parts = [value.double_pole, value.single_pole, value.finite];
    if !parts.iter().all(|part| part.is_finite()) {
        estimate.error = f64::NAN;
    }
    Ok(estimate)
}

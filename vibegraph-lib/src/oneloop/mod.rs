//! One-loop integrals in dimensional regularisation.
//!
//! An `N`-point tensor integral of rank `P` is
//!
//! ```text
//! T^N_{μ1…μP} = μ^{2ε} / (i π^{D/2} r_Γ) ∫ d^D q  q_{μ1} … q_{μP} / (D_0 D_1 … D_{N−1}),
//! D_0 = q² − m_0² + i0,   D_k = (q + p_k)² − m_k² + i0,   D = 4 − 2ε,
//! r_Γ = Γ²(1−ε) Γ(1+ε) / Γ(1−2ε),
//! ```
//!
//! with the metric `(+, −, −, −)`. The `p_k` are the propagators' offset
//! momenta (`p_0 = 0`), not the external legs' momenta. A value is the
//! [`Laurent`] series of this expression in `ε`, truncated
//! after the constant; ultraviolet and infrared poles are both poles in the
//! one `ε`. Since `r_Γ = 1/Γ(1−ε) + O(ε³)`, an amplitude whose loop measure is
//! `∫ d^D q / (2π)^D = i (4π)^ε / (16π²) · ∫ d^D q / (i π^{D/2})` has these
//! coefficients multiplying `(4π)^ε / Γ(1−ε)`, the prefactor the subtraction
//! terms of [`crate::nlo`] factor out.
//!
//! Invariants are arguments, never recomputed from momenta: whether a leg or a
//! propagator is massless decides which poles an integral has, so a caller
//! passes an exact `0.0` for a vanishing invariant or mass.

pub mod amplitude;
pub(crate) mod color;
pub(crate) mod counterterm;
pub(crate) mod diagrams;
pub mod laurent;
pub(crate) mod numerator;
pub mod scalar;
pub mod tensor;
#[cfg(test)]
mod testing;

pub use color::LoopColorError;
pub use counterterm::CountertermError;
pub use diagrams::{LoopContent, LoopRefusal};
pub use numerator::NumeratorError;

use laurent::Laurent;
use scalar::ClosedForm;
use tensor::contraction::Numerator;
use tensor::reduction::{reduce, Propagators, TensorCoefficients, TensorError};
use tensor::rotation::{integrate, Accuracy, IntegrationError, StableIntegral};

use crate::helas::repr::lorentz::LorentzVector;

/// The tensor integrals over `propagators` at the scale `μ² = mu2`: the
/// covariant coefficients of every rank up to `rank`, for
/// [`contract`](tensor::contraction::contract) to fold with a numerator.
///
/// The scalar integrals are the closed forms of [`ClosedForm`], and their
/// refusals are this function's: any masses in tadpoles and bubbles, but beyond that
/// either massless propagators with at most three off-shell legs, or massive propagators
/// only. A pentagon is made of the boxes that two neighbouring legs merged into one leave,
/// so with massless propagators it may have two off-shell legs; its scalar integral is the
/// coefficient of rank zero.
///
/// Every coefficient carries a bound on its error. Nothing is refused for
/// being inaccurate, so close to a vanishing Gram determinant the caller has to
/// look at it.
///
/// # Panics
///
/// If `mu2` is not a positive finite number.
pub fn tensor_integrals(
    mu2: f64,
    propagators: &Propagators,
    rank: usize,
) -> Result<TensorCoefficients, TensorError> {
    reduce(
        &ClosedForm::new(mu2),
        ClosedForm::PRECISION,
        propagators,
        rank,
    )
}

/// The integral of `numerator` over `propagators` at the scale `μ² = mu2`,
/// reduced from whichever propagator loses the fewest digits.
///
/// This is [`integrate`] on the closed forms of [`ClosedForm`], whose refusals
/// are those described at [`tensor_integrals`]. `offsets` are the momenta
/// `p_1 … p_{N−1}` behind the invariants of `propagators`, and the numerator is
/// a polynomial in the `q` of `D_0 = q² − m_0²`.
///
/// # Panics
///
/// If `mu2` is not a positive finite number, or the number of offsets is not
/// `N − 1`.
pub fn integrate_numerator(
    mu2: f64,
    propagators: &Propagators,
    offsets: &[LorentzVector<f64>],
    numerator: &Numerator,
    accuracy: Accuracy,
) -> Result<StableIntegral, IntegrationError> {
    integrate(
        &ClosedForm::new(mu2),
        ClosedForm::PRECISION,
        propagators,
        offsets,
        numerator,
        accuracy,
    )
}

/// Why a scalar integral has no value.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ScalarIntegralError {
    /// The configuration of masses and invariants is outside what the
    /// implementation covers.
    #[error("no implementation of the scalar integral {integral}: {reason}")]
    Unsupported {
        integral: &'static str,
        reason: String,
    },
}

/// The scalar integrals `T^N` of rank zero for `N ≤ 4`, at one scale `μ²`.
///
/// Arguments are squared masses `m_k²` and the invariants
/// `p_jk = (p_j − p_k)²` of the offset momenta, in the order of COLLIER's
/// `A0_cll`, `B0_cll`, `C0_cll` and `D0_cll` (Denner's conventions).
pub trait ScalarIntegrals {
    /// The scale `μ²` of the dimensional regularisation.
    fn mu2(&self) -> f64;

    fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError>;

    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError>;

    fn c0(
        &self,
        invariants: [f64; 3], // p10, p21, p20
        masses: [f64; 3],
    ) -> Result<Laurent, ScalarIntegralError>;

    fn d0(
        &self,
        invariants: [f64; 6], // p10, p21, p32, p30, p20, p31
        masses: [f64; 4],
    ) -> Result<Laurent, ScalarIntegralError>;

    /// [`c0`](Self::c0) with a bound on its error relative to its largest
    /// Laurent coefficient, or `None` where the accuracy is the one the
    /// implementation states for all its values.
    fn c0_with_precision(
        &self,
        invariants: [f64; 3],
        masses: [f64; 3],
    ) -> Result<(Laurent, Option<f64>), ScalarIntegralError> {
        Ok((self.c0(invariants, masses)?, None))
    }

    /// [`d0`](Self::d0) with a bound, as for
    /// [`c0_with_precision`](Self::c0_with_precision).
    fn d0_with_precision(
        &self,
        invariants: [f64; 6],
        masses: [f64; 4],
    ) -> Result<(Laurent, Option<f64>), ScalarIntegralError> {
        Ok((self.d0(invariants, masses)?, None))
    }
}

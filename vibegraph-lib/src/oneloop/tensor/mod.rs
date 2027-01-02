//! Tensor one-loop integrals, reduced to the scalar ones.
//!
//! The work is in two layers. [`reduction::reduce`] turns the scalar integrals
//! into the Lorentz-covariant coefficients (`B_1`, `C_00`, `D_0011`, …) of
//! every rank up to the one asked for; it sees only invariants.
//! Five propagators go to four by [`pentagon`]'s formulas.
//! [`contraction::contract`] folds the coefficients with the offset momenta and
//! a polynomial [`contraction::Numerator`] into the integral of that numerator.
//!
//! [`rotation::integrate`] does both, from whichever of the integral's
//! propagators loses the fewest digits.
//!
//! Every number carries a bound on its own rounding error, an [`Estimate`]:
//! the reduction divides by Gram determinants, so near a kinematic boundary it
//! loses digits, and the caller has to be able to tell.
//! That of five propagators is never divided by.
//!
//! Equation labels in this module's documentation are those of A. Denner and
//! S. Dittmaier, Nucl. Phys. B734 (2006) 62 (hep-ph/0509141).

pub mod batch;
pub mod contraction;
mod pentagon;
pub mod reduction;
pub mod rotation;

#[cfg(test)]
mod tests;

use num_complex::Complex64;

use super::laurent::Laurent;

/// A series and a bound on the absolute error of each of its coefficients.
///
/// The bound is a running first-order one: every operation adds the magnitudes
/// of its operands' errors, never their signed values, together with its own
/// rounding. It overstates the error where errors would cancel; it is not
/// meant to understate it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estimate {
    pub value: Laurent,
    pub error: f64,
}

impl Estimate {
    const ZERO: Estimate = Estimate {
        value: Laurent::ZERO,
        error: 0.0,
    };

    /// `value` with an error of `precision` relative to its largest coefficient.
    fn with_precision(value: Laurent, precision: f64) -> Estimate {
        Estimate {
            value,
            error: precision * magnitude(value),
        }
    }

    /// The error bound relative to the largest of the three coefficients: `1`
    /// or more means that no digit is known, `NaN` that the value is none, and an exact zero
    /// gives `0`.
    pub fn relative_error(&self) -> f64 {
        if self.error == 0.0 {
            0.0
        } else {
            self.error / magnitude(self.value)
        }
    }

    /// Adds `weight · term`, where `weight` was itself computed from
    /// quantities of size `weight_scale ≥ |weight|`.
    fn add_scaled(&mut self, weight: Complex64, weight_scale: f64, term: &Estimate) {
        self.value = self.value + term.value * weight;
        self.error +=
            weight.norm() * term.error + f64::EPSILON * weight_scale * magnitude(term.value);
    }

    /// [`Self::add_scaled`] with a real weight.
    fn add_real(&mut self, weight: f64, weight_scale: f64, term: &Estimate) {
        self.add_scaled(Complex64::new(weight, 0.0), weight_scale, term);
    }
}

/// The largest modulus among a series' coefficients, `NaN` if one of them is: a bound
/// derived from it must not look finite beside a value that is none.
fn magnitude(series: Laurent) -> f64 {
    let larger = |a: f64, b: f64| if a.is_nan() || a > b { a } else { b };
    larger(
        larger(series.double_pole.norm(), series.single_pole.norm()),
        series.finite.norm(),
    )
}

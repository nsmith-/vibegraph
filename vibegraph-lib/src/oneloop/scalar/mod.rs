//! Scalar one-loop integrals: implementations of [`super::ScalarIntegrals`].
//!
//! [`ClosedForm`] evaluates the closed forms of Ellis and Zanderighi, "Scalar
//! one-loop integrals for QCD" (arXiv:0712.1851, "EZ" below), which share this
//! module's normalisation, and for three and four massive propagators those of
//! 't Hooft and Veltman and of Denner, Nierste and Scharf. Triangles and boxes
//! that mix massless and massive propagators are refused. Five propagators need
//! no scalar integral of their own: it is a sum of boxes up to `O(ε)`, which
//! the tensor reduction does.
//!
//! # Accuracy
//!
//! The massive triangles and boxes are finite and come with a bound on their
//! rounding error each
//! ([`c0_with_precision`](ScalarIntegrals::c0_with_precision),
//! [`d0_with_precision`](ScalarIntegrals::d0_with_precision)). Against
//! quadruple precision their errors are of order `1e-15`, at worst `1e-12` for
//! a closed loop of one quark, and:
//!
//! - a triangle of equal masses with a light-like leg keeps `1e-15` everywhere,
//!   at the threshold of a leg as well;
//! - any other triangle loses digits where the Källén function of its legs or
//!   its leading Landau determinant is small beside its terms, and where the
//!   masses are large beside the legs (`1e-12` typically, `5e-11` at worst over
//!   random legs);
//! - a box loses them in the extreme forward limit, `1e-12` at
//!   `1 − |cos θ| = 1e-6`, and for masses far above its invariants.
//!
//! The bound follows these losses and overestimates them, usually tenfold.
//! For the rest [`ClosedForm::PRECISION`] is the accuracy.
//!
//! # Continuation
//!
//! Every invariant `s` carries the `+i0` of the propagators, so each logarithm
//! is `ln(−s − i0) = ln|s| − iπ θ(s)` and a logarithm of a product is the sum of
//! the logarithms of its factors (EZ sec. 2.2). [`dilog`] continues the
//! dilogarithms along with them.
//!
//! # Range
//!
//! An argument that is exactly `0.0` is massless or light-like, and nothing
//! else is: a small non-zero invariant gives the large logarithms it stands
//! for. The results are finite as long as the ratios and the pairwise products
//! of the non-zero arguments are representable; invariants spread over more
//! than about 150 decades can overflow to a non-finite value.

mod bubble;
mod dilog;
mod four_point;
mod massive_box;
mod massive_triangle;
mod triangle;

#[cfg(test)]
mod tests;

use std::f64::consts::PI;

use num_complex::Complex64;

use super::laurent::Laurent;
use super::{ScalarIntegralError, ScalarIntegrals};

/// The closed-form scalar integrals at a fixed scale `μ²`.
///
/// A scaleless integral (`A_0(0)`, `B_0(0; 0, 0)`, and `C_0` or `D_0` with
/// every argument zero) is **zero**: its ultraviolet and infrared poles, both
/// written in the one `ε`, cancel. A caller that needs the ultraviolet pole by
/// itself, to renormalise, has to restore it: `B_0(0; 0, 0)` is
/// `1/ε_UV − 1/ε_IR`.
#[derive(Clone, Copy, Debug)]
pub struct ClosedForm {
    mu2: f64,
}

impl ClosedForm {
    /// The accuracy to assume of a value that has no bound of its own, relative
    /// to its largest Laurent coefficient.
    ///
    /// Against COLLIER's values the worst case is a few `1e-14`, with a
    /// tolerance of this size; two orderings of one box differ by less than
    /// this for invariants spread over ten decades. It does not hold right
    /// beside a leading Landau singularity `p20 p31 = p21 p30`, where the
    /// integral is ill-conditioned in its arguments.
    pub const PRECISION: f64 = 1e-13;

    /// # Panics
    ///
    /// If `mu2` is not a positive finite number.
    pub fn new(mu2: f64) -> ClosedForm {
        assert!(
            mu2 > 0.0 && mu2.is_finite(),
            "the scale μ² of the dimensional regularisation must be positive, got {mu2}"
        );
        ClosedForm { mu2 }
    }

    /// `ln((−s − i0)/μ²)`.
    fn log(&self, s: f64) -> Complex64 {
        Complex64::new((s.abs() / self.mu2).ln(), if s > 0.0 { -PI } else { 0.0 })
    }
}

impl ScalarIntegrals for ClosedForm {
    fn mu2(&self) -> f64 {
        self.mu2
    }

    /// `A_0(m²) = m² (1/ε + 1 − ln(m²/μ²))` (EZ sec. 4.1); zero for `m² = 0`.
    fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
        check_arguments("A0", &[], &[m0])?;
        if m0 == 0.0 {
            return Ok(Laurent::ZERO);
        }
        Ok(Laurent {
            double_pole: Complex64::ZERO,
            single_pole: m0.into(),
            finite: (m0 * (1.0 - (m0 / self.mu2).ln())).into(),
        })
    }

    /// The integral of EZ sec. 4.2 for real masses and any real `p²`, on and
    /// off threshold; zero when all three arguments vanish.
    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
        check_arguments("B0", &[p10], &[m0, m1])?;
        Ok(self.bubble(p10, m0, m1))
    }

    /// The value of [`c0_with_precision`](Self::c0_with_precision).
    fn c0(&self, invariants: [f64; 3], masses: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
        Ok(self.c0_with_precision(invariants, masses)?.0)
    }

    /// The value of [`d0_with_precision`](Self::d0_with_precision).
    fn d0(&self, invariants: [f64; 6], masses: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
        Ok(self.d0_with_precision(invariants, masses)?.0)
    }

    /// All propagators massless (EZ triangles 1 and 2, and the finite triangle
    /// with three off-shell legs), or all massive.
    ///
    /// With three masses the integral is finite and has a bound of its own.
    /// Refused are a triangle with some of its masses zero; legs that no real
    /// momenta have, unless one is light-like and the masses are equal; a
    /// vanishing Källén function of the legs, with the same exception; and the
    /// leading Landau singularity.
    fn c0_with_precision(
        &self,
        invariants: [f64; 3],
        masses: [f64; 3],
    ) -> Result<(Laurent, Option<f64>), ScalarIntegralError> {
        check_arguments("C0", &invariants, &masses)?;
        if all_massive("C0", &masses)? {
            return Ok(massive_triangle::triangle(invariants, masses)?.series());
        }
        Ok((self.triangle(invariants), None))
    }

    /// All propagators massless, with at most three off-shell legs (EZ boxes 1
    /// to 5), or all massive.
    ///
    /// With four masses the integral is finite and has a bound of its own. It
    /// is refused if some of the masses are zero, or if every one of the six
    /// invariants `(p_j − p_k)²` exceeds `(m_j − m_k)²`, which for equal masses
    /// means that none is light-like or space-like.
    ///
    /// The massless integral is symmetric under all 24 orderings of its propagators, so
    /// a vanishing `p20` or `p31` is accepted too wherever some ordering turns
    /// the set of invariants into one of those boxes. Refused, besides the
    /// four-off-shell-leg box: the degenerate kinematics in which three
    /// propagators are pairwise light-like separated or one is light-like
    /// separated from the other three (a two-to-two forward limit), and the
    /// leading Landau singularity `p20 p31 = p21 p30` in the region where the
    /// integral diverges there.
    fn d0_with_precision(
        &self,
        invariants: [f64; 6],
        masses: [f64; 4],
    ) -> Result<(Laurent, Option<f64>), ScalarIntegralError> {
        check_arguments("D0", &invariants, &masses)?;
        if all_massive("D0", &masses)? {
            return Ok(massive_box::four_point(invariants, masses)?.series());
        }
        Ok((self.four_point(invariants)?, None))
    }
}

fn unsupported(integral: &'static str, reason: String) -> ScalarIntegralError {
    ScalarIntegralError::Unsupported { integral, reason }
}

fn check_arguments(
    integral: &'static str,
    invariants: &[f64],
    masses: &[f64],
) -> Result<(), ScalarIntegralError> {
    if let Some(x) = invariants.iter().chain(masses).find(|x| !x.is_finite()) {
        return Err(unsupported(integral, format!("non-finite argument {x}")));
    }
    if let Some(m) = masses.iter().find(|&&m| m < 0.0) {
        return Err(unsupported(integral, format!("negative squared mass {m}")));
    }
    Ok(())
}

/// Whether the propagators are all massive, not all massless; a mixture is refused.
fn all_massive(integral: &'static str, masses: &[f64]) -> Result<bool, ScalarIntegralError> {
    let massive = masses.iter().filter(|&&m| m != 0.0).count();
    if massive != 0 && massive != masses.len() {
        return Err(unsupported(
            integral,
            format!("massless and massive propagators together (squared masses {masses:?})"),
        ));
    }
    Ok(massive != 0)
}

/// A finite integral with a bound on its relative error.
struct Bounded {
    value: Complex64,
    precision: f64,
}

impl Bounded {
    fn series(self) -> (Laurent, Option<f64>) {
        (Laurent::constant(self.value), Some(self.precision))
    }
}

/// Refuses a value of which no digit is known.
fn bounded(
    integral: &'static str,
    value: Complex64,
    precision: f64,
) -> Result<Bounded, ScalarIntegralError> {
    if value.is_finite() && precision < 1.0 {
        Ok(Bounded { value, precision })
    } else {
        Err(unsupported(
            integral,
            "on or beside a singularity: cancellation leaves no digit".to_string(),
        ))
    }
}

/// The mean of `f` over the segment from `a` to `b` of the complex plane, by
/// the eight-point Gauss–Legendre rule.
///
/// This is the divided difference `(F(b) − F(a))/(b − a)` of a primitive `F`,
/// without the cancellation that ratio suffers for `a → b`. With the nearest
/// singularity of `f` at least ten half-lengths from the midpoint the rule's
/// error is below `20^{−16}` of the integrand's size.
fn segment_mean(a: Complex64, b: Complex64, f: impl Fn(Complex64) -> Complex64) -> Complex64 {
    const RULE: [(f64, f64); 4] = [
        (0.183_434_642_495_649_8, 0.362_683_783_378_362),
        (0.525_532_409_916_329, 0.313_706_645_877_887_3),
        (0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
        (0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
    ];
    let middle = (a + b) * 0.5;
    let half = (b - a) * 0.5;
    RULE.iter()
        .map(|&(x, w)| (f(middle + half * x) + f(middle - half * x)) * (0.5 * w))
        .sum()
}

/// `ln(r)/(1 − r)` for `r = a/b` and `log = ln r` on the sheet the caller has
/// continued it to; regular at `a = b` on the principal sheet.
fn log_over_one_minus(a: f64, b: f64, log: Complex64) -> Complex64 {
    let x = (a - b) / b;
    if log.im == 0.0 && x.abs() < 0.5 {
        let slope = if x == 0.0 { 1.0 } else { x.ln_1p() / x };
        return (-slope).into();
    }
    log / -x
}

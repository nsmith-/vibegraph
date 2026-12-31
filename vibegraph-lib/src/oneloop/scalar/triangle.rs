//! The three-point integral with massless propagators.

use std::f64::consts::PI;

use num_complex::Complex64;
use polylog::Li2;

use super::{log_over_one_minus, segment_mean, ClosedForm};
use crate::oneloop::laurent::Laurent;

impl ClosedForm {
    /// `C_0` with massless propagators; symmetric in its three invariants.
    pub(super) fn triangle(&self, invariants: [f64; 3]) -> Laurent {
        let mut p = invariants;
        // Off-shell legs last.
        p.sort_by_key(|&x| x != 0.0);
        match p.map(|x| x != 0.0) {
            [_, _, false] => Laurent::ZERO,
            [_, false, true] => self.triangle_one_leg(p[2]),
            [false, true, true] => self.triangle_two_legs(p[1], p[2]),
            [true, _, _] => Laurent::constant(self.triangle_three_legs(p)),
        }
    }

    /// `I₃(0, 0, p²; 0, 0, 0)`, EZ triangle 1.
    fn triangle_one_leg(&self, p: f64) -> Laurent {
        let l = self.log(p);
        Laurent {
            double_pole: 1.0.into(),
            single_pole: -l,
            finite: l * l * 0.5,
        } * (1.0 / p)
    }

    /// `I₃(0, p₂², p₃²; 0, 0, 0)`, EZ triangle 2 (eq. (tri2)). The logarithm
    /// over `p₂² − p₃²` is evaluated as one function, regular at `p₂² = p₃²`.
    fn triangle_two_legs(&self, p2: f64, p3: f64) -> Laurent {
        let (l2, l3) = (self.log(p2), self.log(p3));
        let slope = log_over_one_minus(p3, p2, l3 - l2) / p2;
        Laurent {
            double_pole: Complex64::ZERO,
            single_pole: slope,
            finite: -slope * (l2 + l3) * 0.5,
        }
    }

    /// The finite triangle with three off-shell legs ('t Hooft and Veltman,
    /// Nucl. Phys. B153 (1979) 365; Bern, Dixon and Kosower, hep-ph/9306240,
    /// for massless propagators):
    ///
    /// ```text
    /// C_0 = g/(p₃² (z − z̄)),
    /// g = 2 Li₂(z) − 2 Li₂(z̄) + ln(z z̄) ln((1 − z)/(1 − z̄)),
    /// z z̄ = p₁²/p₃²,   (1 − z)(1 − z̄) = p₂²/p₃².
    /// ```
    ///
    /// `p₃²` is the invariant of largest magnitude, which keeps every function
    /// on its principal sheet when the three have one sign: the common phase
    /// drops out of the ratios and the integral is real. For mixed signs the
    /// Källén function is positive, the roots are real, and the continuation
    /// starts at small `p₁²/p₃²`, `p₂²/p₃²`, where `z̄ ≈ p₁²/p₃²` and
    /// `1 − z ≈ p₂²/p₃²`, so that each of `z̄` and `1 − z` carries the phase of
    /// its ratio.
    fn triangle_three_legs(&self, mut p: [f64; 3]) -> Complex64 {
        p.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let [mut p1, mut p2, p3] = p;
        if p2 * p3 < 0.0 && p1 * p3 > 0.0 {
            // A single leg of the opposite sign to `p₃²` is `p₁²`.
            std::mem::swap(&mut p1, &mut p2);
        }
        let (u, v) = (p1 / p3, p2 / p3);
        let log_u = self.log(p1) - self.log(p3);
        let one_minus_u = (p3 - p1) / p3;
        let one_minus_v = (p3 - p2) / p3;
        // z + z̄ and (1 − z) + (1 − z̄).
        let sum = one_minus_v + u;
        let complement = one_minus_u + v;

        if v < 0.0 {
            // Both ratios negative: z̄ < 0 and z > 1, with ln(1 − z) on the side
            // of the cut that ln(p₂²/p₃²) is on.
            let root = ((u - v) * (u - v) - 2.0 * (u + v) + 1.0).sqrt();
            let (z, zbar) = split_product(u, sum, root);
            let (rest_bar, rest) = split_product(v, complement, root);
            let phase = log_u.im;
            let li2_z = Complex64::new(z.li2(), -phase * z.ln());
            let g =
                (li2_z - zbar.li2()) * 2.0 + log_u * Complex64::new((-rest / rest_bar).ln(), phase);
            debug_assert!(phase.abs() == PI);
            return g / (p3 * root);
        }

        let discriminant = one_minus_u * one_minus_u - v * (2.0 * (1.0 + u) - v);
        let (z, zbar, rest, rest_bar): (Complex64, Complex64, Complex64, Complex64);
        if discriminant < 0.0 {
            let root = (-discriminant).sqrt();
            z = Complex64::new(sum, root) * 0.5;
            rest = Complex64::new(complement, -root) * 0.5;
            zbar = z.conj();
            rest_bar = rest.conj();
        } else {
            let root = discriminant.sqrt();
            let roots = split_product(u, sum, root);
            let rests = split_product(v, complement, root);
            (z, zbar) = (roots.0.into(), roots.1.into());
            (rest_bar, rest) = (rests.0.into(), rests.1.into());
        }
        let difference = z - zbar;
        // At z = z̄ the ratio g/(z − z̄) is the derivative of g along the segment
        // from z̄ to z at fixed ln(z z̄).
        let ratio = if difference.norm() < 0.1 * (rest + rest_bar).norm() {
            segment_mean(rest_bar, rest, |rest| {
                let z = 1.0 - rest;
                let slope = if z.norm() < 0.05 {
                    // −ln(1 − z)/z, truncated below 10⁻¹⁸.
                    (1..=14)
                        .rev()
                        .fold(Complex64::ZERO, |s, n| s * z + 1.0 / n as f64)
                } else {
                    -rest.ln() / z
                };
                slope * 2.0 - log_u / rest
            })
        } else {
            ((z.li2() - zbar.li2()) * 2.0 + log_u * (rest / rest_bar).ln()) / difference
        };
        ratio / p3
    }
}

/// The real `(a, b)`, `a ≥ b`, with `a + b = sum`, `a b = product` and
/// `a − b = difference`, without cancellation.
fn split_product(product: f64, sum: f64, difference: f64) -> (f64, f64) {
    if sum >= 0.0 {
        let a = 0.5 * (sum + difference);
        (a, product / a)
    } else {
        let b = 0.5 * (sum - difference);
        (product / b, b)
    }
}

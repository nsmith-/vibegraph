//! The two-point integral.

use std::f64::consts::PI;

use num_complex::Complex64;

use super::ClosedForm;
use crate::oneloop::laurent::Laurent;

impl ClosedForm {
    /// `B_0 = 1/ε − ∫₀¹ dx ln((M(x) − i0)/μ²)` with
    /// `M = (1 − x) m0 + x m1 − x(1 − x) p` (EZ sec. 4.2).
    ///
    /// With `m0` the larger mass, `M = m0 (1 − t₁x)(1 − t₂x)`, so the constant
    /// is `−ln(m0/μ²) − J(t₁) − J(t₂)`. The inverse roots `t` stay regular where
    /// EZ's roots `γ = 1/t` run to infinity, at `p → 0`.
    pub(super) fn bubble(&self, p: f64, m0: f64, m1: f64) -> Laurent {
        let (m0, m1) = if m0 >= m1 { (m0, m1) } else { (m1, m0) };
        let finite = if m0 == 0.0 {
            if p == 0.0 {
                return Laurent::ZERO;
            }
            2.0 - self.log(p)
        } else {
            let [t1, t2] = inverse_roots(p / m0, m1 / m0);
            let sheet = |t: Complex64, side: f64| {
                if t.im == 0.0 && t.re > 1.0 {
                    Complex64::new(0.0, side * PI)
                } else {
                    Complex64::ZERO
                }
            };
            // Between two roots inside (0, 1), M < 0 and ln(M − i0) = ln|M| − iπ:
            // the root met first (the larger t) switches the −iπ on.
            -(m0 / self.mu2).ln() - log_mean(t1, sheet(t1, -1.0)) - log_mean(t2, sheet(t2, 1.0))
        };
        Laurent {
            double_pole: Complex64::ZERO,
            single_pole: 1.0.into(),
            finite,
        }
    }
}

/// The `t₁`, `t₂` of `M(x)/m0 = (1 − t₁x)(1 − t₂x)`, where
/// `M(x)/m0 = 1 + (m − 1 − p) x + p x²` with `p`, `m` in units of `m0` and `0 ≤ m ≤ 1`; if real, `t₁ ≥ t₂`.
fn inverse_roots(p: f64, m: f64) -> [Complex64; 2] {
    let sum = 1.0 + p - m;
    let discriminant = if p < 0.0 {
        (1.0 - m) * (1.0 - m) + p * p - 2.0 * p * (1.0 + m)
    } else {
        (1.0 - p) * (1.0 - p) - m * (2.0 * (1.0 + p) - m)
    };
    if discriminant < 0.0 {
        let t = Complex64::new(sum, (-discriminant).sqrt()) * 0.5;
        return [t, t.conj()];
    }
    let root = discriminant.sqrt();
    let (t1, t2) = if sum >= 0.0 {
        let t1 = 0.5 * (sum + root);
        (t1, if t1 == 0.0 { 0.0 } else { p / t1 })
    } else {
        let t2 = 0.5 * (sum - root);
        (p / t2, t2)
    };
    [t1.into(), t2.into()]
}

/// `J(t) = ∫₀¹ dx ln(1 − t x) = −1 − (1 − t) ln(1 − t)/t`, where `sheet` is what
/// the logarithm of a negative `1 − t` adds to its real part.
fn log_mean(t: Complex64, sheet: Complex64) -> Complex64 {
    if t.norm() < 0.1 {
        // −Σ tⁿ/(n(n + 1)), truncated below 10⁻¹⁸.
        return -(1..=16).rev().fold(Complex64::ZERO, |sum, n| {
            t * (sum + 1.0 / (n * (n + 1)) as f64)
        });
    }
    let rest = 1.0 - t;
    if rest == Complex64::ZERO {
        return (-1.0).into();
    }
    let log = if t.im == 0.0 {
        rest.re.abs().ln() + sheet
    } else {
        rest.ln()
    };
    -1.0 - rest * log / t
}

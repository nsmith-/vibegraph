//! Laurent series in the dimensional regulator, truncated after the constant.

use std::ops::{Add, Mul, Neg, Sub};

use num_complex::Complex64;

/// `double_pole/ε² + single_pole/ε + finite`, with `D = 4 − 2ε`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Laurent {
    pub double_pole: Complex64,
    pub single_pole: Complex64,
    pub finite: Complex64,
}

impl Laurent {
    pub const ZERO: Laurent = Laurent {
        double_pole: Complex64::ZERO,
        single_pole: Complex64::ZERO,
        finite: Complex64::ZERO,
    };

    /// A series with no pole.
    pub fn constant(finite: Complex64) -> Laurent {
        Laurent {
            finite,
            ..Laurent::ZERO
        }
    }

    /// The product with a function analytic at `ε = 0`, given by its Taylor
    /// coefficients `f(ε) = taylor[0] + taylor[1] ε + taylor[2] ε² + O(ε³)`.
    ///
    /// This is how the `ε`-dependence of a `D`-dimensional coefficient (a
    /// `1/(D − 1)`, a `D − 2`) turns a pole into a rational term.
    pub fn times_analytic(self, taylor: [Complex64; 3]) -> Laurent {
        let [f0, f1, f2] = taylor;
        Laurent {
            double_pole: self.double_pole * f0,
            single_pole: self.single_pole * f0 + self.double_pole * f1,
            finite: self.finite * f0 + self.single_pole * f1 + self.double_pole * f2,
        }
    }
}

impl Add for Laurent {
    type Output = Laurent;
    fn add(self, rhs: Laurent) -> Laurent {
        Laurent {
            double_pole: self.double_pole + rhs.double_pole,
            single_pole: self.single_pole + rhs.single_pole,
            finite: self.finite + rhs.finite,
        }
    }
}

impl Sub for Laurent {
    type Output = Laurent;
    fn sub(self, rhs: Laurent) -> Laurent {
        self + (-rhs)
    }
}

impl Neg for Laurent {
    type Output = Laurent;
    fn neg(self) -> Laurent {
        Laurent {
            double_pole: -self.double_pole,
            single_pole: -self.single_pole,
            finite: -self.finite,
        }
    }
}

impl Mul<Complex64> for Laurent {
    type Output = Laurent;
    fn mul(self, rhs: Complex64) -> Laurent {
        Laurent {
            double_pole: self.double_pole * rhs,
            single_pole: self.single_pole * rhs,
            finite: self.finite * rhs,
        }
    }
}

impl Mul<f64> for Laurent {
    type Output = Laurent;
    fn mul(self, rhs: f64) -> Laurent {
        self * Complex64::new(rhs, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(2/ε² − 3/ε + 5) / (3 − 2ε)`, with `1/(3 − 2ε) = 1/3 + 2ε/9 + 4ε²/27`:
    /// each pole feeds the orders above it. A product that dropped the cross
    /// terms would return `5/3` for the constant instead of `35/27`.
    #[test]
    fn an_analytic_factor_moves_poles_into_the_constant() {
        let real = |x: f64| Complex64::new(x, 0.0);
        let series = Laurent {
            double_pole: real(2.0),
            single_pole: real(-3.0),
            finite: real(5.0),
        };
        let product = series.times_analytic([real(1.0 / 3.0), real(2.0 / 9.0), real(4.0 / 27.0)]);
        let close = |a: Complex64, b: f64| (a - real(b)).norm() < 1e-14;
        assert!(close(product.double_pole, 2.0 / 3.0));
        assert!(close(product.single_pole, -1.0 + 4.0 / 9.0));
        assert!(close(product.finite, 35.0 / 27.0));
    }
}

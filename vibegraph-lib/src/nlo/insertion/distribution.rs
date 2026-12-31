//! Distributions in the momentum fraction `x`: a regular part, a
//! plus-distribution part and a `δ(1−x)` coefficient.
//!
//! # Definition
//!
//! A [`PlusDistribution`] `D` acts on a test function `F` as
//!
//! ```text
//! ∫₀¹ dx D(x) F(x) = ∫₀¹ dx { r(x) F(x) + g(x) [F(x) − F(1)] } + c F(1)
//! ```
//!
//! with `r` = [`regular`](PlusDistribution::regular), `g` =
//! [`plus`](PlusDistribution::plus) and `c` = [`delta`](PlusDistribution::delta).
//! `r` may have an integrable logarithm at `x = 1`. When `F` is only integrated
//! over `[η, 1]`, the subtraction over `[0, η]` survives as a boundary term:
//!
//! ```text
//! ∫_η¹ dx D(x) F(x) = ∫_η¹ dx { [r(x) + g(x)] F(x) − g(x) F(1) }
//!                     + [c − ∫₀^η dx g(x)] F(1)
//!                   = ∫_η¹ dx { above(x) F(x) − plus(x) F(1) } + endpoint(η) F(1)
//! ```
//!
//! # What an integrand supplies
//!
//! One uniform `x ∈ (η, 1)` per phase-space point, with weight `1 − η`, and `F`
//! twice: at `x` and at 1. `F` is **everything** that multiplies the
//! distribution. There are two ways to lay out the convolution of a partonic
//! cross section `∫₀¹ dx D(x) σ_B(x η_a)` with a density `f(η_a)`, and they
//! differ in `F` and in `η`:
//!
//! 1. *Fixed Born point.* With `ξ = x η_a` the momentum fraction that enters the
//!    Born process,
//!    `∫dη_a f(η_a) ∫dx D σ_B(x η_a) = ∫dξ σ_B(ξ) ∫_ξ¹ (dx/x) f(ξ/x) D(x)`.
//!    The Born matrix element, flux, scales and cuts are those of `ξ` for both
//!    terms, `F(x) = f(ξ/x)/x`, and the lower limit is `η = ξ`. One Born
//!    evaluation serves both terms and `D` is one object.
//! 2. *Fixed real beam.* `η_a` is fixed, `η = 0` (so the boundary term
//!    vanishes) and `F(x)` is the LO integrand with `x p_a` incoming, its flux
//!    factor `1/(4 x p_a·p_b)` and its cuts included, which is zero below
//!    threshold. The Born point differs between the two terms, and where `D`'s
//!    coefficients depend on the Born point (the correlated squared amplitudes
//!    and the logarithms of the `P` operator) each term takes the distribution
//!    **of its own point**: `above(x)` from the point at `x`, `plus(x)` and
//!    `endpoint(η)` from the point at 1.

use std::ops::{Add, AddAssign, Mul};

/// A linear combination of `1/x`, `1`, `x` and `x²`, in that order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Powers(pub(super) [f64; 4]);

impl Powers {
    pub(super) fn at(&self, x: f64) -> f64 {
        let [inverse, constant, linear, quadratic] = self.0;
        inverse / x + constant + x * (linear + x * quadratic)
    }

    fn combine(&self, other: &Self, scale: f64) -> Self {
        Self(std::array::from_fn(|n| self.0[n] + scale * other.0[n]))
    }
}

/// A distribution on `0 < x ≤ 1`, closed under sums and scaling.
///
/// The module's introduction defines its action and what a caller must supply.
///
/// The plus part is a combination of `1/(1−x)` and `ln(1−x)/(1−x)` only. A
/// kernel printed with `[ln((1−x)/x)/(1−x)]_+` is stored with `−ln x/(1−x)`,
/// which is regular at `x = 1`, in the regular part, and the constant
/// `∫₀¹ −ln x/(1−x) dx = π²/6` moved into [`delta`](Self::delta). So `delta` is
/// not the coefficient of `δ(1−x)` as printed, while the distribution is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlusDistribution {
    /// Coefficient functions of 1, `ln(1−x)` and `ln x` in the regular part.
    pub(super) regular: [Powers; 3],
    /// Coefficient of `ln x/(1−x)` in the regular part.
    pub(super) ln_x_over_one_minus_x: f64,
    /// Coefficients of `[1/(1−x)]_+` and `[ln(1−x)/(1−x)]_+`.
    pub(super) plus: [f64; 2],
    /// Coefficient of `δ(1−x)`.
    pub(super) delta: f64,
}

impl PlusDistribution {
    /// The part that is not subtracted, at `0 < x < 1`.
    pub fn regular(&self, x: f64) -> f64 {
        let [one, ln_one_minus_x, ln_x] = &self.regular;
        one.at(x)
            + ln_one_minus_x.at(x) * (1.0 - x).ln()
            + (ln_x.at(x) + self.ln_x_over_one_minus_x / (1.0 - x)) * x.ln()
    }

    /// The function `g` under the plus prescription, at `0 ≤ x < 1`.
    pub fn plus(&self, x: f64) -> f64 {
        (self.plus[0] + self.plus[1] * (1.0 - x).ln()) / (1.0 - x)
    }

    /// The coefficient of `δ(1−x)`.
    #[cfg(test)]
    pub fn delta(&self) -> f64 {
        self.delta
    }

    /// The function the distribution is at `0 < x < 1`: what multiplies `F(x)`.
    pub fn above(&self, x: f64) -> f64 {
        self.regular(x) + self.plus(x)
    }

    /// What multiplies `F(1)` outside the integral over `[η, 1]`:
    /// `c − ∫₀^η dx g(x)`. At `η = 0` it is [`delta`](Self::delta).
    pub fn endpoint(&self, eta: f64) -> f64 {
        let log = (1.0 - eta).ln();
        self.delta + self.plus[0] * log + 0.5 * self.plus[1] * log * log
    }

    /// `∫_η¹ dx D(x) F(x)` by tanh–sinh quadrature. `F` is called at interior points and once at 1; it must be smooth
    /// inside `(η, 1)`, and may have integrable singularities at `η`.
    ///
    /// The error is near 1e-12 relative for smooth `F`.
    #[cfg(test)]
    pub fn convolve(&self, eta: f64, f: impl Fn(f64) -> f64) -> f64 {
        let at_one = f(1.0);
        let integral = integrate(eta, 1.0, |x| self.above(x) * f(x) - self.plus(x) * at_one);
        integral + self.endpoint(eta) * at_one
    }
}

/// `∫_lo^hi f` with the substitution `x = mid + half·tanh((π/2) sinh t)`, which
/// makes endpoint logarithms and integrable powers harmless. `f` is not called
/// at the end points.
#[cfg(test)]
pub fn integrate(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> f64 {
    const STEP: f64 = 1.0 / 32.0;
    const REACH: i32 = 128;
    let half = 0.5 * (hi - lo);
    let mut sum = 0.0;
    for n in -REACH..=REACH {
        let t = f64::from(n) * STEP;
        let u = std::f64::consts::FRAC_PI_2 * t.sinh();
        // Distance to the nearer end point, free of cancellation.
        let gap = 2.0 * half / (1.0 + (2.0 * u.abs()).exp());
        let x = if n < 0 { lo + gap } else { hi - gap };
        if x > lo && x < hi {
            sum += f(x) * t.cosh() / u.cosh().powi(2);
        }
    }
    sum * STEP * half * std::f64::consts::FRAC_PI_2
}

impl Add for PlusDistribution {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            regular: std::array::from_fn(|n| self.regular[n].combine(&other.regular[n], 1.0)),
            ln_x_over_one_minus_x: self.ln_x_over_one_minus_x + other.ln_x_over_one_minus_x,
            plus: [self.plus[0] + other.plus[0], self.plus[1] + other.plus[1]],
            delta: self.delta + other.delta,
        }
    }
}

impl AddAssign for PlusDistribution {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Mul<f64> for PlusDistribution {
    type Output = Self;

    fn mul(self, scale: f64) -> Self {
        Self {
            regular: self
                .regular
                .map(|part| Powers::default().combine(&part, scale)),
            ln_x_over_one_minus_x: self.ln_x_over_one_minus_x * scale,
            plus: self.plus.map(|c| c * scale),
            delta: self.delta * scale,
        }
    }
}

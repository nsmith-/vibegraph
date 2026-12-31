//! The part of an FKS cross section that lives on Born kinematics: the integrals of the
//! counterterms and the one-loop amplitude.
//!
//! Next to the Born itself, a point contributes (equations `dsignC`, `dsignS`, `dsignV`)
//!
//! ```text
//! (α_s/2π) { B 𝒬 − 2 Σ_{k<l} B_kl I_kl + 𝒱_FIN }
//! ```
//!
//! with the arguments of all logarithms relative to the Ellis–Sexton scale `Q`, on which
//! the sum does not depend. [`integrated`] is the first two terms and the logarithms of
//! the renormalisation and factorisation scales, [`one_loop`] the last. Both are linear
//! in the Born, in its average and its identical-particle factor, and return the
//! coefficient of `g_s²`.
//!
//! Equation labels are those of the LaTeX source of arXiv:0908.4272.

use std::f64::consts::PI;
use std::ops::{Add, Mul};

use polylog::Li2;

use super::limits::{LinkedBorn, Measure, Subtraction, ALPHA_S_OVER_2PI};
use crate::helas::repr::lorentz::VectorRepr;
use crate::helas::LorentzVector;
use crate::nlo::dipole::kernels::{C_A, C_F, T_R};
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::insertion::kernels::Parton;
use crate::nlo::insertion::LaurentCoefficients;
use crate::nlo::virtuals::VirtualAmplitude;

/// A contribution as a function of the scales: the coefficients of 1, of `ln(μR²/Q²)`
/// and of `ln(μF²/Q²)`, with `Q` the Ellis–Sexton scale it was computed at.
///
/// The powers of `g_s(μR)` and the parton densities at `μF` are not in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScaleCoefficients {
    pub constant: f64,
    pub mu_r: f64,
    pub mu_f: f64,
}

impl ScaleCoefficients {
    /// The sum at the squared scales `mu_r2`, `mu_f2` and `q2`.
    pub fn at(&self, mu_r2: f64, mu_f2: f64, q2: f64) -> f64 {
        self.constant + self.mu_r * (mu_r2 / q2).ln() + self.mu_f * (mu_f2 / q2).ln()
    }
}

impl Add for ScaleCoefficients {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            constant: self.constant + other.constant,
            mu_r: self.mu_r + other.mu_r,
            mu_f: self.mu_f + other.mu_f,
        }
    }
}

impl Mul<f64> for ScaleCoefficients {
    type Output = Self;

    fn mul(self, scale: f64) -> Self {
        Self {
            constant: self.constant * scale,
            mu_r: self.mu_r * scale,
            mu_f: self.mu_f * scale,
        }
    }
}

/// `γ'` of equations `gmmprimeglu` and `gmmprimeqrk`, for `n_f` massless flavours: the
/// finite part of a parton's collinear integral.
///
/// Not the dipoles' [`Parton::k`], whose remainder is defined by another counterterm.
pub fn gamma_prime(parton: Parton, n_f: u32) -> f64 {
    let two_thirds_pi2 = 2.0 / 3.0 * PI * PI;
    match parton {
        Parton::Quark => (6.5 - two_thirds_pi2) * C_F,
        Parton::Gluon => (67.0 / 9.0 - two_thirds_pi2) * C_A - 23.0 / 9.0 * T_R * f64::from(n_f),
    }
}

/// The finite part `I_kl` of an eikonal factor integrated over a soft gluon with
/// `ξ < ξ_cut`, for two massless legs: equation `eik00`, routine `eikonal_Ireg`,
///
/// ```text
/// I = ½ L² + L ln r − Li₂(r) + ½ ln² r − ln(1−r) ln r = ½ (L + ln r)² + Li₂(1−r) − π²/6
/// ```
///
/// with `L = ln(ξ_cut² ŝ/Q²)`, given as `log`, and `r = k_k·k_l/(2 E_k E_l) =
/// (1 − cos θ_kl)/2` in the partonic centre of mass. The second form is regular at
/// `r = 1`, where the two legs are back to back.
pub fn eikonal_integral(r: f64, log: f64) -> f64 {
    0.5 * (log + r.ln()).powi(2) + (1.0 - r).li2() - PI * PI / 6.0
}

/// The integrated counterterms at a Born point and the logarithms of `μR` and `μF`, over
/// `g_s²`: `𝒬` of equation `Qdef`, the sum of equation `dsignS`, and equation `Csol` with
/// `2πβ0 = γ_g`. Routine `bornsoftvirtual`.
///
/// `q2` is the square of the Ellis–Sexton scale, `n_f` counts the massless quark
/// flavours a gluon splits into, and the Born cross section is of order
/// `α_s^born_power`.
pub fn integrated(
    born: &LinkedBorn,
    parameters: &Subtraction,
    q2: f64,
    n_f: u32,
    born_power: u32,
) -> ScaleCoefficients {
    let total = born.total();
    let s = total.m2();
    // 2E/√ŝ in the partonic centre of mass.
    let fractions: Vec<f64> = born
        .momenta
        .iter()
        .map(|k| 2.0 * k.dot(&total.dualize()) / s)
        .collect();
    let log_cut = parameters.xi_cut.ln();
    let log_delta = (0.5 * s * parameters.delta_final / q2).ln();

    let (mut constant, mut mu_f) = (0.0, 0.0);
    for (leg, parton) in born.partons.iter().enumerate() {
        let Some(parton) = *parton else { continue };
        let (casimir, gamma) = (parton.casimir(), parton.gamma(n_f));
        if leg < born.n_in {
            mu_f -= gamma + 2.0 * casimir * log_cut;
        } else {
            let log = fractions[leg].ln();
            constant += gamma_prime(parton, n_f)
                - log_delta * (gamma - 2.0 * casimir * (log - log_cut))
                + 2.0 * casimir * (log * log - log_cut * log_cut)
                - 2.0 * gamma * log;
        }
    }
    let log_soft = 2.0 * log_cut + (s / q2).ln();
    let eikonal: f64 = born
        .links()
        .map(|(k, l, b)| {
            let invariant = 2.0 * massless_dot(&born.momenta[k], &born.momenta[l]);
            let r = invariant / (s * fractions[k] * fractions[l]);
            b * eikonal_integral(r.min(1.0), log_soft)
        })
        .sum();
    ScaleCoefficients {
        constant: born.born * constant - 2.0 * eikonal,
        mu_r: f64::from(born_power) * Parton::Gluon.gamma(n_f) * born.born,
        mu_f: mu_f * born.born,
    } * ALPHA_S_OVER_2PI
}

/// `𝒱_FIN` over `g_s²`, to go with [`integrated`] at the same `q2`.
///
/// `𝒱_FIN` is the finite part of the renormalised one-loop amplitude in conventional
/// dimensional regularisation with `(4π)^ε/Γ(1−ε) (μ²/Q²)^ε` in front (equation `Virt1`).
/// That is what a [`VirtualAmplitude`] returns at `μR = Q`, with no constant between the
/// two. Evaluating it at the renormalisation scale instead would leave that scale in the
/// logarithms of the infrared poles; its ultraviolet logarithm is in [`integrated`].
///
/// `momenta` and `born` are as [`VirtualAmplitude::interference`] takes them.
pub fn one_loop(
    amplitude: &dyn VirtualAmplitude,
    momenta: &[LorentzVector<f64>],
    born: f64,
    q2: f64,
) -> f64 {
    of_interference(&amplitude.interference(momenta, born, q2))
}

/// [`one_loop`] of an amplitude already evaluated at `μR = Q`.
pub fn of_interference(v: &LaurentCoefficients) -> f64 {
    v.finite * ALPHA_S_OVER_2PI
}

/// The weight of the Born and of the other n-body terms at a point of a sector:
/// `J_S Δ / (min(ξ_max, 1) ŝ/16π²)`, of `compute_prefactors_nbody`.
///
/// It takes the integral over `ξ`, `y` and `φ` out of the soft configuration's measure,
/// so that the sum over radiation variables gives the integral over the Born's. The
/// [`Measure::jacobian`] must then have no symmetry factor of the sector in it. An
/// integrand that has the Born measure at hand does not need this.
pub fn born_prefactor(soft: &Measure) -> f64 {
    soft.jacobian * soft.range * 16.0 * PI * PI / (soft.xi_max.min(1.0) * soft.s)
}

#[cfg(all(test, feature = "extended-validation"))]
mod loop_tests;
#[cfg(test)]
mod tests;

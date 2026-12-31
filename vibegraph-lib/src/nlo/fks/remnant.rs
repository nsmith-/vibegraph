//! The degenerate remnants: what the collinear counterterm of the parton densities
//! leaves of an emission along a beam.
//!
//! A sector with an incoming `j` has, beside its [local terms](super::limits),
//! (equations `sigcp`, `sigcm`)
//!
//! ```text
//! (α_s/2π) { P̂(1−ξ) [ (1/ξ)_c ln(ŝδ_I/2μF²) + 2 (ln ξ/ξ)_c ] − P̂'(1−ξ) (1/ξ)_c } B((1−ξ)k_j)
//! ```
//!
//! with the plus distributions of `ξ_cut` and densities in the MS-bar scheme. The value
//! at `ξ` belongs to the collinear counter-event ([`collinear`]), the one at `ξ = 0`,
//! with its integral to `ξ_cut`, to the soft-collinear one ([`soft_collinear`]). The
//! parton densities are those of the **real** process's partons, at the momentum
//! fractions of the counter-event.
//!
//! The Born enters as in [`limits`](super::limits), averaged over its own incoming
//! partons; results are over `g_s²`. MadGraph's routines are `sreal_deg`,
//! `compute_prefactors_n1body` and the two `…_collinear_counter_term` of
//! `fks_singular.f`; equation labels are those of the LaTeX source of arXiv:0908.4272.

use std::f64::consts::PI;

use super::limits::{Measure, PointMeasures, Splitting, Subtraction, ALPHA_S_OVER_2PI};
use super::nbody::ScaleCoefficients;
use crate::nlo::dipole::kernels::{InitialSplitting, C_F, T_R};

/// `P̂'(z) = (1 − z) P'(z)`, the part of order `ε` of the unregularised splitting
/// function in `4 − 2ε` dimensions (equation `APdampdef`, routine `AP_reduced_prime`).
pub fn dimensional_kernel(splitting: InitialSplitting, z: f64) -> f64 {
    let w = 1.0 - z;
    match splitting {
        InitialSplitting::GluonToGluon => 0.0,
        InitialSplitting::GluonToQuark => -2.0 * T_R * z * w * w,
        InitialSplitting::QuarkToQuark => -C_F * w * w,
        InitialSplitting::QuarkToGluon => -C_F * z * w,
    }
}

/// The integrand of the remnant at one momentum fraction `z`, times `ξ` and over `g_s²`:
/// what `sreal_deg` returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kernel {
    /// `D0`: multiplies `(1/ξ)_c`.
    pub constant: f64,
    /// `D1`: multiplies `(ln ξ/ξ)_c`.
    pub log_xi: f64,
    /// `D_F`: multiplies `ln(μF²/Q²) (1/ξ)_c`.
    pub mu_f: f64,
}

impl Kernel {
    /// `s` is the `ŝ` of the configuration the remnant belongs to, `q2` the square of the
    /// Ellis–Sexton scale. The `1/z` turns the flux of the real process into the Born's.
    pub fn new(
        splitting: InitialSplitting,
        z: f64,
        s: f64,
        delta_initial: f64,
        q2: f64,
        born: f64,
    ) -> Self {
        let unit = ALPHA_S_OVER_2PI * born / z;
        let p = Splitting::Initial(splitting).reduced_kernel(z);
        let log = (0.5 * s * delta_initial / q2).ln();
        Self {
            constant: unit * (p * log - dimensional_kernel(splitting, z)),
            log_xi: unit * 2.0 * p,
            mu_f: -unit * p,
        }
    }
}

/// The weights of the two [`Kernel`]s. A counter-event that does not exist at the point
/// has zeros.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RemnantPrefactors {
    /// `f_dc`, of the kernel at `z = 1 − ξ`.
    pub collinear: f64,
    /// `f_1`: of `D0 + D1 ln ξ` at `z = 1`.
    pub subtraction: f64,
    /// `f_2`: `∫ dξ/ξ` between the end of the counter-event's range and `ξ_cut`.
    pub remainder: f64,
    /// `f_3`: `∫ dξ ln ξ/ξ` over the same.
    pub log_remainder: f64,
}

impl RemnantPrefactors {
    /// `f_dc` and `f_dsc(1..3)` of `compute_prefactors_n1body`; its fourth is
    /// `f_1 + f_2`. The range in `y` of the collinear counter-event is spread over, so
    /// the remnants exist where that counter-event does.
    pub fn new(parameters: &Subtraction, point: &PointMeasures) -> Self {
        let collinear = &point.collinear;
        // The emission measure 2ŝ/(4π)³ · 2π, which the remnant does not have, over
        // the width in y.
        let unit = |m: &Measure| m.jacobian * 32.0 * PI * PI / (m.s * parameters.collinear_range);
        let mut factors = Self::default();
        if parameters.is_collinear(point) {
            factors.collinear = unit(collinear) * collinear.range / collinear.xi;
        }
        if parameters.is_soft_collinear(point) {
            let unit = unit(&point.soft_collinear);
            let end = parameters.soft_end(collinear);
            factors.subtraction = unit * collinear.range / collinear.xi;
            factors.remainder = unit * parameters.soft_remainder(collinear);
            factors.log_remainder = unit * 0.5 * collinear.range / end
                * (parameters.xi_cut.ln().powi(2) - end.ln().powi(2));
        }
        factors
    }
}

/// The remnant on the collinear counter-event: `[D0(z) + D1(z) ln ξ] f_dc` at
/// `z = 1 − ξ`.
///
/// `born` is the Born at the counter-event's reduced momenta, `q2` the square of the
/// Ellis–Sexton scale.
pub fn collinear(
    parameters: &Subtraction,
    splitting: InitialSplitting,
    point: &PointMeasures,
    q2: f64,
    born: f64,
) -> ScaleCoefficients {
    let Measure { xi, s, .. } = point.collinear;
    let weight = RemnantPrefactors::new(parameters, point).collinear;
    let kernel = Kernel::new(splitting, 1.0 - xi, s, parameters.delta_initial, q2, born);
    ScaleCoefficients {
        constant: (kernel.constant + kernel.log_xi * xi.ln()) * weight,
        mu_r: 0.0,
        mu_f: kernel.mu_f * weight,
    }
}

/// The remnant on the soft-collinear counter-event:
/// `−[D0(1) + D1(1) ln ξ] f_1 − D0(1) f_2 − D1(1) f_3`, with `ξ` the collinear
/// configuration's. Zero if `i` is not a gluon. Arguments as for [`collinear`].
pub fn soft_collinear(
    parameters: &Subtraction,
    splitting: InitialSplitting,
    point: &PointMeasures,
    q2: f64,
    born: f64,
) -> ScaleCoefficients {
    let factors = RemnantPrefactors::new(parameters, point);
    let s = point.soft_collinear.s;
    let kernel = Kernel::new(splitting, 1.0, s, parameters.delta_initial, q2, born);
    let plain = factors.subtraction + factors.remainder;
    let log = factors.subtraction * point.collinear.xi.ln() + factors.log_remainder;
    ScaleCoefficients {
        constant: -kernel.constant * plain - kernel.log_xi * log,
        mu_r: 0.0,
        mu_f: -kernel.mu_f * plain,
    }
}

#[cfg(test)]
mod tests;

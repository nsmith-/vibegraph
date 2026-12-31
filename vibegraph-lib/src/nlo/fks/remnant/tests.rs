//! The remnants together with the local terms and the n-body part, against the known
//! coefficient functions of a colourless final state.

use super::super::limits::{self, soft};
use super::super::nbody::{integrated, one_loop};
use super::super::test_support::{close, ratio, towards, PartonPair, Sector, SETTINGS};
use super::*;
use crate::nlo::dipole::kernels::C_A;
use crate::nlo::insertion::distribution::integrate;
use crate::nlo::insertion::kernels::{emitter, incoming, splitting_function, Parton};
use crate::nlo::virtuals::QuarkFormFactor;

const N_F: u32 = 5;

/// Squared scales in units of the final state's squared mass: `μR²`, `μF²`, `Q²`.
const SCALES: [[f64; 3]; 2] = [[1.0, 1.0, 1.0], [0.6, 2.7, 0.2]];

/// Luminosities `ℒ(M²/z)/ℒ(M²)` as a power of `z`, with the largest `ξ` the beams leave:
/// all of it, and less than any of the soft ranges.
const LUMINOSITIES: [(i32, f64); 3] = [(3, 1.0), (5, 1.0), (1, 0.15)];

/// A coefficient function `W(z)` in units of `α_s/2π`, such that the rate over the Born's
/// is `∫dz W(z) ℒ(M²/z)/ℒ(M²)`.
struct Coefficient<'a> {
    delta: f64,
    /// Of `[1/(1−z)]_+` and `[ln(1−z)/(1−z)]_+`.
    plus: [&'a dyn Fn(f64) -> f64; 2],
    /// Of `z` and `1 − z`, the latter free of rounding.
    regular: &'a dyn Fn(f64, f64) -> f64,
}

impl Coefficient<'_> {
    fn convolve(&self, f: impl Fn(f64) -> f64, xi_max: f64) -> f64 {
        let log = xi_max.ln();
        let at_one = f(1.0);
        let integrand = |xi: f64, z: f64| {
            let plus = |n: usize| (self.plus[n](z) * f(z) - self.plus[n](1.0) * at_one) / xi;
            plus(0) + plus(1) * xi.ln() + (self.regular)(z, xi) * f(z)
        };
        // Each half in the variable that is small at its end.
        let half = 0.5 * xi_max;
        let integral = integrate(0.0, half, |xi| integrand(xi, 1.0 - xi))
            + integrate(1.0 - xi_max, 1.0 - half, |z| integrand(1.0 - z, z));
        let ends = self.plus[0](1.0) * log + 0.5 * self.plus[1](1.0) * log * log;
        integral + (self.delta + ends) * at_one
    }
}

/// `ln z/(1−z)`, given both.
fn ln_over(z: f64, xi: f64) -> f64 {
    let log = if z < 0.5 { z.ln() } else { (-xi).ln_1p() };
    log / xi
}

/// `σ_real/σ_Born` for a colourless state of mass 1 from two beams, in units of `α_s/2π`:
/// one sector with `i` along beam 1 and its remnant.
///
/// `matrix_element` is `|M|²/(g_s² B)` as a function of `ŝ`, `t = −2k_1·k_i` and
/// `u = −2k_2·k_i`. With `two_sectors`, `i` is singular along beam 2 as well and the
/// sector function shares it out.
///
/// The luminosity depends on `x_1 x_2` alone and the integral over the rapidity is left
/// out, so that `ξ_max` does not depend on `y`.
fn emission(
    splitting: InitialSplitting,
    matrix_element: &dyn Fn(f64, f64, f64) -> f64,
    two_sectors: bool,
    luminosity: (i32, f64),
    parameters: &Subtraction,
    [_, mu_f2, q2]: [f64; 3],
) -> f64 {
    let (power, xi_max) = luminosity;
    let kind = Splitting::Initial(splitting);
    let pair = PartonPair::incoming(emitter(splitting), 1.0);
    let born = pair.born();
    let share = |w: f64| {
        if two_sectors {
            1.0 / (1.0 + ratio(w, 2.0 - w))
        } else {
            1.0
        }
    };
    let s = |xi: f64| 1.0 / (1.0 - xi);
    let along_q = (kind.mother() == Parton::Gluon).then_some(0.5);
    let event = |xi: f64, w: f64| {
        let s = s(xi);
        let (t, u) = (-0.5 * s * xi * w, -0.5 * s * xi * (2.0 - w));
        share(w) * xi * xi * w * matrix_element(s, t, u)
    };
    let soft_limit = |w: f64| {
        if kind.emits_a_gluon() {
            share(w) * soft(&born, 0, &towards(w, 0.3), w)
        } else {
            0.0
        }
    };
    Sector {
        splitting: kind,
        xi_max,
        event: &event,
        soft: &soft_limit,
        collinear: &|xi| limits::collinear(kind, 1.0 - xi, s(xi), 1.0, along_q),
        soft_collinear: limits::soft_collinear(kind, 1.0, 1.0),
        s: &s,
        // dx₁dx₂ dΦ_{n+1} over dx̄₁dx̄₂ dΦ_n is ŝ/(4π)³/(1−ξ), the flux s̄/ŝ.
        jacobian: &|xi, _| 2.0 * PI * s(xi) / (4.0 * PI).powi(3) * (1.0 - xi).powi(power),
    }
    .integrate(parameters, |point| {
        let sum = collinear(parameters, splitting, point, q2, 1.0)
            + soft_collinear(parameters, splitting, point, q2, 1.0);
        sum.at(1.0, mu_f2, q2)
    })
}

/// The local, integrated and one-loop terms and the remnants of `real` against `want`, at
/// every luminosity, setting of the subtraction and choice of scales.
fn assert_rate(
    what: &str,
    rate: impl Fn(&Subtraction, [f64; 3], (i32, f64)) -> f64,
    want: impl Fn([f64; 3], (i32, f64)) -> f64,
) {
    for luminosity in LUMINOSITIES {
        for parameters in &SETTINGS {
            for scales in SCALES {
                let (got, want) = (
                    rate(parameters, scales, luminosity),
                    want(scales, luminosity),
                );
                println!("{what} {luminosity:?} {scales:?} {parameters:?}: {got:.9} {want:.9}");
                close(got, want, 1e-7, what);
            }
        }
    }
}

/// `q q̄ → ℓℓ + X`: the coefficient function
///
/// ```text
/// C_F { (2π²/3 − 8) δ(1−z) + 4(1+z²)[ln(1−z)/(1−z)]_+ − 2(1+z²)/(1−z) ln z
///       − 2 ln(μF²/M²) [(1+z²)/(1−z)]_+ }
/// ```
///
/// (hep-ph/0306192, `qqNLO`) for five settings of the subtraction, two of the scales,
/// three luminosities.
///
/// Catches the sign or a wrong `P̂'` of `q → q g`, a wrong logarithm, power of `z` or
/// prefactor in either remnant, a wrong `μF` coefficient in the n-body part or the
/// remnants, and a counter-event active outside its range. Blind to gluon mothers and to
/// final-state partons.
#[test]
fn quark_annihilation_has_its_coefficient_function() {
    let real =
        |_: f64, t: f64, u: f64| 2.0 * C_F * ((1.0 - t).powi(2) + (1.0 - u).powi(2)) / (t * u);
    let pair = PartonPair::incoming(Parton::Quark, 1.0);
    let form_factor = QuarkFormFactor::TimeLike { legs: [0, 1] };
    let rate = |parameters: &Subtraction, scales: [f64; 3], luminosity| {
        let [mu_r2, mu_f2, q2] = scales;
        let born = pair.born();
        let n_body = integrated(&born, parameters, q2, N_F, 0).at(mu_r2, mu_f2, q2)
            + one_loop(&form_factor, born.momenta, 1.0, q2);
        let splitting = InitialSplitting::QuarkToQuark;
        2.0 * emission(splitting, &real, true, luminosity, parameters, scales)
            + n_body / ALPHA_S_OVER_2PI
    };
    let want = |[_, mu_f2, _]: [f64; 3], (power, xi_max): (i32, f64)| {
        let log = mu_f2.ln();
        Coefficient {
            delta: C_F * (2.0 * PI * PI / 3.0 - 8.0 - 3.0 * log),
            plus: [&|z| -2.0 * C_F * log * (1.0 + z * z) / z, &|z| {
                4.0 * C_F * (1.0 + z * z) / z
            }],
            regular: &|z, xi| -2.0 * C_F * (1.0 + z * z) * ln_over(z, xi) / z,
        }
        .convolve(|z| z.powi(power), xi_max)
    };
    assert_rate("q q̄", rate, want);
}

/// `g q̄ → ℓℓ + X`: `T_R {(z²+(1−z)²)[ln((1−z)²/z) − ln(μF²/M²)] + ½ + 3z − 7z²/2}`
/// (hep-ph/0306192, `qgNLO`). As the quark channel, for `g → q q̄`, which has no soft
/// counter-event.
#[test]
fn compton_scattering_has_its_coefficient_function() {
    let real =
        |s: f64, t: f64, _: f64| -2.0 * T_R * ((1.0 - s).powi(2) + (1.0 - t).powi(2)) / (s * t);
    let splitting = InitialSplitting::GluonToQuark;
    let rate = |parameters: &Subtraction, scales, luminosity| {
        emission(splitting, &real, false, luminosity, parameters, scales)
    };
    let want = |[_, mu_f2, _]: [f64; 3], (power, xi_max): (i32, f64)| {
        Coefficient {
            delta: 0.0,
            plus: [&|_| 0.0; 2],
            regular: &|z, xi| {
                let p = z * z + xi * xi;
                let log = (xi * xi / z).ln() - mu_f2.ln();
                T_R * (p * log + 0.5 + 3.0 * z - 3.5 * z * z) / z
            },
        }
        .convolve(|z| z.powi(power), xi_max)
    };
    assert_rate("g q̄", rate, want);
}

/// `g g → H + X` with a heavy top (hep-ph/9504378, the limit of its section on the gluon
/// fusion), in units of `α_s/2π`:
///
/// ```text
/// (2π² + 11) δ(1−z) + 8C_A (1−z+z²)²/z² [ln(1−z)/(1−z)]_+ − 11(1−z)³/z²
///   − (2/z) P_gg(z) ln(zμF²/M²) + 2γ_g ln(μR²/M²) δ(1−z)
/// ```
///
/// What the quark channel fixes, for `g → g g` with the azimuth averaged over, and with
/// it the renormalisation logarithm of a Born of order `α_s²`.
#[test]
fn gluon_fusion_has_its_coefficient_function() {
    let real = |s: f64, t: f64, u: f64| {
        let sum = 1.0 + s.powi(4) + t.powi(4) + u.powi(4);
        2.0 * C_A * sum / (s * t * u)
    };
    let pair = PartonPair::incoming(Parton::Gluon, 1.0);
    let rate = |parameters: &Subtraction, scales: [f64; 3], luminosity| {
        let [mu_r2, mu_f2, q2] = scales;
        let log = q2.ln();
        let virtual_part = C_A * (PI * PI - log * log) + 11.0;
        let n_body = integrated(&pair.born(), parameters, q2, N_F, 2).at(mu_r2, mu_f2, q2);
        let splitting = InitialSplitting::GluonToGluon;
        2.0 * emission(splitting, &real, true, luminosity, parameters, scales)
            + n_body / ALPHA_S_OVER_2PI
            + virtual_part
    };
    let want = |[mu_r2, mu_f2, _]: [f64; 3], (power, xi_max): (i32, f64)| {
        let gamma = Parton::Gluon.gamma(N_F);
        // (1−z) times the unregularised P_gg.
        let p = |z: f64| 2.0 * C_A * (1.0 - z + z * z).powi(2) / z;
        Coefficient {
            delta: 2.0 * PI * PI + 11.0 + 2.0 * gamma * (mu_r2.ln() - mu_f2.ln()),
            plus: [&|z| -2.0 * mu_f2.ln() * p(z) / z, &|z| 4.0 * p(z) / z],
            regular: &|z, xi| -2.0 * p(z) * ln_over(z, xi) / z - 11.0 * xi.powi(3) / (z * z),
        }
        .convolve(|z| z.powi(power), xi_max)
    };
    assert_rate("g g", rate, want);
}

/// `q g → H + X`, as [`gluon_fusion_has_its_coefficient_function`], for `q → g q`:
/// `P_gq(z) ln((1−z)² M²/(z μF²)) + (−2 + 4z − 2z²/3)/z`.
#[test]
fn quark_gluon_fusion_has_its_coefficient_function() {
    let real = |s: f64, t: f64, u: f64| -2.0 * C_F * (s * s + u * u) / t;
    let splitting = InitialSplitting::QuarkToGluon;
    let rate = |parameters: &Subtraction, scales, luminosity| {
        emission(splitting, &real, false, luminosity, parameters, scales)
    };
    let want = |[_, mu_f2, _]: [f64; 3], (power, xi_max): (i32, f64)| {
        Coefficient {
            delta: 0.0,
            plus: [&|_| 0.0; 2],
            regular: &|z, xi| {
                let p = C_F * (1.0 + xi * xi) / z;
                let log = (xi * xi / z).ln() - mu_f2.ln();
                p * log / z + (-2.0 + 4.0 * z - 2.0 / 3.0 * z * z) / (z * z)
            },
        }
        .convolve(|z| z.powi(power), xi_max)
    };
    assert_rate("q g", rate, want);
}

/// `P̂(z)/(1−z)` is the regularised splitting function of the dipole implementation at
/// `z < 1`, and `P̂(1)/2` its soft charge.
///
/// Two transcriptions, from different papers; blind to nothing at `z < 1`.
#[test]
fn kernels_are_the_splitting_functions() {
    for splitting in [
        InitialSplitting::QuarkToQuark,
        InitialSplitting::GluonToQuark,
        InitialSplitting::QuarkToGluon,
        InitialSplitting::GluonToGluon,
    ] {
        let kernel = Splitting::Initial(splitting);
        let other = splitting_function(splitting, N_F);
        for z in [0.02, 0.4, 0.97] {
            let p = kernel.reduced_kernel(z) / (1.0 - z);
            close(p, other.above(z), 1e-12, &format!("{splitting:?}"));
        }
        let same = incoming(splitting) == emitter(splitting);
        let charge = if same {
            emitter(splitting).casimir()
        } else {
            0.0
        };
        close(kernel.reduced_kernel(1.0), 2.0 * charge, 1e-14, "soft");
    }
}

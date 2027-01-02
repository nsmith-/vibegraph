//! The dilogarithm, continued along with the logarithm of its argument.

use std::f64::consts::PI;

use num_complex::Complex64;
use polylog::Li2;

/// `Li₂(1 − r)` for real `r ≠ 0`, continued to the sheet on which `ln r` is
/// `log` (EZ, arXiv:0712.1851, eqs. (dilogcont) of sec. 2.2).
///
/// `log` has real part `ln|r|` and an imaginary part that is an exact multiple
/// of `π`, as a sum of `ln(−s − i0)` has. A ratio of invariants of one sign is
/// on the principal sheet and gives a real value; a ratio of opposite signs
/// gives the side of the cut `1 − r > 1` on which the invariants' `+i0` put it;
/// and `r > 0` with `log = ln r ± 2πi` is on the second sheet, where the
/// function has a logarithmic singularity at `r = 1`.
pub(super) fn li2_one_minus(r: f64, log: Complex64) -> Complex64 {
    if r > 0.0 && log.im == 0.0 {
        return (1.0 - r).li2().into();
    }
    if r.abs() > 1.0 {
        return -li2_one_minus(1.0 / r, -log) - log * log * 0.5;
    }
    PI * PI / 6.0 - r.li2() - log * (-r).ln_1p()
}

/// `Li₂(1 − z)` for complex `z ≠ 0`, continued to the sheet on which `ln z` is
/// `log`.
///
/// `log` is a sum of two logarithms whose imaginary parts are at most `π`, so it
/// is the principal logarithm of `z` or differs from it by `2πi`. Continued from
/// small `|z|`, where `Li₂(1 − z) = π²/6 − Li₂(z) − ln z ln(1 − z)` has no cut but
/// that of `ln z`, and by inversion elsewhere. Off the principal sheet `z = 1`
/// is a logarithmic singularity.
pub(super) fn li2_one_minus_complex(z: Complex64, log: Complex64) -> Complex64 {
    if z.norm_sqr() > 1.0 {
        return -li2_one_minus_complex(z.inv(), -log) - log * log * 0.5;
    }
    let real = z.im == 0.0;
    if is_principal(z, log) && z.re > 0.5 {
        return if real {
            (1.0 - z.re).li2().into()
        } else {
            (1.0 - z).li2()
        };
    }
    let li2 = if real { z.re.li2().into() } else { z.li2() };
    PI * PI / 6.0 - li2 - log * (1.0 - z).ln()
}

/// `ln(z)/(1 − z) = d Li₂(1 − z)/dz` on the sheet of `log`; regular at `z = 1` on the principal one.
pub(super) fn log_over_one_minus_complex(z: Complex64, log: Complex64) -> Complex64 {
    let x = z - 1.0;
    if x.norm() < 0.1 && is_principal(z, log) {
        return -log_1p_over(x);
    }
    -log / x
}

/// `ln(1 + x)/x` for complex `x`, the principal logarithm.
pub(super) fn log_1p_over(x: Complex64) -> Complex64 {
    if x.norm() < 0.1 {
        // Σ (−x)ⁿ/(n + 1), truncated below 10⁻¹⁷.
        return (1..=17)
            .rev()
            .fold(Complex64::ZERO, |sum, n| 1.0 / n as f64 - sum * x);
    }
    (1.0 + x).ln() / x
}

/// Whether `log` is the principal logarithm of a `z` with positive real part.
fn is_principal(z: Complex64, log: Complex64) -> bool {
    z.re > 0.0 && log.im.abs() < 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(a: Complex64, b: Complex64) {
        assert!((a - b).norm() < 4e-15, "{a} against {b}");
    }

    /// Known values of the `polylog` crate's dilogarithm: a changed branch or
    /// a changed definition (`Li₂` against Spence's function) of the
    /// dependency. The table values are exact constants; nothing here sees an
    /// error away from the listed points.
    #[test]
    fn the_dependency_has_the_known_values() {
        let zeta2 = PI * PI / 6.0;
        let ln2 = std::f64::consts::LN_2;
        for (x, expected) in [
            (1.0, zeta2),
            (-1.0, -zeta2 / 2.0),
            (0.5, zeta2 / 2.0 - ln2 * ln2 / 2.0),
        ] {
            let real: f64 = x;
            assert!((real.li2() - expected).abs() < 4e-15);
            assert_close(Complex64::new(x, 0.0).li2(), expected.into());
        }
        // Re Li₂(e^{iθ}) = π²/6 − θ(2π − θ)/4; the imaginary part at θ = π/2
        // is Catalan's constant and at θ = π/3 the maximum of Clausen's
        // function.
        for (theta, clausen) in [
            (PI / 2.0, 0.915_965_594_177_219),
            (PI / 3.0, 1.014_941_606_409_653_7),
        ] {
            let expected = Complex64::new(zeta2 - theta * (2.0 * PI - theta) / 4.0, clausen);
            assert_close(Complex64::from_polar(1.0, theta).li2(), expected);
        }
        // Across the cut: Li₂(2 ± i0) = π²/4 ± iπ ln 2, with the jump
        // 2πi ln x at every x > 1.
        for x in [1.5_f64, 2.0, 30.0] {
            let above = Complex64::new(x, 1e-15).li2();
            let below = Complex64::new(x, -1e-15).li2();
            let jump = Complex64::new(0.0, 2.0 * PI * x.ln());
            assert!((above - below - jump).norm() < 1e-13);
        }
        assert!(
            (Complex64::new(2.0, 1e-15).li2() - Complex64::new(PI * PI / 4.0, PI * ln2)).norm()
                < 1e-13
        );
    }

    /// The continuation is the endpoint of a path. `r = |r| e^{iφ}` is taken
    /// from `φ = 0` to `φ = ±π` and `±2π` in small steps, adding up the
    /// integral of `d Li₂(1 − r)/d ln r = r ln r/(1 − r)`, which knows nothing
    /// of the sheets; a wrong sign of the `ln(1 − r)` term or a missing
    /// inversion term would show. The path cannot see an error in the sheet
    /// the caller asks for.
    #[test]
    fn the_continuation_is_the_integral_along_the_path() {
        for size in [0.2_f64, 0.9, 1.3, 7.0] {
            for turns in [-2.0_f64, -1.0, 1.0, 2.0] {
                let start = Complex64::new(size.ln(), 0.0);
                let end = start + Complex64::new(0.0, PI * turns);
                let steps = 400;
                let step = (end - start) / steps as f64;
                let integral: Complex64 = (0..steps)
                    .map(|k| {
                        let a = start + step * k as f64;
                        super::super::segment_mean(a, a + step, |log| {
                            let r = log.exp();
                            r * log / (1.0 - r)
                        }) * step
                    })
                    .sum();
                let sign = if turns.abs() == 1.0 { -1.0 } else { 1.0 };
                let continued = li2_one_minus(sign * size, end);
                let expected = li2_one_minus(size, start) + integral;
                assert!(
                    (continued - expected).norm() < 1e-12,
                    "|r| = {size}, {turns} half turns: {continued} against {expected}"
                );
            }
        }
    }

    /// The same for an endpoint anywhere in the complex plane, where the
    /// logarithm is the principal one or not by the length of the path, with
    /// the derivative taken from the code as well. Blind to the sheet the
    /// caller asks for.
    #[test]
    fn the_complex_continuation_is_the_integral_along_the_path() {
        for size in [0.2_f64, 0.9, 1.3, 7.0] {
            for turns in [-1.9_f64, -1.3, -0.7, -0.05, 0.05, 0.7, 1.3, 1.9] {
                let start = Complex64::new(size.ln(), 0.0);
                let end = start + Complex64::new(0.0, PI * turns);
                let steps = 400;
                let step = (end - start) / steps as f64;
                let integral: Complex64 = (0..steps)
                    .map(|k| {
                        let a = start + step * k as f64;
                        super::super::segment_mean(a, a + step, |log| {
                            log.exp() * log_over_one_minus_complex(log.exp(), log)
                        }) * step
                    })
                    .sum();
                let continued = li2_one_minus_complex(end.exp(), end);
                let expected = li2_one_minus(size, start) + integral;
                assert!(
                    (continued - expected).norm() < 1e-12,
                    "|z| = {size}, {turns} half turns: {continued} against {expected}"
                );
            }
        }
        for x in [0.0999, 0.1001] {
            let x = Complex64::new(0.6 * x, 0.8 * x);
            assert_close(log_1p_over(x) * x, (1.0 + x).ln());
        }
    }
}

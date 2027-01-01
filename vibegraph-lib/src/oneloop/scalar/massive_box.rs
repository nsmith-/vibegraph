//! The four-point integral with four massive propagators.

use std::f64::consts::PI;

use num_complex::Complex64;

use super::dilog::{li2_one_minus_complex, log_over_one_minus_complex};
use super::four_point::PAIRS;
use super::{bounded, segment_mean, unsupported, Bounded};
use crate::oneloop::ScalarIntegralError;

/// The error the bounds allow per unit of the sum of the sizes of the terms:
/// about twice the largest measured against quadruple precision.
const ROUNDING: f64 = 8.0 * f64::EPSILON;

/// An ordering whose bound is below this is accepted without trying the rest.
const GOOD_ENOUGH: f64 = 4e-14;

/// `D_0` for non-zero squared `masses`.
///
/// The integral is the same for every ordering of its propagators; the closed
/// form needs one whose propagators 0 and 2 are separated by no more than
/// `(m_0 − m_2)²`, and its rounding error differs between them by orders of
/// magnitude. The orderings are tried until one has a small bound.
pub(super) fn four_point(
    invariants: [f64; 6],
    masses: [f64; 4],
) -> Result<Bounded, ScalarIntegralError> {
    let equal = masses.iter().all(|&m| m == masses[0]);
    if equal && invariants.iter().all(|&p| p == 0.0) {
        let value = 1.0 / (6.0 * masses[0] * masses[0]);
        return bounded("D0", value.into(), ROUNDING);
    }
    let admissible = |&(j, k): &(usize, usize)| {
        let p = invariants[position(j, k)];
        p <= 0.0 || p <= (masses[j].sqrt() - masses[k].sqrt()).powi(2)
    };
    let pairs: Vec<(usize, usize)> = PAIRS.into_iter().filter(admissible).collect();
    let refuse = |reason: &str| {
        unsupported(
            "D0",
            format!("{reason} (invariants {invariants:?}, squared masses {masses:?})"),
        )
    };
    if pairs.is_empty() {
        return Err(refuse(
            "every pair of propagators is separated by more than (m_j − m_k)²",
        ));
    }
    let mut best: Option<(Complex64, f64)> = None;
    'orderings: for root in [0, 1] {
        for &(a, b) in &pairs {
            let mut others = (0..4).filter(|&n| n != a && n != b);
            let (c, d) = (others.next().unwrap_or(0), others.next().unwrap_or(0));
            for node in [[a, c, b, d], [b, c, a, d]] {
                let ordered = Ordered::new(&invariants, &masses, node, root);
                let Some((value, size)) = ordered.evaluate() else {
                    continue;
                };
                let bound = ROUNDING * size / value.norm();
                if bound.is_finite() && best.is_none_or(|(_, least)| bound < least) {
                    best = Some((value, bound));
                }
                if bound < GOOD_ENOUGH {
                    break 'orderings;
                }
            }
        }
    }
    let (value, bound) = best.ok_or_else(|| refuse("degenerate kinematics"))?;
    bounded("D0", value, bound)
}

/// The position of the invariant `(p_j − p_k)²`.
fn position(j: usize, k: usize) -> usize {
    PAIRS
        .iter()
        .position(|&pair| pair == (j.min(k), j.max(k)))
        .expect("two different propagators")
}

/// A number with the logarithm that its infinitesimal imaginary part selects.
#[derive(Clone, Copy)]
struct Continued {
    value: Complex64,
    log: Complex64,
}

impl Continued {
    /// A real number whose infinitesimal imaginary part has the sign of `side`.
    fn real(value: f64, side: f64) -> Continued {
        let phase = if value < 0.0 { PI.copysign(side) } else { 0.0 };
        Continued {
            value: value.into(),
            log: Complex64::new(value.abs().ln(), phase),
        }
    }

    fn complex(value: Complex64) -> Continued {
        Continued {
            value,
            log: value.ln(),
        }
    }

    fn is_real(&self) -> bool {
        self.value.im == 0.0
    }
}

/// `r₁`, `r₂` of `m_i² + Y_ij x + m_j² x² = m_i² (1 + r₁ x)(1 + r₂ x)`, where
/// `Y_ij = m_i² + m_j² − p`, the one of larger modulus first if they are real.
/// `p` carries `+i0`.
struct Roots {
    values: [Continued; 2],
    /// Relative error, in units of rounding.
    error: f64,
}

impl Roots {
    fn new(p: f64, mi: f64, mj: f64) -> Roots {
        let sum = (mi + mj - p) / mi;
        let product = mj / mi;
        let (above, below, error) = if mi == mj {
            (4.0 * mi - p, -p, 0.0)
        } else {
            let threshold = (mi.sqrt() + mj.sqrt()).powi(2);
            let lower = (mi - mj) * (mi - mj) / threshold;
            let (above, below) = (threshold - p, lower - p);
            let loss = (threshold + p.abs()) / above.abs() + (lower + p.abs()) / below.abs();
            (above, below, loss)
        };
        let split = (above * below).abs().sqrt() / mi;
        let values = if above * below < 0.0 {
            let root = Continued::complex(Complex64::new(sum, split) * 0.5);
            [
                root,
                Continued {
                    value: root.value.conj(),
                    log: root.log.conj(),
                },
            ]
        } else {
            let large = 0.5 * (sum + split.copysign(sum));
            // The side is the sign of m_i² r − m_j²/r, which on the threshold is
            // zero for both while the sides are still opposite.
            [
                Continued::real(large, large),
                Continued::real(product / large, -large),
            ]
        };
        // The smaller root inherits the relative error of the larger one.
        Roots {
            values,
            error: 1.0 + 0.5 * error * split / values[0].value.norm(),
        }
    }
}

/// `R(x) = a x² + b x + c + iε d` (eqs. (Rdef), (eq:abcd)), with the errors of
/// its coefficients in units of rounding.
struct Quadratic {
    a: Complex64,
    b: Complex64,
    c: Complex64,
    d: f64,
    errors: [f64; 3],
}

/// The integral for one ordering of the propagators and one choice of `r₁₃`.
///
/// This is the closed form of Denner, Nierste and Scharf (Nucl. Phys. B367
/// (1991) 637) as Denner and Dittmaier give it, arXiv:1005.2076, eq. (D0p0res):
/// with `x₁`, `x₂` the roots of the quadratic `R`,
///
/// ```text
/// a (x₁ − x₂) D_0 = Σ_k (−1)^{k+1} { Σ_l [ Li(−x_k, r₂₃ₗ/r₂₀) − Li(−x_k, r₀₃ₗ)
///                                        − Li(−x_k r₁₃, r₂₁ₗ/r₂₀) + Li(−x_k r₁₃, r₀₁ₗ) ]
///                                  − η(−x_k, r₁₃) ln[(P₂₃/P₀₃)(x_k) m_0²/m_2²] },
/// ```
///
/// `Li(x, y) = Li₂(1 − x y)` continued along `ln x + ln y`. It holds for
/// `r₂₀ > 0` and any real value of the other invariants. The `−i0` of the
/// masses gives the sides of the `r`, and the `iε d` of `R` the sides of real
/// `x_k`, which count as the larger of the two infinitesimals.
struct Ordered {
    invariants: [f64; 6],
    masses: [f64; 4],
    r20: f64,
    r13: Continued,
    /// Relative errors of `r₂₀` and `r₁₃` together, in units of rounding.
    error: f64,
    /// The eight dilogarithms: on `−x_k r₁₃` rather than `−x_k`, the second
    /// factor, its error and the sign.
    terms: [Term; 8],
}

#[derive(Clone, Copy)]
struct Term {
    turned: bool,
    factor: Continued,
    error: f64,
    sign: f64,
}

/// One root `x_k` with `−x_k`, `−x_k r₁₃` and `η(−x_k, r₁₃)/i`.
struct Root {
    minus: Continued,
    turned: Continued,
    eta: f64,
}

impl Ordered {
    fn new(invariants: &[f64; 6], masses: &[f64; 4], node: [usize; 4], choice: usize) -> Ordered {
        let invariants = PAIRS.map(|(i, j)| invariants[position(node[i], node[j])]);
        let masses = node.map(|n| masses[n]);
        let [m0, m1, m2, m3] = masses;
        let [p01, p12, p23, p03, p02, p13] = invariants;
        let of_r20 = Roots::new(p02, m2, m0);
        let of_r13 = Roots::new(p13, m1, m3);
        let r20 = of_r20.values[0].value.re;
        let over_r20 = |r: Continued| Continued {
            value: r.value / r20,
            log: r.log - r20.ln(),
        };
        let (r23, r03) = (Roots::new(p23, m2, m3), Roots::new(p03, m0, m3));
        let (r21, r01) = (Roots::new(p12, m2, m1), Roots::new(p01, m0, m1));
        let term = |turned, roots: &Roots, l: usize, divide: bool, sign| Term {
            turned,
            factor: if divide {
                over_r20(roots.values[l])
            } else {
                roots.values[l]
            },
            error: roots.error,
            sign,
        };
        Ordered {
            invariants,
            masses,
            r20,
            r13: of_r13.values[choice],
            error: of_r20.error.max(of_r13.error),
            terms: [
                term(false, &r23, 0, true, 1.0),
                term(false, &r23, 1, true, 1.0),
                term(false, &r03, 0, false, -1.0),
                term(false, &r03, 1, false, -1.0),
                term(true, &r21, 0, true, -1.0),
                term(true, &r21, 1, true, -1.0),
                term(true, &r01, 0, false, 1.0),
                term(true, &r01, 1, false, 1.0),
            ],
        }
    }

    /// The value and the sum of the sizes of what it was summed from, or `None`
    /// where a root `x_k` is at zero or infinity.
    fn evaluate(&self) -> Option<(Complex64, f64)> {
        let r = self.quadratic();
        let determinant = (r.b * r.b - 4.0 * r.a * r.c).re;
        let root = Complex64::from(determinant).sqrt();
        let (plus, minus) = (r.b + root, r.b - root);
        let (x1, x2) = if plus.norm_sqr() >= minus.norm_sqr() {
            (-2.0 * r.c / plus, -plus / (2.0 * r.a))
        } else {
            (-minus / (2.0 * r.a), -2.0 * r.c / minus)
        };
        if ![x1, x2].iter().all(|x| x.is_finite() && x.norm_sqr() > 0.0) {
            return None;
        }
        let roots = [self.root(x1, -r.d), self.root(x2, r.d)];
        if let Some(result) = self.close_roots(&r, &roots) {
            return Some(result);
        }

        let (mut total, mut size) = (Complex64::ZERO, 0.0);
        for (k, root_k) in roots.iter().enumerate() {
            let mut sum = Complex64::ZERO;
            let mut slope = Complex64::ZERO;
            for term in &self.terms {
                let (z, log) = root_k.argument(term);
                let value = li2_one_minus_complex(z, log);
                let change = z * log_over_one_minus_complex(z, log);
                sum += value * term.sign;
                size += value.norm() + change.norm() * term.error;
                slope += change * term.sign;
            }
            if root_k.eta != 0.0 {
                let (log, error) = self.log_of_ratio(root_k, if k == 0 { -r.d } else { r.d });
                let value = Complex64::new(0.0, root_k.eta) * log;
                sum -= value;
                size += value.norm() + root_k.eta.abs() * error;
            }
            // The displacement of the root by the errors of R's coefficients.
            let x = root_k.minus.value.norm();
            let [of_a, of_b, of_c] = r.errors;
            size += slope.norm() * (of_a * x + of_b + of_c / x) / root.norm();
            total += if k == 0 { sum } else { -sum };
        }
        Some((total / root, size / root.norm()))
    }

    fn quadratic(&self) -> Quadratic {
        let [m0, m1, m2, m3] = self.masses;
        let [p01, p12, p23, p03, p02, p13] = self.invariants;
        let (r20, r13) = (self.r20, self.r13.value);
        let (y01, y12) = (m0 + m1 - p01, m1 + m2 - p12);
        let (y23, y03) = (m2 + m3 - p23, m0 + m3 - p03);
        let (rho, sigma) = (1.0 / r20, r13.inv());
        let d = (y12 - y01 * rho - y23 * sigma + y03 * rho * sigma).re;
        let size = |x: Complex64| x.norm();
        if m0 == m1 && m0 == m2 && m0 == m3 {
            // The masses drop out of the differences of the Y, which are small
            // beside them in the forward and heavy-mass limits.
            let m = m0;
            let u20 = one_minus_root(p02, m, r20.into()).re;
            let u13 = one_minus_root(p13, m, r13);
            let (v20, v13) = (-u20 * rho, -u13 * sigma);
            let of_a = 2.0 * m * v20 - p23 + rho * p03;
            let of_c = 2.0 * m * v13 - p01 + sigma * p03;
            let (k20, k13) = (-u20 * (1.0 + rho), -u13 * (1.0 + sigma));
            return Quadratic {
                a: m * (-u13 * of_a + (p12 - p23 + rho * (p03 - p01))),
                b: m * m * k20 * k13 - 2.0 * m * (p01 + p23 - p03 - p12) + p01 * p23 - p03 * p12,
                c: m * (-u20 * of_c + (p12 - p01 + sigma * (p03 - p23))),
                d,
                errors: [
                    m * (size(u13 * of_a) * self.error
                        + p12.abs()
                        + p23.abs()
                        + rho * (p03.abs() + p01.abs())),
                    m * m * size(k20 * k13) * self.error
                        + 2.0 * m * (p01.abs() + p23.abs() + p03.abs() + p12.abs())
                        + (p01 * p23).abs()
                        + (p03 * p12).abs(),
                    m * (size(u20 * of_c) * self.error
                        + p12.abs()
                        + p01.abs()
                        + size(sigma) * (p03.abs() + p23.abs())),
                ],
            };
        }
        let (high, low) = (m1 * size(r13), m3 * size(sigma));
        Quadratic {
            a: m1 * r13 * (y23 - y03 * rho) - m3 * (y12 - y01 * rho),
            b: (m2 * r20 - m0 * rho) * (m1 * r13 - m3 * sigma) + y01 * y23 - y03 * y12,
            c: m2 * r20 * (y01 - y03 * sigma) - m0 * (y12 - y23 * sigma),
            d,
            errors: [
                (high * (y23.abs() + (y03 * rho).abs()) + m3 * (y12.abs() + (y01 * rho).abs()))
                    * self.error,
                ((m2 * r20 + m0 * rho) * (high + low)) * self.error
                    + (y01 * y23).abs()
                    + (y03 * y12).abs(),
                (m2 * r20 * (y01.abs() + y03.abs() * size(sigma))
                    + m0 * (y12.abs() + y23.abs() * size(sigma)))
                    * self.error,
            ],
        }
    }

    /// `−x`, `−x r₁₃` and `η(−x, r₁₃)` for a root `x`, which has an infinitesimal
    /// imaginary part of the sign of `side` if it is real.
    fn root(&self, x: Complex64, side: f64) -> Root {
        let minus = if x.im == 0.0 {
            Continued::real(-x.re, -side)
        } else {
            Continued::complex(-x)
        };
        let product = minus.value * self.r13.value;
        let sum = minus.log + self.r13.log;
        let (turned, eta) = if product.im == 0.0 && self.r13.is_real() {
            let turned = Continued::real(product.re, -side * self.r13.value.re.signum());
            (turned, turned.log.im - sum.im)
        } else {
            let eta = if sum.im > PI {
                -2.0 * PI
            } else if sum.im < -PI {
                2.0 * PI
            } else {
                0.0
            };
            let log = sum + Complex64::new(0.0, eta);
            (
                Continued {
                    value: product,
                    log,
                },
                eta,
            )
        };
        Root {
            minus,
            turned,
            // A difference of multiples of π.
            eta: if eta.abs() > 1.0 { eta } else { 0.0 },
        }
    }

    /// `ln[(P₂₃/P₀₃)(x) m_0²/m_2²]` at a root `x` of `R` with `η ≠ 0`, and its
    /// error in units of rounding.
    ///
    /// The ratio is `Π(1 + r₂₃ₗ x/r₂₀)/Π(1 + r₀₃ₗ x)`, and at a root also the
    /// same with `r₂₁` and `r₀₁` at `x r₁₃`, and the better conditioned one is
    /// taken. It never crosses the cut of the logarithm; where it is negative
    /// the numerator and the denominator are real with the `−i0` of the masses,
    /// and the text after eq. (ratiowithuandv) says which of them is negative.
    fn log_of_ratio(&self, root: &Root, side: f64) -> (Complex64, f64) {
        let product = |turned: bool| {
            let (mut value, mut error) = (Complex64::ONE, 0.0);
            for term in self.terms.iter().filter(|term| term.turned == turned) {
                let (z, _) = root.argument(term);
                let factor = 1.0 - z;
                error += (1.0 + z.norm() * term.error) / factor.norm();
                // Numerators are divided by r₂₀.
                let numerator = (term.sign > 0.0) != turned;
                value = if numerator {
                    value * factor
                } else {
                    value / factor
                };
            }
            (value, error)
        };
        let (direct, turned) = (product(false), product(true));
        let (ratio, error) = if direct.1 <= turned.1 { direct } else { turned };
        let negative = ratio.re < 0.0 && ratio.im.abs() <= 1e-9 * ratio.norm();
        let phase = if negative {
            self.phase_of_negative_ratio(root, side, ratio.im)
        } else {
            ratio.arg()
        };
        (Complex64::new(ratio.norm().ln(), phase), error)
    }

    fn phase_of_negative_ratio(&self, root: &Root, side: f64, im: f64) -> f64 {
        let [m0, m1, m2, m3] = self.masses;
        let [p01, p12, p23, p03, _, p13] = self.invariants;
        let (y01, y12) = (m0 + m1 - p01, m1 + m2 - p12);
        let (y23, y03) = (m2 + m3 - p23, m0 + m3 - p03);
        let x = -root.minus.value;
        if self.r13.is_real() {
            if !root.minus.is_real() {
                return PI.copysign(im);
            }
            // The ratio is (n + g x)/(r₂₀² (e + g x)), monotonic in x, where
            // g = m₁² r₁₃ − m₃²/r₁₃ has the sign of the side of r₁₃ < 0, which
            // survives on the threshold, where g = 0.
            let r13 = self.r13.value.re;
            let g = self.r13.log.im;
            let n = self.r20 * (y12 - y23 / r13);
            let e = y01 - y03 / r13;
            return PI.copysign(side * g * (e - n));
        }
        // x = u + v/r₁₃ with real u, v > 0.
        let inverse = self.r13.value.inv();
        let v = x.im / inverse.im;
        let u = x.re - v * inverse.re;
        let y13 = m1 + m3 - p13;
        let denominator = m0 + m1 * v * v + m3 * u * u + y01 * v + y03 * u + y13 * u * v;
        // Numerator and denominator are of opposite signs, each with −i0.
        if denominator < 0.0 {
            PI
        } else {
            -PI
        }
    }

    /// The value where `x₁` and `x₂` are close together, as they are in the
    /// forward and heavy-mass limits, or `None` where they are not or where a
    /// singularity of the sum `G(x)` of dilogarithms is near or between them.
    ///
    /// `D_0 = [G(x₁) − G(x₂)]/(a (x₁ − x₂))` is the mean of `G′/a` over the segment
    /// between them, and has neither the cancellation nor the `√det Y`.
    fn close_roots(&self, r: &Quadratic, roots: &[Root; 2]) -> Option<(Complex64, f64)> {
        let [one, two] = roots;
        let (x1, x2) = (-one.minus.value, -two.minus.value);
        let (middle, half) = ((x1 + x2) * 0.5, (x1 - x2).norm() * 0.5);
        let same_sheet = |a: Complex64, b: Complex64| (a.im - b.im).abs() < 1.0;
        if half >= 0.1 * middle.norm()
            || one.eta != 0.0
            || two.eta != 0.0
            || !same_sheet(one.minus.log, two.minus.log)
            || !same_sheet(one.turned.log, two.turned.log)
        {
            return None;
        }
        // d G/d ln x, term by term.
        let slopes = |x: Complex64| {
            let step = (x / x1).ln();
            self.terms.map(|term| {
                let (z, log) = one.argument(&term);
                let z = z * (x / x1);
                (
                    z,
                    log + step,
                    z * log_over_one_minus_complex(z, log + step) * term.sign,
                )
            })
        };
        let at_middle = slopes(middle);
        let singular = at_middle.iter().any(|&(z, log, _)| {
            // z = 1 is a singularity off the principal sheet only.
            let principal = log.im.abs() < 2.0;
            !principal && (1.0 - z).norm() < 10.0 * half / middle.norm() * z.norm()
        });
        if singular {
            return None;
        }
        let mean = segment_mean(x2, x1, |x| {
            slopes(x).iter().map(|s| s.2).sum::<Complex64>() / x
        });
        let size: f64 = at_middle
            .iter()
            .zip(&self.terms)
            .map(|(s, term)| s.2.norm() * (1.0 + term.error))
            .sum();
        let a = r.a.norm();
        let x = middle.norm();
        Some((mean / r.a, size / (a * x) * (1.0 + r.errors[0] / a)))
    }
}

impl Root {
    /// The `z` of a term's `Li₂(1 − z)`, and the logarithm that says on which sheet.
    fn argument(&self, term: &Term) -> (Complex64, Complex64) {
        let first = if term.turned { self.turned } else { self.minus };
        (first.value * term.factor.value, first.log + term.factor.log)
    }
}

/// `1 − r` for a root `r` of `r + 1/r = 2 − p/m²`, accurate for small `p/m²`.
fn one_minus_root(p: f64, m: f64, r: Complex64) -> Complex64 {
    let direct = 1.0 - r;
    if p == 0.0 {
        return Complex64::ZERO;
    }
    if direct.norm() > 0.3 {
        return direct;
    }
    let root = Complex64::from(1.0 - 4.0 * m / p).sqrt();
    let candidates = [2.0 / (1.0 + root), 2.0 / (1.0 - root)];
    if (candidates[0] - direct).norm() < (candidates[1] - direct).norm() {
        candidates[0]
    } else {
        candidates[1]
    }
}

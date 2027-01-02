//! The three-point integral with three massive propagators.

use std::f64::consts::PI;

use num_complex::Complex64;
use polylog::Li2;

use super::dilog::log_1p_over;
use super::{bounded, unsupported, Bounded};
use crate::oneloop::ScalarIntegralError;

/// The error the bounds allow per unit of the sum of the sizes of the terms:
/// twice the largest measured against quadruple precision.
const ROUNDING: f64 = 16.0 * f64::EPSILON;

/// `C_0` for non-zero squared `masses` and `invariants` `p10, p21, p20`.
pub(super) fn triangle(
    invariants: [f64; 3],
    masses: [f64; 3],
) -> Result<Bounded, ScalarIntegralError> {
    let [p10, p21, p20] = invariants;
    let equal = masses[0] == masses[1] && masses[1] == masses[2];
    if equal {
        let others = match [p10 == 0.0, p21 == 0.0, p20 == 0.0] {
            [true, _, _] => Some((p21, p20)),
            [_, true, _] => Some((p10, p20)),
            [_, _, true] => Some((p10, p21)),
            _ => None,
        };
        if let Some((a, b)) = others {
            return bounded("C0", two_legs(a, b, masses[0]), 2.0 * ROUNDING);
        }
    }
    // Position i: the invariant of the two propagators other than i.
    let edges = Edges::new([p21, p20, p10], masses)?;
    let (value, size) = [1.0, -1.0]
        .into_iter()
        .filter_map(|sign| edges.sum(sign))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or_else(|| {
            unsupported(
                "C0",
                format!(
                    "degenerate kinematics (invariants {invariants:?}, squared masses {masses:?})"
                ),
            )
        })?;
    bounded("C0", value, ROUNDING * size / value.norm())
}

/// `C_0` for three propagators of one mass and a light-like leg,
///
/// ```text
/// C_0 = [f(a) − f(b)]/(a − b),   f = L²/2,   L(s) = ln((β − 1)/(β + 1)),   β² = 1 − 4m²/(s + i0).
/// ```
///
/// Its divided difference is `½ (L(a) + L(b))` times that of `L`, which the
/// addition theorem gives without the cancellation at `a → b`. Every step is
/// accurate to rounding, at the threshold `s = 4m²` too.
fn two_legs(a: f64, b: f64, m: f64) -> Complex64 {
    match (a == 0.0, b == 0.0) {
        (true, true) => return (-0.5 / m).into(),
        (true, false) => return two_legs(b, a, m),
        (false, true) => {
            let log = log_of_leg(a, m);
            return log * log / (2.0 * a);
        }
        (false, false) => {}
    }
    let (log_a, log_b) = (log_of_leg(a, m), log_of_leg(b, m));
    let close = a * b > 0.0 && (a - b).abs() < 0.3 * a.abs().max(b.abs());
    let slope = if close {
        let beta = |s: f64| Complex64::from(1.0 - 4.0 * m / s).sqrt();
        let (beta_a, beta_b) = (beta(a), beta(b));
        if a == b && beta_a == Complex64::ZERO {
            // The slope of L is infinite on the threshold.
            return Complex64::new(f64::NAN, f64::NAN);
        }
        // L(a) − L(b) = ln(1 + x) with x = rate (a − b).
        let rate = -2.0 * (beta_b + 1.0) / (a * (beta_a + beta_b) * (beta_a + 1.0));
        rate * log_1p_over(rate * (a - b))
    } else {
        (log_a - log_b) / (a - b)
    };
    slope * (log_a + log_b) * 0.5
}

/// `L(s) = ln((β − 1)/(β + 1))` with `s + i0`.
fn log_of_leg(s: f64, m: f64) -> Complex64 {
    if s < 0.0 {
        (-2.0 * (-s / (4.0 * m)).sqrt().asinh()).into()
    } else if s < 4.0 * m {
        Complex64::new(0.0, 2.0 * (s / (4.0 * m - s)).sqrt().atan())
    } else {
        let above = (s - 4.0 * m) / (4.0 * m);
        Complex64::new(-2.0 * above.sqrt().asinh(), PI)
    }
}

/// The triangle as a sum over its three edges.
///
/// On the plane `Σ a = 1` the Feynman polynomial
/// `F = Σ m_i² a_i² + Σ (m_i² + m_j² − p_ij) a_i a_j` has one stationary point, of
/// value `V`, and on the edge from propagator `k` to `j` it is
/// `Q(y) = p y² − (p − m_j² + m_k²) y + m_k²`. Integrating along the rays from the
/// stationary point leaves, with `λ` the Källén function of the three invariants
/// and `y₀` a root of `Q(y₀) = V`,
///
/// ```text
/// C_0 = −(1/√λ) Σ_edges ∫₀¹ dy [ln(Q(y) − i0) − ln(V − i0)]/(y − y₀),
/// ```
///
/// for either sign of `√λ`, which decides which root `y₀` is on all three edges
/// together ('t Hooft and Veltman, Nucl. Phys. B153 (1979) 365, in the notation
/// of Denner, arXiv:0709.1075, his general `C_0`). Nothing in an edge's integrand is
/// singular at `y₀`. For `λ > 0` all quantities are real and the `i0` are
/// explicit `−iπ` where `Q` or `V` is negative. For `λ < 0` real momenta span a
/// space-like plane, every `Q` is positive on its edge and `C_0` is real.
struct Edges {
    opposite: [f64; 3],
    masses: [f64; 3],
    kallen: f64,
    /// `V`, and the size of the terms it is a sum of relative to it.
    stationary: f64,
    loss: f64,
    /// `m_j² − V` for equal masses, where it is free of cancellation.
    below: Option<f64>,
}

impl Edges {
    fn new(opposite: [f64; 3], masses: [f64; 3]) -> Result<Edges, ScalarIntegralError> {
        let [a, b, c] = opposite;
        let refuse = |reason: &str| {
            Err(unsupported(
                "C0",
                format!("{reason} (invariants {a}, {b}, {c}, squared masses {masses:?})"),
            ))
        };
        let mut sorted = opposite;
        sorted.sort_by(|x, y| x.abs().total_cmp(&y.abs()));
        let kallen = (sorted[2] - sorted[1] - sorted[0]).powi(2) - 4.0 * sorted[0] * sorted[1];
        if kallen == 0.0 {
            return refuse("vanishing Källén function of the three legs");
        }
        if kallen < 0.0 && opposite.iter().any(|&p| p >= 0.0) {
            return refuse("no real momenta have these three legs");
        }
        let [m0, m1, m2] = masses;
        let (stationary, size, below) = if m0 == m1 && m1 == m2 {
            let shift = a * b * c / kallen;
            (m0 + shift, m0 + shift.abs(), Some(-shift))
        } else {
            let y = [m1 + m2 - a, m2 + m0 - b, m0 + m1 - c];
            let products = 8.0 * m0 * m1 * m2;
            let cycle = 2.0 * y[0] * y[1] * y[2];
            let squares = 2.0 * (m0 * y[0] * y[0] + m1 * y[1] * y[1] + m2 * y[2] * y[2]);
            (
                (squares - products - cycle) / (2.0 * kallen),
                (squares + products + cycle.abs()) / (2.0 * kallen.abs()),
                None,
            )
        };
        if stationary == 0.0 {
            return refuse("on the leading Landau singularity");
        }
        Ok(Edges {
            opposite,
            masses,
            kallen,
            stationary,
            loss: size / stationary.abs(),
            below,
        })
    }

    /// The integral from one sign of `√λ`, with the sum of the sizes of its
    /// terms; `None` where a `y₀` is at the end of an edge.
    fn sum(&self, sign: f64) -> Option<(Complex64, f64)> {
        let root = sign * self.kallen.abs().sqrt();
        let mut total = Complex64::ZERO;
        let mut size = 0.0;
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let (p, q, r) = (self.opposite[i], self.opposite[j], self.opposite[k]);
            let (mi, mj, mk) = (self.masses[i], self.masses[j], self.masses[k]);
            // (2 y₀ − 1) p = m_k² − m_j² + tilt.
            let tilt = if p == 0.0 {
                // λ = (q − r)² here, and the two sides of y₀ = ∞ differ by this sign.
                -(q - r).signum() * sign * (mj - mk)
            } else {
                (p * (p - q - r + 2.0 * mi - mj - mk) - (q - r) * (mj - mk)) / root
            };
            let edge = Edge {
                p,
                mj,
                mk,
                discriminant: discriminant(p, mj, mk),
            };
            let (term, of_term) = if self.kallen < 0.0 {
                edge.spacelike(tilt)
            } else {
                let (y0, rest) = if p == 0.0 && mj == mk {
                    let t = (2.0 * (mi - mj) - q - r) / root;
                    (0.5 * (1.0 + t), 0.5 * (1.0 - t))
                } else {
                    let gap = |m: f64| self.below.unwrap_or(m - self.stationary);
                    (
                        quadratic_root(edge.p, p - mj + mk, tilt, gap(mk)),
                        quadratic_root(edge.p, p + mj - mk, -tilt, gap(mj)),
                    )
                };
                if !(y0.is_finite() && rest.is_finite()) {
                    // The stationary point is at infinity along the edge.
                    continue;
                }
                if y0 == 0.0 || rest == 0.0 {
                    return None;
                }
                edge.integral(y0, rest, tilt, self.stationary, self.loss)
            };
            total += term;
            size += of_term;
        }
        // For λ < 0, 1/√λ = −i/√|λ| and only the imaginary part of the sum is left.
        let value = if self.kallen < 0.0 {
            (-total.im / root).into()
        } else {
            -total / root
        };
        Some((value, size / root.abs()))
    }
}

/// `(p − (m_j + m_k)²)(p − (m_j − m_k)²)`, in squared masses.
fn discriminant(p: f64, mj: f64, mk: f64) -> f64 {
    if p == 0.0 {
        return (mj - mk) * (mj - mk);
    }
    let threshold = threshold(mj, mk);
    (threshold - p) * ((mj - mk) * (mj - mk) / threshold - p)
}

/// `(m_j + m_k)²` from the squared masses.
fn threshold(mj: f64, mk: f64) -> f64 {
    if mj == mk {
        4.0 * mj
    } else {
        (mj.sqrt() + mk.sqrt()).powi(2)
    }
}

/// `(b + s)/(2p)`, where `b² − s² = 4 p c`, without cancellation.
fn quadratic_root(p: f64, b: f64, s: f64, c: f64) -> f64 {
    if b * s >= 0.0 && p != 0.0 {
        (b + s) / (2.0 * p)
    } else {
        2.0 * c / (b - s)
    }
}

/// One edge: `Q(y) = p y² − (p − m_j² + m_k²) y + m_k²`.
struct Edge {
    p: f64,
    mj: f64,
    mk: f64,
    discriminant: f64,
}

impl Edge {
    /// `∫₀¹ dy [ln(Q − i0) − ln(V − i0)]/(y − y₀)` for real `y₀`, with
    /// `rest = 1 − y₀`, and the size of its terms. `loss` is the factor by which
    /// `V`'s relative error exceeds rounding.
    ///
    /// With `Q(y) − V = p (y − y₀)(…)` the roots `y±` of `Q` enter as
    /// `y₀ − y± = (tilt ∓ √disc)/(2p)`, and
    /// `∫₀¹ dy ln|(y − y±)/(y₀ − y±)|/(y − y₀) = Re[Li₂(y₀/(y₀ − y±)) − Li₂((y₀ − 1)/(y₀ − y±))]`.
    fn integral(
        &self,
        y0: f64,
        rest: f64,
        tilt: f64,
        stationary: f64,
        loss: f64,
    ) -> (Complex64, f64) {
        let whole = (rest / y0).abs().ln();
        let mut size = whole.abs() * loss;
        let (mut re, mut im) = (0.0, 0.0);
        if stationary < 0.0 {
            im += PI * whole;
            size += PI * whole.abs();
        }
        if self.discriminant < 0.0 {
            let u = 2.0 * self.p / Complex64::new(tilt, -(-self.discriminant).sqrt());
            let (near, far) = ((y0 * u).li2().re, (-rest * u).li2().re);
            re += 2.0 * (near - far);
            size += 2.0 * (near.abs() + far.abs());
        } else if self.p == 0.0 && self.mj == self.mk {
            let constant = (self.mk / stationary).abs().ln() * whole;
            re += constant;
            size += constant.abs();
        } else {
            let root = self.discriminant.sqrt();
            let distances = [root, -root].map(|s| quadratic_root(self.p, tilt, -s, stationary));
            // A root at infinity, on a light-like edge, contributes nothing.
            for distance in distances.into_iter().filter(|d| d.is_finite()) {
                let (near, far) = ((y0 / distance).li2(), (-rest / distance).li2());
                re += near - far;
                size += near.abs() + far.abs();
            }
            if self.p > threshold(self.mj, self.mk) {
                let between = (distances[0] / distances[1]).abs().ln();
                im -= PI * between;
                size += PI * between.abs();
            }
        }
        (Complex64::new(re, im), size)
    }

    /// The same for `y₀ = (p − m_j² + m_k² − i tilt)/(2p)` and `p < 0`, where `Q`
    /// has its two real roots outside the edge.
    fn spacelike(&self, tilt: f64) -> (Complex64, f64) {
        let b = self.p - self.mj + self.mk;
        let y0 = Complex64::new(b, -tilt) / (2.0 * self.p);
        let root = self.discriminant.sqrt();
        let (mut sum, mut size) = (Complex64::ZERO, 0.0);
        for y in [root, -root].map(|s| quadratic_root(self.p, b, s, self.mk)) {
            let u = (y0 - y).inv();
            let (near, far) = ((y0 * u).li2(), ((y0 - 1.0) * u).li2());
            sum += near - far;
            size += near.norm() + far.norm();
        }
        (sum, size)
    }
}

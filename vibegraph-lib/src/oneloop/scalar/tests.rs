use std::f64::consts::PI;

use num_complex::Complex64;
use rayon::prelude::*;

use super::four_point::PAIRS;
use super::*;

const MU2: f64 = 1.7;

fn at_scale() -> ClosedForm {
    ClosedForm::new(MU2)
}

fn relative(a: Complex64, b: Complex64) -> f64 {
    (a - b).norm() / b.norm().max(1e-300)
}

fn distance(a: Laurent, b: Laurent) -> f64 {
    let size = [b.double_pole, b.single_pole, b.finite]
        .iter()
        .map(|c| c.norm())
        .fold(0.0, f64::max);
    let d = a - b;
    [d.double_pole, d.single_pole, d.finite]
        .iter()
        .map(|c| c.norm())
        .fold(0.0, f64::max)
        / size
}

// ---------------------------------------------------------------------------
// Numerical integration over Feynman parameters.
// ---------------------------------------------------------------------------

/// `(x, 1 − x, w)` for `∫₀¹ dx f(x)`: the trapezoidal rule in `u = ln(x/(1 − x))`,
/// which converges geometrically through the logarithms and powers the
/// integrands have at both ends.
fn logistic_rule(step: f64, range: f64) -> Vec<(f64, f64, f64)> {
    let n = (range / step).ceil() as i64;
    (-n..=n)
        .map(|k| {
            let u = k as f64 * step;
            let (x, rest) = (1.0 / (1.0 + (-u).exp()), 1.0 / (1.0 + u.exp()));
            (x, rest, step * x * rest)
        })
        .collect()
}

/// `n`-point Gauss–Legendre nodes and weights on `[0, 1]`.
fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let mut x = (PI * (k as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut slope = 1.0;
            for _ in 0..100 {
                let (mut p, mut previous) = (1.0, 0.0);
                for j in 0..n {
                    let j = j as f64;
                    (p, previous) = (((2.0 * j + 1.0) * x * p - j * previous) / (j + 1.0), p);
                }
                slope = n as f64 * (x * p - previous) / (x * x - 1.0);
                x -= p / slope;
            }
            (0.5 * (1.0 - x), 1.0 / ((1.0 - x * x) * slope * slope))
        })
        .collect()
}

/// The argument of `−s − i0`: `−π` for a time-like invariant.
fn argument(s: f64) -> f64 {
    if s > 0.0 {
        -PI
    } else {
        0.0
    }
}

/// Phases `φ_j` that rotate the Feynman parameters, `a_j → a_j e^{iφ_j}`, so
/// that neither `F = Σ a_j a_k (−p_jk − i0)` nor `Σ a_j` can vanish.
///
/// The integrals are projective, so the rotated one equals the original as
/// long as neither denominator vanishes on the way. The way is `φ_j` and the
/// arguments of the invariants growing together from zero, where every term is
/// positive: all relative phases grow linearly, and the final ones, if below
/// `π`, bound them.
struct Contour<const N: usize> {
    phases: [f64; N],
    /// The widest relative phase between terms of `Σ a_j`.
    of_sum: f64,
    /// The widest relative phase between terms of `F`.
    of_f: f64,
}

impl<const N: usize> Contour<N> {
    /// The contour that stays furthest from the zeros of the denominators.
    fn new(terms: &[((usize, usize), f64)]) -> Contour<N> {
        fn spread(phases: impl Iterator<Item = f64>) -> f64 {
            let (low, high) = phases.fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(x), h.max(x)));
            high - low
        }
        let grid = 9_usize;
        (0..grid.pow(N as u32))
            .map(|code| {
                let phases: [f64; N] = std::array::from_fn(|j| {
                    PI * ((code / grid.pow(j as u32)) % grid) as f64 / (grid - 1) as f64
                });
                let of_f = spread(
                    terms
                        .iter()
                        .filter(|(_, p)| *p != 0.0)
                        .map(|&((j, k), p)| phases[j] + phases[k] + argument(p)),
                );
                Contour {
                    phases,
                    of_sum: spread(phases.iter().copied()),
                    of_f,
                }
            })
            .max_by(|a, b| {
                (a.margin(1.0).total_cmp(&b.margin(1.0))).then(b.of_sum.total_cmp(&a.of_sum))
            })
            .expect("the grid is not empty")
    }

    /// How far the integrand's nearest singularity is from the real axis of a
    /// logistic variable `ln(x/(1 − x))`, a fraction `part` of the way along.
    /// `F` can depend on `(x/(1 − x))²`, which halves its distance.
    fn margin(&self, part: f64) -> f64 {
        (PI - part * self.of_sum).min(0.5 * (PI - part * self.of_f))
    }

    /// The step at which the trapezoidal rule's error, `e^{−2πd/h}` for a
    /// singularity at the distance `d`, is `e^{−exponent}`.
    fn step(&self, part: f64, exponent: f64) -> f64 {
        2.0 * PI * self.margin(part) / exponent
    }
}

/// `∫ d³a δ(1 − Σa)/F = −C_0` for three off-shell legs, on the rotated contour.
fn three_leg_triangle_by_integration(p: [f64; 3], step: f64) -> Complex64 {
    let pairs = [(0, 1), (1, 2), (0, 2)];
    let terms: [((usize, usize), f64); 3] = std::array::from_fn(|i| (pairs[i], p[i]));
    let contour = Contour::<3>::new(&terms);
    assert!(contour.margin(1.0) > 0.24 * PI, "no safe contour for {p:?}");
    let unit = contour
        .phases
        .map(|phase| Complex64::from_polar(1.0, phase));
    let coefficient =
        terms.map(|((j, k), p)| unit[j] * unit[k] * Complex64::from_polar(p.abs(), argument(p)));
    let rule = logistic_rule(step, 32.0);
    let mut sum = Complex64::ZERO;
    for &(x, x1, wx) in &rule {
        for &(y, y1, wy) in &rule {
            let a = [x, x1 * y, x1 * y1];
            let sigma = unit[0] * a[0] + unit[1] * a[1] + unit[2] * a[2];
            let f = coefficient[0] * (a[0] * a[1])
                + coefficient[1] * (a[1] * a[2])
                + coefficient[2] * (a[0] * a[2]);
            sum += wx * wy * x1 / (sigma * f);
        }
    }
    -sum * unit[0] * unit[1] * unit[2]
}

/// The box in `D = 6`, `∫ d⁴a δ(1 − Σa)/F`, with `(−p_jk − i0) = |p_jk| e^{iθ_jk}`
/// and the parameters rotated by `phases`.
fn six_dimensional_box(p: [f64; 6], theta: [f64; 6], phases: [f64; 4], step: f64) -> Complex64 {
    let unit = phases.map(|phase| Complex64::from_polar(1.0, phase));
    let c: [Complex64; 6] = std::array::from_fn(|i| {
        let (j, k) = PAIRS[i];
        unit[j] * unit[k] * Complex64::from_polar(p[i].abs(), theta[i])
    });
    let rule = logistic_rule(step, 28.0);
    let sum: Complex64 = rule
        .par_iter()
        .map(|&(x, x1, wx)| {
            let mut sum = Complex64::ZERO;
            for &(y, y1, wy) in &rule {
                let (a0, a2) = (x * y, x * y1);
                let sigma = unit[0] * a0 + unit[2] * a2;
                let pair = c[4] * (a0 * a2);
                let (of_a1, of_a3) = (c[0] * a0 + c[1] * a2, c[3] * a0 + c[2] * a2);
                let mut inner = Complex64::ZERO;
                for &(z, z1, wz) in &rule {
                    let (a1, a3) = (x1 * z, x1 * z1);
                    let s = sigma + unit[1] * a1 + unit[3] * a3;
                    let f = pair + of_a1 * a1 + of_a3 * a3 + c[5] * (a1 * a3);
                    inner += wz / (s * s * f);
                }
                sum += inner * wy;
            }
            sum * (wx * x * x1)
        })
        .reduce(|| Complex64::ZERO, |a, b| a + b);
    sum * unit[0] * unit[1] * unit[2] * unit[3]
}

/// The value at zero of the polynomial through `(x, f)`.
fn extrapolate_to_zero(points: &[(f64, Complex64)]) -> Complex64 {
    points
        .iter()
        .enumerate()
        .map(|(i, &(xi, f))| {
            points
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .fold(f, |f, (_, &(xj, _))| f * (xj / (xj - xi)))
        })
        .sum()
}

fn box_contour(p: [f64; 6]) -> Contour<4> {
    let terms: [((usize, usize), f64); 6] = std::array::from_fn(|i| (PAIRS[i], p[i]));
    Contour::new(&terms)
}

/// The six-dimensional box at real invariants for which no rotation of the
/// contour is safe: the invariants are kept a fraction of the way back towards
/// the Euclidean region, and the result is extrapolated in that fraction.
fn six_dimensional_box_extrapolated(p: [f64; 6]) -> Complex64 {
    let contour = box_contour(p);
    let nodes = 12;
    let points: Vec<(f64, Complex64)> = (0..nodes)
        .map(|k| {
            let missing = 0.5 + 0.35 * (PI * (k as f64 + 0.5) / nodes as f64).cos();
            let part = |x: f64| x * (1.0 - missing);
            let value = six_dimensional_box(
                p,
                p.map(argument).map(part),
                contour.phases.map(part),
                contour.step(1.0 - missing, 12.0),
            );
            (missing, value)
        })
        .collect();
    extrapolate_to_zero(&points)
}

// ---------------------------------------------------------------------------
// The dimension shift.
// ---------------------------------------------------------------------------

/// `Σ_j (Y⁻¹)_ij` for `Y_jk = −p_jk/2`, by Gauss–Jordan elimination.
fn row_sums_of_inverse_cayley(p: [f64; 6]) -> [f64; 4] {
    let mut m = [[0.0; 5]; 4];
    for (i, &(j, k)) in PAIRS.iter().enumerate() {
        m[j][k] = -0.5 * p[i];
        m[k][j] = -0.5 * p[i];
    }
    for row in &mut m {
        row[4] = 1.0;
    }
    for column in 0..4 {
        let pivot = (column..4)
            .max_by(|&a, &b| m[a][column].abs().total_cmp(&m[b][column].abs()))
            .expect("rows left");
        m.swap(column, pivot);
        let pivot_row = m[column];
        for (r, row) in m.iter_mut().enumerate() {
            if r != column {
                let factor = row[column] / pivot_row[column];
                for (x, y) in row.iter_mut().zip(pivot_row) {
                    *x -= factor * y;
                }
            }
        }
    }
    std::array::from_fn(|i| m[i][4] / m[i][i])
}

/// `c₀ I₄^{6−2ε}` from the closed forms: EZ eq. (4to6), equivalently Bern,
/// Dixon and Kosower's relation, `I₄ = ½(−Σ c_i I₃[i] + (−1 + 2ε) c₀ I₄^{D+2})`.
/// Returned with `c₀` and the size of the largest term.
fn shifted_box(p: [f64; 6]) -> (Laurent, f64, f64) {
    let integrals = at_scale();
    let c = row_sums_of_inverse_cayley(p);
    let invariant = |j: usize, k: usize| {
        p[PAIRS
            .iter()
            .position(|&pair| pair == (j.min(k), j.max(k)))
            .expect("a pair")]
    };
    let mut sum = integrals.d0(p, [0.0; 4]).expect("a supported box") * -2.0;
    let mut size = sum.finite.norm();
    for (removed, coefficient) in c.iter().enumerate() {
        let left: Vec<usize> = (0..4).filter(|&j| j != removed).collect();
        let triangle = integrals
            .c0(
                [
                    invariant(left[0], left[1]),
                    invariant(left[1], left[2]),
                    invariant(left[0], left[2]),
                ],
                [0.0; 3],
            )
            .expect("a massless triangle");
        let term = triangle * -coefficient;
        size = size.max(term.finite.norm());
        sum = sum + term;
    }
    (sum, c.iter().sum(), size)
}

/// The five box patterns, by which invariants vanish.
const BOXES: [(&str, [f64; 6]); 5] = [
    ("massless", [0.0, 0.0, 0.0, 0.0, 3.1, 1.3]),
    ("one leg", [0.0, 0.0, 0.0, 0.9, 3.1, 1.3]),
    ("two adjacent legs", [0.0, 0.0, 0.7, 0.9, 3.1, 1.3]),
    ("two opposite legs", [0.0, 0.7, 0.0, 0.9, 3.1, 1.3]),
    ("three legs", [0.0, 0.7, 0.5, 0.9, 3.1, 1.3]),
];

/// Every choice of signs of the non-zero entries.
fn all_signs<const N: usize>(p: [f64; N]) -> Vec<[f64; N]> {
    let off_shell: Vec<usize> = (0..N).filter(|&i| p[i] != 0.0).collect();
    (0..1_usize << off_shell.len())
        .map(|bits| {
            let mut signed = p;
            for (b, &i) in off_shell.iter().enumerate() {
                if bits >> b & 1 == 0 {
                    signed[i] = -signed[i];
                }
            }
            signed
        })
        .collect()
}

/// The channels in which a box has its leading Landau singularity at a real
/// point: two opposite legs of one sign and the two `s`, `t` of the other.
fn has_landau_singularity([_, p2, _, p4, s, t]: [f64; 6]) -> bool {
    p2 * p4 > 0.0 && s * t > 0.0 && p2 * s < 0.0
}

/// Compares the closed forms' six-dimensional box with a numerical one, and
/// checks that its poles cancel. Returns the relative error.
fn shifted_box_error(p: [f64; 6], numerical: Complex64) -> f64 {
    let (closed, c0, size) = shifted_box(p);
    for pole in [closed.double_pole, closed.single_pole] {
        assert!(pole.norm() < 1e-13 * size, "{p:?}: pole {pole} left over");
    }
    relative(closed.finite / c0, numerical)
}

/// Every box in every channel in which a rotated contour reaches the real
/// invariants: the six-dimensional box obtained from the closed forms of the
/// box and its four pinched triangles against its numerical Feynman-parameter
/// integral, and the cancellation of its poles.
///
/// Catches: a wrong constant, dilogarithm, sign or prefactor of a box; a pole
/// that disagrees between a box and its triangles; a term continued to the
/// wrong side of its cut in any sign pattern. The integral does not use the
/// formula's continuation.
///
/// Cannot see: an error `δI₄ = −½ Σ c_i δI₃[i]` common to a box and its
/// triangles. Multiplying every series by the same `1 + a ε + b ε²` is one (a
/// different normalisation factor in place of `r_Γ`, or a different meaning of
/// `μ²`); [`divergent_triangles_are_the_integral_above_four_dimensions`] pins
/// those on the triangles.
#[test]
fn boxes_match_the_six_dimensional_box() {
    let mut worst = 0.0_f64;
    let mut channels = [0, 0];
    let mut least_margin = PI;
    for (name, magnitudes) in BOXES {
        for p in all_signs(magnitudes) {
            let contour = box_contour(p);
            let reachable = contour.margin(1.0) > 0.01;
            assert_eq!(reachable, !has_landau_singularity(p), "{p:?}");
            if !reachable {
                channels[1] += 1;
                continue;
            }
            channels[0] += 1;
            least_margin = least_margin.min(contour.margin(1.0));
            let numerical =
                six_dimensional_box(p, p.map(argument), contour.phases, contour.step(1.0, 26.0));
            let error = shifted_box_error(p, numerical);
            worst = worst.max(error);
            assert!(error < 1e-8, "{name} {p:?}: off by {error:e}");
        }
    }
    println!(
        "six-dimensional box: worst {worst:e} in {channels:?} channels, margin {least_margin}"
    );
    assert_eq!(channels, [70, 6]);
}

/// The same comparison in the remaining channels, `s, t` of one sign and
/// `p₂², p₄²` of the other, where the box is on the second sheet of its
/// `Li₂(1 − p₂² p₄²/(s t))`. The invariants of the numerical integral are
/// complex and its value is extrapolated to the real axis, so the tolerance is
/// the extrapolation's. The small `p₂² p₄²/(s t)` keeps the singularity away
/// from it.
#[test]
fn boxes_match_the_six_dimensional_box_beside_the_landau_singularity() {
    let mut worst = 0.0_f64;
    let mut channels = 0;
    for p3 in [0.0, 0.5] {
        for p in all_signs([0.0, 0.1, p3, 0.15, 3.1, 1.3]) {
            if !has_landau_singularity(p) {
                continue;
            }
            channels += 1;
            let error = shifted_box_error(p, six_dimensional_box_extrapolated(p));
            worst = worst.max(error);
            println!("{p:?}: off by {error:e}");
            assert!(error < 1e-4, "{p:?}: off by {error:e}");
        }
    }
    println!("beside the Landau singularity: worst {worst:e}");
    assert_eq!(channels, 6);
}

/// The triangle with three off-shell legs against its Feynman-parameter
/// integral on a rotated contour, for every sign pattern, on both sides of and
/// on the zero of the Källén function, and with each leg the largest.
///
/// Catches a wrong function, sheet or sign, and a loss of precision where the
/// two roots meet. Cannot see anything about the divergent triangles.
#[test]
fn three_leg_triangle_matches_its_feynman_integral_in_every_channel() {
    let mut worst = 0.0_f64;
    for magnitudes in [
        [1.0, 1.2, 0.9],
        [0.3, 0.4, 3.0],
        [3.0, 0.4, 0.3],
        [0.4, 3.0, 0.3],
        // (√1 + √1)² = 4 and just off it.
        [1.0, 1.0, 4.0],
        [1.0, 1.0, 4.0 + 1e-9],
        [4.0 - 1e-5, 1.0, 1.0],
        [1.0, 3.3, 1.0],
        // Roots close to each other near zero, for opposite signs.
        [2.0, 2.0, 0.01],
    ] {
        for p in all_signs(magnitudes) {
            let closed = at_scale().c0(p, [0.0; 3]).expect("a massless triangle");
            assert_eq!(closed.double_pole, Complex64::ZERO);
            assert_eq!(closed.single_pole, Complex64::ZERO);
            let numerical = three_leg_triangle_by_integration(p, 0.2);
            let error = relative(closed.finite, numerical);
            worst = worst.max(error);
            assert!(
                error < 1e-10,
                "{p:?}: {} against {numerical}, off by {error:e}",
                closed.finite
            );
        }
    }
    println!("three-leg triangle: worst {worst:e}");
}

/// The divergent triangles against the integral itself where it converges.
///
/// Above four dimensions (`ε < 0`) the infrared-divergent triangle is a finite
/// Feynman integral `−Γ(1+ε)/r_Γ ∫ F^{−1−ε}`; it is computed there and its
/// Laurent coefficients at `ε = 0` are read off the interpolating polynomial of
/// `ε² C_0(ε)`. This is the only test that sees the overall normalisation
/// (`r_Γ` against `Γ(1+ε)` moves the constant by `ζ₂` times the double pole)
/// and the meaning of `μ²`. Euclidean region only, so blind to continuation.
#[test]
fn divergent_triangles_are_the_integral_above_four_dimensions() {
    let nodes = 14;
    let eps: Vec<f64> = (0..nodes)
        .map(|k| -0.45 + 0.27 * (PI * (k as f64 + 0.5) / nodes as f64).cos())
        .collect();
    let rule = logistic_rule(0.8, 190.0);
    for p in [[0.0, 0.0, -2.3], [0.0, -0.8, -2.3]] {
        let values: Vec<(f64, f64)> = eps
            .par_iter()
            .map(|&e| {
                let mut sum = 0.0;
                for &(x, x1, wx) in &rule {
                    for &(y, y1, wy) in &rule {
                        let a = [x, x1 * y, x1 * y1];
                        let f = -(a[0] * a[1] * p[0] + a[1] * a[2] * p[1] + a[0] * a[2] * p[2]);
                        sum += wx * wy * x1 * (-(1.0 + e) * f.ln()).exp();
                    }
                }
                let g = libm::tgamma;
                let r_gamma = g(1.0 - e).powi(2) * g(1.0 + e) / g(1.0 - 2.0 * e);
                (e, -e * e * MU2.powf(e) * g(1.0 + e) / r_gamma * sum)
            })
            .collect();
        // Newton's divided differences, then the polynomial's Taylor
        // coefficients at zero.
        let mut table: Vec<f64> = values.iter().map(|v| v.1).collect();
        for order in 1..nodes {
            for i in (order..nodes).rev() {
                table[i] = (table[i] - table[i - 1]) / (eps[i] - eps[i - order]);
            }
        }
        let mut taylor = [0.0; 3];
        for i in (0..nodes).rev() {
            let [a, b, c] = taylor;
            taylor = [table[i] - eps[i] * a, a - eps[i] * b, b - eps[i] * c];
        }
        let closed = at_scale().c0(p, [0.0; 3]).expect("a massless triangle");
        let numerical = Laurent {
            double_pole: taylor[0].into(),
            single_pole: taylor[1].into(),
            finite: taylor[2].into(),
        };
        println!(
            "{p:?}: {closed:?} against {numerical:?}, off by {:e}",
            distance(closed, numerical)
        );
        assert!(distance(closed, numerical) < 3e-6);
    }
}

/// `B_0`'s constant, `−∫₀¹ dx ln((M(x) − i0)/μ²)`, on the path
/// `x → x − iκ x(1 − x) M'(x)`, along which `Im M < 0` between the end points.
fn bubble_by_integration(p: f64, m0: f64, m1: f64) -> Complex64 {
    let scale = p.abs().max(m0).max(m1);
    let kappa = 0.5 / scale;
    let slope = |x: f64| m1 - m0 - p + 2.0 * p * x;
    logistic_rule(0.015, 40.0)
        .iter()
        .map(|&(x, x1, w)| {
            let z = Complex64::new(x, -kappa * x * x1 * slope(x));
            let rest = Complex64::new(x1, -z.im);
            let dz = Complex64::new(1.0, -kappa * ((x1 - x) * slope(x) + x * x1 * 2.0 * p));
            let m = rest * rest * m0 + z * z * m1 + z * rest * (m0 + m1 - p);
            // Im M = −κ x(1 − x) M'(x)² up to rounding, which must not choose the
            // side of the cut where M' = 0.
            let below = Complex64::new(m.re, -m.im.abs());
            -(below / MU2).ln() * dz * w
        })
        .sum()
}

/// `B_0` against its Feynman-parameter integral for every pattern of vanishing
/// arguments, below, between, on and above its thresholds, and close to every
/// limit in which the textbook form cancels.
///
/// The contour is deformed into the lower half plane of `M`, so the sign of
/// the imaginary part is tested too. Cannot see the pole, which is asserted
/// against its value.
#[test]
fn bubble_matches_its_feynman_integral() {
    let masses = [
        (0.0, 0.0),
        (0.0, 1.3),
        (1.3, 1.3),
        (0.4, 1.3),
        (1e-7, 1.3),
        (1.3, 1.3 + 1e-9),
    ];
    let mut worst = 0.0_f64;
    for (m0, m1) in masses {
        let threshold = (f64::sqrt(m0) + f64::sqrt(m1)).powi(2);
        let pseudothreshold = (f64::sqrt(m0) - f64::sqrt(m1)).powi(2);
        for p in [
            0.0,
            1e-12,
            -1e-12,
            1e-4,
            -1e-4,
            0.6,
            -0.6,
            1.3,
            -1.3,
            7.0,
            -7.0,
            1e5,
            -1e5,
            0.8 * threshold,
            1.2 * threshold,
            pseudothreshold,
            0.5 * (threshold + pseudothreshold),
        ] {
            if p == 0.0 && m0 == 0.0 && m1 == 0.0 {
                continue;
            }
            for (a, b) in [(m0, m1), (m1, m0)] {
                let closed = at_scale().b0(p, a, b).expect("every bubble is covered");
                assert_eq!(closed.double_pole, Complex64::ZERO);
                assert_eq!(closed.single_pole, Complex64::new(1.0, 0.0));
                let numerical = bubble_by_integration(p, a, b);
                let error = (closed.finite - numerical).norm() / closed.finite.norm().max(1.0);
                worst = worst.max(error);
                assert!(
                    error < 1e-9,
                    "B0({p}; {a}, {b}): {} against {numerical}, off by {error:e}",
                    closed.finite
                );
            }
        }
    }
    println!("bubble: worst {worst:e}");
}

/// On its threshold `p² = (√m0² + √m1²)²` the bubble's `M(x)` has a double zero on
/// the contour; there `B_0 = 1/ε + 2 − Σ √m_k² ln(m_k²/μ²)/√p²`. The closed form
/// approaches it as a square root, so a rounding error moves it by its root.
#[test]
fn bubble_on_its_threshold() {
    for (m0, m1) in [(1.3, 1.3), (0.4, 1.3), (1e-7, 1.3), (0.0, 1.3)] {
        let (a, b) = (f64::sqrt(m0), f64::sqrt(m1));
        let term = |root: f64, m: f64| if m == 0.0 { 0.0 } else { root * (m / MU2).ln() };
        let expected = 2.0 - (term(a, m0) + term(b, m1)) / (a + b);
        let value = at_scale().b0((a + b).powi(2), m0, m1).unwrap().finite;
        assert!(
            (value - expected).norm() < 3e-7,
            "{value} against {expected}"
        );
    }
}

/// The `+i0` directly: above its threshold `Im B_0 = π √λ(p², m0², m1²)/p²`, `+π`
/// for massless propagators, and the integrals below are real when every
/// invariant is space-like.
#[test]
fn imaginary_parts_follow_the_feynman_prescription() {
    let im = |p, m0, m1| at_scale().b0(p, m0, m1).unwrap().finite.im;
    assert_eq!(im(5.0, 0.0, 0.0), PI);
    assert_eq!(im(-5.0, 0.0, 0.0), 0.0);
    assert!((im(5.0, 0.0, 2.0) - PI * 0.6).abs() < 1e-14);
    assert!((im(5.0, 1.0, 1.0) - PI * 0.2_f64.sqrt()).abs() < 1e-14);
    assert_eq!(im(3.9, 1.0, 1.0), 0.0);
    // (−s − i0)^{−ε}/ε² has the single pole −ln|s| + iπ.
    let triangle = at_scale().c0([0.0, 5.0, 0.0], [0.0; 3]).unwrap();
    assert!((triangle.single_pole.im - PI / 5.0).abs() < 1e-15);
    for (_, magnitudes) in BOXES {
        let value = at_scale().d0(magnitudes.map(|x| -x), [0.0; 4]).unwrap();
        assert_eq!(value.single_pole.im, 0.0);
        assert_eq!(value.finite.im, 0.0);
    }
}

/// `A_0(m²) = m² (B_0(0; m², m²) + 1)`, whose bubble is integrated
/// numerically: this fixes the constant and the sign of the tadpole.
#[test]
fn tadpole_follows_from_the_bubble() {
    for m in [0.3, 1.7, 40.0] {
        let a = at_scale().a0(m).unwrap();
        let expected = (bubble_by_integration(0.0, m, m) + 1.0) * m;
        assert_eq!(a.double_pole, Complex64::ZERO);
        assert_eq!(a.single_pole, m.into());
        assert!((a.finite - expected).norm() < 1e-10 * m);
    }
}

/// The poles of every box and triangle, from the soft and collinear regions:
/// each soft propagator (between two light-like neighbours' separations) with
/// invariant `s` contributes `(−s)^{−ε}/ε²`, each collinear pair left over the
/// difference of two such powers. Written out per topology, in every channel.
///
/// Catches a wrong pole that the dimension shift would also flag, but at the
/// coefficient itself; blind to the constants.
#[test]
fn poles_have_their_closed_forms() {
    let log = |s: f64| Complex64::new((s.abs() / MU2).ln(), argument(s));
    let close = |a: Complex64, b: Complex64| (a - b).norm() < 1e-13 * (1.0 + b.norm());
    for (name, magnitudes) in BOXES {
        for p in all_signs(magnitudes) {
            let value = at_scale().d0(p, [0.0; 4]).unwrap();
            let [_, p2, p3, p4, s, t] = p;
            let (double, single, denominator) = match name {
                "massless" => (4.0, -2.0 * (log(s) + log(t)), s * t),
                "one leg" => (2.0, 2.0 * (log(p4) - log(s) - log(t)), s * t),
                "two adjacent legs" => (1.0, log(p3) + log(p4) - log(s) - 2.0 * log(t), s * t),
                "two opposite legs" => (
                    0.0,
                    2.0 * (log(p2) + log(p4) - log(s) - log(t)),
                    s * t - p2 * p4,
                ),
                _ => (0.0, log(p2) + log(p4) - log(s) - log(t), s * t - p2 * p4),
            };
            assert!(
                close(value.double_pole * denominator, double.into())
                    && close(value.single_pole * denominator, single),
                "{name} {p:?}: {value:?}"
            );
        }
    }
    for p in all_signs([0.0, 0.7, 2.9]) {
        let value = at_scale().c0(p, [0.0; 3]).unwrap();
        assert_eq!(value.double_pole, Complex64::ZERO);
        let expected = (log(p[2]) - log(p[1])) / (p[1] - p[2]);
        assert!(close(value.single_pole, expected), "{p:?}: {value:?}");
        let value = at_scale().c0([0.0, p[1], 0.0], [0.0; 3]).unwrap();
        assert!(close(value.double_pole, (1.0 / p[1]).into()));
        assert!(close(value.single_pole, -log(p[1]) / p[1]));
    }
}

/// `C_0` and `D_0` depend on the scale through `μ^{2ε}` alone, so with
/// `L = ln(μ'²/μ²)` the series at `μ'²` is the one at `μ²` times
/// `1 + L ε + L² ε²/2`; that contains `μ² d/dμ²` of the constant being the
/// single pole. Catches a logarithm whose argument is not over `μ²`; blind to
/// any scale-independent term. The tadpole and the bubble obey it too.
#[test]
fn the_scale_enters_as_a_power() {
    let other = ClosedForm::new(23.0);
    let l = (23.0 / MU2).ln();
    let shift = [1.0.into(), l.into(), (0.5 * l * l).into()];
    let check = |here: Laurent, there: Laurent| {
        let error = distance(there, here.times_analytic(shift));
        assert!(error < 1e-13, "{here:?} against {there:?}: {error:e}");
    };
    for (_, magnitudes) in BOXES {
        for p in all_signs(magnitudes) {
            check(
                at_scale().d0(p, [0.0; 4]).unwrap(),
                other.d0(p, [0.0; 4]).unwrap(),
            );
        }
    }
    for magnitudes in [[0.0, 0.0, 2.9], [0.0, 0.7, 2.9], [0.7, 1.1, 2.9]] {
        for p in all_signs(magnitudes) {
            check(
                at_scale().c0(p, [0.0; 3]).unwrap(),
                other.c0(p, [0.0; 3]).unwrap(),
            );
        }
    }
    for (p, m0, m1) in [(3.0, 0.0, 0.0), (-2.0, 0.0, 1.0), (9.0, 1.0, 0.5)] {
        check(
            at_scale().b0(p, m0, m1).unwrap(),
            other.b0(p, m0, m1).unwrap(),
        );
        check(at_scale().a0(p.abs()).unwrap(), other.a0(p.abs()).unwrap());
    }
}

fn permutations<const N: usize>() -> Vec<[usize; N]> {
    let mut all = Vec::new();
    for code in 0..N.pow(N as u32) {
        let image: [usize; N] = std::array::from_fn(|j| (code / N.pow(j as u32)) % N);
        if (0..N).all(|k| image.contains(&k)) {
            all.push(image);
        }
    }
    all
}

/// Every ordering of the propagators gives the same integral: 24 for the box,
/// 6 for the triangle, in every channel.
///
/// The eight orderings that keep the legs cyclic only exercise the search for
/// the canonical one. The others are evaluated from different invariants in
/// the same formula (exchanging the two propagators of the three-leg box's
/// light-like leg exchanges `{s, t}` with two of its off-shell legs), so their
/// agreement is a dilogarithm identity, on every sheet. It cannot see an error
/// that is itself symmetric, such as a constant over the prefactor's square.
#[test]
fn every_ordering_of_the_propagators_agrees() {
    let mut worst = 0.0_f64;
    for (name, magnitudes) in BOXES {
        for p in all_signs(magnitudes) {
            let reference = at_scale().d0(p, [0.0; 4]).unwrap();
            for order in permutations::<4>() {
                let relabelled = PAIRS.map(|(j, k)| {
                    let (a, b) = (order[j], order[k]);
                    let pair = (a.min(b), a.max(b));
                    p[PAIRS.iter().position(|&x| x == pair).unwrap()]
                });
                let value = at_scale().d0(relabelled, [0.0; 4]).unwrap();
                let error = distance(value, reference);
                worst = worst.max(error);
                assert!(
                    error < 1e-12,
                    "{name} {relabelled:?}: {value:?}, {reference:?}"
                );
            }
        }
    }
    for magnitudes in [[0.0, 0.0, 2.9], [0.0, 0.7, 2.9], [0.7, 1.1, 2.9]] {
        for p in all_signs(magnitudes) {
            let reference = at_scale().c0(p, [0.0; 3]).unwrap();
            for order in permutations::<3>() {
                let value = at_scale().c0(order.map(|j| p[j]), [0.0; 3]).unwrap();
                let error = distance(value, reference);
                worst = worst.max(error);
                assert!(error < 1e-12, "{p:?} {order:?}: {value:?}, {reference:?}");
            }
        }
    }
    let (a, b) = (at_scale().b0(3.0, 0.2, 0.7), at_scale().b0(3.0, 0.7, 0.2));
    assert_eq!(a, b);
    println!("orderings: worst {worst:e}");
}

/// The boxes with the prefactor `1/(s t − p₂² p₄²)` where it diverges but the
/// integral does not: values on both sides of `s t = p₂² p₄²`, computed far
/// enough away for the bracket to keep its digits, are interpolated through it.
///
/// Catches a wrong limit of the evaluation used close to the zero, and a jump
/// where the two evaluations meet. Blind to an error of the formula itself,
/// smooth across the zero.
#[test]
fn boxes_are_smooth_where_the_prefactor_vanishes() {
    let mut worst = 0.0_f64;
    for (p2, p3, p4, s) in [
        (-0.7, 0.0, -0.9, -3.1),
        (0.7, 0.0, -0.9, 3.1),
        (0.7, 0.0, 0.9, 3.1),
        (-0.7, -0.5, -0.9, -3.1),
        (0.7, 0.5, -0.9, 3.1),
        (0.7, -0.5, -0.9, -3.1),
        (-0.7, 0.5, 0.9, -3.1),
        (0.7, 0.5, 0.9, 0.8),
    ] {
        let zero = p2 * p4 / s;
        let value = |x: f64| {
            at_scale()
                .d0([0.0, p2, p3, p4, s, zero * (1.0 + x)], [0.0; 4])
                .unwrap()
        };
        let mut points = Vec::new();
        for size in [0.115, 0.13, 0.16, 0.2, 0.25, 0.3, 0.35] {
            points.push(size);
            points.push(-size);
        }
        for x in [0.0, 1e-14, -1e-9, 1e-6, -1e-3, 0.03, -0.08, 0.099] {
            let shifted = |part: fn(Laurent) -> Complex64| {
                let samples: Vec<(f64, Complex64)> =
                    points.iter().map(|&y| (y - x, part(value(y)))).collect();
                extrapolate_to_zero(&samples)
            };
            let interpolated = Laurent {
                double_pole: Complex64::ZERO,
                single_pole: shifted(|v| v.single_pole),
                finite: shifted(|v| v.finite),
            };
            let error = distance(value(x), interpolated);
            worst = worst.max(error);
            assert!(
                error < 1e-9,
                "p2 {p2} p3 {p3} p4 {p4} s {s}, off the zero by {x}: {:?} against \
                 {interpolated:?}, {error:e}",
                value(x)
            );
        }
        // s t/(p₂² p₄²) = 1/0.9 is where the evaluations meet.
        let meeting = 1.0 / 0.9 - 1.0;
        let (inside, outside) = (
            value(meeting * (1.0 - 1e-13)),
            value(meeting * (1.0 + 1e-13)),
        );
        assert!(distance(inside, outside) < 1e-12, "{inside:?}, {outside:?}");
    }
    println!("across the prefactor's zero: worst {worst:e}");
}

/// A small but non-zero invariant is a large logarithm, not a failure: the
/// two-leg triangle at almost equal legs, and every integral with one invariant
/// at `±1e-100`, stay finite.
#[test]
fn small_arguments_stay_finite() {
    let finite = |x: Laurent| {
        [x.double_pole, x.single_pole, x.finite]
            .iter()
            .all(|c| c.is_finite())
    };
    for tiny in [1e-100, -1e-100, 1e-14, -1e-14] {
        for (_, magnitudes) in BOXES {
            for i in (0..6).filter(|&i| magnitudes[i] != 0.0) {
                for mut p in all_signs(magnitudes) {
                    p[i] = tiny;
                    let value = at_scale().d0(p, [0.0; 4]).unwrap();
                    assert!(finite(value), "D0({p:?}) = {value:?}");
                }
            }
        }
        for mut p in all_signs([0.7, 1.1, 2.9]) {
            p[0] = tiny;
            assert!(finite(at_scale().c0(p, [0.0; 3]).unwrap()));
            p[1] = tiny * 1.5;
            assert!(finite(at_scale().c0(p, [0.0; 3]).unwrap()));
        }
        for (m0, m1) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (tiny.abs(), 1.0)] {
            assert!(finite(at_scale().b0(tiny, m0, m1).unwrap()));
        }
        assert!(finite(at_scale().b0(1.0, tiny.abs(), 0.0).unwrap()));
    }
    // Equal legs: the limit −(1 + ε ∂)/p of (−p)^{−ε}/ε², EZ after eq. (tri2).
    for p in [-2.3, 2.3] {
        let limit = at_scale().c0([p, 0.0, p], [0.0; 3]).unwrap();
        assert!((limit.single_pole + 1.0 / p).norm() < 1e-15);
        assert!((limit.finite - at_scale().log(p) / p).norm() < 1e-15);
        let near = at_scale()
            .c0([p, 0.0, p * (1.0 + 1e-12)], [0.0; 3])
            .unwrap();
        assert!(distance(near, limit) < 1e-11);
    }
}

/// A scaleless integral is zero, poles included.
#[test]
fn scaleless_integrals_vanish() {
    let integrals = at_scale();
    assert_eq!(integrals.a0(0.0), Ok(Laurent::ZERO));
    assert_eq!(integrals.b0(0.0, 0.0, 0.0), Ok(Laurent::ZERO));
    assert_eq!(integrals.c0([0.0; 3], [0.0; 3]), Ok(Laurent::ZERO));
    assert_eq!(integrals.d0([0.0; 6], [0.0; 4]), Ok(Laurent::ZERO));
}

/// Every configuration outside the closed forms is refused by name. Each case
/// is one a silent fallback would turn into a plausible number.
#[test]
fn unsupported_configurations_are_refused() {
    let integrals = at_scale();
    let refused = |value: Result<Laurent, ScalarIntegralError>, name: &str, part: &str| {
        let Err(ScalarIntegralError::Unsupported { integral, reason }) = value else {
            panic!("{name} ({part}) was not refused: {value:?}");
        };
        assert_eq!(integral, name);
        assert!(reason.contains(part), "{reason:?} does not say {part:?}");
    };
    let one_mass =
        |i: usize| -> [f64; 4] { std::array::from_fn(|j| if i == j { 1.0 } else { 0.0 }) };
    for i in 0..4 {
        refused(
            integrals.d0([0.0, 0.0, 0.0, 0.0, 3.0, -1.0], one_mass(i)),
            "D0",
            "internal masses",
        );
    }
    for i in 0..3 {
        let m = one_mass(i);
        refused(
            integrals.c0([0.0, 0.0, -1.0], [m[0], m[1], m[2]]),
            "C0",
            "internal masses",
        );
    }
    refused(
        integrals.d0([0.1, 0.2, 0.3, 0.4, 3.0, -1.0], [0.0; 4]),
        "D0",
        "four off-shell legs",
    );
    // A massless box at t = 0, a star and a triangle of light-like separations.
    for p in [
        [0.0, 0.0, 0.0, 0.0, 3.0, 0.0],
        [0.0, 1.0, 1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0, 0.0, 1.0],
    ] {
        refused(integrals.d0(p, [0.0; 4]), "D0", "degenerate kinematics");
    }
    // s, t > 0 > p₂², p₄² with s t = p₂² p₄².
    refused(
        integrals.d0([0.0, -2.0, 0.0, -3.0, 6.0, 1.0], [0.0; 4]),
        "D0",
        "Landau",
    );
    refused(integrals.a0(-1.0), "A0", "negative squared mass");
    refused(integrals.b0(f64::NAN, 0.0, 1.0), "B0", "non-finite");
}

/// The rule used for the closed forms' removable singularities is the
/// Gauss–Legendre rule, and a divided difference by it is exact to rounding.
#[test]
fn segment_mean_is_a_divided_difference() {
    let nodes = gauss_legendre(8);
    let f = |x: f64| (3.0 * x).cos() + x.powi(15);
    let by_rule: f64 = nodes.iter().map(|&(x, w)| w * f(x)).sum();
    let mean = segment_mean(0.0.into(), 1.0.into(), |x| f(x.re).into());
    assert!((mean.re - by_rule).abs() < 1e-15);
    let mean = segment_mean(1.0.into(), 1.1.into(), |x| 1.0 / x);
    assert!((mean.re - 1.1_f64.ln() / 0.1).abs() < 1e-14);
}

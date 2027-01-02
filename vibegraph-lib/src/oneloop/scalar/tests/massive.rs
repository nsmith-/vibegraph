//! Triangles and boxes with massive propagators.

use num_complex::Complex64;

use super::{at_scale, relative};
use crate::oneloop::laurent::Laurent;
use crate::oneloop::scalar::four_point::PAIRS;
use crate::oneloop::testing::{gauss_legendre, permutations, worst_of};
use crate::oneloop::{ScalarIntegralError, ScalarIntegrals};

/// Invariants in the order of [`PAIRS`], of which a triangle has the first two
/// and the fifth.
type Point<const P: usize, const N: usize> = ([f64; P], [f64; N]);

/// A heavy quark's box below, between and above its thresholds, with up to four
/// off-shell legs, forward, and with four different masses. Every invariant that
/// exceeds its threshold does so by a few per cent at least.
const BOXES: [Point<6, 4>; 12] = [
    ([0.0, 0.0, 0.0, 0.52, 2.0, -0.7], [1.0; 4]),
    ([0.0, 0.0, 0.0, 0.52, 9.0, -3.0], [1.0; 4]),
    ([0.0, 0.0, 0.0, 0.52, -6.0, -3.0], [1.0; 4]),
    ([0.0, 0.0, 0.0, 9.0, 20.0, -4.0], [1.0; 4]),
    ([0.0, 0.0, 0.0, 9.0, 20.0, -1e-7], [1.0; 4]),
    ([0.0, -2.0, 0.0, 9.0, 20.0, -4.0], [1.0; 4]),
    ([0.0, 6.0, 0.0, 9.0, 30.0, -4.0], [1.0; 4]),
    ([5.0, 1.0, 0.0, 7.0, 30.0, -2.0], [1.0; 4]),
    ([0.5, 1.5, 5.5, 9.0, 30.0, -2.0], [1.0; 4]),
    ([0.0, 0.0, 0.0, 0.5, 2.5, -0.7], [1.0, 0.7, 1.4, 0.3]),
    ([1.0, 0.0, -2.0, 9.0, 20.0, -4.0], [1.0, 0.7, 1.4, 0.3]),
    ([8.0, 7.0, 0.4, 0.2, 25.0, -4.0], [0.4, 1.9, 0.6, 1.1]),
];

const TRIANGLES: [Point<3, 3>; 11] = [
    ([0.0, 0.0, 2.0], [1.0; 3]),
    ([0.0, 0.0, 20.0], [1.0; 3]),
    ([0.0, 0.52, 20.0], [1.0; 3]),
    ([9.0, 0.0, 20.0], [1.0; 3]),
    ([-3.0, 0.0, 20.0], [1.0; 3]),
    ([1.5, -3.0, 20.0], [1.0; 3]),
    ([6.0, 7.0, 40.0], [1.0; 3]),
    ([-3.0, -2.0, -4.0], [1.0; 3]),
    ([0.0, 0.5, 9.0], [1.0, 0.7, 1.4]),
    ([1.0, -2.0, 15.0], [1.0, 0.7, 1.4]),
    ([-3.0, -2.0, -4.0], [1.0, 0.7, 1.4]),
];

fn pair(j: usize, k: usize) -> usize {
    let pair = (j.min(k), j.max(k));
    PAIRS.iter().position(|&x| x == pair).unwrap()
}

/// The value and its bound.
type Bounded = (Complex64, f64);

fn finite_part(value: Result<(Laurent, Option<f64>), ScalarIntegralError>) -> Bounded {
    let (value, bound) = value.unwrap();
    assert_eq!(value, Laurent::constant(value.finite));
    (value.finite, bound.expect("a massive integral has a bound"))
}

fn triangle((p, m): Point<3, 3>) -> Bounded {
    finite_part(at_scale().c0_with_precision(p, m))
}

fn four_point((p, m): Point<6, 4>) -> Bounded {
    finite_part(at_scale().d0_with_precision(p, m))
}

fn determinant<const N: usize>(mut a: [[Complex64; N]; N]) -> Complex64 {
    let mut result = Complex64::ONE;
    for k in 0..N {
        let pivot = (k..N)
            .max_by(|&i, &j| a[i][k].norm().total_cmp(&a[j][k].norm()))
            .unwrap();
        if pivot != k {
            a.swap(pivot, k);
            result = -result;
        }
        result *= a[k][k];
        for i in k + 1..N {
            let factor = a[i][k] / a[k][k];
            for j in k..N {
                let above = a[k][j];
                a[i][j] -= factor * above;
            }
        }
    }
    result
}

/// `∫ d^{N−1}a F^{2−N}` over the simplex `Σa = 1`, with `F = ½ aᵀY a − i0`.
///
/// The simplex is deformed into the complex by
/// `a_j → a_j − iλ a_j (g_j − Σ_k a_k g_k)`, `g = Y a`. That keeps the sum and
/// every face, and changes `F` by `−iλ` times the variance of `g` under the
/// weights `a`, which is the side the `−i0` asks for. `E = N − 1`.
fn by_feynman_parameters<const N: usize, const E: usize>(
    y: [[f64; N]; N],
    lambda: f64,
    nodes: &[(f64, f64)],
) -> Complex64 {
    let count = nodes.len();
    (0..count.pow(E as u32))
        .map(|code| {
            // a_0 = 1 − u_1, a_1 = u_1 (1 − u_2), …, a_E = u_1 … u_E.
            let (mut a, mut rest, mut weight) = ([0.0; N], 1.0, 1.0);
            for e in 0..E {
                let (u, w) = nodes[(code / count.pow(e as u32)) % count];
                a[e] = rest * (1.0 - u);
                weight *= w * rest;
                rest *= u;
            }
            a[E] = rest;
            let g: [f64; N] = std::array::from_fn(|j| (0..N).map(|k| y[j][k] * a[k]).sum::<f64>());
            let mean: f64 = (0..N).map(|k| a[k] * g[k]).sum();
            let moved: [Complex64; N] =
                std::array::from_fn(|j| Complex64::new(a[j], -lambda * a[j] * (g[j] - mean)));
            // The derivatives with respect to a_1 … a_E, a_0 making up the sum.
            let jacobian: [[Complex64; E]; E] = std::array::from_fn(|r| {
                std::array::from_fn(|c| {
                    let (j, k) = (r + 1, c + 1);
                    let same = if j == k { 1.0 } else { 0.0 };
                    let slope =
                        same * (g[j] - mean) + a[j] * (y[j][k] - y[j][0] - 2.0 * (g[k] - g[0]));
                    Complex64::new(same, -lambda * slope)
                })
            });
            let mut f = Complex64::ZERO;
            for j in 0..N {
                for k in 0..N {
                    f += moved[j] * moved[k] * (0.5 * y[j][k]);
                }
            }
            determinant(jacobian) * weight / f.powi(E as i32 - 1)
        })
        .sum()
}

/// Every channel against numerical integration over Feynman parameters.
///
/// It shares nothing with the closed forms, nor with a library that the
/// reference table is from: it sees the overall sign and normalisation, a wrong
/// sheet, the sign of each absorptive part and a mass on the wrong propagator.
/// Blind to errors below the quadrature's: `1e-9` in the triangles, `1e-7` in
/// most boxes and `1e-4` in those with three cuts.
#[test]
fn massive_integrals_match_their_feynman_integrals() {
    let (fine, coarse) = (gauss_legendre(120), gauss_legendre(40));
    let mut worst = 0.0;
    let mut absorptive = 0;
    let mut check = |name: &str, tolerance: f64, ours: Complex64, numerical: Complex64| {
        let error = relative(ours, numerical);
        absorptive += usize::from(ours.im.abs() > 1e-3 * ours.norm());
        worst = worst_of([worst, error]);
        println!("{error:.1e} {name}: {ours} against {numerical}");
        assert!(error < tolerance, "{name}: {ours} against {numerical}");
    };
    for point @ (p, m) in TRIANGLES {
        let y: [[f64; 3]; 3] = std::array::from_fn(|j| {
            std::array::from_fn(|k| {
                let q = match (j.min(k), j.max(k)) {
                    (0, 1) => p[0],
                    (1, 2) => p[1],
                    (0, 2) => p[2],
                    _ => 0.0,
                };
                m[j] + m[k] - q
            })
        });
        let scale = p.iter().fold(1.0, |s: f64, q| s.max(q.abs()));
        let value = -by_feynman_parameters::<3, 2>(y, 2.0 / scale, &fine);
        check(&format!("C0{point:?}"), 1e-9, triangle(point).0, value);
    }
    for point @ (p, m) in BOXES {
        let y: [[f64; 4]; 4] = std::array::from_fn(|j| {
            std::array::from_fn(|k| {
                let q = if j == k { 0.0 } else { p[pair(j, k)] };
                m[j] + m[k] - q
            })
        });
        let scale = p.iter().fold(1.0, |s: f64, q| s.max(q.abs()));
        let value = by_feynman_parameters::<4, 3>(y, 3.0 / scale, &coarse);
        check(&format!("D0{point:?}"), 3e-4, four_point(point).0, value);
    }
    println!("worst {worst:.1e}, {absorptive} with an absorptive part");
    assert!(absorptive >= 12);
}

/// The integral does not depend on the order of its propagators, and neither
/// order is further off than its bound says.
///
/// The closed forms treat the propagators differently, so this sees most wrong
/// sheets and a mass on the wrong propagator. Blind to any symmetric error.
#[test]
fn every_ordering_of_massive_propagators_agrees() {
    let mut worst = 0.0;
    let mut check = |(a, of_a): Bounded, (b, of_b): Bounded, name: &str| {
        let error = relative(a, b);
        worst = worst_of([worst, error]);
        assert!(
            error < 1e-12 && error < of_a + of_b,
            "{name}: {a} ± {of_a:.1e} against {b} ± {of_b:.1e}"
        );
    };
    for point @ (p, m) in BOXES {
        for order in permutations(4) {
            let relabelled = (
                PAIRS.map(|(j, k)| p[pair(order[j], order[k])]),
                std::array::from_fn(|i| m[order[i]]),
            );
            check(
                four_point(relabelled),
                four_point(point),
                &format!("{relabelled:?}"),
            );
        }
    }
    for point @ (p, m) in TRIANGLES {
        // Invariant i is opposite to the propagator (i + 2) mod 3.
        for order in permutations(3) {
            let relabelled = (
                std::array::from_fn(|i| p[(order[(i + 2) % 3] + 1) % 3]),
                std::array::from_fn(|i| m[order[i]]),
            );
            check(
                triangle(relabelled),
                triangle(point),
                &format!("{relabelled:?}"),
            );
        }
    }
    println!("worst {worst:.1e}");
}

/// Masses `M² = 10^k` far above the invariants: `C_0` and `D_0` are
/// `−1/(2M²)` and `1/(6M⁴)` times `1 + Σp/(12M²)` and `1 + Σp/(10M²)`, up to
/// the next order.
///
/// Sees the normalisation and the cancellation of the leading terms of the
/// closed forms. Blind to everything that only a threshold shows.
#[test]
fn heavy_propagators_decouple() {
    for p in [
        [0.0, 0.0, 0.0, 0.5, 3.0, -1.0],
        [0.3, -0.4, 0.7, 0.5, 3.0, -1.0],
        [0.0; 6],
    ] {
        for k in 3..=10 {
            let m = 10.0_f64.powi(k);
            let sum: f64 = p.iter().sum();
            let (value, bound) = four_point((p, [m; 4]));
            let expected = (1.0 + sum / (10.0 * m)) / (6.0 * m * m);
            let error = relative(value, expected.into());
            assert!(error < 10.0 / (m * m) + bound, "D0 {p:?} at {m}: {error}");
            assert!(bound < 2e-13 * m, "D0 {p:?} at {m}: bound {bound}");
            let q = [p[3], 0.0, p[4]];
            let (value, bound) = triangle((q, [m; 3]));
            let expected = -(1.0 + (q[0] + q[2]) / (12.0 * m)) / (2.0 * m);
            let error = relative(value, expected.into());
            assert!(error < 10.0 / (m * m) + bound, "C0 {q:?} at {m}: {error}");
            assert!(bound < 1e-13);
        }
    }
}

/// The triangle with three off-shell legs at a vanishing mass is the massless
/// one, in all sign combinations that momenta have.
#[test]
fn light_triangles_approach_the_massless_one() {
    for p in [
        [0.7, 1.1, 4.9],
        [-0.7, 1.1, 2.9],
        [-0.7, -1.1, 2.9],
        [0.7, 2.9, -1.1],
        [0.7, 1.1, -2.9],
        [-0.7, -1.1, -2.9],
    ] {
        let massless = at_scale().c0(p, [0.0; 3]).map(|value| value.finite);
        let (massive, _) = triangle((p, [1e-10; 3]));
        let error = relative(massive, massless.unwrap());
        assert!(error < 1e-7, "{p:?}: {error}");
    }
}

/// On a threshold, and next to it on both sides, the integrals are continuous
/// with a square root: the sides of the infinitesimals have to survive where
/// the quantities that carry their signs are zero.
#[test]
fn thresholds_are_reached_from_both_sides() {
    let boxes: [[f64; 6]; 3] = [
        [0.0, 0.0, 0.0, 0.4, 4.0, -0.3],
        [0.0, -0.6, 0.0, 1.6, 4.0, -1.2],
        [0.0, 0.0, 0.0, 4.0, 9.0, -1.2],
    ];
    for p in boxes {
        let at = p.iter().position(|&q| q == 4.0).unwrap();
        let near = |shift: f64| {
            let mut p = p;
            p[at] *= 1.0 + shift;
            four_point((p, [1.0; 4])).0
        };
        let on = near(0.0);
        for shift in [1e-12, -1e-12] {
            let error = relative(near(shift), on);
            assert!(error < 1e-5, "{p:?}: {error:.1e} for {shift:e}");
        }
    }
    for p in [[0.0, 0.4, 4.0], [4.0, 0.0, 9.0], [0.3, -0.4, 4.0]] {
        let on = triangle((p, [1.0; 3])).0;
        for shift in [1e-12, -1e-12] {
            let moved = p.map(|q| if q == 4.0 { q * (1.0 + shift) } else { q });
            let error = relative(triangle((moved, [1.0; 3])).0, on);
            assert!(error < 1e-5, "{p:?}: {error:.1e} for {shift:e}");
        }
    }
}

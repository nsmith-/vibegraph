//! Five propagators.
//!
//! The coefficients of a pentagon are not unique, so nothing here looks at one: what is
//! compared is the integral of a numerator.

use super::*;
use crate::oneloop::scalar::ClosedForm;
use crate::phasespace::rambo_massive;

/// The massless pentagon of `k1 k2 → k3 k4 k5` at `√s = root_s`, its legs met in the order
/// `order`: legs 0 and 1 are the incoming ones, and those after them have the squared
/// masses `out`.
fn scattering_pentagon(
    root_s: f64,
    out: [f64; 3],
    order: [usize; 5],
    rng: &mut ChaCha8Rng,
) -> Point {
    let e = 0.5 * root_s;
    let mut legs = vec![[e, 0.0, 0.0, e], [e, 0.0, 0.0, -e]];
    let masses = out.map(f64::sqrt);
    legs.extend(
        rambo_massive(root_s, &masses, rng)
            .iter()
            .map(|p| [-p.e(), -p.px(), -p.py(), -p.pz()]),
    );
    pentagon_of(&legs, &[0.0, 0.0, out[0], out[1], out[2]], order)
}

/// The massless pentagon whose legs bring in the momenta `legs`, of squared masses
/// `squares`. A separation of one leg is its squared mass exactly.
fn pentagon_of(legs: &[[f64; 4]], squares: &[f64; 5], order: [usize; 5]) -> Point {
    let sum = |over: &[usize]| -> [f64; 4] {
        std::array::from_fn(|mu| over.iter().map(|&leg| legs[leg][mu]).sum())
    };
    let mut invariants = vec![vec![0.0; 5]; 5];
    for k in 0..5 {
        for j in 0..k {
            let (inside, outside) = (&order[j..k], [&order[..j], &order[k..]].concat());
            let fewer = if inside.len() <= 2 { inside } else { &outside };
            let p = match *fewer {
                [leg] => squares[leg],
                _ => dot(&sum(fewer), &sum(fewer)),
            };
            (invariants[j][k], invariants[k][j]) = (p, p);
        }
    }
    Point {
        masses: vec![0.0; 5],
        offsets: (0..5).map(|k| sum(&order[..k])).collect(),
        invariants,
    }
}

/// The orders of the legs that differ by more than a rotation or a reflection of the
/// loop: the incoming legs side by side, or one or two legs apart.
const ORDERS: [[usize; 5]; 4] = [
    [0, 1, 2, 3, 4],
    [0, 2, 1, 3, 4],
    [0, 3, 1, 2, 4],
    [2, 0, 3, 4, 1],
];

/// No leg off its light cone, one, and two: the pentagons of three partons, of a vector
/// boson with two partons and of two bosons with one.
const VIRTUALITIES: [[f64; 3]; 3] = [[0.0; 3], [1.3, 0.0, 0.0], [1.3, 0.8, 0.0]];

fn massless_pentagons() -> Vec<Point> {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_50);
    let mut points = vec![];
    for out in VIRTUALITIES {
        for order in ORDERS {
            points.push(scattering_pentagon(4.0, out, order, &mut rng));
        }
    }
    points
}

/// Propagators with five different masses, space-like separations of the same size and no
/// symmetry. The offsets of the last point span three dimensions only, so that the Gram
/// determinant of the four is zero and that of any three is not.
fn massive_pentagons() -> Vec<Point> {
    let offsets = [
        [
            [0.4, 1.6, 0.2, -0.3],
            [-0.3, 0.3, 1.7, 0.4],
            [0.2, -0.2, 0.3, 1.5],
            [-0.5, -0.9, -0.8, -0.7],
        ],
        [
            [-0.2, 0.7, -0.9, 0.4],
            [0.3, -0.8, 0.5, 1.0],
            [0.6, 1.2, 0.9, -0.7],
            [0.1, -1.0, -0.6, -0.9],
        ],
        [
            [0.0, 1.6, 0.2, -0.3],
            [0.0, 0.3, 1.7, 0.4],
            [0.0, -0.2, 0.3, 1.5],
            [0.0, -0.9, -0.8, -0.7],
        ],
    ];
    let masses = [
        [1.0, 1.7, 0.9, 2.3, 1.4],
        [0.9, 0.8, 1.9, 1.1, 1.3],
        [1.2, 1.7, 0.9, 1.5, 2.1],
    ];
    let points = offsets.iter().zip(&masses).map(|(p, masses)| {
        let offsets = [&[[0.0; 4]], &p[..]].concat();
        let between = |a: &[f64; 4], b: &[f64; 4]| dot(&difference(a, b), &difference(a, b));
        let invariants: Vec<Vec<f64>> = offsets
            .iter()
            .map(|a| offsets.iter().map(|b| between(a, b)).collect())
            .collect();
        assert!(invariants.iter().flatten().all(|&p| p <= 0.0));
        Point {
            masses: masses.to_vec(),
            offsets,
            invariants,
        }
    });
    points.collect()
}

/// What the identities with the offsets may miss beyond the bounds, relative to the
/// boxes: an offset is a sum of up to four momenta and does not have the invariants to
/// better than its rounding, which no bound on the reduction knows of.
const OFFSET_ROUNDING: f64 = 1e-12;

fn factors(rng: &mut ChaCha8Rng, count: usize) -> Vec<Linear> {
    (0..count).map(|_| Linear::random(rng)).collect()
}

/// The integral of `Π (a_i·q + b_i)` over five massive propagators, by Feynman parameters:
/// with `q = l − Σ x_k p_k`, and `l^μ l^ν → g^{μν} l²/D` for each pair of factors that
/// keep their `l`,
///
/// ```text
/// Σ_n (−1)^{5+n} 2^{−n} Γ(3−n) ∫ dS Δ^{n−3} Σ_pairings Π (a_i·a_j) Π β_k(x),
/// ```
///
/// `β` being a factor at `l = 0`. No tensor coefficient, Gram determinant or box enters.
/// Convergent for up to five factors.
fn by_feynman_parameters(point: &Point, factors: &[Linear], nodes: &[(f64, f64)]) -> Complex64 {
    /// Sums over the pairings of the factors from `at` on, by the number of pairs.
    fn pairings(
        factors: &[Linear],
        beta: &[Complex64],
        used: &mut Vec<bool>,
        product: Complex64,
        pairs: usize,
        sums: &mut [Complex64; 3],
    ) {
        let Some(i) = used.iter().position(|&u| !u) else {
            sums[pairs] += product;
            return;
        };
        used[i] = true;
        pairings(factors, beta, used, product * beta[i], pairs, sums);
        for j in i + 1..factors.len() {
            if !used[j] {
                used[j] = true;
                let paired = product * dot(&factors[i].a, &factors[j].a);
                pairings(factors, beta, used, paired, pairs + 1, sums);
                used[j] = false;
            }
        }
        used[i] = false;
    }
    let mut total = Complex64::ZERO;
    let mut used = vec![false; factors.len()];
    for &(u, wu) in nodes {
        for &(v, wv) in nodes {
            for &(w, ww) in nodes {
                for &(z, wz) in nodes {
                    let x = [
                        1.0 - u,
                        u * (1.0 - v),
                        u * v * (1.0 - w),
                        u * v * w * (1.0 - z),
                        u * v * w * z,
                    ];
                    let weight = wu * wv * ww * wz * u.powi(3) * v * v * w;
                    let mut delta = 0.0;
                    let mut centre = [0.0; 4];
                    for k in 0..5 {
                        delta += x[k] * point.masses[k];
                        for j in 0..k {
                            delta -= x[j] * x[k] * point.invariants[j][k];
                        }
                        for (c, p) in centre.iter_mut().zip(&point.offsets[k]) {
                            *c -= x[k] * p;
                        }
                    }
                    let beta: Vec<_> = factors.iter().map(|f| f.at(&centre)).collect();
                    let mut sums = [Complex64::ZERO; 3];
                    pairings(factors, &beta, &mut used, real(1.0), 0, &mut sums);
                    let [none, one, two] = sums;
                    total += (none * -2.0 / delta.powi(3) + one * 0.5 / (delta * delta)
                        - two * 0.25 / delta)
                        * weight;
                }
            }
        }
    }
    total
}

/// Finite pentagons of every rank against numerical integration: five massive lines, the
/// Gram determinant of the four offsets once zero.
///
/// The one test of the pentagon's absolute value that shares nothing with the boxes. It sees
/// a wrong weight, the missing `c_k/48` and an ultraviolet pole left behind. Blind to
/// infrared poles and to absorptive parts, which these points do not have.
#[test]
fn massive_pentagons_match_feynman_parameter_integration() {
    // Deviations measured: 3e-14 at rank zero to 2e-10 at rank five.
    const TOLERANCE: f64 = 1e-9;
    let quadrature = Quadrature::new(28);
    let nodes = gauss_legendre(24);
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_51);
    for (number, point) in massive_pentagons().iter().enumerate() {
        for rank in 0..=5 {
            let factors = factors(&mut rng, rank);
            let direct = by_feynman_parameters(point, &factors, &nodes);
            let reduced = point.integrate(&quadrature, &product(&factors));
            let error = deviation(reduced.value, Laurent::constant(direct)) / direct.norm();
            println!(
                "point {number} rank {rank}: {error:.1e}, bound {:.1e}",
                reduced.relative_error()
            );
            assert!(error < TOLERANCE, "point {number} rank {rank}: {error:e}");
        }
    }
}

/// `2 p_k·q` in the numerator is a difference of propagators, for each of the four offsets
/// and up to rank five. The four span the space, so together with the scalar integral
/// these identities fix the whole tensor.
///
/// Its right-hand side is made of boxes on their own momenta. Sees every
/// weight, the shift of the box without the first propagator and the `c_k/48`. Blind to an
/// error in the boxes.
#[test]
fn contracting_with_an_offset_cancels_a_propagator_of_a_pentagon() {
    let closed = ClosedForm::new(MU2);
    let quadrature = Quadrature::new(28);
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_52);
    let massless = massless_pentagons();
    let massive = massive_pentagons();
    let cases = (massless
        .iter()
        .map(|p| (p, &closed as &dyn ScalarIntegrals)))
    .chain(massive.iter().map(|p| (p, &quadrature as _)));
    let mut worst = [0.0_f64; 6];
    for (point, scalars) in cases {
        for k in 1..5 {
            for extra in 0..=4 {
                let factors = factors(&mut rng, extra);
                let doubled = Linear {
                    a: point.offsets[k].map(|component| 2.0 * component),
                    b: real(point.invariants[k][0] - point.masses[k] + point.masses[0]),
                };
                let left = point.integrate(scalars, &product(&[&factors[..], &[doubled]].concat()));
                let kept: Vec<_> = (0..5).filter(|&j| j != k).collect();
                let without_k = point.select(&kept).integrate(scalars, &product(&factors));
                let shifted: Vec<_> = factors
                    .iter()
                    .map(|f| f.shifted(&point.offsets[1]))
                    .collect();
                let without_0 = point
                    .select(&[1, 2, 3, 4])
                    .integrate(scalars, &product(&shifted));
                let right = without_k.value - without_0.value;
                let scale = magnitude(without_k.value).max(magnitude(without_0.value));
                let error = deviation(left.value, right);
                worst[extra + 1] = worst_of([worst[extra + 1], error / scale]);
                let bound = left.error + without_k.error + without_0.error;
                let slack = OFFSET_ROUNDING * scale;
                assert!(
                    error <= bound + slack,
                    "k {k} extra {extra}: {error:e} {bound:e}"
                );
            }
        }
    }
    println!("by rank: {}", worst.map(|w| format!("{w:.1e}")).join(" "));
    // Rounding, as the bounds say; it grows with the rank.
    let tolerances = [0.0, 1e-11, 1e-11, 1e-10, 1e-8, 1e-6];
    let within = |(worst, tolerance): (&f64, &f64)| worst <= tolerance;
    assert!(worst.iter().zip(&tolerances).all(within), "{worst:?}");
}

/// `q² − m_0²` in the numerator cancels the first propagator, and leaves no rational term
/// for a pentagon with up to three further powers of `q`: `∫ q̃² q^α q^β q^γ / (D_0 … D_4)`
/// converges.
///
/// Sees the metric tensors in the contraction and ties the scalar integral to the
/// tensors. Blind to an error in the boxes.
#[test]
fn cancelling_a_propagator_of_a_pentagon_leaves_no_rational_term() {
    let closed = ClosedForm::new(MU2);
    let quadrature = Quadrature::new(28);
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_53);
    let massless = massless_pentagons();
    let massive = massive_pentagons();
    let cases = (massless
        .iter()
        .map(|p| (p, &closed as &dyn ScalarIntegrals)))
    .chain(massive.iter().map(|p| (p, &quadrature as _)));
    let mut worst = [0.0_f64; 4];
    for (point, scalars) in cases {
        for (extra, worst) in worst.iter_mut().enumerate() {
            let factors = factors(&mut rng, extra);
            let numerator = times_inverse_propagator(&product(&factors), point.masses[0]);
            let left = point.integrate(scalars, &numerator);
            let shifted: Vec<_> = factors
                .iter()
                .map(|f| f.shifted(&point.offsets[1]))
                .collect();
            let right = point
                .select(&[1, 2, 3, 4])
                .integrate(scalars, &product(&shifted));
            *worst = worst_of([*worst, relative_deviation(left.value, right.value)]);
            assert!(deviation(left.value, right.value) <= left.error + right.error);
        }
    }
    println!(
        "by further powers: {}",
        worst.map(|w| format!("{w:.1e}")).join(" ")
    );
    let tolerances = [1e-11, 1e-10, 1e-9, 1e-5];
    let within = |(worst, tolerance): (&f64, &f64)| worst <= tolerance;
    assert!(worst.iter().zip(&tolerances).all(within), "{worst:?}");
}

/// The double poles of a pentagon are those of its soft lines: line `k` between two
/// light-like legs gives `N(−p_k) / (p_{k−1,k+1} p_{k,k+2} p_{k,k+3})`, a triangle's pole
/// over the two propagators that stay hard.
///
/// Uses nothing of the reduction. Blind to the rest of the series.
#[test]
fn the_double_poles_of_pentagons_are_soft_limits_of_the_numerator() {
    let closed = ClosedForm::new(MU2);
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_54);
    let mut worst = 0.0_f64;
    for point in massless_pentagons() {
        for rank in 0..=5 {
            let factors = factors(&mut rng, rank);
            let mut expected = Complex64::ZERO;
            let mut scale = 0.0;
            for k in 0..5 {
                let p = |i: usize, j: usize| point.invariants[(k + i) % 5][(k + j) % 5];
                if p(0, 1) == 0.0 && p(0, 4) == 0.0 {
                    let zero = point.offsets[k].map(|component| -component);
                    let numerator: Complex64 = factors.iter().map(|f| f.at(&zero)).product();
                    let term = numerator / (p(4, 1) * p(0, 2) * p(0, 3));
                    expected += term;
                    scale += term.norm();
                }
            }
            assert!(scale > 0.0);
            let integral = point.integrate(&closed, &product(&factors));
            let error = (integral.value.double_pole - expected).norm();
            worst = worst_of([worst, error / scale]);
        }
    }
    println!("double poles: {worst:.1e}");
    assert!(worst < 1e-7, "{worst:e}");
}

/// Every order of the five propagators, 120 of them, gives one integral: ten of them the
/// same boxes from other first propagators, the others other pentagon formulas on the
/// same boxes.
///
/// Sees an index misplaced in the reduction to boxes, and that the bounds cover the spread.
/// Blind to an error that treats all orders alike.
#[test]
fn renaming_the_propagators_of_a_pentagon_leaves_the_integral() {
    let (massive, ratio) =
        check_shift_covariance(&massive_pentagons()[..1], &Quadrature::new(28), 1e-7);
    println!("massive: {massive:.1e}, {ratio:.1e} of the bound");
    assert!(ratio < 1.0);
    // Every fifth, so that each number of off-shell legs is there.
    let points: Vec<_> = massless_pentagons().into_iter().step_by(5).collect();
    assert_eq!(points.len(), 3);
    let (massless, ratio) = check_shift_covariance(&points, &ClosedForm::new(MU2), 1e-6);
    println!("massless: {massless:.1e}, {ratio:.1e} of the bound");
    assert!(ratio < 1.0);
}

/// Five propagators whose matrix `Y` is singular are refused by name: here two of them are
/// the same.
#[test]
fn a_pentagon_with_a_singular_cayley_matrix_is_an_error() {
    let mut point = massive_pentagons().remove(0);
    let twice = point.select(&[0, 1, 2, 3, 3]);
    point = twice;
    let error = reduce(&Quadrature::new(4), 0.0, &point.propagators(), 0).unwrap_err();
    assert_eq!(error, TensorError::SingularCayley);
}

//! The scalar integrals here are test doubles: either Feynman-parameter
//! integrals done by quadrature, or closed forms for massless lines.

mod batch;
mod pentagon;
mod rotation;

use num_complex::Complex64;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::contraction::{contract, Numerator};
use super::reduction::{reduce, Propagators, TensorCoefficients, TensorError};
use super::{magnitude, Estimate};
use crate::helas::repr::lorentz::LorentzVector;
use crate::oneloop::laurent::Laurent;
use crate::oneloop::scalar::ClosedForm;
use crate::oneloop::testing::{gauss_legendre, permutations, worst_of};
use crate::oneloop::{ScalarIntegralError, ScalarIntegrals};

const MU2: f64 = 2.5;

fn real(x: f64) -> Complex64 {
    Complex64::new(x, 0.0)
}

fn series(double_pole: f64, single_pole: f64, finite: f64) -> Laurent {
    Laurent {
        double_pole: real(double_pole),
        single_pole: real(single_pole),
        finite: real(finite),
    }
}

/// The Minkowski product.
fn dot(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]
}

fn difference(a: &[f64; 4], b: &[f64; 4]) -> [f64; 4] {
    std::array::from_fn(|mu| a[mu] - b[mu])
}

/// One integral's kinematics, `offsets[0] = 0` included.
#[derive(Clone, Debug)]
struct Point {
    masses: Vec<f64>,
    offsets: Vec<[f64; 4]>,
    invariants: Vec<Vec<f64>>,
}

impl Point {
    /// Offsets `(0, r_k)` of zero energy, whose invariants `−|r_j − r_k|²` are
    /// all Euclidean, seen from a moving frame.
    fn euclidean(masses: &[f64], positions: &[[f64; 3]]) -> Point {
        let mut at_rest = vec![[0.0; 4]];
        at_rest.extend(positions.iter().map(|r| [0.0, r[0], r[1], r[2]]));
        at_rest.truncate(masses.len());
        let invariants = at_rest
            .iter()
            .map(|a| {
                let to = |b| difference(a, b);
                at_rest.iter().map(|b| dot(&to(b), &to(b))).collect()
            })
            .collect();
        let (gamma, boost) = (1.25, 0.75);
        let offsets = at_rest
            .iter()
            .map(|p| [boost * p[3], p[1], p[2], gamma * p[3]])
            .collect();
        Point {
            masses: masses.to_vec(),
            offsets,
            invariants,
        }
    }

    /// The massless box of `k1 k2 → k3 k4` at `s = 4E²`, with offsets `0`,
    /// `k1`, `k1 + k2`, `k1 + k2 − k3`: `s` in the `p20` channel, and
    /// `p31 = (k2 − k3)² = −y s`. The angle comes from `y = (1 + cos θ)/2`, so
    /// that near `y = 0` the momenta have the invariants to the last digits.
    fn massless_box(energy: f64, y: f64, phi: f64) -> Point {
        let (cos_theta, sin_theta) = (2.0 * y - 1.0, 2.0 * (y * (1.0 - y)).sqrt());
        let e = energy;
        let k3 = [
            e,
            e * sin_theta * phi.cos(),
            e * sin_theta * phi.sin(),
            e * cos_theta,
        ];
        let offsets = vec![
            [0.0; 4],
            [e, 0.0, 0.0, e],
            [2.0 * e, 0.0, 0.0, 0.0],
            difference(&[2.0 * e, 0.0, 0.0, 0.0], &k3),
        ];
        let s = 4.0 * e * e;
        let u = -y * s;
        let mut invariants = vec![vec![0.0; 4]; 4];
        (invariants[2][0], invariants[0][2]) = (s, s);
        (invariants[3][1], invariants[1][3]) = (u, u);
        Point {
            masses: vec![0.0; 4],
            offsets,
            invariants,
        }
    }

    fn count(&self) -> usize {
        self.masses.len()
    }

    /// The integral over the listed propagators, measured from the first.
    fn select(&self, order: &[usize]) -> Point {
        Point {
            masses: order.iter().map(|&k| self.masses[k]).collect(),
            offsets: order
                .iter()
                .map(|&k| difference(&self.offsets[k], &self.offsets[order[0]]))
                .collect(),
            invariants: order
                .iter()
                .map(|&j| order.iter().map(|&k| self.invariants[j][k]).collect())
                .collect(),
        }
    }

    fn propagators(&self) -> Propagators {
        let (m, p) = (&self.masses, &self.invariants);
        match self.count() {
            1 => Propagators::tadpole(m[0]),
            2 => Propagators::bubble(p[1][0], [m[0], m[1]]),
            3 => Propagators::triangle([p[1][0], p[2][1], p[2][0]], [m[0], m[1], m[2]]),
            4 => Propagators::quadrangle(
                [p[1][0], p[2][1], p[3][2], p[3][0], p[2][0], p[3][1]],
                [m[0], m[1], m[2], m[3]],
            ),
            _ => Propagators::pentagon(
                [
                    p[1][0], p[2][1], p[3][2], p[4][3], p[4][0], p[2][0], p[3][1], p[4][2],
                    p[3][0], p[4][1],
                ],
                [m[0], m[1], m[2], m[3], m[4]],
            ),
        }
    }

    fn reduce(&self, scalars: &dyn ScalarIntegrals, rank: usize) -> TensorCoefficients {
        reduce(scalars, SCALAR_PRECISION, &self.propagators(), rank).unwrap()
    }

    fn integrate(&self, scalars: &dyn ScalarIntegrals, numerator: &Numerator) -> Estimate {
        let offsets: Vec<_> = self.offsets[1..]
            .iter()
            .map(|p| LorentzVector::new(p[0], p[1], p[2], p[3]))
            .collect();
        contract(&self.reduce(scalars, numerator.rank()), &offsets, numerator)
    }
}

/// Accuracy of both doubles: a few units in the last place.
const SCALAR_PRECISION: f64 = 4e-15;

/// Tensor coefficients by quadrature over Feynman parameters.
///
/// Combining the propagators and shifting `q = l − Σ x_i p_i` gives
///
/// ```text
/// T_{0…0 i…j} = (−1)^{N+n+l} 2^{−n} Γ(N−n−2+ε)/r_Γ · ∫ dS x_i … x_j Δ (Δ/μ²)^{−ε} Δ^{1−N+n},
/// Δ = Σ x_k m_k² − Σ_{j<k} x_j x_k p_jk
/// ```
///
/// for `n` pairs `00` and `l` momentum indices, over the simplex `Σ x_k = 1`.
/// Nothing here solves a linear system or divides by a Gram determinant.
struct Quadrature {
    nodes: Vec<(f64, f64)>,
}

impl Quadrature {
    fn new(order: usize) -> Quadrature {
        Quadrature {
            nodes: gauss_legendre(order),
        }
    }

    fn coefficient(&self, point: &Point, indices: &[usize]) -> Laurent {
        let count = point.count();
        let pairs = indices.iter().filter(|&&i| i == 0).count() / 2;
        let momenta: Vec<usize> = indices.iter().copied().filter(|&i| i > 0).collect();
        // Γ(s + ε) Δ^{−s−ε} with s = N − n − 2, expanded after division by
        // r_Γ = Γ(1+ε)/(1 + O(ε²)): poles only for s ≤ 0.
        let order = count as i32 - pairs as i32 - 2;
        let integrand = |delta: f64| -> (f64, f64) {
            let log = (delta / MU2).ln();
            match order {
                2 => (0.0, 1.0 / (delta * delta)),
                1 => (0.0, 1.0 / delta),
                0 => (1.0, -log),
                -1 => (-delta, -delta * (1.0 - log)),
                -2 => (0.5 * delta * delta, 0.5 * delta * delta * (1.5 - log)),
                -3 => {
                    let cube = -delta * delta * delta / 6.0;
                    (cube, cube * (11.0 / 6.0 - log))
                }
                _ => unreachable!("no coefficient of rank four has order {order}"),
            }
        };
        let (mut pole, mut finite) = (0.0, 0.0);
        self.over_simplex(count, |x, weight| {
            let mut delta = 0.0;
            for k in 0..count {
                delta += x[k] * point.masses[k];
                for j in 0..k {
                    delta -= x[j] * x[k] * point.invariants[j][k];
                }
            }
            let weight = weight * momenta.iter().map(|&i| x[i]).product::<f64>();
            let (p, f) = integrand(delta);
            pole += weight * p;
            finite += weight * f;
        });
        let sign = if (count + pairs + momenta.len()).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        series(0.0, pole, finite) * (sign / (1 << pairs) as f64)
    }

    /// Calls `visit(x, weight)` over the simplex of `count` parameters.
    fn over_simplex(&self, count: usize, mut visit: impl FnMut([f64; 4], f64)) {
        match count {
            1 => visit([1.0, 0.0, 0.0, 0.0], 1.0),
            2 => {
                for &(u, wu) in &self.nodes {
                    visit([1.0 - u, u, 0.0, 0.0], wu);
                }
            }
            3 => {
                for &(u, wu) in &self.nodes {
                    for &(v, wv) in &self.nodes {
                        visit([1.0 - u, u * (1.0 - v), u * v, 0.0], wu * wv * u);
                    }
                }
            }
            _ => {
                for &(u, wu) in &self.nodes {
                    for &(v, wv) in &self.nodes {
                        for &(w, ww) in &self.nodes {
                            let x = [1.0 - u, u * (1.0 - v), u * v * (1.0 - w), u * v * w];
                            visit(x, wu * wv * ww * u * u * v);
                        }
                    }
                }
            }
        }
    }

    fn scalar(&self, masses: &[f64], invariants: &[(usize, usize, f64)]) -> Laurent {
        let count = masses.len();
        let mut point = Point {
            masses: masses.to_vec(),
            offsets: vec![[0.0; 4]; count],
            invariants: vec![vec![0.0; count]; count],
        };
        for &(j, k, p) in invariants {
            point.invariants[j][k] = p;
            point.invariants[k][j] = p;
        }
        self.coefficient(&point, &[])
    }
}

impl ScalarIntegrals for Quadrature {
    fn mu2(&self) -> f64 {
        MU2
    }

    fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
        Ok(self.scalar(&[m0], &[]))
    }

    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
        Ok(self.scalar(&[m0, m1], &[(1, 0, p10)]))
    }

    fn c0(&self, p: [f64; 3], masses: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
        Ok(self.scalar(&masses, &[(1, 0, p[0]), (2, 1, p[1]), (2, 0, p[2])]))
    }

    fn d0(&self, p: [f64; 6], masses: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
        let pairs = [(1, 0), (2, 1), (3, 2), (3, 0), (2, 0), (3, 1)];
        let invariants: Vec<_> = pairs.iter().zip(p).map(|(&(j, k), p)| (j, k, p)).collect();
        Ok(self.scalar(&masses, &invariants))
    }
}

/// Massless lines and light-like legs, from R. K. Ellis and G. Zanderighi,
/// JHEP 0802 (2008) 002 (arXiv:0712.1851): the massless bubble, "Triangle 1"
/// and "Box 1". Anything else is refused.
struct Massless;

/// `ln((−s − i0)/μ²)`.
fn log_of_minus(s: f64) -> Complex64 {
    let phase = if s > 0.0 { -std::f64::consts::PI } else { 0.0 };
    Complex64::new((s.abs() / MU2).ln(), phase)
}

/// `((−s − i0)/μ²)^{−ε}/ε²`.
fn double_pole_power(s: f64) -> Laurent {
    let log = log_of_minus(s);
    Laurent {
        double_pole: real(1.0),
        single_pole: -log,
        finite: log * log * 0.5,
    }
}

fn unsupported(integral: &'static str) -> ScalarIntegralError {
    ScalarIntegralError::Unsupported {
        integral,
        reason: "not one of the massless closed forms".into(),
    }
}

impl ScalarIntegrals for Massless {
    fn mu2(&self) -> f64 {
        MU2
    }

    fn a0(&self, _: f64) -> Result<Laurent, ScalarIntegralError> {
        Err(unsupported("A0"))
    }

    fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
        if p10 == 0.0 || m0 != 0.0 || m1 != 0.0 {
            return Err(unsupported("B0"));
        }
        Ok(Laurent {
            double_pole: Complex64::ZERO,
            single_pole: real(1.0),
            finite: real(2.0) - log_of_minus(p10),
        })
    }

    fn c0(&self, p: [f64; 3], masses: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
        let virtualities: Vec<f64> = p.into_iter().filter(|&p| p != 0.0).collect();
        match virtualities[..] {
            [s] if masses == [0.0; 3] => Ok(double_pole_power(s) * (1.0 / s)),
            _ => Err(unsupported("C0")),
        }
    }

    fn d0(&self, p: [f64; 6], masses: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
        let [p10, p21, p32, p30, p20, p31] = p;
        let channels: Vec<_> = [(p10, p32), (p21, p30), (p20, p31)]
            .into_iter()
            .filter(|&channel| channel != (0.0, 0.0))
            .collect();
        match channels[..] {
            [(s, t)] if s * t != 0.0 && masses == [0.0; 4] => {
                let ratio = log_of_minus(s) - log_of_minus(t);
                let pi2 = std::f64::consts::PI.powi(2);
                let bracket = (double_pole_power(s) + double_pole_power(t)) * 2.0
                    - Laurent::constant(ratio * ratio + pi2);
                Ok(bracket * (1.0 / (s * t)))
            }
            _ => Err(unsupported("D0")),
        }
    }
}

/// Every non-decreasing index list of length `degree` over `first ..= last`.
fn sorted_lists(degree: usize, first: usize, last: usize) -> Vec<Vec<usize>> {
    if degree == 0 {
        return vec![vec![]];
    }
    (first..=last)
        .flat_map(|head| {
            sorted_lists(degree - 1, head, last)
                .into_iter()
                .map(move |tail| [vec![head], tail].concat())
        })
        .collect()
}

/// The names of all coefficients of an `N`-point integral up to `rank`.
fn coefficient_names(count: usize, rank: usize) -> Vec<Vec<usize>> {
    (0..=rank)
        .flat_map(|degree| sorted_lists(degree, 0, count - 1))
        .filter(|name| name.iter().filter(|&&i| i == 0).count() % 2 == 0)
        .collect()
}

/// A factor `a·q + b` of a numerator, `a` with its index up.
#[derive(Clone, Copy, Debug)]
struct Linear {
    a: [f64; 4],
    b: Complex64,
}

impl Linear {
    fn random(rng: &mut ChaCha8Rng) -> Linear {
        Linear {
            a: std::array::from_fn(|_| rng.random_range(-1.0..1.0)),
            b: Complex64::new(rng.random_range(-1.0..1.0), rng.random_range(-1.0..1.0)),
        }
    }

    /// The factor as a function of `q' = q + p`.
    fn shifted(&self, p: &[f64; 4]) -> Linear {
        Linear {
            a: self.a,
            b: self.b - dot(&self.a, p),
        }
    }

    fn at(&self, q: &[f64; 4]) -> Complex64 {
        self.b + dot(&self.a, q)
    }
}

/// The product of the factors.
fn product(factors: &[Linear]) -> Numerator {
    let mut result = Numerator::zero(0);
    *result.coefficient_mut(&[]) = real(1.0);
    for factor in factors {
        let mut next = Numerator::zero(result.rank() + 1);
        for degree in 0..=result.rank() {
            for monomial in sorted_lists(degree, 0, 3) {
                let coefficient = result.coefficient(&monomial);
                *next.coefficient_mut(&monomial) += coefficient * factor.b;
                for mu in 0..4 {
                    let lowered = if mu == 0 { factor.a[0] } else { -factor.a[mu] };
                    let raised = [monomial.clone(), vec![mu]].concat();
                    *next.coefficient_mut(&raised) += coefficient * lowered;
                }
            }
        }
        result = next;
    }
    result
}

/// `(q² − m²) · numerator`, `q²` the four-dimensional square.
fn times_inverse_propagator(numerator: &Numerator, m: f64) -> Numerator {
    let mut result = Numerator::zero(numerator.rank() + 2);
    for degree in 0..=numerator.rank() {
        for monomial in sorted_lists(degree, 0, 3) {
            let coefficient = numerator.coefficient(&monomial);
            *result.coefficient_mut(&monomial) -= coefficient * m;
            for mu in 0..4 {
                let sign = if mu == 0 { 1.0 } else { -1.0 };
                let raised = [monomial.clone(), vec![mu, mu]].concat();
                *result.coefficient_mut(&raised) += coefficient * sign;
            }
        }
    }
    result
}

fn deviation(a: Laurent, b: Laurent) -> f64 {
    magnitude(a - b)
}

fn relative_deviation(a: Laurent, b: Laurent) -> f64 {
    deviation(a, b) / magnitude(b)
}

/// Offsets and masses of the same size, with no symmetry and every Gram
/// determinant far from zero.
fn generic_points(count: usize) -> Vec<Point> {
    let positions = [
        [[1.6, 0.2, -0.3], [0.3, 1.7, 0.4], [-0.2, 0.3, 1.5]],
        [[0.7, -0.9, 0.4], [-0.8, 0.5, 1.0], [1.2, 0.9, -0.7]],
        [[2.1, 0.3, 0.2], [0.5, -1.1, 0.8], [0.4, 0.6, 1.9]],
    ];
    let masses = [
        [1.0, 1.7, 0.6, 2.3],
        [0.9, 0.8, 1.9, 1.1],
        [2.8, 1.3, 1.5, 0.7],
    ];
    positions
        .iter()
        .zip(&masses)
        .map(|(r, m)| Point::euclidean(&m[..count], r))
        .collect()
}

/// The quadrature is exact for polynomials of degree `2·order − 1`; a wrong
/// weight or a node off the Legendre zeros would show at once.
#[test]
fn quadrature_integrates_polynomials() {
    let nodes = gauss_legendre(24);
    for degree in 0..48 {
        let integral: f64 = nodes.iter().map(|&(x, w)| w * x.powi(degree)).sum();
        let exact = 1.0 / (degree + 1) as f64;
        assert!((integral - exact).abs() < 1e-14, "degree {degree}");
    }
}

/// Every coefficient up to rank `N ≤ 4` against direct integration over
/// Feynman parameters, rational terms included. This sees any error in the
/// recursion, in the index bookkeeping of the lower-point integrals and in the
/// expansion of the `D`-dependent factors.
///
/// It cannot see the metric's sign or symmetry factors in the assembly (no
/// momentum enters), nor infrared poles (every mass is non-zero), nor an error
/// common to the scalar integrals and the tensor coefficients of the
/// quadrature, which share one formula.
#[test]
fn coefficients_match_feynman_parameter_integration() {
    // The largest deviations measured are 3e-14, 4e-13, 5e-12 and 1e-10 at
    // ranks one to four: the scalar integrals' last digits, magnified by the
    // inverse Gram matrix once per rank.
    const TOLERANCE: [f64; 5] = [1e-14, 1e-12, 1e-11, 1e-10, 1e-9];
    let quadrature = Quadrature::new(28);
    for count in 1..=4 {
        let points = generic_points(count);
        let reduced: Vec<_> = points
            .iter()
            .map(|point| point.reduce(&quadrature, count))
            .collect();
        for name in coefficient_names(count, count) {
            let mut worst = 0.0_f64;
            for (point, reduced) in points.iter().zip(&reduced) {
                let direct = quadrature.coefficient(point, &name);
                worst = worst_of([worst, relative_deviation(reduced.get(&name).value, direct)]);
            }
            println!("N={count} {name:?}: {worst:.1e}");
            assert!(
                worst < TOLERANCE[name.len()],
                "N={count} {name:?}: {worst:e}"
            );
        }
    }
}

/// The ultraviolet poles against the closed forms of Denner and Dittmaier's
/// appendix "UV-divergent parts of tensor integrals", which lists
/// `(D − 4) T = −2 × pole`, and zero for every coefficient it does not list.
/// Blind to the finite parts.
#[test]
fn ultraviolet_poles_match_the_closed_forms() {
    let quadrature = Quadrature::new(28);
    for count in 1..=4 {
        for point in generic_points(count) {
            let reduced = point.reduce(&quadrature, count);
            let m = |k: usize| point.masses[k];
            let p = |j: usize, k: usize| point.invariants[j][k];
            for name in coefficient_names(count, count) {
                let times_d_minus_4 = match (count, &name[..]) {
                    (1, []) => -2.0 * m(0),
                    (2, []) => -2.0,
                    (2, [1]) => 1.0,
                    (2, [0, 0]) => (p(1, 0) - 3.0 * m(0) - 3.0 * m(1)) / 6.0,
                    (2, [1, 1]) => -2.0 / 3.0,
                    (3, [0, 0]) => -0.5,
                    (3, [0, 0, _]) => 1.0 / 6.0,
                    (4, [0, 0, 0, 0]) => -1.0 / 12.0,
                    _ => 0.0,
                };
                let estimate = reduced.get(&name);
                let error = (estimate.value.single_pole - real(-0.5 * times_d_minus_4)).norm();
                assert!(
                    error <= 1e-12 * magnitude(estimate.value).max(1.0),
                    "N={count} {name:?}: {error:e}"
                );
                assert_eq!(estimate.value.double_pole, Complex64::ZERO);
            }
        }
    }
}

/// A light-like momentum makes the Gram "matrix" of a bubble zero, and the
/// bubble is then not reduced but taken from a closed form. Against the
/// quadrature for equal, nearly equal and very different masses, on both sides
/// of the switch between the form's two representations.
#[test]
fn light_like_bubbles_match_feynman_parameter_integration() {
    let quadrature = Quadrature::new(40);
    let mut worst = 0.0_f64;
    for (m0, m1) in [
        (1.3, 1.3),
        (1.3, 1.3 + 1e-9),
        (1.3, 1.25),
        (1.0, 1.99),
        (1.0, 2.01),
        (1.0, 0.51),
        (1.0, 0.49),
        (0.7, 4.0),
        (4.0, 0.7),
    ] {
        let point = Point {
            masses: vec![m0, m1],
            offsets: vec![[0.0; 4], [1.0, 0.0, 0.0, 1.0]],
            invariants: vec![vec![0.0; 2]; 2],
        };
        let reduced = point.reduce(&quadrature, 2);
        for name in coefficient_names(2, 2) {
            let direct = quadrature.coefficient(&point, &name);
            worst = worst_of([worst, relative_deviation(reduced.get(&name).value, direct)]);
        }
    }
    println!("light-like bubbles: {worst:.1e}");
    assert!(worst < 1e-13, "{worst:e}");
}

/// One massless line at `p_1² = 0`, in closed form: `∫(−x)ⁿ {1/ε + ln(μ²/(m² x))}`
/// and its mirror image. The quadrature converges
/// too slowly at the logarithm's endpoint to serve here.
#[test]
fn light_like_bubbles_with_one_massless_line() {
    struct OneMass;
    impl ScalarIntegrals for OneMass {
        fn mu2(&self) -> f64 {
            MU2
        }
        fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
            let finite = if m0 == 0.0 {
                0.0
            } else {
                m0 * (1.0 + (MU2 / m0).ln())
            };
            Ok(series(0.0, m0, finite))
        }
        fn b0(&self, _: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
            Ok(series(0.0, 1.0, 1.0 + (MU2 / (m0 + m1)).ln()))
        }
        fn c0(&self, _: [f64; 3], _: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
            Err(unsupported("C0"))
        }
        fn d0(&self, _: [f64; 6], _: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
            Err(unsupported("D0"))
        }
    }
    let m = 1.7;
    let log = (MU2 / m).ln();
    // ∫ xⁿ ln x = −1/(n+1)², ∫ x ln(1−x) = −3/4, ∫ x² ln(1−x) = −11/18.
    for (masses, b1, b11) in [
        ([0.0, m], -0.5 * log - 0.25, log / 3.0 + 1.0 / 9.0),
        ([m, 0.0], -0.5 * log - 0.75, log / 3.0 + 11.0 / 18.0),
    ] {
        let propagators = Propagators::bubble(0.0, masses);
        let reduced = reduce(&OneMass, 0.0, &propagators, 2).unwrap();
        assert!(deviation(reduced.get(&[1]).value, series(0.0, -0.5, b1)) < 1e-14);
        assert!(deviation(reduced.get(&[1, 1]).value, series(0.0, 1.0 / 3.0, b11)) < 1e-14);
        // ½∫ m²x (1/ε + 1 + ln(μ²/(m²x))), the same for either line.
        let b00 = series(0.0, m / 4.0, m / 4.0 * (log + 1.5));
        assert!(deviation(reduced.get(&[0, 0]).value, b00) < 1e-14);
    }
}

/// A series with a coefficient that is no number has no finite error, whatever the size of
/// its other coefficients.
#[test]
fn a_value_that_is_no_number_has_no_error_bound() {
    for part in 0..3 {
        let mut parts = [1.0; 3];
        parts[part] = f64::NAN;
        let value = series(parts[0], parts[1], parts[2]);
        assert!(Estimate::with_precision(value, 1e-13).error.is_nan());
        assert!(Estimate {
            value,
            error: 1e-13
        }
        .relative_error()
        .is_nan());
    }
    let whole = Estimate::with_precision(series(1.0, -4.0, 2.0), 1e-13);
    assert_eq!((whole.error, whole.relative_error()), (4e-13, 1e-13));
}

/// Renaming the propagators changes neither the integral nor, up to the shift
/// `q → q + p_k` to the new first propagator, the numerator. Every ordering
/// must give one value, for random numerators of full rank.
///
/// Sees the multiplicity and order of the momenta in the contraction, and any
/// index misplaced in the reduction. Blind to an error that treats all
/// orderings alike: a wrong rational term, and everything about the metric
/// tensor in the contraction, its sign and symmetry factors included, because
/// the shift leaves it alone. [`check_cancelled_propagator`] sees those.
fn check_shift_covariance(
    points: &[Point],
    scalars: &dyn ScalarIntegrals,
    tolerance: f64,
) -> (f64, f64) {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_1);
    let (mut worst, mut worst_ratio) = (0.0_f64, 0.0_f64);
    for point in points {
        let count = point.count();
        let factors: Vec<_> = (0..count).map(|_| Linear::random(&mut rng)).collect();
        let reference = point.integrate(scalars, &product(&factors));
        for order in permutations(count) {
            let base = &point.offsets[order[0]];
            let shifted: Vec<_> = factors.iter().map(|f| f.shifted(base)).collect();
            let renamed = point.select(&order).integrate(scalars, &product(&shifted));
            let error = deviation(renamed.value, reference.value);
            worst = worst_of([worst, error / magnitude(reference.value)]);
            worst_ratio = worst_of([worst_ratio, error / (renamed.error + reference.error)]);
            assert!(
                error < tolerance * magnitude(reference.value),
                "N={count} {order:?}: {error:e}"
            );
        }
    }
    (worst, worst_ratio)
}

#[test]
fn renaming_massive_propagators_leaves_the_integral() {
    let quadrature = Quadrature::new(28);
    for count in 1..=4 {
        let (worst, ratio) = check_shift_covariance(&generic_points(count), &quadrature, 3e-11);
        println!("N={count}: {worst:.1e}, {ratio:.1e} of the bound");
        assert!(ratio < 1.0);
    }
}

fn massless_boxes() -> Vec<Point> {
    vec![
        Point::massless_box(1.0, 0.65, 0.4),
        Point::massless_box(2.7, 0.225, 2.1),
        Point::massless_box(0.6, 0.9, -1.3),
    ]
}

/// As for the massive integrals, with double and single infrared poles and
/// absorptive parts (`s > 0`).
#[test]
fn renaming_massless_propagators_leaves_the_integral() {
    let (worst, ratio) = check_shift_covariance(&massless_boxes(), &Massless, 3e-12);
    println!("massless box: {worst:.1e}, {ratio:.1e} of the bound");
    assert!(ratio < 1.0);
}

/// Toward either beam the massless box's Gram determinant,
/// `2stu`, and those of its triangles vanish. No independent value is at hand,
/// so the spread between the 24 orderings stands for the error, and the bounds
/// must cover it. Blind to an error common to all orderings, such as that of
/// the scalar integrals.
#[test]
fn the_error_bound_covers_the_massless_box_near_the_beam() {
    let mut largest = 0.0_f64;
    for exponent in 1..=5 {
        let distance = 10f64.powi(-exponent);
        for y in [distance, 1.0 - distance] {
            let point = Point::massless_box(1.0, y, 0.4);
            let (spread, ratio) = check_shift_covariance(&[point], &Massless, f64::INFINITY);
            println!("y = {y}: spread {spread:.1e}, {ratio:.1e} of the bound");
            largest = worst_of([largest, ratio]);
        }
    }
    assert!(largest > 0.0 && largest < 1.0, "{largest:e}");
}

/// A numerator containing `q² − m_0²` cancels a propagator:
///
/// `∫ (q² − m_0²) L / (D_0 … ) = ∫ L / (D_1 …) − ∫ q̃² L / (D_0 …)`,
///
/// where `q²` is four-dimensional and `q̃²` the square of the remaining
/// components, whose integrals are pure numbers: P. Draggiotis, M. V. Garzelli,
/// C. G. Papadopoulos and R. Pittau, JHEP 0904 (2009) 072 (arXiv:0903.0356),
/// eqs. `2int`, `3int` and `4int`, give
///
/// ```text
/// ∫ q̃²/(D_0 D_1)               = −½ (m_0² + m_1² − p_1²/3)
/// ∫ q̃²/(D_0 D_1 D_2)           = −½
/// ∫ q̃² q_μ/(D_0 D_1 D_2)       = (p_1 + p_2)_μ / 6
/// ∫ q̃² q_μ q_ν/(D_0 D_1 D_2 D_3) = −g_μν / 12
/// ```
///
/// and zero for a box with fewer powers of `q`. Sees every rational term and
/// the contraction's metric tensor. Blind to an error shared by the integral and its
/// own lower-point integrals.
fn check_cancelled_propagator(point: &Point, scalars: &dyn ScalarIntegrals) -> f64 {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_2);
    let count = point.count();
    let mut worst = 0.0_f64;
    for extra in 0..=count - 2 {
        let factors: Vec<_> = (0..extra).map(|_| Linear::random(&mut rng)).collect();
        let with_propagator = times_inverse_propagator(&product(&factors), point.masses[0]);
        let left = point.integrate(scalars, &with_propagator).value;

        let shifted: Vec<_> = factors
            .iter()
            .map(|f| f.shifted(&point.offsets[1]))
            .collect();
        let rest: Vec<_> = (1..count).collect();
        let lower = point.select(&rest).integrate(scalars, &product(&shifted));
        let constant: Complex64 = factors.iter().map(|f| f.b).product();
        let rational = match (count, extra) {
            (2, 0) => {
                let masses = point.masses[0] + point.masses[1];
                real(-0.5 * (masses - point.invariants[1][0] / 3.0))
            }
            (3, 0) => real(-0.5),
            (3, 1) => {
                let sum: [f64; 4] =
                    std::array::from_fn(|mu| point.offsets[1][mu] + point.offsets[2][mu]);
                -0.5 * constant + dot(&factors[0].a, &sum) / 6.0
            }
            (4, 2) => real(-dot(&factors[0].a, &factors[1].a) / 12.0),
            _ => Complex64::ZERO,
        };
        let right = lower.value - Laurent::constant(rational);
        worst = worst_of([worst, relative_deviation(left, right)]);
    }
    worst
}

#[test]
fn cancelling_a_massive_propagator_leaves_the_rational_term() {
    let quadrature = Quadrature::new(28);
    for count in 2..=4 {
        for point in generic_points(count) {
            let worst = check_cancelled_propagator(&point, &quadrature);
            println!("N={count}: {worst:.1e}");
            assert!(worst < 1e-12, "N={count}: {worst:e}");
        }
    }
}

/// The same with infrared poles, on the massless box and the triangles and
/// bubbles it contains, starting from each propagator in turn.
#[test]
fn cancelling_a_massless_propagator_leaves_the_rational_term() {
    for point in massless_boxes() {
        for order in permutations(4) {
            for (count, tolerance) in [(3, 1e-12), (4, 1e-11)] {
                let part = point.select(&order[..count]);
                let worst = check_cancelled_propagator(&part, &Massless);
                assert!(worst < tolerance, "{:?}: {worst:e}", &order[..count]);
            }
        }
        // The bubble in the `s` channel has a rational term too.
        assert!(check_cancelled_propagator(&point.select(&[0, 2]), &Massless) < 1e-13);
    }
}

/// `2 p_k·q` in the numerator is a difference of propagators, with no rational
/// term. Its right-hand side is made of lower-point integrals that were
/// themselves reduced on other momenta. Blind to an error in those.
#[test]
fn contracting_with_an_offset_cancels_massless_propagators() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_3);
    let mut worst = 0.0_f64;
    for point in massless_boxes() {
        for k in 1..4 {
            for extra in 0..=3 {
                let factors: Vec<_> = (0..extra).map(|_| Linear::random(&mut rng)).collect();
                let p = point.offsets[k];
                let doubled = Linear {
                    a: p.map(|component| 2.0 * component),
                    b: real(point.invariants[k][0]),
                };
                let left =
                    point.integrate(&Massless, &product(&[&factors[..], &[doubled]].concat()));

                let kept: Vec<_> = (0..4).filter(|&j| j != k).collect();
                let without_k = point.select(&kept).integrate(&Massless, &product(&factors));
                let shifted: Vec<_> = factors
                    .iter()
                    .map(|f| f.shifted(&point.offsets[1]))
                    .collect();
                let without_0 = point
                    .select(&[1, 2, 3])
                    .integrate(&Massless, &product(&shifted));
                let right = without_k.value - without_0.value;
                let scale = magnitude(without_k.value).max(magnitude(without_0.value));
                worst = worst_of([worst, deviation(left.value, right) / scale]);
            }
        }
    }
    println!("momentum contraction: {worst:.1e}");
    assert!(worst < 1e-11, "{worst:e}");
}

/// Double poles come only from a line that is soft between two light-like
/// legs, where the numerator takes its value at that line's zero, `q = −p_k`:
/// for the massless box
///
/// `[1/ε²] ∫ N(q)/(D_0 D_1 D_2 D_3) = Σ_k N(−p_k) / (s t)`,
///
/// so `D_i` has the double pole `−1/(st)`. For the triangle with one virtual
/// leg only the line opposite to that leg can be soft. Holds for every rank,
/// and uses no scalar integral but its double pole. Blind to the rest of the
/// series.
#[test]
fn double_poles_are_soft_limits_of_the_numerator() {
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_4);
    let mut worst = 0.0_f64;
    for point in massless_boxes() {
        let (s, t) = (point.invariants[2][0], point.invariants[3][1]);
        let reduced = point.reduce(&Massless, 1);
        for i in 1..4 {
            let double_pole = reduced.get(&[i]).value.double_pole;
            assert!((double_pole * s * t + 1.0).norm() < 1e-12);
        }
        let triangle = point.select(&[0, 1, 2]);
        for (point, soft, residue) in [
            (&point, &[0, 1, 2, 3][..], 1.0 / (s * t)),
            (&triangle, &[1][..], 1.0 / s),
        ] {
            for rank in 0..=point.count() {
                let factors: Vec<_> = (0..rank).map(|_| Linear::random(&mut rng)).collect();
                let terms: Vec<Complex64> = soft
                    .iter()
                    .map(|&k| {
                        let zero = point.offsets[k].map(|component| -component);
                        factors.iter().map(|f| f.at(&zero)).product::<Complex64>() * residue
                    })
                    .collect();
                let expected: Complex64 = terms.iter().sum();
                let scale: f64 = terms.iter().map(|term| term.norm()).sum();
                let integral = point.integrate(&Massless, &product(&factors));
                worst = worst_of([
                    worst,
                    (integral.value.double_pole - expected).norm() / scale,
                ]);
            }
        }
    }
    println!("double poles: {worst:.1e}");
    assert!(worst < 1e-11, "{worst:e}");
}

/// `C_00 = ¼(B_0(s) + 1)` for the triangle with two light-like legs: the `¼`
/// is the ultraviolet pole of the bubble times the `O(ε)` part of `1/(D − 2)`.
#[test]
fn massless_triangle_has_its_rational_term() {
    for s in [3.1, -1.7] {
        let propagators = Propagators::triangle([0.0, 0.0, s], [0.0; 3]);
        let reduced = reduce(&Massless, SCALAR_PRECISION, &propagators, 2).unwrap();
        let expected = Laurent {
            double_pole: Complex64::ZERO,
            single_pole: real(0.25),
            finite: (real(3.0) - log_of_minus(s)) * 0.25,
        };
        assert!(deviation(reduced.get(&[0, 0]).value, expected) < 1e-14);
    }
}

/// Moves the third offset into the plane of the first two and compares the
/// error against the quadrature with the bound, coefficient by coefficient.
///
/// The quadrature has no Gram determinant to divide by, and it reads the same
/// rounded invariants as the reduction, so the difference is the reduction's
/// own error. Fails if the bound leaves out a source of error that the small
/// determinant amplifies. Blind to errors below the quadrature's own, which is
/// why only differences above that floor are judged.
#[test]
fn the_error_bound_covers_the_loss_near_a_vanishing_gram_determinant() {
    const FLOOR: f64 = 1e-13;
    let quadrature = Quadrature::new(28);
    let mut largest_ratio = 0.0_f64;
    for masses in [[1.0, 1.7, 0.6, 2.3], [2.8, 1.3, 1.5, 0.7]] {
        println!("height rank: worst error, worst bound, error/bound");
        for step in 0..=8 {
            let height = 10f64.powf(-0.5 * step as f64);
            let (p1, p2) = ([1.1, 0.2, -0.3], [0.4, 1.3, 0.5]);
            // The normal of the plane of p1 and p2, not normalised.
            let normal = [0.49, -0.67, 1.35];
            let p3: [f64; 3] =
                std::array::from_fn(|i| 0.7 * p1[i] + 0.6 * p2[i] + height * normal[i]);
            let point = Point::euclidean(&masses, &[p1, p2, p3]);
            let reduced = point.reduce(&quadrature, 4);
            for rank in 1..=4 {
                let (mut error, mut bound, mut ratio) = (0.0_f64, 0.0_f64, 0.0_f64);
                for name in coefficient_names(4, 4) {
                    if name.len() != rank {
                        continue;
                    }
                    let estimate = reduced.get(&name);
                    let direct = quadrature.coefficient(&point, &name);
                    let difference = deviation(estimate.value, direct);
                    let scale = magnitude(direct);
                    error = worst_of([error, difference / scale]);
                    bound = worst_of([bound, estimate.error / scale]);
                    if difference > FLOOR * scale {
                        ratio = worst_of([ratio, difference / estimate.error]);
                    }
                }
                println!("{height:.1e}  rank {rank}: {error:.1e} {bound:.1e} {ratio:.1e}");
                largest_ratio = worst_of([largest_ratio, ratio]);
            }
        }
    }
    println!("largest error/bound: {largest_ratio:.2e}");
    assert!(largest_ratio > 0.0, "no error rose above the floor");
    assert!(largest_ratio < 1.0, "{largest_ratio:e}");
}

/// Scalar integrals wrong by a known relative amount, declared as such, stay
/// inside the bound; the same errors, not declared, do not. Sees a bound that
/// drops the input's error on the way.
#[test]
fn the_error_bound_covers_inaccurate_scalar_integrals() {
    struct Perturbed(Quadrature, f64);
    impl Perturbed {
        fn off(&self, value: Laurent, sign: f64) -> Laurent {
            value * (1.0 + sign * self.1)
        }
    }
    impl ScalarIntegrals for Perturbed {
        fn mu2(&self) -> f64 {
            MU2
        }
        fn a0(&self, m0: f64) -> Result<Laurent, ScalarIntegralError> {
            Ok(self.off(self.0.a0(m0)?, 1.0))
        }
        fn b0(&self, p10: f64, m0: f64, m1: f64) -> Result<Laurent, ScalarIntegralError> {
            Ok(self.off(self.0.b0(p10, m0, m1)?, -1.0))
        }
        fn c0(&self, p: [f64; 3], m: [f64; 3]) -> Result<Laurent, ScalarIntegralError> {
            Ok(self.off(self.0.c0(p, m)?, 1.0))
        }
        fn d0(&self, p: [f64; 6], m: [f64; 4]) -> Result<Laurent, ScalarIntegralError> {
            Ok(self.off(self.0.d0(p, m)?, -1.0))
        }
    }
    const OFFSET: f64 = 1e-8;
    let scalars = Perturbed(Quadrature::new(28), OFFSET);
    let mut undeclared_ratio = f64::INFINITY;
    for point in generic_points(4) {
        let exact = point.reduce(&scalars.0, 4);
        let declared = reduce(&scalars, OFFSET, &point.propagators(), 4).unwrap();
        let undeclared = point.reduce(&scalars, 4);
        let (mut largest, mut smallest) = (0.0_f64, f64::INFINITY);
        for name in coefficient_names(4, 4) {
            let error = deviation(declared.get(&name).value, exact.get(&name).value);
            largest = worst_of([largest, error / declared.get(&name).error]);
            smallest = smallest.min(error / undeclared.get(&name).error);
        }
        println!("error/bound {largest:.1e}, undeclared at least {smallest:.1e}");
        assert!(largest <= 1.0 + 1e-6, "{largest:e}");
        undeclared_ratio = undeclared_ratio.min(smallest);
    }
    assert!(undeclared_ratio > 1.0);
}

/// Linearly dependent offsets have no reduction, at the top or in a
/// lower-point integral on the way, and a refused scalar integral is passed on.
#[test]
fn integrals_without_a_reduction_are_errors() {
    let quadrature = Quadrature::new(4);
    let twice = Point::euclidean(&[1.0; 3], &[[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]);
    assert_eq!(
        reduce(&quadrature, 0.0, &twice.propagators(), 1),
        Err(TensorError::SingularGram {
            propagators: vec![0, 1, 2]
        })
    );
    let nested = Point::euclidean(
        &[1.0; 4],
        &[[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
    );
    assert_eq!(
        reduce(&quadrature, 0.0, &nested.propagators(), 2),
        Err(TensorError::SingularGram {
            propagators: vec![0, 2, 3]
        })
    );
    assert_eq!(
        reduce(&quadrature, 0.0, &Propagators::tadpole(1.0), 2),
        Err(TensorError::RankTooHigh {
            rank: 2,
            propagators: 1
        })
    );
    let massive = Propagators::bubble(1.0, [1.0, 1.0]);
    assert_eq!(
        reduce(&Massless, 0.0, &massive, 0),
        Err(TensorError::Scalar(unsupported("B0")))
    );
}

/// The bound that comes with a scalar integral is the one the reduction starts
/// from, not the accuracy stated for all of them.
///
/// The masses are far above the invariants, where the scalar box loses digits.
/// Blind to whether the bound is right.
#[test]
fn the_bound_of_a_scalar_integral_enters_the_reduction() {
    let (p, m) = ([0.0, 0.0, 0.0, 0.5, 3.0, -1.0], [1e7; 4]);
    let scalars = ClosedForm::new(MU2);
    let (value, bound) = scalars.d0_with_precision(p, m).unwrap();
    let bound = bound.unwrap();
    assert!(bound > 1e3 * ClosedForm::PRECISION);
    let propagators = Propagators::quadrangle(p, m);
    let reduced = reduce(&scalars, ClosedForm::PRECISION, &propagators, 1).unwrap();
    let scalar = reduced.get(&[]);
    assert_eq!(scalar.value, value);
    assert!((scalar.relative_error() / bound - 1.0).abs() < 1e-12);
    assert!(reduced.get(&[1]).relative_error() > bound);
}

/// Without any scale an integral vanishes, whatever its rank, and no scalar
/// integral is asked for.
#[test]
fn scaleless_integrals_vanish() {
    for propagators in [
        Propagators::tadpole(0.0),
        Propagators::bubble(0.0, [0.0; 2]),
        Propagators::triangle([0.0; 3], [0.0; 3]),
        Propagators::quadrangle([0.0; 6], [0.0; 4]),
        Propagators::pentagon([0.0; 10], [0.0; 5]),
    ] {
        let count = propagators.count();
        let reduced = reduce(&Massless, 0.0, &propagators, count).unwrap();
        for name in coefficient_names(count, count) {
            assert_eq!(reduced.get(&name), Estimate::ZERO);
        }
    }
}

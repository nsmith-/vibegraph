//! The integral of a polynomial numerator from the covariant coefficients.

use num_complex::Complex64;

use super::reduction::{exponents_of_degree, TensorCoefficients, MAX_MOMENTA, MAX_PROPAGATORS};
use super::Estimate;
use crate::helas::repr::lorentz::LorentzVector;

/// Monomials of degree at most four in the four components of `q`.
const MONOMIALS: usize = 70;

/// Most monomials of one degree: 35, those of degree four.
const MONOMIALS_OF_ONE_DEGREE: usize = 35;

/// The number of monomials in four variables of degree below `degree`.
const fn below(degree: usize) -> usize {
    degree * (degree + 1) * (degree + 2) * (degree + 3) / 24
}

/// The position of a monomial among those of its own degree.
fn position([_, e1, e2, e3]: [usize; 4]) -> usize {
    let three = e1 + e2 + e3;
    let two = e2 + e3;
    three * (three + 1) * (three + 2) / 6 + two * (two + 1) / 2 + e3
}

/// A polynomial in the loop momentum,
/// `N(q) = Σ_P n_{μ1…μP} q^{μ1} … q^{μP}` for `P = 0 … rank`.
///
/// A symmetric tensor of rank `P` in four dimensions has `C(P+3, 3)` distinct
/// components (1, 4, 10, 20, 35), one per monomial in the contravariant
/// components `q^μ = [E, x, y, z]`. What is stored is the **coefficient of the
/// monomial**, that is `n_{μ1…μP}` times the number of its distinct index
/// permutations: 70 numbers for rank four instead of 341, `N(q)` for a numeric
/// `q` is a plain sum over them, and multiplying two numerators needs no
/// multiplicities. The lower indices mean that no metric appears either:
/// the numerator `a·q` has coefficients `[a⁰, −a¹, −a², −a³]`.
///
/// The polynomial is four-dimensional. In a numerator `q²` it stands for the
/// square of the four-dimensional part of `q`, whose integral differs from
/// that of the `D`-dimensional square by a rational term.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numerator {
    rank: usize,
    coefficients: [Complex64; MONOMIALS],
}

impl Numerator {
    /// The zero polynomial, with room for monomials up to degree `rank`.
    ///
    /// # Panics
    ///
    /// If `rank` exceeds four.
    pub fn zero(rank: usize) -> Numerator {
        assert!(rank <= MAX_PROPAGATORS, "a numerator of rank {rank}");
        Numerator {
            rank,
            coefficients: [Complex64::ZERO; MONOMIALS],
        }
    }

    /// The highest degree the polynomial may have.
    pub fn rank(&self) -> usize {
        self.rank
    }

    /// The coefficient of `q^{μ1} q^{μ2} …`, the `μ` in any order: `&[]` is
    /// the constant term, `&[0, 3]` and `&[3, 0]` are both that of `q⁰q³`.
    ///
    /// # Panics
    ///
    /// If there are more indices than [`rank`](Self::rank), or one exceeds 3.
    pub fn coefficient(&self, indices: &[usize]) -> Complex64 {
        self.coefficients[self.index(indices)]
    }

    /// Mutable access to [`coefficient`](Self::coefficient), with the same
    /// panics.
    pub fn coefficient_mut(&mut self, indices: &[usize]) -> &mut Complex64 {
        let index = self.index(indices);
        &mut self.coefficients[index]
    }

    fn index(&self, indices: &[usize]) -> usize {
        assert!(
            indices.len() <= self.rank,
            "monomial {indices:?} in a numerator of rank {}",
            self.rank
        );
        let mut exponents = [0; 4];
        for &component in indices {
            exponents[component] += 1;
        }
        below(indices.len()) + position(exponents)
    }
}

/// A derivative's coefficient, with the size of the terms it was summed from.
#[derive(Clone, Copy, Default)]
struct Weight {
    value: Complex64,
    scale: f64,
}

/// A homogeneous polynomial.
#[derive(Clone, Copy)]
struct Form {
    degree: usize,
    weights: [Weight; MONOMIALS_OF_ONE_DEGREE],
}

impl Form {
    fn of_degree(numerator: &Numerator, degree: usize) -> Form {
        let mut weights = [Weight::default(); MONOMIALS_OF_ONE_DEGREE];
        let part = &numerator.coefficients[below(degree)..below(degree + 1)];
        for (weight, &value) in weights.iter_mut().zip(part) {
            *weight = Weight {
                value,
                scale: value.norm(),
            };
        }
        Form { degree, weights }
    }

    /// `Σ_μ direction[μ] ∂^order/∂(q^μ)^order` of the form, for `order` 1 or 2.
    fn derivative(&self, direction: &[f64; 4], order: usize) -> Form {
        let degree = self.degree - order;
        let mut weights = [Weight::default(); MONOMIALS_OF_ONE_DEGREE];
        for e0 in 0..=degree {
            for e1 in 0..=degree - e0 {
                for e2 in 0..=degree - e0 - e1 {
                    let exponents = [e0, e1, e2, degree - e0 - e1 - e2];
                    let weight = &mut weights[position(exponents)];
                    for (mu, &component) in direction.iter().enumerate() {
                        let mut from = exponents;
                        let mut factor = component;
                        for _ in 0..order {
                            from[mu] += 1;
                            factor *= from[mu] as f64;
                        }
                        let source = &self.weights[position(from)];
                        weight.value += source.value * factor;
                        weight.scale += source.scale * factor.abs();
                    }
                }
            }
        }
        Form { degree, weights }
    }
}

/// `1/n!` for the exponents that occur.
const INVERSE_FACTORIAL: [f64; 5] = [1.0, 1.0, 0.5, 1.0 / 6.0, 1.0 / 24.0];

/// `1/(2^m m!)` for `m` metric tensors.
const METRIC_SYMMETRY: [f64; 3] = [1.0, 0.5, 0.125];

/// The diagonal of the metric, whose second derivative is `□ = g^{μν} ∂_μ ∂_ν`.
const METRIC: [f64; 4] = [1.0, -1.0, -1.0, -1.0];

/// The integral of `numerator` over the propagators' denominators,
/// `Σ_P n_{μ1…μP} T^{μ1…μP}`.
///
/// `offsets` are the momenta `p_1 … p_{N−1}` behind the invariants that
/// `coefficients` was reduced with. The error bound takes them to agree with
/// those invariants up to the rounding of their components; near a vanishing
/// Gram determinant a larger mismatch is magnified without being seen.
///
/// No tensor component is built. A covariant with `m` metric tensors and
/// momentum `i` occurring `e_i` times meets the degree-`P` part `N_P` of the
/// numerator only through the number
///
/// `□^m Π_i (p_i·∂)^{e_i} N_P / (2^m m! Π_i e_i!)`,
///
/// which counts the permutations in `{g…g p…p}` and the repetitions in the sum
/// over index tuples. A box has 22 covariants at rank four, where the tensor
/// has 35 distinct components.
///
/// # Panics
///
/// If the number of offsets is not `N − 1`, or the numerator's rank exceeds
/// that of the coefficients.
pub fn contract(
    coefficients: &TensorCoefficients,
    offsets: &[LorentzVector<f64>],
    numerator: &Numerator,
) -> Estimate {
    let momenta = coefficients.count() - 1;
    assert_eq!(offsets.len(), momenta, "one offset momentum per propagator");
    assert!(
        numerator.rank <= coefficients.rank(),
        "a numerator of rank {} on coefficients of rank {}",
        numerator.rank,
        coefficients.rank()
    );
    let mut directions = [[0.0; 4]; MAX_MOMENTA];
    for (direction, p) in directions.iter_mut().zip(offsets) {
        *direction = [p.e(), p.px(), p.py(), p.pz()];
    }
    let mut total = Estimate::ZERO;
    for degree in 0..=numerator.rank {
        let mut traced = Form::of_degree(numerator, degree);
        for (metrics, symmetry) in METRIC_SYMMETRY.iter().enumerate().take(degree / 2 + 1) {
            if metrics > 0 {
                traced = traced.derivative(&METRIC, 2);
            }
            for exponents in exponents_of_degree(momenta, degree - 2 * metrics) {
                let mut form = traced;
                let mut factor = *symmetry;
                for i in (0..MAX_MOMENTA).filter(|&i| exponents[i] > 0) {
                    factor *= INVERSE_FACTORIAL[exponents[i]];
                    for _ in 0..exponents[i] {
                        form = form.derivative(&directions[i], 1);
                    }
                }
                let weight = form.weights[0];
                total.add_scaled(
                    weight.value * factor,
                    weight.scale * factor,
                    coefficients.at(metrics, exponents),
                );
            }
        }
    }
    total
}

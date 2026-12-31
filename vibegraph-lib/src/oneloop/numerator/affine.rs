//! Linear operators on a loop line's index, affine in the loop momentum, and the
//! polynomials their products are.

use num_complex::Complex64;

use crate::oneloop::tensor::contraction::{below, Numerator, RAISED};

/// A 4×4 matrix `m[out][in]`. A ghost line, which has no index, uses entry `[0][0]`.
pub(super) type Matrix = [[Complex64; 4]; 4];

pub(super) const ZERO: Matrix = [[Complex64::ZERO; 4]; 4];

/// `constant + Σ_μ q^μ linear[μ]`, with `q^μ` the contravariant components.
#[derive(Clone, Copy, Debug)]
pub(super) struct Affine {
    pub(super) constant: Matrix,
    /// `None` when the operator does not depend on the loop momentum.
    pub(super) linear: Option<[Matrix; 4]>,
}

impl Affine {
    /// The affine operator whose value at loop momentum `q` is `at(q)`.
    ///
    /// The slope is read off at `q = unit · e_μ`. With `unit` of the size of the other
    /// momenta the two evaluations are of one size and the difference loses no digits;
    /// a power of two divides out exactly.
    pub(super) fn sampled(unit: f64, depends_on_q: bool, at: impl Fn([f64; 4]) -> Matrix) -> Self {
        let constant = at([0.0; 4]);
        let linear = depends_on_q.then(|| {
            std::array::from_fn(|mu| {
                let mut q = [0.0; 4];
                q[mu] = unit;
                let shifted = at(q);
                let mut slope = ZERO;
                for (out, row) in slope.iter_mut().enumerate() {
                    for (i, entry) in row.iter_mut().enumerate() {
                        *entry = (shifted[out][i] - constant[out][i]) / unit;
                    }
                }
                slope
            })
        });
        Affine { constant, linear }
    }

    /// The operator applied to a line's value, one polynomial per component, of degree
    /// at most `degree`.
    pub(super) fn apply(&self, value: &[Numerator; 4], degree: usize) -> [Numerator; 4] {
        std::array::from_fn(|out| {
            let mut sum = Numerator::zero(value[0].rank());
            for (i, component) in value.iter().enumerate() {
                let slope = self.linear.map(|l| l.map(|m| m[out][i]));
                add_product(&mut sum, component, degree, self.constant[out][i], slope);
            }
            sum
        })
    }
}

/// `sum += p · (constant + Σ_μ slope[μ] q^μ)`, for `p` of degree at most `degree`.
///
/// # Panics
///
/// If the product has a monomial of higher degree than `sum` has room for.
fn add_product(
    sum: &mut Numerator,
    p: &Numerator,
    degree: usize,
    constant: Complex64,
    slope: Option<[Complex64; 4]>,
) {
    let from = &p.coefficients()[..below(degree + 1)];
    let to = sum.coefficients_mut();
    if constant != Complex64::ZERO {
        for (to, &c) in to.iter_mut().zip(from) {
            *to += c * constant;
        }
    }
    for (mu, &a) in slope.iter().flatten().enumerate() {
        if a != Complex64::ZERO {
            for (raised, &c) in RAISED.iter().zip(from) {
                to[raised[mu]] += c * a;
            }
        }
    }
}

/// Every monomial in the four components of `q` up to degree `rank`, as the ascending
/// list of its indices.
#[cfg(test)]
pub(super) fn monomials(rank: usize) -> Vec<Vec<usize>> {
    let mut all = vec![Vec::new()];
    let mut degree = vec![Vec::new()];
    for _ in 0..rank {
        degree = degree
            .iter()
            .flat_map(|m: &Vec<usize>| {
                (m.last().copied().unwrap_or(0)..4).map(move |mu| {
                    let mut next = m.clone();
                    next.push(mu);
                    next
                })
            })
            .collect();
        all.extend(degree.iter().cloned());
    }
    all
}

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

/// `second` after `first`.
pub(super) fn product(second: &Matrix, first: &Matrix) -> Matrix {
    std::array::from_fn(|to| {
        std::array::from_fn(|from| (0..4).map(|c| second[to][c] * first[c][from]).sum())
    })
}

/// A 4×4 block of partial products at one monomial: `[i][out]`, for the basis value `i`
/// the line began with. Real and imaginary parts are apart, so that a row is a vector.
#[derive(Clone, Copy, Debug)]
pub(super) struct Block {
    re: [[f64; 4]; 4],
    im: [[f64; 4]; 4],
}

pub(super) const ZERO_BLOCK: Block = Block {
    re: [[0.0; 4]; 4],
    im: [[0.0; 4]; 4],
};

impl Block {
    pub(super) fn add(&mut self, from: usize, to: usize, value: Complex64) {
        self.re[from][to] += value.re;
        self.im[from][to] += value.im;
    }
}

/// The coefficient of one power of the loop momentum in a [`Step`]: a matrix, with the
/// rows (of index `in`, each over `out`) that do not vanish.
#[derive(Clone, Copy, Debug)]
struct Term {
    /// `None` for the constant term, or the component of `q` it multiplies.
    raises: Option<usize>,
    matrix: Block,
    rows: [bool; 4],
}

/// A vertex and the propagator numerator behind it: an operator affine in the loop
/// momentum, without its vanishing parts.
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    terms: [Term; 5],
    count: usize,
}

impl Step {
    /// `constant + Σ_μ q^μ slopes[μ]`, or `None` if that vanishes.
    pub(super) fn new(constant: Block, slopes: [Block; 4]) -> Option<Step> {
        let mut step = Step {
            terms: [Term {
                raises: None,
                matrix: ZERO_BLOCK,
                rows: [false; 4],
            }; 5],
            count: 0,
        };
        let slopes = slopes.into_iter().enumerate().map(|(mu, m)| (Some(mu), m));
        for (raises, matrix) in std::iter::once((None, constant)).chain(slopes) {
            let vanishes = |part: &[f64; 4]| part.iter().all(|&x| x == 0.0);
            let rows =
                std::array::from_fn(|i| !(vanishes(&matrix.re[i]) && vanishes(&matrix.im[i])));
            if rows != [false; 4] {
                step.terms[step.count] = Term {
                    raises,
                    matrix,
                    rows,
                };
                step.count += 1;
            }
        }
        (step.count > 0).then_some(step)
    }

    /// `second` after `first`, or `None` if that vanishes.
    ///
    /// # Panics
    ///
    /// If both depend on the loop momentum.
    pub(super) fn composed(first: &Affine, second: &Affine) -> Option<Step> {
        let after = |second: &Matrix, first: &Matrix| {
            let mut block = ZERO_BLOCK;
            for (to, row) in product(second, first).iter().enumerate() {
                for (from, &entry) in row.iter().enumerate() {
                    block.add(from, to, entry);
                }
            }
            block
        };
        let slopes = match (&first.linear, &second.linear) {
            (None, None) => [ZERO_BLOCK; 4],
            (Some(slopes), None) => slopes.map(|slope| after(&second.constant, &slope)),
            (None, Some(slopes)) => slopes.map(|slope| after(&slope, &first.constant)),
            (Some(_), Some(_)) => panic!("a step of second degree in the loop momentum"),
        };
        Step::new(after(&second.constant, &first.constant), slopes)
    }

    fn terms(&self) -> &[Term] {
        &self.terms[..self.count]
    }

    /// `to += weight · self`, the product of this step alone.
    pub(super) fn begin(&self, weight: Complex64, to: &mut [Block]) {
        for term in self.terms() {
            let to = &mut to[term.raises.map_or(0, |mu| RAISED[0][mu])];
            for from in (0..4).filter(|&from| term.rows[from]) {
                add_row(to, from, weight, term, from);
            }
        }
    }

    /// `to += self · products`, block by block of the monomials.
    pub(super) fn multiply(&self, products: &[Block], to: &mut [Block]) {
        for term in self.terms() {
            for (m, product) in products.iter().enumerate() {
                let to = &mut to[term.raises.map_or(m, |mu| RAISED[m][mu])];
                for i in 0..4 {
                    for c in (0..4).filter(|&c| term.rows[c]) {
                        let factor = Complex64::new(product.re[i][c], product.im[i][c]);
                        if factor != Complex64::ZERO {
                            add_row(to, i, factor, term, c);
                        }
                    }
                }
            }
        }
    }

    /// `to += tr(self · products)`, a polynomial.
    pub(super) fn close(&self, products: &[Block], to: &mut [Complex64]) {
        for term in self.terms() {
            // The matrix by `out`, so that both factors run along `in`.
            let transposed = |part: &[[f64; 4]; 4]| -> [[f64; 4]; 4] {
                std::array::from_fn(|out| std::array::from_fn(|c| part[c][out]))
            };
            let (re, im) = (transposed(&term.matrix.re), transposed(&term.matrix.im));
            for (m, product) in products.iter().enumerate() {
                let mut trace = [[0.0; 4]; 2];
                for i in 0..4 {
                    for c in 0..4 {
                        trace[0][c] += product.re[i][c] * re[i][c] - product.im[i][c] * im[i][c];
                        trace[1][c] += product.re[i][c] * im[i][c] + product.im[i][c] * re[i][c];
                    }
                }
                let [re, im] = trace.map(|part| part.iter().sum());
                to[term.raises.map_or(m, |mu| RAISED[m][mu])] += Complex64::new(re, im);
            }
        }
    }
}

/// Row `i` of `to` `+= factor ·` row `c` of the term's matrix.
#[inline(always)]
fn add_row(to: &mut Block, i: usize, factor: Complex64, term: &Term, c: usize) {
    let (re, im) = (&term.matrix.re[c], &term.matrix.im[c]);
    for out in 0..4 {
        to.re[i][out] += factor.re * re[out] - factor.im * im[out];
        to.im[i][out] += factor.re * im[out] + factor.im * re[out];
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

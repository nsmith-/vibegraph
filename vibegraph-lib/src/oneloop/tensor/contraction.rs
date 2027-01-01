//! The integral of a polynomial numerator from the covariant coefficients.

use num_complex::Complex64;

use super::reduction::{exponents_of_degree, TensorCoefficients, MAX_MOMENTA, MAX_PROPAGATORS};
use super::Estimate;
use crate::helas::repr::lorentz::LorentzVector;

/// Monomials of degree at most five in the four components of `q`.
const MONOMIALS: usize = below(MAX_PROPAGATORS + 1);

/// Most monomials of one degree: those of the highest.
const MONOMIALS_OF_ONE_DEGREE: usize = MONOMIALS - RAISABLE;

/// Monomials that a further factor of `q` keeps in range.
const RAISABLE: usize = below(MAX_PROPAGATORS);

/// The number of monomials in four variables of degree below `degree`: where those of
/// `degree` begin among a [`Numerator`]'s coefficients.
pub(in crate::oneloop) const fn below(degree: usize) -> usize {
    degree * (degree + 1) * (degree + 2) * (degree + 3) / 24
}

/// The position of a monomial among those of its own degree.
const fn position([_, e1, e2, e3]: [usize; 4]) -> usize {
    let three = e1 + e2 + e3;
    let two = e2 + e3;
    three * (three + 1) * (three + 2) / 6 + two * (two + 1) / 2 + e3
}

/// `RAISED[m][μ]` is the number of the monomial `q^μ` times monomial `m`, in the order of
/// a [`Numerator`]'s coefficients.
pub(in crate::oneloop) static RAISED: [[usize; 4]; RAISABLE] = {
    let mut raised = [[0; 4]; RAISABLE];
    let mut e0 = 0;
    while e0 < MAX_PROPAGATORS {
        let mut e1 = 0;
        while e0 + e1 < MAX_PROPAGATORS {
            let mut e2 = 0;
            while e0 + e1 + e2 < MAX_PROPAGATORS {
                let mut e3 = 0;
                while e0 + e1 + e2 + e3 < MAX_PROPAGATORS {
                    let degree = e0 + e1 + e2 + e3;
                    let from = below(degree) + position([e0, e1, e2, e3]);
                    let next = below(degree + 1);
                    raised[from] = [
                        next + position([e0 + 1, e1, e2, e3]),
                        next + position([e0, e1 + 1, e2, e3]),
                        next + position([e0, e1, e2 + 1, e3]),
                        next + position([e0, e1, e2, e3 + 1]),
                    ];
                    e3 += 1;
                }
                e2 += 1;
            }
            e1 += 1;
        }
        e0 += 1;
    }
    raised
};

/// A polynomial in the loop momentum,
/// `N(q) = Σ_P n_{μ1…μP} q^{μ1} … q^{μP}` for `P = 0 … rank`.
///
/// A symmetric tensor of rank `P` in four dimensions has `C(P+3, 3)` distinct
/// components (1, 4, 10, 20, 35, 56), one per monomial in the contravariant
/// components `q^μ = [E, x, y, z]`. What is stored is the **coefficient of the
/// monomial**, that is `n_{μ1…μP}` times the number of its distinct index
/// permutations: 126 numbers for rank five instead of 1365, `N(q)` for a numeric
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
    /// If `rank` exceeds five.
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

    /// [`coefficients_mut`](Self::coefficients_mut), to read.
    #[cfg(test)]
    pub(in crate::oneloop) fn coefficients(&self) -> &[Complex64] {
        &self.coefficients[..below(self.rank + 1)]
    }

    /// The coefficients up to degree [`rank`](Self::rank), those of a lower degree first:
    /// degree `P` begins at [`below`]`(P)`, and [`RAISED`] multiplies.
    pub(in crate::oneloop) fn coefficients_mut(&mut self) -> &mut [Complex64] {
        &mut self.coefficients[..below(self.rank + 1)]
    }

    /// `self += weight · other`.
    ///
    /// # Panics
    ///
    /// If `other` has the higher rank.
    pub fn add_scaled(&mut self, weight: Complex64, other: &Numerator) {
        assert!(
            other.rank <= self.rank,
            "a numerator of rank {} added to one of rank {}",
            other.rank,
            self.rank
        );
        // Monomials are numbered by degree first, so a lower rank is a prefix.
        for (sum, &c) in self.coefficients[..below(other.rank + 1)]
            .iter_mut()
            .zip(&other.coefficients)
        {
            *sum += weight * c;
        }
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

/// The numerator and the offset momenta of one integral, measured from any of
/// its propagators.
pub(super) struct Integrand {
    rank: usize,
    weights: [Weight; MONOMIALS],
    offsets: [[f64; 4]; MAX_MOMENTA],
    momenta: usize,
}

impl Integrand {
    /// The integrand as given, measured from the propagator `D_0`.
    pub(super) fn new(offsets: &[LorentzVector<f64>], numerator: &Numerator) -> Integrand {
        Integrand {
            rank: numerator.rank,
            weights: numerator.coefficients.map(|value| Weight {
                value,
                scale: value.norm(),
            }),
            offsets: std::array::from_fn(|k| offsets.get(k).map_or([0.0; 4], components)),
            momenta: offsets.len(),
        }
    }

    /// The same integrand in the loop momentum `l = q + p_first`, whose first
    /// propagator is `D_first` and whose others follow it cyclically.
    ///
    /// Offset `k` becomes `p_{first+k} − p_first`, and the numerator the
    /// polynomial `l ↦ N(l − p_first)`: every monomial of `N` feeds all those
    /// that divide it.
    ///
    /// # Panics
    ///
    /// If `first` is not the index of a propagator.
    pub(super) fn measured_from(
        offsets: &[LorentzVector<f64>],
        numerator: &Numerator,
        first: usize,
    ) -> Integrand {
        let mut integrand = Integrand::new(offsets, numerator);
        if first == 0 {
            return integrand;
        }
        let origin = components(&offsets[first - 1]);
        let count = offsets.len() + 1;
        for k in 1..count {
            integrand.offsets[k - 1] = match (first + k) % count {
                0 => origin.map(|x| -x),
                other => {
                    let p = components(&offsets[other - 1]);
                    std::array::from_fn(|mu| p[mu] - origin[mu])
                }
            };
        }
        integrand.weights = translated(numerator, &origin);
        integrand
    }

    /// The value at a loop momentum, with the size of the terms summed.
    #[cfg(test)]
    pub(super) fn numerator_at(&self, q: &[f64; 4]) -> (Complex64, f64) {
        let mut value = Complex64::ZERO;
        let mut scale = 0.0;
        for exponents in monomials(self.rank) {
            let weight = &self.weights[monomial_index(exponents)];
            let power: f64 = (0..4).map(|mu| q[mu].powi(exponents[mu] as i32)).product();
            value += weight.value * power;
            scale += weight.scale * power.abs();
        }
        (value, scale)
    }
}

fn components(p: &LorentzVector<f64>) -> [f64; 4] {
    [p.e(), p.px(), p.py(), p.pz()]
}

/// The exponents of all monomials of degree at most `rank`.
fn monomials(rank: usize) -> impl Iterator<Item = [usize; 4]> {
    (0..=rank).flat_map(move |e0| {
        (0..=rank - e0).flat_map(move |e1| {
            (0..=rank - e0 - e1)
                .flat_map(move |e2| (0..=rank - e0 - e1 - e2).map(move |e3| [e0, e1, e2, e3]))
        })
    })
}

pub(super) fn monomial_index(exponents: [usize; 4]) -> usize {
    below(exponents.iter().sum()) + position(exponents)
}

/// The binomial coefficients `C(n, k)` for the exponents that occur.
const BINOMIAL: [[f64; 6]; 6] = [
    [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [1.0, 2.0, 1.0, 0.0, 0.0, 0.0],
    [1.0, 3.0, 3.0, 1.0, 0.0, 0.0],
    [1.0, 4.0, 6.0, 4.0, 1.0, 0.0],
    [1.0, 5.0, 10.0, 10.0, 5.0, 1.0],
];

/// The coefficients of `q ↦ N(q − p)`.
///
/// Both sides are in contravariant components, so no metric enters: the
/// binomial theorem applies to each component by itself.
fn translated(numerator: &Numerator, p: &[f64; 4]) -> [Weight; MONOMIALS] {
    // powers[μ][n] = (−p^μ)^n
    let powers = p.map(|x| {
        let mut powers = [1.0; 6];
        for n in 1..6 {
            powers[n] = powers[n - 1] * -x;
        }
        powers
    });
    let mut weights = [Weight::default(); MONOMIALS];
    for from in monomials(numerator.rank) {
        let source = numerator.coefficients[monomial_index(from)];
        if source == Complex64::ZERO {
            continue;
        }
        let size = source.norm();
        let factor =
            |mu: usize, kept: usize| BINOMIAL[from[mu]][kept] * powers[mu][from[mu] - kept];
        for e0 in 0..=from[0] {
            let f0 = factor(0, e0);
            for e1 in 0..=from[1] {
                let f1 = f0 * factor(1, e1);
                for e2 in 0..=from[2] {
                    let f2 = f1 * factor(2, e2);
                    for e3 in 0..=from[3] {
                        let f3 = f2 * factor(3, e3);
                        let weight = &mut weights[monomial_index([e0, e1, e2, e3])];
                        weight.value += source * f3;
                        weight.scale += size * f3.abs();
                    }
                }
            }
        }
    }
    weights
}

/// A homogeneous polynomial.
#[derive(Clone, Copy)]
struct Form {
    degree: usize,
    weights: [Weight; MONOMIALS_OF_ONE_DEGREE],
}

impl Form {
    fn of_degree(integrand: &Integrand, degree: usize) -> Form {
        let part = &integrand.weights[below(degree)..below(degree + 1)];
        let mut weights = [Weight::default(); MONOMIALS_OF_ONE_DEGREE];
        weights[..part.len()].copy_from_slice(part);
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
const INVERSE_FACTORIAL: [f64; 6] = [1.0, 1.0, 0.5, 1.0 / 6.0, 1.0 / 24.0, 1.0 / 120.0];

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
    fold(coefficients, &Integrand::new(offsets, numerator))
}

/// [`contract`], for an integrand measured from the propagator that is the
/// first one of `coefficients`.
pub(super) fn fold(coefficients: &TensorCoefficients, integrand: &Integrand) -> Estimate {
    let momenta = coefficients.count() - 1;
    assert_eq!(
        integrand.momenta, momenta,
        "one offset momentum per propagator but the first"
    );
    assert!(
        integrand.rank <= coefficients.rank(),
        "a numerator of rank {} on coefficients of rank {}",
        integrand.rank,
        coefficients.rank()
    );
    let mut total = Estimate::ZERO;
    for degree in 0..=integrand.rank {
        let mut traced = Form::of_degree(integrand, degree);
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
                        form = form.derivative(&integrand.offsets[i], 1);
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

/// One covariant of a tensor integral, as a linear form on the numerators.
struct Covariant {
    degree: usize,
    /// What the monomials of `degree` each contribute to the contraction, and the size of
    /// the terms that is summed from.
    monomials: [[f64; MONOMIALS_OF_ONE_DEGREE]; 2],
    coefficient: Estimate,
}

/// The covariants of a tensor integral with their coefficients, to be met by many
/// numerators: [`fold`] with what does not depend on the numerator done once.
///
/// The number by which a covariant meets a monomial `q^a` is `a!` times the coefficient of
/// `ξ^a` in `(g^{μν}ξ_μξ_ν)^m Π_i (p_i·ξ)^{e_i} / (2^m m! Π_i e_i!)`.
pub(super) struct Covariants {
    rank: usize,
    all: Vec<Covariant>,
}

impl Covariants {
    /// For numerators measured like `integrand`, of its rank or less.
    pub(super) fn new(coefficients: &TensorCoefficients, integrand: &Integrand) -> Covariants {
        let momenta = coefficients.count() - 1;
        assert_eq!(
            integrand.momenta, momenta,
            "one offset momentum per propagator but the first"
        );
        let rank = integrand.rank;
        assert!(
            rank <= coefficients.rank(),
            "a numerator of rank {rank} on coefficients of rank {}",
            coefficients.rank()
        );
        let mut all = Vec::new();
        for degree in 0..=rank {
            for (metrics, symmetry) in METRIC_SYMMETRY.iter().enumerate().take(degree / 2 + 1) {
                for exponents in exponents_of_degree(momenta, degree - 2 * metrics) {
                    let repeated = exponents.iter().map(|&e| INVERSE_FACTORIAL[e]);
                    let factor = symmetry * repeated.product::<f64>();
                    let offsets = integrand.offsets;
                    let form = |absolute: bool| {
                        let sized = |p: [f64; 4]| if absolute { p.map(f64::abs) } else { p };
                        let mut form = Dual::constant(factor);
                        (0..metrics).for_each(|_| form.raise(&sized(METRIC), 2));
                        for (offset, &exponent) in offsets.iter().zip(&exponents) {
                            (0..exponent).for_each(|_| form.raise(&sized(*offset), 1));
                        }
                        form.on_monomials()
                    };
                    all.push(Covariant {
                        degree,
                        monomials: [form(false), form(true)],
                        coefficient: *coefficients.at(metrics, exponents),
                    });
                }
            }
        }
        Covariants { rank, all }
    }

    /// The integral of `integrand`, whose offsets are those of [`new`](Self::new), with the
    /// bound of [`fold`].
    pub(super) fn fold(&self, integrand: &Integrand) -> Estimate {
        assert!(
            integrand.rank <= self.rank,
            "a numerator of rank {} on covariants of rank {}",
            integrand.rank,
            self.rank
        );
        let mut total = Estimate::ZERO;
        for covariant in &self.all {
            let degree = covariant.degree;
            if degree > integrand.rank {
                break;
            }
            let [signed, absolute] = &covariant.monomials;
            let part = &integrand.weights[below(degree)..below(degree + 1)];
            let (mut value, mut scale) = (Complex64::ZERO, 0.0);
            for ((weight, &b), &size) in part.iter().zip(signed).zip(absolute) {
                value += weight.value * b;
                scale += weight.scale * size;
            }
            total.add_scaled(value, scale, &covariant.coefficient);
        }
        total
    }
}

/// A homogeneous polynomial in the momentum dual to `q`.
struct Dual {
    degree: usize,
    coefficients: [f64; MONOMIALS],
}

impl Dual {
    fn constant(value: f64) -> Dual {
        let mut coefficients = [0.0; MONOMIALS];
        coefficients[0] = value;
        Dual {
            degree: 0,
            coefficients,
        }
    }

    /// Multiply by `Σ_μ direction[μ] ξ_μ^power`.
    fn raise(&mut self, direction: &[f64; 4], power: usize) {
        let mut raised = [0.0; MONOMIALS];
        let of_degree = below(self.degree)..below(self.degree + 1);
        for (from, coefficient) in of_degree.clone().zip(&self.coefficients[of_degree]) {
            for (mu, component) in direction.iter().enumerate() {
                let to = (0..power).fold(from, |to, _| RAISED[to][mu]);
                raised[to] += coefficient * component;
            }
        }
        self.degree += power;
        self.coefficients = raised;
    }

    /// The coefficient of each `ξ^a` times `a!`.
    fn on_monomials(&self) -> [f64; MONOMIALS_OF_ONE_DEGREE] {
        let mut values = [0.0; MONOMIALS_OF_ONE_DEGREE];
        for exponents in monomials_of_degree(self.degree) {
            let at = position(exponents);
            values[at] = self.coefficients[below(self.degree) + at]
                / (exponents.iter())
                    .map(|&e| INVERSE_FACTORIAL[e])
                    .product::<f64>();
        }
        values
    }
}

/// The exponents of all monomials of one degree.
fn monomials_of_degree(degree: usize) -> impl Iterator<Item = [usize; 4]> {
    (0..=degree).flat_map(move |e0| {
        (0..=degree - e0).flat_map(move |e1| {
            (0..=degree - e0 - e1).map(move |e2| [e0, e1, e2, degree - e0 - e1 - e2])
        })
    })
}

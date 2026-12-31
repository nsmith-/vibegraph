//! Five propagators reduced to four, in section "Reduction of 5-point integrals"
//! (`se:5pf`) of the paper [the parent](super) names.
//!
//! In four dimensions the loop momentum is a combination of four independent
//! offset momenta, and a determinant that expresses this turns the integral of
//! rank `P` into the five integrals `D(n)`, without propagator `n`, of rank `P − 1`.
//! The Gram determinant of the four momenta cancels from the result (eq.
//! `Eredcoeff`), which divides by the determinant of the matrix
//!
//! ```text
//! Y_ij = m_i² + m_j² − (p_i − p_j)²,   i, j = 0 … 4,
//! ```
//!
//! alone. Collinear or coplanar offsets of all five propagators are therefore no
//! special case; those of four are, inside the `D(n)`.
//!
//! # The formulas in terms of `Y`
//!
//! The paper writes the weights with the matrix `X` (eq. `defYmod`), whose entries
//! are the `f_k` and `2 p_i·p_j`: sums of invariants, which cancel. But
//! `X = L Y Lᵀ`, where row 0 of `L` is `(−1, 0, 0, 0, 0)` and row `i` is `−1` at 0
//! and `+1` at `i`, and `L⁻¹ = L`. With
//!
//! ```text
//! c_n = Σ_j Y⁻¹_nj,
//! V_krn = Σ_j (Y⁻¹_rn Y⁻¹_jk − Y⁻¹_rk Y⁻¹_jn),
//! ```
//!
//! the adjoints of eq. `Eredcoeffa` are, over `det X = det Y` and for `k, n, r ≥ 1`,
//! `X⁻¹_kn = Y⁻¹_kn`, `X⁻¹_k0 = −c_k` and, for the generalised one with the indices
//! `(kn)(0r)`, `V_krn`. The scalar integral is `E_0 = −Σ_n c_n D_0(n)`, and the
//! unsymmetrised coefficients, `J` being the indices left beside `k` or `00`,
//!
//! ```text
//! E_{kJ}  = Σ_{n=0}^4 Y⁻¹_kn D_J(n) − 2 Σ_{n=1}^4 Σ_r V_{k j_r n} [D_{00 J∖j_r}(n) − D_{00 J∖j_r}(0)],
//! E_{00J} = −Σ_{n=1}^4 c_n [D_{00J}(n) − D_{00J}(0)],
//! ```
//!
//! where `D_J(n)` vanishes if `n ≥ 1` is among the indices `J`. A coefficient is the mean of
//! these over the choice of the distinguished index. `E_{k0000}` has the
//! further term `c_k/48`, what a factor `D − 4` leaves of the ultraviolet pole of
//! `E_000000`: the one place at rank five or below where the integral notices that the loop
//! momentum has more than four components.
//!
//! Every entry of `Y` is one invariant, up to masses, and the differences of products
//! in `V` are evaluated as minors of `Y` (Jacobi's identity), so what cancels in the
//! weights is what the kinematics makes cancel.

use super::contraction::monomial_index;
use super::reduction::{
    exponents_of_degree, lowered, undo_shift, Coefficients, Exponents, Propagators, Table,
    TensorError, MAX_MOMENTA,
};
use super::Estimate;
use crate::oneloop::laurent::Laurent;

/// Number of propagators.
const N: usize = 5;

/// Number of coefficients of rank at most five over four momenta: 126 without a
/// metric tensor, 35 with one, 5 with two.
const SLOTS: usize = 166;

/// The coefficients of a five-propagator integral.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PentagonTable(Vec<Estimate>);

impl PentagonTable {
    pub(super) fn zero() -> PentagonTable {
        PentagonTable(vec![Estimate::ZERO; SLOTS])
    }

    /// Multi-indices over four momenta are numbered like monomials in four variables.
    fn slot(metrics: usize, exponents: Exponents) -> usize {
        [0, 126, 161][metrics] + monomial_index(exponents)
    }
}

impl Coefficients for PentagonTable {
    fn at(&self, metrics: usize, exponents: Exponents) -> &Estimate {
        &self.0[Self::slot(metrics, exponents)]
    }

    fn set(&mut self, metrics: usize, exponents: Exponents, estimate: Estimate) {
        self.0[Self::slot(metrics, exponents)] = estimate;
    }
}

/// Every coefficient up to `rank ≤ 5` of the integral over the five `propagators`.
///
/// `boxes[n]` has the coefficients of the integral without propagator `n`, on its own
/// momenta, up to rank `rank − 1`, and those with a metric tensor up to `rank`.
pub(super) fn reduce_to_boxes(
    propagators: &Propagators,
    boxes: [&Table; N],
    rank: usize,
) -> Result<PentagonTable, TensorError> {
    let weights = Weights::new(propagators)?;
    let mut table = PentagonTable::zero();

    let mut scalar = Estimate::ZERO;
    for (c, integral) in weights.row_sums.iter().zip(boxes) {
        scalar.add_weighted(-1.0, c, integral.at(0, [0; MAX_MOMENTA]));
    }
    table.set(0, [0; MAX_MOMENTA], scalar);
    if rank == 0 {
        return Ok(table);
    }

    let mut first_removed = PentagonTable::zero();
    undo_shift(&mut first_removed, boxes[0], MAX_MOMENTA, 0..=0, |_| {
        rank - 1
    });
    undo_shift(
        &mut first_removed,
        boxes[0],
        MAX_MOMENTA,
        1..=rank / 2,
        |metrics| rank - 2 * metrics,
    );
    let boxes = Boxes {
        first_removed,
        others: boxes,
    };

    for rank in 1..=rank {
        for metrics in 0..=rank / 2 {
            for exponents in exponents_of_degree(MAX_MOMENTA, rank - 2 * metrics) {
                let value = weights.coefficient(&boxes, rank, metrics, exponents);
                table.set(metrics, exponents, value);
            }
        }
    }
    Ok(table)
}

/// The five four-propagator integrals.
struct Boxes<'a> {
    /// The one without the first propagator, on the pentagon's momenta.
    first_removed: PentagonTable,
    others: [&'a Table; N],
}

impl Boxes<'_> {
    /// `D_{0…0 J}(n)` with `J` over the momenta of the pentagon, or `None` if it has
    /// an index `n`.
    fn at(&self, n: usize, metrics: usize, exponents: Exponents) -> Option<&Estimate> {
        if n == 0 {
            return Some(self.first_removed.at(metrics, exponents));
        }
        if exponents[n - 1] > 0 {
            return None;
        }
        let mut own = [0; MAX_MOMENTA];
        for (position, m) in (0..MAX_MOMENTA).filter(|&m| m != n - 1).enumerate() {
            own[position] = exponents[m];
        }
        Some(self.others[n].at(metrics, own))
    }

    /// `sum += factor · Σ_n weights[n] D_{0…0 J}(n)`.
    fn add(
        &self,
        sum: &mut Estimate,
        factor: f64,
        weights: &[Bounded; N],
        metrics: usize,
        exponents: Exponents,
    ) {
        for (n, weight) in weights.iter().enumerate() {
            if let Some(term) = self.at(n, metrics, exponents) {
                sum.add_weighted(factor, weight, term);
            }
        }
    }
}

/// The weights of the `D(n)`, by `n`: those of `D(0)` are added up before they meet it, for
/// its error is common to all the terms it is in.
struct Weights {
    /// `Y⁻¹`.
    inverse: [[Bounded; N]; N],
    /// `c_n = Σ_j Y⁻¹_nj`.
    row_sums: [Bounded; N],
    /// `−c_n`, and `Σ_{n≥1} c_n` for `D(0)`.
    metric: [Bounded; N],
    /// `−2 (V_krn + V_rkn)`, and minus the sum of these over `n ≥ 1` for `D(0)`; by the
    /// positions `k − 1` and `r − 1` of the momenta.
    mixed: [[[Bounded; N]; MAX_MOMENTA]; MAX_MOMENTA],
}

impl Weights {
    fn new(propagators: &Propagators) -> Result<Weights, TensorError> {
        let cayley = Cayley::new(propagators);
        let determinant = cayley.determinant();
        if determinant.value == 0.0 || !determinant.value.is_finite() {
            return Err(TensorError::SingularCayley);
        }
        let inverse: [[Bounded; N]; N] = std::array::from_fn(|i| {
            std::array::from_fn(|j| cayley.cofactor(i, j).over(determinant))
        });
        let row_sums = std::array::from_fn(|n| {
            let row = (0..N).map(|j| cayley.cofactor(n, j));
            Bounded::sum(row).over(determinant)
        });
        let balanced = |mut weights: [Bounded; N]| {
            weights[0] = -Bounded::sum(weights[1..].iter().copied());
            weights
        };
        let v = |k: usize, r: usize, n: usize| {
            let minors = (0..N).map(|j| cayley.double_cofactor([r, j], [n, k]));
            Bounded::sum(minors).over(determinant)
        };
        let mixed = std::array::from_fn(|k| {
            std::array::from_fn(|r| {
                balanced(std::array::from_fn(|n| {
                    (v(k + 1, r + 1, n) + v(r + 1, k + 1, n)) * Bounded::exact(-2.0)
                }))
            })
        });
        Ok(Weights {
            metric: balanced(row_sums.map(|c| -c)),
            inverse,
            row_sums,
            mixed,
        })
    }

    /// `E_{0…0 i…}` of rank `rank`, the mean over the distinguished index.
    fn coefficient(
        &self,
        boxes: &Boxes,
        rank: usize,
        metrics: usize,
        exponents: Exponents,
    ) -> Estimate {
        let share = 1.0 / rank as f64;
        let mut sum = Estimate::ZERO;
        if metrics > 0 {
            let factor = 2.0 * metrics as f64 * share;
            boxes.add(&mut sum, factor, &self.metric, metrics, exponents);
        }
        for k in (0..MAX_MOMENTA).filter(|&k| exponents[k] > 0) {
            let rest = lowered(exponents, k);
            let factor = exponents[k] as f64 * share;
            boxes.add(&mut sum, factor, &self.inverse[k + 1], metrics, rest);
            if metrics == 2 {
                let rational = Estimate {
                    value: Laurent::constant((1.0 / 48.0).into()),
                    error: 0.0,
                };
                sum.add_weighted(factor, &self.row_sums[k + 1], &rational);
            }
            // The weights are symmetric in k and r: half of what both orders give.
            for r in (k..MAX_MOMENTA).filter(|&r| rest[r] > 0) {
                let half = if r == k { 0.5 } else { 1.0 };
                let factor = factor * rest[r] as f64 * half;
                let rest = lowered(rest, r);
                boxes.add(&mut sum, factor, &self.mixed[k][r], metrics + 1, rest);
            }
        }
        sum
    }
}

impl Estimate {
    /// Adds `factor · weight · term`.
    fn add_weighted(&mut self, factor: f64, weight: &Bounded, term: &Estimate) {
        let value = factor * weight.value;
        // In units of the rounding that `add_real` charges a weight's size with.
        let scale = value.abs() + factor.abs() * weight.error / f64::EPSILON;
        self.add_real(value, scale, term);
    }
}

/// The matrix `Y` and its minors of order three.
struct Cayley {
    entries: [[Bounded; N]; N],
    /// By the pairs of rows and of columns removed, numbered by [`pair`].
    minors: [[Bounded; PAIRS]; PAIRS],
}

/// The number of pairs of indices.
const PAIRS: usize = 10;

/// The number of the pair `i < j`.
const fn pair(i: usize, j: usize) -> usize {
    j * (j - 1) / 2 + i
}

/// `x` or `−x`, as `n` is even or odd.
fn signed(n: usize, x: Bounded) -> Bounded {
    if n.is_multiple_of(2) {
        x
    } else {
        -x
    }
}

impl Cayley {
    fn new(propagators: &Propagators) -> Cayley {
        let entries: [[Bounded; N]; N] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let (a, b) = (propagators.mass(i), propagators.mass(j));
                let p = propagators.invariant(i, j);
                Bounded {
                    value: a + b - p,
                    error: f64::EPSILON * (a + b + p.abs()),
                }
            })
        });
        let mut minors = [[Bounded::default(); PAIRS]; PAIRS];
        let kept = |i, j| {
            let mut kept = (0..N).filter(move |&k| k != i && k != j);
            std::array::from_fn::<usize, 3, _>(|_| kept.next().expect("three of five"))
        };
        for (i, j) in (1..N).flat_map(|j| (0..j).map(move |i| (i, j))) {
            let [r0, r1, r2] = kept(i, j).map(|row| &entries[row]);
            for (k, l) in (1..N).flat_map(|l| (0..l).map(move |k| (k, l))) {
                let [a, b, c] = kept(k, l);
                minors[pair(i, j)][pair(k, l)] = r0[a] * (r1[b] * r2[c] - r1[c] * r2[b])
                    - r0[b] * (r1[a] * r2[c] - r1[c] * r2[a])
                    + r0[c] * (r1[a] * r2[b] - r1[b] * r2[a]);
            }
        }
        Cayley { entries, minors }
    }

    /// `det Y · Y⁻¹_ij`.
    fn cofactor(&self, i: usize, j: usize) -> Bounded {
        // The minor without row i and column j, along the first row that is left.
        let row = usize::from(i == 0);
        let columns = (0..N).filter(|&c| c != j).enumerate();
        let terms = columns.map(|(position, c)| {
            let minor = self.minors[pair(i.min(row), i.max(row))][pair(j.min(c), j.max(c))];
            signed(position, self.entries[row][c] * minor)
        });
        signed(i + j, Bounded::sum(terms))
    }

    fn determinant(&self) -> Bounded {
        Bounded::sum((0..N).map(|c| self.entries[0][c] * self.cofactor(0, c)))
    }

    /// `det Y · (Y⁻¹_ra Y⁻¹_sb − Y⁻¹_rb Y⁻¹_sa)`, by Jacobi's identity.
    fn double_cofactor(&self, [r, s]: [usize; 2], [a, b]: [usize; 2]) -> Bounded {
        if r == s || a == b {
            return Bounded::default();
        }
        let minor = self.minors[pair(r.min(s), r.max(s))][pair(a.min(b), a.max(b))];
        let swaps = usize::from(r > s) + usize::from(a > b);
        signed(r + s + a + b + swaps, minor)
    }
}

/// A real number and a running bound on its error.
#[derive(Clone, Copy, Debug, Default)]
struct Bounded {
    value: f64,
    error: f64,
}

/// The rounding error of one operation, relative to its result.
const UNIT: f64 = f64::EPSILON / 2.0;

impl Bounded {
    fn exact(value: f64) -> Bounded {
        Bounded { value, error: 0.0 }
    }

    fn sum(terms: impl IntoIterator<Item = Bounded>) -> Bounded {
        terms.into_iter().fold(Bounded::default(), |a, b| a + b)
    }

    /// The quotient. Its error is infinite if the divisor may be zero.
    fn over(self, divisor: Bounded) -> Bounded {
        let value = self.value / divisor.value;
        let smallest = (divisor.value.abs() - divisor.error).max(0.0);
        Bounded {
            value,
            error: (self.error + value.abs() * divisor.error) / smallest + UNIT * value.abs(),
        }
    }
}

impl std::ops::Add for Bounded {
    type Output = Bounded;

    fn add(self, other: Bounded) -> Bounded {
        let value = self.value + other.value;
        Bounded {
            value,
            error: self.error + other.error + UNIT * value.abs(),
        }
    }
}

impl std::ops::Neg for Bounded {
    type Output = Bounded;

    fn neg(self) -> Bounded {
        Bounded {
            value: -self.value,
            error: self.error,
        }
    }
}

impl std::ops::Sub for Bounded {
    type Output = Bounded;

    fn sub(self, other: Bounded) -> Bounded {
        self + -other
    }
}

impl std::ops::Mul for Bounded {
    type Output = Bounded;

    fn mul(self, other: Bounded) -> Bounded {
        let value = self.value * other.value;
        Bounded {
            value,
            error: self.value.abs() * other.error
                + self.error * (other.value.abs() + other.error)
                + UNIT * value.abs(),
        }
    }
}

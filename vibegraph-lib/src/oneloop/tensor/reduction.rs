//! Passarino–Veltman reduction of the covariant coefficients.
//!
//! For `N` propagators the coefficients are defined by (eq. `eq:cdtensor`)
//!
//! ```text
//! T^{μ}    = Σ p_i^μ T_i
//! T^{μν}   = Σ p_i^μ p_j^ν T_ij + g^{μν} T_00
//! T^{μνρ}  = Σ p_i^μ p_j^ν p_k^ρ T_ijk + Σ {g p_i}^{μνρ} T_00i
//! T^{μνρσ} = Σ p_i^μ p_j^ν p_k^ρ p_l^σ T_ijkl + Σ {g p_i p_j}^{μνρσ} T_00ij + {g g}^{μνρσ} T_0000
//! ```
//!
//! with each sum over all index tuples `1 … N−1` and `{…}` the sum over
//! inequivalent index permutations. These are COLLIER's coefficients.
//!
//! Contracting with `2p_k` cancels propagator `k` or `0`, contracting with the
//! metric cancels propagator `0`, and the resulting linear system is solved in
//! `D` dimensions. The one `D`-dependent division is by `2(D + P − 1 − N)`,
//! which is `2(3 + P − N) ≥ 2` at `D = 4` for every rank `P ≥ 2` and `N ≤ 4`;
//! nothing divides by `D − 4`. Its expansion in `ε` against the poles is where
//! the rational terms come from.
//!
//! Five propagators are not reduced this way but to four, without their Gram
//! matrix: see [`super::pentagon`].

use nalgebra::Matrix3;
use num_complex::Complex64;

use super::super::laurent::Laurent;
use super::super::{ScalarIntegralError, ScalarIntegrals};
use super::pentagon::{self, PentagonTable};
use super::{magnitude, Estimate};

/// Most propagators, and highest rank, the reduction covers.
pub const MAX_PROPAGATORS: usize = 5;

/// Most offset momenta: one per propagator but the first.
pub(super) const MAX_MOMENTA: usize = MAX_PROPAGATORS - 1;

/// Most momenta whose Gram matrix is inverted: those of four propagators.
const GRAM_MOMENTA: usize = 3;

/// Why a tensor integral has no value.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum TensorError {
    #[error(transparent)]
    Scalar(#[from] ScalarIntegralError),
    /// The Gram matrix of the listed propagators' offset momenta cannot be
    /// inverted. The list may be a subset of the integral's propagators: the
    /// reduction passes through every lower-point integral.
    #[error("the Gram matrix of propagators {propagators:?} is singular")]
    SingularGram { propagators: Vec<usize> },
    /// The matrix `m_i² + m_j² − (p_i − p_j)²` of five propagators, which their
    /// integral is reduced with, cannot be inverted.
    #[error("the modified Cayley matrix of five propagators is singular")]
    SingularCayley,
    #[error("rank {rank} exceeds the {propagators} propagators")]
    RankTooHigh { rank: usize, propagators: usize },
}

/// The propagators of a one-loop integral: squared masses `m_k²` and
/// invariants `(p_j − p_k)²`, both as exact as the caller knows them.
///
/// The constructors take their arguments in the order of
/// [`ScalarIntegrals`]' methods.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Propagators {
    count: usize,
    masses: [f64; MAX_PROPAGATORS],
    invariants: [[f64; MAX_PROPAGATORS]; MAX_PROPAGATORS],
}

impl Propagators {
    fn new(masses: &[f64], pairs: &[(usize, usize, f64)]) -> Propagators {
        let mut propagators = Propagators {
            count: masses.len(),
            masses: [0.0; MAX_PROPAGATORS],
            invariants: [[0.0; MAX_PROPAGATORS]; MAX_PROPAGATORS],
        };
        propagators.masses[..masses.len()].copy_from_slice(masses);
        for &(j, k, invariant) in pairs {
            propagators.invariants[j][k] = invariant;
            propagators.invariants[k][j] = invariant;
        }
        propagators
    }

    pub fn tadpole(m0: f64) -> Propagators {
        Propagators::new(&[m0], &[])
    }

    pub fn bubble(p10: f64, masses: [f64; 2]) -> Propagators {
        Propagators::new(&masses, &[(1, 0, p10)])
    }

    /// Invariants in the order `p10, p21, p20`.
    pub fn triangle([p10, p21, p20]: [f64; 3], masses: [f64; 3]) -> Propagators {
        Propagators::new(&masses, &[(1, 0, p10), (2, 1, p21), (2, 0, p20)])
    }

    /// The four-propagator integral, with invariants in the order
    /// `p10, p21, p32, p30, p20, p31`.
    pub fn quadrangle([p10, p21, p32, p30, p20, p31]: [f64; 6], masses: [f64; 4]) -> Propagators {
        Propagators::new(
            &masses,
            &[
                (1, 0, p10),
                (2, 1, p21),
                (3, 2, p32),
                (3, 0, p30),
                (2, 0, p20),
                (3, 1, p31),
            ],
        )
    }

    /// The five-propagator integral, with invariants in the order
    /// `p10, p21, p32, p43, p40, p20, p31, p42, p30, p41` of COLLIER's `E0_cll`.
    pub fn pentagon(
        [p10, p21, p32, p43, p40, p20, p31, p42, p30, p41]: [f64; 10],
        masses: [f64; 5],
    ) -> Propagators {
        Propagators::new(
            &masses,
            &[
                (1, 0, p10),
                (2, 1, p21),
                (3, 2, p32),
                (4, 3, p43),
                (4, 0, p40),
                (2, 0, p20),
                (3, 1, p31),
                (4, 2, p42),
                (3, 0, p30),
                (4, 1, p41),
            ],
        )
    }

    /// The number of propagators `N`.
    pub fn count(&self) -> usize {
        self.count
    }

    pub(super) fn mass(&self, k: usize) -> f64 {
        self.masses[k]
    }

    pub(super) fn invariant(&self, j: usize, k: usize) -> f64 {
        self.invariants[j][k]
    }

    /// The same propagators in the same cyclic order, beginning with number
    /// `first`.
    ///
    /// The masses and invariants are moved, not recomputed: one that is
    /// exactly zero stays so.
    ///
    /// # Panics
    ///
    /// If `first` is not the index of a propagator.
    pub fn beginning_with(&self, first: usize) -> Propagators {
        assert!(
            first < self.count,
            "propagator {first} of a {}-point integral",
            self.count
        );
        let from = |k: usize| (first + k) % self.count;
        let mut rotated = *self;
        for j in 0..self.count {
            rotated.masses[j] = self.masses[from(j)];
            for k in 0..self.count {
                rotated.invariants[j][k] = self.invariants[from(j)][from(k)];
            }
        }
        rotated
    }
}

/// How many times each momentum index occurs in a coefficient's name.
pub(super) type Exponents = [usize; MAX_MOMENTA];

/// Number of coefficients `T_{0…0 i…}` over three momenta: 35 without a metric
/// tensor, up to rank four, and up to rank five 20 with one and 4 with two.
const SLOTS: usize = 59;

/// The number of multi-indices over three momenta of degree below `degree`.
const fn below(degree: usize) -> usize {
    degree * (degree + 1) * (degree + 2) / 6
}

/// The position of `T_{0…0 i…}` with `metrics` index pairs `00`, over the first
/// three momenta.
fn slot(metrics: usize, [e1, e2, e3, e4]: Exponents) -> usize {
    debug_assert_eq!(e4, 0);
    let tail = e2 + e3;
    [0, 35, 55][metrics] + below(e1 + tail) + tail * (tail + 1) / 2 + e3
}

/// The multi-indices of degree `degree` over the first `momenta` momenta.
pub(super) fn exponents_of_degree(
    momenta: usize,
    degree: usize,
) -> impl Iterator<Item = Exponents> {
    let last = if momenta == MAX_MOMENTA { degree } else { 0 };
    (0..=last)
        .flat_map(move |e4| {
            let degree = degree - e4;
            (0..=degree)
                .rev()
                .flat_map(move |e1| (0..=degree - e1).map(move |e3| [e1, degree - e1 - e3, e3, e4]))
        })
        .filter(move |exponents| exponents[momenta..].iter().all(|&e| e == 0))
}

pub(super) fn raised(mut exponents: Exponents, index: usize) -> Exponents {
    exponents[index] += 1;
    exponents
}

pub(super) fn lowered(mut exponents: Exponents, index: usize) -> Exponents {
    exponents[index] -= 1;
    exponents
}

/// Coefficients by number of metric tensors and momentum exponents.
pub(super) trait Coefficients {
    fn at(&self, metrics: usize, exponents: Exponents) -> &Estimate;

    fn set(&mut self, metrics: usize, exponents: Exponents, estimate: Estimate);
}

/// The coefficients of one integral of at most four propagators.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Table([Estimate; SLOTS]);

impl Table {
    const ZERO: Table = Table([Estimate::ZERO; SLOTS]);
}

impl Coefficients for Table {
    fn at(&self, metrics: usize, exponents: Exponents) -> &Estimate {
        &self.0[slot(metrics, exponents)]
    }

    fn set(&mut self, metrics: usize, exponents: Exponents, estimate: Estimate) {
        self.0[slot(metrics, exponents)] = estimate;
    }
}

#[derive(Clone, Debug, PartialEq)]
enum AnyTable {
    UpToFour(Box<Table>),
    Five(PentagonTable),
}

/// The covariant coefficients of one tensor integral, for every rank up to
/// [`rank`](Self::rank).
///
/// Those of five propagators from rank two on are a choice. Four independent
/// momenta express the four-dimensional metric tensor, so its coefficients can
/// be traded for others; the ones here need no division by the determinant that
/// this takes. Only the sum over all covariants, contracted with four-dimensional
/// vectors, is comparable with another reduction, and only it has the right
/// `ε`-dependence.
#[derive(Clone, Debug, PartialEq)]
pub struct TensorCoefficients {
    count: usize,
    rank: usize,
    table: AnyTable,
}

impl TensorCoefficients {
    /// The number of propagators `N`.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The highest rank computed.
    pub fn rank(&self) -> usize {
        self.rank
    }

    /// The coefficient with the given indices in any order, as in its usual
    /// name: `&[]` is the scalar integral, `&[0, 0, 1, 2]` is `T_0012`.
    ///
    /// # Panics
    ///
    /// If the name is no coefficient of this integral: an odd number of zeros,
    /// an index of `N` or more, or more indices than the rank computed.
    pub fn get(&self, indices: &[usize]) -> Estimate {
        assert!(
            indices.len() <= self.rank,
            "coefficient {indices:?} exceeds the computed rank {}",
            self.rank
        );
        let mut zeros = 0;
        let mut exponents = [0; MAX_MOMENTA];
        for &index in indices {
            assert!(
                index < self.count,
                "coefficient {indices:?} names momentum {index} of a {}-point integral",
                self.count
            );
            match index {
                0 => zeros += 1,
                _ => exponents[index - 1] += 1,
            }
        }
        assert!(
            zeros % 2 == 0,
            "coefficient {indices:?} has an unpaired zero"
        );
        *self.at(zeros / 2, exponents)
    }

    pub(super) fn at(&self, metrics: usize, exponents: Exponents) -> &Estimate {
        match &self.table {
            AnyTable::UpToFour(table) => table.at(metrics, exponents),
            AnyTable::Five(table) => table.at(metrics, exponents),
        }
    }
}

/// Reduces the tensor integral over `propagators`, for all ranks up to `rank`,
/// to scalar integrals.
///
/// `scalar_precision` is the relative accuracy of `scalars`' values; it seeds
/// the error bounds of the result, except for the integrals that `scalars`
/// gives a bound of their own.
///
/// Integrals whose masses and invariants all vanish are zero in dimensional
/// regularisation and are never asked of `scalars`.
pub fn reduce(
    scalars: &dyn ScalarIntegrals,
    scalar_precision: f64,
    propagators: &Propagators,
    rank: usize,
) -> Result<TensorCoefficients, TensorError> {
    let count = propagators.count;
    if rank > count {
        return Err(TensorError::RankTooHigh {
            rank,
            propagators: count,
        });
    }
    // Indexed by the set of propagators kept, as a bit mask. Removing one
    // propagator gives a smaller mask, so ascending order meets every
    // lower-point integral before the integrals that need it.
    let mut tables = vec![Table::ZERO; 1 << count];
    let full = (1 << count) - 1;
    let five = count == MAX_PROPAGATORS;
    for kept in 1..=(if five { full - 1 } else { full }) {
        let removed = count - (kept as u32).count_ones() as usize;
        let needed = if five && removed == 1 {
            // A scalar pentagon is a sum of scalar boxes.
            Some((rank.saturating_sub(1), rank))
        } else {
            rank.checked_sub(removed).map(|rank| (rank, rank))
        };
        if let Some((rank, metric_rank)) = needed {
            tables[kept] = Subintegral::new(propagators, kept).coefficients(
                scalars,
                scalar_precision,
                rank,
                metric_rank,
                &tables,
            )?;
        }
    }
    let table = if five && Subintegral::new(propagators, full).is_scaleless() {
        AnyTable::Five(PentagonTable::zero())
    } else if five {
        let boxes = std::array::from_fn(|removed| &tables[full & !(1 << removed)]);
        AnyTable::Five(pentagon::reduce_to_boxes(propagators, boxes, rank)?)
    } else {
        AnyTable::UpToFour(Box::new(tables[full]))
    };
    Ok(TensorCoefficients { count, rank, table })
}

/// The coefficients, on an integral's own `momenta`, of the integral without its
/// first propagator, for every degree up to `degree(metrics)`.
///
/// The table `shifted` refers to the loop momentum `q + p_1`; eq. `TNaux`
/// undoes the shift, one index `1` at a time.
pub(super) fn undo_shift(
    result: &mut impl Coefficients,
    shifted: &Table,
    momenta: usize,
    metrics: std::ops::RangeInclusive<usize>,
    degree: impl Fn(usize) -> usize,
) {
    for metrics in metrics {
        for degree in 0..=degree(metrics) {
            for ones in 0..=degree {
                for exponents in
                    exponents_of_degree(momenta, degree).filter(|exponents| exponents[0] == ones)
                {
                    let value = if ones == 0 {
                        let [_, e2, e3, e4] = exponents;
                        *shifted.at(metrics, [e2, e3, e4, 0])
                    } else {
                        let rest = lowered(exponents, 0);
                        let mut sum = Estimate::ZERO;
                        sum.add_real(-1.0, 1.0, result.at(metrics, rest));
                        for r in 1..momenta {
                            sum.add_real(-1.0, 1.0, result.at(metrics, raised(rest, r)));
                        }
                        sum
                    };
                    result.set(metrics, exponents, value);
                }
            }
        }
    }
}

/// A kinematic combination and the size of the terms it was summed from.
#[derive(Clone, Copy, Default)]
struct Combination {
    value: f64,
    scale: f64,
}

impl Combination {
    fn sum(terms: [f64; 3]) -> Combination {
        Combination {
            value: terms.iter().sum(),
            scale: terms.iter().map(|term| term.abs()).sum(),
        }
    }
}

/// The integral over a subset of the propagators, relative to the first of
/// them: its momenta are the offsets `p_k − p_base` of the others.
struct Subintegral<'a> {
    propagators: &'a Propagators,
    kept: usize,
    members: [usize; MAX_PROPAGATORS],
    count: usize,
}

impl Subintegral<'_> {
    fn new(propagators: &Propagators, kept: usize) -> Subintegral<'_> {
        let mut members = [0; MAX_PROPAGATORS];
        let mut count = 0;
        for k in (0..MAX_PROPAGATORS).filter(|k| kept & (1 << k) != 0) {
            members[count] = k;
            count += 1;
        }
        Subintegral {
            propagators,
            kept,
            members,
            count,
        }
    }

    fn mass(&self, i: usize) -> f64 {
        self.propagators.masses[self.members[i]]
    }

    fn invariant(&self, i: usize, j: usize) -> f64 {
        self.propagators.invariants[self.members[i]][self.members[j]]
    }

    fn is_scaleless(&self) -> bool {
        (0..self.count).all(|i| self.mass(i) == 0.0 && (0..i).all(|j| self.invariant(i, j) == 0.0))
    }

    fn scalar(
        &self,
        scalars: &dyn ScalarIntegrals,
        scalar_precision: f64,
    ) -> Result<Estimate, ScalarIntegralError> {
        let m = |i| self.mass(i);
        let p = |i, j| self.invariant(i, j);
        let (value, precision) = match self.count {
            1 => (scalars.a0(m(0))?, None),
            2 => (scalars.b0(p(1, 0), m(0), m(1))?, None),
            3 => scalars.c0_with_precision([p(1, 0), p(2, 1), p(2, 0)], [m(0), m(1), m(2)])?,
            _ => scalars.d0_with_precision(
                [p(1, 0), p(2, 1), p(3, 2), p(3, 0), p(2, 0), p(3, 1)],
                [m(0), m(1), m(2), m(3)],
            )?,
        };
        Ok(Estimate::with_precision(
            value,
            precision.unwrap_or(scalar_precision),
        ))
    }

    /// Every coefficient up to `rank`, and those with a metric tensor up to
    /// `metric_rank`, which may exceed `rank` by one, given the tables of the
    /// integrals with one propagator fewer up to `rank − 1`.
    fn coefficients(
        &self,
        scalars: &dyn ScalarIntegrals,
        scalar_precision: f64,
        rank: usize,
        metric_rank: usize,
        tables: &[Table],
    ) -> Result<Table, TensorError> {
        debug_assert!(metric_rank == rank || metric_rank == rank + 1);
        let mut table = Table::ZERO;
        if self.is_scaleless() {
            return Ok(table);
        }
        table.set(0, [0; MAX_MOMENTA], self.scalar(scalars, scalar_precision)?);
        if rank == 0 {
            return Ok(table);
        }

        let momenta = self.count - 1;
        let first_removed = self.first_removed(tables, rank - 1);
        let mut f = [Combination::default(); GRAM_MOMENTA];
        for (n, f) in f.iter_mut().enumerate().take(momenta) {
            *f = Combination::sum([self.invariant(n + 1, 0), -self.mass(n + 1), self.mass(0)]);
        }
        let light_like_bubble = momenta == 1 && self.invariant(1, 0) == 0.0;
        let gram = if momenta == 0 || light_like_bubble {
            None
        } else {
            Some(self.gram(&f)?)
        };

        let highest = rank;
        for rank in 1..=metric_rank {
            for metrics in 1..=rank / 2 {
                for exponents in exponents_of_degree(momenta, rank - 2 * metrics) {
                    let value = self.metric_coefficient(
                        &table,
                        &first_removed,
                        &f,
                        rank,
                        metrics,
                        exponents,
                    );
                    table.set(metrics, exponents, value);
                }
            }
            if rank > highest {
                continue;
            }
            if let Some(gram) = &gram {
                self.momentum_coefficients(&mut table, tables, &first_removed, gram, rank);
            } else if light_like_bubble {
                let value =
                    light_like_bubble_coefficient(scalars.mu2(), self.mass(0), self.mass(1), rank);
                table.set(0, [rank, 0, 0, 0], value);
            }
        }
        Ok(table)
    }

    /// `T_{00…}` with `metrics` pairs `00` from eq. `PVrecursionD1`:
    ///
    /// `2(D + P − 1 − N) T_{00J} = T_J(0) + 2m_0² T_J + Σ_n f_n T_{nJ}`,
    ///
    /// where `(0)` marks the integral without the first propagator. The
    /// `(D − 4) T_{00J}` that the paper keeps on the right is resummed into the
    /// prefactor, whose expansion then acts on every pole.
    fn metric_coefficient(
        &self,
        table: &Table,
        first_removed: &Table,
        f: &[Combination; GRAM_MOMENTA],
        rank: usize,
        metrics: usize,
        exponents: Exponents,
    ) -> Estimate {
        let mut sum = Estimate::ZERO;
        sum.add_real(1.0, 1.0, first_removed.at(metrics - 1, exponents));
        let mass = 2.0 * self.mass(0);
        sum.add_real(mass, mass, table.at(metrics - 1, exponents));
        for (n, f) in f.iter().enumerate().take(self.count - 1) {
            let term = table.at(metrics - 1, raised(exponents, n));
            sum.add_real(f.value, f.scale, term);
        }
        // 1/(2(a − 2ε)) with a = 3 + P − N.
        let a = (3 + rank - self.count) as f64;
        let taylor = [0.5 / a, 1.0 / (a * a), 2.0 / (a * a * a)];
        Estimate {
            value: sum.value.times_analytic(taylor.map(real)),
            error: sum.error * taylor.iter().sum::<f64>(),
        }
    }

    /// The coefficients of rank `rank` without a metric tensor, by solving the
    /// Gram system of eq. `PVrecursionD2`:
    ///
    /// `Σ_m Z_nm T_{mJ} = T_J(n) − T_J(0) − f_n T_J − 2 Σ_r δ_{n j_r} T_{00 J∖j_r}`.
    ///
    /// A coefficient with mixed indices is reached from several `J`; the
    /// solution with the smallest error bound is kept.
    fn momentum_coefficients(
        &self,
        table: &mut Table,
        tables: &[Table],
        first_removed: &Table,
        gram: &Gram,
        rank: usize,
    ) {
        let momenta = self.count - 1;
        let mut found = [false; SLOTS];
        for exponents in exponents_of_degree(momenta, rank - 1) {
            let mut own = [(0.0, Estimate::ZERO); GRAM_MOMENTA];
            for (n, own) in own.iter_mut().enumerate().take(momenta) {
                *own = if exponents[n] == 0 {
                    let mut remaining = [0; MAX_MOMENTA];
                    for (position, m) in (0..momenta).filter(|&m| m != n).enumerate() {
                        remaining[position] = exponents[m];
                    }
                    let without_n = &tables[self.kept & !(1 << self.members[n + 1])];
                    (1.0, *without_n.at(0, remaining))
                } else {
                    let weight = -2.0 * exponents[n] as f64;
                    (weight, *table.at(1, lowered(exponents, n)))
                };
            }
            let solution = gram.solve(
                &own[..momenta],
                first_removed.at(0, exponents),
                table.at(0, exponents),
            );
            for (m, &solution) in solution.iter().enumerate().take(momenta) {
                let target = raised(exponents, m);
                let index = slot(0, target);
                if !found[index] || solution.error < table.0[index].error {
                    table.0[index] = solution;
                    found[index] = true;
                }
            }
        }
    }

    /// The coefficients, on this integral's own momenta, of the integral
    /// without the first propagator.
    fn first_removed(&self, tables: &[Table], rank: usize) -> Table {
        let mut result = Table::ZERO;
        if self.count > 1 {
            let shifted = &tables[self.kept & !(1 << self.members[0])];
            let degree = |metrics| rank - 2 * metrics;
            undo_shift(&mut result, shifted, self.count - 1, 0..=rank / 2, degree);
        }
        result
    }

    fn gram(&self, f: &[Combination; GRAM_MOMENTA]) -> Result<Gram, TensorError> {
        let momenta = self.count - 1;
        // Unused rows are those of the unit matrix, which leaves the block of
        // the momenta that exist, and its inverse, alone.
        let mut matrix = Matrix3::identity();
        let mut scale = Matrix3::identity();
        for i in 0..momenta {
            for j in 0..momenta {
                let entry = Combination::sum([
                    self.invariant(i + 1, 0),
                    self.invariant(j + 1, 0),
                    -self.invariant(i + 1, j + 1),
                ]);
                matrix[(i, j)] = entry.value;
                scale[(i, j)] = entry.scale;
            }
        }
        match matrix.full_piv_lu().try_inverse() {
            Some(inverse) if inverse.iter().all(|entry| entry.is_finite()) => {
                Ok(Gram::new(&matrix, &inverse, &scale, f, momenta))
            }
            _ => Err(TensorError::SingularGram {
                propagators: self.members[..self.count].to_vec(),
            }),
        }
    }
}

/// The inverse of the Gram matrix `Z_ij = 2 p_i·p_j` (eq. `matrixZ`), and what
/// solving with it needs.
struct Gram {
    inverse: Matrix3<f64>,
    /// Entry by entry, at least `|Z⁻¹ Z − 1|` for the inverse held here and the
    /// `Z` of the unrounded invariants.
    defect: Matrix3<f64>,
    /// `Σ_n Z⁻¹_mn`.
    row_sums: [Combination; GRAM_MOMENTA],
    /// `Σ_n Z⁻¹_mn f_n`.
    f_projections: [Combination; GRAM_MOMENTA],
}

impl Gram {
    /// From the matrix, an approximate inverse, and the size of the invariants
    /// each entry was summed from.
    ///
    /// Elimination leaves `Z X − 1` at rounding size, but the solution `X·rhs`
    /// is off by `X Z − 1`, which can be larger by the condition number. One
    /// Newton step brings that down to rounding too, and what remains is
    /// measured, not assumed.
    fn new(
        matrix: &Matrix3<f64>,
        approximate: &Matrix3<f64>,
        scale: &Matrix3<f64>,
        f: &[Combination; GRAM_MOMENTA],
        momenta: usize,
    ) -> Gram {
        let unit = Matrix3::identity();
        let inverse = approximate + (unit - approximate * matrix) * approximate;
        let defect = (unit - inverse * matrix).abs() + inverse.abs() * scale * (2.0 * f64::EPSILON);
        let mut row_sums = [Combination::default(); GRAM_MOMENTA];
        let mut f_projections = [Combination::default(); GRAM_MOMENTA];
        for m in 0..momenta {
            for n in 0..momenta {
                let entry = inverse[(m, n)];
                row_sums[m].value += entry;
                row_sums[m].scale += entry.abs();
                f_projections[m].value += entry * f[n].value;
                f_projections[m].scale += entry.abs() * f[n].scale;
            }
        }
        Gram {
            inverse,
            defect,
            row_sums,
            f_projections,
        }
    }

    /// `x_m = Σ_n Z⁻¹_mn (own_n − first_removed − f_n lower_rank)`, each `own_n`
    /// a weight and a term.
    ///
    /// The last two terms are common to all rows. Their weights are summed over
    /// `n` first: the error of such a term moves every row together, and
    /// bounding the rows separately would overstate its effect by more at each
    /// rank.
    ///
    /// The solution is off by [`defect`](Self::defect)` · x`, whatever the
    /// errors of the terms.
    fn solve(
        &self,
        own: &[(f64, Estimate)],
        first_removed: &Estimate,
        lower_rank: &Estimate,
    ) -> [Estimate; GRAM_MOMENTA] {
        let momenta = own.len();
        let mut solution = [Estimate::ZERO; GRAM_MOMENTA];
        for (m, x) in solution.iter_mut().enumerate().take(momenta) {
            for (n, (weight, term)) in own.iter().enumerate() {
                let weight = self.inverse[(m, n)] * weight;
                x.add_real(weight, weight.abs(), term);
            }
            let (row, projection) = (self.row_sums[m], self.f_projections[m]);
            x.add_real(-row.value, row.scale, first_removed);
            x.add_real(-projection.value, projection.scale, lower_rank);
        }
        let sizes = solution.map(|x| magnitude(x.value));
        for (m, x) in solution.iter_mut().enumerate().take(momenta) {
            for (k, size) in sizes.iter().enumerate().take(momenta) {
                x.error += self.defect[(m, k)] * size;
            }
        }
        solution
    }
}

fn real(x: f64) -> Complex64 {
    Complex64::new(x, 0.0)
}

/// Below this `|x|` the finite sum for `f_n(x)` is used, above it the series.
/// The sum loses about `|x|^{n+1}` to cancellation.
const SERIES_THRESHOLD: f64 = 2.0;

/// `B_{1…1}` with `rank` indices for a light-like momentum, `p_1² = 0`, where
/// the Gram matrix vanishes identically (eq. `eq:b1`):
///
/// `B_{1…1} = (−1)ⁿ/(n+1) · {1/ε + ln(μ²/m_0²) − f_n(x)}`, `x = m_0²/(m_0² − m_1²)`,
///
/// with `f_n` from eq. `eq:fn`. At least one mass is non-zero.
fn light_like_bubble_coefficient(mu2: f64, m0: f64, m1: f64, rank: usize) -> Estimate {
    let n = rank as i32;
    let harmonic = |x: f64| -> f64 { (0..=n).map(|l| x.powi(n - l) / (l + 1) as f64).sum() };
    let (finite, loss) = if m0 == 0.0 {
        ((mu2 / m1).ln() + harmonic(0.0), 1.0)
    } else if m1 == 0.0 {
        ((mu2 / m0).ln() + harmonic(1.0), 1.0)
    } else if m0 == m1 {
        ((mu2 / m0).ln(), 1.0)
    } else {
        let x = m0 / (m0 - m1);
        if x.abs() < SERIES_THRESHOLD {
            let power = x.powi(n + 1);
            let value = (mu2 / m1).ln() + power * (m1 / m0).ln() + harmonic(x);
            (value, 1.0 + power.abs())
        } else {
            let mut series = 0.0;
            let mut power = 1.0 / x;
            let mut l = n + 1;
            while power.abs() > f64::EPSILON {
                series += power / (l + 1) as f64;
                power /= x;
                l += 1;
            }
            ((mu2 / m1).ln() - series, 1.0)
        }
    };
    let sign = if rank.is_multiple_of(2) { 1.0 } else { -1.0 };
    let value = Laurent {
        double_pole: Complex64::ZERO,
        single_pole: real(1.0),
        finite: real(finite),
    } * (sign / (n + 1) as f64);
    Estimate::with_precision(value, 8.0 * f64::EPSILON * loss)
}

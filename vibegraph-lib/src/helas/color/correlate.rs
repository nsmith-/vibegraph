//! Colour correlations between external legs: the exact matrices
//! `⟨f|T_i·T_k|f'⟩` over a subprocess's colour-flow basis.
//!
//! `T_i` is the colour charge of leg `i`, the operator that attaches one soft
//! gluon to that leg (Catani and Seymour, hep-ph/9605323, Eqs. `colam` and
//! `ccamp`). Acting on an amplitude `M^{…a…}` it produces `T^c_{ba} M^{…a…}`, one
//! new adjoint index `c`, with
//!
//! | leg, in the all-outgoing crossing | `T^c_{ba}` | on a basis key |
//! |---|---|---|
//! | `3` (outgoing quark, incoming antiquark) | `t^c_{ba}` | `T([c, A], i, j)` |
//! | `3̄` (outgoing antiquark, incoming quark) | `−t^c_{ab}` | `−T([A, c], i, j)` |
//! | `8` (gluon, either way) | `i f_{bca}` | `…b,c… − …c,b…` |
//!
//! The crossing is the one the basis keys are written in: a `T(A, i, j)` carries at
//! `i` the leg with a `3` index in the all-outgoing crossing, so an incoming
//! particle's representation is conjugated before it selects its row. Colour
//! conservation, `Σ_k T_k |f⟩ = 0`, holds for every flow separately because each
//! basis key is an SU(3) invariant.
//!
//! The matrices are built as overlaps of the charged flows,
//! `⟨f|T_i·T_k|f'⟩ = ⟨T_i f|T_k f'⟩`, which the Hermiticity of the generators makes
//! equal to the operator form. The bra and the ket then go through the same
//! contraction as an entry of the colour-factor matrix, with `c` standing as one
//! more external gluon. Every coefficient that appears is real, so the matrices are
//! real and symmetric in `(f, f')`.

use std::collections::HashMap;

use num_rational::Ratio;
use num_traits::{CheckedAdd, CheckedMul, FromPrimitive, Zero};
use thiserror::Error;

use super::coeff::ColorCoeff;
use super::colorize::{cf_entry, NC};
use super::factor::{ColorFactor, ColorString, ImmutableString};
use super::flow_tags::LegColor;
use super::tensor::{ColorTensor, Idx, TensorKind};
use crate::helas::repr::color::ColorRep;
use crate::helas::repr::{Real, C};

/// Why a subprocess has no colour-correlated squared amplitude here.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ColorCorrelationError {
    /// The squared-order selection keeps only some interference terms of `|M|²`,
    /// so its squared amplitude is not `⟨M|M⟩` of one colour vector.
    #[error(
        "colour correlations need the whole |M|²: the squared-order selection '{0}' keeps only \
         some of its interference terms"
    )]
    SquaredOrderSplit(String),
    /// The evaluator sums only the helicities that survive in the partonic
    /// centre-of-mass frame, and correlated amplitudes are evaluated at momenta in
    /// other frames.
    #[error("colour correlations need every helicity combination: this evaluator is pruned")]
    PrunedHelicities,
    /// An external leg carries a representation whose colour charge is not
    /// implemented (a sextet).
    #[error("no colour charge for external leg {} in the {rep:?}", .leg + 1)]
    UnsupportedLeg {
        /// The leg's position in the process, from 0.
        leg: usize,
        /// The representation of the leg's particle.
        rep: ColorRep,
    },
    /// A colour flow holds a baryonic or sextet tensor, which the charges do not
    /// act on.
    #[error("no colour charge acts on the {kind:?} tensor of colour flow {}", .flow + 1)]
    UnsupportedStructure {
        /// The flow's position in the basis, from 0.
        flow: usize,
        /// The offending tensor.
        kind: TensorKind,
    },
    /// A flow does not carry the leg's colour index in the position its
    /// representation and direction call for.
    #[error(
        "colour flow {} does not carry external leg {} as a {rep:?} of the all-outgoing crossing",
        .flow + 1,
        .leg + 1
    )]
    MisplacedIndex {
        /// The flow's position in the basis, from 0.
        flow: usize,
        /// The leg's position in the process, from 0.
        leg: usize,
        /// The leg's representation in the all-outgoing crossing.
        rep: ColorRep,
    },
}

/// The coloured external legs of a subprocess and the numbering of their pairs.
///
/// Legs are named by their position in the process (incoming first, from 0). The
/// pairs are the unordered pairs of distinct coloured legs, in lexicographic order
/// of `(i, k)` with `i < k`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColoredLegPairs {
    legs: Vec<usize>,
    casimirs: Vec<Ratio<i64>>,
}

impl ColoredLegPairs {
    fn of(legs: &[LegColor]) -> Result<Self, ColorCorrelationError> {
        let mut pairs = ColoredLegPairs {
            legs: Vec::new(),
            casimirs: Vec::new(),
        };
        for (leg, color) in legs.iter().enumerate() {
            let casimir = match color.rep {
                ColorRep::Singlet => continue,
                ColorRep::Triplet | ColorRep::AntiTriplet => Ratio::new(NC * NC - 1, 2 * NC),
                ColorRep::Octet => Ratio::from_integer(NC),
                rep @ (ColorRep::Sextet | ColorRep::AntiSextet) => {
                    return Err(ColorCorrelationError::UnsupportedLeg { leg, rep })
                }
            };
            pairs.legs.push(leg);
            pairs.casimirs.push(casimir);
        }
        Ok(pairs)
    }

    /// The coloured legs, ascending.
    pub fn legs(&self) -> &[usize] {
        &self.legs
    }

    /// The number of pairs, `n(n−1)/2` for `n` coloured legs.
    pub fn len(&self) -> usize {
        self.legs.len() * self.legs.len().saturating_sub(1) / 2
    }

    /// Whether there is no pair: fewer than two coloured legs.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The pairs `(i, k)`, `i < k`, in index order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.legs
            .iter()
            .enumerate()
            .flat_map(|(a, &i)| self.legs[a + 1..].iter().map(move |&k| (i, k)))
    }

    /// The index of the pair of legs `i` and `k`, in either order. `None` where the
    /// two are one leg (`T_i·T_i` is [`casimir`](Self::casimir)) or either is not a
    /// coloured leg.
    pub fn index(&self, i: usize, k: usize) -> Option<usize> {
        let (a, b) = (self.position(i)?, self.position(k)?);
        let (a, b) = (a.min(b), a.max(b));
        // The `a` earlier rows hold n−1, n−2, …, n−a pairs.
        (a != b).then(|| a * (2 * self.legs.len() - a - 1) / 2 + (b - a - 1))
    }

    /// `C_i = T_i·T_i` of a coloured leg: `C_F = 4/3` for a quark or antiquark,
    /// `C_A = 3` for a gluon. `None` for a colourless leg.
    pub fn casimir(&self, leg: usize) -> Option<Ratio<i64>> {
        self.position(leg).map(|p| self.casimirs[p])
    }

    fn position(&self, leg: usize) -> Option<usize> {
        self.legs.binary_search(&leg).ok()
    }
}

/// The exact matrices `⟨f|T_i·T_k|f'⟩` of a subprocess, one per pair of coloured
/// external legs, over the colour flows the evaluator's JAMPs are indexed by.
///
/// With `J_f` the JAMPs, `Σ_{ff'} J_f* ⟨f|T_i·T_k|f'⟩ J_f'` is the colour-correlated
/// squared amplitude; the matrices are real and symmetric, so the side the
/// conjugate stands on does not matter.
#[derive(Clone, Debug)]
pub struct ColorCorrelations {
    /// Every external leg's colour, which the matrices belong to.
    legs: Vec<LegColor>,
    pairs: ColoredLegPairs,
    n_flows: usize,
    /// Pair-major, then row-major over flows.
    matrices: Vec<Ratio<i64>>,
}

impl ColorCorrelations {
    /// Build the matrices for the flows keyed by `structures`, on external legs of
    /// the colours `legs`.
    pub(crate) fn build(
        structures: &[ImmutableString],
        legs: &[LegColor],
    ) -> Result<Self, ColorCorrelationError> {
        let pairs = ColoredLegPairs::of(legs)?;
        let mut overlaps = Overlaps::default();
        // `charged[l][f]` is `T_l|f⟩` of the l-th coloured leg.
        let charged = pairs
            .legs
            .iter()
            .map(|&leg| {
                structures
                    .iter()
                    .enumerate()
                    .map(|(flow, key)| {
                        let terms = apply_charge(key, flow, leg, legs)?;
                        Ok(terms
                            .into_iter()
                            .map(|(key, q)| (overlaps.intern(key), q))
                            .collect())
                    })
                    .collect::<Result<Vec<Vec<(usize, Ratio<i64>)>>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;

        let n = structures.len();
        let mut matrices = vec![Ratio::zero(); pairs.len() * n * n];
        let mut at = 0;
        for i in 0..charged.len() {
            for k in i + 1..charged.len() {
                let matrix = &mut matrices[at * n * n..(at + 1) * n * n];
                for f in 0..n {
                    for g in f..n {
                        let entry = overlaps.of(&charged[i][f], &charged[k][g]);
                        matrix[f * n + g] = entry;
                        matrix[g * n + f] = entry;
                    }
                }
                at += 1;
            }
        }
        Ok(ColorCorrelations {
            legs: legs.to_vec(),
            pairs,
            n_flows: n,
            matrices,
        })
    }

    /// The coloured legs and the numbering of their pairs.
    pub fn pairs(&self) -> &ColoredLegPairs {
        &self.pairs
    }

    /// The number of colour flows.
    pub fn n_flows(&self) -> usize {
        self.n_flows
    }

    /// The matrix of one pair, row-major over flows
    /// (`[f * n_flows + f']`), at `Nc = 3`. `pair` is a [`ColoredLegPairs::index`].
    pub fn matrix(&self, pair: usize) -> &[Ratio<i64>] {
        let size = self.n_flows * self.n_flows;
        &self.matrices[pair * size..(pair + 1) * size]
    }

    /// The matrices as scalars of the field `F`, for evaluation.
    pub fn bind<F: Real + FromPrimitive>(&self) -> BoundColorCorrelations<F> {
        BoundColorCorrelations {
            legs: self.legs.clone(),
            pairs: self.pairs.clone(),
            n_flows: self.n_flows,
            weights: self
                .matrices
                .iter()
                .map(|r| {
                    F::from_i64(*r.numer()).expect("correlation numerator convertible to scalar")
                        / F::from_i64(*r.denom())
                            .expect("correlation denominator convertible to scalar")
                })
                .collect(),
        }
    }
}

/// [`ColorCorrelations`] at scalar precision `F`: what
/// [`BoundAmplitude::eval_color_correlated_m2`](crate::helas::eval::BoundAmplitude::eval_color_correlated_m2)
/// contracts the JAMPs with.
#[derive(Clone, Debug)]
pub struct BoundColorCorrelations<F: Real> {
    legs: Vec<LegColor>,
    pairs: ColoredLegPairs,
    n_flows: usize,
    weights: Box<[F]>,
}

impl<F: Real> BoundColorCorrelations<F> {
    /// The coloured legs and the numbering of their pairs.
    pub fn pairs(&self) -> &ColoredLegPairs {
        &self.pairs
    }

    /// The number of colour flows.
    pub fn n_flows(&self) -> usize {
        self.n_flows
    }

    /// Whether these are matrices over `n_flows` flows on external legs of the colours
    /// `legs`.
    pub(crate) fn belong_to(&self, legs: &[LegColor], n_flows: usize) -> bool {
        self.n_flows == n_flows && self.legs == legs
    }

    /// Add `Σ_{ff'} ⟨f|T_i·T_k|f'⟩ J_f* J_f'` of every pair to `out`, for one colour
    /// vector: `jamp(f)` is its component on flow `f`.
    pub(crate) fn accumulate(&self, jamp: impl Fn(usize) -> C<F>, out: &mut [F]) {
        let n = self.n_flows;
        for (acc, matrix) in out.iter_mut().zip(self.weights.chunks_exact(n * n)) {
            for (f, row) in matrix.chunks_exact(n).enumerate() {
                let mut ket = C::new(F::zero(), F::zero());
                for (g, &w) in row.iter().enumerate() {
                    ket = ket + jamp(g).scale(w);
                }
                *acc = *acc + (jamp(f).conj() * ket).re;
            }
        }
    }
}

/// `T_leg` applied to one basis key: the charged flow as a sum of basis-like keys
/// with exact real coefficients, the emitted gluon carrying the index one past the
/// last external leg.
fn apply_charge(
    key: &ImmutableString,
    flow: usize,
    leg: usize,
    legs: &[LegColor],
) -> Result<Vec<(ImmutableString, Ratio<i64>)>, ColorCorrelationError> {
    if let Some(&(kind, _)) = key
        .iter()
        .find(|(kind, _)| !matches!(kind, TensorKind::One | TensorKind::T | TensorKind::Tr))
    {
        return Err(ColorCorrelationError::UnsupportedStructure { flow, kind });
    }
    let color = legs[leg];
    let rep = if color.incoming {
        color.rep.anti()
    } else {
        color.rep
    };
    let misplaced = ColorCorrelationError::MisplacedIndex { flow, leg, rep };

    let gluon = legs.len() as Idx + 1;
    let external = leg as Idx + 1;
    // A basis key is fully reduced, so it carries no summed index of its own.
    const SUMMED: Idx = -1;
    let generator = match rep {
        ColorRep::Triplet => ColorString::new(vec![ColorTensor::T(vec![gluon], external, SUMMED)]),
        ColorRep::AntiTriplet => ColorString {
            coeff: ColorCoeff::rational(-1, 1),
            tensors: vec![ColorTensor::T(vec![gluon], SUMMED, external)],
        },
        ColorRep::Octet => ColorString {
            coeff: ColorCoeff {
                imag: true,
                ..ColorCoeff::one()
            },
            tensors: vec![ColorTensor::F(external, gluon, SUMMED)],
        },
        ColorRep::Singlet | ColorRep::Sextet | ColorRep::AntiSextet => {
            return Err(ColorCorrelationError::UnsupportedLeg {
                leg,
                rep: color.rep,
            })
        }
    };

    let opened: ImmutableString = key
        .iter()
        .map(|(kind, idx)| {
            let idx = idx
                .iter()
                .map(|&i| if i == external { SUMMED } else { i })
                .collect();
            (*kind, idx)
        })
        .collect();
    let mut product = generator;
    product
        .tensors
        .extend(ColorString::from_immutable(&opened).tensors);

    let mut terms: Vec<(ImmutableString, Ratio<i64>)> = Vec::new();
    for cs in &ColorFactor(vec![product]).full_simplify().0 {
        // A generator that met no matching index leaves the summed index open.
        if cs.tensors.iter().any(|t| t.indices().contains(&SUMMED)) {
            return Err(misplaced);
        }
        assert!(
            !cs.coeff.imag,
            "a colour charge acts on a basis key with real coefficients"
        );
        let key = cs.to_immutable();
        let q = cs.coeff.eval_nc(NC);
        match terms.iter_mut().find(|(k, _)| *k == key) {
            Some((_, sum)) => *sum = add(*sum, q),
            None => terms.push((key, q)),
        }
    }
    terms.retain(|(_, q)| !q.is_zero());
    Ok(terms)
}

/// Overlaps of charged flows, each distinct pair of keys contracted once.
#[derive(Default)]
struct Overlaps {
    ids: HashMap<ImmutableString, usize>,
    keys: Vec<ImmutableString>,
    known: HashMap<(usize, usize), Ratio<i64>>,
}

impl Overlaps {
    fn intern(&mut self, key: ImmutableString) -> usize {
        let keys = &mut self.keys;
        *self.ids.entry(key).or_insert_with_key(|key| {
            keys.push(key.clone());
            keys.len() - 1
        })
    }

    /// `⟨a|b⟩` of two sums of interned keys. The keys' overlaps are real, so each
    /// is symmetric.
    fn of(&mut self, a: &[(usize, Ratio<i64>)], b: &[(usize, Ratio<i64>)]) -> Ratio<i64> {
        let mut sum = Ratio::zero();
        for &(x, qx) in a {
            for &(y, qy) in b {
                let pair = (x.min(y), x.max(y));
                let keys = &self.keys;
                let overlap = *self
                    .known
                    .entry(pair)
                    .or_insert_with(|| cf_entry(&keys[pair.0], &keys[pair.1]));
                sum = add(sum, mul(mul(qx, qy), overlap));
            }
        }
        sum
    }
}

fn add(a: Ratio<i64>, b: Ratio<i64>) -> Ratio<i64> {
    a.checked_add(&b)
        .expect("colour correlation: i64 overflow in a sum")
}

fn mul(a: Ratio<i64>, b: Ratio<i64>) -> Ratio<i64> {
    a.checked_mul(&b)
        .expect("colour correlation: i64 overflow in a product")
}

#[cfg(test)]
#[path = "correlate_tests.rs"]
mod tests;

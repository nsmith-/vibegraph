//! Color strings, color factors, and the fixpoint simplification engine.
//!
//! A [`ColorString`] is a [`ColorCoeff`] times an ordered product of
//! [`ColorTensor`]s; a [`ColorFactor`] is a sum of color strings. The engine
//! ports MadGraph's `ColorString.simplify` / `ColorFactor.simplify` /
//! `full_simplify` faithfully: single-object rules are applied before pair
//! rules, only the first applicable rewrite fires per pass, similar strings
//! are merged, and the whole factor is iterated to a fixed point.
//! One order is fixed here that MadGraph leaves to its index numbers: which two
//! epsilon tensors are paired first ([`ColorString::next_epsilon_pair`]).

use super::coeff::ColorCoeff;
use super::tensor::{ColorTensor, Idx, TensorKind};

/// Upper bound on simplification passes. The SU(3) rules strictly reduce the
/// structures they touch, so a real computation converges far below this; a
/// blown limit means a rule is cycling and is worth a loud failure.
const MAX_PASSES: usize = 100_000;

/// One term of a [`ColorFactor`]: a scalar coefficient times a product of
/// color tensors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ColorString {
    pub(crate) coeff: ColorCoeff,
    pub(crate) tensors: Vec<ColorTensor>,
}

/// A color string in the immutable form MadGraph uses as a basis key: the
/// tensors as `(kind, indices)` pairs, sorted. The scalar coefficient is *not*
/// part of the key.
pub type ImmutableString = Vec<(TensorKind, Vec<Idx>)>;

impl ColorString {
    /// A string of the given tensors with unit coefficient.
    pub(crate) fn new(tensors: Vec<ColorTensor>) -> Self {
        ColorString {
            coeff: ColorCoeff::one(),
            tensors,
        }
    }

    /// A tensor-free string carrying only a scalar coefficient.
    pub(crate) fn scalar(coeff: ColorCoeff) -> Self {
        ColorString {
            coeff,
            tensors: Vec::new(),
        }
    }

    /// Multiply in place by another string: coefficients combine and the other
    /// string's tensors are appended.
    fn product(&mut self, other: &ColorString) {
        self.coeff = self.coeff.mul(&other.coeff);
        self.tensors.extend(other.tensors.iter().cloned());
    }

    /// Sort the tensors by their flattened index arrays (stable), matching
    /// MadGraph's within-string ordering.
    fn sort_tensors(&mut self) {
        self.tensors.sort_by_key(|a| a.indices());
    }

    /// Complex conjugate: conjugate the coefficient and every tensor.
    pub(crate) fn conj(&self) -> ColorString {
        ColorString {
            coeff: self.coeff.conj(),
            tensors: self.tensors.iter().map(ColorTensor::conj).collect(),
        }
    }

    /// Reconstruct a unit-coefficient string from an immutable representation
    /// (the inverse of [`ColorString::to_immutable`]). A lone `ColorOne` entry
    /// yields an empty tensor product.
    pub(crate) fn from_immutable(rep: &ImmutableString) -> ColorString {
        let tensors = rep
            .iter()
            .filter(|(kind, _)| *kind != TensorKind::One)
            .map(|(kind, idxs)| ColorTensor::from_immutable(*kind, idxs))
            .collect();
        ColorString {
            coeff: ColorCoeff::one(),
            tensors,
        }
    }

    /// The immutable (basis-key) form: `(kind, indices)` pairs, sorted. An
    /// empty product folds to a single `ColorOne` entry.
    pub(crate) fn to_immutable(&self) -> ImmutableString {
        let mut list: ImmutableString = self
            .tensors
            .iter()
            .map(|t| (t.kind(), t.indices()))
            .collect();
        if list.is_empty() && !self.coeff.is_zero() {
            list.push((TensorKind::One, Vec::new()));
        }
        list.sort();
        list
    }

    /// Whether two strings may be added: identical concrete tensor structure
    /// (same [`to_immutable`](ColorString::to_immutable) form), same `i` flag,
    /// same `Nc` power (the rational magnitudes need not match).
    ///
    /// The comparison is over the concrete indices, not an index-relabelled
    /// form: `Tr(1,2,3,4)` and `Tr(1,2,4,3)` are equal up to a relabelling but
    /// are distinct color structures and must not be merged. This mirrors
    /// MadGraph's `is_similar`, whose `to_canonical()` comparison includes the
    /// index-replacement dict and so is likewise concrete.
    pub(crate) fn is_similar(&self, other: &ColorString) -> bool {
        self.coeff.can_add(&other.coeff) && self.to_immutable() == other.to_immutable()
    }

    /// Full equality used for the fixpoint test: similar *and* equal rational
    /// magnitude.
    pub(crate) fn equiv(&self, other: &ColorString) -> bool {
        self.is_similar(other) && self.coeff.q == other.coeff.q
    }

    /// Apply one simplification step to this string. Single-object rules are
    /// tried first (in tensor order), then pair rules (in nested order), and
    /// only the first applicable rewrite fires. Returns the replacement sum,
    /// or `None` if the string is irreducible.
    ///
    /// With two or more `Epsilon`–`EpsilonBar` pairs the expansion into deltas
    /// depends on which are paired, since products of deltas are linearly
    /// dependent at `Nc = 3`: every choice gives the same `|M|²` and another set
    /// of colour flows. So of these pairs only [`next_epsilon_pair`] takes part,
    /// and two with no index in common are expanded when nothing else applies.
    ///
    /// [`next_epsilon_pair`]: Self::next_epsilon_pair
    fn simplify(&self) -> Option<ColorFactor> {
        // Single-object rules.
        for i1 in 0..self.tensors.len() {
            if let Some(res) = self.tensors[i1].simplify() {
                let mut out = Vec::with_capacity(res.0.len());
                for second in &res.0 {
                    let mut first = self.clone();
                    first.tensors.remove(i1);
                    first.product(second);
                    first.sort_tensors();
                    out.push(first);
                }
                return Some(ColorFactor(out));
            }
        }
        // Pair rules.
        let pairs = || {
            (0..self.tensors.len())
                .flat_map(|i1| (i1 + 1..self.tensors.len()).map(move |i2| (i1, i2)))
        };
        let epsilons: Vec<(usize, usize)> = pairs().filter(|&p| self.is_epsilon_pair(p)).collect();
        let next = self.next_epsilon_pair(&epsilons);
        let in_order = pairs().filter(|p| next == Some(*p) || !epsilons.contains(p));
        for (i1, i2) in in_order.chain(epsilons.iter().copied()) {
            let res = self.tensors[i1]
                .pair_simplify(&self.tensors[i2])
                .or_else(|| self.tensors[i2].pair_simplify(&self.tensors[i1]));
            if let Some(res) = res {
                let mut out = Vec::with_capacity(res.0.len());
                for second in &res.0 {
                    let mut first = self.clone();
                    first.tensors.remove(i2);
                    first.tensors.remove(i1);
                    first.product(second);
                    first.sort_tensors();
                    out.push(first);
                }
                return Some(ColorFactor(out));
            }
        }
        None
    }

    fn is_epsilon_pair(&self, (i1, i2): (usize, usize)) -> bool {
        matches!(
            (&self.tensors[i1], &self.tensors[i2]),
            (ColorTensor::Epsilon(..), ColorTensor::EpsilonBar(..))
                | (ColorTensor::EpsilonBar(..), ColorTensor::Epsilon(..))
        )
    }

    /// Of `pairs` of `Epsilon` and `EpsilonBar`, the one to contract next: one that
    /// shares an index, with a tensor that shares an index with the fewest others.
    ///
    /// The `ε` vertices of a tree diagram joined by triplet lines form a tree, which
    /// has at most one pairing of every vertex with a neighbour, and pairing the
    /// ends first finds it. That pairs the two vertices of a decay `b > u~ d3~,
    /// d3~ > u d` with each other, which keeps the colour lines of the decay among
    /// its own legs, as MadGraph's flows do.
    fn next_epsilon_pair(&self, pairs: &[(usize, usize)]) -> Option<(usize, usize)> {
        let joined: Vec<(usize, usize)> = pairs
            .iter()
            .copied()
            .filter(|&(i1, i2)| self.tensors[i1].shares_epsilon_index(&self.tensors[i2]))
            .collect();
        let partners = |i: usize| joined.iter().filter(|p| p.0 == i || p.1 == i).count();
        joined
            .iter()
            .copied()
            .min_by_key(|&(i1, i2)| partners(i1).min(partners(i2)))
    }
}

/// A sum of [`ColorString`]s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ColorFactor(pub(crate) Vec<ColorString>);

impl ColorFactor {
    /// An empty (zero) color factor.
    pub(crate) fn zero() -> Self {
        ColorFactor(Vec::new())
    }

    /// Append a string, merging it into an existing similar string (adding the
    /// coefficients) when one is present.
    fn append_str(&mut self, new: ColorString) {
        for existing in &mut self.0 {
            if existing.is_similar(&new) {
                existing.coeff = existing.coeff.add(&new.coeff);
                return;
            }
        }
        self.0.push(new);
    }

    /// One simplification pass over every string, merging similar results and
    /// dropping strings whose coefficient has become zero.
    pub(crate) fn simplify(&self) -> ColorFactor {
        let mut out = ColorFactor::zero();
        for cs in &self.0 {
            match cs.simplify() {
                Some(res) => {
                    for s in res.0 {
                        out.append_str(s);
                    }
                }
                None => out.append_str(cs.clone()),
            }
        }
        out.0.retain(|s| !s.coeff.is_zero());
        out
    }

    /// Iterate [`simplify`](ColorFactor::simplify) to a fixed point.
    pub(crate) fn full_simplify(&self) -> ColorFactor {
        let mut result = self.clone();
        for _ in 0..MAX_PASSES {
            let next = result.simplify();
            if factor_equiv(&next, &result) {
                return next;
            }
            result = next;
        }
        panic!("ColorFactor::full_simplify did not converge within {MAX_PASSES} passes");
    }
}

/// Structural equality of two color factors, term by term, using
/// [`ColorString::equiv`]. Used only as the fixpoint test.
fn factor_equiv(a: &ColorFactor, b: &ColorFactor) -> bool {
    a.0.len() == b.0.len() && a.0.iter().zip(&b.0).all(|(x, y)| x.equiv(y))
}

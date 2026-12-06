//! Per-lane decisions on the scalar field: comparison masks, `select`, per-lane
//! indices with their gather and order-preserving scatter-add, and integer bit
//! lanes.
//!
//! [`Lanewise`] is the vocabulary a data-dependent decision on `F` is written in
//! when `F` may hold several phase-space points at once
//! ([`LaneField<N>`](crate::helas::eval::LaneField)). A comparison returns a
//! [`Mask`] with one answer per lane instead of a single `bool`, and every
//! decision on data takes one of four explicit forms:
//!
//! | form | when |
//! |---|---|
//! | `F::select(m, a, b)` | a per-point choice (a window edge, a clamp, a fold step) |
//! | `if m.uniform()` | a fork every lane takes alike by construction (a mass, an on-axis leg) |
//! | `if m.any()` / `if m.all()` | an early exit or a reduction (every lane failed the cuts) |
//! | scalar fallback | rare, deep divergence: unpack with [`Lanewise::lane`], run each lane as `f64`, repack with [`Lanewise::from_lanes`] |
//!
//! At `F = f64` the mask is `bool`, the index is `usize`, the bit lanes are the
//! word itself, and every method is the scalar operation it names, so adopting
//! this vocabulary anywhere leaves `f64` results bit for bit unchanged.

use std::fmt::Debug;
use std::ops::{BitAnd, BitOr, BitXor, Not};

/// One boolean per lane: the result of comparing two lane scalars.
pub trait Mask:
    Copy
    + Debug
    + PartialEq
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Not<Output = Self>
    + Send
    + Sync
    + 'static
{
    /// Every lane set to `b`.
    fn splat(b: bool) -> Self;
    /// One value per lane; `b.len()` must be the lane count.
    fn from_lanes(b: &[bool]) -> Self;
    /// Lane `i`'s value.
    fn lane(self, i: usize) -> bool;
    /// Whether any lane is set.
    fn any(self) -> bool;
    /// Whether every lane is set.
    fn all(self) -> bool;
    /// The answer every lane agrees on, for a fork that is uniform by
    /// construction. Debug builds assert the lanes agree; release builds return
    /// lane 0's answer at no cost.
    fn uniform(self) -> bool;
}

impl Mask for bool {
    #[inline(always)]
    fn splat(b: bool) -> Self {
        b
    }
    #[inline(always)]
    fn from_lanes(b: &[bool]) -> Self {
        assert_eq!(b.len(), 1, "a scalar mask has one lane");
        b[0]
    }
    #[inline(always)]
    fn lane(self, i: usize) -> bool {
        debug_assert_eq!(i, 0, "a scalar mask has one lane");
        self
    }
    #[inline(always)]
    fn any(self) -> bool {
        self
    }
    #[inline(always)]
    fn all(self) -> bool {
        self
    }
    #[inline(always)]
    fn uniform(self) -> bool {
        self
    }
}

/// One table index per lane.
///
/// The arithmetic is what a lookup into a table of knots, or of knots × flavours,
/// needs: an offset, a stride, a clamp and a count of passed comparisons. A
/// lane index holds values below `2³²`. The default is index 0 on every lane.
pub trait LaneIndex: Copy + Debug + Default + PartialEq + Send + Sync + 'static {
    type Mask: Mask;
    /// Every lane set to `i`.
    fn splat(i: usize) -> Self;
    /// One index per lane; `i.len()` must be the lane count.
    fn from_lanes(i: &[usize]) -> Self;
    /// Lane `k`'s index.
    fn lane(self, k: usize) -> usize;
    /// Lane-wise `self + o`.
    fn plus(self, o: Self) -> Self;
    /// `self + k` on every lane.
    fn offset(self, k: usize) -> Self;
    /// `self · stride + offset` on every lane: the flat index of row `self`,
    /// column `offset` of a row-major table with `stride` columns.
    fn mul_add(self, stride: usize, offset: Self) -> Self;
    /// `min(max(self, lo), hi)` on every lane.
    fn clamp_index(self, lo: usize, hi: usize) -> Self;
    /// `self − 1` on every lane, held at 0 on a lane already at 0.
    fn saturating_dec(self) -> Self;
    /// `self + 1` on the lanes `m` sets: a count of passed comparisons.
    fn count_add(self, m: Self::Mask) -> Self;
    /// Lane-wise `self == o`.
    fn eq_mask(self, o: Self) -> Self::Mask;
    /// `a` where `m` is set, `b` elsewhere.
    fn select(m: Self::Mask, a: Self, b: Self) -> Self;
}

impl LaneIndex for usize {
    type Mask = bool;
    #[inline(always)]
    fn splat(i: usize) -> Self {
        i
    }
    #[inline(always)]
    fn from_lanes(i: &[usize]) -> Self {
        assert_eq!(i.len(), 1, "a scalar index has one lane");
        i[0]
    }
    #[inline(always)]
    fn lane(self, k: usize) -> usize {
        debug_assert_eq!(k, 0, "a scalar index has one lane");
        self
    }
    #[inline(always)]
    fn plus(self, o: Self) -> Self {
        self + o
    }
    #[inline(always)]
    fn offset(self, k: usize) -> Self {
        self + k
    }
    #[inline(always)]
    fn mul_add(self, stride: usize, offset: Self) -> Self {
        self * stride + offset
    }
    #[inline(always)]
    fn clamp_index(self, lo: usize, hi: usize) -> Self {
        self.max(lo).min(hi)
    }
    #[inline(always)]
    fn saturating_dec(self) -> Self {
        self.saturating_sub(1)
    }
    #[inline(always)]
    fn count_add(self, m: bool) -> Self {
        self + usize::from(m)
    }
    #[inline(always)]
    fn eq_mask(self, o: Self) -> bool {
        self == o
    }
    #[inline(always)]
    fn select(m: bool, a: Self, b: Self) -> Self {
        if m {
            a
        } else {
            b
        }
    }
}

/// An unsigned word a [`LaneBits`] lane holds: `u32` for a pairing bitmask,
/// `u64` for a word of a diagram bitset.
pub trait BitWord:
    Copy
    + Debug
    + Eq
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Not<Output = Self>
    + Send
    + Sync
    + 'static
{
    const ZERO: Self;
}

impl BitWord for u32 {
    const ZERO: Self = 0;
}

impl BitWord for u64 {
    const ZERO: Self = 0;
}

/// One bit word per lane, with lane-wise bit operations.
pub trait LaneBits<W: BitWord>:
    Copy
    + Debug
    + PartialEq
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Not<Output = Self>
    + Send
    + Sync
    + 'static
{
    type Mask: Mask;
    /// Every lane set to `w`.
    fn splat(w: W) -> Self;
    /// One word per lane; `w.len()` must be the lane count.
    fn from_lanes(w: &[W]) -> Self;
    /// Lane `k`'s word.
    fn lane(self, k: usize) -> W;
    /// The lanes whose word is zero.
    fn eq_zero(self) -> Self::Mask;
    /// `a` where `m` is set, `b` elsewhere.
    fn select(m: Self::Mask, a: Self, b: Self) -> Self;
}

impl<W: BitWord> LaneBits<W> for W {
    type Mask = bool;
    #[inline(always)]
    fn splat(w: W) -> Self {
        w
    }
    #[inline(always)]
    fn from_lanes(w: &[W]) -> Self {
        assert_eq!(w.len(), 1, "a scalar bit word has one lane");
        w[0]
    }
    #[inline(always)]
    fn lane(self, k: usize) -> W {
        debug_assert_eq!(k, 0, "a scalar bit word has one lane");
        self
    }
    #[inline(always)]
    fn eq_zero(self) -> bool {
        self == W::ZERO
    }
    #[inline(always)]
    fn select(m: bool, a: Self, b: Self) -> Self {
        if m {
            a
        } else {
            b
        }
    }
}

/// The per-lane operations of a scalar field that may hold several points.
///
/// Every [`Real`](super::Real) implements it. At `f64` each method is the
/// scalar operation it names; on a lane pack each lane gets that operation on
/// its own value, bit for bit.
pub trait Lanewise: Copy + Sized {
    type Mask: Mask;
    type Index: LaneIndex<Mask = Self::Mask>;
    type Bits<W: BitWord>: LaneBits<W, Mask = Self::Mask>;
    /// Points per value: 1 for `f64`.
    const LANES: usize;

    /// Every lane set to `x`.
    fn splat(x: f64) -> Self;
    /// One value per lane; `x.len()` must be [`LANES`](Self::LANES).
    fn from_lanes(x: &[f64]) -> Self;
    /// Lane `i`'s value.
    fn lane(self, i: usize) -> f64;

    /// Lane-wise `self < o`; `false` where either is NaN.
    fn lt_mask(self, o: Self) -> Self::Mask;
    /// Lane-wise `self <= o`; `false` where either is NaN.
    fn le_mask(self, o: Self) -> Self::Mask;
    /// Lane-wise `self > o`; `false` where either is NaN.
    fn gt_mask(self, o: Self) -> Self::Mask;
    /// Lane-wise `self >= o`; `false` where either is NaN.
    fn ge_mask(self, o: Self) -> Self::Mask;
    /// Lane-wise `self == o`: `0.0 == -0.0`, and NaN equals nothing.
    fn eq_mask(self, o: Self) -> Self::Mask;
    /// The lanes holding NaN.
    fn nan_mask(self) -> Self::Mask;
    /// The lanes holding a finite value.
    fn finite_mask(self) -> Self::Mask;
    /// The lanes whose sign bit is set, `-0.0` and negative NaNs included.
    fn sign_negative_mask(self) -> Self::Mask;
    /// `a` where `m` is set, `b` elsewhere.
    fn select(m: Self::Mask, a: Self, b: Self) -> Self;
    /// [`select`](Self::select) on arms computed only when some lane takes them:
    /// `a()` alone where every lane of `m` is set, `b()` alone where none is, and
    /// both, then a select, on a mixed mask. At `f64` that is the `if`/`else` it
    /// replaces, so a costly arm the point does not take is never computed.
    ///
    /// Both arms may run, and a lane may read the arm it does not take, so the
    /// arms must be pure: no scratch writes, no fault recording, nothing whose
    /// effect outlives the value it returns.
    #[inline(always)]
    fn select_with(m: Self::Mask, a: impl FnOnce() -> Self, b: impl FnOnce() -> Self) -> Self {
        if m.all() {
            a()
        } else if !m.any() {
            b()
        } else {
            Self::select(m, a(), b())
        }
    }

    /// `min(self as usize, max)` per lane: truncation toward zero that saturates,
    /// so NaN and negative values give 0. `max` must be below `2³²`.
    fn floor_index(self, max: usize) -> Self::Index;
    /// Each lane's index as a float (exact below `2⁵³`).
    fn from_index(i: Self::Index) -> Self;
    /// `table[i]` per lane, bounds-checked.
    fn gather(table: &[f64], i: Self::Index) -> Self;
    /// `knots.partition_point(|&k| k <= self)` per lane: the number of knots at
    /// or below each lane's value. `knots` must be sorted ascending without NaN.
    fn search_le(self, knots: &[f64]) -> Self::Index;
    /// `table[i] += self` per lane, lane 0 first, so lanes sharing a bin add in
    /// lane order, the order a scalar loop over the same points adds in.
    fn scatter_add(self, table: &mut [f64], i: Self::Index);
}

/// The scalar fields: one lane, `bool` masks, `usize` indices. Tables are
/// `f64`, so an `f32` widens to read or compare against one and narrows back.
macro_rules! scalar_lanewise {
    ($($t:ty),*) => {$(
    impl Lanewise for $t {
        type Mask = bool;
        type Index = usize;
        type Bits<W: BitWord> = W;
        const LANES: usize = 1;

        #[inline(always)]
        fn splat(x: f64) -> Self {
            x as $t
        }
        #[inline(always)]
        fn from_lanes(x: &[f64]) -> Self {
            assert_eq!(x.len(), 1, "a scalar has one lane");
            x[0] as $t
        }
        #[inline(always)]
        fn lane(self, i: usize) -> f64 {
            debug_assert_eq!(i, 0, "a scalar has one lane");
            self as f64
        }
        #[inline(always)]
        fn lt_mask(self, o: Self) -> bool {
            self < o
        }
        #[inline(always)]
        fn le_mask(self, o: Self) -> bool {
            self <= o
        }
        #[inline(always)]
        fn gt_mask(self, o: Self) -> bool {
            self > o
        }
        #[inline(always)]
        fn ge_mask(self, o: Self) -> bool {
            self >= o
        }
        #[inline(always)]
        fn eq_mask(self, o: Self) -> bool {
            self == o
        }
        #[inline(always)]
        fn nan_mask(self) -> bool {
            self.is_nan()
        }
        #[inline(always)]
        fn finite_mask(self) -> bool {
            self.is_finite()
        }
        #[inline(always)]
        fn sign_negative_mask(self) -> bool {
            self.is_sign_negative()
        }
        #[inline(always)]
        fn select(m: bool, a: Self, b: Self) -> Self {
            if m {
                a
            } else {
                b
            }
        }
        #[inline(always)]
        fn floor_index(self, max: usize) -> usize {
            (self as usize).min(max)
        }
        #[inline(always)]
        fn from_index(i: usize) -> Self {
            i as $t
        }
        #[inline(always)]
        fn gather(table: &[f64], i: usize) -> Self {
            table[i] as $t
        }
        #[inline(always)]
        fn search_le(self, knots: &[f64]) -> usize {
            knots.partition_point(|&k| k <= self as f64)
        }
        #[inline(always)]
        fn scatter_add(self, table: &mut [f64], i: usize) {
            table[i] += self as f64;
        }
    }
    )*};
}

scalar_lanewise!(f32, f64);

#[cfg(test)]
mod tests {
    use super::*;

    const XS: [f64; 12] = [
        f64::NAN,
        f64::NEG_INFINITY,
        -1.5,
        -0.0,
        0.0,
        0.5,
        1.0,
        63.0,
        63.999_999_999_999_99,
        64.0,
        1e300,
        f64::INFINITY,
    ];

    /// At `f64`, `select_with` is the `if`/`else` it replaces: the arm the mask
    /// names runs, once, and the other never does.
    #[test]
    fn f64_select_with_runs_only_the_chosen_arm() {
        use std::cell::Cell;
        for m in [true, false] {
            let (ran_a, ran_b) = (Cell::new(0), Cell::new(0));
            let got = f64::select_with(
                m,
                || {
                    ran_a.set(ran_a.get() + 1);
                    1.5
                },
                || {
                    ran_b.set(ran_b.get() + 1);
                    -2.5
                },
            );
            assert_eq!(got, if m { 1.5 } else { -2.5 });
            assert_eq!((ran_a.get(), ran_b.get()), if m { (1, 0) } else { (0, 1) });
        }
    }

    /// The `f64` implementor is the scalar code its call sites run today, on
    /// NaN, signed zeros, infinities and values on and beside bin edges: the
    /// VEGAS draw's `(pos as usize).min(nbins − 1)`, `partition_point` for the
    /// knot search, and the bare comparison operators.
    #[test]
    fn f64_is_the_scalar_operation() {
        let knots = [0.0, 0.5, 0.5, 1.0, 63.0, 64.0];
        for &x in &XS {
            for &y in &XS {
                assert_eq!(x.lt_mask(y), x < y);
                assert_eq!(x.le_mask(y), x <= y);
                assert_eq!(x.gt_mask(y), x > y);
                assert_eq!(x.ge_mask(y), x >= y);
                assert_eq!(x.eq_mask(y), x == y);
                let pick = f64::select(x < y, x, y);
                assert_eq!(pick.to_bits(), if x < y { x } else { y }.to_bits());
            }
            assert_eq!(x.nan_mask(), x.is_nan());
            assert_eq!(x.finite_mask(), x.is_finite());
            assert_eq!(x.sign_negative_mask(), x.is_sign_negative());
            assert_eq!(x.floor_index(63), (x as usize).min(63));
            assert_eq!(x.search_le(&knots), knots.partition_point(|&k| k <= x));
            assert_eq!(x.lane(0).to_bits(), x.to_bits());
        }
        let table = [0.25, 0.5, 2.0];
        assert_eq!(f64::gather(&table, 2), 2.0);
        assert_eq!(f64::from_index(7), 7.0);
        let mut acc = [1.0, 1.0];
        0.5_f64.scatter_add(&mut acc, 1);
        assert_eq!(acc, [1.0, 1.5]);
        assert!(<bool as Mask>::uniform(true) && !<bool as Mask>::uniform(false));
        assert!(true.any() && true.all() && !false.any());
    }

    #[test]
    fn scalar_index_and_bits_are_the_integer_operations() {
        assert_eq!(5usize.plus(3), 8);
        assert_eq!(5usize.offset(1), 6);
        assert_eq!(5usize.mul_add(14, 3), 73);
        assert_eq!(0usize.clamp_index(1, 9), 1);
        assert_eq!(10usize.clamp_index(1, 9), 9);
        assert_eq!(5usize.count_add(true), 6);
        assert_eq!(5usize.count_add(false), 5);
        assert_eq!(usize::select(false, 1, 2), 2);
        assert!(0u32.eq_zero() && !7u64.eq_zero());
        assert_eq!(<u32 as LaneBits<u32>>::select(true, 3, 4), 3);
    }

    /// `f32` reads and writes `f64` tables, widening and narrowing at the edge.
    #[test]
    fn f32_widens_against_f64_tables() {
        let knots = [0.0, 0.1, 0.2];
        assert_eq!(
            0.1_f32.search_le(&knots),
            knots.partition_point(|&k| k <= 0.1_f32 as f64)
        );
        assert_eq!(<f32 as Lanewise>::gather(&knots, 1), 0.1_f32);
        assert_eq!(<f32 as Lanewise>::splat(0.5), 0.5_f32);
    }
}

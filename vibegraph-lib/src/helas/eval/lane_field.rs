//! The SIMD lane field: `N` phase-space points' worth of `f64` in one scalar.
//!
//! [`LaneField<N>`] wraps a `wide` vector (`f64x2`, `f64x4`, `f64x8`) and
//! implements `num_traits::Float`, so the evaluator's `F: Real` code runs on it
//! unchanged. The arithmetic the amplitude spends its time in — `+ − × ÷`,
//! negation, `sqrt`, `abs` and the fused `mul_add` — maps to a single packed
//! instruction on the target's widest enabled vector unit, which is what lets it
//! inline into the evaluator's dispatch loop. `exp`, `ln`, `exp_m1`, `ln_1p`
//! and `powf` are `wide`'s vector routines, one call for the pack. Every other
//! `Float` method runs per lane through `f64`'s own method.
//!
//! A lane is bit-identical to the scalar `f64` computation wherever it uses
//! only the IEEE-exact packed operations (correctly rounded `+ − × ÷ sqrt`,
//! sign-bit `abs`/`neg`) and the per-lane `f64` methods. The five vector
//! routines are not glibc's: each is within a few ulp of it (the bound is on
//! each method), so a lane value that passes through one is close to the
//! scalar value rather than equal to it. Code whose result must match the
//! scalar path bit for bit at any lane width calls the `f64` routine per lane
//! instead. The
//! multiply-add the evaluator uses, [`Real::mul_add_fast`](crate::helas::repr::Real::mul_add_fast), is a packed hardware
//! FMA where [`HARDWARE_FMA`] holds and a packed product and sum otherwise, the
//! same operations scalar `f64` performs under that method. `Float::mul_add`
//! keeps its single-rounding contract on every target (a software FMA per lane
//! where there is no hardware one); nothing on the evaluation path calls it.
//!
//! A per-lane decision goes through [`Lanewise`]: comparisons return a
//! [`LaneMask`], `select` blends per lane, and indices are [`IndexLanes`]. Every
//! operation that answers for the whole pack with one value (`==`,
//! `<`/`>`/`partial_cmp`, the `Float` predicates, `Zero::is_zero`,
//! `ToPrimitive`, `classify`, `integer_decode`) is a branch taken as uniform:
//! debug builds assert every lane gives the same answer, and release builds
//! return lane 0's. Code that branches on such an answer is correct on lanes
//! only where the lane-uniformity contract in [`super::lanes`] holds, and a
//! debug build of any test that batches a disagreeing pack says so by panicking.

use std::num::FpCategory;
use std::ops::{Add, BitAnd, BitOr, BitXor, Div, Mul, Neg, Not, Rem, Sub};

use num_traits::{Float, FloatConst, Num, NumCast, One, ToPrimitive, Zero};

use crate::helas::repr::lanewise::{BitWord, LaneBits, LaneIndex, Lanewise, Mask};
#[cfg(test)]
use crate::helas::repr::Real;
use crate::helas::repr::HARDWARE_FMA;

/// Lane-width marker: `Lanes<N>: SupportedLanes<N>` holds for every width with
/// a packed representation.
pub struct Lanes<const N: usize>;

/// The packed `f64` vector backing an `N`-lane [`LaneField`].
pub trait SupportedLanes<const N: usize> {
    type Pack: LanePack<N>;

    /// `slots`' value at this width: how a body generic over the width reaches
    /// state held once per width.
    fn slot<S: LaneSlots + ?Sized>(slots: &S) -> &S::Slot<N>
    where
        Lanes<N>: SupportedLanes<N>;
}

/// State held once per supported lane width, reached from a body generic over
/// the width through [`SupportedLanes::slot`].
pub trait LaneSlots {
    /// What is held at width `N`.
    type Slot<const N: usize>
    where
        Lanes<N>: SupportedLanes<N>;

    fn slot2(&self) -> &Self::Slot<2>;
    fn slot4(&self) -> &Self::Slot<4>;
    fn slot8(&self) -> &Self::Slot<8>;
}

/// The operations [`LaneField`] needs from its packed vector. Implemented for
/// `wide`'s `f64` vectors; each method is one packed instruction on a target
/// that enables the matching vector unit.
pub trait LanePack<const N: usize>:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Not<Output = Self>
    + Send
    + Sync
    + 'static
{
    fn splat(x: f64) -> Self;
    fn from_array(lanes: [f64; N]) -> Self;
    fn to_array(self) -> [f64; N];
    fn sqrt(self) -> Self;
    fn abs(self) -> Self;
    /// `self * a + b`: one rounding where [`HARDWARE_FMA`], two otherwise
    /// (`wide`'s own contract).
    fn mul_add(self, a: Self, b: Self) -> Self;
    /// Lane-wise ordered comparisons, each lane all ones where true and zero
    /// where false (NaN compares false).
    fn simd_lt(self, o: Self) -> Self;
    fn simd_le(self, o: Self) -> Self;
    fn simd_gt(self, o: Self) -> Self;
    fn simd_ge(self, o: Self) -> Self;
    fn simd_eq(self, o: Self) -> Self;
    fn simd_is_nan(self) -> Self;
    fn simd_is_finite(self) -> Self;
    fn simd_is_sign_negative(self) -> Self;
    /// `if_one` where `self`'s bits are set, `if_zero` elsewhere.
    fn bitselect(self, if_one: Self, if_zero: Self) -> Self;
    /// Lane `k`'s sign bit as bit `k`.
    fn to_bitmask(self) -> u32;
    /// `wide`'s vector `exp`, `ln`, `exp_m1`, `ln_1p` and power: one routine
    /// for the pack, close to glibc's per-lane result rather than equal to it.
    fn exp(self) -> Self;
    fn ln(self) -> Self;
    fn exp_m1(self) -> Self;
    fn ln_1p(self) -> Self;
    fn powf(self, n: Self) -> Self;
}

macro_rules! impl_lane_pack {
    ($pack:ty, $n:literal, $slot:ident) => {
        impl LanePack<$n> for $pack {
            #[inline(always)]
            fn splat(x: f64) -> Self {
                <$pack>::splat(x)
            }
            #[inline(always)]
            fn from_array(lanes: [f64; $n]) -> Self {
                <$pack>::new(lanes)
            }
            #[inline(always)]
            fn to_array(self) -> [f64; $n] {
                <$pack>::to_array(self)
            }
            #[inline(always)]
            fn sqrt(self) -> Self {
                <$pack>::sqrt(self)
            }
            #[inline(always)]
            fn abs(self) -> Self {
                <$pack>::abs(self)
            }
            #[inline(always)]
            fn mul_add(self, a: Self, b: Self) -> Self {
                <$pack>::mul_add(self, a, b)
            }
            #[inline(always)]
            fn simd_lt(self, o: Self) -> Self {
                <$pack>::simd_lt(self, o)
            }
            #[inline(always)]
            fn simd_le(self, o: Self) -> Self {
                <$pack>::simd_le(self, o)
            }
            #[inline(always)]
            fn simd_gt(self, o: Self) -> Self {
                <$pack>::simd_gt(self, o)
            }
            #[inline(always)]
            fn simd_ge(self, o: Self) -> Self {
                <$pack>::simd_ge(self, o)
            }
            #[inline(always)]
            fn simd_eq(self, o: Self) -> Self {
                <$pack>::simd_eq(self, o)
            }
            #[inline(always)]
            fn simd_is_nan(self) -> Self {
                <$pack>::is_nan(self)
            }
            #[inline(always)]
            fn simd_is_finite(self) -> Self {
                <$pack>::is_finite(self)
            }
            #[inline(always)]
            fn simd_is_sign_negative(self) -> Self {
                <$pack>::is_sign_negative(self)
            }
            #[inline(always)]
            fn bitselect(self, if_one: Self, if_zero: Self) -> Self {
                <$pack>::bitselect(self, if_one, if_zero)
            }
            #[inline(always)]
            fn to_bitmask(self) -> u32 {
                <$pack>::to_bitmask(self)
            }
            #[inline(always)]
            fn exp(self) -> Self {
                <$pack>::exp(self)
            }
            #[inline(always)]
            fn ln(self) -> Self {
                <$pack>::ln(self)
            }
            #[inline(always)]
            fn exp_m1(self) -> Self {
                <$pack>::exp_m1(self)
            }
            #[inline(always)]
            fn ln_1p(self) -> Self {
                <$pack>::ln_1p(self)
            }
            #[inline(always)]
            fn powf(self, n: Self) -> Self {
                <$pack>::powf_simd(self, n)
            }
        }

        impl SupportedLanes<$n> for Lanes<$n> {
            type Pack = $pack;

            fn slot<S: LaneSlots + ?Sized>(slots: &S) -> &S::Slot<$n> {
                slots.$slot()
            }
        }
    };
}

impl_lane_pack!(wide::f64x2, 2, slot2);
impl_lane_pack!(wide::f64x4, 4, slot4);
impl_lane_pack!(wide::f64x8, 8, slot8);

/// The scalar field for an `N`-wide lane pack: `N` phase-space points fed
/// through one `eval_m2` pass.
pub struct LaneField<const N: usize>(<Lanes<N> as SupportedLanes<N>>::Pack)
where
    Lanes<N>: SupportedLanes<N>;

impl<const N: usize> LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    /// Every lane set to `x`.
    #[inline(always)]
    pub(crate) fn splat(x: f64) -> Self {
        Self(LanePack::splat(x))
    }

    /// One value per lane.
    #[inline(always)]
    pub fn from_array(lanes: [f64; N]) -> Self {
        Self(LanePack::from_array(lanes))
    }

    /// Every lane as a plain array.
    #[inline(always)]
    pub fn to_array(self) -> [f64; N] {
        self.0.to_array()
    }

    #[inline(always)]
    fn map(self, f: impl Fn(f64) -> f64) -> Self {
        let x = self.to_array();
        Self::from_array(std::array::from_fn(|k| f(x[k])))
    }

    #[inline(always)]
    fn zip(self, rhs: Self, f: impl Fn(f64, f64) -> f64) -> Self {
        let (x, y) = (self.to_array(), rhs.to_array());
        Self::from_array(std::array::from_fn(|k| f(x[k], y[k])))
    }
}

impl<const N: usize> Clone for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<const N: usize> Copy for LaneField<N> where Lanes<N>: SupportedLanes<N> {}

impl<const N: usize> std::fmt::Debug for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LaneField").field(&self.to_array()).finish()
    }
}

impl<const N: usize> PartialEq for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    /// The lanes' common answer: debug builds assert every lane agrees, release
    /// builds return lane 0's.
    #[inline]
    fn eq(&self, rhs: &Self) -> bool {
        self.eq_mask(*rhs).uniform()
    }
}

impl<const N: usize> PartialOrd for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    /// The lanes' common ordering: debug builds assert every lane agrees, release
    /// builds return lane 0's.
    #[inline]
    fn partial_cmp(&self, rhs: &Self) -> Option<std::cmp::Ordering> {
        let (x, y) = (self.to_array(), rhs.to_array());
        uniform_lanes::<_, N>(
            std::array::from_fn(|k| x[k].partial_cmp(&y[k])),
            "an ordering",
        )
    }
}

macro_rules! impl_packed_binop {
    ($($op:ident::$f:ident),*) => {$(
        impl<const N: usize> $op for LaneField<N>
        where
            Lanes<N>: SupportedLanes<N>,
        {
            type Output = Self;
            #[inline(always)]
            fn $f(self, rhs: Self) -> Self {
                Self($op::$f(self.0, rhs.0))
            }
        }
    )*};
}

impl_packed_binop!(Add::add, Sub::sub, Mul::mul, Div::div);

impl<const N: usize> Rem for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    type Output = Self;
    #[inline]
    fn rem(self, rhs: Self) -> Self {
        self.zip(rhs, |x, y| x % y)
    }
}

impl<const N: usize> Neg for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    type Output = Self;
    #[inline(always)]
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl<const N: usize> Zero for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline(always)]
    fn zero() -> Self {
        Self::splat(0.0)
    }
    #[inline]
    fn is_zero(&self) -> bool {
        let x = self.to_array();
        uniform_lanes::<_, N>(std::array::from_fn(|k| x[k].is_zero()), "is_zero")
    }
}

impl<const N: usize> One for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline(always)]
    fn one() -> Self {
        Self::splat(1.0)
    }
}

impl<const N: usize> Num for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    type FromStrRadixErr = <f64 as Num>::FromStrRadixErr;
    fn from_str_radix(s: &str, radix: u32) -> Result<Self, Self::FromStrRadixErr> {
        f64::from_str_radix(s, radix).map(Self::splat)
    }
}

macro_rules! impl_to_primitive {
    ($($to:ident => $prim:ty),*) => {
        impl<const N: usize> ToPrimitive for LaneField<N>
        where
            Lanes<N>: SupportedLanes<N>,
        {
            $(
                #[inline]
                fn $to(&self) -> Option<$prim> {
                    let x = self.to_array();
                    uniform_lanes::<_, N>(std::array::from_fn(|k| ToPrimitive::$to(&x[k])), stringify!($to))
                }
            )*
        }
    };
}

impl_to_primitive!(
    to_i8 => i8, to_i16 => i16, to_i32 => i32, to_i64 => i64, to_i128 => i128,
    to_isize => isize, to_u8 => u8, to_u16 => u16, to_u32 => u32, to_u64 => u64,
    to_u128 => u128, to_usize => usize, to_f32 => f32, to_f64 => f64
);

impl<const N: usize> NumCast for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline]
    fn from<P: ToPrimitive>(n: P) -> Option<Self> {
        <f64 as NumCast>::from(n).map(Self::splat)
    }
}

macro_rules! lanewise_unary {
    ($($f:ident),*) => {$(
        #[inline]
        fn $f(self) -> Self {
            self.map(f64::$f)
        }
    )*};
}

macro_rules! lanewise_binary {
    ($($f:ident),*) => {$(
        #[inline]
        fn $f(self, other: Self) -> Self {
            self.zip(other, f64::$f)
        }
    )*};
}

macro_rules! splat_const {
    ($($f:ident => $v:expr),*) => {$(
        #[inline(always)]
        fn $f() -> Self {
            Self::splat($v)
        }
    )*};
}

impl<const N: usize> Float for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    splat_const!(
        nan => f64::NAN,
        infinity => f64::INFINITY,
        neg_infinity => f64::NEG_INFINITY,
        neg_zero => -0.0,
        min_value => f64::MIN,
        min_positive_value => f64::MIN_POSITIVE,
        max_value => f64::MAX,
        epsilon => f64::EPSILON
    );

    #[inline]
    fn is_nan(self) -> bool {
        self.nan_mask().uniform()
    }
    #[inline]
    fn is_infinite(self) -> bool {
        let x = self.to_array();
        uniform_lanes::<_, N>(std::array::from_fn(|k| x[k].is_infinite()), "is_infinite")
    }
    #[inline]
    fn is_finite(self) -> bool {
        self.finite_mask().uniform()
    }
    #[inline]
    fn is_normal(self) -> bool {
        let x = self.to_array();
        uniform_lanes::<_, N>(std::array::from_fn(|k| x[k].is_normal()), "is_normal")
    }
    #[inline]
    fn is_sign_positive(self) -> bool {
        (!self.sign_negative_mask()).uniform()
    }
    #[inline]
    fn is_sign_negative(self) -> bool {
        self.sign_negative_mask().uniform()
    }
    #[inline]
    fn classify(self) -> FpCategory {
        let x = self.to_array();
        uniform_lanes::<_, N>(std::array::from_fn(|k| x[k].classify()), "classify")
    }
    #[inline]
    fn integer_decode(self) -> (u64, i16, i8) {
        let x = self.to_array();
        uniform_lanes::<_, N>(
            std::array::from_fn(|k| Float::integer_decode(x[k])),
            "integer_decode",
        )
    }

    #[inline(always)]
    fn sqrt(self) -> Self {
        Self(self.0.sqrt())
    }
    #[inline(always)]
    fn abs(self) -> Self {
        Self(self.0.abs())
    }
    /// Single rounding on every target: the packed FMA where [`HARDWARE_FMA`]
    /// holds, a software FMA per lane otherwise.
    #[inline(always)]
    #[allow(clippy::disallowed_methods)] // the contract-preserving fallback
    fn mul_add(self, a: Self, b: Self) -> Self {
        if HARDWARE_FMA {
            Self(LanePack::mul_add(self.0, a.0, b.0))
        } else {
            let (x, a, b) = (self.to_array(), a.to_array(), b.to_array());
            Self::from_array(std::array::from_fn(|k| x[k].mul_add(a[k], b[k])))
        }
    }

    lanewise_unary!(
        floor, ceil, round, trunc, fract, signum, recip, exp2, log2, log10, cbrt, sin, cos, tan,
        asin, acos, atan, sinh, cosh, tanh, asinh, acosh, atanh, to_degrees, to_radians
    );
    lanewise_binary!(log, max, min, hypot, atan2);

    /// `wide`'s packed `exp`: within 1 ulp of `f64::exp`, with glibc's
    /// overflow to `+∞`, gradual underflow and special values.
    #[inline(always)]
    fn exp(self) -> Self {
        Self(LanePack::exp(self.0))
    }
    /// `wide`'s packed `ln`: within 1 ulp of `f64::ln` on every normal input,
    /// with glibc's `−∞` at zero and NaN below it. A positive subnormal reads
    /// `−∞` where glibc returns a finite value near `−710`; each call site
    /// states why its argument cannot be one, and debug builds assert it
    /// ([`debug_assert_log_domain`](crate::helas::repr::debug_assert_log_domain)).
    #[inline(always)]
    fn ln(self) -> Self {
        Self(LanePack::ln(self.0))
    }
    /// `wide`'s packed `exp_m1`: within 5 ulp of `f64::exp_m1` on `[−40, 40]`.
    #[inline(always)]
    fn exp_m1(self) -> Self {
        Self(LanePack::exp_m1(self.0))
    }
    /// `wide`'s packed `ln_1p`: within 2 ulp of `f64::ln_1p`.
    #[inline(always)]
    fn ln_1p(self) -> Self {
        Self(LanePack::ln_1p(self.0))
    }
    /// `wide`'s packed power, within 2 ulp of `f64::powf` for a positive normal
    /// base and a finite exponent. It differs from glibc where the base is
    /// subnormal (zero), infinite or NaN, or the exponent is infinite or NaN;
    /// the base is bounded as [`ln`](Self::ln)'s argument is.
    #[inline(always)]
    fn powf(self, n: Self) -> Self {
        Self(LanePack::powf(self.0, n.0))
    }

    #[inline]
    fn abs_sub(self, other: Self) -> Self {
        self.zip(other, Float::abs_sub)
    }
    #[inline]
    fn powi(self, n: i32) -> Self {
        self.map(|x| x.powi(n))
    }
    #[inline]
    fn sin_cos(self) -> (Self, Self) {
        (self.map(f64::sin), self.map(f64::cos))
    }
}

impl<const N: usize> FloatConst for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    splat_const!(
        E => std::f64::consts::E,
        FRAC_1_PI => std::f64::consts::FRAC_1_PI,
        FRAC_1_SQRT_2 => std::f64::consts::FRAC_1_SQRT_2,
        FRAC_2_PI => std::f64::consts::FRAC_2_PI,
        FRAC_2_SQRT_PI => std::f64::consts::FRAC_2_SQRT_PI,
        FRAC_PI_2 => std::f64::consts::FRAC_PI_2,
        FRAC_PI_3 => std::f64::consts::FRAC_PI_3,
        FRAC_PI_4 => std::f64::consts::FRAC_PI_4,
        FRAC_PI_6 => std::f64::consts::FRAC_PI_6,
        FRAC_PI_8 => std::f64::consts::FRAC_PI_8,
        LN_10 => std::f64::consts::LN_10,
        LN_2 => std::f64::consts::LN_2,
        LOG10_E => std::f64::consts::LOG10_E,
        LOG2_E => std::f64::consts::LOG2_E,
        PI => std::f64::consts::PI,
        SQRT_2 => std::f64::consts::SQRT_2,
        TAU => std::f64::consts::TAU,
        LOG10_2 => std::f64::consts::LOG10_2,
        LOG2_10 => std::f64::consts::LOG2_10
    );
}

/// The lanes' common value of a per-lane answer: debug builds assert every lane
/// agrees, release builds return lane 0's. This is how a `bool`-returning
/// operation on a pack (`==`, `<`, the `Float` predicates, a conversion to a
/// primitive) answers: the caller is branching on it as if the pack were one
/// value, which is correct only when every lane would branch alike.
#[inline(always)]
fn uniform_lanes<T: Copy + PartialEq + std::fmt::Debug, const N: usize>(
    lanes: [T; N],
    what: &str,
) -> T {
    debug_assert!(
        lanes.iter().all(|v| *v == lanes[0]),
        "lanes disagree on {what}, which was taken as uniform: {lanes:?}"
    );
    lanes[0]
}

/// A lane index as stored: below `2³²`.
#[inline(always)]
fn index32(i: usize) -> u32 {
    assert!(
        i <= u32::MAX as usize,
        "a lane index holds values below 2^32, not {i}"
    );
    i as u32
}

/// One boolean per lane of an `N`-wide pack, each lane all ones or all zeros, so
/// a `select` is one blend.
pub struct LaneMask<const N: usize>(<Lanes<N> as SupportedLanes<N>>::Pack)
where
    Lanes<N>: SupportedLanes<N>;

impl<const N: usize> LaneMask<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline(always)]
    fn from_bools(b: [bool; N]) -> Self {
        let on = f64::from_bits(u64::MAX);
        Self(LanePack::from_array(std::array::from_fn(|k| {
            if b[k] {
                on
            } else {
                0.0
            }
        })))
    }

    /// Lane `k` as bit `k`.
    #[inline(always)]
    fn bits(self) -> u32 {
        self.0.to_bitmask()
    }
}

impl<const N: usize> Clone for LaneMask<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<const N: usize> Copy for LaneMask<N> where Lanes<N>: SupportedLanes<N> {}

impl<const N: usize> std::fmt::Debug for LaneMask<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let lanes: [bool; N] = std::array::from_fn(|k| self.lane(k));
        f.debug_tuple("LaneMask").field(&lanes).finish()
    }
}

impl<const N: usize> PartialEq for LaneMask<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline]
    fn eq(&self, rhs: &Self) -> bool {
        self.bits() == rhs.bits()
    }
}

macro_rules! impl_mask_binop {
    ($($op:ident::$f:ident),*) => {$(
        impl<const N: usize> $op for LaneMask<N>
        where
            Lanes<N>: SupportedLanes<N>,
        {
            type Output = Self;
            #[inline(always)]
            fn $f(self, rhs: Self) -> Self {
                Self($op::$f(self.0, rhs.0))
            }
        }
    )*};
}

impl_mask_binop!(BitAnd::bitand, BitOr::bitor, BitXor::bitxor);

impl<const N: usize> Not for LaneMask<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    type Output = Self;
    #[inline(always)]
    fn not(self) -> Self {
        Self(!self.0)
    }
}

impl<const N: usize> Mask for LaneMask<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    #[inline(always)]
    fn splat(b: bool) -> Self {
        Self::from_bools([b; N])
    }
    #[inline]
    fn from_lanes(b: &[bool]) -> Self {
        assert_eq!(b.len(), N, "a mask of {N} lanes");
        Self::from_bools(std::array::from_fn(|k| b[k]))
    }
    #[inline(always)]
    fn lane(self, i: usize) -> bool {
        assert!(i < N, "lane {i} of a {N}-lane mask");
        self.bits() >> i & 1 == 1
    }
    #[inline(always)]
    fn any(self) -> bool {
        self.bits() != 0
    }
    #[inline(always)]
    fn all(self) -> bool {
        self.bits() == (1 << N) - 1
    }
    #[inline(always)]
    fn uniform(self) -> bool {
        debug_assert!(
            self.all() || !self.any(),
            "lanes disagree on a fork taken as uniform: {self:?}"
        );
        self.bits() & 1 == 1
    }
}

/// One table index per lane of an `N`-wide pack, as `u32`: half the width of a
/// `usize` lane, and the index width a packed gather takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexLanes<const N: usize>([u32; N]);

impl<const N: usize> Default for IndexLanes<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    fn default() -> Self {
        IndexLanes([0; N])
    }
}

impl<const N: usize> LaneIndex for IndexLanes<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    type Mask = LaneMask<N>;
    #[inline(always)]
    fn splat(i: usize) -> Self {
        Self([index32(i); N])
    }
    #[inline]
    fn from_lanes(i: &[usize]) -> Self {
        assert_eq!(i.len(), N, "an index of {N} lanes");
        Self(std::array::from_fn(|k| index32(i[k])))
    }
    #[inline(always)]
    fn lane(self, k: usize) -> usize {
        self.0[k] as usize
    }
    #[inline(always)]
    fn plus(self, o: Self) -> Self {
        Self(std::array::from_fn(|k| self.0[k] + o.0[k]))
    }
    #[inline(always)]
    fn offset(self, k: usize) -> Self {
        let k = index32(k);
        Self(std::array::from_fn(|l| self.0[l] + k))
    }
    #[inline(always)]
    fn mul_add(self, stride: usize, offset: Self) -> Self {
        let stride = index32(stride);
        Self(std::array::from_fn(|l| self.0[l] * stride + offset.0[l]))
    }
    #[inline(always)]
    fn clamp_index(self, lo: usize, hi: usize) -> Self {
        let (lo, hi) = (index32(lo), index32(hi));
        Self(std::array::from_fn(|l| self.0[l].max(lo).min(hi)))
    }
    #[inline(always)]
    fn saturating_dec(self) -> Self {
        Self(std::array::from_fn(|l| self.0[l].saturating_sub(1)))
    }
    #[inline(always)]
    fn count_add(self, m: LaneMask<N>) -> Self {
        let bits = m.bits();
        Self(std::array::from_fn(|l| self.0[l] + (bits >> l & 1)))
    }
    #[inline(always)]
    fn eq_mask(self, o: Self) -> LaneMask<N> {
        LaneMask::from_bools(std::array::from_fn(|l| self.0[l] == o.0[l]))
    }
    #[inline(always)]
    fn select(m: LaneMask<N>, a: Self, b: Self) -> Self {
        let bits = m.bits();
        Self(std::array::from_fn(|l| {
            if bits >> l & 1 == 1 {
                a.0[l]
            } else {
                b.0[l]
            }
        }))
    }
}

/// One bit word per lane of an `N`-wide pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BitLanes<W: BitWord, const N: usize>([W; N]);

macro_rules! impl_bit_lanes_binop {
    ($($op:ident::$f:ident),*) => {$(
        impl<W: BitWord, const N: usize> $op for BitLanes<W, N> {
            type Output = Self;
            #[inline(always)]
            fn $f(self, rhs: Self) -> Self {
                Self(std::array::from_fn(|k| $op::$f(self.0[k], rhs.0[k])))
            }
        }
    )*};
}

impl_bit_lanes_binop!(BitAnd::bitand, BitOr::bitor, BitXor::bitxor);

impl<W: BitWord, const N: usize> Not for BitLanes<W, N> {
    type Output = Self;
    #[inline(always)]
    fn not(self) -> Self {
        Self(self.0.map(|w| !w))
    }
}

impl<W: BitWord, const N: usize> LaneBits<W> for BitLanes<W, N>
where
    Lanes<N>: SupportedLanes<N>,
{
    type Mask = LaneMask<N>;
    #[inline(always)]
    fn splat(w: W) -> Self {
        Self([w; N])
    }
    #[inline]
    fn from_lanes(w: &[W]) -> Self {
        assert_eq!(w.len(), N, "bit words of {N} lanes");
        Self(std::array::from_fn(|k| w[k]))
    }
    #[inline(always)]
    fn lane(self, k: usize) -> W {
        self.0[k]
    }
    #[inline(always)]
    fn eq_zero(self) -> LaneMask<N> {
        LaneMask::from_bools(self.0.map(|w| w == W::ZERO))
    }
    #[inline(always)]
    fn select(m: LaneMask<N>, a: Self, b: Self) -> Self {
        let bits = m.bits();
        Self(std::array::from_fn(|k| {
            if bits >> k & 1 == 1 {
                a.0[k]
            } else {
                b.0[k]
            }
        }))
    }
}

impl<const N: usize> Lanewise for LaneField<N>
where
    Lanes<N>: SupportedLanes<N>,
{
    type Mask = LaneMask<N>;
    type Index = IndexLanes<N>;
    type Bits<W: BitWord> = BitLanes<W, N>;
    const LANES: usize = N;

    #[inline(always)]
    fn splat(x: f64) -> Self {
        Self(LanePack::splat(x))
    }
    #[inline]
    fn from_lanes(x: &[f64]) -> Self {
        assert_eq!(x.len(), N, "a pack of {N} lanes");
        Self::from_array(std::array::from_fn(|k| x[k]))
    }
    #[inline(always)]
    fn lane(self, i: usize) -> f64 {
        self.to_array()[i]
    }
    #[inline(always)]
    fn lt_mask(self, o: Self) -> LaneMask<N> {
        LaneMask(self.0.simd_lt(o.0))
    }
    #[inline(always)]
    fn le_mask(self, o: Self) -> LaneMask<N> {
        LaneMask(self.0.simd_le(o.0))
    }
    #[inline(always)]
    fn gt_mask(self, o: Self) -> LaneMask<N> {
        LaneMask(self.0.simd_gt(o.0))
    }
    #[inline(always)]
    fn ge_mask(self, o: Self) -> LaneMask<N> {
        LaneMask(self.0.simd_ge(o.0))
    }
    #[inline(always)]
    fn eq_mask(self, o: Self) -> LaneMask<N> {
        LaneMask(self.0.simd_eq(o.0))
    }
    #[inline(always)]
    fn nan_mask(self) -> LaneMask<N> {
        LaneMask(self.0.simd_is_nan())
    }
    #[inline(always)]
    fn finite_mask(self) -> LaneMask<N> {
        LaneMask(self.0.simd_is_finite())
    }
    #[inline(always)]
    fn sign_negative_mask(self) -> LaneMask<N> {
        LaneMask(self.0.simd_is_sign_negative())
    }
    #[inline(always)]
    fn select(m: LaneMask<N>, a: Self, b: Self) -> Self {
        Self(m.0.bitselect(a.0, b.0))
    }
    #[inline(always)]
    fn floor_index(self, max: usize) -> IndexLanes<N> {
        let max = index32(max);
        let x = self.to_array();
        IndexLanes(std::array::from_fn(|k| (x[k] as u32).min(max)))
    }
    #[inline(always)]
    fn from_index(i: IndexLanes<N>) -> Self {
        Self::from_array(i.0.map(|k| k as f64))
    }
    #[inline(always)]
    fn gather(table: &[f64], i: IndexLanes<N>) -> Self {
        Self::from_array(i.0.map(|k| table[k as usize]))
    }
    /// A branchless binary search: the same number of halvings on every lane,
    /// one gather each, then one comparison to step past the last knot at or
    /// below the value.
    #[inline]
    fn search_le(self, knots: &[f64]) -> IndexLanes<N> {
        if knots.is_empty() {
            return IndexLanes([0; N]);
        }
        let mut lo = IndexLanes::splat(0);
        let mut n = index32(knots.len()) as usize;
        while n > 1 {
            let half = n / 2;
            let mid = lo.offset(half);
            lo = IndexLanes::select(Self::gather(knots, mid).le_mask(self), mid, lo);
            n -= half;
        }
        lo.count_add(Self::gather(knots, lo).le_mask(self))
    }
    #[inline]
    fn scatter_add(self, table: &mut [f64], i: IndexLanes<N>) {
        for (x, k) in self.to_array().into_iter().zip(i.0) {
            table[k as usize] += x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every packed operation against the scalar `f64` operation, bit for bit,
    /// on values chosen to exercise rounding (non-representable quotients, an
    /// FMA whose unfused product rounds differently) and signed zero.
    /// `Float::mul_add` is pinned to single rounding on every target, and
    /// `mul_add_fast` to the scalar `f64::mul_add_fast`, which is fused exactly
    /// where [`HARDWARE_FMA`] claims. `wide`'s packed multiply-add is pinned to the
    /// same flag, so a flag that disagreed with the packed op would fail here.
    #[allow(clippy::disallowed_methods)] // compares against the fused reference
    fn packed_ops_match_scalar<const N: usize>()
    where
        Lanes<N>: SupportedLanes<N>,
    {
        let xs: [f64; N] = std::array::from_fn(|k| 0.1 + 0.37 * k as f64 - 0.9 * (k % 2) as f64);
        let ys: [f64; N] = std::array::from_fn(|k| 3.0 - 1.1 * k as f64);
        let zs: [f64; N] = std::array::from_fn(|k| -1e-17 * (k + 1) as f64);
        let (x, y, z) = (
            LaneField::<N>::from_array(xs),
            LaneField::<N>::from_array(ys),
            LaneField::<N>::from_array(zs),
        );
        let check = |got: LaneField<N>, want: &dyn Fn(usize) -> f64, what: &str| {
            for (k, g) in got.to_array().into_iter().enumerate() {
                assert_eq!(g.to_bits(), want(k).to_bits(), "{what} lane {k} (N = {N})");
            }
        };
        check(x + y, &|k| xs[k] + ys[k], "add");
        check(x - y, &|k| xs[k] - ys[k], "sub");
        check(x * y, &|k| xs[k] * ys[k], "mul");
        check(x / y, &|k| xs[k] / ys[k], "div");
        check(-x, &|k| -xs[k], "neg");
        check(x.abs().sqrt(), &|k| xs[k].abs().sqrt(), "sqrt");
        check(x.mul_add(y, z), &|k| xs[k].mul_add(ys[k], zs[k]), "mul_add");
        check(
            x.mul_add_fast(y, z),
            &|k| xs[k].mul_add_fast(ys[k], zs[k]),
            "mul_add_fast",
        );
        let packed = LanePack::mul_add(x.0, y.0, z.0).to_array();
        for k in 0..N {
            let want = if HARDWARE_FMA {
                xs[k].mul_add(ys[k], zs[k])
            } else {
                xs[k] * ys[k] + zs[k]
            };
            assert_eq!(
                packed[k].to_bits(),
                want.to_bits(),
                "packed mul_add lane {k} (N = {N})"
            );
        }
        check(x.atan2(y), &|k| xs[k].atan2(ys[k]), "atan2");
    }

    /// `select_with` on lanes: every lane gets the arm its mask names, bit for
    /// bit, and an arm no lane takes is never run.
    #[test]
    fn select_with_runs_only_the_arms_some_lane_takes() {
        use std::cell::Cell;
        let a = LaneField::<4>::from_array([1.0, -0.0, 3.5, f64::INFINITY]);
        let b = LaneField::<4>::from_array([-2.0, 0.0, f64::NAN, 7.25]);
        for (lanes, runs_a, runs_b) in [
            ([true; 4], 1, 0),
            ([false; 4], 0, 1),
            ([true, false, false, true], 1, 1),
            ([false, true, true, true], 1, 1),
        ] {
            let m = LaneMask::<4>::from_lanes(&lanes);
            let (ran_a, ran_b) = (Cell::new(0), Cell::new(0));
            let got = LaneField::<4>::select_with(
                m,
                || {
                    ran_a.set(ran_a.get() + 1);
                    a
                },
                || {
                    ran_b.set(ran_b.get() + 1);
                    b
                },
            );
            assert_eq!((ran_a.get(), ran_b.get()), (runs_a, runs_b), "{lanes:?}");
            for k in 0..4 {
                let want = if lanes[k] { a.lane(k) } else { b.lane(k) };
                assert_eq!(got.lane(k).to_bits(), want.to_bits(), "{lanes:?} lane {k}");
            }
        }
    }

    /// Signed distance from `a` to `b` in units in the last place, counted
    /// along the ordered bit patterns so it is exact across binades.
    fn signed_ulps(a: f64, b: f64) -> f64 {
        let ord = |x: f64| {
            let i = x.to_bits() as i64;
            if i < 0 {
                i64::MIN - i
            } else {
                i
            }
        };
        (ord(a) - ord(b)) as f64
    }

    /// One vector routine's measured error bound against glibc over a range a
    /// lane call site reads, as `(worst |ulp|, |mean signed ulp|)` limits.
    struct UlpCase {
        name: &'static str,
        limit: f64,
        /// `(base or argument, exponent)` for sample `i` of `n`.
        draw: fn(usize, usize) -> (f64, f64),
        lane: fn(&[f64], &[f64]) -> Vec<f64>,
        scalar: fn(f64, f64) -> f64,
    }

    /// The fraction `i·φ mod 1`: a low-discrepancy cover of `[0, 1)` that needs
    /// no generator.
    fn golden(i: usize) -> f64 {
        (i as f64 * 0.618_033_988_749_894_9).fract()
    }
    fn silver(i: usize) -> f64 {
        (i as f64 * 0.414_213_562_373_095_1).fract()
    }
    fn log_between(lo: f64, hi: f64, u: f64) -> f64 {
        (lo.ln() + u * (hi.ln() - lo.ln())).exp()
    }

    fn lanes_of<const N: usize>(
        xs: &[f64],
        ys: &[f64],
        f: impl Fn(LaneField<N>, LaneField<N>) -> LaneField<N>,
    ) -> Vec<f64>
    where
        Lanes<N>: SupportedLanes<N>,
    {
        xs.as_chunks::<N>()
            .0
            .iter()
            .zip(ys.as_chunks::<N>().0)
            .flat_map(|(x, y)| {
                f(LaneField::<N>::from_lanes(x), LaneField::<N>::from_lanes(y)).to_array()
            })
            .collect()
    }

    /// The limits are the worst error measured for `wide` 1.7.1 against glibc
    /// over 4M points per range (x86-64 baseline and x86-64-v3), plus headroom:
    /// `ln` and `exp` 1 ulp measured, 2 allowed; `ln_1p` 2, 3 allowed;
    /// `exp_m1` 5, 7 allowed; `powf` 2 with hardware FMA and 11 without, 4 and
    /// 16 allowed. The mean signed error measured at most 0.007 ulp anywhere.
    ///
    /// What this cannot see: an error under its limit on every point, so a
    /// routine that moved to a uniformly 1-ulp-low result passes the worst-case
    /// check; the mean check (|mean| ≤ 0.05 ulp) is what catches such a
    /// systematic shift. Arguments outside the drawn ranges (a positive
    /// subnormal, an infinite or NaN `powf` operand) are not covered here; the
    /// call sites exclude them.
    fn vector_libm_within_measured_ulps<const N: usize>()
    where
        Lanes<N>: SupportedLanes<N>,
    {
        const POINTS: usize = 200_000;
        let pow_limit = if HARDWARE_FMA { 4.0 } else { 16.0 };
        let cases = [
            UlpCase {
                name: "ln on [1e-300, 1e300]",
                limit: 2.0,
                draw: |i, _| (log_between(1e-300, 1e300, golden(i)), 0.0),
                lane: |x, y| lanes_of::<N>(x, y, |a, _| a.ln()),
                scalar: |x, _| x.ln(),
            },
            UlpCase {
                name: "ln on [0.5, 2]",
                limit: 2.0,
                draw: |i, _| (0.5 + 1.5 * golden(i), 0.0),
                lane: |x, y| lanes_of::<N>(x, y, |a, _| a.ln()),
                scalar: |x, _| x.ln(),
            },
            UlpCase {
                name: "exp on [-700, 700]",
                limit: 2.0,
                draw: |i, _| (-700.0 + 1400.0 * golden(i), 0.0),
                lane: |x, y| lanes_of::<N>(x, y, |a, _| a.exp()),
                scalar: |x, _| x.exp(),
            },
            UlpCase {
                name: "ln_1p on [-0.999, 1]",
                limit: 3.0,
                draw: |i, _| (-0.999 + 1.999 * golden(i), 0.0),
                lane: |x, y| lanes_of::<N>(x, y, |a, _| a.ln_1p()),
                scalar: |x, _| x.ln_1p(),
            },
            UlpCase {
                name: "exp_m1 on [-40, 40]",
                limit: 7.0,
                draw: |i, _| (-40.0 + 80.0 * golden(i), 0.0),
                lane: |x, y| lanes_of::<N>(x, y, |a, _| a.exp_m1()),
                scalar: |x, _| x.exp_m1(),
            },
            UlpCase {
                name: "powf on [1e-8, 1]^[0, 1]",
                limit: pow_limit,
                draw: |i, _| (log_between(1e-8, 1.0, golden(i)), silver(i)),
                lane: |x, y| lanes_of::<N>(x, y, |a, b| a.powf(b)),
                scalar: |x, y| x.powf(y),
            },
            UlpCase {
                name: "powf on [1, 1e8]^[0, 1]",
                limit: pow_limit,
                draw: |i, _| (log_between(1.0, 1e8, golden(i)), silver(i)),
                lane: |x, y| lanes_of::<N>(x, y, |a, b| a.powf(b)),
                scalar: |x, y| x.powf(y),
            },
            UlpCase {
                name: "powf on [1e-4, 1]^[-1, 3]",
                limit: pow_limit,
                draw: |i, _| (log_between(1e-4, 1.0, golden(i)), -1.0 + 4.0 * silver(i)),
                lane: |x, y| lanes_of::<N>(x, y, |a, b| a.powf(b)),
                scalar: |x, y| x.powf(y),
            },
        ];
        for case in cases {
            let (xs, ys): (Vec<f64>, Vec<f64>) =
                (0..POINTS).map(|i| (case.draw)(i, POINTS)).unzip();
            let got = (case.lane)(&xs, &ys);
            let (mut worst, mut sum) = (0.0_f64, 0.0);
            for ((&x, &y), &g) in xs.iter().zip(&ys).zip(&got) {
                let e = signed_ulps(g, (case.scalar)(x, y));
                assert!(
                    e.abs() <= case.limit,
                    "{} at N = {N}: {x:e}, {y:e} is {e} ulp from glibc (limit {})",
                    case.name,
                    case.limit
                );
                worst = worst.max(e.abs());
                sum += e;
            }
            let mean = sum / POINTS as f64;
            assert!(
                mean.abs() <= 0.05,
                "{} at N = {N}: mean signed error {mean} ulp",
                case.name
            );
            // The routine is not glibc's: some point must differ, or this test
            // compares glibc with itself and pins nothing.
            assert!(
                worst >= 1.0,
                "{} at N = {N} matched glibc everywhere",
                case.name
            );
        }
    }

    #[test]
    fn vector_libm_matches_glibc_within_measured_ulps() {
        vector_libm_within_measured_ulps::<2>();
        vector_libm_within_measured_ulps::<4>();
        vector_libm_within_measured_ulps::<8>();
    }

    /// The special values the call sites rely on: `ln` gives `−∞` at ±0 and NaN
    /// below it, `exp` overflows to `+∞` and underflows through the subnormals
    /// to 0, `ln_1p(−1) = −∞`, and NaN propagates; each as glibc does, bit for
    /// bit, at every width.
    fn vector_libm_special_values<const N: usize>()
    where
        Lanes<N>: SupportedLanes<N>,
    {
        type Unary<const N: usize> = (
            &'static str,
            fn(LaneField<N>) -> LaneField<N>,
            fn(f64) -> f64,
            &'static [f64],
        );
        let cases: [Unary<N>; 4] = [
            (
                "ln",
                |a| a.ln(),
                f64::ln,
                &[
                    0.0,
                    -0.0,
                    -1.0,
                    -f64::INFINITY,
                    f64::INFINITY,
                    f64::NAN,
                    1.0,
                    f64::MIN_POSITIVE,
                    f64::MAX,
                ],
            ),
            (
                "exp",
                |a| a.exp(),
                f64::exp,
                &[
                    709.78,
                    710.0,
                    -708.5,
                    -720.0,
                    -745.2,
                    -746.0,
                    f64::INFINITY,
                    -f64::INFINITY,
                    f64::NAN,
                    0.0,
                ],
            ),
            (
                "ln_1p",
                |a| a.ln_1p(),
                f64::ln_1p,
                &[-1.0, -1.5, -0.0, 0.0, f64::INFINITY, f64::NAN],
            ),
            (
                "exp_m1",
                |a| a.exp_m1(),
                f64::exp_m1,
                &[
                    -1000.0,
                    -0.0,
                    0.0,
                    710.0,
                    f64::INFINITY,
                    -f64::INFINITY,
                    f64::NAN,
                ],
            ),
        ];
        for (name, lane, scalar, xs) in cases {
            for p in packs::<N>(xs) {
                let got = lane(LaneField::<N>::from_array(p)).to_array();
                for k in 0..N {
                    let want = scalar(p[k]);
                    let same = got[k].to_bits() == want.to_bits()
                        || (got[k].is_nan() && want.is_nan())
                        || (want.is_finite()
                            && want != 0.0
                            && signed_ulps(got[k], want).abs() <= 2.0);
                    assert!(
                        same,
                        "{name}({:e}) at N = {N}: {:e}, glibc {:e}",
                        p[k], got[k], want
                    );
                }
            }
        }
    }

    #[test]
    fn vector_libm_special_values_match_glibc() {
        vector_libm_special_values::<2>();
        vector_libm_special_values::<4>();
        vector_libm_special_values::<8>();
    }

    /// The one documented departure: a positive subnormal reads `−∞`. If `wide`
    /// started returning glibc's finite value this would fail, and the call
    /// sites' assertions could be dropped.
    #[test]
    fn vector_ln_of_a_subnormal_is_minus_infinity() {
        let x = LaneField::<4>::splat(1e-310);
        assert_eq!(x.ln().lane(0), f64::NEG_INFINITY);
        assert!(1e-310_f64.ln().is_finite());
    }

    /// The call sites' guard fires on a used lane holding a subnormal, and
    /// ignores a lane the site discards.
    #[test]
    #[cfg(debug_assertions)]
    fn log_domain_assertion_reads_only_used_lanes() {
        use crate::helas::repr::debug_assert_log_domain;
        let x = LaneField::<4>::from_array([1.0, 1e-310, 0.0, 2.0]);
        let unused = LaneMask::<4>::from_lanes(&[true, false, true, true]);
        debug_assert_log_domain(x, unused);
        let used = LaneMask::<4>::splat(true);
        let fired = std::panic::catch_unwind(|| debug_assert_log_domain(x, used));
        assert!(fired.is_err(), "a used subnormal lane passed the guard");
    }

    #[test]
    fn packed_ops_match_scalar_bitwise() {
        packed_ops_match_scalar::<2>();
        packed_ops_match_scalar::<4>();
        packed_ops_match_scalar::<8>();
    }

    /// The `mul_add` probe above only discriminates if some lane's unfused
    /// `x*y + z` rounds differently from the fused one.
    #[test]
    #[allow(clippy::disallowed_methods)] // the fused reference itself
    fn mul_add_probe_separates_fused_from_unfused() {
        let (x, y, z) = (0.1_f64, 3.0_f64, -1e-17_f64);
        assert_ne!((x * y + z).to_bits(), x.mul_add(y, z).to_bits());
    }

    /// Values that separate the comparison and conversion semantics: NaN of
    /// both signs, signed zeros and infinities, a subnormal, values on and
    /// beside integer bin edges, and values past `u32::MAX`.
    fn edge_values() -> Vec<f64> {
        vec![
            f64::NAN,
            -f64::NAN,
            f64::NEG_INFINITY,
            -1e300,
            -1.5,
            -0.5,
            -0.0,
            0.0,
            f64::from_bits(1),
            0.5,
            1.0,
            1.0 + f64::EPSILON,
            63.0,
            63.999_999_999_999_99,
            64.0,
            4_294_967_295.0,
            4_294_967_296.5,
            1e300,
            f64::INFINITY,
        ]
    }

    /// Every `N`-lane pack of consecutive values from `xs` (wrapping), so each
    /// value sits in every lane position across the packs.
    fn packs<const N: usize>(xs: &[f64]) -> Vec<[f64; N]> {
        (0..xs.len())
            .map(|s| std::array::from_fn(|k| xs[(s + k) % xs.len()]))
            .collect()
    }

    /// An operation's name, its lane result, and the scalar operation each lane
    /// must match.
    type MaskCheck<'a, const N: usize> = (&'a str, LaneMask<N>, &'a dyn Fn(f64, f64) -> bool);

    fn masks_match_scalar<const N: usize>()
    where
        Lanes<N>: SupportedLanes<N>,
    {
        let xs = edge_values();
        let mut ys = edge_values();
        ys.rotate_left(5);
        for (a, b) in packs::<N>(&xs).into_iter().zip(packs::<N>(&ys)) {
            let (fa, fb) = (LaneField::<N>::from_array(a), LaneField::<N>::from_array(b));
            let checks: [MaskCheck<N>; 8] = [
                ("lt", fa.lt_mask(fb), &|x, y| x.lt_mask(y)),
                ("le", fa.le_mask(fb), &|x, y| x.le_mask(y)),
                ("gt", fa.gt_mask(fb), &|x, y| x.gt_mask(y)),
                ("ge", fa.ge_mask(fb), &|x, y| x.ge_mask(y)),
                ("eq", fa.eq_mask(fb), &|x, y| x.eq_mask(y)),
                ("nan", fa.nan_mask(), &|x, _| x.nan_mask()),
                ("finite", fa.finite_mask(), &|x, _| x.finite_mask()),
                ("sign", fa.sign_negative_mask(), &|x, _| {
                    x.sign_negative_mask()
                }),
            ];
            for (what, m, want) in checks {
                for k in 0..N {
                    assert_eq!(
                        m.lane(k),
                        want(a[k], b[k]),
                        "{what} lane {k}: {a:?} vs {b:?}"
                    );
                }
            }
            let picked = LaneField::select(fa.lt_mask(fb), fa, fb).to_array();
            for k in 0..N {
                let want = f64::select(a[k].lt_mask(b[k]), a[k], b[k]);
                assert_eq!(picked[k].to_bits(), want.to_bits(), "select lane {k}");
            }
        }
    }

    #[test]
    fn masks_and_select_match_scalar_per_lane() {
        masks_match_scalar::<2>();
        masks_match_scalar::<4>();
        masks_match_scalar::<8>();
    }

    fn indices_match_scalar<const N: usize>()
    where
        Lanes<N>: SupportedLanes<N>,
    {
        let table: Vec<f64> = (0..=64).map(|k| (k as f64 / 64.0).powf(1.7)).collect();
        for x in packs::<N>(&edge_values()) {
            let f = LaneField::<N>::from_array(x);
            for max in [0, 63, u32::MAX as usize] {
                let i = f.floor_index(max);
                for k in 0..N {
                    assert_eq!(
                        i.lane(k),
                        x[k].floor_index(max),
                        "floor_index lane {k} of {x:?}"
                    );
                    assert_eq!(i.lane(k), (x[k] as usize).min(max), "the draw's own cast");
                }
            }
            let i = f.floor_index(63);
            let (lo, hi) = (
                LaneField::gather(&table, i),
                LaneField::gather(&table, i.offset(1)),
            );
            let back = LaneField::<N>::from_index(i).to_array();
            for k in 0..N {
                let ik = x[k].floor_index(63);
                assert_eq!(lo.lane(k).to_bits(), f64::gather(&table, ik).to_bits());
                assert_eq!(hi.lane(k).to_bits(), table[ik + 1].to_bits());
                assert_eq!(back[k].to_bits(), f64::from_index(ik).to_bits());
            }
        }
    }

    #[test]
    fn floor_index_gather_and_from_index_match_scalar_per_lane() {
        indices_match_scalar::<2>();
        indices_match_scalar::<4>();
        indices_match_scalar::<8>();
    }

    #[test]
    #[should_panic(expected = "index out of bounds")]
    fn a_gather_past_the_table_panics() {
        let i = IndexLanes::<4>::from_lanes(&[0, 1, 2, 3]);
        LaneField::<4>::gather(&[0.0; 3], i);
    }

    fn search_matches_partition_point<const N: usize>(rng: &mut impl rand::Rng)
    where
        Lanes<N>: SupportedLanes<N>,
    {
        for len in [0, 1, 2, 3, 7, 50, 64, 100] {
            let mut knots: Vec<f64> = (0..len)
                .map(|_| rng.random::<f64>().powi(3) * 1e3)
                .collect();
            if len > 4 {
                knots[2] = knots[1];
                knots[3] = knots[1];
            }
            knots.sort_by(f64::total_cmp);
            let mut queries = edge_values();
            queries.extend(knots.iter().copied());
            queries.extend(knots.windows(2).map(|w| 0.5 * (w[0] + w[1])));
            queries.extend((0..40).map(|_| rng.random::<f64>() * 1.2e3 - 100.0));
            for q in packs::<N>(&queries) {
                let got = LaneField::<N>::from_array(q).search_le(&knots);
                for (k, &qk) in q.iter().enumerate() {
                    let want = knots.partition_point(|&kn| kn <= qk);
                    assert_eq!(
                        got.lane(k),
                        want,
                        "search_le lane {k}: {qk} over {len} knots"
                    );
                    assert_eq!(qk.search_le(&knots), want, "the f64 implementor");
                }
            }
        }
    }

    #[test]
    fn search_le_is_partition_point_per_lane() {
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x5EA4C_1);
        search_matches_partition_point::<2>(&mut rng);
        search_matches_partition_point::<4>(&mut rng);
        search_matches_partition_point::<8>(&mut rng);
    }

    /// Lanes sharing a bin add in lane order. The values are chosen so the order
    /// shows: `1e16 + 1` rounds back to `1e16`, so adding forward leaves 1 and
    /// adding backward leaves 0.
    #[test]
    fn scatter_add_adds_in_lane_order() {
        let x = LaneField::<4>::from_array([1e16, 1.0, -1e16, 1.0]);
        let i = IndexLanes::<4>::from_lanes(&[2, 2, 2, 2]);
        let mut table = [0.0; 4];
        x.scatter_add(&mut table, i);
        let mut forward = [0.0; 4];
        for k in 0..4 {
            x.lane(k).scatter_add(&mut forward, i.lane(k));
        }
        let mut backward = [0.0; 4];
        for k in (0..4).rev() {
            x.lane(k).scatter_add(&mut backward, i.lane(k));
        }
        assert_eq!(table.map(f64::to_bits), forward.map(f64::to_bits));
        assert_ne!(
            forward[2].to_bits(),
            backward[2].to_bits(),
            "the order must show"
        );

        let spread = IndexLanes::<4>::from_lanes(&[3, 0, 3, 1]);
        let mut table = [0.5; 4];
        x.scatter_add(&mut table, spread);
        let mut want = [0.5; 4];
        for k in 0..4 {
            want[spread.lane(k)] += x.lane(k);
        }
        assert_eq!(table.map(f64::to_bits), want.map(f64::to_bits));
    }

    fn mask_reductions<const N: usize>()
    where
        Lanes<N>: SupportedLanes<N>,
    {
        for pattern in 0u32..(1 << N) {
            let b: [bool; N] = std::array::from_fn(|k| pattern >> k & 1 == 1);
            let m = LaneMask::<N>::from_lanes(&b);
            for (k, &bk) in b.iter().enumerate() {
                assert_eq!(m.lane(k), bk);
                assert_eq!((!m).lane(k), !bk);
            }
            assert_eq!(m.any(), b.iter().any(|&x| x), "any of {b:?}");
            assert_eq!(m.all(), b.iter().all(|&x| x), "all of {b:?}");
            let other = LaneMask::<N>::from_lanes(&std::array::from_fn::<_, N, _>(|k| k % 3 == 0));
            for (k, &bk) in b.iter().enumerate() {
                assert_eq!((m & other).lane(k), bk & other.lane(k));
                assert_eq!((m | other).lane(k), bk | other.lane(k));
                assert_eq!((m ^ other).lane(k), bk ^ other.lane(k));
            }
            let agreed = m.all() || !m.any();
            if agreed {
                assert_eq!(m.uniform(), b[0]);
            } else if cfg!(debug_assertions) {
                let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.uniform()));
                assert!(
                    caught.is_err(),
                    "uniform must panic on {b:?} in a debug build"
                );
            } else {
                assert_eq!(m.uniform(), b[0], "release takes lane 0's answer");
            }
        }
        assert!(LaneMask::<N>::splat(true).all() && !LaneMask::<N>::splat(false).any());
    }

    #[test]
    fn mask_any_all_and_uniform_over_every_pattern() {
        mask_reductions::<2>();
        mask_reductions::<4>();
        mask_reductions::<8>();
    }

    fn index_ops_match_usize<const N: usize>(rng: &mut impl rand::Rng)
    where
        Lanes<N>: SupportedLanes<N>,
    {
        for _ in 0..200 {
            let a: [usize; N] = std::array::from_fn(|_| rng.random_range(0..1000));
            let b: [usize; N] = std::array::from_fn(|_| rng.random_range(0..1000));
            let m: [bool; N] = std::array::from_fn(|_| rng.random());
            let (ia, ib) = (
                IndexLanes::<N>::from_lanes(&a),
                IndexLanes::<N>::from_lanes(&b),
            );
            let mask = LaneMask::<N>::from_lanes(&m);
            let (stride, off, lo, hi) =
                (rng.random_range(1..50), rng.random_range(0..50), 100, 700);
            for k in 0..N {
                assert_eq!(ia.lane(k), a[k]);
                assert_eq!(ia.plus(ib).lane(k), a[k].plus(b[k]));
                assert_eq!(ia.offset(off).lane(k), a[k].offset(off));
                assert_eq!(ia.mul_add(stride, ib).lane(k), a[k].mul_add(stride, b[k]));
                assert_eq!(ia.clamp_index(lo, hi).lane(k), a[k].clamp_index(lo, hi));
                assert_eq!(ia.count_add(mask).lane(k), a[k].count_add(m[k]));
                assert_eq!(ia.eq_mask(ib).lane(k), a[k].eq_mask(b[k]));
                assert!(ia.eq_mask(ia).lane(k));
                assert_eq!(
                    IndexLanes::select(mask, ia, ib).lane(k),
                    usize::select(m[k], a[k], b[k])
                );
            }
            assert_eq!(IndexLanes::<N>::splat(off).lane(N - 1), off);
        }
        // Lane 0 sits at 0, where the decrement saturates; the others are above.
        let a: [usize; N] = std::array::from_fn(|k| k * 3);
        let dec = IndexLanes::<N>::from_lanes(&a).saturating_dec();
        assert_eq!(dec.lane(0), 0, "the decrement holds at 0");
        for (k, &ak) in a.iter().enumerate() {
            assert_eq!(dec.lane(k), ak.saturating_dec(), "lane {k}");
            assert_eq!(dec.lane(k), ak.saturating_sub(1), "lane {k}");
        }
    }

    fn bits_match_scalar<W, const N: usize>(rng: &mut impl rand::Rng, word: impl Fn(u64) -> W)
    where
        W: BitWord,
        Lanes<N>: SupportedLanes<N>,
    {
        for _ in 0..200 {
            // A zero word in roughly one lane in four, so eq_zero sees both answers.
            let draw = |rng: &mut dyn rand::RngCore| {
                let w: u64 = rng.next_u64();
                word(if w.is_multiple_of(4) { 0 } else { w })
            };
            let a: [W; N] = std::array::from_fn(|_| draw(&mut *rng));
            let b: [W; N] = std::array::from_fn(|_| draw(&mut *rng));
            let (la, lb) = (
                BitLanes::<W, N>::from_lanes(&a),
                BitLanes::<W, N>::from_lanes(&b),
            );
            let mask = la.eq_zero();
            for k in 0..N {
                assert_eq!((la & lb).lane(k), a[k] & b[k]);
                assert_eq!((la | lb).lane(k), a[k] | b[k]);
                assert_eq!((la ^ lb).lane(k), a[k] ^ b[k]);
                assert_eq!((!la).lane(k), !a[k]);
                assert_eq!(mask.lane(k), a[k].eq_zero());
                assert_eq!(
                    BitLanes::select(mask, la, lb).lane(k),
                    W::select(a[k].eq_zero(), a[k], b[k])
                );
            }
        }
    }

    #[test]
    fn index_and_bit_lanes_match_scalar() {
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(0x1DE8_1);
        index_ops_match_usize::<2>(&mut rng);
        index_ops_match_usize::<4>(&mut rng);
        index_ops_match_usize::<8>(&mut rng);
        bits_match_scalar::<u32, 4>(&mut rng, |w| w as u32);
        bits_match_scalar::<u32, 8>(&mut rng, |w| w as u32);
        bits_match_scalar::<u64, 2>(&mut rng, |w| w);
        bits_match_scalar::<u64, 4>(&mut rng, |w| w);
    }

    #[test]
    fn from_lanes_and_lane_round_trip() {
        let x = [1.5, -0.0, f64::NAN, 7.0];
        let f = <LaneField<4> as Lanewise>::from_lanes(&x);
        for (k, v) in x.iter().enumerate() {
            assert_eq!(f.lane(k).to_bits(), v.to_bits());
        }
        assert_eq!(<LaneField<4> as Lanewise>::splat(2.5).to_array(), [2.5; 4]);
        assert_eq!(<LaneField<4> as Lanewise>::LANES, 4);
        assert_eq!(<f64 as Lanewise>::LANES, 1);
    }

    #[test]
    #[should_panic(expected = "a pack of 4 lanes")]
    fn from_lanes_rejects_the_wrong_width() {
        <LaneField<4> as Lanewise>::from_lanes(&[1.0, 2.0]);
    }

    /// Every `bool`-returning operation on a pack, on packs whose lanes agree:
    /// the common answer, which is the scalar answer on any lane.
    #[test]
    #[allow(clippy::eq_op)]
    fn guarded_operations_answer_for_agreeing_lanes() {
        let a = LaneField::<4>::from_array([1.0; 4]);
        let b = LaneField::<4>::from_array([2.0; 4]);
        assert!(a < b && a <= b && b > a && a != b && a == a);
        assert_eq!(a.partial_cmp(&b), Some(std::cmp::Ordering::Less));
        assert!(!a.is_nan() && a.is_finite() && a.is_normal() && !a.is_infinite());
        assert!(a.is_sign_positive() && !a.is_sign_negative());
        assert!(LaneField::<4>::from_array([-0.0; 4]).is_sign_negative());
        assert!(LaneField::<4>::from_array([0.0, -0.0, 0.0, 0.0]).is_zero());
        assert_eq!(a.classify(), FpCategory::Normal);
        assert_eq!(a.to_i32(), Some(1));
        assert_eq!(Float::integer_decode(a), Float::integer_decode(1.0_f64));
        // A NaN lane equals nothing, itself included, on every lane alike.
        let nan = LaneField::<4>::from_array([f64::NAN; 4]);
        assert!(nan != nan && nan.is_nan());
    }

    /// The same operations on packs whose lanes disagree: a debug build panics,
    /// a release build takes lane 0's answer.
    #[test]
    fn guarded_operations_on_disagreeing_lanes() {
        let a = LaneField::<4>::from_array([1.0, 2.0, 3.0, 4.0]);
        let b = LaneField::<4>::from_array([1.0, 2.0, 5.0, 0.0]);
        let mixed = LaneField::<4>::from_array([1.0, -0.0, f64::NAN, f64::INFINITY]);
        let ops: [(&str, &dyn Fn() -> bool, bool); 12] = [
            ("==", &|| a == b, true),
            ("<", &|| a < b, false),
            (
                "partial_cmp",
                &|| a.partial_cmp(&b) == Some(std::cmp::Ordering::Equal),
                true,
            ),
            ("is_nan", &|| mixed.is_nan(), false),
            ("is_finite", &|| mixed.is_finite(), true),
            ("is_infinite", &|| mixed.is_infinite(), false),
            ("is_normal", &|| mixed.is_normal(), true),
            ("is_sign_negative", &|| mixed.is_sign_negative(), false),
            ("is_sign_positive", &|| mixed.is_sign_positive(), true),
            ("is_zero", &|| mixed.is_zero(), false),
            ("classify", &|| mixed.classify() == FpCategory::Normal, true),
            ("to_i64", &|| a.to_i64() == Some(1), true),
        ];
        for (what, op, lane0) in ops {
            if cfg!(debug_assertions) {
                let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(op));
                assert!(
                    caught.is_err(),
                    "{what} must panic on disagreeing lanes in a debug build"
                );
            } else {
                assert_eq!(
                    op(),
                    lane0,
                    "{what} takes lane 0's answer in a release build"
                );
            }
        }
    }
}

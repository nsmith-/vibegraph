//! Lane-against-scalar comparison at a tolerance, for tests.
//!
//! A lane pack's `exp`, `ln`, `exp_m1`, `ln_1p` and `powf` are vector routines
//! within a few ulp of glibc's (see [`LaneField`](crate::helas::eval::LaneField)),
//! so a lane value computed through one is close to the scalar value rather
//! than equal to it. Each test that compares the two names its tolerance, set
//! from the largest difference measured on its own points with headroom, and
//! states what that tolerance cannot detect.
//!
//! Every difference these helpers accept is far below any physical scale, and
//! far above the bit flip of a wrong index or a swapped lane: a value read from
//! the wrong lane, point or flavor differs at order one.

use std::fmt::Display;

/// `|got − want| ≤ rel · max(|got|, |want|)`, with non-finite values and zeros
/// required to match exactly (a NaN matches a NaN).
#[track_caller]
pub(crate) fn assert_rel(got: f64, want: f64, rel: f64, what: impl Display) {
    probe(rel_diff(got, want));
    let ok = if got.is_finite() && want.is_finite() {
        (got - want).abs() <= rel * got.abs().max(want.abs())
    } else {
        got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan())
    };
    assert!(
        ok,
        "{what}: {got:e} against {want:e}, relative difference {:e} over {rel:e}",
        rel_diff(got, want)
    );
}

/// `|got − want| ≤ rel · max(|got|, |want|, scale)`: [`assert_rel`] for a
/// component that can be zero while the quantity it belongs to is not, such
/// as a momentum component beside its energy.
#[track_caller]
pub(crate) fn assert_rel_scaled(got: f64, want: f64, rel: f64, scale: f64, what: impl Display) {
    let s = got.abs().max(want.abs()).max(scale.abs());
    probe(if got == want {
        0.0
    } else {
        (got - want).abs() / s
    });
    let ok = if got.is_finite() && want.is_finite() {
        (got - want).abs() <= rel * s
    } else {
        got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan())
    };
    assert!(
        ok,
        "{what}: {got:e} against {want:e} at scale {scale:e}, over {rel:e} relative"
    );
}

/// `|got − want| ≤ abs`, for a value whose natural scale is fixed (a cosine,
/// a unit-interval coordinate) and whose relative error grows where it nears
/// zero by cancellation.
#[track_caller]
pub(crate) fn assert_abs(got: f64, want: f64, abs: f64, what: impl Display) {
    probe(-(got - want).abs());
    let ok = if got.is_finite() && want.is_finite() {
        (got - want).abs() <= abs
    } else {
        got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan())
    };
    assert!(
        ok,
        "{what}: {got:e} against {want:e}, absolute difference {:e} over {abs:e}",
        (got - want).abs()
    );
}

/// [`assert_rel`] on every element, the slices being of one length.
#[track_caller]
pub(crate) fn assert_all_rel(got: &[f64], want: &[f64], rel: f64, what: impl Display) {
    assert_eq!(got.len(), want.len(), "{what}: lengths");
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        assert_rel(g, w, rel, format_args!("{what}, element {i}"));
    }
}

/// The relative difference [`assert_rel`] bounds: zero for equal values.
pub(crate) fn rel_diff(got: f64, want: f64) -> f64 {
    if got == want {
        return 0.0;
    }
    (got - want).abs() / got.abs().max(want.abs())
}

/// With `LANE_CLOSE_LOG` set, print each nonzero difference a helper checks
/// (an absolute one negated) beside its test's name: the measurement each
/// tolerance is set from. Run the tests with `--test-threads=1 --nocapture`.
fn probe(d: f64) {
    if std::env::var_os("LANE_CLOSE_LOG").is_some() && d != 0.0 && d.is_finite() {
        let t = std::thread::current();
        eprintln!("LANECLOSE {} {d:e}", t.name().unwrap_or("?"));
    }
}

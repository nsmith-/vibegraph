//! A fault point in the evaluation of sampled points, compiled into debug
//! builds only.
//!
//! With `VIBEGRAPH_FAULT_SAMPLED_POINT` set to a count `N`, the `N`th point of
//! the process that passes its cuts is refused as a scale prescription that
//! does not apply to it would refuse it: what whoever drives the sampling has
//! to stop on. Release builds, every shipped binary among them, compile it to
//! nothing, so no environment can reach it there; debug builds read the
//! variable once.

use crate::proton::SampledPointFault;

/// The refusal injected at the point just evaluated, if it is the one asked
/// for.
#[cfg(debug_assertions)]
pub(crate) fn at_point() -> Option<SampledPointFault> {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::OnceLock;

    static AT: OnceLock<Option<u64>> = OnceLock::new();
    static SEEN: AtomicU64 = AtomicU64::new(0);
    let at = (*AT.get_or_init(|| {
        std::env::var("VIBEGRAPH_FAULT_SAMPLED_POINT")
            .ok()
            .and_then(|v| v.trim().parse().ok())
    }))?;
    (SEEN.fetch_add(1, Ordering::Relaxed) + 1 == at).then_some(SampledPointFault::Scale(
        crate::coupling::scales::ScaleError::UnsupportedChoice { choice: 0 },
    ))
}

#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn at_point() -> Option<SampledPointFault> {
    None
}

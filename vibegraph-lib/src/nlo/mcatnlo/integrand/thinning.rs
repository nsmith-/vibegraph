//! Fewer emissions from small Borns.
//!
//! A Born amplitude takes a tenth of the time of a whole matched point, and its size says
//! much of the size of the point's weight. A point whose Born has the size `s` is
//! evaluated with the probability `p(s)`, and its weight is then divided by it:
//!
//! ```text
//! p(s) = max(LEAST, min(1, s/s₁))
//! ```
//!
//! Integrals do not depend on `s₁`, and neither do distributions of events. Time and
//! variance do: the two change as
//!
//! ```text
//! time ∝ RELATIVE_COST + ⟨p⟩,   variance ∝ ⟨s²/p⟩,
//! ```
//!
//! if the emission varies as much at any Born.

use serde::{Deserialize, Serialize};

/// The time of the size of a Born over that of a whole point.
const RELATIVE_COST: f64 = 0.1;

/// The least probability. The emission from a Born can count where the Born does not.
const LEAST: f64 = 0.05;

/// The size `s₁` of one channel from which every point is evaluated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct FullSize(f64);

impl FullSize {
    /// The one of least time and variance over Borns of the given sizes.
    pub(super) fn best(sizes: &[f64]) -> Self {
        let mean = sizes.iter().sum::<f64>() / sizes.len() as f64;
        if !(mean > 0.0 && mean.is_finite()) {
            return Self(0.0);
        }
        let product = |full: &Self| {
            let (mut time, mut variance) = (RELATIVE_COST * sizes.len() as f64, 0.0);
            for &size in sizes.iter().filter(|&&size| size > 0.0) {
                let p = full.probability(size);
                time += p;
                variance += size * size / p;
            }
            time * variance
        };
        let candidates = (-4..=24).map(|n| Self(mean * 2.0_f64.powf(0.5 * n as f64)));
        std::iter::once(Self(0.0))
            .chain(candidates)
            .min_by(|a, b| product(a).total_cmp(&product(b)))
            .unwrap_or_default()
    }

    /// That a point is evaluated.
    pub(super) fn probability(self, size: f64) -> f64 {
        if self.0 > 0.0 {
            (size / self.0).clamp(LEAST, 1.0)
        } else {
            1.0
        }
    }
}

/// `draw` decides with the probability `p`: `None` if against, otherwise a uniform that
/// is independent of the decision.
pub(super) fn kept(p: f64, draw: f64) -> Option<f64> {
    (draw < p).then(|| draw / p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal Borns are all evaluated, and of Borns with sizes over some decades fewer, at
    /// less time times variance.
    ///
    /// Catches a probability that falls with the size, and time and variance weighed the
    /// wrong way round. Blind to the ratio of the times.
    #[test]
    fn points_are_thinned_where_it_pays() {
        assert_eq!(FullSize::best(&[3.0; 100]).probability(3.0), 1.0);
        assert_eq!(FullSize::best(&[0.0; 100]).probability(0.0), 1.0);
        let sizes: Vec<f64> = (0..1000)
            .map(|n| 10.0_f64.powf(-0.004 * n as f64))
            .collect();
        let full = FullSize::best(&sizes);
        let p: Vec<f64> = sizes.iter().map(|&size| full.probability(size)).collect();
        assert!(p.windows(2).all(|p| p[1] <= p[0]), "{full:?}");
        assert_eq!((p[0], p[999]), (1.0, LEAST));
        let time = RELATIVE_COST + p.iter().sum::<f64>() / 1000.0;
        let square = |by: &dyn Fn(usize) -> f64| -> f64 {
            (0..1000).map(|n| sizes[n] * sizes[n] / by(n)).sum()
        };
        let gain = (1.0 + RELATIVE_COST) * square(&|_| 1.0) / (time * square(&|n| p[n]));
        assert!(gain > 1.5, "{gain}");
    }

    #[test]
    fn a_decision_leaves_a_uniform() {
        let draws = (0..4000).map(|n| (n as f64 + 0.5) / 4000.0);
        let left: Vec<f64> = draws.filter_map(|draw| kept(0.25, draw)).collect();
        assert_eq!(left.len(), 1000);
        for (n, draw) in left.iter().enumerate() {
            assert!((draw - (n as f64 + 0.5) / 1000.0).abs() < 1e-12);
        }
    }
}

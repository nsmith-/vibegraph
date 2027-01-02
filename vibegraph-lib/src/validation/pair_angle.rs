//! An exact angular distribution as the reference for a `2 → 2` event sample.
//!
//! Comparing many generated samples with one banked event sample gives
//! *correlated* p-values: every comparison carries the reference's own
//! fluctuation. At 20 000 events against a 10 000-event reference, two thirds of
//! the variance of each CDF difference is the reference's, and no number of
//! generation seeds averages it away. Where the distribution is known by
//! quadrature there is no such term, each seed is an independent draw, and the
//! sample size is bounded by this side alone.
//!
//! At fixed beams a `2 → 2` process has one non-trivial variable, the polar
//! angle, and its distribution is a one-dimensional integral of |M|².
//! [`PairAngle`] holds that integral as `validation/madgraph/gen_w_pair_angle.py`
//! tabulates it from MadGraph's matrix element, and offers two comparisons:
//!
//! * [`PairAngle::as_sample`] lays the distribution out as events, so the named
//!   observables of [`samples::compare`](super::samples::compare) are computed on
//!   both sides by one code path;
//! * [`PairAngle::fit`] bins a large sample of cosines at equal probability and
//!   takes a one-sample χ².
//!
//! What neither sees: an error common to this crate's |M|² and MadGraph's, the
//! cross section (both are normalised), and the record's spins, flows and scales,
//! which carry no kinematics.

use std::f64::consts::TAU;
use std::path::Path;

use serde::Deserialize;
use statrs::function::gamma::gamma_ur;

use super::samples::EventSample;
use crate::lhef::record::{LheEvent, STATUS_OUTGOING};

/// Equal-probability bins of [`PairAngle::fit`].
pub const ANGLE_BINS: usize = 20;

/// Points [`PairAngle::as_sample`] lays down. They are stratified and so carry no
/// fluctuation, while the two-sample KS p-value counts them as random: with `n`
/// generated events it reads the gap at `n·N/(n + N)` effective events instead
/// of `n`. At 20 000 events that understates `λ` by 2.4%, towards agreement.
const EXACT_POINTS: usize = 400_000;

/// The polar-angle distribution of the first outgoing leg of a `2 → 2` process.
#[derive(Clone, Debug, Deserialize)]
pub struct PairAngle {
    pub sqrt_s: f64,
    /// The cross section the same quadrature gives, in picobarns.
    pub sigma_pb: f64,
    /// `cos θ` below which a probability `i/(len − 1)` lies, from −1 to 1.
    cos_quantiles: Vec<f64>,
}

/// A binned sample against [`PairAngle`], in effective counts.
#[derive(Clone, Debug)]
pub struct AngleFit {
    pub chi2: f64,
    pub dof: usize,
    pub p: f64,
    /// Each bin's effective count; all are expected at `expected`.
    pub counts: Vec<f64>,
    pub expected: f64,
}

#[derive(Deserialize)]
struct Table {
    rows: std::collections::BTreeMap<String, PairAngle>,
}

impl PairAngle {
    /// The row `key` of the committed table, or `None` where it has none.
    ///
    /// # Panics
    ///
    /// On an unreadable table, or quantiles that do not increase from −1 to 1.
    pub fn load(path: &Path, key: &str) -> Option<Self> {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let mut table: Table =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        let row = table.rows.remove(key)?;
        let q = &row.cos_quantiles;
        assert!(
            q.first() == Some(&-1.0) && q.last() == Some(&1.0) && q.is_sorted_by(|a, b| a < b),
            "[{key}] the quantiles do not increase from -1 to 1"
        );
        assert_eq!(
            (q.len() - 1) % ANGLE_BINS,
            0,
            "[{key}] the bins must fall on quantiles"
        );
        Some(row)
    }

    /// `cos θ` at cumulative probability `u`, linear between quantiles.
    fn quantile(&self, u: f64) -> f64 {
        let q = &self.cos_quantiles;
        let x = u * (q.len() - 1) as f64;
        let i = (x as usize).min(q.len() - 2);
        q[i] + (x - i as f64) * (q[i + 1] - q[i])
    }

    /// The distribution as unit-weight events: `template` with its outgoing pair
    /// turned to each of a stratified set of angles, the `pdg` leg at `cos θ`.
    /// The azimuth is uniform, which unpolarized beams make exact.
    ///
    /// # Panics
    ///
    /// If `template` is not a back-to-back pair at the table's energy.
    pub fn as_sample(&self, template: &LheEvent, pdg: i32) -> EventSample {
        // Kronecker sequence: the azimuths are uniform, and independent of the
        // angle, which increases with the index.
        const GOLDEN: f64 = 0.618_033_988_749_894_9;
        let out: Vec<usize> = (0..template.particles.len())
            .filter(|&i| template.particles[i].status == STATUS_OUTGOING)
            .collect();
        assert_eq!(out.len(), 2, "the template is not a 2 -> 2 event");
        let energy: f64 = out.iter().map(|&i| template.particles[i].momentum[0]).sum();
        assert!(
            (energy / self.sqrt_s - 1.0).abs() < 1e-9,
            "the template sits at sqrt(s) = {energy}, the table at {}",
            self.sqrt_s
        );
        let [_, x, y, z] = template.particles[out[0]].momentum;
        let k = (x * x + y * y + z * z).sqrt();
        let events = (0..EXACT_POINTS)
            .map(|i| {
                let c = self.quantile((i as f64 + 0.5) / EXACT_POINTS as f64);
                let s = ((1.0 - c) * (1.0 + c)).max(0.0).sqrt();
                let phi = TAU * (i as f64 * GOLDEN).fract();
                let p = [k * s * phi.cos(), k * s * phi.sin(), k * c];
                let mut event = LheEvent {
                    source: None,
                    ..template.clone()
                };
                for &leg in &out {
                    let particle = &mut event.particles[leg];
                    let sign = if particle.pdg == pdg { 1.0 } else { -1.0 };
                    for (component, value) in particle.momentum[1..].iter_mut().zip(p) {
                        *component = sign * value;
                    }
                }
                event
            })
            .collect();
        EventSample {
            events,
            weights: vec![1.0; EXACT_POINTS],
            sigma_pb: self.sigma_pb,
        }
    }

    /// One-sample χ² of `(cos θ, weight)` entries in [`ANGLE_BINS`]
    /// equal-probability bins.
    ///
    /// The whole sample is scaled to its effective size, so for unequal weights
    /// the counts keep their shape and lose precision.
    pub fn fit(&self, sample: &[(f64, f64)]) -> AngleFit {
        let stride = (self.cos_quantiles.len() - 1) / ANGLE_BINS;
        let inner: Vec<f64> = (1..ANGLE_BINS)
            .map(|b| self.cos_quantiles[b * stride])
            .collect();
        let mut counts = vec![0.0; ANGLE_BINS];
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for &(c, w) in sample {
            counts[inner.partition_point(|&edge| edge <= c)] += w;
            sum += w;
            sum_sq += w * w;
        }
        counts.iter_mut().for_each(|n| *n *= sum / sum_sq);
        let expected = sum * sum / sum_sq / ANGLE_BINS as f64;
        let chi2 = counts
            .iter()
            .map(|n| (n - expected).powi(2) / expected)
            .sum::<f64>();
        let dof = ANGLE_BINS - 1;
        AngleFit {
            chi2,
            dof,
            // `gamma_ur` takes no zero argument, and Q(a, 0) = 1.
            p: if chi2 > 0.0 {
                gamma_ur(dof as f64 / 2.0, chi2 / 2.0)
            } else {
                1.0
            },
            counts,
            expected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lhef::observables::Labelling;
    use crate::lhef::record::{LheParticle, STATUS_INCOMING};
    use crate::validation::samples::compare;

    const E: f64 = 250.0;

    /// A distribution with a forward peak, `cos θ = 1 − 2(1 − u)²`.
    fn peaked() -> PairAngle {
        PairAngle {
            sqrt_s: 2.0 * E,
            sigma_pb: 1.0,
            cos_quantiles: (0..=1000)
                .map(|i| 1.0 - 2.0 * (1.0 - i as f64 / 1000.0).powi(2))
                .collect(),
        }
    }

    fn pair() -> LheEvent {
        let leg = |pdg, status, pz| LheParticle {
            pdg,
            status,
            mothers: [0, 0],
            color: [0, 0],
            momentum: [E, 0.0, 0.0, pz],
            mass: 0.0,
            lifetime: 0.0,
            spin: 1.0,
        };
        LheEvent {
            process_id: 1,
            weight: 1.0,
            scale: E,
            alpha_qed: 0.0,
            alpha_qcd: 0.0,
            particles: vec![
                leg(-11, STATUS_INCOMING, E),
                leg(11, STATUS_INCOMING, -E),
                leg(24, STATUS_OUTGOING, -200.0),
                leg(-24, STATUS_OUTGOING, 200.0),
            ],
            trailer: Vec::new(),
            source: None,
        }
    }

    fn cosines(sample: &EventSample, leg: usize) -> Vec<(f64, f64)> {
        sample
            .events
            .iter()
            .map(|e| (e.particles[leg].momentum[3] / 200.0, 1.0))
            .collect()
    }

    /// The events the distribution is laid out as fall evenly in its own bins,
    /// for the named leg and not for the other one.
    #[test]
    fn the_laid_out_events_follow_the_distribution() {
        let exact = peaked();
        let sample = exact.as_sample(&pair(), 24);
        let fit = exact.fit(&cosines(&sample, 2));
        for n in &fit.counts {
            assert!((n - fit.expected).abs() <= 1.0, "{n} in a bin");
        }
        assert!(exact.fit(&cosines(&sample, 3)).p < 1e-100);
        let same = compare(&sample, &sample, Labelling::Fine);
        assert!(same.ks.iter().any(|c| c.observable == "cos(w+)"));
    }

    /// The χ² by hand: weights leave the shape alone and scale the total to
    /// `(Σw)²/Σw²`.
    #[test]
    fn the_fit_counts_a_weighted_sample_at_its_effective_size() {
        let exact = peaked();
        // One entry per bin, at its middle, the first at three times the weight.
        let mut sample: Vec<(f64, f64)> = (0..ANGLE_BINS)
            .map(|b| (exact.quantile((b as f64 + 0.5) / ANGLE_BINS as f64), 1.0))
            .collect();
        sample[0].1 = 3.0;
        let (sum, sum_sq) = (22.0, 28.0);
        let fit = exact.fit(&sample);
        assert!((fit.expected - sum * sum / sum_sq / 20.0).abs() < 1e-12);
        assert!((fit.counts[0] - 3.0 * sum / sum_sq).abs() < 1e-12);
        let by_hand = (sum / sum_sq) * ((3.0f64 - 1.1).powi(2) + 19.0 * 0.01) / 1.1;
        assert!((fit.chi2 - by_hand).abs() < 1e-12);
        assert_eq!(fit.dof, 19);
    }
}

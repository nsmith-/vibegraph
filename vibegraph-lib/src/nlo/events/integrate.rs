//! The integration a matched sample is generated from.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use tracing::{info, warn};

use super::artifact::{
    cost_factor, MatchedArtifact, MatchedChannel, MatchedPart, MatchedSetup, ProbePoint,
};
use super::{EventIntegrand, Provisional};
use crate::artifact::{StoredMaxima, StoredScanBudget, WRITER_VERSION};
use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
use crate::generate::scan_seed;
use crate::hadronic::{ChannelIntegration, VEGAS_ALPHA_MAPPED};
use crate::phasespace::GEV2_TO_PB;
use crate::sampler::CoordRole;
use crate::ufo::reader_version::MODEL_READER_VERSION;
use crate::unweight::{ChannelIntegrand, MaxRule, NoUsableWeight, Unweighter, UNIT_EXCESS_SHARE};
use crate::vegas::{IterationCombination, VegasConfig};

/// Flat draws a channel's probe point is looked for in.
const PROBE_DRAWS: usize = 10_000;
const PROBE_SEED_OFFSET: u64 = 0x5052_4F42;

/// Why a matched integration gives nothing to generate from.
#[derive(Debug, thiserror::Error)]
pub enum MatchedIntegrationError {
    #[error("{0}")]
    Layout(String),
    #[error("the integration was stopped before it had an estimate or its maxima")]
    Stopped,
    #[error("the cross section is not a number: the integrand is not finite at some point")]
    NotFinite,
    #[error(transparent)]
    NoWeight(#[from] NoUsableWeight),
}

/// Shares per part: the modulus, the negative values, the leading-order weight and the
/// part of it without a one-loop amplitude.
const SHARES: usize = 4;

/// An integrand with each part's modulus and leading-order weight for shares, so that the
/// integration measures them from the same points as the part's cross section.
struct WithModuli<'a, I> {
    integrand: &'a I,
    /// Per channel, its part.
    part: Vec<usize>,
    parts: usize,
}

impl<I: EventIntegrand> ChannelIntegrand for WithModuli<'_, I> {
    fn channel_count(&self) -> usize {
        self.integrand.channel_count()
    }
    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.integrand.channel_grid_ndim(channel)
    }
    fn scale_draw_ndim(&self) -> usize {
        self.integrand.scale_draw_ndim()
    }
    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.integrand.coordinate_roles(channel)
    }
    fn min_refine_accepted(&self) -> usize {
        self.integrand.min_refine_accepted()
    }
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.integrand.value_in_channel(channel, u)
    }
    fn share_count(&self) -> usize {
        SHARES * self.parts
    }
    fn share_window(&self, channel: usize) -> std::ops::Range<usize> {
        let first = SHARES * self.part[channel];
        first..first + SHARES
    }
    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let point = self.integrand.point(channel, u);
        if point.value != 0.0 {
            let own = &mut shares[SHARES * self.part[channel]..][..SHARES];
            own[0] += point.modulus;
            own[1] += point.value.min(0.0);
            own[2] += point.leading_order.all;
            own[3] += point.leading_order.without_virtual;
        }
        point.value
    }
}

/// Train `integrand`'s grids under `budget`, measure every part's `σ` and
/// `σ_abs`, and scan for the maxima events are accepted against.
///
/// The precision a [`Budget::Target`] asks for is relative to `σ_abs`, which is
/// also what a sample's own error is relative to: a `σ` that is a small
/// difference of large parts does not make the run chase it.
pub fn integrate<I: EventIntegrand>(
    integrand: &I,
    setup: MatchedSetup,
    budget: Budget,
    seed: u64,
    stop: &StopSignal,
) -> Result<MatchedArtifact, MatchedIntegrationError> {
    let layout = integrand.parts();
    let alphas = integrand.channel_weights();
    let count = integrand.channel_count();
    let listed: usize = layout.iter().map(|p| p.channels).sum();
    let total: f64 = alphas.iter().sum();
    if listed != count || alphas.len() != count || layout.iter().any(|p| p.channels == 0) {
        return Err(MatchedIntegrationError::Layout(format!(
            "the integrand has {count} channels, {listed} of them in its {} parts, and {} \
             channel weights; every part needs a channel and every channel a weight",
            layout.len(),
            alphas.len()
        )));
    }
    if !(alphas.iter().all(|a| *a > 0.0) && (total - 1.0).abs() < 1e-9) {
        return Err(MatchedIntegrationError::Layout(format!(
            "the channel weights are not positive numbers that sum to one (sum {total})"
        )));
    }
    let split = WithModuli {
        integrand,
        part: layout
            .iter()
            .enumerate()
            .flat_map(|(k, p)| std::iter::repeat_n(k, p.channels))
            .collect(),
        parts: layout.len(),
    };
    let (channels, _, report) = integrate_channels(
        &split,
        &alphas,
        &VegasConfig::new(VEGAS_ALPHA_MAPPED),
        IterationCombination::default(),
        budget,
        BlockAllocation::Neyman,
        seed,
        stop,
    );
    if report.kept_iterations == 0 {
        return Err(MatchedIntegrationError::Stopped);
    }
    let mut parts = Vec::with_capacity(layout.len());
    let mut first = 0;
    for (k, p) in layout.iter().enumerate() {
        let own = &channels[first..first + p.channels];
        first += p.channels;
        let sigma: f64 = own.iter().map(|c| c.result.integral).sum();
        let variance: f64 = own.iter().map(|c| c.result.std_dev.powi(2)).sum();
        let [modulus, negative, all, without_virtual] =
            [0, 1, 2, 3].map(|s| report.shares[SHARES * k + s].integral);
        // Without a negative value the modulus is σ itself, to the bit: the event
        // strategies read an inequality as a sample with signs.
        let modulus = if negative == 0.0 {
            sigma
        } else {
            modulus.max(sigma.abs())
        };
        if !(sigma.is_finite() && variance.is_finite() && modulus.is_finite()) {
            return Err(MatchedIntegrationError::NotFinite);
        }
        parts.push(MatchedPart {
            kind: p.kind,
            born_multiplicity: p.born_multiplicity,
            channels: p.channels,
            sigma_pb: sigma * GEV2_TO_PB,
            sigma_err_pb: variance.sqrt() * GEV2_TO_PB,
            sigma_abs_pb: modulus * GEV2_TO_PB,
            leading_order_pb: all * GEV2_TO_PB,
            without_virtual_pb: without_virtual * GEV2_TO_PB,
        });
    }

    let rule = MaxRule::truncated(UNIT_EXCESS_SHARE).expect("a share below one");
    let scan = Unweighter::try_scan_stoppable(
        &Provisional(integrand),
        channels.iter().map(|c| (&c.grid, c.neval)),
        scan_seed(seed),
        rule,
        Some(stop),
    )?
    .ok_or(MatchedIntegrationError::Stopped)?;
    for channel in scan.empty_channels() {
        warn!("maxima:   channel {channel} gave no weight in its scan and will give no events");
    }
    let artifact = MatchedArtifact {
        writer_version: WRITER_VERSION.to_string(),
        model_reader_version: MODEL_READER_VERSION,
        setup,
        neval: channels.iter().map(|c| c.neval).sum(),
        niter: report.iterations,
        seed,
        parts,
        maxima: StoredMaxima {
            budget: StoredScanBudget::IntegrationShare,
            excess_share: rule.excess_share(),
            seed: scan_seed(seed),
            channels: scan.stored_channels(),
        },
        probe: probe(integrand, &channels, seed),
        channels: channels
            .into_iter()
            .zip(alphas)
            .map(|(c, alpha)| MatchedChannel {
                alpha,
                neval: c.neval,
                grid: c.grid,
                sigma_pb: c.result.integral * GEV2_TO_PB,
                sigma_err_pb: c.result.std_dev * GEV2_TO_PB,
            })
            .collect(),
    };
    for line in summary(&artifact) {
        info!("{line}");
    }
    Ok(artifact)
}

/// The value of an event at one point per channel, the first of a flat stream at which
/// the integrand does not vanish.
fn probe<I: EventIntegrand>(
    integrand: &I,
    channels: &[ChannelIntegration],
    seed: u64,
) -> Vec<ProbePoint> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ PROBE_SEED_OFFSET);
    let drawn = (0..channels.len()).filter_map(|channel| {
        let ndim = integrand.channel_grid_ndim(channel) + integrand.scale_draw_ndim();
        (0..PROBE_DRAWS).find_map(|_| {
            let u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
            (integrand.envelope(channel, &u) != 0.0).then_some((channel, u))
        })
    });
    let drawn: Vec<_> = drawn.collect();
    drawn
        .into_par_iter()
        .map(|(channel, u)| ProbePoint {
            value: integrand.event_value(channel, &u),
            channel,
            u,
        })
        .collect()
}

/// The integration in words: a line per part and the total, each with its modulus,
/// then what the signs mean for a sample.
pub fn summary(artifact: &MatchedArtifact) -> Vec<String> {
    let mut lines: Vec<String> = artifact
        .parts
        .iter()
        .map(|p| {
            format!(
                "part:     {}: sigma {:.6e} +- {:.2e} pb, modulus {:.6e} pb, {:.2}% \
                 negative, {} channel{}",
                p.label(),
                p.sigma_pb,
                p.sigma_err_pb,
                p.sigma_abs_pb,
                100.0 * p.negative_fraction(),
                p.channels,
                if p.channels == 1 { "" } else { "s" }
            )
        })
        .collect();
    let ((sigma, error), modulus) = (artifact.sigma_pb(), artifact.sigma_abs_pb());
    lines.push(format!(
        "total:    sigma {sigma:.6e} +- {error:.2e} pb, modulus {modulus:.6e} pb"
    ));
    let negative = artifact.negative_fraction();
    lines.push(format!(
        "signs:    {:.2}% of the events will have negative weight, which takes {:.3} times as many \
         events as without; the signs of N events measure sigma to {:.3e} pb / sqrt(N)",
        100.0 * negative,
        cost_factor(negative),
        2.0 * modulus * (negative * (1.0 - negative)).sqrt(),
    ));
    lines
}

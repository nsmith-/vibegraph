//! Events of a matched next-to-leading-order cross section
//! ([`crate::nlo::events`]).
//!
//! The sample is drawn as a leading-order one is, with the integrand's parts (S
//! and H events, per Born multiplicity) in place of final-state multiplicities.
//! Points are accepted on the modulus and keep their sign, so every event weighs
//! `±σ_abs` (`IDWTUP = −4`) and the weights average to `σ`. Under
//! [`Strategy::Quota`], the default, each part gives its share `σ_abs,k/σ_abs` of
//! the events.
//!
//! What the weights estimate is the integral itself: a point above its channel's
//! maximum is written more than once, in the mean as often as its modulus exceeds
//! the maximum, so nothing is cut off at the maxima. Each part's modulus is the
//! integration's and its sign balance the events' own.

use std::collections::BTreeMap;

use tracing::{info, warn};

use super::{
    describe_budget, describe_rule, describe_scan_budget, emit_to, err, scaled, scan_seed,
    stored_maxima_mismatch, weight_strategy, GenerateError, GenerateOptions, GenerateSettings,
    GenerateSummary, MaximaSource, Strategy, GEN_SEED_OFFSET, MAX_TRIALS_PER_EVENT,
};
use crate::lhef::emit::{
    EmitPlan, EmitSummary, EventSource, PartSigma, UnweightStrategy, WeightedEvent,
};
use crate::lhef::record::LheEvent;
use crate::lhef::write::{generator_element, nlo_run_card, slha_block, InputsRead};
use crate::nlo::events::artifact::MatchedArtifact;
use crate::nlo::events::integrate::summary;
use crate::nlo::events::{CandidateError, EventIntegrand, Provisional, LABEL_DRAWS};
use crate::phasespace::GEV2_TO_PB;
use crate::ufo::EvaluatedModel;
use crate::unweight::blocks::BlockedPass;
use crate::unweight::{AcceptedPoint, UnweightStats, Unweighter};

/// What a matched generation reads besides its artifact and integrand.
#[derive(Clone, Copy)]
pub struct MatchedAssets<'a> {
    /// The artifact's model at the parameters the artifact records.
    pub evaluated: &'a EvaluatedModel,
    /// What was read to build the integrand, written to the event file's header.
    pub inputs: &'a InputsRead,
}

/// Draw the events of `artifact` and write them to `options.out`.
///
/// `integrand` must be the one the artifact was integrated with, at the channel
/// weights the artifact records; one that disagrees with the artifact's stored
/// values is refused.
pub fn generate<I: EventIntegrand>(
    artifact: &MatchedArtifact,
    integrand: &I,
    assets: &MatchedAssets<'_>,
    settings: &GenerateSettings,
    options: &GenerateOptions<'_>,
) -> Result<GenerateSummary, GenerateError> {
    let setup = &artifact.setup;
    if options.strategy == Strategy::StochasticRounding {
        return Err(err(
            "stochastic rounding writes unit weights, which cannot carry the signs of a matched \
             sample; use the quota strategy",
        ));
    }
    if options.reweight.is_some() {
        return Err(err(
            "a reweight card's weights are ratios of leading-order matrix elements, which the \
             events of a matched sample are not distributed by",
        ));
    }
    if settings.nevents == 0 {
        return Err(err("no events requested"));
    }
    artifact
        .check_integrand(integrand)
        .map_err(|e| err(e.to_string()))?;
    let mut settings = settings.clone();
    if settings.systematics.enabled {
        info!("systematics: no variation weights are written for matched events");
        settings.systematics.enabled = false;
        settings.systematics.request = None;
    }

    info!("process:  {}", setup.process);
    for line in summary(artifact) {
        info!("{line}");
    }
    let (unweighter, maxima) = maxima(artifact, integrand, options)?;
    let mut source = MatchedSource::new(
        artifact,
        integrand,
        unweighter,
        options.seed ^ GEN_SEED_OFFSET,
        options.strategy == Strategy::Quota,
    );
    let strategy = weight_strategy(options);
    let (sigma_pb, sigma_err_pb) = artifact.sigma_pb();
    let card = &setup.run_card;
    // One `<init>` line per Born multiplicity, with the integration's own cross
    // section: what a sample of each is normalised to by itself.
    let mut processes: BTreeMap<i32, PartSigma> = BTreeMap::new();
    for p in &artifact.parts {
        let own = processes
            .entry(p.layout().process_id(setup.merging.is_some()))
            .or_insert(PartSigma::unsigned(0.0, 0.0));
        own.sigma_pb += p.sigma_pb;
        own.sigma_err_pb = own.sigma_err_pb.hypot(p.sigma_err_pb);
        own.sigma_abs_pb += p.sigma_abs_pb;
    }
    let (process_ids, process_sigmas) = processes.into_iter().unzip();
    let plan = EmitPlan {
        nevents: settings.nevents as usize,
        sigma_pb,
        sigma_err_pb,
        sigma_abs_pb: artifact.sigma_abs_pb(),
        parts: artifact
            .parts
            .iter()
            .map(|p| PartSigma {
                sigma_pb: p.sigma_pb,
                sigma_err_pb: p.sigma_err_pb,
                sigma_abs_pb: p.sigma_abs_pb,
            })
            .collect(),
        beam_pdg: setup.beam_pdg,
        beam_energy: [card.ebeam1, card.ebeam2],
        pdf_group: [0, 0],
        pdf_set: [card.pdfsup(); 2],
        process_ids,
        process_sigmas,
        trailer: vec![generator_element(
            "vibegraph",
            env!("CARGO_PKG_VERSION"),
            "",
        )],
        header_blocks: vec![
            nlo_run_card(
                card,
                &settings,
                options.seed,
                setup.merging.map(|merging| merging.ptj),
            ),
            slha_block(assets.evaluated),
            assets.inputs.header_block(),
        ],
        header: Some(provenance(artifact, options, strategy.as_ref())),
        reweights: Vec::new(),
        event_norm: settings.event_norm,
        systematics: None,
    };
    let written = emit_to(options, &mut source, &plan, strategy.as_ref());
    // A strategy sees an event that cannot be made as a source that ran dry.
    if let Some(fault) = source.fault.take() {
        return Err(err(format!(
            "the integrand gave a point a weight but no event: {fault}"
        )));
    }
    let sample = written?;
    let stats = source.stats();
    info!(
        "sampling: {} events from {} accepted points in {} trials (efficiency {:.4e})",
        sample.written,
        sample.drawn,
        stats.trials,
        stats.efficiency()
    );
    info!(
        "overweight: rate {:.3e}, modulus share {:.3e} of which {:.3e} above the maxima and kept \
         as copies, largest |w|/w_max {:.3}, {} records repeating an event already written",
        stats.overweight_fraction(),
        stats.overweight_weight_share(),
        stats.excess_share(),
        stats.ratio_max,
        sample.duplicates
    );
    info!("{}", source.kept_line());
    for line in outcome(artifact, &sample) {
        info!("{line}");
    }
    info!("strategy: {}", strategy.describe());
    Ok(GenerateSummary {
        overweight_share: stats.overweight_weight_share(),
        sample,
        maxima,
    })
}

/// The stored maxima where they were scanned under the budget and rule this run
/// asks for, a scan of the stored grids otherwise.
fn maxima<I: EventIntegrand>(
    artifact: &MatchedArtifact,
    integrand: &I,
    options: &GenerateOptions<'_>,
) -> Result<(Unweighter, MaximaSource), GenerateError> {
    let seed = scan_seed(options.seed);
    let why = if options.rescan {
        Some("a rescan was asked for".to_string())
    } else {
        stored_maxima_mismatch(&artifact.maxima, artifact.channels.len(), options)
    };
    let (scan, source) = match why {
        None => {
            info!(
                "maxima:   stored by the integration: {}, {}; not scanned",
                describe_budget(artifact.maxima.budget),
                describe_rule(options.max_rule)
            );
            let scan = Unweighter::from_stored(
                &Provisional(integrand),
                artifact.channels.iter().map(|c| &c.grid),
                &artifact.maxima.channels,
                seed,
            )?;
            (scan, MaximaSource::Stored)
        }
        Some(why) => {
            info!(
                "scan:     {} on every part's modulus, since {why}",
                describe_scan_budget(options.scan_points)
            );
            let scan = Unweighter::try_scan_stoppable(
                &Provisional(integrand),
                artifact
                    .channels
                    .iter()
                    .map(|c| (&c.grid, options.scan_points.draws_for(c.neval))),
                seed,
                options.max_rule,
                options.stop,
            )?
            .ok_or(GenerateError::ScanStopped)?;
            (scan, MaximaSource::Scanned)
        }
    };
    let scan = scaled(scan, options.max_scale);
    let efficiency = artifact.sigma_abs_pb() / (scan.total_w_max() * GEV2_TO_PB);
    if let Some(observe) = options.on_scan {
        observe(efficiency);
    }
    info!(
        "maxima:   sum {:.6e} pb, predicted efficiency {efficiency:.4e} (modulus over maxima)",
        scan.total_w_max() * GEV2_TO_PB
    );
    let empty = scan.empty_channels();
    if !empty.is_empty() {
        warn!(
            "{} of {} channels gave no weight in their scan and will never be drawn from \
             ({empty:?})",
            empty.len(),
            artifact.channels.len()
        );
    }
    Ok((scan, source))
}

/// The provenance the file carries in its header.
fn provenance(
    artifact: &MatchedArtifact,
    options: &GenerateOptions<'_>,
    strategy: &dyn UnweightStrategy,
) -> String {
    let (sigma, error) = artifact.sigma_pb();
    let mut text = format!(
        "process {}\nmatched next-to-leading-order S and H events\nartifact {}\n\
         integration sigma {sigma:.6e} +- {error:.6e} pb, modulus {:.6e} pb\n",
        artifact.setup.process,
        options.artifact_label,
        artifact.sigma_abs_pb(),
    );
    for p in &artifact.parts {
        text.push_str(&format!(
            "part {}: sigma {:.6e} +- {:.6e} pb, modulus {:.6e} pb\n",
            p.label(),
            p.sigma_pb,
            p.sigma_err_pb,
            p.sigma_abs_pb
        ));
    }
    // The strategies describe themselves for weights of one sign.
    text.push_str(&format!(
        "seed {}\nweights are signed: \"sigma\" in the next line is the modulus\n{}",
        options.seed,
        strategy.describe()
    ));
    text
}

/// What the signs and weights of a finished sample came to. Deviations are given
/// relative to the modulus and in units of the error, which stay meaningful where
/// `σ` is small against `σ_abs`; a deviation relative to `σ` does not.
pub fn outcome(artifact: &MatchedArtifact, sample: &EmitSummary) -> Vec<String> {
    let (sigma, error) = artifact.sigma_pb();
    let modulus = artifact.sigma_abs_pb();
    let (file, file_error) = file_estimate(modulus, sample);
    let mut lines: Vec<String> = (artifact.parts.iter().zip(&sample.parts))
        .map(|(part, written)| {
            format!(
                "part:     {}: {} of {} events are negative, {:.2}% against {:.2}% expected",
                part.label(),
                written.negative,
                written.written,
                100.0 * written.negative as f64 / written.written.max(1) as f64,
                100.0 * part.negative_fraction()
            )
        })
        .collect();
    lines.extend([
        format!(
            "signs:    {} of {} events are negative, {:.2}% against {:.2}% expected",
            sample.negative,
            sample.written,
            100.0 * sample.negative as f64 / sample.written as f64,
            100.0 * artifact.negative_fraction()
        ),
        format!(
            "sigma:    the events' signs give {file:.6e} +- {file_error:.2e} pb; the integration \
             gave {sigma:.6e} +- {error:.2e} pb (difference {:+.3}% of the modulus, pull {:+.2})",
            100.0 * (file - sigma) / modulus,
            (file - sigma) / file_error.hypot(error).max(f64::MIN_POSITIVE),
        ),
        format!(
            "modulus:  {:.6e} pb from the accept/reject pass, {modulus:.6e} pb from the integration",
            sample.sample_sigma_abs_pb
        ),
    ]);
    lines
}

/// The cross section the signs of `sample`'s events measure, every event weighing
/// `±modulus`, and its binomial error `2·modulus·√(f(1 − f)/N)` at the negative
/// fraction `f`. With each part's count fixed the error is somewhat smaller.
pub fn file_estimate(modulus: f64, sample: &EmitSummary) -> (f64, f64) {
    let n = sample.written as f64;
    let negative = sample.negative as f64 / n;
    (
        modulus * (1.0 - 2.0 * negative),
        2.0 * modulus * (negative * (1.0 - negative) / n).sqrt(),
    )
}

/// What becomes of a provisionally accepted point: its event and its value over its
/// envelope, or nothing.
type Settled = Result<Option<(LheEvent, f64)>, CandidateError>;

/// The labels' draws, and one that keeps or drops the event.
type Pass = BlockedPass<Settled, { LABEL_DRAWS + 1 }>;

/// The events that a pass has given.
#[derive(Clone, Copy, Debug, Default)]
struct Kept {
    events: u64,
    /// The sum of the weights' moduli, and of those of the negative ones.
    weight: f64,
    negative_weight: f64,
    /// The sum of what the events' values have above their envelopes, each over its
    /// envelope and times the weight it was accepted with, and the largest such ratio.
    above: f64,
    largest: f64,
}

/// The accept/reject passes over an [`EventIntegrand`] as a replayable source: one
/// pass per part, or one over every part.
///
/// A pass accepts points on their [envelope](EventIntegrand::envelope), and the event of
/// one is kept by its value over that.
struct MatchedSource<'s, I> {
    artifact: &'s MatchedArtifact,
    integrand: &'s I,
    /// Per channel, its part.
    part_of: Vec<usize>,
    passes: Vec<Pass>,
    kept: Vec<Kept>,
    by_part: bool,
    /// The first accepted point that gave no event, in words; the source is empty
    /// after it.
    fault: Option<String>,
}

impl<'s, I: EventIntegrand> MatchedSource<'s, I> {
    fn new(
        artifact: &'s MatchedArtifact,
        integrand: &'s I,
        unweighter: Unweighter,
        seed: u64,
        by_part: bool,
    ) -> Self {
        let part_of: Vec<usize> = artifact
            .parts
            .iter()
            .enumerate()
            .flat_map(|(k, p)| std::iter::repeat_n(k, p.channels))
            .collect();
        // A strategy asks a plan of one part for no part in particular.
        let by_part = by_part && artifact.parts.len() > 1;
        let trials = MAX_TRIALS_PER_EVENT as u64;
        let passes = if by_part {
            let mut first = 0;
            artifact
                .parts
                .iter()
                .enumerate()
                .map(|(k, p)| {
                    let own = first..first + p.channels;
                    first = own.end;
                    BlockedPass::in_lane(unweighter.restricted_to(own), seed, trials, k as u64)
                })
                .collect()
        } else {
            vec![BlockedPass::new(unweighter, seed, trials)]
        };
        MatchedSource {
            artifact,
            integrand,
            part_of,
            kept: vec![Kept::default(); passes.len()],
            passes,
            by_part,
            fault: None,
        }
    }

    /// The trials' counts of every pass.
    fn stats(&self) -> UnweightStats {
        let mut merged = UnweightStats::default();
        for pass in &self.passes {
            merged.absorb(pass.stats());
        }
        merged
    }

    /// The cross section that the events of a pass carry, and that of their moduli, in pb.
    fn sigma_of(&self, lane: usize) -> (f64, f64) {
        let (pass, kept) = (&self.passes[lane], &self.kept[lane]);
        let trials = pass.stats().trials as f64;
        if trials == 0.0 {
            return (0.0, 0.0);
        }
        let scale = pass.total_w_max() * GEV2_TO_PB / trials;
        (
            (kept.weight - 2.0 * kept.negative_weight) * scale,
            kept.weight * scale,
        )
    }

    fn sigma(&self) -> (f64, f64) {
        (0..self.passes.len())
            .map(|lane| self.sigma_of(lane))
            .fold((0.0, 0.0), |sum, of| (sum.0 + of.0, sum.1 + of.1))
    }

    /// Of the events as a whole: how many provisionally accepted points were kept, and what
    /// was above the envelope.
    fn kept_line(&self) -> String {
        let sum = |of: fn(&Kept) -> f64| self.kept.iter().map(of).sum::<f64>();
        let events = sum(|k| k.events as f64);
        format!(
            "envelope: {events} events of {} provisionally accepted points, modulus share {:.3e} \
             above the envelope and kept, largest |value|/envelope {:.3}",
            self.stats().accepted,
            sum(|k| k.above) / sum(|k| k.weight).max(f64::MIN_POSITIVE),
            self.kept.iter().map(|k| k.largest).fold(0.0, f64::max)
        )
    }

    fn next_from(&mut self, lane: usize) -> Option<WeightedEvent> {
        if self.fault.is_some() {
            return None;
        }
        let integrand = self.integrand;
        let merged = self.artifact.setup.merging.is_some();
        let layout = |channel: usize| self.artifact.parts[self.part_of[channel]].layout();
        let prepare = |point: &AcceptedPoint, draws: [f64; LABEL_DRAWS + 1]| -> Settled {
            let (labels, keep) = draws.split_first_chunk().expect("more draws than labels");
            let candidate = integrand.candidate(point.channel, &point.u, labels)?;
            let ratio = candidate.value / integrand.envelope(point.channel, &point.u);
            if keep[0] >= ratio.abs() {
                return Ok(None);
            }
            let record = candidate.record(&layout(point.channel), merged)?;
            Ok(Some((record, ratio)))
        };
        let (pass, kept) = (self.passes.get_mut(lane)?, &mut self.kept[lane]);
        // A part whose scan found no weight has nothing to draw.
        if !(pass.total_w_max() > 0.0) {
            return None;
        }
        loop {
            let (point, settled) = pass.next(&Provisional(integrand), &prepare)?;
            let (record, ratio) = match settled {
                Ok(Some(event)) => event,
                Ok(None) => continue,
                Err(e) => {
                    self.fault = Some(format!("channel {}: {e}", point.channel));
                    return None;
                }
            };
            let weight = (point.weight * ratio.abs().max(1.0)).copysign(ratio);
            kept.events += 1;
            kept.weight += weight.abs();
            if weight < 0.0 {
                kept.negative_weight += weight.abs();
            }
            kept.above += weight.abs() - point.weight;
            kept.largest = kept.largest.max(ratio.abs());
            return Some(WeightedEvent {
                record,
                weight,
                part: self.part_of[point.channel],
                reweights: Vec::new(),
                lo_record: None,
            });
        }
    }

    fn part_sigma(&self, part: usize) -> Option<(f64, f64)> {
        (self.by_part && part < self.passes.len()).then(|| self.sigma_of(part))
    }
}

impl<I: EventIntegrand> EventSource for MatchedSource<'_, I> {
    fn next_event(&mut self) -> Option<WeightedEvent> {
        if self.by_part {
            return None;
        }
        self.next_from(0)
    }

    fn draws_by_part(&self) -> bool {
        self.by_part
    }

    fn next_event_in(&mut self, part: usize) -> Option<WeightedEvent> {
        if self.by_part {
            self.next_from(part)
        } else {
            None
        }
    }

    fn part_sigma_pb(&self, part: usize) -> Option<f64> {
        self.part_sigma(part).map(|(sigma, _)| sigma)
    }

    fn part_sigma_abs_pb(&self, part: usize) -> Option<f64> {
        self.part_sigma(part).map(|(_, modulus)| modulus)
    }

    fn restart(&mut self) {
        for pass in &mut self.passes {
            pass.restart();
        }
        self.kept.fill(Kept::default());
        self.fault = None;
    }

    fn sigma_pb(&self) -> f64 {
        self.sigma().0
    }

    fn sigma_abs_pb(&self) -> f64 {
        self.sigma().1
    }
}

//! The event chain of a matched next-to-leading-order cross section, on a stand-in
//! integrand whose cross sections are known in closed form: integration, artifact,
//! accept/reject with signs, and the Les Houches file.
//!
//! Nothing here says that a real integrand is right: only that what one supplies
//! arrives in the file with the right weight.

#[path = "common/matched_standin.rs"]
mod matched_standin;

use std::path::{Path, PathBuf};

use matched_standin::{pair_mass, setup, StandIn};
use vibegraph::budget::{Budget, StopSignal};
use vibegraph::generate::matched::{file_estimate, generate, outcome, MatchedAssets};
use vibegraph::generate::{
    default_max_rule, GenerateError, GenerateOptions, GenerateSummary, MaximaSource,
    OutputEncoding, Strategy,
};
use vibegraph::lhef::parse::LheFile;
use vibegraph::lhef::record::LheEvent;
use vibegraph::lhef::write::InputsRead;
use vibegraph::nlo::events::artifact::{
    MatchedArtifact, MatchedArtifactError, MATCHED_FORMAT_VERSION,
};
use vibegraph::nlo::events::integrate::{integrate, summary, MatchedIntegrationError};
use vibegraph::nlo::events::{
    signed_pick, CandidateError, EventCandidate, EventIntegrand, EventPart, LeadingOrder,
    PointValue, LABEL_DRAWS,
};
use vibegraph::nlo::fxfx::sample::Multiplicities;
use vibegraph::nlo::mcatnlo::scale::EventKind;
use vibegraph::phasespace::GEV2_TO_PB;
use vibegraph::ufo::bind::bind_recorded;
use vibegraph::unweight::{ChannelIntegrand, ScanBudget};

const SEEDS: std::ops::Range<u64> = 1..11;

fn integrated(standin: &StandIn, seed: u64) -> MatchedArtifact {
    integrated_as(standin, standin, seed)
}

/// The integration of an integrand that has the cross sections of `standin`.
fn integrated_as(integrand: &impl EventIntegrand, standin: &StandIn, seed: u64) -> MatchedArtifact {
    integrate(
        integrand,
        setup(standin),
        Budget::Fixed {
            neval: 20_000,
            niter: 6,
        },
        seed,
        &StopSignal::default(),
    )
    .expect("the integration")
}

/// A [`StandIn`] that evaluates a part of its contributions at a tenth of an integration's
/// points: a multiple of the contribution's amplitude that rises with a coordinate the
/// rest does not depend on, and whose mean is not zero. It is negative, above the
/// envelope's margin and in either order with the rest's sign somewhere.
struct Costly(StandIn);

impl Costly {
    const SHARE: f64 = 0.1;
    const MARGIN: f64 = 0.15;

    /// The contributions without the costly part, and with it.
    fn weights(&self, channel: usize, u: &[f64]) -> [Vec<f64>; 2] {
        let (part, _) = self.0.part(channel);
        let whole = StandIn::weights(part, u);
        let without = (whole.iter().zip(&part.contributions))
            .map(|(w, c)| w - 0.4 * c.amplitude.abs() * (u[2] - 0.2))
            .collect();
        [without, whole]
    }

    fn pick(&self, channel: usize, u: &[f64], weights: &[f64]) -> f64 {
        let pick = signed_pick(weights, u[u.len() - 1]);
        pick.map_or(0.0, |pick| pick.value) * self.factor(channel)
    }

    fn factor(&self, channel: usize) -> f64 {
        self.0.part(channel).1 / GEV2_TO_PB
    }
}

fn size(weights: &[f64]) -> f64 {
    weights.iter().map(|w| w.abs()).sum()
}

impl ChannelIntegrand for Costly {
    fn channel_count(&self) -> usize {
        self.0.channel_count()
    }
    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.0.channel_grid_ndim(channel)
    }
    fn scale_draw_ndim(&self) -> usize {
        self.0.scale_draw_ndim()
    }
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.point(channel, u).value
    }
}

impl EventIntegrand for Costly {
    fn parts(&self) -> Vec<EventPart> {
        self.0.parts()
    }
    fn channel_weights(&self) -> Vec<f64> {
        self.0.channel_weights()
    }

    fn point(&self, channel: usize, u: &[f64]) -> PointValue {
        let [without, whole] = self.weights(channel, u);
        let share = if (u[3] * 1024.0).fract() < Self::SHARE {
            1.0 / Self::SHARE
        } else {
            0.0
        };
        let sampled: Vec<f64> = (without.iter().zip(&whole))
            .map(|(near, whole)| near + share * (whole - near))
            .collect();
        let modulus = size(&without) + share * (size(&whole) - size(&without));
        PointValue {
            value: self.pick(channel, u, &sampled),
            modulus: modulus * self.factor(channel),
            leading_order: LeadingOrder::default(),
        }
    }

    fn event_value(&self, channel: usize, u: &[f64]) -> f64 {
        self.0.value_in_channel(channel, u)
    }

    fn envelope(&self, channel: usize, u: &[f64]) -> f64 {
        let (part, _) = self.0.part(channel);
        let margin: f64 = part.contributions.iter().map(|c| c.amplitude.abs()).sum();
        let [without, _] = self.weights(channel, u);
        (size(&without) + Self::MARGIN * margin) * self.factor(channel)
    }

    fn candidate(
        &self,
        channel: usize,
        u: &[f64],
        labels: &[f64; LABEL_DRAWS],
    ) -> Result<EventCandidate, CandidateError> {
        self.0.candidate(channel, u, labels)
    }
}

fn options(out: PathBuf, strategy: Strategy, seed: u64) -> GenerateOptions<'static> {
    GenerateOptions {
        seed,
        strategy,
        scan_points: ScanBudget::IntegrationShare,
        max_rule: default_max_rule(strategy),
        rescan: false,
        max_rule_named: false,
        max_scale: 1.0,
        reweight: None,
        out,
        encoding: OutputEncoding::Plain,
        artifact_label: "matched.bin.zst".to_string(),
        on_scan: None,
        stop: None,
    }
}

fn draw(
    artifact: &MatchedArtifact,
    integrand: &impl EventIntegrand,
    nevents: u64,
    options: &GenerateOptions<'_>,
) -> Result<GenerateSummary, GenerateError> {
    let evaluated = bind_recorded(artifact.loaded_model().unwrap().model, &[], &[]).unwrap();
    let inputs = InputsRead {
        pdf: None,
        grid_sha256: "0".repeat(64),
        systematics: Vec::new(),
    };
    let mut settings = artifact.setup.generate.clone();
    settings.nevents = nevents;
    generate(
        artifact,
        integrand,
        &MatchedAssets {
            evaluated: &evaluated,
            inputs: &inputs,
        },
        &settings,
        options,
    )
}

/// The file of `nevents` events, read back.
fn sample(
    artifact: &MatchedArtifact,
    integrand: &impl EventIntegrand,
    nevents: u64,
    strategy: Strategy,
    seed: u64,
) -> (GenerateSummary, String, LheFile) {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("events.lhe");
    let summary = draw(
        artifact,
        integrand,
        nevents,
        &options(out.clone(), strategy, seed),
    )
    .expect("a sample");
    let text = std::fs::read_to_string(out).unwrap();
    let file = LheFile::parse(&text).expect("the file reads back");
    (summary, text, file)
}

/// Independent estimates `(value, error)` against `exact`: the unweighted mean
/// within four of its errors and a scatter the errors describe.
#[track_caller]
fn assert_seeds_agree(what: &str, estimates: &[(f64, f64)], exact: f64) {
    let n = estimates.len() as f64;
    let mean = estimates.iter().map(|e| e.0).sum::<f64>() / n;
    let error = estimates.iter().map(|e| e.1 * e.1).sum::<f64>().sqrt() / n;
    let chi2 = estimates
        .iter()
        .map(|(v, e)| ((v - exact) / e).powi(2))
        .sum::<f64>()
        / n;
    assert!(
        (mean - exact).abs() < 4.0 * error,
        "{what}: {mean} ± {error} over {n} seeds against {exact}"
    );
    assert!(
        (0.1..3.0).contains(&chi2),
        "{what}: χ²/dof {chi2} over {n} seeds against {exact}"
    );
}

/// The integration's `σ` of every part, and its `σ_abs`.
///
/// Catches a part's points counted in another's, a sign lost, the pick's draw left
/// out of the point, and a modulus taken of a sum. The modulus has no quoted error of
/// its own; the cross section's bounds it, since the two are means over the same
/// points with the same squares and the modulus's is the larger.
#[test]
fn every_part_integrates_to_its_closed_form() {
    let standin = StandIn::merged();
    assert_closed_form(&standin, |seed| integrated(&standin, seed));
}

/// The same where a part of the integrand is evaluated at some points only, the modulus
/// included, which is that of the whole integrand and not of what the points add up.
#[test]
fn a_part_evaluated_at_some_points_leaves_the_integrals_alone() {
    let standin = StandIn::merged();
    let costly = Costly(standin.clone());
    assert_closed_form(&standin, |seed| integrated_as(&costly, &standin, seed));
}

fn assert_closed_form(standin: &StandIn, run: impl Fn(u64) -> MatchedArtifact) {
    let runs: Vec<MatchedArtifact> = SEEDS.map(run).collect();
    for (k, part) in standin.parts.iter().enumerate() {
        let sigma: Vec<(f64, f64)> = runs
            .iter()
            .map(|a| (a.parts[k].sigma_pb, a.parts[k].sigma_err_pb))
            .collect();
        assert_seeds_agree(&runs[0].parts[k].label(), &sigma, part.sigma());
        let error = sigma.iter().map(|e| e.1 * e.1).sum::<f64>().sqrt() / sigma.len() as f64;
        let modulus = runs.iter().map(|a| a.parts[k].sigma_abs_pb).sum::<f64>() / runs.len() as f64;
        assert!(
            (modulus - part.sigma_abs()).abs() < 4.0 * error,
            "{}: modulus {modulus} against {} with an error below {error}",
            runs[0].parts[k].label(),
            part.sigma_abs()
        );
    }
}

/// The mean of `±w` over a file, by its negative fraction.
fn mean_weight(file: &LheFile) -> f64 {
    file.events.iter().map(|e| e.weight).sum::<f64>() / file.events.len() as f64
}

/// The file's weights average to `σ` with the error `2 σ_abs √(f(1 − f)/N)`, and a
/// share `f = ½(1 − σ/σ_abs)` of them is negative, all of one modulus. Events are
/// drawn in one pass, so that every sign is an independent draw.
///
/// The integration each file starts from has an error of its own, a fortieth of the
/// file's. Blind to everything about an event but its weight.
#[test]
fn a_files_weights_estimate_the_cross_section_with_the_binomial_error() {
    let standin = StandIn::unmerged();
    let artifact = integrated(&standin, 3);
    let n = 4000;
    let mut sigma = Vec::new();
    let mut negative = Vec::new();
    for seed in SEEDS {
        let (summary, _, file) = sample(&artifact, &standin, n, Strategy::Unit, seed);
        let count = file.events.iter().filter(|e| e.weight < 0.0).count();
        assert_eq!(summary.sample.negative, count as u64);
        let written = file.events.len() as f64;
        for e in &file.events {
            assert!((e.weight.abs() / artifact.sigma_abs_pb() - 1.0).abs() < 1e-6);
        }
        let (estimate, error) = file_estimate(artifact.sigma_abs_pb(), &summary.sample);
        assert!((mean_weight(&file) / estimate - 1.0).abs() < 1e-5);
        sigma.push((estimate, error));
        let f = count as f64 / written;
        negative.push((f, (f * (1.0 - f) / written).sqrt()));
    }
    assert_seeds_agree("sigma", &sigma, standin.sigma());
    assert_seeds_agree(
        "negative fraction",
        &negative,
        0.5 * (1.0 - standin.sigma() / standin.sigma_abs()),
    );
}

/// Under the default strategy each part has its share `σ_abs,k/σ_abs` of the events
/// and, by its own signs, its own `σ`.
///
/// The parts are told apart by the number of partons and `npNLO`.
#[test]
fn each_part_has_its_share_of_the_events_and_its_own_sign_balance() {
    let standin = StandIn::merged();
    let artifact = integrated(&standin, 5);
    let n = 6000;
    let mut estimates = vec![Vec::new(); standin.parts.len()];
    for seed in SEEDS {
        let (_, _, file) = sample(&artifact, &standin, n, Strategy::Quota, seed);
        let written = file.events.len() as f64;
        let mut counts = vec![[0.0; 2]; standin.parts.len()];
        for e in &file.events {
            counts[part_of(&standin, e)][usize::from(e.weight < 0.0)] += 1.0;
        }
        for (k, [plus, minus]) in counts.into_iter().enumerate() {
            let share = standin.parts[k].sigma_abs() / standin.sigma_abs();
            let events = plus + minus;
            assert!(
                (events / written - share).abs() < 0.01,
                "part {k}: {events} of {written} events against a share of {share}"
            );
            let f = minus / events;
            let modulus = standin.parts[k].sigma_abs();
            estimates[k].push((
                modulus * (1.0 - 2.0 * f),
                2.0 * modulus * (f * (1.0 - f) / events).sqrt(),
            ));
        }
    }
    for (k, part) in standin.parts.iter().enumerate() {
        assert_seeds_agree(&artifact.parts[k].label(), &estimates[k], part.sigma());
    }
}

fn attribute<'e>(event: &'e LheEvent, name: &str) -> Option<&'e str> {
    let found = event.attributes.iter().find(|(n, _)| n == name)?;
    Some(found.1.trim())
}

fn part_of(standin: &StandIn, event: &LheEvent) -> usize {
    let jets: u32 = attribute(event, "npNLO").unwrap().parse().unwrap();
    let partons = event
        .particles
        .iter()
        .filter(|p| p.status == 1 && (p.pdg == 21 || p.pdg.abs() < 7))
        .count() as u32;
    let kind = if partons > jets {
        EventKind::H
    } else {
        EventKind::S
    };
    standin
        .parts
        .iter()
        .position(|p| p.born_multiplicity == jets && p.kind == kind)
        .unwrap()
}

/// Every flavour combination of the S events has its own signed cross section, in
/// total and over a part of the pair's mass, where the combinations' signs differ
/// at one point.
///
/// This is what picking the combination by modulus requires of the event's sign:
/// an event that took the sign of the *summed* weight would leave the total right
/// and these wrong by up to half their size.
#[test]
fn flavours_whose_signs_differ_at_one_point_come_out_right() {
    let standin = StandIn::unmerged();
    flavours_come_out_right(&standin, &standin, 1.0, Strategy::Quota);
}

/// The same for an integrand whose events are accepted in two steps, with a correction
/// between them that changes the signs, the shape and the total, and that the envelope
/// does not always cover.
///
/// Catches events distributed by the value without the correction, by the envelope, or
/// with the sampled one's fluctuations, a weight above the envelope that is dropped, and a
/// second acceptance that is not independent of the event's labels.
#[test]
fn events_have_the_whole_value_that_the_trials_do_not_see() {
    let standin = StandIn::unmerged();
    let costly = Costly(standin.clone());
    flavours_come_out_right(&costly, &standin, 1.0, Strategy::Quota);
    flavours_come_out_right(&costly, &standin, 1.0, Strategy::Unit);
}

/// The same where the S events' maxima are far too low, so that most of their
/// cross section lies above them: the file still estimates the integral, each
/// point above its maximum by its copies. A file that dropped the excess would
/// hold too few S events.
///
/// Every part is drawn in one pass, and the H events' maxima are left alone: a
/// loss that is the same everywhere, or that a part's fixed number of events
/// makes up for, would not show.
#[test]
fn weight_above_the_maxima_is_kept() {
    let standin = StandIn::unmerged();
    flavours_come_out_right(&standin, &standin, 0.2, Strategy::Unit);
}

/// The events of an integrand that has the cross sections of `standin`, with the maxima of
/// the S events' channels multiplied by `lowered`.
fn flavours_come_out_right(
    integrand: &impl EventIntegrand,
    standin: &StandIn,
    lowered: f64,
    strategy: Strategy,
) {
    let mut artifact = integrated_as(integrand, standin, 9);
    let of_s = artifact.parts[0].channels;
    for c in &mut artifact.maxima.channels[..of_s] {
        c.w_max *= lowered;
    }
    let part = &standin.parts[0];
    let to = 0.35;
    let mut estimates = vec![Vec::new(); 2 * part.contributions.len()];
    for seed in SEEDS {
        let (_, _, file) = sample(&artifact, integrand, 8000, strategy, seed);
        let n = file.events.len() as f64;
        for (i, c) in part.contributions.iter().enumerate() {
            for (slot, below) in [f64::INFINITY, pair_mass(to)].into_iter().enumerate() {
                let (sum, squares) = file
                    .events
                    .iter()
                    .filter(|e| {
                        e.particles.len() == 5
                            && e.particles[0].pdg == c.incoming[0]
                            && e.particles[1].pdg == c.incoming[1]
                            && e.particles[2].mass < below
                    })
                    // The copies of an event follow each other and are one draw.
                    .collect::<Vec<_>>()
                    .chunk_by(|a, b| a.particles == b.particles)
                    .map(|copies| copies.iter().map(|e| e.weight / n).sum::<f64>())
                    .fold((0.0, 0.0), |(s, q), w| (s + w, q + w * w));
                estimates[2 * i + slot].push((sum, (squares - sum * sum / n).sqrt()));
            }
        }
    }
    for (i, c) in part.contributions.iter().enumerate() {
        let name = format!("{:?}", c.incoming);
        assert_seeds_agree(&name, &estimates[2 * i], c.sigma());
        let name = format!("{name} below x = {to}");
        assert_seeds_agree(&name, &estimates[2 * i + 1], c.sigma_below(to));
    }
}

/// The `name="value"` pairs of an event's `<scales>` line.
fn leg_scales(event: &LheEvent) -> Vec<(usize, f64)> {
    let Some(line) = event.trailer.iter().find(|l| l.starts_with("<scales")) else {
        return Vec::new();
    };
    line.split("pt_clust_")
        .skip(1)
        .map(|entry| {
            let (position, rest) = entry.split_once("=\"").unwrap();
            let (value, _) = rest.split_once('"').unwrap();
            assert!(value.split_once('.').unwrap().1.len() >= 5, "{line}");
            (position.parse().unwrap(), value.parse().unwrap())
        })
        .collect()
}

/// The value of `name` in the file's `<MGRunCard>`.
fn card_value(text: &str, name: &str) -> f64 {
    let (_, rest) = text.split_once("<MGRunCard>").unwrap();
    let (card, _) = rest.split_once("</MGRunCard>").unwrap();
    let mut values = card
        .lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(_, n)| n.trim() == name);
    let (value, _) = values.next().unwrap_or_else(|| panic!("no {name}"));
    assert!(values.next().is_none(), "{name} twice");
    value.trim().parse().unwrap()
}

/// What a shower's matching reads from the file, merged and not.
///
/// The reader of the shower comparison takes the same files in
/// `validation/pythia/test_nlo_shower.py`. Blind to whether the numbers the
/// integrand gave are the right ones.
#[test]
fn the_record_is_what_a_shower_reads() {
    for (standin, merged) in [(StandIn::unmerged(), false), (StandIn::merged(), true)] {
        let artifact = integrated(&standin, 7);
        let (_, text, file) = sample(&artifact, &standin, 600, Strategy::Quota, 1);
        assert_eq!(file.init.weight_strategy.as_i32(), -4);
        // A line per Born multiplicity, with its S and H parts' cross section.
        let ids: Vec<i32> = file.init.processes.iter().map(|p| p.id).collect();
        assert_eq!(ids, if merged { vec![0, 1] } else { vec![0] });
        for (process, parts) in file.init.processes.iter().zip(artifact.parts.chunks(2)) {
            let sigma = parts[0].sigma_pb + parts[1].sigma_pb;
            let error = parts[0].sigma_err_pb.hypot(parts[1].sigma_err_pb);
            assert!((process.xsec_pb / sigma - 1.0).abs() < 1e-6);
            assert!((process.xerr_pb / error - 1.0).abs() < 1e-5);
            assert!((process.xmax / artifact.sigma_abs_pb() - 1.0).abs() < 1e-6);
        }
        assert_eq!(file.init.beam_pdg, [2212, 2212]);
        assert_eq!(file.init.beam_energy, [6500.0, 6500.0]);
        assert!(text.contains("<slha>"));
        assert_eq!(card_value(&text, "ickkw"), if merged { 3.0 } else { 0.0 });
        assert_eq!(card_value(&text, "ptj"), 10.0);

        let mut unmatched = 0;
        for e in &file.events {
            let born = attribute(e, "npNLO").map_or(0, |n| n.parse().unwrap());
            assert_eq!(e.process_id, born);
            let outgoing: Vec<usize> = (0..e.particles.len())
                .filter(|&i| e.particles[i].status == 1)
                .collect();
            for p in &e.particles {
                assert!(p.status == 2 || p.mass == 0.0);
                assert_eq!(p.spin, 9.0);
            }
            assert_eq!(e.particles[2].pdg, 23);
            assert!(outgoing[..2]
                .iter()
                .all(|&i| e.particles[i].mothers == [3, 3]));
            assert!(e.scale > 3.0);
            if !merged {
                assert!(e.attributes.is_empty() && leg_scales(e).is_empty());
                continue;
            }
            assert_eq!(attribute(e, "npLO"), Some("-1"));
            assert!(["0", "1"].contains(&attribute(e, "npNLO").unwrap()));
            let scales = leg_scales(e);
            let positions: Vec<usize> = scales.iter().map(|s| s.0).collect();
            assert_eq!(
                positions,
                outgoing.iter().map(|i| i + 1).collect::<Vec<_>>()
            );
            for (position, value) in scales {
                let antiquark = (-6..0).contains(&e.particles[position - 1].pdg);
                let expected = e.scale - if antiquark { 0.001 } else { 0.0 };
                assert!(
                    (value - expected).abs() < 1.1e-5,
                    "{value} against {expected}"
                );
                unmatched += usize::from(antiquark);
            }
        }
        assert_eq!(unmatched > 0, merged);
    }
}

/// Two integrands of one multiplicity each, side by side, are the integrand that has
/// both: the same parts, values and events, and an integration that is the same to the
/// bit, since the channel weights are too.
///
/// Catches a part listed with another member's channels or multiplicity, and an event
/// made by another member than its value.
#[test]
fn multiplicities_side_by_side_make_the_same_events() {
    let whole = StandIn::merged();
    let member = |parts: std::ops::Range<usize>| StandIn {
        parts: whole.parts[parts].to_vec(),
        no_events: false,
    };
    let sum = Multiplicities::new(vec![member(0..2), member(2..4)]).unwrap();
    assert_eq!(sum.parts(), whole.parts());
    let multiplicities: Vec<u32> = sum.parts().iter().map(|p| p.born_multiplicity).collect();
    assert_eq!(multiplicities, [0, 0, 1, 1]);
    for channel in 0..whole.channel_count() {
        let ndim = whole.channel_grid_ndim(channel);
        assert_eq!(sum.channel_grid_ndim(channel), ndim);
        let u = vec![0.3; ndim + whole.scale_draw_ndim()];
        let value = whole.value_in_channel(channel, &u);
        assert_eq!(sum.value_in_channel(channel, &u), value);
        let labels = [0.4; LABEL_DRAWS];
        let event = whole.candidate(channel, &u, &labels).unwrap();
        assert_eq!(sum.candidate(channel, &u, &labels).unwrap(), event);
    }
    let budget = Budget::Fixed {
        neval: 2_000,
        niter: 3,
    };
    let stop = StopSignal::default();
    let of_the_whole = integrate(&whole, setup(&whole), budget, 5, &stop).unwrap();
    let of_the_sum = integrate(&sum, setup(&whole), budget, 5, &stop).unwrap();
    assert_eq!(of_the_sum.parts, of_the_whole.parts);
}

/// The messages stay readable where `σ` is a fiftieth of `σ_abs`: deviations are
/// percentages of the modulus and pulls, not multiples of `σ`.
#[test]
fn a_cancelling_cross_section_is_reported_against_its_modulus() {
    let standin = StandIn::cancelling();
    let artifact = integrated(&standin, 2);
    let said = summary(&artifact).join("\n");
    let (_, signs) = said.split_once("signs:").unwrap();
    let (fraction, _) = signs
        .split_once("% of the events will have negative weight")
        .unwrap();
    let fraction: f64 = fraction.trim().parse().unwrap();
    assert!((fraction - 49.0).abs() < 2.0, "{said}");
    let (drawn, _, _) = sample(&artifact, &standin, 2000, Strategy::Quota, 4);
    let lines = outcome(&artifact, &drawn.sample).join("\n");
    let (_, rest) = lines.split_once("(difference ").unwrap();
    let percent: f64 = rest
        .split_once("% of the modulus")
        .unwrap()
        .0
        .parse()
        .unwrap();
    // Four binomial errors of 2000 events, whose relative size to σ itself is 110%.
    assert!(percent.abs() < 9.0, "{lines}");
    let pull: f64 = rest
        .split_once("pull ")
        .unwrap()
        .1
        .split_once(')')
        .unwrap()
        .0
        .parse()
        .unwrap();
    assert!(pull.abs() < 4.0, "{lines}");
}

fn written(artifact: &MatchedArtifact) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("matched.bin.zst");
    artifact.write_to_path(&path, false).unwrap();
    (dir, path)
}

/// Generation from a file is generation from the integration, and one seed is one
/// file on any number of threads.
#[test]
fn a_saved_artifact_gives_the_same_events() {
    let standin = StandIn::merged();
    let artifact = integrated(&standin, 1);
    let (_dir, path) = written(&artifact);
    assert!(MatchedArtifact::is_at(&path));
    let (read, sha256) = MatchedArtifact::read_hashed(&path).unwrap();
    assert_eq!(sha256.len(), 64);
    read.check_integrand(&standin).unwrap();
    let (summary, direct, _) = sample(&artifact, &standin, 500, Strategy::Quota, 8);
    assert_eq!(summary.maxima, MaximaSource::Stored);
    let one = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap()
        .install(|| sample(&read, &standin, 500, Strategy::Quota, 8).1);
    assert_eq!(direct, one);
    let other = sample(&read, &standin, 500, Strategy::Quota, 9).1;
    assert_ne!(direct, other);
    assert!(
        artifact.write_to_path(&path, false).is_err(),
        "an artifact is not overwritten unasked"
    );
}

fn patched(path: &Path, change: impl FnOnce(&mut Vec<u8>)) {
    let mut raw = zstd::decode_all(std::fs::read(path).unwrap().as_slice()).unwrap();
    change(&mut raw);
    std::fs::write(path, zstd::encode_all(raw.as_slice(), 3).unwrap()).unwrap();
}

#[test]
fn a_file_this_build_cannot_use_is_refused_by_name() {
    let artifact = integrated(&StandIn::unmerged(), 1);
    let (_dir, path) = written(&artifact);
    let other = MATCHED_FORMAT_VERSION + 1;
    patched(&path, |raw| {
        raw[8..12].copy_from_slice(&other.to_le_bytes())
    });
    assert!(MatchedArtifact::is_at(&path));
    assert!(matches!(
        MatchedArtifact::read_hashed(&path),
        Err(MatchedArtifactError::Version {
            found,
            expected: MATCHED_FORMAT_VERSION
        }) if found == other
    ));
    patched(&path, |raw| raw[0] = 0);
    assert!(!MatchedArtifact::is_at(&path));
    assert!(matches!(
        MatchedArtifact::read_hashed(&path),
        Err(MatchedArtifactError::NotMatched)
    ));

    let mut cut = artifact.clone();
    cut.channels.pop();
    let (_dir, path) = written(&cut);
    let e = MatchedArtifact::read_hashed(&path).unwrap_err().to_string();
    assert!(e.contains("3 channels, with 2 grids and 3 maxima"), "{e}");
}

/// An integrand that is not the artifact's gives no events: other parts, or one
/// amplitude in five moved by a thousandth.
#[test]
fn another_integrand_is_refused() {
    let standin = StandIn::unmerged();
    let artifact = integrated(&standin, 1);
    artifact.check_integrand(&standin).unwrap();
    let e = artifact.check_integrand(&StandIn::merged()).unwrap_err();
    assert!(e.to_string().contains("the artifact's parts are"), "{e}");
    let mut moved = standin.clone();
    moved.parts[1].contributions[2].amplitude *= 1.001;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("events.lhe");
    let e = draw(
        &artifact,
        &moved,
        10,
        &options(out.clone(), Strategy::Quota, 1),
    )
    .unwrap_err();
    assert!(e.to_string().contains("this build's integrand is"), "{e}");
    assert!(!out.exists());
}

/// A point with a weight and no event stops the run with the integrand's reason and
/// leaves no file.
#[test]
fn a_point_without_an_event_is_an_error_and_not_a_short_file() {
    let mut standin = StandIn::unmerged();
    let artifact = integrated(&standin, 1);
    standin.no_events = true;
    for strategy in [Strategy::Quota, Strategy::Unit, Strategy::Buffer] {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("events.lhe");
        let e = draw(&artifact, &standin, 10, &options(out, strategy, 1)).unwrap_err();
        assert!(e.to_string().ends_with("no event was made"), "{e}");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn an_integrand_whose_parts_do_not_cover_its_channels_is_refused() {
    let mut standin = StandIn::unmerged();
    standin.parts[1].channels.clear();
    let run = integrate(
        &standin,
        setup(&standin),
        Budget::Fixed {
            neval: 1000,
            niter: 2,
        },
        1,
        &StopSignal::default(),
    );
    assert!(matches!(run, Err(MatchedIntegrationError::Layout(_))));
    assert_eq!(standin.parts().len(), 2);
}

/// The committed files the shower comparison's reader is tested on.
const FIXTURES: [&str; 2] = ["matched", "fxfx"];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/pythia/data")
        .join(format!("standin-{name}.lhe"))
}

fn fixture_text(name: &str) -> String {
    let standin = match name {
        "matched" => StandIn::unmerged(),
        _ => StandIn::merged(),
    };
    let artifact = integrated(&standin, 1);
    sample(&artifact, &standin, 60, Strategy::Quota, 1).1
}

/// The committed files are what the writer writes now, up to rounding in the last
/// digits of their numbers.
#[test]
fn the_files_the_shower_reader_is_tested_on_are_current() {
    for name in FIXTURES {
        let path = fixture(name);
        let committed = std::fs::read_to_string(&path).expect("a committed file");
        let now = fixture_text(name);
        assert_eq!(committed.lines().count(), now.lines().count(), "{name}");
        for (line, (a, b)) in committed.lines().zip(now.lines()).enumerate() {
            let split = |s: &str| -> Vec<String> {
                s.split(|c: char| c.is_whitespace() || c == '"')
                    .map(str::to_string)
                    .collect()
            };
            let (a, b) = (split(a), split(b));
            let same = a.len() == b.len()
                && a.iter().zip(&b).all(|(a, b)| {
                    a == b
                        || match (a.parse::<f64>(), b.parse::<f64>()) {
                            (Ok(a), Ok(b)) => (a - b).abs() <= 1e-6 * a.abs().max(1.0),
                            _ => false,
                        }
                });
            assert!(
                same,
                "{}:{}: rewrite the files with `cargo test -p vibegraph-lib --test matched_events \
                 -- --ignored`\n{a:?}\n{b:?}",
                path.display(),
                line + 1
            );
        }
    }
}

#[test]
#[ignore = "rewrites the committed files"]
fn rewrite_the_files_the_shower_reader_is_tested_on() {
    for name in FIXTURES {
        let path = fixture(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, fixture_text(name)).unwrap();
    }
}

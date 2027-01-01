//! Oracles for the merging on matched S and H events, with toy densities.
//!
//! * **S + H at a point** against the merged fixed-order integrand and the counterterm,
//!   which the merging keeps from cancelling.
//! * **The events**: their starting scale, their coupling and what they say of each leg,
//!   against the clustering of the drawn point.
//! * **A run card's run** of two multiplicities, from the process card to its events.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::integrand_tests::{fks, merging, unmerged, unmerged_with, BEAMS, GROWTH, WINDOW};
use super::sample::Multiplicities;
use super::scales::Matching;
use super::weights::{Clustered, MergedStart};
use crate::artifact::{EmbeddedModel, PdfInput, RunInputs};
use crate::budget::{Budget, StopSignal};
use crate::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
use crate::helas::LorentzVector;
use crate::nlo::born_draw::BornDraw;
use crate::nlo::events::artifact::{MatchedSetup, Virtuals};
use crate::nlo::events::integrate::integrate;
use crate::nlo::events::{EventCandidate, EventIntegrand};
use crate::nlo::fks::integrand::{SectorChoice, Settings};
use crate::nlo::fks::limits::Subtraction;
use crate::nlo::fks::point::{BornDrawn, SectorDrawn, Term};
use crate::nlo::fks::point_tests::{two_parton_borns, Left};
use crate::nlo::insertion::LaurentCoefficients;
use crate::nlo::integrand::proton::tests::{toy, toy_pdf};
use crate::nlo::mcatnlo::integrand::{BornSpread, MatchedIntegrand, MatchedSettings};
use crate::nlo::mcatnlo::point::{
    Counterterm, MatchedPoint, MatchedScratch, Modulations, Part, Wanted,
};
use crate::nlo::mcatnlo::run_card::{
    matched_processes, merged_sample, virtual_share, MatchedRunError,
};
use crate::nlo::mcatnlo::scale::EventKind;
use crate::nlo::mcatnlo::start::{
    BornLevel, FromKinematics, ShowerStart, StartPoint, StartingScales,
};
use crate::nlo::subtraction::Legs;
use crate::nlo::virtuals::{VirtualAmplitude, VirtualProvider, VirtualRefusal};
use crate::phasespace::GEV2_TO_PB;
use crate::runcard::RunCard;
use crate::ufo::loaded::LoadedModel;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;

const PTJ: f64 = 10.0;
const ALPHA_S: f64 = 0.118;

/// Borns with no parton, with one and with two.
fn borns() -> Vec<Legs> {
    let mut borns = vec![
        Legs::new(&[2, -2], &[11, -11]),
        Legs::new(&[2, -2], &[11, -11, 21]),
        Legs::new(&[21, 2], &[2, 11, -11]),
    ];
    borns.extend(two_parton_borns());
    borns
}

/// At each point of the hypercube, S and H averaged over the groups of sectors against
/// the merged fixed-order weight and the counterterm: with `α_s`, densities, factor and
/// scales of the event's clustering in H, the opposite with the Born's factor in S, both
/// where the Born passes the cut.
///
/// Catches a role that the integrand gives the wrong scales, factor or cut, the
/// first-order term missing in S, a counterterm lost where the event fails the cut and
/// the Born does not, and H dropped with the Born. Blind to an error the fixed-order
/// integrand shares, and to the size of the counterterm, which is taken from the same
/// point.
#[test]
fn s_and_h_are_the_merged_fixed_order_point_and_the_counterterm() {
    let pdf = toy_pdf(GROWTH);
    let coupling = RunningAlphaS::new(ALPHA_S, NLoop::Two).unwrap();
    for legs in borns() {
        let process = fks(&legs);
        let rules = Arc::new(merging(&process, PTJ, true));
        let make = || unmerged(&process, &pdf, PTJ, ALPHA_S, SectorChoice::Sum);
        let start = Arc::new(FromKinematics::new(BEAMS.sqrt_s()));
        let settings = MatchedSettings {
            born_spread: BornSpread::Flat,
            ..MatchedSettings::new(start.clone())
        };
        let matched = MatchedIntegrand::new(make().merged(rules.clone()), settings).unwrap();
        let fixed = make().merged(rules.clone());
        let bound = process.bind();
        let born = &process.borns()[0];
        let own_start = MergedStart {
            merging: rules.clone(),
            unmerged: start,
        };
        let point = MatchedPoint::new(&bound, Modulations::default(), Arc::new(own_start));
        let set = born.correlated().diagrams();
        let sqrt_s = BEAMS.sqrt_s();
        let draw = BornDraw::new(set, &legs, process.evaluated(), sqrt_s, WINDOW, PTJ).unwrap();
        let least = WINDOW[0] + PTJ * born.outgoing_partons() as f64;
        let groups = {
            let mut mothers: Vec<_> = born.sectors().iter().map(|s| s.sector().j).collect();
            mothers.sort_unstable();
            mothers.dedup();
            mothers.len()
        };
        let mut scratch = MatchedScratch::default();
        let mut rng = ChaCha8Rng::seed_from_u64(31);
        let n = fixed.channel_count();
        let ndim = fixed.channel_grid_ndim(0);
        let (mut kept, mut event_fails, mut worst) = (0, 0, 0.0_f64);
        let points = if born.outgoing_partons() < 2 {
            2500
        } else {
            1000
        };
        for k in 0..points {
            let channel = k % n;
            let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            let weights = fixed.weighted(channel, &u[..ndim]);
            let mut size: f64 = weights.iter().map(|w| w.weight.abs()).sum();
            let mut want: f64 = weights.iter().map(|w| w.weight).sum();
            let mut got = 0.0;
            for group in 0..groups {
                u[ndim - 1] = (group as f64 + 0.5) / groups as f64;
                for kind in [0, n] {
                    let weights = matched.weights(channel + kind, &u);
                    got += weights.sum() / groups as f64;
                    let of_sectors = weights.sectors.iter().flat_map(|s| &s.weights);
                    size += (weights.born.iter().chain(of_sectors))
                        .map(|w| w.abs())
                        .sum::<f64>();
                }
            }
            let drawn = draw.draw(channel, &u);
            if drawn.weight == 0.0 {
                assert_eq!([got, want], [0.0; 2]);
                continue;
            }
            let at = &drawn.configuration;
            let s = rules.born(0, &at.momenta).unwrap();
            if s.cut.passes {
                let drawn_born = BornDrawn {
                    born: 0,
                    momenta: &at.momenta,
                    fractions: at.x,
                    measure: drawn.weight,
                };
                let value = point.born(&bound, &drawn_born, &mut scratch);
                let reweighted = |at: &Clustered| {
                    let found = rules.reweighting(at, &move |q| coupling.eval(q)).unwrap();
                    (found.scales, found.sudakov.exponent.exp().min(1.0))
                };
                for sector in 0..born.sectors().len() {
                    let drawn = SectorDrawn {
                        sector,
                        probability: 1.0,
                        radiation: [u[ndim - 4], u[ndim - 3], u[ndim - 2]],
                        tau_min: (least / sqrt_s).powi(2),
                    };
                    let kinematics = bound.kinematics(&drawn_born, &drawn);
                    let Some(event) = &kinematics.event else {
                        continue;
                    };
                    let h = rules.event(0, sector, &event.real.momenta).unwrap();
                    let q = 100.0;
                    let mut terms = Vec::new();
                    point.sector_terms(
                        &bound,
                        &drawn_born,
                        Some(&value),
                        &drawn,
                        &kinematics,
                        h.cut.passes,
                        Wanted::Only(EventKind::H),
                        &Subtraction::default(),
                        q * q,
                        &mut scratch,
                        &mut terms,
                    );
                    let (scales, delta_h) = reweighted(&h);
                    let (_, delta_s) = reweighted(&s);
                    for m in &terms {
                        if !matches!(m.part, Part::MonteCarlo { .. }) {
                            continue;
                        }
                        let c = &m.contribution;
                        let f = |n: usize| {
                            toy(GROWTH, c.incoming[n], c.fractions[n], scales.mu_f) / c.fractions[n]
                        };
                        let g = (4.0 * PI * coupling.eval(scales.mu_r)).sqrt();
                        let value =
                            c.coefficients.constant * f(0) * f(1) * g.powi(c.coupling_power as i32);
                        want += value * (delta_h - delta_s);
                        kept += usize::from(delta_h != delta_s);
                        event_fails += usize::from(!h.cut.passes);
                    }
                }
            }
            assert!(
                (got - want).abs() <= 1e-10 * size,
                "{legs}, point {k}: {got:e} against {want:e}"
            );
            if size > 0.0 {
                worst = worst.max((got - want).abs() / size);
            }
        }
        println!(
            "{legs}: off by {worst:.1e}; {kept} counterterms that do not cancel, {event_fails} \
             of an event that fails the cut"
        );
        if born.outgoing_partons() > 0 {
            assert!(kept > 200 && event_fails > 10, "{kept}, {event_fails}");
        } else {
            assert_eq!(kept, 0);
        }
    }
}

/// What a [Born-level](BornLevel) start changes in the cross section of S and H events
/// together, relative to the leading order, from the same points at couplings that shrink
/// by four: sixteen times less at each step, so nothing of the next-to-leading order.
///
/// The counterterm that is no longer vetoed is in both with the opposite sign, and only the
/// Sudakov factors, of the Born in S and of the event in H, keep it from cancelling.
/// Catches a counterterm that only one of the two has, which leaves a change of first
/// order, and a veto that stays, with which there are no such points. Blind to how the
/// cross section divides between S and H, and to the scales that are written.
#[test]
fn a_born_level_start_changes_the_merged_cross_section_beyond_next_to_leading_order_only() {
    const COUPLINGS: [f64; 3] = [ALPHA_S, ALPHA_S / 4.0, ALPHA_S / 16.0];
    let pdf = toy_pdf(GROWTH);
    let legs = Legs::new(&[2, -2], &[11, -11, 21]);
    let process = fks(&legs);
    let rules = Arc::new(merging(&process, PTJ, true));
    let integrands = COUPLINGS.map(|alpha_s| {
        let from_kinematics = FromKinematics::new(BEAMS.sqrt_s());
        let starts: [Arc<dyn StartingScales>; 2] = [
            Arc::new(from_kinematics),
            Arc::new(BornLevel(from_kinematics)),
        ];
        starts.map(|start| {
            let fks = unmerged(&process, &pdf, PTJ, alpha_s, SectorChoice::Draw);
            MatchedIntegrand::new(fks.merged(rules.clone()), MatchedSettings::new(start)).unwrap()
        })
    });
    let n = integrands[0][0].channel_count() / 2;
    let mut rng = ChaCha8Rng::seed_from_u64(19);
    // The two starts differ where the radiation is harder than the jet and the shower
    // could have emitted it: few points, and none of them soft.
    let (mut tried, mut points) = (0, Vec::new());
    while points.len() < 12 {
        tried += 1;
        assert!(tried < 400_000, "{legs}: {} points", points.len());
        let channel = tried % n;
        let ndim = integrands[0][0].channel_grid_ndim(channel);
        let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
        u[ndim - 4] = u[ndim - 4].powf(0.5);
        let of = integrands[0][1].weights(channel, &u);
        if (of.sectors.iter()).any(|s| {
            s.shower.start.scales.radiation_is_hardest()
                && s.shower.counterterm == Counterterm::Present
        }) {
            points.push((channel, u));
        }
    }
    for (channel, u) in &points {
        let of = integrands[0].each_ref().map(|i| i.weights(n + channel, u));
        for (default, level) in of[0].sectors.iter().zip(&of[1].sectors) {
            for draw in [0.0, 0.3, 0.8, 1.0] {
                let [a, b] = [default, level].map(|s| s.shower.written(EventKind::H, draw));
                assert_eq!(a, b, "the scale of an H event");
            }
        }
    }
    let changes = integrands.map(|[default, level]| {
        let (mut of_s, mut change, mut moduli, mut lo) = (0.0, 0.0, 0.0, 0.0);
        for (channel, u) in &points {
            let [s, h] = [*channel, channel + n]
                .map(|channel| level.weights(channel, u).sum() - default.weights(channel, u).sum());
            of_s += s;
            change += s + h;
            moduli += (s + h).abs();
            lo += default.weights(*channel, u).leading_order.all;
        }
        [of_s / lo, change / lo, moduli / lo]
    });
    let ratios = [0, 1].map(|n| [0, 1, 2].map(|k| changes[n][k] / changes[n + 1][k]));
    println!(
        "{legs}: {} points of {tried}; of S, of the sum and its modulus {changes:?}, \
         ratios {ratios:.2?}",
        points.len()
    );
    assert!((ratios[1][0] / 4.0 - 1.0).abs() < 0.25, "{legs}");
    assert!((ratios[1][1] / 16.0 - 1.0).abs() < 0.25, "{legs}");
    assert!((ratios[1][2] / 16.0 - 1.0).abs() < 0.25, "{legs}");
}

/// The events of merged points: a record can be made of each; it says of every outgoing
/// leg what the clustering of its own configuration does; its coupling is at that
/// configuration's renormalisation scale; an S event starts no harder than its smallest
/// clustering scale, and an H event no softer than `shower_H` within the range.
///
/// Catches the matching of the Born written into an H event or in another order of the
/// legs, a coupling at the unmerged scale, and starting scales that never reach the
/// events; only Borns with two partons have a renormalisation scale that is not the
/// factorisation scale too. Blind to an error in the clustering, whose scales the reference's calls check.
#[test]
fn merged_events_carry_their_own_clustering() {
    let pdf = toy_pdf(GROWTH);
    let coupling = RunningAlphaS::new(ALPHA_S, NLoop::Two).unwrap();
    for legs in borns() {
        let process = fks(&legs);
        let rules = Arc::new(merging(&process, PTJ, true));
        let start = Arc::new(FromKinematics::new(BEAMS.sqrt_s()));
        let own_start = MergedStart {
            merging: rules.clone(),
            unmerged: start.clone(),
        };
        let matched = MatchedIntegrand::new(
            unmerged(&process, &pdf, PTJ, ALPHA_S, SectorChoice::Sum).merged(rules.clone()),
            MatchedSettings::new(start),
        )
        .unwrap();
        let born = &process.borns()[0];
        let set = born.correlated().diagrams();
        let sqrt_s = BEAMS.sqrt_s();
        let draw = BornDraw::new(set, &legs, process.evaluated(), sqrt_s, WINDOW, PTJ).unwrap();
        let bound = process.bind();
        let partons = born.outgoing_partons();
        let least = WINDOW[0] + PTJ * partons as f64;
        let mut rng = ChaCha8Rng::seed_from_u64(17);
        let mut seen: BTreeMap<(bool, usize), usize> = BTreeMap::new();
        let mut limited = 0;
        let parts = matched.parts();
        let points = if partons < 2 { 6000 } else { 2500 };
        for k in 0..points {
            let channel = k % matched.channel_count();
            let ndim = matched.channel_grid_ndim(channel);
            let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            if matched.value_in_channel(channel, &u) == 0.0 {
                continue;
            }
            let labels = std::array::from_fn(|_| rng.random());
            let event: EventCandidate = matched.candidate(channel, &u, &labels).unwrap();
            let part = &parts[channel / parts[0].channels];
            let record = event.record(part, true).unwrap();
            assert_eq!(record.scale, event.scale);
            let drawn = draw.draw(channel % parts[0].channels, &u);
            let at = &drawn.configuration;
            let s = rules.born(0, &at.momenta).unwrap();
            let is_h = part.kind == EventKind::H;
            let agrees = |clustered: &Clustered, bound: f64| {
                let mu_r = clustered.scales.mu_r;
                clustered.fxfx.matching == event.matching
                    && event.alpha_qcd == coupling.eval(mu_r)
                    && if is_h {
                        event.scale >= bound.max(3.0) * (1.0 - 1e-12)
                    } else {
                        event.scale <= bound.max(3.0) * (1.0 + 1e-12)
                    }
            };
            if is_h {
                let drawn_born = BornDrawn {
                    born: 0,
                    momenta: &at.momenta,
                    fractions: at.x,
                    measure: drawn.weight,
                };
                let found = (0..born.sectors().len()).any(|sector| {
                    let drawn = SectorDrawn {
                        sector,
                        probability: 1.0,
                        radiation: [u[ndim - 4], u[ndim - 3], u[ndim - 2]],
                        tau_min: (least / sqrt_s).powi(2),
                    };
                    let pdg = born.sectors()[sector].sector().real.pdg();
                    let own: Vec<i64> = event.outgoing.iter().map(|l| l.pdg as i64).collect();
                    let kinematics = bound.kinematics(&drawn_born, &drawn);
                    pdg[2..] == own[..]
                        && kinematics.event.is_some_and(|e| {
                            let h = rules.event(0, sector, &e.real.momenta).unwrap();
                            let ShowerStart { range, scales, .. } = own_start.start(&StartPoint {
                                born,
                                momenta: &at.momenta,
                                sector: born.sectors()[sector].sector(),
                                event: Some(&e.real),
                            });
                            assert_eq!(scales.s_event, s.fxfx.lowest());
                            agrees(&h, scales.h_event.min(range.max))
                        })
                });
                assert!(found, "{legs}: {event:?}");
            } else {
                let bound = s.fxfx.lowest();
                assert!(agrees(&s, bound), "{legs}: {event:?} against {s:?}");
                limited += usize::from(event.scale == bound);
            }
            assert_eq!(event.matching.len(), event.outgoing.len());
            let matched = event.matching.iter().filter(|m| **m == Matching::Matched);
            let partons_matched = matched.count();
            *seen.entry((is_h, partons_matched)).or_default() += 1;
        }
        println!("{legs}: (H, matched legs) {seen:?}; {limited} S events start at the bound");
        let count = |h: bool| -> usize {
            seen.iter()
                .filter(|((is_h, _), _)| *is_h == h)
                .map(|(_, n)| n)
                .sum()
        };
        assert!(count(false) > 200 && count(true) > 300, "{seen:?}");
        assert!(partons == 0 || limited > 20, "{limited}");
    }
}

/// No virtual, and no value for one below a pair mass.
struct LostBelow(f64);

#[derive(Debug)]
struct NoValueBelow(f64);

impl VirtualProvider for LostBelow {
    fn amplitude(
        &self,
        _: &DiagramSet,
        _: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        Ok(Box::new(NoValueBelow(self.0)))
    }
}

impl NoValueBelow {
    fn is_lost(&self, momenta: &[LorentzVector<f64>]) -> bool {
        momenta[0].e() + momenta[1].e() < self.0
    }
}

impl VirtualAmplitude for NoValueBelow {
    fn interference(&self, momenta: &[LorentzVector<f64>], _: f64, _: f64) -> LaurentCoefficients {
        LaurentCoefficients {
            finite: if self.is_lost(momenta) { f64::NAN } else { 0.0 },
            ..Default::default()
        }
    }

    fn rounding_bound(&self, momenta: &[LorentzVector<f64>], _: f64, _: f64) -> f64 {
        if self.is_lost(momenta) {
            f64::INFINITY
        } else {
            0.0
        }
    }
}

/// The share of the leading order at points without a one-loop amplitude that an
/// integration states, with amplitudes missing below 80 GeV, against the leading-order
/// term of the fixed-order integrand on both sides of 80 GeV at uniform points.
///
/// Catches another term taken for the leading order, a share counted in points, which is another number here, one that lacks the
/// Jacobian of the adapted grids, and the weight of H counted along. It cannot see how
/// large the missing amplitudes are.
#[test]
fn the_leading_order_without_a_virtual_is_measured_by_its_weight() {
    const EDGE: f64 = 80.0;
    let card = format!(
        "1 = lpp1\n1 = lpp2\n700 = ebeam1\n400 = ebeam2\n{PTJ} = ptj\n-1 = etaj\n0 = drjj\n\
         0 = draj\n0 = drjl\n60 = mmll\n120 = mmllmax\n0 = ptl\n-1 = etal\n0 = drll\n\
         3 = ickkw\n1 = jetradius\n"
    );
    let proc_card = "import model sm\ngenerate u u~ > e+ e- [QCD] @0\n";
    let (run_card, generate) = RunCard::parse(&card).unwrap().split().unwrap();
    let loaded = LoadedModel::interned_sm(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(loaded.model.clone());
    let parsed = parse_proc_card(proc_card, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&parsed, &loaded.model).unwrap();
    let processes = matched_processes(&sets, &evaluated, &LostBelow(EDGE), &run_card).unwrap();
    let pdf = toy_pdf(GROWTH);
    let coupling = AlphaSSource::Running(RunningAlphaS::new(ALPHA_S, NLoop::Two).unwrap());
    let run = Multiplicities::from_run_card(&processes, &pdf, coupling, &run_card).unwrap();

    let fixed_order = run.members()[0].fixed_order();
    let mut rng = ChaCha8Rng::seed_from_u64(29);
    let (mut all, mut below) = (0.0, 0.0);
    const POINTS: usize = 60_000;
    for k in 0..POINTS {
        let channel = k % fixed_order.channel_count();
        let ndim = fixed_order.channel_grid_ndim(channel) + fixed_order.scale_draw_ndim();
        let mut u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
        // Every point has to evaluate its amplitude, which the digits of the azimuth's
        // uniform decide.
        u[ndim - 2] = (u[ndim - 2] * 1024.0).floor() / 1024.0;
        let before = fixed_order.process().virtual_points();
        let terms = fixed_order.weighted(channel, &u);
        let born = terms.iter().find(|w| w.contribution.term == Term::Born);
        let weight = born.map_or(0.0, |w| w.weight.abs());
        all += weight;
        if fixed_order.process().virtual_points().without_value > before.without_value {
            below += weight;
        }
    }

    let setup = MatchedSetup {
        trained: Vec::new(),
        process: "u u~ > e+ e- [QCD]".to_string(),
        proc_card: proc_card.to_string(),
        beam_pdg: [2212, 2212],
        model: loaded.identity.clone(),
        embedded: EmbeddedModel::of(&loaded),
        virtuals: Virtuals::Analytic,
        param_card: None,
        inputs: RunInputs::with_pdf(PdfInput::None),
        merging: merged_sample(&processes, &run_card),
        run_card,
        generate,
    };
    let budget = Budget::Fixed {
        neval: 200_000,
        niter: 4,
    };
    let counted = || run.members()[0].virtual_points();
    let before = counted();
    let artifact = integrate(&run, setup, budget, 5, &StopSignal::default()).unwrap();
    let points = counted();
    let of_points = (points.without_value - before.without_value) as f64
        / (points.evaluated - before.evaluated) as f64;
    let (share, want) = (artifact.without_virtual(), below / all);
    println!("{share:.4} of the leading order, {want:.4} at uniform points; {of_points:.4} of the points");
    // One S point in fifty evaluates the amplitude: 5% from seed to seed.
    assert!((share / want - 1.0).abs() < 0.2);
    assert!((of_points / want - 1.0).abs() > 0.3);
    let [s, h] = &artifact.parts[..] else {
        panic!("two parts");
    };
    let of_channels = fixed_order.channel_count() as f64 / POINTS as f64;
    let born = all * of_channels * GEV2_TO_PB;
    println!("{} pb of leading order against {born}", s.leading_order_pb);
    assert!((s.leading_order_pb / born - 1.0).abs() < 0.03);
    assert_eq!((h.leading_order_pb, h.without_virtual_pb), (0.0, 0.0));
}

/// The run of a card with `ickkw = 3` and process lines with no and with one parton: its
/// parts, its values against the integrand of each multiplicity alone, and events of
/// every part with a record in the process of its multiplicity. Without `ickkw = 3` the
/// two lines are refused, and so is a gap between them.
///
/// Catches multiplicities put into one process or summed without merging, a merged card
/// whose integrand has no merging, and a wrong maximum told to the shower. Blind to the
/// cross section: the densities and the missing virtual are made up.
#[test]
fn a_card_with_two_multiplicities_is_one_merged_run() {
    let card = |more: &str| {
        RunCard::parse(&format!(
            "1 = lpp1\n1 = lpp2\n700 = ebeam1\n400 = ebeam2\n{PTJ} = ptj\n-1 = etaj\n0 = drjj\n\
             0 = draj\n0 = drjl\n60 = mmll\n120 = mmllmax\n0 = ptl\n-1 = etal\n0 = drll\n{more}"
        ))
        .unwrap()
    };
    let merged = card("3 = ickkw\n1 = jetradius\n");
    let model = sm_model(SMRestrict::Default);
    let evaluated = EvaluatedModel::from_model(model.clone());
    let read = |lines: &str, card: &RunCard| {
        let parsed = parse_proc_card(lines, &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&parsed, &model).unwrap();
        matched_processes(&sets, &evaluated, &Left, card)
    };
    let lines = "import model sm\ngenerate u u~ > e+ e- [QCD] @0\n\
                 add process u u~ > e+ e- g [QCD] @1\n";
    let fixed = card("True = fixed_ren_scale\nTrue = fixed_fac_scale\n");
    assert!(matches!(
        read(lines, &fixed),
        Err(MatchedRunError::Unmerged(partons)) if partons == [0, 1]
    ));
    let gap = lines.replace("e- g [", "e- g g [");
    assert!(matches!(
        read(&gap, &merged),
        Err(MatchedRunError::NotConsecutive(partons)) if partons == [0, 2]
    ));

    let processes = read(lines, &merged).unwrap();
    let sample = merged_sample(&processes, &merged).unwrap();
    assert_eq!((sample.ptj, sample.max_multiplicity), (PTJ, 1));
    assert!(merged_sample(&processes[..1], &fixed).is_none());
    let pdf = toy_pdf(GROWTH);
    let coupling = AlphaSSource::Running(RunningAlphaS::new(ALPHA_S, NLoop::Two).unwrap());
    let run = Multiplicities::from_run_card(&processes, &pdf, coupling, &merged).unwrap();
    let parts = run.parts();
    let layout: Vec<_> = parts
        .iter()
        .map(|p| (p.kind, p.born_multiplicity))
        .collect();
    assert_eq!(
        layout,
        [
            (EventKind::S, 0),
            (EventKind::H, 0),
            (EventKind::S, 1),
            (EventKind::H, 1)
        ]
    );

    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let mut first = 0;
    for (part, (kind, multiplicity)) in parts.iter().zip(layout) {
        let process = &processes[multiplicity as usize];
        let alone = MatchedIntegrand::new(
            unmerged_with(
                process,
                &pdf,
                ALPHA_S,
                Settings {
                    jet_pt: PTJ,
                    virtual_share: virtual_share(multiplicity as usize),
                    ..Settings::default()
                },
            )
            .merged(Arc::new(merging(process, PTJ, true))),
            MatchedSettings::new(Arc::new(FromKinematics::new(BEAMS.sqrt_s()))),
        )
        .unwrap();
        let own = if kind == EventKind::S {
            0
        } else {
            part.channels
        };
        let mut events = 0;
        for k in 0..part.channels * 400 {
            let of_part = k % part.channels;
            let channel = first + of_part;
            let u: Vec<f64> = (0..=run.channel_grid_ndim(channel))
                .map(|_| rng.random())
                .collect();
            let value = run.value_in_channel(channel, &u);
            assert_eq!(value, alone.value_in_channel(own + of_part, &u));
            if value != 0.0 {
                let labels = std::array::from_fn(|_| rng.random());
                let event = run.candidate(channel, &u, &labels).unwrap();
                event.record(part, true).unwrap();
                let radiated = usize::from(kind == EventKind::H);
                assert_eq!(event.outgoing.len(), 2 + multiplicity as usize + radiated);
                events += 1;
            }
        }
        println!("{kind:?} {multiplicity}: {events} events");
        assert!(events > 50);
        first += part.channels;
    }
    assert_eq!(first, run.channel_count());
}

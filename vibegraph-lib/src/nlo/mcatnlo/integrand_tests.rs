//! Oracles for the matched integrand.
//!
//! * **S + H at a point of the hypercube** against the fixed-order integrand there, with
//!   cuts and scales that differ from term to term.
//! * **`σ_S + σ_H`** against `σ_NLO`, integrated with toy densities.
//! * **The events**: that a record can be made of them, and their labels against the
//!   colour flows of the compiled real process.
//! * **An artifact with the loop engine's virtual** against the integrand it is of.
//! * **aMC@NLO's dump** for the sector whose starting scale an S event takes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::colour::emission_flow;
use super::integrand::{
    BornSpread, MatchedIntegrand, MatchedSettings, MatchedWeights, SectorWeight, TrainedEvents,
};
use super::modulation::CornerParameters;
use super::run_card::matched_processes;
use super::scale::EventKind;
use super::start::FromKinematics;
use crate::artifact::{EmbeddedModel, PdfInput, RunInputs};
use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
use crate::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::events::artifact::{MatchedArtifact, MatchedSetup, Virtuals};
use crate::nlo::events::integrate::integrate as artifact_of;
use crate::nlo::events::{EventCandidate, EventIntegrand, LABEL_DRAWS};
use crate::nlo::fks::integrand::{
    drawn_share, equal_shares, from_a_beam, Aim, Beams, FksIntegrand, OtherBorns, ScaleChoice,
    Scales, SectorChoice, Settings, Survey,
};
use crate::nlo::fks::jet_tests::{densities, process as loop_process};
use crate::nlo::fks::point::{FksProcess, Term};
use crate::nlo::fks::point_tests::{borns, two_parton_borns, Left};
use crate::nlo::fxfx::sample::Multiplicities;
use crate::nlo::integrand::observable::FinalState;
use crate::nlo::integrand::proton::tests::toy_pdf;
use crate::nlo::integrand::tests::Sweep;
use crate::nlo::integrand::Estimate;
use crate::nlo::subtraction::{Legs, Subprocesses};
use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use crate::pdf::PdfMember;
use crate::phasespace::GEV2_TO_PB;
use crate::proton::ProtonBeams;
use crate::runcard::RunCard;
use crate::ufo::loaded::LoadedModel;
use crate::ufo::loop_sm;
use crate::ufo::names::ParticleNaming;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, VegasConfig};

type Momentum = LorentzVector<f64>;

/// 13 TeV.
pub(super) const BEAMS: ProtonBeams = ProtonBeams::new(6500.0, 6500.0);

/// No cut on the leptons but their mass.
pub(super) fn card(ptj: f64) -> RunCard {
    let jets = if ptj > 0.0 {
        "0.4 = jetradius\n-1 = jetalgo\n4 = maxjetflavor\n"
    } else {
        ""
    };
    RunCard::parse(&format!(
        "{ptj} = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n60 = mmll\n120 = mmllmax\n\
         0 = ptl\n-1 = etal\n0 = drll\n{jets}"
    ))
    .unwrap()
}

pub(super) fn process(jets: u32, wanted: &dyn Fn(&Legs) -> bool) -> FksProcess {
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let orders = BTreeMap::from([("QCD".into(), jets), ("QED".into(), 2)]);
    let provider: &dyn VirtualProvider = if jets == 0 { &QuarkLineProvider } else { &Left };
    FksProcess::of_borns(&borns(jets), wanted, &orders, &evaluated, provider).unwrap()
}

/// Scales that differ from term to term and from point to point.
pub(super) struct Moving;

impl ScaleChoice for Moving {
    fn scales(&self, term: Term, point: &FinalState) -> Scales {
        let floor = 20.0 + Term::ALL.iter().position(|t| *t == term).unwrap() as f64;
        let sum =
            |momenta: &[Momentum]| -> f64 { momenta.iter().map(|p| p.px().hypot(p.py())).sum() };
        Scales {
            mu_r: floor + sum(point.colourless),
            mu_f: floor + sum(point.colourless) + sum(point.partons),
        }
    }

    fn ellis_sexton(&self, _: &FinalState) -> f64 {
        70.0
    }
}

pub(super) fn fixed_order<'a>(
    process: &'a FksProcess,
    densities: &'a PdfMember,
    scales: Arc<dyn ScaleChoice>,
    ptj: f64,
) -> FksIntegrand<'a> {
    FksIntegrand::new(
        process,
        Beams::Protons {
            beams: BEAMS,
            densities,
        },
        scales,
        Arc::new(|mu_r: f64| 0.118 / (1.0 + 0.17 * (mu_r / 91.188).ln())),
        Settings {
            sectors: SectorChoice::Sum,
            ..Settings::default()
        },
        &card(ptj),
    )
    .unwrap()
}

pub(super) fn settings() -> MatchedSettings {
    MatchedSettings::new(Arc::new(FromKinematics::new(13000.0)))
}

/// At each point of the hypercube, S and H averaged over the group of sectors are the
/// fixed-order weight summed over the sectors, for `p p → e⁺e⁻` and for `p p → e⁺e⁻ j`
/// and `p p → e⁺e⁻ j j` with a jet cut, scales of each term's own, and densities.
///
/// Catches cuts, scales, densities or a coupling that the matched integrand takes
/// elsewhere than the fixed-order one, a sector left out of the groups or in two, a wrong
/// probability of the group, and a term of S or H lost on the way to the weight. Blind to
/// what cancels in the sum: the counterterm, and how the weights are grouped into events.
#[test]
fn the_two_kinds_of_event_add_up_to_the_fixed_order_integrand() {
    let pdf = toy_pdf(0.8);
    let kinds: [(u32, f64, Vec<Legs>); 3] = [
        (0, 0.0, vec![Legs::new(&[2, -2], &[11, -11])]),
        (
            1,
            20.0,
            vec![
                Legs::new(&[2, -2], &[11, -11, 21]),
                Legs::new(&[21, -1], &[-1, 11, -11]),
            ],
        ),
        (2, 20.0, two_parton_borns()),
    ];
    for (jets, ptj, legs) in kinds {
        let process = process(jets, &|born| legs.contains(born));
        for spread in [BornSpread::Flat, BornSpread::LikeEmission] {
            let make = || fixed_order(&process, &pdf, Arc::new(Moving), ptj);
            let integrand = MatchedIntegrand::new(
                make(),
                MatchedSettings {
                    born_spread: spread,
                    ..settings()
                },
            )
            .unwrap();
            let fixed = make();
            let n = fixed.channel_count();
            assert_eq!(integrand.channel_count(), 2 * n);
            let mut rng = ChaCha8Rng::seed_from_u64(5);
            let (mut worst, mut nonzero, mut only_h) = (0.0_f64, 0, 0);
            for k in 0..1500 {
                let channel = k % n;
                let ndim = fixed.channel_grid_ndim(channel);
                assert_eq!(integrand.channel_grid_ndim(channel), ndim);
                let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
                if k % 3 == 0 {
                    // Into the corners.
                    u[ndim - 4] *= 0.1;
                    u[ndim - 3] *= 0.2;
                }
                let fixed_terms = fixed.weighted(channel, &u[..ndim]);
                let on_born: f64 = fixed_terms
                    .iter()
                    .filter(|w| w.contribution.sector.is_none())
                    .map(|w| w.weight)
                    .sum();
                let rest: f64 = fixed_terms.iter().map(|w| w.weight).sum::<f64>() - on_born;
                let r = [u[ndim - 4], u[ndim - 3]];
                // Of the emissions from each leg, which are drawn in their own way.
                let of_a_mother = |j: usize| {
                    let fractions = fixed.draw_born(channel, &u, Aim::Event).fractions;
                    let (r, slope) = match j < 2 {
                        true => from_a_beam(r, fractions[j]),
                        false => (r, 1.0),
                    };
                    4.0 * r[0] * r[1] * slope
                };
                let sectors = process.borns()[fixed.channels()[channel].born].sectors();
                let mothers: BTreeSet<usize> = sectors.iter().map(|s| s.sector().j).collect();
                let groups = mothers.len();
                let factor = match spread {
                    BornSpread::Flat => 1.0,
                    BornSpread::LikeEmission => {
                        let sum: f64 = mothers.iter().map(|&j| of_a_mother(j)).sum();
                        sum / mothers.len() as f64
                    }
                };
                let want = factor * on_born + rest;
                let mut got = 0.0;
                let mut size: f64 = fixed_terms.iter().map(|w| w.weight.abs()).sum();
                let mut seen = [0.0; 2];
                for (kind, seen) in seen.iter_mut().enumerate() {
                    let groups = integrand.group_count(channel + kind * n);
                    for group in 0..groups {
                        u[ndim - 1] = (group as f64 + 0.5) / groups as f64;
                        let weights = integrand.weights(channel + kind * n, &u);
                        let of_sectors = weights.sectors.iter().flat_map(|s| &s.weights);
                        size += (weights.born.iter().chain(of_sectors))
                            .map(|w| w.abs())
                            .sum::<f64>();
                        *seen += weights.sum() / groups as f64;
                        got += weights.sum() / groups as f64;
                    }
                }
                assert!(
                    (got - want).abs() <= 1e-11 * size,
                    "{jets} jets, point {k}: {got:e} against {want:e}"
                );
                if size > 0.0 {
                    worst = worst.max((got - want).abs() / size);
                }
                nonzero += usize::from(seen[0] != 0.0 && seen[1] != 0.0);
                only_h += usize::from(seen[0] == 0.0 && seen[1] != 0.0);
            }
            println!("{jets} jets, {spread:?}: off by {worst:.1e}; {nonzero} with S and H, {only_h} with H only");
            assert!(nonzero > if jets == 2 { 200 } else { 400 });
            assert!(jets == 0 || only_h > 20);
        }
    }
}

/// The same over the draw of the leg that emits with the shares it was trained to, with two
/// partons in the Born.
///
/// Catches a share that is trained and not divided out, or divided out of one kind of
/// event or part of S only. Blind to an error below a part in a hundred, as the draw is
/// summed on a grid.
#[test]
fn trained_shares_of_the_legs_that_emit_change_no_sum() {
    const PICKS: usize = 1000;
    let pdf = toy_pdf(0.8);
    let legs = (two_parton_borns().into_iter())
        .find(|born| born.pdg()[..2] == [21, 2])
        .unwrap();
    let process = process(2, &|born| *born == legs);
    let fixed = fixed_order(&process, &pdf, Arc::new(Moving), 20.0);
    let flat = MatchedSettings {
        born_spread: BornSpread::Flat,
        ..settings()
    };
    let mut integrand = MatchedIntegrand::new(fixed, flat).unwrap();
    let survey = Survey {
        points: 500,
        rounds: 2,
        one_loop_points: 0,
    };
    integrand.train(survey, 3);
    let fixed = integrand.fixed_order();
    let n = fixed.channel_count();
    let mut rng = ChaCha8Rng::seed_from_u64(9);
    let (mut compared, mut unequal) = (0, 0);
    while compared < 10 {
        let channel = rng.random_range(0..n);
        let ndim = fixed.channel_grid_ndim(channel);
        let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
        let terms = fixed.weighted(channel, &u[..ndim]);
        let want: f64 = terms.iter().map(|w| w.weight).sum();
        if terms.iter().all(|w| w.contribution.sector.is_some()) {
            continue;
        }
        let (mut sum, mut largest) = (0.0, 0.0_f64);
        let mut steps = Vec::new();
        for pick in 0..PICKS {
            u[ndim - 1] = (pick as f64 + 0.5) / PICKS as f64;
            let weights = [channel, channel + n].map(|c| integrand.weights(c, &u).sum());
            let both = weights[0] + weights[1];
            sum += both / PICKS as f64;
            largest = largest.max(weights[0].abs() + weights[1].abs());
            if steps.last().is_none_or(|(last, _)| *last != weights) {
                steps.push((weights, pick));
            }
        }
        let tolerance = 10.0 * largest / PICKS as f64;
        assert!((sum - want).abs() < tolerance, "{sum:e} against {want:e}");
        let widths = steps.windows(2).map(|s| s[1].1 - s[0].1);
        unequal += usize::from(widths.clone().max() > widths.min().map(|w| w + PICKS / 20));
        compared += 1;
    }
    assert!(unequal > 6, "{unequal}");
}

/// A matched integrand of `p p → e⁺e⁻ j` with the one-loop engine's virtual.
pub(super) fn with_loops<'a>(
    process: &'a FksProcess,
    densities: &'a PdfMember,
    virtual_share: f64,
) -> MatchedIntegrand<'a> {
    let mut fks = FksIntegrand::new(
        process,
        Beams::Protons {
            beams: BEAMS,
            densities,
        },
        Arc::new(Moving),
        Arc::new(|_| 0.118),
        Settings {
            virtual_share,
            ..Settings::default()
        },
        &card(20.0),
    )
    .unwrap();
    let survey = Survey {
        points: 0,
        rounds: 0,
        grid_points: 0,
        one_loop_points: 60,
    };
    fks.train(survey, 1);
    MatchedIntegrand::new(fks, settings()).unwrap()
}

/// A Born that stands for several flavours has, for each of them, the weights that the
/// Born of these flavours has by itself, and its events are those of one of them.
///
/// Catches densities of another copy or in the other beam, copies' weights added before
/// one is picked, and an event with the flavours of another copy or of the representative.
#[test]
fn a_folded_born_has_the_weights_and_events_of_each_of_its_flavours() {
    let (sets, evaluated, provider) = loop_process("p p > e+ e- j");
    let single = FksProcess::new(&sets, &evaluated, &provider).unwrap();
    let folded = FksProcess::folded(&sets, &evaluated, &provider).unwrap();
    assert!(folded.borns().len() < single.borns().len());
    let pdf = densities();
    let [of_single, of_folded] = [&single, &folded].map(|of| with_loops(of, &pdf, 1.0));
    let channels = |of: &MatchedIntegrand| -> Vec<(usize, usize)> {
        let channels = of.fixed_order().channels().iter();
        channels.map(|c| (c.born, c.map)).collect()
    };
    let (singles, foldeds) = (channels(&of_single), channels(&of_folded));
    let mut rng = ChaCha8Rng::seed_from_u64(11);
    let mut shown = BTreeSet::new();
    let (mut compared, mut events) = (0, 0);
    for k in 0..3000 {
        let n = k % foldeds.len();
        let (born, map) = foldeds[n];
        let term = &folded.borns()[born];
        let ndim = of_folded.channel_grid_ndim(n);
        let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
        let labels = std::array::from_fn(|_| rng.random());
        let alone: Vec<usize> = (term.copies().iter())
            .map(|copy| {
                let pdg: Vec<_> = term.legs().pdg().iter().map(|&p| copy.apply(p)).collect();
                let own = single.borns().iter().position(|b| b.legs().pdg() == pdg);
                let own = (own.expect("its own Born"), map);
                singles.iter().position(|c| *c == own).expect("its channel")
            })
            .collect();
        for h in [false, true] {
            let at = |channel: usize, count: usize| channel + usize::from(h) * count;
            let weights = of_folded.weights(at(n, foldeds.len()), &u);
            // The sector of a single Born that a copy makes of one of the folded Born; the
            // two may list them in another order.
            let sector_of = |copy: usize, sector: usize| {
                let sector = term.sectors()[sector].sector();
                let real: Vec<_> = (sector.real.pdg().iter())
                    .map(|&p| term.copies()[copy].apply(p))
                    .collect();
                let mut sectors = single.borns()[singles[alone[copy]].0].sectors().iter();
                sectors.position(|own| {
                    let own = own.sector();
                    own.j == sector.j && own.real.pdg() == real
                })
            };
            let of_alone: Vec<MatchedWeights> = (alone.iter().enumerate())
                .map(|(copy, &c)| {
                    let channel = at(c, singles.len());
                    let mut u = u.clone();
                    if h {
                        // The groups are the sectors, all as probable as each other.
                        let count = term.sectors().len();
                        let own = sector_of(copy, drawn_share(&equal_shares(count), u[ndim - 1]));
                        u[ndim - 1] = (own.expect("the sector") as f64 + 0.5) / count as f64;
                    }
                    of_single.weights(channel, &u)
                })
                .collect();
            for (copy, own) in of_alone.iter().enumerate() {
                let same = |got: f64, want: f64| {
                    assert!(
                        (got - want).abs() <= 1e-10 * want.abs(),
                        "{got:e} against {want:e}"
                    );
                };
                assert_eq!(weights.born.is_empty(), own.born.is_empty());
                if let Some(born) = own.born.first() {
                    same(weights.born[copy], *born);
                }
                assert_eq!(weights.sectors.len(), own.sectors.len());
                for got in &weights.sectors {
                    let sector = sector_of(copy, got.sector);
                    let want = own.sectors.iter().find(|s| Some(s.sector) == sector);
                    let want = want.expect("the sector of the single Born").weights[0];
                    same(got.weights[copy], want);
                    compared += usize::from(want != 0.0);
                }
            }
            let value = of_folded.value_in_channel(at(n, foldeds.len()), &u);
            if value == 0.0 {
                continue;
            }
            let event = of_folded
                .candidate(at(n, foldeds.len()), &u, &labels)
                .unwrap();
            let size: f64 = match h {
                false => of_alone.iter().map(|w| w.sum().abs()).sum(),
                true => {
                    let sectors = of_alone.iter().flat_map(|w| &w.sectors);
                    sectors.map(|s| s.weights[0].abs()).sum()
                }
            };
            assert!((value.abs() / size - 1.0).abs() < 1e-10);
            let pdg = |event: &EventCandidate| -> Vec<i64> {
                let legs = event.incoming.iter().chain(&event.outgoing);
                legs.map(|leg| leg.pdg.into()).collect()
            };
            let found = (alone.iter().zip(&of_alone)).any(|(&channel, own)| {
                let born = &single.borns()[singles[channel].0];
                match h {
                    false => own.sum() != 0.0 && born.legs().pdg() == pdg(&event),
                    true => own.sectors.iter().any(|s| {
                        let real = born.sectors()[s.sector].sector().real.pdg();
                        s.weights[0] != 0.0 && real == pdg(&event)
                    }),
                }
            });
            assert!(found, "{:?}", pdg(&event));
            shown.insert(pdg(&event));
            events += 1;
        }
    }
    println!(
        "{compared} weights, {events} events of {} flavours",
        shown.len()
    );
    assert!(compared > 1000 && events > 500 && shown.len() > 40);
}

/// An integral that evaluates the one-loop amplitude at a share of its points has the
/// weights and moduli of the one that always does, in the mean over the digits that
/// decide; its events have the amplitude at every point, and the envelope has it nowhere.
///
/// Catches a share taken into account in one of the two only, a modulus of the corrected
/// weight, an event without the correction, and an envelope that costs an amplitude. Blind
/// to how near the stand-in is.
#[test]
fn a_sampled_virtual_changes_no_weight_modulus_or_event() {
    const SHARE: f64 = 0.25;
    let (sets, evaluated, provider) = loop_process("u u~ > e+ e- g");
    let process = FksProcess::new(&sets, &evaluated, &provider).unwrap();
    let pdf = densities();
    let always = with_loops(&process, &pdf, 1.0);
    let sampled = with_loops(&process, &pdf, SHARE);
    let mut rng = ChaCha8Rng::seed_from_u64(12);
    let labels = [0.5; LABEL_DRAWS];
    let (mut compared, mut signs, mut lost) = (0, 0, 0);
    let (mut above, mut whole) = (0.0, 0.0);
    for k in 0..4000 {
        let channel = k % always.channel_count();
        let ndim = always.channel_grid_ndim(channel);
        let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
        // The decision is by what follows the twentieth binary digit of the azimuth's.
        const STEP: f64 = 1.0 / (1u32 << 20) as f64;
        let azimuth = (u[ndim - 2] / STEP).floor() * STEP;
        let [wanted, mut points] = [&always, &sampled].map(|integrand| {
            [0.0, 0.5].map(|digits| {
                u[ndim - 2] = azimuth + digits * STEP;
                let modulus = integrand.point(channel, &u).modulus;
                (integrand.weights(channel, &u).sum(), modulus)
            })
        });
        let evaluated = sampled.virtual_points().evaluated;
        let envelope = sampled.envelope(channel, &u);
        assert_eq!(sampled.virtual_points().evaluated, evaluated);
        let size = envelope.max(wanted[0].1);
        if size == 0.0 {
            continue;
        }
        if always.point(channel, &u).leading_order.without_virtual > 0.0 {
            // Without a value the one has nothing for the amplitude and the other what stands
            // in for it, in the integral and in the event alike.
            let value = sampled.event_value(channel, &u).abs();
            assert!((value - points[0].1).abs() < 1e-3 * size);
            assert!((value - points[1].1).abs() < 1e-9 * size);
            lost += 1;
            continue;
        }
        let mean = |of: [f64; 2]| SHARE * of[0] + (1.0 - SHARE) * of[1];
        let off = mean(points.map(|p| p.0)) - mean(wanted.map(|p| p.0));
        assert!(
            off.abs() < 1e-6 * size,
            "point {k}: off by {off:e} of {size:e}"
        );
        let off = mean(points.map(|p| p.1)) - mean(wanted.map(|p| p.1));
        assert!(
            off.abs() < 1e-3 * size,
            "point {k}: modulus off by {off:e} of {size:e}"
        );
        let value = sampled.event_value(channel, &u);
        assert!((value - always.value_in_channel(channel, &u)).abs() < 1e-9 * size);
        if value != 0.0 {
            let event = sampled.candidate(channel, &u, &labels).unwrap();
            assert_eq!(event.value, value);
            above += (value.abs() - envelope).max(0.0);
            whole += value.abs();
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        signs += usize::from(points[0].0 * points[1].0 < 0.0);
        compared += usize::from(points[0].0 != points[1].0);
    }
    println!("{compared} points, {lost} without amplitude, {signs} change sign; {:.1e} of the modulus above the envelope", above / whole);
    assert!(compared > 500 && signs > 20 && lost > 0);
    assert!(above < 0.003 * whole);
}

/// What an integrand was trained to, written and read, makes an untrained one of the same
/// process the same; that of another process is refused.
///
/// Catches a share or a stand-in that is not put back, either of which changes the value
/// of points.
#[test]
fn what_was_trained_makes_another_integrand_the_same() {
    let (sets, evaluated, provider) = loop_process("g u > e+ e- u");
    let process = FksProcess::new(&sets, &evaluated, &provider).unwrap();
    let pdf = densities();
    let survey = Survey {
        points: 500,
        rounds: 2,
        grid_points: 100,
        one_loop_points: 30,
    };
    let mut trained = with_loops(&process, &pdf, 0.1);
    trained.train(survey, 3);
    let found = bincode::serialize(&trained.trained()).unwrap();
    let found: TrainedEvents = bincode::deserialize(&found).unwrap();
    let mut again = with_loops(&process, &pdf, 0.1);
    let mut rng = ChaCha8Rng::seed_from_u64(13);
    let mut points = Vec::new();
    while points.len() < 200 {
        let channel = rng.random_range(0..trained.channel_count());
        let ndim = trained.channel_grid_ndim(channel);
        let u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
        if trained.value_in_channel(channel, &u) != 0.0 {
            points.push((channel, u));
        }
    }
    let same = |again: &MatchedIntegrand| {
        let of = |integrand: &MatchedIntegrand, (channel, u): &(usize, Vec<f64>)| {
            (
                integrand.point(*channel, u),
                integrand.envelope(*channel, u),
            )
        };
        points
            .iter()
            .filter(|p| of(again, p) == of(&trained, p))
            .count()
    };
    assert!(same(&again) < 20);
    again.restore(&found).unwrap();
    assert_eq!(same(&again), points.len());

    let (sets, evaluated, provider) = loop_process("p p > e+ e- j");
    let other = FksProcess::new(&sets, &evaluated, &provider).unwrap();
    let mut other = with_loops(&other, &pdf, 0.1);
    assert_eq!(other.restore(&found), Err(OtherBorns));
}

/// One integration: `(σ, σ_abs)` of S and of H, and the total.
pub(super) struct Run {
    pub(super) parts: [Estimate; 2],
    pub(super) moduli: [f64; 2],
}

pub(super) fn integrate(integrand: &MatchedIntegrand, budget: Budget, seed: u64) -> Run {
    let n = integrand.channel_count();
    let split = Moduli(integrand);
    let (channels, _, report) = integrate_channels(
        &split,
        &integrand.channel_weights(),
        &VegasConfig::new(VEGAS_ALPHA_MAPPED),
        IterationCombination::default(),
        budget,
        BlockAllocation::Neyman,
        seed,
        &StopSignal::default(),
    );
    let part = |of: std::ops::Range<usize>| {
        Estimate::sum(channels[of].iter().map(|c| Estimate {
            value: c.result.integral * GEV2_TO_PB,
            error: c.result.std_dev * GEV2_TO_PB,
        }))
    };
    Run {
        parts: [part(0..n / 2), part(n / 2..n)],
        moduli: [0, 1].map(|k| report.shares[k].integral * GEV2_TO_PB),
    }
}

/// Reports the modulus of the S and the H part beside the signed value.
struct Moduli<'a, 'b>(&'a MatchedIntegrand<'b>);

impl ChannelIntegrand for Moduli<'_, '_> {
    fn channel_count(&self) -> usize {
        self.0.channel_count()
    }
    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.0.channel_grid_ndim(channel)
    }
    fn scale_draw_ndim(&self) -> usize {
        self.0.scale_draw_ndim()
    }
    fn coordinate_roles(&self, channel: usize) -> Vec<crate::sampler::CoordRole> {
        self.0.coordinate_roles(channel)
    }
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.0.value_in_channel(channel, u)
    }
    fn share_count(&self) -> usize {
        2
    }
    fn value_in_channel_shared(&self, channel: usize, u: &[f64], shares: &mut [f64]) -> f64 {
        let value = self.value_in_channel(channel, u);
        shares[channel / (self.channel_count() / 2)] += value.abs();
        value
    }
}

/// `σ_S + σ_H` against `σ_NLO` for `p p → e⁺e⁻` with toy densities, at aMC@NLO's
/// modulations and with the counterterm nowhere replaced near the soft corner: each part
/// moves, their sum does not.
///
/// Catches a contribution whose integral is not finite or that the sampling misses in one
/// part, and an event-by-event cancellation that the draws of two parts do not share.
/// Blind to a wrong counterterm, modulation or starting scale, in both parts alike.
#[test]
fn the_two_parts_integrate_to_the_fixed_order_cross_section() {
    compare_parts((30_000, 6), 1..6, 6e-3);
}

/// The same with more points and 20 other seeds.
#[test]
#[ignore = "minutes of statistics"]
fn the_two_parts_do_not_move_with_the_statistics() {
    compare_parts((120_000, 6), 101..121, 1.5e-3);
}

fn compare_parts((neval, niter): (usize, usize), seeds: std::ops::Range<u64>, at_most: f64) {
    let pdf = toy_pdf(0.8);
    let process = process(0, &|born| [2, -2, 1, -1].contains(&born.pdg()[0]));
    let make = || fixed_order(&process, &pdf, Arc::new(Moving), 0.0);
    let budget = Budget::Fixed { neval, niter };
    let fixed = FksIntegrand::new(
        &process,
        Beams::Protons {
            beams: BEAMS,
            densities: &pdf,
        },
        Arc::new(Moving),
        Arc::new(|mu_r: f64| 0.118 / (1.0 + 0.17 * (mu_r / 91.188).ln())),
        Settings::default(),
        &card(0.0),
    )
    .unwrap();
    let start = std::time::Instant::now();
    let nlo: Vec<Estimate> = seeds
        .clone()
        .map(|seed| {
            fixed
                .integrate(budget, 1000 + seed, &StopSignal::default())
                .nlo
        })
        .collect();
    let want = Sweep::of(&nlo);
    println!(
        "NLO {:.3} ± {:.3}, χ²/dof {:.2}, {:.1} s",
        want.mean,
        want.quoted,
        want.chi2_per_dof(),
        start.elapsed().as_secs_f64()
    );
    let mut of_s = Vec::new();
    let sharp = |q: f64| f64::from(q > 4.0);
    let variants: [(&str, MatchedSettings); 2] = [
        ("aMC@NLO's modulations", settings()),
        ("others", {
            let mut other = settings();
            other.modulations.corners = CornerParameters {
                collinear: other.modulations.corners.soft,
                azimuthal: None,
                ..other.modulations.corners
            };
            other.modulations.no_emission = sharp;
            other.modulations.damping = |q, range| if q < 0.5 * range.max { 1.0 } else { 0.0 };
            other
        }),
    ];
    for (name, settings) in variants {
        let integrand = MatchedIntegrand::new(make(), settings).unwrap();
        let start = std::time::Instant::now();
        let runs: Vec<Run> = seeds
            .clone()
            .map(|seed| integrate(&integrand, budget, seed))
            .collect();
        let seconds = start.elapsed().as_secs_f64();
        let sweep =
            |f: &dyn Fn(&Run) -> Estimate| Sweep::of(&runs.iter().map(f).collect::<Vec<_>>());
        let total = sweep(&|r| Estimate::sum(r.parts.iter().copied()));
        let [s, h] = [0, 1].map(|k| sweep(&|r| r.parts[k]));
        let modulus = |k: usize| runs.iter().map(|r| r.moduli[k]).sum::<f64>() / runs.len() as f64;
        let negative = 0.5 * (1.0 - total.mean / (modulus(0) + modulus(1)));
        let error = total.quoted.hypot(want.quoted);
        println!(
            "{name}: S {:.3} ± {:.3} (modulus {:.3}), H {:.3} ± {:.3} (modulus {:.3}), S + H \
             {:.3} ± {:.3}, χ²/dof {:.2}, pull {:+.2}, negative {:.2}%, {seconds:.1} s",
            s.mean,
            s.quoted,
            modulus(0),
            h.mean,
            h.quoted,
            modulus(1),
            total.mean,
            total.quoted,
            total.chi2_per_dof(),
            (total.mean - want.mean) / error,
            100.0 * negative,
        );
        assert!(error < at_most * want.mean, "{name}: error {error}");
        assert!((total.mean - want.mean).abs() < 4.0 * error, "{name}");
        assert!((0.03..5.0).contains(&total.chi2_per_dof()), "{name}");
        of_s.push(s);
    }
    // The parts themselves do depend on the modulations.
    let moved = (of_s[0].mean - of_s[1].mean).abs();
    assert!(
        moved > 10.0 * of_s[0].quoted.hypot(of_s[1].quoted),
        "{moved}"
    );
}

/// Relabels colour lines in the order they are met.
fn canonical(flow: &[[u32; 2]]) -> Vec<[u32; 2]> {
    let mut known = Vec::new();
    let mut name = |line: u32| match line {
        0 => 0,
        line => {
            let at = known.iter().position(|&k| k == line).unwrap_or_else(|| {
                known.push(line);
                known.len() - 1
            });
            at as u32 + 1
        }
    };
    flow.iter().map(|pair| pair.map(&mut name)).collect()
}

/// Every colour flow that the splitting of a Born leg gives is one of the leading flows of
/// the compiled real process, for every sector of a Born without a jet, with one, and with
/// two gluons; both orders of two gluons give one each.
///
/// Catches a line on the wrong leg, on the wrong side of an incoming leg, or a radiated
/// parton joined to a leg it does not share a line with. Blind to how often each order of
/// two gluons is taken.
#[test]
fn a_splitting_gives_a_flow_of_the_real_process() {
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let two = Legs::new(&[2, -2], &[11, -11, 21, 21]);
    let orders = |jets: u32| BTreeMap::from([("QCD".into(), jets), ("QED".into(), 2)]);
    let mut processes: Vec<(u32, FksProcess)> = (0..2)
        .map(|jets| {
            (
                jets,
                process(jets, &|born| {
                    born.pdg()[..2].iter().all(|p| [2, -2, 21].contains(p))
                }),
            )
        })
        .collect();
    processes.push((
        2,
        FksProcess::of_borns(
            std::slice::from_ref(&two),
            &|_| true,
            &orders(2),
            &evaluated,
            &Left,
        )
        .unwrap(),
    ));
    let mut checked = 0;
    for (jets, process) in &processes {
        let orders = orders(*jets);
        let mut reals = Subprocesses::new(&evaluated, &orders);
        for born in process.borns() {
            let evaluator = born.correlated().evaluator();
            let tags = evaluator.color_flow_tags();
            let colour = super::colour::BornColour::new(evaluator);
            for term in born.sectors() {
                let sector = term.sector();
                let real = reals.real(&sector.real).unwrap();
                let of_real = super::colour::BornColour::new(real.evaluator());
                let all = real.evaluator().color_flow_tags();
                let leading: BTreeSet<_> = (0..all.n_flows())
                    .filter(|&f| of_real.leading()[f])
                    .map(|f| canonical(all.flow(f)))
                    .collect();
                let pdg = sector.real.pdg();
                for flow in (0..tags.n_flows()).filter(|&f| colour.leading()[f]) {
                    let made = [false, true].map(|along| {
                        let i = sector.i();
                        canonical(&emission_flow(
                            tags.flow(flow),
                            2,
                            sector.j,
                            pdg[i],
                            pdg[sector.j],
                            along,
                        ))
                    });
                    for flow in &made {
                        assert!(
                            leading.contains(flow),
                            "{} from {}: {flow:?} is not one of {leading:?}",
                            sector.real,
                            born.legs()
                        );
                        checked += 1;
                    }
                    assert_eq!(
                        made[0] != made[1],
                        pdg[sector.i()] == 21 && pdg[sector.j] == 21
                    );
                }
            }
        }
    }
    println!("{checked} flows");
    assert!(checked > 100);
}

/// The events of random points of `p p → e⁺e⁻` and `p p → e⁺e⁻ j`: a record can be made of
/// each, which checks its momenta, masses and colour lines; its flavours and momenta
/// conserve the quark numbers; each beam's parton has the energy that its momentum fraction
/// gives it; the S event is the Born, the same whatever is radiated;
/// the resonance is there exactly for a pair near the `Z`.
///
/// Catches momenta in the wrong frame, flavours of another sector than the weight's, an S
/// event that depends on the emission in more than its scale.
#[test]
fn the_events_are_those_of_the_picked_weight() {
    let pdf = toy_pdf(0.8);
    for (jets, ptj) in [(0, 0.0), (1, 20.0)] {
        let first = [2, -2, 21];
        let process = process(jets, &|born| {
            born.pdg()[..2].iter().all(|p| first.contains(p))
        });
        let integrand = MatchedIntegrand::new(
            fixed_order(&process, &pdf, Arc::new(Moving), ptj),
            MatchedSettings {
                bwcutoff: 5.0,
                ..settings()
            },
        )
        .unwrap();
        let fixed = integrand.fixed_order();
        let parts = integrand.parts();
        let channels = parts[0].channels;
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut seen = [0; 2];
        let mut resonant = [0; 2];
        let mut flavours = BTreeSet::new();
        for k in 0..6000 {
            let channel = k % integrand.channel_count();
            let ndim = integrand.channel_grid_ndim(channel);
            let mut u: Vec<f64> = (0..=ndim).map(|_| rng.random()).collect();
            let value = integrand.value_in_channel(channel, &u);
            if value == 0.0 {
                continue;
            }
            let labels = std::array::from_fn(|_| rng.random());
            let event = integrand.candidate(channel, &u, &labels).unwrap();
            let part = &parts[channel / channels];
            let kind = part.kind;
            let record = event.record(part, false).unwrap();
            assert_eq!(event.value, value);
            assert_eq!(record.scale, event.scale);
            assert!(event.scale >= 3.0);
            seen[usize::from(kind == EventKind::H)] += 1;
            assert_eq!(
                event.outgoing.len(),
                2 + jets as usize + usize::from(kind == EventKind::H)
            );
            flavours.insert(event.outgoing.iter().map(|l| l.pdg).collect::<Vec<_>>());
            let energies = event.incoming.each_ref().map(|leg| leg.momentum[0]);
            let of_event = integrand.weights(channel, &u);
            let fractions = match kind {
                EventKind::S => vec![
                    fixed
                        .draw_born(channel % channels, &u, Aim::Event)
                        .fractions,
                ],
                EventKind::H => {
                    let events = of_event.sectors.iter().filter_map(|s| s.event.as_ref());
                    events.map(|e| e.real.fractions).collect()
                }
            };
            assert!(
                fractions.iter().any(|x| {
                    let off = |beam: usize| (energies[beam] / (6500.0 * x[beam]) - 1.0).abs();
                    off(0) < 1e-9 && off(1) < 1e-9
                }),
                "{energies:?} at {fractions:?}"
            );
            let quarks = |pdg: i32| if pdg.abs() < 10 { pdg.signum() } else { 0 };
            let sum = |legs: &[crate::nlo::events::CandidateLeg]| -> i32 {
                legs.iter().map(|l| quarks(l.pdg)).sum()
            };
            assert_eq!(sum(&event.incoming), sum(&event.outgoing));

            let pair: Vec<[f64; 4]> = event
                .outgoing
                .iter()
                .filter(|l| l.pdg.abs() == 11)
                .map(|l| l.momentum)
                .collect();
            let p: [f64; 4] = std::array::from_fn(|c| pair[0][c] + pair[1][c]);
            let mass = (p[0] * p[0] - p[1] * p[1] - p[2] * p[2] - p[3] * p[3]).sqrt();
            assert!((60.0 - 1e-6..120.0 + 1e-6).contains(&mass) || kind == EventKind::H);
            let near = (mass - 91.188).abs() < 5.0 * 2.44;
            if (mass - 91.188).abs() < 4.9 * 2.44 || (mass - 91.188).abs() > 5.1 * 2.44 {
                assert_eq!(event.resonances.len(), usize::from(near), "{mass}");
            }
            resonant[usize::from(near)] += 1;

            if kind == EventKind::S {
                // Another emission off the same Born.
                for r in &mut u[ndim - 4..] {
                    *r = rng.random();
                }
                if integrand.value_in_channel(channel, &u) != 0.0 {
                    let mut other = integrand.candidate(channel, &u, &labels).unwrap();
                    other.scale = event.scale;
                    other.value = event.value;
                    assert_eq!(other, event);
                }
            }
        }
        println!("{jets} jets: {seen:?} S and H, {resonant:?} off and on the Z, {flavours:?}");
        assert!(seen.iter().all(|&n| n > 300));
        assert!(resonant.iter().all(|&n| n > 0));
    }
}

/// The sector whose starting scale the S event takes, at every banked point of aMC@NLO,
/// from its weights and its uniform.
///
/// Catches another weight in the draw than the modulus of a sector's sum, the terms on
/// Born kinematics included in it, or another order of the sectors. The weights are the
/// reference's own; that ours are the same is tested elsewhere.
#[test]
fn the_sector_of_the_scale_is_that_of_the_reference() {
    let pdf = toy_pdf(0.8);
    let process = process(0, &|born| born.pdg()[0] == 2);
    let integrand = MatchedIntegrand::new(
        fixed_order(&process, &pdf, Arc::new(Moving), 0.0),
        settings(),
    )
    .unwrap();
    let of_a_sector = integrand.weights(0, &[0.5; 9]).sectors.swap_remove(0);
    let mut picked = BTreeMap::new();
    for name in ["pp_to_ll.json", "pp_to_llj.json"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/nlo/mcatnlo")
            .join(name);
        let document: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for run in document["runs"].as_array().unwrap() {
            for point in run["points"].as_array().unwrap() {
                let draw = &point["s_scale_draw"];
                if draw.is_null() {
                    continue;
                }
                let mut sums: BTreeMap<u64, f64> = BTreeMap::new();
                let mut weights = MatchedWeights {
                    born: vec![0.0],
                    ..MatchedWeights::default()
                };
                for w in point["weights"].as_array().unwrap() {
                    let kind = w[1].as_u64().unwrap();
                    let weight = w[10].as_f64().unwrap();
                    if w[3] == 0 && [2, 3, 14, 15].contains(&kind) {
                        weights.born[0] += weight;
                    } else if w[3] == 0 {
                        *sums.entry(w[2].as_u64().unwrap()).or_default() += weight;
                    }
                }
                for (&sector, &weight) in &sums {
                    weights.sectors.push(SectorWeight {
                        sector: sector as usize,
                        weights: vec![weight],
                        ..of_a_sector.clone()
                    });
                }
                let want = draw["sector"].as_u64().unwrap();
                let got = weights.sector_of_scale(0, draw["r_sector"].as_f64().unwrap());
                if let Some(got) = got {
                    assert_eq!(
                        got.sector as u64, want,
                        "{} {}",
                        run["subprocess"], point["index"]
                    );
                    *picked.entry(want).or_insert(0) += 1;
                }
            }
        }
    }
    println!("{picked:?}");
    assert!(picked.len() > 5);
}

/// Prints the cross section of S and of H for every Born of the matched artifacts that
/// `ARTIFACTS` lists, separated by commas: their mean, its error from the spread of the
/// files and the one from the errors they state. A measurement, not a check.
#[test]
#[ignore = "prints the cross sections in files"]
fn cross_sections_by_born() {
    let files = std::env::var("ARTIFACTS").expect("ARTIFACTS lists the files");
    let artifacts: Vec<MatchedArtifact> = (files.split(','))
        .map(|file| MatchedArtifact::read_hashed(file.as_ref()).unwrap().0)
        .collect();
    let setup = &artifacts[0].setup;
    let model = artifacts[0].loaded_model().unwrap().model;
    let evaluated = EvaluatedModel::from_model(model.clone());
    let card = parse_proc_card(&setup.proc_card, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    let processes = matched_processes(&sets, &evaluated, &Left, &setup.run_card).unwrap();
    // What the channels are depends on neither the densities nor the coupling.
    let pdf = toy_pdf(0.8);
    let alpha_s = AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
    let integrand =
        Multiplicities::from_run_card(&processes, &pdf, alpha_s, &setup.run_card).unwrap();

    let mut of_borns: BTreeMap<(usize, usize, usize), Vec<[f64; 2]>> = BTreeMap::new();
    for (n, artifact) in artifacts.iter().enumerate() {
        assert_eq!(artifact.channels.len(), integrand.channel_count());
        let mut first = 0;
        for part in &artifact.parts {
            let own = &artifact.channels[first..first + part.channels];
            first += part.channels;
            let member = (integrand.members().iter())
                .position(|m| m.parts()[0].born_multiplicity == part.born_multiplicity)
                .unwrap();
            let channels = integrand.members()[member].fixed_order().channels();
            assert_eq!(own.len(), channels.len());
            for (channel, drawn) in own.iter().zip(channels) {
                let key = (member, drawn.born, part.kind as usize);
                let of_files = of_borns.entry(key).or_default();
                of_files.resize(n + 1, [0.0; 2]);
                of_files[n][0] += channel.sigma_pb;
                of_files[n][1] += channel.sigma_err_pb.powi(2);
            }
        }
    }
    println!("partons, born, copies, kind, σ/pb, error from the spread, stated error");
    for ((member, born, kind), of_files) in of_borns {
        let count = of_files.len() as f64;
        let mean = of_files.iter().map(|f| f[0]).sum::<f64>() / count;
        let square: f64 = of_files.iter().map(|f| (f[0] - mean).powi(2)).sum();
        let stated = of_files.iter().map(|f| f[1]).sum::<f64>().sqrt() / count;
        let born = &processes[member].borns()[born];
        println!(
            "{}, {}, {}, {}, {mean:.4}, {:.4}, {stated:.4}",
            born.outgoing_partons(),
            born.legs(),
            born.copies().len(),
            ["S", "H"][kind],
            (square / (count * (count - 1.0))).sqrt()
        );
    }
}

/// A written artifact has what it takes to build the integrand of `u u~ → e⁺e⁻ g` with the
/// one-loop amplitudes of its loop diagrams, and tells it from one with another virtual.
///
/// Catches counterterms that change on the way to the file and back or are read over
/// another model than the embedded one, and stored points that the virtual does not reach.
/// Blind to an error in the amplitudes, which both sides have.
#[test]
fn an_artifact_gives_back_an_integrand_with_loops() {
    const CARD: &str = "generate u u~ > e+ e- g [QCD]";
    let of = |loaded: &LoadedModel, provider: &dyn VirtualProvider| {
        let born = [Legs::new(&[2, -2], &[11, -11, 21])];
        let orders = BTreeMap::from([("QCD".into(), 1), ("QED".into(), 2)]);
        let evaluated = EvaluatedModel::from_model(loaded.model.clone());
        FksProcess::of_borns(&born, &|_| true, &orders, &evaluated, provider).unwrap()
    };
    let pdf = toy_pdf(0.8);
    let matched = |process| {
        let fks = fixed_order(process, &pdf, Arc::new(Moving), 20.0);
        MatchedIntegrand::new(fks, settings()).unwrap()
    };

    let loaded = LoadedModel::interned_loop_sm(SMRestrict::Default, ParticleNaming::default());
    let loaded = loaded.unwrap();
    let virtuals = Virtuals::Loops(loop_sm::parsed_content().clone());
    let process = of(&loaded, virtuals.provider(&loaded.model).unwrap().as_ref());
    let (run_card, generate) = card(20.0).split().unwrap();
    let setup = MatchedSetup {
        trained: Vec::new(),
        process: CARD.to_string(),
        proc_card: CARD.to_string(),
        beam_pdg: [2212; 2],
        model: loaded.identity.clone(),
        embedded: EmbeddedModel::of(&loaded),
        virtuals,
        param_card: None,
        inputs: RunInputs::with_pdf(PdfInput::None),
        run_card,
        generate,
        merging: None,
    };
    // As few points as there can be: only the stored ones matter.
    let budget = Budget::Fixed { neval: 1, niter: 1 };
    let artifact =
        artifact_of(&matched(&process), setup, budget, 1, &StopSignal::default()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("matched.bin.zst");
    artifact.write_to_path(&path, false).unwrap();

    let (read, _) = MatchedArtifact::read_hashed(&path).unwrap();
    assert_eq!(read.setup.virtuals, artifact.setup.virtuals);
    let model = read.loaded_model().unwrap();
    let provider = read.setup.virtuals.provider(&model.model).unwrap();
    let again = of(&model, provider.as_ref());
    read.check_integrand(&matched(&again)).unwrap();
    let without = of(&model, &Left);
    let said = read.check_integrand(&matched(&without)).unwrap_err();
    assert!(said.to_string().contains("integrand"), "{said}");
}

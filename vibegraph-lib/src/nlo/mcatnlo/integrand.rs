//! The matched cross section as an [`EventIntegrand`]: one part of S events, one of H
//! events.
//!
//! A point of either part is a Born configuration, the three radiation variables, and a
//! *group* of sectors. For S those are all whose emission comes off the same leg of the
//! Born, evaluated together at the same radiation variables. For H a group is one sector.
//! Every contribution of the [matched point](super::point) takes its scales and densities
//! on its own kinematics; the terms on Born kinematics, the counter-events and the limits
//! that replace the counterterm pass or fail the cuts with the Born, the real emission
//! with the event.
//!
//! # What is unweighted
//!
//! * An S point has one weight, the sum of all its contributions, those of the terms on
//!   Born kinematics and of every sector of the group: they are one event.
//! * A Born that stands for several flavours has these weights for each of them, and one
//!   is picked as if they were points of their own.
//! * An H point has the sum of the contributions of its sector. Sectors have different
//!   flavours, so that they are different events.
//!
//! Both follow aMC@NLO (`driver_mintMC.f`), and so do the moduli, on which the fraction of
//! events with negative weight depends. The cross section depends on neither.
//!
//! An S point may be the average of several radiation points at its Born
//! ([`Folding`]), which lowers the fraction with negative weight.
//!
//! # The one-loop amplitude
//!
//! With a [`virtual_share`](crate::nlo::fks::integrand::Settings::virtual_share) below one
//! the integral evaluates it at that share of the S points and has its fitted stand-in at
//! the others. An event's weight has the amplitude itself: points are provisionally
//! accepted on the modulus with the stand-in and [a margin](VIRTUAL_MARGIN) of the Born,
//! and evaluate it if they are.
//!
//! # Small Borns
//!
//! A [trained](MatchedIntegrand::train) integrand evaluates a point with a probability
//! that grows with the size of its Born ([`thinning`]).
//!
//! # Merging
//!
//! Over a [merged](FksIntegrand::merged) fixed-order integrand the contributions take
//! their scales, their Sudakov factor and the merging cut by their
//! [role](crate::nlo::fxfx::weights::Role), and the starting scales follow from the
//! clustering. S and H events then have different factors on the counterterm, so the
//! cross section depends on it, beyond next-to-leading order.

mod fold;
mod thinning;
mod training;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use thread_local::ThreadLocal;

pub use fold::{FoldedWeights, Folding};
use thinning::{kept, FullSize};
pub use training::TrainedEvents;

use self::fold::{SameBorn, Strata};
use super::colour::emission_flow;
use super::point::{
    MatchedContribution, MatchedPoint, MatchedScratch, Modulations, SectorShower, Wanted,
};
use super::scale::EventKind;
use super::start::StartingScales;
use crate::hadronic::boost_z;
use crate::hadronic::VEGAS_ALPHA_MAPPED;
use crate::helas::repr::lorentz::LorentzVector;
use crate::lhef::resonance::{ResonanceLine, SubprocessResonances};
use crate::lhef::LhefError;
use crate::nlo::events::{
    signed_pick, CandidateError, CandidateLeg, CandidateResonance, EventCandidate, EventIntegrand,
    EventPart, LeadingOrder, PointValue, SignedPick, LABEL_DRAWS,
};
use crate::nlo::fks::copies::FlavourMap;
use crate::nlo::fks::integrand::{
    drawn_share, equal_shares, from_a_beam, Aim, DrawnBorn, FksChannel, FksIntegrand, Scales,
    Weigher, EMISSION_NDIM,
};
use crate::nlo::fks::map::Kinematics;
use crate::nlo::fks::point::{BornDrawn, BornTerm, FksScratch, SectorDrawn, Term, VirtualSample};
use crate::nlo::fxfx::cluster::FxfxError;
use crate::nlo::fxfx::weights::{
    subtract_first_order, Clustered, MergedStart, PointReweighting, Reweighting, Role,
};
use crate::nlo::integrand::observable::FinalStateBuffer;
use crate::nlo::integrand::process::VirtualPoints;
use crate::sampler::CoordRole;
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;
use crate::vegas::VegasConfig;

type Momentum = LorentzVector<f64>;

/// What the envelope of an S point with a stand-in for the one-loop amplitude has above the
/// modulus, in units of the Born.
///
/// The correction to the stand-in is beyond this at a few points in a hundred and at most
/// some twice the Born. The weight of such an event is above one by what the envelope
/// lacks, in units of the envelope, and the points that are accepted in vain are about
/// this many for each event.
const VIRTUAL_MARGIN: f64 = 0.5;

/// How a point has its one-loop amplitude.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OneLoop {
    /// As the integral does.
    Sampled,
    StandIn,
    /// Where the provider has no value, the stand-in remains.
    Evaluated,
}

/// How the terms on Born kinematics are spread over the radiation variables, on which
/// they do not depend. It moves the modulus of the S events only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BornSpread {
    /// With the density `4 r_ξ r_y` that the real emission is sampled with, as aMC@NLO.
    #[default]
    LikeEmission,
    /// Evenly.
    Flat,
}

/// The choices behind a matched cross section on which its total does not depend.
#[derive(Clone)]
pub struct MatchedSettings {
    pub modulations: Modulations,
    pub start: Arc<dyn StartingScales>,
    pub born_spread: BornSpread,
    /// How many radiation points an S event is the average of.
    pub folding: Folding,
    /// How many widths off its pole a resonance is still listed in an event.
    pub bwcutoff: f64,
}

impl MatchedSettings {
    /// aMC@NLO's, with these starting scales.
    pub fn new(start: Arc<dyn StartingScales>) -> Self {
        Self {
            modulations: Modulations::default(),
            start,
            born_spread: BornSpread::default(),
            folding: Folding::default(),
            bwcutoff: 15.0,
        }
    }
}

/// The bound of the bins over the coordinates of a Born that trained grids draw.
const TRAINED_BIN_WIDTH: f64 = 1.05;

/// What the points of one Born need besides its amplitudes.
struct BornEvents {
    /// The groups of sectors of S and of H events.
    groups: [Vec<Vec<usize>>; 2],
    /// Colourless propagators with a pole, over its outgoing legs.
    resonances: Vec<ResonanceLine>,
    /// Of every leg.
    masses: Vec<f64>,
}

/// A sector of the drawn group at a point, for one kind of event.
#[derive(Clone, Debug)]
pub struct SectorWeight {
    pub sector: usize,
    pub shower: SectorShower,
    /// The sum of its contributions, GeV⁻², for each flavour copy of the Born.
    pub weights: Vec<f64>,
    /// Of its event; `None` where the draw has none.
    pub event: Option<Kinematics>,
}

/// A point of one part.
#[derive(Clone, Debug, Default)]
pub struct MatchedWeights {
    /// Of the terms on Born kinematics, GeV⁻², for each flavour copy of the Born; empty
    /// where they do not count, as for H.
    pub born: Vec<f64>,
    pub leading_order: LeadingOrder,
    pub sectors: Vec<SectorWeight>,
    /// Where `born` has a part of the one-loop amplitude for the points that do not
    /// evaluate it.
    pub(super) sampled: Option<SampledBorn>,
}

/// The terms on Born kinematics for each flavour copy, at a point that evaluates the
/// one-loop amplitude for others.
#[derive(Clone, Debug)]
pub(super) struct SampledBorn {
    with_stand_in: Vec<f64>,
    evaluated: Vec<f64>,
    probability: f64,
}

impl MatchedWeights {
    /// The signed weight of the point.
    pub fn sum(&self) -> f64 {
        let of_sectors = self.sectors.iter().flat_map(|s| &s.weights);
        self.born.iter().chain(of_sectors).sum()
    }

    /// What an S event is picked from: the weight of each of the `copies`, with `born` for
    /// the terms on Born kinematics.
    fn of_copies(&self, born: &[f64], copies: usize) -> Vec<f64> {
        let of_sectors = |copy: usize| self.sectors.iter().map(move |s| s.weights[copy]);
        (0..copies)
            .map(|copy| born.get(copy).copied().unwrap_or(0.0) + of_sectors(copy).sum::<f64>())
            .collect()
    }

    /// The terms on Born kinematics alone, `by` times as large.
    fn spread(&self, by: f64) -> Self {
        let scaled = |weights: &[f64]| weights.iter().map(|w| by * w).collect();
        Self {
            born: scaled(&self.born),
            leading_order: LeadingOrder {
                all: by * self.leading_order.all,
                without_virtual: by * self.leading_order.without_virtual,
            },
            sectors: Vec::new(),
            sampled: self.sampled.as_ref().map(|sampled| SampledBorn {
                with_stand_in: scaled(&sampled.with_stand_in),
                evaluated: scaled(&sampled.evaluated),
                probability: sampled.probability,
            }),
        }
    }

    /// The sector whose starting scale an S event of a flavour copy takes, at the uniform
    /// `draw`: by the modulus of what each adds to the Born terms (`driver_mintMC.f`, "MC over the
    /// showerscales"). `None` where none adds anything.
    pub fn sector_of_scale(&self, copy: usize, draw: f64) -> Option<&SectorWeight> {
        let weights: Vec<f64> = self.sectors.iter().map(|s| s.weights[copy]).collect();
        signed_pick(&weights, draw).map(|pick| &self.sectors[pick.index])
    }
}

#[derive(Default)]
struct Scratch {
    of_size: FksScratch,
    matched: MatchedScratch,
    at_born: FinalStateBuffer,
    at_event: FinalStateBuffer,
    contributions: Vec<MatchedContribution>,
}

/// S and H events of one Born multiplicity.
pub struct MatchedIntegrand<'a> {
    fks: FksIntegrand<'a>,
    point: MatchedPoint,
    /// Per Born of the process.
    borns: Vec<BornEvents>,
    /// Of S and of H, per Born: the probabilities of its groups of sectors.
    group_shares: [Vec<Vec<f64>>; 2],
    /// Of S and of H, per channel of the fixed-order integrand. `None` evaluates every
    /// point.
    full_sizes: Option<[Vec<FullSize>; 2]>,
    born_multiplicity: u32,
    born_spread: BornSpread,
    folding: Folding,
    /// Of the S events of each fixed-order channel, where they are folded.
    strata: Vec<Option<Strata>>,
    alpha_qed: f64,
    bwcutoff: f64,
    scratch: ThreadLocal<RefCell<Scratch>>,
}

/// The sectors of a Born, those of one mother together, in the order they are first met.
fn groups(born: &BornTerm) -> Vec<Vec<usize>> {
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (index, sector) in born.sectors().iter().enumerate() {
        let mother = sector.sector().j;
        match groups.iter_mut().find(|(leg, _)| *leg == mother) {
            Some((_, group)) => group.push(index),
            None => groups.push((mother, vec![index])),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

impl BornEvents {
    fn new(born: &BornTerm, evaluated: &EvaluatedModel, bwcutoff: f64) -> Result<Self, LhefError> {
        let model = evaluated.model();
        let evaluator = born.correlated().evaluator();
        let diagrams = &born.correlated().diagrams().diagrams;
        let all = SubprocessResonances::new(evaluator, diagrams, model, evaluated, bwcutoff)?;
        let mut resonances: Vec<ResonanceLine> = Vec::new();
        for line in (0..evaluator.n_configs()).flat_map(|config| all.lines(config)) {
            if line.color == 1 && line.width > 0.0 && !resonances.contains(line) {
                resonances.push(*line);
            }
        }
        let particles = evaluator.external_particles().iter();
        Ok(Self {
            groups: [
                groups(born),
                (0..born.sectors().len()).map(|s| vec![s]).collect(),
            ],
            resonances,
            masses: particles.map(|&id| evaluated.mass(id)).collect(),
        })
    }
}

impl<'a> MatchedIntegrand<'a> {
    /// Over the Borns, beams, scales, densities and cuts of `fks`, one channel of each
    /// kind for each of its channels. Of its [settings](crate::nlo::fks::integrand::Settings)
    /// the choice of sectors is not read. An event of a
    /// [folded](crate::nlo::fks::point::FksProcess::folded) Born has the flavours of one of
    /// its copies, picked by its part of the weight.
    pub fn new(fks: FksIntegrand<'a>, settings: MatchedSettings) -> Result<Self, LhefError> {
        let process = fks.process().process();
        let evaluated = process.evaluated();
        let borns: Vec<BornEvents> = process
            .borns()
            .iter()
            .map(|born| BornEvents::new(born, evaluated, settings.bwcutoff))
            .collect::<Result<_, _>>()?;
        let start = match fks.merging() {
            Some(merging) => Arc::new(MergedStart {
                merging: merging.clone(),
                unmerged: settings.start,
            }),
            None => settings.start,
        };
        let point = MatchedPoint::new(fks.process(), settings.modulations, start);
        let equal = |kind: EventKind| -> Vec<Vec<f64>> {
            let counts = borns.iter().map(|born| born.groups[kind as usize].len());
            counts.map(equal_shares).collect()
        };
        Ok(Self {
            point,
            group_shares: [equal(EventKind::S), equal(EventKind::H)],
            full_sizes: None,
            borns,
            born_multiplicity: process.borns()[0].outgoing_partons() as u32,
            born_spread: settings.born_spread,
            folding: settings.folding,
            strata: vec![None; fks.channels().len()],
            alpha_qed: evaluated.param_values.get("aEW").map_or(0.0, |v| v.re),
            bwcutoff: settings.bwcutoff,
            fks,
            scratch: ThreadLocal::new(),
        })
    }

    /// The fixed-order cross section with the same points.
    pub fn fixed_order(&self) -> &FksIntegrand<'a> {
        &self.fks
    }

    /// The kind of event of a channel, and the channel of the fixed-order cross section
    /// it draws its Born with.
    fn channel(&self, channel: usize) -> (EventKind, &FksChannel) {
        let channels = self.fks.channels();
        match channel.checked_sub(channels.len()) {
            None => (EventKind::S, &channels[channel]),
            Some(channel) => (EventKind::H, &channels[channel]),
        }
    }

    /// The Born of a channel at the first uniforms of `u`, and a uniform to pick an event
    /// with. The last uniform is for it, and for whether the point is
    /// [evaluated](thinning): if not, the measure is zero.
    fn draw_born(&self, channel: usize, u: &[f64], scratch: &mut Scratch) -> (DrawnBorn, f64) {
        let aim = aim(self.channel(channel).0);
        let channel = channel % self.fks.channels().len();
        let mut drawn = self.fks.draw_born(channel, u, aim);
        let pick = u[u.len() - 1];
        let Some(full_sizes) = &self.full_sizes else {
            return (drawn, pick);
        };
        if drawn.measure == 0.0 {
            return (drawn, pick);
        }
        let size = (self.fks).size_of(channel, &drawn, aim, &mut scratch.of_size);
        let p = full_sizes[aim as usize][channel].probability(size);
        match kept(p, pick) {
            Some(pick) => {
                drawn.measure /= p;
                (drawn, pick)
            }
            None => {
                drawn.measure = 0.0;
                (drawn, 0.0)
            }
        }
    }

    /// The weights at the point `u` of a channel. Untrained, the last coordinate, which
    /// picks among them, is not read.
    pub fn weights(&self, channel: usize, u: &[f64]) -> MatchedWeights {
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let (drawn, _) = self.draw_born(channel, u, scratch);
        let (kind, channel) = self.channel(channel);
        let (one_loop, same) = (OneLoop::Sampled, &mut SameBorn::default());
        self.evaluate(kind, channel, u, &drawn, one_loop, same, scratch, true)
    }

    /// `keep` says whether the events' kinematics are returned. `same` is what earlier
    /// calls with the same Born and `one_loop` left.
    #[allow(clippy::too_many_arguments)]
    fn evaluate(
        &self,
        kind: EventKind,
        channel: &FksChannel,
        u: &[f64],
        drawn: &DrawnBorn,
        one_loop: OneLoop,
        same: &mut SameBorn,
        scratch: &mut Scratch,
        keep: bool,
    ) -> MatchedWeights {
        let mut out = MatchedWeights::default();
        if drawn.measure == 0.0 {
            return out;
        }
        let Scratch {
            matched,
            at_born,
            at_event,
            contributions,
            ..
        } = scratch;
        let fks = &self.fks;
        let process = fks.process();
        let scale_choice = fks.scale_choice();
        let parameters = &fks.settings().subtraction;
        let born = BornDrawn {
            born: channel.born,
            momenta: &drawn.momenta,
            fractions: drawn.fractions,
            measure: drawn.measure,
        };
        let beta = fks.laboratory(drawn.fractions);
        let in_laboratory = |momenta: &[Momentum]| -> Vec<Momentum> {
            momenta.iter().map(|p| boost_z(*p, beta)).collect()
        };

        let at_born = at_born.select(&channel.born_outgoing, &in_laboratory(&drawn.momenta));
        let merging = fks.merging();
        let (born_passes, s) = *same.accepted.get_or_insert_with(|| {
            let passes = channel.observable.accepts(&at_born);
            let (Some(merging), true) = (merging, passes) else {
                return (passes, None::<Reweighting>);
            };
            let clustered = merging.born(channel.born, &drawn.momenta);
            let found = fks.reweighting(merging, clustered, |passes| passes);
            (found.is_some(), found.map(|(s, _)| s))
        });
        if kind == EventKind::S && !born_passes {
            return out;
        }
        // The coefficients of an event have no logarithm, so without its Born `Q` is free.
        let q2 = if born_passes {
            scale_choice.ellis_sexton(&at_born).powi(2)
        } else {
            1.0
        };
        let value = &*same
            .value
            .get_or_insert_with(|| born_passes.then(|| self.point.born(process, &born, matched)));
        let mut weigher = Weigher::new(process.process().borns()[channel.born].copies());
        let copies = process.process().borns()[channel.born].copies().len();
        // Adds a contribution to the weights of the copies.
        let mut weigh =
            |c: &MatchedContribution, at_event: Option<Scales>, h, by, out: &mut [f64]| {
                let term = c.contribution.term;
                let (scales, sudakov) = match (merging, term, at_event) {
                    (Some(_), ..) => PointReweighting { s, h }.of(Role::from(c)),
                    (None, Term::Event, Some(scales)) => (scales, 1.0),
                    _ => (scale_choice.scales(term, &at_born), 1.0),
                };
                let (common, luminosities) = weigher.of_copies(fks, &c.contribution, scales, q2);
                for (out, luminosity) in out.iter_mut().zip(luminosities) {
                    *out += by * sudakov * common * luminosity;
                }
            };

        let ndim = fks.born_ndim(channel);
        let [r_xi, r_y, r_phi, pick] = [0, 1, 2, 3].map(|n| u[ndim + n]);
        let groups = &self.borns[channel.born].groups[kind as usize];
        let group_shares = &self.group_shares[kind as usize][channel.born];
        let drawn_group = drawn_share(group_shares, pick);
        let group = groups.get(drawn_group);
        let mother = group.map(|group| {
            let sectors = process.process().borns()[channel.born].sectors();
            sectors[group[0]].sector().j
        });
        let ([drawn_xi, drawn_y], slope) = match mother {
            Some(j) if j < 2 && fks.settings().beam_draw => {
                from_a_beam([r_xi, r_y], drawn.fractions[j])
            }
            _ => ([r_xi, r_y], 1.0),
        };
        let [r_xi, r_y] = [drawn_xi, drawn_y];
        if let (EventKind::S, Some(value)) = (kind, value) {
            let spread = match self.born_spread {
                BornSpread::LikeEmission => 4.0 * r_xi * r_y * slope,
                BornSpread::Flat => 1.0,
            };
            let terms = same.terms.get_or_insert_with(|| {
                // The weights of the copies, and whether the amplitude had a value or was not
                // asked for.
                let mut born_terms = |sample: VirtualSample, leading_order: &mut LeadingOrder| {
                    contributions.clear();
                    let has_virtual = self.point.born_terms(
                        process,
                        &born,
                        value,
                        parameters,
                        q2,
                        sample,
                        matched,
                        contributions,
                    );
                    if let Some(s) = &s {
                        let born_terms = contributions.iter_mut().map(|c| &mut c.contribution);
                        subtract_first_order(born_terms, &s.sudakov);
                    }
                    let mut weights = vec![0.0; copies];
                    for c in contributions.iter() {
                        weigh(c, None, None, 1.0, &mut weights);
                        if c.contribution.term == Term::Born {
                            let mut of_born = vec![0.0; copies];
                            weigh(c, None, None, 1.0, &mut of_born);
                            let size = of_born.iter().map(|w| w.abs()).sum();
                            *leading_order = LeadingOrder::new(size, has_virtual);
                        }
                    }
                    weights
                };
                let mut terms = MatchedWeights::default();
                let leading_order = &mut terms.leading_order;
                let evaluated = |ratio| VirtualSample::Corrected {
                    ratio,
                    probability: 1.0,
                };
                match (one_loop, fks.virtual_sample(&born, q2, r_phi)) {
                    (_, sample @ VirtualSample::Exact)
                    | (OneLoop::Sampled, sample @ VirtualSample::Near { .. }) => {
                        terms.born = born_terms(sample, leading_order);
                    }
                    (OneLoop::Sampled, VirtualSample::Corrected { ratio, probability }) => {
                        let with_stand_in =
                            born_terms(VirtualSample::Near { ratio }, leading_order);
                        let evaluated = born_terms(evaluated(ratio), leading_order);
                        leading_order.without_virtual /= probability;
                        terms.born = (with_stand_in.iter().zip(&evaluated))
                            .map(|(near, exact)| near + (exact - near) / probability)
                            .collect();
                        terms.sampled = Some(SampledBorn {
                            with_stand_in,
                            evaluated,
                            probability,
                        });
                    }
                    (
                        OneLoop::StandIn,
                        VirtualSample::Near { ratio } | VirtualSample::Corrected { ratio, .. },
                    ) => terms.born = born_terms(VirtualSample::Near { ratio }, leading_order),
                    (
                        OneLoop::Evaluated,
                        VirtualSample::Near { ratio } | VirtualSample::Corrected { ratio, .. },
                    ) => terms.born = born_terms(evaluated(ratio), leading_order),
                }
                terms
            });
            out = terms.spread(spread);
        }

        let cut = fks.settings().technical_cut;
        if r_xi * r_xi < cut || r_y * r_y < cut {
            return out;
        }
        let Some(group) = group else {
            return out;
        };
        for &sector in group {
            let sector_drawn = SectorDrawn {
                sector,
                probability: group_shares[drawn_group] / slope,
                radiation: [r_xi, r_y, r_phi],
                tau_min: channel.tau_min,
            };
            let kinematics = process.kinematics(&born, &sector_drawn);
            let mut event_passes = false;
            let mut event_scales = None;
            let mut h = None::<Reweighting>;
            if let Some(event) = &kinematics.event {
                let momenta = in_laboratory(&event.real.momenta);
                let point = at_event.select(&channel.real_outgoing, &momenta);
                event_passes = channel.observable.accepts(&point);
                if let Some(merging) = merging {
                    let clustered = merging.event(channel.born, sector, &event.real.momenta);
                    // The counterterm takes the scales and the factor of an event that
                    // fails, too.
                    let wanted = |passes: bool| born_passes || (event_passes && passes);
                    let found = fks.reweighting(merging, clustered, wanted);
                    event_passes &= found.is_some_and(|(_, passes)| passes);
                    h = found.map(|(h, _)| h);
                } else {
                    event_scales = Some(scale_choice.scales(Term::Event, &point));
                }
            }
            if !born_passes && !event_passes {
                continue;
            }
            contributions.clear();
            let shower = self.point.sector_terms(
                process,
                &born,
                value.as_ref(),
                &sector_drawn,
                &kinematics,
                event_passes,
                Wanted::Only(kind),
                parameters,
                q2,
                matched,
                contributions,
            );
            let mut weights = vec![0.0; copies];
            for c in contributions.iter() {
                weigh(c, event_scales, h, 1.0, &mut weights);
            }
            out.sectors.push(SectorWeight {
                sector,
                shower,
                weights,
                event: kinematics.event.filter(|_| keep),
            });
        }
        out
    }

    /// The kind of event and the weights of a point, how many flavour copies its Born has,
    /// and the uniform that picks among the weights.
    fn of_point(
        &self,
        channel: usize,
        u: &[f64],
        one_loop: OneLoop,
    ) -> (EventKind, FoldedWeights, usize, f64) {
        let (kind, of_channel) = self.channel(channel);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let (drawn, pick) = self.draw_born(channel, u, scratch);
        let weights = self.fold(channel, u, &drawn, one_loop, scratch, false);
        (kind, weights, self.copies(of_channel).len(), pick)
    }

    /// The flavour copies of the Born of a channel.
    fn copies(&self, channel: &FksChannel) -> &[FlavourMap] {
        self.fks.process().process().borns()[channel.born].copies()
    }

    /// The one-loop amplitudes evaluated so far. Those without a value count as zero, or as
    /// their stand-in where not every point evaluates one.
    pub fn virtual_points(&self) -> VirtualPoints {
        self.fks.process().virtual_points()
    }
}

/// What the Born of a kind of event is drawn for.
fn aim(kind: EventKind) -> Aim {
    match kind {
        EventKind::S => Aim::Born,
        EventKind::H => Aim::Event,
    }
}

#[cfg(test)]
impl MatchedIntegrand<'_> {
    /// The groups of sectors that the last but one uniform of a channel picks from.
    pub(in crate::nlo) fn group_count(&self, channel: usize) -> usize {
        let (kind, channel) = self.channel(channel);
        self.borns[channel.born].groups[kind as usize].len()
    }
}

impl ChannelIntegrand for MatchedIntegrand<'_> {
    fn channel_count(&self) -> usize {
        2 * self.fks.channels().len()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.fks.born_ndim(self.channel(channel).1) + EMISSION_NDIM
    }

    /// The draw that says whether the point is evaluated and picks what an event shows.
    fn scale_draw_ndim(&self) -> usize {
        1
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.fks
            .coordinate_roles(channel % self.fks.channels().len())
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.point(channel, u).value
    }
}

/// The uniforms of [`EventIntegrand::candidate`] and what each decides.
const FLOW: usize = 0;
const GLUON_ORDER: usize = 1;
const START: usize = 2;
const SECTOR_OF_START: usize = 3;
const POINT_OF_START: usize = 4;

impl EventIntegrand for MatchedIntegrand<'_> {
    fn parts(&self) -> Vec<EventPart> {
        [EventKind::S, EventKind::H]
            .map(|kind| EventPart {
                kind,
                born_multiplicity: self.born_multiplicity,
                channels: self.fks.channels().len(),
            })
            .to_vec()
    }

    fn channel_weights(&self) -> Vec<f64> {
        let n = self.channel_count();
        vec![1.0 / n as f64; n]
    }

    /// The coordinates of a Born that is drawn by trained grids are all but left alone.
    /// The product of two grids over each of them can make a point rare that has a large
    /// weight.
    fn grid_config(&self) -> VegasConfig {
        let config = VegasConfig::new(VEGAS_ALPHA_MAPPED);
        if !self.fks.has_born_grids() {
            return config;
        }
        let channels = 0..self.fks.channels().len();
        let roles: BTreeSet<CoordRole> = channels
            .flat_map(|channel| {
                let ndim = self.fks.born_ndim(&self.fks.channels()[channel]);
                self.fks.coordinate_roles(channel).into_iter().take(ndim)
            })
            .collect();
        let bounded = roles.into_iter().filter(|role| *role != CoordRole::Flat);
        bounded.fold(config, |config, role| {
            config.with_role_bound(role, TRAINED_BIN_WIDTH)
        })
    }

    fn point(&self, channel: usize, u: &[f64]) -> PointValue {
        let (kind, weights, copies, pick) = self.of_point(channel, u, OneLoop::Sampled);
        let pick = signed_pick(&weights.picked_from(kind, copies), pick);
        PointValue {
            value: pick.map_or(0.0, |pick| pick.value),
            modulus: weights.modulus(kind, copies),
            leading_order: weights.leading_order(),
        }
    }

    fn event_value(&self, channel: usize, u: &[f64]) -> f64 {
        let (kind, weights, copies, pick) = self.of_point(channel, u, OneLoop::Evaluated);
        let pick = signed_pick(&weights.picked_from(kind, copies), pick);
        pick.map_or(0.0, |pick| pick.value)
    }

    fn envelope(&self, channel: usize, u: &[f64]) -> f64 {
        let (kind, weights, copies, _) = self.of_point(channel, u, OneLoop::StandIn);
        let margin = if self.fks.settings().virtual_share < 1.0 {
            VIRTUAL_MARGIN * weights.leading_order().all
        } else {
            0.0
        };
        weights.modulus(kind, copies) + margin
    }

    fn candidate(
        &self,
        channel: usize,
        u: &[f64],
        labels: &[f64; LABEL_DRAWS],
    ) -> Result<EventCandidate, CandidateError> {
        let failed = |why: String| CandidateError::Integrand(why);
        let index = channel;
        let (kind, channel) = self.channel(index);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let (drawn, pick) = self.draw_born(index, u, scratch);
        let weights = self.fold(index, u, &drawn, OneLoop::Evaluated, scratch, true);
        let copies = self.copies(channel);
        let from = weights.picked_from(kind, copies.len());
        let SignedPick { index: pick, value } = signed_pick(&from, pick)
            .ok_or_else(|| failed("the point has no weight".to_string()))?;
        let (picked_sector, copy) = (pick / copies.len(), pick % copies.len());
        let weights = weights.point_of_scale(copy, labels[POINT_OF_START]);

        let fks = &self.fks;
        let process = fks.process();
        let term = &process.process().borns()[channel.born];
        let own = &self.borns[channel.born];
        let born = BornDrawn {
            born: channel.born,
            momenta: &drawn.momenta,
            fractions: drawn.fractions,
            measure: drawn.measure,
        };
        let shares = self.point.born(process, &born, &mut scratch.matched).shares;
        let flow = signed_pick(&shares, labels[FLOW])
            .ok_or_else(|| failed("the Born has no leading colour flow".to_string()))?
            .index;
        let flow = term.correlated().evaluator().color_flow_tags().flow(flow);

        // What a merged event tells the shower of its legs, and its renormalisation scale.
        let merged = |clustered: Result<Clustered, FxfxError>| {
            let clustered = clustered.map_err(|e| failed(format!("its clustering: {e}")))?;
            Ok((clustered.fxfx.matching, clustered.scales.mu_r))
        };
        let merging = fks.merging();
        let (pdg, flow, momenta, scale, merged): (_, _, &[Momentum], _, _) = match kind {
            EventKind::S => {
                let scale = match weights.sector_of_scale(copy, labels[SECTOR_OF_START]) {
                    Some(sector) => sector.shower.written(kind, labels[START]),
                    None => weights
                        .sectors
                        .first()
                        .map(|sector| sector.shower.written_for_born(labels[START]))
                        .ok_or_else(|| failed("no sector starts a shower".to_string()))?,
                };
                let merged = merging
                    .map(|m| merged(m.born(channel.born, &drawn.momenta)))
                    .transpose()?;
                let pdg = term.legs().pdg();
                (pdg, flow.to_vec(), &drawn.momenta, scale, merged)
            }
            EventKind::H => {
                let picked = &weights.sectors[picked_sector];
                let sector = term.sectors()[picked.sector].sector();
                let real = sector.real.pdg();
                let event = picked
                    .event
                    .as_ref()
                    .expect("an H event has its kinematics");
                let flow = emission_flow(
                    flow,
                    2,
                    sector.j,
                    real[sector.i()],
                    real[sector.j],
                    labels[GLUON_ORDER] < 0.5,
                );
                let momenta = &event.real.momenta;
                let merged = merging
                    .map(|m| merged(m.event(channel.born, picked.sector, momenta)))
                    .transpose()?;
                let scale = picked.shower.written(kind, labels[START]);
                (real, flow, momenta, scale, merged)
            }
        };
        let beta = fks.laboratory(drawn.fractions);
        let momenta: Vec<Momentum> = momenta.iter().map(|p| boost_z(*p, beta)).collect();
        let legs: Vec<CandidateLeg> = momenta
            .iter()
            .enumerate()
            .map(|(leg, p)| CandidateLeg {
                pdg: copies[copy].apply(pdg[leg]) as i32,
                color: flow[leg].map(|line| line as i32),
                momentum: [p.e(), p.px(), p.py(), p.pz()],
                // The radiated parton, which the Born has not, is massless.
                mass: own.masses.get(leg).copied().unwrap_or(0.0),
            })
            .collect();
        let outgoing = legs[2..].to_vec();
        let (matching, mu_r) = merged.unwrap_or_else(|| {
            let (legs, term) = match kind {
                EventKind::S => (&channel.born_outgoing, Term::Born),
                EventKind::H => (&channel.real_outgoing, Term::Event),
            };
            let at = scratch.at_event.select(legs, &momenta);
            (Vec::new(), fks.scale_choice().scales(term, &at).mu_r)
        });
        Ok(EventCandidate {
            value,
            incoming: [legs[0], legs[1]],
            resonances: resonances(&own.resonances, self.bwcutoff, &outgoing),
            outgoing,
            scale,
            matching,
            alpha_qed: self.alpha_qed,
            alpha_qcd: fks.alpha_s(mu_r),
        })
    }
}

/// The lines that are close to their poles at these outgoing momenta, none of whose
/// products is another's.
///
/// The Born's outgoing legs keep their places in the real event, so its lines apply to
/// both.
fn resonances(
    lines: &[ResonanceLine],
    bwcutoff: f64,
    outgoing: &[CandidateLeg],
) -> Vec<CandidateResonance> {
    let momenta: Vec<[f64; 4]> = outgoing.iter().map(|leg| leg.momentum).collect();
    let mut taken = 0_u64;
    let mut found = Vec::new();
    for line in lines {
        if taken & line.slots == 0 && line.is_resonant(bwcutoff, &momenta) {
            taken |= line.slots;
            found.push(CandidateResonance {
                pdg: line.pdg,
                daughters: (0..outgoing.len())
                    .filter(|slot| line.slots & (1 << slot) != 0)
                    .collect(),
            });
        }
    }
    found
}

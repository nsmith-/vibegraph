//! The matched cross section as an [`EventIntegrand`]: one part of S events, one of H
//! events.
//!
//! A point of either part is a Born configuration, the three radiation variables, and a
//! *group* of sectors: those whose emission comes off the same leg of the Born. The
//! sectors of the drawn group are evaluated together, at the same radiation variables.
//! Every contribution of the [matched point](super::point) takes its scales and densities
//! on its own kinematics; the terms on Born kinematics, the counter-events and the limits
//! that replace the counterterm pass or fail the cuts with the Born, the real emission
//! with the event.
//!
//! # What is unweighted
//!
//! * An S point has one weight, the sum of all its contributions, those of the terms on
//!   Born kinematics and of every sector of the group: they are one event.
//! * An H point has one weight for each sector of the group, the sum of the sector's
//!   contributions: the sectors have different flavours. An event shows one of them,
//!   picked by its modulus ([`signed_pick`]).
//!
//! Both follow aMC@NLO (`driver_mintMC.f`), and so do the moduli, on which the fraction of
//! events with negative weight depends. The cross section depends on neither.
//!
//! An S point may be the average of several radiation points at its Born
//! ([`Folding`]), which lowers the fraction with negative weight.
//!
//! # Merging
//!
//! Over a [merged](FksIntegrand::merged) fixed-order integrand the contributions take
//! their scales, their Sudakov factor and the merging cut by their
//! [role](crate::nlo::fxfx::weights::Role), and the starting scales follow from the
//! clustering. S and H events then have different factors on the counterterm, so the
//! cross section depends on it, beyond next-to-leading order.

mod fold;

use std::cell::RefCell;
use std::sync::Arc;

use thread_local::ThreadLocal;

pub use fold::{FoldedWeights, Folding};

use self::fold::SameBorn;
use super::colour::emission_flow;
use super::point::{
    MatchedContribution, MatchedPoint, MatchedScratch, Modulations, SectorShower, Wanted,
};
use super::scale::EventKind;
use super::start::StartingScales;
use crate::hadronic::boost_z;
use crate::helas::repr::lorentz::LorentzVector;
use crate::lhef::resonance::{ResonanceLine, SubprocessResonances};
use crate::lhef::LhefError;
use crate::nlo::events::{
    signed_pick, CandidateError, CandidateLeg, CandidateResonance, EventCandidate, EventIntegrand,
    EventPart, LeadingOrder, LABEL_DRAWS,
};
use crate::nlo::fks::integrand::{
    DrawnBorn, FksChannel, FksIntegrand, Scales, Weigher, EMISSION_NDIM,
};
use crate::nlo::fks::map::Kinematics;
use crate::nlo::fks::point::{BornDrawn, BornTerm, SectorDrawn, Term};
use crate::nlo::fxfx::cluster::FxfxError;
use crate::nlo::fxfx::weights::{
    subtract_first_order, Clustered, MergedStart, PointReweighting, Reweighting, Role,
};
use crate::nlo::integrand::observable::FinalStateBuffer;
use crate::nlo::integrand::process::VirtualPoints;
use crate::sampler::CoordRole;
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;

type Momentum = LorentzVector<f64>;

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

/// What the points of one Born need besides its amplitudes.
struct BornEvents {
    /// Its sectors by the leg their emission comes from.
    groups: Vec<Vec<usize>>,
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
    /// The sum of its contributions, GeV⁻².
    pub weight: f64,
    /// Of its event; `None` where the draw has none.
    pub event: Option<Kinematics>,
}

/// A point of one part.
#[derive(Clone, Debug, Default)]
pub struct MatchedWeights {
    /// Of the terms on Born kinematics, GeV⁻²; zero for H.
    pub born: f64,
    pub leading_order: LeadingOrder,
    pub sectors: Vec<SectorWeight>,
}

impl MatchedWeights {
    /// The signed weight of the point.
    pub fn sum(&self) -> f64 {
        self.born + self.sectors.iter().map(|s| s.weight).sum::<f64>()
    }

    /// The sector whose starting scale an S event takes, at the uniform `draw`: by the
    /// modulus of what each adds to the Born terms (`driver_mintMC.f`, "MC over the
    /// showerscales"). `None` where none adds anything.
    pub fn sector_of_scale(&self, draw: f64) -> Option<&SectorWeight> {
        let weights: Vec<f64> = self.sectors.iter().map(|s| s.weight).collect();
        signed_pick(&weights, draw).map(|pick| &self.sectors[pick.index])
    }
}

#[derive(Default)]
struct Scratch {
    matched: MatchedScratch,
    at_born: FinalStateBuffer,
    at_event: FinalStateBuffer,
    contributions: Vec<MatchedContribution>,
    weights: Vec<f64>,
}

/// S and H events of one Born multiplicity.
pub struct MatchedIntegrand<'a> {
    fks: FksIntegrand<'a>,
    point: MatchedPoint,
    /// Per Born of the process.
    borns: Vec<BornEvents>,
    born_multiplicity: u32,
    born_spread: BornSpread,
    folding: Folding,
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
            groups: groups(born),
            resonances,
            masses: particles.map(|&id| evaluated.mass(id)).collect(),
        })
    }
}

impl<'a> MatchedIntegrand<'a> {
    /// Over the Borns, beams, scales, densities and cuts of `fks`, one channel of each
    /// kind for each of its channels. Of its [settings](crate::nlo::fks::integrand::Settings)
    /// the choice of sectors, the draw of emissions from a beam and the share of the virtual are not read.
    ///
    /// # Panics
    ///
    /// On a [folded](crate::nlo::fks::point::FksProcess::folded) process, whose
    /// contributions stand for several flavours: an event has one.
    pub fn new(fks: FksIntegrand<'a>, settings: MatchedSettings) -> Result<Self, LhefError> {
        let process = fks.process().process();
        assert!(process.borns().iter().all(|born| born.copies().len() == 1));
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
        Ok(Self {
            point,
            borns,
            born_multiplicity: process.borns()[0].outgoing_partons() as u32,
            born_spread: settings.born_spread,
            folding: settings.folding,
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

    /// The weights at the point `u` of a channel, without folding; the last coordinate, which picks among
    /// them, is not read.
    pub fn weights(&self, channel: usize, u: &[f64]) -> MatchedWeights {
        let (kind, channel) = self.channel(channel);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        self.evaluate(
            kind,
            channel,
            u,
            &self.fks.draw_born(channel, u),
            &mut SameBorn::default(),
            scratch,
            true,
        )
    }

    /// `keep` says whether the events' kinematics are returned. `same` is what earlier
    /// calls with the same Born left.
    #[allow(clippy::too_many_arguments)]
    fn evaluate(
        &self,
        kind: EventKind,
        channel: &FksChannel,
        u: &[f64],
        drawn: &DrawnBorn,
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
            weights,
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
        let mut weigh = |c: &MatchedContribution, at_event: Option<Scales>, h| {
            let term = c.contribution.term;
            let (scales, sudakov) = match (merging, term, at_event) {
                (Some(_), ..) => PointReweighting { s, h }.of(Role::from(c)),
                (None, Term::Event, Some(scales)) => (scales, 1.0),
                _ => (scale_choice.scales(term, &at_born), 1.0),
            };
            sudakov * weigher.weight(fks, &c.contribution, scales, q2)
        };

        let ndim = fks.born_ndim(channel);
        let [r_xi, r_y, r_phi, pick] = [0, 1, 2, 3].map(|n| u[ndim + n]);
        if let (EventKind::S, Some(value)) = (kind, value) {
            let (terms, has_virtual) = same.terms.get_or_insert_with(|| {
                contributions.clear();
                let has_virtual = self.point.born_terms(
                    process,
                    &born,
                    value,
                    parameters,
                    q2,
                    matched,
                    contributions,
                );
                if let Some(s) = &s {
                    let born_terms = contributions.iter_mut().map(|c| &mut c.contribution);
                    subtract_first_order(born_terms, &s.sudakov);
                }
                let weighed = contributions
                    .iter()
                    .map(|c| (weigh(c, None, None), c.contribution.term == Term::Born));
                (weighed.collect(), has_virtual)
            });
            let spread = match self.born_spread {
                BornSpread::LikeEmission => 4.0 * r_xi * r_y,
                BornSpread::Flat => 1.0,
            };
            for &(weight, is_leading) in terms.iter() {
                let weight = spread * weight;
                out.born += weight;
                if is_leading {
                    out.leading_order = LeadingOrder::new(weight, *has_virtual);
                }
            }
        }

        let cut = fks.settings().technical_cut;
        if r_xi * r_xi < cut || r_y * r_y < cut {
            return out;
        }
        let groups = &self.borns[channel.born].groups;
        let Some(group) =
            groups.get(((pick * groups.len() as f64) as usize).min(groups.len().max(1) - 1))
        else {
            return out;
        };
        for &sector in group {
            let sector_drawn = SectorDrawn {
                sector,
                probability: 1.0 / groups.len() as f64,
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
            weights.clear();
            weights.extend(contributions.iter().map(|c| weigh(c, event_scales, h)));
            out.sectors.push(SectorWeight {
                sector,
                shower,
                weight: weights.iter().sum(),
                event: kinematics.event.filter(|_| keep),
            });
        }
        out
    }

    /// The one-loop amplitudes evaluated so far, of which those without a value count as
    /// zero.
    pub fn virtual_points(&self) -> VirtualPoints {
        self.fks.process().virtual_points()
    }
}

impl ChannelIntegrand for MatchedIntegrand<'_> {
    fn channel_count(&self) -> usize {
        2 * self.fks.channels().len()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.fks.born_ndim(self.channel(channel).1) + EMISSION_NDIM
    }

    /// The draw that picks what an event shows.
    fn scale_draw_ndim(&self) -> usize {
        1
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.fks
            .coordinate_roles(channel % self.fks.channels().len())
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        self.value_and_leading_order(channel, u).0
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

    fn value_and_leading_order(&self, channel: usize, u: &[f64]) -> (f64, LeadingOrder) {
        let (kind, channel) = self.channel(channel);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let drawn = self.fks.draw_born(channel, u);
        let weights = self.fold(kind, channel, u, &drawn, scratch, false);
        let pick = signed_pick(&weights.picked_from(kind), u[u.len() - 1]);
        (pick.map_or(0.0, |pick| pick.value), weights.leading_order())
    }

    fn candidate(
        &self,
        channel: usize,
        u: &[f64],
        labels: &[f64; LABEL_DRAWS],
    ) -> Result<EventCandidate, CandidateError> {
        let failed = |why: String| CandidateError::Integrand(why);
        let (kind, channel) = self.channel(channel);
        let drawn = self.fks.draw_born(channel, u);
        let scratch = &mut *self.scratch.get_or_default().borrow_mut();
        let weights = self.fold(kind, channel, u, &drawn, scratch, true);
        let pick = signed_pick(&weights.picked_from(kind), u[u.len() - 1])
            .ok_or_else(|| failed("the point has no weight".to_string()))?;
        let weights = weights.point_of_scale(labels[POINT_OF_START]);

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
                let scale = match weights.sector_of_scale(labels[SECTOR_OF_START]) {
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
                let picked = &weights.sectors[pick.index];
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
                pdg: pdg[leg] as i32,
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

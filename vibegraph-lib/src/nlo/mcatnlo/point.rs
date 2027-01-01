//! One point of a matched cross section, as a list of labelled contributions to S events
//! and to H events.
//!
//! [`MatchedPoint`] adds the shower's counterterm to an [FKS point](crate::nlo::fks::point).
//! With `R` the event, `C_S`, `C_C`, `C_SC` the FKS limits with their
//! [bare prefactors](Subtraction::bare_prefactors), `MC_c` the counterterm of colour
//! partner `c`, and the [modulations](super::modulation) `Π`, `G_s`, `G_c`,
//!
//! ```text
//! H = Π R − Σ_c MC_c − w_s C_S − w_c (C_C − C_SC)
//! S = (1−Π) R + Σ_c MC_c + w_s C_S + w_c (C_C − C_SC)
//!     + Born, virtual, integrated terms, FKS counter-events and remnants
//! w_s = (1−G_s) Π,   w_c = (1−G_c)(1−G_s) Π
//! ```
//!
//! so S + H is the FKS point whatever the counterterm, the modulations and the starting
//! scales are. Nothing here is summed: each contribution names the kind of event it is
//! in, the configuration its scales are taken from ([`Contribution::term`]), and its
//! densities.
//!
//! * Where the Born fails the cuts there is no S event and no counterterm, and the whole
//!   real is in H (`Π = 1`).
//! * Where the event fails them and the Born passes, the real is gone and the
//!   counterterm stays in both.
//! * Radiation harder than the Born's softest jet has no counterterm, except at a
//!   [Born-level](super::start::BornLevel) start; `Π`, `G_s` and `G_c` still act.
//! * The counterterm's densities are those of the shower's own kinematics: the Born's
//!   momentum fractions, that of a radiating incoming parton over `z`. Above one it is
//!   left out.

use std::sync::Arc;

use super::colour::{
    azimuthal_born, final_emission_direction, initial_emission_direction, BornColour,
};
use super::kernel::{final_state, initial_state};
use super::modulation::{no_emission, starting_scale_damping, CornerParameters};
use super::scale::{EventKind, ScaleRange};
use super::shower::{is_reachable, EmissionBounds, Emitter, Radiation};
use super::start::{ShowerStart, StartPoint, StartingScales};
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::fks::limits::{Splitting, Subtraction};
use crate::nlo::fks::map::{Kinematics, PointKinematics};
use crate::nlo::fks::point::{
    constant, measures, BornDrawn, BornValue, BoundFks, Contribution, CounterEvents, FksScratch,
    SectorDrawn, Term, VirtualSample,
};

/// The coupling at `g_s = 1`, which matrix elements are bound at.
const ALPHA_S_AT_UNIT_COUPLING: f64 = 0.25 / std::f64::consts::PI;

/// The functions that shape the counterterm. S + H does not depend on them.
#[derive(Clone, Copy, Debug)]
pub struct Modulations {
    /// `G_s`, `G_c` and `G_a`.
    pub corners: CornerParameters,
    /// `Π` as a function of the hardness.
    pub no_emission: fn(f64) -> f64,
    /// `D` as a function of the hardness and the range of the starting scale.
    pub damping: fn(f64, &ScaleRange) -> f64,
}

/// aMC@NLO's.
impl Default for Modulations {
    fn default() -> Self {
        Self {
            corners: CornerParameters::default(),
            no_emission,
            damping: starting_scale_damping,
        }
    }
}

/// What a contribution is, besides the FKS term it is or is evaluated like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A term of the FKS point; of the event, its share.
    FixedOrder,
    /// The shower's counterterm of the colour partner at this leg of the Born. Its
    /// configuration is the event's.
    MonteCarlo { partner: usize },
    /// The FKS limit that replaces the counterterm near a corner.
    Limit,
}

/// One term of a matched point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchedContribution {
    /// The event it is part of.
    pub event: EventKind,
    pub part: Part,
    /// Its configuration, densities and coefficients. The scales are those of
    /// [`Contribution::term`], also where that is the real event and
    /// [`event`](Self::event) is S.
    pub contribution: Contribution,
}

/// What became of the shower's counterterm of a sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counterterm {
    /// The draw has no real event.
    NoEvent,
    /// The Born fails the cuts.
    NoBorn,
    /// The radiation is harder than the Born's softest jet.
    Vetoed,
    /// No colour partner radiates here, whatever `Π` is.
    Vanished,
    Present,
}

/// What decides where the shower of an event of this sector starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorShower {
    pub start: ShowerStart,
    /// Of the emission, in the shower's variable; 0 without one.
    pub hardness: f64,
    pub counterterm: Counterterm,
}

impl SectorShower {
    /// The scale written to an event, at the uniform `draw`.
    ///
    /// One draw serves the S and the H event of a point, except where the Born fails
    /// the cuts, where each has its own. At a [Born-level](super::start::BornLevel) start
    /// the scale of an S event depends on nothing else of the emission.
    pub fn written(&self, kind: EventKind, draw: f64) -> f64 {
        let ShowerStart {
            range,
            scales,
            born_level,
        } = &self.start;
        if *born_level && kind == EventKind::S {
            return scales.written(kind, range, range.draw(draw));
        }
        match self.counterterm {
            // The counterterm is there, the scale of the H event as if it were not.
            Counterterm::Vanished | Counterterm::Present if scales.radiation_is_hardest() => {
                scales.written_without_draw(kind)
            }
            Counterterm::NoEvent | Counterterm::Vetoed => scales.written_without_draw(kind),
            Counterterm::Vanished => scales.written(kind, range, range.max),
            Counterterm::NoBorn | Counterterm::Present => scales.written(
                kind,
                range,
                range.emission_scale(range.draw(draw), self.hardness),
            ),
        }
    }

    /// The same for the terms on Born kinematics alone, for which no counterterm is
    /// asked.
    pub fn written_for_born(&self, draw: f64) -> f64 {
        match self.counterterm {
            Counterterm::NoEvent => self.written(EventKind::S, draw),
            _ => Self {
                counterterm: Counterterm::NoBorn,
                ..*self
            }
            .written(EventKind::S, draw),
        }
    }
}

/// The Born at a configuration with the shares of its leading colour flows.
#[derive(Clone, Debug)]
pub struct MatchedBorn {
    pub value: BornValue,
    /// Per flow of the evaluator; see [`BornColour::flow_shares`].
    pub shares: Vec<f64>,
}

/// Reusable workspace of a [`MatchedPoint`].
#[derive(Debug, Default)]
pub struct MatchedScratch {
    pub fks: FksScratch,
    jamp2: Vec<f64>,
    parts: Vec<Contribution>,
}

/// Which kinds of event a caller wants the contributions of. What only the other needs
/// is not evaluated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Both,
    Only(EventKind),
}

impl Wanted {
    pub fn includes(self, kind: EventKind) -> bool {
        match self {
            Self::Both => true,
            Self::Only(one) => one == kind,
        }
    }
}

/// An FKS process with what the shower's counterterm takes.
pub struct MatchedPoint {
    /// Per Born of the process.
    colours: Vec<BornColour>,
    modulations: Modulations,
    start: Arc<dyn StartingScales>,
}

impl MatchedPoint {
    pub fn new(
        process: &BoundFks,
        modulations: Modulations,
        start: Arc<dyn StartingScales>,
    ) -> Self {
        let borns = process.process().borns();
        Self {
            colours: borns
                .iter()
                .map(|b| BornColour::new(b.correlated().evaluator()))
                .collect(),
            modulations,
            start,
        }
    }

    /// The colour flows of a Born and their partners.
    pub fn colour(&self, born: usize) -> &BornColour {
        &self.colours[born]
    }

    /// The Born matrix element with its colour flows, which every contribution but the
    /// real one takes.
    pub fn born(
        &self,
        process: &BoundFks,
        born: &BornDrawn,
        scratch: &mut MatchedScratch,
    ) -> MatchedBorn {
        let value = process.born_value(born, &mut scratch.fks);
        process.born_jamp2(born, &mut scratch.fks, &mut scratch.jamp2);
        let mut shares = vec![0.0; scratch.jamp2.len()];
        self.colours[born.born].flow_shares(&scratch.jamp2, &mut shares);
        MatchedBorn { value, shares }
    }

    /// The terms on Born kinematics, all of them in S, with the virtual as `sample` says.
    /// Returns whether it had a value, or was not asked for.
    #[allow(clippy::too_many_arguments)]
    pub fn born_terms(
        &self,
        process: &BoundFks,
        born: &BornDrawn,
        value: &MatchedBorn,
        parameters: &Subtraction,
        q2: f64,
        sample: VirtualSample,
        scratch: &mut MatchedScratch,
        out: &mut Vec<MatchedContribution>,
    ) -> bool {
        scratch.parts.clear();
        let has_virtual = process.born_terms_sampled(
            born,
            &value.value,
            parameters,
            q2,
            sample,
            &mut scratch.parts,
        );
        out.extend(scratch.parts.drain(..).map(fixed_order_in_s));
        has_virtual
    }

    /// What decides the shower's start in a sector, without its counterterm: as if
    /// [`Counterterm::NoBorn`], or [`Counterterm::NoEvent`].
    pub fn shower(
        &self,
        process: &BoundFks,
        born: &BornDrawn,
        sector: usize,
        event: Option<&Kinematics>,
    ) -> SectorShower {
        let term = &process.process().borns()[born.born];
        let start = self.start.start(&StartPoint {
            born: term,
            momenta: born.momenta,
            sector: term.sectors()[sector].sector(),
            event: event.map(|event| &event.real),
        });
        match event {
            None => SectorShower {
                start,
                hardness: 0.0,
                counterterm: Counterterm::NoEvent,
            },
            Some(event) => {
                let splitting = term.sectors()[sector].splitting();
                let mother = term.sectors()[sector].sector().j;
                let emitter = emitter(splitting, born, mother);
                SectorShower {
                    start,
                    hardness: emitter.variables(&radiation(event)).hardness(),
                    counterterm: Counterterm::NoBorn,
                }
            }
        }
    }

    /// The terms of one sector, in S and in H.
    ///
    /// `value` is [`born`](Self::born) at the same Born, `None` where that fails the
    /// cuts; `event_passes` says whether the event does not. A contribution that is
    /// identically zero is left out.
    #[allow(clippy::too_many_arguments)]
    pub fn sector_terms(
        &self,
        process: &BoundFks,
        born: &BornDrawn,
        value: Option<&MatchedBorn>,
        drawn: &SectorDrawn,
        kinematics: &PointKinematics,
        event_passes: bool,
        wanted: Wanted,
        parameters: &Subtraction,
        q2: f64,
        scratch: &mut MatchedScratch,
        out: &mut Vec<MatchedContribution>,
    ) -> SectorShower {
        let mut shower = self.shower(process, born, drawn.sector, kinematics.event.as_ref());
        let Some(event) = &kinematics.event else {
            return shower;
        };
        let term = &process.process().borns()[born.born].sectors()[drawn.sector];
        let common = born.measure / drawn.probability;
        let measures = measures(kinematics, event.emission.one_minus_y, common);
        let bare = Subtraction::bare_prefactors(&measures);
        let (in_s, in_h) = (wanted.includes(EventKind::S), wanted.includes(EventKind::H));

        let radiation = radiation(event);
        let pi = match value {
            Some(_) => (self.modulations.no_emission)(shower.hardness),
            None => 1.0,
        };
        let of_real = [(EventKind::H, pi), (EventKind::S, 1.0 - pi)];
        if event_passes
            && of_real
                .iter()
                .any(|&(kind, w)| wanted.includes(kind) && w != 0.0)
        {
            let real = bare.real * process.event_value(born, drawn, event, &mut scratch.fks);
            for (kind, share) in of_real {
                if wanted.includes(kind) && share != 0.0 {
                    let coefficient = constant(share * real);
                    out.push(MatchedContribution {
                        event: kind,
                        part: Part::FixedOrder,
                        contribution: process.emission(
                            Term::Event,
                            born.born,
                            drawn.sector,
                            event,
                            coefficient,
                        ),
                    });
                }
            }
        }
        let Some(value) = value else {
            return shower;
        };

        shower.counterterm = if shower.start.vetoes_counterterm() {
            Counterterm::Vetoed
        } else {
            let weights = self.partners(process, born, value, drawn, event, &shower, scratch);
            // Of the kernels without `Π`, which leaves the starting scale as it is.
            let sum: f64 = weights.iter().map(|(_, w)| w).sum();
            let mut fractions = born.fractions;
            if let Splitting::Initial(_) = term.splitting() {
                fractions[term.sector().j] /= radiation.x();
            }
            let of_mc = [(EventKind::S, 1.0), (EventKind::H, -1.0)];
            for (partner, weight) in weights.iter().map(|&(p, w)| (p, pi * w)) {
                if weight == 0.0 || fractions.iter().any(|&x| x > 1.0) {
                    continue;
                }
                for (kind, sign) in of_mc.into_iter().filter(|(k, _)| wanted.includes(*k)) {
                    let coefficient = constant(sign * bare.real * weight);
                    let contribution =
                        process.emission(Term::Event, born.born, drawn.sector, event, coefficient);
                    out.push(MatchedContribution {
                        event: kind,
                        part: Part::MonteCarlo { partner },
                        contribution: Contribution {
                            fractions,
                            ..contribution
                        },
                    });
                }
            }
            if sum > 0.0 {
                Counterterm::Present
            } else {
                Counterterm::Vanished
            }
        };

        let corners = self.modulations.corners.at(
            radiation.x(),
            radiation.y(),
            term.splitting().emits_a_gluon(),
        );
        let near_soft = (1.0 - corners.soft) * pi;
        let near_both = (1.0 - corners.collinear) * near_soft;
        let f = parameters.prefactors(term.splitting(), &measures);
        let active = |factor: f64, weight: f64| (in_s && factor != 0.0) || weight != 0.0;
        let limits = process.sector_limits(
            born,
            &value.value,
            drawn,
            kinematics,
            CounterEvents {
                soft: active(f.soft, near_soft),
                collinear: active(f.collinear, near_both),
                soft_collinear: active(f.soft_collinear, near_both),
            },
            &mut scratch.fks,
        );
        if in_s {
            scratch.parts.clear();
            process.counter_terms(
                &value.value,
                drawn,
                born.born,
                kinematics,
                &limits,
                &measures,
                &f,
                parameters,
                q2,
                &mut scratch.parts,
            );
            out.extend(scratch.parts.drain(..).map(fixed_order_in_s));
        }
        let replaced = [
            (
                Term::Soft,
                &kinematics.soft,
                limits.soft,
                near_soft * bare.soft,
            ),
            (
                Term::Collinear,
                &kinematics.collinear,
                limits.collinear,
                near_both * bare.collinear,
            ),
            (
                Term::SoftCollinear,
                &kinematics.soft_collinear,
                limits.soft_collinear,
                -near_both * bare.soft_collinear,
            ),
        ];
        for (kind, at, limit, factor) in replaced {
            let (Some(at), Some(limit)) = (at, limit) else {
                continue;
            };
            if factor == 0.0 {
                continue;
            }
            for (event, sign, _) in [(EventKind::S, 1.0, in_s), (EventKind::H, -1.0, in_h)]
                .into_iter()
                .filter(|(_, _, wanted)| *wanted)
            {
                let coefficient = constant(sign * factor * limit);
                out.push(MatchedContribution {
                    event,
                    part: Part::Limit,
                    contribution: process.emission(kind, born.born, drawn.sector, at, coefficient),
                });
            }
        }
        shower
    }

    /// `ξ²(1−y)|M|²_MC` of each colour partner that the shower can radiate with here, at
    /// `g_s = 1`, without `Π`, and with the averages and symmetry factors of the
    /// counter-events.
    #[allow(clippy::too_many_arguments)]
    fn partners(
        &self,
        process: &BoundFks,
        born: &BornDrawn,
        value: &MatchedBorn,
        drawn: &SectorDrawn,
        event: &Kinematics,
        shower: &SectorShower,
        scratch: &mut MatchedScratch,
    ) -> Vec<(usize, f64)> {
        let damping = (self.modulations.damping)(shower.hardness, &shower.start.range);
        if damping == 0.0 {
            return Vec::new();
        }
        let term = &process.process().borns()[born.born].sectors()[drawn.sector];
        let father = term.sector().j;
        let emitter = emitter(term.splitting(), born, father);
        let radiation = radiation(event);
        let variables = emitter.variables(&radiation);
        let live: Vec<_> = self.colours[born.born]
            .partners(father)
            .iter()
            .filter(|partner| {
                let bounds = EmissionBounds {
                    scale_max: shower.start.range.max,
                    s_event: shower.start.scales.s_event,
                    born_dipole_m2: 2.0
                        * massless_dot(&born.momenta[father], &born.momenta[partner.leg]),
                };
                is_reachable(emitter, radiation.s, &variables, &bounds)
            })
            .collect();
        if live.is_empty() {
            return Vec::new();
        }
        let corners = self.modulations.corners.at(
            radiation.x(),
            radiation.y(),
            term.splitting().emits_a_gluon(),
        );
        let kernel = match (term.splitting(), emitter) {
            (Splitting::Initial(kind), _) => {
                initial_state(kind, &radiation, ALPHA_S_AT_UNIT_COUPLING)
            }
            (Splitting::Final(kind), Emitter::Final { recoil_m2 }) => {
                final_state(kind, recoil_m2, &radiation, ALPHA_S_AT_UNIT_COUPLING)
            }
            (Splitting::Final(_), Emitter::Initial) => unreachable!("an outgoing emitter"),
        };
        let real = &event.real.momenta;
        let azimuthal = corners.azimuthal * kernel.azimuthal;
        let along = (corners.soft * azimuthal != 0.0)
            .then(|| {
                let radiated = &real[term.sector().i()];
                let direction = match emitter {
                    Emitter::Initial => initial_emission_direction(radiated),
                    Emitter::Final { .. } => {
                        final_emission_direction(radiated, &real[father], &born.momenta[father])
                    }
                };
                process.born_along(
                    born,
                    &value.value,
                    drawn.sector,
                    &direction,
                    &mut scratch.fks,
                )
            })
            .flatten();
        let b = value.value.born();
        let sum =
            kernel.average * b + along.map_or(0.0, |along| azimuthal * azimuthal_born(b, along));
        // The damping of a pair of outgoing gluons, which each of them radiates.
        let ordering = term.function().collinear(real);
        let common = damping * corners.soft * ordering * term.counter_factor() * sum;
        live.into_iter()
            .map(|partner| (partner.leg, partner.weight(&value.shares) * common))
            .collect()
    }
}

fn fixed_order_in_s(contribution: Contribution) -> MatchedContribution {
    MatchedContribution {
        event: EventKind::S,
        part: Part::FixedOrder,
        contribution,
    }
}

fn radiation(event: &Kinematics) -> Radiation {
    Radiation {
        s: event.real.s_hat,
        xi: event.emission.xi,
        one_minus_y: event.emission.one_minus_y,
    }
}

/// `father` as the shower's emitter. The system it recoils against has the same mass at
/// the event and at the Born.
fn emitter(splitting: Splitting, born: &BornDrawn, father: usize) -> Emitter {
    if splitting.is_initial() {
        return Emitter::Initial;
    }
    let rest = born.momenta[0] + born.momenta[1] + born.momenta[father] * -1.0;
    Emitter::Final {
        recoil_m2: rest.m2().max(0.0),
    }
}

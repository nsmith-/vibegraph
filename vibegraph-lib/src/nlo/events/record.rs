//! An [`EventCandidate`] as a Les Houches record.

use super::{CandidateLeg, EventCandidate, EventPart};
use crate::lhef::build::pt_clust_scales;
use crate::lhef::record::{
    LheEvent, LheParticle, SPIN_UNKNOWN, STATUS_INCOMING, STATUS_INTERMEDIATE, STATUS_OUTGOING,
};
use crate::nlo::fxfx::scales::Matching;

/// How far below `SCALUP` an unmatched parton's scale is written, in GeV. A shower
/// takes a parton for matched when the two agree in units of an MeV.
const UNMATCHED_BELOW: f64 = 0.001;

/// Relative to the event's energy, how far a candidate's momenta may miss
/// conservation, and its legs their mass shells. Far above the rounding of a boost
/// and far below what a shower rejects (Pythia's `Check:epTolErr`, 1e-4).
const MOMENTUM_TOLERANCE: f64 = 1e-7;

/// Why a point's event cannot be written.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum CandidateError {
    /// The integrand could not make an event of a point it gave a weight.
    #[error("{0}")]
    Integrand(String),
    #[error("SCALUP = {0}, which is not a scale a shower can start from")]
    Scale(f64),
    #[error(
        "component {component} of the momenta sums to {incoming} incoming and {outgoing} outgoing"
    )]
    Momentum {
        component: usize,
        incoming: f64,
        outgoing: f64,
    },
    #[error("leg {leg} (PDG {pdg}) has p² = {square} against a mass of {mass}")]
    OffShell {
        leg: usize,
        pdg: i32,
        square: f64,
        mass: f64,
    },
    #[error("leg {leg} (PDG {pdg}) carries the colour lines {color:?}, which its colour charge does not")]
    ColorCharge {
        leg: usize,
        pdg: i32,
        color: [i32; 2],
    },
    #[error("colour line {0} does not run from one leg to one other")]
    ColorLine(i32),
    #[error("resonance {0} has a daughter that is not an outgoing leg of its own")]
    Resonance(i32),
    #[error(
        "a merged event says for {given} of its {legs} outgoing legs whether they are matched"
    )]
    Matching { given: usize, legs: usize },
}

/// Which of the two colour slots the particle fills, for the coloured particles
/// of the Standard Model; `None` for any other.
fn colour_slots(pdg: i32) -> Option<[bool; 2]> {
    match pdg {
        1..=6 => Some([true, false]),
        -6..=-1 => Some([false, true]),
        21 => Some([true, true]),
        11..=16 | -16..=-11 | 22 | 23 | 24 | -24 | 25 => Some([false, false]),
        _ => None,
    }
}

impl EventCandidate {
    fn legs(&self) -> impl Iterator<Item = &CandidateLeg> {
        self.incoming.iter().chain(&self.outgoing)
    }

    fn check(&self) -> Result<(), CandidateError> {
        if !(self.scale > UNMATCHED_BELOW && self.scale.is_finite()) {
            return Err(CandidateError::Scale(self.scale));
        }
        let total =
            |legs: &[CandidateLeg], c: usize| -> f64 { legs.iter().map(|l| l.momentum[c]).sum() };
        let energy = total(&self.incoming, 0);
        for component in 0..4 {
            let incoming = total(&self.incoming, component);
            let outgoing = total(&self.outgoing, component);
            // Written so that a NaN fails.
            if !((incoming - outgoing).abs() <= MOMENTUM_TOLERANCE * energy) {
                return Err(CandidateError::Momentum {
                    component,
                    incoming,
                    outgoing,
                });
            }
        }
        for (leg, l) in self.legs().enumerate() {
            let [e, x, y, z] = l.momentum;
            let square = e * e - x * x - y * y - z * z;
            if !((square - l.mass * l.mass).abs() <= MOMENTUM_TOLERANCE * e * e) {
                return Err(CandidateError::OffShell {
                    leg,
                    pdg: l.pdg,
                    square,
                    mass: l.mass,
                });
            }
            if colour_slots(l.pdg).is_some_and(|slots| slots != l.color.map(|c| c != 0)) {
                return Err(CandidateError::ColorCharge {
                    leg,
                    pdg: l.pdg,
                    color: l.color,
                });
            }
        }
        // A line starts on an incoming colour or an outgoing anticolour and ends on
        // an incoming anticolour or an outgoing colour.
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        for l in &self.incoming {
            starts.push(l.color[0]);
            ends.push(l.color[1]);
        }
        for l in &self.outgoing {
            starts.push(l.color[1]);
            ends.push(l.color[0]);
        }
        for tags in [&mut starts, &mut ends] {
            tags.retain(|&t| t != 0);
            tags.sort_unstable();
        }
        let repeated = |tags: &[i32]| tags.windows(2).find(|w| w[0] == w[1]).map(|w| w[0]);
        let unpaired = starts
            .iter()
            .find(|t| !ends.contains(t))
            .or_else(|| ends.iter().find(|t| !starts.contains(t)));
        match repeated(&starts)
            .or_else(|| repeated(&ends))
            .or(unpaired.copied())
        {
            Some(tag) => Err(CandidateError::ColorLine(tag)),
            None => Ok(()),
        }
    }

    /// The event's record, with `XWGTUP` left at zero for the weight strategy to
    /// set. In a merged sample it carries `part`'s Born multiplicity and a scale
    /// for every outgoing leg; in an unmerged one neither, since a shower takes
    /// either as the sign of a merged sample.
    pub(crate) fn record(
        &self,
        part: &EventPart,
        merged: bool,
    ) -> Result<LheEvent, CandidateError> {
        self.check()?;
        let leg = |l: &CandidateLeg, status: i32, mothers: [i32; 2]| LheParticle {
            pdg: l.pdg,
            status,
            mothers,
            color: l.color,
            momentum: l.momentum,
            mass: l.mass,
            lifetime: 0.0,
            spin: SPIN_UNKNOWN,
        };
        let mut mothers = vec![[1, 2]; self.outgoing.len()];
        let mut resonances = Vec::new();
        for (k, r) in self.resonances.iter().enumerate() {
            let position = (self.incoming.len() + k + 1) as i32;
            let mut momentum = [0.0; 4];
            for &d in &r.daughters {
                let slot = mothers
                    .get_mut(d)
                    .filter(|m| **m == [1, 2])
                    .ok_or(CandidateError::Resonance(r.pdg))?;
                *slot = [position; 2];
                for (sum, p) in momentum.iter_mut().zip(self.outgoing[d].momentum) {
                    *sum += p;
                }
            }
            let [e, x, y, z] = momentum;
            let square = e * e - x * x - y * y - z * z;
            if r.daughters.is_empty() || !(square > 0.0) {
                return Err(CandidateError::Resonance(r.pdg));
            }
            resonances.push(LheParticle {
                pdg: r.pdg,
                status: STATUS_INTERMEDIATE,
                mothers: [1, 2],
                color: [0, 0],
                momentum,
                mass: square.sqrt(),
                lifetime: 0.0,
                spin: SPIN_UNKNOWN,
            });
        }
        let mut particles: Vec<LheParticle> = self
            .incoming
            .iter()
            .map(|l| leg(l, STATUS_INCOMING, [0, 0]))
            .collect();
        particles.extend(resonances);
        particles.extend(
            self.outgoing
                .iter()
                .zip(mothers)
                .map(|(l, m)| leg(l, STATUS_OUTGOING, m)),
        );
        let mut event = LheEvent {
            attributes: Vec::new(),
            process_id: part.process_id(merged),
            weight: 0.0,
            scale: self.scale,
            alpha_qed: self.alpha_qed,
            alpha_qcd: self.alpha_qcd,
            particles,
            trailer: Vec::new(),
            source: None,
        };
        if merged {
            if self.matching.len() != self.outgoing.len() {
                return Err(CandidateError::Matching {
                    given: self.matching.len(),
                    legs: self.outgoing.len(),
                });
            }
            event.attributes = vec![
                ("npLO".to_string(), "-1".to_string()),
                ("npNLO".to_string(), part.born_multiplicity.to_string()),
            ];
            let scales: Vec<f64> = self
                .matching
                .iter()
                .map(|m| match m {
                    Matching::Colourless | Matching::Matched => self.scale,
                    Matching::Unmatched => self.scale - UNMATCHED_BELOW,
                })
                .collect();
            let line = pt_clust_scales(&event, &scales);
            event.trailer.push(line);
        }
        Ok(event)
    }
}

#[cfg(test)]
mod tests {
    use super::super::CandidateResonance;
    use super::*;
    use crate::nlo::mcatnlo::scale::EventKind;

    const PART: EventPart = EventPart {
        kind: EventKind::H,
        born_multiplicity: 0,
        channels: 1,
    };

    fn leg(pdg: i32, color: [i32; 2], momentum: [f64; 4]) -> CandidateLeg {
        CandidateLeg {
            pdg,
            color,
            momentum,
            mass: 0.0,
        }
    }

    /// `u ū → e⁻ e⁺ g` with every momentum in the transverse plane.
    fn candidate() -> EventCandidate {
        let (s, c) = (60.0_f64.to_radians()).sin_cos();
        let at = |x: f64, y: f64| [20.0, 20.0 * x, 20.0 * y, 0.0];
        EventCandidate {
            value: 1.0,
            incoming: [
                leg(2, [501, 0], [30.0, 0.0, 0.0, 30.0]),
                leg(-2, [0, 502], [30.0, 0.0, 0.0, -30.0]),
            ],
            outgoing: vec![
                leg(11, [0, 0], at(1.0, 0.0)),
                leg(-11, [0, 0], at(-c, s)),
                leg(21, [501, 502], at(-c, -s)),
            ],
            resonances: vec![CandidateResonance {
                pdg: 23,
                daughters: vec![0, 1],
            }],
            scale: 20.0,
            matching: Vec::new(),
            alpha_qed: 0.0075,
            alpha_qcd: 0.118,
        }
    }

    #[test]
    fn a_resonance_carries_its_daughters_momentum_and_is_their_mother() {
        let event = candidate().record(&PART, false).unwrap();
        let z = &event.particles[2];
        assert_eq!(
            (z.pdg, z.status, z.mothers),
            (23, STATUS_INTERMEDIATE, [1, 2])
        );
        // Two massless legs of 20 GeV at 120 degrees.
        assert!((z.mass - 20.0 * 3.0_f64.sqrt()).abs() < 1e-9, "{}", z.mass);
        let mothers: Vec<[i32; 2]> = event.particles[3..].iter().map(|p| p.mothers).collect();
        assert_eq!(mothers, [[3, 3], [3, 3], [1, 2]]);
        assert!(event.attributes.is_empty() && event.trailer.is_empty());
    }

    /// Each way a candidate can be no event is refused as itself. Blind to a colour
    /// flow that is consistent and not one of the process.
    #[test]
    fn a_candidate_that_is_no_event_is_refused_for_what_it_is() {
        let refusal = |change: &dyn Fn(&mut EventCandidate)| {
            let mut c = candidate();
            change(&mut c);
            c.record(&PART, false).unwrap_err()
        };
        use CandidateError as E;
        assert!(matches!(refusal(&|c| c.scale = f64::NAN), E::Scale(_)));
        assert!(matches!(refusal(&|c| c.scale = 0.0), E::Scale(_)));
        assert!(matches!(
            refusal(&|c| c.incoming[0].momentum = [30.1, 0.0, 0.0, 30.1]),
            E::Momentum { component: 0, .. }
        ));
        assert!(matches!(
            refusal(&|c| c.outgoing[2].momentum[1] = f64::NAN),
            E::Momentum { component: 1, .. }
        ));
        assert!(matches!(
            refusal(&|c| c.outgoing[0].mass = 1.0),
            E::OffShell { leg: 2, .. }
        ));
        // An antiquark's line in the colour slot.
        assert!(matches!(
            refusal(&|c| c.incoming[1].color = [502, 0]),
            E::ColorCharge { leg: 1, .. }
        ));
        // A gluon's two lines exchanged: each then runs between two like ends.
        assert!(matches!(
            refusal(&|c| c.outgoing[2].color = [502, 501]),
            E::ColorLine(_)
        ));
        assert!(matches!(
            refusal(&|c| c.outgoing[2].color = [501, 503]),
            E::ColorLine(_)
        ));
        for daughters in [vec![0, 0], vec![0, 7], vec![]] {
            assert!(matches!(
                refusal(&|c| c.resonances[0].daughters = daughters.clone()),
                E::Resonance(23)
            ));
        }
        assert_eq!(
            candidate().record(&PART, true).unwrap_err(),
            E::Matching { given: 0, legs: 3 }
        );
    }
}

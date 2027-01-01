//! Where the starting scales of a point's shower come from.
//!
//! The counterterm and the scale written to an event read the same two things of a
//! point: the [range](ScaleRange) the starting scale is drawn from and the
//! [scales](ShowerScales) the S and the H event may not exceed. A [`StartingScales`]
//! supplies both. [`FromKinematics`] is aMC@NLO's choice for a sample of one
//! multiplicity; a merged sample takes them from its clustering instead.

use super::scale::{reference_scale, ScaleRange, ShowerScales};
use crate::helas::repr::lorentz::LorentzVector;
use crate::jets::{Algorithm, JetDefinition};
use crate::nlo::fks::map::RealPoint;
use crate::nlo::fks::point::BornTerm;
use crate::nlo::fks::sectors::Sector;

type Momentum = LorentzVector<f64>;

/// A point as a [`StartingScales`] sees it. All momenta are in the partonic centre of
/// mass of the Born, those of the event too.
#[derive(Clone, Copy, Debug)]
pub struct StartPoint<'a> {
    pub born: &'a BornTerm,
    /// The Born's, incoming legs first.
    pub momenta: &'a [Momentum],
    pub sector: &'a Sector,
    /// `None` where the draw has no real event.
    pub event: Option<&'a RealPoint>,
}

/// The starting scales of a point before any draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowerStart {
    pub range: ScaleRange,
    pub scales: ShowerScales,
    /// Whether S events start at a scale of [the Born alone](BornLevel).
    pub born_level: bool,
}

impl ShowerStart {
    /// Whether the point has no counterterm because its radiation is harder than the
    /// Born's softest jet.
    pub fn vetoes_counterterm(&self) -> bool {
        !self.born_level && self.scales.radiation_is_hardest()
    }
}

/// A choice of starting scales, a function of the point alone.
///
/// It enters the counterterm, through the shower's dead zone and the veto on
/// [hard radiation](ShowerScales::radiation_is_hardest), as well as the scale written
/// to the event. The cross section does not depend on it.
pub trait StartingScales: Send + Sync {
    fn start(&self, point: &StartPoint) -> ShowerStart;
}

/// aMC@NLO's: the range from half the Born's summed transverse masses, the S and H
/// scales from the energies and the radiation's transverse momentum for a Born without
/// partons (`set_shower_scale_noshape`), and from exclusive `k_T` resolutions for one
/// with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FromKinematics {
    /// The hadronic `√S`, GeV.
    pub collider_energy: f64,
    /// The run card's `shower_scale_factor`.
    pub factor: f64,
}

impl FromKinematics {
    pub fn new(collider_energy: f64) -> Self {
        Self {
            collider_energy,
            factor: 1.0,
        }
    }
}

impl StartingScales for FromKinematics {
    fn start(&self, point: &StartPoint) -> ShowerStart {
        let StartPoint {
            born,
            momenta,
            event,
            ..
        } = *point;
        let range = ScaleRange::new(
            reference_scale(&momenta[2..]),
            self.factor,
            self.collider_energy,
        );
        let partons = |of: &[Momentum]| -> Vec<Momentum> {
            let coloured = |leg: &usize| born.partons().get(*leg).is_none_or(|p| p.is_some());
            (2..of.len()).filter(coloured).map(|leg| of[leg]).collect()
        };
        let scales = if born.outgoing_partons() == 0 {
            let energy = momenta[0].e() + momenta[1].e();
            let (real, pt) = event.map_or((energy, 0.0), |event| {
                let radiated = event.momenta[momenta.len()];
                (event.s_hat.sqrt(), radiated.px().hypot(radiated.py()))
            });
            ShowerScales::without_jets(energy, real, pt)
        } else {
            let at_born = resolutions(&partons(momenta));
            match event {
                Some(event) => {
                    ShowerScales::with_jets(&at_born, &resolutions(&partons(&event.momenta)))
                }
                None => {
                    let softest = at_born.iter().copied().fold(f64::INFINITY, f64::min);
                    ShowerScales {
                        s_event: softest,
                        h_event: softest,
                        h_reference: softest,
                        radiation: 0.0,
                    }
                }
            }
        };
        ShowerStart {
            range,
            scales,
            born_level: false,
        }
    }
}

/// The starting scales of another choice, with that of an S event a function of the Born
/// and a random number alone: the draw from the range, and at most
/// [`s_event`](ShowerScales::s_event).
///
/// aMC@NLO writes the upper end of the range instead where the radiation of the point is
/// so hard that it has no counterterm (`emsca` of `assign_emsca`, `set_shower_scale`). The
/// shower does not see that radiation. Its first emission off the Born has then not the
/// rate that the counterterm has taken out of the H events, and the spectrum of the
/// hardest emission is off by the order of `α_s` between the ends of the range; and an
/// average over radiation points changes what the shower is told. Here the fraction of S
/// events that start above a hardness is the counterterm's damping and dead zone, at every
/// Born.
///
/// For that the counterterm is not dropped where the radiation is
/// [harder](ShowerScales::radiation_is_hardest) than the Born's softest jet: the shower
/// does not know that veto. This moves cross section between S and H events, and with
/// merging, where the two have Sudakov factors of their own, changes their sum by a
/// relative order `α_s²`. The scales of H events stay as they are.
///
/// This departs from aMC@NLO as it is here the reference, at the relative order `α_s` of
/// the hardest emission. What it satisfies instead is the condition of Frederix and
/// Torrielli (arXiv:2611.06769, Eq. (11)) that nothing the shower is given with an S event
/// depends on the radiation. Of the former implementation that they describe (their
/// Section 3, aMC@NLO up to 3.8) it drops the two rules for the scale that break the
/// condition, (d) the scale where the counterterm vanishes and (e) the veto, and keeps the
/// others: the range from half the transverse masses with its floors, the draw with merging
/// too, and the scales of H events. Their new construction changes those as well; with
/// merging it starts S events at the lowest clustering scale without a draw.
///
/// The range and `s_event` of the choice within have to be functions of the Born alone,
/// as those of [`FromKinematics`] are, and with merging those of the clustered Born.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BornLevel<S>(pub S);

impl<S: StartingScales> StartingScales for BornLevel<S> {
    fn start(&self, point: &StartPoint) -> ShowerStart {
        ShowerStart {
            born_level: true,
            ..self.0.start(point)
        }
    }
}

/// `√d_{n+1,n}` for `n` from 0, one per parton.
fn resolutions(partons: &[Momentum]) -> Vec<f64> {
    let sequence = JetDefinition::new(Algorithm::Kt, 1.0)
        .expect("a positive radius")
        .cluster(partons);
    (0..partons.len())
        .map(|n| sequence.max_distance_to(n).sqrt())
        .collect()
}

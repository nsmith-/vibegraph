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
        ShowerStart { range, scales }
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

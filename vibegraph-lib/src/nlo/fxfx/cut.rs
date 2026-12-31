//! The merging cut on the matrix elements (`Template/NLO/SubProcesses/cuts.f`,
//! `passcuts_fxfx`, on the partons that `identify_QCD_partons` hands it).
//!
//! A configuration passes if
//!
//! * of its `n` partons that are to be matched to shower jets at least `n − 1` make a
//!   `kT` jet of radius 1 above `ptj`, and
//! * its lowest clustering scale is not below `ptj`.
//!
//! The Born of an S event is judged with the emission put back at zero momentum, so
//! that `n` counts one parton that can never be a jet and every parton of the Born has
//! to be one. The real event of an H event may have one that is not. An
//! [unmatched](Matching::Unmatched) quark is in neither count.
//!
//! The run card's `etaj` plays no part, and its `jetradius` and `jetalgo` are fixed to
//! the values above, as MadGraph sets them for this merging (`banner.py`).

use super::scales::{FxfxScales, Kinematics, Matching};
use crate::helas::repr::lorentz::LorentzVector;
use crate::jets::{transverse_momentum, Algorithm, JetDefinition};

/// The jet radius of the cut.
const RADIUS: f64 = 1.0;

/// The merging cut at one value of the run card's `ptj`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MergingCut {
    ptj: f64,
    definition: JetDefinition,
}

/// What [`MergingCut`] found at one configuration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutRecord {
    /// The partons to be matched, for S kinematics with the emission at zero momentum.
    pub partons: usize,
    /// The jets that the partons of non-zero momentum among them make above `ptj`.
    pub jets: usize,
    /// The lowest clustering scale, GeV.
    pub lowest_scale: f64,
    pub passes: bool,
}

impl MergingCut {
    /// `ptj` in GeV.
    pub fn new(ptj: f64) -> Self {
        let definition = JetDefinition::new(Algorithm::Kt, RADIUS).expect("the radius is positive");
        Self { ptj, definition }
    }

    pub fn ptj(&self) -> f64 {
        self.ptj
    }

    /// `outgoing` are the outgoing legs that were clustered, the Born's for S
    /// kinematics, in any frame reached by a boost along the beams.
    ///
    /// # Panics
    /// If `scales` belongs to another number of legs.
    pub fn apply(
        &self,
        kinematics: Kinematics,
        outgoing: &[LorentzVector<f64>],
        scales: &FxfxScales,
    ) -> CutRecord {
        assert_eq!(
            outgoing.len(),
            scales.matching.len(),
            "one flag per outgoing leg"
        );
        let matched: Vec<_> = outgoing
            .iter()
            .zip(&scales.matching)
            .filter(|(_, matching)| **matching == Matching::Matched)
            .map(|(p, _)| *p)
            .collect();
        let jets = (self.definition.cluster(&matched).jet_momenta())
            .filter(|jet| transverse_momentum(jet) >= self.ptj)
            .count();
        let partons = matched.len() + usize::from(kinematics == Kinematics::S);
        let lowest_scale = scales.lowest();
        CutRecord {
            partons,
            jets,
            lowest_scale,
            passes: jets + 1 >= partons && lowest_scale >= self.ptj,
        }
    }
}

//! Where the shower of an S event and of an H event starts.
//!
//! The starting scale of a matched event is random: [`ScaleRange::draw`] takes a uniform
//! variate to a scale between two ends set by the Born, and the counterterm carries the
//! probability of the scale lying above its emission,
//! [`starting_scale_damping`](super::modulation::starting_scale_damping).

use crate::helas::repr::lorentz::LorentzVector;

use super::shower::SHOWER_CUTOFF;

/// Lower end of the range as a fraction of the reference (`frac_low`).
const LOWER_FRACTION: f64 = 0.1;
/// Upper end of the range as a fraction of the reference (`frac_upp`).
const UPPER_FRACTION: f64 = 1.0;
/// The lower end is at least this (`scaleMClow`), GeV.
const SMALLEST_LOWER: f64 = 10.0;
/// The range is at least this wide (`scaleMCdelta`), GeV.
const SMALLEST_WIDTH: f64 = 20.0;
/// A range narrower than this fraction of its upper end is no range.
const SHARP: f64 = 1e-3;

/// The reference scale of the starting-scale range: half the summed transverse masses
/// of the Born's outgoing legs, all of them, and at least 30 GeV (`assign_ref_scale` at
/// its `i_scale = 1`).
///
/// Unchanged by a boost along the beams, which must be the `z` axis.
pub fn reference_scale(outgoing: &[LorentzVector<f64>]) -> f64 {
    let transverse_mass =
        |p: &LorentzVector<f64>| ((p.e() + p.pz()) * (p.e() - p.pz())).max(0.0).sqrt();
    let half_sum = 0.5 * outgoing.iter().map(transverse_mass).sum::<f64>();
    half_sum.max(SMALLEST_LOWER + SMALLEST_WIDTH)
}

/// The range the starting scale is drawn from, GeV.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRange {
    pub min: f64,
    pub max: f64,
}

impl ScaleRange {
    /// `assign_scaleminmax`, with `factor` the run card's `shower_scale_factor` and
    /// `collider_energy` the hadronic `√S`.
    pub fn new(reference: f64, factor: f64, collider_energy: f64) -> Self {
        let min = (factor * LOWER_FRACTION * reference).max(SMALLEST_LOWER);
        let max = (factor * UPPER_FRACTION * reference)
            .max(min + SMALLEST_WIDTH)
            .min(collider_energy);
        Self {
            min: min.min(max),
            max,
        }
    }

    /// Whether the range is too narrow to draw from; the scale is then its upper end
    /// (`emscasharp` of `assign_emsca`).
    pub fn is_sharp(&self) -> bool {
        self.max - self.min < SHARP * self.max
    }

    /// The scale at the uniform variate `u`, which has to lie in `[0, 1]`: the inverse
    /// of the distribution whose survival function is
    /// [`starting_scale_damping`](super::modulation::starting_scale_damping)
    /// (`emscainv` and `assign_emsca`).
    pub fn draw(&self, u: f64) -> f64 {
        if self.is_sharp() {
            return self.max;
        }
        let position = u.sqrt() / (u.sqrt() + (1.0 - u).sqrt());
        self.min + position * (self.max - self.min)
    }

    /// The scale kept for a point whose emission has this hardness: `drawn`, or the
    /// upper end of the range for an emission at or above it, which the counterterm does
    /// not describe (`emsca`).
    ///
    /// The upper end also replaces the draw where the counterterm was computed and
    /// vanished (`assign_emsca_and_flow_statistical`, total below `1e-30`); the caller
    /// has the counterterm.
    pub fn emission_scale(&self, drawn: f64, hardness: f64) -> f64 {
        if hardness >= self.max {
            self.max
        } else {
            drawn
        }
    }
}

/// The two kinds of matched event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// Born kinematics.
    S,
    /// Real-emission kinematics.
    H,
}

/// The scales of a point that do not depend on the draw, GeV
/// (`set_shower_scale_noshape`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowerScales {
    /// `shower_S_scale`.
    pub s_event: f64,
    /// `shower_H_scale`.
    pub h_event: f64,
    /// `ref_H_scale`.
    pub h_reference: f64,
    /// `pt_hardness`: the resolution of the radiation, zero without jets at the Born.
    pub radiation: f64,
}

impl ShowerScales {
    /// For a Born without an outgoing parton: from the partonic energies of the Born and
    /// of the real event and the transverse momentum of the radiation.
    pub fn without_jets(sqrt_s_born: f64, sqrt_s_real: f64, radiation_pt: f64) -> Self {
        Self {
            s_event: sqrt_s_born,
            h_event: sqrt_s_real - radiation_pt,
            h_reference: 0.0,
            radiation: 0.0,
        }
    }

    /// For a Born with outgoing partons: from the exclusive `k_T` resolutions `√d_{n,n−1}`
    /// (`R = 1`, no cut) of its partons and of the real event's, one per parton, in any
    /// order.
    ///
    /// # Panics
    /// Without a Born resolution, or with fewer than two real ones.
    pub fn with_jets(born: &[f64], real: &[f64]) -> Self {
        assert!(
            !born.is_empty() && real.len() >= 2,
            "a Born with jets has one resolution per parton, its real event one more"
        );
        let smallest = |of: &[f64]| of.iter().copied().fold(f64::INFINITY, f64::min);
        let (radiation, h_reference) = real
            .iter()
            .fold((f64::INFINITY, f64::INFINITY), |(first, second), &d| {
                (first.min(d), second.min(first.max(d)))
            });
        Self {
            s_event: smallest(born),
            h_event: h_reference - 0.5 * radiation,
            h_reference,
            radiation,
        }
    }

    /// Whether the radiation is harder than the Born's softest jet (`is_pt_hard`). Such a
    /// point has no counterterm at all, and its events take their scales
    /// [without a draw](Self::written_without_draw).
    pub fn radiation_is_hardest(&self) -> bool {
        self.radiation > self.s_event
    }

    /// The scale written to the event (`set_shower_scale`), from the
    /// [emission scale](ScaleRange::emission_scale) of the point.
    pub fn written(&self, kind: EventKind, range: &ScaleRange, emission_scale: f64) -> f64 {
        let start = emission_scale.min(range.max);
        let scale = match kind {
            EventKind::S => start.min(self.s_event),
            EventKind::H => self.h_event.max(self.h_reference - start).min(range.max),
        };
        scale.max(SHOWER_CUTOFF)
    }

    /// The scale written where no draw enters: for both kinds if the
    /// [radiation is hardest](Self::radiation_is_hardest) and the counterterm was asked
    /// for, and for an S event whose real point does not exist.
    pub fn written_without_draw(&self, kind: EventKind) -> f64 {
        let scale = match kind {
            EventKind::S => self.s_event,
            EventKind::H => self.h_event,
        };
        scale.max(SHOWER_CUTOFF)
    }
}

//! Sampling a real-emission phase space through a dipole's own variables.
//!
//! What `R − ΣD` leaves behind after its poles have cancelled is a `1/√y` spike in
//! every collinear limit, with `y` the dipole's splitting variable. It is
//! integrable, but its square is not in a density flat in `y`, so a flat map has a
//! logarithmically divergent variance. The dipoles' momentum maps are the natural
//! coordinates: draw a Born point, then emit from it.

use std::f64::consts::PI;

use super::super::dipole::kinematics::{massless_dot, FinalFinal, FinalFinalEmission};
use super::super::subtraction::{Dipole, Splitting};
use crate::helas::repr::lorentz::LorentzVector;
use crate::phasespace::channel::{Channel, PhaseSpaceMap, PhaseSpacePoint};
use crate::sampler::CoordRole;

type Momentum = LorentzVector<f64>;

/// A final–final emission on top of a map of the Born's phase space.
///
/// The Born map's coordinates come first, then `y`, `z̃_j` and the azimuth. The
/// density in `y` is `1/(2√y)`; those in `z̃_j` and the azimuth are flat. Positions
/// count outgoing legs from zero.
pub struct FinalFinalChannel {
    born: Box<dyn Channel<f64>>,
    i: usize,
    j: usize,
    spectator: usize,
}

impl FinalFinalChannel {
    /// The channel that `dipole` suggests, with `born` sampling the outgoing legs of
    /// its reduced Born at the energy of the real point; `None` unless emitter and
    /// spectator are both outgoing.
    pub fn new(dipole: &Dipole, born: Box<dyn Channel<f64>>) -> Option<Self> {
        let n_in = dipole.born.n_in();
        match dipole.splitting {
            Splitting::Final { i, j, .. } if dipole.spectator >= n_in => Some(Self {
                born,
                i: i - n_in,
                j: j - n_in,
                spectator: dipole.spectator - n_in,
            }),
            _ => None,
        }
    }

    fn kept(&self) -> usize {
        self.i.min(self.j)
    }

    fn removed(&self) -> usize {
        self.i.max(self.j)
    }
}

/// The factor between the invariant volumes `R_{m+1}` and `R_m`, both without powers
/// of `2π`, per unit of the three uniforms: the [volume](FinalFinalEmission::volume) of
/// the emission, times `dy/du = 2√y` and `dφ/du = 2π`. `hard` is `2 p̃_ij·p̃_k`.
fn emission_volume(hard: f64, y: f64) -> f64 {
    FinalFinalEmission::volume(hard, y) * (2.0 * y.sqrt()) * (2.0 * PI)
}

impl PhaseSpaceMap<f64> for FinalFinalChannel {
    fn ndim(&self) -> usize {
        self.born.ndim() + 3
    }

    fn sample(&self, u: &[f64]) -> PhaseSpacePoint<f64> {
        let (born, emission) = u.split_at(self.born.ndim());
        let PhaseSpacePoint {
            mut momenta,
            weight,
        } = self.born.sample(born);
        let y = emission[0] * emission[0];
        let spectator = self.spectator - usize::from(self.spectator > self.removed());
        let (emitter, recoiler) = (momenta[self.kept()], momenta[spectator]);
        let real = FinalFinalEmission {
            y,
            z_j: emission[1],
            phi: 2.0 * PI * emission[2],
        }
        .emit(&emitter, &recoiler);
        momenta[spectator] = real.p_k;
        momenta.insert(self.removed(), real.p_i);
        momenta[self.i] = real.p_i;
        momenta[self.j] = real.p_j;
        let hard = 2.0 * massless_dot(&emitter, &recoiler);
        PhaseSpacePoint {
            momenta,
            weight: weight * emission_volume(hard, y),
        }
    }

    fn coordinate_roles(&self) -> Vec<CoordRole> {
        let mut roles = self.born.coordinate_roles();
        roles.extend([CoordRole::Invariant, CoordRole::Flat, CoordRole::Flat]);
        roles
    }
}

impl Channel<f64> for FinalFinalChannel {
    fn density(&self, momenta: &[Momentum]) -> f64 {
        let point = FinalFinal::map(&momenta[self.i], &momenta[self.j], &momenta[self.spectator]);
        let mut born = momenta.to_vec();
        born[self.kept()] = point.emitter;
        born[self.spectator] = point.spectator;
        born.remove(self.removed());
        let hard = 2.0 * massless_dot(&point.emitter, &point.spectator);
        self.born.density(&born) / emission_volume(hard, point.y)
    }
}

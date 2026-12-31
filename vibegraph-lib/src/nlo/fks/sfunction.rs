//! The partition of unity: `S_ij` and its limits.
//!
//! With `P` the [singular pairs](super::sectors::Sector::singular_pairs) of a
//! real subprocess and `d_kl` a distance that vanishes when `k` and `l` are
//! collinear or either is soft,
//!
//! ```text
//! 1/S_ij = Σ_{{k,l} ∈ P} d_ij/d_kl
//! ```
//!
//! `S_ij` keeps the soft singularity of `i` and the collinear one of `(i, j)`
//! and suppresses every other one (arXiv:0908.4272, equations `SfunC1` to
//! `SfunC4`). For two outgoing gluons the
//! distance does not say which of them is soft; there `S_ij` carries the factor [`h`] of the energy fraction, with
//! `h(z) + h(1−z) = 1`.
//!
//! The distance is `d_kl = (E_k E_l (1 − cos θ_kl))^{3/2}` in the partonic
//! centre of mass: `fks_Sij` in `fks_Sij.f`, with `fks_a = fks_b = 1.5` from
//! `fks_powers.inc`. With both exponents equal it is a power of the Lorentz
//! product, `(k_k·k_l)^{3/2}`, and needs no frame.

use super::sectors::Sector;
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::dipole::kinematics::massless_dot;

type Momentum = LorentzVector<f64>;

/// Half-width of the plateaus of [`h`] at both ends (`one_h_damp`).
const PLATEAU: f64 = 0.01;

/// The factor that assigns the soft limit of a gluon pair to its softer
/// member, `z = E_i/(E_i + E_j)`: 1 below 0.01, 0 above 0.99, and
/// `(1−x)²/((1−x)² + x²)` with `x = (z − 0.01)/0.98` between.
///
/// `h_damp` of `fks_Sij.f`. The paper's equation `hdef3` has no plateaus.
pub fn h(z: f64) -> f64 {
    let x = ((z - PLATEAU) / (1.0 - 2.0 * PLATEAU)).clamp(0.0, 1.0);
    let (rising, falling) = (x * x, (1.0 - x) * (1.0 - x));
    falling / (falling + rising)
}

/// `S_ij` of one sector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectorFunction {
    i: usize,
    j: usize,
    /// Whether [`h`] applies.
    gluon_pair: bool,
    /// The singular pairs other than `(i, j)`.
    others: Vec<(usize, usize)>,
}

impl SectorFunction {
    pub fn new(sector: &Sector) -> Self {
        let (i, j) = (sector.i(), sector.j);
        Self {
            i,
            j,
            gluon_pair: sector.is_final_gluon_pair(),
            others: sector
                .singular_pairs
                .iter()
                .copied()
                .filter(|&pair| pair != (j, i))
                .collect(),
        }
    }

    /// `S_ij` at a real configuration in any frame, with `i` neither soft nor
    /// collinear to `j`: `real` holds the momenta of
    /// [`Sector::real`](super::sectors::Sector::real). Zero where another pair
    /// is singular.
    pub fn event(&self, real: &[Momentum]) -> f64 {
        let distance = massless_dot(&real[self.i], &real[self.j]);
        let mut inverse = 1.0;
        for &(k, l) in &self.others {
            let other = massless_dot(&real[k], &real[l]);
            if other <= 0.0 {
                return 0.0;
            }
            inverse += three_halves(distance / other);
        }
        let damping = if self.gluon_pair {
            h(energy_fraction(real, self.i, self.j))
        } else {
            1.0
        };
        damping / inverse
    }

    /// The limit `ξ → 0` at fixed direction of `i`: `direction` is `k_i/E_i`,
    /// and `real` the configuration without `i`, whose own entry is not read.
    ///
    /// Only the pairs that contain `i` are left, with `E_i` cancelled between
    /// numerator and denominator, and `h → 1`.
    pub fn soft(&self, real: &[Momentum], direction: &Momentum) -> f64 {
        let distance = massless_dot(direction, &real[self.j]);
        let mut inverse = 1.0;
        for &(k, l) in &self.others {
            let partner = match (k == self.i, l == self.i) {
                (true, _) => l,
                (_, true) => k,
                _ => continue,
            };
            let other = massless_dot(direction, &real[partner]);
            if other <= 0.0 {
                return 0.0;
            }
            inverse += three_halves(distance / other);
        }
        inverse.recip()
    }

    /// The limit `y → 1` at a configuration with `i` and `j` parallel, of which
    /// only the energies are read: [`h`] for a pair of outgoing gluons, else 1.
    pub fn collinear(&self, real: &[Momentum]) -> f64 {
        if self.gluon_pair {
            h(energy_fraction(real, self.i, self.j))
        } else {
            1.0
        }
    }

    /// The limit `ξ → 0`, `y → 1`.
    pub fn soft_collinear(&self) -> f64 {
        1.0
    }
}

fn three_halves(ratio: f64) -> f64 {
    ratio * ratio.sqrt()
}

/// `E_i/(E_i + E_j)` in the centre of mass of the two incoming legs.
fn energy_fraction(real: &[Momentum], i: usize, j: usize) -> f64 {
    let energy =
        |leg: usize| massless_dot(&real[0], &real[leg]) + massless_dot(&real[1], &real[leg]);
    let (e_i, e_j) = (energy(i), energy(j));
    e_i / (e_i + e_j)
}

#[cfg(test)]
mod tests;

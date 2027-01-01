//! Born ⊗ `(ξ, y, φ)` → real, its inverse, and the four kinematics of a point.
//!
//! Two maps, by where `j` is. Both keep the momentum of the rest of the final
//! state up to a boost, are the identity on it in the soft and collinear
//! limits, and are invertible in closed form.
//!
//! * `j` **outgoing**: the incoming momenta stay. The pair `(i, j)` recoils
//!   along the splitting leg, and every other outgoing leg is boosted along that
//!   direction (`generate_momenta_massless_final`; arXiv:0908.4272, section on
//!   the phase space, equations `tphispdef`, `tphisoft`).
//! * `j` **incoming**: the outgoing legs of the Born are boosted transversely
//!   against `i`, and both momentum fractions change
//!   (`generate_momenta_initial`; the paper does not give this map).
//!
//! # Frames
//!
//! The Born momenta are in their centre of mass with incoming leg 0 along `+z`.
//! The momenta returned are in the frame that one longitudinal boost of rapidity
//! `ȳ = ½ ln(x̄₁/x̄₂)`, **that of the Born**, takes to the laboratory, for the
//! event and for every counter-event. With `j` outgoing this is the partonic
//! centre of mass of the real event; with `j` incoming it is not, and the two
//! incoming energies differ.
//!
//! # Small numbers
//!
//! `1 − y` is carried as a variable, and differences that vanish in a limit are
//! written as products, so nothing needs an expansion near one.

use std::f64::consts::PI;

use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::dipole::kinematics::massless_dot;

type Momentum = LorentzVector<f64>;

/// `(4π)³`.
const FOUR_PI_CUBED: f64 = 64.0 * PI * PI * PI;

/// Smallest `ξ̂` drawn (`stiny` of `genps_fks.f`).
const XI_HAT_MIN: f64 = 1e-6;

/// Smallest `(1 − y)/(range of y)` drawn (`ctiny` of `genps_fks.f`).
const COLLINEAR_MIN: f64 = 5e-7;

/// The three radiation variables of a real point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emission {
    /// `ξ = 2E_i/√ŝ` in the partonic centre of mass of the real event.
    pub xi: f64,
    /// `1 − y`, with `y = cos θ_ij` in that frame.
    pub one_minus_y: f64,
    /// Azimuth of `i`. With an incoming `j`, about the `z` axis from `x` to
    /// `y`. With an outgoing `j`, about the splitting leg at `(θ, ϕ)`, from
    /// `R_z(ϕ) R_y(θ) x̂` to `R_z(ϕ) R_y(θ) ŷ`.
    pub phi: f64,
}

/// A Born configuration.
#[derive(Clone, Copy, Debug)]
pub struct Born<'a> {
    /// In the partonic centre of mass, incoming legs first, leg 0 along `+z`.
    pub momenta: &'a [Momentum],
    /// `x̄₁`, `x̄₂`.
    pub fractions: [f64; 2],
}

/// A real configuration, or the limit of one.
#[derive(Clone, Debug)]
pub struct RealPoint {
    /// The Born's legs with `j` in the place of the one that splits, then `i`.
    pub momenta: Vec<Momentum>,
    pub s_hat: f64,
    /// `x₁`, `x₂`.
    pub fractions: [f64; 2],
    /// `k_i/E_i`, finite where `i` is soft.
    pub direction: Momentum,
    /// Unit spacelike vector transverse to the splitting leg, or to the beam,
    /// at the azimuth of `i`: the direction of its transverse momentum in the
    /// collinear limit.
    pub transverse: Momentum,
    /// `J` of `[dx₁ dx₂] dΦ_{n+1} = [dx̄₁ dx̄₂] dΦ_n · J · ξ dξ dy dφ`, the
    /// phase spaces with all their factors of `2π`.
    pub jacobian: f64,
}

/// The phase-space map of the sector whose `j` stands at one Born leg.
#[derive(Clone, Copy, Debug)]
pub struct RadiationMap<'a> {
    born: Born<'a>,
    j: usize,
    s_born: f64,
}

impl<'a> RadiationMap<'a> {
    /// The map that splits the Born's leg `j`, which must be massless.
    pub fn new(born: Born<'a>, j: usize) -> Self {
        Self {
            born,
            j,
            s_born: 2.0 * massless_dot(&born.momenta[0], &born.momenta[1]),
        }
    }

    fn is_initial(&self) -> bool {
        self.j < 2
    }

    /// The largest `ξ` at the given `1 − y`.
    ///
    /// Outgoing `j`: `1 − M²/ŝ`, with `M` the mass of the rest of the final
    /// state, whatever `y`. Incoming `j`: where the first of `x₁`, `x₂` reaches
    /// 1, which at `y = 1` is `1 − x̄_j`.
    pub fn xi_max(&self, one_minus_y: f64) -> f64 {
        if self.is_initial() {
            let beam = BeamAngle::new(self.j, one_minus_y);
            let [x1, x2] = self.born.fractions;
            1.0 - least_one_minus_xi(beam.one_minus_c, beam.one_plus_c, x1).max(least_one_minus_xi(
                beam.one_plus_c,
                beam.one_minus_c,
                x2,
            ))
        } else {
            2.0 * self.born.momenta[self.j].e() / self.s_born.sqrt()
        }
    }

    /// The real configuration at `emission`, for `0 ≤ ξ ≤ ξ_max`, limits
    /// included.
    pub fn real(&self, emission: &Emission) -> RealPoint {
        if self.is_initial() {
            self.real_initial(emission)
        } else {
            self.real_final(emission)
        }
    }

    /// `generate_momenta_massless_final`.
    fn real_final(&self, emission: &Emission) -> RealPoint {
        let Emission {
            xi,
            one_minus_y,
            phi,
        } = *emission;
        let y = 1.0 - one_minus_y;
        let root_s = self.s_born.sqrt();
        let mother = &self.born.momenta[self.j];
        let xi_max = self.xi_max(one_minus_y);
        let spread = 2.0 - xi * one_minus_y;
        let e_i = 0.5 * xi * root_s;
        let e_j = root_s * (xi_max - xi).max(0.0) / spread;
        let axes = Axes::along(mother);
        let transverse = axes.transverse(phi);

        let pair = PairRecoil::new(root_s, e_i, e_j, one_minus_y);
        // Components of k_i along and across k_i + k_j. At ξ = 0, |k_i + k_j|
        // is E_j and the angle to the pair is the one to j.
        let sin_ij = (one_minus_y * (1.0 + y)).max(0.0).sqrt();
        let cosine = (e_i + e_j * y) / pair.momentum;
        let sine = e_j * sin_ij / pair.momentum;
        let direction = axes.polar * cosine + transverse * sine + Momentum::new(1.0, 0.0, 0.0, 0.0);
        let k_i = direction * e_i;
        let k_j = on_shell(axes.polar * pair.momentum + k_i * -1.0);

        let mut momenta = self.born.momenta.to_vec();
        for (leg, k) in momenta.iter_mut().enumerate().skip(2) {
            *k = if leg == self.j {
                k_j
            } else {
                pair.boost.apply(k, &axes.polar)
            };
        }
        momenta.push(k_i);
        // (E_j/Ē_m)/(2 − ξ(1−y)), with E_j and Ē_m in terms of ξ and ξ_max.
        let energy_ratio = 2.0 * e_j / (root_s * xi_max);
        RealPoint {
            momenta,
            s_hat: self.s_born,
            fractions: self.born.fractions,
            direction,
            transverse,
            jacobian: 2.0 * self.s_born / FOUR_PI_CUBED * energy_ratio / spread,
        }
    }

    /// `generate_momenta_initial`.
    fn real_initial(&self, emission: &Emission) -> RealPoint {
        let Emission {
            xi,
            one_minus_y,
            phi,
        } = *emission;
        let beam = BeamAngle::new(self.j, one_minus_y);
        let s_hat = self.s_born / (1.0 - xi);
        let axes = Axes::beam();
        let transverse = axes.transverse(phi);
        let tilt = BeamTilt::new(xi, &beam);

        let mut momenta = self.born.momenta.to_vec();
        for k in &mut momenta[2..] {
            *k = tilt.recoil.apply(k, &(transverse * -1.0));
        }
        let half = 0.5 * s_hat.sqrt();
        let e_1 = half * (tilt.cosh - tilt.sinh);
        let e_2 = half * (tilt.cosh + tilt.sinh);
        momenta[0] = Momentum::new(e_1, 0.0, 0.0, e_1);
        momenta[1] = Momentum::new(e_2, 0.0, 0.0, -e_2);
        let direction = on_shell(
            transverse * beam.sine() + axes.polar * (tilt.cosh * beam.cosine() - tilt.sinh),
        );
        momenta.push(direction * (xi * half));
        let direction = direction * direction.e().recip();
        RealPoint {
            momenta,
            s_hat,
            fractions: tilt.real_fractions(self.born.fractions),
            direction,
            transverse,
            jacobian: s_hat / FOUR_PI_CUBED / (1.0 - xi),
        }
    }

    /// The range of `y` in which an event with `τ = x₁x₂ ≥ tau_min` exists, as
    /// the smallest and the largest `1 − y`: all of `[0, 2]` unless `j` is
    /// incoming and the Born's own `τ̄` is below `tau_min`
    /// (`generate_momenta_initial`, `yij_upp` and `yij_low`).
    fn one_minus_y_range(&self, tau_min: f64) -> [f64; 2] {
        let [x1, x2] = self.born.fractions;
        let tau = x1 * x2;
        if !self.is_initial() || tau >= tau_min {
            return [0.0, 2.0];
        }
        // cos θ_i at which x₁ (above) or x₂ (below) reaches 1 with τ = tau_min.
        let edge = |ratio: f64| {
            (tau_min + tau) * (1.0 - ratio * tau_min) / ((tau_min - tau) * (1.0 + ratio * tau_min))
        };
        let above = edge(x1 / x2).min(1.0);
        let below = edge(x2 / x1).min(1.0);
        if self.j == 0 {
            [1.0 - above, 1.0 + below]
        } else {
            [1.0 - below, 1.0 + above]
        }
    }

    /// The smallest `ξ` of an event with `x₁x₂ ≥ tau_min`.
    fn xi_min(&self, tau_min: f64) -> f64 {
        let [x1, x2] = self.born.fractions;
        if self.is_initial() && x1 * x2 < tau_min {
            1.0 - x1 * x2 / tau_min
        } else {
            0.0
        }
    }

    /// The uniforms at which [`point`](Self::point) has its event at `emission`; `None`
    /// where no uniforms do, as in the strips below its smallest `ξ̂` and `1 − y`.
    #[cfg(test)]
    pub(in crate::nlo) fn uniforms(&self, emission: &Emission, tau_min: f64) -> Option<[f64; 3]> {
        let [nearest, farthest] = self.one_minus_y_range(tau_min);
        let xi_min = self.xi_min(tau_min);
        let xi_hat = (emission.xi - xi_min) / (self.xi_max(emission.one_minus_y) - xi_min);
        let angle = (emission.one_minus_y - nearest) / (farthest - nearest);
        // A point of the far edge can round to just above one.
        let root = |value: f64, least: f64| {
            let square = (value - least) / (1.0 - least);
            (0.0..1.0 + 1e-9)
                .contains(&square)
                .then(|| square.sqrt().min(1.0))
        };
        Some([
            root(xi_hat, XI_HAT_MIN)?,
            root(angle, COLLINEAR_MIN)?,
            emission.phi / (2.0 * PI),
        ])
    }

    /// The event and its counter-events at the three uniforms `r` for
    /// `(ξ̂, y, φ)`, sampled as `generate_FKS_kinematics` does.
    ///
    /// `tau_min` is a lower bound on `x₁x₂` of the event, from its cuts, or 0.
    /// It matters for an incoming `j` only: an outgoing one leaves `τ` alone. A
    /// Born below the bound still has events above it, at `ξ` between
    /// `1 − τ̄/tau_min` and `ξ_max`; its soft counter-events do not exist, and
    /// its collinear one only if `y = 1` is in the range.
    pub fn point(&self, r: [f64; 3], tau_min: f64) -> PointKinematics {
        let [nearest, farthest] = self.one_minus_y_range(tau_min);
        let range = farthest - nearest;
        let one_minus_y = nearest + range * (COLLINEAR_MIN + (1.0 - COLLINEAR_MIN) * r[1] * r[1]);
        let xi_hat = XI_HAT_MIN + (1.0 - XI_HAT_MIN) * r[0] * r[0];
        let phi = 2.0 * PI * r[2];
        let xi_min = self.xi_min(tau_min);
        // dξ̂/dr₀ · dy/dr₁ · dφ/dr₂ without the factors 1 − 10⁻⁶ of the shifts,
        // which aMC@NLO leaves out: the strips below the shifts are not
        // sampled, and this measure gives them back their volume.
        let sampling = 2.0 * r[0] * 2.0 * r[1] * range * 2.0 * PI;

        let at = |soft: bool, one_minus_y: f64| {
            let xi_max = self.xi_max(one_minus_y);
            let width = xi_max - xi_min;
            if width < 0.0 || (soft && xi_min > 0.0) || one_minus_y < nearest {
                return None;
            }
            let emission = Emission {
                xi: if soft { 0.0 } else { xi_min + width * xi_hat },
                one_minus_y,
                phi,
            };
            let real = self.real(&emission);
            Some(Kinematics {
                measure: real.jacobian * sampling / (2.0 * real.s_hat),
                real,
                emission,
                xi_max,
                width,
            })
        };
        PointKinematics {
            event: at(false, one_minus_y),
            soft: at(true, one_minus_y),
            collinear: at(false, 0.0),
            soft_collinear: at(true, 0.0),
        }
    }
}

/// One of the four configurations of a point.
#[derive(Clone, Debug)]
pub struct Kinematics {
    pub real: RealPoint,
    /// Its own radiation variables: `ξ = 0` where `i` is soft, `1 − y = 0`
    /// where it is collinear. An incoming `j` makes `ξ_max` depend on `y`, so
    /// the event and its collinear counter-event share `ξ̂` and not `ξ`.
    pub emission: Emission,
    /// `ξ_max` at this configuration's `y`.
    pub xi_max: f64,
    /// `Δ = ξ_max − ξ_min`: `ξ` is `ξ_min + Δ ξ̂`.
    pub width: f64,
    /// What multiplies `|M|² · Δ · ξ` and the Born's own measure
    /// `dx̄₁ dx̄₂ dΦ_n`: [`RealPoint::jacobian`], the flux factor `1/(2ŝ)` and
    /// the derivatives of `ξ̂`, `y` and `φ` by the uniforms.
    pub measure: f64,
}

/// The event and the counter-events of one draw, all over the same Born. An
/// entry is absent where the draw has no such configuration.
#[derive(Clone, Debug)]
pub struct PointKinematics {
    pub event: Option<Kinematics>,
    pub soft: Option<Kinematics>,
    pub collinear: Option<Kinematics>,
    pub soft_collinear: Option<Kinematics>,
}

/// A Born configuration and the emission that made a real one of it.
#[derive(Clone, Debug)]
pub struct Projected {
    /// In the frame of [`Born::momenta`].
    pub momenta: Vec<Momentum>,
    pub fractions: [f64; 2],
    pub emission: Emission,
}

/// The inverse of [`RadiationMap::real`] for the leg `j`: the Born under a real
/// configuration with `i` its last leg.
///
/// `real` is in any frame that has incoming leg 0 along `+z`. The incoming
/// energies fix the longitudinal boost, so the frame need not be named.
pub fn project(real: &[Momentum], fractions: [f64; 2], j: usize) -> Projected {
    let (k_i, rest) = real.split_last().expect("a real configuration has legs");
    let (e_1, e_2) = (rest[0].e(), rest[1].e());
    let root_s = 2.0 * (e_1 * e_2).sqrt();
    // Rapidity of the partonic centre of mass, as its exponential.
    let to_cm = (e_2 / e_1).sqrt();
    if j >= 2 {
        let mut momenta: Vec<_> = rest.iter().map(|k| boost_along_beam(k, to_cm)).collect();
        let k_i = boost_along_beam(k_i, to_cm);
        let k_j = momenta[j];
        let (e_i, e_j) = (k_i.e(), k_j.e());
        let one_minus_y = massless_dot(&k_i, &k_j) / (e_i * e_j);
        let xi = 2.0 * e_i / root_s;
        let xi_max = xi + e_j * (2.0 - xi * one_minus_y) / root_s;
        let axes = Axes::along(&(k_i + k_j));
        let pair = PairRecoil::new(root_s, e_i, e_j, one_minus_y);
        for (leg, k) in momenta.iter_mut().enumerate().skip(2) {
            *k = if leg == j {
                on_shell(axes.polar * (0.5 * root_s * xi_max))
            } else {
                pair.boost.inverse().apply(k, &axes.polar)
            };
        }
        return Projected {
            momenta,
            fractions,
            emission: Emission {
                xi,
                one_minus_y,
                phi: axes.azimuth(&k_i),
            },
        };
    }

    let (to_1, to_2) = (massless_dot(&rest[0], k_i), massless_dot(&rest[1], k_i));
    let xi = 2.0 * (to_1 + to_2) / (root_s * root_s);
    let toward = 2.0 * [to_1, to_2][j] / (to_1 + to_2);
    let beam = BeamAngle::new(j, toward);
    let tilt = BeamTilt::new(xi, &beam);
    let axes = Axes::beam();
    let phi = axes.azimuth(k_i);
    let transverse = axes.transverse(phi);
    // From the centre of mass on to the frame in which the outgoing legs other
    // than i have no longitudinal momentum.
    let to_recoil = to_cm * (tilt.cosh - tilt.sinh);
    let mut momenta: Vec<_> = rest
        .iter()
        .map(|k| {
            let k = boost_along_beam(k, to_recoil);
            tilt.recoil.inverse().apply(&k, &(transverse * -1.0))
        })
        .collect();
    let half = 0.5 * root_s * (1.0 - xi).sqrt();
    momenta[0] = Momentum::new(half, 0.0, 0.0, half);
    momenta[1] = Momentum::new(half, 0.0, 0.0, -half);
    Projected {
        momenta,
        fractions: tilt.born_fractions(fractions),
        emission: Emission {
            xi,
            one_minus_y: toward,
            phi,
        },
    }
}

/// The angle `θ_i` of `i` to incoming leg 0, `c = cos θ_i`: `c = y` where that
/// leg is `j`, and `c = −y` where the other one is.
struct BeamAngle {
    one_minus_c: f64,
    one_plus_c: f64,
}

impl BeamAngle {
    fn new(j: usize, one_minus_y: f64) -> Self {
        let (near, far) = (one_minus_y, 2.0 - one_minus_y);
        let (one_minus_c, one_plus_c) = if j == 0 { (near, far) } else { (far, near) };
        Self {
            one_minus_c,
            one_plus_c,
        }
    }

    fn cosine(&self) -> f64 {
        0.5 * (self.one_plus_c - self.one_minus_c)
    }

    fn sine(&self) -> f64 {
        (self.one_minus_c * self.one_plus_c).max(0.0).sqrt()
    }
}

/// The smallest `1 − ξ` that keeps a momentum fraction below 1, where `x̄` is
/// its Born value and `θ` the angle of `i` to the incoming leg that carries it:
/// `xi1` and `xi2` of `generate_momenta_initial`.
fn least_one_minus_xi(one_minus_cos: f64, one_plus_cos: f64, x_born: f64) -> f64 {
    let x2 = x_born * x_born;
    let numerator = 2.0 * one_plus_cos * x2;
    if numerator == 0.0 {
        return 0.0;
    }
    let linear = one_minus_cos * (1.0 - x2);
    // ((1+x²)(1−c))² + 16 c x² = ((1−x²)(1−c))² + 4x²(1+c)².
    numerator / (linear.hypot(2.0 * x_born * one_plus_cos) + linear)
}

/// The boosts of an emission from an incoming leg.
struct BeamTilt {
    /// `ω`: the partonic centre of mass has rapidity `y_cm = ȳ_cm − ln ω`.
    omega: f64,
    /// `√(1 − ξ)`.
    root: f64,
    /// Longitudinal boost from the partonic centre of mass to the frame in which
    /// the outgoing legs other than `i` have no longitudinal momentum.
    cosh: f64,
    sinh: f64,
    /// Transverse boost of those legs, against the transverse direction of `i`.
    recoil: Boost,
}

impl BeamTilt {
    fn new(xi: f64, beam: &BeamAngle) -> Self {
        let forward = 2.0 - xi * beam.one_plus_c;
        let backward = 2.0 - xi * beam.one_minus_c;
        let product = (forward * backward).sqrt();
        let root = (1.0 - xi).sqrt();
        Self {
            omega: (forward / backward).sqrt(),
            root,
            cosh: (2.0 - xi) / product,
            sinh: -xi * beam.cosine() / product,
            recoil: Boost::from_sinh(-xi * beam.sine() / (2.0 * root)),
        }
    }

    fn real_fractions(&self, [x1, x2]: [f64; 2]) -> [f64; 2] {
        [x1 / (self.root * self.omega), x2 * self.omega / self.root]
    }

    fn born_fractions(&self, [x1, x2]: [f64; 2]) -> [f64; 2] {
        [x1 * self.root * self.omega, x2 * self.root / self.omega]
    }
}

/// What an outgoing pair `(i, j)` does to the rest of the final state.
struct PairRecoil {
    /// `|k⃗_i + k⃗_j|`.
    momentum: f64,
    /// Along the pair, of the other outgoing legs.
    boost: Boost,
}

impl PairRecoil {
    fn new(root_s: f64, e_i: f64, e_j: f64, one_minus_y: f64) -> Self {
        let sum = e_i + e_j;
        let mass2 = 2.0 * e_i * e_j * one_minus_y;
        let momentum = (sum * sum - mass2).max(0.0).sqrt();
        // √ŝ − Σ, with Σ the light-cone momentum of the recoil.
        let deficit = mass2 / (sum + momentum);
        let light_cone = root_s - deficit;
        Self {
            momentum,
            boost: Boost::from_sinh(-deficit * (root_s + light_cone) / (2.0 * light_cone * root_s)),
        }
    }
}

/// A boost along an axis given at its use: `E' = E ch − p_∥ sh`,
/// `p'_∥ = p_∥ ch − E sh` (`boostwdir2`).
struct Boost {
    sinh: f64,
    cosh_minus_one: f64,
}

impl Boost {
    fn from_sinh(sinh: f64) -> Self {
        Self {
            sinh,
            cosh_minus_one: sinh * sinh / (1.0 + sinh.hypot(1.0)),
        }
    }

    fn inverse(&self) -> Self {
        Self {
            sinh: -self.sinh,
            cosh_minus_one: self.cosh_minus_one,
        }
    }

    /// `axis` is a unit vector without energy.
    fn apply(&self, k: &Momentum, axis: &Momentum) -> Momentum {
        let along = k.px() * axis.px() + k.py() * axis.py() + k.pz() * axis.pz();
        let energy = k.e();
        *k + *axis * (along * self.cosh_minus_one - energy * self.sinh)
            + Momentum::new(
                energy * self.cosh_minus_one - along * self.sinh,
                0.0,
                0.0,
                0.0,
            )
    }
}

/// `k` boosted by the rapidity whose exponential is `factor` along `+z`.
fn boost_along_beam(k: &Momentum, factor: f64) -> Momentum {
    let cosh = 0.5 * (factor + factor.recip());
    let sinh = 0.5 * (factor - factor.recip());
    Momentum::new(
        k.e() * cosh + k.pz() * sinh,
        k.px(),
        k.py(),
        k.pz() * cosh + k.e() * sinh,
    )
}

/// The massless momentum with the spatial part of `k`.
fn on_shell(k: Momentum) -> Momentum {
    Momentum::new(k.p3(), k.px(), k.py(), k.pz())
}

/// Right-handed axes about a polar direction, as unit vectors without energy:
/// the images of `x̂`, `ŷ`, `ẑ` under `R_z(ϕ) R_y(θ)` (`getangles`,
/// `rotate_invar`).
struct Axes {
    first: Momentum,
    second: Momentum,
    polar: Momentum,
}

impl Axes {
    /// The coordinate axes.
    fn beam() -> Self {
        Self::along(&Momentum::new(1.0, 0.0, 0.0, 1.0))
    }

    /// Those of the spatial direction of `k`; `ϕ = 0` where it is along `z`.
    fn along(k: &Momentum) -> Self {
        let length = k.p3();
        let across = k.px().hypot(k.py());
        let (cos_azimuth, sin_azimuth) = if across > 0.0 {
            (k.px() / across, k.py() / across)
        } else {
            (1.0, 0.0)
        };
        let (cosine, sine) = (k.pz() / length, across / length);
        Self {
            first: Momentum::new(0.0, cosine * cos_azimuth, cosine * sin_azimuth, -sine),
            second: Momentum::new(0.0, -sin_azimuth, cos_azimuth, 0.0),
            polar: Momentum::new(0.0, sine * cos_azimuth, sine * sin_azimuth, cosine),
        }
    }

    fn transverse(&self, phi: f64) -> Momentum {
        self.first * phi.cos() + self.second * phi.sin()
    }

    /// The azimuth of `k`, in `[0, 2π)`.
    fn azimuth(&self, k: &Momentum) -> f64 {
        let along = |axis: &Momentum| k.px() * axis.px() + k.py() * axis.py() + k.pz() * axis.pz();
        along(&self.second)
            .atan2(along(&self.first))
            .rem_euclid(2.0 * PI)
    }
}

#[cfg(test)]
mod tests;

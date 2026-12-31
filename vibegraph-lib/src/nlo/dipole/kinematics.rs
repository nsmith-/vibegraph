//! Momentum maps of the four emitter–spectator configurations and their inverses.
//!
//! A dipole replaces three partons of a real-emission point by two: the
//! **emitter**, which stands for the pair that went soft or collinear, and the
//! **spectator**, which absorbs the recoil. Both stay on their massless shell
//! and total momentum is conserved exactly, away from the limits too. Which of
//! the two is incoming gives four configurations:
//!
//! | configuration | pair | spectator | variables | recoil |
//! |---|---|---|---|---|
//! | [`FinalFinal`] | outgoing `i`, `j` | outgoing `k` | `y`, `z̃` | `p_k` rescaled |
//! | [`FinalInitial`] | outgoing `i`, `j` | incoming `a` | `x`, `z̃` | `p_a` rescaled |
//! | [`InitialFinal`] | incoming `a`, outgoing `i` | outgoing `k` | `x`, `u` | `p_k` shifted |
//! | [`InitialInitial`] | incoming `a`, outgoing `i` | incoming `b` | `x`, `ṽ` | every other outgoing leg transformed |
//!
//! Each type is the image of one real point under its map: the mapped momenta,
//! the variables the splitting kernels read, the invariant of the splitting
//! pair and the direction of the splitting's transverse momentum. The
//! corresponding `…Emission` type goes the other way: it holds the three
//! emission variables and builds the real point from the Born one, with the
//! weight that factorises the phase space.
//!
//! Every momentum argument is that of a **massless** parton with positive
//! energy, incoming ones included. Only [`Recoil::apply`] acts on particles of
//! any mass.
//!
//! Variables that vanish in a limit (`1 − x`, `1 − z̃_i = z̃_j`, `u`, `ṽ`) are
//! carried as numbers of their own, never recovered as one minus something, so
//! they keep their relative precision arbitrarily close to it.
//!
//! Equation labels below are those of the paper's LaTeX source
//! (hep-ph/9605323).

use std::f64::consts::PI;

use crate::helas::repr::lorentz::{LorentzVector, VectorRepr};

type Momentum = LorentzVector<f64>;

/// Lorentz product of any two four-vectors.
fn dot(p: &Momentum, q: &Momentum) -> f64 {
    p.dot(&q.dualize())
}

/// `p·q` of two massless momenta, accurate when they are nearly parallel.
///
/// `E_p E_q − p⃗·q⃗` loses `ε/θ²` of its relative precision at opening angle
/// `θ`. The same quantity written as `|E_q p⃗ − E_p q⃗|² / (2 E_p E_q)`, which is
/// exact for massless momenta, loses only `ε/θ`. Zero if either energy is zero.
pub fn massless_dot(p: &Momentum, q: &Momentum) -> f64 {
    let energies = p.e() * q.e();
    if energies == 0.0 {
        return 0.0;
    }
    let difference = *p * q.e() + *q * -p.e();
    difference.p3().powi(2) / (2.0 * energies)
}

/// `vector / √norm2`, or zero where the norm vanishes and there is no direction.
fn unit(vector: Momentum, norm2: f64) -> Momentum {
    if norm2 > 0.0 {
        vector * norm2.sqrt().recip()
    } else {
        Momentum::new(0.0, 0.0, 0.0, 0.0)
    }
}

/// The unit transverse vector of a final-state splitting,
/// `(z̃_i p_i − z̃_j p_j) / √(2 z̃_i z̃_j p_i·p_j)`: the vector of `spinten`,
/// divided by its length.
fn final_state_q(
    p_i: &Momentum,
    p_j: &Momentum,
    z_i: f64,
    z_j: f64,
    pair_invariant: f64,
) -> Momentum {
    unit(*p_i * z_i + *p_j * -z_j, 2.0 * z_i * z_j * pair_invariant)
}

/// Outgoing emitter pair `i`, `j`, outgoing spectator `k`: the map of equation
/// `pk`, with the variables of `yijk` and `tilz`.
#[derive(Clone, Copy, Debug)]
pub struct FinalFinal {
    /// `p̃_ij = p_i + p_j − y/(1−y) p_k`.
    pub emitter: Momentum,
    /// `p̃_k = p_k/(1−y)`.
    pub spectator: Momentum,
    /// `y_ij,k = p_i·p_j / (p_i·p_j + p_j·p_k + p_k·p_i)`.
    pub y: f64,
    /// `z̃_i = p_i·p_k / (p_i·p_k + p_j·p_k)`.
    pub z_i: f64,
    /// `z̃_j = 1 − z̃_i`.
    pub z_j: f64,
    /// `p_i·p_j`, which vanishes in every limit the dipole describes.
    pub pair_invariant: f64,
    /// Unit spacelike vector (`q² = −1`, `q·p̃_ij = 0`) along `z̃_i p_i − z̃_j p_j`.
    pub q: Momentum,
}

impl FinalFinal {
    /// Map a real point onto the Born point with the pair `(i, j)` merged.
    pub fn map(p_i: &Momentum, p_j: &Momentum, p_k: &Momentum) -> Self {
        let ij = massless_dot(p_i, p_j);
        let ik = massless_dot(p_i, p_k);
        let jk = massless_dot(p_j, p_k);
        let to_spectator = ik + jk;
        let ratio = ij / to_spectator;
        let (z_i, z_j) = (ik / to_spectator, jk / to_spectator);
        Self {
            emitter: *p_i + *p_j + *p_k * -ratio,
            spectator: *p_k * (1.0 + ratio),
            y: ij / (ij + to_spectator),
            z_i,
            z_j,
            pair_invariant: ij,
            q: final_state_q(p_i, p_j, z_i, z_j, ij),
        }
    }
}

/// Outgoing emitter pair `i`, `j`, incoming spectator `a`: the map of equation
/// `wpa`, with the variables of `wpax` and `tilzi`.
#[derive(Clone, Copy, Debug)]
pub struct FinalInitial {
    /// `p̃_ij = p_i + p_j − (1−x) p_a`.
    pub emitter: Momentum,
    /// `p̃_a = x p_a`, still incoming.
    pub spectator: Momentum,
    /// `x_ij,a = 1 − p_i·p_j / ((p_i + p_j)·p_a)`.
    pub x: f64,
    /// `1 − x_ij,a`.
    pub one_minus_x: f64,
    /// `z̃_i = p_i·p_a / (p_i·p_a + p_j·p_a)`.
    pub z_i: f64,
    /// `z̃_j = 1 − z̃_i`.
    pub z_j: f64,
    /// `p_i·p_j`, which vanishes in every limit the dipole describes.
    pub pair_invariant: f64,
    /// Unit spacelike vector (`q² = −1`, `q·p̃_ij = 0`) along `z̃_i p_i − z̃_j p_j`.
    pub q: Momentum,
}

impl FinalInitial {
    /// Map a real point onto the Born point with the pair `(i, j)` merged.
    pub fn map(p_i: &Momentum, p_j: &Momentum, p_a: &Momentum) -> Self {
        let ij = massless_dot(p_i, p_j);
        let ia = massless_dot(p_i, p_a);
        let ja = massless_dot(p_j, p_a);
        let to_spectator = ia + ja;
        let one_minus_x = ij / to_spectator;
        let x = 1.0 - one_minus_x;
        let (z_i, z_j) = (ia / to_spectator, ja / to_spectator);
        Self {
            emitter: *p_i + *p_j + *p_a * -one_minus_x,
            spectator: *p_a * x,
            x,
            one_minus_x,
            z_i,
            z_j,
            pair_invariant: ij,
            q: final_state_q(p_i, p_j, z_i, z_j, ij),
        }
    }
}

/// Incoming emitter `a` radiating `i`, outgoing spectator `k`: the map of
/// equations `wpaia` and `wpk`, with the variables of `wpaix` and `dui`.
#[derive(Clone, Copy, Debug)]
pub struct InitialFinal {
    /// `p̃_ai = x p_a`, still incoming.
    pub emitter: Momentum,
    /// `p̃_k = p_k + p_i − (1−x) p_a`.
    pub spectator: Momentum,
    /// `x_ik,a = 1 − p_i·p_k / ((p_k + p_i)·p_a)`.
    pub x: f64,
    /// `1 − x_ik,a`.
    pub one_minus_x: f64,
    /// `u_i = p_i·p_a / (p_i·p_a + p_k·p_a)`.
    pub u_i: f64,
    /// `p_a·p_i`, which vanishes in every limit the dipole describes.
    pub pair_invariant: f64,
    /// Unit spacelike vector (`q² = −1`, `q·p̃_ai = 0`) along
    /// `p_i/u_i − p_k/(1−u_i)`.
    pub q: Momentum,
}

impl InitialFinal {
    /// Map a real point onto the Born point with `i` removed.
    pub fn map(p_a: &Momentum, p_i: &Momentum, p_k: &Momentum) -> Self {
        let ai = massless_dot(p_a, p_i);
        let ak = massless_dot(p_a, p_k);
        let ik = massless_dot(p_i, p_k);
        let to_emitter = ai + ak;
        let one_minus_x = ik / to_emitter;
        let x = 1.0 - one_minus_x;
        let (u_i, u_k) = (ai / to_emitter, ak / to_emitter);
        Self {
            emitter: *p_a * x,
            spectator: *p_k + *p_i + *p_a * -one_minus_x,
            x,
            one_minus_x,
            u_i,
            pair_invariant: ai,
            q: unit(*p_i * u_k + *p_k * -u_i, 2.0 * u_i * u_k * ik),
        }
    }
}

/// Incoming emitter `a` radiating `i`, incoming spectator `b`: the map of
/// equation `wpab`, with `x` of `wxiab` and `ṽ` as defined below `exdpiabx`.
///
/// `p_b` is unchanged, so the recoil goes to the final state: **every** outgoing
/// momentum other than `p_i`, colourless particles included, must be passed
/// through [`InitialInitial::recoil`].
#[derive(Clone, Copy, Debug)]
pub struct InitialInitial {
    /// `p̃_ai = x p_a`, still incoming.
    pub emitter: Momentum,
    /// `p_b`, unchanged.
    pub spectator: Momentum,
    /// `x_i,ab = 1 − (p_i·p_a + p_i·p_b) / p_a·p_b`.
    pub x: f64,
    /// `1 − x_i,ab`.
    pub one_minus_x: f64,
    /// `ṽ_i = p_a·p_i / p_a·p_b`, between `0` and `1 − x`.
    pub v_i: f64,
    /// `p_a·p_i`, which vanishes in every limit the dipole describes.
    pub pair_invariant: f64,
    /// Unit spacelike vector (`q² = −1`, `q·p̃_ai = 0`) along
    /// `p_i − (p_i·p_a / p_b·p_a) p_b`.
    pub q: Momentum,
    /// The transformation of the remaining final state, real to Born.
    pub recoil: Recoil,
}

impl InitialInitial {
    /// Map a real point onto the Born point with `i` removed.
    pub fn map(p_a: &Momentum, p_i: &Momentum, p_b: &Momentum) -> Self {
        let ab = massless_dot(p_a, p_b);
        let ai = massless_dot(p_a, p_i);
        let bi = massless_dot(p_b, p_i);
        let one_minus_x = (ai + bi) / ab;
        let x = 1.0 - one_minus_x;
        let v_i = ai / ab;
        let emitter = *p_a * x;
        Self {
            emitter,
            spectator: *p_b,
            x,
            one_minus_x,
            v_i,
            pair_invariant: ai,
            q: unit(*p_i + *p_b * -v_i, 2.0 * v_i * bi),
            recoil: Recoil::new(*p_a + *p_b + *p_i * -1.0, emitter + *p_b),
        }
    }
}

/// The Lorentz transformation `Λ(K, K̃)` of equation `klor2`, which takes the
/// timelike momentum `K` into `K̃` of the same mass. It is proper and
/// orthochronous, and is the identity when `K̃ = K`.
#[derive(Clone, Copy, Debug)]
pub struct Recoil {
    from: Momentum,
    to: Momentum,
}

impl Recoil {
    fn new(from: Momentum, to: Momentum) -> Self {
        Self { from, to }
    }

    /// Transform one momentum of any mass (equation `ktilde`).
    pub fn apply(&self, k: &Momentum) -> Momentum {
        let sum = self.from + self.to;
        *k + sum * (-2.0 * dot(k, &sum) / sum.m2())
            + self.to * (2.0 * dot(k, &self.from) / self.from.m2())
    }

    /// `Λ(K̃, K)`, which undoes this transformation.
    #[cfg(test)]
    pub fn inverse(&self) -> Self {
        Self::new(self.to, self.from)
    }
}

/// Two real orthonormal spacelike vectors orthogonal to a pair of massless
/// momenta: the axes from which an emission's azimuth is measured.
///
/// The axes are a deterministic function of the pair, and vary smoothly with it
/// except where the construction changes the coordinate axis it starts from.
#[derive(Clone, Copy, Debug)]
pub struct TransverseBasis {
    pub e1: Momentum,
    pub e2: Momentum,
}

impl TransverseBasis {
    /// The axes transverse to `p` and `n`, which must not be parallel.
    pub fn new(p: &Momentum, n: &Momentum) -> Self {
        // The squared lengths of the three projected coordinate axes sum to at
        // least 2, and to at least 1 once the first direction is removed, so
        // one of them always reaches this. Taking the first that does, rather
        // than the longest, keeps the choice stable where two are equally long.
        const LONG_ENOUGH: f64 = 0.25;
        let pn = massless_dot(p, n);
        let axes = [
            Momentum::new(0.0, 1.0, 0.0, 0.0),
            Momentum::new(0.0, 0.0, 1.0, 0.0),
            Momentum::new(0.0, 0.0, 0.0, 1.0),
        ]
        .map(|axis| axis + *p * (-dot(&axis, n) / pn) + *n * (-dot(&axis, p) / pn));
        let first_long = |candidates: [Momentum; 3]| {
            candidates
                .into_iter()
                .map(|v| (v, -v.m2()))
                .find(|&(_, norm2)| norm2 >= LONG_ENOUGH)
                .map(|(v, norm2)| unit(v, norm2))
                .expect("transverse axes need two massless momenta that are not parallel")
        };
        let e1 = first_long(axes);
        let e2 = first_long(axes.map(|v| v + e1 * dot(&v, &e1)));
        Self { e1, e2 }
    }

    /// The unit vector at azimuth `phi`: `cos φ e₁ + sin φ e₂`.
    pub fn direction(&self, phi: f64) -> Momentum {
        self.e1 * phi.cos() + self.e2 * phi.sin()
    }

    /// The azimuth in `(−π, π]` of the transverse part of `k`.
    #[cfg(test)]
    pub fn azimuth(&self, k: &Momentum) -> f64 {
        (-dot(k, &self.e2)).atan2(-dot(k, &self.e1))
    }
}

/// `1/(2(2π)³)`: the constant of `[dp_i]` in four dimensions, `1/16π²`, times
/// the `1/2π` that normalises the azimuth.
const EMISSION_MEASURE: f64 = 1.0 / (32.0 * PI * PI * PI);

/// Emission variables of a final-state pair with a final-state spectator.
///
/// The physical region is `0 < y < 1`, `0 < z̃_j < 1`. The parton `j` is soft
/// for `y → 0` and `z̃_j → 0` together; swap the roles of `i` and `j` to make
/// `i` soft at full precision.
#[derive(Clone, Copy, Debug)]
pub struct FinalFinalEmission {
    pub y: f64,
    pub z_j: f64,
    /// Azimuth of `p_i` in [`TransverseBasis::new`]`(p̃_ij, p̃_k)`.
    pub phi: f64,
}

/// A real point built from a final–final Born pair.
#[derive(Clone, Copy, Debug)]
pub struct FinalFinalReal {
    pub p_i: Momentum,
    pub p_j: Momentum,
    pub p_k: Momentum,
}

impl FinalFinalEmission {
    /// `(2π)³ [dp_i]` per unit `y`, `z̃` and `φ`, from equation `exdpi`:
    /// `dΦ(p_i, p_j, p_k; Q) = dΦ(p̃_ij, p̃_k; Q) · volume/(2π)³ · dy dz̃ dφ`, with
    /// `hard` the Born's `2 p̃_ij·p̃_k`.
    pub fn volume(hard: f64, y: f64) -> f64 {
        hard * (1.0 - y) / 4.0
    }

    /// The inverse of [`FinalFinal::map`].
    pub fn emit(&self, emitter: &Momentum, spectator: &Momentum) -> FinalFinalReal {
        let Self { y, z_j, phi } = *self;
        let z_i = 1.0 - z_j;
        let hard = 2.0 * massless_dot(emitter, spectator);
        let k_t =
            TransverseBasis::new(emitter, spectator).direction(phi) * (hard * y * z_i * z_j).sqrt();
        FinalFinalReal {
            p_i: *emitter * z_i + *spectator * (y * z_j) + k_t,
            p_j: *emitter * z_j + *spectator * (y * z_i) + k_t * -1.0,
            p_k: *spectator * (1.0 - y),
        }
    }
}

/// Emission variables of a final-state pair with an initial-state spectator.
///
/// The physical region is `0 < 1−x < 1`, `0 < z̃_j < 1`. The parton `j` is soft
/// for `x → 1` and `z̃_j → 0` together; swap the roles of `i` and `j` to make
/// `i` soft at full precision.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct FinalInitialEmission {
    pub one_minus_x: f64,
    pub z_j: f64,
    /// Azimuth of `p_i` in [`TransverseBasis::new`]`(p̃_ij, p̃_a)`.
    pub phi: f64,
}

/// A real point built from a final–initial Born pair.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct FinalInitialReal {
    pub p_i: Momentum,
    pub p_j: Momentum,
    /// The incoming momentum of the real point, `p̃_a/x`.
    pub p_a: Momentum,
    /// `[dp_i]` per unit `x`, `z̃` and `φ`, including the `(2π)` factors:
    /// `dΦ(p_i, p_j; Q + p_a) = ∫dx dΦ(p̃_ij; Q + x p_a) · weight · dz̃ dφ`
    /// at fixed `p_a`.
    pub weight: f64,
}

#[cfg(test)]
impl FinalInitialEmission {
    /// The inverse of [`FinalInitial::map`], with the weight of equation `expx`:
    /// `2 p̃_ij·p_a / (16π² · 2π)`, where `p_a` is the real point's momentum.
    pub fn emit(&self, emitter: &Momentum, spectator: &Momentum) -> FinalInitialReal {
        let Self {
            one_minus_x,
            z_j,
            phi,
        } = *self;
        let z_i = 1.0 - z_j;
        let p_a = *spectator * (1.0 - one_minus_x).recip();
        let hard = 2.0 * massless_dot(emitter, &p_a);
        let k_t = TransverseBasis::new(emitter, spectator).direction(phi)
            * (hard * one_minus_x * z_i * z_j).sqrt();
        FinalInitialReal {
            p_i: *emitter * z_i + p_a * (one_minus_x * z_j) + k_t,
            p_j: *emitter * z_j + p_a * (one_minus_x * z_i) + k_t * -1.0,
            p_a,
            weight: hard * EMISSION_MEASURE,
        }
    }
}

/// Emission variables of an initial-state emitter with a final-state spectator.
///
/// The physical region is `0 < 1−x < 1`, `0 < u < 1`. The parton `i` is
/// collinear to `a` for `u → 0`, soft for `x → 1` and `u → 0` together.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct InitialFinalEmission {
    pub one_minus_x: f64,
    pub u_i: f64,
    /// Azimuth of `p_i` in [`TransverseBasis::new`]`(p̃_ai, p̃_k)`.
    pub phi: f64,
}

/// A real point built from an initial–final Born pair.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct InitialFinalReal {
    /// The incoming momentum of the real point, `p̃_ai/x`.
    pub p_a: Momentum,
    pub p_i: Momentum,
    pub p_k: Momentum,
    /// `[dp_i]` per unit `x`, `u` and `φ`, including the `(2π)` factors:
    /// `dΦ(p_i, p_k; Q + p_a) = ∫dx dΦ(p̃_k; Q + x p_a) · weight · du dφ`
    /// at fixed `p_a`.
    pub weight: f64,
}

#[cfg(test)]
impl InitialFinalEmission {
    /// The inverse of [`InitialFinal::map`], with the weight of equation
    /// `exdpix`: `2 p̃_k·p_a / (16π² · 2π)`, where `p_a` is the real point's
    /// momentum.
    pub fn emit(&self, emitter: &Momentum, spectator: &Momentum) -> InitialFinalReal {
        let Self {
            one_minus_x,
            u_i,
            phi,
        } = *self;
        let u_k = 1.0 - u_i;
        let p_a = *emitter * (1.0 - one_minus_x).recip();
        let hard = 2.0 * massless_dot(spectator, &p_a);
        let k_t = TransverseBasis::new(emitter, spectator).direction(phi)
            * (hard * one_minus_x * u_i * u_k).sqrt();
        InitialFinalReal {
            p_a,
            p_i: *spectator * u_i + p_a * (one_minus_x * u_k) + k_t,
            p_k: *spectator * u_k + p_a * (one_minus_x * u_i) + k_t * -1.0,
            weight: hard * EMISSION_MEASURE,
        }
    }
}

/// Emission variables of an initial-state emitter with an initial-state
/// spectator.
///
/// The physical region is `0 < 1−x < 1`, `0 < ṽ < 1−x`. The parton `i` is
/// collinear to `a` for `ṽ → 0` and to `b` for `ṽ → 1−x`, soft for `x → 1`.
#[derive(Clone, Copy, Debug)]
pub struct InitialInitialEmission {
    pub one_minus_x: f64,
    pub v_i: f64,
    /// Azimuth of `p_i` in [`TransverseBasis::new`]`(p̃_ai, p_b)`.
    pub phi: f64,
}

/// A real point built from an initial–initial Born pair.
#[derive(Clone, Copy, Debug)]
pub struct InitialInitialReal {
    /// The incoming momentum of the real point, `p̃_ai/x`. The spectator's is that of
    /// the Born.
    pub p_a: Momentum,
    pub p_i: Momentum,
    /// The transformation of the remaining final state, Born to real.
    pub recoil: Recoil,
    /// `[dp_i]` per unit `x`, `ṽ` and `φ`, including the `(2π)` factors:
    /// `dΦ(p_i, k_1, …; p_a + p_b) = ∫dx dΦ(k̃_1, …; x p_a + p_b) · weight · dṽ dφ`
    /// at fixed `p_a`.
    pub weight: f64,
}

impl InitialInitialEmission {
    /// The inverse of [`InitialInitial::map`], with the weight of equation
    /// `exdpiabx`: `2 p_a·p_b / (16π² · 2π)`, where `p_a` is the real point's
    /// momentum.
    pub fn emit(&self, emitter: &Momentum, spectator: &Momentum) -> InitialInitialReal {
        let Self {
            one_minus_x,
            v_i,
            phi,
        } = *self;
        let along_a = one_minus_x - v_i;
        let p_a = *emitter * (1.0 - one_minus_x).recip();
        let p_b = *spectator;
        let hard = 2.0 * massless_dot(&p_a, &p_b);
        let k_t =
            TransverseBasis::new(emitter, &p_b).direction(phi) * (hard * along_a * v_i).sqrt();
        let p_i = p_a * along_a + p_b * v_i + k_t;
        InitialInitialReal {
            p_a,
            p_i,
            recoil: Recoil::new(*emitter + p_b, p_a + p_b + p_i * -1.0),
            weight: hard * EMISSION_MEASURE,
        }
    }
}

#[cfg(test)]
mod tests {
    use nalgebra::DMatrix;
    use rand::Rng;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    use super::*;
    use crate::phasespace::rambo::rambo_massive;

    const SQRT_S: f64 = 1000.0;

    /// A 2 → n event in a frame boosted along a random direction, so that the
    /// beams are neither back to back nor on the z axis.
    struct Event {
        p_a: Momentum,
        p_b: Momentum,
        out: Vec<Momentum>,
    }

    /// Final-state masses: three massless partons, then colourless particles,
    /// massive and massless.
    const MASSES: [f64; 6] = [0.0, 0.0, 0.0, 91.2, 0.0, 125.0];

    fn event(n_out: usize, rng: &mut ChaCha8Rng) -> Event {
        let beta = [(); 3].map(|()| rng.random_range(-0.4..0.4));
        let half = SQRT_S / 2.0;
        Event {
            p_a: Momentum::new(half, 0.0, 0.0, half).boost(beta),
            p_b: Momentum::new(half, 0.0, 0.0, -half).boost(beta),
            out: rambo_massive(SQRT_S, &MASSES[..n_out], rng)
                .into_iter()
                .map(|p| p.boost(beta))
                .collect(),
        }
    }

    /// Events with every multiplicity from 3 to 6.
    fn events(per_multiplicity: usize, seed: u64) -> impl Iterator<Item = Event> {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        (3..=6)
            .flat_map(move |n| std::iter::repeat_n(n, per_multiplicity))
            .map(move |n| event(n, &mut rng))
    }

    fn sum<'a>(momenta: impl IntoIterator<Item = &'a Momentum>) -> Momentum {
        momenta
            .into_iter()
            .fold(Momentum::new(0.0, 0.0, 0.0, 0.0), |acc, p| acc + *p)
    }

    /// Largest component of `p − q`.
    fn distance(p: &Momentum, q: &Momentum) -> f64 {
        let d = *p + *q * -1.0;
        [d.e(), d.px(), d.py(), d.pz()]
            .into_iter()
            .fold(0.0, |acc, c| acc.max(c.abs()))
    }

    /// The larger of the distances of two momenta from their limits.
    fn larger_distance(p: &Momentum, p0: &Momentum, q: &Momentum, q0: &Momentum) -> f64 {
        f64::max(distance(p, p0), distance(q, q0))
    }

    #[track_caller]
    fn assert_same(p: &Momentum, q: &Momentum, what: &str) {
        let d = distance(p, q);
        assert!(d < 1e-11 * SQRT_S, "{what}: {p} against {q}, off by {d:e}");
    }

    #[track_caller]
    fn assert_mass(p: &Momentum, mass: f64, what: &str) {
        let off = (p.m2() - mass * mass).abs();
        assert!(off < 1e-11 * SQRT_S * SQRT_S, "{what}: m² off by {off:e}");
        assert!(p.e() > 0.0, "{what}: negative energy");
    }

    #[track_caller]
    fn assert_close(got: f64, want: f64, tolerance: f64, what: &str) {
        assert!(
            (got - want).abs() <= tolerance * want.abs(),
            "{what}: {got:e} against {want:e}, relative error {:e}",
            (got / want - 1.0).abs()
        );
    }

    /// `q` is a unit spacelike vector orthogonal to the emitter.
    #[track_caller]
    fn assert_unit_transverse(q: &Momentum, emitter: &Momentum) {
        assert!((q.m2() + 1.0).abs() < 1e-7, "q² = {}", q.m2());
        let along = dot(q, emitter) / SQRT_S;
        assert!(along.abs() < 1e-7, "q·p̃ = {along:e} √s");
    }

    /// Catches: a wrong recoil coefficient in any map (momentum balance or a
    /// mass shell breaks), or a wrong length or direction of the spin vector.
    /// Blind to a wrong but self-consistent choice of the variables' names.
    #[test]
    fn mapped_points_are_on_shell_and_conserve_momentum() {
        for ev in events(50, 1) {
            let (p_i, p_j, p_k) = (ev.out[0], ev.out[1], ev.out[2]);

            let ff = FinalFinal::map(&p_i, &p_j, &p_k);
            assert_mass(&ff.emitter, 0.0, "final–final emitter");
            assert_mass(&ff.spectator, 0.0, "final–final spectator");
            assert_same(
                &sum([&ff.emitter, &ff.spectator]),
                &sum([&p_i, &p_j, &p_k]),
                "final–final",
            );
            assert_unit_transverse(&ff.q, &ff.emitter);

            let fi = FinalInitial::map(&p_i, &p_j, &ev.p_a);
            assert_mass(&fi.emitter, 0.0, "final–initial emitter");
            assert_mass(&fi.spectator, 0.0, "final–initial spectator");
            assert_same(
                &(fi.emitter + ev.p_a),
                &(p_i + p_j + fi.spectator),
                "final–initial",
            );
            assert_unit_transverse(&fi.q, &fi.emitter);

            let if_ = InitialFinal::map(&ev.p_a, &p_i, &p_k);
            assert_mass(&if_.emitter, 0.0, "initial–final emitter");
            assert_mass(&if_.spectator, 0.0, "initial–final spectator");
            assert_same(
                &(if_.spectator + ev.p_a),
                &(p_i + p_k + if_.emitter),
                "initial–final",
            );
            assert_unit_transverse(&if_.q, &if_.emitter);

            let ii = InitialInitial::map(&ev.p_a, &p_i, &ev.p_b);
            let mapped: Vec<_> = ev.out[1..].iter().map(|k| ii.recoil.apply(k)).collect();
            assert_mass(&ii.emitter, 0.0, "initial–initial emitter");
            assert_eq!(ii.spectator, ev.p_b);
            for (k, mass) in mapped.iter().zip(&MASSES[1..]) {
                assert_mass(k, *mass, "initial–initial recoil");
            }
            assert_same(
                &sum(&mapped),
                &(ii.emitter + ii.spectator),
                "initial–initial",
            );
            assert_unit_transverse(&ii.q, &ii.emitter);
        }
    }

    /// Catches: a variable computed from the wrong invariants, or with its two
    /// legs exchanged, by evaluating the paper's own expressions (`yijk`,
    /// `tilz`, `wpax`, `tilzi`, `wpaix`, `dui`, `wxiab`) with ordinary Lorentz
    /// products, and the second forms of `z̃` through the mapped momenta.
    #[test]
    fn dipole_variables_match_their_definitions() {
        for ev in events(50, 2) {
            let (p_i, p_j, p_k) = (ev.out[0], ev.out[1], ev.out[2]);
            let (a, b) = (ev.p_a, ev.p_b);
            let near = |got: f64, want: f64, what: &str| {
                assert!((got - want).abs() < 1e-10, "{what}: {got} against {want}");
            };
            let (ij, jk, ki) = (dot(&p_i, &p_j), dot(&p_j, &p_k), dot(&p_k, &p_i));
            let (ia, ja, ka) = (dot(&p_i, &a), dot(&p_j, &a), dot(&p_k, &a));

            let ff = FinalFinal::map(&p_i, &p_j, &p_k);
            near(ff.y, ij / (ij + jk + ki), "y");
            near(ff.z_i, ki / (jk + ki), "final–final z̃_i");
            near(ff.z_j, 1.0 - ff.z_i, "final–final z̃_j");
            near(
                dot(&p_i, &ff.spectator) / dot(&ff.emitter, &ff.spectator),
                ff.z_i,
                "final–final z̃_i from the mapped momenta",
            );
            assert_close(ff.pair_invariant, ij, 1e-10, "p_i·p_j");

            let fi = FinalInitial::map(&p_i, &p_j, &a);
            near(fi.x, (ia + ja - ij) / (ia + ja), "x_ij,a");
            near(fi.one_minus_x, 1.0 - fi.x, "1 − x_ij,a");
            near(fi.z_i, ia / (ia + ja), "final–initial z̃_i");
            near(fi.z_j, 1.0 - fi.z_i, "final–initial z̃_j");
            assert_close(fi.pair_invariant, ij, 1e-10, "p_i·p_j");

            let if_ = InitialFinal::map(&a, &p_i, &p_k);
            near(if_.x, (ka + ia - ki) / (ka + ia), "x_ik,a");
            near(if_.one_minus_x, 1.0 - if_.x, "1 − x_ik,a");
            near(if_.u_i, ia / (ia + ka), "u_i");
            assert_close(if_.pair_invariant, ia, 1e-10, "p_a·p_i");

            let ab = dot(&a, &b);
            let ii = InitialInitial::map(&a, &p_i, &b);
            near(ii.x, (ab - ia - dot(&p_i, &b)) / ab, "x_i,ab");
            near(ii.one_minus_x, 1.0 - ii.x, "1 − x_i,ab");
            near(ii.v_i, ia / ab, "ṽ_i");
            assert_close(ii.pair_invariant, ia, 1e-10, "p_a·p_i");
        }
    }

    /// Catches: a sign or factor in `Λ` that momentum conservation cannot see,
    /// because that only tests `Λ` on the sum of the momenta. Checks
    /// `Λᵀ g Λ = g`, `det Λ = 1`, `Λ⁰₀ ≥ 1`, `Λ K = K̃` and `Λ⁻¹ Λ = 1`.
    #[test]
    fn initial_initial_recoil_is_a_proper_lorentz_transformation() {
        for ev in events(20, 3) {
            let recoil = InitialInitial::map(&ev.p_a, &ev.out[0], &ev.p_b).recoil;
            let unit = |mu: usize| {
                let c = |nu: usize| f64::from(u8::from(mu == nu));
                Momentum::new(c(0), c(1), c(2), c(3))
            };
            let columns = [0, 1, 2, 3].map(|mu| recoil.apply(&unit(mu)));
            for mu in 0..4 {
                for nu in 0..4 {
                    let image = dot(&columns[mu], &columns[nu]);
                    let metric = dot(&unit(mu), &unit(nu));
                    assert!((image - metric).abs() < 1e-10, "g[{mu}][{nu}] → {image}");
                }
                let back = recoil.inverse().apply(&columns[mu]);
                assert!(distance(&back, &unit(mu)) < 1e-10);
            }
            let matrix = DMatrix::from_fn(4, 4, |row, col| columns[col].component(row));
            let det = matrix.determinant();
            assert!((det - 1.0).abs() < 1e-9, "det Λ = {det}");
            assert!(columns[0].e() >= 1.0 - 1e-12);
            assert_same(&recoil.apply(&recoil.from), &recoil.to, "Λ K");
        }
    }

    /// Catches: axes that are not orthonormal or not transverse, and an azimuth
    /// measured with the wrong orientation.
    #[test]
    fn transverse_axes_are_orthonormal_and_invert() {
        let on_axis = (
            Momentum::new(500.0, 0.0, 0.0, 500.0),
            Momentum::new(300.0, 0.0, 0.0, -300.0),
        );
        let pairs = events(50, 4).flat_map(|ev| {
            [
                (ev.out[0], ev.out[1]),
                (ev.p_a, ev.out[2]),
                (ev.p_a, ev.p_b),
            ]
        });
        for (p, n) in pairs.chain([on_axis]) {
            let basis = TransverseBasis::new(&p, &n);
            let TransverseBasis { e1, e2 } = basis;
            for (got, want) in [
                (e1.m2(), -1.0),
                (e2.m2(), -1.0),
                (dot(&e1, &e2), 0.0),
                (dot(&e1, &p) / p.e(), 0.0),
                (dot(&e1, &n) / n.e(), 0.0),
                (dot(&e2, &p) / p.e(), 0.0),
                (dot(&e2, &n) / n.e(), 0.0),
            ] {
                assert!((got - want).abs() < 1e-8, "{got} against {want}");
            }
            for phi in [-3.0, -1.2, 0.4, 2.9] {
                assert!((basis.azimuth(&basis.direction(phi)) - phi).abs() < 1e-8);
            }
        }
    }

    /// Catches: the loss of precision of `E E' − p⃗·p⃗'` for nearly parallel
    /// momenta, which would put an error of order one on `p_i·p_j` at an opening
    /// angle of 1e-8.
    #[test]
    fn massless_dot_is_accurate_at_small_angles() {
        for theta in [1.0, 1e-2, 1e-4, 1e-6, 1e-8] {
            let p = Momentum::new(400.0, 0.0, 0.0, 400.0);
            let q = Momentum::new(70.0, 70.0 * f64::sin(theta), 0.0, 70.0 * f64::cos(theta));
            let exact = 2.0 * 400.0 * 70.0 * f64::sin(theta / 2.0).powi(2);
            assert_close(massless_dot(&p, &q), exact, 1e-13, "p·q");
        }
        assert_eq!(
            massless_dot(
                &Momentum::new(0.0, 0.0, 0.0, 0.0),
                &Momentum::new(1.0, 0.0, 0.0, 1.0)
            ),
            0.0
        );
    }

    /// An emission variable: half the draws spread over the unit interval, half
    /// logarithmically down to 1e-10.
    fn fraction(rng: &mut ChaCha8Rng) -> f64 {
        if rng.random::<bool>() {
            rng.random_range(0.02..0.98)
        } else {
            10f64.powf(rng.random_range(-10.0..-1.0))
        }
    }

    fn azimuth_distance(a: f64, b: f64) -> f64 {
        let turn = 2.0 * PI;
        let d = (a - b).rem_euclid(turn);
        d.min(turn - d)
    }

    /// Catches: any inverse that is not the inverse of its map, in the momenta
    /// or in the variables, including deep in the soft and collinear regions.
    /// The variables come back with a relative error of rounding divided by the
    /// opening angle of the pair, the best the momenta can carry.
    #[test]
    fn map_undoes_the_inverse_up_to_the_limits() {
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        for ev in events(500, 6) {
            let (born_1, born_2) = (ev.out[0], ev.out[1]);
            // A nearly parallel Born pair amplifies rounding by itself, which is
            // not what is measured here.
            let separated = |p: &Momentum, n: &Momentum| massless_dot(p, n) > 0.01 * p.e() * n.e();
            if !(separated(&born_1, &born_2)
                && separated(&born_1, &ev.p_a)
                && separated(&born_2, &ev.p_a))
            {
                continue;
            }
            let phi = rng.random_range(-PI..PI);
            // Rounding of the momenta against a transverse momentum of
            // √(2 p̃·p̃' · product); the largest error measured is a tenth of this.
            let small = |p: &Momentum, n: &Momentum, product: f64| {
                5e-12 * SQRT_S / (2.0 * massless_dot(p, n) * product).sqrt()
            };

            let emission = FinalFinalEmission {
                y: fraction(&mut rng),
                z_j: fraction(&mut rng),
                phi,
            };
            let real = emission.emit(&born_1, &born_2);
            let back = FinalFinal::map(&real.p_i, &real.p_j, &real.p_k);
            let tolerance = small(&born_1, &born_2, emission.y * emission.z_j);
            assert_mass(&real.p_i, 0.0, "p_i");
            assert_mass(&real.p_j, 0.0, "p_j");
            assert_same(&back.emitter, &born_1, "final–final emitter");
            assert_same(&back.spectator, &born_2, "final–final spectator");
            assert_close(back.y, emission.y, tolerance, "y");
            assert_close(back.z_j, emission.z_j, tolerance, "final–final z̃_j");
            let axes = TransverseBasis::new(&back.emitter, &back.spectator);
            assert!(azimuth_distance(axes.azimuth(&real.p_i), phi) < tolerance);

            let emission = FinalInitialEmission {
                one_minus_x: fraction(&mut rng),
                z_j: fraction(&mut rng),
                phi,
            };
            let real = emission.emit(&born_1, &ev.p_a);
            let back = FinalInitial::map(&real.p_i, &real.p_j, &real.p_a);
            let tolerance = small(&born_1, &ev.p_a, emission.one_minus_x * emission.z_j);
            assert_mass(&real.p_i, 0.0, "p_i");
            assert_mass(&real.p_j, 0.0, "p_j");
            assert_same(&back.emitter, &born_1, "final–initial emitter");
            assert_same(&back.spectator, &ev.p_a, "final–initial spectator");
            assert_close(
                back.one_minus_x,
                emission.one_minus_x,
                tolerance,
                "1 − x_ij,a",
            );
            assert_close(back.z_j, emission.z_j, tolerance, "final–initial z̃_j");
            let axes = TransverseBasis::new(&back.emitter, &back.spectator);
            assert!(azimuth_distance(axes.azimuth(&real.p_i), phi) < tolerance);

            let emission = InitialFinalEmission {
                one_minus_x: fraction(&mut rng),
                u_i: fraction(&mut rng),
                phi,
            };
            let real = emission.emit(&ev.p_a, &born_2);
            let back = InitialFinal::map(&real.p_a, &real.p_i, &real.p_k);
            let tolerance = small(&ev.p_a, &born_2, emission.one_minus_x * emission.u_i);
            assert_mass(&real.p_i, 0.0, "p_i");
            assert_mass(&real.p_k, 0.0, "p_k");
            assert_same(&back.emitter, &ev.p_a, "initial–final emitter");
            assert_same(&back.spectator, &born_2, "initial–final spectator");
            assert_close(
                back.one_minus_x,
                emission.one_minus_x,
                tolerance,
                "1 − x_ik,a",
            );
            assert_close(back.u_i, emission.u_i, tolerance, "u_i");
            let axes = TransverseBasis::new(&back.emitter, &back.spectator);
            assert!(azimuth_distance(axes.azimuth(&real.p_i), phi) < tolerance);

            let one_minus_x = fraction(&mut rng);
            let emission = InitialInitialEmission {
                one_minus_x,
                v_i: one_minus_x * fraction(&mut rng),
                phi,
            };
            let real = emission.emit(&ev.p_a, &ev.p_b);
            let back = InitialInitial::map(&real.p_a, &real.p_i, &ev.p_b);
            let tolerance = small(&ev.p_a, &ev.p_b, emission.v_i);
            assert_mass(&real.p_i, 0.0, "p_i");
            assert_same(&back.emitter, &ev.p_a, "initial–initial emitter");
            assert_same(&back.spectator, &ev.p_b, "initial–initial spectator");
            assert_close(back.one_minus_x, one_minus_x, tolerance, "1 − x_i,ab");
            assert_close(back.v_i, emission.v_i, tolerance, "ṽ_i");
            let axes = TransverseBasis::new(&back.emitter, &back.spectator);
            assert!(azimuth_distance(axes.azimuth(&real.p_i), phi) < tolerance);
            let recoiled: Vec<_> = ev.out.iter().map(|k| real.recoil.apply(k)).collect();
            assert_same(
                &(sum(&recoiled) + real.p_i),
                &(real.p_a + ev.p_b),
                "initial–initial real point",
            );
            for (k, born) in recoiled.iter().zip(&ev.out) {
                assert_same(&back.recoil.apply(k), born, "initial–initial recoil");
            }
        }
    }

    /// The converse of the test above, starting from real points that no inverse
    /// built. Catches: an inverse that covers only part of the real phase space,
    /// for instance one that drops the azimuth or fixes its sign.
    #[test]
    fn inverse_undoes_the_map() {
        for ev in events(200, 7) {
            let (p_i, p_j, p_k) = (ev.out[0], ev.out[1], ev.out[2]);

            let ff = FinalFinal::map(&p_i, &p_j, &p_k);
            let real = FinalFinalEmission {
                y: ff.y,
                z_j: ff.z_j,
                phi: TransverseBasis::new(&ff.emitter, &ff.spectator).azimuth(&p_i),
            }
            .emit(&ff.emitter, &ff.spectator);
            assert_same(&real.p_i, &p_i, "final–final p_i");
            assert_same(&real.p_j, &p_j, "final–final p_j");
            assert_same(&real.p_k, &p_k, "final–final p_k");

            let fi = FinalInitial::map(&p_i, &p_j, &ev.p_a);
            let real = FinalInitialEmission {
                one_minus_x: fi.one_minus_x,
                z_j: fi.z_j,
                phi: TransverseBasis::new(&fi.emitter, &fi.spectator).azimuth(&p_i),
            }
            .emit(&fi.emitter, &fi.spectator);
            assert_same(&real.p_i, &p_i, "final–initial p_i");
            assert_same(&real.p_j, &p_j, "final–initial p_j");
            assert_same(&real.p_a, &ev.p_a, "final–initial p_a");

            let if_ = InitialFinal::map(&ev.p_a, &p_i, &p_k);
            let real = InitialFinalEmission {
                one_minus_x: if_.one_minus_x,
                u_i: if_.u_i,
                phi: TransverseBasis::new(&if_.emitter, &if_.spectator).azimuth(&p_i),
            }
            .emit(&if_.emitter, &if_.spectator);
            assert_same(&real.p_a, &ev.p_a, "initial–final p_a");
            assert_same(&real.p_i, &p_i, "initial–final p_i");
            assert_same(&real.p_k, &p_k, "initial–final p_k");

            let ii = InitialInitial::map(&ev.p_a, &p_i, &ev.p_b);
            let real = InitialInitialEmission {
                one_minus_x: ii.one_minus_x,
                v_i: ii.v_i,
                phi: TransverseBasis::new(&ii.emitter, &ii.spectator).azimuth(&p_i),
            }
            .emit(&ii.emitter, &ii.spectator);
            assert_same(&real.p_a, &ev.p_a, "initial–initial p_a");
            assert_same(&real.p_i, &p_i, "initial–initial p_i");
            for k in &ev.out[1..] {
                assert_same(
                    &real.recoil.apply(&ii.recoil.apply(k)),
                    k,
                    "initial–initial recoil",
                );
            }
        }
    }

    /// The distance from the limiting configuration must fall as `power` of the
    /// approach parameter.
    #[track_caller]
    fn assert_falls(power: f64, what: &str, distance_at: impl Fn(f64) -> f64) {
        let first = distance_at(1e-3);
        let last = distance_at(1e-5);
        let slope = (first / last).log10() / 2.0;
        assert!(
            (slope - power).abs() < 0.05,
            "{what}: {first:e} → {last:e}, slope {slope} against {power}"
        );
    }

    /// Catches: a map that is conserving and on shell but tends to the wrong
    /// Born point, such as one with emitter and spectator exchanged. In the soft
    /// limit (`dsoft`) every surviving leg must return to itself.
    #[test]
    fn soft_limits_return_the_point_without_the_soft_leg() {
        for ev in events(5, 8) {
            let (soft, p_i, p_k) = (ev.out[0], ev.out[1], ev.out[2]);
            assert_falls(1.0, "final–final", |scale| {
                let m = FinalFinal::map(&p_i, &(soft * scale), &p_k);
                larger_distance(&m.emitter, &p_i, &m.spectator, &p_k)
            });
            assert_falls(1.0, "final–initial", |scale| {
                let m = FinalInitial::map(&p_i, &(soft * scale), &ev.p_a);
                larger_distance(&m.emitter, &p_i, &m.spectator, &ev.p_a)
            });
            assert_falls(1.0, "initial–final", |scale| {
                let m = InitialFinal::map(&ev.p_a, &(soft * scale), &p_k);
                larger_distance(&m.emitter, &ev.p_a, &m.spectator, &p_k)
            });
            assert_falls(1.0, "initial–initial", |scale| {
                let m = InitialInitial::map(&ev.p_a, &(soft * scale), &ev.p_b);
                ev.out[1..]
                    .iter()
                    .map(|k| distance(&m.recoil.apply(k), k))
                    .fold(distance(&m.emitter, &ev.p_a), f64::max)
            });
        }
    }

    /// Catches: a map whose collinear limit is not the parent parton (`dcoll`)
    /// with the spectator untouched. The real points are built from `clim` and
    /// `calim`, with an auxiliary vector unrelated to the spectator, so the
    /// inverse maps are not involved.
    #[test]
    fn collinear_limits_return_the_parent() {
        for ev in events(5, 9) {
            let (parent, p_k, n) = (ev.out[0], ev.out[1], ev.out[2]);
            let z = 0.3;
            let direction = TransverseBasis::new(&parent, &n).direction(0.7);
            let split = |scale: f64| {
                let k_t = direction * (scale * SQRT_S);
                let k_t2 = (scale * SQRT_S).powi(2);
                let along_n = |fraction: f64| n * (k_t2 / fraction / (2.0 * dot(&parent, &n)));
                (
                    parent * z + k_t + along_n(z),
                    parent * (1.0 - z) + k_t * -1.0 + along_n(1.0 - z),
                )
            };
            assert_falls(2.0, "final–final", |scale| {
                let (p_i, p_j) = split(scale);
                let m = FinalFinal::map(&p_i, &p_j, &p_k);
                larger_distance(&m.emitter, &parent, &m.spectator, &p_k)
            });
            assert_falls(2.0, "final–initial", |scale| {
                let (p_i, p_j) = split(scale);
                let m = FinalInitial::map(&p_i, &p_j, &ev.p_a);
                larger_distance(&m.emitter, &parent, &m.spectator, &ev.p_a)
            });

            let x = 0.6;
            let direction = TransverseBasis::new(&ev.p_a, &n).direction(0.7);
            let radiate = |scale: f64| {
                let k_t2 = (scale * SQRT_S).powi(2);
                ev.p_a * (1.0 - x)
                    + direction * (scale * SQRT_S)
                    + n * (k_t2 / (1.0 - x) / (2.0 * dot(&ev.p_a, &n)))
            };
            let born = ev.p_a * x;
            assert_falls(1.0, "initial–final emitter", |scale| {
                let m = InitialFinal::map(&ev.p_a, &radiate(scale), &p_k);
                larger_distance(&m.emitter, &born, &m.spectator, &p_k)
            });
            assert_falls(1.0, "initial–initial emitter", |scale| {
                let m = InitialInitial::map(&ev.p_a, &radiate(scale), &ev.p_b);
                f64::max(
                    distance(&m.emitter, &born),
                    distance(
                        &m.recoil.apply(&(ev.p_a + ev.p_b + radiate(scale) * -1.0)),
                        &(born + ev.p_b),
                    ),
                )
            });
        }
    }

    /// `|det ∂f/∂v|` by central differences.
    fn jacobian(v: &[f64], f: impl Fn(&[f64]) -> Vec<f64>) -> f64 {
        const STEP: f64 = 1e-5;
        let n = v.len();
        let columns: Vec<Vec<f64>> = (0..n)
            .map(|column| {
                let h = STEP * v[column].abs().max(0.1);
                let shifted = |by: f64| {
                    let mut w = v.to_vec();
                    w[column] += by;
                    f(&w)
                };
                shifted(h)
                    .iter()
                    .zip(shifted(-h))
                    .map(|(up, down)| (up - down) / (2.0 * h))
                    .collect()
            })
            .collect();
        DMatrix::from_fn(n, n, |row, col| columns[col][row])
            .determinant()
            .abs()
    }

    fn on_shell(p: &[f64]) -> Momentum {
        Momentum::from_pxpypzmass(p[0], p[1], p[2], 0.0)
    }

    fn spatial<'a>(momenta: impl IntoIterator<Item = &'a Momentum>) -> Vec<f64> {
        momenta
            .into_iter()
            .flat_map(|p| [p.px(), p.py(), p.pz()])
            .collect()
    }

    /// `d³p / ((2π)³ 2E)` per `d³p`.
    fn one_particle(p: &Momentum) -> f64 {
        1.0 / ((2.0 * PI).powi(3) * 2.0 * p.e())
    }

    /// Catches: any error in a phase-space weight, normalisation and variable
    /// dependence alike, point by point. The momentum-conserving delta function
    /// is the same on both sides of `psfac`, `psconv`, `psconva` and
    /// `psconvab`, so each identity reduces to the determinant of the map
    /// between the free variables, taken here numerically.
    #[test]
    fn weights_factorise_the_phase_space() {
        let mut rng = ChaCha8Rng::seed_from_u64(10);
        for ev in events(10, 11) {
            let (born_1, born_2, p_a, p_b) = (ev.out[0], ev.out[1], ev.p_a, ev.p_b);
            let draw = [(); 2].map(|()| rng.random_range(0.1..0.9));
            let phi = rng.random_range(-PI..PI);

            let emit = |v: &[f64]| {
                FinalFinalEmission {
                    y: v[6],
                    z_j: v[7],
                    phi: v[8],
                }
                .emit(&on_shell(&v[..3]), &on_shell(&v[3..6]))
            };
            let mut v = spatial([&born_1, &born_2]);
            v.extend([draw[0], draw[1], phi]);
            let real = emit(&v);
            let determinant = jacobian(&v, |v| {
                let real = emit(v);
                spatial([&real.p_i, &real.p_j, &real.p_k])
            });
            let measure = determinant
                * one_particle(&real.p_i)
                * one_particle(&real.p_j)
                * one_particle(&real.p_k)
                / (one_particle(&born_1) * one_particle(&born_2));
            let hard = 2.0 * dot(&born_1, &born_2);
            let weight = FinalFinalEmission::volume(hard, draw[0]) * (2.0 * PI).powi(-3);
            assert_close(weight, measure, 1e-6, "final–final weight");

            // The incoming momentum of the real point is held fixed, so the
            // Born one is x·p_a.
            let emit = |v: &[f64]| {
                FinalInitialEmission {
                    one_minus_x: v[3],
                    z_j: v[4],
                    phi: v[5],
                }
                .emit(&on_shell(&v[..3]), &(p_a * (1.0 - v[3])))
            };
            let mut v = spatial([&born_1]);
            v.extend([draw[0], draw[1], phi]);
            let real = emit(&v);
            assert_same(&real.p_a, &p_a, "p_a");
            let determinant = jacobian(&v, |v| {
                let real = emit(v);
                spatial([&real.p_i, &real.p_j])
            });
            let measure = determinant * one_particle(&real.p_i) * one_particle(&real.p_j)
                / one_particle(&born_1);
            assert_close(real.weight, measure, 1e-6, "final–initial weight");

            let emit = |v: &[f64]| {
                InitialFinalEmission {
                    one_minus_x: v[3],
                    u_i: v[4],
                    phi: v[5],
                }
                .emit(&(p_a * (1.0 - v[3])), &on_shell(&v[..3]))
            };
            let real = emit(&v);
            let determinant = jacobian(&v, |v| {
                let real = emit(v);
                spatial([&real.p_i, &real.p_k])
            });
            let measure = determinant * one_particle(&real.p_i) * one_particle(&real.p_k)
                / one_particle(&born_1);
            assert_close(real.weight, measure, 1e-6, "initial–final weight");

            // The recoil is a Lorentz transformation, under which d³k/2E is
            // invariant, so only p_i contributes.
            let emit = |v: &[f64]| {
                InitialInitialEmission {
                    one_minus_x: v[0],
                    v_i: v[1],
                    phi: v[2],
                }
                .emit(&(p_a * (1.0 - v[0])), &p_b)
            };
            let v = [draw[0], draw[0] * draw[1], phi];
            let real = emit(&v);
            let determinant = jacobian(&v, |v| spatial([&emit(v).p_i]));
            let measure = determinant * one_particle(&real.p_i);
            assert_close(real.weight, measure, 1e-6, "initial–initial weight");
        }
    }
}

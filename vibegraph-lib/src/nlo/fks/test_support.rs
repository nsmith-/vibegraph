//! What the tests of the FKS pieces share: quadrature of a subtracted sector whose
//! matrix element is a closed form.

use std::f64::consts::PI;

use super::limits::{LinkedBorn, Measure, PointMeasures, Splitting, Subtraction};
use crate::helas::LorentzVector;
use crate::nlo::insertion::distribution::integrate;
use crate::nlo::insertion::kernels::Parton;

pub type Momentum = LorentzVector<f64>;

/// Settings of the subtraction on which no total may depend: those of aMC@NLO, the
/// distributions over the whole range, and three in which the counter-events are active
/// in a wider or narrower range than the distribution is defined with.
pub const SETTINGS: [Subtraction; 5] = [
    setting(0.5, 1.0, 0.5, 1.0),
    setting(1.0, 2.0, 1.0, 2.0),
    setting(0.3, 0.4, 0.5, 1.0),
    setting(0.3, 0.4, 0.3, 0.4),
    setting(0.7, 1.5, 0.2, 0.5),
];

const fn setting(xi_cut: f64, delta: f64, soft_range: f64, collinear_range: f64) -> Subtraction {
    Subtraction {
        xi_cut,
        delta_initial: delta,
        delta_final: delta,
        soft_range,
        collinear_range,
    }
}

/// Both have to be finite: an infinite `want` would make the tolerance infinite.
pub fn close(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        got.is_finite() && want.is_finite(),
        "{what}: {got} against {want}"
    );
    let scale = want.abs().max(1.0);
    assert!(
        (got - want).abs() <= tolerance * scale,
        "{what}: {got} against {want}, off {:.2e}",
        (got - want) / scale
    );
}

/// A direction with polar angle given by `1 − cos θ`, as a lightlike vector.
pub fn towards(one_minus_cos: f64, phi: f64) -> Momentum {
    let sin = (one_minus_cos * (2.0 - one_minus_cos)).sqrt();
    Momentum::new(1.0, sin * phi.cos(), sin * phi.sin(), 1.0 - one_minus_cos)
}

/// Two partons of one kind back to back along `z` at `ŝ = s`, made by or making a
/// colourless system, with `B = 1`.
pub struct PartonPair {
    momenta: Vec<Momentum>,
    partons: Vec<Option<Parton>>,
    n_in: usize,
    linked: [f64; 1],
}

impl PartonPair {
    pub fn incoming(parton: Parton, s: f64) -> Self {
        let e = 0.5 * s.sqrt();
        Self {
            momenta: vec![towards(0.0, 0.0) * e, towards(2.0, 0.0) * e],
            partons: vec![Some(parton); 2],
            n_in: 2,
            linked: [-parton.casimir()],
        }
    }

    /// The colourless parent is leg 0.
    pub fn outgoing(parton: Parton, s: f64) -> Self {
        let pair = Self::incoming(parton, s);
        let parent = pair.momenta[0] + pair.momenta[1];
        Self {
            momenta: [vec![parent], pair.momenta].concat(),
            partons: [vec![None], pair.partons].concat(),
            n_in: 1,
            linked: pair.linked,
        }
    }

    pub fn born(&self) -> LinkedBorn<'_> {
        LinkedBorn {
            momenta: &self.momenta,
            n_in: self.n_in,
            partons: &self.partons,
            born: 1.0,
            linked: &self.linked,
        }
    }
}

/// `S σ̂/g_s²` of a sector at its four configurations. The arguments are `ξ` and `1 − y`.
pub struct Sector<'a> {
    pub splitting: Splitting,
    pub xi_max: f64,
    pub event: &'a dyn Fn(f64, f64) -> f64,
    pub soft: &'a dyn Fn(f64) -> f64,
    pub collinear: &'a dyn Fn(f64) -> f64,
    pub soft_collinear: f64,
    /// `ŝ` at `ξ`.
    pub s: &'a dyn Fn(f64) -> f64,
    /// What multiplies `|M|² ξ dξ dy`, relative to the Born cross section.
    pub jacobian: &'a dyn Fn(f64, f64) -> f64,
}

impl Sector<'_> {
    fn point(&self, xi: f64, one_minus_y: f64) -> PointMeasures {
        let at = |xi: f64, one_minus_y: f64| Measure {
            xi,
            xi_max: self.xi_max,
            range: self.xi_max,
            jacobian: (self.jacobian)(xi, one_minus_y),
            s: (self.s)(xi),
        };
        PointMeasures {
            one_minus_y,
            event: at(xi, one_minus_y),
            soft: at(0.0, one_minus_y),
            collinear: at(xi, 0.0),
            soft_collinear: at(0.0, 0.0),
        }
    }

    /// The subtracted real term in units of `α_s/2π`, plus `remnant` of every point over
    /// `g_s²`.
    pub fn integrate(
        &self,
        parameters: &Subtraction,
        remnant: impl Fn(&PointMeasures) -> f64,
    ) -> f64 {
        let integrand = |xi: f64, one_minus_y: f64| {
            let point = self.point(xi, one_minus_y);
            let f = parameters.prefactors(self.splitting, &point);
            f.real * (self.event)(xi, one_minus_y)
                - f.soft * (self.soft)(one_minus_y)
                - f.collinear * (self.collinear)(xi)
                + f.soft_collinear * self.soft_collinear
                + remnant(&point)
        };
        // The counter-events switch off at the ends of their ranges.
        let xi_ends = ends(self.xi_max, parameters.soft_range);
        let y_ends = ends(2.0, parameters.collinear_range);
        let over_xi = |one_minus_y: f64| -> f64 {
            let pieces = xi_ends.windows(2);
            pieces
                .map(|e| integrate(e[0], e[1], |xi| integrand(xi, one_minus_y)))
                .sum()
        };
        let sum: f64 = y_ends
            .windows(2)
            .map(|e| integrate(e[0], e[1], over_xi))
            .sum();
        sum * 8.0 * PI * PI / self.xi_max
    }
}

fn ends(end: f64, middle: f64) -> Vec<f64> {
    if middle < end {
        vec![0.0, middle, end]
    } else {
        vec![0.0, end]
    }
}

/// `(k_i·k_j)/(k_i·k_l)` to the power of the sector functions.
pub fn ratio(ij: f64, il: f64) -> f64 {
    (ij / il).powf(1.5)
}

/// `loop_sm` of the MadGraph submodule under its default restriction.
#[cfg(feature = "extended-validation")]
pub fn loop_sm() -> crate::ufo::loop_model::LoopModel {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../research/refs/mg5amcnlo/models/loop_sm");
    crate::ufo::loop_model::LoopModel::load(&path, None).unwrap()
}

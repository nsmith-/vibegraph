//! The three modulations of the counterterm: `D` shapes the shower's starting scale,
//! `Π` hands soft emissions to S events, and the `G` functions replace the counterterm
//! by the FKS limits near the corners of phase space.

use super::scale::ScaleRange;

/// `t^p/(t^p + (1−t)^p)` for `t` in `[0, 1]` (`emscafun`, with `p = 2α`).
fn smooth_step(t: f64, power: f64) -> f64 {
    let rising = t.powf(power);
    rising / (rising + (1.0 - t).powf(power))
}

/// `1 − smooth_step(t)`, which keeps its digits where it is small.
fn falling_step(t: f64, power: f64) -> f64 {
    smooth_step(1.0 - t, power)
}

/// `D(q)`: the fraction of S events whose shower starts above the hardness `q`
/// (`emscwgt` of `xmcsubt`).
///
/// It is the survival function of [`ScaleRange::draw`], which it has to stay: the
/// counterterm is the shower's emission rate averaged over its starting scale. In a
/// [sharp](ScaleRange::is_sharp) range it is a step at the upper end, that end included.
pub fn starting_scale_damping(hardness: f64, range: &ScaleRange) -> f64 {
    if range.is_sharp() {
        return if hardness <= range.max { 1.0 } else { 0.0 };
    }
    let position = (hardness - range.min) / (range.max - range.min);
    falling_step(position.clamp(0.0, 1.0), 2.0)
}

/// Below this hardness the real emission belongs to S events altogether, GeV.
const NO_EMISSION_LOWER: f64 = 0.5;
/// Above this hardness the real emission belongs to H events altogether, GeV.
const NO_EMISSION_UPPER: f64 = 10.0;

/// `Π(q)`: the smooth stand-in for the shower's no-emission probability that multiplies
/// the counterterm and the H event's real matrix element (`bogus_probne_fun`).
pub fn no_emission(hardness: f64) -> f64 {
    let above = (hardness - NO_EMISSION_LOWER) / (NO_EMISSION_UPPER - NO_EMISSION_LOWER);
    smooth_step(above.clamp(0.0, 1.0), 4.0)
}

/// A function of `|w|` that is 1 away from `|w| = 1` and falls to 0 before it
/// (`gfunction`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerFunction {
    /// Steepness, at least 1; negative for the constant 1.
    pub alpha: f64,
    /// Its size is the width over which the function falls: over `[1 − |β|, 1]` if
    /// `beta` is negative, over `[1 − δ|β|, 1]` if positive.
    pub beta: f64,
    /// Read only for a positive `beta`.
    pub delta: f64,
}

/// `|w|` from which a [`CornerFunction`] is exactly zero.
const CORNER: f64 = 0.99;

impl CornerFunction {
    /// Its value at `w`. It drops from 0.012 to 0 at `|w| = 0.99` for the default
    /// parameters.
    pub fn at(&self, w: f64) -> f64 {
        /// The falling edge starts at least this far below 1.
        const NARROWEST: f64 = 1e-5;
        if self.alpha <= 0.0 {
            return 1.0;
        }
        let w = w.abs();
        let lowest = if self.beta < 0.0 {
            0.0
        } else {
            (1.0 - self.delta).max(0.0)
        };
        let edge = (1.0 - (1.0 - lowest) * self.beta.abs()).min(1.0 - NARROWEST);
        if w >= CORNER {
            0.0
        } else if w > edge {
            falling_step((w - edge) / (1.0 - edge), 2.0 * self.alpha)
        } else {
            1.0
        }
    }
}

/// The parameters of the `G` functions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerParameters {
    /// Of `G_s`, a function of `x = 1 − ξ`.
    pub soft: CornerFunction,
    /// Of `G_c`, a function of `y`.
    pub collinear: CornerFunction,
    /// Of `1 − G_a`, a function of `y`; `None` switches the azimuthal kernel off.
    pub azimuthal: Option<CornerFunction>,
}

impl Default for CornerParameters {
    /// What aMC@NLO's run interface writes (`amcatnlo_run_interface.py`, "alpha, beta
    /// for Gsoft" and "for Gazi") and what `xmcsubt` fixes for `G_c`.
    fn default() -> Self {
        let function = |delta| CornerFunction {
            alpha: 1.0,
            beta: -0.1,
            delta,
        };
        Self {
            soft: function(2.0),
            collinear: function(1.0),
            azimuthal: Some(function(1.0)),
        }
    }
}

/// The values of the `G` functions at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerFactors {
    /// `G_s`: multiplies `K` and `K̃`. The FKS soft limit comes in with
    /// `(1 − G_s) Π`.
    pub soft: f64,
    /// `G_c`: multiplies neither kernel. The FKS collinear and soft-collinear limits
    /// come in with `(1 − G_c)(1 − G_s) Π`.
    pub collinear: f64,
    /// `G_a`: multiplies `K̃` besides `G_s`, so that the azimuthal kernel is there only
    /// near the collinear axes.
    pub azimuthal: f64,
}

impl CornerParameters {
    /// `gfactsf`, `gfactcl` and `gfactazi` of `xmcsubt`. `G_s` is 1 where the radiated
    /// parton is a quark, which has no soft singularity.
    ///
    /// `G_c` and `G_a` read `|y|`, so they act at `y = −1` too, where nothing is
    /// singular.
    pub fn at(&self, x: f64, y: f64, radiates_gluon: bool) -> CornerFactors {
        CornerFactors {
            soft: if radiates_gluon { self.soft.at(x) } else { 1.0 },
            collinear: self.collinear.at(y),
            azimuthal: self.azimuthal.map_or(0.0, |g| 1.0 - g.at(y)),
        }
    }
}

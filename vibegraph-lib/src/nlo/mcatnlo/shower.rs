//! Pythia 8's evolution variables as functions of the FKS ones, and its dead zones.
//!
//! With `x = 1 − ξ` and, for a final emitter, `M²` the squared mass of everything that
//! recoils and `w = 2 p_i·p_j`:
//!
//! | emitter | `z` | `ξ_sh` (evolution variable, GeV²) |
//! |---|---|---|
//! | incoming | `x` | `s ξ² (1−y)/2` |
//! | outgoing | `1 − sξ/(s + w − M²)` | `z(1−z) w` |
//!
//! Neither depends on the colour partner: Pythia recoils incoming emitters against the
//! whole final state, and outgoing ones likewise under global recoil.

/// The radiation variables of one FKS pair at a real phase-space point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radiation {
    /// Squared partonic energy of the real event.
    pub s: f64,
    /// `ξ = 2E_i/√s`, between 0 and 1.
    pub xi: f64,
    /// `1 − cos θ_ij`, between 0 and 2; a number of its own so that it keeps its
    /// precision in the collinear limit.
    pub one_minus_y: f64,
}

impl Radiation {
    /// `x = 1 − ξ`.
    pub fn x(&self) -> f64 {
        1.0 - self.xi
    }

    /// `y = cos θ_ij`.
    pub fn y(&self) -> f64 {
        1.0 - self.one_minus_y
    }
}

/// Which side of the process the father is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Emitter {
    Initial,
    /// A massless outgoing emitter recoiling against a system of squared mass
    /// `recoil_m2 = (p₁ + p₂ − p_i − p_j)²`. A real point has `recoil_m2 ≤ s(1 − ξ)`.
    Final {
        recoil_m2: f64,
    },
}

/// Pythia 8's description of the splitting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowerVariables {
    /// Momentum fraction: of the parton entering the Born for an incoming emitter, of
    /// the sister `j` for an outgoing one.
    pub z: f64,
    /// `1 − z`, without cancellation.
    pub one_minus_z: f64,
    /// `ξ_sh`: the squared transverse momentum the shower is ordered in.
    pub evolution: f64,
    /// `|∂(z, ξ_sh)/∂(x, y)|`.
    pub jacobian: f64,
}

impl ShowerVariables {
    /// `qMC = √ξ_sh`, the hardness that every modulation and dead zone is a function of.
    pub fn hardness(&self) -> f64 {
        self.evolution.sqrt()
    }
}

/// `2 p_i·p_j` and what goes with it for a final emitter.
pub(super) struct FinalInvariants {
    /// `s x − M²`; proportional to the sister's energy.
    pub sister: f64,
    /// `2 − ξ(1−y)`.
    pub angular: f64,
    /// `w = 2 p_i·p_j`.
    pub pair: f64,
    /// `s + w − M²`.
    pub total: f64,
}

impl FinalInvariants {
    /// `kinematics_driver`, branch `ileg = 4`, with
    /// `x_ij = 2E_j/√s = 2 (s x − M²)/(s (2 − ξ(1−y)))`.
    pub fn new(recoil_m2: f64, radiation: &Radiation) -> Self {
        let Radiation { s, xi, one_minus_y } = *radiation;
        let sister = (s - recoil_m2) - s * xi;
        let angular = 2.0 - xi * one_minus_y;
        let pair = xi * one_minus_y * sister / angular;
        Self {
            sister,
            angular,
            pair,
            total: (s - recoil_m2) + pair,
        }
    }
}

impl Emitter {
    /// `zPY8`, `xiPY8`, `xjacPY8_xiztoxy` and the `qMC` of `kinematics_driver`.
    ///
    /// MadGraph switches to the leading soft form for `ξ < 1e-5` and to the leading
    /// collinear one for `1 − y < 1e-5`. The expressions here have no cancellation to
    /// avoid there, so they hold up to the edges, and agree with those forms to
    /// `O(ξ)` and `O(1 − y)`.
    pub fn variables(self, radiation: &Radiation) -> ShowerVariables {
        let Radiation { s, xi, one_minus_y } = *radiation;
        match self {
            Self::Initial => ShowerVariables {
                z: radiation.x(),
                one_minus_z: xi,
                evolution: 0.5 * s * xi * xi * one_minus_y,
                jacobian: 0.5 * s * xi * xi,
            },
            Self::Final { recoil_m2 } => {
                let FinalInvariants {
                    sister,
                    angular,
                    pair,
                    total,
                } = FinalInvariants::new(recoil_m2, radiation);
                let z = (sister + pair) / total;
                let one_minus_z = s * xi / total;
                // `dinvariants_dFKS`: |∂w/∂y| = 2ξ(s x − M²)/(2 − ξ(1−y))².
                let pair_slope = 2.0 * xi * sister / (angular * angular);
                ShowerVariables {
                    z,
                    one_minus_z,
                    evolution: z * one_minus_z * pair,
                    jacobian: s / total * pair_slope * z * one_minus_z,
                }
            }
        }
    }

    /// The range of `z` the shower can reach at the evolution scale of `variables`
    /// (`get_dead_zone`, the `PYTHIA8` branch).
    ///
    /// It holds every real point: for an incoming emitter it reads
    /// `ξ_sh ≤ s ξ²`, for an outgoing one `(1−y) ≤ 2` and `w ≤ (√s − M)²`.
    pub fn z_range(self, radiation: &Radiation, variables: &ShowerVariables) -> (f64, f64) {
        let s = radiation.s;
        match self {
            Self::Initial => {
                // Pythia 8 `SimpleSpaceShower.cc`, `zMaxAbs`.
                let ratio = variables.evolution / (variables.z * s);
                let quarter = 0.25 * ratio;
                let excluded = ratio.sqrt() * ((1.0 + quarter).sqrt() - quarter.sqrt());
                (0.0, 1.0 - excluded)
            }
            Self::Final { recoil_m2 } => {
                let FinalInvariants { pair, total, .. } =
                    FinalInvariants::new(recoil_m2, radiation);
                let dipole = global_dipole_mass(s, recoil_m2);
                // The roots of z(1−z) = c, `c` rounded back below its bound of 1/4.
                let root = |c: f64| (1.0 - 4.0 * c).max(0.0).sqrt();
                let narrowest = root(s * pair / (total * total))
                    .min(root(variables.evolution / dipole.powi(2)));
                (0.5 * (1.0 - narrowest), 0.5 * (1.0 + narrowest))
            }
        }
    }
}

/// `√s − M`: the largest mass the splitting pair can have under global recoil.
fn global_dipole_mass(s: f64, recoil_m2: f64) -> f64 {
    s.sqrt() - recoil_m2.max(0.0).sqrt()
}

/// Lower bound of every scale handed to the shower (`scaleMCcut`), GeV.
pub const SHOWER_CUTOFF: f64 = 3.0;

/// The scales that bound the shower's first emission from one father–partner pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmissionBounds {
    /// Upper end of the starting scale's range, [`ScaleRange::max`](super::scale::ScaleRange).
    pub scale_max: f64,
    /// Starting scale of an S event before its shape,
    /// [`ShowerScales::s_event`](super::scale::ShowerScales).
    pub s_event: f64,
    /// `2 p̄_father·p̄_partner` at the Born. Not read for an incoming emitter.
    pub born_dipole_m2: f64,
}

/// The hardness above which the shower does not emit: the scale-dependent dead zone of
/// `get_dead_zone`, never below [`SHOWER_CUTOFF`].
///
/// For an outgoing emitter Pythia starts at no more than half the mass of the Born
/// dipole, and of the global one.
pub fn hardest_emission(emitter: Emitter, s: f64, bounds: &EmissionBounds) -> f64 {
    let start = match emitter {
        Emitter::Initial => bounds.scale_max,
        Emitter::Final { recoil_m2 } => bounds
            .scale_max
            .min(0.5 * bounds.born_dipole_m2.max(0.0).sqrt())
            .min(0.5 * global_dipole_mass(s, recoil_m2)),
    };
    start.min(bounds.s_event).max(SHOWER_CUTOFF)
}

/// `Θ_c`: whether the shower started from an S event can make this emission
/// (`lzone` of `get_dead_zone`).
///
/// The condition on [`Emitter::z_range`] is left out because it excludes no real point.
pub fn is_reachable(
    emitter: Emitter,
    s: f64,
    variables: &ShowerVariables,
    bounds: &EmissionBounds,
) -> bool {
    variables.hardness() <= hardest_emission(emitter, s, bounds)
}

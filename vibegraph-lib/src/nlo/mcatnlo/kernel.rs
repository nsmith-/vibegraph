//! The shower's splitting kernels in FKS variables.
//!
//! [`ShowerKernel::average`] is `K = ξ²(1−y) · (what multiplies the Born)`: the
//! splitting function over the evolution variable, times the Jacobian from the shower's
//! variables to the FKS ones and the ratio of phase-space factors. The `ξ²(1−y)` is the
//! factor FKS subtraction takes out of the real matrix element, so `K` is finite in
//! every limit.
//!
//! No damping, no dead zone and no Born is in here.

use std::f64::consts::PI;

use super::shower::{FinalInvariants, Radiation};
use crate::nlo::dipole::kernels::{FinalSplitting, InitialSplitting, C_A, C_F, T_R};

/// The two parts of a kernel, for one of the father's colour lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShowerKernel {
    /// `K`, which multiplies the Born.
    pub average: f64,
    /// `K̃`, which multiplies the [spin-correlated
    /// Born](super::colour::azimuthal_born); zero for a quark father.
    pub azimuthal: f64,
}

/// `(1−z) P(z)` and `(1−z) Q(z)`: the unregularised splitting function and its azimuthal
/// partner, with the soft pole taken out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Reduced {
    pub average: f64,
    pub azimuthal: f64,
}

impl Reduced {
    fn quark(average: f64) -> Self {
        Self {
            average,
            azimuthal: 0.0,
        }
    }

    fn gluon_to_gluons(z: f64, w: f64) -> f64 {
        2.0 * C_A * (w * w / z + z + z * w * w)
    }

    fn gluon_to_quarks(z: f64, w: f64) -> f64 {
        T_R * (z * z + w * w) * w
    }

    fn quark_to_quark(z: f64) -> f64 {
        C_F * (1.0 + z * z)
    }

    /// `AP_reduced` and `Qterms_reduced_spacelike` of `fks_singular.f`; `z` is the
    /// fraction carried into the Born and `w = 1 − z`.
    pub fn initial(splitting: InitialSplitting, z: f64, w: f64) -> Self {
        match splitting {
            InitialSplitting::QuarkToQuark => Self::quark(Self::quark_to_quark(z)),
            InitialSplitting::GluonToQuark => Self::quark(Self::gluon_to_quarks(z, w)),
            InitialSplitting::QuarkToGluon => Self {
                average: C_F * (1.0 + w * w) * w / z,
                azimuthal: -4.0 * C_F * w * w / z,
            },
            InitialSplitting::GluonToGluon => Self {
                average: Self::gluon_to_gluons(z, w),
                azimuthal: -4.0 * C_A * w * w / z,
            },
        }
    }

    /// `AP_reduced` and `Qterms_reduced_timelike` of `fks_singular.f`; `z` is the
    /// fraction carried by the sister.
    pub fn outgoing(splitting: FinalSplitting, z: f64, w: f64) -> Self {
        match splitting {
            FinalSplitting::QuarkGluon => Self::quark(Self::quark_to_quark(z)),
            FinalSplitting::QuarkAntiquark => Self {
                average: Self::gluon_to_quarks(z, w),
                azimuthal: 4.0 * T_R * z * w * w,
            },
            FinalSplitting::GluonGluon => Self {
                average: Self::gluon_to_gluons(z, w),
                azimuthal: -4.0 * C_A * z * w * w,
            },
        }
    }

    fn scaled(self, factor: f64) -> ShowerKernel {
        ShowerKernel {
            average: factor * self.average,
            azimuthal: factor * self.azimuthal,
        }
    }
}

/// The colour lines of a father over which the kernel is shared; summing over partners
/// restores the whole.
fn quark_or_gluon_lines(gluon_father: bool) -> f64 {
    if gluon_father {
        2.0
    } else {
        1.0
    }
}

/// The kernel of an incoming father (`xmcsubt`, `ileg` 1 and 2):
///
/// ```text
/// K = 4/(s N) · (1−y)ξ/x · J · g² P(x)/ξ_sh = 4g² (1−x)P(x) / (N s x)
/// ```
///
/// with `g² = 4π αs` and `N` the father's number of colour lines. The angle drops out,
/// so MadGraph's separate branch for `1 − y < 1e-6` is the same function. MadGraph sets
/// the kernel to zero for `ξ < 1e-6`; this one stays finite there.
///
/// The splitting is named by the incoming parton and the one that enters the Born.
pub fn initial_state(
    splitting: InitialSplitting,
    radiation: &Radiation,
    alpha_s: f64,
) -> ShowerKernel {
    let gluon_father = match splitting {
        InitialSplitting::QuarkToQuark | InitialSplitting::GluonToQuark => false,
        InitialSplitting::QuarkToGluon | InitialSplitting::GluonToGluon => true,
    };
    let x = radiation.x();
    let lines = quark_or_gluon_lines(gluon_father);
    Reduced::initial(splitting, x, radiation.xi)
        .scaled(16.0 * PI * alpha_s / (lines * radiation.s * x))
}

/// The kernel of an outgoing massless father (`xmcsubt`, `ileg = 4`):
///
/// ```text
/// K = 2/(s N) · (2−ξ(1−y))/x_ij · (1−M²/s) ξ(1−y) · J · g² P(z)/ξ_sh
///   = 2g² (1−z)P(z) (s−M²)(2−ξ(1−y)) / (N s (s x−M²))
/// ```
///
/// with `z` the shower's fraction, carried by the sister `j`. The second form is regular
/// in the soft and collinear limits and has MadGraph's branch for `1 − y < 1e-6` as its
/// value at `y = 1`. MadGraph sets the kernel to zero for `ξ < 1e-6`; this one stays
/// finite there.
///
/// In [`FinalSplitting::QuarkGluon`] the radiated parton `i` is the gluon: FKS has no
/// sector with a quark radiated from a final gluon.
pub fn final_state(
    splitting: FinalSplitting,
    recoil_m2: f64,
    radiation: &Radiation,
    alpha_s: f64,
) -> ShowerKernel {
    let s = radiation.s;
    let FinalInvariants {
        sister,
        angular,
        pair,
        total,
    } = FinalInvariants::new(recoil_m2, radiation);
    let z = (sister + pair) / total;
    let one_minus_z = s * radiation.xi / total;
    let lines = quark_or_gluon_lines(splitting != FinalSplitting::QuarkGluon);
    let factor = 8.0 * PI * alpha_s * (s - recoil_m2) * angular / (lines * s * sister);
    Reduced::outgoing(splitting, z, one_minus_z).scaled(factor)
}

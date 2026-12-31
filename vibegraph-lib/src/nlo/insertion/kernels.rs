//! The flavour kernels in `x` and the constants of the integrated dipoles.
//!
//! In the paper's `P^{ab}`, `a` is the parton that enters the real process and
//! `b` the one that enters the Born process. The kernels are named here by
//! [`InitialSplitting`], which says what those two partons are: `P^{gq}` is
//! [`InitialSplitting::GluonToQuark`]. An antiquark behaves as a quark, and
//! kernels that turn a quark into an antiquark vanish at this order.
//!
//! The kernels are the paper's, for states that carry `1/√n_c` per incoming
//! parton. See [`color_average_ratio`] for what colour-summed matrix elements
//! need on top.

use std::f64::consts::PI;

use super::distribution::{PlusDistribution, Powers};
use crate::nlo::dipole::kernels::{InitialSplitting, C_A, C_F, T_R};

/// What a coloured massless leg is to the insertion operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Parton {
    /// A quark or an antiquark.
    Quark,
    Gluon,
}

impl Parton {
    /// `T²`: `C_F` or `C_A`.
    pub fn casimir(self) -> f64 {
        match self {
            Self::Quark => C_F,
            Self::Gluon => C_A,
        }
    }

    /// The number of colour states, `n_c(a)`.
    pub fn colors(self) -> f64 {
        match self {
            Self::Quark => 3.0,
            Self::Gluon => 8.0,
        }
    }

    /// `γ` of equation `cgamma` (`gaapp`), for `n_f` massless quark flavours.
    pub fn gamma(self, n_f: u32) -> f64 {
        match self {
            Self::Quark => 1.5 * C_F,
            Self::Gluon => 11.0 / 6.0 * C_A - 2.0 / 3.0 * T_R * f64::from(n_f),
        }
    }

    /// `K` of equation `kcondef` (`kcapp`), for `n_f` massless quark flavours.
    pub fn k(self, n_f: u32) -> f64 {
        match self {
            Self::Quark => (3.5 - PI * PI / 6.0) * C_F,
            Self::Gluon => (67.0 / 18.0 - PI * PI / 6.0) * C_A - 10.0 / 9.0 * T_R * f64::from(n_f),
        }
    }
}

/// The parton that enters the real process, `a`.
pub fn incoming(splitting: InitialSplitting) -> Parton {
    match splitting {
        InitialSplitting::QuarkToQuark | InitialSplitting::QuarkToGluon => Parton::Quark,
        InitialSplitting::GluonToQuark | InitialSplitting::GluonToGluon => Parton::Gluon,
    }
}

/// The parton that enters the Born process, `a'`.
pub fn emitter(splitting: InitialSplitting) -> Parton {
    match splitting {
        InitialSplitting::QuarkToQuark | InitialSplitting::GluonToQuark => Parton::Quark,
        InitialSplitting::QuarkToGluon | InitialSplitting::GluonToGluon => Parton::Gluon,
    }
}

/// `n_c(a)/n_c(a')`: 8/3 for a gluon beam feeding a quark Born, 3/8 for the
/// reverse, 1 where the parton keeps its representation.
///
/// The paper's squared states carry `1/n_c` per incoming parton (`cmmdef`,
/// `ketin`), those of the Born process on one side and of the real process on
/// the other. With `S` the colour-summed quantities,
/// `S_real/n_c(a) = kernel · S_Born/n_c(a')`, so a kernel that acts on
/// `S_Born` to give something that is to be averaged over the **real** process's
/// colours, together with `S_real`, needs this ratio.
pub fn color_average_ratio(splitting: InitialSplitting) -> f64 {
    incoming(splitting).colors() / emitter(splitting).colors()
}

/// `P_reg` of equation `prex`.
fn regular_splitting(splitting: InitialSplitting) -> Powers {
    match splitting {
        InitialSplitting::QuarkToQuark => Powers([0.0, -C_F, -C_F, 0.0]),
        InitialSplitting::QuarkToGluon => Powers([2.0 * C_F, -2.0 * C_F, C_F, 0.0]),
        InitialSplitting::GluonToQuark => Powers([0.0, T_R, -2.0 * T_R, 2.0 * T_R]),
        InitialSplitting::GluonToGluon => Powers([2.0 * C_A, -4.0 * C_A, 2.0 * C_A, -2.0 * C_A]),
    }
}

/// `P̂′` of equation `avhpep`: minus the `O(ε)` part of the spin-averaged
/// `d`-dimensional splitting functions `avhpqq`…`avhpgg`.
fn dimensional_part(splitting: InitialSplitting) -> Powers {
    match splitting {
        InitialSplitting::QuarkToQuark => Powers([0.0, C_F, -C_F, 0.0]),
        InitialSplitting::QuarkToGluon => Powers([0.0, 0.0, C_F, 0.0]),
        InitialSplitting::GluonToQuark => Powers([0.0, 0.0, 2.0 * T_R, -2.0 * T_R]),
        InitialSplitting::GluonToGluon => Powers::default(),
    }
}

/// `δ^{ab} T_a²`: the strength of the soft-gluon singularity at `x = 1`.
fn soft_charge(splitting: InitialSplitting) -> f64 {
    if incoming(splitting) == emitter(splitting) {
        emitter(splitting).casimir()
    } else {
        0.0
    }
}

/// The spin-averaged four-dimensional splitting function at `x < 1`, equations
/// `avhpqq`…`avhpgg` at `ε = 0`, as a regular part plus `soft/(1−x)`.
pub(super) struct DimensionFour {
    regular: Powers,
    pub(super) soft: f64,
}

impl DimensionFour {
    pub(super) fn regular(&self, x: f64) -> f64 {
        self.regular.at(x)
    }
}

pub(super) fn dimension_four(splitting: InitialSplitting) -> DimensionFour {
    DimensionFour {
        regular: regular_splitting(splitting),
        soft: 2.0 * soft_charge(splitting),
    }
}

/// The regularised Altarelli–Parisi probability `P^{ab}(x)`, equations `pqg4`,
/// `pgq4`, `pqq4` and `pgg4`, in the form of equation `preg`.
pub fn splitting_function(splitting: InitialSplitting, n_f: u32) -> PlusDistribution {
    let soft = soft_charge(splitting);
    PlusDistribution {
        regular: [
            regular_splitting(splitting),
            Powers::default(),
            Powers::default(),
        ],
        plus: [2.0 * soft, 0.0],
        delta: if soft > 0.0 {
            emitter(splitting).gamma(n_f)
        } else {
            0.0
        },
        ..PlusDistribution::default()
    }
}

/// `K̄^{ab}(x)`, equations `kbarqg`, `kbargq`, `kbarqq` and `kbargg`, in the
/// common form of equation `kkernel`.
pub fn k_bar(splitting: InitialSplitting, n_f: u32) -> PlusDistribution {
    let soft = soft_charge(splitting);
    let regular = regular_splitting(splitting);
    let parton = emitter(splitting);
    let printed_delta = if soft > 0.0 {
        5.0 / 6.0 * PI * PI * soft - parton.gamma(n_f) - parton.k(n_f)
    } else {
        0.0
    };
    PlusDistribution {
        regular: [
            dimensional_part(splitting),
            regular,
            Powers(regular.0.map(|c| -c)),
        ],
        ln_x_over_one_minus_x: -2.0 * soft,
        plus: [0.0, 2.0 * soft],
        // ∫₀¹ −2 ln x/(1−x) dx = π²/3 comes out of the printed plus part.
        delta: printed_delta - PI * PI / 3.0 * soft,
    }
}

/// `K̃^{ab}(x)` of equation `wkdef`: the correlation between two incoming partons.
pub fn k_tilde(splitting: InitialSplitting) -> PlusDistribution {
    let soft = soft_charge(splitting);
    PlusDistribution {
        regular: [
            Powers::default(),
            regular_splitting(splitting),
            Powers::default(),
        ],
        plus: [0.0, 2.0 * soft],
        delta: -PI * PI / 3.0 * soft,
        ..PlusDistribution::default()
    }
}

/// `[1/(1−x)]_+ + δ(1−x)`, which multiplies the outgoing partons' `γ_i` in
/// equations `kdef` and `kdefhad`.
pub fn final_state_recoil() -> PlusDistribution {
    PlusDistribution {
        plus: [1.0, 0.0],
        delta: 1.0,
        ..PlusDistribution::default()
    }
}

//! Hermetic checks of the counterterm's pieces: against this library's dipoles and
//! matrix elements, which know nothing of the shower, and against what the pieces have
//! to be to each other.
//!
//! None of these sees whether aMC@NLO, or Pythia, does the same away from the limits of
//! the matrix element. There the forms are transcriptions, and
//! [`variables_and_kernels_are_madgraphs_branches`] only holds one against the other.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use num_complex::Complex64;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::colour::{
    azimuthal_born, colour_partners, connecting_lines, final_emission_direction,
    initial_emission_direction, BornColour,
};
use super::kernel::{final_state, initial_state, Reduced, ShowerKernel};
use super::modulation::{no_emission, starting_scale_damping, CornerFunction, CornerParameters};
use super::scale::{reference_scale, EventKind, ScaleRange, ShowerScales};
use super::shower::{hardest_emission, is_reachable, EmissionBounds, Emitter, Radiation};
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::helas::repr::lorentz::{LorentzVector, VectorRepr};
use crate::nlo::dipole::kernels::{FinalSplitting, InitialSplitting};
use crate::nlo::dipole::kinematics::{massless_dot, InitialInitial, InitialInitialEmission};
use crate::nlo::insertion::kernels::color_average_ratio;
use crate::nlo::subtraction::{CorrelatedBorn, Legs, Splitting, Subprocesses};
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

const ALPHA_S: f64 = 0.118;
const SQRT_S: f64 = 500.0;

const INITIAL: [InitialSplitting; 4] = [
    InitialSplitting::QuarkToQuark,
    InitialSplitting::GluonToQuark,
    InitialSplitting::QuarkToGluon,
    InitialSplitting::GluonToGluon,
];
const FINAL: [FinalSplitting; 3] = [
    FinalSplitting::QuarkGluon,
    FinalSplitting::QuarkAntiquark,
    FinalSplitting::GluonGluon,
];

#[track_caller]
fn close(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance * want.abs(),
        "{what}: {got:e} against {want:e}, off by {:e}",
        (got / want - 1.0).abs()
    );
}

fn random_radiation(rng: &mut ChaCha8Rng) -> Radiation {
    Radiation {
        s: rng.random_range(100.0f64..2000.0).powi(2),
        xi: rng.random_range(0.001..0.999),
        one_minus_y: rng.random_range(0.001..1.999),
    }
}

/// A real point has `M² ≤ s(1 − ξ)`.
fn random_recoil(radiation: &Radiation, rng: &mut ChaCha8Rng) -> f64 {
    radiation.s * radiation.x() * rng.random_range(0.0..0.95)
}

// ---------------------------------------------------------------------------
// Shower variables

/// The Jacobian against finite differences of `z` and `ξ_sh`. Catches a wrong Jacobian;
/// blind to a wrong `z` or `ξ_sh`, whose own derivatives it would be compared with.
#[test]
fn the_jacobian_is_that_of_the_variables() {
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    for _ in 0..500 {
        let at = Radiation {
            xi: rng.random_range(0.05..0.9),
            one_minus_y: rng.random_range(0.05..1.95),
            ..random_radiation(&mut rng)
        };
        let recoil_m2 = random_recoil(&at, &mut rng) * 0.95;
        for emitter in [Emitter::Initial, Emitter::Final { recoil_m2 }] {
            const STEP: f64 = 1e-5;
            let difference = |step_x: f64, step_y: f64| {
                let shifted = |sign: f64| {
                    emitter.variables(&Radiation {
                        xi: at.xi - sign * step_x,
                        one_minus_y: at.one_minus_y - sign * step_y,
                        ..at
                    })
                };
                let (up, down) = (shifted(1.0), shifted(-1.0));
                [up.z - down.z, up.evolution - down.evolution].map(|d| d / (2.0 * STEP))
            };
            let [z_x, evolution_x] = difference(STEP, 0.0);
            let [z_y, evolution_y] = difference(0.0, STEP);
            close(
                emitter.variables(&at).jacobian,
                (z_x * evolution_y - z_y * evolution_x).abs(),
                1e-5,
                &format!("{emitter:?} at {at:?}"),
            );
        }
    }
}

/// `z`, `ξ_sh`, `J` and `(1−y)`-stripped kernels as `montecarlocounter.f` writes them,
/// branch by branch, for a massless final emitter.
mod madgraph {
    use super::*;
    use crate::nlo::dipole::kernels::{C_A, C_F, T_R};

    pub struct Branch {
        pub z: f64,
        pub xi: f64,
        pub jacobian: f64,
    }

    /// `kinematics_driver`: `(x_ij, w2)`.
    fn invariants(m2: f64, r: &Radiation) -> (f64, f64) {
        let xij = 2.0 * (1.0 - m2 / r.s - r.xi) / (2.0 - r.xi * (1.0 - r.y()));
        (xij, r.s * r.xi * xij * (1.0 - r.y()) / 2.0)
    }

    pub fn bulk(m2: f64, r: &Radiation) -> Branch {
        let (s, x, y) = (r.s, r.x(), r.y());
        let (_, w2) = invariants(m2, r);
        let z = 1.0 - s * (1.0 - x) / (s + w2 - m2);
        let dw2dy = -2.0 * (1.0 - x) * (s * x - m2) / (1.0 + y + x * (1.0 - y)).powi(2);
        Branch {
            z,
            xi: z * (1.0 - z) * w2,
            jacobian: (s / (s + w2 - m2) * dw2dy * z * (1.0 - z)).abs(),
        }
    }

    pub fn soft(m2: f64, r: &Radiation) -> Branch {
        let (s, x, y) = (r.s, r.x(), r.y());
        Branch {
            z: 1.0 - s * (1.0 - x) / (s - m2),
            xi: s * (1.0 - x).powi(2) * (1.0 - y) / 2.0,
            jacobian: s * s * (1.0 - x).powi(2) / (2.0 * (s - m2)),
        }
    }

    pub fn collinear(m2: f64, r: &Radiation) -> Branch {
        let (s, x, y) = (r.s, r.x(), r.y());
        Branch {
            z: (s * x - m2) / (s - m2)
                + (1.0 - y) * (1.0 - x).powi(2) * s * (s * x - m2) / (2.0 * (s - m2).powi(2)),
            xi: s * (1.0 - x).powi(2) * (1.0 - y) * (s * x - m2).powi(2) / (2.0 * (s - m2).powi(2)),
            jacobian: 4.0 * s * s * (1.0 - x).powi(2) * (s * x - m2).powi(2)
                / (2.0 * (s - m2)).powi(3),
        }
    }

    /// `xmcsubt`, `ileg = 4`, `non_limit`.
    pub fn final_kernel(
        splitting: FinalSplitting,
        m2: f64,
        r: &Radiation,
        shower: &Branch,
    ) -> ShowerKernel {
        let (s, x, y) = (r.s, r.x(), r.y());
        let (xij, _) = invariants(m2, r);
        let n_p = if splitting == FinalSplitting::QuarkGluon {
            1.0
        } else {
            2.0
        };
        let xfact = (2.0 - (1.0 - x) * (1.0 - y)) / xij * (1.0 - m2 / s) * (1.0 - x) * (1.0 - y);
        let g2 = 4.0 * PI * ALPHA_S;
        let common = 2.0 / (s * n_p) * xfact * shower.jacobian * g2 / shower.xi;
        let reduced = Reduced::outgoing(splitting, shower.z, 1.0 - shower.z);
        ShowerKernel {
            average: common * reduced.average / (1.0 - shower.z),
            azimuthal: common * reduced.azimuthal / (1.0 - shower.z),
        }
    }

    /// `xmcsubt`, `ileg = 4`, `limit`.
    pub fn final_kernel_collinear(
        splitting: FinalSplitting,
        m2: f64,
        r: &Radiation,
    ) -> ShowerKernel {
        let (s, x) = (r.s, r.x());
        let g2 = 4.0 * PI * ALPHA_S;
        let (average, azimuthal) = match splitting {
            FinalSplitting::GluonGluon => (
                g2 / 2.0
                    * (8.0
                        * C_A
                        * (s * s * (1.0 - (1.0 - x) * x) - s * (1.0 + x) * m2 + m2 * m2).powi(2))
                    / (s * (s - m2).powi(2) * (s * x - m2).powi(2)),
                -g2 / 2.0 * (16.0 * C_A * s * (1.0 - x).powi(2)) / (s - m2).powi(2),
            ),
            FinalSplitting::QuarkAntiquark => (
                g2 / 2.0
                    * (4.0
                        * T_R
                        * (1.0 - x)
                        * (s * s * (1.0 - 2.0 * (1.0 - x) * x) - 2.0 * s * x * m2 + m2 * m2))
                    / ((s - m2).powi(2) * (s * x - m2)),
                g2 / 2.0 * (16.0 * T_R * s * (1.0 - x).powi(2)) / (s - m2).powi(2),
            ),
            FinalSplitting::QuarkGluon => (
                g2 * 4.0 * C_F * (s * s * (1.0 + x * x) - 2.0 * m2 * (s * (1.0 + x) - m2))
                    / (s * (s - m2) * (s * x - m2)),
                0.0,
            ),
        };
        ShowerKernel { average, azimuthal }
    }

    /// `xmcsubt`, `ileg` 1 and 2, `limit`.
    pub fn initial_kernel_collinear(splitting: InitialSplitting, r: &Radiation) -> ShowerKernel {
        let (s, x) = (r.s, r.x());
        let g2 = 4.0 * PI * ALPHA_S;
        let (average, azimuthal) = match splitting {
            InitialSplitting::GluonToGluon => (
                g2 / 2.0 * 8.0 * C_A * (1.0 - x * (1.0 - x)).powi(2) / (s * x * x),
                -g2 / 2.0 * 16.0 * C_A * (1.0 - x).powi(2) / (s * x * x),
            ),
            InitialSplitting::GluonToQuark => (
                g2 * 4.0 * T_R * (1.0 - x) * ((1.0 - x).powi(2) + x * x) / (s * x),
                0.0,
            ),
            InitialSplitting::QuarkToGluon => (
                g2 / 2.0 * 4.0 * C_F * (1.0 - x) * ((1.0 - x).powi(2) + 1.0) / (s * x * x),
                -g2 / 2.0 * 16.0 * C_F * (1.0 - x).powi(2) / (s * x * x),
            ),
            InitialSplitting::QuarkToQuark => (g2 * 4.0 * C_F * (1.0 + x * x) / (s * x), 0.0),
        };
        ShowerKernel { average, azimuthal }
    }
}

#[track_caller]
fn same_kernel(got: ShowerKernel, want: ShowerKernel, tolerance: f64, what: &str) {
    close(got.average, want.average, tolerance, &format!("K, {what}"));
    close(
        got.azimuthal,
        want.azimuthal,
        tolerance,
        &format!("K~, {what}"),
    );
}

/// The regular forms against each of MadGraph's branches in that branch's region: the
/// bulk everywhere, the soft and collinear ones where `ξ` or `1 − y` is `1e-7`.
///
/// Catches an algebra error in the rewriting. Blind to a misreading of the Fortran in
/// the transcription above, which the matrix-element tests catch in the limits only.
#[test]
fn variables_and_kernels_are_madgraphs_branches() {
    let mut rng = ChaCha8Rng::seed_from_u64(2);
    let compare = |m2: f64, r: &Radiation, want: madgraph::Branch, tolerance: f64, what: &str| {
        let got = Emitter::Final { recoil_m2: m2 }.variables(r);
        close(got.z, want.z, tolerance, &format!("z, {what}"));
        close(got.evolution, want.xi, tolerance, &format!("xi, {what}"));
        close(
            got.jacobian,
            want.jacobian,
            tolerance,
            &format!("J, {what}"),
        );
        close(got.z + got.one_minus_z, 1.0, 1e-14, "z + (1 − z)");
    };
    const DEEP: f64 = 1e-7;
    for _ in 0..500 {
        let r = random_radiation(&mut rng);
        let m2 = random_recoil(&r, &mut rng);
        compare(m2, &r, madgraph::bulk(m2, &r), 1e-9, "bulk");
        let collinear = Radiation {
            one_minus_y: DEEP,
            ..r
        };
        compare(
            m2,
            &collinear,
            madgraph::collinear(m2, &collinear),
            1e-5,
            "collinear",
        );
        let soft = Radiation { xi: DEEP, ..r };
        let light = 0.9 * r.s * rng.random_range(0.0..1.0);
        compare(light, &soft, madgraph::soft(light, &soft), 1e-5, "soft");

        for splitting in FINAL {
            let kernel = |r: &Radiation| final_state(splitting, m2, r, ALPHA_S);
            let bulk = madgraph::final_kernel(splitting, m2, &r, &madgraph::bulk(m2, &r));
            same_kernel(kernel(&r), bulk, 1e-9, &format!("{splitting:?}, bulk"));
            let limit = madgraph::final_kernel_collinear(splitting, m2, &r);
            let what = format!("{splitting:?}, collinear");
            same_kernel(kernel(&collinear), limit, 1e-5, &what);
        }
        for splitting in INITIAL {
            same_kernel(
                initial_state(splitting, &r, ALPHA_S),
                madgraph::initial_kernel_collinear(splitting, &r),
                1e-11,
                &format!("{splitting:?}"),
            );
        }
    }
}

/// The `z` limits of `get_dead_zone` hold every point of the real phase space, for an
/// incoming emitter and for an outgoing one. This is why [`is_reachable`] may leave them
/// out; catches a `z`, `ξ_sh` or bound that breaks it.
#[test]
fn the_z_range_excludes_no_real_point() {
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    // The ranges touch the points at `y = −1`; this is the rounding there.
    const ROUNDING: f64 = 1e-12;
    let mut tightest = [f64::INFINITY; 2];
    for n in 0..100_000 {
        let mut r = random_radiation(&mut rng);
        r.xi = rng.random_range(1e-6..1.0 - 1e-6);
        if n % 2 == 0 {
            r.one_minus_y = 2.0 - 10f64.powf(rng.random_range(-9.0..0.0));
        }
        let recoil_m2 = r.s * r.x() * rng.random_range(0.0..1.0);
        for (emitter, tightest) in [Emitter::Initial, Emitter::Final { recoil_m2 }]
            .into_iter()
            .zip(&mut tightest)
        {
            let at = emitter.variables(&r);
            let (low, high) = emitter.z_range(&r, &at);
            let room = (at.z - low).min(high - at.z);
            assert!(
                room > -ROUNDING,
                "{emitter:?} at {r:?}: z = {} outside [{low}, {high}]",
                at.z
            );
            *tightest = tightest.min(room);
        }
    }
    assert!(
        tightest.iter().all(|&room| room < 1e-6),
        "the sample never came near a bound: {tightest:?}"
    );
}

/// The scale-dependent dead zone, each of its bounds in turn the one that acts. Catches
/// a missing bound, a missing half, and a final emitter's bounds on an initial one.
#[test]
fn the_softest_of_the_scales_bounds_the_emission() {
    let s = 500.0f64.powi(2);
    let open = EmissionBounds {
        scale_max: 400.0,
        s_event: 390.0,
        born_dipole_m2: 700.0f64.powi(2),
    };
    let outgoing = Emitter::Final {
        recoil_m2: 100.0f64.powi(2),
    };
    let limit = |emitter, bounds: EmissionBounds| hardest_emission(emitter, s, &bounds);
    assert_eq!(limit(Emitter::Initial, open), 390.0);
    assert_eq!(limit(outgoing, open), 200.0);
    let narrow = EmissionBounds {
        born_dipole_m2: 60.0f64.powi(2),
        ..open
    };
    assert_eq!(limit(Emitter::Initial, narrow), 390.0);
    assert_eq!(limit(outgoing, narrow), 30.0);
    let low = EmissionBounds {
        scale_max: 25.0,
        ..open
    };
    assert_eq!(limit(Emitter::Initial, low), 25.0);
    assert_eq!(limit(outgoing, low), 25.0);
    let softest = EmissionBounds {
        s_event: 1.0,
        ..open
    };
    assert_eq!(limit(outgoing, softest), 3.0);

    let radiation = Radiation {
        s,
        xi: 0.2,
        one_minus_y: 0.5,
    };
    let emission = Emitter::Initial.variables(&radiation);
    assert_eq!(emission.hardness(), 50.0);
    let bounded = |scale_max| EmissionBounds { scale_max, ..open };
    assert!(is_reachable(Emitter::Initial, s, &emission, &bounded(50.0)));
    assert!(!is_reachable(
        Emitter::Initial,
        s,
        &emission,
        &bounded(49.9)
    ));
}

// ---------------------------------------------------------------------------
// Kernels

/// The kernel of an incoming father against the Catani–Seymour initial–initial dipole at
/// random angles, spin correlation included: the same function of `x` over
/// `2 p_a·p_i`. Catches a wrong splitting function, prefactor, colour-line share or
/// `ξ²(1−y)`, and a wrong sign of `K̃`. Blind to what both take from the same place, the
/// values of the colour factors.
#[test]
fn the_initial_kernel_is_the_initial_initial_dipole() {
    let mut rng = ChaCha8Rng::seed_from_u64(4);
    for _ in 0..2000 {
        let r = random_radiation(&mut rng);
        let half = 0.5 * r.s.sqrt();
        let (p_a, p_b) = (
            Momentum::new(half, 0.0, 0.0, half),
            Momentum::new(half, 0.0, 0.0, -half),
        );
        let phi = rng.random_range(-PI..PI);
        let sin = (r.one_minus_y * (2.0 - r.one_minus_y)).sqrt();
        let p_i = Momentum::new(1.0, sin * phi.cos(), sin * phi.sin(), r.y()) * (half * r.xi);
        let point = InitialInitial::map(&p_a, &p_i, &p_b);
        for (splitting, lines) in INITIAL.into_iter().zip([1.0, 1.0, 2.0, 2.0]) {
            let dipole = splitting.initial_initial(&point);
            let to_kernel = 8.0 * PI * ALPHA_S / (2.0 * point.pair_invariant * point.x)
                * r.xi
                * r.xi
                * r.one_minus_y
                / lines;
            same_kernel(
                initial_state(splitting, &r, ALPHA_S),
                // A coefficient of B(q) is minus that of B̃ = B/2 − B(q).
                ShowerKernel {
                    average: to_kernel * dipole.spin_average(),
                    azimuthal: to_kernel * dipole.correlation.map_or(0.0, |c| -c.coefficient),
                },
                1e-11,
                &format!("{splitting:?} at {r:?}"),
            );
        }
    }
}

/// `K` before `G_s`, `qMC`, `D` and `Π` for Drell–Yan at `m_ll = 91.188`, a reference
/// scale of 40 GeV and `αs = 0.118`: numbers evaluated from the formulae
/// by a separate script. Catches a slip in how the pieces are put together.
#[test]
fn drell_yan_values() {
    let range = ScaleRange::new(40.0, 1.0, 13000.0);
    // ξ, y, qMC, K(q -> q g), K(g -> q q~), G_s(q -> q g), D, Π
    let rows = [
        (
            0.3,
            0.6,
            14.6226,
            1.417103e-3,
            6.205771e-5,
            1.0,
            0.967885,
            1.0,
        ),
        (
            0.3,
            -0.8,
            31.0192,
            1.417103e-3,
            6.205771e-5,
            1.0,
            0.154373,
            1.0,
        ),
        (
            0.05,
            -0.4,
            3.91377,
            1.809422e-3,
            1.613857e-5,
            0.5,
            1.0,
            0.0900641,
        ),
    ];
    for (xi, y, hardness, quark, gluon, soft, damping, sudakov) in rows {
        let r = Radiation {
            s: 91.188f64.powi(2) / (1.0 - xi),
            xi,
            one_minus_y: 1.0 - y,
        };
        let q = Emitter::Initial.variables(&r).hardness();
        let kernel = |splitting| initial_state(splitting, &r, ALPHA_S).average;
        close(q, hardness, 1e-5, "qMC");
        close(
            kernel(InitialSplitting::QuarkToQuark),
            quark,
            1e-6,
            "q -> q g",
        );
        close(
            kernel(InitialSplitting::GluonToQuark),
            gluon,
            1e-6,
            "g -> q q~",
        );
        let corners = |gluon| CornerParameters::default().at(r.x(), r.y(), gluon);
        close(corners(true).soft, soft, 1e-9, "G_s");
        assert_eq!(corners(false).soft, 1.0);
        close(starting_scale_damping(q, &range), damping, 1e-5, "D");
        close(no_emission(q), sudakov, 1e-5, "Π");
    }
}

// ---------------------------------------------------------------------------
// The real matrix element

/// A real subprocess and one pair of its legs: the father's place in the Born, which is
/// also the sister's (or the incoming parton's) in the real event, and the radiated leg.
struct Case {
    incoming: &'static [i64],
    outgoing: &'static [i64],
    born_qcd: u32,
    father: usize,
    radiated: usize,
}

const fn case(
    incoming: &'static [i64],
    outgoing: &'static [i64],
    born_qcd: u32,
    father: usize,
    radiated: usize,
) -> Case {
    Case {
        incoming,
        outgoing,
        born_qcd,
        father,
        radiated,
    }
}

const INITIAL_CASES: &[Case] = &[
    // q -> q g from either side.
    case(&[2, -2], &[-11, 11, 21], 0, 0, 4),
    case(&[2, -2], &[-11, 11, 21], 0, 1, 4),
    // g -> q q~.
    case(&[21, 2], &[-11, 11, 2], 0, 0, 4),
    case(&[21, 21], &[-11, 11, 2, -2], 1, 1, 5),
    // q -> g q, a gluon father.
    case(&[2, 1], &[-11, 11, 2, 1], 1, 0, 4),
    case(&[2, 1], &[-11, 11, 2, 1], 1, 1, 5),
    // g -> g g from either side.
    case(&[21, 2], &[-11, 11, 2, 21], 1, 0, 5),
    case(&[2, 21], &[-11, 11, 2, 21], 1, 1, 5),
];

const FINAL_CASES: &[Case] = &[
    // q -> q g.
    case(&[-11, 11], &[2, -2, 21], 0, 2, 4),
    case(&[2, 21], &[-11, 11, 2, 21], 1, 4, 5),
    // g -> g g.
    case(&[-11, 11], &[2, -2, 21, 21], 1, 4, 5),
    case(&[2, -2], &[-11, 11, 21, 21], 1, 4, 5),
    // g -> q q~, the antiquark radiated.
    case(&[-11, 11], &[2, -2, 1, -1], 1, 4, 5),
    case(&[2, -2], &[-11, 11, 1, -1], 1, 4, 5),
];

/// One case with its amplitudes compiled and `B`, `B̃` and the partner weights at hand.
struct Amplitudes {
    legs: Legs,
    n_in: usize,
    model: EvaluatedModel,
    real: std::sync::Arc<crate::nlo::subtraction::RealSubprocess>,
    dipole: usize,
    splitting: Splitting,
}

impl Case {
    fn compile(&self) -> Amplitudes {
        let mut model = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
        model.set_alpha_s(ALPHA_S).unwrap();
        let orders = BTreeMap::from([("QCD".into(), self.born_qcd), ("QED".into(), 2)]);
        let legs = Legs::new(self.incoming, self.outgoing);
        let real = Subprocesses::new(&model, &orders).real(&legs).unwrap();
        let wanted = (self.father, self.radiated);
        let dipole = real
            .dipoles()
            .iter()
            .position(|d| match d.splitting {
                Splitting::Final { i, j, .. } => (i.min(j), i.max(j)) == wanted,
                Splitting::Initial { a, i, .. } => (a, i) == wanted,
            })
            .expect("the case names a pair that merges into a Born leg");
        Amplitudes {
            n_in: self.incoming.len(),
            splitting: real.dipoles()[dipole].splitting,
            legs,
            model,
            real,
            dipole,
        }
    }
}

impl Amplitudes {
    fn born(&self) -> &CorrelatedBorn {
        self.real.born_of(self.dipole)
    }

    fn real_m2(&self, point: &[Momentum]) -> f64 {
        BoundAmplitude::bind(self.real.evaluator(), &self.model)
            .eval_m2(point, &mut ScratchSpace::default())
    }

    fn born_m2(&self, point: &[Momentum]) -> f64 {
        BoundAmplitude::bind(self.born().evaluator(), &self.model)
            .eval_m2(point, &mut ScratchSpace::default())
    }

    /// `B(q)` with the spin of the Born gluon `father` contracted with `q`.
    fn contracted(&self, father: usize, q: &Momentum, point: &[Momentum]) -> f64 {
        let born = self.born();
        let gluon = born.evaluator().spin_correlated_leg(father).unwrap();
        let mut pairs = vec![0.0; born.correlations().pairs().len()];
        BoundAmplitude::bind(born.evaluator(), &self.model).eval_spin_correlated_m2(
            born.correlations(),
            &gluon,
            q,
            point,
            &mut ScratchSpace::default(),
            &mut pairs,
        )
    }

    /// `Σ_c w_c (K B + K̃ B̃)` with the undamped kernels, colour and helicity summed over
    /// the **real** event's legs.
    fn counterterm(
        &self,
        father: usize,
        kernel: ShowerKernel,
        direction: &Momentum,
        born: &[Momentum],
    ) -> f64 {
        let evaluator = self.born().evaluator();
        let colour = BornColour::new(evaluator);
        let mut jamp2 = vec![0.0; evaluator.n_flows()];
        BoundAmplitude::bind(evaluator, &self.model).eval_jamp2(
            born,
            &mut ScratchSpace::default(),
            &mut jamp2,
        );
        let mut shares = vec![0.0; jamp2.len()];
        colour.flow_shares(&jamp2, &mut shares);
        let m2 = self.born_m2(born);
        let mut value = kernel.average * m2;
        if kernel.azimuthal != 0.0 {
            let along = self.contracted(father, direction, born);
            value += kernel.azimuthal * azimuthal_born(m2, along);
        }
        let partners = colour.partners(father);
        let weight: f64 = partners.iter().map(|c| c.weight(&shares)).sum();
        let average = match self.splitting {
            Splitting::Final { .. } => 1.0,
            Splitting::Initial { kind, .. } => color_average_ratio(kind),
        };
        weight * average * value
    }
}

/// A `2 → n` point with every pair of legs well separated.
fn hard_point(n_out: usize, rng: &mut ChaCha8Rng) -> Vec<Momentum> {
    let half = SQRT_S / 2.0;
    loop {
        let mut point = vec![
            Momentum::new(half, 0.0, 0.0, half),
            Momentum::new(half, 0.0, 0.0, -half),
        ];
        point.extend(rambo_massless(SQRT_S, n_out, rng));
        let separated = (0..point.len()).all(|a| {
            (0..a).all(|b| 2.0 * massless_dot(&point[a], &point[b]) > 0.05 * SQRT_S * SQRT_S)
        });
        if separated {
            return point;
        }
    }
}

/// The real point that an outgoing father of the Born point `born` radiates into, the
/// radiated leg last: the sister keeps the direction of recoil, everything else outgoing
/// is boosted along the father and keeps its mass.
fn radiate(born: &[Momentum], father: usize, r: &Radiation, phi: f64) -> (Vec<Momentum>, f64) {
    let p = born[father];
    let sqrt_s = r.s.sqrt();
    let axis = p * (1.0 / p.e());
    let recoil = born[0] + born[1] + p * -1.0;
    let m2 = recoil.m2().max(0.0);
    // Two directions transverse to the father.
    let across = |v: [f64; 3], w: [f64; 3]| {
        [
            v[1] * w[2] - v[2] * w[1],
            v[2] * w[0] - v[0] * w[2],
            v[0] * w[1] - v[1] * w[0],
        ]
    };
    let n = [axis.px(), axis.py(), axis.pz()];
    let seed = if n[2].abs() < 0.8 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let e1 = across(n, seed);
    let norm = e1.iter().map(|c| c * c).sum::<f64>().sqrt();
    let e1 = e1.map(|c| c / norm);
    let e2 = across(n, e1);
    let compose = |energy: f64, along: f64, transverse: f64| {
        let part = |c: usize| along * n[c] + transverse * (phi.cos() * e1[c] + phi.sin() * e2[c]);
        Momentum::new(energy, part(0), part(1), part(2))
    };
    let e_i = 0.5 * r.xi * sqrt_s;
    let e_j = (r.s * r.x() - m2) / (sqrt_s * (2.0 - r.xi * r.one_minus_y));
    let cross = e_i * e_j * r.y();
    let sum = (e_i * e_i + e_j * e_j + 2.0 * cross).sqrt();
    let transverse = e_i * e_j * (r.one_minus_y * (2.0 - r.one_minus_y)).sqrt() / sum;
    let radiated = compose(e_i, (e_i * e_i + cross) / sum, transverse);
    let sister = compose(e_j, (e_j * e_j + cross) / sum, -transverse);

    let shrink = (recoil.e() + p.e()) / (sqrt_s - e_i - e_j + sum);
    let boost = |k: &Momentum| {
        let along = k.px() * n[0] + k.py() * n[1] + k.pz() * n[2];
        // Light-cone components along the father.
        let (plus, minus) = ((k.e() + along) * shrink, (k.e() - along) / shrink);
        let shift = 0.5 * (plus - minus) - along;
        Momentum::new(
            0.5 * (plus + minus),
            k.px() + shift * n[0],
            k.py() + shift * n[1],
            k.pz() + shift * n[2],
        )
    };
    let mut real = vec![born[0], born[1]];
    real.extend(born[2..].iter().map(boost));
    real[father] = sister;
    real.push(radiated);
    (real, m2)
}

#[track_caller]
fn conserves_momentum(real: &[Momentum]) {
    let total = real[2..]
        .iter()
        .fold(real[0] + real[1], |acc, p| acc + *p * -1.0);
    for c in [total.e(), total.px(), total.py(), total.pz()] {
        assert!(c.abs() < 1e-9 * SQRT_S, "momentum imbalance {c:e}");
    }
}

/// The largest `|counterterm/real − 1|` over the azimuths at each approach.
fn assert_vanishes(what: &str, deviations: &[(f64, f64)]) {
    // The matrix element beyond the leading power is suppressed by the opening angle.
    let coefficient = deviations
        .iter()
        .map(|(one_minus_y, worst)| worst / one_minus_y.sqrt())
        .fold(0.0, f64::max);
    println!("{what}: {deviations:?}, over the angle at most {coefficient:.1}");
    let (_, last) = deviations[deviations.len() - 1];
    assert!(last < 4e-3, "{what}: {last:e} off in the limit");
    assert!(coefficient < 40.0, "{what}: does not vanish with the angle");
}

const APPROACH: [f64; 3] = [1e-3, 1e-5, 1e-7];
const AZIMUTHS: usize = 6;
const POINTS: usize = 6;

/// Kernel × Born against the real matrix element where the radiated parton is collinear
/// to an incoming father, at random momentum fractions and several azimuths.
///
/// Catches a wrong `K` (function of `x`, prefactor, line share), partner weights that do
/// not add up, and a wrong sign or size of `K̃ B̃` with its direction. Blind to the angle
/// dependence, which has dropped out.
#[test]
fn the_initial_kernel_is_the_collinear_limit_of_the_real_matrix_element() {
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    for case in INITIAL_CASES {
        let amplitudes = case.compile();
        let Splitting::Initial { kind, .. } = amplitudes.splitting else {
            panic!("not an initial-state splitting");
        };
        let father = case.father;
        let mut deviations = APPROACH.map(|a| (a, 0.0f64));
        for _ in 0..POINTS {
            let born = hard_point(case.outgoing.len() - 1, &mut rng);
            let xi = rng.random_range(0.2..0.8);
            let start = rng.random_range(0.0..1.0);
            for (one_minus_y, worst) in &mut deviations {
                for n in 0..AZIMUTHS {
                    let phi = 2.0 * PI * (n as f64 + start) / AZIMUTHS as f64;
                    let emission = InitialInitialEmission {
                        one_minus_x: xi,
                        v_i: 0.5 * xi * *one_minus_y,
                        phi,
                    }
                    .emit(&born[father], &born[1 - father]);
                    let mut real = born.clone();
                    for p in &mut real[2..] {
                        *p = emission.recoil.apply(p);
                    }
                    real[father] = emission.p_a;
                    real.insert(case.radiated, emission.p_i);
                    conserves_momentum(&real);
                    let r = Radiation {
                        s: SQRT_S * SQRT_S / (1.0 - xi),
                        xi,
                        one_minus_y: *one_minus_y,
                    };
                    let counterterm = amplitudes.counterterm(
                        father,
                        initial_state(kind, &r, ALPHA_S),
                        &initial_emission_direction(&emission.p_i),
                        &born,
                    );
                    let real = xi * xi * *one_minus_y * amplitudes.real_m2(&real);
                    *worst = worst.max((counterterm / real - 1.0).abs());
                }
            }
        }
        let what = format!("{}, leg {} with {}", amplitudes.legs, father, case.radiated);
        assert_vanishes(&what, &deviations);
    }
}

/// The same for an outgoing father. Catches what the test above does, in the kernels and
/// the direction for final emitters, and a radiated parton and sister taken for each
/// other.
#[test]
fn the_final_kernel_is_the_collinear_limit_of_the_real_matrix_element() {
    let mut rng = ChaCha8Rng::seed_from_u64(6);
    for case in FINAL_CASES {
        let amplitudes = case.compile();
        let Splitting::Final { kind, .. } = amplitudes.splitting else {
            panic!("not a final-state splitting");
        };
        assert_eq!(case.radiated, case.outgoing.len() + amplitudes.n_in - 1);
        let father = case.father;
        let mut deviations = APPROACH.map(|a| (a, 0.0f64));
        for _ in 0..POINTS {
            let born = hard_point(case.outgoing.len() - 1, &mut rng);
            let father_xi = 2.0 * born[father].e() / SQRT_S;
            let xi = father_xi * rng.random_range(0.2..0.8);
            let start = rng.random_range(0.0..1.0);
            for (one_minus_y, worst) in &mut deviations {
                for n in 0..AZIMUTHS {
                    let phi = 2.0 * PI * (n as f64 + start) / AZIMUTHS as f64;
                    let r = Radiation {
                        s: SQRT_S * SQRT_S,
                        xi,
                        one_minus_y: *one_minus_y,
                    };
                    let (real, recoil_m2) = radiate(&born, father, &r, phi);
                    conserves_momentum(&real);
                    let q = final_emission_direction(
                        &real[case.radiated],
                        &real[father],
                        &born[father],
                    );
                    let counterterm = amplitudes.counterterm(
                        father,
                        final_state(kind, recoil_m2, &r, ALPHA_S),
                        &q,
                        &born,
                    );
                    let real = xi * xi * *one_minus_y * amplitudes.real_m2(&real);
                    *worst = worst.max((counterterm / real - 1.0).abs());
                }
            }
        }
        let what = format!("{}, leg {} with {}", amplitudes.legs, father, case.radiated);
        assert_vanishes(&what, &deviations);
    }
}

/// With one quark line the two fathers' counterterms add up to the soft limit of the
/// real matrix element at every angle. Catches a dependence of `K` on the angle that
/// should not be there at `ξ → 0`, which no collinear limit shows. Blind to every factor
/// that tends to a constant there, such as `2 − ξ(1−y)`.
#[test]
fn both_fathers_together_give_the_soft_limit_at_any_angle() {
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    let xi = 1e-5;
    for case in [&INITIAL_CASES[0], &FINAL_CASES[0]] {
        let amplitudes = case.compile();
        let born = hard_point(2, &mut rng);
        let m2 = amplitudes.born_m2(&born);
        for _ in 0..50 {
            let one_minus_y = rng.random_range(0.01..1.99);
            let phi = rng.random_range(-PI..PI);
            let r = |one_minus_y| Radiation {
                s: SQRT_S * SQRT_S,
                xi,
                one_minus_y,
            };
            let (kernel, real): (Box<dyn Fn(f64) -> f64>, _) = match amplitudes.splitting {
                Splitting::Initial { kind, .. } => {
                    let emission = InitialInitialEmission {
                        one_minus_x: xi,
                        v_i: 0.5 * xi * one_minus_y,
                        phi,
                    }
                    .emit(&born[0], &born[1]);
                    let mut real = born.clone();
                    real[0] = emission.p_a;
                    for p in &mut real[2..] {
                        *p = emission.recoil.apply(p);
                    }
                    real.push(emission.p_i);
                    let kernel = move |y| initial_state(kind, &r(y), ALPHA_S).average;
                    (Box::new(kernel), real)
                }
                Splitting::Final { kind, .. } => {
                    let (real, recoil_m2) = radiate(&born, case.father, &r(one_minus_y), phi);
                    let kernel = move |y| final_state(kind, recoil_m2, &r(y), ALPHA_S).average;
                    (Box::new(kernel), real)
                }
            };
            // The other father sees the gluon at the supplementary angle.
            let counterterm = m2 / (xi * xi)
                * (kernel(one_minus_y) / one_minus_y
                    + kernel(2.0 - one_minus_y) / (2.0 - one_minus_y));
            close(
                counterterm,
                amplitudes.real_m2(&real),
                20.0 * xi,
                &format!("{} at 1 − y = {one_minus_y}", amplitudes.legs),
            );
        }
    }
}

/// `B̃` from the vector of [`final_emission_direction`] against aMC@NLO's
/// `−(cos φ − i sin φ)² M₊M₋* ⟨ij⟩/[ij]` (`get_mbar`) with its HELAS spinors, at any
/// opening angle. Catches a direction that is right only in the collinear limit. Blind to
/// which of the two helicity amplitudes is conjugated, which the limits above fix.
#[test]
fn the_direction_carries_the_spinor_phase() {
    // `ixxxso` and `oxxxso` for a massless particle with `nsf = +1`.
    let chi = |p: &Momentum, helicity: f64, sign: f64| {
        let root = (p.e() + p.pz()).sqrt();
        (
            Complex64::from(root),
            Complex64::new(helicity * p.px(), sign * p.py()) / root,
        )
    };
    let mut rng = ChaCha8Rng::seed_from_u64(8);
    let amplitudes = FINAL_CASES[2].compile();
    let father = FINAL_CASES[2].father;
    for _ in 0..50 {
        let born = hard_point(3, &mut rng);
        let p = born[father];
        let r = Radiation {
            s: SQRT_S * SQRT_S,
            xi: 2.0 * p.e() / SQRT_S * rng.random_range(0.1..0.9),
            one_minus_y: rng.random_range(1e-4..1.0),
        };
        let (real, _) = radiate(&born, father, &r, rng.random_range(-PI..PI));
        let (p_i, p_j) = (&real[5], &real[father]);

        let product = |helicity: f64| {
            let (a, b) = chi(p_i, helicity, 1.0);
            let (c, d) = chi(p_j, -helicity, -1.0);
            a * d + b * c
        };
        let phase = product(1.0) / product(-1.0);

        // The HELAS polarisation axes of the father, and `M₊ M₋*` from the real and
        // imaginary parts that contractions with them give.
        let pt = p.px().hypot(p.py());
        let (cos, sin) = (p.px() / pt, p.py() / pt);
        let (c, s) = (p.pz() / p.e(), pt / p.e());
        let x = Momentum::new(0.0, c * cos, c * sin, -s);
        let y = Momentum::new(0.0, -sin, cos, 0.0);
        let on = |q: &Momentum| amplitudes.contracted(father, q, &born);
        let (xx, yy) = (on(&x), on(&y));
        let xy = on(&((x + y) * 0.5f64.sqrt())) - 0.5 * (xx + yy);
        // The antisymmetric part of the spin density is left out: it is zero here.
        let interference = Complex64::new(0.5 * (yy - xx), xy);
        let unwind = Complex64::new(cos, -sin).powi(2);
        let want = -(unwind * interference * phase).re;

        let q = final_emission_direction(p_i, p_j, &p);
        assert!((q.m2() + 1.0).abs() < 1e-9);
        assert!(q.dot(&p.dualize()).abs() < 1e-9 * p.e());
        let m2 = amplitudes.born_m2(&born);
        let got = azimuthal_born(m2, on(&q));
        assert!(
            (got - want).abs() < 1e-9 * m2,
            "{got:e} against {want:e} at {r:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Modulations and scales

/// `P(scale > q) = D(q)` from the draw over a grid of uniforms, and from its inverse at
/// single points. Catches a draw and a damping that are not each other's, whatever each
/// is; blind to a change made to both.
#[test]
fn the_damping_is_the_survival_function_of_the_draw() {
    const DRAWS: usize = 200_000;
    for (reference, factor) in [(30.0, 1.0), (45.0, 1.0), (700.0, 1.0), (700.0, 0.5)] {
        let range = ScaleRange::new(reference, factor, 13000.0);
        let mut scales: Vec<f64> = (0..DRAWS)
            .map(|n| range.draw((n as f64 + 0.5) / DRAWS as f64))
            .collect();
        scales.sort_by(f64::total_cmp);
        assert!(scales[0] >= range.min && scales[DRAWS - 1] <= range.max);
        for n in 0..=40 {
            let q = range.min + (range.max - range.min) * (f64::from(n) / 32.0 - 0.125);
            let above = DRAWS - scales.partition_point(|&scale| scale <= q);
            let survival = above as f64 / DRAWS as f64;
            assert!(
                (survival - starting_scale_damping(q, &range)).abs() < 1.5 / DRAWS as f64,
                "{range:?}: P(scale > {q}) = {survival}"
            );
        }
    }
    let sharp = ScaleRange {
        min: 12.999,
        max: 13.0,
    };
    assert!(sharp.is_sharp());
    assert_eq!(sharp.draw(0.2), 13.0);
    assert_eq!(starting_scale_damping(12.9995, &sharp), 1.0);
    assert_eq!(starting_scale_damping(13.0, &sharp), 1.0);
    assert_eq!(starting_scale_damping(13.0001, &sharp), 0.0);
}

/// The ends and the middle of `Π` and of the `G` functions, and the symmetry of their
/// falling edges. Catches a wrong threshold, power or direction.
#[test]
fn the_modulations_run_between_their_ends() {
    assert_eq!(no_emission(0.0), 0.0);
    assert_eq!(no_emission(0.5), 0.0);
    assert_eq!(no_emission(10.0), 1.0);
    assert_eq!(no_emission(80.0), 1.0);
    close(no_emission(5.25), 0.5, 1e-14, "Π in the middle");
    // u = 1/4: 1 − 1/(1 + 3⁴).
    close(no_emission(7.625), 81.0 / 82.0, 1e-14, "Π at a quarter");

    let corners = CornerParameters::default();
    let g = corners.collinear;
    for w in [0.0, 0.5, -0.9, 0.9] {
        assert_eq!(g.at(w), 1.0);
    }
    close(g.at(0.95), 0.5, 1e-9, "G in the middle");
    close(g.at(-0.925), 0.9, 1e-9, "G at a quarter");
    assert!(g.at(0.98999) > 0.012);
    for w in [0.99, 1.0, -1.0] {
        assert_eq!(g.at(w), 0.0);
    }
    let wide = CornerFunction {
        alpha: 1.0,
        beta: 0.4,
        delta: 0.5,
    };
    // The edge is at 1 − 0.5·0.4 = 0.8.
    assert_eq!(wide.at(0.8), 1.0);
    close(wide.at(0.9), 0.5, 1e-9, "positive β");
    let off = CornerFunction { alpha: -1.0, ..g };
    assert_eq!(off.at(1.0), 1.0);

    let near = corners.at(0.95, 0.95, true);
    close(near.soft, 0.5, 1e-9, "G_s");
    close(near.azimuthal, 0.5, 1e-9, "G_a");
    let inside = corners.at(0.5, 0.995, true);
    assert_eq!(
        (inside.soft, inside.collinear, inside.azimuthal),
        (1.0, 0.0, 1.0)
    );
    assert_eq!(corners.at(0.999, 0.0, true).soft, 0.0);
    assert_eq!(corners.at(0.999, 0.0, false).soft, 1.0);
    let without = CornerParameters {
        azimuthal: None,
        ..corners
    };
    assert_eq!(without.at(0.5, 1.0, true).azimuthal, 0.0);
}

/// The reference scale of a lepton pair, its floor, and the range with each of its
/// floors and its ceiling acting. Catches a missing half, floor or cap.
#[test]
fn the_range_follows_from_the_born() {
    let pair = |pt: f64, pz: f64| {
        let e = pt.hypot(pz);
        [
            Momentum::new(e, pt, 0.0, pz),
            Momentum::new(e, -pt, 0.0, -pz),
        ]
    };
    close(reference_scale(&pair(42.0, 15.0)), 42.0, 1e-14, "HT/2");
    let boosted = pair(42.0, 15.0).map(|p| p.boost([0.0, 0.0, 0.6]));
    close(reference_scale(&boosted), 42.0, 1e-12, "HT/2, boosted");
    assert_eq!(reference_scale(&pair(7.0, 90.0)), 30.0);

    let range = |reference, factor| {
        let r = ScaleRange::new(reference, factor, 13000.0);
        (r.min, r.max)
    };
    assert_eq!(range(30.0, 1.0), (10.0, 30.0));
    assert_eq!(range(40.0, 1.0), (10.0, 40.0));
    assert_eq!(range(400.0, 1.0), (40.0, 400.0));
    assert_eq!(range(400.0, 0.5), (20.0, 200.0));
    assert_eq!(range(30.0, 0.5), (10.0, 30.0));
    assert_eq!(range(20000.0, 1.0), (2000.0, 13000.0));
    let capped = ScaleRange::new(20000.0, 10.0, 13000.0);
    assert_eq!((capped.min, capped.max), (13000.0, 13000.0));
    assert!(capped.is_sharp());

    let r = ScaleRange::new(40.0, 1.0, 13000.0);
    assert_eq!(r.emission_scale(17.0, 39.9), 17.0);
    assert_eq!(r.emission_scale(17.0, 40.0), 40.0);
}

/// The scales written to S and H events, without and with jets at the Born, each bound
/// acting in turn. Catches a swapped S and H, the smallest resolution taken for the
/// second smallest, and a missing half of the radiation's.
#[test]
fn written_scales() {
    let range = ScaleRange {
        min: 10.0,
        max: 60.0,
    };
    let none = ShowerScales::without_jets(91.0, 120.0, 25.0);
    assert!(!none.radiation_is_hardest());
    assert_eq!(none.written(EventKind::S, &range, 17.0), 17.0);
    assert_eq!(none.written(EventKind::H, &range, 17.0), 60.0);
    assert_eq!(none.written_without_draw(EventKind::S), 91.0);
    assert_eq!(none.written_without_draw(EventKind::H), 95.0);
    let light = ShowerScales::without_jets(15.0, 40.0, 38.0);
    assert_eq!(light.written(EventKind::S, &range, 17.0), 15.0);
    assert_eq!(light.written(EventKind::H, &range, 17.0), 3.0);

    // The order of the resolutions does not matter.
    for real in [[80.0, 8.0, 30.0], [8.0, 30.0, 80.0], [30.0, 80.0, 8.0]] {
        let jets = ShowerScales::with_jets(&[75.0, 32.0], &real);
        assert_eq!(
            (jets.s_event, jets.h_reference, jets.radiation, jets.h_event),
            (32.0, 30.0, 8.0, 26.0)
        );
        assert!(!jets.radiation_is_hardest());
        assert_eq!(jets.written(EventKind::S, &range, 50.0), 32.0);
        assert_eq!(jets.written(EventKind::H, &range, 50.0), 26.0);
    }
    let soft_draw = ShowerScales::with_jets(&[90.0], &[70.0, 60.0]);
    // The resolutions give a start of 70 − 60/2 = 40, a draw of 12 one of 70 − 12.
    assert_eq!(soft_draw.written(EventKind::H, &range, 12.0), 58.0);
    assert_eq!(soft_draw.written(EventKind::H, &range, 45.0), 40.0);
    let hard = ShowerScales::with_jets(&[20.0], &[70.0, 24.0]);
    assert!(hard.radiation_is_hardest());
    assert_eq!(hard.written_without_draw(EventKind::S), 20.0);
    assert_eq!(hard.written_without_draw(EventKind::H), 58.0);
}

// ---------------------------------------------------------------------------
// Colour

/// Partners of `father` as `(leg, [(flow, lines)])`.
fn partners_in(flows: &[&[[u32; 2]]], father: usize) -> Vec<(usize, Vec<(usize, usize)>)> {
    colour_partners(flows.iter().copied().enumerate(), 2, father)
        .into_iter()
        .map(|p| (p.leg, p.flows))
        .collect()
}

/// Partners in flows written by hand, incoming legs first. Catches a colour connected to
/// an anticolour across the process or to a colour on one side of it, a flow counted
/// twice for a doubly connected pair, and a doubly connected pair taken for a single one,
/// in the list or in the partner's weight.
#[test]
fn partners_of_hand_written_flows() {
    // u u~ > e+ e- g
    let drell_yan_gluon: &[[u32; 2]] = &[[502, 0], [0, 501], [0, 0], [0, 0], [502, 501]];
    let flows = [drell_yan_gluon];
    assert_eq!(partners_in(&flows, 0), [(4, vec![(0, 1)])]);
    assert_eq!(partners_in(&flows, 1), [(4, vec![(0, 1)])]);
    assert_eq!(
        partners_in(&flows, 4),
        [(0, vec![(0, 1)]), (1, vec![(0, 1)])]
    );
    assert_eq!(partners_in(&flows, 2), []);

    // g g > e+ e- u u~: the quark's colour comes from either gluon.
    let first: &[[u32; 2]] = &[[501, 502], [502, 503], [0, 0], [0, 0], [501, 0], [0, 503]];
    let second: &[[u32; 2]] = &[[502, 503], [501, 502], [0, 0], [0, 0], [501, 0], [0, 503]];
    let flows = [first, second];
    assert_eq!(
        partners_in(&flows, 0),
        [
            (1, vec![(0, 1), (1, 1)]),
            (4, vec![(0, 1)]),
            (5, vec![(1, 1)]),
        ]
    );
    assert_eq!(
        partners_in(&flows, 4),
        [(0, vec![(0, 1)]), (1, vec![(1, 1)])]
    );

    // g g > H: joined by both lines.
    let higgs: &[[u32; 2]] = &[[501, 502], [502, 501], [0, 0]];
    assert_eq!(partners_in(&[higgs], 0), [(1, vec![(0, 2)])]);
    assert_eq!(connecting_lines(higgs, 2, 0, 0), 0);
    // The one partner gets the radiation of both lines.
    let partners = colour_partners([(0, higgs)], 2, 0);
    assert_eq!(partners[0].weight(&[1.0]), 2.0);
}

fn born(incoming: &[i64], outgoing: &[i64], qcd: u32, qed: u32) -> std::sync::Arc<CorrelatedBorn> {
    let model = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let orders = BTreeMap::from([("QCD".into(), qcd), ("QED".into(), qed)]);
    Subprocesses::new(&model, &orders)
        .born(&Legs::new(incoming, outgoing))
        .unwrap()
        .expect("the Born has a diagram")
}

/// The compiled Borns have the partners of the flows written by hand, up to the
/// numbering of the flows; the flows' shares of the Born add up to it, and the partner
/// weights of every coloured leg to its number of lines. Catches shares that include the
/// subleading flows or are not normalised, and a father with a line to nobody.
#[test]
fn the_flows_share_the_whole_born() {
    let mut rng = ChaCha8Rng::seed_from_u64(9);
    // Legs, orders, and the partners of the first leg.
    type Row = (&'static [i64], &'static [i64], u32, u32, &'static [usize]);
    let rows: [Row; 5] = [
        (&[2, -2], &[-11, 11], 0, 2, &[1]),
        (&[2, -2], &[-11, 11, 21], 1, 2, &[4]),
        (&[21, 21], &[-11, 11, 2, -2], 2, 2, &[1, 4, 5]),
        // One gluon exchange: the flow in which it carries no colour is subleading.
        (&[2, 1], &[-11, 11, 2, 1], 2, 2, &[5]),
        (&[21, 21], &[21, 21], 2, 0, &[1, 2, 3]),
    ];
    for (incoming, outgoing, qcd, qed, first_partners) in rows {
        let born = born(incoming, outgoing, qcd, qed);
        let evaluator = born.evaluator();
        let colour = BornColour::new(evaluator);
        let model = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
        let bound = BoundAmplitude::bind(evaluator, &model);
        let point = hard_point(outgoing.len(), &mut rng);
        let mut jamp2 = vec![0.0; evaluator.n_flows()];
        bound.eval_jamp2(&point, &mut ScratchSpace::default(), &mut jamp2);
        let mut shares = vec![0.0; jamp2.len()];
        colour.flow_shares(&jamp2, &mut shares);
        close(shares.iter().sum(), 1.0, 1e-14, "sum of the shares");
        for ((share, leading), jamp2) in shares.iter().zip(colour.leading()).zip(&jamp2) {
            assert!(*jamp2 > 0.0);
            assert_eq!(*share > 0.0, *leading);
        }

        let mut found: Vec<usize> = colour.partners(0).iter().map(|p| p.leg).collect();
        found.sort_unstable();
        assert_eq!(found, first_partners, "{incoming:?} > {outgoing:?}");
        for (leg, pdg) in incoming.iter().chain(outgoing).enumerate() {
            let lines = match pdg.abs() {
                21 => 2.0,
                1..=6 => 1.0,
                _ => 0.0,
            };
            let weight: f64 = colour.partners(leg).iter().map(|p| p.weight(&shares)).sum();
            assert!((weight - lines).abs() < 1e-14, "leg {leg}: {weight} lines");
        }
    }
    let colour = BornColour::new(born(&[2, 1], &[-11, 11, 2, 1], 2, 2).evaluator());
    assert_eq!(
        colour.leading().iter().filter(|&&leading| leading).count(),
        1
    );
    assert_eq!(colour.leading().len(), 2);
}

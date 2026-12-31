//! The integrated terms against numerical integrals of what they are integrals of,
//! against the poles of the dipoles' insertion operator, and, together with the local
//! terms, against total rates.

use std::collections::BTreeMap;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::super::limits::{collinear, partons, soft, soft_collinear, Splitting};
use super::super::test_support::{close, ratio, towards, Momentum, PartonPair, Sector, SETTINGS};
use super::*;
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::nlo::dipole::kernels::FinalSplitting;
use crate::nlo::insertion::distribution::integrate;
use crate::nlo::insertion::BornPoint;
use crate::nlo::subtraction::{Legs, Subprocesses};
use crate::nlo::virtuals::QuarkFormFactor;
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

/// The finite part of equation `eikIdef`, from its definition.
///
/// Write `[k_k,k_l] = 1/(1−c_k) + 1/(1−c_l) + F`, `c` being the cosines of the gluon's
/// angles to the two legs. In `3 − 2ε` dimensions the first two terms integrate to beta
/// functions and give `½L² − π²/6`. `F` has integrable singularities, so its measure is
/// wanted to first order in `ε` only, `−2ε ln|n_⊥|` with `n_⊥` the gluon's component
/// off the plane of the legs, and
///
/// ```text
/// ∫dΩ F = 4π ln r,       I = ½L² − π²/6 + L ln r + (1/2π) ∫dΩ F ln|n_⊥|
/// ```
///
/// Catches a wrong term or sign in `I_kl`, the constant at `r = 1` excepted, which rests
/// on the beta function. The poles are not looked at, except through `4π ln r`.
#[test]
fn eikonal_integral_is_an_angular_integral() {
    for angle in [0.4, 1.1, 2.0, 2.9_f64] {
        let r = (0.5 * angle).sin().powi(2);
        // The half of F that is singular along k alone, twice, by the reflection that
        // exchanges the legs.
        let moment = |weight: &dyn Fn(f64) -> f64| {
            let over_azimuth = |theta: f64| {
                integrate(0.0, PI, |phi| {
                    let along_k = 2.0 * (0.5 * theta).sin().powi(2);
                    // 1 − cos of the angle to l, by the haversine formula.
                    let half = (0.5 * (theta - angle)).sin().powi(2)
                        + theta.sin() * angle.sin() * (0.5 * phi).sin().powi(2);
                    let along_l = 2.0 * half;
                    let f = 0.5 * (2.0 * r / (along_k * along_l) - 1.0 / along_k - 1.0 / along_l);
                    f * weight(theta.sin() * phi.sin()) * theta.sin()
                })
            };
            4.0 * (integrate(0.0, angle, over_azimuth) + integrate(angle, PI, over_azimuth))
        };
        let pole = moment(&|_| 1.0);
        let finite = moment(&|off_plane| off_plane.ln()) / (2.0 * PI);
        close(pole, 4.0 * PI * r.ln(), 1e-5, "∫F");
        for log in [0.0, -1.7, 2.3] {
            let want = 0.5 * log * log - PI * PI / 6.0 + log * r.ln() + finite;
            close(eikonal_integral(r, log), want, 1e-5, "I_kl");
        }
    }
}

/// `I_kl` as the paper prints it, and its limit for legs back to back.
#[test]
fn eikonal_integral_is_the_printed_one() {
    for r in [1e-6, 0.03, 0.5, 0.999_f64] {
        for log in [-3.0, 0.4_f64] {
            let l = r.ln();
            let printed = 0.5 * log * log + log * l - r.li2() + 0.5 * l * l - (1.0 - r).ln() * l;
            close(eikonal_integral(r, log), printed, 1e-12, "eik00");
        }
    }
    let back_to_back = eikonal_integral(1.0, 0.7);
    close(back_to_back, 0.245 - PI * PI / 6.0, 1e-14, "r = 1");
}

/// A Born process, its power of `α_s` and of `α`.
const BORNS: &[(&[i64], &[i64], u32, u32)] = &[
    (&[-11, 11], &[2, -2], 0, 2),
    (&[2, -2], &[-11, 11], 0, 2),
    (&[11, 2], &[11, 2], 0, 2),
    (&[2, 21], &[-11, 11, 2], 1, 2),
    (&[-11, 11], &[2, -2, 21], 1, 2),
    (&[2, -2], &[21, 21], 2, 0),
    (&[21, 21], &[21, 21], 2, 0),
];

/// Calls `check` at random points of every Born of [`BORNS`], boosted along the beams.
fn at_points(mut check: impl FnMut(&LinkedBorn, &BornPoint, u32, &str)) {
    let model = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let mut rng = ChaCha8Rng::seed_from_u64(20_261_231);
    for &(incoming, outgoing, qcd, qed) in BORNS {
        let orders = BTreeMap::from([("QCD".into(), qcd), ("QED".into(), qed)]);
        let legs = Legs::new(incoming, outgoing);
        let mut subprocesses = Subprocesses::new(&model, &orders);
        let born = subprocesses.born(&legs).unwrap().unwrap();
        let bound = BoundAmplitude::<f64>::bind(born.evaluator(), &model);
        let pairs = born.correlations().pairs();
        let partons = partons(pairs, legs.pdg().len());
        let mut scratch = ScratchSpace::default();
        for _ in 0..4 {
            let sqrt_s = 500.0;
            let boost: f64 = rng.random_range(0.4..2.5);
            let mut momenta = vec![towards(0.0, 0.0) * 250.0, towards(2.0, 0.0) * 250.0];
            momenta.extend(rambo_massless(sqrt_s, outgoing.len(), &mut rng));
            for p in &mut momenta {
                let (plus, minus) = ((p.e() + p.pz()) * boost, (p.e() - p.pz()) / boost);
                *p = Momentum::new(0.5 * (plus + minus), p.px(), p.py(), 0.5 * (plus - minus));
            }
            let mut linked = vec![0.0; pairs.len()];
            let b = bound.eval_color_correlated_m2(
                born.correlations(),
                &momenta,
                &mut scratch,
                &mut linked,
            );
            let linked_born = LinkedBorn {
                momenta: &momenta,
                n_in: 2,
                partons: &partons,
                born: b,
                linked: &linked,
            };
            let point = BornPoint {
                pairs,
                momenta: &momenta,
                born: b,
                correlated: &linked,
            };
            check(&linked_born, &point, qcd, &legs.to_string());
        }
    }
}

/// The whole n-body part, virtual included, does not depend on the Ellis–Sexton scale.
///
/// The virtual is made up from what is certain about it: its poles cancel those of the
/// dipoles' `I` operator, and the logarithms of `μR` in a finite part follow the poles.
/// So `𝒱_FIN(Q) + ⟨I(Q)⟩` depends on `Q` only through the ultraviolet pole that the
/// renormalisation of `α_s^b` took out, as `b γ_g B ln Q²`.
///
/// Catches a wrong `Q` in any logarithm, a wrong `γ`, Casimir or colour link beside one,
/// the sign of the soft sum, and a wrong sign or power in the `β0` logarithm. Blind to
/// all constants, `γ'` among them.
#[test]
fn the_ellis_sexton_scale_drops_out() {
    const N_F: u32 = 5;
    let (mu_r2, mu_f2) = (8315.0, 2.1e4);
    at_points(|born, point, power, what| {
        for parameters in &SETTINGS {
            let at = |q2: f64| {
                let uv = f64::from(power) * Parton::Gluon.gamma(N_F) * born.born * q2.ln();
                let virtual_part = uv - point.i_operator(q2, N_F).finite;
                integrated(born, parameters, q2, N_F, power).at(mu_r2, mu_f2, q2)
                    + virtual_part * ALPHA_S_OVER_2PI
            };
            let unit = 100.0 * born.born * ALPHA_S_OVER_2PI;
            for q2 in [400.0, 3e6] {
                close(at(q2) / unit, at(2.5e5) / unit, 1e-11, what);
            }
        }
    });
}

/// The finite part of an outgoing parton's collinear integral in `4 − 2ε` dimensions, over
/// opening angles with `y > 1 − δ_O`, without what a soft gluon with `ξ < ξ_cut` has at
/// `y = 1`.
///
/// A pair of energy fractions `z` and `w = 1 − z` from a mother with `2E/√ŝ = x` has
/// `k_T ∝ zwx`, so with `Λ = ŝδ_O/2Q²`
///
/// ```text
/// −(Λ^{−ε}/ε) { x^{−2ε} ∫dz (zw)^{−2ε} [P(z) + εP'(z)] − 2C ∫₀^ξcut dξ ξ^{−1−2ε} }
/// ```
///
/// `log` is `ln Λ`. The braces are evaluated on both sides of `ε = 0`, where they are
/// regular.
fn collinear_integral(parton: Parton, n_f: u32, x: f64, xi_cut: f64, log: f64) -> f64 {
    let casimir = parton.casimir();
    let kernel = |z: f64, w: f64, epsilon: f64| match parton {
        Parton::Quark => C_F * ((1.0 + z * z) / w - epsilon * w),
        // The two identical gluons are shared out by a factor z, which leaves one soft.
        Parton::Gluon => {
            let quarks = z * z + w * w - 2.0 * epsilon * z * w;
            2.0 * C_A * (z / w + w / z + z * w) * z + f64::from(n_f) * T_R * quarks
        }
    };
    let braces = |epsilon: f64| {
        let integrand = |z: f64, w: f64| {
            let soft = 2.0 * casimir / w * w.powf(-2.0 * epsilon);
            kernel(z, w, epsilon) * (z * w).powf(-2.0 * epsilon) - soft
        };
        // Each half in the variable that is small at its end.
        let regular = integrate(0.0, 0.5, |z| integrand(z, 1.0 - z))
            + integrate(0.0, 0.5, |w| integrand(1.0 - w, w));
        x.powf(-2.0 * epsilon) * (regular - casimir / epsilon)
            + casimir / epsilon * xi_cut.powf(-2.0 * epsilon)
    };
    let h = 1e-3;
    let (above, below) = (braces(h), braces(-h));
    log * 0.5 * (above + below) - (above - below) / (2.0 * h)
}

/// `𝒬` against [`collinear_integral`], over all Borns, whose partons have all energies.
///
/// Catches a wrong term in `𝒬`, the dependence on the parton's energy above all, which
/// the total rates below do not have: their partons have `E = ½√ŝ`. Blind to the
/// eikonal integrals, which are taken as they are.
#[test]
fn the_collinear_terms_are_the_integral_over_the_splittings() {
    const N_F: u32 = 5;
    let q2 = 3e4;
    at_points(|born, _, power, what| {
        let total = born.total();
        let s = total.m2();
        for parameters in &SETTINGS {
            let log_soft = (parameters.xi_cut.powi(2) * s / q2).ln();
            let fraction = |leg: usize| 2.0 * born.momenta[leg].dot(&total.dualize()) / s;
            let eikonal: f64 = born
                .links()
                .map(|(k, l, b)| {
                    let invariant = 2.0 * massless_dot(&born.momenta[k], &born.momenta[l]);
                    let r = invariant / (s * fraction(k) * fraction(l));
                    b * eikonal_integral(r.min(1.0), log_soft)
                })
                .sum();
            let log = (0.5 * s * parameters.delta_final / q2).ln();
            let want: f64 = (born.n_in..born.partons.len())
                .filter_map(|leg| {
                    let parton = born.partons[leg]?;
                    let x = fraction(leg);
                    Some(collinear_integral(parton, N_F, x, parameters.xi_cut, log))
                })
                .sum();
            let sum = integrated(born, parameters, q2, N_F, power).constant;
            let got = (sum / ALPHA_S_OVER_2PI + 2.0 * eikonal) / born.born;
            close(got, want, 1e-4, what);
        }
    });
}

/// In the partonic centre of mass and boosted, the same.
///
/// Catches an energy or an `ŝ` read in the wrong frame.
#[test]
fn the_integrated_terms_are_boost_invariant() {
    at_points(|born, _, power, what| {
        let total = born.total();
        let boost = ((total.e() - total.pz()) / (total.e() + total.pz())).sqrt();
        let at_rest: Vec<Momentum> = born
            .momenta
            .iter()
            .map(|p| {
                let (plus, minus) = ((p.e() + p.pz()) * boost, (p.e() - p.pz()) / boost);
                Momentum::new(0.5 * (plus + minus), p.px(), p.py(), 0.5 * (plus - minus))
            })
            .collect();
        let moved = LinkedBorn {
            momenta: &at_rest,
            ..*born
        };
        let of = |born: &LinkedBorn| {
            integrated(born, &Subtraction::default(), 8100.0, 5, power).constant / born.born
        };
        close(of(born), of(&moved), 1e-12, what);
    });
}

/// `q q̄` made at `ŝ = 1`: `Σ`, in units of `α_s/2π`, of the subtracted real term and the
/// n-body part, at the scales `q2 = Q²`.
fn quark_pair_rate(parameters: &Subtraction, q2: f64) -> f64 {
    let splitting = Splitting::Final(FinalSplitting::QuarkGluon);
    let pair = PartonPair::outgoing(Parton::Quark, 1.0);
    let born = pair.born();
    let event = |xi: f64, w: f64| {
        let three = ThreePartons::new(xi, w);
        let sector = 1.0 / (1.0 + ratio(three.ij, three.il));
        let (x_j, x_l) = (1.0 - three.il, 1.0 - three.ij);
        // C_F αs/2π (x₁² + x₂²)/((1−x₁)(1−x₂)), normalised by its soft limit.
        sector * xi * xi * w * 2.0 * C_F * (x_j * x_j + x_l * x_l) / (three.ij * three.il)
    };
    let real = Sector {
        splitting,
        xi_max: 1.0,
        event: &event,
        soft: &|w| soft(&born, 1, &towards(w, 0.3), w) / (1.0 + ratio(w, 2.0 - w)),
        collinear: &|xi| collinear(splitting, 1.0 - xi, 1.0, 1.0, None),
        soft_collinear: soft_collinear(splitting, 1.0, 1.0),
        s: &|_| 1.0,
        jacobian: &final_jacobian,
    }
    .integrate(parameters, |_| 0.0);
    let form_factor = QuarkFormFactor::TimeLike { legs: [1, 2] };
    let n_body = integrated(&born, parameters, q2, 5, 0).constant
        + one_loop(&form_factor, born.momenta, 1.0, q2);
    2.0 * real + n_body / ALPHA_S_OVER_2PI
}

/// Three massless partons from a mass 1: the pair `(i, j)` and the third, `l`, with
/// `s_ab = 2 k_a·k_b`.
struct ThreePartons {
    ij: f64,
    il: f64,
    jl: f64,
}

impl ThreePartons {
    /// From `ξ` and `w = 1 − y`.
    fn new(xi: f64, w: f64) -> Self {
        let x_j = 2.0 * (1.0 - xi) / (2.0 - xi * w);
        Self {
            ij: 0.5 * xi * x_j * w,
            il: xi * (2.0 - w) / (2.0 - xi * w),
            jl: 1.0 - xi,
        }
    }
}

/// `2π · 2ŝ/(4π)³ · (E_j/Ē_m)/(2 − ξ(1−y))` at `ŝ = 1`, for a mother of energy ½.
fn final_jacobian(xi: f64, w: f64) -> f64 {
    let denominator = 2.0 - xi * w;
    (2.0 * PI) * 2.0 / (4.0 * PI).powi(3) * (2.0 * (1.0 - xi) / denominator) / denominator
}

/// `σ(e+ e- → q q̄)` is `1 + α_s/π` of the Born, for all five settings of the subtraction
/// and at two values of the Ellis–Sexton scale.
///
/// The matrix element and the measure are written out here, so this fixes the
/// prefactors, the soft and collinear limits of a quark, `𝒬` with `γ'_q`, the eikonal
/// integral of a back-to-back pair, and the virtual's conversion together. Blind to the
/// azimuthal term, to energies other than `½√ŝ`, and to more than two coloured legs.
#[test]
fn quark_pair_production_has_its_total_rate() {
    for parameters in &SETTINGS {
        for q2 in [1.0, 0.07] {
            let rate = quark_pair_rate(parameters, q2);
            println!("{parameters:?} Q² = {q2}: {rate:.9}");
            close(rate, 2.0, 1e-7, "e+ e- → q q̄");
        }
    }
}

/// `H → g g` in the limit of a heavy top: `95/2 − 7N_f/3` in units of `α_s/2π`, plus
/// `2γ_g ln(μR²/m_H²)`. The virtual is `C_A π² + 11` at `Q = m_H`, `11` being the
/// effective coupling's.
///
/// What the quark pair's rate fixes, for gluons: `γ'_g` with its `N_f` part, the limits
/// `g → g g` and `g → q q̄`, and a Born with two powers of `α_s`. The sector function's
/// damping `h(z)` keeps the singularity at a soft `j` out.
#[test]
fn a_scalar_decaying_to_gluons_has_its_total_rate() {
    let pair = PartonPair::outgoing(Parton::Gluon, 1.0);
    let born = pair.born();
    let gluons = Splitting::Final(FinalSplitting::GluonGluon);
    let quarks = Splitting::Final(FinalSplitting::QuarkAntiquark);
    let three_gluons = |xi: f64, w: f64| {
        let three = ThreePartons::new(xi, w);
        let sector = damping(xi, 2.0 * (1.0 - xi) / (2.0 - xi * w))
            / (1.0 + ratio(three.ij, three.il) + ratio(three.ij, three.jl));
        let sum = 1.0 + three.ij.powi(4) + three.il.powi(4) + three.jl.powi(4);
        sector * xi * xi * w * 2.0 * C_A * sum / (three.ij * three.il * three.jl)
    };
    let two_quarks = |xi: f64, w: f64| {
        let three = ThreePartons::new(xi, w);
        xi * xi * w * 2.0 * T_R * (three.il.powi(2) + three.jl.powi(2)) / three.ij
    };
    let gluon_sector = Sector {
        splitting: gluons,
        xi_max: 1.0,
        event: &three_gluons,
        soft: &|w| soft(&born, 1, &towards(w, 0.3), w) / (1.0 + ratio(w, 2.0 - w)),
        collinear: &|xi| damping(xi, 1.0 - xi) * collinear(gluons, 1.0 - xi, 1.0, 1.0, Some(0.5)),
        soft_collinear: soft_collinear(gluons, 1.0, 1.0),
        s: &|_| 1.0,
        jacobian: &final_jacobian,
    };
    let quark_sector = Sector {
        splitting: quarks,
        event: &two_quarks,
        soft: &|_| 0.0,
        collinear: &|xi| collinear(quarks, 1.0 - xi, 1.0, 1.0, Some(0.5)),
        soft_collinear: soft_collinear(quarks, 1.0, 1.0),
        ..gluon_sector
    };
    let mu_r2 = 0.4_f64;
    for parameters in &SETTINGS {
        // The Born has two identical gluons, the three-gluon state 3! orders with as
        // many sectors.
        let ggg = 2.0 * gluon_sector.integrate(parameters, |_| 0.0);
        let gqq = 2.0 * quark_sector.integrate(parameters, |_| 0.0);
        for (n_f, q2) in [(0, 1.0), (5, 1.0), (5, 0.07_f64)] {
            let log = q2.ln();
            let virtual_part = C_A * (PI * PI - log * log) + 11.0;
            let n_body = integrated(&born, parameters, q2, n_f, 2).at(mu_r2, 1.0, q2);
            let rate = ggg + f64::from(n_f) * gqq + n_body / ALPHA_S_OVER_2PI + virtual_part;
            let want =
                47.5 - 7.0 / 3.0 * f64::from(n_f) + 2.0 * Parton::Gluon.gamma(n_f) * mu_r2.ln();
            println!("{parameters:?} N_f = {n_f}, Q² = {q2}: {rate:.8} against {want:.8}");
            close(rate, want, 1e-7, "H → g g");
        }
    }
}

/// `h(z)` of the sector functions, `z = E_i/(E_i + E_j)`, with aMC@NLO's plateaus.
fn damping(e_i: f64, e_j: f64) -> f64 {
    let y = ((e_i / (e_i + e_j) - 0.01) / 0.98).clamp(0.0, 1.0);
    (1.0 - y).powi(2) / ((1.0 - y).powi(2) + y * y)
}

/// The Born's prefactor undoes the radiation variables: the sum over a uniform `ξ̂`, `y`
/// and `φ` of `f_n` is the Born measure.
#[test]
fn the_born_prefactor_undoes_the_emission_measure() {
    for (s, xi_max) in [(1.0, 1.0), (4.0, 0.3)] {
        let measure = Measure {
            xi: 0.0,
            xi_max,
            range: xi_max,
            // dy dφ = 4π over the unit square, dΦ_n = 1, no flux.
            jacobian: 4.0 * PI * s / (4.0 * PI).powi(3),
            s,
        };
        close(born_prefactor(&measure), 1.0, 1e-14, "f_n");
    }
}

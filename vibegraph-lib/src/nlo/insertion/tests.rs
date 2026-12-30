//! Oracles for the integrated dipoles, none of which needs MadGraph.
//!
//! Three kinds, by what they can see:
//!
//! * **Structure**: poles, scale derivatives, sum rules. Blind to every finite
//!   constant of `I` and `K`.
//! * **Transcription**: the kernels against the paper's explicit forms and its
//!   worked examples (its Appendix D). Blind to an error of the paper itself.
//! * **Closure**: `V + I + K + P + ∫(R − ΣD)` for deep-inelastic scattering and
//!   for Drell–Yan against coefficient functions that are known independently.
//!   These fix the finite constants of the quark `I`, of `K̄` and of `K̃` against
//!   physics. Gluon legs have no closure test here; their constants rest on the
//!   `d`-dimensional splitting functions.
//!
//! Every test function below vanishes at `x = 0`, because `P^{qg}` and `P^{gg}`
//! grow like `1/x` there.

use std::f64::consts::PI;
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::distribution::integrate;
use super::kernels::{final_state_recoil, k_bar, k_tilde, splitting_function};
use super::*;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::helas::color::BoundColorCorrelations;
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use crate::nlo::dipole::kernels::{C_A, C_F, T_R};
use crate::nlo::dipole::kinematics::InitialInitialEmission;
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

const N_F: u32 = 4;
const SQRT_S: f64 = 300.0;
const SPLITTINGS: [InitialSplitting; 4] = [
    InitialSplitting::QuarkToQuark,
    InitialSplitting::GluonToQuark,
    InitialSplitting::QuarkToGluon,
    InitialSplitting::GluonToGluon,
];

#[track_caller]
fn close(got: f64, want: f64, scale: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance * scale.abs().max(want.abs()),
        "{what}: {got} against {want}"
    );
}

// ---------------------------------------------------------------------------
// Real Born points

fn compile(process: &str) -> AmplitudeEvaluator {
    let model = sm_model(SMRestrict::Default);
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
    let set = generate_from_proc_card(&card, Arc::as_ref(&model))
        .unwrap()
        .remove(0);
    AmplitudeEvaluator::compile(&set, model.as_ref()).unwrap()
}

fn model() -> EvaluatedModel {
    EvaluatedModel::from_model(sm_model(SMRestrict::Default))
}

/// `B` and `B_ik` at `momenta`.
fn correlated(
    evaluator: &AmplitudeEvaluator,
    correlations: &BoundColorCorrelations<f64>,
    momenta: &[Momentum],
) -> (f64, Vec<f64>) {
    let bound = BoundAmplitude::<f64>::bind(evaluator, &model());
    let mut out = vec![0.0; correlations.pairs().len()];
    let mut scratch = bound.scratch_space();
    let born = bound.eval_color_correlated_m2(correlations, momenta, &mut scratch, &mut out);
    (born, out)
}

fn beams() -> [Momentum; 2] {
    let e = 0.5 * SQRT_S;
    [
        Momentum::new(e, 0.0, 0.0, e),
        Momentum::new(e, 0.0, 0.0, -e),
    ]
}

/// Run `check` on a few random points of `process`.
fn at_points(process: &str, mut check: impl FnMut(&BornPoint)) {
    let evaluator = compile(process);
    let correlations = evaluator.color_correlations().unwrap().bind::<f64>();
    let mut rng = ChaCha8Rng::seed_from_u64(0x1235_0813);
    for _ in 0..4 {
        let mut momenta = beams().to_vec();
        momenta.extend(rambo_massless(SQRT_S, evaluator.n_ext() - 2, &mut rng));
        let (born, out) = correlated(&evaluator, &correlations, &momenta);
        assert!(born > 0.0);
        check(&BornPoint {
            pairs: correlations.pairs(),
            momenta: &momenta,
            born,
            correlated: &out,
        });
    }
}

/// The Minkowski product with no reference to the code under test.
fn two_dot(p: &Momentum, q: &Momentum) -> f64 {
    2.0 * (p.e() * q.e() - p.px() * q.px() - p.py() * q.py() - p.pz() * q.pz())
}

// ---------------------------------------------------------------------------
// The distribution type

/// `∫₀¹ xⁿ [1/(1−x)]_+ = −H_n` and `∫₀¹ xⁿ [ln(1−x)/(1−x)]_+ = (H_n² + H_n^{(2)})/2`.
///
/// Catches a wrong plus prescription, a wrong quadrature weight and a swapped
/// pair of plus coefficients. Blind to the lower limit's boundary term.
#[test]
fn plus_parts_have_harmonic_moments() {
    let simple = PlusDistribution {
        plus: [1.0, 0.0],
        ..Default::default()
    };
    let log = PlusDistribution {
        plus: [0.0, 1.0],
        ..Default::default()
    };
    for n in 1..=8 {
        let h1: f64 = (1..=n).map(|k| 1.0 / f64::from(k)).sum();
        let h2: f64 = (1..=n).map(|k| 1.0 / f64::from(k).powi(2)).sum();
        close(
            simple.convolve(0.0, |x| x.powi(n)),
            -h1,
            1.0,
            1e-11,
            "1/(1−x)",
        );
        let want = 0.5 * (h1 * h1 + h2);
        close(
            log.convolve(0.0, |x| x.powi(n)),
            want,
            1.0,
            1e-11,
            "ln/(1−x)",
        );
    }
}

/// A test function that vanishes below `η` gives the same integral from 0 and
/// from `η`. The first has no boundary term, the second has all of it.
///
/// Catches a missing, mis-signed or wrongly integrated boundary term.
#[test]
fn the_lower_limit_leaves_a_boundary_term() {
    let eta = 0.35;
    let f = |x: f64| (x - eta).powi(2) * (1.0 + x);
    for splitting in SPLITTINGS {
        for (d, what) in [
            (splitting_function(splitting, N_F), "P"),
            (k_bar(splitting, N_F), "K̄"),
            (k_tilde(splitting), "K̃"),
        ] {
            // Split at η so that the kink is an end point of the quadrature.
            let below = integrate(0.0, eta, |x| -d.plus(x) * f(1.0));
            let above = integrate(eta, 1.0, |x| d.above(x) * f(x) - d.plus(x) * f(1.0));
            let from_zero = below + above + d.delta() * f(1.0);
            let from_eta = d.convolve(eta, f);
            close(from_eta, from_zero, 1.0, 1e-10, what);
        }
    }
}

/// The two layouts of the hadronic convolution that the distribution's
/// documentation describes give one number, with a toy density and a toy Born
/// cross section above a threshold, and an operator whose coefficients depend on
/// the Born point.
///
/// Catches a wrong Jacobian or lower limit in either recipe, and taking `D`'s
/// coefficients from the wrong one of the two points in the second.
#[test]
fn both_layouts_of_the_convolution_agree() {
    let density = |eta: f64| eta.powf(-0.4) * (1.0 - eta).powi(3);
    let sigma = |xi: f64| {
        if xi > 0.1 {
            (xi - 0.1).powi(2) / xi
        } else {
            0.0
        }
    };
    let operator = |xi: f64| {
        k_bar(InitialSplitting::QuarkToQuark, N_F)
            + splitting_function(InitialSplitting::QuarkToQuark, N_F) * (0.3 / xi).ln()
    };
    let fixed_born = integrate(0.1, 1.0, |xi| {
        sigma(xi) * operator(xi).convolve(xi, |x| density((xi / x).min(1.0)) / x)
    });
    let fixed_beam = integrate(0.1, 1.0, |eta| {
        let at_one = operator(eta);
        let edge = 0.1 / eta;
        // Below the edge only the subtraction is left: integrate it in one piece
        // with the endpoint.
        let inside = integrate(edge, 1.0, |x| {
            operator(x * eta).above(x) * sigma(x * eta) - at_one.plus(x) * sigma(eta)
        });
        density(eta) * (inside + at_one.endpoint(edge) * sigma(eta))
    });
    close(fixed_born, fixed_beam, 0.0, 1e-8, "layouts");
}

// ---------------------------------------------------------------------------
// The kernels

/// Quark number and momentum: `∫P^{qq} = 0` and `Σ_b ∫ x P^{ab} = 0`.
///
/// Catches a wrong `δ(1−x)` coefficient (`γ_a`, its `n_f` term included) or
/// regular part of `P`, and exchanged off-diagonal kernels. Blind to an overall
/// factor and to everything in `K`.
#[test]
fn splitting_functions_conserve_quark_number_and_momentum() {
    let p = |s| splitting_function(s, N_F);
    let momentum = |s| p(s).convolve(0.0, |x| x);
    use InitialSplitting::*;
    close(
        p(QuarkToQuark).convolve(0.0, |_| 1.0),
        0.0,
        1.0,
        1e-11,
        "quark number",
    );
    let quark = momentum(QuarkToQuark) + momentum(QuarkToGluon);
    close(quark, 0.0, 1.0, 1e-11, "momentum of a quark");
    let gluon = momentum(GluonToGluon) + 2.0 * f64::from(N_F) * momentum(GluonToQuark);
    close(gluon, 0.0, 1.0, 1e-11, "momentum of a gluon");
}

/// The spin-averaged splitting functions `avhpqq`…`avhpgg` at `z < 1`, as
/// `(P̂(z; 0), P̂′(z))` with `P̂(z; ε) = P̂(z; 0) − ε P̂′(z) + …`. The second is a
/// numerical derivative of the printed `d`-dimensional function.
fn averaged(splitting: InitialSplitting, z: f64) -> (f64, f64) {
    let p = |eps: f64| match splitting {
        InitialSplitting::QuarkToQuark => C_F * ((1.0 + z * z) / (1.0 - z) - eps * (1.0 - z)),
        InitialSplitting::QuarkToGluon => C_F * ((1.0 + (1.0 - z).powi(2)) / z - eps * z),
        InitialSplitting::GluonToQuark => T_R * (1.0 - 2.0 * z * (1.0 - z) / (1.0 - eps)),
        InitialSplitting::GluonToGluon => {
            2.0 * C_A * (z / (1.0 - z) + (1.0 - z) / z + z * (1.0 - z))
        }
    };
    let h = 1e-5;
    (p(0.0), (p(-h) - p(h)) / (2.0 * h))
}

/// `γ_a` and `K_a` from the splitting functions, by the paper's identity (the
/// unnumbered equation after `kcapp`)
///
/// ```text
/// −½ Σ_b ∫dz (z(1−z))^{−ε} ⟨P̂_ab(z; ε)⟩ = 2T_a²/ε + γ_a + (K_a − π²/6 T_a²) ε
/// ```
///
/// The soft pole is taken out analytically: `∫ (z(1−z))^{−ε}/(1−z) =
/// −(1/ε) Γ²(1−ε)/Γ(1−2ε) = −1/ε + ε π²/6`; the rest is quadrature. The values
/// printed in the paper's `gaapp` and `kcapp` are compared as well.
///
/// Catches a wrong rational number in either constant, for quarks, for gluons
/// and in the `n_f` terms.
#[test]
fn constants_are_moments_of_the_splitting_functions() {
    use InitialSplitting::*;
    for n_f in [0, 3, 5] {
        for (parton, channels) in [
            (
                Parton::Quark,
                vec![(QuarkToQuark, 1.0), (QuarkToGluon, 1.0)],
            ),
            (
                Parton::Gluon,
                vec![(GluonToGluon, 1.0), (GluonToQuark, 2.0 * f64::from(n_f))],
            ),
        ] {
            let casimir = parton.casimir();
            // Both `P̂_qq` at 1 and its mirror `P̂_qg` at 0, or `P̂_gg` at both ends.
            let soft = |z: f64| 2.0 * casimir * (1.0 / z + 1.0 / (1.0 - z));
            let sum = |z: f64| {
                channels.iter().fold((0.0, 0.0), |acc, &(s, weight)| {
                    let (p, prime) = averaged(s, z);
                    (acc.0 + weight * p, acc.1 + weight * prime)
                })
            };
            // The difference cancels at both ends; keep away from its rounding.
            let quad = |f: &dyn Fn(f64) -> f64| integrate(1e-7, 1.0 - 1e-7, f);
            let gamma = -0.5 * quad(&|z| sum(z).0 - soft(z));
            let order_eps = 0.5 * quad(&|z| (sum(z).0 - soft(z)) * (z * (1.0 - z)).ln() + sum(z).1);
            // The soft part is −½ · 2T² · 2 · (−1/ε + ε π²/6).
            let k = order_eps - 2.0 * casimir * PI * PI / 6.0 + casimir * PI * PI / 6.0;
            close(parton.gamma(n_f), gamma, 1.0, 1e-5, "γ");
            close(parton.k(n_f), k, 1.0, 1e-4, "K");
        }
        let n = f64::from(n_f);
        close(Parton::Quark.gamma(n_f), 2.0, 0.0, 1e-14, "γ_q = 3/2 C_F");
        close(Parton::Gluon.gamma(n_f), 5.5 - n / 3.0, 0.0, 1e-14, "γ_g");
        close(
            Parton::Quark.k(n_f),
            (21.0 - PI * PI) / 4.5,
            0.0,
            1e-14,
            "K_q",
        );
        let k_g = (67.0 - 3.0 * PI * PI) / 6.0 - 5.0 * n / 9.0;
        close(Parton::Gluon.k(n_f), k_g, 0.0, 1e-14, "K_g");
    }
}

/// `∫₀¹ D f` for a distribution written the way the paper prints it: a regular
/// part, a function under a plus prescription and a `δ(1−x)` coefficient.
fn printed(
    regular: impl Fn(f64) -> f64,
    plus: impl Fn(f64) -> f64,
    delta: f64,
    f: impl Fn(f64) -> f64,
) -> f64 {
    let at_one = f(1.0);
    integrate(0.0, 1.0, |x| regular(x) * f(x) + plus(x) * (f(x) - at_one)) + delta * at_one
}

/// Moments of `K̄^{ab}` and `K̃^{ab}` in the explicit forms `kbarqg`…`kbargg` and
/// `wkdef`, for `n_f` flavours.
fn printed_k_bar(splitting: InitialSplitting, n_f: u32, f: impl Fn(f64) -> f64) -> f64 {
    let log = |x: f64| ((1.0 - x) / x).ln();
    match splitting {
        InitialSplitting::QuarkToGluon => printed(
            |x| C_F * (1.0 + (1.0 - x).powi(2)) / x * log(x) + C_F * x,
            |_| 0.0,
            0.0,
            f,
        ),
        InitialSplitting::GluonToQuark => printed(
            |x| T_R * (x * x + (1.0 - x).powi(2)) * log(x) + T_R * 2.0 * x * (1.0 - x),
            |_| 0.0,
            0.0,
            f,
        ),
        InitialSplitting::QuarkToQuark => printed(
            |x| C_F * (-(1.0 + x) * log(x) + 1.0 - x),
            |x| C_F * 2.0 / (1.0 - x) * log(x),
            -(5.0 - PI * PI) * C_F,
            f,
        ),
        InitialSplitting::GluonToGluon => printed(
            |x| 2.0 * C_A * ((1.0 - x) / x - 1.0 + x * (1.0 - x)) * log(x),
            |x| 2.0 * C_A / (1.0 - x) * log(x),
            -(50.0 / 9.0 - PI * PI) * C_A + 16.0 / 9.0 * T_R * f64::from(n_f),
            f,
        ),
    }
}

fn printed_k_tilde(splitting: InitialSplitting, f: impl Fn(f64) -> f64) -> f64 {
    let log = |x: f64| (1.0 - x).ln();
    match splitting {
        InitialSplitting::QuarkToGluon => printed(
            |x| C_F * (1.0 + (1.0 - x).powi(2)) / x * log(x),
            |_| 0.0,
            0.0,
            f,
        ),
        InitialSplitting::GluonToQuark => printed(
            |x| T_R * (x * x + (1.0 - x).powi(2)) * log(x),
            |_| 0.0,
            0.0,
            f,
        ),
        InitialSplitting::QuarkToQuark => printed(
            |x| -C_F * (1.0 + x) * log(x),
            |x| C_F * 2.0 / (1.0 - x) * log(x),
            -C_F * PI * PI / 3.0,
            f,
        ),
        InitialSplitting::GluonToGluon => printed(
            |x| 2.0 * C_A * ((1.0 - x) / x - 1.0 + x * (1.0 - x)) * log(x),
            |x| C_A * 2.0 / (1.0 - x) * log(x),
            -C_A * PI * PI / 3.0,
            f,
        ),
    }
}

/// `K̄` and `K̃` against the paper's explicit formulae, as moments, so that the
/// regrouping of `ln x/(1−x)` between the plus part and the `δ(1−x)` coefficient
/// is part of what is compared.
///
/// Catches a transcription error of either form and an error in that regrouping.
/// Blind to a misprint of the paper.
#[test]
fn kernels_match_the_printed_forms() {
    for splitting in SPLITTINGS {
        for n_f in [0, 5] {
            for n in 1..=5 {
                let f = |x: f64| x.powi(n);
                let bar = k_bar(splitting, n_f).convolve(0.0, f);
                let what = format!("{splitting:?} n = {n}");
                close(bar, printed_k_bar(splitting, n_f, f), 1.0, 1e-10, &what);
                let tilde = k_tilde(splitting).convolve(0.0, f);
                close(tilde, printed_k_tilde(splitting, f), 1.0, 1e-10, &what);
            }
        }
    }
}

/// `K̄ + K̃` from the integrated initial–initial dipole in `d` dimensions
/// (`calvt`, `calvtav`), combined as `vabpab` and `wtcalv` say:
///
/// ```text
/// Ṽ(x; ε) + P(x)/ε − δ^{ab} δ(1−x) 𝒱_a(ε) → K̄ + K̃ + P ln x
/// Ṽ(x; ε) = −(1/ε) Γ²(1−ε)/Γ(1−2ε) (1−x)^{−2ε} ⟨P̂(x; ε)⟩
/// ```
///
/// The coefficient of `δ(1−x)`, with `ln x/(1−x)` left unsubtracted, comes out
/// of `∫(1−x)^{−1−2ε} = −1/(2ε)`: `T²(1/ε² − π²/6) − 𝒱_a = T² π²/6 − γ_a − K_a`.
///
/// The only test of the gluon's `π²` terms that does not read `kbargg` and
/// `wkdef`. Blind to an error that cancels between `K̄` and `K̃`.
#[test]
fn kernels_follow_from_the_integrated_dipole() {
    for splitting in SPLITTINGS {
        let sum = k_bar(splitting, N_F) + k_tilde(splitting);
        for x in [0.03, 0.2, 0.55, 0.9, 0.999] {
            let (p, prime) = averaged(splitting, x);
            let want = p * (2.0 * (1.0 - x).ln() - x.ln()) + prime;
            close(
                sum.above(x),
                want,
                1.0,
                1e-8,
                &format!("{splitting:?} at {x}"),
            );
        }
        let want = if incoming(splitting) == emitter(splitting) {
            let parton = emitter(splitting);
            parton.casimir() * PI * PI / 6.0 - parton.gamma(N_F) - parton.k(N_F)
        } else {
            0.0
        };
        close(
            sum.delta(),
            want,
            1.0,
            1e-12,
            &format!("{splitting:?} δ(1−x)"),
        );
    }
}

// ---------------------------------------------------------------------------
// The I operator

/// Poles of `⟨I⟩` against minus the one-loop singularities `1lep`, written out
/// here from physical input: `T²` and `γ` of each leg by hand and the
/// invariants by a plain Minkowski product.
///
/// ```text
/// 1/ε²: Σ_i C_i B        1/ε: Σ_i γ_i B − Σ_{i≠k} ln(μ²/2p_i·p_k) B_ik
/// ```
///
/// Both use colour conservation where the operator sums over pairs. Catches a
/// leg left out, a wrong sign or factor of the logarithm, a wrong `γ`, a swapped
/// parton kind. Blind to the finite part, and to the `B_ik` themselves.
#[test]
fn poles_are_those_of_a_one_loop_amplitude() {
    let (quark, gluon) = ((4.0 / 3.0, 2.0), (3.0, 5.5 - 4.0 / 3.0));
    for (process, legs) in [
        ("e+ e- > u u~", vec![(2, quark), (3, quark)]),
        ("u u~ > e+ e-", vec![(0, quark), (1, quark)]),
        ("e+ e- > u u~ g", vec![(2, quark), (3, quark), (4, gluon)]),
        (
            "u u~ > g g",
            vec![(0, quark), (1, quark), (2, gluon), (3, gluon)],
        ),
        (
            "g g > g g",
            vec![(0, gluon), (1, gluon), (2, gluon), (3, gluon)],
        ),
    ] {
        let mu2 = 91.0_f64.powi(2);
        at_points(process, |point| {
            assert_eq!(point.pairs.legs().len(), legs.len());
            let b = point.born;
            let double: f64 = legs.iter().map(|(_, (c, _))| c * b).sum();
            let mut single: f64 = legs.iter().map(|(_, (_, gamma))| gamma * b).sum();
            for (i, k) in point.pairs.iter() {
                let s = two_dot(&point.momenta[i], &point.momenta[k]);
                let b_ik = point.correlated[point.pairs.index(i, k).unwrap()];
                single -= 2.0 * b_ik * (mu2 / s).ln();
            }
            let got = point.i_operator(mu2, 4);
            close(got.double_pole, double, b, 1e-11, process);
            close(got.single_pole, single, b, 1e-11, process);
        });
    }
}

/// Moving `μR²` by `e^t` multiplies the operator by `e^{εt}`:
/// `finite → finite + t·single + t²/2·double`, `single → single + t·double`.
///
/// Catches a wrong coefficient of `½L²` or `L` in the finite part. Blind to the
/// scale-independent constant.
#[test]
fn the_renormalisation_scale_exponentiates() {
    for process in ["e+ e- > u u~ g", "u u~ > g g"] {
        at_points(process, |point| {
            let at = |mu2: f64| point.i_operator(mu2, N_F);
            let old = at(1.0e4);
            for t in [-1.7, 0.4, 2.3_f64] {
                let new = at(1.0e4 * t.exp());
                let finite = old.finite + t * old.single_pole + 0.5 * t * t * old.double_pole;
                close(new.double_pole, old.double_pole, 0.0, 1e-12, process);
                let single = old.single_pole + t * old.double_pole;
                close(new.single_pole, single, point.born, 1e-11, process);
                close(new.finite, finite, point.born, 1e-11, process);
            }
        });
    }
}

/// The paper's two evaluations of `⟨I⟩` with a quark pair: `I2ee` (time-like,
/// both legs outgoing) and `I2dis` (space-like, one leg incoming), and the
/// all-incoming crossing: `C_F (2, 3, 10 − π²)` at `μ² = Q²`.
///
/// Catches any error of the quark's constant `γ + K − π²/3 T²`.
#[test]
fn two_quark_legs_give_the_printed_operator() {
    for (process, i, k) in [
        ("e+ e- > u u~", 2, 3),
        ("e- u > e- u", 1, 3),
        ("u u~ > e+ e-", 0, 1),
    ] {
        at_points(process, |point| {
            let q2 = two_dot(&point.momenta[i], &point.momenta[k]);
            let got = point.i_operator(q2, N_F);
            let unit = C_F * point.born;
            close(got.double_pole, 2.0 * unit, 0.0, 1e-11, process);
            close(got.single_pole, 3.0 * unit, 0.0, 1e-11, process);
            close(got.finite, (10.0 - PI * PI) * unit, unit, 1e-11, process);
        });
    }
}

/// The paper's evaluation for a quark pair and a gluon, `ertinsop`, with
/// `y_ij^{−ε}/ε²` expanded.
///
/// Catches a wrong constant or logarithm of the gluon, and `γ_i/T_i²` taken from
/// the spectator instead of the emitter. The gluon's `K_g` itself is an input
/// here.
#[test]
fn a_quark_pair_and_a_gluon_give_the_printed_operator() {
    at_points("e+ e- > u u~ g", |point| {
        let q2 = SQRT_S * SQRT_S;
        let y = |i: usize, k: usize| two_dot(&point.momenta[i], &point.momenta[k]) / q2;
        let (l12, l13, l23) = (y(2, 3).ln(), y(2, 4).ln(), y(3, 4).ln());
        let (gamma_q, gamma_g) = (2.0, 5.5 - f64::from(N_F) / 3.0);
        let k_q = (3.5 - PI * PI / 6.0) * C_F;
        let k_g = (67.0 / 18.0 - PI * PI / 6.0) * C_A - 5.0 / 9.0 * f64::from(N_F);
        let lead = 2.0 * C_F - C_A;
        let double = lead + 2.0 * C_A;
        let single = -(lead * l12 + C_A * (l13 + l23)) + 2.0 * gamma_q + gamma_g;
        let finite = 0.5 * (lead * l12 * l12 + C_A * (l13 * l13 + l23 * l23))
            - gamma_q / C_F * (lead * l12 + 0.5 * C_A * (l13 + l23))
            - 0.5 * gamma_g * (l13 + l23)
            - PI * PI / 3.0 * (2.0 * C_F + C_A)
            + 2.0 * (gamma_q + k_q)
            + gamma_g
            + k_g;
        let got = point.i_operator(q2, N_F);
        let b = point.born;
        close(got.double_pole, double * b, b, 1e-11, "1/ε²");
        close(got.single_pole, single * b, b, 1e-11, "1/ε");
        close(got.finite, finite * b, b, 1e-11, "finite");
    });
}

// ---------------------------------------------------------------------------
// The K and P operators

/// Deep-inelastic scattering, Appendix D of the paper.
///
/// First the operators alone against its `hs2q` and `hs2g`. Then the coefficient
/// function `F₂` (`f2qnlo`, `f2gnlo`), with the one-loop finite part `−8` and the
/// integral of `R − ΣD` over `z₁` from the integrands of `si2qdis` and
/// `si2gdis`. Last the Adler sum rule, `∫dx F₂q/x = 0`: the quark charge is not
/// renormalised. It uses no printed `δ(1−x)` coefficient but `−8`, so it fixes
/// the constants of `I + K̄` for a quark against physics.
///
/// Catches a wrong constant in `I` or in `K̄^{qq}`, `K̄^{gq}`, a wrong sign or
/// size of the outgoing parton's `γ_i` term, a wrong argument of the
/// factorisation logarithm. Blind to `K̃` (one hadron) and to `K̄^{qg}`, `K̄^{gg}`;
/// and to `γ_i` taken from the incoming leg, both being quarks.
#[test]
fn deep_inelastic_coefficient_functions_close() {
    at_points("e- u > e- u", |point| {
        let q2 = two_dot(&point.momenta[1], &point.momenta[3]);
        let b = point.born;
        for mu_f2 in [q2, 0.2 * q2] {
            let log = (q2 / mu_f2).ln();
            let operator = |splitting| {
                point.k_operator(1, splitting, N_F) + point.p_operator(1, splitting, mu_f2, N_F)
            };

            // Quark channel, in units of C_F B.
            let quark = operator(InitialSplitting::QuarkToQuark);
            let i = point.i_operator(q2, N_F).finite / (C_F * b);
            let virtual_part = -8.0;
            let real = |x: f64| integrate(0.0, 1.0, |z| 2.0 * (1.0 + 3.0 * x * z));
            let weight = |x: f64| (1.0 + x * x) / (1.0 - x);
            for n in 0..=4 {
                let f = |x: f64| x.powi(n);
                let got = quark.convolve(0.0, f) / (C_F * b);
                let hs2q = printed(
                    |x| (1.0 - 7.0 * x) / 4.0,
                    |x| weight(x) * (((1.0 - x) / x).ln() + log - 0.75),
                    PI * PI - 39.0 / 8.0,
                    f,
                );
                close(got, hs2q, 1.0, 1e-9, "hs2q");
                let f2 = got + i + virtual_part + integrate(0.0, 1.0, |x| real(x) * f(x));
                let f2qnlo = printed(
                    |_| 0.0,
                    |x| weight(x) * (((1.0 - x) / x).ln() + log - 0.75) + (9.0 + 5.0 * x) / 4.0,
                    0.0,
                    f,
                );
                close(f2, f2qnlo, 1.0, 1e-9, "f2qnlo");
                if n == 0 {
                    close(f2, 0.0, 1.0, 1e-9, "Adler sum rule");
                }
            }

            // Gluon channel, for the quark and the antiquark, in units of 2 T_R B
            // after averaging over the gluon's colours on one side and the
            // quark's on the other.
            let gluon = operator(InitialSplitting::GluonToQuark) * (1.0 / 8.0);
            let unit = T_R * b / 3.0;
            for x in [0.05, 0.4, 0.8_f64] {
                let p = x * x + (1.0 - x).powi(2);
                let l = ((1.0 - x) / x).ln() + log;
                let hs2g = p * l + 2.0 * x * (1.0 - x);
                close(gluon.above(x) / unit, hs2g, 1.0, 1e-10, "hs2g");
                let real = 0.5
                    * integrate(0.0, 1.0, |z| {
                        let singular = p / (z * (1.0 - z));
                        (z * z + (1.0 - z).powi(2)) * singular + 8.0 * x * (1.0 - x) - singular
                    });
                let f2gnlo = p * l + 8.0 * x * (1.0 - x) - 1.0;
                close(gluon.above(x) / unit + real, f2gnlo, 1.0, 1e-9, "f2gnlo");
            }
            assert_eq!(gluon.delta(), 0.0);
        }
    });
}

/// The inclusive Drell–Yan coefficient functions, with both beams' operators:
///
/// ```text
/// ω_qq̄ = C_F { (2π²/3 − 8) δ(1−x) + 4(1+x²)[ln(1−x)/(1−x)]_+ − 2(1+x²)/(1−x) ln x
///              + 2 ln(M²/μF²) [(1+x²)/(1−x)]_+ }
/// ω_qg = T_R { (x²+(1−x)²) [ln((1−x)²/x) + ln(M²/μF²)] + 1/2 + 3x − 7x²/2 }
/// ```
///
/// (hep-ph/0306192, equations `qqNLO` and `qgNLO` over the pair's rapidity;
/// moments in hep-ph/0501178, appendix A.1). The one-loop finite part is
/// `−8 + π²`, that of `m21loop`, for a time-like photon with incoming quarks.
/// The real part is `cm3` crossed, minus the two dipoles `calvtav`, over the
/// emission variable `ṽ` at `s = 1`, `M² = x`: with `t + u = −(1−x)`,
///
/// ```text
/// q q̄ → γ* g:   C_F [(M²−t)² + (M²−u)²]/(t u)
/// g q̄ → γ* q̄:  −T_R [(M²−s)² + (M²−u)²]/(s u),   u = −ṽ the collinear one
/// ```
///
/// Catches a wrong constant or sign of `K̃` and of its `T_b·T_a'` factor, the
/// other beam being summed into the `γ_i` term, a wrong colour-average ratio.
/// Blind to a constant moved between `I` and `K`, since only the sum is
/// physical, and to gluon Borns.
#[test]
fn drell_yan_coefficient_functions_close() {
    at_points("u u~ > e+ e-", |point| {
        let m2 = SQRT_S * SQRT_S;
        let b = point.born;
        for mu_f2 in [m2, 3.0 * m2] {
            let log = (m2 / mu_f2).ln();
            let operator = |leg, splitting| {
                point.k_operator(leg, splitting, N_F) + point.p_operator(leg, splitting, mu_f2, N_F)
            };

            // q q̄, averaged alike on both sides.
            let both = operator(0, InitialSplitting::QuarkToQuark)
                + operator(1, InitialSplitting::QuarkToQuark);
            let i = point.i_operator(m2, N_F).finite / (C_F * b);
            let virtual_part = -8.0 + PI * PI;
            let ap = |x: f64| (1.0 + x * x) / (1.0 - x);
            let real = |x: f64| {
                integrate(0.0, 1.0 - x, |v| {
                    let (t, u) = (-v, -(1.0 - x - v));
                    ((x - t).powi(2) + (x - u).powi(2)) / (t * u) + ap(x) * (1.0 / t + 1.0 / u)
                })
            };
            for n in 0..=4 {
                let f = |x: f64| x.powi(n);
                let got = both.convolve(0.0, f) / (C_F * b)
                    + i
                    + virtual_part
                    + integrate(0.0, 1.0, |x| real(x) * f(x));
                let soft = |x: f64| 4.0 * (1.0 - x).ln() / (1.0 - x);
                let want = (2.0 * PI * PI / 3.0 - 8.0) * f(1.0)
                    + printed(|_| 0.0, soft, 0.0, |x| (1.0 + x * x) * f(x))
                    + integrate(0.0, 1.0, |x| -2.0 * ap(x) * x.ln() * f(x))
                    + 2.0 * log * printed(|_| 0.0, ap, 0.0, f);
                close(got, want, 1.0, 1e-8, "ω_qq̄");
            }

            // g q̄ → γ* q̄: a gluon beam on leg 0, averaged over its 8 colours;
            // the Born over the quark's 3.
            let gluon = operator(0, InitialSplitting::GluonToQuark) * (1.0 / 8.0);
            let unit = T_R * b / 3.0;
            for x in [0.05, 0.4, 0.8_f64] {
                let p = x * x + (1.0 - x).powi(2);
                let real = integrate(0.0, 1.0 - x, |v| {
                    let u = -v;
                    -((x - 1.0).powi(2) + (x - u).powi(2)) / u - p / v
                });
                let want = p * (((1.0 - x).powi(2) / x).ln() + log) + 0.5 + 3.0 * x - 3.5 * x * x;
                close(gluon.above(x) / unit + real, want, 1.0, 1e-9, "ω_qg");
            }
        }
    });
}

/// `d⟨P⟩/d ln μF² = −P^{aa'} B` (times the colour-average ratio), on a toy
/// density, for one and for two incoming partons with coloured legs of both
/// kinds in the final state.
///
/// Catches a wrong sign or a leg missing from the sum over spectators, which
/// colour conservation then leaves unbalanced. Blind to the arguments of the
/// logarithms; the value of `⟨P⟩` at one scale is tested by the two coefficient
/// functions, and leg by leg by `correlated_terms_name_the_right_legs`.
#[test]
fn the_factorisation_scale_undoes_the_evolution() {
    let density = |x: f64| x.powf(0.7) * (1.0 - 0.5 * x);
    use InitialSplitting::*;
    for (process, leg, splittings) in [
        ("e- u > e- u", 1, [QuarkToQuark, GluonToQuark]),
        ("u u~ > g g", 0, [QuarkToQuark, GluonToQuark]),
        ("g g > g g", 1, [QuarkToGluon, GluonToGluon]),
        ("u g > u g", 1, [QuarkToGluon, GluonToGluon]),
    ] {
        at_points(process, |point| {
            for splitting in splittings {
                let at = |mu_f2: f64| {
                    let xi = 0.2;
                    point
                        .p_operator(leg, splitting, mu_f2, N_F)
                        .convolve(xi, |x| density(xi / x) / x)
                };
                let slope = (at(2.0e4) - at(1.0e4)) / 2.0_f64.ln();
                let evolved = splitting_function(splitting, N_F)
                    .convolve(0.2, |x| density(0.2 / x) / x)
                    * color_average_ratio(splitting);
                close(slope, -evolved * point.born, point.born, 1e-9, process);
            }
        });
    }
}

/// `kdefhad` and `pdefpp` spelled out for `u g > u g` with each leg's constants
/// written by hand, for both beams and every feeding parton.
///
/// The legs differ in kind on both sides, so this catches what the coefficient
/// functions cannot: `γ_i/T_i²` or `1/T²_{a'}` taken from the wrong leg, `K̃`
/// weighted with the wrong pair, a logarithm with the wrong invariant. It is a
/// transcription, blind to an error of the paper.
#[test]
fn correlated_terms_name_the_right_legs() {
    use InitialSplitting::*;
    let mu_f2 = 5.0e3;
    at_points("u g > u g", |point| {
        let b = |i, k| point.correlated[point.pairs.index(i, k).unwrap()];
        let log = |i: usize, k: usize| (mu_f2 / two_dot(&point.momenta[i], &point.momenta[k])).ln();
        let gamma_q = 2.0 / C_F;
        let gamma_g = (5.5 - f64::from(N_F) / 3.0) / C_A;
        for (leg, other, casimir, splittings) in [
            (0, 1, C_F, [(QuarkToQuark, 1.0), (GluonToQuark, 8.0 / 3.0)]),
            (1, 0, C_A, [(GluonToGluon, 1.0), (QuarkToGluon, 3.0 / 8.0)]),
        ] {
            for (splitting, ratio) in splittings {
                let f = |x: f64| x * (1.0 + x);
                let mut k = point.born * printed_k_bar(splitting, N_F, f)
                    - b(other, leg) / casimir * printed_k_tilde(splitting, f);
                if ratio == 1.0 {
                    k += (b(2, leg) * gamma_q + b(3, leg) * gamma_g)
                        * final_state_recoil().convolve(0.0, f);
                }
                let got = point.k_operator(leg, splitting, N_F).convolve(0.0, f);
                close(got, ratio * k, point.born, 1e-9, "K");

                let logs = b(other, leg) * log(other, leg)
                    + b(2, leg) * log(2, leg)
                    + b(3, leg) * log(3, leg);
                let p = logs / casimir * splitting_function(splitting, N_F).convolve(0.0, f);
                let got = point
                    .p_operator(leg, splitting, mu_f2, N_F)
                    .convolve(0.0, f);
                close(got, ratio * p, point.born, 1e-9, "P");
            }
        }
    });
}

/// The colour-average ratio against compiled matrix elements. As the outgoing
/// parton of a real process becomes collinear to beam `a`, `cafac` gives, for
/// colour-**summed** squared amplitudes averaged over the azimuth,
///
/// ```text
/// Σ|M_R|² → 8π αs /(x · 2p_a·p_i) · P̂(x) · n_c(a)/n_c(a') · Σ|M_B|²
/// ```
///
/// with the spin averages (2 each) cancelling. The cases have ratio 1, 8/3 and
/// 3/8. Catches the ratio's absence, its inverse and its use in a diagonal
/// splitting. Blind to the operators' finite terms.
#[test]
fn collinear_limits_need_the_colour_average_ratio() {
    use InitialSplitting::*;
    let mut rng = ChaCha8Rng::seed_from_u64(0xC011_1111);
    for (splitting, born_process, real_process, n_out, ratio) in [
        (QuarkToQuark, "u u~ > e+ e-", "u u~ > e+ e- g", 2, 1.0),
        (GluonToQuark, "u~ u > e+ e-", "g u > e+ e- u", 2, 8.0 / 3.0),
        (
            QuarkToGluon,
            "g u > e+ e- u",
            "d u > e+ e- u d",
            3,
            3.0 / 8.0,
        ),
    ] {
        assert_eq!(color_average_ratio(splitting), ratio);
        let (born, real) = (compile(born_process), compile(real_process));
        let model = model();
        let alpha_s = model.alpha_s().unwrap();
        let (born, real) = (
            BoundAmplitude::<f64>::bind(&born, &model),
            BoundAmplitude::<f64>::bind(&real, &model),
        );
        let out = rambo_massless(SQRT_S, n_out, &mut rng);
        let [p_a, p_b] = beams();
        let mut momenta = vec![p_a, p_b];
        momenta.extend(&out);
        let b = born.eval_m2(&momenta, &mut born.scratch_space());

        let x = 0.35;
        let start: f64 = rng.random_range(0.0..PI);
        // Four azimuths average cos φ and cos 2φ to zero.
        let average = (0..4)
            .map(|quarter| {
                let emission = InitialInitialEmission {
                    one_minus_x: 1.0 - x,
                    v_i: 1e-9,
                    phi: start + 0.5 * PI * f64::from(quarter),
                };
                let point = emission.emit(&p_a, &p_b);
                let mut momenta = vec![point.p_a, point.p_b];
                momenta.extend(out.iter().map(|k| point.recoil.apply(k)));
                momenta.push(point.p_i);
                let m2 = real.eval_m2(&momenta, &mut real.scratch_space());
                m2 * 2.0 * massless_dot(&point.p_a, &point.p_i)
            })
            .sum::<f64>()
            / 4.0;
        let want = 8.0 * PI * alpha_s / x * averaged(splitting, x).0 * ratio * b;
        close(average, want, 0.0, 1e-4, real_process);
    }
}

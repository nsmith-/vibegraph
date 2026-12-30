//! The colour-correlated squared amplitudes `B_ik = ⟨M|T_i·T_k|M⟩` of the compiled
//! evaluator, at random points and in frames that are not the partonic centre of
//! mass.
//!
//! Two kinds of oracle, both independent of MadGraph:
//!
//! * **Colour conservation**, `Σ_{k≠i} B_ik = −C_i B` for every coloured leg, which
//!   holds for any process. It sees a wrong sign or weight between any two legs of
//!   one process, whichever way they point. It does not see an error that preserves
//!   every row sum, which exists from four coloured legs up (six pairs, four sums).
//! * **Closed forms** at two, three and four coloured legs, which fix every pair on
//!   its own. For `q q̄ g g` and four gluons they are functions of the kinematics
//!   that tell the colour flows apart, so they also see the correlation matrices
//!   and the JAMPs being indexed in different orders.
//!
//! Neither sees an error common to `B` and every `B_ik`, which is the ordinary
//! squared amplitude and is gated elsewhere.
//!
//! Needs nothing but the interned SM model, so it runs on a bare clone.

mod common;

use common::{generate_with, sm_model};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use vibegraph::helas::color::{ColorCorrelationError, ColoredLegPairs};
use vibegraph::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use vibegraph::helas::LorentzVector;
use vibegraph::phasespace::rambo_massless;
use vibegraph::ufo::EvaluatedModel;

const SQRT_S: f64 = 500.0;

/// Points per process, alternately in the centre-of-mass frame and boosted.
const POINTS: usize = 6;

/// Agreement required, relative to `B`. The evaluator's rounding sits near 1e-13
/// at these points and an entry can be a few times `B`.
const REL_TOL: f64 = 1e-11;

fn compile(process: &str) -> AmplitudeEvaluator {
    let model = sm_model();
    let set = generate_with(process, model.as_ref()).remove(0);
    AmplitudeEvaluator::compile(&set, model.as_ref()).unwrap()
}

/// `p` boosted by the velocity `beta`.
fn boost(p: &LorentzVector<f64>, beta: [f64; 3]) -> LorentzVector<f64> {
    let v = [p.px(), p.py(), p.pz()];
    let b2: f64 = beta.iter().map(|b| b * b).sum();
    let gamma = 1.0 / (1.0 - b2).sqrt();
    let bp: f64 = beta.iter().zip(v).map(|(b, x)| b * x).sum();
    let along = (gamma - 1.0) * bp / b2 + gamma * p.e();
    LorentzVector::new(
        gamma * (p.e() + bp),
        v[0] + along * beta[0],
        v[1] + along * beta[1],
        v[2] + along * beta[2],
    )
}

fn point(n_out: usize, rng: &mut ChaCha8Rng) -> Vec<LorentzVector<f64>> {
    let e = SQRT_S / 2.0;
    let mut momenta = vec![
        LorentzVector::new(e, 0.0, 0.0, e),
        LorentzVector::new(e, 0.0, 0.0, -e),
    ];
    momenta.extend(rambo_massless(SQRT_S, n_out, rng));
    momenta
}

fn boosted(momenta: &[LorentzVector<f64>], rng: &mut ChaCha8Rng) -> Vec<LorentzVector<f64>> {
    let beta: [f64; 3] = std::array::from_fn(|_| rng.random_range(-0.5..0.5));
    momenta.iter().map(|p| boost(p, beta)).collect()
}

/// Run `check(momenta, pairs, B, B_ik)` at every point of `process`.
fn at_points(
    process: &str,
    mut check: impl FnMut(&[LorentzVector<f64>], &ColoredLegPairs, f64, &[f64]),
) {
    let evaluator = compile(process);
    let bound =
        BoundAmplitude::<f64>::bind(&evaluator, &EvaluatedModel::from_model(sm_model().clone()));
    let correlations = evaluator.color_correlations().unwrap().bind::<f64>();
    let pairs = correlations.pairs();
    let mut out = vec![f64::NAN; pairs.len()];
    let mut scratch = bound.scratch_space();
    let mut rng = ChaCha8Rng::seed_from_u64(20_260_101);
    for n in 0..POINTS {
        let mut momenta = point(evaluator.n_ext() - 2, &mut rng);
        if n % 2 == 1 {
            momenta = boosted(&momenta, &mut rng);
        }
        let m2 = bound.eval_color_correlated_m2(&correlations, &momenta, &mut scratch, &mut out);
        assert!(m2 > 0.0, "{process}: B = {m2}");
        check(&momenta, pairs, m2, &out);
    }
}

/// `Σ_{k≠i} B_ik = −C_i B` on every coloured leg.
///
/// The set mixes quark, antiquark and gluon legs in both directions, which is what
/// makes the relative signs of the charges visible: a sign that is wrong for one
/// kind of leg or one direction cancels in no process that also has another.
#[test]
fn colour_is_conserved_on_every_leg() {
    for process in [
        "e+ e- > u u~",
        "u u~ > e+ e-",
        "e+ e- > u u~ g",
        "u u~ > e+ e- g",
        "g u > e+ e- u",
        "g u~ > e+ e- u~",
        "u u~ > g g",
        "g g > u u~",
        "u g > u g",
        "g g > g g",
        "u u~ > d d~",
        "u d > u d",
        "u u~ > u u~",
        "e+ e- > u u~ g g",
        "e+ e- > u u~ d d~",
        "u g > e+ e- u g",
    ] {
        let mut worst = 0.0f64;
        at_points(process, |_, pairs, m2, out| {
            for &i in pairs.legs() {
                let row: f64 = pairs
                    .legs()
                    .iter()
                    .filter_map(|&k| pairs.index(i, k))
                    .map(|p| out[p])
                    .sum();
                let c = pairs.casimir(i).unwrap();
                let c = *c.numer() as f64 / *c.denom() as f64;
                let dev = (row + c * m2).abs() / m2;
                worst = worst.max(dev);
                assert!(
                    dev < REL_TOL,
                    "{process}: leg {i}: Σ B_ik = {row:e} against {:e}",
                    -c * m2
                );
            }
        });
        println!("{process:<20} worst conservation residue {worst:.1e} of B");
    }
}

/// Assert `B_ik = ratio(i, k) · B` for every pair.
fn assert_ratios(process: &str, ratio: impl Fn(&[LorentzVector<f64>], usize, usize) -> f64) {
    at_points(process, |momenta, pairs, m2, out| {
        for (p, (i, k)) in pairs.iter().enumerate() {
            let want = ratio(momenta, i, k);
            let got = out[p] / m2;
            assert!(
                (got - want).abs() < REL_TOL,
                "{process}: B_{i}{k}/B = {got} against {want}"
            );
        }
    });
}

/// Two and three coloured legs, where the charges reduce to Casimirs (Catani and
/// Seymour, Eqs. `colour1` and `colour2`): `T_q·T_q̄ = −C_F`; with a gluon,
/// `T_q·T_q̄ = C_A/2 − C_F` and `T_q·T_g = T_q̄·T_g = −C_A/2`.
///
/// Catches a wrong normalisation of the correlated sum against `B`, and a pair
/// written at another pair's index.
#[test]
fn two_and_three_legs_have_their_casimir_values() {
    assert_ratios("e+ e- > u u~", |_, _, _| -4.0 / 3.0);
    assert_ratios("u u~ > e+ e-", |_, _, _| -4.0 / 3.0);
    for (process, gluon) in [
        ("e+ e- > u u~ g", 4),
        ("u u~ > e+ e- g", 4),
        ("g u > e+ e- u", 0),
        ("u~ g > e+ e- u~", 1),
    ] {
        assert_ratios(process, |_, i, k| {
            if i == gluon || k == gluon {
                -1.5
            } else {
                1.5 - 4.0 / 3.0
            }
        });
    }
}

/// One gluon exchanged between two quark lines, `M ∝ t^a ⊗ t^a`. By direct trace
/// evaluation (`Σ d² = 40/3`, `Σ f² = 24`): the two ends of a line are in an octet,
/// `T·T = C_A/2 − C_F = 1/6`; ends of different lines give `−1/3` where both stand
/// in the same kind of index of the all-outgoing crossing and `−7/6` where they do
/// not.
///
/// All three values are different, so any exchange of pairs shows; conservation is
/// blind to `B_01 ↔ B_02` together with `B_23 ↔ B_13`.
#[test]
fn single_gluon_exchange_between_two_quark_lines() {
    // Per process: the partner of leg 0 on its own line, then the leg of the other
    // line that carries the same kind of index.
    for (process, line, alike) in [
        ("u u~ > d d~ QED==0", 1, 3),
        ("u d > u d QED==0", 2, 1),
        ("u d~ > u d~ QED==0", 2, 3),
        ("u~ d~ > u~ d~ QED==0", 2, 1),
    ] {
        assert_ratios(process, |_, i, k| {
            // Disjoint pairs are equal, so each pair is read off leg 0's partner.
            let partner = if i == 0 { k } else { 6 - i - k };
            if partner == line {
                1.0 / 6.0
            } else if partner == alike {
                -1.0 / 3.0
            } else {
                -7.0 / 6.0
            }
        });
    }
}

/// `(p_i ± p_k)²` of two massless legs in the all-outgoing crossing.
fn invariant(momenta: &[LorentzVector<f64>], i: usize, k: usize) -> f64 {
    let (p, q) = (&momenta[i], &momenta[k]);
    let dot = p.e() * q.e() - p.px() * q.px() - p.py() * q.py() - p.pz() * q.pz();
    if (i < 2) != (k < 2) {
        -2.0 * dot
    } else {
        2.0 * dot
    }
}

/// `q q̄ g g` in three crossings, every pair as a function of the kinematics.
///
/// The colour vector is `A t^{g₁}t^{g₂} + B t^{g₂}t^{g₁}`, from the `3` end to the
/// `3̄` end. `A` has its poles where `g₁` is collinear to the `3` end, and the
/// helicity sums are `|A|² : |B|² : Re AB* = t² : u² : tu` with `u` the invariant of
/// that end with `g₁` and `t` with `g₂`. The traces give
///
/// * `B       =  16/3 (t²+u²) − 4/3 tu`
/// * `B(q,q̄)  = −1/9 (t²+u²) − 20/9 tu`
/// * `B(q,g₁) = −8 t² + u² + 2 tu`, and `t ↔ u` for `g₂`
///
/// with the remaining three from the two charges of each disjoint pair.
///
/// Exchanging the flow indexing of the JAMPs against that of the matrices turns
/// `B(q,g₁)` into `B(q,g₂)`, so it fails here and nowhere in colour conservation.
#[test]
fn quark_line_with_two_gluons() {
    // The legs standing at the `3` end, at the `3̄` end, and the two gluons.
    for (process, q, qx, g) in [
        ("u u~ > g g", 1, 0, [2, 3]),
        ("g g > u u~", 2, 3, [0, 1]),
        ("u g > u g", 2, 0, [1, 3]),
        ("u~ g > u~ g", 0, 2, [1, 3]),
    ] {
        assert_ratios(process, |momenta, i, k| {
            let u = invariant(momenta, q, g[0]);
            let t = invariant(momenta, q, g[1]);
            let (sq, tu) = (t * t + u * u, t * u);
            let b = 16.0 / 3.0 * sq - 4.0 / 3.0 * tu;
            let quarks = -sq / 9.0 - 20.0 / 9.0 * tu;
            let pair = |a: usize, b: usize| (i, k) == (a.min(b), a.max(b));
            let value = if pair(q, qx) {
                quarks
            } else if pair(g[0], g[1]) {
                quarks + (4.0 / 3.0 - 3.0) * b
            } else if pair(q, g[0]) || pair(qx, g[1]) {
                -8.0 * t * t + u * u + 2.0 * tu
            } else {
                -8.0 * u * u + t * t + 2.0 * tu
            };
            value / b
        });
    }
}

/// Four gluons: a pair is correlated by the two colour orderings in which it is
/// adjacent, `B_ik / B = −(C_A/2)(t²+u²)/(s²+t²+u²)` with `s` that pair's invariant.
///
/// The colour factors are vacuum graphs of at most six structure constants, all
/// proportional to one power of `N`, so the leading-colour form is exact; the
/// orderings' weights are Parke–Taylor's `1/(s t)²`, `1/(t u)²`, `1/(u s)²`.
#[test]
fn four_gluons() {
    assert_ratios("g g > g g", |momenta, i, k| {
        let [s, t, u] = [1, 2, 3].map(|l| invariant(momenta, 0, l).powi(2));
        let own = if i == 0 { k } else { 6 - i - k };
        let own = [s, t, u][own - 1];
        -1.5 * (s + t + u - own) / (s + t + u)
    });
}

/// `B` and every `B_ik` are the same numbers in a boosted frame, and the returned
/// `B` is `eval_m2`'s to the bit.
///
/// Catches a hidden assumption that the beams lie along `z` or that the partonic
/// system is at rest.
#[test]
fn values_do_not_depend_on_the_frame() {
    for process in ["u g > u g", "g g > g g", "e+ e- > u u~ g g"] {
        let evaluator = compile(process);
        let bound = BoundAmplitude::<f64>::bind(
            &evaluator,
            &EvaluatedModel::from_model(sm_model().clone()),
        );
        let correlations = evaluator.color_correlations().unwrap().bind::<f64>();
        let mut scratch = bound.scratch_space();
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let momenta = point(evaluator.n_ext() - 2, &mut rng);
        let moved = boosted(&momenta, &mut rng);
        let [mut rest, mut boosted] = [(); 2].map(|_| vec![0.0; correlations.pairs().len()]);
        let m2 = bound.eval_color_correlated_m2(&correlations, &momenta, &mut scratch, &mut rest);
        let m2_boosted =
            bound.eval_color_correlated_m2(&correlations, &moved, &mut scratch, &mut boosted);
        assert!((m2 / m2_boosted - 1.0).abs() < REL_TOL, "{process}: B");
        for (a, b) in rest.iter().zip(&boosted) {
            assert!(
                (a - b).abs() < REL_TOL * m2,
                "{process}: {a:e} against {b:e}"
            );
        }
        let mut fresh = bound.scratch_space();
        assert_eq!(m2.to_bits(), bound.eval_m2(&momenta, &mut fresh).to_bits());
    }
}

/// A squared-order selection that drops interference terms has no colour vector to
/// correlate, and a pruned evaluator has lost helicities that contribute off the
/// partonic centre-of-mass frame: both are refused with their own error.
#[test]
fn split_and_pruned_evaluators_are_refused() {
    let split = compile("u u~ > u u~ QCD^2==2");
    assert!(split.order_classes().is_some(), "the selection splits |M|²");
    assert!(matches!(
        split.color_correlations(),
        Err(ColorCorrelationError::SquaredOrderSplit(_))
    ));

    let mut pruned = compile("u u~ > g g");
    assert!(pruned.prune_zero_helicities(&EvaluatedModel::from_model(sm_model().clone())) > 0);
    assert_eq!(
        pruned.color_correlations().unwrap_err(),
        ColorCorrelationError::PrunedHelicities
    );
}

/// Matrices of one subprocess are not contracted with another's amplitude, even one
/// with as many flows.
#[test]
#[should_panic(expected = "built for another subprocess")]
fn matrices_of_another_subprocess_are_refused() {
    let other = compile("e+ e- > u u~").color_correlations().unwrap();
    let evaluator = compile("u u~ > e+ e-");
    let bound =
        BoundAmplitude::<f64>::bind(&evaluator, &EvaluatedModel::from_model(sm_model().clone()));
    let momenta = point(2, &mut ChaCha8Rng::seed_from_u64(1));
    let mut out = [0.0];
    bound.eval_color_correlated_m2(
        &other.bind(),
        &momenta,
        &mut bound.scratch_space(),
        &mut out,
    );
}

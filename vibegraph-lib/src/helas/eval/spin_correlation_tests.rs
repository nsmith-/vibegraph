//! The spin contraction at the linear level: the per-flow complex amplitudes that
//! `eval_spin_correlated_m2` squares, against the evaluator run with the gluon's
//! polarisation vector itself replaced.

use super::super::compile::AmplitudeEvaluator;
use super::super::run::BoundAmplitude;
use super::SpinCorrelationError;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::helas::color::ColorCorrelationError;
use crate::helas::LorentzVector;
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

type P = LorentzVector<f64>;

const SQRT_S: f64 = 500.0;

/// Largest deviation allowed on one complex flow amplitude, relative to the largest
/// flow amplitude of the point. The worst measured is 3e-13.
const REL_TOL: f64 = 1e-10;

fn compile(process: &str) -> AmplitudeEvaluator {
    let model = sm_model(SMRestrict::Default);
    let line = format!("generate {process}");
    let card = parse_proc_card(&line, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    AmplitudeEvaluator::compile(&sets[0], &model).unwrap()
}

fn dot(a: &P, b: &P) -> f64 {
    a.e() * b.e() - a.px() * b.px() - a.py() * b.py() - a.pz() * b.pz()
}

/// `a + s b`.
fn plus(a: &P, s: f64, b: &P) -> P {
    P::new(
        a.e() + s * b.e(),
        a.px() + s * b.px(),
        a.py() + s * b.py(),
        a.pz() + s * b.pz(),
    )
}

fn boost(p: &P, beta: [f64; 3]) -> P {
    let v = [p.px(), p.py(), p.pz()];
    let b2: f64 = beta.iter().map(|b| b * b).sum();
    let gamma = 1.0 / (1.0 - b2).sqrt();
    let bp: f64 = beta.iter().zip(v).map(|(b, x)| b * x).sum();
    let along = (gamma - 1.0) * bp / b2 + gamma * p.e();
    P::new(
        gamma * (p.e() + bp),
        v[0] + along * beta[0],
        v[1] + along * beta[1],
        v[2] + along * beta[2],
    )
}

/// `p` rotated by the rotation that takes the direction of `from` to `sign·ẑ`, with the
/// transverse components of `from` itself exactly zero.
fn align(p: &P, from: &P, sign: f64) -> P {
    // Reflect n → ±ẑ about their bisecting plane, then x → −x to make it proper.
    let n = [from.px(), from.py(), from.pz()].map(|x| x / from.e());
    let w = [n[0], n[1], n[2] - sign];
    let w2: f64 = w.iter().map(|x| x * x).sum();
    let v = [p.px(), p.py(), p.pz()];
    let s = 2.0 * w.iter().zip(v).map(|(a, b)| a * b).sum::<f64>() / w2;
    if std::ptr::eq(p, from) {
        return P::new(p.e(), 0.0, 0.0, sign * p.e());
    }
    P::new(p.e(), -(v[0] - s * w[0]), v[1] - s * w[1], v[2] - s * w[2])
}

/// Points of `eval`'s kinematics, in this order repeated: beams on `z` at rest; boosted
/// in a general direction; `leg` along `+z`; `leg` along `−z`, the last two with the
/// beams at an angle for an outgoing `leg`, and boosted along `z`.
fn points(eval: &AmplitudeEvaluator, leg: usize) -> Vec<Vec<P>> {
    let mut rng = ChaCha8Rng::seed_from_u64(20_260_102);
    let e = SQRT_S / 2.0;
    (0..12)
        .map(|n| {
            let mut momenta = vec![P::new(e, 0.0, 0.0, e), P::new(e, 0.0, 0.0, -e)];
            momenta.extend(rambo_massless(SQRT_S, eval.n_ext() - 2, &mut rng));
            if n % 4 == 0 {
                return momenta;
            }
            let beta: [f64; 3] = std::array::from_fn(|_| rng.random_range(-0.5..0.5));
            momenta = momenta.iter().map(|p| boost(p, beta)).collect();
            if n % 4 >= 2 {
                let sign = if n % 4 == 2 { 1.0 } else { -1.0 };
                momenta = momenta
                    .iter()
                    .map(|p| align(p, &momenta[leg], sign))
                    .collect();
                assert_eq!((momenta[leg].px(), momenta[leg].py()), (0.0, 0.0));
            }
            momenta
        })
        .collect()
}

/// A real vector orthogonal to `p` with `q² = −1` and a component along `p`.
fn transverse(p: &P, rng: &mut ChaCha8Rng) -> P {
    let [x, y, z]: [f64; 3] = std::array::from_fn(|_| rng.random_range(-1.0..1.0));
    let v = P::new(0.0, x, y, z);
    // Remove p's own direction with a reference vector, then normalise.
    let n = P::new(p.e(), -p.px(), -p.py(), -p.pz());
    let v = plus(&v, -dot(&v, &n) / dot(p, &n), p);
    let v = plus(&v, -dot(&v, p) / dot(p, &n), &n);
    let norm = (-dot(&v, &v)).sqrt();
    let unit = P::new(v.e() / norm, v.px() / norm, v.py() / norm, v.pz() / norm);
    plus(&unit, rng.random_range(-3.0..3.0) / p.e(), p)
}

/// Every gluon of the processes below, by its position.
const GLUONS: &[(&str, &[usize])] = &[
    ("u u~ > g g", &[2, 3]),
    ("g g > u u~", &[0, 1]),
    ("g g > g g", &[0, 1, 2, 3]),
    ("e+ e- > u u~ g", &[4]),
    ("u g > e+ e- u", &[1]),
    ("g u~ > e+ e- u~", &[0]),
    ("e+ e- > u u~ g g", &[4, 5]),
    ("u u~ > e+ e- g g", &[4, 5]),
    ("g g > e+ e- u u~", &[0, 1]),
    ("u g > e+ e- u g", &[1, 5]),
];

/// Per flow and per helicity of the other legs, the contracted amplitude equals the
/// amplitude evaluated with `q` as the gluon's polarisation vector, as complex numbers.
///
/// This is what fixes the coefficients `−q·V(λ)*`: their sign, which of `V` and `V*`
/// stands in them for a gluon of either direction, the pairing of the two helicities,
/// and the relative phase of the two polarisation vectors on the `p_T = 0` branch. The
/// conjugate coefficients give the amplitude for `q` mirrored in a plane through the
/// gluon's direction, which has the same Ward identity, trace and colour conservation:
/// none of the squared-level identities sees that error.
#[test]
fn contracted_flows_are_the_amplitude_with_q_for_polarisation() {
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default).clone());
    for &(process, legs) in GLUONS {
        let eval = compile(process);
        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
        let mut scratch = bound.scratch_space();
        let mut worst = 0.0f64;
        for &leg in legs {
            let gluon = eval.spin_correlated_leg(leg).unwrap();
            let mut rng = ChaCha8Rng::seed_from_u64(leg as u64);
            for momenta in points(&eval, leg) {
                let q = transverse(&momenta[leg], &mut rng);
                let mut contracted = Vec::new();
                bound.for_each_contracted_flows(
                    &gluon,
                    &q,
                    &momenta,
                    &mut scratch,
                    |combo, flows| contracted.push((combo, flows.to_vec())),
                );
                assert_eq!(2 * contracted.len(), eval.helicities().len());
                let expected: Vec<_> = contracted
                    .iter()
                    .map(|&(combo, _)| {
                        let helicities = &eval.helicities()[combo];
                        bound.flows_with_polarization(&momenta, helicities, leg, &q, &mut scratch)
                    })
                    .collect();
                let scale = expected
                    .iter()
                    .flatten()
                    .fold(0.0f64, |m, z| m.max(z.norm()));
                assert!(scale > 0.0, "{process}: every amplitude vanishes");
                for ((combo, got), want) in contracted.iter().zip(&expected) {
                    assert_eq!((got.len(), want.len()), (eval.n_flows(), eval.n_flows()));
                    for (flow, (a, b)) in got.iter().zip(want).enumerate() {
                        let dev = (a - b).norm() / scale;
                        worst = worst.max(dev);
                        assert!(
                            dev < REL_TOL,
                            "{process}, gluon {leg}, helicities {:?}, flow {flow}: \
                             {a} against {b}, scale {scale:e}",
                            eval.helicities()[*combo]
                        );
                    }
                }
            }
        }
        println!("{process:<20} worst {worst:.1e} of the largest flow amplitude");
    }
}

/// With a definite-helicity polarisation vector of the evaluator's own in place of `q`,
/// the substitution returns that helicity's amplitude: its real and imaginary parts are
/// put in one at a time. Pins the substitution the test above relies on, and that the
/// vector it takes has upper components.
#[test]
fn substituting_a_polarisation_vector_changes_nothing() {
    use crate::helas::repr::lorentz::VectorRepr;
    use crate::helas::wavefn::VectorWf;
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default).clone());
    for (process, leg, nsv) in [("u u~ > g g", 2, 1), ("u g > e+ e- u", 1, -1)] {
        let eval = compile(process);
        let bound = BoundAmplitude::<f64>::bind(&eval, &evaluated);
        let mut scratch = bound.scratch_space();
        for momenta in points(&eval, leg) {
            let hel_jamps = bound.hel_jamps(&momenta, &mut scratch);
            let scale = hel_jamps
                .iter()
                .flatten()
                .fold(0.0f64, |m, z| m.max(z.norm()));
            for (helicities, want) in eval.helicities().iter().zip(&hel_jamps) {
                let eps = VectorWf::vxxxxx(momenta[leg], 0.0, helicities[leg], nsv).eps;
                let c: [_; 4] = std::array::from_fn(|mu| eps.component(mu));
                let [re, im] = [c.map(|z| z.re), c.map(|z| z.im)]
                    .map(|v| P::new(v[0], v[1], v[2], v[3]))
                    .map(|v| {
                        bound.flows_with_polarization(&momenta, helicities, leg, &v, &mut scratch)
                    });
                for ((re, im), want) in re.iter().zip(&im).zip(want) {
                    let got = re + num_complex::Complex64::i() * im;
                    assert!((got - want).norm() < REL_TOL * scale, "{process}");
                }
            }
        }
    }
}

/// A leg that is not a gluon, a polarized gluon, a pruned evaluator and a split `|M|²`
/// are each refused with their own error; a photon is not a gluon.
#[test]
fn unsupported_legs_are_refused() {
    let eval = compile("e+ e- > u u~ g");
    for leg in [0, 2, 3, 5] {
        assert_eq!(
            eval.spin_correlated_leg(leg).unwrap_err(),
            SpinCorrelationError::NotAGluon { leg }
        );
    }
    assert_eq!(eval.spin_correlated_leg(4).unwrap().leg(), 4);
    assert_eq!(
        compile("u u~ > a g").spin_correlated_leg(2).unwrap_err(),
        SpinCorrelationError::NotAGluon { leg: 2 }
    );
    let polarized = compile("u g{L} > u g");
    assert_eq!(
        polarized.spin_correlated_leg(1).unwrap_err(),
        SpinCorrelationError::Polarized { leg: 1 }
    );
    assert_eq!(polarized.spin_correlated_leg(3).unwrap().leg(), 3);

    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default).clone());
    let mut pruned = compile("u u~ > g g");
    assert!(pruned.prune_zero_helicities(&evaluated) > 0);
    assert_eq!(
        pruned.spin_correlated_leg(2).unwrap_err(),
        SpinCorrelationError::Evaluator(ColorCorrelationError::PrunedHelicities)
    );
    assert!(matches!(
        compile("u u~ > u u~ g QCD^2==4").spin_correlated_leg(4),
        Err(SpinCorrelationError::Evaluator(
            ColorCorrelationError::SquaredOrderSplit(_)
        ))
    ));
}

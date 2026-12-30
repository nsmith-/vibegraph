//! The spin-correlated squared amplitudes `B(q)` and `B_ik(q)` of one external gluon,
//! through the public interface, at points in frames that are not the partonic centre of
//! mass.
//!
//! What each oracle sees, and does not:
//!
//! * **Trace**: `Σ_q B_ik(q) = B_ik` over two orthonormal transverse vectors fixes the
//!   sign and the normalisation. It holds as well for a `q` rotated or mirrored about the
//!   gluon's direction, so it is blind to a wrong phase or conjugation of the two
//!   helicities' coefficients.
//! * **Gauge invariance** (`q → q + c p`) and **colour conservation** are blind to the
//!   same errors, and to the normalisation.
//! * **Lorentz covariance** (`q` transformed with the event) sees a wrong conjugation,
//!   because the helicity states' axes are tied to the frame.
//! * **The soft limit** gives `B(q)` in closed form, direction of `q` included.
//!
//! The coefficients themselves are pinned per flow, as complex numbers, by the unit
//! tests of `helas::eval`. Nothing here sees an error common to `B(q)` and `B`.

mod common;

use common::{generate_with, sm_model};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use vibegraph::helas::color::BoundColorCorrelations;
use vibegraph::helas::eval::{AmplitudeEvaluator, BoundAmplitude, ScratchSpace, SpinCorrelatedLeg};
use vibegraph::helas::LorentzVector;
use vibegraph::phasespace::rambo_massless;
use vibegraph::ufo::EvaluatedModel;

type P = LorentzVector<f64>;

const SQRT_S: f64 = 500.0;

/// Points per process and gluon: at rest with the beams on `z`, and boosted, in turn.
const POINTS: usize = 6;

/// Agreement required, relative to `B`.
const REL_TOL: f64 = 1e-10;

/// The gluons of each process, by position.
const GLUONS: &[(&str, &[usize])] = &[
    ("u u~ > g g", &[2, 3]),
    ("g g > g g", &[0, 3]),
    ("u g > u g", &[1, 3]),
    ("e+ e- > u u~ g", &[4]),
    ("u g > e+ e- u", &[1]),
    ("u u~ > e+ e- g g", &[4, 5]),
    ("g g > e+ e- u u~", &[0, 1]),
];

fn compile(process: &str) -> AmplitudeEvaluator {
    let model = sm_model();
    let set = generate_with(process, model.as_ref()).remove(0);
    AmplitudeEvaluator::compile(&set, model.as_ref()).unwrap()
}

fn bind(evaluator: &AmplitudeEvaluator) -> BoundAmplitude<'_, f64> {
    BoundAmplitude::bind(evaluator, &EvaluatedModel::from_model(sm_model().clone()))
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

fn scaled(a: &P, s: f64) -> P {
    P::new(s * a.e(), s * a.px(), s * a.py(), s * a.pz())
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

/// Rotated about `z` by `alpha`, then about `x` by `beta`.
fn rotate(p: &P, alpha: f64, beta: f64) -> P {
    let ((sa, ca), (sb, cb)) = (alpha.sin_cos(), beta.sin_cos());
    let (x, y) = (ca * p.px() - sa * p.py(), sa * p.px() + ca * p.py());
    P::new(p.e(), x, cb * y - sb * p.pz(), sb * y + cb * p.pz())
}

fn random_beta(rng: &mut ChaCha8Rng) -> [f64; 3] {
    std::array::from_fn(|_| rng.random_range(-0.5..0.5))
}

fn point(n_out: usize, rng: &mut ChaCha8Rng) -> Vec<P> {
    let e = SQRT_S / 2.0;
    let mut momenta = vec![P::new(e, 0.0, 0.0, e), P::new(e, 0.0, 0.0, -e)];
    momenta.extend(rambo_massless(SQRT_S, n_out, rng));
    momenta
}

/// Two orthonormal spacelike vectors orthogonal to `p` and to the lightlike `n`.
fn transverse_pair(p: &P, n: &P, rng: &mut ChaCha8Rng) -> [P; 2] {
    let pn = dot(p, n);
    let mut found: Vec<P> = Vec::new();
    while found.len() < 2 {
        let v: [f64; 4] = std::array::from_fn(|_| rng.random_range(-1.0..1.0));
        let v = P::new(v[0], v[1], v[2], v[3]);
        let mut v = plus(&plus(&v, -dot(&v, n) / pn, p), -dot(&v, p) / pn, n);
        for u in &found {
            v = plus(&v, dot(&v, u), u);
        }
        found.push(scaled(&v, 1.0 / (-dot(&v, &v)).sqrt()));
    }
    [found[0], found[1]]
}

/// One amplitude with everything its correlated evaluations need.
struct Case<'a> {
    bound: BoundAmplitude<'a, f64>,
    correlations: BoundColorCorrelations<f64>,
    scratch: ScratchSpace<f64>,
}

impl<'a> Case<'a> {
    fn new(evaluator: &'a AmplitudeEvaluator) -> Self {
        let bound = bind(evaluator);
        Case {
            correlations: evaluator.color_correlations().unwrap().bind(),
            scratch: bound.scratch_space(),
            bound,
        }
    }

    /// `B` followed by every `B_ik`.
    fn color(&mut self, momenta: &[P]) -> Vec<f64> {
        let mut out = vec![f64::NAN; self.correlations.pairs().len() + 1];
        out[0] = self.bound.eval_color_correlated_m2(
            &self.correlations,
            momenta,
            &mut self.scratch,
            &mut out[1..],
        );
        out
    }

    /// `B(q)` followed by every `B_ik(q)`.
    fn spin(&mut self, gluon: &SpinCorrelatedLeg, q: &P, momenta: &[P]) -> Vec<f64> {
        let mut out = vec![f64::NAN; self.correlations.pairs().len() + 1];
        out[0] = self.bound.eval_spin_correlated_m2(
            &self.correlations,
            gluon,
            q,
            momenta,
            &mut self.scratch,
            &mut out[1..],
        );
        out
    }
}

/// Run `check(case, gluon, momenta, q₁, q₂, rng)` for every gluon of [`GLUONS`].
fn at_points(
    mut check: impl FnMut(&mut Case, &SpinCorrelatedLeg, &[P], [P; 2], &mut ChaCha8Rng) -> f64,
) {
    for &(process, legs) in GLUONS {
        let evaluator = compile(process);
        let mut case = Case::new(&evaluator);
        let mut rng = ChaCha8Rng::seed_from_u64(20_260_103);
        let mut worst = 0.0f64;
        for &leg in legs {
            let gluon = evaluator.spin_correlated_leg(leg).unwrap();
            for n in 0..POINTS {
                let mut momenta = point(evaluator.n_ext() - 2, &mut rng);
                if n % 2 == 1 {
                    let beta = random_beta(&mut rng);
                    momenta = momenta.iter().map(|p| boost(p, beta)).collect();
                }
                let reference = momenta[if leg == 0 { 1 } else { 0 }];
                let qs = transverse_pair(&momenta[leg], &reference, &mut rng);
                let dev = check(&mut case, &gluon, &momenta, qs, &mut rng);
                assert!(dev < REL_TOL, "{process}, gluon {leg}: {dev:e} of B");
                worst = worst.max(dev);
            }
        }
        println!("{process:<20} worst {worst:.1e} of B");
    }
}

/// Largest `|a − b|`, relative to `scale`.
fn deviation(a: &[f64], b: &[f64], scale: f64) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .fold(0.0, |m, (x, y)| m.max((x - y).abs() / scale))
}

/// `B(q₁) + B(q₂) = B` and `B_ik(q₁) + B_ik(q₂) = B_ik` for every pair, and `B(q) > 0`.
///
/// Catches a wrong sign or normalisation of `B_ik(q)` against `B_ik`, a helicity pair
/// left out or counted twice, and a pair of legs written at another pair's index.
#[test]
fn two_transverse_directions_add_up_to_the_unpolarised_amplitude() {
    at_points(|case, gluon, momenta, [q1, q2], _| {
        let (a, b) = (
            case.spin(gluon, &q1, momenta),
            case.spin(gluon, &q2, momenta),
        );
        let total = case.color(momenta);
        assert!(a[0] > 0.0 && b[0] > 0.0);
        let sum: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
        deviation(&sum, &total, total[0])
    });
}

/// `q → q + c p` changes nothing. Catches a coefficient that is not the contraction with
/// a vector orthogonal to `p`, such as one with the wrong metric sign on a component or
/// with a polarisation vector at another leg's momentum.
#[test]
fn a_multiple_of_the_momentum_drops_out() {
    at_points(|case, gluon, momenta, [q, _], rng| {
        let p = momenta[gluon.leg()];
        let shifted = plus(&q, rng.random_range(1.0..10.0) / p.e(), &p);
        let (a, b) = (
            case.spin(gluon, &q, momenta),
            case.spin(gluon, &shifted, momenta),
        );
        deviation(&a, &b, case.color(momenta)[0])
    });
}

/// `Σ_{k≠i} B_ik(q) = −C_i B(q)` for every coloured leg. Catches flows contracted
/// between different helicity assignments of the other legs in the correlated sum and
/// not in the diagonal one, or weights that differ between the two.
#[test]
fn colour_is_conserved_at_fixed_gluon_spin() {
    at_points(|case, gluon, momenta, [q, _], _| {
        let values = case.spin(gluon, &q, momenta);
        let pairs = case.correlations.pairs().clone();
        let scale = case.color(momenta)[0];
        pairs.legs().iter().fold(0.0f64, |worst, &i| {
            let row: f64 = pairs
                .legs()
                .iter()
                .filter_map(|&k| pairs.index(i, k))
                .map(|p| values[1 + p])
                .sum();
            let c = pairs.casimir(i).unwrap();
            let c = *c.numer() as f64 / *c.denom() as f64;
            worst.max((row + c * values[0]).abs() / scale)
        })
    });
}

/// The values are the same with the event and `q` boosted, and rotated.
///
/// Catches conjugated coefficients, which mirror `q` in a plane that is fixed to the
/// frame's `z` axis, and any assumption about the frame.
#[test]
fn values_are_lorentz_covariant() {
    at_points(|case, gluon, momenta, [q, _], rng| {
        let beta = random_beta(rng);
        let [a, b] = [(); 2].map(|_| rng.random_range(0.3..2.8));
        let rest = case.spin(gluon, &q, momenta);
        let scale = case.color(momenta)[0];
        let boosted: Vec<P> = momenta.iter().map(|p| boost(p, beta)).collect();
        let rotated: Vec<P> = momenta.iter().map(|p| rotate(p, a, b)).collect();
        let boosted = case.spin(gluon, &boost(&q, beta), &boosted);
        let rotated = case.spin(gluon, &rotate(&q, a, b), &rotated);
        deviation(&rest, &boosted, scale).max(deviation(&rest, &rotated, scale))
    });
}

/// A soft gluon off a quark–antiquark pair is polarised along the eikonal current
/// `J = p₁/(p₁·k) − p₂/(p₂·k)`: `B(q)/B = (q·J)²/(−J²)`, and the three pairs of coloured
/// legs keep their Casimir ratios `C_A/2 − C_F`, `−C_A/2`, `−C_A/2` to `B(q)`.
///
/// A closed form for the dependence on the direction of `q`, independent of the
/// evaluator's polarisation vectors. Corrections are of relative order `k⁰/√s`.
#[test]
fn a_soft_gluon_is_polarised_along_the_eikonal_current() {
    const SOFT: f64 = 1e-7;
    for (process, quarks) in [("e+ e- > u u~ g", [2, 3]), ("u u~ > e+ e- g", [0, 1])] {
        let evaluator = compile(process);
        let gluon = evaluator.spin_correlated_leg(4).unwrap();
        let mut case = Case::new(&evaluator);
        let mut rng = ChaCha8Rng::seed_from_u64(11);
        for _ in 0..POINTS {
            let e = SQRT_S / 2.0;
            let [cos, phi] = [(-0.9, 0.9), (0.0, 6.2)].map(|(a, b)| rng.random_range(a..b));
            let sin = f64::sqrt(1.0 - cos * cos);
            let k0 = SOFT * SQRT_S;
            let k = P::new(k0, k0 * sin * phi.cos(), k0 * sin * phi.sin(), k0 * cos);
            // The two hard legs take the recoil: at rest at mass √(P²), then boosted.
            let total = P::new(SQRT_S - k0, -k.px(), -k.py(), -k.pz());
            let beta = [total.px(), total.py(), total.pz()].map(|x| x / total.e());
            let hard = rambo_massless(dot(&total, &total).sqrt(), 2, &mut rng);
            let mut momenta = vec![P::new(e, 0.0, 0.0, e), P::new(e, 0.0, 0.0, -e)];
            momenta.extend(hard.iter().map(|p| boost(p, beta)));
            momenta.push(k);

            let [p1, p2] = quarks.map(|i| momenta[i]);
            let current = plus(&scaled(&p1, 1.0 / dot(&p1, &k)), -1.0 / dot(&p2, &k), &p2);
            let [q, _] = transverse_pair(&k, &p1, &mut rng);
            let want = dot(&q, &current).powi(2) / -dot(&current, &current);
            let spin = case.spin(&gluon, &q, &momenta);
            let got = spin[0] / case.color(&momenta)[0];
            assert!(
                (got - want).abs() < 100.0 * SOFT,
                "{process}: {got} against {want}"
            );
            let pairs = case.correlations.pairs();
            for (p, (i, j)) in pairs.iter().enumerate() {
                let ratio = if j == 4 { -1.5 } else { 1.5 - 4.0 / 3.0 };
                assert!(
                    (spin[1 + p] / spin[0] - ratio).abs() < REL_TOL,
                    "{process}: pair {i} {j}"
                );
            }
        }
    }
}

/// The vector `q = 0`, which a splitting without an azimuth has, gives zeros, and so does
/// a wrong number of momenta.
#[test]
fn degenerate_input_gives_zeros() {
    let evaluator = compile("e+ e- > u u~ g");
    let gluon = evaluator.spin_correlated_leg(4).unwrap();
    let mut case = Case::new(&evaluator);
    let momenta = point(3, &mut ChaCha8Rng::seed_from_u64(3));
    let q = P::new(0.0, 1.0, 0.0, 0.0);
    assert_eq!(case.spin(&gluon, &scaled(&q, 0.0), &momenta), [0.0; 4]);
    assert_eq!(case.spin(&gluon, &q, &momenta[..4]), [0.0; 4]);
}

/// A gluon prepared for one subprocess is not used with another's amplitude, even one
/// with the same number of helicities.
#[test]
#[should_panic(expected = "built for another subprocess")]
fn a_leg_of_another_subprocess_is_refused() {
    let gluon = compile("u u~ > d d~ g").spin_correlated_leg(4).unwrap();
    let evaluator = compile("d d~ > u u~ g");
    let momenta = point(3, &mut ChaCha8Rng::seed_from_u64(3));
    Case::new(&evaluator).spin(&gluon, &P::new(0.0, 1.0, 0.0, 0.0), &momenta);
}

//! Independence of the dipole cut parameter `α`: what a [`DipoleCut`] takes out of
//! the `(m+1)`-body part comes back in the integrated dipoles.
//!
//! * **By quadrature**: the integrated terms against the dipole kernels integrated
//!   over the removed region, and their sum against the printed `I(α)` and `K(x, α)`.
//! * **By phase space**: the change of `Σ D` integrated over the real emission's own
//!   phase space, which knows nothing of the dipoles' variables, against the change of
//!   the integrated terms over the Born's. No one-loop amplitude enters, so the
//!   processes may have a jet in the Born, and with it dipoles that connect incoming
//!   and outgoing partons.
//!
//! Blind to everything that does not depend on `α`: a constant common to all `α` in an
//! integrated dipole, and the real matrix element.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use super::dipole::cut::{Configuration, DipoleCut};
use super::dipole::kernels::{FinalSplitting, InitialSplitting, C_F};
use super::dipole::kinematics::{
    FinalFinal, FinalInitial, InitialFinal, InitialInitial, InitialInitialEmission,
};
use super::insertion::distribution::integrate;
use super::insertion::kernels::{
    color_average_ratio, emitter, incoming, splitting_function, Parton,
};
use super::insertion::{restriction, BornPoint};
use super::integrand::observable::Observable;
use super::integrand::process::{massless_quarks, real_emissions, NloProcess, Renormalisation};
use super::integrand::{FixedBeamNlo, Part};
use super::subtraction::{CorrelatedBorn, Legs, Splitting, Subprocesses, SubtractionScratch};
use super::virtuals::QuarkLineProvider;
use crate::budget::{Budget, StopSignal};
use crate::coupling::alphas::{AlphaSSource, NLoop, RunningAlphaS};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::FixedBeams;
use crate::helas::eval::BoundAmplitude;
use crate::helas::repr::lorentz::LorentzVector;
use crate::phasespace::rambo::rambo;
use crate::phasespace::GEV2_TO_PB;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

const ALPHA_S: f64 = 0.118;
const N_F: u32 = 4;
const ALPHAS: [f64; 2] = [0.5, 0.1];
const INITIAL: [InitialSplitting; 4] = [
    InitialSplitting::QuarkToQuark,
    InitialSplitting::GluonToQuark,
    InitialSplitting::QuarkToGluon,
    InitialSplitting::GluonToGluon,
];

#[track_caller]
fn close(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance * want.abs().max(1.0),
        "{what}: {got} against {want}"
    );
}

fn model() -> EvaluatedModel {
    let mut model = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    model.set_alpha_s(ALPHA_S).unwrap();
    model
}

// ---------------------------------------------------------------------------
// The parameter

/// Catches a cut that accepts a meaningless `α`, or that is not the identity at 1.
#[test]
fn the_parameter_is_in_the_unit_interval() {
    for bad in [0.0, -0.1, 1.0 + 1e-12, f64::NAN, f64::INFINITY] {
        assert!(DipoleCut::uniform(bad).is_err(), "{bad}");
    }
    assert_eq!(DipoleCut::uniform(1.0).unwrap(), DipoleCut::default());
    let cut = DipoleCut::default()
        .with(Configuration::InitialFinal, 0.3)
        .unwrap();
    for c in Configuration::ALL {
        let restricted = c == Configuration::InitialFinal;
        assert_eq!(cut.keeps(c, 0.31), !restricted);
        assert!(cut.keeps(c, 0.3) && DipoleCut::default().keeps(c, 1.0 + 1e-15));
    }
}

// ---------------------------------------------------------------------------
// Quadrature

fn nowhere() -> Momentum {
    Momentum::new(0.0, 0.0, 0.0, 0.0)
}

/// The integrated terms against the kernels of the dipoles themselves, integrated
/// numerically over the removed region with the measures of equations `dpi`, `dpiax`,
/// `dpaikx` and `dpiabx`.
///
/// Catches any wrong term of the closed forms, per configuration and splitting. Blind
/// to an error of the kernels away from their limits, and to which variable the dipoles
/// are cut on.
#[test]
fn integrated_terms_are_the_kernels_over_the_removed_region() {
    let outgoing = |n_f: u32| {
        let gluon = [
            (FinalSplitting::GluonGluon, 0.5),
            (FinalSplitting::QuarkAntiquark, f64::from(n_f)),
        ];
        [
            (Parton::Quark, vec![(FinalSplitting::QuarkGluon, 1.0)]),
            (Parton::Gluon, gluon.to_vec()),
        ]
    };
    for alpha in [0.9, 0.5, 0.1, 0.01] {
        for n_f in [0, 4] {
            for (parton, splittings) in outgoing(n_f) {
                let what = format!("{parton:?}, α = {alpha}, n_f = {n_f}");
                let averaged = |kernel: &dyn Fn(FinalSplitting, f64) -> f64| -> f64 {
                    let sum = |z| splittings.iter().map(|&(s, w)| w * kernel(s, z)).sum();
                    integrate(0.0, 1.0, sum)
                };
                let want = integrate(alpha, 1.0, |y| {
                    let at = |s: FinalSplitting, z_i: f64| {
                        let point = FinalFinal {
                            emitter: nowhere(),
                            spectator: nowhere(),
                            y,
                            z_i,
                            z_j: 1.0 - z_i,
                            pair_invariant: 1.0,
                            q: nowhere(),
                        };
                        s.final_final(&point).spin_average()
                    };
                    (1.0 - y) / y * averaged(&at)
                });
                close(
                    restriction::final_final(parton, alpha, n_f),
                    want,
                    1e-9,
                    &what,
                );
                for x in [0.03, 0.3, 0.7, 0.95, 0.995] {
                    let at = |s: FinalSplitting, z_i: f64| {
                        let point = FinalInitial {
                            emitter: nowhere(),
                            spectator: nowhere(),
                            x,
                            one_minus_x: 1.0 - x,
                            z_i,
                            z_j: 1.0 - z_i,
                            pair_invariant: 1.0,
                            q: nowhere(),
                        };
                        s.final_initial(&point).spin_average()
                    };
                    let want = if 1.0 - x > alpha {
                        averaged(&at) / (1.0 - x)
                    } else {
                        0.0
                    };
                    let got = restriction::final_initial(parton, alpha, n_f, x);
                    close(got, want, 1e-9, &what);
                }
            }
        }
        for splitting in INITIAL {
            for x in [0.03, 0.3, 0.7, 0.95, 0.995] {
                let what = format!("{splitting:?}, α = {alpha}, x = {x}");
                let want = integrate(alpha, 1.0, |u_i| {
                    let point = InitialFinal {
                        emitter: nowhere(),
                        spectator: nowhere(),
                        x,
                        one_minus_x: 1.0 - x,
                        u_i,
                        pair_invariant: 1.0,
                        q: nowhere(),
                    };
                    splitting.initial_final(&point).spin_average() / u_i
                });
                close(
                    restriction::initial_final(splitting, alpha, x),
                    want,
                    1e-9,
                    &what,
                );
                let beam = |z: f64| Momentum::new(1.0, 0.0, 0.0, z);
                let integrand = |v_i: f64| {
                    let real = InitialInitialEmission {
                        one_minus_x: 1.0 - x,
                        v_i,
                        phi: 0.4,
                    }
                    .emit(&beam(1.0), &beam(-1.0));
                    let point = InitialInitial::map(&real.p_a, &real.p_i, &real.p_b);
                    splitting.initial_initial(&point).spin_average() / v_i
                };
                let want = if 1.0 - x > alpha {
                    integrate(alpha, 1.0 - x, integrand)
                } else {
                    0.0
                };
                close(
                    restriction::initial_initial(splitting, alpha, x),
                    want,
                    1e-8,
                    &what,
                );
            }
        }
    }
    for splitting in INITIAL {
        let limit = restriction::initial_final(splitting, 0.2, 1.0);
        let near = restriction::initial_final(splitting, 0.2, 1.0 - 1e-9);
        close(near, limit, 1e-7, "x → 1");
    }
}

/// `∫₀¹dx K̄^{ab}(x, α) f(x)` and the same of `K̃`, with the `δ(1−x)` and
/// `1 − α` prescriptions, minus their values at `α = 1`: the unnumbered equations for
/// `K̄`, `K̃` and `α(x)` in hep-ph/0307268, term by term as printed.
fn printed_change(
    splitting: InitialSplitting,
    n_f: u32,
    alpha: f64,
    f: &dyn Fn(f64) -> f64,
) -> [f64; 2] {
    let diagonal = incoming(splitting) == emitter(splitting);
    let parton = emitter(splitting);
    let charge = if diagonal { parton.casimir() } else { 0.0 };
    let probability = splitting_function(splitting, n_f);
    let at_one = f(1.0);
    let split =
        |g: &dyn Fn(f64) -> f64| integrate(0.0, 1.0 - alpha, g) + integrate(1.0 - alpha, 1.0, g);
    let k_i = |a: f64| -charge * a.ln().powi(2) + parton.gamma(n_f) * (a - 1.0 - a.ln());
    let theta = |condition: bool| f64::from(u8::from(condition));
    let k_bar = split(&|x| {
        let regular = probability.regular(x) * alpha.ln();
        let soft = 2.0 / (1.0 - x)
            * ((alpha * (2.0 - x) / (1.0 + alpha - x)).ln()
                - ((2.0 - x) / (1.0 - x)).ln() * theta(x < 1.0 - alpha));
        (regular + charge * soft) * f(x)
    }) + if diagonal {
        at_one * (charge * alpha.ln().powi(2) - k_i(alpha))
    } else {
        0.0
    };
    let k_tilde = split(&|x| {
        let averaged = probability.regular(x) + 2.0 * charge / (1.0 - x);
        let of_x = (alpha / (1.0 - x)).min(1.0);
        let plus = 2.0 / (1.0 - x) * (1.0 / (1.0 - x)).ln() * (f(x) - at_one);
        let soft = 2.0 / (1.0 - x)
            * (((1.0 + alpha - x) / alpha).ln() - (2.0 - x).ln() * theta(x > 1.0 - alpha));
        // At α = 1 the last bracket vanishes and the prescription starts at 0.
        (-probability.regular(x) * alpha.ln() + averaged * of_x.ln() + charge * soft) * f(x)
            + charge * plus * theta(x < 1.0 - alpha)
    });
    [k_bar, k_tilde]
}

/// With one `α`, the changes summed over `I` and both beams' `K` are those of the
/// printed `I(α)` and `K(x, α)`, on Born points whose colour correlations are real.
///
/// Catches a wrong sign, colour factor or leg in the assembly of either side, and a
/// misprint of the paper that the derivation does not share. Blind to a term moved
/// between `I` and `K`, which is what the two forms differ in.
#[test]
fn one_parameter_gives_the_printed_operators() {
    let evaluated = model();
    let orders = |qcd, qed| BTreeMap::from([("QCD".to_owned(), qcd), ("QED".to_owned(), qed)]);
    let mut rng = ChaCha8Rng::seed_from_u64(0x0307_0268);
    for (legs, qcd, qed) in [
        (Legs::new(&[2, -2], &[-11, 11]), 0, 2),
        (Legs::new(&[2, 21], &[-11, 11, 2]), 1, 2),
        (Legs::new(&[11, 2], &[11, 2, 21]), 1, 2),
        (Legs::new(&[2, 21], &[2, 21]), 2, 0),
        (Legs::new(&[-11, 11], &[2, -2, 21]), 1, 2),
    ] {
        let born = Subprocesses::new(&evaluated, &orders(qcd, qed))
            .born(&legs)
            .unwrap()
            .unwrap();
        let n_out = legs.pdg().len() - 2;
        let u: Vec<f64> = (0..4 * n_out).map(|_| rng.random()).collect();
        let mut momenta = FixedBeams::massless(300.0).momenta().to_vec();
        momenta.extend(rambo(300.0, &vec![0.0; n_out], &u).momenta);
        with_born_point(&born, &evaluated, &momenta, |point| {
            for alpha in [0.7, 0.1] {
                let cut = DipoleCut::uniform(alpha).unwrap();
                let f = |x: f64| x * (1.0 + x * x);
                let coloured = point.pairs.legs();
                let b = |i: usize, k: usize| {
                    point.pairs.index(i, k).map_or(0.0, |n| point.correlated[n])
                };
                let own = |restriction: &restriction::KRestriction| {
                    let g = |x: f64| restriction.at(x) * f(x);
                    integrate(0.0, 1.0 - alpha, g) + integrate(1.0 - alpha, 1.0, g)
                };
                let printed = |leg: usize, splitting: InitialSplitting| {
                    let charge = emitter(splitting).casimir();
                    let [bar, tilde] = printed_change(splitting, N_F, alpha, &f);
                    let mut sum = bar * point.born - b(1 - leg, leg) / charge * tilde;
                    if incoming(splitting) == emitter(splitting) {
                        // [1/(1−x)]_{1−α} + α δ(1−x) − ([1/(1−x)]_+ + δ(1−x)).
                        let lost = integrate(0.0, 1.0 - alpha, |x| (f(x) - f(1.0)) / (1.0 - x));
                        let recoil = (alpha - 1.0) * f(1.0) - lost;
                        for &i in coloured.iter().filter(|&&i| i >= 2) {
                            let parton = point.parton(i).unwrap();
                            sum += b(i, leg) * parton.gamma(N_F) / parton.casimir() * recoil;
                        }
                    }
                    sum * color_average_ratio(splitting)
                };
                let printed_i: f64 = coloured
                    .iter()
                    .map(|&i| {
                        let parton = point.parton(i).unwrap();
                        let log = alpha.ln();
                        let constant =
                            -parton.casimir() * log * log + parton.gamma(N_F) * (alpha - 1.0 - log);
                        let all: f64 = coloured.iter().map(|&k| b(i, k)).sum();
                        -all / parton.casimir() * constant
                    })
                    .sum();
                let mut got = point.i_restriction(&cut, N_F) * f(1.0);
                let mut want = printed_i * f(1.0);
                for leg in 0..2 {
                    let Some(parton) = point.parton(leg) else {
                        continue;
                    };
                    for splitting in INITIAL.into_iter().filter(|&s| emitter(s) == parton) {
                        let change = own(&point.k_restriction(leg, splitting, &cut, N_F));
                        if incoming(splitting) == parton {
                            got += change;
                            want += printed(leg, splitting);
                        } else {
                            let what = format!("{legs}, leg {leg}, {splitting:?}, α = {alpha}");
                            let unit = point.born;
                            close(change / unit, printed(leg, splitting) / unit, 1e-9, &what);
                        }
                    }
                }
                assert!(want.abs() > 1e-2 * point.born);
                let what = format!("{legs}, α = {alpha}");
                close(got / point.born, want / point.born, 1e-9, &what);
            }
        });
    }
}

fn with_born_point<T>(
    born: &CorrelatedBorn,
    evaluated: &EvaluatedModel,
    momenta: &[Momentum],
    f: impl FnOnce(&BornPoint) -> T,
) -> T {
    let bound = BoundAmplitude::<f64>::bind(born.evaluator(), evaluated);
    let pairs = born.correlations().pairs();
    let mut correlated = vec![0.0; pairs.len()];
    let mut scratch = bound.scratch_space();
    let value =
        bound.eval_color_correlated_m2(born.correlations(), momenta, &mut scratch, &mut correlated);
    f(&BornPoint {
        pairs,
        momenta,
        born: value,
        correlated: &correlated,
    })
}

// ---------------------------------------------------------------------------
// Phase space

/// A partonic beam pair at a fixed energy and the Borns its radiation leads to.
struct Row {
    name: &'static str,
    incoming: [i64; 2],
    sqrt_s: f64,
    /// Borns with outgoing legs `e+ e-` first where they have leptons. Their incoming
    /// legs may differ from the row's by one initial-state splitting.
    borns: Vec<Legs>,
    qcd: u32,
    selection: Selection,
}

/// What a dipole, or a Born point, is counted by.
#[derive(Clone, Copy)]
enum Selection {
    /// `60 GeV < m(ll) < 120 GeV`, which every phase-space map here generates.
    Mass,
    /// The same with `p_T(ll)` above a value in GeV: colourless, and it keeps the jet
    /// of a one-jet Born away from both beams.
    MassAndPt(f64),
    /// Every pair of partons above a fraction of `s`. It acts on partons: allowed here
    /// because each side of the comparison sees Born momenta only.
    Resolved(f64),
}

impl Selection {
    fn accepts(self, momenta: &[Momentum]) -> bool {
        match self {
            Self::Mass => true,
            Self::MassAndPt(minimum) => {
                let pair = momenta[2] + momenta[3];
                pair.px().hypot(pair.py()) > minimum
            }
            Self::Resolved(fraction) => {
                let s = (momenta[0] + momenta[1]).m2();
                let partons = &momenta[2..];
                partons.iter().enumerate().all(|(n, p)| {
                    partons[n + 1..]
                        .iter()
                        .all(|q| (*p + *q).m2() > fraction * s)
                })
            }
        }
    }
}

const MASS_WINDOW: [f64; 2] = [60.0, 120.0];
const Z: [f64; 2] = [91.188, 2.4414];

/// A squared lepton-pair mass in [`MASS_WINDOW`], and its Jacobian.
fn pair_mass2(u: f64) -> (f64, f64) {
    let width = Z[0] * Z[1];
    let angle = |m: f64| ((m * m - Z[0] * Z[0]) / width).atan();
    let (lo, hi) = (angle(MASS_WINDOW[0]), angle(MASS_WINDOW[1]));
    let offset = (lo + u * (hi - lo)).tan();
    let jacobian = (hi - lo) * width * (1.0 + offset * offset);
    (Z[0] * Z[0] + width * offset, jacobian)
}

/// Outgoing momenta in the centre of mass and the volume weight without powers of
/// `2π`: flat, but for the mass of a lepton pair.
fn outgoing(
    sqrt_s: f64,
    leptons: bool,
    partons: usize,
    rng: &mut ChaCha8Rng,
) -> Option<(Vec<Momentum>, f64)> {
    let mut uniforms = |n: usize| -> Vec<f64> { (0..n).map(|_| rng.random()).collect() };
    if !leptons {
        let point = rambo(sqrt_s, &vec![0.0; partons], &uniforms(4 * partons));
        return Some((point.momenta, point.weight));
    }
    let (m2, jacobian) = pair_mass2(uniforms(1)[0]);
    let mass = m2.sqrt();
    if mass >= sqrt_s {
        return None;
    }
    let mut masses = vec![0.0; partons + 1];
    masses[0] = mass;
    let point = rambo(sqrt_s, &masses, &uniforms(4 * partons + 4));
    let pair = point.momenta[0];
    let decay = rambo(mass, &[0.0, 0.0], &uniforms(8));
    let beta = [pair.px(), pair.py(), pair.pz()].map(|p| p / pair.e());
    let mut momenta: Vec<Momentum> = decay.momenta.iter().map(|p| p.boost(beta)).collect();
    momenta.extend_from_slice(&point.momenta[1..]);
    Some((momenta, jacobian * point.weight * decay.weight))
}

/// What a dipole is, for the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Kind {
    QuarkToQuarkGluon,
    GluonToGluonGluon,
    GluonToQuarkPair,
    IncomingQuarkToQuark,
    IncomingGluonToQuark,
    IncomingQuarkToGluon,
    IncomingGluonToGluon,
}

type Key = (Configuration, Kind);

fn incoming_kind(splitting: InitialSplitting) -> Kind {
    match splitting {
        InitialSplitting::QuarkToQuark => Kind::IncomingQuarkToQuark,
        InitialSplitting::GluonToQuark => Kind::IncomingGluonToQuark,
        InitialSplitting::QuarkToGluon => Kind::IncomingQuarkToGluon,
        InitialSplitting::GluonToGluon => Kind::IncomingGluonToGluon,
    }
}

fn kind(splitting: Splitting) -> Kind {
    match splitting {
        Splitting::Final { kind, .. } => match kind {
            FinalSplitting::QuarkGluon => Kind::QuarkToQuarkGluon,
            FinalSplitting::GluonGluon => Kind::GluonToGluonGluon,
            FinalSplitting::QuarkAntiquark => Kind::GluonToQuarkPair,
        },
        Splitting::Initial { kind, .. } => incoming_kind(kind),
    }
}

/// Weights of one integral per `α`.
#[derive(Clone, Copy, Default)]
struct Sums {
    sum: [f64; 2],
    squares: [f64; 2],
}

/// `(value, variance)` per dipole kind and `α`, in pb.
type Changes = BTreeMap<Key, [(f64, f64); 2]>;

/// Integrate `sample`, which adds to the weights of a point.
fn monte_carlo(
    points: usize,
    rng: &mut ChaCha8Rng,
    mut sample: impl FnMut(&mut ChaCha8Rng, &mut BTreeMap<Key, [f64; 2]>),
) -> Changes {
    let mut sums: BTreeMap<Key, Sums> = BTreeMap::new();
    let mut weights: BTreeMap<Key, [f64; 2]> = BTreeMap::new();
    for _ in 0..points {
        weights.values_mut().for_each(|w| *w = [0.0; 2]);
        sample(rng, &mut weights);
        for (&key, w) in &weights {
            let sums = sums.entry(key).or_default();
            for (n, w) in w.iter().enumerate() {
                sums.sum[n] += w;
                sums.squares[n] += w * w;
            }
        }
    }
    let n = points as f64;
    sums.into_iter()
        .map(|(key, s)| {
            let estimate = |a: usize| {
                let mean = s.sum[a] / n;
                (mean, (s.squares[a] / n - mean * mean) / n)
            };
            (key, [estimate(0), estimate(1)])
        })
        .collect()
}

fn add(total: &mut Changes, part: Changes) {
    for (key, values) in part {
        let entry = total.entry(key).or_default();
        for (total, value) in entry.iter_mut().zip(values) {
            total.0 += value.0;
            total.1 += value.1;
        }
    }
}

/// The colour and spin average over incoming legs, over the flux `2ŝ`, in pb.
fn incoming_factor(incoming: &[i64], s_hat: f64) -> f64 {
    let colours = |pdg: &i64| match pdg.abs() {
        1..=6 => 3.0,
        21 => 8.0,
        _ => 1.0,
    };
    let states: f64 = incoming.iter().map(|p| 2.0 * colours(p)).product();
    GEV2_TO_PB / (states * 2.0 * s_hat)
}

fn identical_particles(outgoing: &[i64]) -> f64 {
    let mut counts: BTreeMap<i64, u32> = BTreeMap::new();
    outgoing
        .iter()
        .for_each(|&p| *counts.entry(p).or_default() += 1);
    counts
        .values()
        .map(|&n| f64::from((1..=n).product::<u32>()))
        .product::<f64>()
        .recip()
}

fn two_pi(n_out: usize) -> f64 {
    (2.0 * PI).powi(4 - 3 * n_out as i32)
}

fn sorted(legs: &Legs) -> Legs {
    let (incoming, outgoing) = legs.pdg().split_at(2);
    let mut outgoing = outgoing.to_vec();
    outgoing.sort_unstable();
    Legs::new(incoming, &outgoing)
}

impl Row {
    fn leptons(&self) -> bool {
        !matches!(self.selection, Selection::Resolved(_))
    }

    /// Outgoing partons of the Borns.
    fn partons(&self) -> usize {
        self.borns[0].pdg().len() - 2 - if self.leptons() { 2 } else { 0 }
    }

    fn subprocesses(&self, evaluated: &EvaluatedModel) -> Subprocesses {
        let orders = [("QCD".to_owned(), self.qcd), ("QED".to_owned(), 2)];
        Subprocesses::new(evaluated, &BTreeMap::from(orders))
    }

    fn reals(&self, evaluated: &EvaluatedModel) -> Vec<Legs> {
        let quarks = massless_quarks(evaluated);
        assert_eq!(quarks.len(), N_F as usize);
        let mut seen = Vec::new();
        let mut reals = Vec::new();
        for born in &self.borns {
            for real in real_emissions(born, &quarks, evaluated.model()).unwrap() {
                if real.pdg()[..2] == self.incoming && !seen.contains(&sorted(&real)) {
                    seen.push(sorted(&real));
                    reals.push(real);
                }
            }
        }
        reals
    }

    /// The change of the `(m+1)`-body part: `Σ_d D_d J(mapped_d)` at `α = 1` minus
    /// itself at each `α`, over the real phase space.
    fn emission_side(&self, evaluated: &EvaluatedModel, points: usize, seed: u64) -> Changes {
        let mut subprocesses = self.subprocesses(evaluated);
        let known: Vec<Legs> = self.borns.iter().map(sorted).collect();
        let mut total = Changes::new();
        for (stream, legs) in self.reals(evaluated).iter().enumerate() {
            let real = subprocesses.real(legs).unwrap();
            let keys: Vec<Option<Key>> = real
                .dipoles()
                .iter()
                .map(|d| {
                    known
                        .contains(&sorted(&d.born))
                        .then(|| (d.configuration(), kind(d.splitting)))
                })
                .collect();
            let full = real.bind(evaluated).unwrap();
            let cut = ALPHAS.map(|alpha| {
                let mut bound = real.bind(evaluated).unwrap();
                bound.set_cut(DipoleCut::uniform(alpha).unwrap());
                bound
            });
            let factor = incoming_factor(&self.incoming, self.sqrt_s.powi(2))
                * identical_particles(&legs.pdg()[2..])
                * two_pi(legs.pdg().len() - 2);
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(1 + stream as u64);
            let mut scratch = [(); 3].map(|()| SubtractionScratch::default());
            let part = monte_carlo(points, &mut rng, |rng, weights| {
                let Some((out, weight)) =
                    outgoing(self.sqrt_s, self.leptons(), self.partons() + 1, rng)
                else {
                    return;
                };
                let mut momenta = FixedBeams::massless(self.sqrt_s).momenta().to_vec();
                momenta.extend(out);
                let [all, scratch @ ..] = &mut scratch;
                let all = full.eval_dipoles(&momenta, all);
                for (a, (bound, scratch)) in cut.iter().zip(scratch).enumerate() {
                    let kept = bound.eval_dipoles(&momenta, scratch);
                    assert_eq!(kept.len(), all.len());
                    for ((kept, all), key) in kept.iter().zip(all).zip(&keys) {
                        let Some(key) = key else { continue };
                        assert_eq!(kept.momenta, all.momenta);
                        let entry = weights.entry(*key).or_default();
                        if self.selection.accepts(&all.momenta) {
                            entry[a] += factor * weight * (all.value - kept.value);
                        }
                    }
                }
            });
            add(&mut total, part);
        }
        total
    }

    /// The change of the integrated dipoles over the Born phase space, for the row's
    /// incoming partons.
    fn integrated_side(&self, evaluated: &EvaluatedModel, points: usize, seed: u64) -> Changes {
        let mut subprocesses = self.subprocesses(evaluated);
        let mut total = Changes::new();
        let s = self.sqrt_s.powi(2);
        let beams = [
            Configuration::FinalInitial,
            Configuration::InitialFinal,
            Configuration::InitialInitial,
        ];
        // For each α, the uniform cut restricted to one configuration.
        let only = |c, alpha| DipoleCut::default().with(c, alpha).unwrap();
        for (stream, legs) in self.borns.iter().enumerate() {
            let born = subprocesses.born(legs).unwrap().unwrap();
            let bound = BoundAmplitude::<f64>::bind(born.evaluator(), evaluated);
            let mut scratch = bound.scratch_space();
            let pairs = born.correlations().pairs();
            let mut correlated = vec![0.0; pairs.len()];
            let own = [legs.pdg()[0], legs.pdg()[1]];
            let splittings: Vec<(usize, InitialSplitting)> = (0..2)
                .filter(|&leg| own[1 - leg] == self.incoming[1 - leg])
                .filter_map(|leg| Some((leg, incoming_splitting(self.incoming[leg], own[leg])?)))
                .collect();
            assert!(own == self.incoming || splittings.len() == 1, "{legs}");
            let n_out = legs.pdg().len() - 2;
            assert_eq!(identical_particles(&legs.pdg()[2..]), 1.0);
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            rng.set_stream(1001 + stream as u64);
            let part = monte_carlo(points, &mut rng, |rng, weights| {
                let threshold = MASS_WINDOW[0].powi(2) / s;
                let (x, out, weight) = match (self.partons(), self.leptons()) {
                    // Without a jet the pair's mass fixes x.
                    (0, _) => {
                        let (m2, jacobian) = pair_mass2(rng.random());
                        let u: Vec<f64> = (0..8).map(|_| rng.random()).collect();
                        let pair = rambo(m2.sqrt(), &[0.0, 0.0], &u);
                        (m2 / s, pair.momenta, jacobian / s * pair.weight)
                    }
                    (partons, true) => {
                        let x = rng.random_range(threshold..1.0);
                        match outgoing((x * s).sqrt(), true, partons, rng) {
                            Some((out, weight)) => (x, out, weight * (1.0 - threshold)),
                            None => return,
                        }
                    }
                    (partons, false) => {
                        let (out, weight) = outgoing(self.sqrt_s, false, partons, rng).unwrap();
                        (1.0, out, weight)
                    }
                };
                let mut momenta = FixedBeams::massless((x * s).sqrt()).momenta().to_vec();
                momenta.extend(out);
                let accepted = self.selection.accepts(&momenta);
                let value = bound.eval_color_correlated_m2(
                    born.correlations(),
                    &momenta,
                    &mut scratch,
                    &mut correlated,
                );
                let point = BornPoint {
                    pairs,
                    momenta: &momenta,
                    born: value,
                    correlated: &correlated,
                };
                let factor = if accepted {
                    weight * incoming_factor(&self.incoming, x * s) * two_pi(n_out) * ALPHA_S
                        / (2.0 * PI)
                } else {
                    0.0
                };
                let mut score = |key: Key, a: usize, value: f64| {
                    weights.entry(key).or_default()[a] += factor * value;
                };
                for (a, alpha) in ALPHAS.into_iter().enumerate() {
                    if x == 1.0 {
                        let cut = only(Configuration::FinalFinal, alpha);
                        let of = |i, n_f| point.i_restriction_of(i, &cut, n_f);
                        for &i in pairs.legs() {
                            let ff = |kind| (Configuration::FinalFinal, kind);
                            if point.parton(i) == Some(Parton::Quark) {
                                score(ff(Kind::QuarkToQuarkGluon), a, of(i, N_F));
                            } else {
                                let (gluons, all) = (of(i, 0), of(i, N_F));
                                score(ff(Kind::GluonToGluonGluon), a, gluons);
                                score(ff(Kind::GluonToQuarkPair), a, all - gluons);
                            }
                        }
                        continue;
                    }
                    for &(leg, splitting) in &splittings {
                        for c in beams {
                            let at = |n_f| {
                                point
                                    .k_restriction(leg, splitting, &only(c, alpha), n_f)
                                    .at(x)
                            };
                            let all = at(N_F);
                            if c != Configuration::FinalInitial {
                                let has_spectator = match c {
                                    Configuration::InitialInitial => {
                                        point.parton(1 - leg).is_some()
                                    }
                                    _ => pairs.legs().iter().any(|&k| k >= 2),
                                };
                                if has_spectator {
                                    score((c, incoming_kind(splitting)), a, all);
                                }
                                continue;
                            }
                            if incoming(splitting) != emitter(splitting) {
                                assert_eq!(all, 0.0);
                                continue;
                            }
                            let jets: Vec<_> = (2..momenta.len())
                                .filter_map(|leg| point.parton(leg))
                                .collect();
                            match jets[..] {
                                [] => assert_eq!(all, 0.0),
                                [Parton::Quark] => score((c, Kind::QuarkToQuarkGluon), a, all),
                                [Parton::Gluon] => {
                                    score((c, Kind::GluonToGluonGluon), a, at(0));
                                    score((c, Kind::GluonToQuarkPair), a, all - at(0));
                                }
                                _ => panic!("the table has one jet at most"),
                            }
                        }
                    }
                }
            });
            add(&mut total, part);
        }
        total
    }
}

/// How the beam parton `a` becomes the Born's `b`, if one splitting does it.
fn incoming_splitting(a: i64, b: i64) -> Option<InitialSplitting> {
    let quark = |p: i64| (1..=6).contains(&p.abs());
    match (a, b) {
        (21, 21) => Some(InitialSplitting::GluonToGluon),
        (21, b) if quark(b) => Some(InitialSplitting::GluonToQuark),
        (a, 21) if quark(a) => Some(InitialSplitting::QuarkToGluon),
        (a, b) if quark(a) && a == b => Some(InitialSplitting::QuarkToQuark),
        _ => None,
    }
}

fn rows() -> Vec<Row> {
    let born =
        |incoming: [i64; 2], jets: &[i64]| Legs::new(&incoming, &[&[-11, 11], jets].concat());
    vec![
        Row {
            name: "e+ e- > u u~ g",
            incoming: [-11, 11],
            sqrt_s: 200.0,
            borns: vec![Legs::new(&[-11, 11], &[2, -2, 21])],
            qcd: 1,
            selection: Selection::Resolved(0.1),
        },
        Row {
            name: "u u~ > e+ e-",
            incoming: [2, -2],
            sqrt_s: 130.0,
            borns: vec![born([2, -2], &[])],
            qcd: 0,
            selection: Selection::Mass,
        },
        Row {
            name: "g u > (u~ u >) e+ e-",
            incoming: [21, 2],
            sqrt_s: 130.0,
            borns: vec![born([-2, 2], &[])],
            qcd: 0,
            selection: Selection::Mass,
        },
        Row {
            name: "u g > e+ e- + jet",
            incoming: [2, 21],
            sqrt_s: 300.0,
            borns: vec![born([2, 21], &[2]), born([2, -2], &[21])],
            qcd: 1,
            selection: Selection::MassAndPt(60.0),
        },
        Row {
            name: "u u~ > e+ e- + jet",
            incoming: [2, -2],
            sqrt_s: 300.0,
            borns: vec![
                born([2, -2], &[21]),
                born([21, -2], &[-2]),
                born([2, 21], &[2]),
            ],
            qcd: 1,
            selection: Selection::MassAndPt(60.0),
        },
    ]
}

/// One line of the table: both sides over the seeds.
struct Comparison {
    key: Key,
    alpha: f64,
    /// Unweighted mean, quoted error of the mean and `χ²/dof` of the seeds.
    emission: [f64; 3],
    integrated: [f64; 3],
}

impl Comparison {
    /// The sum of the two changes, relative to one of them, and its error.
    fn residual(&self) -> (f64, f64) {
        let scale = self.integrated[0].abs();
        let sum = self.emission[0] + self.integrated[0];
        (
            sum / scale,
            self.emission[1].hypot(self.integrated[1]) / scale,
        )
    }
}

fn compare(row: &Row, points: usize, seeds: std::ops::Range<u64>) -> Vec<Comparison> {
    let evaluated = model();
    let runs: Vec<[Changes; 2]> = seeds
        .into_par_iter()
        .map(|seed| {
            [
                row.emission_side(&evaluated, points, seed),
                row.integrated_side(&evaluated, points, seed),
            ]
        })
        .collect();
    let keys: Vec<Key> = runs[0][1].keys().copied().collect();
    for [emission, integrated] in &runs {
        assert!(
            emission.keys().eq(&keys) && integrated.keys().eq(&keys),
            "{}: dipoles {:?}, integrals {keys:?}",
            row.name,
            emission.keys()
        );
    }
    let combine = |side: usize, key: Key, a: usize| {
        let seeds: Vec<(f64, f64)> = runs.iter().map(|r| r[side][&key][a]).collect();
        let n = seeds.len() as f64;
        let mean = seeds.iter().map(|s| s.0).sum::<f64>() / n;
        let variance = seeds.iter().map(|s| s.1).sum::<f64>() / n;
        let scatter = seeds.iter().map(|s| (s.0 - mean).powi(2)).sum::<f64>() / (n - 1.0);
        [mean, (variance / n).sqrt(), scatter / variance]
    };
    let mut lines = Vec::new();
    for key in keys {
        for (a, alpha) in ALPHAS.into_iter().enumerate() {
            let line = Comparison {
                key,
                alpha,
                emission: combine(0, key, a),
                integrated: combine(1, key, a),
            };
            let (residual, error) = line.residual();
            println!(
                "| {} | {:?} | {:?} | {alpha} | {:.5e} ± {:.1e} [{:.2}] | {:.5e} ± {:.1e} [{:.2}] | {:+.4} ± {:.4} | {:+.1} |",
                row.name, key.0, key.1,
                line.emission[0], line.emission[1], line.emission[2],
                line.integrated[0], line.integrated[1], line.integrated[2],
                residual, error, residual / error,
            );
            lines.push(line);
        }
    }
    lines
}

/// The change of the `(m+1)`-body part against that of the integrated terms, five
/// seeds, in every process and separately for every configuration and splitting.
///
/// Catches a wrong `α` term of any family, a cut on another variable than the one
/// integrated over, a cut on one side only, a wrong colour ratio or flux of a rescaled
/// beam. Blind to terms without `α`.
#[test]
fn restricting_the_dipoles_moves_nothing() {
    let mut covered = Vec::new();
    for row in rows() {
        for line in compare(&row, 40_000, 1..6) {
            let (residual, error) = line.residual();
            let what = format!("{}, {:?}, α = {}", row.name, line.key, line.alpha);
            assert!(line.integrated[0].abs() > 0.0, "{what} is not exercised");
            assert!(error < 0.05, "{what}: error {error} says nothing");
            assert!(residual.abs() < 4.0 * error, "{what}: {residual} ± {error}");
            covered.push(line.key);
        }
    }
    covered.sort_unstable();
    covered.dedup();
    assert_eq!(covered.len(), 3 + 3 + 4 + 4, "every family: {covered:?}");
}

/// The same comparison with more points and other seeds, for the numbers.
#[test]
#[ignore = "minutes; prints the table"]
fn restricting_the_dipoles_moves_nothing_at_high_statistics() {
    for row in rows() {
        for line in compare(&row, 200_000, 101..121) {
            let (residual, error) = line.residual();
            let what = format!("{}, {:?}, α = {}", row.name, line.key, line.alpha);
            assert!(residual.abs() < 4.5 * error, "{what}: {residual} ± {error}");
        }
    }
}

/// One process of the table at any budget, from `NLO_ALPHA_ROW` (a row's name),
/// `NLO_ALPHA_POINTS`, `NLO_ALPHA_SEEDS` and `NLO_ALPHA_FIRST_SEED`. Prints and does not
/// judge: whether a reading's offset shrinks with the points is read off two runs.
#[test]
#[ignore = "prints a budget study; minutes"]
fn restricting_the_dipoles_budget_study() {
    let read = |name: &str, default: &str| std::env::var(name).unwrap_or(default.to_owned());
    let number = |name: &str, default: &str| read(name, default).parse::<usize>().unwrap();
    let name = read("NLO_ALPHA_ROW", "u g > e+ e- + jet");
    let first = number("NLO_ALPHA_FIRST_SEED", "1000") as u64;
    let seeds = first..first + number("NLO_ALPHA_SEEDS", "40") as u64;
    let points = number("NLO_ALPHA_POINTS", "100000");
    let rows = rows();
    let row = rows.iter().find(|r| r.name == name);
    let row = row.unwrap_or_else(|| panic!("no row {name}"));
    println!("{points} points, seeds {seeds:?}");
    compare(row, points, seeds);
}

// ---------------------------------------------------------------------------
// The cross section

fn accept_all(_: &[Momentum]) -> bool {
    true
}

/// `e+ e- > j j` through the integrand at `α = 0.5` and `0.1`: the one-loop and the
/// real part move by `±2 [ln²α − 3/2 (α − 1 − ln α)]` in units of `C_F αs/2π σ_LO`,
/// each from its own closed form, and the correction stays `αs/π`.
///
/// Catches a cut that reaches one part and not the other.
#[test]
fn two_jet_rate_does_not_depend_on_the_cut() {
    let model = sm_model(SMRestrict::Default);
    let card = parse_proc_card("generate e+ e- > j j", &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    let process = NloProcess::new(
        &sets,
        &EvaluatedModel::from_model(model),
        &QuarkLineProvider,
    )
    .unwrap();
    let source = AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap());
    let renormalisation = Renormalisation::at(&source, 91.188);
    let unit = C_F * renormalisation.alpha_s() / (2.0 * PI);
    for alpha in [1.0, 0.5, 0.1] {
        let mut integrand = FixedBeamNlo::with_observables(
            &process,
            FixedBeams::massless(91.188),
            renormalisation,
            &|_| Ok(std::sync::Arc::new(accept_all) as std::sync::Arc<dyn Observable>),
        )
        .unwrap();
        integrand.set_dipole_cut(DipoleCut::uniform(alpha).unwrap());
        let moved = 2.0 * (alpha.ln().powi(2) - 1.5 * (alpha - 1.0 - alpha.ln()));
        let budget = Budget::Fixed {
            neval: 40_000,
            niter: 6,
        };
        let seeds: Vec<[(f64, f64); 3]> = (1..6)
            .map(|seed| {
                let run = integrand.integrate(budget, seed, &StopSignal::default());
                let scale = unit * run.lo().value;
                let of = |part| {
                    let sigma = run.part(part).sigma;
                    (sigma.value / scale, sigma.error / scale)
                };
                let k = run.k_factor();
                [
                    of(Part::OneLoop),
                    of(Part::Real),
                    ((k.value - 1.0) / unit, k.error / unit),
                ]
            })
            .collect();
        for (n, (what, want, at_most)) in [
            ("V + I", 2.0 - moved, 0.02),
            ("R − ΣD", -0.5 + moved, 0.05),
            ("K − 1", 1.5, 0.05),
        ]
        .into_iter()
        .enumerate()
        {
            let count = seeds.len() as f64;
            let mean = seeds.iter().map(|s| s[n].0).sum::<f64>() / count;
            let error = seeds.iter().map(|s| s[n].1.powi(2)).sum::<f64>().sqrt() / count;
            let scatter =
                seeds.iter().map(|s| (s[n].0 - mean).powi(2)).sum::<f64>() / (count - 1.0) / count;
            println!(
                "alpha = {alpha}, {what}: {mean:.4} ± {error:.4} against {want:.4}, chi2/dof {:.2}",
                scatter / (error * error)
            );
            assert!(error < at_most, "α = {alpha}, {what}: error {error}");
            assert!(
                (mean - want).abs() < 4.0 * error,
                "α = {alpha}, {what}: {mean} ± {error} against {want}"
            );
        }
    }
}

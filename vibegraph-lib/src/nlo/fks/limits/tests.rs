//! The limits against the compiled real matrix element near each of them.
//!
//! The Born, its colour links and its spin correlation come from the evaluator, so what is
//! fixed here is the whole of `σ̂` at a counter-event: kernels, couplings, averages, the
//! sign of the colour links, and the sign, size and direction of the azimuthal term in
//! every crossing.

use std::collections::BTreeMap;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::super::remnant;
use super::super::test_support::{close, towards};
use super::*;
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::nlo::dipole::kinematics::{FinalFinalEmission, InitialInitialEmission};
use crate::nlo::subtraction::{CorrelatedBorn, Legs, Subprocesses, SubtractionScratch, GLUON};
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

const SQRT_S: f64 = 500.0;
const S: f64 = SQRT_S * SQRT_S;

/// A real subprocess with its powers of `α_s` and `α` in the Born, and its singular pairs
/// `(i, j)`, written out by hand.
struct Case {
    incoming: &'static [i64],
    outgoing: &'static [i64],
    qcd: u32,
    qed: u32,
    pairs: &'static [(usize, usize, Splitting)],
}

const QG: Splitting = Splitting::Final(FinalSplitting::QuarkGluon);
const QQ: Splitting = Splitting::Final(FinalSplitting::QuarkAntiquark);
const GG: Splitting = Splitting::Final(FinalSplitting::GluonGluon);
const Q_TO_Q: Splitting = Splitting::Initial(InitialSplitting::QuarkToQuark);
const G_TO_Q: Splitting = Splitting::Initial(InitialSplitting::GluonToQuark);
const Q_TO_G: Splitting = Splitting::Initial(InitialSplitting::QuarkToGluon);
const G_TO_G: Splitting = Splitting::Initial(InitialSplitting::GluonToGluon);

const CASES: &[Case] = &[
    Case {
        incoming: &[-11, 11],
        outgoing: &[2, -2, 21],
        qcd: 0,
        qed: 2,
        pairs: &[(4, 2, QG), (4, 3, QG)],
    },
    Case {
        incoming: &[2, -2],
        outgoing: &[-11, 11, 21],
        qcd: 0,
        qed: 2,
        pairs: &[(4, 0, Q_TO_Q), (4, 1, Q_TO_Q)],
    },
    Case {
        incoming: &[21, 2],
        outgoing: &[-11, 11, 2],
        qcd: 0,
        qed: 2,
        pairs: &[(4, 0, G_TO_Q)],
    },
    Case {
        incoming: &[-2, 21],
        outgoing: &[-11, 11, -2],
        qcd: 0,
        qed: 2,
        pairs: &[(4, 1, G_TO_Q)],
    },
    Case {
        incoming: &[11, 2],
        outgoing: &[11, 2, 21],
        qcd: 0,
        qed: 2,
        pairs: &[(4, 1, Q_TO_Q), (4, 3, QG)],
    },
    Case {
        incoming: &[-11, 11],
        outgoing: &[2, -2, 21, 21],
        qcd: 1,
        qed: 2,
        pairs: &[(5, 2, QG), (5, 3, QG), (5, 4, GG)],
    },
    Case {
        incoming: &[-11, 11],
        outgoing: &[2, -2, 1, -1],
        qcd: 1,
        qed: 2,
        pairs: &[(5, 4, QQ), (3, 2, QQ), (4, 5, QQ)],
    },
    Case {
        incoming: &[2, -2],
        outgoing: &[-11, 11, 21, 21],
        qcd: 1,
        qed: 2,
        pairs: &[(5, 0, Q_TO_Q), (5, 1, Q_TO_Q), (5, 4, GG)],
    },
    Case {
        incoming: &[2, -2],
        outgoing: &[-11, 11, 1, -1],
        qcd: 1,
        qed: 2,
        pairs: &[(5, 4, QQ)],
    },
    Case {
        incoming: &[21, 21],
        outgoing: &[-11, 11, 2, -2],
        qcd: 1,
        qed: 2,
        pairs: &[(5, 0, G_TO_Q), (4, 1, G_TO_Q)],
    },
    Case {
        incoming: &[2, 21],
        outgoing: &[-11, 11, 2, 21],
        qcd: 1,
        qed: 2,
        pairs: &[(5, 0, Q_TO_Q), (5, 1, G_TO_G), (5, 4, QG), (4, 1, G_TO_Q)],
    },
    Case {
        incoming: &[21, -2],
        outgoing: &[-11, 11, -2, 21],
        qcd: 1,
        qed: 2,
        pairs: &[(5, 0, G_TO_G), (5, 1, Q_TO_Q), (5, 4, QG)],
    },
    Case {
        incoming: &[2, 1],
        outgoing: &[-11, 11, 2, 1],
        qcd: 1,
        qed: 2,
        pairs: &[(4, 0, Q_TO_G), (5, 1, Q_TO_G)],
    },
    Case {
        // Four coloured legs in the Born from here on.
        incoming: &[2, -2],
        outgoing: &[21, 21, 21],
        qcd: 2,
        qed: 0,
        pairs: &[(4, 0, Q_TO_Q), (4, 1, Q_TO_Q), (4, 3, GG)],
    },
    Case {
        incoming: &[21, 21],
        outgoing: &[21, 21, 21],
        qcd: 2,
        qed: 0,
        pairs: &[(4, 0, G_TO_G), (3, 1, G_TO_G), (4, 2, GG)],
    },
    Case {
        incoming: &[2, 21],
        outgoing: &[2, 21, 21],
        qcd: 2,
        qed: 0,
        pairs: &[(4, 0, Q_TO_Q), (4, 1, G_TO_G), (4, 2, QG), (4, 3, GG)],
    },
];

impl Case {
    fn pdg(&self) -> Vec<i64> {
        [self.incoming, self.outgoing].concat()
    }

    /// The Born with the mother of `(i, j)` in the place of `j`.
    fn born_legs(&self, i: usize, j: usize, splitting: Splitting) -> Legs {
        let mut pdg = self.pdg();
        pdg[j] = match splitting {
            Splitting::Final(FinalSplitting::QuarkGluon)
            | Splitting::Initial(InitialSplitting::QuarkToQuark) => pdg[j],
            Splitting::Initial(InitialSplitting::GluonToQuark) => -pdg[i],
            _ => GLUON,
        };
        pdg.remove(i);
        Legs::new(&pdg[..2], &pdg[2..])
    }

    /// Calls `check` with every sector of the case.
    fn each_sector(&self, mut check: impl FnMut(&Sector)) {
        let model = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
        let orders = BTreeMap::from([("QCD".into(), self.qcd), ("QED".into(), self.qed)]);
        let mut subprocesses = Subprocesses::new(&model, &orders);
        let real = subprocesses
            .real(&Legs::new(self.incoming, self.outgoing))
            .unwrap();
        let bound_real = real.bind(&model).unwrap();
        for &(i, j, splitting) in self.pairs {
            let legs = self.born_legs(i, j, splitting);
            let born = subprocesses.born(&legs).unwrap().unwrap();
            check(&Sector {
                i,
                j,
                splitting,
                name: format!("{} ({i}, {j})", Legs::new(self.incoming, self.outgoing)),
                real: &|momenta| {
                    bound_real.eval_real(momenta, &mut SubtractionScratch::default())
                        / average(self.incoming)
                },
                bound: BoundAmplitude::bind(born.evaluator(), &model),
                partons: partons(born.correlations().pairs(), legs.pdg().len()),
                average: average(&legs.pdg()[..2]),
                born: &born,
                alpha_s: model.alpha_s().unwrap(),
            });
        }
    }
}

/// The number of colour states of the incoming partons. All have two spins.
fn average(incoming: &[i64]) -> f64 {
    let colors = |&pdg: &i64| match pdg {
        GLUON => 8.0,
        q if q.abs() <= 6 => 3.0,
        _ => 1.0,
    };
    incoming.iter().map(colors).product()
}

struct Sector<'a> {
    name: String,
    i: usize,
    j: usize,
    splitting: Splitting,
    /// The averaged real matrix element.
    real: &'a dyn Fn(&[Momentum]) -> f64,
    born: &'a CorrelatedBorn,
    bound: BoundAmplitude<'a, f64>,
    partons: Vec<Option<Parton>>,
    /// Of the Born.
    average: f64,
    alpha_s: f64,
}

/// `i`'s variables at a real point, from invariants.
struct Variables {
    xi: f64,
    one_minus_y: f64,
    s: f64,
}

impl Sector<'_> {
    fn sister(&self) -> usize {
        self.j - usize::from(self.j > self.i)
    }

    fn variables(&self, real: &[Momentum]) -> Variables {
        let total = real[0] + real[1];
        let s = 2.0 * massless_dot(&real[0], &real[1]);
        let energy = |k: &Momentum| k.dot(&total.dualize()) / s.sqrt();
        let (k_i, k_j) = (&real[self.i], &real[self.j]);
        Variables {
            xi: 2.0 * energy(k_i) / s.sqrt(),
            one_minus_y: massless_dot(k_i, k_j) / (energy(k_i) * energy(k_j)),
            s,
        }
    }

    /// `σ̂/g_s²` of the real matrix element.
    fn damped(&self, real: &[Momentum]) -> f64 {
        let v = self.variables(real);
        v.xi * v.xi * v.one_minus_y * (self.real)(real) / (4.0 * PI * self.alpha_s)
    }

    /// The averaged Born and its colour links at `momenta`.
    fn linked(&self, momenta: &[Momentum]) -> (f64, Vec<f64>) {
        let correlations = self.born.correlations();
        let mut linked = vec![0.0; correlations.pairs().len()];
        let mut scratch = ScratchSpace::default();
        let born =
            self.bound
                .eval_color_correlated_m2(correlations, momenta, &mut scratch, &mut linked);
        let average = |b: f64| b / self.average;
        (average(born), linked.into_iter().map(average).collect())
    }

    /// The averaged `B(q)` of the mother.
    fn along(&self, q: &Momentum, momenta: &[Momentum]) -> Option<f64> {
        if self.splitting.mother() != Parton::Gluon {
            return None;
        }
        let correlations = self.born.correlations();
        let leg = self.born.evaluator().spin_correlated_leg(self.sister());
        let mut out = vec![0.0; correlations.pairs().len()];
        let mut scratch = ScratchSpace::default();
        let b = self.bound.eval_spin_correlated_m2(
            correlations,
            &leg.unwrap(),
            q,
            momenta,
            &mut scratch,
            &mut out,
        );
        Some(b / self.average)
    }

    /// Real momenta around the Born point `hard`: `i` emitted from `j`'s place, with
    /// `invariant` the smallness of `k_i·k_j` and `fraction` the energy fraction `i`
    /// takes. Another leg recoils.
    fn emit(&self, hard: &[Momentum], fraction: f64, invariant: f64, phi: f64) -> Vec<Momentum> {
        let zero = Momentum::new(0.0, 0.0, 0.0, 0.0);
        let mut real = hard.to_vec();
        real.insert(self.i, zero);
        if self.j < 2 {
            let point = InitialInitialEmission {
                one_minus_x: fraction,
                v_i: invariant * fraction,
                phi,
            }
            .emit(&hard[self.j], &hard[1 - self.j]);
            for p in &mut real[2..] {
                *p = point.recoil.apply(p);
            }
            real[self.j] = point.p_a;
            real[self.i] = point.p_i;
        } else {
            let recoiler = (2..real.len())
                .find(|&l| l != self.i && l != self.j)
                .unwrap();
            let point = FinalFinalEmission {
                y: invariant,
                z_j: fraction,
                phi,
            }
            .emit(&real[self.j], &real[recoiler]);
            real[self.j] = point.p_i;
            real[self.i] = point.p_j;
            real[recoiler] = point.p_k;
        }
        real
    }
}

/// A Born point with every pair of legs well separated.
fn hard_point(n_out: usize, rng: &mut ChaCha8Rng) -> Vec<Momentum> {
    loop {
        let mut point = vec![
            towards(0.0, 0.0) * (0.5 * SQRT_S),
            towards(2.0, 0.0) * (0.5 * SQRT_S),
        ];
        point.extend(rambo_massless(SQRT_S, n_out, rng));
        let mut pairs = (0..point.len()).flat_map(|a| (0..a).map(move |b| (a, b)));
        if pairs.all(|(a, b)| 2.0 * massless_dot(&point[a], &point[b]) > 0.04 * S) {
            return point;
        }
    }
}

/// The part of the momentum `k` transverse to `axis`, both in one frame, as a unit vector.
fn transverse_part(k: &Momentum, axis: &Momentum) -> Momentum {
    let along =
        (k.px() * axis.px() + k.py() * axis.py() + k.pz() * axis.pz()) / (axis.p3() * axis.p3());
    let k_t = Momentum::new(0.0, k.px(), k.py(), k.pz())
        + Momentum::new(0.0, axis.px(), axis.py(), axis.pz()) * -along;
    k_t * k_t.p3().recip()
}

/// The collinear limit of every pair of every case, at 8 points with random azimuths.
///
/// The distance of the real matrix element from its limit has to fall as the square root
/// of the invariant, over four decades; and the azimuthal term has to matter, which its
/// largest share of the limit shows.
///
/// Catches a wrong kernel, average or `z`, the azimuthal term dropped, with the wrong
/// sign, or with `q̂` turned, for each crossing of the mother: an
/// `eval_spin_correlated_m2` that did not return `B(q̂)` for an incoming gluon would fail
/// here. Blind to the measure and to anything finite at the limit.
#[test]
fn the_real_matrix_element_has_the_collinear_limit() {
    let mut rng = ChaCha8Rng::seed_from_u64(41);
    for case in CASES {
        case.each_sector(|sector| {
            let (mut far, mut near, mut azimuthal) = (0.0f64, 0.0f64, 0.0f64);
            for _ in 0..8 {
                let hard = hard_point(case.outgoing.len() - 1, &mut rng);
                let (fraction, phi) = (rng.random_range(0.3..0.7), rng.random_range(-PI..PI));
                let (born, _) = sector.linked(&hard);
                let mother = &hard[sector.sister()];
                for (invariant, worst) in [(1e-4, &mut far), (1e-8, &mut near)] {
                    let real = sector.emit(&hard, fraction, invariant, phi);
                    let q = transverse_part(&real[sector.i], mother);
                    let along_q = sector.along(&q, &hard);
                    let s = sector.variables(&real).s;
                    let limit =
                        |along_q| collinear(sector.splitting, 1.0 - fraction, s, born, along_q);
                    let want = limit(along_q);
                    *worst = worst.max((sector.damped(&real) / want - 1.0).abs());
                    let averaged = limit(Some(0.5 * born));
                    azimuthal = azimuthal.max((want / averaged - 1.0).abs());
                }
            }
            println!(
                "{} {:?}: {far:.1e} to {near:.1e}, azimuthal term {azimuthal:.2}",
                sector.name, sector.splitting
            );
            assert!(near < 1e-2 && near < 0.03 * far, "{}", sector.name);
            // Four massless partons have no amplitudes for both helicities of one of them.
            let correlated = sector.splitting.mother() == Parton::Gluon && case.qed > 0;
            assert_eq!(azimuthal > 0.02, correlated, "{}", sector.name);
        });
    }
}

/// The soft limit of every gluon `i`, seen from every `j` it can be paired with, at 8
/// points and angles.
///
/// Catches the sign and the factor of the eikonal sum, a colour link given to the wrong
/// pair, and a wrong cancellation of `1 − y` where `j` is in the pair. The Borns with four
/// coloured legs are those whose links colour conservation does not fix.
#[test]
fn the_real_matrix_element_has_the_soft_limit() {
    let mut rng = ChaCha8Rng::seed_from_u64(42);
    for case in CASES {
        case.each_sector(|sector| {
            if !sector.splitting.emits_a_gluon() {
                return;
            }
            let (mut far, mut near) = (0.0f64, 0.0f64);
            for _ in 0..8 {
                let hard = hard_point(case.outgoing.len() - 1, &mut rng);
                let (a, b) = (rng.random_range(0.3..0.7), rng.random_range(0.3..0.7));
                let phi = rng.random_range(-PI..PI);
                let (born, linked) = sector.linked(&hard);
                let born = LinkedBorn {
                    momenta: &hard,
                    n_in: 2,
                    partons: &sector.partons,
                    born,
                    linked: &linked,
                };
                for (energy, worst) in [(1e-3, &mut far), (1e-6, &mut near)] {
                    // A final pair's invariant is a product of two small numbers.
                    let invariant = if sector.j < 2 { b } else { b * energy };
                    let real = sector.emit(&hard, a * energy, invariant, phi);
                    let one_minus_y = sector.variables(&real).one_minus_y;
                    let want = soft(&born, sector.sister(), &real[sector.i], one_minus_y);
                    *worst = worst.max((sector.damped(&real) / want - 1.0).abs());
                }
            }
            println!("{}: {far:.1e} to {near:.1e}", sector.name);
            assert!(near < 1e-4 && near < 3e-3 * far, "{}", sector.name);
        });
    }
}

/// The soft limit at `y = 1` and the collinear one at `ξ = 0` are both
/// [`soft_collinear`], for every sector; and the soft limit approaches it.
///
/// The first is colour conservation, `Σ_l B_jl = −C_j B`, so it catches a sister that is
/// not `j`'s leg, and the analytic cancellation of `1 − y` done with the wrong energy.
#[test]
fn the_limits_meet() {
    let mut rng = ChaCha8Rng::seed_from_u64(43);
    for case in CASES {
        case.each_sector(|sector| {
            let hard = hard_point(case.outgoing.len() - 1, &mut rng);
            let (born, linked) = sector.linked(&hard);
            let both = soft_collinear(sector.splitting, S, born);
            let along_q = Some(0.1 * born);
            let at_soft = collinear(sector.splitting, 1.0, S, born, along_q);
            let unit = born / S;
            close(at_soft / unit, both / unit, 1e-13, &sector.name);
            if !sector.splitting.emits_a_gluon() {
                assert_eq!(both, 0.0);
                return;
            }
            let point = LinkedBorn {
                momenta: &hard,
                n_in: 2,
                partons: &sector.partons,
                born,
                linked: &linked,
            };
            let sister = sector.sister();
            let at_collinear = soft(&point, sister, &hard[sister], 0.0);
            close(at_collinear / unit, both / unit, 1e-10, &sector.name);
            // Opening angle 1e-4 between the emission and j.
            let q = transverse_part(&towards(0.8, 0.4), &hard[sister]);
            let near = hard[sister] * hard[sister].e().recip() + q * 1e-4;
            let near = Momentum::new(near.p3(), near.px(), near.py(), near.pz());
            let one_minus_y = 1.0 - 1.0 / near.e();
            let beside = soft(&point, sister, &near, one_minus_y);
            close(beside / unit, both / unit, 1e-2, &sector.name);
        });
    }
}

/// The three counter-events' weights of one point of `u g → u e- e+` in the sector `(6, 3)`
/// of aMC@NLO, relative to each other. The scales of the three are the same there.
///
/// Fixes the prefactors against the reference with nothing of the matrix element but the
/// `σ̂` and `S` that the reference prints. Their common normalisation drops out.
#[test]
fn prefactors_reproduce_a_point_of_the_reference() {
    let (xi, one_minus_y) = (4.8346806425e-2, 1.0 - 8.8161714790e-1);
    let xi_max = 7.8645599472e-1;
    // ŝ/(4π)³ E_j/Ē_m/(1 − ξ(1−y)/2), up to the constant.
    let at = |xi: f64, one_minus_y: f64| {
        let denominator = 2.0 - xi * one_minus_y;
        Measure {
            xi,
            xi_max,
            range: xi_max,
            jacobian: 2.0 * (xi_max - xi) / (xi_max * denominator * denominator),
            s: 1.0,
        }
    };
    let point = PointMeasures {
        one_minus_y,
        event: at(xi, one_minus_y),
        soft: at(0.0, one_minus_y),
        collinear: at(xi, 0.0),
        soft_collinear: at(0.0, 0.0),
    };
    let f = Subtraction::default().prefactors(QG, &point);
    // S σ̂ f over the weight in pb.
    let soft = 9.0399867293e-1 * 7.0844172982e-8 * f.soft / 25.658653;
    let collinear = 6.9853838061e-8 * f.collinear / 26.266269;
    let soft_collinear = 6.9713483241e-8 * f.soft_collinear / 27.930500;
    close(soft / soft_collinear, 1.0, 1e-7, "soft");
    close(collinear / soft_collinear, 1.0, 1e-7, "collinear");
}

/// Without some configurations a point has no weights for them, the others keep theirs,
/// and nothing divides by zero.
#[test]
fn absent_configurations_have_no_weight() {
    let measure = |xi: f64, jacobian: f64| Measure {
        xi,
        xi_max: 0.6,
        range: 0.2,
        jacobian,
        s: 1.0,
    };
    let full = PointMeasures {
        one_minus_y: 0.3,
        event: measure(0.45, 1.0),
        soft: measure(0.0, 1.1),
        collinear: measure(0.47, 1.2),
        soft_collinear: measure(0.0, 1.3),
    };
    let without_soft = PointMeasures {
        soft: Measure::ABSENT,
        soft_collinear: Measure::ABSENT,
        ..full
    };
    let event_alone = PointMeasures {
        collinear: Measure::ABSENT,
        ..without_soft
    };
    let parameters = Subtraction::default();
    let (kind, q2) = (InitialSplitting::QuarkToQuark, 1.0);
    let weights = |point: &PointMeasures| {
        let f = parameters.prefactors(Q_TO_Q, point);
        let remnants = [
            remnant::collinear(&parameters, kind, point, q2, 1.0).constant,
            remnant::soft_collinear(&parameters, kind, point, q2, 1.0).constant,
        ];
        ([f.real, f.soft, f.collinear, f.soft_collinear], remnants)
    };
    let ([real, soft, collinear, soft_collinear], remnants) = weights(&full);
    assert!([soft, soft_collinear, remnants[1]]
        .iter()
        .all(|w| *w != 0.0));
    let want = ([real, 0.0, collinear, 0.0], [remnants[0], 0.0]);
    assert_eq!(weights(&without_soft), want);
    assert_eq!(weights(&event_alone), ([real, 0.0, 0.0, 0.0], [0.0; 2]));
}

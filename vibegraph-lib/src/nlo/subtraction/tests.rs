//! Point-by-point cancellation of the real matrix element against its dipoles.
//!
//! These are the first tests in which the momentum maps, the kernels and the
//! correlated Borns meet a matrix element that knows none of them. What each limit
//! fixes: the residue of every singularity, hence the relative normalisation of
//! `R` and `D`, the sign and size of the spin correlation, the colour-average
//! ratios, and which dipoles exist. What no limit can see is a term that is finite
//! in all of them.
//!
//! The limits are found and approached without consulting the dipole list: every
//! pair of coloured legs is made collinear and every coloured outgoing leg soft,
//! with any third leg, colourless ones included, taking the recoil.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::super::dipole::kinematics::{
    massless_dot, FinalFinalEmission, FinalInitialEmission, InitialFinalEmission,
    InitialInitialEmission,
};
use super::*;
use crate::helas::repr::lorentz::VectorRepr;
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};

const SQRT_S: f64 = 500.0;

/// Smallest invariant of any two legs of the hard point, over `s`, so that an
/// approach to one limit does not start inside another.
const HARDNESS: f64 = 0.04;

/// Smallest invariant of two partons of a dipole's Born point, over `s`, for the
/// dipole to be counted.
const RESOLUTION: f64 = 1e-2;

/// Approach paths per limit, each from its own hard point with its own recoiling
/// leg, momentum fraction and azimuth.
const PATHS: usize = 8;

/// A real subprocess with its limits, written out by hand.
struct Case {
    incoming: &'static [i64],
    outgoing: &'static [i64],
    /// Born coupling orders.
    qcd: u32,
    qed: u32,
    /// Leg pairs whose collinear limit is singular.
    collinear: &'static [(usize, usize)],
    /// Legs whose soft limit is singular.
    soft: &'static [usize],
    dipoles: usize,
}

/// Real subprocesses whose emitters are all quarks.
const QUARK_EMITTERS: &[Case] = &[
    Case {
        // e+ e- > u u~ g
        incoming: &[-11, 11],
        outgoing: &[2, -2, 21],
        qcd: 0,
        qed: 2,
        collinear: &[(2, 4), (3, 4)],
        soft: &[4],
        dipoles: 2,
    },
    Case {
        // u u~ > e+ e- g
        incoming: &[2, -2],
        outgoing: &[-11, 11, 21],
        qcd: 0,
        qed: 2,
        collinear: &[(0, 4), (1, 4)],
        soft: &[4],
        dipoles: 2,
    },
    Case {
        // g u > e+ e- u
        incoming: &[21, 2],
        outgoing: &[-11, 11, 2],
        qcd: 0,
        qed: 2,
        collinear: &[(0, 4)],
        soft: &[],
        dipoles: 1,
    },
    Case {
        // u~ g > e+ e- u~
        incoming: &[-2, 21],
        outgoing: &[-11, 11, -2],
        qcd: 0,
        qed: 2,
        collinear: &[(1, 4)],
        soft: &[],
        dipoles: 1,
    },
    Case {
        // e- u > e- u g: one quark line through both beams' sides.
        incoming: &[11, 2],
        outgoing: &[11, 2, 21],
        qcd: 0,
        qed: 2,
        collinear: &[(1, 4), (3, 4)],
        soft: &[4],
        dipoles: 2,
    },
];

/// Real subprocesses whose reduced Borns have a gluon.
const GLUON_EMITTERS: &[Case] = &[
    Case {
        // e+ e- > u u~ g g: five pairs, two spectators each.
        incoming: &[-11, 11],
        outgoing: &[2, -2, 21, 21],
        qcd: 1,
        qed: 2,
        collinear: &[(2, 4), (2, 5), (3, 4), (3, 5), (4, 5)],
        soft: &[4, 5],
        dipoles: 10,
    },
    Case {
        // e+ e- > u u~ d d~
        incoming: &[-11, 11],
        outgoing: &[2, -2, 1, -1],
        qcd: 1,
        qed: 2,
        collinear: &[(2, 3), (4, 5)],
        soft: &[],
        dipoles: 4,
    },
    Case {
        // e+ e- > u u~ u u~: either quark with either antiquark.
        incoming: &[-11, 11],
        outgoing: &[2, -2, 2, -2],
        qcd: 1,
        qed: 2,
        collinear: &[(2, 3), (2, 5), (3, 4), (4, 5)],
        soft: &[],
        dipoles: 8,
    },
    Case {
        // u u~ > e+ e- g g
        incoming: &[2, -2],
        outgoing: &[-11, 11, 21, 21],
        qcd: 1,
        qed: 2,
        collinear: &[(0, 4), (0, 5), (1, 4), (1, 5), (4, 5)],
        soft: &[4, 5],
        dipoles: 10,
    },
    Case {
        // g g > e+ e- u u~: the final pair would need g g > e+ e- g.
        incoming: &[21, 21],
        outgoing: &[-11, 11, 2, -2],
        qcd: 1,
        qed: 2,
        collinear: &[(0, 4), (0, 5), (1, 4), (1, 5)],
        soft: &[],
        dipoles: 8,
    },
    Case {
        // u g > e+ e- u g: u -> g u would need g g > e+ e- g.
        incoming: &[2, 21],
        outgoing: &[-11, 11, 2, 21],
        qcd: 1,
        qed: 2,
        collinear: &[(0, 5), (1, 4), (1, 5), (4, 5)],
        soft: &[5],
        dipoles: 8,
    },
    Case {
        // u u~ > e+ e- d d~
        incoming: &[2, -2],
        outgoing: &[-11, 11, 1, -1],
        qcd: 1,
        qed: 2,
        collinear: &[(4, 5)],
        soft: &[],
        dipoles: 2,
    },
    Case {
        // u d > e+ e- u d: an incoming quark that puts a gluon into the Born.
        incoming: &[2, 1],
        outgoing: &[-11, 11, 2, 1],
        qcd: 1,
        qed: 2,
        collinear: &[(0, 4), (1, 5)],
        soft: &[],
        dipoles: 4,
    },
    Case {
        // u u > e+ e- u u: either incoming quark with either outgoing one.
        incoming: &[2, 2],
        outgoing: &[-11, 11, 2, 2],
        qcd: 1,
        qed: 2,
        collinear: &[(0, 4), (0, 5), (1, 4), (1, 5)],
        soft: &[],
        dipoles: 8,
    },
    Case {
        // u u~ > g g g: four coloured legs in the Born, so that its B_ik are not
        // fixed by colour conservation. (2·3 + 3) pairs, three spectators each.
        incoming: &[2, -2],
        outgoing: &[21, 21, 21],
        qcd: 2,
        qed: 0,
        collinear: &[
            (0, 2),
            (0, 3),
            (0, 4),
            (1, 2),
            (1, 3),
            (1, 4),
            (2, 3),
            (2, 4),
            (3, 4),
        ],
        soft: &[2, 3, 4],
        dipoles: 27,
    },
    Case {
        // g g > g g g: the same pairs, all gluons.
        incoming: &[21, 21],
        outgoing: &[21, 21, 21],
        qcd: 2,
        qed: 0,
        collinear: &[
            (0, 2),
            (0, 3),
            (0, 4),
            (1, 2),
            (1, 3),
            (1, 4),
            (2, 3),
            (2, 4),
            (3, 4),
        ],
        soft: &[2, 3, 4],
        dipoles: 27,
    },
];

impl Case {
    fn legs(&self) -> Legs {
        Legs::new(self.incoming, self.outgoing)
    }

    fn colored(&self) -> Vec<usize> {
        let legs = self.legs();
        (0..legs.pdg.len())
            .filter(|&l| is_colored(&legs, l))
            .collect()
    }

    /// Every pair of coloured legs that a limit could make collinear, and every
    /// coloured outgoing leg that could go soft.
    fn conceivable_limits(&self) -> Vec<Limit> {
        let n_in = self.incoming.len();
        let colored = self.colored();
        let mut limits = Vec::new();
        for (n, &p) in colored.iter().enumerate() {
            let partners = colored[n + 1..].iter().filter(|&&r| r >= n_in);
            limits.extend(partners.map(|&r| Limit::Collinear(p, r)));
        }
        limits.extend(
            colored
                .iter()
                .filter(|&&l| l >= n_in)
                .map(|&l| Limit::Soft(l)),
        );
        limits
    }

    fn singular_limits(&self) -> Vec<Limit> {
        let collinear = self.collinear.iter().map(|&(p, r)| Limit::Collinear(p, r));
        collinear
            .chain(self.soft.iter().map(|&l| Limit::Soft(l)))
            .collect()
    }

    fn subprocesses(&self) -> Subprocesses {
        Subprocesses::new(&model(), &self.orders())
    }

    fn orders(&self) -> BTreeMap<String, u32> {
        BTreeMap::from([("QCD".into(), self.qcd), ("QED".into(), self.qed)])
    }

    fn real(&self) -> Arc<RealSubprocess> {
        self.subprocesses().real(&self.legs()).unwrap()
    }
}

fn is_colored(legs: &Legs, leg: usize) -> bool {
    legs.pdg[leg] == GLUON || legs.pdg[leg].abs() <= 6
}

fn model() -> EvaluatedModel {
    EvaluatedModel::from_model(sm_model(SMRestrict::Default))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Limit {
    /// The second leg is outgoing.
    Collinear(usize, usize),
    Soft(usize),
}

impl Limit {
    /// The power of `λ` with which `|R − ΣD|/R` vanishes: the transverse momentum
    /// scales as `√λ` in a collinear limit, the soft energy as `λ`.
    fn power(self) -> f64 {
        match self {
            Self::Collinear(..) => 0.5,
            Self::Soft(_) => 1.0,
        }
    }

    /// The power of `1/λ` with which `R` diverges where it is singular.
    fn divergence(self) -> f64 {
        2.0 * self.power()
    }

    /// Five decades of `λ` that end before the rounding of `R` shows, which is
    /// near `λ = 1e-9` in a collinear limit and `1e-6` to `1e-7` in a soft one
    /// (`onset_of_rounding` prints it).
    fn approach(self) -> Vec<f64> {
        match self {
            Self::Collinear(..) => half_decades(3, 8),
            Self::Soft(_) => half_decades(1, 6),
        }
    }

    /// A `λ` deep in the limit.
    fn deep(self) -> f64 {
        match self {
            Self::Collinear(..) => 1e-7,
            Self::Soft(_) => 1e-5,
        }
    }
}

/// A path into a limit: a real point for every value of the approach parameter.
#[derive(Debug)]
struct Path {
    /// The hard point: the real legs in order, without `emitted`.
    hard: Vec<Momentum>,
    n_in: usize,
    limit: Limit,
    /// The leg whose partner is emitted, that partner, and the leg that recoils.
    emitter: usize,
    emitted: usize,
    recoiler: usize,
    /// Two emission variables in `(0, 1)`, away from the ends.
    a: f64,
    b: f64,
    phi: f64,
}

impl Path {
    fn random(case: &Case, limit: Limit, n: usize, rng: &mut ChaCha8Rng) -> Self {
        let n_in = case.incoming.len();
        let n_real = n_in + case.outgoing.len();
        let (emitter, emitted) = match limit {
            Limit::Collinear(p, r) => (p, r),
            Limit::Soft(s) => {
                let partners: Vec<usize> = case.colored().into_iter().filter(|&l| l != s).collect();
                (partners[n % partners.len()], s)
            }
        };
        let others: Vec<usize> = (0..n_real)
            .filter(|&l| l != emitter && l != emitted)
            .collect();
        Self {
            hard: hard_point(n_real - n_in - 1, rng),
            n_in,
            limit,
            emitter,
            emitted,
            recoiler: others[n % others.len()],
            a: rng.random_range(0.3..0.7),
            b: rng.random_range(0.3..0.7),
            phi: rng.random_range(-PI..PI),
        }
    }

    fn at(&self, lambda: f64) -> Vec<Momentum> {
        let Self {
            n_in,
            emitter,
            emitted,
            recoiler,
            a,
            b,
            phi,
            ..
        } = *self;
        let mut real = self.hard.clone();
        real.insert(emitted, Momentum::new(0.0, 0.0, 0.0, 0.0));
        let (p, k) = (real[emitter], real[recoiler]);
        let soft = matches!(self.limit, Limit::Soft(_));
        // Of a final-state pair: the invariant, and the emitted leg's fraction.
        let (y, z_j) = if soft {
            (a * lambda, b * lambda)
        } else {
            (lambda, b)
        };
        // Of an initial-state emission: `1 − x`, and the angle to the emitter.
        let (one_minus_x, angle) = if soft {
            (a * lambda, b * lambda)
        } else {
            (a, lambda)
        };
        match (emitter < n_in, recoiler < n_in) {
            (false, false) => {
                let point = FinalFinalEmission { y, z_j, phi }.emit(&p, &k);
                real[emitter] = point.p_i;
                real[emitted] = point.p_j;
                real[recoiler] = point.p_k;
            }
            (false, true) => {
                let one_minus_x = y;
                let point = FinalInitialEmission {
                    one_minus_x,
                    z_j,
                    phi,
                }
                .emit(&p, &k);
                real[emitter] = point.p_i;
                real[emitted] = point.p_j;
                real[recoiler] = point.p_a;
            }
            (true, false) => {
                let u_i = angle;
                let point = InitialFinalEmission {
                    one_minus_x,
                    u_i,
                    phi,
                }
                .emit(&p, &k);
                real[emitter] = point.p_a;
                real[emitted] = point.p_i;
                real[recoiler] = point.p_k;
            }
            (true, true) => {
                let v_i = if soft { b } else { lambda } * one_minus_x;
                let point = InitialInitialEmission {
                    one_minus_x,
                    v_i,
                    phi,
                }
                .emit(&p, &k);
                for q in &mut real[n_in..] {
                    *q = point.recoil.apply(q);
                }
                real[emitter] = point.p_a;
                real[emitted] = point.p_i;
            }
        }
        real
    }
}

/// A massless `2 → n_out` point in which every pair of legs has an invariant of at
/// least [`HARDNESS`]` s`.
fn hard_point(n_out: usize, rng: &mut ChaCha8Rng) -> Vec<Momentum> {
    let e = SQRT_S / 2.0;
    loop {
        let mut point = vec![
            Momentum::new(e, 0.0, 0.0, e),
            Momentum::new(e, 0.0, 0.0, -e),
        ];
        point.extend(rambo_massless(SQRT_S, n_out, rng));
        let hard = (0..point.len()).all(|i| {
            (0..i).all(|j| 2.0 * massless_dot(&point[i], &point[j]) > HARDNESS * SQRT_S * SQRT_S)
        });
        if hard {
            return point;
        }
    }
}

fn paths(case: &Case, limit: Limit, rng: &mut ChaCha8Rng) -> Vec<Path> {
    (0..PATHS)
        .map(|n| Path::random(case, limit, n, rng))
        .collect()
}

/// `10^-hi, …, 10^-lo` in half decades.
fn half_decades(hi: i32, lo: i32) -> Vec<f64> {
    (2 * hi..=2 * lo)
        .map(|n| 10f64.powf(-0.5 * f64::from(n)))
        .collect()
}

/// Least-squares slope of `log y` against `log x`.
fn slope(points: &[(f64, f64)]) -> f64 {
    let n = points.len() as f64;
    let logs: Vec<(f64, f64)> = points.iter().map(|(x, y)| (x.ln(), y.ln())).collect();
    let (mx, my) = logs
        .iter()
        .fold((0.0, 0.0), |(a, b), (x, y)| (a + x / n, b + y / n));
    let (num, den) = logs.iter().fold((0.0, 0.0), |(a, b), (x, y)| {
        (a + (x - mx) * (y - my), b + (x - mx).powi(2))
    });
    num / den
}

/// The largest `|R − ΣD|/R` over the paths, at each `λ`.
fn residuals(
    bound: &BoundSubtraction,
    paths: &[Path],
    lambdas: &[f64],
    scratch: &mut SubtractionScratch,
) -> Vec<(f64, f64)> {
    lambdas
        .iter()
        .map(|&lambda| {
            let worst = paths.iter().fold(0.0f64, |worst, path| {
                let (real, dipoles) = evaluate(bound, &path.at(lambda), scratch);
                let sum: f64 = dipoles.iter().sum();
                worst.max((real - sum).abs() / real)
            });
            (lambda, worst)
        })
        .collect()
}

/// `R` and every dipole as the observable sees them.
///
/// A dipole is finite outside its own limits only where its Born is. With two
/// gluons, the dipole that merges one of them leaves the other in the Born, whose
/// own singularities then have nothing to cancel against: `D · J_m`, with an
/// observable `J_m` that vanishes on singular Born points, is what the subtraction
/// needs (equation `fjLO`), so a dipole whose Born has an unresolved parton is left
/// out here, as an infrared-safe cross section would.
fn evaluate(
    bound: &BoundSubtraction,
    point: &[Momentum],
    scratch: &mut SubtractionScratch,
) -> (f64, Vec<f64>) {
    let real = bound.eval_real(point, scratch);
    let specs = bound.subprocess().dipoles();
    let dipoles = bound.eval_dipoles(point, scratch);
    let observed = specs.iter().zip(dipoles).map(|(spec, dipole)| {
        if resolved(&spec.born, &dipole.momenta) {
            dipole.value
        } else {
            0.0
        }
    });
    (real, observed.collect())
}

/// Whether no two partons of a Born point are close to a limit of their own: the
/// Born-level observable of the test.
fn resolved(legs: &Legs, momenta: &[Momentum]) -> bool {
    let colored: Vec<usize> = (0..momenta.len())
        .filter(|&l| is_colored(legs, l))
        .collect();
    colored.iter().enumerate().all(|(n, &p)| {
        colored[n + 1..]
            .iter()
            .filter(|&&r| r >= legs.n_in)
            .all(|&r| 2.0 * massless_dot(&momenta[p], &momenta[r]) > RESOLUTION * SQRT_S * SQRT_S)
    })
}

fn dot(p: &Momentum, q: &Momentum) -> f64 {
    p.dot(&q.dualize())
}

fn sum(momenta: &[Momentum]) -> Momentum {
    let zero = Momentum::new(0.0, 0.0, 0.0, 0.0);
    momenta.iter().fold(zero, |sum, p| sum + *p)
}

fn largest_component(p: &Momentum) -> f64 {
    [p.e(), p.px(), p.py(), p.pz()]
        .into_iter()
        .fold(0.0, |m, c| m.max(c.abs()))
}

/// Follow every singular limit of the cases over five decades and require the
/// power of the residual, and that its coefficient does not grow after the first
/// decade, which is how a small uncancelled remainder would show.
///
/// Fails for any relative factor between `R` and a dipole: a missing colour-average
/// ratio, `1/x`, `αs` factor, symmetry factor, dipole or spin correlation.
fn assert_cancellation(cases: &[Case]) {
    /// Slope that may be lost to the subleading terms.
    const SLOPE_TOL: f64 = 0.1;
    /// Growth allowed of `residual / λ^power` over its largest value in the first
    /// decade.
    const GROWTH: f64 = 1.5;
    let mut failures = Vec::new();
    let mut rng = ChaCha8Rng::seed_from_u64(20_261_230);
    for case in cases {
        let real = case.real();
        let bound = real.bind(&model()).unwrap();
        let mut scratch = SubtractionScratch::default();
        println!("{}", case.legs());
        for limit in case.singular_limits() {
            let paths = paths(case, limit, &mut rng);
            let points = residuals(&bound, &paths, &limit.approach(), &mut scratch);
            let slope = slope(&points);
            let coefficients: Vec<f64> = points
                .iter()
                .map(|(lambda, r)| r / lambda.powf(limit.power()))
                .collect();
            let (start, rest) = coefficients.split_at(3);
            let largest = |c: &[f64]| c.iter().copied().fold(0.0, f64::max);
            let growth = largest(rest) / largest(start);
            let (first, last) = (points[0], points[points.len() - 1]);
            println!(
                "  {limit:?}: slope {slope:.2} (expected {}), {:.0e} at {:.0e} to {:.0e} at \
                 {:.0e}, coefficient growth {growth:.2}",
                limit.power(),
                first.1,
                first.0,
                last.1,
                last.0
            );
            if slope < limit.power() * (1.0 - SLOPE_TOL) || growth > GROWTH {
                failures.push(format!("{} {limit:?}: {points:?}", case.legs()));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Soft and collinear cancellation where every emitter is a quark. The first and
/// only place where a gluon beam feeding a quark Born needs its colour-average
/// ratio 8/3 is `g u > e+ e- u` and `u~ g > e+ e- u~` here.
#[test]
fn quark_emitters_cancel_every_limit() {
    assert_cancellation(QUARK_EMITTERS);
}

/// The same where the emitter can be a gluon, incoming or outgoing, so that the
/// spin correlation takes part. `u d > e+ e- u d` needs the ratio 3/8 of a quark
/// beam feeding a gluon Born, and `u u~ > g g g` and `g g > g g g` need the `B_ik`
/// of four coloured legs, each of them separately in the soft limits.
#[test]
fn gluon_emitters_cancel_every_limit() {
    assert_cancellation(GLUON_EMITTERS);
}

/// The limits written out in the cases are all there are.
///
/// Every pair of coloured legs is made collinear and every coloured outgoing leg
/// soft. A listed limit must diverge as `1/λ` (collinear) or `1/λ²` (soft); in any
/// other, neither `R` nor `ΣD` may come within half a power of that. The dipole
/// list is not consulted, so a singularity that no dipole was built for, or a
/// dipole singular where `R` is not, fails here.
#[test]
fn no_singular_limit_is_uncovered() {
    let mut rng = ChaCha8Rng::seed_from_u64(5);
    for case in QUARK_EMITTERS.iter().chain(GLUON_EMITTERS) {
        let real = case.real();
        let bound = real.bind(&model()).unwrap();
        let mut scratch = SubtractionScratch::default();
        let singular = case.singular_limits();
        for limit in case.conceivable_limits() {
            let paths = paths(case, limit, &mut rng);
            let mut largest = |lambda: f64| {
                paths.iter().fold((0.0f64, 0.0f64), |(r, d), path| {
                    let (real, dipoles) = evaluate(&bound, &path.at(lambda), &mut scratch);
                    (r.max(real), d.max(dipoles.iter().sum::<f64>().abs()))
                })
            };
            let (near, far) = (largest(limit.deep()), largest(100.0 * limit.deep()));
            let real_power = (near.0 / far.0).log10() / 2.0;
            let dipole_power = (near.1.max(near.0 * 1e-6) / far.1.max(far.0 * 1e-6)).log10() / 2.0;
            let what = format!(
                "{} {limit:?}: R as λ^-{real_power:.2}, ΣD as λ^-{dipole_power:.2}",
                case.legs()
            );
            if singular.contains(&limit) {
                assert!((real_power - limit.divergence()).abs() < 0.1, "{what}");
                assert!((dipole_power - limit.divergence()).abs() < 0.1, "{what}");
            } else {
                println!("not singular: {what}");
                assert!(
                    real_power < limit.divergence() - 0.5 * limit.power(),
                    "{what}"
                );
                assert!(
                    dipole_power < limit.divergence() - 0.5 * limit.power(),
                    "{what}"
                );
            }
        }
    }
}

/// The number of dipoles against the count by hand, and every one of them needed:
/// without it some limit no longer cancels. A dipole counted twice, or built for a
/// pair whose singularity another already covers, fails the first or the
/// cancellation tests.
#[test]
fn every_dipole_is_needed() {
    let mut rng = ChaCha8Rng::seed_from_u64(6);
    for case in QUARK_EMITTERS.iter().chain(GLUON_EMITTERS) {
        let real = case.real();
        assert_eq!(real.dipoles().len(), case.dipoles, "{}", case.legs());
        let bound = real.bind(&model()).unwrap();
        let mut scratch = SubtractionScratch::default();
        let mut without = vec![0.0f64; case.dipoles];
        let mut complete = 0.0f64;
        for limit in case.singular_limits() {
            for path in paths(case, limit, &mut rng) {
                let (r, dipoles) = evaluate(&bound, &path.at(limit.deep()), &mut scratch);
                let difference = r - dipoles.iter().sum::<f64>();
                complete = complete.max(difference.abs() / r);
                for (without, d) in without.iter_mut().zip(&dipoles) {
                    *without = without.max((difference + d).abs() / r);
                }
            }
        }
        let least = without.iter().copied().fold(f64::INFINITY, f64::min);
        println!(
            "{}: {complete:.1e} with all, at least {least:.1e} without one",
            case.legs()
        );
        assert!(complete < 1e-2, "{}: {complete:e}", case.legs());
        for (without, dipole) in without.iter().zip(real.dipoles()) {
            assert!(*without > 5e-2, "{}: {dipole:?} is not needed", case.legs());
        }
    }
}

/// Collinear splittings of a gluon, incoming or outgoing, at fixed momentum
/// fraction and transverse momentum and all around in azimuth.
///
/// The cancellation must hold at each angle, and `R` itself must vary by far more
/// than it holds to: a dipole with the spin-averaged kernel is the same at every
/// angle in the limit, so it would miss by that variation. (`u u~ > g g g` is not
/// here: its Born has no interference between a gluon's two helicities, and `R`
/// does not vary.)
#[test]
fn gluon_splittings_cancel_at_every_azimuth() {
    const ANGLES: usize = 12;
    /// Residual allowed at any angle; `R` must vary by ten times as much.
    const RESIDUAL: f64 = 5e-3;
    const PAIRS: &[(&[i64], usize, usize)] = &[
        (&[-11, 11, 2, -2, 21, 21], 4, 5),
        (&[-11, 11, 2, -2, 1, -1], 2, 3),
        (&[-11, 11, 2, -2, 1, -1], 4, 5),
        (&[-11, 11, 2, -2, 2, -2], 2, 5),
        (&[2, -2, -11, 11, 21, 21], 4, 5),
        (&[2, 21, -11, 11, 2, 21], 1, 5),
        (&[2, -2, -11, 11, 1, -1], 4, 5),
        (&[2, 1, -11, 11, 2, 1], 0, 4),
        (&[2, 1, -11, 11, 2, 1], 1, 5),
    ];
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    for &(pdg, p, r) in PAIRS {
        let case = GLUON_EMITTERS
            .iter()
            .find(|case| case.legs().pdg == pdg)
            .unwrap();
        let real = case.real();
        let bound = real.bind(&model()).unwrap();
        let mut scratch = SubtractionScratch::default();
        let limit = Limit::Collinear(p, r);
        let (mut worst, mut variation) = (0.0f64, 0.0f64);
        for mut path in paths(case, limit, &mut rng) {
            let (mut least, mut most) = (f64::INFINITY, 0.0f64);
            for n in 0..ANGLES {
                path.phi = 2.0 * PI * n as f64 / ANGLES as f64;
                let (r, dipoles) = evaluate(&bound, &path.at(limit.deep()), &mut scratch);
                worst = worst.max((r - dipoles.iter().sum::<f64>()).abs() / r);
                (least, most) = (least.min(r), most.max(r));
            }
            variation = variation.max((most - least) / (most + least));
        }
        println!(
            "{} {limit:?}: worst residual {worst:.1e}, R varies by ±{variation:.2}",
            case.legs()
        );
        assert!(worst < RESIDUAL, "{} {limit:?}: {worst:e}", case.legs());
        assert!(
            variation > 10.0 * RESIDUAL,
            "{} {limit:?}: {variation}",
            case.legs()
        );
    }
}

/// The Born point of every dipole, at real points far from any limit: on shell,
/// momentum conserving, ordered as the dipole's Born legs, with the leptons
/// carrying the recoil where the map gives it to them.
///
/// The recoil vanishes in every limit as fast as the residual may, so a leg that the
/// initial–initial transformation should have moved and did not only changes the
/// coefficient of the residual there.
#[test]
fn mapped_points_are_born_points() {
    let mut rng = ChaCha8Rng::seed_from_u64(8);
    for case in QUARK_EMITTERS.iter().chain(GLUON_EMITTERS) {
        let real = case.real();
        let bound = real.bind(&model()).unwrap();
        let mut scratch = SubtractionScratch::default();
        for _ in 0..4 {
            let point = hard_point(case.outgoing.len(), &mut rng);
            let mapped = bound.eval_dipoles(&point, &mut scratch);
            for (dipole, spec) in mapped.iter().zip(real.dipoles()) {
                let p = &dipole.momenta;
                assert_eq!(p.len(), spec.born.pdg.len());
                let n_in = spec.born.n_in;
                let missing = sum(&p[..n_in]) + sum(&p[n_in..]) * -1.0;
                assert!(largest_component(&missing) < 1e-10 * SQRT_S, "{spec:?}");
                for q in p {
                    assert!(q.e() > 0.0 && dot(q, q).abs() < 1e-10 * SQRT_S * SQRT_S);
                }
                assert!(dipole.value.is_finite() && dipole.value != 0.0, "{spec:?}");
                // A leg that neither splits nor recoils keeps its momentum, which
                // pins the order of the Born legs.
                let unmoved = |leg: usize| {
                    let (kept, removed) = spec.splitting.pair();
                    let all_recoil = kept < n_in && spec.spectator < n_in && leg >= n_in;
                    ![kept, removed, spec.spectator].contains(&leg) && !all_recoil
                };
                for leg in (0..point.len()).filter(|&leg| unmoved(leg)) {
                    let moved = p[spec.born_leg(leg)] + point[leg] * -1.0;
                    assert_eq!(largest_component(&moved), 0.0, "{spec:?} leg {leg}");
                }
            }
        }
    }
}

/// Dipoles of a two-parton Born away from every limit, against the equations
/// `dipff`, `dipfi`, `dipif` and `dipiif` with the `q → q g` kernels `Vqigjk`,
/// `Vqigja`, `Vqagik` and `Vqagib`, written out in invariants. With two partons
/// `T_i·T_k = −T_i²`, so only `B` is needed.
///
/// A factor that is 1 in every limit, of which the `1/x` of a final-state emitter
/// with an incoming spectator is one, only changes the coefficient of the residual
/// there.
#[test]
fn two_parton_dipoles_match_the_printed_equations() {
    let mut rng = ChaCha8Rng::seed_from_u64(10);
    let mut configurations = 0;
    for case in [&QUARK_EMITTERS[0], &QUARK_EMITTERS[1], &QUARK_EMITTERS[4]] {
        let real = case.real();
        let model = model();
        let alpha_s = model.alpha_s().unwrap();
        let bound = real.bind(&model).unwrap();
        let mut scratch = SubtractionScratch::default();
        for point in (0..4).map(|_| hard_point(3, &mut rng)) {
            let dipoles = bound.eval_dipoles(&point, &mut scratch).to_vec();
            for (n, (dipole, spec)) in dipoles.iter().zip(real.dipoles()).enumerate() {
                let p = |l: usize, m: usize| dot(&point[l], &point[m]);
                let k = spec.spectator;
                // The pair's invariant times x, the soft denominator and the
                // variable of the regular term.
                let (invariant, soft, regular) = match spec.splitting {
                    Splitting::Final { i, j, .. } if k >= 2 => {
                        let y = p(i, j) / (p(i, j) + p(j, k) + p(k, i));
                        let z = p(i, k) / (p(i, k) + p(j, k));
                        (p(i, j), 1.0 - z * (1.0 - y), z)
                    }
                    Splitting::Final { i, j, .. } => {
                        let x = (p(i, k) + p(j, k) - p(i, j)) / (p(i, k) + p(j, k));
                        let z = p(i, k) / (p(i, k) + p(j, k));
                        (p(i, j) * x, 1.0 - z + (1.0 - x), z)
                    }
                    Splitting::Initial { a, i, .. } if k >= 2 => {
                        let x = (p(k, a) + p(i, a) - p(i, k)) / (p(k, a) + p(i, a));
                        let u = p(i, a) / (p(i, a) + p(k, a));
                        (p(a, i) * x, 1.0 - x + u, x)
                    }
                    Splitting::Initial { a, i, .. } => {
                        let x = (p(a, k) - p(i, a) - p(i, k)) / p(a, k);
                        (p(a, i) * x, 1.0 - x, x)
                    }
                };
                let kernel = 8.0 * PI * alpha_s * 4.0 / 3.0 * (2.0 / soft - (1.0 + regular));
                let born = &bound.borns[real.born_of[n]];
                let b = born.eval_m2(&dipole.momenta, &mut born.scratch_space());
                let expected = kernel * b / (2.0 * invariant);
                assert!(
                    (dipole.value / expected - 1.0).abs() < 1e-10,
                    "{} {spec:?}: {:e} against {expected:e}",
                    case.legs(),
                    dipole.value
                );
                configurations += 1;
            }
        }
    }
    assert_eq!(configurations, 24);
}

/// `R` and every dipole carry the same power of the bound `αs`, one more than the
/// Born squared: a dipole whose `8π αs` came from anywhere but the bound model
/// scales with one power less.
#[test]
fn values_carry_the_bound_alpha_s() {
    let mut rng = ChaCha8Rng::seed_from_u64(9);
    for case in [&QUARK_EMITTERS[1], &GLUON_EMITTERS[5]] {
        let real = case.real();
        let point = hard_point(case.outgoing.len(), &mut rng);
        let at = |alpha_s: f64| {
            let mut model = model();
            model.set_alpha_s(alpha_s).unwrap();
            let bound = real.bind(&model).unwrap();
            evaluate(&bound, &point, &mut SubtractionScratch::default())
        };
        let ((r1, d1), (r2, d2)) = (at(0.1), at(0.2));
        let expected = 2f64.powi(case.qcd as i32 + 1);
        for (one, two) in std::iter::once((r1, r2)).chain(d1.into_iter().zip(d2)) {
            assert!(one != 0.0);
            assert!((two / one / expected - 1.0).abs() < 1e-12, "{}", two / one);
        }
    }
}

/// A reduced Born is compiled once per ordered leg list, across real subprocesses,
/// and its legs are in the order the list says.
#[test]
fn reduced_borns_are_shared() {
    let case = &GLUON_EMITTERS[0];
    let mut subprocesses = case.subprocesses();
    let gluons = subprocesses.real(&case.legs()).unwrap();
    let quarks = subprocesses.real(&GLUON_EMITTERS[1].legs()).unwrap();
    // e+ e- > u u~ g from both; the second also has e+ e- > g d d~.
    assert_eq!((gluons.borns.len(), quarks.borns.len()), (1, 2));
    let shared = Legs::new(&[-11, 11], &[2, -2, 21]);
    let born = subprocesses.born(&shared).unwrap().unwrap();
    assert!(Arc::ptr_eq(&born, &gluons.borns[0]));
    assert!(quarks.borns.iter().any(|b| Arc::ptr_eq(b, &born)));
    assert!(Arc::ptr_eq(
        &gluons,
        &subprocesses.real(&case.legs()).unwrap()
    ));
    assert_eq!(shared.to_string(), "-11 11 > 2 -2 21");
}

/// Flavour alone allows a dipole whose Born does not exist; it is listed by
/// [`dipoles`] and dropped with the amplitudes in hand.
#[test]
fn dipoles_without_a_born_are_dropped() {
    let case = &GLUON_EMITTERS[4];
    let allowed = dipoles(&case.legs(), &model()).unwrap();
    // The final u u~ pair with either beam as spectator.
    assert_eq!(allowed.len(), case.dipoles + 2);
    let real = case.real();
    let dropped: Vec<_> = allowed
        .iter()
        .filter(|d| !real.dipoles().contains(d))
        .collect();
    assert_eq!(dropped.len(), 2);
    for dipole in dropped {
        assert_eq!(dipole.born, Legs::new(&[21, 21], &[-11, 11, 21]));
    }
    // A quark and an antiquark of another flavour are no pair to begin with.
    let case = &GLUON_EMITTERS[1];
    let allowed = dipoles(&case.legs(), &model()).unwrap();
    assert_eq!(allowed, case.real().dipoles());
    assert_eq!(allowed.len(), case.dipoles);
}

/// Massive and unsupported coloured legs, unknown particles and a real subprocess
/// without diagrams are errors.
#[test]
fn unsupported_subprocesses_are_refused() {
    let mut subprocesses = QUARK_EMITTERS[0].subprocesses();
    let mut real = |outgoing: &[i64]| subprocesses.real(&Legs::new(&[-11, 11], outgoing));
    assert!(matches!(
        real(&[5, -5, 21]),
        Err(SubtractionError::MassiveParton { leg: 2, pdg: 5, mass, .. }) if mass > 4.0
    ));
    assert!(matches!(
        real(&[21, 6, -6]),
        Err(SubtractionError::MassiveParton { leg: 3, pdg: 6, .. })
    ));
    assert!(matches!(
        real(&[2, -2, 9999]),
        Err(SubtractionError::UnknownParticle(9999))
    ));
    assert!(matches!(
        real(&[2, -1, 21]),
        Err(SubtractionError::NoRealAmplitude(_))
    ));
}

#[test]
#[ignore = "prints how far each limit can be followed before rounding takes over"]
fn onset_of_rounding() {
    let lambdas = half_decades(1, 13);
    let mut rng = ChaCha8Rng::seed_from_u64(17);
    for case in QUARK_EMITTERS.iter().chain(GLUON_EMITTERS) {
        let real = case.real();
        let bound = real.bind(&model()).unwrap();
        let mut scratch = SubtractionScratch::default();
        println!("{}  dipoles {}", case.legs(), real.dipoles.len());
        for limit in case.conceivable_limits() {
            let paths = paths(case, limit, &mut rng);
            let line: Vec<String> = residuals(&bound, &paths, &lambdas, &mut scratch)
                .iter()
                .map(|(_, r)| format!("{r:.0e}"))
                .collect();
            println!("  {limit:?} {}", line.join(" "));
        }
    }
}

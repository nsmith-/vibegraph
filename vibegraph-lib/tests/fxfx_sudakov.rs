//! The FxFx Sudakov factors ([`vibegraph::nlo::fxfx::sudakov`]) against closed
//! forms, against MiNLO's exponent, and against MadGraph5_aMC@NLO's own routine.
//!
//! Everything here is hermetic. The integral with a PDF set's coupling is in
//! `validate_fxfx_sudakov.rs`. What no test here can see: which lines and
//! intervals an event has: the reference tables name them, and they are taken from
//! there.

use std::cell::Cell;
use std::f64::consts::PI;
use std::path::Path;

use integrate::newton_cotes::simpson_rule;
use serde_json::Value;
use vibegraph::coupling::alphas::{NLoop, RunningAlphaS};
use vibegraph::nlo::fxfx::sudakov::{
    event_exponent, gamma, gamma_first_order, line_exponent, ColouredLine, LineInterval,
    SplittingFlavours, SudakovError, SudakovExponent, COUPLING_FLOOR,
};

const CA: f64 = 3.0;
const CF: f64 = 4.0 / 3.0;

fn massless(light: u32) -> SplittingFlavours {
    SplittingFlavours {
        light,
        heavy: vec![],
    }
}

fn four_light_b_and_t() -> SplittingFlavours {
    SplittingFlavours {
        light: 4,
        heavy: vec![4.7, 173.0],
    }
}

fn interval(line: ColouredLine, lowest: f64, lower: f64, upper: f64) -> LineInterval {
    LineInterval {
        line,
        lowest,
        lower,
        upper,
    }
}

/// Agreement to `tol`, absolute below one and relative above: the sense in which
/// the quadrature itself has a tolerance.
fn close(got: f64, want: f64, tol: f64, what: &str) {
    let off = (got - want).abs() / (1.0 + want.abs());
    assert!(
        off < tol,
        "{what}: got {got}, want {want}, off by {off:.2e}"
    );
}

const SCALES: [(f64, f64, f64); 5] = [
    (10.0, 10.0, 15.0),
    (10.0, 10.0, 91.188),
    (10.0, 25.0, 400.0),
    (20.0, 90.0, 95.0),
    (2.0, 3.0, 5000.0),
];

/// `∫_{q0}^{Q} dq/q (1 − w/3) w` with `w = q²/(q² + m²)`, by the substitution
/// `u = q² + m²`.
fn heavy_flavour_closed_form(mass: f64, q0: f64, hard: f64) -> f64 {
    let m2 = mass * mass;
    let primitive = |q: f64| {
        let u = q * q + m2;
        0.5 * (2.0 / 3.0 * u.ln() - m2 / (3.0 * u))
    };
    primitive(hard) - primitive(q0)
}

/// With a constant coupling every bracket integrates in closed form, `ℓ =
/// ln(Q/q0)`:
///
/// ```text
/// quark  −(2 C_F a/π) [ (1 + aκ/2π) ℓ²/2 − 3ℓ/4 ]
/// gluon  −(2 C_A a/π) [ (1 + aκ/2π) ℓ²/2 − 11ℓ/12 ] − n a ℓ/3π − (a/2π) Σ I(m)
/// ```
///
/// Catches a wrong coefficient, a missing factor of two from `dq²/q²`, `κ` with
/// the wrong flavour count or in the first-order term, and an integral whose
/// logarithm is not taken to its own upper end. Blind to where the coupling is
/// evaluated, since it does not run.
#[test]
fn constant_coupling_has_its_closed_form() {
    let a = 0.13;
    for light in [3u32, 4, 5] {
        let flavours = SplittingFlavours {
            light,
            heavy: vec![4.7, 173.0],
        };
        let kappa = CA * (67.0 / 18.0 - PI * PI / 6.0) - 5.0 / 9.0 * f64::from(light);
        let quark = |l: f64, a2: f64| -2.0 * CF / PI * ((1.0 + a2) * l * l / 2.0 - 0.75 * l);
        let gluon = |q0: f64, hard: f64, a2: f64| {
            let l = (hard / q0).ln();
            let heavy: f64 = [4.7, 173.0]
                .iter()
                .map(|&m| heavy_flavour_closed_form(m, q0, hard))
                .sum();
            -2.0 * CA / PI * ((1.0 + a2) * l * l / 2.0 - 11.0 / 12.0 * l)
                - f64::from(light) * l / (3.0 * PI)
                - heavy / (2.0 * PI)
        };
        let a2 = a * kappa / (2.0 * PI);
        for (q0, q1, q2) in SCALES {
            let got = |line| {
                line_exponent(interval(line, q0, q1, q2), &flavours, &|_| a).expect("converges")
            };
            let q = got(ColouredLine::Quark);
            let step = |a2| quark((q2 / q0).ln(), a2) - quark((q1 / q0).ln(), a2);
            close(q.exponent, a * step(a2), 1e-9, "quark");
            close(q.first_order, step(0.0), 1e-9, "quark, first order");

            let g = got(ColouredLine::Gluon);
            let step = |a2| gluon(q0, q2, a2) - gluon(q0, q1, a2);
            close(g.exponent, a * step(a2), 1e-9, "gluon");
            close(g.first_order, step(0.0), 1e-9, "gluon, first order");
        }
    }
}

/// The infinite-mass lines radiate `C (ln(Q/m) − 1/2)` per unit of `ln q²`,
/// whatever `q`, from the event's lowest scale up, and only above their mass.
/// Catches a missing `max(q1, m)` and a wrong colour factor.
#[test]
fn infinitely_heavy_lines_start_at_their_mass() {
    let a = 0.1;
    let mass = 173.0;
    for (line, colour) in [
        (ColouredLine::HeavyTriplet { mass }, CF),
        (ColouredLine::HeavyOctet { mass }, CA),
    ] {
        let s =
            |hard: f64| -2.0 * colour / PI * ((hard / mass).ln() - 0.5) * (hard / 20.0_f64).ln();
        let got = |q1, q2| {
            line_exponent(interval(line, 20.0, q1, q2), &massless(4), &|_| a).expect("converges")
        };
        assert_eq!(got(20.0, 172.0), SudakovExponent::default());
        close(
            got(20.0, 500.0).first_order,
            s(500.0) - s(mass),
            1e-9,
            "from the mass",
        );
        close(
            got(300.0, 500.0).exponent,
            a * (s(500.0) - s(300.0)),
            1e-9,
            "above it",
        );
    }
}

/// A quark mass interpolates between two forms written separately: far below the
/// mass the splitting is the infinite-mass one, `ln(Q/m) − 1/2`, far above it the
/// massless one. A heavy flavour in the gluon's splitting likewise counts as a
/// light one far above its mass and not at all far below. Catches a sign or a
/// factor in the mass terms, and loss of precision where they cancel.
#[test]
fn mass_effects_vanish_in_both_limits() {
    let mass = 100.0;
    let f = massless(4);
    let massive = ColouredLine::MassiveQuark { mass };
    let ratio = |line, q: f64, hard| {
        gamma_first_order(massive, &f, q, hard) / gamma_first_order(line, &f, q, hard) - 1.0
    };
    assert!(ratio(ColouredLine::HeavyTriplet { mass }, 1e-4, 2000.0).abs() < 1e-5);
    assert!(ratio(ColouredLine::Quark, 1e7, 1e9).abs() < 1e-10);
    assert!(ratio(ColouredLine::Quark, 100.0, 2000.0).abs() > 1e-2);

    let with = |light, heavy: Vec<f64>, q| {
        gamma_first_order(
            ColouredLine::Gluon,
            &SplittingFlavours { light, heavy },
            q,
            1e6,
        )
    };
    let (light, none) = (with(5, vec![], 50.0), with(4, vec![], 50.0));
    close(
        with(4, vec![0.0], 50.0),
        light,
        1e-15,
        "massless heavy flavour",
    );
    close(
        with(4, vec![1e-4], 50.0),
        light,
        1e-10,
        "far above the mass",
    );
    close(with(4, vec![1e6], 50.0), none, 1e-9, "far below the mass");
    assert!((light - none).abs() > 1e-3);
}

/// MiNLO's exponent (arXiv:1206.3572, appendix A), as its equations print it:
///
/// ```text
/// log Δ = −∫ dq²/q² [ (a A1 + a² A2) log(Q²/q²) + a B1 ],    a = αs/2π
/// A1 = C, B1^q = −(3/2) C_F, B1^g = −2π b0, b0 = (33 − 2 nF)/12π,
/// A2 = A1 [ (67/18 − π²/6) C_A − (5/9) nF ]
/// ```
///
/// with its two-loop coupling at `Λ`, integrated in `q²` by Simpson's rule, so
/// that formula, coupling, variable and quadrature are all other than ours.
/// Catches a `B1` or `A2` not that of the literature and a coupling read at the
/// wrong scale. Blind to the heavy flavours and the coupling's floor, which
/// MiNLO does not have.
#[test]
fn massless_flavours_give_minlos_exponent() {
    for n_f in [4u32, 5] {
        let nf = f64::from(n_f);
        let b0 = (33.0 - 2.0 * nf) / (12.0 * PI);
        let b1 = (153.0 - 19.0 * nf) / (24.0 * PI * PI);
        let lambda2 = 0.226_f64.powi(2);
        let alpha = |q2: f64| {
            let l = (q2 / lambda2).ln();
            1.0 / (b0 * l) * (1.0 - b1 / (b0 * b0) * l.ln() / l)
        };
        let cusp = (67.0 / 18.0 - PI * PI / 6.0) * CA - 5.0 / 9.0 * nf;
        for (line, a1, b) in [
            (ColouredLine::Quark, CF, -1.5 * CF),
            (ColouredLine::Gluon, CA, -2.0 * PI * b0),
        ] {
            let a2 = a1 * cusp;
            for (q0, hard) in [(5.0, 20.0), (10.0, 91.188), (20.0, 300.0)] {
                let minlo = -simpson_rule(
                    |q2: f64| {
                        let a = alpha(q2) / (2.0 * PI);
                        ((a * a1 + a * a * a2) * (hard * hard / q2).ln() + a * b) / q2
                    },
                    q0 * q0,
                    hard * hard,
                    40_000usize,
                );
                let ours =
                    line_exponent(interval(line, q0, q0, hard), &massless(n_f), &|q: f64| {
                        alpha(q * q)
                    })
                    .expect("converges");
                close(ours.exponent, minlo, 1e-8, "MiNLO");
            }
        }
    }
}

/// The part of an exponent that is of first order in the coupling is `E1`: as a
/// constant coupling goes to zero, `exponent/a − E1` goes to zero linearly. The
/// subtraction in a next-to-leading-order sample rests on this and not on `E1`
/// being any particular function. Catches a first-order term that carries `κ` or
/// drops a piece the exponent has, for every kind of line.
#[test]
fn first_order_is_the_exponents_expansion() {
    let flavours = four_light_b_and_t();
    for line in [
        ColouredLine::Quark,
        ColouredLine::Gluon,
        ColouredLine::MassiveQuark { mass: 4.7 },
        ColouredLine::HeavyTriplet { mass: 50.0 },
        ColouredLine::HeavyOctet { mass: 50.0 },
    ] {
        let rest = |a: f64| {
            let s = line_exponent(interval(line, 10.0, 12.0, 700.0), &flavours, &|_| a)
                .expect("converges");
            assert!(s.first_order.abs() > 0.1);
            s.exponent / a - s.first_order
        };
        let (coarse, fine) = (rest(1e-2), rest(1e-3));
        assert!(fine.abs() < 2e-2, "{line:?}: {fine}");
        assert!(
            (coarse - 10.0 * fine).abs() < 1e-5,
            "{line:?}: {coarse} {fine}"
        );
    }
}

/// A line's exponents over adjacent intervals add up to the one over their union,
/// and the sum over an event is the sum over its lines. An exponent over an
/// interval above the event's lowest scale is not the integral that starts at the
/// interval: the difference is asserted too, since a program that integrated each
/// interval on its own would pass every test that starts at the lowest scale.
#[test]
fn adjacent_intervals_compose() {
    let flavours = four_light_b_and_t();
    let running = RunningAlphaS::new(0.118, NLoop::Two).expect("a coupling");
    let alpha = |q: f64| running.eval(q);
    let one = |i| line_exponent(i, &flavours, &alpha).expect("converges");
    for line in [
        ColouredLine::Quark,
        ColouredLine::Gluon,
        ColouredLine::MassiveQuark { mass: 30.0 },
    ] {
        let parts = [
            interval(line, 10.0, 10.0, 25.0),
            interval(line, 10.0, 25.0, 60.0),
            interval(line, 10.0, 60.0, 300.0),
        ];
        let whole = one(interval(line, 10.0, 10.0, 300.0));
        let sum = event_exponent(&parts, &flavours, &alpha).expect("converges");
        close(sum.exponent, whole.exponent, 1e-12, "exponent");
        close(sum.first_order, whole.first_order, 1e-12, "first order");
        let on_its_own = one(interval(line, 60.0, 60.0, 300.0));
        assert!((one(parts[2]).exponent - on_its_own.exponent).abs() > 0.05);
    }

    let event = [
        interval(ColouredLine::Quark, 10.0, 10.0, 60.0),
        interval(ColouredLine::Quark, 10.0, 10.0, 60.0),
        interval(ColouredLine::Gluon, 10.0, 10.0, 60.0),
        interval(ColouredLine::Quark, 10.0, 60.0, 300.0),
        interval(ColouredLine::Quark, 10.0, 60.0, 300.0),
    ];
    let total = event_exponent(&event, &flavours, &alpha).expect("converges");
    let by_hand: f64 = event.iter().map(|&i| one(i).exponent).sum();
    close(total.exponent, by_hand, 1e-14, "lines of an event");
    close(total.factor(), by_hand.exp(), 1e-14, "product of factors");
}

/// The caps and where they start to act. For quark lines `E1` changes sign at
/// `ln(Q/q0) = 3/2`; below that the subtracted term is zero and above it is `E1`.
/// The factor is bounded by one, and its own change of sign is at a lower `Q/q0`,
/// so there is a range where the factor suppresses and nothing is subtracted.
/// Catches a cap on the wrong side, on one quantity only, or tied to the other's.
#[test]
fn caps_act_below_their_thresholds() {
    let flavours = four_light_b_and_t();
    let running = RunningAlphaS::new(0.118, NLoop::Two).expect("a coupling");
    let at = |log: f64| {
        let i = interval(ColouredLine::Quark, 10.0, 10.0, 10.0 * log.exp());
        event_exponent(&[i, i], &flavours, &|q| running.eval(q)).expect("converges")
    };
    let (below, above) = (at(1.5 - 1e-4), at(1.5 + 1e-4));
    assert!(below.first_order > 0.0 && above.first_order < 0.0);
    assert_eq!(below.subtracted_first_order(), 0.0);
    assert_eq!(above.subtracted_first_order(), above.first_order);

    assert!(below.exponent < 0.0 && below.factor() < 1.0);
    assert_eq!(below.factor(), below.exponent.exp());
    let near = at(0.5);
    assert!(near.exponent > 0.0);
    assert_eq!(near.factor(), 1.0);

    let nothing = event_exponent(&[], &flavours, &|_| 0.1).expect("empty");
    assert_eq!(
        (nothing.factor(), nothing.subtracted_first_order()),
        (1.0, 0.0)
    );
}

/// The coupling is never asked for below its floor, and is asked for at it: the
/// integrand below the floor is `Γ` at the frozen value.
#[test]
fn coupling_is_frozen_below_its_floor() {
    let lowest_asked = Cell::new(f64::INFINITY);
    let alpha = |q: f64| {
        lowest_asked.set(lowest_asked.get().min(q));
        1.0 / (1.0 + q)
    };
    let flavours = massless(4);
    line_exponent(
        interval(ColouredLine::Quark, 0.1, 0.1, 30.0),
        &flavours,
        &alpha,
    )
    .expect("converges");
    assert_eq!(lowest_asked.get(), COUPLING_FLOOR);
    let frozen = gamma(ColouredLine::Quark, &flavours, &alpha, 0.2, 30.0);
    let constant = gamma(ColouredLine::Quark, &flavours, &|_| 1.0 / 1.5, 0.2, 30.0);
    assert_eq!(frozen, constant);
}

/// No clustering scale of a hadron collision makes the quadrature give up, with
/// the couplings that are least kind to it: this crate's solved one, whose Newton
/// iteration jumps by `1e-7` where the number of its steps changes, at every loop
/// order, and MadGraph's straight lines between tabulated points. Every kind of
/// line, from 1 GeV to 13 TeV. A refusal here would stop an event generator at a
/// point that has a perfectly good weight.
#[test]
fn a_rough_coupling_never_stops_the_quadrature() {
    let flavours = four_light_b_and_t();
    let sweep = |alpha: &dyn Fn(f64) -> f64, what: &str| {
        for line in [
            ColouredLine::Quark,
            ColouredLine::Gluon,
            ColouredLine::MassiveQuark { mass: 4.7 },
            ColouredLine::HeavyOctet { mass: 173.0 },
        ] {
            for i in 0..24 {
                for j in i + 1..=24 {
                    let scale = |k: i32| 13_000.0_f64.powf(f64::from(k) / 24.0);
                    let step = interval(line, scale(i), scale(i), scale(j));
                    line_exponent(step, &flavours, &|q| alpha(q))
                        .unwrap_or_else(|e| panic!("{what}: {e}"));
                }
            }
        }
    };
    for loops in [NLoop::One, NLoop::Two, NLoop::Three] {
        let running = RunningAlphaS::new(0.118, loops).expect("a coupling");
        sweep(&|q| running.eval(q), "solved");
    }
    let running = RunningAlphaS::new(0.118, NLoop::Two).expect("a coupling");
    let coupling = InterpolatedCoupling::new(&running);
    sweep(&|q| coupling.eval(q), "interpolated");
}

/// With a coupling of straight lines the integral is still the integral: against
/// Simpson's rule in `ln q` with thousands of points to a line, at ranges aMC@NLO's
/// events have. MadGraph's own values are off by up to `2.4e-6` there, so the
/// comparison with its dump cannot tell which side is right; this does. Blind to
/// `Γ`, which both sides share.
#[test]
fn a_coupling_of_straight_lines_is_integrated_exactly() {
    let running = RunningAlphaS::new(0.119, NLoop::Two).expect("a coupling");
    let coupling = InterpolatedCoupling::new(&running);
    let alpha = |q: f64| coupling.eval(q);
    let flavours = four_light_b_and_t();
    for line in [ColouredLine::Quark, ColouredLine::Gluon] {
        for (lowest, hard) in [
            (2.8_f64, 70.0_f64),
            (10.6, 73.0),
            (13.8, 78.0),
            (30.0, 400.0),
        ] {
            let want = simpson_rule(
                |t: f64| {
                    // `Γ` jumps to zero at the hard scale itself.
                    let q = t.exp().min(hard * (1.0 - 1e-14));
                    q * gamma(line, &flavours, &alpha, q, hard)
                },
                lowest.ln(),
                hard.ln(),
                200_000usize,
            );
            let got = line_exponent(interval(line, lowest, lowest, hard), &flavours, &alpha)
                .expect("converges");
            close(got.exponent, want, 1e-8, "straight lines");
        }
    }
}

/// Inputs that are not scales or masses are refused, and an integral that is not
/// a number is an error: a cap applied to a NaN would return one.
#[test]
fn unusable_input_is_refused() {
    let f = massless(4);
    let run = |i| line_exponent(i, &f, &|_| 0.1);
    let quark = ColouredLine::Quark;
    for (lowest, lower, upper) in [
        (0.0, 1.0, 2.0),
        (10.0, 9.0, 20.0),
        (f64::NAN, 10.0, 20.0),
        (10.0, 10.0, f64::INFINITY),
        (10.0, f64::NAN, 20.0),
    ] {
        let got = run(interval(quark, lowest, lower, upper));
        assert!(matches!(got, Err(SudakovError::BadInterval(_))), "{got:?}");
    }
    for mass in [0.0, -1.0, f64::NAN] {
        let got = run(interval(
            ColouredLine::MassiveQuark { mass },
            1.0,
            1.0,
            20.0,
        ));
        assert!(matches!(got, Err(SudakovError::BadMass { .. })), "{got:?}");
    }
    let flavours = SplittingFlavours {
        light: 4,
        heavy: vec![f64::NAN],
    };
    let gluon = interval(ColouredLine::Gluon, 10.0, 10.0, 20.0);
    let got = line_exponent(gluon, &flavours, &|_| 0.1);
    assert!(matches!(got, Err(SudakovError::BadFlavourMass { .. })));
    let got = line_exponent(gluon, &f, &|_| f64::NAN);
    assert!(matches!(got, Err(SudakovError::NotConverged { .. })));
}

/// MadGraph's own `QCDsudakov`, compiled unmodified from the pinned tree and run
/// over lists of lines and intervals by `validation/nlo/fxfx_sudakov/driver.f`,
/// with a running coupling this crate reproduces: every kind of line, three
/// counts of light flavours, scales on both sides of the masses, below the
/// coupling's floor, and events of up to three lines.
///
/// The exponent is compared at the tolerance of the routine's quadrature, `1e-7`.
/// Where the range crosses the coupling's floor that quadrature accepts panels
/// with the kink inside and is off by up to `4e-6`, by a brute-force integral that
/// agrees with this crate's to `1e-9`; those rows are compared at `1e-5`. The
/// first-order integrand has no coupling, and agrees to rounding (`5e-13`).
///
/// Catches any departure from the code, conventions the closed forms share with
/// ours included. Blind to how `Reweighting` builds the lists.
#[test]
fn madgraphs_own_routine_gives_the_same_exponents() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo/fxfx_sudakov/reference.csv");
    let text = std::fs::read_to_string(&path).expect("the committed table");
    let running = RunningAlphaS::new(0.118, NLoop::Two).expect("a coupling");
    let (mut rows, mut nonzero, mut worst) = (0, 0, [0.0_f64; 2]);
    for row in text.lines().skip(1) {
        let v: Vec<f64> = row
            .split(',')
            .map(|x| x.trim().parse().expect("a number"))
            .collect();
        assert_eq!(v.len(), 12, "malformed row: {row}");
        let all = [0.0, 0.0, 0.0, 0.0, 4.7, 173.0];
        let light = v[0] as usize;
        let flavours = SplittingFlavours {
            light: light as u32,
            heavy: all[light..].to_vec(),
        };
        let event: Vec<LineInterval> = v[1..7]
            .chunks(2)
            .filter(|c| c[0] != 0.0)
            .map(|c| {
                let mass = c[1];
                let line = match c[0] as u32 {
                    1 => ColouredLine::Quark,
                    2 => ColouredLine::MassiveQuark { mass },
                    3 => ColouredLine::Gluon,
                    4 => ColouredLine::HeavyTriplet { mass },
                    5 => ColouredLine::HeavyOctet { mass },
                    other => panic!("line type {other}"),
                };
                interval(line, v[7], v[8], v[9])
            })
            .collect();
        let got = event_exponent(&event, &flavours, &|q| running.eval(q)).expect("converges");
        rows += 1;
        nonzero += usize::from(v[10] != 0.0);
        let crosses_floor = v[7] < COUPLING_FLOOR;
        let limits = [if crosses_floor { 1e-5 } else { 1e-7 }, 1e-10];
        for (k, (x, want)) in [(got.exponent, v[10]), (got.first_order, v[11])]
            .into_iter()
            .enumerate()
        {
            let off = (x - want).abs() / (1.0 + want.abs());
            if !crosses_floor {
                worst[k] = worst[k].max(off);
            }
            assert!(
                off < limits[k],
                "{row}: got {x}, want {want}, off by {off:.2e}"
            );
        }
    }
    println!(
        "{rows} rows, {nonzero} non-zero, worst {:.1e} and {:.1e}",
        worst[0], worst[1]
    );
    assert_eq!(rows, 360);
    assert!(nonzero > 250);
}

/// The coupling an aMC@NLO run reads with a PDF set of MadGraph's own: the solved
/// running coupling at 256 points in `ln q` below, between and above the flavour
/// thresholds, and straight lines between them (`alphas_from_grids`,
/// `Template/NLO/Source/alfas_functions.f`).
struct InterpolatedCoupling {
    /// `ln q` of the first and last point, and the values.
    grids: Vec<(f64, f64, Vec<f64>)>,
}

impl InterpolatedCoupling {
    fn new(solved: &RunningAlphaS) -> Self {
        let edges = [0.5_f64, 1.42, 4.7, 100_000.0].map(f64::ln);
        let grids = edges
            .windows(2)
            .map(|e| {
                let at = |i: u32| e[0] + (e[1] - e[0]) * f64::from(i) / 255.0;
                let values = (0..=255).map(|i| solved.eval(at(i).exp())).collect();
                (e[0], e[1], values)
            })
            .collect();
        InterpolatedCoupling { grids }
    }

    fn eval(&self, q: f64) -> f64 {
        let t = q.ln();
        let (from, to, values) = self
            .grids
            .iter()
            .find(|g| t < g.1)
            .expect("a scale below 100 TeV");
        let x = (t - from) / (to - from) * 255.0;
        let i = (x as usize).min(254);
        values[i] + (x - i as f64) * (values[i + 1] - values[i])
    }
}

/// aMC@NLO's own runs, point by point (`validation/nlo/fxfx/points.json`): every
/// Sudakov step of every line, and every event's factor and first-order term, raw
/// and capped, from the scales the dump gives, for S and H kinematics.
///
/// The coupling of the run is rebuilt ([`InterpolatedCoupling`]) and first held to
/// the dump's table of it, so an exponent that disagrees is the exponent's fault.
/// Straight lines leave a kink at every grid point, and MadGraph's quadrature
/// steps over them: its integrals are off by some `1e-6` there, which is the
/// tolerance. The first-order terms have no coupling and hold to the digits
/// printed.
///
/// Catches a wrong exponent at the scales, lines and coupling of real events, and
/// a cap that acts per line instead of on the event. Blind to which steps an event
/// should have, since they are read from the dump.
#[test]
fn amcatnlo_events_have_the_same_factors() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo/fxfx/points.json");
    let text = std::fs::read_to_string(&path).expect("the committed dump");
    let dump: Value = serde_json::from_str(&text).expect("JSON");
    let num = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"));
    let list = |v: &Value| v.as_array().expect("an array").clone();
    // Steps by line type and events by kinematics, then those a cap changes.
    let (mut quarks, mut gluons, mut born, mut real, mut capped) = (0, 0, 0, 0, 0);
    // Coupling; quark, gluon and event exponents; steps' and events' first order.
    let mut worst = [0.0_f64; 6];
    let mut read = |k: usize, got: f64, want: f64, limit: f64, what: &str| {
        let off = (got - want).abs();
        worst[k] = worst[k].max(off);
        assert!(
            off < limit,
            "{what}: got {got}, want {want}, off by {off:.2e}"
        );
    };
    for (name, variant) in dump["variants"].as_object().expect("variants") {
        let settings = &variant["settings"];
        assert_eq!(settings["nloop"], 2);
        let light = settings["maxjetflavor"].as_u64().expect("a count") as usize;
        let masses: Vec<f64> = list(&settings["quark_masses"]).iter().map(num).collect();
        let flavours = SplittingFlavours {
            light: light as u32,
            heavy: masses[light..].to_vec(),
        };
        let solved =
            RunningAlphaS::new(num(&settings["alpha_s_mz"]), NLoop::Two).expect("a coupling");
        let coupling = InterpolatedCoupling::new(&solved);
        let alpha = |q: f64| coupling.eval(q);
        for pair in list(&variant["alpha_s"]) {
            read(0, alpha(num(&pair[0])), num(&pair[1]), 1e-11, "coupling");
        }

        let calls = variant["subprocesses"]
            .as_object()
            .expect("subprocesses")
            .values()
            .flat_map(|s| list(&s["calls"]));
        for call in calls {
            let mut records = vec![call["S"].clone()];
            for sector in list(&call["sectors"]) {
                records.extend(["S", "H"].iter().filter_map(|k| sector.get(k).cloned()));
            }
            // A record that only points at the Born one has no scales of its own.
            for record in records.iter().filter(|r| r.get("sudakov").is_some()) {
                let mut event = Vec::new();
                for step in list(&record["sudakov_terms"]) {
                    let (line, k) = match step["type"].as_u64() {
                        Some(1) => (ColouredLine::Quark, 1),
                        Some(3) => (ColouredLine::Gluon, 2),
                        other => panic!("line type {other:?}"),
                    };
                    let i = interval(line, num(&step["q0"]), num(&step["q1"]), num(&step["q2"]));
                    let got = line_exponent(i, &flavours, &alpha).expect("converges");
                    let what = format!("{name} {i:?}");
                    read(k, got.exponent, num(&step["exponent"]), 5e-6, &what);
                    read(4, got.first_order, num(&step["expansion"]), 1e-11, &what);
                    quarks += u32::from(k == 1);
                    gluons += u32::from(k == 2);
                    event.push(i);
                }
                let got = event_exponent(&event, &flavours, &alpha).expect("converges");
                let raw = (num(&record["sudakov"]), num(&record["expansion"]));
                let applied = num(&record["sudakov_applied"]);
                read(3, got.exponent, raw.0.ln(), 1e-5, name);
                read(3, got.factor(), applied, 1e-5, name);
                read(5, got.first_order, raw.1, 1e-11, name);
                if let Some(e1) = record.get("expansion_applied") {
                    read(5, got.subtracted_first_order(), num(e1), 1e-11, name);
                }
                capped += u32::from(raw.0 > 1.0);
                if record["real"] == true {
                    real += 1;
                } else {
                    born += 1;
                }
            }
        }
    }
    println!(
        "steps: {quarks} quark, {gluons} gluon; events: {born} S, {real} H, {capped} above one; \
         worst: alpha_s {:.1e}, quark {:.1e}, gluon {:.1e}, event {:.1e}, first order {:.1e} \
         and {:.1e}",
        worst[0], worst[1], worst[2], worst[3], worst[4], worst[5]
    );
    assert!(quarks > 50 && gluons > 5 && born > 40 && real > 50 && capped > 5);
}

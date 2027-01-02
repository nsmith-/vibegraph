//! The integrand against the cross section written in the laboratory's variables,
//!
//! ```text
//! dσ = S Σ x₁f₁ x₂f₂ |M̄|²/(16π ŝ²) 2 p_T dp_T dy₃ dy₄,
//! ```
//!
//! with `|M̄|²` the closed form of `g g > a a`, so nothing of the map, the flux or the
//! average is shared:
//!
//! * at single points, where the map's Jacobian between the two sets of variables is taken
//!   by finite differences;
//! * the region the map covers, by its volume;
//! * the integral over five seeds, against a quadrature.
//!
//! None of them sees a phase of the amplitude, the normalisation of the densities, which the
//! test supplies, or a resonance, which the process has not.

use std::sync::LazyLock;

use super::*;
use crate::coupling::alphas::{NLoop, RunningAlphaS};
use crate::loop_induced::process::tests::process;
use crate::nlo::integrand::proton::tests::{toy, toy_pdf};
use crate::oneloop::amplitude::induced::tests::closed_form;

const GROWTH: f64 = 0.8;
const ETA_MAX: f64 = 2.5;
const PT_MIN: f64 = 40.0;

static PROCESS: LazyLock<InducedProcess> =
    LazyLock::new(|| process("p p > a a / t [noborn=QCD]").unwrap());
static PDF: LazyLock<PdfMember> = LazyLock::new(|| toy_pdf(GROWTH));
static ALPHA_S: LazyLock<AlphaSSource> =
    LazyLock::new(|| AlphaSSource::Running(RunningAlphaS::new(0.118, NLoop::Two).unwrap()));

const FIXED: &str = "True = fixed_ren_scale\nTrue = fixed_fac_scale\n91.188 = scale\n\
                     70.0 = dsqrt_q2fact1\n160.0 = dsqrt_q2fact2\n";
/// Half the sum of the transverse masses: here the transverse momentum.
const HALF_HT: &str = "3 = dynamical_scale_choice\n";

fn run_card(beams: [f64; 2], scales: &str) -> RunCard {
    RunCard::parse(&format!(
        "{} = ebeam1\n{} = ebeam2\n{PT_MIN} = pta\n{ETA_MAX} = etaa\n0 = draa\n{scales}",
        beams[0], beams[1]
    ))
    .unwrap()
}

fn integrand(rc: &RunCard) -> InducedIntegrand<'static> {
    InducedIntegrand::new(&PROCESS, &PDF, &ALPHA_S, rc).unwrap()
}

/// `dσ/(dp_T dy₃ dy₄)` in GeV⁻³ for laboratory rapidities, and zero outside the cuts.
fn density(pt: f64, y: [f64; 2], beams: [f64; 2], scales: impl Fn(f64) -> [f64; 3]) -> f64 {
    let x = [1.0, -1.0].map(|sign| (sign * y[0]).exp() + (sign * y[1]).exp());
    let x = [x[0] * pt / (2.0 * beams[0]), x[1] * pt / (2.0 * beams[1])];
    if x[0] >= 1.0 || x[1] >= 1.0 || pt < PT_MIN || y.iter().any(|y| y.abs() > ETA_MAX) {
        return 0.0;
    }
    let shat = 4.0 * beams[0] * beams[1] * x[0] * x[1];
    let momenta = two_body(shat, [0.0; 2], (0.5 * (y[0] - y[1])).tanh()).unwrap();
    let amplitude = PROCESS.groups()[0].amplitude();
    let squared: f64 = (amplitude.helicities().iter())
        .map(|h| closed_form(h, &momenta, amplitude.model()))
        .sum();
    let [mu_r, mu_1, mu_2] = scales(pt);
    let coupling = (ALPHA_S.eval(mu_r) / amplitude.model().alpha_s().unwrap()).powi(2);
    let gluons = toy(GROWTH, 21, x[0], mu_1) * toy(GROWTH, 21, x[1], mu_2);
    0.5 * gluons * coupling * squared / 256.0 / (16.0 * PI * shat * shat) * 2.0 * pt
}

/// `p_T` and the laboratory rapidities of the point at `u` of a channel, from its momenta.
fn laboratory(integrand: &InducedIntegrand, channel: usize, u: &[f64]) -> [f64; 3] {
    let drawn = (integrand.channels[channel].draw(u, integrand.beams.sqrt_s())).unwrap();
    let beta = integrand.boost(drawn.x);
    let [_, _, a, b] = drawn.momenta.map(|p| boost_z(p, beta));
    let rapidity = |p: &Momentum| 0.5 * ((p.e() + p.pz()) / (p.e() - p.pz())).ln();
    [a.px().hypot(a.py()), rapidity(&a), rapidity(&b)]
}

/// `|∂(p_T, y₃, y₄)/∂u|` by central differences.
fn jacobian(integrand: &InducedIntegrand, channel: usize, u: [f64; 3]) -> f64 {
    const STEP: f64 = 1e-5;
    let rows: [[f64; 3]; 3] = std::array::from_fn(|k| {
        let at = |step: f64| {
            let mut u = u;
            u[k] += step;
            laboratory(integrand, channel, &u)
        };
        let (up, down) = (at(STEP), at(-STEP));
        std::array::from_fn(|i| (up[i] - down[i]) / (2.0 * STEP))
    });
    let [a, b, c] = rows;
    (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
        + a[2] * (b[0] * c[1] - b[1] * c[0]))
        .abs()
}

/// Points of the unit cube that fill it evenly.
fn even(n: usize) -> impl Iterator<Item = [f64; 3]> {
    // The powers of the inverse of the real root of x⁴ = x + 1.
    const G: f64 = 1.220_744_084_605_759_5;
    (1..=n).map(|k| [1, 2, 3].map(|power| (0.5 + k as f64 / G.powi(power)).fract()))
}

/// Every value is the closed form times the Jacobian, for beams of different energy, at
/// scales that are fixed and at ones of the event's own, and zero where the cuts say so.
///
/// Catches a wrong power of `αs`, colour or spin average, symmetry factor, flux or
/// Jacobian, and a density read at the wrong fraction or scale.
#[test]
fn a_point_has_the_value_of_the_closed_form() {
    let beams = [6500.0, 4000.0];
    let fixed = |_: f64| [91.188, 70.0, 160.0];
    let half_ht = |pt: f64| [pt; 3];
    for (card, scales) in [
        (FIXED, &fixed as &dyn Fn(f64) -> [f64; 3]),
        (HALF_HT, &half_ht),
    ] {
        let integrand = integrand(&run_card(beams, card));
        let (mut inside, mut outside) = (0, 0);
        for u in even(24) {
            let value = integrand.value_in_channel(0, &u);
            let [pt, y3, y4] = laboratory(&integrand, 0, &u);
            let expected = density(pt, [y3, y4], beams, scales) * jacobian(&integrand, 0, u);
            assert!(
                (value - expected).abs() <= 1e-6 * expected,
                "{u:?}: {value:e} against {expected:e}"
            );
            if value == 0.0 {
                outside += 1;
            } else {
                inside += 1;
            }
        }
        assert!(
            inside >= 8 && outside >= 4,
            "{inside} inside, {outside} outside"
        );
    }
}

/// The map reaches the whole accepted region: the volume it gives `dln p_T dy₃ dy₄` is the
/// one counted in those variables.
///
/// Catches a range of `τ` or of the angle that cuts into the region, which no value at a
/// point inside shows.
#[test]
fn the_map_covers_the_accepted_region() {
    // Low beams, so that the edge at x = 1 is part of the region.
    let beams = [300.0, 200.0];
    let integrand = integrand(&run_card(beams, FIXED));
    let top = (beams[0] * beams[1]).sqrt();
    const N: usize = 200_000;
    let accepted = |[pt, y3, y4]: [f64; 3]| {
        let fraction = |sign: f64, e: f64| ((sign * y3).exp() + (sign * y4).exp()) * pt / (2.0 * e);
        pt >= PT_MIN
            && y3.abs() <= ETA_MAX
            && y4.abs() <= ETA_MAX
            && fraction(1.0, beams[0]) < 1.0
            && fraction(-1.0, beams[1]) < 1.0
    };
    let volume = (top / PT_MIN).ln() * (2.0 * ETA_MAX).powi(2);
    let counted = even(N)
        .filter(|u| {
            let y = |u: f64| (2.0 * u - 1.0) * ETA_MAX;
            accepted([PT_MIN * (top / PT_MIN).powf(u[0]), y(u[1]), y(u[2])])
        })
        .count() as f64
        * volume
        / N as f64;
    // dσ̂ = p/(8π√ŝ) dcosθ/(2ŝ) = dt/(16π ŝ²), and dτ/τ dy dt = 2 p_T dp_T dy₃ dy₄.
    let s = integrand.beams.sqrt_s().powi(2);
    let mapped: f64 = even(N)
        .filter_map(|u| {
            let drawn = integrand.channels[0].draw(&u, integrand.beams.sqrt_s())?;
            let member = &integrand.channels[0].members[0];
            let pt = drawn.momenta[2].px();
            let shat = drawn.x[0] * drawn.x[1] * s;
            (integrand.accepted(member, &drawn) > 0)
                .then_some(drawn.weight * 16.0 * PI * shat * shat / (2.0 * pt * pt))
        })
        .sum::<f64>()
        / N as f64;
    assert!(
        (mapped / counted - 1.0).abs() < 3e-3,
        "{mapped} against {counted}"
    );
}

/// `σ` of the closed form, by the midpoint rule in the laboratory's variables.
fn quadrature(beams: [f64; 2], scales: impl Fn(f64) -> [f64; 3], n: usize) -> f64 {
    let largest = (beams[0] * beams[1]).sqrt();
    let range = (largest / PT_MIN).ln();
    let cell = range * (2.0 * ETA_MAX).powi(2) / n.pow(3) as f64;
    let at = |k: usize| (k as f64 + 0.5) / n as f64;
    let y = |k: usize| (2.0 * at(k) - 1.0) * ETA_MAX;
    let mut sum = 0.0;
    for i in 0..n {
        let pt = PT_MIN * (range * at(i)).exp();
        for j in 0..n {
            for k in 0..n {
                sum += pt * density(pt, [y(j), y(k)], beams, &scales);
            }
        }
    }
    sum * cell * GEV2_TO_PB
}

/// Five seeds agree with each other and, in their mean, with the quadrature.
#[test]
fn the_integral_is_the_one_of_the_closed_form() {
    let beams = [6500.0, 6500.0];
    let half_ht = |pt: f64| [pt; 3];
    let (coarse, fine) = (
        quadrature(beams, half_ht, 40),
        quadrature(beams, half_ht, 80),
    );
    let exact = fine + (fine - coarse) / 3.0;
    assert!((fine / exact - 1.0).abs() < 2e-3, "{coarse} {fine}");
    let rc = run_card(beams, HALF_HT);
    let integrand = integrand(&rc);
    let budget = Budget::Fixed {
        neval: 400,
        niter: 8,
    };
    let runs: Vec<InducedCrossSection> = (1..=5)
        .map(|seed| integrand.integrate(budget, seed, &StopSignal::default()))
        .collect();
    let mean = runs.iter().map(|r| r.sigma.value).sum::<f64>() / 5.0;
    let spread = (runs.iter())
        .map(|r| (r.sigma.value - mean).powi(2))
        .sum::<f64>()
        / 4.0;
    let quoted = runs.iter().map(|r| r.sigma.error.powi(2)).sum::<f64>() / 5.0;
    println!(
        "{mean} ± {} against {exact}; spread²/quoted² {}",
        (quoted / 5.0).sqrt(),
        spread / quoted
    );
    for run in &runs {
        println!("{:?} χ²/dof {:?}", run.sigma, run.chi2_per_dof);
        assert_eq!(run.without_value, 0);
        // One subprocess, so its share is the whole.
        let [only] = &run.subprocesses[..] else {
            panic!("{:?}", run.subprocesses);
        };
        assert!((only.sigma.value / run.sigma.value - 1.0).abs() < 1e-12);
    }
    assert!((mean - exact).abs() < 4.0 * (spread.max(quoted) / 5.0).sqrt());
    assert!((mean / exact - 1.0).abs() < 0.02, "{mean} against {exact}");
    // χ² with four degrees of freedom is above 20 once in two thousand.
    assert!(4.0 * spread / quoted < 20.0);
}

/// What a run card has to give, each missing piece by name.
#[test]
fn a_run_card_that_leaves_something_open_is_refused() {
    let refused = |process: &InducedProcess, card: &str| {
        let rc = RunCard::parse(card).unwrap();
        match InducedIntegrand::new(process, &PDF, &ALPHA_S, &rc) {
            Ok(_) => panic!("accepted: {card}"),
            Err(e) => e.to_string(),
        }
    };
    let clustered = refused(&PROCESS, "-1 = dynamical_scale_choice\n");
    assert!(
        clustered.contains("dynamical_scale_choice = 3"),
        "{clustered}"
    );
    let open = refused(&PROCESS, &format!("{HALF_HT}0 = pta\n0 = draa\n"));
    assert!(open.contains("invariant mass"), "{open}");
    let high = refused(
        &PROCESS,
        &format!("{HALF_HT}20 = ebeam1\n20 = ebeam2\n30 = pta\n"),
    );
    assert!(high.contains("at least 60 GeV"), "{high}");
    let parton = process("g g > a g / t [noborn=QCD]").unwrap();
    let soft = refused(&parton, &format!("{HALF_HT}0 = pta\n0 = ptj\n100 = mmaa\n"));
    assert!(soft.contains("diverges"), "{soft}");
}

mod higgs;

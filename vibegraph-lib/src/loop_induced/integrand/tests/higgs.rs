//! A Higgs boson and a parton through a loop of a very heavy top, whose squares are the
//! closed forms of the effective vertex: every initial state of the proton, a massive
//! particle in the final state, and scales that belong to it alone.

use std::collections::BTreeSet;

use super::*;
use crate::diagrams::{parse_proc_card, ParsingOptions};
use crate::oneloop::LoopContent;
use crate::ufo::loop_sm::loop_sm;
use crate::ufo::sm::SMRestrict;
use crate::ufo::EvaluatedModel;

const HIGGS: f64 = 125.0;
/// Heavy enough to leave the effective vertex to `1e-4` at the energies of the test.
const TOP: f64 = 5e4;
const PT: f64 = 400.0;

static HEAVY: LazyLock<InducedProcess> = LazyLock::new(|| {
    let loops = loop_sm(SMRestrict::NoBMass).unwrap();
    let mut model = EvaluatedModel::from_model(loops.model().clone());
    for (name, value) in [("MT", TOP), ("ymt", TOP), ("MH", HIGGS)] {
        model.recompute(name, value.into()).unwrap();
    }
    let card = "define p = g u c d s b u~ c~ d~ s~ b~\ndefine j = p\n\
                generate p p > h j [noborn=QCD]";
    let card = parse_proc_card(card, &ParsingOptions::default()).unwrap();
    let content = LoopContent::every_coloured(loops.model());
    InducedProcess::new(&card, &loops, &model, &content).unwrap()
});

fn higgs_card(beams: [f64; 2], more: &str) -> RunCard {
    RunCard::parse(&format!(
        "{} = ebeam1\n{} = ebeam2\n0 = ptj\n-1 = etaj\n{{25:{PT}}} = pt_min_pdg\n\
         first_transverse_mass = dynamical_scale_choice\n{more}",
        beams[0], beams[1]
    ))
    .unwrap()
}

/// `p p > h j` is gluons, a quark of each of five flavours with a gluon, and each pair of a
/// quark and its antiquark: three amplitudes.
///
/// Catches a flavour missing or counted twice, and a beam ordering.
#[test]
fn a_higgs_and_a_jet_have_three_amplitudes() {
    assert!(HEAVY.with_tree().is_empty() && HEAVY.quarks_left_out().is_empty());
    let mut states: Vec<(Vec<i64>, bool)> = Vec::new();
    for group in HEAVY.groups() {
        assert_eq!(group.masses(), [HIGGS, 0.0]);
        for s in group.subprocesses() {
            assert_eq!((s.pdg[2], s.symmetry), (25, 1.0), "{}", s.label);
            let gluons = s.pdg.iter().filter(|&&p| p == 21).count();
            assert_eq!(s.mirrored, s.pdg[0] != s.pdg[1], "{}", s.label);
            let orders = (gluons, group.amplitude().alpha_s_power());
            assert!(matches!(orders, (3 | 1, 3)), "{}: {orders:?}", s.label);
            states.push((vec![s.pdg[0], s.pdg[1], s.pdg[3]], s.mirrored));
        }
    }
    assert_eq!(HEAVY.groups().len(), 3);
    assert_eq!(states.len(), 1 + 10 + 5);
    let distinct: BTreeSet<_> = (states.iter())
        .map(|(pdg, _)| (pdg[0].min(pdg[1]), pdg[0].max(pdg[1]), pdg[2]))
        .collect();
    assert_eq!(distinct.len(), states.len());
}

/// `|M̄|²` of the partons `a b > h c`, averaged, at the model's `αs`, in the limit of a heavy
/// top, and zero for what is no process. A gluon off its mass shell, with `q²`, sees the top
/// from a distance: the square has a factor `1 + 11 q²/(60 m_t²)`, the coefficient being the
/// one the loop shows over two decades of `q²`.
fn averaged(a: i64, b: i64, [s, t, u]: [f64; 3]) -> f64 {
    let model = HEAVY.groups()[0].amplitude().model();
    let alpha_s = model.alpha_s().unwrap();
    let v2 = (2f64.sqrt() * model.param_values["Gf"].re).recip();
    let off_shell = |q2: f64| 1.0 + 11.0 / 60.0 * q2 / (TOP * TOP);
    let common = 4.0 * PI * alpha_s * (alpha_s / (3.0 * PI)).powi(2) / v2;
    common
        * match (a, b) {
            (21, 21) => {
                let powers = [s, t, u, HIGGS * HIGGS].map(|x| x.powi(4));
                24.0 * powers.iter().sum::<f64>() / (s * t * u) / 256.0
            }
            (21, _) => -4.0 * (s * s + t * t) / u / 96.0 * off_shell(u),
            (_, 21) => -4.0 * (s * s + u * u) / t / 96.0 * off_shell(t),
            (a, b) if a == -b => 4.0 * (t * t + u * u) / s / 36.0 * off_shell(s),
            _ => 0.0,
        }
}

/// The partons of the tests' density, which has no bottom.
const PARTONS: [i64; 9] = [21, 1, 2, 3, 4, -1, -2, -3, -4];

/// `dσ/(dp_T dy_h dy_j)` of every initial state together, in GeV⁻³.
fn density(pt: f64, y: [f64; 2], beams: [f64; 2]) -> f64 {
    let pairs = (PARTONS.iter()).flat_map(|&a| PARTONS.iter().map(move |&b| (a, b)));
    density_of(pairs, pt, y, beams)
}

/// [`density`] of the partons of beam 1 and beam 2 that `pairs` lists.
fn density_of(
    pairs: impl Iterator<Item = (i64, i64)>,
    pt: f64,
    [y_h, y_j]: [f64; 2],
    beams: [f64; 2],
) -> f64 {
    let m_t = HIGGS.hypot(pt);
    let x = [1.0, -1.0].map(|sign| m_t * f64::exp(sign * y_h) + pt * f64::exp(sign * y_j));
    let x = [x[0] / (2.0 * beams[0]), x[1] / (2.0 * beams[1])];
    if x[0] >= 1.0 || x[1] >= 1.0 || pt < PT {
        return 0.0;
    }
    let s = 4.0 * beams[0] * beams[1] * x[0] * x[1];
    // Of the jet with the parton of beam 1 and with that of beam 2.
    let t = -2.0 * beams[0] * x[0] * pt * f64::exp(-y_j);
    let u = -2.0 * beams[1] * x[1] * pt * f64::exp(y_j);
    let sum: f64 = pairs
        .map(|(a, b)| {
            averaged(a, b, [s, t, u]) * toy(GROWTH, a, x[0], m_t) * toy(GROWTH, b, x[1], m_t)
        })
        .sum();
    let alpha_s = HEAVY.groups()[0].amplitude().model().alpha_s().unwrap();
    let coupling = (ALPHA_S.eval(m_t) / alpha_s).powi(3);
    sum * coupling / (16.0 * PI * s * s) * 2.0 * pt
}

/// The value at a point is the closed form of the channel's partons with the Higgs and the
/// jet where they are, and with the beams exchanged where the event turned around is.
///
/// Catches a quark that meets the matrix element of a gluon from the other side. No cross
/// section with cuts on transverse momenta alone does: at given momentum fractions the
/// angles `θ` and `π - θ` have one transverse momentum and are summed.
#[test]
fn a_higgs_and_a_jet_know_which_beam_the_gluon_came_from() {
    let beams = [6500.0; 2];
    let integrand = InducedIntegrand::new(&HEAVY, &PDF, &ALPHA_S, &higgs_card(beams, "")).unwrap();
    for (channel, group) in HEAVY.groups().iter().enumerate() {
        let states = || {
            (group.subprocesses().iter())
                .map(|s| (s.pdg[0], s.pdg[1]))
                .filter(|(a, b)| PARTONS.contains(a) && PARTONS.contains(b))
        };
        let (mut compared, mut largest) = (0, 0f64);
        for u in even(12) {
            let value = integrand.value_in_channel(channel, &u);
            let [pt, y_h, y_j] = laboratory(&integrand, channel, &u);
            let mirrored = states().filter(|(a, b)| a != b).map(|(a, b)| (b, a));
            let here = density_of(states(), pt, [y_h, y_j], beams);
            let there = density_of(mirrored, pt, [-y_h, -y_j], beams);
            let expected = (here + there) * jacobian(&integrand, channel, u);
            if value == 0.0 && expected == 0.0 {
                continue;
            }
            compared += 1;
            largest = largest.max((value / expected - 1.0).abs());
        }
        println!("channel {channel}: {compared} points, {largest:.1e}");
        assert!(compared >= 8, "{compared}");
        // Of the next order in q²/m_t², which is up to 0.05.
        assert!(largest < 3e-4, "channel {channel}: {largest}");
    }
}

/// The cross section in a slice of the Higgs's transverse momentum is the integral of the
/// closed forms over the laboratory's variables, for beams of different energy.
///
/// Catches a wrong average, an initial state or a beam ordering that is missing, a Jacobian
/// without the Higgs's mass, and scales other than `√(m_h² + p_T²)`. Blind to the mass of the
/// top, to the beam a parton came from, to the bottom in the proton, to which of the two particles is cut, as they have one
/// transverse momentum, and to the normalisation of the densities, which are the test's own.
#[test]
fn a_higgs_and_a_jet_have_the_integral_of_the_closed_forms() {
    let beams = [6500.0, 4000.0];
    const TOP_PT: f64 = 600.0;
    let integral = |n: usize| {
        let at = |k: usize| (k as f64 + 0.5) / n as f64;
        // No particle of 400 GeV is beyond this rapidity.
        let largest = (2.0 * beams[0] / PT).ln();
        let y = |k: usize| (2.0 * at(k) - 1.0) * largest;
        let mut sum = 0.0;
        for i in 0..n {
            let pt = PT * (TOP_PT / PT).powf(at(i));
            for j in 0..n {
                for k in 0..n {
                    sum += pt * density(pt, [y(j), y(k)], beams);
                }
            }
        }
        sum * (TOP_PT / PT).ln() * (2.0 * largest).powi(2) / (n as f64).powi(3) * GEV2_TO_PB
    };
    let (coarse, exact) = (integral(60), integral(120));
    assert!((coarse / exact - 1.0).abs() < 2e-3, "{coarse} {exact}");
    let rc = higgs_card(beams, &format!("{TOP_PT} = ptjmax\n"));
    let integrand = InducedIntegrand::new(&HEAVY, &PDF, &ALPHA_S, &rc).unwrap();
    let budget = Budget::Fixed {
        neval: 3000,
        niter: 6,
    };
    let runs: Vec<Estimate> = (1..=5)
        .map(|seed| {
            let run = integrand.integrate(budget, seed, &StopSignal::default());
            assert_eq!(run.without_value, 0);
            run.sigma
        })
        .collect();
    let mean = runs.iter().map(|r| r.value).sum::<f64>() / 5.0;
    let spread = runs.iter().map(|r| (r.value - mean).powi(2)).sum::<f64>() / 4.0;
    let quoted = runs.iter().map(|r| r.error.powi(2)).sum::<f64>() / 5.0;
    let error = (spread.max(quoted) / 5.0).sqrt();
    println!("{mean} ± {error} against {exact}; {runs:?}");
    assert!((mean - exact).abs() < 4.0 * error, "{mean} against {exact}");
    assert!(error < 0.02 * exact, "{error} of {exact}");
}

//! Oracles for the assembled cross section at two proton beams, with toy densities.
//!
//! * **Single points** of every part against values assembled in the test from the
//!   matrix elements, the dipoles, the printed kernels and the densities, all in the
//!   laboratory frame.
//! * **The rate of `p p → Z`** against the inclusive `O(αs)` coefficient functions,
//!   separately for the `q q̄` and the `q g` initial states and for both quark charges,
//!   at `μR ≠ μF`.
//!
//! The densities are `x f = (a + b ln x)(1 + c ln Q²)` with three constants for each
//! flavour (a common `c` would hide the scales of the two beams exchanged), which the
//! grid interpolation reproduces without a knot inside the range, so that quadratures
//! over them converge.

use std::sync::Mutex;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::super::tests::{
    card_without_parton_cuts, close, expand, process, renormalisation, ByHand, Sweep,
};
use super::*;
use crate::nlo::dipole::kernels::{C_F, T_R};
use crate::nlo::insertion::distribution::integrate;
use crate::nlo::integrand::observable::ColourlessCuts;
use crate::nlo::integrand::Estimate;
use crate::pdf::grid::SubGrid;
use crate::ufo::sm::SMRestrict;

const FLAVOURS: [i32; 9] = [-4, -3, -2, -1, 1, 2, 3, 4, 21];
const X_MIN: f64 = 1e-7;
const Q2: [f64; 2] = [1.0, 1e8];

/// `x f` at `x = 1`, and how much more there is at [`X_MIN`].
fn shape(flavour: i32) -> (f64, f64) {
    let n = 1.0 + FLAVOURS.iter().position(|&f| f == flavour).unwrap() as f64;
    (0.1 * n, 2.0 + 0.7 * (n * 2.0).sin())
}

/// How much a flavour grows over the range in `ln Q²`.
fn evolution(growth: f64, flavour: i32) -> f64 {
    let n = FLAVOURS.iter().position(|&f| f == flavour).unwrap() as f64;
    growth * (1.0 - 0.15 * n)
}

/// A density with every flavour different in size, slope and evolution.
pub(in crate::nlo) fn toy_pdf(growth: f64) -> PdfMember {
    let mut xf = Vec::new();
    for at_one in [false, true] {
        for high in [false, true] {
            for flavour in FLAVOURS {
                let (end, rise) = shape(flavour);
                let value = end + if at_one { 0.0 } else { rise };
                let grown = 1.0 + evolution(growth, flavour);
                xf.push(value * if high { grown } else { 1.0 });
            }
        }
    }
    PdfMember::from_subgrids(vec![SubGrid {
        x: vec![X_MIN, 1.0],
        q2: Q2.to_vec(),
        flavors: FLAVOURS.to_vec(),
        xf,
    }])
}

/// The same density written out.
pub(in crate::nlo) fn toy(growth: f64, flavour: i64, x: f64, mu_f: f64) -> f64 {
    let (end, rise) = shape(flavour as i32);
    let scale = (mu_f * mu_f / Q2[0]).ln() / (Q2[1] / Q2[0]).ln();
    (end + rise * x.ln() / X_MIN.ln()) * (1.0 + evolution(growth, flavour as i32) * scale)
}

const BEAMS: ProtonBeams = ProtonBeams::new(700.0, 400.0);
const MU_R: f64 = 45.0;
const MU_F: [f64; 2] = [70.0, 160.0];
const GROWTH: f64 = 0.8;

fn lepton_card(extra: &str) -> RunCard {
    RunCard::parse(&format!(
        "0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n40 = mmll\n{extra}"
    ))
    .unwrap()
}

/// Without any cut but the pair's mass.
const INCLUSIVE: &str = "0 = ptl\n-1 = etal\n0 = drll\n";

/// A Born value as a cross section integrand without its densities, `B` as summed.
fn flux(sqrt_shat: f64) -> f64 {
    1.0 / (2.0 * sqrt_shat * sqrt_shat)
}

// ---------------------------------------------------------------------------
// Expansion

/// `p p → e+ e−` has four Born subprocesses, each for both beam orderings, and from
/// each a real one with a gluon and two with a quark; the collinear terms have the same
/// initial states, a gluon beam averaged over its own colours.
///
/// Catches a flavour, an initial state or an ordering that is missing or counted twice,
/// and a collinear term with its Born's average.
#[test]
fn proton_beams_expand_over_flavours_and_orderings() {
    let drell_yan = process("p p > e+ e-");
    assert_eq!(drell_yan.born().len(), 4);
    assert_eq!(drell_yan.real().len(), 12);
    let mut real: Vec<String> = Vec::new();
    for term in drell_yan.real() {
        assert!(term.mirrored());
        real.push(term.legs().to_string());
    }
    let mut collinear: Vec<String> = Vec::new();
    for born in drell_yan.born() {
        assert!(born.mirrored());
        let [quark, antiquark] = born.legs().pdg()[..2] else {
            panic!()
        };
        assert_eq!(quark, -antiquark);
        let terms = born.collinear();
        assert_eq!(terms.len(), 3);
        let beams: Vec<&[i64]> = terms.iter().map(|t| &t.legs().pdg()[..2]).collect();
        assert_eq!(beams, [[quark, antiquark], [21, antiquark], [quark, 21]]);
        use crate::nlo::dipole::kernels::InitialSplitting::{GluonToQuark, QuarkToQuark};
        assert_eq!(
            terms[0].splittings(),
            [(0, QuarkToQuark), (1, QuarkToQuark)]
        );
        assert_eq!(terms[1].splittings(), [(0, GluonToQuark)]);
        assert_eq!(terms[2].splittings(), [(1, GluonToQuark)]);
        for (term, average) in terms.iter().zip([36.0, 96.0, 96.0]) {
            close(term.average(), 1.0 / average, 1e-14, "average");
            collinear.push(term.legs().to_string());
        }
    }
    real.sort();
    collinear.sort();
    assert_eq!(real, collinear);
    real.dedup();
    assert_eq!(real.len(), 12);

    let one_ordering = process("u u~ > e+ e-");
    assert!(!one_ordering.born()[0].mirrored());
    assert!(one_ordering.real().iter().all(|r| !r.mirrored()));
}

/// Without a floor on the pair's mass, with beams below it, or with a colourless beam
/// there is no sampling; a transverse-momentum cut is no floor.
///
/// Catches the leading-order bound `√ŝ ≥ 2 pT` applied to a pair that recoils.
#[test]
fn processes_outside_the_scope_are_refused() {
    let pdf = toy_pdf(GROWTH);
    let refusal = |process: &NloProcess, beams, card: &RunCard| {
        ProtonNlo::new(process, &pdf, beams, renormalisation(MU_R), MU_F, card)
            .err()
            .expect("refused")
    };
    let drell_yan = process("u u~ > e+ e-");
    let no_floor = refusal(&drell_yan, BEAMS, &card_without_parton_cuts());
    assert!(card_without_parton_cuts().float("ptl") > 0.0);
    assert!(matches!(no_floor, ProtonNloError::NoMassFloor(_)));
    assert!(no_floor.to_string().contains("mmll"), "{no_floor}");
    assert!(matches!(
        refusal(&drell_yan, ProtonBeams::equal(30.0), &lepton_card("")),
        ProtonNloError::OutOfReach { mass, .. } if mass == 40.0
    ));
    assert!(matches!(
        refusal(&process("e+ e- > u u~"), BEAMS, &lepton_card("")),
        ProtonNloError::ColourlessBeam(_)
    ));
    assert!(matches!(
        refusal(&drell_yan, BEAMS, &RunCard::default()),
        ProtonNloError::Observable(ObservableError::PartonCuts(_))
    ));
}

/// The range an energy is drawn in follows the mass cuts that act on the final state.
///
/// Catches a window read for the wrong legs, and an upper edge applied where other
/// particles carry mass too.
#[test]
fn mass_cuts_bound_the_sampled_range() {
    let evaluated = expand("u u~ > e+ e-", SMRestrict::Default).unwrap();
    let evaluated = evaluated.evaluated();
    let range = |outgoing: &[i64], extra: &str| {
        let card = lepton_card(extra);
        ColourlessCuts::compile(&card, &Legs::new(&[2, -2], outgoing), evaluated)
            .unwrap()
            .mass_range()
    };
    let window = "90 = mmllmax\n50 = mmnl\n70 = mmnlmax\n";
    let infinite = f64::INFINITY;
    assert_eq!(range(&[-11, 11, 21], ""), [40.0, infinite]);
    assert_eq!(range(&[-11, 11], "90 = mmllmax\n"), [40.0, 90.0]);
    assert_eq!(range(&[-11, 12], window), [50.0, 70.0]);
    assert_eq!(range(&[-11, 13], ""), [0.0, infinite]);
    let mass = mass_of(25, evaluated);
    assert!(mass > 100.0);
    assert_eq!(range(&[-11, 11, 25], window), [mass, infinite]);
}

// ---------------------------------------------------------------------------
// Points

/// The incoming momenta of a point in the laboratory and its outgoing ones, from a frame
/// where leg 0 runs along `+z`, with leg `n` carrying fraction `x[n]` of beam
/// `beams[n]`.
fn to_laboratory(momenta: &[Momentum], x: [f64; 2], beams: [usize; 2]) -> Vec<Momentum> {
    let energy = |n: usize| x[n] * BEAMS.energies()[beams[n]];
    let sign = if beams[0] == 0 { 1.0 } else { -1.0 };
    // The boost is read off leg 0 alone; that leg 1 arrives at its own momentum is
    // part of the test.
    let factor = energy(0) / momenta[0].e();
    let lab: Vec<Momentum> = momenta
        .iter()
        .map(|p| {
            let plus = (p.e() + p.pz()) * factor;
            let minus = (p.e() - p.pz()) / factor;
            let (e, pz) = (0.5 * (plus + minus), 0.5 * (plus - minus));
            Momentum::new(e, p.px(), sign * p.py(), sign * pz)
        })
        .collect();
    close(lab[1].e(), energy(1), 1e-9, "energy of the second parton");
    close(lab[1].pz(), -sign * energy(1), 1e-9, "and its direction");
    lab
}

/// A value of the real channel of `u ū → e+ e− g`, `g ū → e+ e− ū` and `u g → e+ e− u`
/// is
///
/// ```text
/// Σ_orderings F_a(η₀) F_b(η₁) · average/(2 η₀η₁ s) · weight · [R J(real) − Σ_d D_d J(mapped_d)]
/// ```
///
/// with everything in the bracket evaluated here on laboratory momenta, under cuts on
/// the transverse momentum and the pseudorapidity of the leptons.
///
/// Catches a cut read on the real momenta for a dipole or in the wrong frame, the flux
/// or the densities of the Born point, the average of the Born, a density at the wrong
/// scale or in the other beam, a beam ordering dropped, and `αs` at `μF`. Blind to an
/// error of the emission map, which it uses, and which the `Z` rate sees.
#[test]
fn real_points_are_the_subtracted_matrix_element() {
    let drell_yan = process("p p > e+ e-");
    let pdf = toy_pdf(GROWTH);
    let card = lepton_card("25 = ptl\n2.0 = etal\n");
    let integrand =
        ProtonNlo::new(&drell_yan, &pdf, BEAMS, renormalisation(MU_R), MU_F, &card).unwrap();
    let passes = |p: &[Momentum]| {
        p.iter().all(|p| {
            let pt = p.px().hypot(p.py());
            pt > 25.0 && (p.pz() / pt).asinh().abs() < 2.0
        })
    };
    let s = BEAMS.sqrt_s().powi(2);
    let mut rng = ChaCha8Rng::seed_from_u64(31);
    for (line, average) in [
        ("2 -2 > -11 11 21", 36.0),
        ("21 -2 > -11 11 -2", 96.0),
        ("2 21 > -11 11 2", 96.0),
    ] {
        let n = (integrand.channels.iter())
            .position(|c| c.part() == Part::Real && c.legs.to_string() == line)
            .unwrap();
        let channel = &integrand.channels[n];
        let Term::Real { real, emitter, .. } = channel.term else {
            panic!()
        };
        let bound = &integrand.process.real[real];
        let by_hand = ByHand::new(&drell_yan, bound, MU_R);
        let (mut separated, mut one_sided, mut accepted, mut sharp) = (0, 0, 0, 0);
        for _ in 0..400 {
            let u: Vec<f64> = (0..integrand.channel_grid_ndim(n))
                .map(|_| rng.random())
                .collect();
            let (born, emission) = u.split_at(channel.map.ndim());
            let point = channel.map.draw(channel.draw, born);
            let [t, r, azimuth] = *emission else { panic!() };
            let xi = point.xi[emitter];
            let one_minus_x = (1.0 - xi) * t * t;
            let v_i = one_minus_x * (PI * r / 2.0).sin().powi(2);
            let real = InitialInitialEmission {
                one_minus_x,
                v_i,
                phi: 2.0 * PI * azimuth,
            }
            .emit(&point.momenta[emitter], &point.momenta[1 - emitter]);
            let mut eta = point.xi;
            eta[emitter] /= 1.0 - one_minus_x;
            let mut momenta = point.momenta.clone();
            momenta[emitter] = real.p_a;
            for p in &mut momenta[2..] {
                *p = real.recoil.apply(p);
            }
            momenta.push(real.p_i);

            let (mut want, mut terms) = (0.0, 0.0);
            let mut verdicts = Vec::new();
            for beams in [[0, 1], [1, 0]] {
                let lab = to_laboratory(&momenta, eta, beams);
                let (r, dipoles) = by_hand.eval(&lab);
                let mut bracket = 0.0;
                let mut verdict = vec![passes(&lab[2..4])];
                if verdict[0] {
                    bracket += r;
                }
                let mut size = r.abs();
                for dipole in &dipoles {
                    let pass = passes(&dipole.momenta[2..4]);
                    verdict.push(pass);
                    size += dipole.value.abs();
                    if pass {
                        bracket -= dipole.value;
                    }
                }
                let density = |n: usize| {
                    let pdg = channel.legs.pdg()[n];
                    toy(GROWTH, pdg, eta[n], MU_F[beams[n]])
                };
                want += density(0) * density(1) * bracket;
                terms += density(0) * density(1) * size;
                verdicts.push(verdict);
            }
            // dṽ = (1−x) d sin²(πr/2), dx = 2(1−ξ)t dt.
            let volume = 2.0 * (1.0 - xi) * t * one_minus_x * PI / 2.0 * (PI * r).sin() * 2.0 * PI;
            let factor = point.weight * real.weight * volume * (2.0 * PI).powi(-2)
                / average
                / (2.0 * eta[0] * eta[1] * s);
            want *= factor;
            let got = integrand.value_in_channel(n, &u);
            // The terms cancel, and each has the rounding of its smallest invariant.
            let smallest = v_i.min(one_minus_x - v_i);
            let tolerance = (1e-10 + 1e-13 / smallest) * terms * factor;
            sharp += usize::from(want != 0.0 && tolerance < 1e-4 * want.abs());
            assert!(
                (got - want).abs() <= tolerance,
                "{line} at 1−x = {one_minus_x:e}: {got:e} against {want:e}"
            );
            separated += usize::from(verdicts.iter().any(|v| v.contains(&!v[0])));
            one_sided += usize::from(verdicts[0] != verdicts[1]);
            accepted += usize::from(got != 0.0);
        }
        assert!(
            separated > 20 && one_sided > 20 && accepted > 60 && 4 * sharp > 3 * accepted,
            "{line}: of 400 points {accepted} count, {sharp} to 1e-4, {separated} tell real from mapped \
             momenta, {one_sided} one beam ordering from the other"
        );
    }
}

/// `[(1+x²)/(1−x)]_+` over `[ξ, 1]` on `f`, by the definition of the prescription: the
/// subtraction runs over all of `[0, 1]`.
fn regularised_splitting(xi: f64, f: impl Fn(f64) -> f64) -> f64 {
    let p = |x: f64| (1.0 + x * x) / (1.0 - x);
    integrate(xi, 1.0, |x| p(x) * (f(x) - f(1.0))) - f(1.0) * integrate(0.0, xi, p)
}

/// The integrand of the collinear channels over their own coordinate, at one Born point,
/// as a function of the factorisation scales at densities without one.
fn collinear_at(
    drell_yan: &NloProcess,
    pdf: &PdfMember,
    line: &str,
    mu_f: [f64; 2],
    born: &[f64],
) -> f64 {
    let integrand = ProtonNlo::new(
        drell_yan,
        pdf,
        BEAMS,
        renormalisation(MU_R),
        mu_f,
        &lepton_card(INCLUSIVE),
    )
    .unwrap();
    let n = (integrand.channels.iter())
        .position(|c| c.part() == Part::Collinear && c.legs.to_string() == line)
        .unwrap();
    integrate(0.0, 1.0, |u| {
        integrand.value_in_channel(n, &[born, &[u]].concat())
    })
}

/// The factorisation scale enters `⟨P⟩` as `−(αs/2π) P ⊗ f ln μF²`: the logarithm the
/// evolution of the densities would undo. With densities that do not evolve it is the
/// whole dependence, and here it is compared with the convolution written out from the
/// printed splitting functions, a gluon averaged over its own colours.
///
/// With evolving densities, the scale of the beam that does not split enters through that
/// beam's density alone.
///
/// Catches a wrong sign or factor of the `P` term, the scale of the other beam in it or in
/// a density, one leg missing for a quark pair, a wrong density or fraction under the
/// convolution, and a wrong end point. Blind to terms without a logarithm of `μF`.
#[test]
fn the_factorisation_scale_undoes_the_evolution_of_the_densities() {
    let drell_yan = process("p p > e+ e-");
    let one_ordering = process("u u~ > e+ e-");
    let pdf = toy_pdf(0.0);
    let coupling = renormalisation(MU_R).alpha_s() / (2.0 * PI);
    let bound = drell_yan.bind(renormalisation(MU_R)).unwrap();
    let mut scratch = PointScratch::default();
    let mut rng = ChaCha8Rng::seed_from_u64(37);
    let f = |flavour: i64, x: f64| toy(0.0, flavour, x, 1.0);
    for _ in 0..3 {
        let u: Vec<f64> = (0..4).map(|_| rng.random()).collect();
        let map = {
            let integrand = ProtonNlo::new(
                &drell_yan,
                &pdf,
                BEAMS,
                renormalisation(MU_R),
                MU_F,
                &lepton_card(INCLUSIVE),
            )
            .unwrap();
            let c = (integrand.channels.iter())
                .find(|c| c.legs.to_string() == "2 -2 > -11 11")
                .unwrap();
            c.map.clone()
        };
        let point = map.draw(0, &u);
        let born = (bound.born.iter())
            .find(|b| b.subprocess().legs().pdg()[0] == 2)
            .unwrap();
        let b = born.point(&point.momenta, &mut scratch).born;
        let unit = b / 36.0 * flux(point.sqrt_shat) * (2.0 * PI).powi(-2) * point.weight;
        let xi = point.xi;
        // Both orderings carry the same densities, so each term counts twice.
        let quark = |leg: usize, own: i64, other: i64| {
            C_F * regularised_splitting(xi[leg], |x| f(own, xi[leg] / x)) * f(other, xi[1 - leg])
        };
        let gluon = |leg: usize, other: i64| {
            let p = |x: f64| T_R * (x * x + (1.0 - x) * (1.0 - x));
            integrate(xi[leg], 1.0, |x| p(x) * f(21, xi[leg] / x)) * f(other, xi[1 - leg])
        };
        for (line, evolved) in [
            ("2 -2 > -11 11 21", [quark(0, 2, -2), quark(1, -2, 2)]),
            ("21 -2 > -11 11 -2", [gluon(0, -2), 0.0]),
            ("2 21 > -11 11 2", [0.0, gluon(1, 2)]),
        ] {
            let at = |mu_f| collinear_at(&drell_yan, &pdf, line, mu_f, &u);
            let slope = (at([200.0; 2]) - at([50.0; 2])) / 16.0_f64.ln();
            let total = evolved[0] + evolved[1];
            close(slope, -2.0 * coupling * unit * total, 1e-6, line);

            // With one ordering, leg `n` is always from beam `n`.
            let at = |mu_f| collinear_at(&one_ordering, &pdf, line, mu_f, &u);
            let low = at([50.0; 2]);
            for (beam, evolved) in evolved.into_iter().enumerate() {
                let mut mu_f = [50.0; 2];
                mu_f[beam] = 200.0;
                let slope = (at(mu_f) - low) / 16.0_f64.ln();
                let off = slope + coupling * unit * evolved;
                assert!(
                    off.abs() < 1e-6 * (coupling * unit * total).abs(),
                    "{line}, scale of beam {beam}: {slope:e}"
                );
            }
        }
        let evolving = toy_pdf(GROWTH);
        for (line, other, flavour) in [("21 -2 > -11 11 -2", 1, -2), ("2 21 > -11 11 2", 0, 2)] {
            let at = |mu_f| collinear_at(&one_ordering, &evolving, line, mu_f, &u);
            let mut mu_f = [50.0; 2];
            mu_f[other] = 200.0;
            let density = |mu_f| toy(GROWTH, flavour, xi[other], mu_f);
            let want = density(200.0) / density(50.0);
            close(at(mu_f) / at([50.0; 2]), want, 1e-9, line);
        }
    }
}

/// The integral of [`convolved`] over its coordinate is that of the distribution over
/// the whole of `[0, 1]` on a function that vanishes below `ξ`, done here without the
/// boundary term's closed form.
///
/// Catches a boundary term that is missing, has its sign wrong or is taken at another
/// limit, a subtraction taken at `ξ/x` instead of `ξ`, and a wrong Jacobian of the
/// coordinate. Blind to the coefficients, which are the operators'.
#[test]
fn the_convolution_keeps_its_boundary_term() {
    let drell_yan = process("u u~ > e+ e-");
    let bound = drell_yan.bind(renormalisation(MU_R)).unwrap();
    let mut scratch = PointScratch::default();
    let momenta: Vec<Momentum> = [
        [50.0, 0.0, 0.0, 50.0],
        [50.0, 0.0, 0.0, -50.0],
        [50.0, 30.0, 0.0, 40.0],
        [50.0, -30.0, 0.0, -40.0],
    ]
    .map(|[e, x, y, z]| Momentum::new(e, x, y, z))
    .to_vec();
    let born = &bound.born[0];
    let point = born.point(&momenta, &mut scratch);
    use crate::nlo::dipole::kernels::InitialSplitting::{GluonToQuark, QuarkToQuark};
    for splitting in [QuarkToQuark, GluonToQuark] {
        let operator = born.collinear(&point, 0, splitting, 70.0);
        for xi in [1e-4, 0.03, 0.6] {
            let f = |x: f64| toy(0.0, 2, xi / x, 1.0);
            let got = integrate(0.0, 1.0, |u| convolved(&operator, xi, u, f));
            let above = integrate(xi, 1.0, |x| {
                operator.regular(x) * f(x) + operator.plus(x) * (f(x) - f(1.0))
            });
            let below = -f(1.0) * integrate(0.0, xi, |x| operator.plus(x));
            let want = above + below + operator.delta() * f(1.0);
            close(got, want, 1e-7, "convolution");
            if splitting == QuarkToQuark && xi > 0.01 {
                assert!((below / want).abs() > 1e-4, "the boundary term is seen");
            }
        }
    }
}

/// The terms at Born kinematics on laboratory momenta with unequal beams: both orderings
/// with their own densities and their own verdict.
///
/// Catches a dropped or duplicated ordering, a boost by the wrong beam's energy, and
/// `B`, `V + I` without the Born's flux and average.
#[test]
fn born_points_count_each_beam_ordering_on_its_own() {
    let drell_yan = process("p p > e+ e-");
    let pdf = toy_pdf(GROWTH);
    struct Spy(Mutex<Vec<Vec<Momentum>>>);
    impl Observable for Spy {
        fn accepts(&self, point: &FinalState) -> bool {
            let colourless = point.colourless;
            assert!(point.partons.is_empty(), "a Born point of e+ e-");
            self.0.lock().unwrap().push(colourless.to_vec());
            // Forward in the direction of beam 1.
            (colourless[0] + colourless[1]).pz() > 0.0
        }
        fn mass_range(&self) -> [f64; 2] {
            [40.0, 200.0]
        }
    }
    let spy = Arc::new(Spy(Mutex::default()));
    let integrand = ProtonNlo::with_observables(
        &drell_yan,
        &pdf,
        BEAMS,
        renormalisation(MU_R),
        MU_F,
        &|_| Ok(spy.clone()),
    )
    .unwrap();
    let mut rng = ChaCha8Rng::seed_from_u64(41);
    let mut scratch = PointScratch::default();
    let one_loop = 2.0 * C_F * renormalisation(MU_R).alpha_s() / (2.0 * PI);
    let mut single = 0;
    for (n, channel) in integrand.channels.iter().enumerate() {
        let coefficient = match channel.term {
            Term::Born => 1.0,
            Term::OneLoop => one_loop,
            _ => continue,
        };
        for _ in 0..20 {
            let u: Vec<f64> = (0..4).map(|_| rng.random()).collect();
            let point = channel.map.draw(channel.draw, &u);
            assert!((40.0..200.0).contains(&point.sqrt_shat));
            let born = &integrand.process.born[channel.born];
            let b = born.point(&point.momenta, &mut scratch).born;
            spy.0.lock().unwrap().clear();
            let got = integrand.value_in_channel(n, &u);
            let seen = spy.0.lock().unwrap().clone();
            assert_eq!(seen.len(), 2);
            let mut want = 0.0;
            let mut count = 0;
            for (beams, seen) in [[0, 1], [1, 0]].into_iter().zip(seen) {
                let lab = to_laboratory(&point.momenta, point.xi, beams);
                for (p, q) in seen.iter().zip(&lab[2..]) {
                    let off = *p + *q * -1.0;
                    assert!(off.e().abs() + off.p3() < 1e-8, "{p} against {q}");
                }
                if (lab[0] + lab[1]).pz() > 0.0 {
                    count += 1;
                    let density = |n: usize| {
                        let pdg = channel.legs.pdg()[n];
                        toy(GROWTH, pdg, point.xi[n], MU_F[beams[n]])
                    };
                    want += density(0) * density(1);
                }
            }
            single += usize::from(count == 1);
            want *=
                coefficient * b / 36.0 * flux(point.sqrt_shat) * (2.0 * PI).powi(-2) * point.weight;
            assert!((got - want).abs() <= 1e-9 * want.abs(), "{got:e}, {want:e}");
        }
    }
    assert!(single > 20, "{single} points with one ordering");
}

// ---------------------------------------------------------------------------
// The rate of p p → Z

/// `∫ dy F_a(√τ e^y) F_b(√τ e^{−y})` for both beam orderings.
fn luminosity(a: i64, b: i64, tau: f64, mu_f: f64) -> f64 {
    let y_max = -0.5 * tau.ln();
    let f = |flavour, x| toy(GROWTH, flavour, x, mu_f);
    integrate(-y_max, y_max, |y| {
        let (x, z) = (tau.sqrt() * y.exp(), tau.sqrt() * (-y).exp());
        f(a, x) * f(b, z) + f(b, x) * f(a, z)
    })
}

/// The inclusive coefficient functions in units of `αs/2π`, folded with the luminosities
/// of one quark flavour: `(q q̄, q g + q̄ g)`. With `L = ln(M²/μF²)`,
///
/// ```text
/// ω_qq̄ = C_F { (2π²/3 − 8) δ(1−z) + 4(1+z²)[ln(1−z)/(1−z)]_+ − 2(1+z²)/(1−z) ln z
///              + 2 L [(1+z²)/(1−z)]_+ }
/// ω_qg = T_R { (z²+(1−z)²)[ln((1−z)²/z) + L] + 1/2 + 3z − 7z²/2 }
/// ```
///
/// (hep-ph/0501178 and hep-ph/0306192).
fn coefficient_functions(quark: i64, tau: f64, m: f64, mu_f: f64) -> (f64, f64) {
    let log = 2.0 * (m / mu_f).ln();
    let pair = |z: f64| luminosity(quark, -quark, tau / z, mu_f);
    let at_one = pair(1.0);
    let soft = |z: f64| 4.0 * (1.0 - z).ln() / (1.0 - z);
    let logarithm = integrate(tau, 1.0, |z| {
        soft(z) * ((1.0 + z * z) * pair(z) - 2.0 * at_one)
    }) - 2.0 * at_one * integrate(0.0, tau, soft);
    let hard = integrate(tau, 1.0, |z| {
        -2.0 * (1.0 + z * z) / (1.0 - z) * z.ln() * pair(z)
    });
    let qq = C_F
        * ((2.0 * PI * PI / 3.0 - 8.0) * at_one
            + logarithm
            + hard
            + 2.0 * log * regularised_splitting(tau, pair));
    let qg = integrate(tau, 1.0, |z| {
        let p = z * z + (1.0 - z) * (1.0 - z);
        let omega = p * (((1.0 - z) * (1.0 - z) / z).ln() + log) + 0.5 + 3.0 * z - 3.5 * z * z;
        let gluon = luminosity(quark, 21, tau / z, mu_f) + luminosity(-quark, 21, tau / z, mu_f);
        T_R * omega * gluon
    });
    (qq, qg)
}

/// `σ(p p → Z)` over its closed form, split by quark flavour and by initial state, five
/// seeds, at `μR = 45` and `μF = 130` GeV with unequal beams.
///
/// Catches a wrong finite constant, endpoint, colour or flux factor in any of the parts,
/// densities or logarithms at `μR` instead of `μF`, and a flavour or ordering missing:
/// everything the comparison with real densities can see, and the two scales apart.
/// Blind to what integrates to zero over the rapidity of the `Z`, to cuts, and to an
/// error shared by the parts and compensating between them within one initial state.
#[test]
fn z_production_matches_the_coefficient_functions() {
    check_z_production(DipoleCut::default());
}

/// The same closed forms with the dipoles restricted to `ṽ ≤ 0.1`, which moves rate
/// between the collinear and the real part.
///
/// Catches a cut that reaches only one of the two, and a wrong `α`-dependent term of
/// the initial–initial dipoles of either flavour change. Blind to every dipole with an
/// outgoing emitter or spectator.
#[test]
fn z_production_does_not_depend_on_the_dipole_cut() {
    check_z_production(DipoleCut::uniform(0.1).unwrap());
}

fn check_z_production(cut: DipoleCut) {
    let production = process("p p > z");
    let pdf = toy_pdf(GROWTH);
    let mu_f = 130.0;
    let card = card_without_parton_cuts();
    let mut integrand = ProtonNlo::new(
        &production,
        &pdf,
        BEAMS,
        renormalisation(MU_R),
        [mu_f; 2],
        &card,
    )
    .unwrap();
    integrand.set_dipole_cut(cut);
    let runs: Vec<NloCrossSection> = (1..6)
        .map(|seed| {
            let budget = Budget::Fixed {
                neval: 60_000,
                niter: 5,
            };
            integrand.integrate(budget, seed, &StopSignal::default())
        })
        .collect();
    let m = mass_of(23, production.evaluated());
    let tau = (m / BEAMS.sqrt_s()).powi(2);
    let mut scratch = PointScratch::default();
    let bound = production.bind(renormalisation(MU_R)).unwrap();
    let coupling = renormalisation(MU_R).alpha_s() / (2.0 * PI);
    for born in &bound.born {
        let quark = born.subprocess().legs().pdg()[0].abs();
        let half = 0.5 * m;
        let momenta = [
            Momentum::new(half, 0.0, 0.0, half),
            Momentum::new(half, 0.0, 0.0, -half),
            Momentum::new(m, 0.0, 0.0, 0.0),
        ];
        // σ̂ = 2π δ(ŝ − M²) B/(36 · 2M²).
        let b = born.point(&momenta, &mut scratch).born;
        let unit = 2.0 * PI * b / 36.0 / (2.0 * m.powi(4)) * crate::phasespace::GEV2_TO_PB;
        let (qq, qg) = coefficient_functions(quark, tau, m, mu_f);
        let of = |l: &Legs| l.pdg()[..2].iter().any(|p| p.abs() == quark);
        let gluon = |l: &Legs| l.pdg()[..2].contains(&21);
        let lo = |r: &NloCrossSection| {
            let terms = r.terms.iter();
            Estimate::sum(
                terms
                    .filter(|t| t.part == Part::Born && of(&t.subprocess))
                    .map(|t| t.sigma),
            )
        };
        let quarks = |r: &NloCrossSection| r.correction_of(|l| of(l) && !gluon(l));
        let gluons = |r: &NloCrossSection| r.correction_of(|l| of(l) && gluon(l));
        type Read<'a> = &'a dyn Fn(&NloCrossSection) -> Estimate;
        let readings: [(&str, Read, f64, f64); 3] = [
            ("LO", &lo, luminosity(quark, -quark, tau, mu_f), 2e-3),
            ("qq", &quarks, coupling * qq, 1e-2),
            ("qg", &gluons, coupling * qg, 2e-2),
        ];
        for (name, read, want, at_most) in readings {
            let want = want * unit;
            let sweep = Sweep::of(&runs.iter().map(read).collect::<Vec<_>>());
            let (pull, chi2) = (sweep.pull(want), sweep.chi2_per_dof());
            println!(
                "{quark} {name}: {:.6} ± {:.6} against {want:.6}, relative {:+.1e}, pull \
                 {pull:+.2}, chi2/dof {chi2:.2}",
                sweep.mean,
                sweep.quoted,
                sweep.mean / want - 1.0
            );
            assert!(
                sweep.quoted < at_most * want.abs(),
                "{quark}, {name}: error {} of {want}",
                sweep.quoted
            );
            assert!(pull.abs() < 4.0, "{quark}, {name}: off by {pull} σ");
            assert!(
                (0.02..5.0).contains(&chi2),
                "{quark}, {name}: seed χ²/dof {chi2}"
            );
        }
    }
}

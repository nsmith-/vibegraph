//! Oracles for the Born draw.
//!
//! * **The volume** of the phase space of a lepton pair in a mass window with zero, one
//!   and two partons, against its closed form in `ŝ` and the pair's mass.
//! * **Coverage below the shaping scale**, against a quadrature with one parton and flat
//!   phase space with two.
//! * **Born cross sections with a jet cut**, against the leading-order integrand.
//! * **Each channel's draw against its density**, factor by factor.

use std::cell::RefCell;

use thread_local::ThreadLocal;

use super::*;
use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::{initial_spin_color_average, outgoing_symmetry_factor, VEGAS_ALPHA_MAPPED};
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude, ScratchSpace};
use crate::pdf::grid::SubGrid;
use crate::pdf::PdfMember;
use crate::phasespace::rambo::rambo;
use crate::phasespace::rng::SubStream;
use crate::phasespace::GEV2_TO_PB;
use crate::proton::{derive_flavor_groups, ProtonBeams, ProtonIntegrand};
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::unweight::ChannelIntegrand;
use crate::vegas::{IterationCombination, VegasConfig};

const SQRT_S: f64 = 13000.0;
const S: f64 = SQRT_S * SQRT_S;
const SCALE: f64 = 20.0;
const WINDOW: [f64; 2] = [60.0, 120.0];

/// One subprocess with its diagrams.
struct Process {
    set: DiagramSet,
    legs: Legs,
    evaluated: EvaluatedModel,
}

impl Process {
    fn new(line: &str, incoming: &[i64], outgoing: &[i64]) -> Self {
        let model = sm_model(SMRestrict::Default);
        let options = ParsingOptions::default();
        let card = parse_proc_card(&format!("generate {line}"), &options).unwrap();
        let mut sets = generate_from_proc_card(&card, &model).unwrap();
        assert_eq!(sets.len(), 1, "{line}");
        Self {
            set: sets.pop().unwrap(),
            legs: Legs::new(incoming, outgoing),
            evaluated: EvaluatedModel::from_model(model),
        }
    }

    /// `u ū → e+ e−` with `gluons` gluons.
    fn pair_and_gluons(gluons: usize) -> Self {
        let line = format!("u u~ > e+ e-{}", " g".repeat(gluons));
        let outgoing = [vec![-11, 11], vec![21; gluons]].concat();
        Self::new(&line, &[2, -2], &outgoing)
    }

    fn draw(&self, window: [f64; 2]) -> BornDraw {
        self.try_draw(window)
            .unwrap_or_else(|e| panic!("{}: {e}", self.legs))
    }

    fn try_draw(&self, window: [f64; 2]) -> Result<BornDraw, BornDrawError> {
        BornDraw::new(
            &self.set,
            &self.legs,
            &self.evaluated,
            SQRT_S,
            window,
            SCALE,
        )
    }
}

/// A plain Monte Carlo estimate.
#[derive(Clone, Copy, Debug)]
struct Flat {
    mean: f64,
    error: f64,
}

impl Flat {
    fn of(values: impl Iterator<Item = f64>) -> Self {
        let (mut n, mut sum, mut squares) = (0.0, 0.0, 0.0);
        for value in values {
            n += 1.0;
            sum += value;
            squares += value * value;
        }
        let mean = sum / n;
        let error = ((squares / n - mean * mean) / n).sqrt();
        Self { mean, error }
    }

    /// The standard deviation of one point's value relative to the mean.
    fn spread(&self, points: usize) -> f64 {
        self.error / self.mean * (points as f64).sqrt()
    }
}

/// The integral of `f` from `points` uniform points, the channels taking turns.
fn flat(draw: &BornDraw, seed: u64, points: usize, f: impl Fn(&BornConfiguration) -> f64) -> Flat {
    let channels = draw.channel_count();
    let mut stream = SubStream::from_stream(seed, 1);
    Flat::of((0..points / channels * channels).map(|i| {
        let point = draw.draw(i % channels, &stream.uniforms::<f64>(draw.ndim()));
        if point.weight == 0.0 {
            return 0.0;
        }
        channels as f64 * point.weight * f(&point.configuration)
    }))
}

/// The unweighted mean over seeds, with the larger of the error the seeds state and the
/// one their scatter shows.
struct Seeds {
    mean: f64,
    error: f64,
    chi2_per_dof: f64,
}

impl Seeds {
    fn of(estimates: &[(f64, f64)]) -> Self {
        let n = estimates.len() as f64;
        assert!(n >= 5.0);
        let mean = estimates.iter().map(|e| e.0).sum::<f64>() / n;
        let stated = estimates.iter().map(|e| e.1 * e.1).sum::<f64>().sqrt() / n;
        let squares: f64 = estimates.iter().map(|e| (e.0 - mean).powi(2)).sum();
        let chi2: f64 = estimates.iter().map(|e| ((e.0 - mean) / e.1).powi(2)).sum();
        Self {
            mean,
            error: stated.max((squares / (n - 1.0) / n).sqrt()),
            chi2_per_dof: chi2 / (n - 1.0),
        }
    }

    #[track_caller]
    fn agree(&self, want: f64, want_error: f64, tolerance: f64, what: &str) {
        let error = self.error.hypot(want_error);
        let pull = (self.mean - want) / error;
        eprintln!(
            "{what}: {:.6e} ± {:.1e} (χ²/dof {:.2}) against {want:.6e} ± {want_error:.1e}, \
             pull {pull:.2}",
            self.mean, self.error, self.chi2_per_dof
        );
        assert!(error < tolerance * want.abs(), "{what}: too imprecise");
        assert!(pull.abs() < 4.0, "{what}: pull {pull}");
        assert!(self.chi2_per_dof < 5.0, "{what}: seeds disagree");
    }
}

/// Midpoint rule.
fn midpoint(low: f64, high: f64, n: usize, f: impl Fn(f64) -> f64) -> f64 {
    let h = (high - low) / n as f64;
    (0..n).map(|i| f(low + (i as f64 + 0.5) * h)).sum::<f64>() * h
}

fn transverse(p: &Momentum) -> f64 {
    p.px().hypot(p.py())
}

/// Of the partons, which follow the lepton pair.
fn partons(at: &BornConfiguration) -> &[Momentum] {
    &at.momenta[4..]
}

/// A configuration with these partons, recoiling against a lepton pair of mass `mass`
/// that decays along `direction` in its own frame.
fn beside(partons: &[[f64; 3]], mass: f64, direction: [f64; 3], y: f64) -> BornConfiguration {
    let massless = |[x, y, z]: [f64; 3]| Momentum::new((x * x + y * y + z * z).sqrt(), x, y, z);
    let partons: Vec<Momentum> = partons.iter().copied().map(massless).collect();
    let recoil = [1, 2, 3].map(|i| {
        -partons
            .iter()
            .map(|p| [p.e(), p.px(), p.py(), p.pz()][i])
            .sum::<f64>()
    });
    let square: f64 = recoil.iter().map(|k| k * k).sum();
    let energy = (mass * mass + square).sqrt();
    let norm = direction.iter().map(|k| k * k).sum::<f64>().sqrt();
    let half = direction.map(|k| 0.5 * mass * k / norm);
    let along: f64 = (0..3).map(|i| recoil[i] * half[i]).sum::<f64>() / mass;
    let lepton = |sign: f64| {
        let shift = (0.5 * mass + sign * along * mass / (energy + mass)) / mass;
        massless([0, 1, 2].map(|i| sign * half[i] + recoil[i] * shift))
    };
    let sqrt_shat = energy + partons.iter().map(|p| p.e()).sum::<f64>();
    let half = 0.5 * sqrt_shat;
    let mut momenta = vec![
        Momentum::new(half, 0.0, 0.0, half),
        Momentum::new(half, 0.0, 0.0, -half),
        lepton(1.0),
        lepton(-1.0),
    ];
    momenta.extend(partons);
    BornConfiguration {
        x: [y, -y].map(|y| sqrt_shat / SQRT_S * y.exp()),
        sqrt_shat,
        momenta,
    }
}

// ---------------------------------------------------------------------------
// Normalisation

/// `∫ dx₀ dx₁ dΦ_n` with `√ŝ < 250 GeV` and the pair's mass in its window, against
///
/// ```text
/// (2π)^{4−3n} ∫ dτ (−ln τ) ∫ dm² R₂ R(ŝ, m²),   R₂ = π/2,
/// R(ŝ, m²) = δ(ŝ − m²),  (π/2)(1 − m²/ŝ),  (π²/8ŝ)(ŝ² − m⁴ + 2m²ŝ ln(m²/ŝ))
/// ```
///
/// for zero, one and two gluons, over five seeds, and once more with uneven shares.
///
/// Catches a wrong Jacobian or power of `2π`, the `1/(x₀x₁)` of the shared outer map left
/// in, a channel left out of the combined density, a share left out of a weight, and a
/// hole of a percent in the support. Blind to a smaller hole, which the coverage tests
/// look for.
#[test]
fn the_draw_integrates_to_the_phase_space_volume() {
    const TOP: f64 = 250.0;
    let r2 = 0.5 * PI;
    let masses = WINDOW.map(|m| m * m);
    let rest = |gluons: usize, shat: f64, m2: f64| match gluons {
        1 => r2 * (1.0 - m2 / shat),
        _ => PI * PI / (8.0 * shat) * (shat * shat - m2 * m2 + 2.0 * m2 * shat * (m2 / shat).ln()),
    };
    for gluons in 0..3 {
        let inner = |m2: f64| {
            if gluons == 0 {
                return -(m2 / S).ln() / S;
            }
            midpoint(m2, TOP * TOP, 400, |shat| {
                -(shat / S).ln() / S * rest(gluons, shat, m2)
            })
        };
        let volume = (2.0 * PI).powi(4 - 3 * (2 + gluons as i32))
            * r2
            * midpoint(masses[0], masses[1], 400, inner);
        let mut draw = Process::pair_and_gluons(gluons).draw(WINDOW);
        assert_eq!(draw.ndim(), 4 + 3 * gluons);
        let check = |draw: &BornDraw, what: &str| {
            let runs: Vec<(f64, f64)> = (0..5)
                .map(|seed| {
                    let inside = |at: &BornConfiguration| f64::from(at.sqrt_shat < TOP);
                    let run = flat(draw, seed, 400_000, inside);
                    (run.mean, run.error)
                })
                .collect();
            Seeds::of(&runs).agree(volume, 0.0, 1e-2, &format!("{gluons} gluons, {what}"));
        };
        check(&draw, "equal shares");
        let n = draw.channel_count();
        let total = (n * (n + 1) / 2) as f64;
        draw.set_shares((1..=n).map(|k| k as f64 / total).collect());
        check(&draw, "uneven shares");
    }
}

/// A boson on its mass shell: `dx₀ dx₁ dΦ₁ = dy 2π/s` at fixed `τ`, the same at every
/// point, and with a gluon `∫ dτ (−ln τ) (2π)^{−2} (π/2)(1 − M²/ŝ)`.
///
/// Catches a wrong mass shell factor, and a window applied to a mass that is not drawn.
#[test]
fn a_boson_is_drawn_on_its_mass_shell() {
    let alone = Process::new("u d~ > w+", &[2, -1], &[24]);
    let mass = particle_and_mass(24, &alone.evaluated).unwrap().1;
    let tau = mass * mass / S;
    let draw = alone.draw([0.0, f64::INFINITY]);
    assert_eq!((draw.channel_count(), draw.ndim()), (1, 2));
    for y in [0.01, 0.4, 0.9] {
        let point = draw.draw(0, &[0.3, y]);
        let [a, b] = point.configuration.x;
        assert!((a * b / tau - 1.0).abs() < 1e-12);
        let want = 2.0 * PI / S * -tau.ln();
        assert!((point.weight / want - 1.0).abs() < 1e-12);
    }
    let draw = Process::new("u d~ > w+ g", &[2, -1], &[24, 21]).draw([0.0, f64::INFINITY]);
    let volume = midpoint(mass * mass, 250.0 * 250.0, 4000, |shat| {
        -(shat / S).ln() / S * (1.0 - mass * mass / shat) / (8.0 * PI)
    });
    let runs: Vec<(f64, f64)> = (0..5)
        .map(|seed| {
            let run = flat(&draw, seed, 200_000, |at| f64::from(at.sqrt_shat < 250.0));
            (run.mean, run.error)
        })
        .collect();
    Seeds::of(&runs).agree(volume, 0.0, 6e-3, "w+ g");
}

// ---------------------------------------------------------------------------
// Coverage

/// `∫ dx₀ dx₁ dΦ₃ 1/pT²` over gluons with `p < pT < 2p` and a pseudorapidity above 2 in
/// the partonic frame, against a quadrature, for `p` from the shaping scale down to a
/// fortieth of it.
///
/// Catches a draw that stops at the scale, whose integral is zero, or one whose variance
/// diverges there: the relative standard deviation of a point's value has to stay below
/// 1.5 times what was measured, which grows as `1/p` once `p` is below the pole of the
/// transfer's map.
#[test]
fn a_gluon_below_the_scale_is_covered_with_finite_variance() {
    let draw = Process::pair_and_gluons(1).draw(WINDOW);
    let forward = 2.0f64.tanh();
    for (p, points, bound) in [
        (20.0, 300_000, 37.0),
        (10.0, 300_000, 15.0),
        (5.0, 300_000, 12.0),
        (2.0, 300_000, 15.0),
        (1.0, 300_000, 22.0),
        (0.5, 1_000_000, 36.0),
    ] {
        // At gluon energy E, ∫ dcosθ/(E sinθ)² over the band, both hemispheres.
        let band = |energy: f64| {
            let cosine = |pt: f64| (1.0 - (pt / energy).powi(2)).max(0.0).sqrt();
            let [from, to] = [cosine(2.0 * p).max(forward), cosine(p)];
            if to <= from {
                return 0.0;
            }
            2.0 * (to.atanh() - from.atanh()) / (energy * energy)
        };
        let inner = |mass: f64| {
            let top = (250.0 * 250.0 - mass * mass) / 500.0;
            midpoint(p.ln(), top.ln(), 4000, |log| {
                let energy = log.exp();
                let recoil = energy.hypot(mass);
                let shat = (energy + recoil).powi(2);
                let dshat = 2.0 * shat / recoil * energy;
                let r2 = 0.5 * PI * (1.0 - mass * mass / shat);
                dshat * -(shat / S).ln() / S * r2 * 0.5 * band(energy)
            }) * 2.0
                * mass
        };
        let want = (2.0 * PI).powi(-5) * 0.5 * PI * midpoint(WINDOW[0], WINDOW[1], 100, inner);
        let mut spread = 0.0f64;
        let runs: Vec<(f64, f64)> = (0..5)
            .map(|seed| {
                let run = flat(&draw, seed, points, |at| {
                    let gluon = &partons(at)[0];
                    let pt = transverse(gluon);
                    let inside = p < pt
                        && pt < 2.0 * p
                        && gluon.pz().abs() > forward * gluon.e()
                        && at.sqrt_shat < 250.0;
                    if inside {
                        1.0 / (pt * pt)
                    } else {
                        0.0
                    }
                });
                spread += run.spread(points) / 5.0;
                (run.mean, run.error)
            })
            .collect();
        eprintln!("p = {p}: spread {spread:.1}");
        Seeds::of(&runs).agree(want, 0.0, 4e-2, &format!("{p} < pT < {}", 2.0 * p));
        assert!(spread < bound, "{p}: {spread}");
    }
}

/// The volume of two gluons that both have `4 < pT < 8 GeV`, a fifth of the shaping
/// scale, at `√ŝ < 160 GeV`, against flat phase space.
///
/// Catches a hole below the scale in the chains of two emissions and in a final-state
/// splitting. Blind to a hole much smaller than the region.
#[test]
fn two_gluons_below_the_scale_are_covered() {
    let inside = |gluons: &[Momentum]| {
        let soft = |p: &Momentum| (4.0..8.0).contains(&transverse(p));
        gluons.iter().all(soft)
    };
    let top = 160.0f64;
    let [low, high] = [WINDOW[0] * WINDOW[0] / S, top * top / S];
    let mut stream = SubStream::from_stream(77, 3);
    let reference = Flat::of((0..3_000_000).map(|_| {
        let u: Vec<f64> = stream.uniforms(17);
        let tau = low + (high - low) * u[16];
        let point = rambo((tau * S).sqrt(), &[0.0; 4], &u[..16]);
        let p = &point.momenta;
        let m2 = Momentum::new(
            p[0].e() + p[1].e(),
            p[0].px() + p[1].px(),
            p[0].py() + p[1].py(),
            p[0].pz() + p[1].pz(),
        )
        .m2();
        if inside(&p[2..]) && m2 > WINDOW[0].powi(2) && m2 < WINDOW[1].powi(2) {
            (high - low) * -tau.ln() * point.weight * (2.0 * PI).powi(-8)
        } else {
            0.0
        }
    }));
    let draw = Process::pair_and_gluons(2).draw(WINDOW);
    let runs: Vec<(f64, f64)> = (0..5)
        .map(|seed| {
            let run = flat(&draw, seed, 400_000, |at| {
                f64::from(at.sqrt_shat < top && inside(partons(at)))
            });
            (run.mean, run.error)
        })
        .collect();
    let what = "two gluons below the scale";
    Seeds::of(&runs).agree(reference.mean, reference.error, 4e-2, what);
}

/// Configurations assembled by hand with gluons soft, collinear to a beam, collinear to
/// each other and hard, down to `10⁻³ GeV` and `10⁻⁴ rad`, and rapidities near the edge:
/// every one has a positive and finite density; a pair outside the window has none.
///
/// Catches a support that ends above any of these limits, and a density that is not a
/// number there.
#[test]
fn the_density_is_positive_and_finite_in_every_corner() {
    let one = Process::pair_and_gluons(1).draw(WINDOW);
    let two = Process::pair_and_gluons(2).draw(WINDOW);
    let gluons = [
        [30.0, 40.0, 10.0],
        [400.0, 0.0, 900.0],
        [1e-3, 0.0, 0.0],
        [1e-3, 0.0, 10.0],
        [0.0, -1e-3, -10.0],
        [0.01, 0.0, 300.0],
        [30.0, 40.0, 10.003],
        [3e-4, 4e-4, 1e-4],
    ];
    for direction in [[0.0, 0.0, 1.0], [1.0, 0.3, -0.2]] {
        for (n, &first) in gluons.iter().enumerate() {
            for y in [0.0, -1.7] {
                let positive = |draw: &BornDraw, partons: &[[f64; 3]]| {
                    for mass in [60.001, 91.0, 119.9] {
                        let at = beside(partons, mass, direction, y);
                        let density = draw.density(&at);
                        assert!(
                            density > 0.0 && density.is_finite(),
                            "{partons:?}, {mass}: {density}"
                        );
                    }
                    for mass in [59.9, 120.1] {
                        let at = beside(partons, mass, direction, y);
                        assert_eq!(draw.density(&at), 0.0, "{partons:?}, {mass}");
                    }
                };
                positive(&one, &[first]);
                for &second in &gluons[n + 1..] {
                    positive(&two, &[first, second]);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Draw against density

/// In every channel: the Jacobian its walk accumulates is the inverse of the density
/// recomputed from the momenta; the derivative of the energy map is the inverse of its
/// density; the weight is the channel's share over the combined density, which is the
/// average of the channels'; and leg 0 runs along `+z` and momentum is conserved.
///
/// Catches a channel weighted with another map than it draws with, in the energy or in
/// the final state, and a density with a factor its draw does not have. Blind to an
/// error common to a channel's walk and its density, which the volume sees.
#[test]
fn every_channel_draws_what_its_density_says() {
    let processes = [
        Process::pair_and_gluons(0),
        Process::pair_and_gluons(1),
        Process::pair_and_gluons(2),
        Process::new("g u > e+ e- u", &[21, 2], &[-11, 11, 2]),
        Process::new("g g > e+ e- u u~", &[21, 21], &[-11, 11, 2, -2]),
    ];
    let mut stream = SubStream::from_stream(5, 2);
    for process in &processes {
        for window in [WINDOW, [50.0, f64::INFINITY]] {
            let mut draw = process.draw(window);
            let n = draw.channel_count();
            let total = (n * (n + 1) / 2) as f64;
            draw.set_shares((1..=n).map(|k| k as f64 / total).collect());
            for channel in 0..n {
                assert_eq!(draw.roles(channel).len(), draw.ndim());
                for _ in 0..200 {
                    let u: Vec<f64> = stream.uniforms(draw.ndim());
                    let point = draw.draw(channel, &u);
                    let at = &point.configuration;
                    assert!(at.momenta[0].pz() > 0.0 && at.momenta[1].pz() < 0.0);
                    let [a, b] = at.x;
                    let shat = at.sqrt_shat.powi(2);
                    assert!((a * b * S / shat - 1.0).abs() < 1e-12);
                    let sum = at.momenta[2..].iter().fold([0.0; 4], |sum, p| {
                        [
                            sum[0] + p.e(),
                            sum[1] + p.px(),
                            sum[2] + p.py(),
                            sum[3] + p.pz(),
                        ]
                    });
                    assert!((sum[0] / at.sqrt_shat - 1.0).abs() < 1e-7);
                    // A pair of gluons of small mass is boosted at some loss of precision.
                    assert!(sum[1..].iter().all(|k| k.abs() < 1e-7 * at.sqrt_shat));
                    if point.weight == 0.0 {
                        continue;
                    }

                    let tau = |u: f64| match &draw.energy {
                        EnergyMap::Resonant(mixture) => mixture.draw(u).0,
                        EnergyMap::Shaped(shaped) => shaped.draw(u),
                        EnergyMap::Fixed(_) => unreachable!("two leptons"),
                    };
                    let h = 1e-6;
                    let slopes = [
                        (tau(u[0] + h) - tau(u[0])) / h,
                        (tau(u[0]) - tau((u[0] - h).max(0.0))) / h.min(u[0]),
                    ];
                    // The components of the energy map meet at a kink.
                    if (slopes[0] / slopes[1] - 1.0).abs() > 1e-2 {
                        continue;
                    }
                    let walked = draw.final_state.channels()[channel]
                        .sample_at(at.sqrt_shat, &u[OUTER_NDIM..])
                        .weight;
                    let y_range = -(a * b).ln();
                    let own = draw.channel_densities(at);
                    // The energy's own components overlap, so the slope of one of them
                    // bounds the combined density from below.
                    let energy = draw.outer_density(at).unwrap() * y_range * draw.two_pi_powers;
                    let ratio = own[channel] * walked * y_range * draw.two_pi_powers / energy;
                    assert!((ratio - 1.0).abs() < 1e-5, "{}: {ratio}", process.legs);
                    let share = energy * 0.5 * (slopes[0] + slopes[1]);
                    assert!(share > 1.0 - 1e-2, "{}: {share}", process.legs);

                    let combined: f64 = draw.shares().iter().zip(&own).map(|(a, g)| a * g).sum();
                    assert!((draw.density(at) / combined - 1.0).abs() < 1e-12);
                    let share = point.weight * combined;
                    assert!((share / draw.shares()[channel] - 1.0).abs() < 1e-12);
                }
            }
        }
    }
}

/// The energy maps' densities integrate to one, and to the fraction of the draws below
/// any energy.
///
/// Catches a density normalised over another range than its draw, or a component mapped
/// from the wrong part of the unit interval.
#[test]
fn the_energy_density_is_the_derivative_of_its_draw() {
    let shaped = |low: f64, high: f64, knee| ShapedTau { low, high, knee };
    for map in [
        shaped(1e-5, 1.0, None),
        shaped(1e-5, 1.0, Some(3e-5)),
        shaped(1e-5, 2e-4, Some(1.5e-4)),
    ] {
        let below = |tau: f64| {
            const N: usize = 200_000;
            (0..N)
                .filter(|&i| map.draw((i as f64 + 0.5) / N as f64) < tau)
                .count() as f64
                / N as f64
        };
        let integral = |to: f64| {
            let piece =
                |a: f64, b: f64| midpoint(a.ln(), b.ln(), 4000, |l| l.exp() * map.density(l.exp()));
            match map.knee {
                Some(knee) if to > knee => piece(map.low, knee) + piece(knee, to),
                _ => piece(map.low, to),
            }
        };
        assert!((integral(map.high) - 1.0).abs() < 1e-5);
        for fraction in [0.1, 0.3, 0.6, 0.95] {
            let tau = map.low * (map.high / map.low).powf(fraction);
            let (got, want) = (below(tau), integral(tau));
            assert!(
                (got - want).abs() < 2e-5,
                "{fraction}: {got} against {want}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Born cross sections

/// Densities of the shapes a proton has.
fn toy_pdf() -> PdfMember {
    let flavors = vec![-2, 2, 21];
    let x: Vec<f64> = (0..200)
        .map(|i| 1e-7f64.powf(1.0 - f64::from(i) / 199.0))
        .collect();
    let mut xf = Vec::new();
    for &x in &x {
        for _ in 0..2 {
            for (size, rise, fall) in [(0.25, -0.2, 7), (0.9, -0.1, 3), (1.7, -0.25, 5)] {
                xf.push(size * x.powf(rise) * (1.0 - x).powi(fall));
            }
        }
    }
    PdfMember::from_subgrids(vec![SubGrid {
        x,
        q2: vec![1.0, 1e8],
        flavors,
        xf,
    }])
}

/// A function of the Born configuration, sampled through its draw.
struct Sampled<'a, F> {
    draw: &'a BornDraw,
    f: F,
}

impl<F: Fn(&BornConfiguration) -> f64 + Sync> ChannelIntegrand for Sampled<'_, F> {
    fn channel_count(&self) -> usize {
        self.draw.channel_count()
    }

    fn channel_grid_ndim(&self, _: usize) -> usize {
        self.draw.ndim()
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.draw.roles(channel)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let point = self.draw.draw(channel, u);
        if point.weight == 0.0 {
            return 0.0;
        }
        point.weight * (self.f)(&point.configuration)
    }
}

/// The Born cross section with `pT > 20 GeV`, `|η| < 5` and `ΔR > 0.4` for the partons
/// and `m(e+ e−) > 50 GeV`, against the leading-order integrand, whose maps are built
/// from those cuts: five seeds of each at the same number of points, as unweighted means.
///
/// Catches what the volume cannot: a density that does not follow the Born where it is
/// large. The relative error per point may be 1.6 times the leading-order integrand's.
/// Blind to an error in the matrix element or the densities, which both sides share, and
/// to an exchange of the incoming legs, which a symmetric rapidity range hides.
#[test]
fn born_cross_sections_are_the_leading_order_ones() {
    const NEVAL: usize = 40_000;
    const NITER: usize = 8;
    const MU_F: f64 = 91.188;
    let pdf = toy_pdf();
    let card = RunCard::parse(
        "6500 = ebeam1\n6500 = ebeam2\n20 = ptj\n5 = etaj\n0.4 = drjj\n0 = ptl\n-1 = etal\n\
         0 = drll\n0 = drjl\n50 = mmll\n",
    )
    .unwrap();
    let cuts = |at: &BornConfiguration| {
        let boost = 0.5 * (at.x[0] / at.x[1]).ln();
        let eta = |p: &Momentum| (p.pz() / transverse(p)).asinh() + boost;
        let separate = match partons(at) {
            [a, b] => {
                let cosine = (a.px() * b.px() + a.py() * b.py()) / (transverse(a) * transverse(b));
                cosine.clamp(-1.0, 1.0).acos().hypot(eta(a) - eta(b)) > 0.4
            }
            _ => true,
        };
        separate
            && partons(at)
                .iter()
                .all(|p| transverse(p) > 20.0 && eta(p).abs() < 5.0)
    };
    for (line, incoming, outgoing) in [
        ("u u~ > e+ e- g", [2, -2], &[-11, 11, 21][..]),
        ("g u > e+ e- u", [21, 2], &[-11, 11, 2]),
        ("g g > e+ e- u u~", [21, 21], &[-11, 11, 2, -2]),
    ] {
        let process = Process::new(line, &incoming, outgoing);
        let evaluated = &process.evaluated;
        let model = evaluated.model();
        let groups =
            derive_flavor_groups(vec![process.set.clone()], model, evaluated, &card).unwrap();
        let amplitudes: Vec<_> = (groups.groups().iter())
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), evaluated))
            .collect();
        let beams = ProtonBeams::equal(SQRT_S);
        let mut leading =
            ProtonIntegrand::new(&groups, &amplitudes, evaluated, &pdf, beams, MU_F).unwrap();
        leading.adapt_alphas(1, 20_000, 5, 0.5);
        let want: Vec<(f64, f64)> = (0..5)
            .map(|seed| leading.integrate(NEVAL, NITER, seed))
            .collect();

        let draw = process.draw([50.0, f64::INFINITY]);
        let evaluator = AmplitudeEvaluator::compile(&process.set, model).unwrap();
        let amplitude = BoundAmplitude::<f64>::bind(&evaluator, evaluated);
        let average = initial_spin_color_average(&evaluator, model, evaluated)
            * outgoing_symmetry_factor(&evaluator);
        let scratch: ThreadLocal<RefCell<ScratchSpace<f64>>> = ThreadLocal::new();
        let born = Sampled {
            draw: &draw,
            f: |at: &BornConfiguration| {
                if !cuts(at) {
                    return 0.0;
                }
                let density = |leg: usize| {
                    pdf.xfx_q2(incoming[leg] as i32, at.x[leg], MU_F * MU_F) / at.x[leg]
                };
                let scratch = &mut *scratch.get_or_default().borrow_mut();
                let flux = 1.0 / (2.0 * at.sqrt_shat * at.sqrt_shat);
                amplitude.eval_m2(&at.momenta, scratch)
                    * (average * flux * density(0) * density(1) * GEV2_TO_PB)
            },
        };
        let channels = draw.channel_count();
        let got: Vec<(f64, f64)> = (0..5)
            .map(|seed| {
                let total = integrate_channels(
                    &born,
                    &vec![1.0 / channels as f64; channels],
                    &VegasConfig::new(VEGAS_ALPHA_MAPPED),
                    IterationCombination::default(),
                    Budget::Fixed {
                        neval: NEVAL,
                        niter: NITER,
                    },
                    BlockAllocation::Neyman,
                    seed,
                    &StopSignal::default(),
                )
                .1;
                (total.integral, total.std_dev)
            })
            .collect();
        let per_seed = |runs: &[(f64, f64)]| runs.iter().map(|r| r.1 / r.0).sum::<f64>() / 5.0;
        let ratio = per_seed(&got) / per_seed(&want);
        eprintln!(
            "{line}: relative error of a seed {:.2e}, {ratio:.2} of the leading-order one",
            per_seed(&got)
        );
        let want = Seeds::of(&want);
        Seeds::of(&got).agree(want.mean, want.error, 1e-2, line);
        assert!(ratio < 1.6, "{line}: {ratio}");
    }
}

// ---------------------------------------------------------------------------
// Refusals

/// Catches a process drawn although its mass is unbounded below or cannot be reached,
/// or a massive parton drawn as a massless one's Born.
#[test]
fn what_cannot_be_drawn_is_refused() {
    let infinite = f64::INFINITY;
    let refused = |process: &Process, window| match process.try_draw(window) {
        Ok(_) => panic!("{} was accepted", process.legs),
        Err(e) => e,
    };
    let pair = Process::pair_and_gluons(1);
    let error = refused(&pair, [0.0, infinite]);
    assert!(matches!(error, BornDrawError::NoMassFloor(_)), "{error}");
    for window in [[80.0, 70.0], [80.0, 80.0], [2.0 * SQRT_S, infinite]] {
        let error = refused(&pair, window);
        assert!(
            matches!(error, BornDrawError::EmptyWindow { .. }),
            "{error}"
        );
    }
    let jets = Process::new("u u~ > g g", &[2, -2], &[21, 21]);
    let error = refused(&jets, [50.0, infinite]);
    assert!(matches!(error, BornDrawError::NoMassFloor(_)), "{error}");
    let boson = Process::new("u d~ > w+ g", &[2, -1], &[24, 21]);
    for window in [[90.0, infinite], [10.0, 70.0]] {
        let error = refused(&boson, window);
        assert!(
            matches!(error, BornDrawError::EmptyWindow { .. }),
            "{error}"
        );
    }
    let top = Process::new("g g > z t t~", &[21, 21], &[23, 6, -6]);
    let error = refused(&top, [0.0, infinite]);
    assert!(
        matches!(error, BornDrawError::MassiveParton { leg: 3, .. }),
        "{error}"
    );
}

//! Oracles for the merged cross section, with toy densities and no virtual.
//!
//! * **Single points** against the unmerged point's contributions, with the scales, the
//!   factors, the first-order term and the cuts put on them here.
//! * **The order of what the factors change**, from the same points at couplings that
//!   shrink by four.
//! * **Several multiplicities** against each of them alone.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::sample::{Multiplicities, MultiplicitiesError};
use super::scales::Kinematics;
use super::weights::{Clustered, HalfTransverseMass, Merging, MergingSettings, Reweighting, Role};
use crate::coupling::alphas::{NLoop, RunningAlphaS};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::born_draw::BornDraw;
use crate::nlo::fks::integrand::{Beams, FksIntegrand, SectorChoice, Settings, Weighted, SHARES};
use crate::nlo::fks::limits::Subtraction;
use crate::nlo::fks::point::{BornDrawn, FksProcess, FksScratch, SectorDrawn, Term};
use crate::nlo::fks::point_tests::{borns, Left};
use crate::nlo::integrand::observable::{ColourlessCuts, Observable};
use crate::nlo::integrand::proton::tests::{toy, toy_pdf};
use crate::nlo::subtraction::Legs;
use crate::pdf::PdfMember;
use crate::proton::ProtonBeams;
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;
use crate::unweight::ChannelIntegrand;

pub(super) type Momentum = LorentzVector<f64>;

pub(super) const BEAMS: ProtonBeams = ProtonBeams::new(700.0, 400.0);
pub(super) const GROWTH: f64 = 0.8;
pub(super) const WINDOW: [f64; 2] = [60.0, 120.0];

pub(super) fn fks(born: &Legs) -> FksProcess {
    let jets = born.pdg().len() as u32 - 4;
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let orders = BTreeMap::from([("QCD".into(), jets), ("QED".into(), 2)]);
    FksProcess::of_borns(
        &borns(jets),
        &|legs| legs == born,
        &orders,
        &evaluated,
        &Left,
    )
    .unwrap()
}

pub(super) fn merging(process: &FksProcess, ptj: f64, sudakov: bool) -> Merging {
    let settings = MergingSettings {
        ptj,
        maxjetflavor: 4,
        bwcutoff: 15.0,
        sudakov,
    };
    Merging::new(process, settings).unwrap()
}

/// `alpha_s_mz` in the two-loop running coupling, at which all orders of a merged weight
/// are consistent with each other.
pub(super) fn unmerged<'a>(
    process: &'a FksProcess,
    densities: &'a PdfMember,
    ptj: f64,
    alpha_s_mz: f64,
    sectors: SectorChoice,
) -> FksIntegrand<'a> {
    let settings = Settings {
        jet_pt: ptj,
        sectors,
        // For comparisons with points that are put together from the uniforms.
        beam_draw: false,
        ..Settings::default()
    };
    unmerged_with(process, densities, alpha_s_mz, settings)
}

pub(super) fn unmerged_with<'a>(
    process: &'a FksProcess,
    densities: &'a PdfMember,
    alpha_s_mz: f64,
    settings: Settings,
) -> FksIntegrand<'a> {
    let card = RunCard::parse(&format!(
        "0 = ptj\n-1 = etaj\n0 = drjj\n0 = draj\n0 = drjl\n{} = mmll\n{} = mmllmax\n\
         0 = ptl\n-1 = etal\n0 = drll\n",
        WINDOW[0], WINDOW[1]
    ))
    .unwrap();
    let coupling = RunningAlphaS::new(alpha_s_mz, NLoop::Two).unwrap();
    FksIntegrand::with_cuts(
        process,
        Beams::Protons {
            beams: BEAMS,
            densities,
        },
        Arc::new(HalfTransverseMass),
        Arc::new(move |q| coupling.eval(q)),
        settings,
        &|legs| {
            let cuts = ColourlessCuts::compile(&card, legs, process.evaluated())?;
            Ok(Arc::new(cuts) as Arc<dyn Observable>)
        },
    )
    .unwrap()
}

/// Every weight of merged points against the unmerged point's contribution: where the
/// configuration of its role passes the cut, its coefficients times the factor, the
/// coupling and the densities at the scales of that configuration; and for the integrated
/// terms `−α_s E₁ B` besides.
///
/// Catches the merging put on another point than the integrand's, a contribution cut or
/// scaled by the other configuration, a factor applied twice or on a value instead of
/// the logarithms' coefficients, densities at an unmerged scale, and an event dropped with
/// its Born. Where the factors are one and the cuts pass it states that a merged point is
/// the unmerged one. Blind to an error in what [`Merging`] returns, which the comparison
/// with the reference's calls sees.
#[test]
fn a_merged_point_is_the_unmerged_one_reweighted() {
    const PTJ: f64 = 10.0;
    const ALPHA_S: f64 = 0.118;
    let pdf = toy_pdf(GROWTH);
    let coupling = RunningAlphaS::new(ALPHA_S, NLoop::Two).unwrap();
    // Both configurations count, the Born's alone, the event's alone, none.
    let mut seen = [0; 4];
    let mut suppressed = 0;
    for legs in [
        Legs::new(&[2, -2], &[11, -11]),
        Legs::new(&[2, -2], &[11, -11, 21]),
        Legs::new(&[21, 2], &[2, 11, -11]),
    ] {
        let process = fks(&legs);
        let rules = merging(&process, PTJ, true);
        let integrand = unmerged(&process, &pdf, PTJ, ALPHA_S, SectorChoice::Draw)
            .merged(Arc::new(rules.clone()));
        let born = &process.borns()[0];
        let sectors = born.sectors();
        let set = born.correlated().diagrams();
        let sqrt_s = BEAMS.sqrt_s();
        let draw = BornDraw::new(set, &legs, process.evaluated(), sqrt_s, WINDOW, PTJ).unwrap();
        let reweighted = |at: &Clustered| -> Option<Reweighting> {
            let found = rules.reweighting(at, &move |q| coupling.eval(q)).unwrap();
            at.cut.passes.then_some(found)
        };
        let mut rng = ChaCha8Rng::seed_from_u64(23);
        let ndim = integrand.channel_grid_ndim(0);
        for _ in 0..6000 {
            let u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
            let channel = rng.random_range(0..integrand.channel_count());
            let mut got = integrand.weighted(channel, &u);
            let drawn = draw.draw(channel, &u);
            if drawn.weight == 0.0 {
                assert!(got.is_empty());
                continue;
            }
            let at = &drawn.configuration;
            let least = WINDOW[0] + PTJ * born.outgoing_partons() as f64;
            let sector = SectorDrawn {
                sector: (u[ndim - 1] * sectors.len() as f64) as usize,
                probability: 1.0 / sectors.len() as f64,
                radiation: [u[ndim - 4], u[ndim - 3], u[ndim - 2]],
                tau_min: (least / sqrt_s).powi(2),
            };
            let transverse_mass = |p: &Momentum| (p.e() * p.e() - p.pz() * p.pz()).sqrt();
            let q = 0.5 * at.momenta[2..].iter().map(transverse_mass).sum::<f64>();
            let q = q.max(2.0);
            let point = integrand.process().point(
                &BornDrawn {
                    born: 0,
                    momenta: &at.momenta,
                    fractions: at.x,
                    measure: drawn.weight,
                },
                &sector,
                &Subtraction::default(),
                q * q,
                &mut FksScratch::default(),
            );
            let s = reweighted(&rules.born(0, &at.momenta).unwrap());
            let h = point.kinematics.event.as_ref().and_then(|event| {
                reweighted(&rules.event(0, sector.sector, &event.real.momenta).unwrap())
            });
            seen[usize::from(s.is_none()) + 2 * usize::from(h.is_none())] += 1;
            suppressed += usize::from(s.is_some_and(|s| s.sudakov.factor() < 0.95));
            let value = |term: Term| {
                let of_term = point.contributions.iter().find(|c| c.term == term);
                of_term.map_or(0.0, |c| c.coefficients.constant)
            };
            for c in &point.contributions {
                let own = match Role::from(c.term).cut() {
                    Kinematics::S => s,
                    Kinematics::H => h,
                };
                let position = got.iter().position(|w| w.contribution.term == c.term);
                let Some(Reweighting { scales, sudakov }) = own else {
                    assert!(position.is_none(), "{:?} fails the cut", c.term);
                    continue;
                };
                let position = position.unwrap_or_else(|| panic!("no {:?}", c.term));
                let found: Weighted = got.swap_remove(position);
                assert_eq!(found.scales, scales, "{:?}", c.term);
                let mut constant = c.coefficients.constant;
                if c.term == Term::Integrated {
                    let first_order = sudakov.first_order.min(0.0);
                    constant -= first_order * value(Term::Born) / (4.0 * PI);
                }
                let terms = [
                    constant,
                    c.coefficients.mu_r * 2.0 * (scales.mu_r / q).ln(),
                    c.coefficients.mu_f * 2.0 * (scales.mu_f / q).ln(),
                ];
                let [f_1, f_2] = [0, 1].map(|n| {
                    toy(GROWTH, c.incoming[n], c.fractions[n], scales.mu_f) / c.fractions[n]
                });
                let g = (4.0 * PI * coupling.eval(scales.mu_r)).sqrt();
                let unit =
                    f_1 * f_2 * g.powi(c.coupling_power as i32) * sudakov.exponent.exp().min(1.0);
                let want = terms.iter().sum::<f64>() * unit;
                let size = terms.iter().map(|t| t.abs()).sum::<f64>() * unit;
                assert!(
                    (found.weight - want).abs() <= 1e-9 * size,
                    "{:?}: {} against {want}",
                    c.term,
                    found.weight
                );
            }
            assert!(got.is_empty(), "{got:?}");
        }
    }
    println!("both, event only, Born only, neither: {seen:?}; Δ_S below 0.95: {suppressed}");
    assert!(seen[..3].iter().all(|&n| n > 50), "{seen:?}");
    assert!(suppressed > 50, "{suppressed}");
}

/// What the Sudakov factors change in the cross section of a Born with one parton,
/// relative to its leading order, at couplings that shrink by four, from the same points:
/// two orders of `α_s` beyond it, so sixteen times less at each step, at either cut.
///
/// Catches a first-order term that is missing, has the wrong size or the coupling at
/// another scale, and a factor whose own first order is not the one subtracted: each
/// leaves a change of first order, which shrinks by four. Blind to anything of second
/// order, the factors on the wrong corrections among it.
#[test]
fn the_factors_change_the_cross_section_beyond_next_to_leading_order_only() {
    const POINTS: usize = 6_000;
    const COUPLINGS: [f64; 3] = [0.118, 0.118 / 4.0, 0.118 / 16.0];
    let pdf = toy_pdf(GROWTH);
    for legs in [
        Legs::new(&[2, -2], &[11, -11, 21]),
        Legs::new(&[2, 21], &[2, 11, -11]),
    ] {
        let process = fks(&legs);
        for ptj in [10.0, 30.0] {
            let changes = COUPLINGS.map(|alpha_s| {
                let [with, without] = [true, false].map(|sudakov| {
                    unmerged(&process, &pdf, ptj, alpha_s, SectorChoice::Draw)
                        .merged(Arc::new(merging(&process, ptj, sudakov)))
                });
                let mut rng = ChaCha8Rng::seed_from_u64(7);
                let ndim = with.channel_grid_ndim(0);
                let (mut change, mut size, mut lo) = (0.0, 0.0, 0.0);
                for _ in 0..POINTS {
                    let u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
                    let channel = rng.random_range(0..with.channel_count());
                    let mut shares = [0.0; SHARES];
                    let plain = without.value_in_channel_shared(channel, &u, &mut shares);
                    let difference = with.value_in_channel(channel, &u) - plain;
                    change += difference;
                    size += difference.abs();
                    lo += shares[0];
                }
                [change / lo, size / lo]
            });
            let ratios = [0, 1].map(|n| changes[n][0] / changes[n + 1][0]);
            let of_the_moduli = [0, 1].map(|n| changes[n][1] / changes[n + 1][1]);
            println!(
                "{legs}, ptj {ptj}: changes {changes:.6?}, ratios {ratios:.2?}, of the moduli \
                 {of_the_moduli:.2?}"
            );
            assert!((ratios[1] / 16.0 - 1.0).abs() < 0.25, "{legs}, {ptj}");
            assert!(
                (of_the_moduli[1] / 16.0 - 1.0).abs() < 0.25,
                "{legs}, {ptj}"
            );
        }
    }
}

/// Channels, dimensions, values and shares of two multiplicities side by side are those
/// of each alone, and the shares of one are not written by the other.
///
/// Catches a channel evaluated by the wrong member or shifted by one, and shares that
/// overlap. Says nothing about the weights themselves.
#[test]
fn multiplicities_side_by_side_are_each_alone() {
    const PTJ: f64 = 20.0;
    let pdf = toy_pdf(GROWTH);
    let processes = [
        Legs::new(&[2, -2], &[11, -11]),
        Legs::new(&[2, 21], &[2, 11, -11]),
    ]
    .map(|b| fks(&b));
    let alone = || {
        processes.each_ref().map(|process| {
            unmerged(process, &pdf, PTJ, 0.118, SectorChoice::Draw)
                .merged(Arc::new(merging(process, PTJ, true)))
        })
    };
    let sum = Multiplicities::new(alone().into()).unwrap();
    let alone = alone();
    assert_ne!(alone[0].channel_grid_ndim(0), alone[1].channel_grid_ndim(0));
    let counts = alone.each_ref().map(|i| i.channel_count());
    assert_eq!(sum.channel_count(), counts[0] + counts[1]);
    assert_eq!(sum.share_count(), 2 * SHARES);
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let mut nonzero = [0; 2];
    for (member, integrand) in alone.iter().enumerate() {
        assert_eq!(sum.channels_of(member).len(), counts[member]);
        for (own, channel) in sum.channels_of(member).enumerate() {
            let ndim = integrand.channel_grid_ndim(own);
            assert_eq!(sum.channel_grid_ndim(channel), ndim);
            assert_eq!(
                sum.coordinate_roles(channel),
                integrand.coordinate_roles(own)
            );
            assert_eq!(sum.share_window(channel), sum.shares_of(member));
            for _ in 0..200 {
                let u: Vec<f64> = (0..ndim).map(|_| rng.random()).collect();
                let (mut want, mut got) = ([0.0; SHARES], [0.0; 2 * SHARES]);
                let value = integrand.value_in_channel_shared(own, &u, &mut want);
                assert_eq!(sum.value_in_channel(channel, &u), value);
                assert_eq!(sum.value_in_channel_shared(channel, &u, &mut got), value);
                assert_eq!(got[sum.shares_of(member)], want);
                assert_eq!(got[sum.shares_of(1 - member)], [0.0; SHARES]);
                nonzero[member] += usize::from(value != 0.0);
            }
        }
    }
    assert!(nonzero.iter().all(|&n| n > 20), "{nonzero:?}");
    let none = Multiplicities::<FksIntegrand>::new(Vec::new());
    assert_eq!(none.err(), Some(MultiplicitiesError::Empty));
}

/// Prints what the merging adds to a point: the clustering of a configuration, its
/// factor, and a whole draw with and without them. A measurement, not a check.
#[test]
#[ignore = "prints timings"]
fn costs_per_point() {
    use std::hint::black_box;
    const PTJ: f64 = 10.0;
    const POINTS: usize = 2_000;
    let pdf = toy_pdf(GROWTH);
    let coupling = RunningAlphaS::new(0.118, NLoop::Two).unwrap();
    let time = |what: &str, n: usize, f: &mut dyn FnMut(usize)| {
        let start = std::time::Instant::now();
        (0..n).for_each(&mut *f);
        let each = 1e6 * start.elapsed().as_secs_f64() / n as f64;
        println!("  {what}: {each:.2} μs");
    };
    for legs in [
        Legs::new(&[2, -2], &[11, -11]),
        Legs::new(&[2, 21], &[2, 11, -11]),
    ] {
        println!("{legs}, no virtual");
        let process = fks(&legs);
        let rules = merging(&process, PTJ, true);
        let plain = unmerged(&process, &pdf, PTJ, 0.118, SectorChoice::Draw);
        let without = unmerged(&process, &pdf, PTJ, 0.118, SectorChoice::Draw)
            .merged(Arc::new(merging(&process, PTJ, false)));
        let with = unmerged(&process, &pdf, PTJ, 0.118, SectorChoice::Draw)
            .merged(Arc::new(rules.clone()));
        let mut rng = ChaCha8Rng::seed_from_u64(9);
        let ndim = with.channel_grid_ndim(0);
        let points: Vec<Vec<f64>> = (0..POINTS)
            .map(|_| (0..ndim).map(|_| rng.random()).collect())
            .collect();
        for (what, integrand) in [
            ("a draw, not merged", &plain),
            ("a draw, merged without factors", &without),
            ("a draw, merged", &with),
        ] {
            time(what, POINTS, &mut |n| {
                black_box(integrand.value_in_channel(0, &points[n]));
            });
        }
        let born = &process.borns()[0];
        let set = born.correlated().diagrams();
        let sqrt_s = BEAMS.sqrt_s();
        let draw = BornDraw::new(set, &legs, process.evaluated(), sqrt_s, WINDOW, PTJ).unwrap();
        let mut configurations = Vec::new();
        for u in &points {
            let drawn = draw.draw(0, u);
            if drawn.weight == 0.0 {
                continue;
            }
            let at = drawn.configuration;
            let kinematics = with.process().kinematics(
                &BornDrawn {
                    born: 0,
                    momenta: &at.momenta,
                    fractions: at.x,
                    measure: drawn.weight,
                },
                &SectorDrawn {
                    sector: 0,
                    probability: 1.0,
                    radiation: [u[ndim - 4], u[ndim - 3], u[ndim - 2]],
                    tau_min: 0.0,
                },
            );
            if let Some(event) = kinematics.event {
                configurations.push((at.momenta, event.real.momenta));
            }
        }
        let n = configurations.len();
        time("clustering the Born", n, &mut |n| {
            black_box(rules.born(0, &configurations[n].0).unwrap());
        });
        time("clustering the event", n, &mut |n| {
            black_box(rules.event(0, 0, &configurations[n].1).unwrap());
        });
        let clustered: Vec<_> = (configurations.iter())
            .map(|(_, real)| rules.event(0, 0, real).unwrap())
            .collect();
        time("the factor of the event", n, &mut |n| {
            let alpha_s = move |q| coupling.eval(q);
            black_box(rules.reweighting(&clustered[n], &alpha_s).unwrap());
        });
    }
}

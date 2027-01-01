//! The assembled point of `p p → e⁺e⁻ j j`: Borns with four partons, for which no point of
//! a reference program is banked.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::integrand::{Aim, Beams, ConstantScales, FksIntegrand, Scales, Settings, Weigher};
use super::jet_tests::{densities, process};
use super::limits::Subtraction;
use super::map::{project, Born, RadiationMap};
use super::point::{BornDrawn, BoundFks, FksProcess, FksScratch, SectorDrawn, Term};
use super::point_tests::Left;
use super::test_support::Momentum;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::hadronic::{boost_z, initial_spin_color_average, outgoing_symmetry_factor};
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::nlo::integrand::observable::FinalStateBuffer;
use crate::nlo::integrand::process::legs_of;
use crate::nlo::subtraction::{particle_and_mass, Legs, Subprocesses};
use crate::phasespace::rambo_massless;
use crate::proton::{derive_flavor_groups, ProtonBeams, ProtonIntegrand};
use crate::runcard::RunCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

const CARD: &str = "generate p p > e+ e- j j";
/// Two flavours of quark in the Borns; a gluon still splits into four.
const TWO_FLAVOURS: &str =
    "define p = g u u~ d d~\ndefine j = g u u~ d d~\ngenerate p p > e+ e- j j";
/// Two flavours that couple alike, so that a folded Born stands for several.
const SAME_CHARGE: &str =
    "define p = g u u~ c c~\ndefine j = g u u~ c c~\ngenerate p p > e+ e- j j";
const FRACTIONS: [f64; 2] = [0.08, 0.15];

fn sets(card: &str) -> (Vec<crate::diagrams::DiagramSet>, EvaluatedModel) {
    let model = sm_model(SMRestrict::Default);
    let card = parse_proc_card(card, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    (sets, EvaluatedModel::from_model(model))
}

/// Massless momenta in their centre of mass, no two legs nearly parallel and none soft.
fn hard_point(sqrt_s: f64, n_out: usize, rng: &mut ChaCha8Rng) -> Vec<Momentum> {
    let half = 0.5 * sqrt_s;
    loop {
        let mut momenta = vec![
            Momentum::new(half, 0.0, 0.0, half),
            Momentum::new(half, 0.0, 0.0, -half),
        ];
        momenta.extend(rambo_massless(sqrt_s, n_out, rng));
        let apart = (0..momenta.len()).all(|k| {
            (0..k).all(|l| {
                let (a, b) = (&momenta[k], &momenta[l]);
                let cosine =
                    (a.px() * b.px() + a.py() * b.py() + a.pz() * b.pz()) / (a.e() * b.e());
                cosine < 0.95
            })
        });
        if apart && momenta.iter().all(|k| k.e() > 0.05 * sqrt_s) {
            return momenta;
        }
    }
}

/// Every assignment of `to`'s legs to those of `from` with the same particle at the same
/// end, each as the position in `from` of each leg.
fn assignments(from: &[i64], to: &[i64]) -> Vec<Vec<usize>> {
    let mut found = vec![Vec::new()];
    for (n, pdg) in to.iter().enumerate() {
        found = found
            .into_iter()
            .flat_map(|taken: Vec<usize>| {
                let candidates = if n < 2 { n..n + 1 } else { 2..from.len() };
                candidates
                    .filter(|k| from[*k] == *pdg && !taken.contains(k))
                    .map(|k| [taken.clone(), vec![k]].concat())
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    found
}

/// `|M|²` of a real process with its averages, as the event of one sector has it:
/// `S_ij ς |M|²`, from a real configuration. It is projected onto the sector's Born and
/// built up again from the emission's uniforms.
fn event(
    bound: &BoundFks,
    (born, sector): (usize, usize),
    real: &[Momentum],
    scratch: &mut FksScratch,
) -> f64 {
    let term = &bound.process().borns()[born].sectors()[sector];
    let projected = project(real, FRACTIONS, term.sector().j);
    let at = Born {
        momenta: &projected.momenta,
        fractions: projected.fractions,
    };
    let emission = projected.emission;
    let xi_max = RadiationMap::new(at, term.sector().j).xi_max(emission.one_minus_y);
    // The inverse of the draw of `RadiationMap::point`.
    let uniform = |value: f64, least: f64| ((value - least) / (1.0 - least)).sqrt();
    let drawn = SectorDrawn {
        sector,
        probability: 1.0,
        radiation: [
            uniform(emission.xi / xi_max, 1e-6),
            uniform(0.5 * emission.one_minus_y, 5e-7),
            emission.phi / (2.0 * std::f64::consts::PI),
        ],
        tau_min: 0.0,
    };
    let at = BornDrawn {
        born,
        momenta: &projected.momenta,
        fractions: projected.fractions,
        measure: 1.0,
    };
    let point = bound.point(&at, &drawn, &Subtraction::default(), 1e4, scratch);
    let event = point.kinematics.event.unwrap();
    let found = point.contributions.iter().find(|c| c.term == Term::Event);
    found.unwrap().coefficients.constant / (event.measure * event.width * event.emission.xi)
}

/// At a real configuration the events of all the sectors that reach it, over every Born
/// and every exchange of identical partons, add up to the real process's `|M|²` with its
/// own averages and symmetry factor.
///
/// Catches a sector missing or counted twice, a partition that differs between the Borns
/// of one real process, wrong averages, identical-particle factors or `ς`, and an event
/// whose momenta are not on the legs its amplitude expects. Cannot see how the partition
/// is made, nor the measure of the emission, which is divided out.
#[test]
fn the_events_of_two_jet_borns_add_to_the_real_process() {
    let (sets, evaluated) = sets(TWO_FLAVOURS);
    let process = FksProcess::new(&sets, &evaluated, &Left).unwrap();
    let bound = process.bind();
    let orders = BTreeMap::from([("QCD".into(), 2), ("QED".into(), 2)]);
    let mut subprocesses = Subprocesses::new(process.evaluated(), &orders);

    // The sectors of each real process, whatever its order of the legs.
    let mut reals: BTreeMap<Vec<i64>, Vec<(usize, usize)>> = BTreeMap::new();
    for (b, born) in process.borns().iter().enumerate() {
        for (s, sector) in born.sectors().iter().enumerate() {
            let mut key = sector.sector().real.pdg().to_vec();
            key[2..].sort_unstable();
            reals.entry(key).or_default().push((b, s));
        }
    }
    let several = reals.values().filter(|sectors| {
        let borns: BTreeSet<usize> = sectors.iter().map(|at| at.0).collect();
        borns.len() > 1
    });
    println!(
        "{} Borns, {} real processes",
        process.borns().len(),
        reals.len()
    );
    assert!(several.count() > 20);
    let mut rng = ChaCha8Rng::seed_from_u64(21);
    let mut scratch = FksScratch::default();
    let mut worst: f64 = 0.0;
    for (key, sectors) in &reals {
        let legs = Legs::new(&key[..2], &key[2..]);
        let real = subprocesses.real(&legs).unwrap();
        let evaluator = real.evaluator();
        let amplitude = BoundAmplitude::<f64>::bind(evaluator, process.evaluated());
        let average = initial_spin_color_average(evaluator, evaluated.model(), process.evaluated())
            * outgoing_symmetry_factor(evaluator);
        let momenta = hard_point(600.0, key.len() - 2, &mut rng);
        let want = average * amplitude.eval_m2(&momenta, &mut ScratchSpace::default());
        let mut sum = 0.0;
        for &at in sectors {
            let order = process.borns()[at.0].sectors()[at.1].sector().real.pdg();
            let orders = assignments(key, order);
            let n = orders.len() as f64;
            for order in orders {
                let real: Vec<Momentum> = order.iter().map(|&k| momenta[k]).collect();
                sum += event(&bound, at, &real, &mut scratch) / n;
            }
        }
        worst = worst.max((sum / want - 1.0).abs());
        assert!(
            (sum / want - 1.0).abs() < 1e-8,
            "{legs}: {sum} against {want}"
        );
    }
    println!("worst {worst:.1e}");
}

/// Along each limit the event and its counter-events cancel, in every sector of every
/// two-parton Born (up to the names of the flavours): as `ξ → 0`, as `y → 1`, and as both.
///
/// Their sum over the largest of them has to end small and to fall: with `ξ` in the soft
/// limit, with `√(1−y)` in the collinear one.
///
/// Catches a counter-event of the wrong Born, colour link, spin correlation, momentum
/// fraction, average or sign, and a missing one. Blind to a factor common to all four and
/// to what is finite in the limit.
#[test]
fn counter_events_of_two_jet_borns_cancel_the_event_in_every_limit() {
    let (sets, evaluated) = sets(CARD);
    let process = FksProcess::folded(&sets, &evaluated, &Left).unwrap();
    let bound = process.bind();
    let mut rng = ChaCha8Rng::seed_from_u64(22);
    let mut scratch = FksScratch::default();
    let is_real = |term: Term| {
        matches!(
            term,
            Term::Event | Term::Soft | Term::Collinear | Term::SoftCollinear
        )
    };
    let mut classes: BTreeSet<String> = BTreeSet::new();
    let mut worst: BTreeMap<(String, &str), [f64; 3]> = BTreeMap::new();
    for (b, born) in process.borns().iter().enumerate() {
        for (s, sector) in born.sectors().iter().enumerate() {
            let momenta = hard_point(500.0, born.legs().pdg().len() - 2, &mut rng);
            let at = BornDrawn {
                born: b,
                momenta: &momenta,
                fractions: FRACTIONS,
                measure: 1.0,
            };
            let [r_xi, r_y, r_phi] = std::array::from_fn(|_| rng.random_range(0.3..0.6));
            let class = format!("{:?}", sector.splitting());
            for (limit, soft, collinear) in [
                ("ξ → 0", true, false),
                ("y → 1", false, true),
                ("both", true, true),
            ] {
                if soft && !collinear && !sector.sector().is_soft_singular() {
                    continue;
                }
                let left = [1e-1, 1e-2, 1e-3].map(|r| {
                    let drawn = SectorDrawn {
                        sector: s,
                        probability: 1.0,
                        radiation: [
                            if soft { r } else { r_xi },
                            if collinear { r } else { r_y },
                            r_phi,
                        ],
                        tau_min: 0.0,
                    };
                    let parameters = Subtraction::default();
                    let point = bound.point(&at, &drawn, &parameters, 1e4, &mut scratch);
                    let terms = point.contributions.iter().filter(|c| is_real(c.term));
                    let values: Vec<f64> = terms.map(|c| c.coefficients.constant).collect();
                    let largest = values.iter().fold(0.0, |m: f64, v| m.max(v.abs()));
                    values.iter().sum::<f64>().abs() / largest
                });
                classes.insert(class.clone());
                let worst = worst.entry((class.clone(), limit)).or_default();
                for (worst, left) in worst.iter_mut().zip(left) {
                    *worst = worst.max(left);
                }
            }
        }
    }
    for (what, worst) in &worst {
        // Each step is a hundredth of the distance to a limit; the soft one is linear in
        // it, the collinear one goes as its square root.
        let (fall, last) = if what.1 == "ξ → 0" {
            (0.05, 1e-4)
        } else {
            (0.25, 0.05)
        };
        assert!(worst[2] < last, "{what:?}: {worst:?}");
        assert!(
            worst[2] < (fall * worst[1]).max(1e-3),
            "{what:?}: {worst:?}"
        );
        println!("{what:?}: {:?}", worst.map(|w| format!("{w:.1e}")));
    }
    assert_eq!(classes.len(), 7, "{classes:?}");
}

/// The virtual of the one-loop engine and the integrated counter-events have the same
/// poles for Borns with four partons: their sum does not depend on the Ellis–Sexton scale
/// `Q`, whose first and second logarithm the single and the double pole multiply.
///
/// One Born of each kind. Catches poles of another scheme or normalisation on either side,
/// a colour link of the wrong pair, and a wrong power of `α_s` in the Born. Blind to the
/// finite parts.
#[test]
fn the_ellis_sexton_scale_drops_out_with_two_jets() {
    let (sets, evaluated, provider) = process("p p > e+ e- j j");
    let all = FksProcess::folded(&sets, &evaluated, &Left).unwrap();
    let all: Vec<Legs> = all.borns().iter().map(|b| b.legs().clone()).collect();
    let kinds: [&[i64]; 7] = [
        &[21, 21, 2, -2],
        &[2, 21, 2, 21],
        &[1, -1, 21, 21],
        &[2, 2, 2, 2],
        &[2, 1, 2, 1],
        &[2, -2, 2, -2],
        &[2, -2, 1, -1],
    ];
    // Without the leptons, in any order of the outgoing legs.
    let partons = |legs: &Legs| {
        let mut pdg: Vec<i64> = (legs.pdg().iter().copied())
            .filter(|pdg| pdg.abs() != 11)
            .collect();
        pdg[2..].sort_unstable();
        pdg
    };
    let wanted = |legs: &Legs| {
        kinds.iter().any(|kind| {
            let mut kind = kind.to_vec();
            kind[2..].sort_unstable();
            kind == partons(legs)
        })
    };
    let orders = BTreeMap::from([("QCD".into(), 2), ("QED".into(), 2)]);
    let process = FksProcess::of_borns(&all, &wanted, &orders, &evaluated, &provider).unwrap();
    assert_eq!(process.borns().len(), kinds.len());
    let bound = process.bind();
    let mut rng = ChaCha8Rng::seed_from_u64(23);
    let mut scratch = FksScratch::default();
    for (b, born) in process.borns().iter().enumerate() {
        let momenta = hard_point(500.0, 4, &mut rng);
        let at = BornDrawn {
            born: b,
            momenta: &momenta,
            fractions: FRACTIONS,
            measure: 1.0,
        };
        let value = bound.born_value(&at, &mut scratch);
        let parameters = Subtraction::default();
        // At μR = 91 and μF = 145 GeV: the correction, and the virtual alone.
        let of = |q2: f64| {
            let mut terms = Vec::new();
            bound.born_terms(&at, &value, &parameters, q2, &mut terms);
            let sum = |wanted: &dyn Fn(Term) -> bool| -> f64 {
                let terms = terms.iter().filter(|c| wanted(c.term));
                terms.map(|c| c.coefficients.at(8315.0, 2.1e4, q2)).sum()
            };
            let born = sum(&|t| t == Term::Born) * super::limits::ALPHA_S_OVER_2PI;
            (
                sum(&|t| t != Term::Born) / born,
                sum(&|t| t == Term::Virtual) / born,
            )
        };
        // Three scales, for a first and a second logarithm.
        let (sums, virtuals): (Vec<f64>, Vec<f64>) =
            [400.0, 1e4, 2.5e5].map(of).into_iter().unzip();
        println!("{}: {sums:.8?}, virtual {virtuals:.3?}", born.legs());
        let largest = virtuals.iter().fold(0.0, |m: f64, v| m.max(v.abs()));
        for n in 0..2 {
            assert!((sums[n] - sums[2]).abs() < 1e-6 * largest, "{sums:?}");
        }
        assert!((virtuals[0] - virtuals[1]).abs() > 1.0, "{virtuals:?}");
    }
}

/// A collision seen from behind: the same with the beams exchanged.
fn from_behind(momenta: &[Momentum]) -> Vec<Momentum> {
    let turned = |p: &Momentum| Momentum::new(p.e(), p.px(), -p.py(), -p.pz());
    let mut momenta: Vec<Momentum> = momenta.iter().map(turned).collect();
    momenta.swap(0, 1);
    momenta
}

/// The terms of a point are those of the point seen from behind, in the Born with its
/// beams exchanged, sector by sector.
///
/// Catches a term that takes the wrong beam or the wrong sign of `z`, and a partition of the
/// real emission that depends on the order of the legs, which the sum over the sectors
/// hides. Cannot see the draws, nor what is wrong for both beams alike.
#[test]
fn exchanging_the_beams_changes_no_term() {
    let (sets, evaluated) = sets(TWO_FLAVOURS);
    let process = FksProcess::new(&sets, &evaluated, &Left).unwrap();
    let bound = process.bind();
    let mut scratch = FksScratch::default();
    let mut rng = ChaCha8Rng::seed_from_u64(0x1601);
    let mut point = |born: usize, momenta: &[Momentum], x, sector, radiation| {
        let at = BornDrawn {
            born,
            momenta,
            fractions: x,
            measure: 1.0,
        };
        let drawn = SectorDrawn {
            sector,
            probability: 1.0,
            radiation,
            tau_min: 0.0,
        };
        bound.point(&at, &drawn, &Subtraction::default(), 1e4, &mut scratch)
    };
    let (mut compared, mut worst) = (0, 0.0_f64);
    for (one, term) in process.borns().iter().enumerate() {
        let mut exchanged = term.legs().pdg().to_vec();
        exchanged.swap(0, 1);
        // Where each leg of the other Born is in this one.
        let (two, order) = (process.borns().iter().enumerate())
            .find_map(|(n, other)| {
                let found = assignments(&exchanged, other.legs().pdg());
                found.first().map(|order| (n, order.clone()))
            })
            .expect("the Born with its beams exchanged");
        let momenta = hard_point(500.0, exchanged.len() - 2, &mut rng);
        let seen = from_behind(&momenta);
        let behind: Vec<Momentum> = order.iter().map(|&k| seen[k]).collect();
        for (sector, drawn) in term.sectors().iter().enumerate() {
            let drawn = drawn.sector();
            let [r_xi, r_y] = [0.3, 0.2];
            let here = point(one, &momenta, FRACTIONS, sector, [r_xi, r_y, 0.3]);
            let j = match drawn.j {
                beam @ 0..2 => 1 - beam,
                leg => order.iter().position(|&k| k == leg).unwrap(),
            };
            let pair = |s: &super::sectors::Sector| (s.real.pdg()[s.j], s.real.pdg()[s.i()]);
            let same: Vec<usize> = (0..process.borns()[two].sectors().len())
                .filter(|&n| {
                    let other = process.borns()[two].sectors()[n].sector();
                    other.j == j && pair(other) == pair(drawn)
                })
                .collect();
            assert_eq!(same.len(), 1, "{}", drawn.real);
            let real = here.kinematics.event.as_ref().unwrap();
            // The azimuth of the emission about its parent, seen from behind.
            let mut real = from_behind(&real.real.momenta);
            let last = real.pop().unwrap();
            let mut real: Vec<Momentum> = order.iter().map(|&k| real[k]).collect();
            real.push(last);
            let phi = project(&real, FRACTIONS, j).emission.phi / (2.0 * std::f64::consts::PI);
            let x = [FRACTIONS[1], FRACTIONS[0]];
            let there = point(two, &behind, x, same[0], [r_xi, r_y, phi.rem_euclid(1.0)]);
            assert_eq!(here.contributions.len(), there.contributions.len());
            for c in &here.contributions {
                let other = there.contributions.iter().find(|o| o.term == c.term);
                let (a, b) = (c.coefficients, other.unwrap().coefficients);
                for (a, b) in [(a.constant, b.constant), (a.mu_r, b.mu_r), (a.mu_f, b.mu_f)] {
                    let off = if a == b { 0.0 } else { (a - b).abs() / a.abs() };
                    if off > 1e-8 {
                        println!("{} {:?}: {a:e} {b:e}", drawn.real, c.term);
                    }
                    worst = worst.max(off);
                }
                compared += 1;
            }
        }
    }
    println!("{compared} terms, worst {worst:.1e}");
    assert!(compared > 1000);
    assert!(worst < 1e-8);
}

/// The Born's weight at a drawn point, with its cuts, densities, averages and copies of the
/// flavours, is the integrand of the leading-order cross section at the same momenta and
/// fractions, summed over the copies. Each of these is integrated by itself there.
///
/// Catches a wrong average, symmetry factor, flux or coupling, a copy left out or with the
/// densities of other partons, and jets that are not what `drjj` separates. Cannot see the
/// draw of the Born, whose measure is replaced by the leading-order one.
#[test]
fn the_weight_of_a_born_is_the_leading_order_one() {
    const MU_F: f64 = 91.188;
    let (all, evaluated) = sets(SAME_CHARGE);
    let model = evaluated.model();
    let process = FksProcess::folded(&all, &evaluated, &Left).unwrap();
    let pdf = densities();
    let with_jets = |more: &str| {
        let common = "6500 = ebeam1\n6500 = ebeam2\n30 = ptj\n4.5 = etaj\n0 = ptl\n-1 = etal\n\
                      0 = drll\n0 = drjl\n0 = draj\n50 = mmll\n";
        RunCard::parse(&format!("{common}{more}")).unwrap()
    };
    let jets = with_jets("0 = drjj\n-1 = jetalgo\n0.4 = jetradius\n");
    let partons = with_jets("0.4 = drjj\n");
    let beams = ProtonBeams::equal(13000.0);
    let alpha_s = evaluated.alpha_s().unwrap();
    let scales = Scales {
        mu_r: MU_F,
        mu_f: MU_F,
    };
    let integrand = FksIntegrand::new(
        &process,
        Beams::Protons {
            beams,
            densities: &pdf,
        },
        Arc::new(ConstantScales::new(scales)),
        Arc::new(move |_| alpha_s),
        Settings::default(),
        &jets,
    )
    .unwrap();
    let bound = process.bind();
    let mut scratch = FksScratch::default();
    let mut rng = ChaCha8Rng::seed_from_u64(0x10);
    let (mut compared, mut cut, mut copies) = (0, 0, 0);
    for (born, term) in process.borns().iter().enumerate() {
        copies = copies.max(term.copies().len());
        let channels = integrand.channels();
        let index = channels.iter().position(|c| c.born == born).unwrap();
        let channel = &channels[index];
        // The leading-order integrand of each copy, and where it has the legs of the Born.
        let groups: Vec<_> = (term.copies().iter())
            .map(|copy| {
                let pdg: Vec<i64> = term.legs().pdg().iter().map(|&p| copy.apply(p)).collect();
                let name = |pdg: &i64| particle_and_mass(*pdg, &evaluated).unwrap().0.name.clone();
                let names: Vec<String> = pdg.iter().map(name).collect();
                let line = format!("{} > {}", names[..2].join(" "), names[2..].join(" "));
                let (own, _) = sets(&format!("generate {line}"));
                assert_eq!(own.len(), 1, "{line}");
                assert_eq!(legs_of(&own[0], model).pdg(), pdg);
                derive_flavor_groups(own, model, &evaluated, &partons).unwrap()
            })
            .collect();
        let amplitudes: Vec<Vec<_>> = (groups.iter())
            .map(|g| {
                (g.groups().iter())
                    .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
                    .collect()
            })
            .collect();
        let leading: Vec<_> = (groups.iter().zip(&amplitudes))
            .map(|(g, a)| ProtonIntegrand::new(g, a, &evaluated, &pdf, beams, MU_F).unwrap())
            .collect();
        let mut found = 0;
        for n in 0.. {
            assert!(n < 200_000, "{}", term.legs());
            if found == 20 {
                break;
            }
            let first = &leading[0];
            let map = n % first.channel_count();
            let u: Vec<f64> = (0..first.point_ndim()).map(|_| rng.random()).collect();
            let Some(at) = first.point_anatomy(map, &u) else {
                continue;
            };
            let want: f64 = (leading.iter())
                .map(|one| {
                    let other = one.point_anatomy(map, &u).unwrap();
                    assert_eq!(other.event.cm, at.event.cm);
                    other.event.weight
                })
                .sum();
            let outer = first.outer_point(&u);
            let x = at.event.x;
            // The density of the final state has no powers of `2π`: four legs, and `δ⁴`.
            let phase_space = (2.0 * std::f64::consts::PI).powi(4 - 3 * 4);
            let share = at.alphas[map] / at.mixture_density();
            let measure = outer.jac * x[0] * x[1] * phase_space * share;
            let drawn = BornDrawn {
                born,
                momenta: &at.event.cm,
                fractions: x,
                measure,
            };
            let value = bound.born_value(&drawn, &mut scratch);
            let mut terms = Vec::new();
            bound.born_terms(&drawn, &value, &Subtraction::default(), 1.0, &mut terms);
            let c = terms.iter().find(|c| c.term == Term::Born).unwrap();
            let got = Weigher::new(term.copies()).weight(&integrand, c, scales, 1.0);
            let passes = |momenta: &[Momentum]| {
                let beta = integrand.laboratory(x);
                let lab: Vec<Momentum> = momenta.iter().map(|p| boost_z(*p, beta)).collect();
                let mut buffer = FinalStateBuffer::default();
                (channel.observable).accepts(&buffer.select(&channel.born_outgoing, &lab))
            };
            assert!(passes(&at.event.cm), "{}", term.legs());
            if n % 50 == 0 || found < 3 {
                println!("{} {got:e} {want:e} {:.12}", term.legs(), got / want);
            }
            assert!(
                (got / want - 1.0).abs() < 1e-9,
                "{}: {got}, {want}",
                term.legs()
            );
            found += 1;
            compared += 1;
        }
        // The same points are cut: near the thresholds, where the maps draw most.
        let cuts = groups[0].groups()[0].cuts();
        for _ in 0..2000 {
            let u: Vec<f64> = (0..integrand.born_ndim(channel))
                .map(|_| rng.random())
                .collect();
            let at = integrand.draw_born(index, &u, Aim::Born);
            if at.measure == 0.0 {
                continue;
            }
            let beta = integrand.laboratory(at.fractions);
            let lab: Vec<Momentum> = at.momenta.iter().map(|p| boost_z(*p, beta)).collect();
            let mut buffer = FinalStateBuffer::default();
            let here = (channel.observable).accepts(&buffer.select(&channel.born_outgoing, &lab));
            assert_eq!(here, cuts.pass(&lab), "{}: {lab:?}", term.legs());
            cut += usize::from(!here);
        }
    }
    println!("{compared} points, {cut} cut, up to {copies} copies");
    assert!(compared > 100 && cut > 1000 && copies > 1);
}

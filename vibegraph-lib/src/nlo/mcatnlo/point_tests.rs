//! Oracles for the matched point.
//!
//! * **S + H is the FKS point**, term by term at random points, for the default and for
//!   wrong modulations and starting scales.
//! * **aMC@NLO's dump** (`validation/nlo/mcatnlo/`, described in its `README.md`): every
//!   coefficient of every banked point from its Born momenta and uniforms, and the scales
//!   it writes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde_json::Value;

use super::modulation::{no_emission, CornerFunction, CornerParameters};
use super::point::{
    Counterterm, MatchedContribution, MatchedPoint, MatchedScratch, Modulations, Part,
    SectorShower, Wanted,
};
use super::reference_tests::{loss_of_digits, Worst};
use super::scale::{EventKind, ScaleRange, ShowerScales};
use super::start::{FromKinematics, ShowerStart, StartPoint, StartingScales};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::born_draw::BornDraw;
use crate::nlo::dipole::kinematics::massless_dot;
use crate::nlo::fks::limits::Subtraction;
use crate::nlo::fks::nbody::ScaleCoefficients;
use crate::nlo::fks::point::{BornDrawn, FksProcess, Needed, SectorDrawn, Term, VirtualSample};
use crate::nlo::fks::point_tests::{borns, two_parton_borns, Left};
use crate::nlo::subtraction::Legs;
use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use crate::phasespace::rambo_massless;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

type Momentum = LorentzVector<f64>;

const COLLIDER_ENERGY: f64 = 13000.0;

fn evaluated() -> EvaluatedModel {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo/amcatnlo/param_card.dat");
    let card = std::fs::read_to_string(path).unwrap().parse().unwrap();
    EvaluatedModel::from_model_card(sm_model(SMRestrict::Default).clone(), &card).unwrap()
}

fn process(
    all: &[Legs],
    legs: &Legs,
    qcd: u32,
    qed: u32,
    provider: &dyn VirtualProvider,
) -> FksProcess {
    let orders = BTreeMap::from([("QCD".into(), qcd), ("QED".into(), qed)]);
    FksProcess::of_borns(all, &|born| born == legs, &orders, &evaluated(), provider).unwrap()
}

/// Starting scales that no shower has, and that veto some radiation.
struct Nonsense;

impl StartingScales for Nonsense {
    fn start(&self, point: &StartPoint) -> ShowerStart {
        let radiation = point.event.map_or(0.0, |e| e.momenta.last().unwrap().e());
        ShowerStart {
            range: ScaleRange {
                min: 1.0,
                max: 900.0,
            },
            scales: ShowerScales {
                s_event: 700.0,
                h_event: 3.0,
                h_reference: 5.0,
                radiation: 5.0 * radiation,
            },
            born_level: false,
        }
    }
}

fn nonsense() -> Modulations {
    let everywhere = |alpha| CornerFunction {
        alpha,
        beta: -1.0,
        delta: 1.0,
    };
    Modulations {
        corners: CornerParameters {
            soft: everywhere(1.3),
            collinear: everywhere(2.0),
            azimuthal: Some(everywhere(1.0)),
        },
        no_emission: |q| 0.4 + 1.7 * (q / 7.0).sin(),
        damping: |q, _| 2.5 - 0.01 * q,
    }
}

type Key = (Term, Option<usize>, [i64; 2]);
type Summed = BTreeMap<Key, (ScaleCoefficients, [f64; 2])>;

/// The contributions added up by the FKS term they belong to; the counterterm apart.
fn collect(contributions: &[MatchedContribution]) -> (Summed, Vec<MatchedContribution>) {
    let mut sums: BTreeMap<Key, (ScaleCoefficients, [f64; 2])> = BTreeMap::new();
    let mut counterterm = Vec::new();
    for m in contributions {
        let c = &m.contribution;
        if let Part::MonteCarlo { .. } = m.part {
            counterterm.push(*m);
            continue;
        }
        let entry = sums
            .entry((c.term, c.sector, c.incoming))
            .or_insert((ScaleCoefficients::default(), c.fractions));
        entry.0 = entry.0 + c.coefficients;
        assert_eq!(entry.1, c.fractions);
    }
    (sums, counterterm)
}

/// S + H against the FKS point, term by term, at random points of a Born without a jet,
/// with one, and with two that has several leading colour flows; for aMC@NLO's
/// modulations and starting scales and for nonsensical ones; with either configuration
/// failing its cuts.
///
/// The counterterm has to cancel between S and H partner by partner, at one pair of
/// momentum fractions, and the limits that replace it have to cancel too.
///
/// Catches a share of the real, a counterterm or a limit that enters one kind of event
/// only, or with other densities or another configuration. Blind to every value: a wrong
/// counterterm cancels like a right one.
#[test]
fn the_two_kinds_of_event_add_up_to_the_fks_point() {
    let mut cases: Vec<(FksProcess, Legs)> = vec![{
        let legs = Legs::new(&[2, -2], &[11, -11]);
        (process(&borns(0), &legs, 0, 2, &QuarkLineProvider), legs)
    }];
    for legs in [
        Legs::new(&[2, -2], &[11, -11, 21]),
        Legs::new(&[2, 21], &[2, 11, -11]),
    ] {
        cases.push((process(&borns(1), &legs, 1, 2, &Left), legs));
    }
    let legs = Legs::new(&[2, -2], &[11, -11, 21, 21]);
    let alone = std::slice::from_ref(&legs);
    cases.push((process(alone, &legs, 2, 2, &Left), legs.clone()));

    let settings: [(&str, Modulations, Arc<dyn StartingScales>); 3] = [
        (
            "default",
            Modulations::default(),
            Arc::new(FromKinematics::new(COLLIDER_ENERGY)),
        ),
        (
            "wrong modulations",
            nonsense(),
            Arc::new(FromKinematics::new(COLLIDER_ENERGY)),
        ),
        ("wrong everything", nonsense(), Arc::new(Nonsense)),
    ];
    let parameters = Subtraction::default();
    let q2 = 50.0 * 50.0;
    for (process, legs) in &cases {
        let bound = process.bind();
        let term = &process.borns()[0];
        let evaluated = process.evaluated();
        let draw = BornDraw::new(
            term.correlated().diagrams(),
            legs,
            evaluated,
            COLLIDER_ENERGY,
            [60.0, 120.0],
            20.0,
        )
        .unwrap();
        for (name, modulations, start) in &settings {
            let matched = MatchedPoint::new(&bound, *modulations, start.clone());
            let mut scratch = MatchedScratch::default();
            let mut rng = ChaCha8Rng::seed_from_u64(11);
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            let mut worst = 0.0_f64;
            for n in 0..240 {
                let u: Vec<f64> = (0..draw.ndim()).map(|_| rng.random()).collect();
                let drawn = draw.draw(n % draw.channel_count(), &u);
                if drawn.weight == 0.0 {
                    continue;
                }
                let born = BornDrawn {
                    born: 0,
                    momenta: &drawn.configuration.momenta,
                    fractions: drawn.configuration.x,
                    measure: drawn.weight,
                };
                // Towards the corners, where the limits come in, for half of the points.
                let power = [1, 3][n / 2 % 2];
                let sector = SectorDrawn {
                    sector: n % term.sectors().len(),
                    probability: 0.5,
                    radiation: std::array::from_fn(|_| rng.random::<f64>().powi(power)),
                    tau_min: (80.0 / COLLIDER_ENERGY).powi(2),
                };
                let kinematics = bound.kinematics(&born, &sector);
                let [born_passes, event_passes] = [n % 7 != 0, n % 5 != 0];
                let needed = Needed {
                    event: event_passes,
                    counter_events: born_passes,
                };
                let value = matched.born(&bound, &born, &mut scratch);
                let value = born_passes.then_some(&value);
                let mut want = Vec::new();
                bound.sector_terms(
                    &born,
                    value.map(|v| &v.value),
                    &sector,
                    &kinematics,
                    needed,
                    &parameters,
                    q2,
                    &mut scratch.fks,
                    &mut want,
                );
                let mut terms = |wanted: Wanted| {
                    let mut out = Vec::new();
                    let shower = matched.sector_terms(
                        &bound,
                        &born,
                        value,
                        &sector,
                        &kinematics,
                        event_passes,
                        wanted,
                        &parameters,
                        q2,
                        &mut scratch,
                        &mut out,
                    );
                    (out, shower)
                };
                let (got, shower) = terms(Wanted::Both);
                // Asking for one kind gives the same as asking for both.
                for kind in [EventKind::S, EventKind::H] {
                    let own: Vec<_> = got.iter().filter(|c| c.event == kind).copied().collect();
                    assert_eq!(terms(Wanted::Only(kind)), (own, shower));
                }
                *seen.entry(format!("{:?}", shower.counterterm)).or_default() += 1;
                let (sums, counterterm) = collect(&got);
                let what = format!("{legs}, {name}, point {n}");
                for c in &counterterm {
                    let partner = counterterm
                        .iter()
                        .filter(|o| o.part == c.part && o.event != c.event)
                        .collect::<Vec<_>>();
                    assert_eq!(partner.len(), 1, "{what}");
                    let (a, b) = (c.contribution, partner[0].contribution);
                    assert_eq!(a.coefficients.constant, -b.coefficients.constant, "{what}");
                    assert_eq!(
                        (a.term, a.sector, a.incoming, a.fractions),
                        (b.term, b.sector, b.incoming, b.fractions),
                        "{what}"
                    );
                }
                *seen.entry("counterterms".into()).or_default() += counterterm.len() / 2;
                let size = got
                    .iter()
                    .map(|c| c.contribution.coefficients.constant.abs())
                    .fold(0.0, f64::max);
                for m in got.iter().filter(|m| m.part == Part::Limit) {
                    *seen
                        .entry(format!("{:?} limit", m.contribution.term))
                        .or_default() += 1;
                }
                let mut left = sums;
                for c in &want {
                    let key = (c.term, c.sector, c.incoming);
                    let (sum, fractions) = left.remove(&key).unwrap_or_default();
                    if sum != ScaleCoefficients::default() {
                        assert_eq!(fractions, c.fractions, "{what}");
                    }
                    for (a, b) in [
                        (sum.constant, c.coefficients.constant),
                        (sum.mu_r, c.coefficients.mu_r),
                        (sum.mu_f, c.coefficients.mu_f),
                    ] {
                        worst = worst.max((a - b).abs() / size);
                        assert!(
                            (a - b).abs() <= 1e-13 * size,
                            "{what}, {:?}: {a} {b}",
                            c.term
                        );
                    }
                }
                // Limits that replace the counterterm where the FKS one is not active.
                for (key, (sum, _)) in left {
                    assert!(
                        sum.constant.abs() <= 1e-13 * size,
                        "{what}: {key:?} is left"
                    );
                }
            }
            println!("{legs}, {name}: off by {worst:.1e}; {seen:?}");
            for needed in ["counterterms", "Soft limit", "Collinear limit", "Vanished"] {
                assert!(seen.contains_key(needed), "{legs}, {name}: no {needed}");
            }
        }
    }
}

/// The dump, as loosely typed as it is used.
/// Massless momenta in their centre of mass, no two legs nearly parallel and none soft.
fn hard_point(sqrt_s: f64, n_out: usize, rng: &mut ChaCha8Rng) -> Vec<LorentzVector<f64>> {
    let half = 0.5 * sqrt_s;
    loop {
        let mut momenta = vec![
            LorentzVector::new(half, 0.0, 0.0, half),
            LorentzVector::new(half, 0.0, 0.0, -half),
        ];
        momenta.extend(rambo_massless(sqrt_s, n_out, rng));
        let apart = (0..momenta.len())
            .all(|k| (0..k).all(|l| massless_dot(&momenta[k], &momenta[l]) > 0.02 * sqrt_s * half));
        if apart {
            return momenta;
        }
    }
}

/// The H weight over the share of the real matrix element in it, on the way into a
/// limit, for every sector of Borns with two partons and of one with a gluon.
///
/// The real matrix element and the counterterm are equal there, and near the soft corner
/// the FKS limits stand in for the counterterm: what is left falls as the square root of
/// the distance.
///
/// Catches shares of the colour flows or partner weights that do not add up to one, wrong
/// averages or factors of identical partons, a partition of the real process that the
/// counterterm has not, and a spin correlation with the wrong leg or direction. Blind to
/// which partner a share belongs to and to everything that tends to a constant.
#[test]
fn h_loses_the_singularities_of_the_real_matrix_element() {
    let mut cases = vec![(1, Legs::new(&[2, -2], &[11, -11, 21]))];
    cases.extend(two_parton_borns().into_iter().map(|legs| (2, legs)));
    // Without the damping at small hardness, which takes H to zero by itself.
    let modulations = Modulations {
        no_emission: |_| 1.0,
        ..Modulations::default()
    };
    let start = Arc::new(FromKinematics::new(COLLIDER_ENERGY));
    let parameters = Subtraction::default();
    let mut rng = ChaCha8Rng::seed_from_u64(23);
    let (mut checked, mut largest) = (0, 0.0_f64);
    for (jets, legs) in cases {
        let process = process(&borns(jets), &legs, jets, 2, &Left);
        let bound = process.bind();
        let term = &process.borns()[0];
        let matched = MatchedPoint::new(&bound, modulations, start.clone());
        let mut scratch = MatchedScratch::default();
        for index in 0..term.sectors().len() {
            let sector = term.sectors()[index].sector();
            for limit in ["collinear", "soft"] {
                if limit == "soft" && !term.sectors()[index].splitting().emits_a_gluon() {
                    continue;
                }
                let mut ratios = [[0.0; 3]; 8];
                for ratios in &mut ratios {
                    let momenta = hard_point(300.0, legs.pdg().len() - 2, &mut rng);
                    let born = BornDrawn {
                        born: 0,
                        momenta: &momenta,
                        fractions: [0.05, 0.08],
                        measure: 1.0,
                    };
                    let value = matched.born(&bound, &born, &mut scratch);
                    let fixed: [f64; 2] = std::array::from_fn(|_| rng.random_range(0.3..0.7));
                    for (ratio, distance) in ratios.iter_mut().zip([1e-2, 1e-4, 1e-6_f64]) {
                        let near = distance.sqrt();
                        let radiation = match limit {
                            "soft" => [near, fixed[0], fixed[1]],
                            _ => [fixed[0], near, fixed[1]],
                        };
                        let drawn = SectorDrawn {
                            sector: index,
                            probability: 1.0,
                            radiation,
                            tau_min: 0.0,
                        };
                        let kinematics = bound.kinematics(&born, &drawn);
                        let mut found = Vec::new();
                        matched.sector_terms(
                            &bound,
                            &born,
                            Some(&value),
                            &drawn,
                            &kinematics,
                            true,
                            Wanted::Only(EventKind::H),
                            &parameters,
                            1.0,
                            &mut scratch,
                            &mut found,
                        );
                        let sum = |only: Option<Part>| -> f64 {
                            (found.iter())
                                .filter(|m| only.is_none_or(|part| m.part == part))
                                .map(|m| m.contribution.coefficients.constant)
                                .sum()
                        };
                        *ratio = sum(None) / sum(Some(Part::FixedOrder));
                    }
                }
                let worst: [f64; 3] =
                    std::array::from_fn(|n| ratios.iter().map(|r| r[n].abs()).fold(0.0, f64::max));
                assert!(
                    worst[2] < 0.05 && worst[2] < 0.15 * worst[1],
                    "{legs}, {} from {}, {limit}: {worst:?}",
                    sector.i(),
                    sector.j
                );
                checked += 1;
                largest = largest.max(worst[2]);
            }
        }
    }
    println!("{checked} limits; at most {largest:.1e} is left at the last distance");
    assert!(checked > 90, "{checked}");
}

fn dump(jets: usize) -> Value {
    let name = ["pp_to_ll.json", "pp_to_llj.json", "pp_to_lljj.json"][jets];
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/nlo/mcatnlo")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}

fn numbers<const N: usize>(value: &Value) -> [f64; N] {
    std::array::from_fn(|n| number(&value[n]))
}

fn integers(value: &Value) -> Vec<i64> {
    list(value).iter().map(|v| v.as_i64().unwrap()).collect()
}

/// aMC@NLO's number for the entry a contribution is part of. The limits that replace the
/// counterterm in S are in one entry with the counter-events.
fn entry_type(m: &MatchedContribution) -> u64 {
    let of_term = |term| match term {
        Term::Event => 1,
        Term::Born => 2,
        Term::Integrated => 3,
        Term::Virtual => 14,
        Term::Soft => 4,
        Term::Collinear | Term::CollinearRemnant => 5,
        Term::SoftCollinear | Term::SoftCollinearRemnant => 6,
    };
    let kind = of_term(m.contribution.term);
    match (m.part, m.event) {
        (Part::MonteCarlo { .. }, EventKind::S) => 12,
        (Part::MonteCarlo { .. }, EventKind::H) => 13,
        (Part::FixedOrder, EventKind::S) if kind == 1 => 11,
        (Part::Limit, EventKind::H) => kind + 4,
        _ => kind,
    }
}

/// `(coefficients, momentum fractions)` by entry type and sector.
type Entries = BTreeMap<(u64, u64), ([f64; 3], [f64; 2])>;

fn add(entries: &mut Entries, key: (u64, u64), c: [f64; 3], x: [f64; 2]) {
    let entry = entries.entry(key).or_insert(([0.0; 3], x));
    for (sum, c) in entry.0.iter_mut().zip(c) {
        *sum += c;
    }
}

/// The sector of the real process `real`, `i` last, whose `j` is this leg.
fn sector_index(process: &FksProcess, real: &[i64], j: usize) -> usize {
    let sectors = process.borns()[0].sectors().iter();
    let mut found = sectors
        .enumerate()
        .filter(|(_, s)| s.sector().real.pdg() == real && s.sector().j == j);
    let all = || -> Vec<_> {
        let sectors = process.borns()[0].sectors().iter().map(|s| s.sector());
        sectors.map(|s| (s.real.pdg().to_vec(), s.j)).collect()
    };
    let Some((index, _)) = found.next() else {
        panic!("{real:?} with j = {j} is not one of {:?}", all());
    };
    assert!(found.next().is_none());
    index
}

/// Below this `ξ` or `1 − y` MadGraph has a limit for the real matrix element, the soft one zero
/// for a radiated quark, and no kernel.
const NO_EVENT: f64 = 1e-6;
/// Below this in `ξ` or `1 − y` the real matrix element is compared to [`NEAR_CORNER`]: its
/// diagrams grow as `1/s_ij` and their sum as `1/√s_ij`, which leaves a relative error of
/// `ε (1 − y)^(−3/2)`, `3e-8` at the closest banked point with up to one jet.
const SINGULAR: f64 = 1e-5;
/// By the number of jets. With two, the reference's momenta are off ours by `3e-9` at one
/// point, and the matrix element here at those momenta by the `2.5e-6` that the
/// reference's is.
const NEAR_CORNER: [f64; 3] = [1e-7, 1e-7, 1e-5];

/// Every weight of every banked point: the coefficient of `1`, `ln μR²` and `ln μF²`, the
/// power of `g` and the momentum fractions of the real in both kinds of event, of the
/// counterterm, of the FKS counter-events with the limits, of those limits in H and of
/// the terms on Born kinematics; and the scales of S and H events, with the reference's
/// uniforms.
///
/// The measure of the Born is not in the dump; it is read off the entry of the Born, which
/// is no comparison therefore. The virtual is compared for the Born without a jet. The
/// terms on the event's kinematics are left out where MadGraph has their soft limit.
///
/// The counterterm is compared partner by partner too, as shares of their sum, in which a
/// wrong share of the colour flows cancels.
///
/// Catches a wrong value of any factor of any contribution, a contribution in the wrong
/// kind of event or present where aMC@NLO has none, densities at the wrong fraction, and
/// a wrong scale. Blind to what no banked point has: legs joined by both lines, Borns that
/// fail the cuts, and the partons of the densities.
#[test]
fn points_are_those_of_the_reference() {
    let mut worst: BTreeMap<(usize, u64, bool), Worst> = BTreeMap::new();
    let mut fractions = Worst::new("momentum fractions");
    let mut scales = ["scale, S", "scale, H", "scale, Born terms"].map(Worst::new);
    let mut by_partner = Worst::new("share of a partner in the counterterm");
    let mut closed = 0;
    let mut states: BTreeMap<String, usize> = BTreeMap::new();
    let mut left_out = 0;
    for jets in [0, 1, 2] {
        let document = dump(jets);
        let q2 = number(&document["scales"]["q_es"]).powi(2);
        for run in list(&document["runs"]) {
            let born_pdg = integers(&run["born_flavours"][0]);
            let legs = Legs::new(&born_pdg[..2], &born_pdg[2..]);
            // The Borns with two partons were generated one by one.
            let all = match jets {
                2 => vec![legs.clone()],
                _ => borns(jets as u32),
            };
            let provider: &dyn VirtualProvider = if jets == 0 { &QuarkLineProvider } else { &Left };
            let process = process(&all, &legs, jets as u32, 2, provider);
            let bound = process.bind();
            let matched = MatchedPoint::new(
                &bound,
                Modulations::default(),
                Arc::new(FromKinematics::new(COLLIDER_ENERGY)),
            );
            let mut scratch = MatchedScratch::default();
            for point in list(&run["points"]) {
                let what = format!("{} point {}", run["subprocess"], point["index"]);
                let momenta: Vec<Momentum> = list(&point["born_momenta"])
                    .iter()
                    .map(|p| {
                        let [e, x, y, z] = numbers(p);
                        Momentum::new(e, x, y, z)
                    })
                    .collect();
                let mut theirs = Entries::new();
                for w in list(&point["weights"]) {
                    let integer = |n: usize| w[n].as_u64().unwrap();
                    let (kind, sector, power) = (integer(1), integer(2), integer(4));
                    let on_born = [2, 3, 14, 15].contains(&kind);
                    let order = 2 * jets as u64 + if kind == 2 { 0 } else { 2 };
                    assert_eq!(power, order, "{what}, type {kind}");
                    let kind = if kind == 15 { 14 } else { kind };
                    let sector = if on_born { 0 } else { sector };
                    let c = [5, 6, 7].map(|n| number(&w[n]));
                    add(
                        &mut theirs,
                        (kind, sector),
                        c,
                        [8, 9].map(|n| number(&w[n])),
                    );
                }

                let uniforms: Vec<f64> = list(&point["x"]).iter().map(number).collect();
                let radiation: [f64; 3] = uniforms[uniforms.len() - 3..].try_into().unwrap();
                // The derivatives of ξ̂ and y by their uniforms, which average to one, are
                // in its terms on Born kinematics.
                let sampling = 4.0 * radiation[0] * radiation[1];
                let first = &point["sectors"][0]["kinematics"];
                let unit = BornDrawn {
                    born: 0,
                    momenta: &momenta,
                    fractions: ["x1_born", "x2_born"].map(|x| number(&first[x])),
                    measure: 1.0,
                };
                let parameters = Subtraction::default();
                let value = matched.born(&bound, &unit, &mut scratch);
                let mut out = Vec::new();
                matched.born_terms(
                    &bound,
                    &unit,
                    &value,
                    &parameters,
                    q2,
                    VirtualSample::Exact,
                    &mut scratch,
                    &mut out,
                );
                let measure =
                    theirs[&(2, 0)].0[0] / (out[0].contribution.coefficients.constant * sampling);
                let born = BornDrawn { measure, ..unit };
                for m in &mut out {
                    m.contribution.coefficients =
                        m.contribution.coefficients * (measure * sampling);
                }

                let mut ours = Entries::new();
                let mut record = |sector: u64, out: &[MatchedContribution]| {
                    for m in out {
                        let c = m.contribution;
                        assert_eq!(
                            c.coupling_power as usize,
                            2 * jets + if c.term == Term::Born { 0 } else { 2 }
                        );
                        let coefficients = c.coefficients;
                        let c3 = [coefficients.constant, coefficients.mu_r, coefficients.mu_f];
                        add(&mut ours, (entry_type(m), sector), c3, c.fractions);
                    }
                };
                record(0, &out);
                let mut survival = BTreeMap::new();
                // Entries with a counter-event of the FKS subtraction.
                let mut subtracted = BTreeSet::new();
                let mut of_born: Option<SectorShower> = None;
                let mut in_soft_limit = BTreeSet::new();
                let mut singular = BTreeSet::new();
                for sector in list(&point["sectors"]) {
                    let index = sector["sector"].as_u64().unwrap();
                    let what = format!("{what} sector {index}");
                    let passes = |key: &str| sector[key].as_u64() == Some(1);
                    assert!(passes("born_passes_cuts"));
                    let [i, j] = ["i", "j"].map(|leg| sector[leg].as_u64().unwrap() as usize);
                    let mut real = integers(&sector["pdg"]);
                    let radiated = real.remove(i - 1);
                    real.push(radiated);
                    let drawn = SectorDrawn {
                        sector: sector_index(&process, &real, if j < i { j - 1 } else { j - 2 }),
                        probability: number(&point["group_volume"]),
                        radiation,
                        tau_min: ((60.0 + 20.0 * jets as f64) / COLLIDER_ENERGY).powi(2),
                    };
                    let kinematics = bound.kinematics(&born, &drawn);
                    let mut out = Vec::new();
                    let shower = matched.sector_terms(
                        &bound,
                        &born,
                        Some(&value),
                        &drawn,
                        &kinematics,
                        passes("real_passes_cuts"),
                        Wanted::Both,
                        &parameters,
                        q2,
                        &mut scratch,
                        &mut out,
                    );
                    record(index, &out);
                    survival.insert(index, no_emission(shower.hardness));
                    if number(&sector["xi"]) >= NO_EVENT {
                        let partners = list(&sector["partners"]);
                        let theirs = partners.iter().map(|p| {
                            let open = p["luminosity"]["factor"].as_f64().unwrap_or(0.0);
                            closed += usize::from(open == 0.0 && number(&p["mc"]) != 0.0);
                            (
                                p["partner"].as_u64().unwrap() as usize - 1,
                                open * number(&p["mc"]),
                            )
                        });
                        let theirs: BTreeMap<usize, f64> = theirs.collect();
                        let in_s = |partner: usize| {
                            let of = |m: &&MatchedContribution| {
                                m.event == EventKind::S && m.part == Part::MonteCarlo { partner }
                            };
                            let found = out.iter().filter(of);
                            found
                                .map(|m| m.contribution.coefficients.constant)
                                .sum::<f64>()
                        };
                        let ours: BTreeMap<usize, f64> = theirs
                            .keys()
                            .map(|&partner| (partner, in_s(partner)))
                            .collect();
                        let [total, want_total] = [&ours, &theirs].map(|m| m.values().sum::<f64>());
                        for (partner, want) in theirs {
                            if want_total != 0.0 {
                                let got = ours[&partner] / total;
                                by_partner.add_scaled(got, want / want_total, 1.0, &what);
                            }
                        }
                    }
                    let counter_events = out.iter().filter(|m| m.part == Part::FixedOrder);
                    subtracted.extend(counter_events.map(|m| (entry_type(m), index)));
                    let corner = number(&sector["xi"]).min(1.0 - number(&sector["y"]));
                    if corner < NO_EVENT {
                        in_soft_limit.insert(index);
                    } else if corner < SINGULAR {
                        singular.insert(index);
                    }
                    *states
                        .entry(format!("{:?}", shower.counterterm))
                        .or_default() += 1;
                    let vetoed = !sector["pt_hard"].is_null();
                    assert_eq!(shower.counterterm == Counterterm::Vetoed, vetoed, "{what}");
                    of_born.get_or_insert(shower);
                    let draw = number(&sector["draws"][0]["r"]).max(0.0);
                    if number(&sector["xi"]) < NO_EVENT {
                        continue;
                    }
                    for scale in list(&sector["scales"]) {
                        let (kind, worst) = match scale["h_event"].as_u64() {
                            Some(0) => (EventKind::S, 0),
                            _ => (EventKind::H, 1),
                        };
                        let want = number(&scale["scalup"]);
                        scales[worst].add(shower.written(kind, draw), want, &what);
                    }
                }
                let n_body = &point["n_body"];
                let want = list(&n_body["scales"])
                    .iter()
                    .find(|s| s["h_event"] == 0)
                    .unwrap();
                let draw = number(&n_body["draws"][0]["r"]).max(0.0);
                let got = of_born.unwrap().written_for_born(draw);
                scales[2].add(got, number(&want["scalup"]), &what);

                let keys: BTreeSet<_> = ours.keys().chain(theirs.keys()).copied().collect();
                for key in keys {
                    if key.0 == 14 && jets > 0 {
                        continue;
                    }
                    if [1, 11, 12, 13].contains(&key.0) && in_soft_limit.contains(&key.1) {
                        left_out += 1;
                        continue;
                    }
                    let what = format!("{what}, type {} sector {}", key.0, key.1);
                    let zero = ([0.0; 3], [0.0; 2]);
                    let got = ours.get(&key).unwrap_or(&zero);
                    let want = theirs.get(&key).unwrap_or(&zero);
                    let mut size = want.0.iter().fold(0.0, |m: f64, c| m.max(c.abs()));
                    // The entries proportional to `Π`.
                    let only_limits = [4, 5, 6].contains(&key.0) && !subtracted.contains(&key);
                    if [1, 8, 9, 10, 12, 13].contains(&key.0) || only_limits {
                        size *= loss_of_digits(survival[&key.1]);
                    }
                    let close = [1, 11].contains(&key.0) && singular.contains(&key.1);
                    let entry = worst.entry((jets, key.0, close)).or_insert_with(|| {
                        let near = if close { ", near a corner" } else { "" };
                        Worst::new(format!("{jets} jets, type {:2}{near}", key.0))
                    });
                    for (got, want) in got.0.iter().zip(want.0) {
                        entry.add_scaled(*got, want, size, &what);
                    }
                    for (got, want) in got.1.iter().zip(want.1) {
                        fractions.add(*got, want, &what);
                    }
                }
            }
        }
    }
    println!("counterterms: {states:?}; {left_out} terms at events in MadGraph's soft limit");
    println!("{closed} counterterms with a momentum fraction above one");
    assert_eq!(by_partner.assert_below(1e-10), 341);
    assert_eq!(closed, 71);
    let mut nonzero: Vec<usize> = worst
        .iter()
        .map(|((jets, _, close), w)| w.assert_below(if *close { NEAR_CORNER[*jets] } else { 1e-9 }))
        .collect();
    nonzero.extend(
        [&fractions]
            .into_iter()
            .chain(&scales)
            .map(|w| w.assert_below(1e-9)),
    );
    let expected = [
        30, 20, 40, 15, 52, 22, 5, 4, 4, 16, 10, 10, 20, 119, 54, 162, 48, 186, 51, 12, 9, 9, 37,
        8, 74, 74, 163, 89, 267, 75, 317, 81, 24, 18, 18, 82, 19, 75, 75, 3600, 446, 446, 163,
    ];
    assert_eq!(nonzero, expected, "nonzero references");
    assert_eq!(left_out, 21);
}

//! Every ingredient of the subtraction against aMC@NLO's own values at single points:
//! `validation/nlo/fks/points.json`, whose `records` and `notes` entries define the fields.
//!
//! Each comparison takes its inputs from the reference, the output of one step being the
//! input of the next, so a disagreement stays where it arises.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::Value;

use super::limits::{self, LinkedBorn, Measure, PointMeasures, Splitting, Subtraction};
use super::nbody::{born_prefactor, integrated, ScaleCoefficients};
use super::remnant::{self, RemnantPrefactors};
use super::test_support::Momentum;
use crate::helas::eval::{BoundAmplitude, ScratchSpace};
use crate::nlo::dipole::kernels::{FinalSplitting, InitialSplitting};
use crate::nlo::insertion::kernels::Parton;
use crate::nlo::subtraction::{Legs, Subprocesses, SubtractionScratch, GLUON};
use crate::ufo::slha::ParamCard;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

/// The bottom is massive in the reference's model.
const N_F: u32 = 4;

const KINEMATICS: [&str; 4] = ["event", "soft", "collinear", "soft_collinear"];

/// Entry types of `weights`.
const REAL: u64 = 1;
const BORN: u64 = 2;
const INTEGRATED: u64 = 3;
const SOFT: u64 = 4;
const COLLINEAR: u64 = 5;
const SOFT_COLLINEAR: u64 = 6;
#[cfg(feature = "extended-validation")]
const VIRTUAL: u64 = 14;

fn read(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/nlo")
        .join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The reference's parameters, but for the strong coupling.
fn card() -> ParamCard {
    read("amcatnlo/param_card.dat").parse().unwrap()
}

fn numbers(value: &Value) -> Vec<f64> {
    let array = value.as_array().unwrap();
    array.iter().map(|v| v.as_f64().unwrap()).collect()
}

fn momenta(value: &Value) -> Vec<Momentum> {
    let array = value.as_array().unwrap();
    let of = |p: &Value| <[f64; 4]>::try_from(numbers(p)).unwrap();
    array
        .iter()
        .map(of)
        .map(|[e, x, y, z]| Momentum::new(e, x, y, z))
        .collect()
}

/// One configuration of a point.
struct Kinematics {
    measure: Measure,
    /// Of the event and the collinear configuration.
    momenta: Vec<Momentum>,
    sector_function: f64,
    sigma: f64,
}

/// A point, with legs counted from 0.
struct Point {
    name: String,
    i: usize,
    j: usize,
    splitting: Splitting,
    real: Vec<i64>,
    born_pdg: Vec<i64>,
    one_minus_y: f64,
    phi: f64,
    passes: [bool; 2],
    probability: f64,
    /// Of the sector, and `N(Born)/N(real)` for identical particles.
    symmetry: f64,
    identical: f64,
    enhance: f64,
    kinematics: [Option<Kinematics>; 4],
    born_momenta: Vec<Momentum>,
    partons: Vec<Option<Parton>>,
    born: f64,
    g2: f64,
    linked: Vec<f64>,
    /// `Q²`, `μR²`, `μF²`.
    scales: [f64; 3],
    record: Value,
}

/// `(i, j)` of the real process `pdg`, `i` being outgoing.
fn splitting(pdg: &[i64], i: usize, j: usize) -> Splitting {
    match (j < 2, pdg[i] == GLUON, pdg[j] == GLUON) {
        (true, true, false) => Splitting::Initial(InitialSplitting::QuarkToQuark),
        (true, true, true) => Splitting::Initial(InitialSplitting::GluonToGluon),
        (true, false, true) => Splitting::Initial(InitialSplitting::GluonToQuark),
        (true, false, false) => Splitting::Initial(InitialSplitting::QuarkToGluon),
        (false, true, false) => Splitting::Final(FinalSplitting::QuarkGluon),
        (false, true, true) => Splitting::Final(FinalSplitting::GluonGluon),
        (false, false, false) => Splitting::Final(FinalSplitting::QuarkAntiquark),
        (false, false, true) => panic!("a quark is not soft in the sector of a gluon"),
    }
}

impl Point {
    fn new(name: &str, record: &Value, sector: &Value, scales: [f64; 3]) -> Self {
        let integer = |v: &Value| v.as_i64().unwrap();
        let ij = &sector["ij"];
        let [i, j] = [0, 1].map(|n| ij[n].as_u64().unwrap() as usize - 1);
        let real: Vec<i64> = sector["real"]
            .as_array()
            .unwrap()
            .iter()
            .map(integer)
            .collect();
        let splitting = splitting(&real, i, j);
        let mut born_pdg = real.clone();
        born_pdg[j] = match splitting {
            Splitting::Initial(InitialSplitting::GluonToQuark) => -real[i],
            _ if splitting.mother() == Parton::Gluon => GLUON,
            _ => real[j],
        };
        born_pdg.remove(i);
        let parton = |&pdg: &i64| match pdg {
            GLUON => Some(Parton::Gluon),
            _ if pdg.abs() <= 6 => Some(Parton::Quark),
            _ => None,
        };
        let kinematics = KINEMATICS.map(|kind| {
            let entry = record["kin"].get(kind)?;
            let v = numbers(&entry["v"]);
            Some(Kinematics {
                measure: Measure {
                    xi: v[0],
                    xi_max: v[1],
                    range: v[2],
                    jacobian: v[3],
                    s: v[4],
                },
                momenta: entry.get("p").map(momenta).unwrap_or_default(),
                sector_function: entry["S"].as_f64().unwrap(),
                sigma: entry["sigma"].as_f64().unwrap(),
            })
        });
        let symmetry = numbers(&record["symmetry"]);
        let number = |key: &str| record[key].as_f64().unwrap();
        let born = &record["born"];
        Self {
            name: format!("{name} n = {}, sector {}", record["n"], record["sector"]),
            i,
            j,
            splitting,
            partons: born_pdg.iter().map(parton).collect(),
            real,
            born_pdg,
            one_minus_y: 1.0 - number("y"),
            phi: number("phi"),
            passes: [0, 1].map(|n| record["cuts"][n].as_bool().unwrap()),
            probability: number("probability"),
            symmetry: symmetry[0],
            identical: symmetry[3],
            enhance: number("enhance"),
            kinematics,
            born_momenta: momenta(&born["p"]),
            born: born["me2"].as_f64().unwrap(),
            g2: born["g"].as_f64().unwrap().powi(2),
            linked: record["links"]
                .as_array()
                .unwrap()
                .iter()
                .map(|link| link[2].as_f64().unwrap())
                .collect(),
            scales,
            record: record.clone(),
        }
    }

    fn measures(&self) -> PointMeasures {
        let [event, soft, collinear, soft_collinear] = [0, 1, 2, 3].map(|n| {
            let kinematics = self.kinematics[n].as_ref();
            kinematics.map_or(Measure::ABSENT, |k| k.measure)
        });
        PointMeasures {
            one_minus_y: self.one_minus_y,
            event,
            soft,
            collinear,
            soft_collinear,
        }
    }

    /// The power of `α_s` in the Born.
    fn born_power(&self) -> u32 {
        self.partons.iter().flatten().count() as u32 - 2
    }

    /// The Born, with links over `g_s²`. Those of a sector whose `i` is a quark are not in
    /// the reference.
    fn linked_born<'a>(&'a self, linked: &'a [f64]) -> LinkedBorn<'a> {
        LinkedBorn {
            momenta: &self.born_momenta,
            n_in: 2,
            partons: &self.partons,
            born: self.born,
            linked,
        }
    }

    fn links_over_g2(&self) -> Vec<f64> {
        self.linked.iter().map(|b| b / self.g2).collect()
    }

    /// The unit vector transverse to the mother along which `i` leaves her: down her
    /// meridian at `φ = 0`, along her azimuth at `π/2`; `(cos φ, sin φ)` about a beam.
    fn transverse(&self) -> Momentum {
        let (sin, cos) = self.phi.sin_cos();
        if self.splitting.is_initial() {
            return Momentum::new(0.0, cos, sin, 0.0);
        }
        let mother = &self.born_momenta[self.j];
        let k_t = mother.px().hypot(mother.py());
        let down = Momentum::new(
            0.0,
            mother.px() * mother.pz() / (k_t * mother.p3()),
            mother.py() * mother.pz() / (k_t * mother.p3()),
            -k_t / mother.p3(),
        );
        let around = Momentum::new(0.0, -mother.py() / k_t, mother.px() / k_t, 0.0);
        down * cos + around * sin
    }

    /// `k_i/E_i` of the soft configuration.
    fn soft_direction(&self) -> Momentum {
        let mother = &self.born_momenta[self.j];
        let axis = *mother * mother.p3().recip();
        let sin = (self.one_minus_y * (2.0 - self.one_minus_y)).sqrt();
        let n = axis * (1.0 - self.one_minus_y) + self.transverse() * sin;
        Momentum::new(1.0, n.px(), n.py(), n.pz())
    }

    /// The coefficients of 1, `ln μR²/Q²` and `ln μF²/Q²` of the `weights` of one kind,
    /// if there is such an entry.
    fn weight(&self, kind: u64) -> Option<[f64; 3]> {
        let weights = self.record["weights"].as_array().unwrap();
        let entry = weights.iter().find(|w| w[0].as_u64() == Some(kind))?;
        Some([3, 4, 5].map(|n| entry[n].as_f64().unwrap()))
    }

    /// Whether the reference's `σ̂` of the event is that of another process. Where a point
    /// has no term at all in its sector, the reference's code was last set to the sector of
    /// the n-body terms, and its real matrix element is that sector's.
    fn has_foreign_event(&self) -> bool {
        let kinds = [REAL, SOFT, COLLINEAR, SOFT_COLLINEAR];
        self.record["nbody_sector"] != self.record["sector"]
            && kinds.iter().all(|kind| self.weight(*kind).is_none())
    }

    /// Of a matrix element with one power of `α_s` more than the Born and couplings, the
    /// part without.
    fn stripped(&self) -> f64 {
        self.g2.powi(self.born_power() as i32 + 1).recip()
    }
}

/// All points of the reference.
fn points() -> Vec<Point> {
    // Some of the `poles`, which nothing here uses, are infinite, for which JSON has no
    // number.
    let text = read("fks/points.json").replace("-Infinity", "null");
    let document: Value = serde_json::from_str(&text).unwrap();
    let sectors: Value = serde_json::from_str(&read("fks/sectors.json")).unwrap();
    let mut points = Vec::new();
    for (variant, entry) in document["variants"].as_object().unwrap() {
        let scale = |key: &str| entry["scales"][key].as_f64().unwrap().powi(2);
        let scales = ["Q_ES", "mu_R", "mu_F"].map(scale);
        let process = entry["sector_table"].as_str().unwrap();
        for (directory, content) in entry["directories"].as_object().unwrap() {
            let table = &sectors["processes"][process][directory];
            for record in content["points"].as_array().unwrap() {
                let sector = &table[record["sector"].as_u64().unwrap() as usize - 1];
                let name = format!("{variant} {directory}");
                points.push(Point::new(&name, record, sector, scales));
            }
        }
    }
    assert!(points.len() > 300, "{} points", points.len());
    points
}

/// The largest deviation of each of several quantities, and where it is.
#[derive(Default)]
struct Worst(BTreeMap<String, (usize, f64, String)>);

impl Worst {
    /// Compares two numbers, over `scale` and over what the reference's `y`, which has 14
    /// digits, leaves of the digits of `1 − y`.
    fn scaled(&mut self, what: &str, got: f64, want: f64, scale: f64, point: &Point) {
        let off = (got - want).abs() / scale / (1.0 + 1e-3 / point.one_minus_y);
        let off = if off.is_nan() { f64::INFINITY } else { off };
        let entry = self.0.entry(what.to_string()).or_default();
        entry.0 += 1;
        if off >= entry.1 {
            entry.1 = off;
            entry.2 = format!("{}: {got:e} against {want:e}", point.name);
        }
    }

    /// Relative to the reference, which must not be zero unless both are.
    fn relative(&mut self, what: &str, got: f64, want: f64, point: &Point) {
        let scale = if got == want { 1.0 } else { want.abs() };
        self.scaled(what, got, want, scale, point);
    }

    fn coefficients(&mut self, what: &str, got: &ScaleCoefficients, want: [f64; 3], p: &Point) {
        let scale = want.iter().fold(0.0, |m: f64, c| m.max(c.abs()));
        let got = [got.constant, got.mu_r, got.mu_f];
        for (part, (got, want)) in ["1", "ln μR²", "ln μF²"].iter().zip(got.iter().zip(want)) {
            self.scaled(&format!("{what} × {part}"), *got, want, scale, p);
        }
    }

    /// Prints and judges.
    fn assert_below(&self, tolerance: f64) {
        for (what, (count, off, at)) in &self.0 {
            println!("{what}: {count} compared, worst {off:.1e} at {at}");
        }
        for (what, (_, off, at)) in &self.0 {
            assert!(*off <= tolerance, "{what}: off {off:.1e} at {at}");
        }
    }
}

/// `f_R, f_S, f_C, f_SC`, the remnants' `f_dc, f_1 … f_4` and the Born's `f_n`.
///
/// The reference prints the first nine without regard to whether the counter-event is
/// active; an inactive one is zero here, and has no entry among the `weights` there.
///
/// Catches any error in a prefactor, and a counter-event active elsewhere than the
/// reference's. Blind to `δ ≠ δ_S`, for which the reference has only one setting.
#[test]
fn prefactors_are_those_of_the_reference() {
    let parameters = Subtraction::default();
    let mut worst = Worst::default();
    let mut inactive = [0; 3];
    for point in &points() {
        let measures = point.measures();
        let f = parameters.prefactors(point.splitting, &measures);
        // The reference has the sector's symmetry factor in its prefactors.
        let bare = |key: &str| -> Vec<f64> {
            let printed = numbers(&point.record[key]);
            printed.iter().map(|f| f / point.symmetry).collect()
        };
        let want = bare("f");
        let active = [f.soft != 0.0, f.collinear != 0.0, f.soft_collinear != 0.0];
        let gluon = point.splitting.emits_a_gluon();
        let written = [
            (SOFT, active[0] && gluon),
            (COLLINEAR, active[1]),
            (SOFT_COLLINEAR, active[2] && gluon),
        ];
        for (kind, expected) in written {
            let has = point.weight(kind).is_some();
            assert_eq!(
                has,
                expected && point.passes[0],
                "{} type {kind}",
                point.name
            );
        }
        for (count, active) in inactive.iter_mut().zip(active) {
            *count += usize::from(!active);
        }
        if want[0] != 0.0 {
            worst.relative("f_R", f.real, want[0], point);
        }
        for (what, got, want, active) in [
            ("f_S", f.soft, want[1], active[0]),
            ("f_C", f.collinear, want[2], active[1]),
            ("f_SC", f.soft_collinear, want[3], active[2]),
        ] {
            if active {
                worst.relative(what, got, want, point);
            }
        }
        if point.splitting.is_initial() {
            let g = RemnantPrefactors::new(&parameters, &measures);
            let want = bare("f_deg");
            if active[1] {
                worst.relative("f_dc", g.collinear, want[0], point);
            }
            if active[2] {
                worst.relative("f_1", g.subtraction, want[1], point);
                worst.scaled("f_2", g.remainder, want[2], want[1], point);
                worst.scaled("f_3", g.log_remainder, want[3], want[1], point);
                worst.relative("f_1 + f_2", g.subtraction + g.remainder, want[4], point);
            }
        }
        if let Some(soft) = &point.kinematics[1] {
            // The sector it was picked with is in the Jacobian.
            let enhance = if point.passes[0] { point.enhance } else { 1.0 };
            let got = born_prefactor(&soft.measure) * point.probability * enhance;
            worst.relative("f_n", got, point.record["f_n"].as_f64().unwrap(), point);
        }
    }
    println!("inactive soft, collinear, soft-collinear counter-events: {inactive:?}");
    assert!(inactive.iter().all(|n| *n > 20));
    worst.assert_below(1e-11);
}

/// The soft and soft-collinear limits from the reference's Born and colour links.
///
/// Catches a wrong sign, factor or pair in the eikonal sum, and a direction of `i` that is
/// not that of the reference's `y` and `φ`, for each kind of emission.
#[test]
fn soft_limits_are_those_of_the_reference() {
    let mut worst = Worst::default();
    for point in &points() {
        let [_, soft, _, soft_collinear] = &point.kinematics;
        // The Born's identical particles are divided out of `B`, the real's are in `σ̂`.
        let to_real = point.g2 * point.identical;
        let kind = point.splitting;
        if let Some(limit) = soft_collinear {
            let got = to_real * limits::soft_collinear(kind, limit.measure.s, point.born);
            worst.relative(&format!("soft-collinear {kind:?}"), got, limit.sigma, point);
        }
        if let (Some(limit), true) = (soft, kind.emits_a_gluon()) {
            let linked = point.links_over_g2();
            let born = point.linked_born(&linked);
            let direction = point.soft_direction();
            let got = to_real * limits::soft(&born, point.j, &direction, point.one_minus_y);
            worst.relative(&format!("soft {kind:?}"), got, limit.sigma, point);
        }
    }
    assert!(worst.0.len() >= 11, "{:?}", worst.0.keys());
    worst.assert_below(1e-11);
}

/// Our matrix elements of one sector.
struct Amplitudes<'a> {
    model: &'a EvaluatedModel,
    subprocesses: Subprocesses,
}

/// The number of spin and colour states of the incoming partons.
fn average(incoming: &[i64]) -> f64 {
    let colors = |&pdg: &i64| if pdg == GLUON { 8.0 } else { 3.0 };
    4.0 * incoming.iter().map(colors).product::<f64>()
}

/// The matrix elements: the Born, its colour links, the real one at the event, and the
/// collinear limit with the spin-correlated Born of a gluon mother.
///
/// Catches a wrong kernel, `z` or average in the collinear limit, and in particular the
/// size, sign and azimuth of the spin correlation, for every kind of splitting; and shows
/// that the momenta and legs are read as the reference means them.
#[test]
fn matrix_elements_are_those_of_the_reference() {
    let mut model =
        EvaluatedModel::from_model_card(sm_model(SMRestrict::Default), &card()).unwrap();
    model
        .set_alpha_s(1.0 / (4.0 * std::f64::consts::PI))
        .unwrap();
    let mut worst = Worst::default();
    let mut azimuthal = BTreeMap::new();
    let points = points();
    let powers: BTreeSet<u32> = points.iter().map(Point::born_power).collect();
    for power in powers {
        let orders = BTreeMap::from([("QCD".into(), power), ("QED".into(), 2)]);
        let mut amplitudes = Amplitudes {
            model: &model,
            subprocesses: Subprocesses::new(&model, &orders),
        };
        let mut sectors: BTreeMap<_, Vec<&Point>> = BTreeMap::new();
        for point in points.iter().filter(|p| p.born_power() == power) {
            sectors
                .entry((&point.real, &point.born_pdg))
                .or_default()
                .push(point);
        }
        for points in sectors.values() {
            amplitudes.compare(points, &mut worst, &mut azimuthal);
        }
    }
    println!("largest share of the azimuthal term: {azimuthal:?}");
    assert_eq!(azimuthal.len(), 4);
    let foreign = points.iter().filter(|p| p.has_foreign_event());
    assert_eq!(foreign.count(), 5);
    assert!(azimuthal.values().all(|share| *share > 0.02));
    worst.assert_below(1e-9);
}

impl Amplitudes<'_> {
    /// `points` are of one real process and one Born.
    fn compare(
        &mut self,
        points: &[&Point],
        worst: &mut Worst,
        azimuthal: &mut BTreeMap<String, f64>,
    ) {
        let legs = |pdg: &[i64]| Legs::new(&pdg[..2], &pdg[2..]);
        let (real_pdg, born_pdg) = (&points[0].real, &points[0].born_pdg);
        let real = self.subprocesses.real(&legs(real_pdg)).unwrap();
        let real = real.bind(self.model).unwrap();
        let born = self.subprocesses.born(&legs(born_pdg)).unwrap().unwrap();
        let bound = BoundAmplitude::<f64>::bind(born.evaluator(), self.model);
        let correlations = born.correlations();
        let pairs = correlations.pairs();
        let mut scratch = ScratchSpace::default();
        for &point in points {
            let kind = point.splitting;
            let power = point.born_power() as i32;
            let to_born = point.g2.powi(power) / average(&born_pdg[..2]);
            let mut linked = vec![0.0; pairs.len()];
            let b = to_born
                * bound.eval_color_correlated_m2(
                    correlations,
                    &point.born_momenta,
                    &mut scratch,
                    &mut linked,
                );
            worst.relative("Born", b, point.born, point);
            for (got, want) in linked.iter().zip(&point.linked) {
                worst.relative("colour links", got * to_born * point.g2, *want, point);
            }
            // The final-state gluons are the only identical particles of the Born's.
            let gluons = born_pdg[2..].iter().filter(|p| **p == GLUON).count();
            assert!(gluons < 2, "the Born has identical particles");
            let to_real = point.identical;
            if let (Some(event), false) = (&point.kinematics[0], point.has_foreign_event()) {
                let m2 = real.eval_real(&event.momenta, &mut SubtractionScratch::default());
                let m2 = m2 * point.g2.powi(power + 1) / average(&real_pdg[..2]);
                let xi = event.measure.xi;
                let got = to_real * xi * xi * point.one_minus_y * m2;
                worst.relative("event", got, event.sigma, point);
            }
            if let Some(limit) = &point.kinematics[2] {
                let (k_i, k_j) = (&limit.momenta[point.i], &limit.momenta[point.j]);
                let z = if kind.is_initial() {
                    1.0 - limit.measure.xi
                } else {
                    k_j.e() / (k_i.e() + k_j.e())
                };
                let along_q = (kind.mother() == Parton::Gluon).then(|| {
                    let leg = born.evaluator().spin_correlated_leg(point.j).unwrap();
                    let q = point.transverse();
                    let momenta = &point.born_momenta;
                    let mut out = vec![0.0; pairs.len()];
                    to_born
                        * bound.eval_spin_correlated_m2(
                            correlations,
                            &leg,
                            &q,
                            momenta,
                            &mut scratch,
                            &mut out,
                        )
                });
                let limit_with = |along_q| {
                    let s = limit.measure.s;
                    to_real * point.g2 * limits::collinear(kind, z, s, point.born, along_q)
                };
                let got = limit_with(along_q);
                worst.relative(&format!("collinear {kind:?}"), got, limit.sigma, point);
                if along_q.is_some() {
                    let averaged = limit_with(Some(0.5 * point.born));
                    let share = azimuthal.entry(format!("{kind:?}")).or_insert(0.0);
                    *share = share.max((limit.sigma / averaged - 1.0).abs());
                }
            }
        }
    }
}

/// The terms the reference adds up, as functions of the scales: the event, the three
/// counter-events with the remnants, the Born, and the integrated counterterms.
///
/// Catches a wrong remnant or integrated term and a wrong sign or logarithm of `μR` or
/// `μF` in either, and a term put on the wrong configuration. In the sectors where `i` is
/// a quark the reference has no colour links to compute the integrated part from.
#[test]
fn weights_are_those_of_the_reference() {
    let parameters = Subtraction::default();
    let mut worst = Worst::default();
    for point in &points() {
        let measures = point.measures();
        let f = parameters.prefactors(point.splitting, &measures);
        let q2 = point.scales[0];
        // The reference's remnants have the averages and symmetries of the counterterms.
        let common = point.symmetry * point.enhance * point.stripped();
        let term = |n: usize, f: f64| {
            let kinematics = point.kinematics[n].as_ref();
            kinematics.map_or(0.0, |k| f * k.sector_function * k.sigma) * common
        };
        let constant = |constant: f64| ScaleCoefficients {
            constant,
            ..Default::default()
        };
        let remnants = |of: fn(
            &Subtraction,
            InitialSplitting,
            &PointMeasures,
            f64,
            f64,
        ) -> ScaleCoefficients| match point.splitting {
            Splitting::Initial(kind) => {
                of(&parameters, kind, &measures, q2, point.born)
                    * (point.g2 * point.identical * common)
            }
            Splitting::Final(_) => ScaleCoefficients::default(),
        };
        let mut compare = |kind: u64, what: &str, got: ScaleCoefficients| {
            if let Some(want) = point.weight(kind) {
                worst.coefficients(what, &got, want, point);
            }
        };
        compare(REAL, "real", constant(term(0, f.real)));
        compare(SOFT, "soft", constant(-term(1, f.soft)));
        let what = |name: &str| format!("{name} {:?}", point.splitting);
        let sum = constant(-term(2, f.collinear)) + remnants(remnant::collinear);
        compare(COLLINEAR, &what("collinear"), sum);
        let sum = constant(term(3, f.soft_collinear)) + remnants(remnant::soft_collinear);
        compare(SOFT_COLLINEAR, &what("soft-collinear"), sum);

        let f_n = point.record["f_n"].as_f64().unwrap() * point.g2 * point.stripped();
        compare(BORN, "Born", constant(f_n * point.born));
        if !point.linked.is_empty() {
            let linked = point.links_over_g2();
            let born = point.linked_born(&linked);
            let sum = integrated(&born, &parameters, q2, N_F, point.born_power());
            compare(INTEGRATED, "integrated", sum * f_n);
        }
    }
    worst.assert_below(1e-11);
}

/// The virtual at the Ellis–Sexton scale, from the one-loop engine, over the Born.
///
/// With a gluon among the partons the reference has loops of bottom and top quarks between
/// the `Z` and the gluons, which the engine leaves out. They are finite and need no
/// renormalisation, so their part does not depend on a scale: where the reference has the
/// same momenta at several scales, the deviation is the same at each. A lepton pair alone
/// has no such loop, and there the values are compared.
///
/// Catches a constant missing between the virtual's convention and that of the integrated
/// terms (without a jet), a wrong scale or a wrong coefficient of its logarithms, and a wrong
/// weight. It cannot see a constant, the same at all scales, that is missing only with a jet.
///
/// Needs `loop_sm` of the MadGraph submodule.
#[cfg(feature = "extended-validation")]
#[test]
fn virtuals_are_those_of_the_reference() {
    use super::nbody::one_loop;
    use super::test_support::loop_sm;
    use crate::oneloop::amplitude::provider::OneLoopProvider;

    let loop_model = loop_sm();
    let model = EvaluatedModel::from_model_card(loop_model.model().clone(), &card()).unwrap();
    let provider = OneLoopProvider::new(loop_model);
    let points = points();
    let mut without_jet = Worst::default();
    let mut scales = Worst::default();
    let mut largest_heavy_part = 0.0_f64;
    for power in [0, 1] {
        let orders = BTreeMap::from([("QCD".into(), power), ("QED".into(), 2)]);
        let mut subprocesses = Subprocesses::new(&model, &orders);
        let mut borns: BTreeMap<_, Vec<&Point>> = BTreeMap::new();
        for point in points.iter().filter(|p| p.born_power() == power) {
            borns.entry(&point.born_pdg).or_default().push(point);
        }
        for (pdg, points) in borns {
            let legs = Legs::new(&pdg[..2], &pdg[2..]);
            let born = subprocesses.born(&legs).unwrap().unwrap();
            let amplitude = provider.admit(born.diagrams(), &model).unwrap();
            // Of each point with a jet: its momenta, Q², and the reference less ours.
            let mut seen: Vec<(&Point, f64, f64)> = Vec::new();
            for point in points {
                let Some([want, ..]) = point.weight(VIRTUAL) else {
                    continue;
                };
                let q2 = point.scales[0];
                let f_n = point.record["f_n"].as_f64().unwrap();
                let unit = f_n * point.g2 * point.stripped() * point.born;
                let want = want / (unit * limits::ALPHA_S_OVER_2PI);
                let got = one_loop(&amplitude, &point.born_momenta, 1.0, q2);
                let got = got / limits::ALPHA_S_OVER_2PI;
                if power == 0 {
                    without_jet.scaled(&legs.to_string(), got, want, 1.0, point);
                    continue;
                }
                let heavy = want - got;
                largest_heavy_part = largest_heavy_part.max(heavy.abs());
                let twin = (seen.iter())
                    .find(|(p, q, _)| *q != q2 && same(&p.born_momenta, &point.born_momenta));
                if let Some((_, _, other)) = twin {
                    scales.scaled(&legs.to_string(), heavy, *other, 1.0, point);
                }
                seen.push((point, q2, heavy));
            }
        }
    }
    without_jet.assert_below(1e-9);
    scales.assert_below(1e-8);
    assert!(largest_heavy_part > 1.0, "no loops of heavy quarks");
}

/// Whether two sets of momenta are the same to the digits the reference writes.
#[cfg(feature = "extended-validation")]
fn same(a: &[Momentum], b: &[Momentum]) -> bool {
    let close = |x: f64, y: f64| (x - y).abs() < 1e-6;
    (a.iter().zip(b)).all(|(a, b)| {
        close(a.e(), b.e())
            && close(a.px(), b.px())
            && close(a.py(), b.py())
            && close(a.pz(), b.pz())
    })
}

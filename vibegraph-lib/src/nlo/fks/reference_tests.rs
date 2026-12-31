//! Sectors, maps and sector functions against aMC@NLO, record by record.
//!
//! `validation/nlo/fks/` holds the sector tables of its generated code and what
//! its integrator used at single points (`validation/madgraph/gen_fks_points.sh`
//! writes both; the records are described in the files). Every comparison takes
//! its inputs, a Born configuration and `(ξ, y, φ)`, from the reference, so one
//! piece is tested without the others. The reference has 14 digits.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::map::{Born, Emission, Kinematics, RadiationMap, RealPoint};
use super::sectors::{sectors, Sector};
use super::sfunction::SectorFunction;
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::subtraction::Legs;

type Momentum = LorentzVector<f64>;

const FLAVOURS: [i64; 4] = [1, 2, 3, 4];
const BEAM_ENERGY: f64 = 6500.0;
/// Lower edge of the lepton pair's mass window.
const MASS_MIN: f64 = 60.0;

fn read(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/nlo/fks")
        .join(name);
    let text = std::fs::read_to_string(&path).expect("the reference is committed");
    // Some of the `poles`, which nothing here reads, are written as `-Infinity`,
    // which is not JSON.
    serde_json::from_str(&text.replace("-Infinity", "null")).expect("the reference is JSON")
}

fn list(value: &Value) -> &[Value] {
    value.as_array().expect("an array")
}

fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().expect("an object").iter()
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn numbers(value: &Value) -> Vec<f64> {
    list(value).iter().map(number).collect()
}

fn integers(value: &Value) -> Vec<i64> {
    let integer = |v: &Value| v.as_i64().expect("an integer");
    list(value).iter().map(integer).collect()
}

fn momenta(value: &Value) -> Vec<Momentum> {
    list(value)
        .iter()
        .map(|p| {
            let p = numbers(p);
            Momentum::new(p[0], p[1], p[2], p[3])
        })
        .collect()
}

/// The Borns of a process of the reference, with aMC@NLO's orders of the legs.
fn borns(process: &str) -> Vec<Legs> {
    FLAVOURS
        .iter()
        .flat_map(|&q| [q, -q])
        .flat_map(|q| match process {
            "ll" => vec![Legs::new(&[q, -q], &[11, -11])],
            "llj" => vec![
                Legs::new(&[q, -q], &[11, -11, 21]),
                Legs::new(&[q, 21], &[q, 11, -11]),
                Legs::new(&[21, q], &[q, 11, -11]),
            ],
            other => panic!("no Borns for the process {other}"),
        })
        .collect()
}

/// `legs`, in aMC@NLO's order, with its leg `i` (from 1) moved to the end.
fn with_i_last<T>(mut legs: Vec<T>, i: usize) -> Vec<T> {
    let last = legs.remove(i - 1);
    legs.push(last);
    legs
}

/// The position here of aMC@NLO's leg `leg`, where its `i` is the leg `i`.
fn position(leg: usize, i: usize, n_real: usize) -> usize {
    match leg {
        leg if leg == i => n_real - 1,
        leg if leg < i => leg - 1,
        leg => leg - 2,
    }
}

/// `(i, j)` of a row of the sector table.
fn pair(row: &Value) -> (usize, usize) {
    let ij = integers(&row["ij"]);
    (ij[0] as usize, ij[1] as usize)
}

/// The sector here of one flavour copy of a row.
fn find<'a>(all: &'a [Sector], real: &[i64], (i, j): (usize, usize)) -> &'a Sector {
    let legs = with_i_last(real.to_vec(), i);
    let matching: Vec<_> = all
        .iter()
        .filter(|sector| sector.real.pdg() == legs && sector.j == position(j, i, real.len()))
        .collect();
    assert_eq!(matching.len(), 1, "({i}, {j}) of {real:?}");
    matching[0]
}

fn all_sectors(process: &str) -> Vec<Sector> {
    sectors(&borns(process), &FLAVOURS)
        .expect("massless Borns")
        .into_iter()
        .flat_map(|born| born.sectors)
        .collect()
}

/// The enumeration over whole processes against the generated code of every
/// subprocess directory: one sector for each flavour copy of each row and no
/// others, with the same denominator pairs and symmetry factor.
///
/// Catches any difference in the rules for these processes. Cannot see one that
/// needs two partons in the Born.
#[test]
fn sectors_are_those_of_the_generated_code() {
    let reference = read("sectors.json");
    for (process, directories) in entries(&reference["processes"]) {
        let all = all_sectors(process);
        let mut found = BTreeSet::new();
        for (directory, rows) in entries(directories) {
            for row in list(rows) {
                let (i, j) = pair(row);
                let copies: Vec<_> = match row.get("flavours") {
                    Some(copies) => list(copies).iter().map(integers).collect(),
                    None => vec![integers(&row["real"])],
                };
                for real in copies {
                    let sector = find(&all, &real, (i, j));
                    let what = format!("{directory}: ({i}, {j}) of {real:?}");
                    let mut pairs: Vec<_> = list(&row["pairs"])
                        .iter()
                        .map(|pair| {
                            let pair = integers(pair);
                            let [a, b] = [0, 1].map(|n| position(pair[n] as usize, i, real.len()));
                            (a.min(b), a.max(b))
                        })
                        .collect();
                    pairs.sort_unstable();
                    // Both orders of a pair of gluons are listed there.
                    pairs.dedup();
                    let mut ours = sector.singular_pairs.clone();
                    ours.sort_unstable();
                    assert_eq!(ours, pairs, "{what}");
                    assert_eq!(sector.multiplicity, number(&row["symmetry"]), "{what}");
                    assert_eq!(
                        Some(sector.is_soft_singular()),
                        row["color_links"].as_bool()
                    );
                    assert!(found.insert((real, i, j)), "{what}: twice");
                }
            }
        }
        assert_eq!(found.len(), all.len(), "{process}");
    }
}

/// One point of the reference.
struct Point<'a> {
    label: String,
    record: &'a Value,
    sector: Sector,
    /// aMC@NLO's position of `i`.
    i: usize,
    born: Vec<Momentum>,
    fractions: [f64; 2],
    /// The lower bound on `τ` of the event that the cuts imply.
    tau_min: f64,
}

/// Call `visit` with every point.
fn for_each_point(mut visit: impl FnMut(&Point)) {
    let table = read("sectors.json");
    let reference = read("points.json");
    let mut n_points = 0;
    for (variant, content) in entries(&reference["variants"]) {
        let process = content["sector_table"].as_str().expect("a name");
        let all = all_sectors(process);
        let jet: f64 = content["run_card"]["ptj"]
            .as_str()
            .and_then(|ptj| ptj.parse().ok())
            .expect("a jet cut");
        let least_energy = MASS_MIN + if process == "llj" { jet } else { 0.0 };
        for (directory, content) in entries(&content["directories"]) {
            for record in list(&content["points"]) {
                let sector = record["sector"].as_u64().expect("a sector") as usize;
                let row = &table["processes"][process][directory][sector - 1];
                let (i, j) = pair(row);
                let born = momenta(&record["born"]["p"]);
                let configurations = &record["kin"];
                // Minus the Born's rapidity in the laboratory.
                let rapidity = number(&configurations["event"]["v"][7]);
                let scale = born[0].e() / BEAM_ENERGY;
                visit(&Point {
                    label: format!("{variant} {directory} ({i}, {j}) n = {}", record["n"]),
                    record,
                    sector: find(&all, &integers(&row["real"]), (i, j)).clone(),
                    i,
                    born,
                    fractions: [scale * (-rapidity).exp(), scale * rapidity.exp()],
                    tau_min: (least_energy / (2.0 * BEAM_ENERGY)).powi(2),
                });
                n_points += 1;
            }
        }
    }
    assert_eq!(n_points, 319);
}

impl Point<'_> {
    fn map(&self) -> RadiationMap<'_> {
        RadiationMap::new(
            Born {
                momenta: &self.born,
                fractions: self.fractions,
            },
            self.sector.j,
        )
    }

    fn emission(&self) -> Emission {
        Emission {
            xi: number(&self.record["xi"]),
            one_minus_y: 1.0 - number(&self.record["y"]),
            phi: number(&self.record["phi"]),
        }
    }

    /// Momenta of a configuration in the order of legs here.
    fn momenta(&self, configuration: &Value) -> Vec<Momentum> {
        with_i_last(momenta(&configuration["p"]), self.i)
    }
}

/// Largest deviations seen, by quantity, so that a failure shows all of them.
#[derive(Default)]
struct Deviations(Vec<(String, f64, String, usize)>);

impl Deviations {
    fn add(&mut self, quantity: &str, got: f64, want: f64, scale: f64, label: &str) {
        let deviation = ((got - want) / scale).abs();
        let deviation = if deviation.is_nan() {
            f64::INFINITY
        } else {
            deviation
        };
        match self.0.iter_mut().find(|entry| entry.0 == quantity) {
            Some(entry) => {
                entry.3 += 1;
                if deviation > entry.1 {
                    (entry.1, entry.2) = (deviation, label.to_string());
                }
            }
            None => self.0.push((quantity.into(), deviation, label.into(), 1)),
        }
    }

    /// Assert that exactly the quantities of `limits` were compared, each as
    /// often as it says and within its tolerance.
    fn check(&self, limits: &[(&str, usize, f64)]) {
        let report: Vec<_> = self
            .0
            .iter()
            .map(|(quantity, deviation, label, n)| {
                format!("{quantity}: {n} values, largest deviation {deviation:.2e} at {label}")
            })
            .collect();
        assert_eq!(self.0.len(), limits.len(), "{report:#?}");
        for &(quantity, count, tolerance) in limits {
            let entry = self.0.iter().find(|entry| entry.0 == quantity);
            assert!(
                entry.is_some_and(|entry| entry.3 == count && entry.1 <= tolerance),
                "{quantity}, {count} within {tolerance}: {report:#?}"
            );
        }
    }
}

/// `ŝ`, `x₁`, `x₂` and the momenta of `ours` against a record of `kin`.
fn compare_configuration(
    seen: &mut Deviations,
    name: &str,
    point: &Point,
    ours: &RealPoint,
    theirs: &Value,
) {
    let v = numbers(&theirs["v"]);
    let label = &point.label;
    seen.add(&format!("{name} ŝ"), ours.s_hat, v[4], v[4], label);
    for (x, want) in ours.fractions.iter().zip(&v[5..7]) {
        seen.add(&format!("{name} x"), *x, *want, *want, label);
    }
    if theirs.get("p").is_some() {
        let want = point.momenta(theirs);
        assert_eq!(ours.momenta.len(), want.len());
        let root_s = v[4].sqrt();
        for (p, q) in ours.momenta.iter().zip(&want) {
            for (a, b) in [
                (p.e(), q.e()),
                (p.px(), q.px()),
                (p.py(), q.py()),
                (p.pz(), q.pz()),
            ] {
                seen.add(&format!("{name} momenta"), a, b, root_s, label);
            }
        }
    }
}

/// The maps at the reference's `(ξ, y, φ)`: momenta, `ŝ`, momentum fractions
/// and `ξ_max` of the event.
///
/// Catches a frame, an axis of `φ` or a leg order that differs from aMC@NLO's,
/// none of which an inverse or a volume sees. Cannot see the Jacobian.
#[test]
fn events_are_those_of_the_reference() {
    let mut seen = Deviations::default();
    for_each_point(|point| {
        let map = point.map();
        let emission = point.emission();
        let event = &point.record["kin"]["event"];
        compare_configuration(&mut seen, "event", point, &map.real(&emission), event);
        let xi_max = number(&point.record["xi_max"]);
        let ours = map.xi_max(emission.one_minus_y);
        seen.add("ξ_max", ours, xi_max, xi_max, &point.label);
    });
    seen.check(&[
        ("event ŝ", 319, 1e-10),
        ("event x", 638, 1e-10),
        ("event momenta", 7496, 1e-10),
        ("ξ_max", 319, 1e-11),
    ]);
}

/// The uniforms at which `map` draws the emission of the reference's event.
fn uniforms(point: &Point, map: &RadiationMap) -> [f64; 3] {
    let emission = point.emission();
    let draw = |r: [f64; 3]| map.point(r, point.tau_min).event.expect("an event");
    // 1 − y rises with its uniform.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if draw([0.5, middle, 0.0]).emission.one_minus_y < emission.one_minus_y {
            low = middle;
        } else {
            high = middle;
        }
    }
    let (xi_max, width) = (
        number(&point.record["xi_max"]),
        number(&point.record["delta"]),
    );
    let xi_hat = (emission.xi - (xi_max - width)) / width;
    let r_xi = ((xi_hat - 1e-6) / (1.0 - 1e-6)).sqrt();
    [r_xi, high, emission.phi / (2.0 * std::f64::consts::PI)]
}

/// The four kinematics of a draw: which of them exist, each one's `ξ`, `ξ_max`,
/// `Δ`, `ŝ`, momentum fractions and momenta, and the ratios of their measures
/// to the event's.
///
/// Catches `ξ_min` and the existence of counter-events under a cut on the event,
/// a counter-event at the wrong `ξ`, and any factor of the measure that differs
/// between configurations. The ratios cannot see a factor common to all four:
/// the Born's weight, the sampling and the range of `y`.
#[test]
fn counter_events_are_those_of_the_reference() {
    let mut seen = Deviations::default();
    let mut raised = 0;
    for_each_point(|point| {
        let map = point.map();
        let drawn = map.point(uniforms(point, &map), point.tau_min);
        let kin = &point.record["kin"];
        let theirs_event = numbers(&kin["event"]["v"]);
        raised += usize::from(theirs_event[1] != theirs_event[2]);
        let event = drawn.event.as_ref().expect("an event");
        for (name, ours) in [
            ("event", &drawn.event),
            ("soft", &drawn.soft),
            ("collinear", &drawn.collinear),
            ("soft_collinear", &drawn.soft_collinear),
        ] {
            let theirs = kin.get(name);
            assert_eq!(ours.is_some(), theirs.is_some(), "{}: {name}", point.label);
            let (Some(ours), Some(theirs)) = (ours, theirs) else {
                continue;
            };
            let Kinematics {
                real,
                emission,
                xi_max,
                width,
                measure,
            } = ours;
            let v = numbers(&theirs["v"]);
            let label = &point.label;
            compare_configuration(&mut seen, name, point, real, theirs);
            seen.add("ξ", emission.xi, v[0], v[1], label);
            seen.add("ξ_max", *xi_max, v[1], v[1], label);
            seen.add("Δ", *width, v[2], v[2], label);
            let ratio = v[3] / theirs_event[3];
            seen.add("J/J_event", measure / event.measure, ratio, ratio, label);
        }
    });
    assert_eq!(raised, 55, "points with ξ_min > 0");
    // Soft configurations have the Born's momenta and are stored without them.
    seen.check(&[
        ("event ŝ", 319, 1e-10),
        ("event x", 638, 1e-10),
        ("event momenta", 7496, 1e-10),
        ("soft ŝ", 264, 1e-12),
        ("soft x", 528, 1e-12),
        ("collinear ŝ", 319, 1e-10),
        ("collinear x", 638, 1e-10),
        ("collinear momenta", 7496, 1e-10),
        ("soft_collinear ŝ", 264, 1e-12),
        ("soft_collinear x", 528, 1e-12),
        ("ξ", 1166, 1e-11),
        ("ξ_max", 1166, 1e-11),
        ("Δ", 1166, 1e-11),
        ("J/J_event", 1166, 1e-11),
    ]);
}

/// `S` on the reference's own momenta of the event and in the three limits, and
/// the identical-particle ratio of the counterterms.
///
/// Catches the exponent, the plateaus of `h`, and a pair missing from or left in
/// a limit. Cannot see a Born with two partons.
#[test]
fn sector_functions_are_those_of_the_reference() {
    let mut seen = Deviations::default();
    for_each_point(|point| {
        let function = SectorFunction::new(&point.sector);
        let label = &point.label;
        let kin = &point.record["kin"];
        let symmetry = numbers(&point.record["symmetry"]);
        assert_eq!(point.sector.multiplicity, symmetry[0], "{label}");
        assert_eq!(point.sector.identical_ratio, symmetry[3], "{label}");
        for (name, configuration) in entries(kin) {
            let ours = match name.as_str() {
                "event" => function.event(&point.momenta(configuration)),
                "soft" => {
                    let soft = point.map().real(&Emission {
                        xi: 0.0,
                        ..point.emission()
                    });
                    function.soft(&soft.momenta, &soft.direction)
                }
                "collinear" => function.collinear(&point.momenta(configuration)),
                "soft_collinear" => function.soft_collinear(),
                other => panic!("no configuration {other}"),
            };
            let Some(want) = configuration.get("S") else {
                panic!("{label}: no S of the {name} configuration");
            };
            seen.add(&format!("{name} S"), ours, number(want), 1.0, label);
        }
    });
    seen.check(&[
        ("event S", 319, 1e-12),
        ("soft S", 264, 1e-12),
        ("collinear S", 319, 1e-12),
        ("soft_collinear S", 264, 1e-12),
    ]);
}

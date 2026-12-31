//! Whole points against aMC@NLO's: every entry of `weights` in
//! `validation/nlo/fks/points.json`, from a Born configuration, a sector and three
//! uniforms, with this library's own matrix elements throughout.
//!
//! The inputs taken from a record are the Born momenta and fractions, the uniforms
//! behind its `(ξ, y, φ)`, the measure of the Born (which the record does not state; it
//! is read off its n-body prefactor) and `g`.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::limits::Subtraction;
use super::map::{Born, RadiationMap};
use super::nbody::ScaleCoefficients;
use super::point::{measures, BornDrawn, BoundFks, FksProcess, FksScratch, SectorDrawn, Term};
use super::test_support::Momentum;
use crate::diagrams::DiagramSet;
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::nlo::insertion::LaurentCoefficients;
use crate::nlo::integrand::process::VirtualPoints;
use crate::nlo::integrand::process::{exchanged, legs_of};
use crate::nlo::subtraction::Legs;
use crate::nlo::virtuals::{QuarkLineProvider, VirtualAmplitude, VirtualProvider, VirtualRefusal};
use crate::phasespace::GEV2_TO_PB;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::{EvaluatedModel, UFOModel};

const FLAVOURS: [i64; 4] = [1, 2, 3, 4];
const BEAM_ENERGY: f64 = 6500.0;
/// Lower edge of the lepton pair's mass window.
const MASS_MIN: f64 = 60.0;

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/nlo")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn numbers(value: &Value) -> Vec<f64> {
    value.as_array().unwrap().iter().map(number).collect()
}

fn integers(value: &Value) -> Vec<i64> {
    let list = value.as_array().unwrap();
    list.iter().map(|v| v.as_i64().unwrap()).collect()
}

/// The Borns of the reference's processes, in its orders of the legs.
pub(in crate::nlo) fn borns(jets: u32) -> Vec<Legs> {
    if jets == 2 {
        return two_jet_borns();
    }
    let quarks = FLAVOURS.iter().flat_map(|&q| [q, -q]);
    quarks
        .flat_map(|q| match jets {
            0 => vec![Legs::new(&[q, -q], &[11, -11])],
            _ => vec![
                Legs::new(&[q, -q], &[11, -11, 21]),
                Legs::new(&[q, 21], &[q, 11, -11]),
                Legs::new(&[21, q], &[q, 11, -11]),
            ],
        })
        .collect()
}

/// Those of `p p > e+ e- j j`, whose incoming partons come from either beam.
fn two_jet_borns() -> Vec<Legs> {
    let model = sm_model(SMRestrict::Default);
    let card = "import model sm\ngenerate p p > e+ e- j j";
    let card = parse_proc_card(card, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    sets.iter()
        .flat_map(|set| {
            let legs = legs_of(set, &model);
            let other = set.mirrored.then(|| exchanged(&legs));
            std::iter::once(legs).chain(other)
        })
        .collect()
}

/// One Born with two partons for each way their lines run: two gluons, two pairs of quarks
/// with and without a flavour in common, two equal quarks, a quark and a gluon.
pub(in crate::nlo) fn two_parton_borns() -> Vec<Legs> {
    const PARTONS: [([i64; 2], [i64; 2]); 6] = [
        ([2, -2], [21, 21]),
        ([2, -2], [1, -1]),
        ([2, -2], [2, -2]),
        ([2, 2], [2, 2]),
        ([21, 2], [2, 21]),
        ([21, 21], [2, -2]),
    ];
    let mut all = borns(2);
    PARTONS
        .iter()
        .map(|(incoming, partons)| {
            let is_wanted = |legs: &Legs| {
                let (a, b) = legs.pdg().split_at(2);
                let mut found: Vec<i64> = b.iter().copied().filter(|p| p.abs() != 11).collect();
                let mut wanted = partons.to_vec();
                found.sort_unstable();
                wanted.sort_unstable();
                a == incoming && found == wanted
            };
            let at = all.iter().position(is_wanted).expect("a Born of two jets");
            all.swap_remove(at)
        })
        .collect()
}

/// `legs` with the one at aMC@NLO's position `i` moved to the end.
fn with_i_last(mut legs: Vec<i64>, i: usize) -> Vec<i64> {
    let last = legs.remove(i - 1);
    legs.push(last);
    legs
}

/// One point of the reference.
struct Point {
    label: String,
    jets: u32,
    /// Whether loops of bottom and top quarks are in its virtual.
    #[cfg(feature = "extended-validation")]
    heavy_loops: bool,
    /// The real subprocess with `i` last, and those of its flavour copies.
    real: Vec<i64>,
    copies: Vec<Vec<i64>>,
    j: usize,
    momenta: Vec<Momentum>,
    fractions: [f64; 2],
    tau_min: f64,
    /// `Q²`, `μR²`, `μF²`.
    scales: [f64; 3],
    record: Value,
}

fn points() -> Vec<Point> {
    let document: Value = serde_json::from_str(&read("fks/points.json")).unwrap();
    let table: Value = serde_json::from_str(&read("fks/sectors.json")).unwrap();
    let mut points = Vec::new();
    for (variant, entry) in document["variants"].as_object().unwrap() {
        let scale = |key: &str| number(&entry["scales"][key]).powi(2);
        let process = entry["sector_table"].as_str().unwrap();
        let jets = u32::from(process.starts_with("llj"));
        let ptj: f64 = entry["run_card"]["ptj"].as_str().unwrap().parse().unwrap();
        let least_energy = MASS_MIN + f64::from(jets) * ptj;
        for (directory, content) in entry["directories"].as_object().unwrap() {
            for record in content["points"].as_array().unwrap() {
                let sector = record["sector"].as_u64().unwrap() as usize;
                let row = &table["processes"][process][directory][sector - 1];
                let ij = integers(&row["ij"]);
                let [i, j] = [ij[0] as usize, ij[1] as usize];
                let momenta: Vec<Momentum> = record["born"]["p"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| {
                        let p = numbers(p);
                        Momentum::new(p[0], p[1], p[2], p[3])
                    })
                    .collect();
                // Minus the Born's rapidity in the laboratory.
                let rapidity = number(&record["kin"]["event"]["v"][7]);
                let x = momenta[0].e() / BEAM_ENERGY;
                let copies = row["flavours"].as_array().unwrap();
                points.push(Point {
                    label: format!("{variant} {directory} ({i}, {j}) n = {}", record["n"]),
                    jets,
                    #[cfg(feature = "extended-validation")]
                    heavy_loops: entry["heavy_loops_in_virtual"].as_bool().unwrap(),
                    real: with_i_last(integers(&row["real"]), i),
                    copies: copies.iter().map(|c| with_i_last(integers(c), i)).collect(),
                    j: if j < i { j - 1 } else { j - 2 },
                    momenta,
                    fractions: [x * (-rapidity).exp(), x * rapidity.exp()],
                    tau_min: (least_energy / (2.0 * BEAM_ENERGY)).powi(2),
                    scales: ["Q_ES", "mu_R", "mu_F"].map(scale),
                    record: record.clone(),
                });
            }
        }
    }
    assert_eq!(points.len(), 421);
    points
}

impl Point {
    /// The incoming partons of its flavour copies: of the real process, one entry for
    /// each copy, or of the Born with `mother` in the place of `j`, each pair once.
    fn incoming_copies(&self, of_the_born: bool, mother: i64) -> Vec<[i64; 2]> {
        let mut copies: Vec<_> = self.copies.iter().map(|c| [c[0], c[1]]).collect();
        if !of_the_born {
            return copies;
        }
        for (incoming, copy) in copies.iter_mut().zip(&self.copies) {
            if let Some(leg) = incoming.get_mut(self.j) {
                // A quark mother has the flavour of `j`, or that of `i` which `j` split
                // into together with her.
                *leg = match (mother, *leg) {
                    (21, _) => 21,
                    (_, 21) => -copy[copy.len() - 1],
                    (_, quark) => quark,
                };
            }
        }
        copies.sort_unstable();
        copies.dedup();
        copies
    }

    /// The uniforms behind the record's `(ξ, y, φ)`.
    fn uniforms(&self, map: &RadiationMap) -> [f64; 3] {
        let value = |key: &str| number(&self.record[key]);
        let one_minus_y = 1.0 - value("y");
        // 1 − y rises with its uniform.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..60 {
            let middle = 0.5 * (low + high);
            let event = map.point([0.5, middle, 0.0], self.tau_min).event;
            if event.expect("an event").emission.one_minus_y < one_minus_y {
                low = middle;
            } else {
                high = middle;
            }
        }
        let (xi_max, width) = (value("xi_max"), value("delta"));
        let xi_hat = (value("xi") - (xi_max - width)) / width;
        let r_xi = ((xi_hat - 1e-6) / (1.0 - 1e-6)).sqrt();
        [r_xi, high, value("phi") / (2.0 * PI)]
    }

    /// `[type, …]` of `weights`: the three coefficients, the power of `g` and the pb.
    fn weights(&self) -> BTreeMap<u64, ([f64; 3], u32, f64)> {
        let list = self.record["weights"].as_array().unwrap();
        list.iter()
            .map(|w| {
                let coefficients = [3, 4, 5].map(|n| number(&w[n]));
                let power = w[2].as_u64().unwrap() as u32;
                (w[0].as_u64().unwrap(), (coefficients, power, number(&w[6])))
            })
            .collect()
    }
}

/// aMC@NLO's number for the entry a term is part of.
fn entry_type(term: Term) -> u64 {
    match term {
        Term::Event => 1,
        Term::Born => 2,
        Term::Integrated => 3,
        Term::Soft => 4,
        Term::Collinear | Term::CollinearRemnant => 5,
        Term::SoftCollinear | Term::SoftCollinearRemnant => 6,
        Term::Virtual => VIRTUAL,
    }
}

const VIRTUAL: u64 = 14;

/// The sum of the contributions that make up one entry.
struct Entry {
    coefficients: ScaleCoefficients,
    power: u32,
    incoming: [i64; 2],
    fractions: [f64; 2],
}

/// The largest deviation of each quantity, and where it is.
#[derive(Default)]
struct Worst(BTreeMap<String, (usize, f64, String)>);

impl Worst {
    /// Relative to `scale`, and to what the reference's `y`, which has 14 digits, leaves
    /// of the digits of `1 − y`.
    fn add(&mut self, what: String, got: f64, want: f64, scale: f64, point: &Point) {
        let one_minus_y = 1.0 - number(&point.record["y"]);
        let off = (got - want).abs() / scale / (1.0 + 1e-3 / one_minus_y);
        let off = if off.is_nan() { f64::INFINITY } else { off };
        let entry = self.0.entry(what).or_default();
        entry.0 += 1;
        if off >= entry.1 {
            entry.1 = off;
            entry.2 = format!("{}: {got:e} against {want:e}", point.label);
        }
    }

    fn assert_below(&self, tolerance: f64) {
        for (what, (count, off, at)) in &self.0 {
            println!("{what}: {count} compared, worst {off:.1e} at {at}");
        }
        for (what, (_, off, at)) in &self.0 {
            assert!(*off <= tolerance, "{what}: off {off:.1e} at {at}");
        }
    }
}

/// `f(pdg, x, μF²)`. Without one, the entries that share the partons and momentum
/// fractions of the Born are compared in pb with the luminosity that its entry implies.
type Density<'a> = Option<&'a dyn Fn(i64, f64, f64) -> f64>;

/// Compares the points `select` accepts and returns how many entries of each type were.
/// The virtual is compared where `virtuals` says.
fn compare(
    model: &Arc<UFOModel>,
    provider: &dyn VirtualProvider,
    select: &dyn Fn(&Point) -> bool,
    virtuals: &dyn Fn(&Point) -> bool,
    density: Density,
    tolerance: f64,
) -> BTreeMap<u64, usize> {
    let card = read("amcatnlo/param_card.dat").parse().unwrap();
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();
    let points: Vec<Point> = points().into_iter().filter(select).collect();
    let mut worst = Worst::default();
    let mut counts = BTreeMap::new();
    for jets in [0, 1] {
        let points: Vec<&Point> = points.iter().filter(|p| p.jets == jets).collect();
        if points.is_empty() {
            continue;
        }
        let orders = BTreeMap::from([("QCD".into(), jets), ("QED".into(), 2)]);
        // The first flavour of each kind of the reference's directories.
        let used = |legs: &Legs| {
            points
                .iter()
                .any(|p| legs.pdg()[..2] == p.incoming_of_the_born())
        };
        let process =
            FksProcess::of_borns(&borns(jets), &used, &orders, &evaluated, provider).unwrap();
        let bound = process.bind();
        for point in points {
            compare_point(&bound, point, virtuals, density, &mut worst, &mut counts);
        }
    }
    println!("entries by type: {counts:?}");
    worst.assert_below(tolerance);
    counts
}

impl Point {
    /// The incoming partons of its Born, from the flavours of the sector.
    fn incoming_of_the_born(&self) -> [i64; 2] {
        let mut incoming = [self.real[0], self.real[1]];
        if self.j < 2 {
            let i = *self.real.last().unwrap();
            incoming[self.j] = match (incoming[self.j], i) {
                (parton, 21) => parton,
                (21, quark) => -quark,
                (_, _) => 21,
            };
        }
        incoming
    }
}

fn compare_point(
    bound: &BoundFks,
    point: &Point,
    virtuals: &dyn Fn(&Point) -> bool,
    density: Density,
    worst: &mut Worst,
    counts: &mut BTreeMap<u64, usize>,
) {
    let process = bound.process();
    let mut found = process.borns().iter().enumerate().flat_map(|(b, born)| {
        let sectors = born.sectors().iter().enumerate();
        sectors.filter_map(move |(s, term)| {
            let sector = term.sector();
            (sector.real.pdg() == point.real && sector.j == point.j).then_some((b, s))
        })
    });
    let (born, sector) = found.next().expect("the sector is one of the process's");
    assert!(found.next().is_none());
    let mother = process.borns()[born].sectors()[sector].sector().mother_pdg;

    let value = |key: &str| number(&point.record[key]);
    let configuration = Born {
        momenta: &point.momenta,
        fractions: point.fractions,
    };
    let map = RadiationMap::new(configuration, point.j);
    let radiation = point.uniforms(&map);
    let drawn = SectorDrawn {
        sector,
        probability: value("probability"),
        radiation,
        tau_min: point.tau_min,
    };
    let passes = [0, 1].map(|n| point.record["cuts"][n].as_bool().unwrap());
    let enhance = value("enhance");
    let kinematics = map.point(radiation, point.tau_min);
    // Its n-body terms have the derivatives of ξ̂ and y by their uniforms left in them,
    // which average to one.
    let sampling = 4.0 * radiation[0] * radiation[1];
    let measure = if kinematics.soft.is_some() {
        let s = (2.0 * point.momenta[0].e()).powi(2);
        let f_n = value("f_n") / if passes[0] { enhance } else { 1.0 };
        f_n * 2.0 * s / sampling
    } else {
        let jacobian = number(&point.record["kin"]["event"]["v"][3]);
        jacobian * value("probability") / kinematics.event.as_ref().unwrap().measure
    };
    let drawn_born = BornDrawn {
        born,
        momenta: &point.momenta,
        fractions: point.fractions,
        measure,
    };
    // The prefactors of the event and its counter-events from the map's own kinematics.
    // The reference has the sector's symmetry factor in them, and prints them whether or
    // not the counter-event is active.
    let one_minus_y = kinematics.event.as_ref().unwrap().emission.one_minus_y;
    let common = measure / drawn.probability;
    let splitting = process.borns()[born].sectors()[sector].splitting();
    let f =
        Subtraction::default().prefactors(splitting, &measures(&kinematics, one_minus_y, common));
    let symmetry = number(&point.record["symmetry"][0]);
    let printed = numbers(&point.record["f"]);
    for (what, got, want) in [
        ("f_R", f.real, printed[0]),
        ("f_S", f.soft, printed[1]),
        ("f_C", f.collinear, printed[2]),
        ("f_SC", f.soft_collinear, printed[3]),
    ] {
        if got != 0.0 {
            let want = want / symmetry;
            worst.add(what.into(), got, want, want.abs(), point);
        }
    }

    let [q2, mu_r2, mu_f2] = point.scales;
    let ours = bound.point(
        &drawn_born,
        &drawn,
        &Subtraction::default(),
        q2,
        &mut FksScratch::default(),
    );

    let mut entries: BTreeMap<u64, Entry> = BTreeMap::new();
    for c in &ours.contributions {
        // aMC@NLO leaves the term out where a cut fails.
        if !passes[usize::from(c.term == Term::Event)] {
            continue;
        }
        let nbody = c.sector.is_none();
        let factor = enhance * if nbody { sampling } else { 1.0 };
        let entry = entries.entry(entry_type(c.term)).or_insert(Entry {
            coefficients: ScaleCoefficients::default(),
            power: c.coupling_power,
            incoming: c.incoming,
            fractions: c.fractions,
        });
        entry.coefficients = entry.coefficients + c.coefficients * factor;
        assert_eq!(
            (entry.power, entry.incoming, entry.fractions),
            (c.coupling_power, c.incoming, c.fractions)
        );
    }
    let theirs = point.weights();
    assert!(
        entries.keys().eq(theirs.keys()),
        "{}: {:?} against {:?}",
        point.label,
        entries.keys(),
        theirs.keys()
    );

    let g = number(&point.record["born"]["g"]);
    // The weight in pb of a unit of luminosity, and the scale its error is measured by.
    let unit = |entry: &Entry| {
        let c = &entry.coefficients;
        let logs = [1.0, (mu_r2 / q2).ln(), (mu_f2 / q2).ln()];
        let parts = [c.constant, c.mu_r, c.mu_f];
        let size = parts
            .iter()
            .zip(logs)
            .map(|(c, l)| (c * l).abs())
            .sum::<f64>();
        let coupling = g.powi(entry.power as i32);
        (c.at(mu_r2, mu_f2, q2) * coupling, size * coupling)
    };
    let of_the_born = entries.get(&2).map(|born| theirs[&2].2 / unit(born).0);
    for (kind, ours) in &entries {
        if *kind == VIRTUAL && !virtuals(point) {
            continue;
        }
        let (want, power, pb) = &theirs[kind];
        assert_eq!(ours.power, *power, "{}", point.label);
        *counts.entry(*kind).or_default() += 1;
        let c = &ours.coefficients;
        let scale = want.iter().fold(0.0, |m: f64, c| m.max(c.abs()));
        let what = format!("{} jets, type {kind:2}", point.jets);
        for (part, (got, want)) in ["1", "ln μR²", "ln μF²"]
            .iter()
            .zip([c.constant, c.mu_r, c.mu_f].iter().zip(want))
        {
            worst.add(format!("{what} × {part}"), *got, *want, scale, point);
        }
        let on_the_born = [2, 3, VIRTUAL].contains(kind);
        let mut incoming = point.incoming_copies(on_the_born, mother);
        let l = match density {
            None => {
                let shares = entries.get(&2).is_some_and(|b| {
                    let near = |n: usize| (b.fractions[n] / ours.fractions[n] - 1.0).abs() < 1e-12;
                    b.incoming == ours.incoming && near(0) && near(1)
                });
                let (Some(l), true) = (of_the_born, shares) else {
                    continue;
                };
                // Copies that differ in the outgoing legs alone.
                let copies = incoming.len();
                incoming.sort_unstable();
                incoming.dedup();
                l * copies as f64 / incoming.len() as f64
            }
            Some(density) => {
                let product = |pdg: &[i64; 2]| {
                    let of = |leg: usize| density(pdg[leg], ours.fractions[leg], mu_f2);
                    of(0) * of(1)
                };
                incoming.iter().map(product).sum::<f64>() * GEV2_TO_PB
            }
        };
        let (value, size) = unit(ours);
        worst.add(
            format!("{what} in pb"),
            value * l,
            *pb,
            size * l.abs(),
            point,
        );
    }
}

/// No one-loop amplitude: zero, where the comparison leaves the virtual out.
pub(in crate::nlo) struct Left;

#[derive(Debug)]
struct Zero;

impl VirtualProvider for Left {
    fn amplitude(
        &self,
        _: &DiagramSet,
        _: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        Ok(Box::new(Zero))
    }
}

impl VirtualAmplitude for Zero {
    fn interference(&self, _: &[Momentum], _: f64, _: f64) -> LaurentCoefficients {
        LaurentCoefficients::default()
    }
}

/// Another provider's amplitudes, with no value where the first outgoing leg goes against
/// the first beam.
struct Forward(&'static dyn VirtualProvider);

#[derive(Debug)]
struct ForwardAmplitude(Box<dyn VirtualAmplitude>);

impl VirtualProvider for Forward {
    fn amplitude(
        &self,
        born: &DiagramSet,
        model: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        Ok(Box::new(ForwardAmplitude(self.0.amplitude(born, model)?)))
    }
}

impl VirtualAmplitude for ForwardAmplitude {
    fn interference(&self, momenta: &[Momentum], born: f64, mu_r2: f64) -> LaurentCoefficients {
        let mut v = self.0.interference(momenta, born, mu_r2);
        if momenta[2].pz() < 0.0 {
            v.finite = f64::NAN;
        }
        v
    }

    fn rounding_bound(&self, momenta: &[Momentum], _: f64, _: f64) -> f64 {
        if momenta[2].pz() < 0.0 {
            f64::INFINITY
        } else {
            0.0
        }
    }
}

/// A point that the provider has no value for has a zero virtual and is counted; no other
/// term changes.
///
/// Catches a `NaN` that reaches the weight, a point dropped with its Born, and a lost
/// point that is not counted.
#[test]
fn a_point_without_a_virtual_keeps_its_other_terms_and_is_counted() {
    let legs = Legs::new(&[2, -2], &[11, -11]);
    let orders = BTreeMap::from([("QCD".into(), 0), ("QED".into(), 2)]);
    let evaluated = EvaluatedModel::from_model(sm_model(SMRestrict::Default));
    let forward = Forward(&QuarkLineProvider);
    let providers: [&dyn VirtualProvider; 2] = [&QuarkLineProvider, &forward];
    let processes = providers.map(|provider| {
        FksProcess::of_borns(&borns(0), &|b| *b == legs, &orders, &evaluated, provider).unwrap()
    });
    let [whole, forward] = processes.each_ref().map(FksProcess::bind);
    let mut lost = 0;
    for n in 0..20 {
        let cos = f64::from(n) / 10.0 - 0.95;
        let sin = (1.0 - cos * cos).sqrt();
        let p = |e, x, z| Momentum::new(e, x, 0.0, z);
        let momenta = [
            p(50.0, 0.0, 50.0),
            p(50.0, 0.0, -50.0),
            p(50.0, 50.0 * sin, 50.0 * cos),
            p(50.0, -50.0 * sin, -50.0 * cos),
        ];
        let born = BornDrawn {
            born: 0,
            momenta: &momenta,
            fractions: [0.1; 2],
            measure: 1.0,
        };
        let [all, without] = [&whole, &forward].map(|bound| {
            let mut scratch = FksScratch::default();
            let value = bound.born_value(&born, &mut scratch);
            let mut terms = Vec::new();
            bound.born_terms(&born, &value, &Subtraction::default(), 1e4, &mut terms);
            terms
        });
        lost += u64::from(cos < 0.0);
        assert_eq!(all.len(), without.len());
        for (a, b) in all.iter().zip(&without) {
            assert_eq!(a.term, b.term);
            let gone = a.term == Term::Virtual && cos < 0.0;
            assert_ne!(a.coefficients.constant, 0.0);
            let want = if gone {
                ScaleCoefficients::default()
            } else {
                a.coefficients
            };
            assert_eq!(b.coefficients, want);
        }
    }
    let count = |evaluated, without_value| VirtualPoints {
        evaluated,
        without_value,
    };
    assert_eq!(whole.virtual_points(), count(20, 0));
    assert_eq!(forward.virtual_points(), count(20, lost));
}

/// Every entry of the 40 points of `p p → e⁺e⁻`, the virtual from the quark form factor.
///
/// Catches any error in assembling a point: a factor, a sign, an average, a term on the
/// wrong configuration, a counter-event present where aMC@NLO has none. In pb the
/// entries that share the Born's densities are checked against each other, so densities
/// at the wrong fraction are seen only by the test that reads the densities.
#[test]
fn drell_yan_points_are_those_of_the_reference() {
    let counts = compare(
        &sm_model(SMRestrict::Default),
        &QuarkLineProvider,
        &|p| p.jets == 0,
        &|_| true,
        None,
        1e-9,
    );
    assert_eq!(counts[&2], 40);
    assert_eq!(counts[&VIRTUAL], 40);
    assert_eq!(counts.len(), 7);
}

/// The same for the 381 points of `p p → e⁺e⁻ j`, but for the virtual.
///
/// With a parton in the Born this has in addition the outgoing `j`, the spin
/// correlations and the events whose Born fails the cuts; and one variant has three
/// different scales, without which the split into coefficients would not show in pb.
#[test]
fn one_jet_points_are_those_of_the_reference() {
    let counts = compare(
        &sm_model(SMRestrict::Default),
        &Left,
        &|p| p.jets == 1,
        &|_| false,
        None,
        1e-9,
    );
    assert_eq!(counts.len(), 6);
    println!("{counts:?}");
}

/// Whether the one-loop engine, which leaves out loops of bottom and top quarks, has the
/// virtual of a point: with a jet in the Born they contribute, between the `Z` and gluons.
#[cfg(feature = "extended-validation")]
fn has_massless_loops_only(point: &Point) -> bool {
    point.jets == 0 || !point.heavy_loops
}

/// Every entry of the variants whose virtual has massless loops only, the virtual from
/// the one-loop engine.
///
/// Catches what the test without it does, and a virtual of the wrong legs, scale or
/// normalisation. Needs `loop_sm` of the MadGraph submodule.
#[cfg(feature = "extended-validation")]
#[test]
fn points_with_the_engines_virtual_are_those_of_the_reference() {
    let loop_model = super::test_support::loop_sm();
    let model = loop_model.model().clone();
    let counts = compare(
        &model,
        &crate::oneloop::amplitude::provider::OneLoopProvider::new(loop_model),
        &has_massless_loops_only,
        &|_| true,
        None,
        1e-9,
    );
    assert_eq!(counts.len(), 7);
    assert_eq!(counts[&VIRTUAL], counts[&2]);
}

/// The weights in pb of all points, with the reference's parton densities at each term's
/// own partons and fractions.
///
/// Catches densities of the wrong parton or at the wrong fraction, which no comparison
/// of coefficients sees: the event, the collinear terms and the remnants each take them
/// elsewhere than the Born. The tolerance is that of the interpolation of the densities.
///
/// Needs the set `NNPDF23_lo_as_0130_qed` in `validation/pdf` and `loop_sm`.
#[cfg(feature = "extended-validation")]
#[test]
fn weights_in_pb_are_those_of_the_reference() {
    const SET: &str = "NNPDF23_lo_as_0130_qed";
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/pdf")
        .join(SET);
    let set = crate::pdf::PdfSet::load(&directory, SET)
        .unwrap_or_else(|e| panic!("{e}\nrun `validation/pdf/fetch.sh`"));
    let member = set.member(0).unwrap();
    let density = |pdg: i64, x: f64, q2: f64| member.xfx_q2(pdg as i32, x, q2) / x;
    let loop_model = super::test_support::loop_sm();
    let model = loop_model.model().clone();
    let counts = compare(
        &model,
        &crate::oneloop::amplitude::provider::OneLoopProvider::new(loop_model),
        &|_| true,
        &has_massless_loops_only,
        Some(&density),
        1e-6,
    );
    assert_eq!(counts.len(), 7);
}

//! The merging on whole points, against the integrand calls of an aMC@NLO run with
//! `ickkw = 3` in `validation/nlo/fxfx/points.json` (its `_comment` explains the fields,
//! `validation/madgraph/gen_fxfx_points.py` writes it).
//!
//! Each call is rebuilt from its momenta: the configuration and sector, the radiation
//! variables, the contributions of [`BoundFks::point`] with this library's matrix
//! elements, and on them the scales, cut, factors and first-order term of
//! [`Merging`]. The file does not state the measure of a point; it is read off the
//! prefactors printed *before* a Sudakov factor multiplies them.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;

use super::cluster::Clustering;
use super::scales::Kinematics;
use super::weights::{
    subtract_first_order, Clustered, HalfTransverseMass, MergedStart, Merging, MergingSettings,
    PointReweighting, Reweighting, Role,
};
use crate::coupling::alphas::{NLoop, RunningAlphaS, BMASS};
#[cfg(feature = "extended-validation")]
use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use crate::helas::repr::lorentz::LorentzVector;
use crate::nlo::fks::integrand::ScaleChoice;
use crate::nlo::fks::limits::Subtraction;
use crate::nlo::fks::map::{project, Born, RadiationMap, RealPoint};
use crate::nlo::fks::nbody::ScaleCoefficients;
use crate::nlo::fks::point::{
    measures, BornDrawn, BoundFks, FksProcess, SectorDrawn, Term, VirtualSample,
};
use crate::nlo::fks::point_tests::{borns, Left};
use crate::nlo::integrand::observable::FinalState;
use crate::nlo::mcatnlo::modulation::no_emission;
use crate::nlo::mcatnlo::point::{MatchedPoint, MatchedScratch, Modulations, Part, Wanted};
use crate::nlo::mcatnlo::reference_tests::loss_of_digits;
use crate::nlo::mcatnlo::scale::EventKind;
use crate::nlo::mcatnlo::start::{FromKinematics, StartPoint, StartingScales};
use crate::nlo::subtraction::Legs;
use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::{EvaluatedModel, UFOModel};

type Momentum = LorentzVector<f64>;

const COLLIDER_ENERGY: f64 = 13_000.0;

/// Momenta have 14 digits, and `1 − y` and small `ξ` lose some of them.
const KINEMATIC: f64 = 1e-9;

/// A Sudakov exponent, absolutely. MadGraph integrates a coupling interpolated in a
/// table; the smooth curve used here is off by up to this.
const EXPONENT: f64 = 2e-5;

/// The coupling itself, relatively, for the same reason.
const COUPLING: f64 = 3e-5;

const POINTS: &str = "fxfx/points.json";

/// Of Borns with two partons, in the same layout.
const POINTS_TWO_PARTONS: &str = "fxfx/points_two_partons.json";

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/nlo")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[derive(Deserialize)]
struct Reference {
    pair_mass_window: [f64; 2],
    weight_columns: Vec<String>,
    variants: BTreeMap<String, Variant>,
}

#[derive(Deserialize)]
struct Variant {
    ptj: f64,
    settings: Card,
    subprocesses: BTreeMap<String, Subprocess>,
}

#[derive(Deserialize)]
struct Card {
    maxjetflavor: i64,
    bwcutoff: f64,
    alpha_s_mz: f64,
    quark_masses: Vec<f64>,
}

#[derive(Deserialize)]
struct Subprocess {
    calls: Vec<Call>,
}

#[derive(Deserialize)]
struct Call {
    call: u64,
    #[serde(rename = "S")]
    born: Record,
    sectors: Vec<SectorRecord>,
    weights: Vec<Row>,
    /// What the provider of aMC@NLO returned.
    #[serde(default, rename = "virtual")]
    one_loop: Option<OneLoop>,
}

#[derive(Deserialize)]
struct OneLoop {
    /// Its own estimate, relative.
    accuracy: f64,
    alpha_s: f64,
    /// The finite part over the Born.
    over_born: f64,
}

#[derive(Deserialize)]
struct SectorRecord {
    fks: usize,
    #[serde(rename = "S")]
    born: Repeated,
    #[serde(rename = "H")]
    real: Option<Record>,
}

/// The Born's record as a sector repeats it.
#[derive(Deserialize)]
struct Repeated {
    prefactors: BTreeMap<String, [f64; 2]>,
}

#[derive(Deserialize)]
struct Record {
    pdg: Vec<i64>,
    momenta: Vec<[f64; 4]>,
    merges: Vec<Merge>,
    sudakov_applied: f64,
    expansion_applied: Option<f64>,
    shower_scale: f64,
    reference_scale: Option<f64>,
    cut: Option<Cut>,
    passes_all_cuts: Option<bool>,
    #[serde(default)]
    prefactors: BTreeMap<String, [f64; 2]>,
}

#[derive(Deserialize)]
struct Merge {
    /// The external legs merged so far, one bit each.
    legs: u32,
}

#[derive(Deserialize)]
struct Cut {
    partons: usize,
    jets: usize,
    min_scale: f64,
    pass: bool,
}

/// `type, fks, g_power, event, coef0, coefR, coefF, g_s, Q, mu_r, mu_f, weight`.
#[derive(Clone, Deserialize)]
struct Row(
    u32,
    usize,
    u32,
    String,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    f64,
    #[allow(dead_code)] f64,
);

/// Which of the reference's virtuals are compared.
#[derive(Clone, Copy, PartialEq)]
enum Virtuals {
    None,
    /// aMC@NLO draws one helicity of the virtual by its share of the Born, except at the
    /// first virtual of a run, which it sums. Without a parton the ratio of the two is the
    /// same for all, and with one only the first virtual can be compared.
    DrawnHelicity,
    /// Every one is summed.
    Summed,
}

/// What aMC@NLO's types of weight are.
fn role(kind: u32) -> Role {
    match kind {
        1 | 11 => Role::Real,
        12 => Role::MonteCarloS,
        13 => Role::MonteCarloH,
        2..=6 | 8..=10 | 14 | 15 => Role::Projected,
        other => panic!("weights of type {other}"),
    }
}

fn vectors(momenta: &[[f64; 4]]) -> Vec<Momentum> {
    let vector = |&[e, x, y, z]: &[f64; 4]| Momentum::new(e, x, y, z);
    momenta.iter().map(vector).collect()
}

/// The worst deviation of each compared quantity, and how often it was compared.
#[derive(Default)]
struct Worst(BTreeMap<String, (usize, f64, f64, String)>);

impl Worst {
    /// `off` is a deviation that may be at most `tolerance`.
    fn add(&mut self, what: impl Into<String>, off: f64, tolerance: f64, at: &str) {
        let off = if off.is_nan() { f64::INFINITY } else { off };
        let entry = self.0.entry(what.into()).or_default();
        entry.0 += 1;
        if off / tolerance >= entry.1 / entry.2.max(f64::MIN_POSITIVE) || entry.0 == 1 {
            (entry.1, entry.2, entry.3) = (off, tolerance, at.to_string());
        }
    }

    fn relative(&mut self, what: impl Into<String>, got: f64, want: f64, tolerance: f64, at: &str) {
        let at = format!("{at}: {got:e} against {want:e}");
        self.add(what, (got / want - 1.0).abs(), tolerance, &at);
    }

    fn count(&self, what: &str) -> usize {
        self.0.get(what).map_or(0, |entry| entry.0)
    }

    fn finish(&self) {
        for (what, (count, off, tolerance, at)) in &self.0 {
            println!("{what:<44} {count:>4}  worst {off:.1e} of {tolerance:.0e}  {at}");
        }
        for (what, (_, off, tolerance, at)) in &self.0 {
            assert!(off <= tolerance, "{what}: off {off:.1e} at {at}");
        }
    }
}

/// Everything one variant's calls are compared with.
struct Setup<'a> {
    bound: BoundFks<'a>,
    merging: Arc<Merging>,
    start: MergedStart,
    matched: MatchedPoint,
    coupling: RunningAlphaS,
    ptj: f64,
    mass_window: [f64; 2],
}

impl Setup<'_> {
    fn alpha_s(&self, q: f64) -> f64 {
        self.coupling.eval(q)
    }

    fn reweighting(&self, at: &Clustered) -> Reweighting {
        let coupling = self.coupling;
        self.merging
            .reweighting(at, &move |q| coupling.eval(q))
            .expect("an exponent")
    }

    /// Whether the pair's mass is in the window, the reference's only cut on leptons.
    fn accepts_pair(&self, pdg: &[i64], momenta: &[Momentum]) -> bool {
        let leptons = pdg.iter().zip(momenta).filter(|(pdg, _)| pdg.abs() == 11);
        let pair = leptons.fold(Momentum::new(0.0, 0.0, 0.0, 0.0), |sum, (_, p)| sum + *p);
        let mass = ((pair.e() + pair.pz()) * (pair.e() - pair.pz())
            - pair.px() * pair.px()
            - pair.py() * pair.py())
        .sqrt();
        (self.mass_window[0]..=self.mass_window[1]).contains(&mass)
    }

    /// The clustered configuration of a record against its cut, scales and factor.
    fn compare_record(
        &self,
        record: &Record,
        momenta: &[Momentum],
        clustered: &Clustered,
        worst: &mut Worst,
        what: &str,
        at: &str,
    ) -> Reweighting {
        let ours = self.reweighting(clustered);
        let lowest = clustered.fxfx.lowest();
        worst.relative(
            format!("{what} shower scale"),
            lowest,
            record.shower_scale,
            KINEMATIC,
            at,
        );
        if let Some(cut) = &record.cut {
            let got = &clustered.cut;
            assert_eq!(
                (got.partons, got.jets, got.passes),
                (cut.partons, cut.jets, cut.pass),
                "{at}: {what} cut"
            );
            let what = format!("{what} cut, smallest scale");
            worst.relative(what, got.lowest_scale, cut.min_scale, KINEMATIC, at);
        }
        // MadGraph's coupling below the b threshold is another curve; no such point
        // passes the merging cut.
        if lowest >= BMASS {
            let off = (ours.sudakov.factor() - record.sudakov_applied).abs();
            worst.add(format!("{what} Sudakov factor"), off, EXPONENT, at);
            if let Some(expansion) = record.expansion_applied {
                let off = (ours.sudakov.subtracted_first_order() - expansion).abs();
                worst.add(format!("{what} first-order term"), off, KINEMATIC, at);
            }
        }
        if let Some(passes) = record.passes_all_cuts {
            let got = clustered.cut.passes && self.accepts_pair(&record.pdg, momenta);
            assert_eq!(got, passes, "{at}: {what} passes");
        }
        ours
    }
}

/// Whether the merges are those of the record, which they are but for a tie: MadGraph
/// leaves it to round-off which end of the last propagator is merged.
fn same_history(record: &Record, history: &Clustering, at: &str) -> bool {
    let theirs = record.merges.iter().map(|merge| merge.legs);
    let ours = history.merges.iter().map(|merge| merge.legs);
    let same = theirs.eq(ours);
    assert!(same || history.tied(), "{at}: another history");
    same
}

/// `legs` without the entry `i`, which is appended at the end.
fn with_last<T: Clone>(legs: &[T], i: usize) -> Vec<T> {
    let mut legs = legs.to_vec();
    let last = legs.remove(i);
    legs.push(last);
    legs
}

/// The inverse of the uniforms' map at `one_minus_y`, for a Born that is above the
/// lower edge of the energy.
fn uniforms(map: &RadiationMap, xi: f64, one_minus_y: f64, phi: f64) -> [f64; 3] {
    const SHIFT: f64 = 1e-6;
    // The map's own shift of 1 − y is found from its value at the lower end.
    let at = |r_y: f64| {
        let event = map.point([0.5, r_y, 0.0], 0.0).event;
        event.expect("an event").emission.one_minus_y
    };
    let (low, high) = (at(0.0), at(1.0));
    let r_y = ((one_minus_y - low) / (high - low)).sqrt();
    let xi_hat = xi / map.xi_max(one_minus_y);
    let r_xi = ((xi_hat - SHIFT) / (1.0 - SHIFT)).sqrt();
    [r_xi, r_y, (phi / (2.0 * PI)).rem_euclid(1.0)]
}

/// A sector's draw as the record has it.
struct Rebuilt {
    /// Whether the prefactors depend on the rapidity of the Born, so that it is found.
    has_rapidity: bool,
    drawn: SectorDrawn,
    fractions: [f64; 2],
    sampling: f64,
}

/// The names of the prefactors of the event and its counter-events.
const PREFACTORS: [&str; 4] = ["f_r", "f_s", "f_c", "f_sc"];

/// Finds the sector's radiation variables, and what the file leaves out: the rapidity of
/// the Born, on which the range of `ξ` depends for an emission off a beam, and the
/// probability of the sector, which has to be that of one leg of those that can emit. The rapidity is the one that explains the ratios of the
/// printed prefactors best, and what remains is compared.
#[allow(clippy::too_many_arguments)]
fn rebuild(
    setup: &Setup,
    born: usize,
    sector: usize,
    momenta: &[Momentum],
    real: &[Momentum],
    record: &SectorRecord,
    symmetry: f64,
    f_born: f64,
    worst: &mut Worst,
    at: &str,
) -> Rebuilt {
    let term = &setup.bound.process().borns()[born].sectors()[sector];
    let j = term.sector().j;
    let tau = (2.0 * momenta[0].e() / COLLIDER_ENERGY).powi(2);
    let symmetric = [tau.sqrt(); 2];
    let projected = project(real, symmetric, j);
    for (a, b) in projected.momenta.iter().zip(momenta) {
        let off = (a.e() - b.e()).abs().max((a.px() - b.px()).abs());
        let off = off.max((a.pz() - b.pz()).abs()) / momenta[0].e();
        worst.add("projected Born", off, 1e-7, at);
    }
    let emission = projected.emission;
    let s = (2.0 * momenta[0].e()).powi(2);

    let printed: BTreeMap<&str, f64> = (PREFACTORS.iter())
        .filter_map(|&name| Some((name, record.born.prefactors.get(name)?[0] / symmetry)))
        .collect();
    let evaluate = |rapidity: f64| {
        let x = tau.sqrt();
        let fractions = [x * rapidity.exp(), x * (-rapidity).exp()];
        let map = RadiationMap::new(Born { momenta, fractions }, j);
        let r = uniforms(&map, emission.xi, emission.one_minus_y, emission.phi);
        let kinematics = map.point(r, 0.0);
        let sampling = 4.0 * r[0] * r[1];
        let measure = f_born * 2.0 * s / sampling;
        let one_minus_y = kinematics.event.as_ref()?.emission.one_minus_y;
        let of_point = measures(&kinematics, one_minus_y, measure);
        let f = Subtraction::default().prefactors(term.splitting(), &of_point);
        let ours = [f.real, f.soft, f.collinear, f.soft_collinear];
        // The probability of the sector is what the first of the four needs.
        let probability = ours[0] / printed["f_r"];
        let drawn = SectorDrawn {
            sector,
            probability,
            radiation: r,
            tau_min: 0.0,
        };
        let rebuilt = Rebuilt {
            has_rapidity: true,
            drawn,
            fractions,
            sampling,
        };
        Some((rebuilt, ours.map(|f| f / probability)))
    };
    // The file prints an inactive counter-event's prefactor too; here it is zero.
    let mismatch = |ours: &[f64; 4]| {
        (PREFACTORS.iter().zip(ours).skip(1))
            .filter(|(_, f)| **f != 0.0)
            .map(|(name, f)| (f / printed[name] - 1.0).abs())
            .fold(0.0, f64::max)
    };
    // At most points of a sector without its collinear counter-event the rapidity
    // changes nothing, and zero will do.
    let mut candidates = vec![0.0];
    if j < 2 {
        let edge = -0.5 * tau.ln();
        for (n, name) in PREFACTORS.iter().enumerate().skip(1) {
            let ratio = |y: f64| {
                let (_, ours) = evaluate(y)?;
                (ours[n] != 0.0 && ours[n].is_finite()).then(|| ours[n] / printed[name] - 1.0)
            };
            const STEPS: usize = 400;
            let at_step = |n: usize| edge * (2.0 * n as f64 / STEPS as f64 - 1.0);
            for n in 1..STEPS - 1 {
                let (mut low, mut high) = (at_step(n), at_step(n + 1));
                let (Some(a), Some(b)) = (ratio(low), ratio(high)) else {
                    continue;
                };
                if a * b > 0.0 {
                    continue;
                }
                for _ in 0..60 {
                    let middle = 0.5 * (low + high);
                    match ratio(middle) {
                        Some(m) if m * a > 0.0 => low = middle,
                        _ => high = middle,
                    }
                }
                candidates.push(high);
            }
        }
    }
    let off = |y: f64| evaluate(y).map_or(f64::INFINITY, |(_, ours)| mismatch(&ours));
    let best = (candidates.into_iter()).min_by(|a, b| off(*a).total_cmp(&off(*b)));
    let found = best.and_then(evaluate);
    let (mut rebuilt, ours) = found.unwrap_or_else(|| panic!("{at}: no event"));
    let elsewhere = [-0.25, 0.25].map(|part| off(part * tau.ln()));
    rebuilt.has_rapidity = j >= 2 || elsewhere.iter().all(|off| *off > 1e-10);
    for (name, f) in PREFACTORS.iter().zip(ours).skip(1) {
        if f != 0.0 {
            worst.relative(format!("prefactor {name}"), f, printed[name], KINEMATIC, at);
        }
    }
    rebuilt
}

fn half_transverse_mass(outgoing: &[Momentum]) -> f64 {
    HalfTransverseMass.ellis_sexton(&FinalState {
        colourless: outgoing,
        partons: &[],
    })
}

/// A virtual with two partons over the Born, relatively: loops of five propagators lose
/// more of the 14 digits of the momenta than trees.
const VIRTUAL: f64 = 1e-8;

/// How many times the change of a virtual under a rotation its rounding error may be.
const ROUNDING_MARGIN: f64 = 10.0;

/// The weight of the virtual over that of the Born with all momenta turned, which changes
/// it by rounding only.
fn virtual_over_born(setup: &Setup, drawn: &BornDrawn, q2: f64) -> f64 {
    let ((s1, c1), (s2, c2)) = (1.1_f64.sin_cos(), 0.7_f64.sin_cos());
    let turn = |p: &Momentum| {
        let (x, z) = (c1 * p.px() + s1 * p.pz(), c1 * p.pz() - s1 * p.px());
        let (y, z) = (c2 * p.py() + s2 * z, c2 * z - s2 * p.py());
        Momentum::new(p.e(), x, y, z)
    };
    let turned: Vec<Momentum> = drawn.momenta.iter().map(turn).collect();
    let drawn = BornDrawn {
        momenta: &turned,
        ..*drawn
    };
    let value = setup.bound.born_value(&drawn, &mut Default::default());
    let mut terms = Vec::new();
    let parameters = Subtraction::default();
    (setup.bound).born_terms(&drawn, &value, &parameters, q2, &mut terms);
    let of = |term: Term| {
        let found = terms.iter().find(|c| c.term == term);
        found.expect("a term on the Born").coefficients.constant
    };
    of(Term::Virtual) / of(Term::Born)
}

/// Compares one integrand call, and returns the types of its weights that were.
#[allow(clippy::too_many_lines)]
fn compare_call(
    setup: &Setup,
    name: &str,
    call: &Call,
    table: &serde_json::Value,
    virtual_is_known: bool,
    worst: &mut Worst,
) {
    let at = format!("{name} call {}", call.call);
    let process = setup.bound.process();
    let legs = |b: &usize| process.borns()[*b].legs().pdg() == call.born.pdg;
    let born = (0..process.borns().len()).find(legs).expect("a Born");
    let momenta = vectors(&call.born.momenta);
    let of_the_born = setup.merging.born(born, &momenta).expect("clusters");
    let history = setup.merging.history_of_born(born, &momenta);
    if !same_history(&call.born, &history, &at) {
        worst.add("calls with a tie that went the other way", 0.0, 1.0, &at);
        return;
    }
    let s = setup.compare_record(&call.born, &momenta, &of_the_born, worst, "S", &at);

    let f_born = call.born.prefactors.get("f_b").map(|f| f[0]);
    let q2 = half_transverse_mass(&momenta[2..]).powi(2);
    let power = 2 * process.born_power();
    // What aMC@NLO's multi-channel weight is, from the Born's own entry. A call whose Born
    // fails has none, nor has one whose sectors have no soft gluon; its first entry takes
    // the place, for the others to be compared with.
    let mut enhance = None::<(f64, Kinematics, bool)>;
    let mut nbody_done = false;
    let no_soft_gluon = (call.sectors.iter()).all(|s| {
        let i = table[s.fks - 1]["ij"][0].as_u64().unwrap() as usize - 1;
        s.real.as_ref().is_some_and(|h| h.pdg[i] != 21)
    });

    for sector_record in &call.sectors {
        let at = format!("{at} sector {}", sector_record.fks);
        let rows: Vec<&Row> = (call.weights.iter())
            .filter(|w| w.1 == sector_record.fks)
            .collect();
        let Some(real_record) = &sector_record.real else {
            panic!("{at}: a sector without its real configuration");
        };
        let row = &table[sector_record.fks - 1];
        let [i, j] = [0, 1].map(|n| row["ij"][n].as_u64().unwrap() as usize - 1);
        let j = if j > i { j - 1 } else { j };
        let pdg = with_last(&real_record.pdg, i);
        let real = with_last(&vectors(&real_record.momenta), i);
        let sectors = process.borns()[born].sectors();
        let sector = (sectors.iter())
            .position(|s| s.sector().real.pdg() == pdg && s.sector().j == j)
            .unwrap_or_else(|| panic!("{at}: no sector {pdg:?}, {j}"));

        let of_the_event = setup.merging.event(born, sector, &real).expect("clusters");
        // The record's legs are in another order than ours, which only `compare_record`
        // reads together with its own momenta.
        let h = setup.compare_record(
            real_record,
            &vectors(&real_record.momenta),
            &of_the_event,
            worst,
            "H",
            &at,
        );
        let point = PointReweighting {
            s: Some(s),
            h: Some(h),
        };

        let event = RealPoint {
            momenta: real.clone(),
            s_hat: 4.0 * real[0].e() * real[1].e(),
            fractions: [0.0; 2],
            direction: real[0],
            transverse: real[0],
            jacobian: 0.0,
        };
        let start = setup.start.start(&StartPoint {
            born: &process.borns()[born],
            momenta: &momenta,
            sector: sectors[sector].sector(),
            event: Some(&event),
        });
        let start = start.scales;
        worst.relative(
            "shower_S",
            start.s_event,
            call.born.shower_scale,
            KINEMATIC,
            &at,
        );
        worst.relative(
            "shower_H",
            start.h_event,
            real_record.shower_scale,
            KINEMATIC,
            &at,
        );
        if let Some(reference) = real_record.reference_scale {
            worst.relative("ref_H", start.h_reference, reference, 1e-7, &at);
        }

        // Which factor each prefactor was multiplied by.
        for (prefactor, [before, _]) in &sector_record.born.prefactors {
            let role = match prefactor.as_str() {
                "f_r" => Role::Real,
                "f_MC_S" => Role::MonteCarloS,
                "f_MC_H" => Role::MonteCarloH,
                _ => Role::Projected,
            };
            let after = real_record.prefactors.get(prefactor).map_or(0.0, |f| f[1]);
            let (_, factor) = point.of(role);
            let what = format!("factor on {prefactor}");
            worst.add(what, (factor - after / before).abs(), EXPONENT, &at);
        }

        // Scales of every entry, the Monte Carlo term's included.
        for row in &rows {
            let (scales, _) = point.of(role(row.0));
            let what = format!("type {:2}", row.0);
            worst.relative(format!("{what} μR"), scales.mu_r, row.9, KINEMATIC, &at);
            worst.relative(format!("{what} μF"), scales.mu_f, row.10, KINEMATIC, &at);
            let g = (4.0 * PI * setup.alpha_s(scales.mu_r)).sqrt();
            worst.relative(format!("{what} g_s"), g, row.7, COUPLING, &at);
            let outgoing = match role(row.0).scales() {
                Kinematics::S => &momenta[2..],
                Kinematics::H => &real[2..],
            };
            worst.relative(
                format!("{what} Q"),
                half_transverse_mass(outgoing),
                row.8,
                KINEMATIC,
                &at,
            );
        }

        // Sum of the coefficients of some types, with the sign of the event kept out.
        let entry = |kinds: &[u32]| -> Option<[f64; 3]> {
            let of_kind: Vec<_> = rows.iter().filter(|w| kinds.contains(&w.0)).collect();
            (!of_kind.is_empty()).then(|| {
                of_kind.iter().fold([0.0; 3], |sum, w| {
                    [sum[0] + w.4, sum[1] + w.5, sum[2] + w.6]
                })
            })
        };
        // The Monte Carlo term is one function in both kinds of event, but for the
        // factor.
        let one_by_one = |kind: u32| rows.iter().filter(move |w| w.0 == kind);
        for (in_s, in_h) in one_by_one(12).zip(one_by_one(13)) {
            assert_eq!((in_s.3.as_str(), in_h.3.as_str()), ("S", "H"), "{at}");
            let ratio = -point.of(Role::MonteCarloH).1 / point.of(Role::MonteCarloS).1;
            worst.relative(
                "Monte Carlo term, H over S",
                ratio,
                in_h.4 / in_s.4,
                2.0 * EXPONENT,
                &at,
            );
        }

        let born_passes = call.born.passes_all_cuts.expect("a verdict");
        let event_passes = real_record.passes_all_cuts.expect("a verdict");
        let Some(f_born) = f_born else {
            worst.add("sectors without a Born prefactor", 0.0, 1.0, &at);
            continue;
        };
        // A Born below the least energy the cuts allow has events and no counter-event,
        // and its own prefactor is printed without a meaning.
        let partons = (call.born.pdg.iter().skip(2))
            .filter(|pdg| pdg.abs() != 11)
            .count();
        let least = setup.mass_window[0] + setup.ptj * partons as f64;
        if 2.0 * momenta[0].e() < least {
            assert!(!born_passes && rows.iter().all(|w| w.0 == 1), "{at}");
            worst.add("sectors of a Born below the threshold", 0.0, 1.0, &at);
            continue;
        }
        let symmetry = row["symmetry"].as_f64().unwrap();
        let rebuilt = rebuild(
            setup,
            born,
            sector,
            &momenta,
            &real,
            sector_record,
            symmetry,
            f_born,
            worst,
            &at,
        );
        // One leg of those that can emit was drawn. What is found for it is the measure of
        // the emission over that which the Born's entry is spread with.
        if rebuilt.has_rapidity {
            // aMC@NLO lets one of several identical partons emit, and its symmetry factor is
            // for the others.
            let alike = |j: usize| (j.min(2), if j < 2 { 0 } else { call.born.pdg[j] });
            let emitters: BTreeSet<_> = sectors.iter().map(|s| alike(s.sector().j)).collect();
            worst.relative(
                "probability of the leg that emits",
                rebuilt.drawn.probability,
                1.0 / emitters.len() as f64,
                1e-7,
                &at,
            );
        }
        let root_s = 2.0 * momenta[0].e();
        let drawn_born = BornDrawn {
            born,
            momenta: &momenta,
            fractions: rebuilt.fractions,
            measure: f_born * 2.0 * root_s * root_s / rebuilt.sampling,
        };
        let mut scratch = MatchedScratch::default();
        let matched = &setup.matched;
        let value = born_passes.then(|| matched.born(&setup.bound, &drawn_born, &mut scratch));
        let mut contributions = Vec::new();
        let parameters = Subtraction::default();
        if let Some(value) = &value {
            matched.born_terms(
                &setup.bound,
                &drawn_born,
                value,
                &parameters,
                q2,
                VirtualSample::Exact,
                &mut scratch,
                &mut contributions,
            );
            let born_terms = contributions.iter_mut().map(|c| &mut c.contribution);
            subtract_first_order(born_terms, &s.sudakov);
        }
        let kinematics = setup.bound.kinematics(&drawn_born, &rebuilt.drawn);
        let (sector, event) = (rebuilt.drawn.sector, kinematics.event.as_ref());
        let survival =
            no_emission((matched.shower(&setup.bound, &drawn_born, sector, event)).hardness);
        matched.sector_terms(
            &setup.bound,
            &drawn_born,
            value.as_ref(),
            &rebuilt.drawn,
            &kinematics,
            event_passes,
            Wanted::Both,
            &parameters,
            q2,
            &mut scratch,
            &mut contributions,
        );

        // Per aMC@NLO's entry: the sum of ours, without the multi-channel weight.
        let mut ours: BTreeMap<u32, ScaleCoefficients> = BTreeMap::new();
        for m in &contributions {
            let c = &m.contribution;
            let in_s = m.event == EventKind::S;
            let kind = match (m.part, c.term) {
                (Part::MonteCarlo { .. }, _) if in_s => 12,
                (Part::MonteCarlo { .. }, _) => 13,
                (_, Term::Born) => 2,
                (_, Term::Virtual) => 14,
                (_, Term::Integrated) => 3,
                (_, Term::Event) if in_s => 11,
                (_, Term::Event) => 1,
                (_, Term::Soft) if in_s => 4,
                (_, Term::Soft) => 8,
                (_, Term::Collinear | Term::CollinearRemnant) if in_s => 5,
                (_, Term::Collinear | Term::CollinearRemnant) => 9,
                (_, Term::SoftCollinear | Term::SoftCollinearRemnant) if in_s => 6,
                (_, Term::SoftCollinear | Term::SoftCollinearRemnant) => 10,
            };
            assert_eq!(c.coupling_power, power + if kind == 2 { 0 } else { 2 });
            assert_eq!(Role::from(m), role(kind), "{m:?}");
            let (_, sudakov) = point.of(Role::from(m));
            let on_the_born = c.sector.is_none();
            let sampling = if on_the_born { rebuilt.sampling } else { 1.0 };
            let sum = ours.entry(kind).or_default();
            *sum = *sum + c.coefficients * (sudakov * sampling);
        }
        if let (Some(ours), Some(theirs)) = (ours.get(&2), entry(&[2])) {
            let is_exact = s.sudakov.exponent >= 0.0;
            enhance = Some((theirs[0] / ours.constant, Kinematics::S, is_exact));
        }
        let first = !std::mem::replace(&mut nbody_done, true);
        let own_born = ours.get(&2).map(|born| born.constant);
        for (kind, ours) in &ours {
            if (*kind == 14 && !virtual_is_known) || ([2, 3, 14].contains(kind) && !first) {
                continue;
            }
            let what = format!("type {kind:2}");
            let got = [ours.constant, ours.mu_r, ours.mu_f];
            if [2, 3].contains(kind) && no_soft_gluon {
                worst.add("calls without entries of the Born", 0.0, 1.0, &at);
                assert_eq!(entry(&[2, 3]), None, "{at}");
                continue;
            }
            // The approximant has an entry of its own, and the virtual's is the rest.
            let of_the_kind: &[u32] = if *kind == 14 { &[14, 15] } else { &[*kind] };
            let Some(want) = entry(of_the_kind) else {
                assert_eq!(got, [0.0; 3], "{at}: {what} is missing there");
                continue;
            };
            if *kind == 2 {
                worst.add(what, 0.0, 1.0, &at);
                continue;
            }
            // The collinear remnant depends on the range of ξ, and that on the rapidity.
            if [5, 9].contains(kind) && !rebuilt.has_rapidity {
                let what = format!("{what}, rapidity unknown");
                worst.add(what, 0.0, 1.0, &at);
                continue;
            }
            // Relative to an entry with the same factor a deviation of it drops out, and a
            // factor is exact where the exponent is cut off at zero.
            let factor = role(*kind).factor();
            let of_the_factor = match factor {
                Kinematics::S => &s,
                Kinematics::H => &h,
            };
            let is_exact = of_the_factor.sudakov.exponent >= 0.0;
            let Some((enhance, its_factor, it_is_exact)) = enhance else {
                enhance = Some((want[0] / got[0], factor, is_exact));
                worst.add("entries in the place of the Born's", 0.0, 1.0, &at);
                continue;
            };
            let size = want.iter().fold(0.0, |m: f64, c| m.max(c.abs()));
            let same = factor == Kinematics::S && its_factor == Kinematics::S;
            let exact = same || (is_exact && it_is_exact);
            let of_survival = [1, 8, 9, 10, 12, 13].contains(kind) && survival > 0.0;
            let loss = if of_survival {
                loss_of_digits(survival)
            } else {
                1.0
            };
            let powers = rows.iter().find(|w| w.0 == *kind).unwrap().2;
            assert_eq!(powers, power + 2);
            let mut rounding = 0.0;
            if let (14, Some(theirs), Some(own), Some(born)) =
                (*kind, &call.one_loop, own_born, entry(&[2]))
            {
                // Over the Born at the coupling of the provider's call.
                let units = 4.0 * PI * theirs.alpha_s;
                let over_born = got[0] / own * units;
                let off = (over_born - virtual_over_born(setup, &drawn_born, q2) * units).abs();
                rounding = (ROUNDING_MARGIN * off / over_born.abs())
                    .max(theirs.accuracy)
                    .max(VIRTUAL);
                println!(
                    "{at}: virtual over Born {over_born:.9} against {:.9}, rows {:.9} against {:.9}",
                    theirs.over_born,
                    got[0] / own,
                    want[0] / born[0],
                );
                worst.relative(
                    "virtual over Born",
                    over_born,
                    theirs.over_born,
                    rounding,
                    &at,
                );
                if rounding <= VIRTUAL {
                    worst.add("virtuals without loss of digits", 0.0, 1.0, &at);
                }
            }
            let tolerance = loss
                * if exact {
                    KINEMATIC.max(rounding)
                } else {
                    2.0 * EXPONENT
                };
            for (part, (got, want)) in ["1", "ln μR²", "ln μF²"].iter().zip(got.iter().zip(want))
            {
                let off = (got * enhance - want).abs() / size;
                let at = format!(
                    "{at}, Π {survival:.1e}: {:e} against {want:e}",
                    got * enhance
                );
                worst.add(format!("{what} × {part}"), off, tolerance, &at);
            }
        }
        for row in &rows {
            assert!(
                ours.contains_key(&if row.0 == 15 { 14 } else { row.0 }),
                "{at}: type {} is missing here",
                row.0
            );
        }
    }
}

/// The name of a variant, the variant, and the named subprocesses of one process.
type Group<'a> = (&'a str, &'a Variant, Vec<(&'a String, &'a Subprocess)>);

/// Runs over the calls of the Borns with `jets` partons in `points`.
fn compare(
    model: Arc<UFOModel>,
    provider: &dyn VirtualProvider,
    points: &str,
    jets: u32,
    virtuals: Virtuals,
) -> Worst {
    let reference: Reference = serde_json::from_str(&read(points)).unwrap();
    assert_eq!(reference.weight_columns[4..7], ["coef0", "coefR", "coefF"]);
    assert_eq!(
        reference.weight_columns[7..11],
        ["g_s", "Q", "mu_r", "mu_f"]
    );
    let (table, of) = match jets {
        0 => ("fks/sectors.json", "ll"),
        1 => ("fks/sectors.json", "llj_nobt"),
        _ if virtuals == Virtuals::Summed => ("fxfx/sectors.json", "two_partons_virtual"),
        _ => ("fxfx/sectors.json", "two_partons"),
    };
    let table: serde_json::Value = serde_json::from_str(&read(table)).unwrap();
    let table = &table["processes"][of];
    let card = read("amcatnlo/param_card.dat").parse().unwrap();
    let evaluated = EvaluatedModel::from_model_card(model, &card).unwrap();
    // The subprocesses with two partons were each generated alone, which decides the pairs
    // in the denominators of their sectors; the others together with all of their kind.
    let mut groups: Vec<Group> = Vec::new();
    for (variant, content) in &reference.variants {
        let mut of_the_jets = (content.subprocesses.iter())
            .filter(|(_, s)| s.calls[0].born.pdg.len() == 4 + jets as usize)
            .peekable();
        if jets == 2 {
            groups.extend(of_the_jets.map(|s| (variant.as_str(), content, vec![s])));
        } else if of_the_jets.peek().is_some() {
            groups.push((variant, content, of_the_jets.collect()));
        }
    }
    let mut worst = Worst::default();
    for (variant, content, subprocesses) in groups {
        let pdg = |s: &Subprocess| Legs::new(&s.calls[0].born.pdg[..2], &s.calls[0].born.pdg[2..]);
        let used: Vec<Legs> = subprocesses.iter().map(|(_, s)| pdg(s)).collect();
        let all = if jets == 2 { used.clone() } else { borns(jets) };
        let orders = BTreeMap::from([("QCD".into(), jets), ("QED".into(), 2)]);
        let process = &FksProcess::of_borns(
            &all,
            &|legs| used.contains(legs),
            &orders,
            &evaluated,
            provider,
        )
        .unwrap();
        let merging = Merging::new(
            process,
            MergingSettings {
                ptj: content.ptj,
                maxjetflavor: content.settings.maxjetflavor,
                bwcutoff: content.settings.bwcutoff,
                sudakov: true,
            },
        )
        .unwrap();
        assert_eq!(content.settings.quark_masses[4..], [4.7, 173.0]);
        let merging = Arc::new(merging);
        let start = MergedStart {
            merging: merging.clone(),
            unmerged: Arc::new(FromKinematics::new(COLLIDER_ENERGY)),
        };
        let bound = process.bind();
        let shared = Arc::new(start.clone());
        let setup = Setup {
            matched: MatchedPoint::new(&bound, Modulations::default(), shared),
            bound,
            merging,
            start,
            coupling: RunningAlphaS::new(content.settings.alpha_s_mz, NLoop::Two).unwrap(),
            ptj: content.ptj,
            mass_window: reference.pair_mass_window,
        };
        assert_eq!(setup.merging.cut().ptj(), setup.ptj);
        for (name, subprocess) in subprocesses {
            // The Borns with two partons have no sector in the file.
            let kind = |s: &str| s.trim_end_matches("_no_bt")[2..].to_string();
            let mut tables = table.as_object().unwrap().iter();
            let of_the_process = tables.find(|(directory, _)| kind(directory) == kind(name));
            let rows = of_the_process.map_or(&serde_json::Value::Null, |(_, rows)| rows);
            let mut summed = virtuals != Virtuals::None;
            for call in &subprocess.calls {
                let what = format!("{variant} {name}");
                compare_call(&setup, &what, call, rows, summed, &mut worst);
                summed &= jets == 0
                    || virtuals == Virtuals::Summed
                    || call.weights.iter().all(|w| w.0 != 14);
            }
        }
    }
    worst.finish();
    worst
}

/// Every call of the Born without a parton: scales, cut, factor and shower scales of both
/// configurations and every weight that is no Monte Carlo term, its virtual included.
///
/// Catches scales of the wrong configuration, an emission counted or not counted by the
/// cut, and an H event's scale or reference scale formed as with jets. Blind to the
/// Sudakov factors and their first order, which a Born without a parton does not have.
#[test]
fn calls_without_a_parton_are_those_of_the_reference() {
    let worst = compare(
        sm_model(SMRestrict::Default),
        &QuarkLineProvider,
        POINTS,
        0,
        Virtuals::DrawnHelicity,
    );
    assert!(worst.count("type  1 × 1") >= 4);
    assert!(worst.count("type 14 × 1") >= 4);
}

/// The same with one parton in the Born, but for the virtual: factors below one and
/// capped, either configuration cut by its scale or by its jets, unmatched quarks.
///
/// Catches in addition a term with the factor or the cut of the other configuration, a
/// first-order term missing, uncapped, of the wrong sign or without `Δ_S`, a cut that
/// counts an unmatched quark or lets a Born with an unresolved parton pass, and a
/// reference scale without the radiation's hardness. Blind to a smallest scale that is
/// not the first, and to the magnitude of an event whose Born fails.
#[test]
fn calls_with_one_parton_are_those_of_the_reference() {
    let worst = compare(
        sm_model(SMRestrict::Default),
        &Left,
        POINTS,
        1,
        Virtuals::None,
    );
    assert!(worst.count("type  3 × 1") >= 20);
    assert!(worst.count("type  1 × 1") >= 15);
    assert!(worst.count("Monte Carlo term, H over S") >= 40);
}

/// The Born configurations with two gluons: scales, cut and Sudakov factor.
///
/// The only ones here with a gluon line that branches, so the only ones to catch a wrong
/// splitting function of the gluon or its number of flavours. They have no emission and no
/// weights.
#[test]
fn calls_with_two_gluons_are_those_of_the_reference() {
    let worst = compare(
        sm_model(SMRestrict::Default),
        &Left,
        POINTS,
        2,
        Virtuals::None,
    );
    assert!(worst.count("S Sudakov factor") >= 5);
}

/// Every call of five Borns with two partons, with gluons and quarks of one and of two
/// flavours, but for the virtual: histories, scales, cut, factors and weights.
///
/// Catches in addition two resolved emissions in one Born, an unmatched quark next to a
/// matched parton, and a cut that asks for the wrong number of jets. Blind to what the
/// file does not state: which end of the last propagator is merged where round-off
/// decides, and the collinear terms of sectors whose prefactors hide the rapidity. Each
/// subprocess is a process of its own, so blind to the sectors of the whole
/// `p p > e+ e- j j`, whose partitions have more pairs.
#[test]
fn calls_with_two_partons_are_those_of_the_reference() {
    let model = sm_model(SMRestrict::Default);
    let worst = compare(model, &Left, POINTS_TWO_PARTONS, 2, Virtuals::None);
    assert_eq!(worst.count("calls with a tie that went the other way"), 1);
    assert_eq!(worst.count("S shower scale"), 44);
    assert_eq!(worst.count("H shower scale"), 97);
    for (what, least) in [
        ("S Sudakov factor", 40),
        ("type  1 × 1", 60),
        ("type  3 × 1", 30),
        ("type  4 × 1", 30),
        ("type  5 × 1", 50),
        ("type  9 × 1", 20),
        ("type 11 × 1", 50),
        ("type 12 × 1", 60),
        ("type 13 × 1", 60),
    ] {
        assert!(worst.count(what) >= least, "{what}: {}", worst.count(what));
    }
}

/// The calls with one parton with the virtual from the one-loop engine.
///
/// Catches in addition a virtual without `Δ_S` or that fails with the wrong cut. Needs
/// `loop_sm` of the MadGraph submodule.
#[cfg(feature = "extended-validation")]
#[test]
fn calls_with_the_engines_virtual_are_those_of_the_reference() {
    let loop_model = crate::nlo::fks::test_support::loop_sm();
    let model = loop_model.model().clone();
    let provider = crate::oneloop::amplitude::provider::OneLoopProvider::new(loop_model);
    let worst = compare(model, &provider, POINTS, 1, Virtuals::DrawnHelicity);
    assert_eq!(worst.count("type 14 × 1"), 6);
}

/// The calls of seven Borns with two partons with the virtual from the one-loop engine,
/// each summed over helicities: what the amplitude is, and its entry.
///
/// Catches in addition, for two resolved partons, a virtual without `Δ_S` or with the
/// wrong cut, and an amplitude that is wrong where the integral has its points. Blind to an
/// error below ten times the change under a rotation or below aMC@NLO's own, which are
/// above 1e-8 at a few points, most at several TeV. Needs `loop_sm` of the MadGraph submodule.
#[cfg(feature = "extended-validation")]
#[test]
fn calls_with_two_partons_and_the_engines_virtual_are_those_of_the_reference() {
    let loop_model = crate::nlo::fks::test_support::loop_sm();
    let model = loop_model.model().clone();
    let provider = crate::oneloop::amplitude::provider::OneLoopProvider::new(loop_model);
    let points = "fxfx/points_two_partons_virtual.json";
    let worst = compare(model, &provider, points, 2, Virtuals::Summed);
    assert_eq!(worst.count("type 14 × 1"), 54);
    assert_eq!(worst.count("virtual over Born"), 54);
    assert!(worst.count("virtuals without loss of digits") >= 48);
}

#[cfg(feature = "extended-validation")]
#[derive(Deserialize)]
struct MadLoop {
    processes: Vec<MadLoopProcess>,
}

#[cfg(feature = "extended-validation")]
#[derive(Deserialize)]
struct MadLoopProcess {
    process: String,
    variant: String,
    points: Vec<MadLoopPoint>,
}

#[cfg(feature = "extended-validation")]
#[derive(Deserialize)]
struct MadLoopPoint {
    mu_r: f64,
    momenta: Vec<[f64; 4]>,
    /// Over the Born, in units of `α_s/2π`.
    finite: f64,
}

/// The weight of the virtual over that of the Born, at MadLoop's points with two partons,
/// in the whole `p p > e+ e- j j` with its Borns of like flavours evaluated once.
///
/// Catches a wrong normalisation or power of the coupling on the way from the amplitude
/// to the weight, momenta given to the amplitude in another order than its legs, a mean
/// over the sampled amplitude that is not its value, and a Born that stands for one whose
/// quarks have other charges, which MadLoop's points would not show: they all have a
/// Born that is evaluated itself. Blind to the factor and the scales of the merging, which
/// the calls of the reference have, and to points near a soft or collinear limit.
#[cfg(feature = "extended-validation")]
#[test]
fn virtual_weights_with_two_partons_are_those_of_madloop() {
    let loop_model = crate::nlo::fks::test_support::loop_sm();
    let model = loop_model.model().clone();
    let provider = crate::oneloop::amplitude::provider::OneLoopProvider::new(loop_model);
    let card = read("../oneloop/madloop_reference.json");
    let reference: MadLoop = serde_json::from_str(&card).unwrap();
    let card = read("amcatnlo/param_card.dat").parse().unwrap();
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();
    let code = |name: &str| match name {
        "u" => 2,
        "u~" => -2,
        "d" => 1,
        "d~" => -1,
        "g" => 21,
        "e+" => -11,
        "e-" => 11,
        other => panic!("{other}"),
    };
    let wanted: Vec<(Vec<i64>, &MadLoopProcess)> = (reference.processes.iter())
        .filter(|p| p.variant == "nf4" && p.process.split(' ').count() == 7)
        .filter(|p| p.process.contains("e+ e-"))
        .map(|p| {
            let legs = p.process.split(' ').filter(|name| *name != ">");
            (legs.map(code).collect(), p)
        })
        .collect();
    assert_eq!(wanted.len(), 6);

    let card = parse_proc_card("generate p p > e+ e- j j", &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&card, &model).unwrap();
    let process = &FksProcess::folded(&sets, &evaluated, &provider).unwrap();
    for born in process.borns() {
        for map in born.copies() {
            let is_up_type = |pdg: i64| pdg % 2 == 0;
            let quarks = born.legs().pdg().iter().filter(|pdg| pdg.abs() <= 6);
            for &quark in quarks {
                let copy = map.apply(quark);
                assert_eq!(is_up_type(copy), is_up_type(quark), "{:?}", born.legs());
            }
        }
    }
    let copies = process.borns().iter().map(|b| b.copies().len());
    assert!(copies.sum::<usize>() > process.borns().len());

    let bound = process.bind();
    let mut worst = Worst::default();
    for (pdg, of_process) in wanted {
        let sorted = |legs: &[i64]| {
            let mut outgoing = legs[2..].to_vec();
            outgoing.sort_unstable();
            (legs[..2].to_vec(), outgoing)
        };
        // The Born that stands for it, and its flavours in it.
        let (born, legs) = (process.borns().iter().enumerate())
            .flat_map(|(n, born)| {
                let legs = born.legs().pdg();
                let copy = |map: &crate::nlo::fks::copies::FlavourMap| -> Vec<i64> {
                    legs.iter().map(|&pdg| map.apply(pdg)).collect()
                };
                (born.copies().iter().map(copy).map(move |legs| (n, legs))).collect::<Vec<_>>()
            })
            .find(|(_, legs)| sorted(legs) == sorted(&pdg))
            .unwrap_or_else(|| panic!("no Born for {}", of_process.process));
        for point in &of_process.points {
            let given = vectors(&point.momenta);
            let mut free: Vec<usize> = (2..pdg.len()).collect();
            let mut momenta = given[..2].to_vec();
            for leg in &legs[2..] {
                let n = free.iter().position(|&k| pdg[k] == *leg).unwrap();
                momenta.push(given[free.remove(n)]);
            }
            let drawn = BornDrawn {
                born,
                momenta: &momenta,
                fractions: [0.1, 0.1],
                measure: 1.0,
            };
            let mut scratch = Default::default();
            let value = bound.born_value(&drawn, &mut scratch);
            let weights = |sample: VirtualSample| {
                let mut out = Vec::new();
                let (parameters, q2) = (Subtraction::default(), point.mu_r.powi(2));
                assert!(bound.born_terms_sampled(
                    &drawn,
                    &value,
                    &parameters,
                    q2,
                    sample,
                    &mut out
                ));
                let of = |term: Term| {
                    let c = out.iter().find(|c| c.term == term).unwrap();
                    (c.coefficients, c.coupling_power)
                };
                let ((born, power), (virt, of_virtual)) = (of(Term::Born), of(Term::Virtual));
                assert_eq!((power, of_virtual), (4, 6));
                assert_eq!((virt.mu_r, virt.mu_f), (0.0, 0.0));
                // `α_s/2π` over `g_s²`.
                virt.constant / born.constant * 8.0 * PI * PI
            };
            let at = format!("{} at μR = {}", of_process.process, point.mu_r);
            let exact = weights(VirtualSample::Exact);
            println!("{at}: {exact:.10} against {:.10}", point.finite);
            worst.relative("virtual over Born", exact, point.finite, KINEMATIC, &at);
            let (ratio, probability) = (3.0, 0.01);
            let near = weights(VirtualSample::Near { ratio });
            let corrected = weights(VirtualSample::Corrected { ratio, probability });
            let mean = probability * corrected + (1.0 - probability) * near;
            worst.relative("mean of the sampled one", mean, exact, KINEMATIC, &at);
        }
    }
    worst.finish();
    assert_eq!(worst.count("virtual over Born"), 24);
}

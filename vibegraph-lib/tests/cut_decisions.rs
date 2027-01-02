//! MadEvent's own accept or reject decisions, point by point, against
//! [`Cuts::pass`]: `validation/madgraph/cut_decisions_reference.json`, written by
//! `gen_cut_decisions.py` with `cuts.f` and `setcuts.f` compiled from each case's
//! run card.
//!
//! Families: `control` (cards with neither cut below), `met` (`misset`,
//! `missetmax` on Standard Model final states), `met_listed` (a neutral fermion
//! listed in `pdgs_as_neutrinos`, `setcuts.f` counting its code beside the
//! neutrinos'; the cases cut on `misset`, `missetmax`, `mmnl`, `ptllmin` and
//! `ptllmax`) and `iso` (`ptgmin` and the parameters it reads). A family in [`ENFORCED`]
//! must reproduce every decision.
//!
//! [`RECORD_ONLY`] is the exception: what MadGraph does with a neutral particle
//! that is no neutrino, which it leaves out of the missing momentum. Those cases
//! are printed and never required of this crate, whether it refuses them or not.
//!
//! What the tables cannot see: a threshold moved by less than the distance of the
//! nearest point (about 5e-6 relative), and whatever a card outside the cases
//! would switch on. Every case is at fixed beams in the partonic frame, so a cut
//! taken in the wrong one of the laboratory and partonic frames passes here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use vibegraph::cuts::{CutError, Cuts, ExternalLeg};
use vibegraph::helas::eval::LaneField;
use vibegraph::helas::repr::lanewise::{Lanewise, Mask};
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::runcard::RunCard;

/// The families whose every decision this crate reproduces.
const ENFORCED: &[&str] = &["control", "iso", "met", "met_listed"];
/// The family banked as a record of MadGraph's behaviour, not as a target.
const RECORD_ONLY: &str = "met_dark_matter";

#[derive(Deserialize)]
struct Table {
    cases: BTreeMap<String, Case>,
}

#[derive(Deserialize)]
struct Case {
    /// How many points the isolation formula the run card describes decides
    /// otherwise than `cuts.f`.
    documented_formula_differs_at: usize,
    family: String,
    process: String,
    run_card: Vec<String>,
    madgraph_run_card_inc: BTreeMap<String, String>,
    /// The final-state legs, in the order of each point's momenta.
    legs: Vec<Leg>,
    /// `1` (accepted) or `0`, then px py pz per leg.
    points: Vec<String>,
}

#[derive(Deserialize)]
struct Leg {
    pdg: i32,
    mass: f64,
}

fn table() -> Table {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/madgraph/cut_decisions_reference.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("cut_decisions_reference.json parses")
}

impl Case {
    fn compile(&self) -> Result<Cuts, CutError> {
        let card = RunCard::parse(&self.run_card.join("\n")).unwrap();
        // The incoming legs carry no cut; any massless pair stands for them.
        let legs: Vec<ExternalLeg> = [1, -1]
            .map(|pdg| ExternalLeg::incoming(pdg, 0.0))
            .into_iter()
            .chain(
                self.legs
                    .iter()
                    .map(|l| ExternalLeg::outgoing(l.pdg, l.mass)),
            )
            .collect();
        Cuts::compile(&card, &legs)
    }

    /// The decision and the momenta, incoming legs first, of one point.
    fn point(&self, text: &str) -> (bool, Vec<LorentzVector<f64>>) {
        let (decision, rest) = text.split_once(' ').unwrap();
        let p: Vec<f64> = rest.split(' ').map(|x| x.parse().unwrap()).collect();
        assert_eq!(p.len(), 3 * self.legs.len());
        let out: Vec<LorentzVector<f64>> = p
            .chunks(3)
            .zip(&self.legs)
            .map(|(p, leg)| {
                let e = (leg.mass * leg.mass + p.iter().map(|x| x * x).sum::<f64>()).sqrt();
                LorentzVector::new(e, p[0], p[1], p[2])
            })
            .collect();
        let half = 0.5
            * p.chunks(3)
                .zip(&self.legs)
                .map(|(p, leg)| (leg.mass * leg.mass + p.iter().map(|x| x * x).sum::<f64>()).sqrt())
                .sum::<f64>();
        let mut all = vec![
            LorentzVector::new(half, 0.0, 0.0, half),
            LorentzVector::new(half, 0.0, 0.0, -half),
        ];
        all.extend(out);
        (decision == "1", all)
    }

    /// A number MadGraph wrote into `run_card.inc`, `D` exponent and all.
    fn compiled(&self, key: &str) -> f64 {
        self.madgraph_run_card_inc[key]
            .replace('D', "E")
            .parse()
            .unwrap()
    }
}

#[test]
fn decisions_match_cuts_f_in_every_enforced_family() {
    let table = table();
    let families: BTreeSet<&str> = table.cases.values().map(|c| c.family.as_str()).collect();
    assert_eq!(
        families,
        BTreeSet::from(["control", "iso", "met", "met_listed", RECORD_ONLY])
    );
    let mut failures = Vec::new();
    for (name, case) in &table.cases {
        let enforced = ENFORCED.contains(&case.family.as_str());
        let record_only = case.family == RECORD_ONLY;
        let cuts = match (case.compile(), enforced) {
            (Ok(cuts), _) if enforced || record_only => cuts,
            (Err(e), _) if record_only => {
                eprintln!("[{name}] {}: {e}", case.process);
                continue;
            }
            (Err(e), _) => panic!("[{name}] {e}"),
            (Ok(_), _) => panic!("[{name}] add its family \"{}\" to ENFORCED", case.family),
        };
        let wrong: Vec<usize> = (0..case.points.len())
            .filter(|&i| {
                let (accepted, momenta) = case.point(&case.points[i]);
                cuts.pass(&momenta) != accepted
            })
            .collect();
        eprintln!(
            "[{name}] {}: {} of {} decisions differ",
            case.process,
            wrong.len(),
            case.points.len()
        );
        if wrong.len() != case.documented_formula_differs_at && !record_only {
            failures.push((name, wrong));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

/// A pack of four points decides as its points do one by one, in every enforced
/// family, and packs of both verdicts are among them.
#[test]
fn a_lane_pack_decides_as_its_points_do() {
    type Pack = LaneField<4>;
    let table = table();
    for (name, case) in &table.cases {
        if !ENFORCED.contains(&case.family.as_str()) {
            continue;
        }
        let cuts = case.compile().unwrap();
        let momenta: Vec<Vec<LorentzVector<f64>>> =
            case.points.iter().map(|p| case.point(p).1).collect();
        let mut mixed = 0;
        for four in momenta.chunks_exact(4) {
            let packed: Vec<LorentzVector<Pack>> = (0..four[0].len())
                .map(|i| {
                    let of = |f: fn(LorentzVector<f64>) -> f64| {
                        Pack::from_array(std::array::from_fn(|k| f(four[k][i])))
                    };
                    LorentzVector::new(
                        of(|p| p.e()),
                        of(|p| p.px()),
                        of(|p| p.py()),
                        of(|p| p.pz()),
                    )
                })
                .collect();
            let verdict = cuts.pass(&packed);
            let each: Vec<bool> = four.iter().map(|p| cuts.pass(p)).collect();
            let lanes: Vec<bool> = (0..Pack::LANES).map(|k| verdict.lane(k)).collect();
            assert_eq!(lanes, each, "[{name}]");
            mixed += usize::from(each.contains(&true) && each.contains(&false));
        }
        assert!(mixed > 0, "[{name}]");
    }
}

/// A case is evidence only with both answers in it.
#[test]
fn every_family_holds_both_decisions() {
    for (name, case) in &table().cases {
        let accepted = case.points.iter().filter(|p| p.starts_with("1 ")).count();
        let rejected = case.points.len() - accepted;
        assert!(case.points.len() >= 200, "[{name}]");
        // Four-flavour b jets and leptons outside isoEM are seen by no isolation
        // sum, so those cases reject only for the gluon.
        let floor = if ["iso_a_bb_j_four_flavours", "iso_a_ll_j_no_em"].contains(&name.as_str()) {
            5
        } else {
            40
        };
        assert!(
            accepted >= 40 && rejected >= floor,
            "[{name}] {accepted}/{rejected}"
        );
    }
}

/// `cuts.f` rejects on any lepton or other photon inside the cone. Points with a
/// lepton, and points with a second photon, must tell that from the formula the run
/// card describes; two photons can only do so at `epsgamma > 1`.
#[test]
fn the_table_separates_the_two_readings_of_isoem() {
    let table = table();
    for name in ["iso_a_ll_j", "iso_aa_j_epsgamma4"] {
        let n = table.cases[name].documented_formula_differs_at;
        eprintln!("[{name}] {n} points");
        assert!(n >= 20, "[{name}] {n} points");
    }
}

/// The `draj` and `pta` of the parsed card are the ones MadGraph compiles: zero at
/// `ptgmin > 0`, and the card's own, `draj = 0.4`, at a negative one.
#[test]
fn photon_isolation_replaces_draj_and_pta() {
    let table = table();
    let mut kept = BTreeSet::new();
    for (name, case) in table.cases.iter().filter(|(_, c)| c.family == "iso") {
        let card = RunCard::parse(&case.run_card.join("\n")).unwrap();
        assert!(case.run_card.iter().any(|l| l.trim() == "0.4 = draj"));
        for (key, compiled) in [("draj", "DRAJ"), ("pta", "PTA")] {
            assert_eq!(card.float(key), case.compiled(compiled), "[{name}] {key}");
        }
        kept.insert(card.float("draj").to_string());
    }
    assert_eq!(kept, BTreeSet::from(["0".to_string(), "0.4".to_string()]));
}

/// A boost along the beams changes no isolation decision. The pseudorapidity
/// distance of a photon and a massive b is not boost invariant, so reading it
/// from the momenta as given would. The one case with a rapidity maximum is left
/// out: that cut is in the laboratory frame.
#[test]
fn isolation_is_decided_in_the_partonic_frame() {
    let table = table();
    for (name, case) in table.cases.iter().filter(|(_, c)| c.family == "iso") {
        if name == "iso_a_jj_default_cuts" {
            continue;
        }
        let cuts = case.compile().unwrap();
        for y in [-2.0f64, 1.5] {
            for (i, point) in case.points.iter().enumerate() {
                let (_, momenta) = case.point(point);
                let boosted: Vec<LorentzVector<f64>> = momenta
                    .iter()
                    .map(|p| {
                        LorentzVector::new(
                            p.e() * y.cosh() + p.pz() * y.sinh(),
                            p.px(),
                            p.py(),
                            p.pz() * y.cosh() + p.e() * y.sinh(),
                        )
                    })
                    .collect();
                assert_eq!(
                    cuts.pass(&boosted),
                    cuts.pass(&momenta),
                    "[{name}] {i} y={y}"
                );
            }
        }
    }
}

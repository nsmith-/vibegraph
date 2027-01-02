//! MadEvent's own accept or reject decisions, point by point, against
//! [`Cuts::pass`]: `validation/madgraph/cut_decisions_reference.json`, written by
//! `gen_cut_decisions.py` with `cuts.f` and `setcuts.f` compiled from each case's
//! run card.
//!
//! Three families: `control` (cards with neither cut below), `met` (`misset`,
//! `missetmax`) and `iso` (`ptgmin` and the parameters it reads). A family in
//! [`ENFORCED`] must reproduce every decision. A case of any other family must be
//! refused, so the first build that compiles one fails here until the family is
//! added to the list.
//!
//! What the tables cannot see: a threshold moved by less than the distance of the
//! nearest point (about 5e-6 relative), and whatever a card outside the cases
//! would switch on. Every case is at fixed beams in the partonic frame, so a cut
//! taken in the wrong one of the laboratory and partonic frames passes: both cuts
//! read only transverse momenta and rapidity differences.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use vibegraph::cuts::{CutError, Cuts, ExternalLeg};
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::runcard::RunCard;

/// The families whose every decision this crate reproduces.
const ENFORCED: &[&str] = &["control"];

#[derive(Deserialize)]
struct Table {
    cases: BTreeMap<String, Case>,
}

#[derive(Deserialize)]
struct Case {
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
    assert_eq!(families, BTreeSet::from(["control", "iso", "met"]));
    let mut failures = Vec::new();
    for (name, case) in &table.cases {
        let enforced = ENFORCED.contains(&case.family.as_str());
        let cuts = match (case.compile(), enforced) {
            (Ok(cuts), true) => cuts,
            (Err(CutError::UnimplementedCutActive { name: cut, .. }), false) => {
                assert!(["misset", "missetmax", "ptgmin"].contains(&cut.as_str()));
                eprintln!("[{name}] {}: refused for {cut}", case.process);
                continue;
            }
            (Err(e), _) => panic!("[{name}] {e}"),
            (Ok(_), false) => panic!(
                "[{name}] compiles now: add its family \"{}\" to ENFORCED",
                case.family
            ),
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
        if !wrong.is_empty() {
            failures.push((name, wrong));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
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

/// MadGraph zeroes `draj` and `pta` in what it compiles when `ptgmin > 0`, and
/// only then: every isolation card carries `draj = 0.4`.
#[test]
fn photon_isolation_replaces_draj_and_pta() {
    for (name, case) in table().cases.iter().filter(|(_, c)| c.family == "iso") {
        let card = RunCard::parse(&case.run_card.join("\n")).unwrap();
        assert_eq!(card.float("draj"), 0.4, "[{name}]");
        let kept = if case.compiled("PTGMIN") > 0.0 {
            0.0
        } else {
            0.4
        };
        assert_eq!(case.compiled("DRAJ"), kept, "[{name}]");
        assert_eq!(case.compiled("PTA"), 0.0, "[{name}]");
    }
}

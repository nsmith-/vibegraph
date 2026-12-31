//! The jet algorithms against FastJet.
//!
//! `validation/jets/fastjet_reference.json` holds events of up to eight particles,
//! random ones and ones built next to a decision of the algorithm, each clustered by
//! FastJet with the `kT`, Cambridge/Aachen and anti-`kT` algorithms. Compared are every
//! jet's constituents, momentum, rapidity and pseudorapidity, the order of the jets, and
//! the distance of every step.
//!
//! It cannot see an error in how a caller cuts on the jets, nor in a clustering of more
//! particles than the table's.

use serde_json::Value;
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::jets::{Algorithm, JetDefinition};

const REFERENCE: &str = include_str!("../../validation/jets/fastjet_reference.json");

const ALGORITHMS: [(&str, Algorithm); 3] = [
    ("kt", Algorithm::Kt),
    ("cambridge", Algorithm::CambridgeAachen),
    ("antikt", Algorithm::AntiKt),
];

/// Of a momentum component, relative to the jet's energy.
const MOMENTUM: f64 = 1e-14;

/// Of a rapidity, and of a distance relative to itself. Both programs form them from
/// differences of rapidities and azimuths, which round at `1e-16` absolute: that is
/// `1e-10` of the separation of the table's closest pair, `1e-6` apart.
const RAPIDITY: f64 = 1e-12;
const DISTANCE: f64 = 1e-12;
const DISTANCE_OF_CLOSE_PAIR: f64 = 1e-8;

fn numbers(value: &Value) -> Vec<f64> {
    let list = value.as_array().expect("a list");
    list.iter().map(|x| x.as_f64().expect("a number")).collect()
}

/// Catches any difference from FastJet in the distances, the recombination, the
/// treatment of the azimuth, or the choice among distances that differ by `1e-9`.
#[test]
fn clusterings_are_those_of_fastjet() {
    let reference: Value = serde_json::from_str(REFERENCE).unwrap();
    let events = reference["events"].as_array().unwrap();
    assert!(events.len() > 90);
    let mut worst = [0.0_f64; 4];
    let mut merged = 0;
    for event in events {
        let name = event["name"].as_str().unwrap();
        let radius = event["radius"].as_f64().unwrap();
        let particles: Vec<LorentzVector<f64>> = event["particles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let p = numbers(p);
                LorentzVector::new(p[0], p[1], p[2], p[3])
            })
            .collect();
        for (key, algorithm) in ALGORITHMS {
            let what = format!("{name}, {key}, R = {radius}");
            let want = &event[key];
            let sequence = JetDefinition::new(algorithm, radius)
                .unwrap()
                .cluster(&particles);
            let jets = sequence.jets(0.0);
            let expected = want["jets"].as_array().unwrap();
            assert_eq!(jets.len(), expected.len(), "{what}");
            merged += particles.len() - jets.len();
            for (jet, want) in jets.iter().zip(expected) {
                let members: Vec<usize> = numbers(&want["constituents"])
                    .iter()
                    .map(|&i| i as usize)
                    .collect();
                assert_eq!(jet.constituents, members, "{what}");
                let p = jet.momentum;
                for (got, want) in [p.e(), p.px(), p.py(), p.pz()]
                    .into_iter()
                    .zip(numbers(&want["p"]))
                {
                    worst[0] = worst[0].max((got - want).abs() / p.e());
                }
                for (got, field) in [(jet.rapidity(), "y"), (jet.pseudorapidity(), "eta")] {
                    worst[1] = worst[1].max((got - want[field].as_f64().unwrap()).abs());
                }
            }
            let kind = if name.starts_with("collinear") { 3 } else { 2 };
            let [step, running] = ["dmerge", "dmergemax"].map(|field| numbers(&want[field]));
            assert_eq!(step.len(), particles.len(), "{what}");
            for n in 0..step.len() {
                for (got, want) in [
                    (sequence.distance_to(n), step[n]),
                    (sequence.max_distance_to(n), running[n]),
                ] {
                    worst[kind] = worst[kind].max((got / want - 1.0).abs());
                }
            }
        }
    }
    println!("largest differences: momentum, rapidity, distance, of a close pair: {worst:?}");
    assert!(merged > 100, "only {merged} mergings");
    for (got, allowed) in (worst.iter()).zip([MOMENTUM, RAPIDITY, DISTANCE, DISTANCE_OF_CLOSE_PAIR])
    {
        assert!(*got <= allowed, "{worst:?}");
    }
}

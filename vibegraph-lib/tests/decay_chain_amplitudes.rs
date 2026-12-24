//! `identical_decay_pairing = single` against MadGraph's standalone `SMATRIX`, point
//! by point.
//!
//! `validation/madgraph/decay_chain_amplitudes.json` banks MadGraph 3.7.1's
//! helicity- and colour-summed |M|² divided by `IDEN` (the incoming spin and colour
//! states times `identical_decay_chain_factor`) for decay-chain processes at fixed
//! partonic points (`validation/madgraph/gen_decay_chain_amplitudes.py`). Here each
//! process is enumerated, reduced to MadGraph's single pairing, compiled, and its
//! `|M|²` times the incoming average and the set's identical-particle factor is
//! compared at the same points.
//!
//! The points include pairings MadGraph does not generate: a Z put on legs its
//! amplitude never decays into. A permuted diagram left in the single-pairing set
//! would resonate there and miss by orders of magnitude, a wrong relative sign
//! between MadGraph's diagrams would miss where they interfere (the t- and
//! u-channel cores of `e+ e- > z z`), and a wrong `identical_decay_chain_factor`
//! misses by that factor everywhere. What it cannot see is the amplitude's overall
//! phase, any one diagram's phase where it does not interfere, and anything past
//! `|M|²`.
//!
//! `e+ e- > z z, z > e+ e-, z > mu+ mu-` has no identical particle across its
//! decays: both modes must give MadGraph's value there.

mod common;

use vibegraph::diagrams::decay_pairing::{select_pairing, DecayPairing};
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::hadronic::{
    compile_subprocesses, initial_spin_color_average, outgoing_symmetry_factor,
};
use vibegraph::helas::eval::BoundAmplitude;
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::ufo::EvaluatedModel;

type V = LorentzVector<f64>;

#[derive(serde::Deserialize)]
struct Case {
    process: String,
    iden: u64,
    points: Vec<Vec<[f64; 4]>>,
    smatrix: Vec<f64>,
}

#[derive(serde::Deserialize)]
struct File {
    cases: Vec<Case>,
}

fn reference() -> File {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/madgraph/decay_chain_amplitudes.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("decay_chain_amplitudes.json parses")
}

/// The worst relative difference from MadGraph over `case`'s points, with `pairing`.
fn worst_difference(case: &Case, pairing: DecayPairing) -> f64 {
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let card = parse_proc_card(
        &format!("generate {}", case.process),
        &ParsingOptions::default(),
    )
    .unwrap();
    let sets = select_pairing(generate_from_proc_card(&card, &model).unwrap(), pairing);
    assert_eq!(sets.len(), 1, "{}", case.process);
    let evals = compile_subprocesses(&sets, &model, &evaluated).unwrap();
    let eval = &evals[0];
    let avg = initial_spin_color_average(eval, &model, &evaluated);
    let factor = outgoing_symmetry_factor(eval);
    let bound = BoundAmplitude::<f64>::bind(eval, &evaluated);
    let mut scratch = bound.scratch_space();
    case.points
        .iter()
        .zip(&case.smatrix)
        .map(|(point, &expected)| {
            let p: Vec<V> = point
                .iter()
                .map(|&[e, x, y, z]| V::new(e, x, y, z))
                .collect();
            let ours = avg * factor * bound.eval_m2(&p, &mut scratch);
            (ours / expected - 1.0).abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn single_pairing_squared_amplitudes_match_madgraph_standalone() {
    for case in &reference().cases {
        let worst = worst_difference(case, DecayPairing::Single);
        println!(
            "{:<38} IDEN {:>3}, {} points, worst relative difference {worst:.1e}",
            case.process,
            case.iden,
            case.points.len()
        );
        assert!(worst < 1e-9, "{}: worst {worst:e}", case.process);
    }
}

/// The default mode keeps every pairing: it equals MadGraph only where there is no
/// identical particle across the decays, and misses at the points where another
/// pairing resonates elsewhere.
#[test]
fn every_pairing_mode_differs_from_madgraph_only_with_identical_decays() {
    for case in &reference().cases {
        let worst = worst_difference(case, DecayPairing::All);
        println!("{:<38} all pairings: worst {worst:.1e}", case.process);
        if case.process.contains("mu+ mu-") {
            assert!(worst < 1e-9, "{}: worst {worst:e}", case.process);
        } else {
            assert!(worst > 1e-2, "{}: worst {worst:e}", case.process);
        }
    }
}

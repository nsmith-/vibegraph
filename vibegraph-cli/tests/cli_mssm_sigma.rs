//! MadEvent's cross sections of three MSSM processes at the model's default card, where a
//! charged vertex with a real coupling (`x2- x1+ A0`, `W- A0 H+`) interferes with graphs of
//! imaginary ones. Such a vertex takes the coupling of its Hermitian partner; taken with
//! its own, the pseudoscalar's graph enters with the wrong sign: `b b~ > x1+ x2-` comes out
//! 37% high, and `b b~ > w+ h-`, where the graphs nearly cancel, 41 times too high.
//!
//! The table is written by `validation/madgraph/gen_mssm_sigma.sh`. A cross section sees
//! the relative sign of the graphs and not which graph has it: `tests/standalone_jamps.rs`
//! of the library compares the same processes graph by graph.
//!
//! The model is read from the MadGraph submodule.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

mod common;
#[path = "common/madevent_table.rs"]
mod madevent_table;

use madevent_table::{compare, run_card, Cards, Run};

/// A hundredth of the smallest defect the rows hold.
const REL_LIMIT: f64 = 4e-3;

#[derive(Deserialize)]
struct Table {
    model: String,
    run_card: String,
    overrides: String,
    rows: BTreeMap<String, Row>,
}

#[derive(Deserialize)]
struct Row {
    process: String,
    runs: Vec<Run>,
}

#[test]
fn the_pseudoscalars_graph_interferes_with_madgraphs_sign() {
    let table = common::validation_dir().join("mssm_sigma_reference.json");
    let table: Table = serde_json::from_str(&std::fs::read_to_string(table).unwrap()).unwrap();
    assert_eq!(table.rows.len(), 3);
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models");
    if !models.join(&table.model).is_dir() {
        vibegraph::validation::require(
            "the_pseudoscalars_graph_interferes_with_madgraphs_sign",
            "MadGraph's own models, of the `research/refs/mg5amcnlo` submodule",
            models.display(),
        );
    }
    let failures: Vec<String> = table
        .rows
        .iter()
        .filter_map(|(name, row)| {
            let cards = Cards {
                process: format!("import model {}\ngenerate {}\n", table.model, row.process),
                run_card: run_card(&table.run_card, &table.overrides),
                param_card: None,
                models: &models,
            };
            compare(name, &cards, &row.runs, REL_LIMIT)
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

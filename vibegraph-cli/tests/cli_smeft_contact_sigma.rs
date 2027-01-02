//! MadEvent's cross sections of `b vt > t ta-` at 1 TeV through SMEFTsim's charged contact
//! `vt~ ta- b~ t`, with the tensor operator alone and with the scalar operator of either
//! sign beside it, each of strength 1 / (1 TeV)^2. The two fill the same helicities and
//! interfere by 8%. A contact that takes its own structure in place of its Hermitian
//! partner's puts the tensor on the opposite chirality, where nothing interferes with it:
//! the two rows with a scalar then both read 121.3 pb, against 111.9 and 131.2.
//!
//! The table is written by `validation/madgraph/gen_smeft_contact_sigma.sh`. The tensor
//! alone moves by 0.2% under that error, which its row cannot see: the amplitudes are
//! compared in `tests/standalone_jamps.rs` of the library.

use std::collections::BTreeMap;

use serde::Deserialize;

#[path = "../../vibegraph-lib/tests/common/seeds.rs"]
mod seeds;

mod common;
#[path = "common/madevent_table.rs"]
mod madevent_table;

use madevent_table::{compare, run_card, Cards, Run};

/// A sixth of the smallest defect of the rows with a scalar.
const REL_LIMIT: f64 = 1e-2;

#[derive(Deserialize)]
struct Table {
    model: String,
    restrict: String,
    process: String,
    run_card: String,
    overrides: String,
    rows: BTreeMap<String, Row>,
}

#[derive(Deserialize)]
struct Row {
    #[serde(rename = "cleQt1Re")]
    scalar: f64,
    runs: Vec<Run>,
}

/// The restriction's card with the scalar's coefficient at `value`.
fn param_card(restriction: &str, value: f64) -> String {
    let scalar = |line: &&str| line.trim_end().ends_with("# cleQt1Re");
    assert_eq!(restriction.lines().filter(scalar).count(), 1);
    let lines = restriction.lines().map(|line| match scalar(&line) {
        true => format!("  127 {value:e} # cleQt1Re"),
        false => line.to_owned(),
    });
    lines.collect::<Vec<_>>().join("\n") + "\n"
}

#[test]
fn the_charged_scalar_and_tensor_contacts_interfere_as_madgraphs() {
    let validation = common::validation_dir();
    let table = validation.join("smeft_contact_sigma_reference.json");
    let table: Table = serde_json::from_str(&std::fs::read_to_string(table).unwrap()).unwrap();
    assert_eq!(table.rows.len(), 3);

    // The committed model beside its restriction card, in a directory of their own.
    let models = tempfile::tempdir().unwrap();
    let model = models.path().join(&table.model);
    std::fs::create_dir(&model).unwrap();
    for entry in std::fs::read_dir(validation.join("../ufo").join(&table.model)).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, model.join(path.file_name().unwrap())).unwrap();
        }
    }
    let restrict = format!("restrict_{}.dat", table.restrict);
    let restriction =
        std::fs::read_to_string(validation.join("cards/smeft").join(&restrict)).unwrap();
    std::fs::write(model.join(&restrict), &restriction).unwrap();

    let failures: Vec<String> = table
        .rows
        .iter()
        .filter_map(|(name, row)| {
            let cards = Cards {
                process: format!(
                    "import model {}-{}\ngenerate {}\n",
                    table.model, table.restrict, table.process
                ),
                run_card: run_card(&table.run_card, &table.overrides),
                param_card: Some(param_card(&restriction, row.scalar)),
                models: models.path(),
            };
            compare(name, &cards, &row.runs, REL_LIMIT)
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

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

const SEEDS: [u64; 5] = [11, 22, 33, 44, 55];
/// The two seed means, in combined standard errors.
const PULL_LIMIT: f64 = 3.0;
/// Their relative difference: a hundredth of the smallest defect the rows hold.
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

#[derive(Deserialize)]
struct Run {
    value: f64,
    err: f64,
}

impl Table {
    /// The run card MadEvent read, as far as a fixed-beam run without cuts depends on it.
    fn run_card(&self) -> String {
        let base = common::validation_dir().join(&self.run_card);
        let mut text = std::fs::read_to_string(base).unwrap();
        let overrides = self.overrides.split(';').chain(["use_syst=False"]);
        for (key, value) in overrides.map(|kv| kv.split_once('=').unwrap()) {
            let sets = |line: &str| {
                line.split(['!', '#'])
                    .next()
                    .and_then(|l| l.split_once('='))
                    .is_some_and(|(_, k)| k.trim().eq_ignore_ascii_case(key))
            };
            let kept: Vec<&str> = text.lines().filter(|l| !sets(l)).collect();
            text = format!("{}\n  {value} = {key}\n", kept.join("\n"));
        }
        text
    }
}

#[test]
fn the_pseudoscalars_graph_interferes_with_madgraphs_sign() {
    let table = common::validation_dir().join("mssm_sigma_reference.json");
    let table: Table = serde_json::from_str(&std::fs::read_to_string(table).unwrap()).unwrap();
    assert_eq!(table.rows.len(), 3);
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models");
    let mut failures = Vec::new();
    for (name, row) in &table.rows {
        let tmp = tempfile::tempdir().unwrap();
        let (proc_card, run_card) = (tmp.path().join("proc.dat"), tmp.path().join("run.dat"));
        let process = format!("import model {}\ngenerate {}\n", table.model, row.process);
        std::fs::write(&proc_card, process).unwrap();
        std::fs::write(&run_card, table.run_card()).unwrap();
        let ours: Vec<(f64, f64)> = SEEDS
            .iter()
            .map(|seed| {
                let output = common::vibegraph(tmp.path(), tmp.path())
                    .args(["integrate", "--no-network", "--no-maxima-scan", "--force"])
                    .arg(&proc_card)
                    .arg("--run-card")
                    .arg(&run_card)
                    .arg("--ufo-dir")
                    .arg(&models)
                    .arg("--out")
                    .arg(tmp.path().join(seed.to_string()))
                    .args(["--seed", &seed.to_string(), "--target-rel", "1e-3"])
                    .output()
                    .expect("spawn vibegraph");
                assert!(
                    output.status.success(),
                    "{name}: {}",
                    common::stderr_of(&output)
                );
                let stdout = common::stdout_of(&output);
                let result = common::result_line(&stdout);
                (result.value, result.error)
            })
            .collect();
        let theirs: Vec<(f64, f64)> = row.runs.iter().map(|r| (r.value, r.err)).collect();
        assert!(theirs.len() >= 5, "{name}: {} MadEvent seeds", theirs.len());
        let (ours, theirs) = (seeds::combine(&ours), seeds::combine(&theirs));
        let pull = (ours.mean - theirs.mean) / ours.err.hypot(theirs.err);
        let rel = ours.mean / theirs.mean - 1.0;
        println!(
            "{name}: here {:.6e} ± {:.1e} pb (χ²/dof {:.2}), MadEvent {:.6e} ± {:.1e} (χ²/dof \
             {:.2}), rel {rel:+.2e}, pull {pull:+.2}",
            ours.mean, ours.err, ours.chi2_per_dof, theirs.mean, theirs.err, theirs.chi2_per_dof
        );
        if pull.abs() > PULL_LIMIT || rel.abs() > REL_LIMIT {
            failures.push(format!("{name}: rel {rel:+.2e}, pull {pull:+.2}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

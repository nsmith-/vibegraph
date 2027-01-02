//! A fixed-beam cross section of the binary against a MadEvent table: the run card both
//! read, the seeds, and the comparison of the two seed means.

use std::path::Path;

use serde::Deserialize;

use crate::{common, seeds};

const SEEDS: [u64; 5] = [11, 22, 33, 44, 55];
/// The two seed means, in combined standard errors.
const PULL_LIMIT: f64 = 3.0;

#[derive(Deserialize)]
pub struct Run {
    value: f64,
    err: f64,
}

/// The run card MadEvent read, as far as a fixed-beam run depends on it: the committed
/// `base` with `overrides` (`key=value;...`).
pub fn run_card(base: &str, overrides: &str) -> String {
    let mut text = std::fs::read_to_string(common::validation_dir().join(base)).unwrap();
    let overrides = overrides.split(';').chain(["use_syst=False"]);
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

/// The cards of one row, and where its model is.
pub struct Cards<'a> {
    pub process: String,
    pub run_card: String,
    pub param_card: Option<String>,
    pub models: &'a Path,
}

/// Integrates `cards` at each seed and compares the mean with that of `runs`: the
/// disagreement, when it is over three combined errors or over `rel_limit`.
pub fn compare(name: &str, cards: &Cards, runs: &[Run], rel_limit: f64) -> Option<String> {
    let tmp = tempfile::tempdir().unwrap();
    let file = |name: &str, text: &str| {
        let path = tmp.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    };
    let proc_card = file("proc.dat", &cards.process);
    let run_card = file("run.dat", &cards.run_card);
    let param_card = cards.param_card.as_ref().map(|t| file("param.dat", t));
    let ours: Vec<(f64, f64)> = SEEDS
        .iter()
        .map(|seed| {
            let mut command = common::vibegraph(tmp.path(), tmp.path());
            command
                .args(["integrate", "--no-network", "--no-maxima-scan", "--force"])
                .arg(&proc_card)
                .arg("--run-card")
                .arg(&run_card)
                .arg("--ufo-dir")
                .arg(cards.models)
                .arg("--out")
                .arg(tmp.path().join(seed.to_string()))
                .args(["--seed", &seed.to_string(), "--target-rel", "1e-3"]);
            if let Some(card) = &param_card {
                command.arg("--param-card").arg(card);
            }
            let output = command.output().expect("spawn vibegraph");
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
    let theirs: Vec<(f64, f64)> = runs.iter().map(|r| (r.value, r.err)).collect();
    assert!(theirs.len() >= 5, "{name}: {} MadEvent seeds", theirs.len());
    let (ours, theirs) = (seeds::combine(&ours), seeds::combine(&theirs));
    let pull = (ours.mean - theirs.mean) / ours.err.hypot(theirs.err);
    let rel = ours.mean / theirs.mean - 1.0;
    println!(
        "{name}: here {:.6e} ± {:.1e} pb (χ²/dof {:.2}), MadEvent {:.6e} ± {:.1e} (χ²/dof \
         {:.2}), rel {rel:+.2e}, pull {pull:+.2}",
        ours.mean, ours.err, ours.chi2_per_dof, theirs.mean, theirs.err, theirs.chi2_per_dof
    );
    (pull.abs() > PULL_LIMIT || rel.abs() > rel_limit)
        .then(|| format!("{name}: rel {rel:+.2e}, pull {pull:+.2}"))
}

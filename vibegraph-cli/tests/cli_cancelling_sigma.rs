//! `integrate` reports a cross section whose weights cancel, with a warning that
//! it is a bound, and `generate` refuses its artifact.
//!
//! The card is `e+ e- > w+ w-` keeping only the interference of the CP-odd
//! operator `O_Wtil` with the Standard Model. CP makes its cross section exactly
//! zero, while every point carries weight: no budget measures it, and a count of
//! effective points on the signed weight stays of order one.
//!
//! Hermetic: the vendored SMEFTsim model at fixed-energy beams.
//!
//! # What these tests cannot see
//!
//! Whether a run that reports such a σ missed a region: the process has one
//! diagram topology and no cut, and the sampler covers it.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::fixed_beams;

const MODEL: &str = "SMEFTsim_topU3l_MwScheme_UFO";

/// A copy of the vendored model with a restrict card `cwtil` that keeps `cWtil`
/// alone: the committed `vg_cW` card with its CP-even partner zeroed.
fn stage_model(dir: &Path) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../validation");
    let to = dir.join(MODEL);
    std::fs::create_dir(&to).unwrap();
    for entry in std::fs::read_dir(root.join("ufo").join(MODEL)).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
        }
    }
    let card = std::fs::read_to_string(root.join("madgraph/cards/smeft/restrict_vg_cW.dat"))
        .expect("the committed vg_cW restrict card");
    let (from, zeroed) = ("    2 3.0000000e-01  # cW ", "    2 0.0  # cW ");
    assert_eq!(card.matches(from).count(), 1, "the card's cW line moved");
    std::fs::write(to.join("restrict_cwtil.dat"), card.replace(from, zeroed)).unwrap();
}

fn integrate(dir: &Path, budget: &[&str]) -> Output {
    stage_model(dir);
    std::fs::write(
        dir.join("proc_card.dat"),
        format!("import model {MODEL}-cwtil\ngenerate e+ e- > w+ w- NP<=1 NP^2==1\n"),
    )
    .unwrap();
    std::fs::write(dir.join("run_card.dat"), fixed_beams(250.0, 250.0)).unwrap();
    common::vibegraph(dir, dir)
        .args(["integrate", "proc_card.dat", "--run-card", "run_card.dat"])
        .arg("--ufo-dir")
        .arg(dir)
        .arg("--out")
        .arg(dir.join("out"))
        .args(["--neval", "4000", "--seed", "1", "-j", "2"])
        .args(budget)
        .output()
        .expect("spawn vibegraph")
}

#[test]
fn a_cancelling_cross_section_is_reported_as_a_bound() {
    let tmp = tempfile::tempdir().unwrap();
    let run = integrate(tmp.path(), &["--fixed-budget", "--niter", "6"]);
    let stderr = common::stderr_of(&run);
    assert!(run.status.success(), "{stderr}");
    for said in [
        "bounds the cross section and does not measure it",
        "of Σ|w|",
        "not even its sign is known",
    ] {
        assert!(stderr.contains(said), "{said:?} is not in:\n{stderr}");
    }
    assert!(common::stdout_of(&run).contains("σ ="));

    let refused = common::vibegraph(tmp.path(), tmp.path())
        .arg("generate")
        .arg(tmp.path().join("out/grid.bin.zst"))
        .arg("-o")
        .arg(tmp.path().join("events.lhe"))
        .args(["--seed", "1", "--nevents", "10"])
        .output()
        .expect("spawn vibegraph");
    assert!(!refused.status.success());
    let stderr = common::stderr_of(&refused);
    assert!(
        stderr.contains("keep interference terms whose sign follows the kinematics"),
        "{stderr}"
    );
    assert!(!tmp.path().join("events.lhe").exists());
}

/// The interval in the result's own unit, and the two sizes that tell a
/// cancellation from missing points, are in the record a batch job reads.
#[test]
fn the_result_record_carries_both_sizes_and_the_log_the_interval() {
    let tmp = tempfile::tempdir().unwrap();
    let run = integrate(
        tmp.path(),
        &["--fixed-budget", "--niter", "6", "--output-ldjson"],
    );
    let stdout = common::stdout_of(&run);
    assert!(run.status.success(), "{stdout}");
    let objects: Vec<serde_json::Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).expect("a JSON line"))
        .collect();
    let result = objects.last().unwrap();
    assert_eq!(result["kind"], "result", "{result}");
    let number = |field: &str| result[field].as_f64().unwrap_or_else(|| panic!("{field}"));
    assert!(number("support_points") > 1000.0, "{result}");
    assert!(number("effective_points") < 20.0, "{result}");

    let (sigma, err) = (number("sigma"), number("sigma_err"));
    let said = format!(
        "σ lies between {:+.3e} and {:+.3e} pb",
        sigma - 2.0 * err,
        sigma + 2.0 * err
    );
    let warned = objects.iter().any(|o| {
        o["level"] == "WARN"
            && o["fields"]["message"]
                .as_str()
                .is_some_and(|m| m.contains(&said))
    });
    assert!(warned, "{said:?} is not in:\n{stdout}");
}

/// The target is on `Σ|w|`: met there, and said not to be one on σ.
#[test]
fn a_target_met_on_a_cancelling_cross_section_is_said_to_be_on_the_modulus() {
    let tmp = tempfile::tempdir().unwrap();
    let run = integrate(tmp.path(), &["--target-rel", "0.02"]);
    let stderr = common::stderr_of(&run);
    assert!(run.status.success(), "{stderr}");
    assert!(
        stderr.contains("The target of 2.0000% is relative to Σ|w|, not to σ"),
        "{stderr}"
    );
}

/// At proton beams, on a few points of an interference term with no resonance
/// across its final state, the refusal names the τ map to try. Not on the log map,
/// and not on the whole |M|², where every weight is positive.
#[test]
fn a_signed_run_on_the_inverse_square_map_is_pointed_at_the_log_map() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let sets = dir.join("pdf");
    std::fs::create_dir(&sets).unwrap();
    common::synthetic_pdf_set(&sets);
    let run = |orders: &str, extra: &[&str]| {
        std::fs::write(
            dir.join("proc_card.dat"),
            format!("import model sm\ngenerate u d > u d {orders}\n"),
        )
        .unwrap();
        // Two jets this central are a few points in a thousand.
        std::fs::write(
            dir.join("run_card.dat"),
            "  1 = lpp1\n  1 = lpp2\n  6500 = ebeam1\n  6500 = ebeam2\n  500 = ptj\n  0.05 = etaj\n",
        )
        .unwrap();
        let output = common::vibegraph(dir, dir)
            .env("LHAPDF_DATA_PATH", &sets)
            .args(["integrate", "proc_card.dat", "--run-card", "run_card.dat"])
            .arg("--out")
            .arg(dir.join("out"))
            .args(["--fixed-budget", "--neval", "40", "--niter", "3"])
            .args(["--seed", "1", "-j", "2"])
            .args(extra)
            .output()
            .expect("spawn vibegraph");
        let stderr = common::stderr_of(&output);
        assert!(!output.status.success(), "{stderr}");
        assert!(stderr.contains("effective"), "{stderr}");
        stderr
    };
    const HINT: &str = "`--map-tau log` is worth a try";
    let signed = "QED<=2 QCD<=2 QCD^2==2";
    let refused = run(signed, &[]);
    assert!(refused.contains(HINT), "{refused}");
    let on_log = run(signed, &["--map-tau", "log"]);
    assert!(!on_log.contains(HINT), "{on_log}");
    let positive = run("QED<=2 QCD<=2", &[]);
    assert!(!positive.contains(HINT), "{positive}");
}

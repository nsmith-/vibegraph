//! Extended validation: `integrate` on `p p > e+ e- [QCD]` through the binary, from the
//! committed cards and the fetched parton densities, against the closed-form reference.

mod common;

use std::path::Path;

use common::{stderr_of, stdout_of, vibegraph_ambient, PdfDataPath};
use serde_json::Value;

/// The Z-window row: `σ_LO`, `σ_NLO` and `K` within four of the run's own errors.
///
/// **One seed, so a smoke test of the command and not a gate on the integrator**: the
/// five-seed sweep of the library's `validate_nlo_drell_yan` is that gate. It catches
/// the command reading another scale, `αs`, density set or cut than the library test
/// does from the same card, and a part dropped between the integrand and the printed
/// total. It cannot see `μR` exchanged with `μF`, which are equal on this card.
#[test]
fn one_seed_smoke_of_drell_yan_against_the_closed_form() {
    let validation = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation");
    let reference: Value = serde_json::from_str(
        &std::fs::read_to_string(validation.join("nlo/dy_closed_form_reference.json")).unwrap(),
    )
    .unwrap();
    let row = reference["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "m60_120_mu_mz")
        .expect("the row of the Z window");
    let expected = |field: &str| row[field].as_f64().unwrap();

    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let output = vibegraph_ambient()
        .env("VIBEGRAPH_HOME", home.path())
        .pdf_data_path(validation.join("pdf"))
        .args(["--no-network", "integrate"])
        .arg(validation.join("nlo/dy13_nlo_proc_card.dat"))
        .arg("--run-card")
        .arg(
            validation
                .join("nlo")
                .join(row["run_card"].as_str().unwrap()),
        )
        .arg("--out")
        .arg(out.path())
        .args(["--fixed-budget", "--neval", "200000", "--niter", "6"])
        .output()
        .expect("spawn vibegraph");
    assert!(output.status.success(), "{}", stderr_of(&output));
    println!("{}", stdout_of(&output));
    assert!(stdout_of(&output).contains("K + P"), "a proton run has it");

    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(out.path().join("nlo.json")).unwrap())
            .unwrap();
    let result = &record["result"];
    let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{v} in {record:#}"));
    let alpha_s = number(&result["alpha_s"]);
    assert!(
        (alpha_s / expected("alpha_s_mu_r") - 1.0).abs() < 1e-9,
        "αs(μR) = {alpha_s}"
    );
    for (name, value, error, reference) in [
        (
            "σ_LO",
            &result["lo"]["sigma"],
            &result["lo"]["sigma_err"],
            expected("sigma_lo"),
        ),
        (
            "σ_NLO",
            &result["sigma"],
            &result["sigma_err"],
            expected("sigma_nlo"),
        ),
        (
            "K",
            &result["k_factor"],
            &result["k_factor_err"],
            expected("sigma_nlo") / expected("sigma_lo"),
        ),
    ] {
        let (value, error) = (number(value), number(error));
        println!("{name}: {value} ± {error} against {reference}");
        assert!(
            error < 0.005 * reference,
            "{name}: an error of {error} decides nothing"
        );
        assert!(
            (value - reference).abs() < 4.0 * error,
            "{name} = {value} ± {error} against {reference}"
        );
    }
}

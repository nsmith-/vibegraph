//! `integrate` on a `[noborn=QCD]` process card, through the binary: the run and what it
//! saves, and each refusal in the words a user reads. The value of the cross section is
//! checked in the library, against a closed form.

mod common;

use std::path::PathBuf;
use std::process::Output;

use common::{stderr_of, stdout_of, synthetic_pdf_set, vibegraph, PdfDataPath};
use serde_json::{json, Value};

/// Two protons at 13 TeV, two central photons, and the scale half their transverse masses.
const RUN_CARD: &str = "1 = lpp1\n1 = lpp2\n6500 = ebeam1\n6500 = ebeam2\nlhapdf = pdlabel\n\
                        247000 = lhaid\n40 = pta\n2.5 = etaa\n0 = draa\n\
                        3 = dynamical_scale_choice\n";

/// A working directory with a parton density and no network behind it.
struct Bench {
    home: tempfile::TempDir,
    cwd: tempfile::TempDir,
}

impl Bench {
    fn new() -> Self {
        let bench = Self {
            home: tempfile::tempdir().unwrap(),
            cwd: tempfile::tempdir().unwrap(),
        };
        synthetic_pdf_set(&bench.cwd.path().join("pdf"));
        bench
    }

    fn out(&self) -> PathBuf {
        self.cwd.path().join("out")
    }

    fn run(&self, command: &str, process: &str, run_card: Option<&str>, more: &[&str]) -> Output {
        let process_card = self.cwd.path().join("proc_card.dat");
        let text = format!("import model loop_sm-no_b_mass\ngenerate {process}\n");
        std::fs::write(&process_card, text).unwrap();
        let mut run = vibegraph(self.cwd.path(), self.home.path());
        run.arg("--no-network").arg(command).arg(process_card);
        run.pdf_data_path(self.cwd.path().join("pdf"));
        run.arg("--out").arg(self.out()).args(more);
        if let Some(text) = run_card {
            let path = self.cwd.path().join("run_card.dat");
            std::fs::write(&path, text).unwrap();
            run.arg("--run-card").arg(path);
        }
        run.output().expect("spawn vibegraph")
    }

    fn refusal(&self, command: &str, process: &str, run_card: Option<&str>) -> String {
        let output = self.run(command, process, run_card, &[]);
        let text = stderr_of(&output);
        assert!(!output.status.success(), "{process} was accepted:\n{text}");
        assert!(
            !self.out().exists(),
            "{process}: a refused run wrote output"
        );
        text
    }
}

/// `p p > a a [noborn=QCD]` runs, names what it leaves out, prints and saves one cross
/// section of the gluons alone, and the record stops `generate` and `inspect`.
///
/// Catches a card read as a tree-level or next-to-leading-order one, and a subprocess or a
/// quark left out without a word.
#[test]
fn two_photons_from_gluons_have_a_cross_section_and_a_record() {
    let bench = Bench::new();
    let output = bench.run(
        "integrate",
        "p p > a a [noborn=QCD]",
        Some(RUN_CARD),
        &["--fixed-budget", "--neval", "500", "--niter", "4"],
    );
    let (stdout, stderr) = (stdout_of(&output), stderr_of(&output));
    assert!(output.status.success(), "{stderr}");
    assert!(stdout.contains("(loop-induced)"), "{stdout}");
    assert!(stderr.to_lowercase().contains("u u~ > a a"), "{stderr}");
    assert!(stderr.contains("those of t are left out"), "{stderr}");

    let text = std::fs::read_to_string(bench.out().join("loop_induced.json")).unwrap();
    let record: Value = serde_json::from_str(&text).unwrap();
    let result = &record["result"];
    assert_eq!(result["perturbative_order"], "LO loop-induced");
    assert_eq!(result["alpha_s_powers"], json!([2]));
    assert_eq!(result["dynamical_scale_choice"], 3);
    assert_eq!(result["mu_r"], Value::Null);
    assert_eq!(result["amplitudes"]["quarks_left_out"], json!(["t"]));
    assert_eq!(result["amplitudes"]["points_without_value"], 0);
    let parts = result["subprocesses"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["pdg"], json!([21, 21, 22, 22]));
    let number = |v: &Value| v.as_f64().unwrap();
    assert!(number(&result["sigma"]) > 0.0);
    assert!((number(&parts[0]["sigma"]) / number(&result["sigma"]) - 1.0).abs() < 1e-12);
    assert!((number(&result["sigma_abs"]) / number(&result["sigma"]) - 1.0).abs() < 1e-12);

    for (reader, more) in [("generate", &["--seed", "1"][..]), ("inspect", &[])] {
        for name in ["loop_induced.json", "grid.bin.zst"] {
            let mut run = vibegraph(bench.cwd.path(), bench.home.path());
            run.arg(reader).arg(bench.out().join(name)).args(more);
            let refused = run.output().unwrap();
            let text = stderr_of(&refused);
            assert!(!refused.status.success(), "{reader} {name}");
            assert!(text.contains("loop-induced cross section"), "{text}");
        }
    }
}

/// What the run has no answer for is refused by name before anything is sampled.
#[test]
fn what_a_loop_induced_run_does_not_cover_is_refused() {
    let bench = Bench::new();
    let diphoton = "g g > a a / t [noborn=QCD]";
    for (command, process, run_card, expected) in [
        ("integrate", diphoton, None, "needs a --run-card"),
        (
            "integrate",
            diphoton,
            Some(RUN_CARD.replace("3 = dyn", "-1 = dyn")),
            "which a loop-induced process does not have",
        ),
        (
            "integrate",
            diphoton,
            Some(RUN_CARD.replace("1 = lpp", "0 = lpp")),
            "at proton beams only",
        ),
        (
            "integrate",
            "u u~ > a a [noborn=QCD]",
            Some(RUN_CARD.to_owned()),
            "is not loop-induced",
        ),
        (
            "integrate",
            "g g > h g [noborn=QCD]",
            Some(RUN_CARD.to_owned()),
            "only massless quarks are in the loops",
        ),
        (
            "enumerate",
            diphoton,
            None,
            "has no tree diagrams to enumerate",
        ),
    ] {
        let text = bench.refusal(command, process, run_card.as_deref());
        assert!(text.contains(expected), "{process}: {text}");
    }
    let lanes = bench.run(
        "integrate",
        diphoton,
        Some(RUN_CARD),
        &["--alpha-floor", "0.1"],
    );
    let text = stderr_of(&lanes);
    assert!(!lanes.status.success());
    assert!(text.contains("with a [noborn=QCD] process card"), "{text}");
}

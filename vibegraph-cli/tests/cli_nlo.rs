//! `integrate` on a `[QCD]` process card, through the binary: the cross section it
//! prints and saves, and every refusal in the words a user reads. Nothing here needs
//! fetched parton densities; `cli_nlo_proton.rs` has the row that does.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

use common::{fixed_beams, stderr_of, stdout_of, synthetic_pdf_set, vibegraph, PdfDataPath};
use serde_json::Value;

/// The run-card lines a next-to-leading-order run asks for beyond the beams.
const NLO_LINES: &str = "  True = fixed_ren_scale\n  True = fixed_fac_scale\n  91.188 = scale\n\
                         \u{20} 0 = ptj\n  -1 = etaj\n  0 = drjj\n  0 = draj\n  0 = drjl\n";

/// Run-card lines that ask for as many anti-kT jets as the Born has partons.
const THREE_JETS: &str = "  50 = ptj\n  -1 = jetalgo\n  0.4 = jetradius\n";

fn cards() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo")
}

/// A working directory with no home cache and no network behind it.
struct Bench {
    home: tempfile::TempDir,
    cwd: tempfile::TempDir,
}

impl Bench {
    fn new() -> Self {
        Self {
            home: tempfile::tempdir().unwrap(),
            cwd: tempfile::tempdir().unwrap(),
        }
    }

    fn out(&self) -> PathBuf {
        self.cwd.path().join("out")
    }

    fn command(&self, args: &[&str]) -> std::process::Command {
        let mut command = vibegraph(self.cwd.path(), self.home.path());
        command.arg("--no-network").args(args);
        command
    }

    /// `integrate -` on the process line `process`, with the run card `run_card` if one
    /// is given.
    fn integrate(&self, process: &str, run_card: Option<&str>, extra: &[&str]) -> Output {
        let mut command = self.command(&["integrate", "-", "--out"]);
        command.arg(self.out()).args(extra);
        if let Some(text) = run_card {
            let path = self.cwd.path().join("run_card.dat");
            std::fs::write(&path, text).unwrap();
            command.arg("--run-card").arg(path);
        }
        // `process` may start with a model of its own.
        let card = match process.split_once('\n') {
            Some((model, rest)) if model.starts_with("import model") => {
                format!("{model}\ngenerate {rest}")
            }
            _ => format!("import model sm\ngenerate {process}"),
        };
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn vibegraph");
        let mut stdin = child.stdin.take().expect("a piped stdin");
        writeln!(stdin, "{card}").unwrap();
        drop(stdin);
        child.wait_with_output().expect("run vibegraph")
    }

    /// The refusal of [`integrate`](Self::integrate), which must leave nothing behind.
    #[track_caller]
    fn refusal(&self, process: &str, run_card: Option<&str>, extra: &[&str]) -> String {
        let output = self.integrate(process, run_card, extra);
        let text = stderr_of(&output);
        assert!(!output.status.success(), "{process} was accepted:\n{text}");
        assert!(
            !self.out().exists(),
            "{process}: a refused run wrote output"
        );
        text
    }
}

fn beams_at_500() -> String {
    fixed_beams(250.0, 250.0) + NLO_LINES
}

#[track_caller]
fn contains(text: &str, expected: &[&str]) {
    for part in expected {
        assert!(text.contains(part), "no {part:?} in:\n{text}");
    }
}

/// `value ± error` after `label`, as printed.
#[track_caller]
fn printed(stdout: &str, label: &str) -> (f64, f64) {
    let line = stdout
        .lines()
        .find_map(|l| l.strip_prefix(label))
        .unwrap_or_else(|| panic!("no {label:?} in:\n{stdout}"));
    let fields: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(fields[1], "±", "{line}");
    (fields[0].parse().unwrap(), fields[2].parse().unwrap())
}

/// `e+ e- → jets` from the committed cards of the 500 GeV row: `K = 1 + αs(μR)/π`, in
/// the text and in the saved record alike, with every part in both and their sum the
/// total. The record then stops `generate` and `inspect` with a reason.
///
/// Catches a card read as leading order, a part left out of or counted twice in the
/// total, an `αs` not taken at the card's scale, and a process card whose multiparticle
/// final state is not summed. One seed is a smoke test, not a gate on the integrator:
/// the library sweeps seeds. Blind to anything common to `σ_LO` and `σ_NLO`, the
/// normalisation included, which the reference `σ_LO` of the row bounds at 1%.
#[test]
fn two_jets_from_the_committed_cards_give_the_closed_form_ratio() {
    let bench = Bench::new();
    let output = bench
        .command(&["integrate"])
        .arg(cards().join("ee_jj_nlo_proc_card.dat"))
        .arg("--run-card")
        .arg(cards().join("ee500_jj_run_card.dat"))
        .arg("--out")
        .arg(bench.out())
        .args(["--fixed-budget", "--neval", "20000", "--niter", "6"])
        .output()
        .expect("spawn vibegraph");
    assert!(output.status.success(), "{}", stderr_of(&output));
    let stdout = stdout_of(&output);
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(bench.out().join("nlo.json")).unwrap())
            .unwrap();
    let result = &record["result"];
    let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{v} in {record:#}"));

    let alpha_s = number(&result["alpha_s"]);
    assert!((alpha_s - 0.118).abs() < 1e-6, "αs(M_Z) = {alpha_s}");
    let expected = 1.0 + alpha_s / std::f64::consts::PI;
    let (k, error) = printed(&stdout, "K = σ_NLO/σ_LO = ");
    assert!(error < 0.002, "K = {k} ± {error} decides nothing");
    assert!(
        (k - expected).abs() < 4.0 * error,
        "K = {k} ± {error} against {expected}"
    );
    assert!((number(&result["k_factor"]) - k).abs() <= error);

    let (lo, nlo) = (number(&result["lo"]["sigma"]), number(&result["sigma"]));
    assert!((lo / 2.1723 - 1.0).abs() < 0.01, "σ_LO = {lo} pb");
    assert!((nlo / lo - number(&result["k_factor"])).abs() < 1e-12);
    let parts = result["parts"].as_array().unwrap();
    let names: Vec<&str> = parts.iter().map(|p| p["part"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        ["born", "virtual_plus_insertion", "real_minus_dipoles"]
    );
    let sum: f64 = parts.iter().map(|p| number(&p["sigma"])).sum();
    assert!((sum / nlo - 1.0).abs() < 1e-12, "{sum} against {nlo}");
    contains(
        &stdout,
        &[
            "σ_LO = ",
            "σ_NLO = ",
            "B ",
            "V + I",
            "R - sum D",
            "nlo.json",
        ],
    );
    assert!(
        !stdout.contains("K + P"),
        "no parton is incoming:\n{stdout}"
    );
    assert_eq!(
        record["proc_card"]
            .as_str()
            .unwrap()
            .matches("[QCD]")
            .count(),
        1
    );
    assert!(record["run_card"]
        .as_str()
        .unwrap()
        .contains("maxjetflavor"));
    assert!(!bench.out().join("grid.bin.zst").exists());

    // The record itself, and the path a leading-order run would have written.
    for name in ["nlo.json", "grid.bin.zst"] {
        let artifact = bench.out().join(name);
        let events = bench
            .command(&[
                "generate",
                "--nevents",
                "10",
                "--seed",
                "1",
                "-o",
                "events.lhe",
            ])
            .arg(&artifact)
            .output()
            .unwrap();
        assert!(!events.status.success(), "{name} was sampled");
        contains(
            &stderr_of(&events),
            &["fixed-order next-to-leading-order", "has no events"],
        );
        assert!(!bench.cwd.path().join("events.lhe").exists());
        let inspected = bench.command(&["inspect"]).arg(&artifact).output().unwrap();
        assert!(!inspected.status.success());
        contains(&stderr_of(&inspected), &["nlo.json", "no grids"]);
    }
    // A second run does not overwrite the first unasked.
    let again = bench.integrate("e+ e- > j j [QCD]", Some(&beams_at_500()), &[]);
    assert!(!again.status.success());
    contains(&stderr_of(&again), &["nlo.json already exists", "--force"]);
}

/// A process without a coloured leg has `σ_NLO = σ_LO`: said in a warning, with a ratio
/// of one and no part but the Born.
///
/// Catches the rounding-size error of a part that is identically zero printed as a
/// measurement.
#[test]
fn a_colourless_process_has_no_correction() {
    let bench = Bench::new();
    let output = bench.integrate(
        "e+ e- > mu+ mu- [QCD]",
        Some(&beams_at_500()),
        &["--fixed-budget", "--neval", "3000", "--niter", "4"],
    );
    assert!(output.status.success(), "{}", stderr_of(&output));
    contains(&stderr_of(&output), &["no leg of 'e+ e- > mu+ mu- [QCD]'"]);
    let stdout = stdout_of(&output);
    assert_eq!(printed(&stdout, "K = σ_NLO/σ_LO = "), (1.0, 0.0));
    assert!(!stdout.contains("V + I"), "{stdout}");
}

/// `e+ e- → jets` on and above the `Z` pole with either source of the one-loop amplitude,
/// at the same seed: every part of the cross section is the same number, whichever name the
/// loop model is asked for by, and the record says which source it was and that it had a
/// value everywhere. No model directory is there to be found.
///
/// Catches an option that is read and not used by the name in the record, a loop model with
/// other parameters or at another scale, and points lost. Blind to what the two sources have
/// in common, the integrand and its use of what they return.
#[test]
fn the_cross_section_is_the_same_with_either_virtual() {
    for (name, beam) in [("ee91_jj", 45.594), ("ee500_jj", 250.0)] {
        let run_card = std::fs::read_to_string(cards().join(format!("{name}_run_card.dat")));
        let run_card = run_card.unwrap();
        let mut results = Vec::new();
        for (model, source) in [
            ("sm", "analytic"),
            ("sm", "loops"),
            ("loop_sm", "loops"),
            ("loop_sm", "analytic"),
        ] {
            let bench = Bench::new();
            let process = format!("import model {model}\ne+ e- > j j [QCD]");
            let budget = ["--fixed-budget", "--neval", "3000", "--niter", "4"];
            let args = [&budget[..], &["--virtual", source]].concat();
            let output = bench.integrate(&process, Some(&run_card), &args);
            assert!(output.status.success(), "{}", stderr_of(&output));
            let text = std::fs::read_to_string(bench.out().join("nlo.json")).unwrap();
            let record: Value = serde_json::from_str(&text).unwrap();
            let result = record["result"].clone();
            assert_eq!(result["virtual"]["provider"], source);
            assert_eq!(result["virtual"]["points_without_value"], 0);
            let used = if source == "loops" { "loop_sm" } else { model };
            let label = result["model"]["label"].as_str().unwrap();
            assert!(label.starts_with(used), "{label} for {model}, {source}");
            results.push(result);
        }
        let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{v}"));
        let first = &results[0];
        assert!((number(&first["sqrt_s"]) - 2.0 * beam).abs() < 1.0);
        assert!(number(&first["virtual"]["points"]) > 1000.0);
        for other in &results[1..] {
            assert_eq!(other["virtual"]["points"], first["virtual"]["points"]);
            assert_same_parts(name, first, other, 3);
        }
        // The one-loop part is a finite number the comparison can see.
        let [born, virtuals] = [0, 1].map(|n| number(&first["parts"][n]["sigma"]));
        assert!(virtuals.abs() > 1e-3 * born, "{virtuals} beside {born}");
    }
}

/// `p p > e+ e-` with either source of the one-loop amplitude, over a stand-in for the parton
/// densities: at one seed every part is the same number.
///
/// Catches the engine given other momenta, flavours or scales by the proton integrand than
/// the closed form, for every light quark in either beam. Blind to what both are given
/// wrongly, and the densities are nobody's, so the cross section means nothing.
#[test]
fn drell_yan_is_the_same_with_either_virtual() {
    let [analytic, loops] = ["analytic", "loops"].map(|source| {
        let bench = Bench::new();
        let pdf = bench.cwd.path().join("pdf");
        synthetic_pdf_set(&pdf);
        let output = bench
            .command(&["integrate"])
            .pdf_data_path(&pdf)
            .arg(cards().join("dy13_nlo_proc_card.dat"))
            .arg("--run-card")
            .arg(cards().join("dy13_m60_120_mu_mz_run_card.dat"))
            .arg("--out")
            .arg(bench.out())
            .args(["--virtual", source, "--fixed-budget"])
            .args(["--neval", "10000", "--niter", "4"])
            .output()
            .expect("spawn vibegraph");
        assert!(output.status.success(), "{}", stderr_of(&output));
        let text = std::fs::read_to_string(bench.out().join("nlo.json")).unwrap();
        let record: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(record["result"]["virtual"]["provider"], source);
        assert_eq!(record["result"]["virtual"]["points_without_value"], 0);
        record["result"].clone()
    });
    assert!(loops["virtual"]["points"].as_u64().unwrap() > 1000);
    assert_eq!(loops["virtual"]["points"], analytic["virtual"]["points"]);
    assert_same_parts("p p > e+ e-", &analytic, &loops, 4);
}

/// Assert that two results have the same `count` parts, each the same number to rounding.
#[track_caller]
fn assert_same_parts(what: &str, a: &Value, b: &Value, count: usize) {
    let [a, b] = [a, b].map(|r| r["parts"].as_array().unwrap());
    assert_eq!((a.len(), b.len()), (count, count), "{what}");
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a["part"], b["part"]);
        let [x, y] = [a, b].map(|part| part["sigma"].as_f64().unwrap());
        assert!(
            (x - y).abs() < 1e-9 * x.abs(),
            "{what}, {}: {x}, {y}",
            a["part"]
        );
    }
}

/// `--virtual loops` where there are no loops to compute or none that can be: each refused
/// with what to change, or with the reason.
///
/// Three partons are refused under a card that cuts on no jet, and accepted under one that
/// does. Loops of a massless `b` without the `t` are refused where they would couple to a `Z`,
/// and accepted where they would not, or with the `t`.
#[test]
fn loops_are_refused_where_there_are_none() {
    let bench = Bench::new();
    let card = beams_at_500();
    let refused =
        |process: &str| bench.refusal(process, Some(&card), &["--virtual", "loops", "--check"]);
    contains(
        &refused("e+ e- > j j"),
        &["--virtual loops", "at leading order", "[QCD]"],
    );
    contains(
        &refused("import model sm-no_t_mass\ne+ e- > u u~ [QCD]"),
        &["no_t_mass", "ckm_no_b_mass"],
    );
    contains(
        &refused("import model sm-no_b_mass\ne+ e- > u u~ g / t [QCD]"),
        &[
            "closed loops of the massless quarks d, u, s, c, b with a 'Z' attached",
            "do not cancel",
        ],
    );
    contains(
        &refused("e+ e- > j j j [QCD]"),
        &["more than two outgoing partons", "cut on jets", "set ptj"],
    );
    let jets = card.clone() + THREE_JETS;
    let five = jets.clone() + "5 = maxjetflavor\n";
    for (process, card) in [
        ("import model sm-no_b_mass\ne+ e- > u u~ [QCD]", &card),
        ("import model sm-no_b_mass\ne+ e- > j j j [QCD]", &five),
        (
            "import model loop_sm-ckm_no_b_mass\ne+ e- > j j j [QCD]",
            &five,
        ),
        ("e+ e- > j j j [QCD]", &jets),
        ("import model loop_sm\ne+ e- > j j j [QCD]", &jets),
    ] {
        let accepted = bench.integrate(process, Some(card), &["--virtual", "loops", "--check"]);
        assert!(accepted.status.success(), "{}", stderr_of(&accepted));
    }

    let enumerated = bench
        .command(&["enumerate", "--out"])
        .arg(bench.cwd.path().join("diagrams"))
        .arg(cards().join("ee_jj_nlo_proc_card.dat"))
        .output()
        .unwrap();
    assert!(enumerated.status.success(), "{}", stderr_of(&enumerated));
    let output = bench
        .command(&["integrate", "--virtual", "loops"])
        .arg(bench.cwd.path().join("diagrams/diagrams.bin.zst"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    contains(
        &stderr_of(&output),
        &["no one-loop counterterms", "integrate the proc card itself"],
    );
}

/// Without `--virtual` the closed form is used where it covers the process, and the loops
/// elsewhere, over the same model with its counterterms; the log says which, why, and which
/// massive quarks the loops lack where the card takes any out. From a diagram artifact there is no
/// model with counterterms to go to, which the refusal says beside what the closed form
/// lacks.
#[test]
fn the_source_of_the_loops_follows_the_process() {
    let bench = Bench::new();
    let jets = beams_at_500() + THREE_JETS;
    let said = |process: &str, more: &[&str]| {
        let output = bench.integrate(process, Some(&jets), &[&["--check"], more].concat());
        assert!(output.status.success(), "{}", stderr_of(&output));
        stderr_of(&output)
    };
    let two = said("e+ e- > j j [QCD]", &[]);
    contains(&two, &["virtual:  analytic, by the closed form covers"]);
    let three = said("e+ e- > j j j [QCD]", &[]);
    contains(
        &three,
        &[
            "virtual:  loops, by the closed form does not cover the process",
            "3 coloured external legs",
            "loop_sm",
        ],
    );
    let decoupled = said("e+ e- > j j j / b t [QCD]", &[]);
    contains(
        &decoupled,
        &[
            "virtual:  loops, by",
            "WARN",
            "leave out the closed loops of the massive quarks b, t",
        ],
    );
    let same = said("e+ e- > j j [QCD]", &["--virtual", "loops"]);
    contains(&same, &["virtual:  loops, by --virtual loops"]);
    for quiet in [&two, &three, &same] {
        assert!(!quiet.contains("massive quarks"), "{quiet}");
    }

    let process = bench.cwd.path().join("process.dat");
    std::fs::write(&process, "import model sm\ngenerate e+ e- > j j j [QCD]\n").unwrap();
    let enumerated = bench
        .command(&["enumerate", "--out"])
        .arg(bench.cwd.path().join("diagrams"))
        .arg(process)
        .output()
        .unwrap();
    assert!(enumerated.status.success(), "{}", stderr_of(&enumerated));
    let output = bench
        .command(&["integrate", "--check", "--run-card"])
        .arg(bench.cwd.path().join("run_card.dat"))
        .arg(bench.cwd.path().join("diagrams/diagrams.bin.zst"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    contains(
        &stderr_of(&output),
        &[
            "3 coloured external legs",
            "no one-loop counterterms",
            "integrate the proc card itself",
        ],
    );
}

/// The run card that aMC@NLO's reference cross section was computed with gives, at one seed,
/// the numbers of the vibegraph card of the same row to the last digit, and is refused as it
/// stands, since its shower is not Pythia 8.
///
/// Catches a scale, a jet definition or a cut of aMC@NLO's card that reaches the integrand
/// otherwise than by its own field. Blind to an error that both cards share: the cross
/// section itself is compared with aMC@NLO's in `validate_nlo_amcatnlo.rs`.
#[test]
fn amcatnlos_own_card_gives_the_cross_section_of_ours() {
    let bench = Bench::new();
    let run = |card: &str, more: &[&str]| {
        bench
            .command(&["integrate", "--output-ldjson", "--force", "--out"])
            .arg(bench.out())
            .args([
                "--fixed-budget",
                "--neval",
                "20000",
                "--niter",
                "3",
                "--seed",
                "5",
            ])
            .args(more)
            .arg(cards().join("ee_jj_nlo_proc_card.dat"))
            .arg("--run-card")
            .arg(cards().join(card))
            .output()
            .unwrap()
    };
    let result = |card: &str, more: &[&str]| {
        let output = run(card, more);
        assert!(output.status.success(), "{}", stderr_of(&output));
        let text = std::fs::read_to_string(bench.out().join("nlo.json")).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["result"].clone()
    };
    let theirs = "amcatnlo/ee500_jj_ptj100_etaj15_run_card.dat";
    let a = result(theirs, &["--matched", "none"]);
    let b = result("ee500_jj_ptj100_etaj15_run_card.dat", &[]);
    for field in [
        "sigma",
        "sigma_err",
        "lo",
        "parts",
        "mu_r",
        "alpha_s",
        "virtual",
    ] {
        assert_eq!(a[field], b[field], "{field}");
    }
    assert_eq!(a["mode"]["because"], "--matched none");
    assert_eq!(b["mode"]["run"], "fixed_order");
    let refused = run(theirs, &[]);
    assert!(!refused.status.success());
    contains(
        &stdout_of(&refused),
        &["parton_shower = HERWIG6", "--matched none"],
    );
}

/// Three jets at leading and next-to-leading order with the engine's amplitudes: the leading
/// order is that of leading-order runs, one per flavour, whose `ptj` and `drjj` on three massless partons are
/// the same cut as three anti-kT jets of that radius.
///
/// Catches a jet cut that leaves a divergent corner in, and a wrong Born or phase space of
/// three partons. The correction has no reference here: it is only finite, with few points
/// lost, and within what `αs` allows.
#[test]
fn three_jets_need_the_engine_and_a_jet_cut() {
    let run = |process: &str, cuts: &str, options: &[&str]| {
        let bench = Bench::new();
        let card = beams_at_500() + cuts;
        let budget = ["--fixed-budget", "--neval", "20000", "--niter", "3"];
        let args = [&budget[..], options].concat();
        let output = bench.integrate(process, Some(&card), &args);
        assert!(output.status.success(), "{}", stderr_of(&output));
        (stdout_of(&output), bench)
    };
    let (nlo, bench) = run("e+ e- > j j j [QCD]", THREE_JETS, &["--virtual", "loops"]);
    let mut reference = 0.0;
    for process in ["e+ e- > u u~ g", "e+ e- > d d~ g"] {
        let (lo, _) = run(process, "  50 = ptj\n  0.4 = drjj\n", &[]);
        let (sigma, error) = printed(&lo, "σ = ");
        assert!(error < 0.01 * sigma, "{process}: {sigma} ± {error}");
        // The second generation is a copy of the first.
        reference += 2.0 * sigma;
    }
    let (born, error) = printed(&nlo, "σ_LO = ");
    println!("{nlo}\nleading-order runs: {reference}");
    assert!(error < 0.04 * reference, "{born} ± {error}");
    assert!(
        (born - reference).abs() < 4.0 * error,
        "{born}, {reference}"
    );
    let (k, k_error) = printed(&nlo, "K = σ_NLO/σ_LO = ");
    assert!(k_error < 0.25 && (k - 1.0).abs() < 0.5, "{k} ± {k_error}");
    let record = std::fs::read_to_string(bench.out().join("nlo.json")).unwrap();
    let record: Value = serde_json::from_str(&record).unwrap();
    let virtuals = &record["result"]["virtual"];
    let [points, lost] = ["points", "points_without_value"].map(|f| virtuals[f].as_f64().unwrap());
    assert!(points > 0.0 && lost < 1e-3 * points, "{virtuals}");
}

/// A lepton pair and a jet at protons from the committed cards goes over the FKS sectors:
/// `σ_LO` is that of leading-order runs, whose `ptj` and `etaj` on the one massless parton
/// are the same cut, and the record says how the correction is made up.
///
/// Catches a card's cuts, beams or scales that do not reach the sectors, a flavour left out
/// or counted twice, and parts that do not add up. Blind to the correction itself, which is
/// only bounded.
#[test]
fn a_jet_beside_a_lepton_pair_goes_over_the_sectors() {
    let bench = Bench::new();
    let pdf = bench.cwd.path().join("pdf");
    synthetic_pdf_set(&pdf);
    let card = jet_card();
    let run = |process: &str, options: &[&str], card: &str, name: &str| {
        let bench = Bench::new();
        let path = bench.cwd.path().join("run_card.dat");
        std::fs::write(&path, card).unwrap();
        let process_card = bench.cwd.path().join(name);
        std::fs::write(
            &process_card,
            format!("import model sm\ngenerate {process}\n"),
        )
        .unwrap();
        let output = bench
            .command(&["integrate"])
            .pdf_data_path(&pdf)
            .arg(process_card)
            .arg("--run-card")
            .arg(path)
            .arg("--out")
            .arg(bench.out())
            .arg("--fixed-budget")
            .args(options)
            .output()
            .expect("spawn vibegraph");
        assert!(output.status.success(), "{}", stderr_of(&output));
        (stdout_of(&output), bench)
    };
    let budget = ["--neval", "40000", "--niter", "4"];
    let options = [&budget[..], &["--virtual", "loops"]].concat();
    let (nlo, bench) = run("p p > e+ e- j [QCD]", &options, &card, "nlo.dat");
    // One parton is its own jet, and a leading-order run reads no algorithm.
    let without_algorithm: Vec<&str> = (card.lines())
        .filter(|line| {
            !["= jetalgo", "= jetradius"]
                .iter()
                .any(|name| line.contains(name))
        })
        .collect();
    let without_algorithm = without_algorithm.join("\n") + "\n";
    let (lo, _) = run("p p > e+ e- j", &budget, &without_algorithm, "lo.dat");
    println!("{nlo}\n{lo}");
    let (reference, reference_error) = printed(&lo, "σ = ");
    let (born, error) = printed(&nlo, "σ_LO = ");
    let error = error.hypot(reference_error);
    assert!(error < 0.02 * reference, "{born}, {reference} ± {error}");
    assert!(
        (born - reference).abs() < 4.0 * error,
        "{born} against {reference} ± {error}"
    );

    let record = std::fs::read_to_string(bench.out().join("nlo.json")).unwrap();
    let record: Value = serde_json::from_str(&record).unwrap();
    let result = &record["result"];
    assert_eq!(result["subtraction"], "fks_sectors");
    let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{v} in {record:#}"));
    let parts = result["parts"].as_array().unwrap();
    let names: Vec<&str> = parts.iter().map(|p| p["part"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "born",
            "virtual",
            "integrated",
            "real_minus_counterevents",
            "remnants"
        ]
    );
    let total = number(&result["sigma"]);
    let sum: f64 = parts.iter().map(|p| number(&p["sigma"])).sum();
    // The total combines the iterations of each channel with weights of its own.
    assert!(
        (sum - total).abs() < 2.0 * number(&result["sigma_err"]),
        "{sum}, {total}"
    );
    // Exchanging the beams changes nothing, and quarks of different charge, gluons and
    // antiquarks give cross sections far apart.
    let borns = result["by_born"].as_array().unwrap();
    let sum: f64 = borns.iter().map(|b| number(&b["sigma"])).sum();
    assert!((sum / total - 1.0).abs() < 1e-9, "{sum}, {total}");
    assert_eq!(borns.len(), 12);
    let sum: f64 = borns.iter().map(|b| number(&b["lo"]["sigma"])).sum();
    let all = number(&result["lo"]["sigma"]);
    assert!((sum / all - 1.0).abs() < 1e-9, "{sum}, {all}");
    for part in &parts[1..] {
        let name = part["part"].as_str().unwrap();
        let sum: f64 = (borns.iter())
            .map(|b| number(&b["parts"][name]["sigma"]))
            .sum();
        let all = number(&part["sigma"]);
        assert!((sum - all).abs() < 1e-9 * total, "{name}: {sum}, {all}");
    }
    let incoming = |b: &Value| {
        let legs = &b["subprocesses"][0];
        [&legs[0], &legs[1]].map(|l| l.as_i64().unwrap())
    };
    let mut largest = 0.0_f64;
    for born in borns {
        let [a, b] = incoming(born);
        let other = borns.iter().find(|o| incoming(o) == [b, a]).unwrap();
        let [one, two] = [born, other].map(|b| number(&b["sigma"]));
        let error = number(&born["sigma_err"]).hypot(number(&other["sigma_err"]));
        println!("{a} {b}: {one} ± {}", born["sigma_err"]);
        assert!((one - two).abs() < 4.0 * error, "{a} {b}: {one}, {two}");
        largest = largest.max(number(&born["sigma"]) / number(&born["sigma_err"]));
    }
    assert!(largest > 5.0, "{largest}");
    let [k, k_error] = ["k_factor", "k_factor_err"].map(|f| number(&result[f]));
    assert!(k_error < 1.0, "K = {k} ± {k_error}");
    assert!((k - 1.0).abs() < 1.0 + 3.0 * k_error, "K = {k} ± {k_error}");
    let virtuals = &result["virtual"];
    let [points, lost] = ["points", "fraction_without_value"].map(|f| number(&virtuals[f]));
    // The share of the points that asks for an amplitude.
    let share = points / number(&result["points"]);
    assert!((0.001..0.02).contains(&share), "{share}");
    assert!(lost < 1e-2, "{virtuals}");
}

/// The run card of the rows with jets, with the default set in place of theirs.
fn jet_card() -> String {
    std::fs::read_to_string(cards().join("dy13_4f_jets_ptj30_run_card.dat"))
        .unwrap()
        .replace("260400  = lhaid", "247000  = lhaid")
}

/// A lepton pair and a jet at protons is refused without what it needs: a jet cut, one
/// factorisation scale, the loops. The process without the jet stays with the dipoles.
#[test]
fn a_jet_beside_a_lepton_pair_is_refused_without_its_settings() {
    let bench = Bench::new();
    let pdf = bench.cwd.path().join("pdf");
    synthetic_pdf_set(&pdf);
    let card = jet_card();
    let run = |process: &str, card: &str, source: &str| {
        let path = bench.cwd.path().join("card.dat");
        std::fs::write(&path, card).unwrap();
        let process_card = bench.cwd.path().join("process.dat");
        std::fs::write(
            &process_card,
            format!("import model sm\ngenerate {process}\n"),
        )
        .unwrap();
        let output = bench
            .command(&["integrate", "--check", "--virtual", source])
            .pdf_data_path(&pdf)
            .arg(process_card)
            .arg("--run-card")
            .arg(path)
            .output()
            .expect("spawn vibegraph");
        (output.status.success(), stderr_of(&output))
    };
    let replaced = |from: &str, to: &str| {
        assert!(card.contains(from), "{from}");
        card.replace(from, to)
    };
    let one_jet = "p p > e+ e- j [QCD]";
    let (accepted, text) = run(one_jet, &card, "loops");
    assert!(accepted, "{text}");
    for (card, source, expected) in [
        (
            replaced("30.0  = ptj", "0.0  = ptj").replace("4.5   = etaj", "-1  = etaj"),
            "loops",
            &["diverges without a cut on jets", "ptj"][..],
        ),
        (
            replaced("91.1880 = dsqrt_q2fact2", "80.0 = dsqrt_q2fact2"),
            "loops",
            &["dsqrt_q2fact1 = 91.188", "dsqrt_q2fact2 = 80", "equal"],
        ),
        (card.clone(), "analytic", &["no one-loop amplitude"]),
    ] {
        let (accepted, text) = run(one_jet, &card, source);
        assert!(!accepted, "accepted with {source}");
        contains(&text, expected);
    }
}

/// Under `--output-ldjson` the result is one object with the fields of a leading-order
/// one that a reader needs, marked as next to leading order, and the progress stream
/// reaches the last of its planned phases.
///
/// Catches a text line on the stream, and a phase plan that is the leading-order one.
#[test]
fn the_ldjson_result_is_one_marked_object() {
    let bench = Bench::new();
    let output = bench.integrate(
        "e+ e- > u u~ [all=QCD]",
        Some(&beams_at_500()),
        &[
            "--output-ldjson",
            "--fixed-budget",
            "--neval",
            "3000",
            "--niter",
            "4",
        ],
    );
    assert!(output.status.success(), "{}", stderr_of(&output));
    let lines: Vec<Value> = stdout_of(&output)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l:?}: {e}")))
        .collect();
    let result = lines.last().unwrap();
    assert_eq!(result["kind"], "result");
    assert_eq!(result["perturbative_order"], "NLO QCD");
    assert_eq!(result["process"], "e+ e- > u u~ [QCD]");
    assert_eq!(result["observable"], "cross_section");
    assert_eq!(result["unit"], "pb");
    assert_eq!(result["stop_reason"], "fixed_budget");
    assert_eq!(result["mu_f"]["type"], "no_densities");
    assert_eq!(result["n_f"], 4);
    for field in [
        "sigma",
        "sigma_err",
        "sigma_abs",
        "k_factor",
        "k_factor_err",
    ] {
        assert!(result[field].is_f64(), "{field} in {result:#}");
    }
    let started = lines
        .iter()
        .filter(|l| l["kind"] == "phase" && l["event"] == "start")
        .count();
    let planned = lines
        .iter()
        .rev()
        .find_map(|l| l["fields"]["phases"].as_u64());
    assert_eq!(planned, Some(started as u64));
}

/// `--check` runs every refusal of a next-to-leading-order run and samples nothing.
#[test]
fn check_accepts_without_sampling_and_refuses_with_the_same_words() {
    let bench = Bench::new();
    let output = bench.integrate("e+ e- > j j [QCD]", Some(&beams_at_500()), &["--check"]);
    assert!(output.status.success(), "{}", stderr_of(&output));
    contains(&stdout_of(&output), &["check ok: e+ e- > j j [QCD]"]);
    assert!(!bench.out().exists());
    let refused = bench.refusal("e+ e- > j j [QCD]", None, &["--check"]);
    contains(&refused, &["drjj = 0.4 (set 0)"]);
}

/// Every setting of a run card without a next-to-leading-order meaning is named in one
/// refusal with the value to set, for the default card as for a written one.
///
/// Catches a default switched off silently for a `[QCD]` card, and a refusal that has
/// the user find the settings one run at a time.
#[test]
fn a_leading_order_run_card_is_refused_with_every_setting_to_change() {
    let bench = Bench::new();
    let cuts = [
        "drjj = 0.4 (set 0)",
        "draj = 0.4 (set 0)",
        "drjl = 0.4 (set 0)",
        "set fixed_ren_scale = True",
    ];
    let written = bench.refusal("e+ e- > j j [QCD]", Some(&fixed_beams(250, 250)), &[]);
    contains(&written, &cuts);
    assert!(
        !written.contains("fixed_fac_scale"),
        "no densities:\n{written}"
    );
    // Proton beams, refused before any parton densities are looked for.
    let default = bench.refusal("p p > e+ e- [QCD]", None, &[]);
    contains(&default, &cuts);
    contains(
        &default,
        &["set fixed_fac_scale = True", "no --run-card was given"],
    );
    let one = bench.refusal(
        "e+ e- > j j [QCD]",
        Some(&(beams_at_500() + "  15 = mmjj\n")),
        &[],
    );
    contains(&one, &["mmjj = 15 (set 0)"]);
    assert!(!one.contains("drjj ="), "{one}");
}

/// The committed cards of the 500 GeV row with a jet cut run through the binary: the
/// leading order is the uncut closed form's share within the cut, and the ratio is not
/// the uncut `1 + αs/π`. The card's text is in the record.
///
/// Catches `ptj` and `etaj` read as switched off, and a card whose jet fields do not
/// reach the observable. One seed is a smoke test, and the ratio's value has no
/// reference here.
#[test]
fn a_jet_cut_from_the_committed_card_reaches_the_cross_section() {
    let run = |card: &str| {
        let bench = Bench::new();
        let output = bench
            .command(&["integrate"])
            .arg(cards().join("ee_jj_nlo_proc_card.dat"))
            .arg("--run-card")
            .arg(cards().join(card))
            .arg("--out")
            .arg(bench.out())
            .args(["--fixed-budget", "--neval", "20000", "--niter", "6"])
            .output()
            .expect("spawn vibegraph");
        assert!(output.status.success(), "{}", stderr_of(&output));
        let record = std::fs::read_to_string(bench.out().join("nlo.json")).unwrap();
        let record: Value = serde_json::from_str(&record).unwrap();
        (stdout_of(&output), record)
    };
    let (uncut, _) = run("ee500_jj_run_card.dat");
    let (cut, record) = run("ee500_jj_ptj100_etaj15_run_card.dat");
    let accepted = {
        let cos = 1.5_f64.tanh().min((1.0 - 0.4_f64 * 0.4).sqrt());
        0.75 * (cos + cos.powi(3) / 3.0)
    };
    let ((lo, lo_error), (uncut_lo, _)) = (printed(&cut, "σ_LO = "), printed(&uncut, "σ_LO = "));
    assert!(lo_error < 5e-3 * lo);
    assert!(
        (lo / uncut_lo / accepted - 1.0).abs() < 2e-2,
        "{lo}, {uncut_lo}"
    );
    let ((k, k_error), (uncut_k, _)) = (
        printed(&cut, "K = σ_NLO/σ_LO = "),
        printed(&uncut, "K = σ_NLO/σ_LO = "),
    );
    assert!(k < uncut_k - 5.0 * k_error, "{k} ± {k_error}, {uncut_k}");
    assert!(record.to_string().contains("100.0 = ptj"), "{record:#}");
}

/// A jet algorithm or radius off its default is refused by a leading-order run, whose
/// jet cuts act on partons, and one that is none by a `[QCD]` run.
///
/// Catches a setting that has no effect and says nothing.
#[test]
fn jet_definitions_without_an_effect_are_refused() {
    let bench = Bench::new();
    for (line, expected) in [
        ("-1 = jetalgo", "jetalgo = -1"),
        ("0.4 = jetradius", "jetradius = 0.4"),
    ] {
        let card = format!("{}  {line}\n", fixed_beams(250.0, 250.0));
        let text = bench.refusal("e+ e- > u u~", Some(&card), &["--check"]);
        contains(&text, &[expected, "[QCD]"]);
    }
    let defaults = fixed_beams(250.0, 250.0) + "  1 = jetalgo\n  0.7 = jetradius\n";
    let output = bench.integrate("e+ e- > u u~", Some(&defaults), &["--check"]);
    assert!(output.status.success(), "{}", stderr_of(&output));
    let text = bench.refusal(
        "e+ e- > j j [QCD]",
        Some(&(beams_at_500() + "  20 = ptj\n  2 = jetalgo\n")),
        &[],
    );
    contains(&text, &["jetalgo = 2 is no jet algorithm"]);
}

/// Processes without a next-to-leading-order cross section here, each refused for its
/// own reason.
///
/// `p p > t t~` has a massive coloured leg, four coloured legs and a Born with a power
/// of `αs`; the mass is the reason given, because no virtual amplitude would lift it.
#[test]
fn processes_outside_the_class_are_refused_with_their_reason() {
    let bench = Bench::new();
    let card = beams_at_500();
    for (process, expected) in [
        (
            "p p > t t~ [QCD]",
            &[
                "coloured leg 3 (PDG code 6) has mass",
                "only massless partons",
            ][..],
        ),
        (
            "e+ e- > j j j [QCD]",
            &["no one-loop amplitude", "coloured external legs"],
        ),
        (
            "u u~ > e+ e- [QCD]",
            &["has a coloured beam", "parton densities"],
        ),
        (
            "l+ l- > j j [QCD]",
            &["different incoming particles", "name one initial state"],
        ),
        (
            "p p > e+ e- j [QCD]",
            &["no one-loop amplitude", "coloured external legs"],
        ),
        ("e+ e- > z [QCD]", &["single outgoing particle"]),
        (
            "e+ e- > j j QED^2==4 [QCD]",
            &["a squared-order selection is not supported"],
        ),
    ] {
        let analytic = ["--virtual", "analytic"];
        contains(&bench.refusal(process, Some(&card), &analytic), expected);
    }
    // One Born at order QED=2 and one at QED=3.
    let mixed = bench.refusal(
        "e+ e- > u u~ [QCD]\nadd process e+ e- > d d~ h [QCD]",
        Some(&card),
        &[],
    );
    contains(
        &mixed,
        &["different coupling orders (QED=2 and QED=3)", "'=='"],
    );
}

/// Loop specifications other than `[QCD]`, and lines a `[QCD]` cannot join, are refused
/// by the card reader with what was written.
#[test]
fn other_loop_specifications_are_refused_with_their_reason() {
    let bench = Bench::new();
    for (process, expected) in [
        (
            "p p > e+ e- [QED]",
            "the perturbed order 'QED' is not supported",
        ),
        ("p p > e+ e- [real=QCD]", "the mode 'real' asks for part"),
        ("t > w+ b [QCD]", "'[...]' is on a decay"),
        (
            "e+ e- > j j $ z [QCD]",
            "'$ z' selects among the Born diagrams",
        ),
        (
            "e+ e- > j j [QCD]\nadd process e+ e- > mu+ mu-",
            "a card has one order",
        ),
    ] {
        contains(&bench.refusal(process, None, &[]), &[expected]);
    }
}

/// Options that steer the leading-order sampler are refused, all in one message, and
/// not ignored.
#[test]
fn leading_order_sampler_options_are_refused() {
    let bench = Bench::new();
    let refused = bench.refusal(
        "e+ e- > j j [QCD]",
        Some(&beams_at_500()),
        &[
            "--allocate",
            "by-alpha",
            "--alpha-floor",
            "off",
            "--map-tau",
            "log",
            "--grid-max-bin-width",
            "30",
            "--min-refine-accepted",
            "0",
        ],
    );
    contains(
        &refused,
        &[
            "--allocate by-alpha",
            "--alpha-floor",
            "--map-tau",
            "--grid-max-bin-width",
            "--min-refine-accepted",
            "cannot be used with a [QCD] process card",
        ],
    );
}

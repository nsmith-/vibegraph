//! `vibegraph integrate`'s cross section of each process line: the
//! `process_lines` of its ldjson result, and the warnings that name a line or a
//! phase space the cuts reject whole.
//!
//! Hermetic: the Standard Model is interned in the binary and the PDF set is a
//! synthetic grid, so the cross sections are not the physical ones.
//!
//! What it cannot see: how a flavour group that holds subprocesses of several
//! lines divides a single point's value, which `proton`'s unit tests compare
//! with each line on its own.

mod common;

use std::path::Path;
use std::process::Output;

use common::{synthetic_pdf_set, PdfDataPath};
use serde_json::Value;
use vibegraph::artifact::IntegrateArtifact;

const RUN_CARD: &str = "  1 = lpp1
  1 = lpp2
  6500.0 = ebeam1
  6500.0 = ebeam2
  lhapdf = pdlabel
  247000 = lhaid
  20.0 = ptj
";

struct Session {
    tmp: tempfile::TempDir,
}

impl Session {
    fn new(proc_card: &str, run_card: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        synthetic_pdf_set(&tmp.path().join("pdf"));
        std::fs::write(tmp.path().join("proc_card.dat"), proc_card).unwrap();
        std::fs::write(tmp.path().join("run_card.dat"), run_card).unwrap();
        Session { tmp }
    }

    fn dir(&self) -> &Path {
        self.tmp.path()
    }

    fn run(&self, args: &[&str]) -> Output {
        common::vibegraph(self.dir(), &self.dir().join("home"))
            .env("VIBEGRAPH_NO_NETWORK", "1")
            .pdf_data_path(self.dir().join("pdf"))
            .args(args)
            .output()
            .expect("spawn vibegraph")
    }

    /// The ldjson stream of an integration of `input`, whose process lines
    /// `inspect` is checked to read back from the artifact, and whose
    /// configurations there are checked to add up to its cross section.
    fn integrate(&self, input: &str, seed: u32) -> Vec<Value> {
        self.integrate_with(input, seed, &[])
    }

    /// [`integrate`](Self::integrate) with further arguments.
    fn integrate_with(&self, input: &str, seed: u32, extra: &[&str]) -> Vec<Value> {
        let seed = seed.to_string();
        let args = [
            "integrate",
            input,
            "--run-card",
            "run_card.dat",
            "--out",
            "run",
            "--force",
            "--seed",
            &seed,
            "--fixed-budget",
            "--neval",
            "4000",
            "--niter",
            "3",
            "--output-ldjson",
        ];
        let stream = objects(&self.run(&[&args, extra].concat()));
        let inspected = objects(&self.run(&["inspect", "run/grid.bin.zst", "--output-ldjson"]));
        assert_eq!(
            lines(result(&inspected)),
            lines(result(&stream)),
            "inspect reads back other process lines than integrate reported"
        );
        let artifact =
            IntegrateArtifact::read_from_path(&self.dir().join("run/grid.bin.zst")).unwrap();
        let sum: f64 = artifact.configurations.iter().map(|c| c.sigma).sum();
        assert!(
            (sum / artifact.sigma_pb - 1.0).abs() < 1e-9,
            "the configurations add up to {sum} of {} pb",
            artifact.sigma_pb
        );
        stream
    }

    /// Neither the scan of `stream`, the integration's, nor a generation's own
    /// scan of its artifact warns that a channel's share of the cross section
    /// is missing, and both say how many channels carry none.
    fn assert_no_share_called_missing(&self, stream: &[Value]) {
        let generated = objects(&self.run(&[
            "generate",
            "run/grid.bin.zst",
            "--rescan",
            "--seed",
            "2",
            "--nevents",
            "20",
            "--out",
            "events.lhe",
            "--output-ldjson",
        ]));
        for stream in [stream, &generated] {
            assert_eq!(
                warnings(stream, "produced no point in the weight scan"),
                Vec::<&str>::new()
            );
            assert_eq!(
                messages(stream, "INFO", "carry no cross section in the integration").len(),
                1
            );
        }
    }
}

/// The ldjson objects of a run that succeeded.
fn objects(output: &Output) -> Vec<Value> {
    let stdout = common::stdout_of(output);
    assert!(output.status.success(), "{stdout}");
    common::ldjson_objects(&stdout)
}

fn result(stream: &[Value]) -> &Value {
    let last = stream.last().expect("a stream");
    assert_eq!(last["kind"], "result", "{last}");
    last
}

/// The messages of the stream's warnings that hold `needle`.
fn warnings<'a>(stream: &'a [Value], needle: &str) -> Vec<&'a str> {
    messages(stream, "WARN", needle)
}

/// The messages of the stream's `level` events that hold `needle`.
fn messages<'a>(stream: &'a [Value], level: &str, needle: &str) -> Vec<&'a str> {
    stream
        .iter()
        .filter(|o| o["kind"] == "log" && o["level"] == level)
        .filter_map(|o| o["fields"]["message"].as_str())
        .filter(|m| m.contains(needle))
        .collect()
}

fn lines(result: &Value) -> &Vec<Value> {
    result["process_lines"].as_array().expect("process_lines")
}

/// The lines' cross sections add up to the run's, to rounding.
fn assert_lines_sum_to_sigma(result: &Value) {
    let sum: f64 = lines(result)
        .iter()
        .map(|l| l["sigma"].as_f64().expect("a line's sigma"))
        .sum();
    let sigma = result["sigma"].as_f64().unwrap();
    assert!(
        (sum - sigma).abs() <= 1e-12 * sigma.abs(),
        "the lines sum to {sum}, the run is {sigma}"
    );
}

/// `ptj2min` rejects every point of `p p > z j`, which has one jet: its line is
/// in the record at zero with the cut named, a warning names both, and the
/// second line carries the whole cross section.
#[test]
fn a_line_the_cuts_reject_whole_is_named_with_its_cut() {
    let session = Session::new(
        "import model sm\ngenerate p p > z j\nadd process p p > z j j\n",
        &format!("{RUN_CARD}  30.0 = ptj2min\n"),
    );
    let stream = session.integrate("proc_card.dat", 1);
    let result = result(&stream);
    let lines = lines(result);
    assert_eq!(lines.len(), 2, "{lines:?}");

    let zeroed = &lines[0];
    assert_eq!(zeroed["line"], 1);
    assert_eq!(zeroed["process"], "p p > z j");
    assert_eq!(zeroed["process_id"], 1);
    assert_eq!(zeroed["sigma"], 0.0);
    assert_eq!(zeroed["zeroed_by"]["type"], "cuts");
    assert_eq!(zeroed["zeroed_by"]["cut"], "ptj2min");

    assert_eq!(lines[1]["line"], 2);
    assert!(lines[1]["zeroed_by"].is_null(), "{}", lines[1]);
    assert!(lines[1]["sigma"].as_f64().unwrap() > 0.0);
    assert_lines_sum_to_sigma(result);

    let told = warnings(&stream, "has no cross section");
    assert_eq!(told.len(), 1, "{told:?}");
    for part in ["`p p > z j`", "ptj2min = 30", "needs 2 jets", "has 1"] {
        assert!(told[0].contains(part), "{part:?} in {told:?}");
    }

    // Its channels have no share of the cross section for the scan to miss.
    session.assert_no_share_called_missing(&stream);
}

/// A line of one outgoing particle under a transverse-momentum minimum is left
/// out of the sum when the card is decomposed: the record still holds it, at
/// zero and for the cuts, and only the decomposition warns of it.
#[test]
fn a_single_particle_line_its_pt_minimum_cuts_stays_in_the_record() {
    let session = Session::new(
        "import model sm\ngenerate p p > z\nadd process p p > z j\n",
        &format!("{RUN_CARD}  {{23: 10.0}} = pt_min_pdg\n  False = use_syst\n"),
    );
    let stream = session.integrate("proc_card.dat", 1);
    let result = result(&stream);
    let zeroed = &lines(result)[0];
    assert_eq!(zeroed["process"], "p p > z");
    assert_eq!(zeroed["sigma"], 0.0);
    assert_eq!(zeroed["zeroed_by"]["type"], "cuts");
    assert_lines_sum_to_sigma(result);
    assert!(
        !warnings(&stream, "single-particle final states").is_empty(),
        "the decomposition does not name the line"
    );
    assert_eq!(
        warnings(&stream, "no cross section"),
        Vec::<&str>::new(),
        "the line is warned of twice"
    );
}

/// A massless line with no leg in the sum `htjmin` bounds has no point that
/// passes and no lower end to draw `ŝ` from: it is left out, the record holds it
/// at zero with the cut, one warning names both, and the events are drawn from
/// the other line.
#[test]
fn a_line_htjmin_removes_is_left_out_of_the_sum() {
    let session = Session::new(
        "import model sm\ngenerate p p > ve ve~\nadd process p p > ve ve~ j\n",
        &format!("{RUN_CARD}  60.0 = htjmin\n"),
    );
    let stream = session.integrate("proc_card.dat", 1);
    let result = result(&stream);
    let zeroed = &lines(result)[0];
    assert_eq!(zeroed["sigma"], 0.0);
    assert_eq!(zeroed["zeroed_by"]["type"], "cuts", "{zeroed}");
    assert_eq!(zeroed["zeroed_by"]["cut"], "htjmin", "{zeroed}");
    assert!(lines(result)[1]["sigma"].as_f64().unwrap() > 0.0);
    assert_lines_sum_to_sigma(result);
    let told = warnings(&stream, "htjmin");
    assert_eq!(told.len(), 1, "{told:?}");
    for part in [
        "`p p > ve ve~` (process line 1, @1) has no cross section",
        "htjmin = 60 needs 1 jet and the final state has 0",
    ] {
        assert!(told[0].contains(part), "{part:?} in {told:?}");
    }
    let generated = objects(&session.run(&[
        "generate",
        "run/grid.bin.zst",
        "--rescan",
        "--seed",
        "2",
        "--nevents",
        "20",
        "--out",
        "events.lhe",
        "--output-ldjson",
    ]));
    assert_eq!(
        self::result(&generated)["events_written"],
        20,
        "{generated:?}"
    );
}

/// The phase space `ihtmin` removes from a line that keeps another, here the
/// neutrinos beside the massive `b` quarks, is named on its own.
#[test]
fn a_phase_space_ihtmin_removes_is_named_within_its_line() {
    let session = Session::new(
        "import model sm\ndefine x = ve b\ndefine y = ve~ b~\ngenerate u u~ > x y QCD=2 QED=2\n",
        &format!("{RUN_CARD}  4 = maxjetflavor\n  50.0 = ihtmin\n"),
    );
    let stream = session.integrate("proc_card.dat", 1);
    assert!(lines(result(&stream))[0]["zeroed_by"].is_null());
    let told = warnings(&stream, "left out of the sum");
    assert_eq!(told.len(), 1, "{told:?}");
    for part in [
        "u u~ > ve ve~",
        "ihtmin = 50 needs 1 jet or b quark and the final state has 0",
    ] {
        assert!(told[0].contains(part), "{part:?} in {told:?}");
    }
}

/// With every line removed there is no cross section to integrate: the run is
/// refused as one whose points the cuts all reject, naming each phase space and
/// its cut, and banks nothing.
#[test]
fn a_card_whose_every_line_htjmin_removes_is_refused() {
    let session = Session::new(
        "import model sm\ngenerate p p > ve ve~\nadd process p p > e+ ve\n",
        &format!("{RUN_CARD}  60.0 = htjmin\n  0.0 = ptl\n"),
    );
    let output = session.run(&[
        "integrate",
        "proc_card.dat",
        "--run-card",
        "run_card.dat",
        "--out",
        "run",
        "--output-ldjson",
    ]);
    assert!(!output.status.success());
    let stdout = common::stdout_of(&output);
    let last: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(last["kind"], "refusal", "{last}");
    assert_eq!(last["error_kind"], "support", "{last}");
    let text = last["message"].as_str().unwrap();
    for part in [
        "the cuts reject every point",
        "u u~ > ve ve~",
        "@1 @2",
        "htjmin = 60",
    ] {
        assert!(text.contains(part), "{part:?} in {text}");
    }
    assert!(!session.dir().join("run/grid.bin.zst").exists());
}

/// A phase space the cuts reject whole is named where the line it belongs to
/// has another that passes: a `b` floor above half the collision energy leaves
/// the line its `d` quarks.
#[test]
fn a_phase_space_the_cuts_reject_whole_is_named_within_its_line() {
    let session = Session::new(
        "import model sm\ndefine q = d b\ngenerate g q > z q\n",
        &format!("{RUN_CARD}  4 = maxjetflavor\n  7000.0 = ptb\n"),
    );
    let stream = session.integrate("proc_card.dat", 1);
    let result = result(&stream);
    assert!(lines(result)[0]["zeroed_by"].is_null(), "{result}");
    let told = warnings(&stream, "have no cross section");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].contains("4.7 GeV") && told[0].contains("the cuts rejected every point"),
        "{told:?}"
    );
    session.assert_no_share_called_missing(&stream);
}

/// The channels of a line whose matrix element vanishes at the card are
/// reported as carrying nothing, not as a share the sample lacks; the record
/// gives the line's reason.
#[test]
fn a_vanishing_line_has_no_share_to_miss() {
    let session = Session::new(
        "import model sm-ckm\ngenerate g u > w+ d\nadd process g u > w+ b\n",
        RUN_CARD,
    );
    std::fs::write(
        session.dir().join("param_card.dat"),
        "Block Wolfenstein\n    1 0.000000e+00 # lamWS\n",
    )
    .unwrap();
    let stream = session.integrate_with("proc_card.dat", 1, &["--param-card", "param_card.dat"]);
    let result = result(&stream);
    let vanishing = &lines(result)[1];
    assert_eq!(vanishing["sigma"], 0.0);
    assert_eq!(vanishing["zeroed_by"]["type"], "vanishing_matrix_element");
    assert_lines_sum_to_sigma(result);
    session.assert_no_share_called_missing(&stream);
}

/// Where no single cut can be shown to reject a line, the record and the
/// warning name the cuts together: a jet window `ptjmax` closes below `ptj`.
#[test]
fn a_line_zeroed_by_no_provable_cut_names_the_cuts() {
    let session = Session::new(
        "import model sm\ngenerate p p > e+ e-\nadd process p p > z j\n",
        &format!("{RUN_CARD}  10.0 = ptjmax\n"),
    );
    let stream = session.integrate("proc_card.dat", 1);
    let result = result(&stream);
    let zeroed = &lines(result)[1];
    assert_eq!(zeroed["sigma"], 0.0, "{zeroed}");
    assert_eq!(zeroed["zeroed_by"]["type"], "cuts", "{zeroed}");
    assert!(zeroed["zeroed_by"]["cut"].is_null(), "{zeroed}");
    let told = warnings(&stream, "the cuts rejected every point");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("`p p > z j`"), "{told:?}");
}

/// The same where the line shares its phase space with one the cuts accept: a
/// lepton window `ptlmax` closes below `ptl` leaves the neutrinos beside it alone.
#[test]
fn a_line_the_cuts_reject_beside_one_they_accept_names_the_cuts() {
    let session = Session::new(
        "import model sm\ngenerate u u~ > e+ e-\nadd process u u~ > ve ve~\n",
        &format!("{RUN_CARD}  30.0 = ptl\n  10.0 = ptlmax\n  20.0 = dsqrt_shat\n"),
    );
    let stream = session.integrate("proc_card.dat", 1);
    let result = result(&stream);
    let [zeroed, kept] = &lines(result)[..] else {
        panic!("{result}");
    };
    assert_eq!(zeroed["sigma"], 0.0, "{zeroed}");
    assert_eq!(zeroed["zeroed_by"]["type"], "cuts", "{zeroed}");
    assert!(kept["zeroed_by"].is_null(), "{kept}");
    assert_lines_sum_to_sigma(result);
}

/// Lines that share a phase space and its flavour groups are told apart, under
/// process numbers of their own and under one number given to both, and each
/// agrees with the line integrated alone over five seeds.
///
/// What it cannot see: a difference below the spread of five short runs.
#[test]
fn lines_sharing_a_phase_space_each_carry_their_own_cross_section() {
    const LINES: [&str; 2] = ["g u > z u", "g c > z c"];
    let mean = |card: &str, pick: &dyn Fn(&Value) -> Vec<f64>| -> Vec<(f64, f64)> {
        let session = Session::new(card, RUN_CARD);
        let runs: Vec<Vec<f64>> = (1..=5)
            .map(|seed| pick(result(&session.integrate("proc_card.dat", seed))))
            .collect();
        (0..runs[0].len())
            .map(|k| {
                let mean = runs.iter().map(|r| r[k]).sum::<f64>() / 5.0;
                let var = runs.iter().map(|r| (r[k] - mean).powi(2)).sum::<f64>() / 4.0;
                (mean, (var / 5.0).sqrt())
            })
            .collect()
    };
    let alone = LINES.map(|line| {
        mean(&format!("import model sm\ngenerate {line}\n"), &|r| {
            vec![r["sigma"].as_f64().unwrap()]
        })[0]
    });
    for tag in ["", " @3"] {
        let card = format!(
            "import model sm\ngenerate {}{tag}\nadd process {}{tag}\n",
            LINES[0], LINES[1]
        );
        let together = mean(&card, &|r| {
            assert_lines_sum_to_sigma(r);
            lines(r)
                .iter()
                .map(|l| l["sigma"].as_f64().unwrap())
                .collect()
        });
        assert_eq!(together.len(), 2);
        for (k, (got, want)) in together.iter().zip(&alone).enumerate() {
            let pull = (got.0 - want.0) / got.1.hypot(want.1);
            assert!(
                pull.abs() < 5.0,
                "{tag:?} line {k}: {got:?} together, {want:?} alone"
            );
            assert!(got.1 < 0.05 * got.0, "{tag:?} line {k}: {got:?} is loose");
        }
        assert!(together[0].0 > 2.0 * together[1].0, "{together:?}");
    }
}

/// From a diagram artifact, lines with process numbers of their own are told
/// apart, and neighbours that share a number are reported together, with the
/// reason in place of each one's cross section.
#[test]
fn a_diagram_artifact_tells_lines_apart_by_their_process_number() {
    for (tags, resolved) in [(["", ""], true), ([" @3", " @3"], false)] {
        let session = Session::new(
            &format!(
                "import model sm\ngenerate g u > z u{}\nadd process g c > z c{}\n",
                tags[0], tags[1]
            ),
            RUN_CARD,
        );
        let enumerated = session.run(&["enumerate", "proc_card.dat", "--out", "diagrams"]);
        assert!(
            enumerated.status.success(),
            "{}",
            common::stderr_of(&enumerated)
        );
        let stream = session.integrate("diagrams/diagrams.bin.zst", 1);
        let recorded = result(&stream);
        if resolved {
            let direct = session.integrate("proc_card.dat", 1);
            assert_eq!(lines(recorded), lines(result(&direct)));
            continue;
        }
        for (k, line) in lines(recorded).iter().enumerate() {
            assert_eq!(line["line"], k + 1);
            assert!(line["sigma"].is_null(), "{line}");
            let why = &line["sigma_missing"];
            assert_eq!(why["type"], "lines_share_process_number", "{line}");
            assert_eq!(why["lines"], serde_json::json!([1, 2]));
            let (sum, sigma) = (why["sigma"].as_f64(), recorded["sigma"].as_f64());
            assert!(
                (sum.unwrap() - sigma.unwrap()).abs() <= 1e-12 * sigma.unwrap(),
                "{line}"
            );
        }
    }
}

/// Fixed-energy lines, which differ in an outgoing polarization: each against
/// its own integration, within their errors.
#[test]
fn fixed_energy_lines_each_carry_their_own_cross_section() {
    let cards = common::fixed_beams(100.0, 100.0);
    let sigma = |card: &str| {
        let stream = Session::new(card, &cards).integrate("proc_card.dat", 1);
        result(&stream).clone()
    };
    const LINES: [&str; 2] = ["e+ e- > w+{0} w-", "e+ e- > w+{T} w-"];
    let joint = sigma(&format!(
        "import model sm\ngenerate {}\nadd process {}\n",
        LINES[0], LINES[1]
    ));
    assert_lines_sum_to_sigma(&joint);
    for (line, text) in lines(&joint).iter().zip(LINES) {
        let alone = sigma(&format!("import model sm\ngenerate {text}\n"));
        assert_eq!(lines(&alone).len(), 1);
        assert_eq!(lines(&alone)[0]["sigma"], alone["sigma"]);
        let value = |v: &Value, k: &str| v[k].as_f64().unwrap();
        let pull = (value(line, "sigma") - value(&alone, "sigma"))
            / value(line, "sigma_err").hypot(value(&alone, "sigma_err"));
        assert!(pull.abs() < 5.0, "{line} against {} alone", alone["sigma"]);
    }
}

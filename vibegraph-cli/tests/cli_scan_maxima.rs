//! `vibegraph scan-maxima`, and how `generate` picks between the recipe a scan
//! was chosen at, its flags and its defaults.
//!
//! Hermetic: the Standard Model is interned in the binary and the parton
//! densities are a synthetic grid.
//!
//! What none of these can see: a scan that misses a region of phase space.
//! Every comparison here is between numbers that read the same points, so a
//! maximum that is too low for a region neither side visited passes them all.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::OnceLock;

use common::PdfDataPath;
use serde_json::{json, Value};
use vibegraph::artifact::{
    IntegrateArtifact, MaximaScanRecord, ScanOrigin, StoredScanBudget, FORMAT_VERSION,
};
use vibegraph::generate::scan_seed;
use vibegraph::hadronic::Observable;

/// Four channels with heavy weight tails.
const ONE_PART: &str = "import model sm\ngenerate e+ e- > u u~ g\n";
/// Two final-state phase spaces, drawn on a pass each under `quota`.
const TWO_PARTS: &str = "import model sm\ngenerate p p > e+ e-\nadd process p p > e+ e- j\n";
/// Interference alone: its weights take either sign.
const SIGNED: &str = "import model sm\ngenerate u u~ > d d~ QCD^2==2\n";

const FIXED_BEAMS: &str = "  0 = lpp1\n  0 = lpp2\n  250 = ebeam1\n  250 = ebeam2\n  20 = ptj\n  \
                           0.4 = drjj\n";
const PROTON_BEAMS: &str = "  lhapdf = pdlabel\n  247000 = lhaid\n  40.0 = ptj\n  40.0 = mmll\n";

/// A directory of runs on one card, with the card's integration in it.
struct Session {
    tmp: tempfile::TempDir,
}

impl Session {
    fn new(proc_card: &str, run_card: &str) -> Session {
        let session = Session {
            tmp: tempfile::tempdir().unwrap(),
        };
        common::synthetic_pdf_set(&session.dir().join("pdf"));
        std::fs::write(session.path("proc_card.dat"), proc_card).unwrap();
        std::fs::write(session.path("run_card.dat"), run_card).unwrap();
        let output = session.run(
            "integrate proc_card.dat --run-card run_card.dat --out run --seed 7 --fixed-budget \
             --neval 8000 --niter 4",
        );
        assert!(output.status.success(), "{}", common::stdout_of(&output));
        session
    }

    fn dir(&self) -> &Path {
        self.tmp.path()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir().join(name)
    }

    fn command(&self, line: &str) -> std::process::Command {
        let mut cmd = common::vibegraph(self.dir(), self.dir());
        cmd.env("VIBEGRAPH_NO_NETWORK", "1")
            .pdf_data_path(self.path("pdf"))
            .args(line.split_whitespace())
            .arg("--output-ldjson");
        cmd
    }

    fn run(&self, line: &str) -> Output {
        self.command(line).output().expect("spawn vibegraph")
    }

    /// The stream of a command that succeeds.
    fn stream(&self, line: &str) -> Vec<Value> {
        let output = self.run(line);
        assert!(
            output.status.success(),
            "{line}: {}",
            common::stdout_of(&output)
        );
        common::ldjson_objects(&common::stdout_of(&output))
    }

    /// The result of a command that succeeds.
    fn result(&self, line: &str) -> Value {
        result(&self.stream(line))
    }

    /// The refusal of a command that fails.
    fn refusal(&self, line: &str) -> Value {
        let output = self.run(line);
        assert!(!output.status.success(), "{line} succeeded");
        let last = common::last_ldjson_object(&output);
        assert_eq!(last["kind"], "refusal", "{line}: {last}");
        last
    }

    fn artifact(&self, name: &str) -> IntegrateArtifact {
        IntegrateArtifact::read_from_path(&self.path(name)).unwrap()
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap()
    }
}

/// Where `Session::new` leaves the artifact.
const GRID: &str = "run/grid.bin.zst";

fn result(stream: &[Value]) -> Value {
    let last = stream.last().expect("a final object").clone();
    assert_eq!(last["kind"], "result", "{last}");
    last
}

/// The levels of the log lines that hold `needle`.
fn levels<'a>(stream: &'a [Value], needle: &str) -> Vec<&'a str> {
    stream
        .iter()
        .filter(|o| o["kind"] == "log")
        .filter(|o| {
            o["fields"]["message"]
                .as_str()
                .is_some_and(|m| m.contains(needle))
        })
        .map(|o| o["level"].as_str().expect("a level"))
        .collect()
}

/// The event records of a file, without its header and closing comment.
fn records(text: &str) -> &str {
    let (_, events) = text.split_once("<event>").expect("an event");
    let (events, _) = events.rsplit_once("</event>").expect("an event");
    events
}

/// One integration of [`ONE_PART`] and `scan-maxima` of it at truncation 0 and
/// `share*4`, as `chosen.bin.zst`, which no test writes to.
fn one_part() -> &'static Session {
    static SESSION: OnceLock<Session> = OnceLock::new();
    SESSION.get_or_init(|| {
        let session = Session::new(ONE_PART, FIXED_BEAMS);
        session.result(&format!(
            "scan-maxima {GRID} -o chosen.bin.zst --scan-points share*4"
        ));
        session
    })
}

/// As [`one_part`], of [`TWO_PARTS`].
fn two_parts() -> &'static Session {
    static SESSION: OnceLock<Session> = OnceLock::new();
    SESSION.get_or_init(|| {
        let session = Session::new(TWO_PARTS, PROTON_BEAMS);
        session.result(&format!(
            "scan-maxima {GRID} -o chosen.bin.zst --scan-points share*4"
        ));
        session
    })
}

/// Under `integrate`'s own recipe and no seed named, the scan is `integrate`'s
/// to the bit, on one phase space and on two.
#[test]
fn the_recipe_of_integrate_reproduces_its_maxima() {
    for session in [one_part(), two_parts()] {
        session.result(&format!(
            "scan-maxima {GRID} -o same.bin.zst --max-truncation 0.003 --scan-points share"
        ));
        let integrated = session.artifact(GRID).stored_maxima.expect("maxima");
        let scanned = session
            .artifact("same.bin.zst")
            .stored_maxima
            .expect("maxima");
        assert!(integrated.channels.iter().any(|c| c.w_max < c.w_peak));
        assert_eq!(integrated, scanned);
    }
}

/// A `generate` that names no recipe reads the chosen scan and reports it, and
/// two jobs on different seeds read the same one and write different events.
#[test]
fn a_bare_generate_reads_the_chosen_scan() {
    let session = one_part();
    let jobs: Vec<Value> = [3, 4]
        .map(|seed| {
            let stream = session.stream(&format!(
                "generate chosen.bin.zst --seed {seed} --nevents 200 -o bare{seed}.lhe"
            ));
            assert_eq!(
                levels(&stream, "maxima:   stored by scan-maxima: 4 times each"),
                ["INFO"]
            );
            assert_eq!(levels(&stream, "scan:     "), Vec::<&str>::new());
            result(&stream)
        })
        .into();
    for job in &jobs {
        assert_eq!(job["maxima"], "stored", "{job}");
        assert_eq!(job["maxima_scan"]["scan_points"], "share*4", "{job}");
        assert_eq!(job["maxima_scan"]["max_truncation"], 0.0, "{job}");
        assert_eq!(job["maxima_scan"]["origin"], "scan-maxima", "{job}");
    }
    assert_eq!(jobs[0]["maxima_scan"], jobs[1]["maxima_scan"]);
    let (a, b) = (session.text("bare3.lhe"), session.text("bare4.lhe"));
    assert_ne!(records(&a), records(&b));
    let scan_line = |text: &str| {
        text.lines()
            .find(|l| l.starts_with("maxima "))
            .expect("the header names the scan")
            .to_string()
    };
    assert_eq!(scan_line(&a), scan_line(&b));
    assert!(scan_line(&a).starts_with("maxima share*4 truncation 0 scan seed "));
}

/// `buffer` reads a chosen scan and says that its own truncation is another,
/// and still scans at 0.01 where the stored scan is `integrate`'s.
#[test]
fn buffer_reads_a_chosen_scan_and_no_other() {
    let session = one_part();
    let note = "--strategy buffer truncates at 0.01 by default; this run reads maxima truncated \
                at 0 (the largest weight seen)";
    let chosen = session
        .stream("generate chosen.bin.zst --seed 3 --nevents 100 --strategy buffer -o buffer.lhe");
    assert_eq!(result(&chosen)["maxima"], "stored");
    assert_eq!(levels(&chosen, note), ["INFO"]);

    let plain = session.stream(&format!(
        "generate {GRID} --seed 3 --nevents 100 --strategy buffer -o plain.lhe"
    ));
    let scan = &result(&plain)["maxima_scan"];
    assert_eq!(scan["origin"], "generate");
    assert_eq!(scan["max_truncation"], 0.01);
    assert_eq!(
        levels(&plain, "buffer strategy truncates at 0.01"),
        ["INFO"]
    );
    assert_eq!(levels(&plain, note), Vec::<&str>::new());

    // At 0.01 there is nothing to note.
    session.result(&format!(
        "scan-maxima {GRID} -o madgraph.bin.zst --max-truncation 0.01"
    ));
    let same = session
        .stream("generate madgraph.bin.zst --seed 3 --nevents 100 --strategy buffer -o same.lhe");
    assert_eq!(result(&same)["maxima"], "stored");
    assert_eq!(levels(&same, "truncates at 0.01"), Vec::<&str>::new());
}

/// The chosen scan read, and the same recipe scanned by `generate` on the seed
/// it was stored at, give the same file byte for byte, header included. The
/// second names no recipe: `--rescan` keeps the chosen one.
#[test]
fn a_rescan_on_the_stored_seed_writes_the_same_file() {
    let session = one_part();
    let stored = session
        .artifact("chosen.bin.zst")
        .stored_maxima
        .expect("maxima");
    let seed = scan_seed(stored.seed);
    let line = format!("generate chosen.bin.zst --seed {seed} --nevents 300 -o");
    let read = session.result(&format!("{line} read.lhe"));
    let scanned = session.result(&format!("{line} scanned.lhe --rescan"));
    assert_eq!(read["maxima"], "stored");
    assert_eq!(scanned["maxima"], "scanned");
    assert_eq!(scanned["maxima_scan"]["scan_points"], "share*4");
    assert_eq!(scanned["maxima_scan"]["origin"], "generate");
    assert!(
        session.text("read.lhe") == session.text("scanned.lhe"),
        "the two files differ"
    );
}

/// A flag that differs from the chosen scan makes the run scan, with a warning,
/// and leaves the setting it does not name at the chosen one. Against
/// `integrate`'s own scan the same flag is noted at `info`, and the unnamed
/// setting is the strategy's default.
#[test]
fn a_flag_against_a_chosen_scan_warns_and_keeps_the_other_setting() {
    let session = one_part();
    let job = |artifact: &str, flag: &str| {
        let stream = session.stream(&format!(
            "generate {artifact} --seed 3 --nevents 50 {flag} -o flag.lhe --force"
        ));
        let scan = result(&stream)["maxima_scan"].clone();
        assert_eq!(scan["origin"], "generate", "{artifact} {flag}");
        let recipe = (scan["scan_points"].clone(), scan["max_truncation"].clone());
        (stream, recipe)
    };
    let (stream, recipe) = job("chosen.bin.zst", "--max-truncation 0.003");
    assert_eq!(recipe, (json!("share*4"), json!(0.003)));
    assert_eq!(
        levels(
            &stream,
            "maxima:   not reading the maxima stored by scan-maxima: --max-truncation asks for \
             0.003, they were scanned at 0. This job scans its own"
        ),
        ["WARN"]
    );
    let (stream, recipe) = job("chosen.bin.zst", "--scan-points 500");
    assert_eq!(recipe, (json!("500"), json!(0.0)));
    assert_eq!(
        levels(
            &stream,
            "--scan-points asks for 500 scan points per channel"
        ),
        ["WARN"]
    );

    let (stream, recipe) = job(GRID, "--max-truncation 0.02");
    assert_eq!(recipe, (json!("share"), json!(0.02)));
    assert_eq!(
        levels(
            &stream,
            "not reading stored maxima: --max-truncation asks for 0.02"
        ),
        ["INFO"]
    );
    let (_, recipe) = job(GRID, "--scan-points 500");
    assert_eq!(recipe, (json!("500"), json!(0.003)));
}

/// On one seed a larger multiple of the budget extends the same scan: at
/// truncation 0 no channel's maximum falls at any step from `share` to
/// `share*4`, and some rise. Scans on streams of their own would pass by chance
/// about three times in ten thousand.
#[test]
fn a_larger_budget_never_lowers_a_maximum() {
    let session = one_part();
    let ladder: Vec<Vec<f64>> = ["share", "share*2", "share*3", "share*4"]
        .iter()
        .map(|budget| {
            session.result(&format!(
                "scan-maxima {GRID} -o ladder.bin.zst --scan-points {budget} --force"
            ));
            let stored = session.artifact("ladder.bin.zst").stored_maxima;
            let channels = stored.expect("maxima").channels;
            channels.iter().map(|c| c.w_max).collect()
        })
        .collect();
    for step in ladder.windows(2) {
        assert!(
            step[0].iter().zip(&step[1]).all(|(s, l)| s <= l),
            "a maximum fell: {ladder:?}"
        );
    }
    assert_ne!(ladder[0], ladder[3], "no maximum rose");
}

/// An artifact as a build of format 30 wrote it, which has neither the record of
/// the scan nor the process lines, generates the events the same grid gives
/// under this format, its maxima read as `integrate`'s, and `scan-maxima` takes
/// it.
///
/// The file is this build's artifact less the two trailing fields, so it cannot
/// see a difference between the encodings of the fields before them.
#[test]
fn a_format_30_artifact_generates_as_before() {
    let session = two_parts();
    let mut artifact = session.artifact(GRID);
    artifact.maxima_scan = None;
    artifact.process_lines = None;
    artifact
        .write_to_path(&session.path("bare.bin.zst"), true)
        .unwrap();
    let bytes = std::fs::read(session.path("bare.bin.zst")).unwrap();
    let mut raw = zstd::decode_all(bytes.as_slice()).unwrap();
    assert_eq!(raw.pop(), Some(0));
    assert_eq!(raw.pop(), Some(0));
    raw[..4].copy_from_slice(&30u32.to_le_bytes());
    let old = zstd::encode_all(raw.as_slice(), 3).unwrap();
    std::fs::write(session.path("v30.bin.zst"), old).unwrap();

    let read = session.artifact("v30.bin.zst");
    assert_eq!(read.format_version, 30);
    assert_eq!(read.maxima_scan, None);
    let inspected = session.result("inspect v30.bin.zst");
    assert_eq!(inspected["process_lines"], Value::Null);
    let current = session.result(&format!("inspect {GRID}"));
    assert_eq!(inspected["maxima_scan"], current["maxima_scan"]);
    assert_eq!(inspected["maxima_scan"]["origin"], "integrate");

    let tail = "--seed 5 --nevents 200 -o";
    let now = session.result(&format!("generate {GRID} {tail} v31.lhe"));
    let then = session.result(&format!("generate v30.bin.zst {tail} v30.lhe"));
    assert_eq!(then["maxima"], "stored");
    assert_eq!(then["maxima_scan"], now["maxima_scan"]);
    assert!(
        records(&session.text("v30.lhe")) == records(&session.text("v31.lhe")),
        "the events differ"
    );

    session.result("scan-maxima v30.bin.zst -o upgraded.bin.zst --scan-points share");
    let upgraded = session.artifact("upgraded.bin.zst");
    assert_eq!(upgraded.format_version, FORMAT_VERSION);
    assert_eq!(upgraded.process_lines, None);
}

/// The scan moves the stored maxima and their record and nothing else, and the
/// record names the file it read.
#[test]
fn only_the_maxima_and_their_record_change() {
    let session = one_part();
    let before = session.artifact(GRID);
    let mut after = session.artifact("chosen.bin.zst");
    let input = std::fs::read(session.path(GRID)).unwrap();
    let (_, digest) = IntegrateArtifact::read_hashed(&session.path(GRID)).unwrap();
    let MaximaScanRecord {
        origin,
        writer_version,
        ..
    } = after.maxima_scan.clone().expect("a record");
    assert_eq!(
        origin,
        ScanOrigin::Command {
            scanned_sha256: digest
        }
    );
    assert_eq!(writer_version, env!("CARGO_PKG_VERSION"));
    let maxima = after.stored_maxima.clone().expect("maxima");
    assert_eq!(maxima.budget, StoredScanBudget::ScaledShare(4));
    assert_ne!(after.stored_maxima, before.stored_maxima);

    after.stored_maxima = before.stored_maxima.clone();
    after.maxima_scan = before.maxima_scan.clone();
    after
        .write_to_path(&session.path("restored.bin.zst"), true)
        .unwrap();
    assert!(
        std::fs::read(session.path("restored.bin.zst")).unwrap() == input,
        "something besides the maxima moved"
    );
}

/// An output that exists is refused without `--force`, before the artifact is
/// even read, and keeps its bytes; so is one in a directory that is not there, and a directory.
/// With `--force` an artifact is replaced in place.
#[test]
fn an_existing_output_needs_force() {
    let session = one_part();
    let copy = session.path("in-place.bin.zst");
    std::fs::copy(session.path(GRID), &copy).unwrap();
    let before = std::fs::read(&copy).unwrap();
    for input in ["in-place.bin.zst", "no-such-file"] {
        let why = session.refusal(&format!("scan-maxima {input} -o in-place.bin.zst"));
        assert_eq!(why["error_kind"], "io", "{why}");
        assert!(
            why["message"]
                .as_str()
                .unwrap()
                .contains("in-place.bin.zst already exists (pass --force to overwrite)"),
            "{why}"
        );
    }
    for output in ["nowhere/out.bin.zst", "run --force"] {
        let why = session.refusal(&format!("scan-maxima no-such-file -o {output}"));
        assert_eq!(why["error_kind"], "io", "{why}");
    }
    assert!(std::fs::read(&copy).unwrap() == before);

    session.result("scan-maxima in-place.bin.zst -o in-place.bin.zst --scan-points share --force");
    assert!(std::fs::read(&copy).unwrap() != before);
    assert!(matches!(
        session
            .artifact("in-place.bin.zst")
            .maxima_scan
            .expect("a record")
            .origin,
        ScanOrigin::Command { .. }
    ));
}

/// The largest `m` of a file's `copy k of m` lines, 1 where it has none.
fn most_copies_in(text: &str) -> u64 {
    text.lines()
        .filter_map(|l| l.strip_prefix("#vibegraph copy "))
        .map(|l| l.rsplit(' ').next().unwrap().parse().unwrap())
        .max()
        .unwrap_or(1)
}

/// The result's two numbers are the file's: `most_copies` is the largest number
/// of records of one event, and it is the largest ratio rounded down or up,
/// since that event was written too. Over two phase spaces, each drawn on its
/// own pass, on seeds where either one holds the largest.
#[test]
fn the_largest_weight_and_the_most_copies_are_the_files() {
    let session = two_parts();
    let mut ratios = Vec::new();
    for seed in 1..=6 {
        let result = session.result(&format!(
            "generate {GRID} --seed {seed} --nevents 400 --max-truncation 0.05 -o copies{seed}.lhe"
        ));
        let text = session.text(&format!("copies{seed}.lhe"));
        let copies = result["most_copies"].as_u64().unwrap();
        let ratio = result["largest_weight_over_maximum"].as_f64().unwrap();
        assert_eq!(copies, most_copies_in(&text), "{result}");
        assert!(
            ratio.floor() <= copies as f64 && copies as f64 <= ratio.ceil(),
            "{copies} copies at a ratio of {ratio}"
        );
        assert!(
            text.contains(&format!("most_copies {copies} largest_weight ")),
            "the closing comment does not hold them"
        );
        ratios.push(ratio);
    }
    assert!(ratios.iter().all(|&r| r > 2.0), "{ratios:?}");
}

/// Under `buffer` nothing is copied, and the largest event weight over the
/// common one is the reported ratio, after the safety factor on the maxima.
#[test]
fn buffer_reports_the_weight_it_writes_over_its_maximum() {
    let session = one_part();
    let result = session.result(&format!(
        "generate {GRID} --seed 3 --nevents 1000 --strategy buffer --max-truncation 0.05 \
         --max-scale 2 -o scaled.lhe"
    ));
    assert_eq!(result["most_copies"], 1);
    assert_eq!(result["max_scale"], 2.0);
    let text = session.text("scaled.lhe");
    let weights: Vec<f64> = text
        .split("<event>\n")
        .skip(1)
        .map(|event| {
            let head = event.lines().next().unwrap();
            head.split_whitespace().nth(2).unwrap().parse().unwrap()
        })
        .collect();
    assert_eq!(weights.len(), 1000);
    // No accepted event weighs less than the common weight.
    let common = weights.iter().copied().fold(f64::INFINITY, f64::min);
    let largest = weights.iter().copied().fold(0.0, f64::max);
    let ratio = result["largest_weight_over_maximum"].as_f64().unwrap();
    assert!(ratio > 1.0, "no overweight event: {ratio}");
    assert!(
        (largest / common / ratio - 1.0).abs() < 1e-5,
        "{} in the file, {ratio} reported",
        largest / common
    );
}

/// The acceptance a scan predicts is Σ|w| over its summed maximum in the
/// artifact's unit, and what a run on two phase spaces then does is that over
/// its `--max-scale`, to five standard errors and the share of the cross
/// section above the maxima, of which a trial takes one event at most.
#[test]
fn the_expected_acceptance_is_what_a_run_does() {
    let session = two_parts();
    let artifact = session.artifact("chosen.bin.zst");
    let summed: f64 = artifact
        .stored_maxima
        .as_ref()
        .expect("maxima")
        .channels
        .iter()
        .map(|c| c.w_max)
        .sum();
    let unit = Observable::CrossSection.per_natural_unit();
    let expected = artifact.sigma_abs_pb.expect("Σ|w|") / (summed * unit);
    let record = artifact.maxima_scan.as_ref().expect("a record");
    assert!((record.expected_acceptance / expected - 1.0).abs() < 1e-12);

    for scale in [1.0, 2.0] {
        let events = 4000.0;
        let result = session.result(&format!(
            "generate chosen.bin.zst --seed 9 --nevents {events} --max-scale {scale} -o acc.lhe \
             --force"
        ));
        let scan = &result["maxima_scan"];
        assert_eq!(
            scan["expected_acceptance"].as_f64(),
            Some(record.expected_acceptance)
        );
        assert!((scan["summed_maximum"].as_f64().unwrap() / (summed * unit) - 1.0).abs() < 1e-12);
        let ratio = result["acceptance"].as_f64().unwrap() * scale / expected;
        let error = (1.0 / events + (artifact.sigma_err_pb / artifact.sigma_pb).powi(2)).sqrt();
        let above = result["overweight_share"].as_f64().unwrap();
        assert!(
            ratio < 1.0 + 5.0 * error && ratio > 1.0 - 5.0 * error - above,
            "at --max-scale {scale}: {ratio} of the expected acceptance, ±{error}"
        );
    }
}

/// A card whose weights take either sign is refused as `generate` refuses it,
/// and nothing is written.
#[test]
fn a_signed_card_is_refused_as_generate_refuses_it() {
    let session = Session::new(SIGNED, FIXED_BEAMS);
    assert_eq!(session.artifact(GRID).maxima_scan, None);
    let scan = session.refusal(&format!("scan-maxima {GRID} -o signed.bin.zst"));
    let generate = session.refusal(&format!("generate {GRID} --seed 1 -o signed.lhe"));
    assert_eq!(scan["error_kind"], "run", "{scan}");
    assert_eq!(scan, generate);
    assert!(scan["message"]
        .as_str()
        .unwrap()
        .contains("negative weights"));
    assert!(!session.path("signed.bin.zst").exists());
}

/// A stop request during the scan ends it with a refusal that says so, and
/// leaves no file, complete or partial.
#[cfg(unix)]
#[test]
fn a_stopped_scan_writes_nothing() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;

    let session = one_part();
    let mut child = common::Running::spawn(
        session
            .command(&format!(
                "scan-maxima {GRID} -o stopped.bin.zst --scan-points 30000000 -j 1"
            ))
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    );
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !(line.contains("\"start\"") && line.contains("\"maxima_scan\"")) {
        line.clear();
        assert!(stdout.read_line(&mut line).unwrap() > 0, "no scan started");
    }
    common::send_signal(&child, "TERM");
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    assert!(!child.wait().unwrap().success(), "{rest}");
    let last: Value = serde_json::from_str(rest.lines().last().unwrap()).unwrap();
    assert_eq!(last["kind"], "refusal", "{last}");
    assert_eq!(last["error_kind"], "run");
    assert_eq!(
        last["message"],
        "the maxima scan was stopped; stopped.bin.zst was not written"
    );
    assert!(rest.contains("a maxima scan that is not finished is not written"));
    let left: Vec<String> = std::fs::read_dir(session.dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.contains("stopped.bin.zst"))
        .collect();
    assert_eq!(left, Vec::<String>::new());
}

/// A stop request that comes once the scan is complete keeps it: the artifact is
/// written, the run says so and succeeds. The signal can also come after the run
/// has written and looked, which shows nothing, so the run is tried again.
#[cfg(unix)]
#[test]
fn a_stop_after_the_scan_keeps_the_artifact() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;

    let session = one_part();
    let answered = (0..50).any(|_| {
        let mut child = common::Running::spawn(
            session
                .command(&format!(
                    "scan-maxima {GRID} -o late.bin.zst --force --scan-points 100 -j 1"
                ))
                .stdout(Stdio::piped())
                .stderr(Stdio::null()),
        );
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        while !(line.contains("\"end\"") && line.contains("\"maxima_scan\"")) {
            line.clear();
            assert!(stdout.read_line(&mut line).unwrap() > 0, "no scan ended");
        }
        common::send_signal(&child, "TERM");
        let mut rest = String::new();
        stdout.read_to_string(&mut rest).unwrap();
        assert!(child.wait().unwrap().success(), "{rest}");
        let last: Value = serde_json::from_str(rest.lines().last().unwrap()).unwrap();
        assert_eq!(last["kind"], "result", "{last}");
        assert!(session.artifact("late.bin.zst").maxima_scan.is_some());
        rest.contains("stopping: a maxima scan that is not finished is not written")
            && rest.contains("finished before the stop: late.bin.zst is written")
    });
    assert!(answered, "no run said what became of a stop after its scan");
}

/// The sorted keys of an object.
fn keys(object: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = object
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {object}"))
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// The keys of the scan record, the same in every result that carries one, of
/// `scan-maxima`'s result, and of what `generate`'s says of its maxima.
#[test]
fn the_results_carry_the_scan_under_fixed_keys() {
    const SCAN: [&str; 6] = [
        "expected_acceptance",
        "max_truncation",
        "origin",
        "scan_points",
        "seed",
        "summed_maximum",
    ];
    let session = one_part();
    let scanned = session.result(&format!(
        "scan-maxima {GRID} -o keys.bin.zst --scan-points 300 --seed 12"
    ));
    assert_eq!(
        keys(&scanned),
        [
            "artifact",
            "channels",
            "draws",
            "empty_channels",
            "kind",
            "maxima_scan",
            "output",
            "replaced",
            "schema_version",
            "unit",
        ]
    );
    assert_eq!(scanned["schema_version"], 4);
    assert_eq!(scanned["unit"], "pb");
    assert_eq!(scanned["channels"], 4);
    assert_eq!(scanned["draws"], 1200);
    assert_eq!(scanned["maxima_scan"]["seed"], 12);
    assert_eq!(scanned["maxima_scan"]["scan_points"], "300");

    let inspected = session.result("inspect keys.bin.zst");
    assert_eq!(inspected["maxima_scan"], scanned["maxima_scan"]);
    let before = session.result(&format!("inspect {GRID}"));
    assert_eq!(before["maxima_scan"], scanned["replaced"]);
    assert_eq!(before["maxima_scan"]["origin"], "integrate");

    let generated = session.result("generate keys.bin.zst --seed 1 --nevents 20 -o keys.lhe");
    for scan in [
        &scanned["maxima_scan"],
        &before["maxima_scan"],
        &generated["maxima_scan"],
    ] {
        assert_eq!(keys(scan), SCAN);
    }
    for key in [
        "largest_weight_over_maximum",
        "most_copies",
        "acceptance",
        "max_scale",
    ] {
        assert!(generated[key].is_number(), "{key}: {generated}");
    }

    let integrated = session.result(
        "integrate proc_card.dat --run-card run_card.dat --out bare --seed 7 --fixed-budget \
         --neval 1000 --niter 2 --no-maxima-scan",
    );
    assert_eq!(integrated["maxima_scan"], Value::Null);
    let scanned = session.result("scan-maxima bare/grid.bin.zst -o bare.bin.zst");
    assert_eq!(scanned["replaced"], Value::Null);
}

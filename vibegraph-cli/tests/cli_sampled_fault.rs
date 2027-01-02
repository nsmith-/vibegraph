//! A refusal a sampled point runs into ends the run at its next check: an
//! integration at the iteration it is in, a generation with no event file.
//!
//! The refusal is injected by the integrands' fault point, which only debug
//! builds compile (`VIBEGRAPH_FAULT_SAMPLED_POINT`, in the library's
//! `fault_point`), so the tests are compiled under the same condition. It
//! counts the points that pass the cuts over the whole process; the phase and
//! progress records of the ldjson stream say where the run was when it ended.
//!
//! What they cannot see: whether a prescription refuses the points it should,
//! which the scale and reweighting tests cover.
#![cfg(debug_assertions)]

mod common;

use std::path::Path;
use std::process::Output;

use common::{synthetic_pdf_set, PdfDataPath};
use serde_json::Value;

/// One run's directory, its cards written.
struct Session {
    tmp: tempfile::TempDir,
}

/// Cuts that read the partonic energy alone, which bounds the draw, so every
/// point drawn passes them.
const PROTON_CARD: &str = "  1 = lpp1
  1 = lpp2
  6500.0 = ebeam1
  6500.0 = ebeam2
  lhapdf = pdlabel
  247000 = lhaid
  0.0 = ptl
  -1.0 = etal
  0.0 = drll
  50.0 = mmll
";

/// What the α survey evaluates: six iterations at its floor.
const SURVEY_POINTS: u64 = 6 * 10_000;
/// How many iterations the integrations ask for.
const ITERATIONS: u64 = 40;

impl Session {
    fn fixed_energy() -> Self {
        Self::new("e+ e- > mu+ mu-", &common::fixed_beams(100.0, 100.0))
    }

    fn proton() -> Self {
        Self::new("u u~ > e+ e-", PROTON_CARD)
    }

    fn new(process: &str, run_card: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        synthetic_pdf_set(&tmp.path().join("pdf"));
        std::fs::write(
            tmp.path().join("proc_card.dat"),
            format!("import model sm\ngenerate {process}\n"),
        )
        .unwrap();
        std::fs::write(tmp.path().join("run_card.dat"), run_card).unwrap();
        Session { tmp }
    }

    fn dir(&self) -> &Path {
        self.tmp.path()
    }

    /// Run with the `at`th accepted point refused, or none.
    fn run(&self, at: Option<u64>, args: &[&str]) -> Output {
        let mut cmd = common::vibegraph(self.dir(), &self.dir().join("home"));
        cmd.env("VIBEGRAPH_NO_NETWORK", "1")
            .env_remove("VIBEGRAPH_FAULT_SAMPLED_POINT")
            .pdf_data_path(self.dir().join("pdf"));
        if let Some(at) = at {
            cmd.env("VIBEGRAPH_FAULT_SAMPLED_POINT", at.to_string());
        }
        cmd.args(args)
            .arg("--output-ldjson")
            .output()
            .expect("spawn vibegraph")
    }

    fn integrate(&self, at: Option<u64>, lanes: &str) -> Output {
        self.run(
            at,
            &[
                "integrate",
                "proc_card.dat",
                "--run-card",
                "run_card.dat",
                "--out",
                "run",
                "--seed",
                "1",
                "--fixed-budget",
                "--neval",
                "2000",
                "--niter",
                &ITERATIONS.to_string(),
                "--lanes",
                lanes,
            ],
        )
    }

    fn generate(&self, at: u64, extra: &[&str]) -> Output {
        let args = [
            "generate",
            "run/grid.bin.zst",
            "--seed",
            "2",
            "--nevents",
            "2000",
            "--out",
            "events.lhe",
        ];
        self.run(Some(at), &[&args, extra].concat())
    }

    /// Every file of the run directory, hidden ones included, but the inputs.
    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| !["pdf", "home", "proc_card.dat", "run_card.dat"].contains(&n.as_str()))
            .collect();
        names.sort();
        names
    }
}

/// The stream of a run refused for the injected fault.
fn refused(output: &Output) -> Vec<Value> {
    assert!(!output.status.success(), "the run was not refused");
    let objects: Vec<Value> = common::stdout_of(output)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let last = objects.last().expect("a stream");
    assert_eq!(last["kind"], "refusal", "{last}");
    let message = last["message"].as_str().unwrap();
    assert!(
        message.contains("per-event scale on a sampled point")
            && message.contains("the run is refused"),
        "{message}"
    );
    objects
}

fn started(stream: &[Value], phase: &str) -> bool {
    stream
        .iter()
        .any(|o| o["kind"] == "phase" && o["event"] == "start" && o["phase"] == phase)
}

/// The most of a stage's steps any progress record of the stream counts done.
fn steps(stream: &[Value], stage: &str) -> u64 {
    stream
        .iter()
        .filter(|o| o["kind"] == "progress" && o["fields"]["stage"] == stage)
        .filter_map(|o| o["fields"]["done"].as_u64())
        .max()
        .unwrap_or(0)
}

/// A fault in the α survey refuses the run there, before the integration
/// starts, and the survey runs no further iteration.
#[test]
fn a_fault_in_the_survey_ends_the_run_before_the_integration() {
    for session in [Session::fixed_energy(), Session::proton()] {
        let stream = refused(&session.integrate(Some(100), "1"));
        assert!(started(&stream, "alpha_survey"));
        assert!(!started(&stream, "vegas"), "the integration was entered");
        assert!(steps(&stream, "alpha_survey") <= 1);
        assert!(!session.dir().join("run/grid.bin.zst").exists());
    }
}

/// A fault in an integration ends it at the iteration it is in, whatever the
/// budget still allows, and no artifact is written, at both lane widths.
#[test]
fn a_fault_in_the_integration_ends_it_at_that_iteration() {
    for session in [Session::fixed_energy(), Session::proton()] {
        for lanes in ["1", "4"] {
            let stream = refused(&session.integrate(Some(SURVEY_POINTS + 1000), lanes));
            assert!(started(&stream, "vegas"), "the survey took the fault");
            assert!(!started(&stream, "configurations"));
            let done = steps(&stream, "vegas");
            assert!(done <= 2, "{done} iterations were run");
            assert!(!session.dir().join("run/grid.bin.zst").exists());
        }
    }
}

/// A fault in `generate`, in its scan or among its events, leaves no event
/// file under any name.
#[test]
fn a_fault_in_a_generation_leaves_no_event_file() {
    for session in [Session::fixed_energy(), Session::proton()] {
        let integrated = session.integrate(None, "1");
        assert!(
            integrated.status.success(),
            "{}",
            common::stdout_of(&integrated)
        );
        for (at, extra, drawn) in [
            (100, &["--rescan"][..], false),
            // The maxima `integrate` stored are read, so the first points are
            // the events' own.
            (100, &[][..], true),
        ] {
            let stream = refused(&session.generate(at, extra));
            let drew = steps(&stream, "unweight");
            assert!(drew < 1000, "{drew} events were drawn past the fault");
            let stored = stream.iter().any(|o| {
                o["fields"]["message"]
                    .as_str()
                    .is_some_and(|m| m.contains("stored by integrate") && m.contains("not scanned"))
            });
            assert_eq!(stored, drawn, "{extra:?}");
            assert_eq!(session.files(), ["run"], "{extra:?}");
        }
    }
}

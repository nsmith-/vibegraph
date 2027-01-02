//! Majorana fermions and fermion-number-violating vertices integrate through
//! `vibegraph integrate`.
//!
//! The two models are committed under `validation/ufo/`:
//! `vibegraph_toy_majorana_UFO` (a Majorana `nt` beside a Dirac `lt`) and
//! `vibegraph_toy_fnv_UFO` (a diquark-like scalar `dq` coupling the Dirac fermions
//! `at` and `bt` with no charge-conjugation operator). Their amplitudes are compared
//! with MadGraph's per diagram in `vibegraph-lib/tests/standalone_jamps.rs`; these
//! tests hold the command-line path.
//!
//! `vibegraph_toy_chain_UFO` carries the decay chains: the amplitudes of its cards are
//! compared with MadGraph's in `vibegraph-lib/src/chain_jamps_tests.rs`, and here the
//! events written from two of them are read back.
//!
//! Hermetic: the models are committed to this repository and no PDF set is
//! needed (`lpp = 0`).

use std::path::{Path, PathBuf};
use std::process::Output;

use vibegraph::lhef::parse::LheFile;
use vibegraph::lhef::record::{LheEvent, STATUS_INCOMING, STATUS_INTERMEDIATE, STATUS_OUTGOING};

fn ufo_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo")
}

/// `vibegraph integrate` on `generate <process>` in `model`, at a smoke-run budget.
fn integrate(tmp: &Path, model: &str, process: &str) -> Output {
    integrate_at(tmp, model, process, 250.0)
}

/// The same with each beam at `ebeam` GeV.
fn integrate_at(tmp: &Path, model: &str, process: &str, ebeam: f64) -> Output {
    let proc_path = tmp.join("proc_card.dat");
    std::fs::write(
        &proc_path,
        format!("import model {model}\ngenerate {process}\n"),
    )
    .unwrap();
    let run_path = tmp.join("run_card.dat");
    std::fs::write(
        &run_path,
        format!("  0 = lpp1\n  0 = lpp2\n  {ebeam} = ebeam1\n  {ebeam} = ebeam2\n"),
    )
    .unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_vibegraph"))
        .env("VIBEGRAPH_HOME", tmp.join("home"))
        .env_remove("VIBEGRAPH_UFO_DIR")
        .arg("--no-network")
        .arg("integrate")
        .arg(&proc_path)
        .args(["--ufo-dir".as_ref(), ufo_dir().as_os_str()])
        .arg("--run-card")
        .arg(&run_path)
        .arg("--out")
        .arg(tmp.join("out"))
        .arg("--fixed-budget")
        .args(["--neval", "2000", "--niter", "2"])
        .output()
        .expect("spawn vibegraph")
}

fn assert_integrates(model: &str, process: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let output = integrate(tmp.path(), model, process);
    assert!(
        output.status.success(),
        "'{process}' in {model} must integrate:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Two Majorana fermions in the final state, reached through the s-channel vector
/// on the axial `nt nt vt` vertex and the t- and u-channel scalar.
#[test]
fn external_majorana_fermions_integrate() {
    assert_integrates("vibegraph_toy_majorana_UFO", "lt~ lt > nt nt");
}

/// Every external leg is a Dirac lepton or a scalar; the Majorana fermion is the
/// t-channel propagator only.
#[test]
fn a_majorana_propagator_integrates() {
    assert_integrates("vibegraph_toy_majorana_UFO", "lt~ lt > sc sc~");
}

/// Two incoming particles annihilate into the diquark-like scalar, whose vertex
/// pairs them on one fermion line, and its conjugate pairs two antiparticles.
#[test]
fn fermion_number_violating_vertices_integrate() {
    assert_integrates("vibegraph_toy_fnv_UFO", "at bt > at bt");
    assert_integrates("vibegraph_toy_fnv_UFO", "at~ bt~ > at~ bt~");
}

/// A Dirac-only process of each model, whose diagrams reach neither the Majorana
/// fermion nor the diquark vertex.
#[test]
fn dirac_only_processes_of_the_same_models_integrate() {
    assert_integrates("vibegraph_toy_majorana_UFO", "lt~ lt > lt~ lt");
    assert_integrates("vibegraph_toy_fnv_UFO", "at~ at > at~ at");
}

/// Events of `process` in the toy chain model at 700 GeV, written by the command line.
fn chain_events(process: &str) -> Vec<LheEvent> {
    let tmp = tempfile::tempdir().unwrap();
    let output = integrate_at(tmp.path(), "vibegraph_toy_chain_UFO", process, 350.0);
    assert!(
        output.status.success(),
        "'{process}' must integrate:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let events = tmp.path().join("events.lhe");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_vibegraph"))
        .env("VIBEGRAPH_HOME", tmp.path().join("home"))
        .arg("--no-network")
        .arg("generate")
        .arg(tmp.path().join("out/grid.bin.zst"))
        .args(["--nevents", "400", "--seed", "7"])
        .arg("-o")
        .arg(&events)
        .output()
        .expect("spawn vibegraph");
    assert!(
        output.status.success(),
        "'{process}' must generate:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    LheFile::parse(&std::fs::read_to_string(&events).unwrap())
        .expect("the written file parses")
        .events
}

/// What every event of a chain of the toy model must hold: each record of `tree`
/// (a decaying particle and its daughters' codes, sorted) once, with its daughters
/// pointing at it, their summed momentum and a mass inside fifteen widths; no other
/// status-2 record of those particles; no colour; and every outgoing fermion's helicity
/// written as `±1`.
fn assert_records(event: &LheEvent, tree: &[(i32, f64, f64, &[i32])]) {
    let particles = &event.particles;
    for &(pdg, mass, width, daughters) in tree {
        let at: Vec<usize> = (0..particles.len())
            .filter(|&i| particles[i].status == STATUS_INTERMEDIATE && particles[i].pdg == pdg)
            .collect();
        assert_eq!(at.len(), 1, "one {pdg} record: {event:?}");
        let line = (at[0] + 1) as i32;
        let children: Vec<_> = particles
            .iter()
            .filter(|p| p.mothers == [line, line])
            .collect();
        let mut codes: Vec<i32> = children.iter().map(|p| p.pdg).collect();
        codes.sort_unstable();
        assert_eq!(codes, daughters, "daughters of {pdg}: {event:?}");
        for axis in 0..4 {
            let sum: f64 = children.iter().map(|p| p.momentum[axis]).sum();
            assert!(
                (sum - particles[at[0]].momentum[axis]).abs() < 1e-5,
                "{event:?}"
            );
        }
        assert!(
            (particles[at[0]].mass - mass).abs() < 15.0 * width,
            "{event:?}"
        );
    }
    assert!(particles.iter().all(|p| p.color == [0, 0]), "{event:?}");
    let fermion = |pdg: i32| (9000001..=9000014).contains(&pdg.abs()) && pdg.abs() != 9000006;
    for p in particles.iter().filter(|p| p.status == STATUS_OUTGOING) {
        assert!(!fermion(p.pdg) || p.spin.abs() == 1.0, "{event:?}");
    }
    assert_eq!(
        particles
            .iter()
            .filter(|p| p.status == STATUS_INCOMING)
            .count(),
        2
    );
}

/// The share of the outgoing particles `pdg` written with helicity `spin`.
fn helicity_share(events: &[LheEvent], pdg: i32, spin: f64) -> f64 {
    let all: Vec<f64> = events
        .iter()
        .flat_map(|e| &e.particles)
        .filter(|p| p.status == STATUS_OUTGOING && p.pdg == pdg)
        .map(|p| p.spin)
        .collect();
    assert!(!all.is_empty(), "no outgoing {pdg}");
    all.iter().filter(|&&s| s == spin).count() as f64 / all.len() as f64
}

const LT: i32 = 9000011;
const NT: i32 = 9000012;
const MT: i32 = 9000014;
const WT: i32 = 9000024;

/// A Majorana fermion stitched, with a boson stitched below it: each event lists both
/// with the daughters the card gives them. Every charged lepton is emitted by a
/// left-chiral current at an energy well above its mass, so an `lt-` is written
/// left-handed and an `lt+` right-handed, whichever end of its line the amplitude reads
/// conjugated.
#[test]
fn a_chain_through_a_majorana_fermion_writes_its_records_and_helicities() {
    let events = chain_events("ut dt~ > lt+ mt, (mt > lt- wt+, wt+ > lt+ nt)");
    assert_eq!(events.len(), 400);
    for event in &events {
        assert_records(
            event,
            &[(MT, 350.0, 3.0, &[LT, WT]), (WT, 200.0, 6.0, &[-LT, NT])],
        );
    }
    let (minus, plus) = (
        helicity_share(&events, LT, -1.0),
        helicity_share(&events, -LT, 1.0),
    );
    assert!(minus > 0.95 && plus > 0.95, "lt- {minus}, lt+ {plus}");
}

/// The same Majorana fermion decaying to the other charge, where core and decay
/// orient its line in opposite senses and its two ends are identical leptons.
#[test]
fn a_chain_to_two_identical_leptons_writes_its_records_and_helicities() {
    let events = chain_events("ut dt~ > lt+ mt, mt > lt+ wt-");
    assert_eq!(events.len(), 400);
    for event in &events {
        assert_records(event, &[(MT, 350.0, 3.0, &[-WT, -LT])]);
    }
    let plus = helicity_share(&events, -LT, 1.0);
    assert!(plus > 0.95, "lt+ {plus}");
}

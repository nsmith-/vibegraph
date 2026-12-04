//! End-to-end gate on `vibegraph generate` at proton beams: the banked
//! fixed-scale `p p > l+ l- j` cards integrated, replayed into an unweighted Les
//! Houches file, and read back.
//!
//! Gated behind `extended-validation`; needs the fetched PDF set and the banked
//! MadGraph run:
//!
//!     pixi run -e madgraph fetch-pdf
//!     pixi run -e madgraph build-diagrams
//!     cargo test -p vibegraph --features extended-validation --test cli_generate_proton
//!
//! # What this gate checks, and what it provably cannot
//!
//! The file is read back with this crate's own `lhef::parse`, so — exactly as for
//! the fixed-energy gate — a **self-consistently wrong format** is invisible here:
//! our reader and our writer share their assumptions. What carries the format
//! evidence is `validate_lhef`'s byte-for-byte round trip of MadGraph's own banked
//! files, which now includes this very run.
//!
//! What *is* compared against MadGraph is the content the hadronic path introduced
//! and the fixed-energy one never had:
//!
//! * **which flavours an event may be labelled with** — every emitted `IDUP` row
//!   must be one of the 24 subprocesses MadGraph's own `leshouche.inc` lists, or
//!   that subprocess with its two beams exchanged, which is the ordering the
//!   enumeration does not produce and the mirror term supplies;
//! * **the colour lines on a coloured initial state** — every emitted event's
//!   connectivity must be one MadGraph's own events exhibit for the same
//!   arrangement of gluon, quark, antiquark and leptons.
//!
//! Neither says anything about *how often* each flavour is drawn. The rule behind
//! the frequencies is pinned in `proton`'s unit tests; comparing realised
//! frequencies against MadGraph's sample is a distribution-level question and is
//! deliberately left to a later validation pass, together with a run through a real
//! shower.
//!
//! It is also blind, as every self-comparison is, to anything the integrand gets
//! wrong: a wrong matrix element, cut or sampler is replayed faithfully into the
//! file and agrees with itself. `validate_hadronic` and `amplitude_oracle`
//! cover those.

mod common;
use common::PdfDataPath;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

use vibegraph::artifact::{ChannelKey, IntegrateArtifact, PdfInput};
use vibegraph::lhef::emit::sample_estimate_in;
use vibegraph::lhef::parse::LheFile;
use vibegraph::lhef::record::{LheEvent, WeightStrategy, STATUS_INCOMING, STATUS_OUTGOING};
use vibegraph::pdf::PdfSet;

/// The banked run this replays: MadGraph's own cards, its own PDF set, and its own
/// event file as the flavour and colour oracle.
const RUN: &str = "pp_to_llj_fixed";
const PROCESS: &str = "p p > l+ l- j QCD=2 QED=2";
const PDF_SET: &str = "NNPDF23_lo_as_0130_qed";

/// The run card fixes both scales at `m_Z`, so every event reports the same
/// `SCALUP` and the same `AQCDUP`.
const SCALE: f64 = 91.188;
/// How far `AQCDUP` may sit from `αs(m_Z)` off the set's own tabulation.
///
/// The bound is MadGraph's own printing budget for the field, not a chosen number:
/// `%e` gives seven significant digits, so half a unit in the last one is `5e-8`
/// absolute on a coupling of `0.13`, and anything inside that is invisible in
/// MadGraph's file. The observed gap is `1.1e-7` relative — `validate_alphas`
/// reports the same number as `0.281` of this budget for this run — and comes from
/// the two interpolations of the same `αs` grid. (MadGraph's field additionally
/// carries a `+1.7e-8` bias from a `π` truncated to eight digits in `unwgt.f`,
/// which the reference below undoes.)
const ALPHA_S_TOLERANCE: f64 = 4e-7;

/// Integration budget, chosen by a scan rather than for the wall clock alone.
///
/// Two separate things degrade below it. Each channel's `w_max` is read off a
/// frozen scan on that channel's own share of the budget, so the budget sets how
/// well the scan resolves the upper tail the maximum is cut out of, and the events
/// that land above the maximum are what scatters the sample's own σ — 2.2% of the
/// cross section at this budget. Those events are kept at a weight above one, so
/// the estimator stays unbiased and what the tail costs is that spread.
/// Separately, the banked σ itself is still rising at 100 000 (see the
/// cross-section bound below), so a comparison against it there measures the
/// integration's convergence, not the sampling.
const NEVAL: &str = "300000";
const NITER: &str = "8";
const NEVENTS: usize = 20_000;
const SEED: &str = "20260731";

/// External legs of `p p → ℓ⁺ℓ⁻ j`.
const N_EXT: usize = 5;
const N_IN: usize = 2;

/// How far the sample's own cross section may sit from the integration's, in
/// units of the two errors combined.
///
/// The buffered writer normalises the file to the integration, so `XSECUP` and
/// the mean `XWGTUP` equal the integration's σ by construction and comparing them
/// with it would measure nothing. What still measures the accept/reject pass is
/// the sample's own estimate before that normalisation, `σ̂ = W·Σw/T`, which the
/// writer records in the header with its statistical error
/// (`sample_estimate_error`). The pull of `σ̂` against the integration, over
/// that error and the integration's in quadrature, is bounded here.
///
/// The bound is in the estimator's own units because its scale is the sample's
/// binomial error, not a fixed fraction: at 20 000 events and a few percent
/// efficiency that error is ~0.75 %, and the five-seed spread of the relative
/// distance measured on this process is 0.84 % (`{−1.34, +0.27, +0.18, +0.83,
/// −0.65}%`), the same size. A relative bound at 1.5 % sat 1.1× above the
/// gate's own seed. The pull bound passes any sample within about 2.6 % of its
/// integration at this event count and fails one that is biased by more; a
/// smaller bias is below what one 20 000-event sample can resolve.
///
/// Measured by `probe_sample_sigma_seed_headroom` on the five seeds: pulls
/// `{−1.89, +0.38, +0.25, +1.13, −0.89}` on quoted errors of 0.70–0.72 %,
/// `Σpull²/n` 1.17, so the quoted error is the size of the spread and the bound
/// clears the worst seed, the gate's own, by `1.9x`.
const SAMPLE_PULL_MAX: f64 = 3.5;

fn output_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph/output")
}

fn pdf_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/pdf")
}

fn run_dir() -> PathBuf {
    output_dir().join(RUN)
}

fn banked_present() -> bool {
    run_dir().join("Cards/run_card.dat").is_file() && pdf_dir().join(PDF_SET).is_dir()
}

struct Run {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    proc_card: PathBuf,
    artifact_path: PathBuf,
    artifact: IntegrateArtifact,
}

/// The one `vibegraph integrate` run every case here replays.
fn integrated() -> &'static Run {
    static ONCE: OnceLock<Run> = OnceLock::new();
    ONCE.get_or_init(|| integrate_at(SEED))
}

fn integrate_at(seed: &str) -> Run {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let proc_card = dir.join("proc_card.dat");
    std::fs::write(&proc_card, format!("import model sm\ngenerate {PROCESS}\n")).unwrap();
    // MadGraph's own card, byte for byte, so both generators read one file.
    let run_card = run_dir().join("Cards/run_card.dat");

    let out = dir.join("out");
    let output = common::vibegraph_ambient()
        .arg("integrate")
        .arg(&proc_card)
        .arg("--run-card")
        .arg(&run_card)
        .arg("--out")
        .arg(&out)
        .pdf_data_path(pdf_dir())
        .arg("--fixed-budget")
        .args(["--neval", NEVAL, "--niter", NITER, "--seed", seed])
        .output()
        .expect("spawn vibegraph");
    assert!(
        output.status.success(),
        "vibegraph integrate failed:\n{}",
        common::stderr_of(&output)
    );
    eprint!("{}", common::stdout_of(&output));

    let artifact_path = out.join("grid.bin.zst");
    let artifact = IntegrateArtifact::read_from_path(&artifact_path).expect("reload artifact");
    assert!(
        matches!(&artifact.inputs.pdf, PdfInput::Lhapdf { set, .. } if set == PDF_SET),
        "{:?}",
        artifact.inputs.pdf
    );
    assert!(
        artifact.channels.iter().all(|c| matches!(
            c.key,
            ChannelKey::GroupChannel { .. } | ChannelKey::MergedChannel { .. }
        )),
        "the hadronic path must bank (group, diagram) channels, or maps shared by several"
    );
    Run {
        _tmp: tmp,
        dir,
        proc_card,
        artifact_path,
        artifact,
    }
}

impl Run {
    fn generate_cmd_at(&self, name: &str, seed: &str) -> Command {
        let mut cmd = common::vibegraph_ambient();
        cmd.arg("generate")
            .arg(&self.artifact_path)
            .pdf_data_path(pdf_dir())
            .arg("--seed")
            .arg(seed)
            .arg("-o")
            .arg(self.dir.join(name))
            .arg("--force");
        cmd
    }

    /// A `buffer` file as parsed, and its text, whose header carries what the
    /// parser does not keep: the sample's own estimate before normalisation.
    fn generate_text_at(&self, nevents: usize, name: &str, seed: &str) -> (LheFile, String) {
        let out = self
            .generate_cmd_at(name, seed)
            .args(["--strategy", "buffer"])
            .arg("--nevents")
            .arg(nevents.to_string())
            .output()
            .expect("spawn vibegraph");
        assert!(
            out.status.success(),
            "vibegraph generate failed:\n{}",
            common::stderr_of(&out)
        );
        eprint!("{}", common::stdout_of(&out));
        let text = std::fs::read_to_string(self.dir.join(name)).expect("read the event file");
        let file = LheFile::parse(&text).expect("our own file parses");
        (file, text)
    }
}

/// MadGraph's own banked events for this run.
fn banked_events() -> &'static LheFile {
    static ONCE: OnceLock<LheFile> = OnceLock::new();
    ONCE.get_or_init(|| {
        let lhe = run_dir().join("Events/run_01/unweighted_events.lhe.gz");
        let out = Command::new("gzip")
            .args(["-dc", lhe.to_str().unwrap()])
            .output()
            .expect("gzip -dc");
        assert!(out.status.success(), "gzip failed on {}", lhe.display());
        let text = String::from_utf8(out.stdout).expect("the banked files are ASCII");
        LheFile::parse(&text).expect("MadGraph's own file parses")
    })
}

/// Every `IDUP` row MadGraph's `leshouche.inc` lists for this run, in both beam
/// orderings — the complete set of external flavour assignments an event of this
/// process may carry.
///
/// This is read from the generated Fortran rather than from MadGraph's event
/// sample, so a flavour its 10 000 events happen not to contain is still in the
/// oracle and a flavour it could never produce is still out of it.
fn allowed_flavors() -> &'static BTreeSet<Vec<i32>> {
    static ONCE: OnceLock<BTreeSet<Vec<i32>>> = OnceLock::new();
    ONCE.get_or_init(|| {
        let mut out = BTreeSet::new();
        for entry in std::fs::read_dir(run_dir().join("SubProcesses")).expect("SubProcesses") {
            let dir = entry.expect("dir entry").path();
            let file = dir.join("leshouche.inc");
            if !file.is_file() {
                continue;
            }
            let text = std::fs::read_to_string(&file).expect("leshouche.inc");
            for line in text.lines() {
                let Some(rest) = line.trim().strip_prefix("DATA (IDUP(") else {
                    continue;
                };
                let Some(body) = rest.split('/').nth(1) else {
                    continue;
                };
                let row: Vec<i32> = body
                    .split(',')
                    .filter_map(|f| f.trim().parse::<i32>().ok())
                    .collect();
                assert_eq!(
                    row.len(),
                    N_EXT,
                    "unexpected IDUP row in {}",
                    file.display()
                );
                let mut exchanged = row.clone();
                exchanged.swap(0, 1);
                out.insert(row);
                out.insert(exchanged);
            }
        }
        assert!(
            !out.is_empty(),
            "no IDUP rows found under {}",
            run_dir().join("SubProcesses").display()
        );
        out
    })
}

/// A PDG code reduced to the role it plays in the colour flow. Two events with the
/// same roles on the same legs must carry the same colour connectivity, whatever
/// generation or lepton flavour they happen to be.
fn role(pdg: i32) -> i32 {
    match pdg {
        21 => 21,
        q if (1..=6).contains(&q) => 1,
        q if (-6..=-1).contains(&q) => -1,
        _ => 0,
    }
}

/// The partonic invariant of an event, from its own incoming momenta.
fn shat(event: &LheEvent) -> f64 {
    let mut sum = [0.0f64; 4];
    for p in &event.particles[..N_IN] {
        for (acc, v) in sum.iter_mut().zip(p.momentum) {
            *acc += v;
        }
    }
    sum[0] * sum[0] - sum[1] * sum[1] - sum[2] * sum[2] - sum[3] * sum[3]
}

fn roles(event: &LheEvent) -> Vec<i32> {
    event.particles.iter().map(|p| role(p.pdg)).collect()
}

/// The colour lines an event carries: the `(leg, slot)` endpoints sharing a label,
/// with the label itself discarded because any consistent relabelling is the same
/// event.
fn connectivity(event: &LheEvent) -> Vec<Vec<(usize, usize)>> {
    event.color_connectivity()
}

/// One event's flavour roles paired with its colour connectivity.
type ColourPattern = (Vec<i32>, Vec<Vec<(usize, usize)>>);

/// `(roles, connectivity)` pairs MadGraph's own events exhibit.
fn banked_colour_patterns() -> &'static BTreeSet<ColourPattern> {
    static ONCE: OnceLock<BTreeSet<ColourPattern>> = OnceLock::new();
    ONCE.get_or_init(|| {
        banked_events()
            .events
            .iter()
            .map(|e| (roles(e), connectivity(e)))
            .collect()
    })
}

/// [`SEED`] and the four further seeds that bring the sample-versus-integration
/// comparison to AGENTS.md's five. The first is the gate's own, so the sweep
/// contains the reading the gate takes.
const HEADROOM_SEEDS: [&str; 5] = [SEED, "20260732", "20260733", "20260734", "20260735"];

/// [`SAMPLE_PULL_MAX`]'s headroom over five seeds rather than the gate's one.
///
/// The gate integrates and generates at a single seed and asserts one pull, so
/// what it bounds is one draw from a distribution it never sees. This walks the
/// same integrate-then-generate path at five seeds and prints each seed's pull,
/// their χ²/dof — which says whether the sample estimate's quoted error is the
/// size of its spread — and the worst of them against the bound.
///
/// Each seed drives its own integration as well as its own generation: the
/// quantity under test is the sample's cross section against *its own*
/// integration's, and holding the grids fixed while re-drawing events would
/// measure only half of what the gate asserts. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_sample_sigma_seed_headroom() {
    if !banked_present() {
        vibegraph::validation::require(
            "probe_sample_sigma_seed_headroom",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let mut pulls = Vec::new();
    for seed in HEADROOM_SEEDS {
        let run = integrate_at(seed);
        let (file, text) = run.generate_text_at(NEVENTS, "events.lhe", seed);
        assert_eq!(file.events.len(), NEVENTS);
        let (sample, sample_err) = sample_estimate_in(&text).expect("the header records σ̂");
        let pull = (sample - run.artifact.sigma_pb) / sample_err.hypot(run.artifact.sigma_err_pb);
        eprintln!(
            "  seed {seed}: sigma(sample) = {sample:.4} ± {sample_err:.4} pb vs integration \
             {:.4} ± {:.4} pb -> rel {:+.3}%, pull {pull:+.2}",
            run.artifact.sigma_pb,
            run.artifact.sigma_err_pb,
            100.0 * (sample / run.artifact.sigma_pb - 1.0)
        );
        pulls.push(pull);
    }
    let worst = pulls.iter().fold(0.0f64, |a, p| a.max(p.abs()));
    let chi2 = pulls.iter().map(|p| p * p).sum::<f64>() / pulls.len() as f64;
    eprintln!(
        "\nHEADROOM cli_generate_proton SAMPLE_PULL_MAX {SAMPLE_PULL_MAX} vs worst |pull| over \
         {} seeds {worst:.2} -> {:.1}x | 1-seed |pull| {:.2} -> {:.1}x | Σpull²/n {chi2:.2}",
        pulls.len(),
        SAMPLE_PULL_MAX / worst,
        pulls[0].abs(),
        SAMPLE_PULL_MAX / pulls[0].abs(),
    );
}

/// The initial states MadGraph's own sample contains, as `(roles[0], roles[1])`.
fn banked_initial_roles() -> BTreeSet<(i32, i32)> {
    banked_events()
        .events
        .iter()
        .map(|e| {
            let r = roles(e);
            (r[0], r[1])
        })
        .collect()
}

/// The whole gate: generate, read back, and check every event against MadGraph's
/// own flavour table and colour patterns.
#[test]
fn generated_proton_events_are_coherent_and_madgraph_labelled() {
    if !banked_present() {
        vibegraph::validation::require(
            "generated_proton_events_are_coherent_and_madgraph_labelled",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let run = integrated();
    let (file, text) = run.generate_text_at(NEVENTS, "events.lhe", SEED);
    assert_eq!(file.events.len(), NEVENTS);

    // The `<init>` block is the hadronic one: proton beams at the run card's own
    // energies, and the LHAPDF id in `PDFSUP`, as MadGraph writes it.
    let rc = &run.artifact.run_card;
    assert_eq!(file.init.beam_pdg, [2212, 2212]);
    assert_eq!(file.init.beam_energy, [rc.ebeam1, rc.ebeam2]);
    assert_eq!(file.init.pdf_group, [0, 0]);
    assert_eq!(file.init.pdf_set, [rc.lhaid as i32; 2]);
    assert_eq!(
        file.init.weight_strategy,
        WeightStrategy::MeanCrossSectionPb
    );
    assert_eq!(banked_events().init.beam_pdg, file.init.beam_pdg);
    assert_eq!(banked_events().init.pdf_set, file.init.pdf_set);

    let e_beam = [rc.ebeam1, rc.ebeam2];
    // Every tolerance below is relative to the event's own scale, not to a fixed
    // one: a hadronic event's momenta run from the lepton cuts to the beams, and the
    // format carries eleven significant digits whatever the magnitude.
    let allowed = allowed_flavors();
    let patterns = banked_colour_patterns();
    let mut seen_flavors: BTreeSet<Vec<i32>> = BTreeSet::new();
    let mut seen_initial: BTreeSet<(i32, i32)> = BTreeSet::new();
    let (mut worst_balance, mut worst_mass, mut worst_alpha_s) = (0.0f64, 0.0f64, 0.0f64);
    let mut weight_sum = 0.0f64;
    let mut weight_sq = 0.0f64;

    for (index, event) in file.events.iter().enumerate() {
        assert_eq!(event.nup(), N_EXT, "event {index}: NUP");
        weight_sum += event.weight;
        weight_sq += event.weight * event.weight;

        // Both scales are fixed by the card, so every event reports the same ones,
        // and `AQCDUP` is the coupling off the PDF set's own tabulation.
        assert_eq!(event.scale, SCALE, "event {index}: SCALUP");
        worst_alpha_s = worst_alpha_s.max((event.alpha_qcd / banked_alpha_s() - 1.0).abs());

        let flavors: Vec<i32> = event.particles.iter().map(|p| p.pdg).collect();
        assert!(
            allowed.contains(&flavors),
            "event {index}: the flavour assignment {flavors:?} is not one MadGraph's \
             leshouche.inc lists for this process, in either beam ordering"
        );
        seen_flavors.insert(flavors);
        let r = roles(event);
        seen_initial.insert((r[0], r[1]));
        assert!(
            patterns.contains(&(r.clone(), connectivity(event))),
            "event {index}: colour lines {:?} on legs {r:?} are a pattern MadGraph's own events \
             for this run never carry",
            connectivity(event)
        );

        for (leg, p) in event.particles.iter().enumerate() {
            let incoming = leg < N_IN;
            assert_eq!(
                p.status,
                if incoming {
                    STATUS_INCOMING
                } else {
                    STATUS_OUTGOING
                },
                "event {index} leg {leg}: ISTUP"
            );
            assert_eq!(
                p.mothers,
                if incoming { [0, 0] } else { [1, N_IN as i32] },
                "event {index} leg {leg}: MOTHUP"
            );
            let [en, px, py, pz] = p.momentum;
            if incoming {
                // A beam parton runs down the axis carrying a fraction of its own
                // beam's energy; a writer that put the partonic-CM momenta here, or
                // crossed the two beams, fails on one of these.
                assert_eq!(
                    [px, py],
                    [0.0, 0.0],
                    "event {index} leg {leg}: beam is off axis"
                );
                let sign = if leg == 0 { 1.0 } else { -1.0 };
                assert!(
                    (pz - sign * en).abs() < 1e-9 * en,
                    "event {index} leg {leg}: beam parton is not on its own side of the axis"
                );
                assert!(
                    en > 0.0 && en <= e_beam[leg],
                    "event {index} leg {leg}: energy {en} outside (0, {}]",
                    e_beam[leg]
                );
            }
            let m2 = en * en - px * px - py * py - pz * pz;
            worst_mass = worst_mass.max((m2 - p.mass * p.mass).abs() / shat(event));
        }

        let e_in: f64 = event.particles[..N_IN].iter().map(|p| p.momentum[0]).sum();
        for component in 0..4 {
            let balance: f64 = event
                .particles
                .iter()
                .enumerate()
                .map(|(leg, p)| {
                    let v = p.momentum[component];
                    if leg < N_IN {
                        v
                    } else {
                        -v
                    }
                })
                .sum();
            worst_balance = worst_balance.max(balance.abs() / e_in);
        }
    }

    // Both beam orderings have to reach the file. Only one of each unordered
    // initial state is enumerated, so a sample carrying only those would mean the
    // mirrored ordering never reached an event record — which no cross section can
    // see, since both orderings are summed into the same number.
    let banked_initial = banked_initial_roles();
    assert_eq!(
        seen_initial, banked_initial,
        "the sample's initial-state arrangements differ from MadGraph's"
    );

    let mean = weight_sum / NEVENTS as f64;
    let variance = weight_sq / NEVENTS as f64 - mean * mean;
    let event_spread = (variance / NEVENTS as f64).sqrt();
    let declared = file.init.processes[0].xsec_pb;
    let declared_err = file.init.processes[0].xerr_pb;
    let integrated = run.artifact.sigma_pb;
    let integrated_err = run.artifact.sigma_err_pb;
    let (sample, sample_err) =
        sample_estimate_in(&text).expect("the header records the sample's own estimate");
    let pull = (sample - integrated) / sample_err.hypot(integrated_err);

    eprintln!(
        "-- {RUN} -- {NEVENTS} events, {} distinct flavour assignments over {} initial-state \
         arrangements\n  \
         sigma(sample, before normalisation) = {sample:.4} ± {sample_err:.4} pb vs integration \
         {integrated:.4} ± {integrated_err:.4} pb ({:+.3}%, pull {pull:+.2})\n  \
         file: XSECUP {declared:.4} ± {declared_err:.4} pb, mean XWGTUP {mean:.4} \
         (spread of the written weights {event_spread:.4})\n  \
         momentum balance <= {worst_balance:.2e} of the incoming energy, |p^2 - m^2| <= \
         {worst_mass:.2e} of s-hat, AQCDUP within {worst_alpha_s:.2e} of the grid",
        seen_flavors.len(),
        seen_initial.len(),
        100.0 * (sample / integrated - 1.0),
    );

    assert!(worst_balance < 1e-9, "momenta do not balance");
    assert!(worst_mass < 1e-8, "legs are not on shell");
    assert!(
        worst_alpha_s < ALPHA_S_TOLERANCE,
        "AQCDUP is not the PDF grid's coupling"
    );
    // `IDWTUP = -4` says the cross section is the mean of the event weights, and
    // the buffered writer pins that to the integration's, error included.
    assert!(
        (mean / declared - 1.0).abs() < 1e-6,
        "mean XWGTUP {mean:.6e} vs declared XSECUP {declared:.6e}"
    );
    assert!(
        (declared / integrated - 1.0).abs() < 1e-6
            && (declared_err / integrated_err - 1.0).abs() < 1e-6,
        "XSECUP {declared:.6e} ± {declared_err:.6e} is not the integration's \
         {integrated:.6e} ± {integrated_err:.6e}"
    );
    // The accept/reject pass itself, measured before the normalisation hid it.
    assert!(
        pull.abs() < SAMPLE_PULL_MAX,
        "the sample's own cross section is {:+.3}% ({pull:+.2} σ) from the integration's",
        100.0 * (sample / integrated - 1.0)
    );
    // 24 subprocesses, and the mirrored ordering of each initial state whose two
    // partons differ, is what the decomposition sums; a sample that reached only
    // some of them would still integrate to the same number.
    assert!(
        seen_flavors.len() >= 24,
        "only {} distinct flavour assignments reached the file",
        seen_flavors.len()
    );
}

/// `αs(m_Z)` as MadGraph's own banked events report it, with its `π` truncation
/// undone — the value `AQCDUP` should carry.
fn banked_alpha_s() -> f64 {
    static ONCE: OnceLock<f64> = OnceLock::new();
    #[allow(clippy::approx_constant)]
    const TRUNCATED_PI: f64 = 3.1415926;
    *ONCE.get_or_init(|| {
        let alpha = banked_events().events[0].alpha_qcd;
        assert!(alpha > 0.0, "the banked events carry no AQCDUP");
        alpha * TRUNCATED_PI / std::f64::consts::PI
    })
}

/// The `(id, value text)` of every `<wgt>` line of an event, in order.
fn written_weights(event: &LheEvent) -> Vec<(String, String)> {
    event
        .trailer
        .iter()
        .filter_map(|l| {
            let rest = l.strip_prefix("<wgt id='")?;
            let (id, rest) = rest.split_once("'>")?;
            Some((
                id.to_string(),
                rest.strip_suffix("</wgt>")?.trim().to_string(),
            ))
        })
        .collect()
}

/// How many units of the eighth significant digit `ours` (a weight as
/// [`wgt_text`](vibegraph::systematics::format::wgt_text) spells it) is from
/// the file's `text`.
fn units_apart(ours: &str, text: &str) -> f64 {
    let theirs: f64 = text.parse().unwrap();
    let unit = 10f64.powi(text.split_once('e').unwrap().1.parse::<i32>().unwrap() - 7);
    ((ours.parse::<f64>().unwrap() - theirs).abs() / unit).round()
}

/// The writer of MadGraph's default request on the banked set, read from
/// `validation/pdf` alone.
fn default_systematics_writer() -> vibegraph::systematics::plan::Writer {
    systematics_writer(&vibegraph::systematics::request::VariationRequest::madgraph_default())
}

/// The writer of `request` on the banked set, read from `validation/pdf`
/// alone.
fn systematics_writer(
    request: &vibegraph::systematics::request::VariationRequest,
) -> vibegraph::systematics::plan::Writer {
    use vibegraph::cache::lhapdf::{DownloadRequest, Tier, Tiers};
    use vibegraph::cache::store::Fetch;
    let cache = tempfile::tempdir().unwrap();
    let tiers = Tiers {
        lhapdf_data_path: vec![pdf_dir()],
        data_path_tier: Tier::LhapdfDataPath,
        cvmfs: None,
        cache_root: Some(cache.path().to_path_buf()),
    };
    let refuse = |r: &DownloadRequest| -> Result<Box<dyn Fetch>, String> {
        Err(format!("no download: {}", r.what))
    };
    let central = vibegraph::pdf::select::load_for_lhaid(247000, &tiers, &refuse).unwrap();
    let resolved =
        vibegraph::systematics::plan::resolve(request, &central, &tiers, &refuse).unwrap();
    vibegraph::systematics::plan::Writer::new(request, &resolved).unwrap()
}

/// The systematics weights round-trip through the written file: MadGraph's own
/// card asks for its default request, and every weight of every event, read
/// back with the gate's parser and re-evaluated from the event's own
/// `<mgrwt>` record and particles, is within one unit of the eighth digit of
/// what was written. The header is MadGraph's banked block byte for byte.
///
/// A round trip sees an inconsistent record, not a wrong one, so it is paired
/// with the record's own cross-checks against the same event, each at the
/// record's printed digits: the chain's `x` is the incoming parton's
/// `E/ebeam`, its `q` the event's factorisation scale (`SCALUP` on this
/// fixed-scale card), `αs(μR)` off the set is `AQCDUP`, and the nominal
/// group's first weight (id 45) is `XWGTUP`'s spelling.
#[test]
fn the_systematics_weights_round_trip_through_the_written_file() {
    use vibegraph::systematics::format::as_written_e15_8;
    use vibegraph::systematics::record::{LoRecord, RecordKinematics};
    if !banked_present() {
        vibegraph::validation::require(
            "the_systematics_weights_round_trip_through_the_written_file",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let run = integrated();
    let (file, text) = run.generate_text_at(400, "systematics.lhe", "20261028");
    let writer = default_systematics_writer();
    let banked_text = {
        use std::io::Read;
        let mut t = String::new();
        flate2::read::GzDecoder::new(
            std::fs::File::open(run_dir().join("Events/run_01/unweighted_events.lhe.gz")).unwrap(),
        )
        .read_to_string(&mut t)
        .unwrap();
        t
    };
    let block = |t: &str| {
        let a = t.find("<initrwgt>").expect("<initrwgt>");
        let b = t.find("</initrwgt>").expect("</initrwgt>");
        t[a..b].to_string()
    };
    assert_eq!(
        block(&text),
        block(&banked_text),
        "the header is MadGraph's"
    );
    assert!(
        text.contains("<pdf use=\"systematics\" set=\"NNPDF23_lo_as_0130_qed\" lhaid=\"247000\""),
        "the inputs record the systematics set"
    );
    // MadGraph's own systematics module reads the beams, the PDF and
    // `use_syst` off the run card in the header.
    let card = mg_run_card_fields(&text).expect("an <MGRunCard> inside <header>");
    for (name, want) in [("use_syst", "True"), ("lhaid", "247000"), ("lpp1", "1")] {
        assert_eq!(
            card.get(name).map(String::as_str),
            Some(want),
            "<MGRunCard> {name}"
        );
    }
    let set = PdfSet::load(&pdf_dir().join(PDF_SET), PDF_SET).unwrap();
    let alphas = vibegraph::pdf::alphas::GridAlphaS::from_info(&set.info.alpha_s).unwrap();
    let ebeam = run.artifact.run_card.ebeam1;
    let (mut weights, mut exact) = (0usize, 0usize);
    for (n, event) in file.events.iter().enumerate() {
        let record = LoRecord::parse(&event.trailer)
            .expect("the record parses")
            .unwrap_or_else(|| panic!("event {n} carries no <mgrwt>"));
        let written = written_weights(event);
        let ids: Vec<&str> = written.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(
            ids,
            writer.ids().iter().map(String::as_str).collect::<Vec<_>>()
        );
        let again = writer
            .weights(&record, &RecordKinematics::of(event), event.weight)
            .expect("the weights evaluate");
        for (w, (_, text)) in again.iter().zip(&written) {
            let ours = vibegraph::systematics::format::wgt_text(*w);
            assert!(
                units_apart(&ours, text) <= 1.0,
                "event {n}: {ours} written as {text}"
            );
            weights += 1;
            exact += usize::from(ours == *text);
        }
        assert_eq!(
            written[44].1,
            vibegraph::systematics::format::wgt_text(event.weight),
            "event {n}: id 45"
        );
        for (b, incoming) in event.particles[..2].iter().enumerate() {
            let chain = &record.beams[b].entries;
            assert_eq!(chain.len(), 1, "an unmatched chain is one entry");
            let (pdg, x, q) = chain[0];
            assert_eq!(pdg, i64::from(incoming.pdg), "event {n} beam {}", b + 1);
            // `E/ebeam` from the eleven digits the particle line keeps, against
            // the record's eight: half a unit of `E15.8`'s eighth digit is at
            // most 5e-8 relative.
            let from_line = incoming.momentum[0] / ebeam;
            assert!(
                (x / from_line - 1.0).abs() < 6e-8,
                "event {n} beam {}: x {x} against E/ebeam {from_line}",
                b + 1
            );
            assert_eq!(q, as_written_e15_8(event.scale), "event {n}");
        }
        let alpha = alphas.eval(record.mu_r);
        assert!(
            ((alpha - event.alpha_qcd) / alpha).abs() < 1e-7,
            "event {n}: alpha_s(muR) {alpha} against AQCDUP {}",
            event.alpha_qcd
        );
    }
    println!(
        "round trip: {} events, {weights} weights, {exact} exact ({:.4}%)",
        file.events.len(),
        100.0 * exact as f64 / weights as f64
    );
    assert!(weights > 0);
}

/// A hadronic sample is the same bytes at any thread count: the accept/reject
/// trials run in blocks placed on the seed's streams by their index alone and
/// are taken in block order, and so is every label a worker draws for an
/// accepted point — flavour, beam ordering, helicity, colour flow. The card's
/// channels span several flavour groups, and the sample spans many blocks and
/// several batches at four threads.
#[test]
fn a_hadronic_sample_does_not_depend_on_the_thread_count() {
    if !banked_present() {
        vibegraph::validation::require(
            "a_hadronic_sample_does_not_depend_on_the_thread_count",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let run = integrated();
    let files: Vec<(&str, String)> = ["1", "2", "4"]
        .into_iter()
        .map(|j| {
            let name = format!("threads-{j}.lhe");
            let out = run
                .generate_cmd_at(&name, SEED)
                .args(["--nevents", "3000", "-j", j])
                .output()
                .expect("spawn vibegraph");
            assert!(
                out.status.success(),
                "vibegraph generate -j {j} failed:\n{}",
                common::stderr_of(&out)
            );
            (
                j,
                std::fs::read_to_string(run.dir.join(name)).expect("read the event file"),
            )
        })
        .collect();
    let (_, one) = &files[0];
    assert!(one.contains("<event>"), "the -j 1 file holds no events");
    for (j, file) in &files[1..] {
        assert!(
            file == one,
            "`generate -j 1` and `-j {j}` wrote different hadronic samples"
        );
    }
}

/// `generate` takes no PDF choice: it locates the set the artifact recorded,
/// by name, through `$LHAPDF_DATA_PATH` and the cache. With the data path
/// pointing at a directory without it, an empty cache and downloads refused,
/// the refusal names the recorded set, and no file is written; the matching
/// case, the set found on the data path, is exercised by the gate above.
#[test]
fn generate_locates_the_recorded_pdf_set_by_name() {
    if !banked_present() {
        vibegraph::validation::require(
            "generate_locates_the_recorded_pdf_set_by_name",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let run = integrated();
    let empty = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let lhe = run.dir.join("unlocated-pdf.lhe");
    let out = common::vibegraph(&run.dir, home.path())
        .env("VIBEGRAPH_NO_NETWORK", "1")
        .pdf_data_path(empty.path())
        .arg("generate")
        .arg(&run.artifact_path)
        .args(["--seed", SEED, "--nevents", "10", "-o"])
        .arg(&lhe)
        .output()
        .expect("spawn vibegraph");
    let stderr = common::stderr_of(&out);
    assert!(!out.status.success(), "a set the data path lacks was found");
    assert!(
        stderr.contains(PDF_SET) && stderr.contains("downloads are disabled"),
        "the refusal does not name the recorded set:\n{stderr}"
    );
    assert!(!lhe.exists());
}

/// A hadronic artifact generates under the channel maps it was integrated
/// with, and the same artifact with only its recorded channel-map digest
/// changed is refused, naming both digests: the `(group, diagram)` keys and grid
/// dimensions still match, so the digest is all that can refuse it. The banked
/// digest is not the empty list's, which a key list never filled would give on
/// both sides.
#[test]
fn a_hadronic_channel_map_digest_that_moved_is_refused() {
    if !banked_present() {
        vibegraph::validation::require(
            "a_hadronic_channel_map_digest_that_moved_is_refused",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let run = integrated();
    assert_ne!(
        run.artifact.channel_map_digest,
        vibegraph::artifact::channel_map_digest::<&str>(&[]),
        "the hadronic artifact banks the digest of no channel's map"
    );
    run.generate_text_at(10, "maps-unchanged.lhe", SEED);

    let moved = vibegraph::ufo::identity::digest_bytes(b"other maps");
    let mut edited = run.artifact.clone();
    edited.channel_map_digest = moved.clone();
    let edited_path = run.dir.join("moved-maps.bin.zst");
    edited.write_to_path(&edited_path, true).unwrap();
    let lhe = run.dir.join("never.lhe");
    let out = common::vibegraph_ambient()
        .arg("generate")
        .arg(&edited_path)
        .pdf_data_path(pdf_dir())
        .args(["--seed", SEED, "--nevents", "10", "-o"])
        .arg(&lhe)
        .output()
        .expect("spawn vibegraph");
    let stderr = common::stderr_of(&out);
    assert!(
        !out.status.success(),
        "a moved channel-map digest was accepted"
    );
    assert!(
        stderr.contains("the phase-space maps changed since this grid was trained")
            && stderr.contains(&run.artifact.channel_map_digest)
            && stderr.contains(&moved)
            && stderr.contains("re-integrate"),
        "the refusal does not name both digests and the remedy:\n{stderr}"
    );
    assert!(!lhe.exists());
}

/// A dynamical scale on this process runs to a cross section, and nothing in the
/// coupling-and-densities layer stops it.
///
/// `integrate` computes the clustering scale per event, reads `αs` off the run
/// card's PDF set at it, and asks the same set for a parton density at the same
/// scale — and both readings now continue past the top of their tables the way
/// LHAPDF's do, the coupling frozen at its last knot and the densities carried
/// forward by the `continuation` extrapolator.
///
/// **The measurement this replaces is what makes it non-vacuous.** This exact
/// command, at this exact budget and default seed, used to stop part-way through
/// with a density refusal naming `Q² = 1.1337e8` against a grid reaching `1e8`:
/// a per-event factorisation scale on a 13 TeV collider does reach past a set
/// whose grid stops at 10 TeV. That it now completes is therefore an end-to-end
/// signal that the continuation is live on the path an integration actually
/// takes, not merely on a probe set. The scale the old stop named is re-asserted
/// directly below, so the crossing stays pinned even if the sampler's route
/// changes.
///
/// Blind spot: the σ this produces is not compared to anything here — the
/// dynamical-scale rows are `validate_sigma`'s, and until they are enforced this
/// says the run finishes and produces a number, not that the number is right.
///
/// The card is the banked one with its three `fixed_*_scale` switches turned off,
/// so nothing but the scale prescription differs and neither outcome can be
/// coming from something else about it.
#[test]
fn a_dynamical_scale_card_runs_past_the_density_grid_and_past_the_coupling_table() {
    if !banked_present() {
        vibegraph::validation::require(
            "a_dynamical_scale_card_runs_past_the_density_grid_and_past_the_coupling_table",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let run = integrated();
    let dynamical = run.dir.join("dynamical_run_card.dat");
    std::fs::write(&dynamical, dynamical_card()).expect("write the dynamical card");

    let out: Output = common::vibegraph_ambient()
        .arg("integrate")
        .arg(&run.proc_card)
        .arg("--run-card")
        .arg(&dynamical)
        .arg("--out")
        .arg(run.dir.join("dynamical-out"))
        .pdf_data_path(pdf_dir())
        .args(["--fixed-budget", "--neval", "2000", "--niter", "2"])
        .output()
        .expect("spawn vibegraph");
    let stderr = common::stderr_of(&out);
    assert!(
        out.status.success(),
        "a dynamical-scale card did not integrate:\n{stderr}"
    );
    let stdout = common::stdout_of(&out);
    let sigma = common::result_line(&stdout).value;
    assert!(
        sigma.is_finite() && sigma > 0.0,
        "the dynamical-scale run reports σ = {sigma}"
    );

    // The scale the old stop named, read directly: past the grid's own ceiling,
    // and a density rather than a refusal. This is the wall itself, checked at
    // the point it stood.
    const MEASURED_STOP_Q2: f64 = 1.1337e8;
    let set = PdfSet::load(&pdf_dir().join(PDF_SET), PDF_SET).expect("the fetched set");
    let member = set.member(0).expect("member 0");
    let q2_max = *member
        .subgrids()
        .last()
        .and_then(|sg| sg.q2.last())
        .expect("a tabulated Q² ceiling");
    assert!(
        MEASURED_STOP_Q2 > q2_max,
        "the scale the old stop named is inside the grid: {MEASURED_STOP_Q2} vs {q2_max}"
    );
    let continued: f64 = member
        .try_xfx_q2(21, 0.05, MEASURED_STOP_Q2)
        .expect("the density grid continues past its ceiling");
    assert!(
        continued.is_finite() && continued > 0.0,
        "the continued gluon density is {continued}"
    );
    eprintln!(
        "a dynamical-scale integration completed at σ = {sigma} pb; the density \
         grid stopping at Q = {:.0} GeV now continues to Q = {:.0} GeV",
        q2_max.sqrt(),
        MEASURED_STOP_Q2.sqrt()
    );
}

/// The banked run card with its three fixed-scale switches turned off, and nothing
/// else touched.
fn dynamical_card() -> String {
    let text = std::fs::read_to_string(run_dir().join("Cards/run_card.dat")).expect("run card");
    let switches = ["fixed_ren_scale", "fixed_fac_scale1", "fixed_fac_scale2"];
    let mut turned_off = 0;
    let out: String =
        text.lines()
            .map(|line| {
                match switches.iter().find(|name| {
                    line.contains(&format!("= {name}")) && !line.trim().starts_with('#')
                }) {
                    Some(name) => {
                        turned_off += 1;
                        format!("  False = {name}\n")
                    }
                    None => format!("{line}\n"),
                }
            })
            .collect();
    assert_eq!(
        turned_off,
        switches.len(),
        "the banked run card no longer spells its fixed-scale switches as expected"
    );
    out
}

/// A card of two final-state multiplicities, `p p > e+ e- @0` and
/// `p p > e+ e- j @1`, integrated and replayed end to end on the banked card
/// (fixed scales, `ickkw = 0`).
///
/// What it checks is the composition, not either multiplicity's physics, which
/// the single-multiplicity gates cover:
///
/// * the run warns that an unmatched sum double counts, as decided for
///   `ickkw = 0`;
/// * the artifact is a version-10 file whose channels are keyed by multiplicity,
///   two-jet-free channels over `2 + 2` coordinates and one-jet ones over `2 + 5`,
///   each multiplicity's weights normalised over its own channels;
/// * `<init>` declares both process numbers, every event names one of them as
///   `IDPRUP` and has that process's leg count, and the sample splits between
///   them as the integration's per-multiplicity cross sections do;
/// * each process number declares its multiplicity's integrated σ and error,
///   its written weights sum to that σ over the file's event count, and the
///   sample's own estimate before that normalisation agrees with the
///   integration;
/// * the same artifact labelled as a version-9 file is refused by its version.
#[test]
fn a_mixed_multiplicity_card_is_integrated_and_sampled_as_a_sum() {
    if !banked_present() {
        vibegraph::validation::require(
            "a_mixed_multiplicity_card_is_integrated_and_sampled_as_a_sum",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let proc_card = dir.join("proc_card.dat");
    std::fs::write(
        &proc_card,
        "import model sm\ngenerate p p > e+ e- @0\nadd process p p > e+ e- j @1\n",
    )
    .unwrap();
    let run_card = run_dir().join("Cards/run_card.dat");
    let out = dir.join("out");
    let integrate = common::vibegraph_ambient()
        .arg("integrate")
        .arg(&proc_card)
        .arg("--run-card")
        .arg(&run_card)
        .arg("--out")
        .arg(&out)
        .pdf_data_path(pdf_dir())
        .args(["--fixed-budget", "--neval", "40000", "--niter", "5"])
        .args(["--seed", SEED])
        .output()
        .expect("spawn vibegraph");
    let stderr = common::stderr_of(&integrate);
    assert!(integrate.status.success(), "integrate failed:\n{stderr}");
    assert!(
        stderr.contains("ickkw = 0") && stderr.contains("double counts"),
        "an unmatched sum over multiplicities is not warned about:\n{stderr}"
    );

    let artifact_path = out.join("grid.bin.zst");
    let artifact = IntegrateArtifact::read_from_path(&artifact_path).expect("reload artifact");
    // `@1`'s 24 (group, diagram) pairs share six maps.
    assert!(artifact
        .channels
        .iter()
        .any(|c| matches!(c.key, ChannelKey::MergedChannel { .. })));
    assert_eq!(artifact.format_version, vibegraph::artifact::FORMAT_VERSION);
    let mut sigma = [0.0f64; 2];
    let mut alpha = [0.0f64; 2];
    let mut previous = 0;
    for c in &artifact.channels {
        let (ChannelKey::MultiplicityChannel { final_state, .. }
        | ChannelKey::MergedChannel { final_state, .. }) = c.key
        else {
            panic!(
                "a channel of a sum is keyed by multiplicity, not {:?}",
                c.key
            );
        };
        assert!(final_state >= previous, "the multiplicities come in order");
        previous = final_state;
        let k = final_state - 2;
        assert_eq!(c.grid.ndim(), [2 + 2, 2 + 5][k]);
        sigma[k] += c.sigma_pb;
        alpha[k] += c.alpha;
    }
    assert!(
        (alpha[0] - 1.0).abs() < 1e-9 && (alpha[1] - 1.0).abs() < 1e-9,
        "each multiplicity's weights sum to one: {alpha:?}"
    );
    assert!(((sigma[0] + sigma[1]) / artifact.sigma_pb - 1.0).abs() < 1e-9);
    let mut error = [0.0f64; 2];
    for c in &artifact.channels {
        let (ChannelKey::MultiplicityChannel { final_state, .. }
        | ChannelKey::MergedChannel { final_state, .. }) = c.key
        else {
            unreachable!("checked above");
        };
        error[final_state - 2] += c.sigma_err_pb * c.sigma_err_pb;
    }
    let error = error.map(f64::sqrt);
    // Each part's summary line prints its σ as the result line prints the
    // total: to its error's second figure, under one barn prefix.
    for k in 0..2 {
        let part = common::part_line(&stderr, k + 2);
        let decimals = |t: &str| t.split_once('.').map_or(0, |(_, d)| d.len());
        assert_eq!(
            decimals(part.value_text),
            decimals(part.error_text),
            "{}",
            part.line
        );
        assert!(
            (part.error / error[k] - 1.0).abs() <= 0.05
                && (part.value - sigma[k]).abs() <= 0.05 * error[k],
            "{} against the artifact's {} ± {} pb",
            part.line,
            sigma[k],
            error[k]
        );
    }
    // The artifact records each part's total, the one its line printed, and
    // `inspect` reads it back.
    assert_eq!(artifact.multiplicities.len(), 2);
    for (k, part) in artifact.multiplicities.iter().enumerate() {
        assert_eq!(part.final_state, k + 2);
        assert_eq!(part.process_ids, [k as u32]);
        assert!(
            (part.sigma_pb / sigma[k] - 1.0).abs() < 1e-12
                && (part.sigma_err_pb / error[k] - 1.0).abs() < 1e-12,
            "{part:?} against the channels' {} ± {} pb",
            sigma[k],
            error[k]
        );
        assert!(common::part_line(&stderr, k + 2)
            .line
            .trim_end()
            .ends_with(&format!(" over {} channels", part.channels)));
    }
    let inspected = common::vibegraph_ambient()
        .arg("inspect")
        .arg(&artifact_path)
        .arg("--output-ldjson")
        .output()
        .expect("spawn vibegraph");
    assert!(
        inspected.status.success(),
        "{}",
        common::stderr_of(&inspected)
    );
    let object: serde_json::Value = serde_json::from_str(
        common::stdout_of(&inspected)
            .lines()
            .last()
            .unwrap_or_default(),
    )
    .expect("the result object is the last line");
    let parts = object["multiplicities"].as_array().unwrap();
    assert_eq!(parts.len(), 2, "{object}");
    for (part, recorded) in parts.iter().zip(&artifact.multiplicities) {
        assert_eq!(
            part["final_state"].as_u64(),
            Some(recorded.final_state as u64)
        );
        assert_eq!(part["process_ids"], serde_json::json!(recorded.process_ids));
        assert_eq!(part["sigma"].as_f64(), Some(recorded.sigma_pb));
        assert_eq!(part["sigma_err"].as_f64(), Some(recorded.sigma_err_pb));
        assert_eq!(part["channels"].as_u64(), Some(recorded.channels as u64));
    }

    let nevents = 4_000;
    let lhe = dir.join("events.lhe");
    let generate = common::vibegraph_ambient()
        .arg("generate")
        .arg(&artifact_path)
        .pdf_data_path(pdf_dir())
        .args(["--seed", SEED, "--nevents", &nevents.to_string()])
        .args(["--strategy", "buffer"])
        .arg("-o")
        .arg(&lhe)
        .arg("--force")
        .output()
        .expect("spawn vibegraph");
    assert!(
        generate.status.success(),
        "generate failed:\n{}",
        common::stderr_of(&generate)
    );
    let text = std::fs::read_to_string(&lhe).unwrap();
    let file = LheFile::parse(&text).expect("our file parses");
    let ids: Vec<i32> = file.init.processes.iter().map(|p| p.id).collect();
    assert_eq!(ids, [0, 1]);
    assert_eq!(file.events.len(), nevents);
    // Each `@N` is one multiplicity, normalised to its own integration: its
    // `<init>` entry declares that part's integrated σ and error, and its events'
    // written weights sum to it over the file's event count. The sample's own
    // estimate before the normalisation is what still measures the pass.
    for (k, entry) in file.init.processes.iter().enumerate() {
        let summed: f64 = file
            .events
            .iter()
            .filter(|e| e.process_id == entry.id)
            .map(|e| e.weight)
            .sum::<f64>()
            / nevents as f64;
        eprintln!(
            "@{k}: XSECUP {:.6} ± {:.6} pb, written weights {summed:.6} pb over N, \
             integration {:.6} ± {:.6} pb",
            entry.xsec_pb, entry.xerr_pb, sigma[k], error[k]
        );
        assert!(
            (entry.xsec_pb / sigma[k] - 1.0).abs() < 1e-6
                && (entry.xerr_pb / error[k] - 1.0).abs() < 1e-6,
            "@{k} declares {} ± {} pb against its integration's {} ± {}",
            entry.xsec_pb,
            entry.xerr_pb,
            sigma[k],
            error[k]
        );
        assert!(
            (summed / sigma[k] - 1.0).abs() < 1e-6,
            "@{k}'s written weights sum to {summed} pb over N, its integration is {}",
            sigma[k]
        );
    }
    let (sample, sample_err) = sample_estimate_in(&text).expect("the header records σ̂");
    let pull = (sample - artifact.sigma_pb) / sample_err.hypot(artifact.sigma_err_pb);
    eprintln!(
        "sample estimate before normalisation {sample:.4} ± {sample_err:.4} pb against the \
         integration's {:.4} pb (pull {pull:+.2})",
        artifact.sigma_pb
    );
    assert!(pull.abs() < SAMPLE_PULL_MAX, "pull {pull:+.2}");
    let mut count = [0usize; 2];
    for event in &file.events {
        let k = usize::try_from(event.process_id).expect("a declared process");
        assert!(k < 2, "IDPRUP {} is not declared", event.process_id);
        assert_eq!(event.particles.len(), [4, 5][k], "IDPRUP {k}'s leg count");
        count[k] += 1;
    }
    let f = count[0] as f64 / nevents as f64;
    let expected = sigma[0] / (sigma[0] + sigma[1]);
    let sd = (expected * (1.0 - expected) / nevents as f64).sqrt();
    eprintln!("@0 carries {f:.4} of the sample and {expected:.4} of σ (sd {sd:.4})");
    assert!(
        (f - expected).abs() < 5.0 * sd,
        "@0's share {f} against the integration's {expected} ± {sd}"
    );

    // `--strategy unit` on the same sum: one weight for every event, the
    // integration's total σ under `IDWTUP = -4`, each multiplicity's share of
    // the file the sample's own, and the copies the result reports the file's.
    let unit_lhe = dir.join("unit.lhe");
    let unit = common::vibegraph_ambient()
        .arg("generate")
        .arg(&artifact_path)
        .pdf_data_path(pdf_dir())
        .args(["--seed", SEED, "--nevents", &nevents.to_string()])
        .args(["--strategy", "unit", "--output-ldjson"])
        .arg("-o")
        .arg(&unit_lhe)
        .output()
        .expect("spawn vibegraph");
    assert!(
        unit.status.success(),
        "generate --strategy unit failed:\n{}",
        common::stderr_of(&unit)
    );
    let result: serde_json::Value =
        serde_json::from_str(common::stdout_of(&unit).lines().last().unwrap_or_default())
            .expect("the result object is the last line");
    assert_eq!(result["strategy"], "unit", "{result}");
    let file = LheFile::parse(&std::fs::read_to_string(&unit_lhe).unwrap()).expect("parses");
    assert_eq!(
        file.init.weight_strategy,
        WeightStrategy::MeanCrossSectionPb
    );
    let written = file.events.len();
    assert!(written >= nevents);
    assert_eq!(result["events_written"].as_u64(), Some(written as u64));
    for event in &file.events {
        assert!(
            (event.weight / artifact.sigma_pb - 1.0).abs() < 1e-7,
            "XWGTUP {} against the integration's {} pb",
            event.weight,
            artifact.sigma_pb
        );
    }
    let declared: f64 = file.init.processes.iter().map(|p| p.xsec_pb).sum();
    assert!(
        (declared / artifact.sigma_pb - 1.0).abs() < 1e-6,
        "XSECUP {declared}"
    );
    // Copies follow the event they repeat, so a record equal to the one before
    // it is a copy: the result's share is the file's.
    let copies = file
        .events
        .windows(2)
        .filter(|w| w[0].particles == w[1].particles)
        .count();
    let share = result["duplicate_share"]
        .as_f64()
        .expect("a duplicate share");
    assert!(
        (share * written as f64 - copies as f64).abs() < 0.5,
        "duplicate share {share} of {written} records against {copies} repeated records"
    );
    let unit_count = file.events.iter().filter(|e| e.process_id == 0).count();
    let f = unit_count as f64 / written as f64;
    let sd = (expected * (1.0 - expected) / written as f64).sqrt();
    eprintln!(
        "unit: @0 carries {f:.4} of {written} records and {expected:.4} of σ (sd {sd:.4}); \
         {copies} copies"
    );
    assert!(
        (f - expected).abs() < 5.0 * sd,
        "unit: @0's share {f} against the integration's {expected} ± {sd}"
    );
    let xsec0 = file.init.processes[0].xsec_pb;
    assert!(
        (xsec0 / (artifact.sigma_pb * f) - 1.0).abs() < 1e-6,
        "@0 declares {xsec0} pb, the file's share of σ is {}",
        artifact.sigma_pb * f
    );

    // The default, `quota`, on the same sum: one weight, and each multiplicity
    // at `N·σₖ/σ` events, the floor or the ceiling, the quotas summing to N;
    // each part's own pass estimates its integration, and the file's closing
    // record and copy markers are the result's.
    let quota_lhe = dir.join("quota.lhe");
    let quota = common::vibegraph_ambient()
        .arg("generate")
        .arg(&artifact_path)
        .pdf_data_path(pdf_dir())
        .args(["--seed", SEED, "--nevents", &nevents.to_string()])
        .args(["--output-ldjson"])
        .arg("-o")
        .arg(&quota_lhe)
        .output()
        .expect("spawn vibegraph");
    assert!(
        quota.status.success(),
        "generate (quota) failed:\n{}",
        common::stderr_of(&quota)
    );
    let result: serde_json::Value =
        serde_json::from_str(common::stdout_of(&quota).lines().last().unwrap_or_default())
            .expect("the result object is the last line");
    assert_eq!(result["strategy"], "quota", "{result}");
    let quota_text = std::fs::read_to_string(&quota_lhe).unwrap();
    let file = LheFile::parse(&quota_text).expect("parses");
    let weight = file.events[0].weight;
    assert!(
        (weight / artifact.sigma_pb - 1.0).abs() < 1e-6,
        "XWGTUP {weight}"
    );
    assert!(file.events.iter().all(|e| e.weight == weight), "one weight");
    let parts = result["parts"].as_array().expect("per-part results");
    assert_eq!(parts.len(), 2, "{result}");
    let mut quotas = 0u64;
    for (k, part) in parts.iter().enumerate() {
        let q = part["quota"].as_u64().expect("a quota");
        quotas += q;
        let exact = nevents as f64 * sigma[k] / artifact.sigma_pb;
        assert!(
            q as f64 == exact.floor() || q as f64 == exact.ceil(),
            "@{k}: quota {q} for {exact}"
        );
        let written = file
            .events
            .iter()
            .filter(|e| e.process_id == k as i32)
            .count() as u64;
        assert_eq!(part["events_written"].as_u64(), Some(written), "@{k}");
        assert!(written >= q, "@{k}: {written} written for a quota of {q}");
        let own = part["sample_sigma"].as_f64().unwrap();
        let own_err = part["sample_sigma_err"].as_f64().unwrap();
        let pull = (own - sigma[k]) / own_err.hypot(error[k]);
        eprintln!(
            "quota @{k}: {written} records for a quota of {q} ({exact:.2}), its pass \
             {own:.4} ± {own_err:.4} pb against {:.4} ± {:.4} (pull {pull:+.2})",
            sigma[k], error[k]
        );
        assert!(pull.abs() < SAMPLE_PULL_MAX, "@{k}: pull {pull:+.2}");
    }
    assert_eq!(quotas, nevents as u64);
    let records = vibegraph::lhef::emit::sample_records_in(&quota_text);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].strategy, "quota");
    assert_eq!(result["duplicates"].as_u64(), Some(records[0].duplicates));
    let marked = file
        .events
        .iter()
        .filter(|e| {
            e.trailer
                .first()
                .is_some_and(|l| l.starts_with(vibegraph::lhef::emit::COPY_MARKER))
        })
        .count() as u64;
    assert_eq!(marked, records[0].duplicates, "every copy is marked");

    // The quota file does not depend on the thread count, and two shards of the
    // one grid (another seed each), concatenated as a merge does it, the second
    // file's header and `<init>` stripped, parse at one weight and keep each
    // shard's record.
    let quota_at = |seed: &str, threads: &str, name: &str| -> String {
        let path = dir.join(name);
        let run = common::vibegraph_ambient()
            .arg("generate")
            .arg(&artifact_path)
            .pdf_data_path(pdf_dir())
            .args(["--seed", seed, "--nevents", "1000", "-j", threads])
            .arg("-o")
            .arg(&path)
            .output()
            .expect("spawn vibegraph");
        assert!(run.status.success(), "{}", common::stderr_of(&run));
        std::fs::read_to_string(&path).unwrap()
    };
    let one = quota_at("41", "1", "quota-j1.lhe");
    let three = quota_at("41", "3", "quota-j3.lhe");
    assert!(one == three, "-j 1 and -j 3 wrote different quota files");
    let other = quota_at("42", "3", "quota-shard.lhe");
    let head = one.rfind("</LesHouchesEvents>").unwrap();
    let joined = format!(
        "{}{}",
        &one[..head],
        &other[other.find("<event>").unwrap()..]
    );
    let merged = LheFile::parse(&joined).expect("concatenated shards parse");
    let shards = vibegraph::lhef::emit::sample_records_in(&joined);
    assert_eq!(shards.len(), 2, "each shard keeps its record");
    assert_eq!(
        merged.events.len() as u64,
        shards[0].written + shards[1].written
    );
    let w = merged.events[0].weight;
    assert!(
        merged.events.iter().all(|e| e.weight == w),
        "shards carry one weight"
    );
}

/// `--strategy unit` on a sum whose parts differ by more than an order of
/// magnitude: `p p > e+ e-` and `p p > e+ e- j` at `ptj = 80`, about 667 and
/// 25 pb. Every part's share of a unit-weight file is the sample's own, so the
/// small part's share is where a bias in drawing the parts against one summed
/// maximum would show: over five seeds its combined share of the written
/// records must agree with its integration's share of σ, and the sample's own
/// cross section with the integration, each within four standard errors. The
/// seeds' shares are also read for their spread: a combination of five seeds is
/// evidence only if they agree with each other.
///
/// What this cannot see: a bias below the combined share's error (about 3% of
/// the small part's share), and anything `buffer` writes, which pins each part
/// to its integration instead.
#[test]
fn a_unit_weight_sum_takes_a_small_part_at_its_integrated_share() {
    if !banked_present() {
        vibegraph::validation::require(
            "a_unit_weight_sum_takes_a_small_part_at_its_integrated_share",
            "the banked MadGraph run and the fetched PDF set",
            RUN,
        );
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let proc_card = dir.join("proc_card.dat");
    std::fs::write(
        &proc_card,
        "import model sm\ngenerate p p > e+ e- @0\nadd process p p > e+ e- j @1\n",
    )
    .unwrap();
    let banked = std::fs::read_to_string(run_dir().join("Cards/run_card.dat")).unwrap();
    let card: String = banked
        .lines()
        .map(|l| {
            match l
                .split('=')
                .nth(1)
                .map(|r| r.split('!').next().unwrap_or("").trim())
            {
                Some("ptj") => "  80.0 = ptj".to_string(),
                Some("use_syst") => "  False = use_syst".to_string(),
                _ => l.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let run_card = dir.join("run_card.dat");
    std::fs::write(&run_card, card).unwrap();
    let out = dir.join("out");
    let integrate = common::vibegraph_ambient()
        .arg("integrate")
        .arg(&proc_card)
        .arg("--run-card")
        .arg(&run_card)
        .arg("--out")
        .arg(&out)
        .pdf_data_path(pdf_dir())
        .args(["--seed", SEED])
        .output()
        .expect("spawn vibegraph");
    assert!(
        integrate.status.success(),
        "integrate failed:\n{}",
        common::stderr_of(&integrate)
    );
    let artifact = IntegrateArtifact::read_from_path(&out.join("grid.bin.zst")).expect("reload");
    let parts: Vec<f64> = artifact.multiplicities.iter().map(|p| p.sigma_pb).collect();
    assert_eq!(parts.len(), 2);
    assert!(
        parts[0] > 10.0 * parts[1],
        "the parts are meant to differ tenfold: {parts:?}"
    );
    let expected = parts[1] / artifact.sigma_pb;

    let nevents = 5_000usize;
    let (mut small, mut total) = (0usize, 0usize);
    let mut shares = Vec::new();
    let mut sigmas = Vec::new();
    for seed in 1..=5u64 {
        let lhe = dir.join(format!("unit-{seed}.lhe"));
        let generate = common::vibegraph_ambient()
            .arg("generate")
            .arg(out.join("grid.bin.zst"))
            .pdf_data_path(pdf_dir())
            .args([
                "--seed",
                &seed.to_string(),
                "--nevents",
                &nevents.to_string(),
            ])
            .args(["--strategy", "unit", "--output-ldjson"])
            .arg("-o")
            .arg(&lhe)
            .output()
            .expect("spawn vibegraph");
        assert!(
            generate.status.success(),
            "generate failed:\n{}",
            common::stderr_of(&generate)
        );
        let result: serde_json::Value = serde_json::from_str(
            common::stdout_of(&generate)
                .lines()
                .last()
                .unwrap_or_default(),
        )
        .expect("the result object is the last line");
        let file = LheFile::parse(&std::fs::read_to_string(&lhe).unwrap()).expect("parses");
        let n = file.events.len();
        let k = file.events.iter().filter(|e| e.process_id == 1).count();
        small += k;
        total += n;
        shares.push(k as f64 / n as f64);
        sigmas.push((
            result["sample_sigma"].as_f64().unwrap(),
            result["sample_sigma_err"].as_f64().unwrap(),
        ));
    }
    let f = small as f64 / total as f64;
    let sd = (expected * (1.0 - expected) / total as f64).sqrt();
    let pull = (f - expected) / sd;
    // Each seed's share against the expected one, on its own binomial error:
    // five seeds that disagree with each other are no combination.
    let chi2: f64 = shares
        .iter()
        .map(|s| (s - expected).powi(2) / (expected * (1.0 - expected) / nevents as f64))
        .sum();
    eprintln!(
        "@1: {small} of {total} records, share {f:.5} against the integration's {expected:.5} \
         (sd {sd:.5}, pull {pull:+.2}); per seed {shares:?}, chi2 {chi2:.2} over 5"
    );
    assert!(pull.abs() < 4.0, "@1's share pull {pull:+.2}");
    assert!(
        chi2 < 20.5,
        "the seeds' shares disagree: chi2 {chi2:.2} over 5 (p < 0.001)"
    );
    let mean = sigmas.iter().map(|s| s.0).sum::<f64>() / 5.0;
    let err = (sigmas.iter().map(|s| s.1 * s.1).sum::<f64>()).sqrt() / 5.0;
    let sigma_pull = (mean - artifact.sigma_pb) / err.hypot(artifact.sigma_err_pb);
    eprintln!(
        "sample sigma over five seeds {mean:.3} ± {err:.3} pb against {:.3} ± {:.3} (pull \
         {sigma_pull:+.2})",
        artifact.sigma_pb, artifact.sigma_err_pb
    );
    assert!(sigma_pull.abs() < 4.0, "sample sigma pull {sigma_pull:+.2}");

    // The quota default on the same sum, five seeds, against buffer on the same
    // five seeds. Quota pins each part's count, so its share carries no
    // statistic; what does is each part's own pass, whose estimate of the
    // part's cross section must agree with the integration (the seeds combined
    // by unweighted mean, their scatter read as a chi-squared) and with what
    // buffer's single pass puts in the same part. Each quota file's small part
    // also holds its quota, the floor or ceiling of its integrated share.
    let errors: Vec<f64> = artifact
        .multiplicities
        .iter()
        .map(|p| p.sigma_err_pb)
        .collect();
    let mut quota_own = vec![Vec::new(); 2];
    let mut buffer_own = vec![Vec::new(); 2];
    for seed in 1..=5u64 {
        for strategy in ["quota", "buffer"] {
            let lhe = dir.join(format!("{strategy}-{seed}.lhe"));
            let generate = common::vibegraph_ambient()
                .arg("generate")
                .arg(out.join("grid.bin.zst"))
                .pdf_data_path(pdf_dir())
                .args([
                    "--seed",
                    &seed.to_string(),
                    "--nevents",
                    &nevents.to_string(),
                ])
                .args(["--strategy", strategy, "--output-ldjson"])
                .arg("-o")
                .arg(&lhe)
                .output()
                .expect("spawn vibegraph");
            assert!(
                generate.status.success(),
                "generate --strategy {strategy} failed:\n{}",
                common::stderr_of(&generate)
            );
            let text = std::fs::read_to_string(&lhe).unwrap();
            if strategy == "quota" {
                let result: serde_json::Value = serde_json::from_str(
                    common::stdout_of(&generate)
                        .lines()
                        .last()
                        .unwrap_or_default(),
                )
                .expect("the result object is the last line");
                for (k, part) in result["parts"].as_array().unwrap().iter().enumerate() {
                    let q = part["quota"].as_u64().unwrap() as f64;
                    let exact = nevents as f64 * parts[k] / artifact.sigma_pb;
                    assert!(
                        q == exact.floor() || q == exact.ceil(),
                        "seed {seed} @{k}: quota {q} for {exact}"
                    );
                    quota_own[k].push((
                        part["sample_sigma"].as_f64().unwrap(),
                        part["sample_sigma_err"].as_f64().unwrap(),
                    ));
                }
            } else {
                for line in text.lines() {
                    let Some(rest) = line.strip_prefix("part ") else {
                        continue;
                    };
                    let Some((k, rest)) = rest.split_once(':') else {
                        continue;
                    };
                    let Some(estimate) = rest.split("normalisation ").nth(1) else {
                        continue;
                    };
                    let words: Vec<&str> = estimate.split_whitespace().collect();
                    let value: f64 = words[0].parse().unwrap();
                    let err: f64 = words[2].trim_end_matches(',').parse().unwrap();
                    buffer_own[k.parse::<usize>().unwrap()].push((value, err));
                }
            }
        }
    }
    for k in 0..2 {
        assert_eq!(quota_own[k].len(), 5);
        assert_eq!(buffer_own[k].len(), 5, "buffer's header names part {k}");
        let combine = |v: &[(f64, f64)]| {
            let mean = v.iter().map(|s| s.0).sum::<f64>() / v.len() as f64;
            let err = v.iter().map(|s| s.1 * s.1).sum::<f64>().sqrt() / v.len() as f64;
            (mean, err)
        };
        let (q, q_err) = combine(&quota_own[k]);
        let (b, b_err) = combine(&buffer_own[k]);
        let pull = (q - parts[k]) / q_err.hypot(errors[k]);
        let against_buffer = (q - b) / q_err.hypot(b_err);
        let chi2: f64 = quota_own[k]
            .iter()
            .map(|(s, e)| ((s - parts[k]) / e.hypot(errors[k])).powi(2))
            .sum();
        eprintln!(
            "quota @{k}: its pass over five seeds {q:.4} ± {q_err:.4} pb against the \
             integration's {:.4} ± {:.4} (pull {pull:+.2}, seeds chi2 {chi2:.2} over 5) and \
             buffer's {b:.4} ± {b_err:.4} (pull {against_buffer:+.2}); per seed {:?}",
            parts[k],
            errors[k],
            quota_own[k].iter().map(|s| s.0).collect::<Vec<_>>()
        );
        assert!(pull.abs() < 4.0, "@{k}: quota pass pull {pull:+.2}");
        assert!(
            against_buffer.abs() < 4.0,
            "@{k}: quota against buffer {against_buffer:+.2}"
        );
        assert!(
            chi2 < 20.5,
            "@{k}: the seeds disagree, chi2 {chi2:.2} over 5"
        );
    }
}

/// The matched single-multiplicity card M0 banked its MLM reference with
/// (`ickkw = 1`, `xqcut = 20`), committed beside its MadGraph script.
fn matched_card() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph/pp_to_llj_mlm_run_card.dat")
}

/// The collider energy `√stot` as the record prints it.
const ETOT_PRINTED: &str = "13000.00000";

/// A sample through the binary: `vibegraph integrate` of the process card text
/// `proc_card` under `run_card` off a small fixed budget, then `vibegraph
/// generate` of `nevents` events at the same seed. The budget buys a sample to
/// read, not a cross section.
fn integrate_and_generate(
    proc_card: &str,
    run_card: &Path,
    (neval, niter): (&str, &str),
    nevents: usize,
) -> (tempfile::TempDir, LheFile, String) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let card = dir.join("proc_card.dat");
    std::fs::write(&card, proc_card).unwrap();
    let out = dir.join("out");
    let integrate = common::vibegraph_ambient()
        .arg("integrate")
        .arg(&card)
        .arg("--run-card")
        .arg(run_card)
        .arg("--out")
        .arg(&out)
        .pdf_data_path(pdf_dir())
        .args(["--fixed-budget", "--neval", neval, "--niter", niter])
        .args(["--seed", SEED])
        .output()
        .expect("spawn vibegraph");
    assert!(
        integrate.status.success(),
        "integrate failed:\n{}",
        common::stderr_of(&integrate)
    );
    let lhe = dir.join("events.lhe");
    let generate = common::vibegraph_ambient()
        .arg("generate")
        .arg(out.join("grid.bin.zst"))
        .pdf_data_path(pdf_dir())
        .args(["--seed", SEED, "--nevents", &nevents.to_string()])
        .arg("-o")
        .arg(&lhe)
        .arg("--force")
        .output()
        .expect("spawn vibegraph");
    assert!(
        generate.status.success(),
        "generate failed:\n{}",
        common::stderr_of(&generate)
    );
    let text = std::fs::read_to_string(&lhe).unwrap();
    let file = LheFile::parse(&text).expect("our file parses");
    (tmp, file, text)
}

/// One matched `p p > e+ e- j` sample, shared by the record checks below.
fn matched_sample() -> &'static (tempfile::TempDir, LheFile, String) {
    static ONCE: OnceLock<(tempfile::TempDir, LheFile, String)> = OnceLock::new();
    ONCE.get_or_init(|| {
        integrate_and_generate(
            "import model sm\ngenerate p p > e+ e- j\n",
            &matched_card(),
            ("20000", "4"),
            3000,
        )
    })
}

/// `pt_clust_N="v"` of an event's `<scales>` line, `None` without one.
fn pt_clust(event: &LheEvent) -> Option<Vec<(usize, String)>> {
    let lines: Vec<&String> = event
        .trailer
        .iter()
        .filter(|l| l.trim_start().starts_with("<scales"))
        .collect();
    let [line] = lines.as_slice() else {
        return None;
    };
    let mut out = Vec::new();
    for chunk in line.split("pt_clust_").skip(1) {
        let (key, rest) = chunk.split_once("=\"")?;
        let (value, _) = rest.split_once('"')?;
        out.push((key.parse().ok()?, value.to_string()));
    }
    Some(out)
}

/// The `value = name` pairs of the header's `<MGRunCard>`, read as Pythia's
/// `MadgraphPar` reads them (a line holding `#` is skipped).
fn mg_run_card_fields(text: &str) -> Option<BTreeMap<String, String>> {
    let start = text.find("<MGRunCard>")?;
    let end = text[start..].find("</MGRunCard>")? + start;
    let init = text.find("<init>")?;
    if end > init {
        return None;
    }
    let mut out = BTreeMap::new();
    for line in text[start..end].lines() {
        if line.contains('#') {
            continue;
        }
        if let Some((value, name)) = line.split_once('=') {
            let name = name.split('!').next().unwrap_or("").trim();
            if !name.is_empty() {
                out.insert(name.to_string(), value.trim().to_string());
            }
        }
    }
    Some(out)
}

/// A matched sample carries what a shower's MLM matching reads, in MadEvent's
/// layout:
///
/// * an `<MGRunCard>` in the header whose `ickkw`, `xqcut`, `maxjetflavor`
///   and `alpsfact` are the card's, which is what Pythia's
///   `JetMatching:setMad` reads;
/// * one `<scales>` line per event with a `pt_clust_N` for exactly the
///   outgoing lines, keyed by their positions (which the status-2 lines
///   shift): the leptons at the collider energy, a jet either there or at a
///   clustering scale no lower than `xqcut`;
/// * the Z as a status-2 line where the clustering found it on its
///   Breit–Wigner: descending from both beams, carrying no colour and an
///   unselected helicity, its mass the leptons' virtuality within
///   `bwcutoff = 15` widths of the pole, and the two leptons, and nothing
///   else, naming it as their mother.
///
/// The field values are MadEvent's rule; `validate_mlm_dumps` compares them
/// against MadEvent's own events one by one. What this adds is the writer:
/// that the fields reach the file, at the right positions.
#[test]
fn a_matched_sample_carries_the_shower_record() {
    if !pdf_dir().join(PDF_SET).is_dir() {
        vibegraph::validation::require(
            "a_matched_sample_carries_the_shower_record",
            "the fetched PDF set",
            PDF_SET,
        );
    }
    let (_, file, text) = matched_sample();
    let card = mg_run_card_fields(text).expect("an <MGRunCard> inside <header>");
    for (name, want) in [
        ("ickkw", 1.0),
        ("xqcut", 20.0),
        ("maxjetflavor", 4.0),
        ("alpsfact", 1.0),
        ("ptj", 20.0),
    ] {
        let got: f64 = card
            .get(name)
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| panic!("<MGRunCard> has no numeric {name}"));
        assert_eq!(got, want, "<MGRunCard> {name}");
    }

    let (mut resonant, mut jets_at_etot) = (0usize, 0usize);
    for (i, event) in file.events.iter().enumerate() {
        let printed = pt_clust(event).unwrap_or_else(|| panic!("event {i}: one <scales> line"));
        let outgoing: Vec<usize> = (0..event.particles.len())
            .filter(|&k| event.particles[k].status == STATUS_OUTGOING)
            .collect();
        let keys: Vec<usize> = printed.iter().map(|(k, _)| *k).collect();
        let positions: Vec<usize> = outgoing.iter().map(|k| k + 1).collect();
        assert_eq!(
            keys, positions,
            "event {i}: pt_clust_N names the outgoing lines"
        );
        for ((_, value), &k) in printed.iter().zip(&outgoing) {
            if event.particles[k].pdg.abs() == 11 {
                assert_eq!(value, ETOT_PRINTED, "event {i}: a lepton's pt_clust");
            } else if value == ETOT_PRINTED {
                jets_at_etot += 1;
            } else {
                let v: f64 = value.parse().expect("a number");
                assert!(
                    v >= 20.0 - 1e-5,
                    "event {i}: a jet's pt_clust {v} below xqcut"
                );
            }
        }
        let intermediates: Vec<usize> = (0..event.particles.len())
            .filter(|&k| event.particles[k].status == 2)
            .collect();
        assert!(
            intermediates.len() <= 1,
            "event {i}: more than one resonance"
        );
        assert_eq!(
            event.particles.len(),
            N_EXT + intermediates.len(),
            "event {i}: NUP"
        );
        for &k in &intermediates {
            resonant += 1;
            let z = &event.particles[k];
            assert_eq!(z.pdg, 23, "event {i}: the resonance");
            assert_eq!(z.mothers, [1, 2], "event {i}: the Z's mothers");
            assert_eq!(z.color, [0, 0], "event {i}: the Z's colour");
            assert_eq!(z.spin, 9.0, "event {i}: the Z's helicity");
            let daughters: Vec<usize> = (0..event.particles.len())
                .filter(|&d| event.particles[d].mothers == [(k + 1) as i32; 2])
                .collect();
            let mut codes: Vec<i32> = daughters.iter().map(|&d| event.particles[d].pdg).collect();
            codes.sort_unstable();
            assert_eq!(codes, [-11, 11], "event {i}: the Z's daughters");
            let mut p = [0.0f64; 4];
            for &d in &daughters {
                for (acc, x) in p.iter_mut().zip(event.particles[d].momentum) {
                    *acc += x;
                }
            }
            let m = (p[0] * p[0] - p[1] * p[1] - p[2] * p[2] - p[3] * p[3]).sqrt();
            // The daughters are read back at the record's eleven significant
            // digits, each component good to 5e-11 of itself, so the mass rebuilt
            // from them is good to about `1e-10 (E/m)²` of itself: a boosted Z
            // loses that much to the cancellation in `E² − p²`.
            let printed = 1e-9 + 1e-10 * (p[0] / m).powi(2);
            assert!(
                (z.mass / m - 1.0).abs() < printed,
                "event {i}: the Z's mass {} against its daughters' {m} (E/m = {:.1})",
                z.mass,
                p[0] / m
            );
            assert!(
                (m - SCALE).abs() < 15.0 * 2.5,
                "event {i}: a Z off its window at {m}"
            );
        }
        for (k, particle) in event.particles.iter().enumerate() {
            if particle.status == STATUS_OUTGOING && particle.pdg.abs() != 11 {
                assert_eq!(particle.mothers, [1, 2], "event {i}: line {k}'s mothers");
            }
        }
    }
    eprintln!(
        "{} events: {resonant} list the Z, {jets_at_etot} put the jet at the collider energy",
        file.events.len()
    );
    assert!(
        resonant > file.events.len() / 2,
        "the Z is almost always written"
    );
    assert!(jets_at_etot > 0, "no jet came from a non-jet vertex");
}

/// Every matched event carries its `<mgrwt>` record under `use_syst = T`
/// with `systematics_program = none`, and no weights. Against the event's own
/// lines, at the record's printed digits: each beam's chain starts at its
/// incoming parton with that parton's `E/ebeam`; the QCD power is the
/// process's one (every `p p > e+ e- j` diagram has one strong coupling);
/// `<rscale>` is that power less the emission scales, and `αs` at its scale is
/// `AQCDUP`; every emission scale is above the 2 GeV `rewgt` kills below. The
/// header carries the run card the systematics module reads.
#[test]
fn a_matched_sample_carries_its_mgrwt_record() {
    use vibegraph::systematics::record::LoRecord;
    if !pdf_dir().join(PDF_SET).is_dir() {
        vibegraph::validation::require(
            "a_matched_sample_carries_its_mgrwt_record",
            "the fetched PDF set",
            PDF_SET,
        );
    }
    let (_, file, text) = matched_sample();
    let card = mg_run_card_fields(text).expect("an <MGRunCard> inside <header>");
    assert_eq!(card.get("use_syst").map(String::as_str), Some("True"));
    assert!(!text.contains("<initrwgt>") && !text.contains("<rwgt>"));
    let set = PdfSet::load(&pdf_dir().join(PDF_SET), PDF_SET).unwrap();
    let alphas = vibegraph::pdf::alphas::GridAlphaS::from_info(&set.info.alpha_s).unwrap();
    let ebeam = 6500.0;
    let (mut emitting, mut long_chains, mut flipped) = (0usize, 0usize, 0usize);
    for (n, event) in file.events.iter().enumerate() {
        let record = LoRecord::parse(&event.trailer)
            .expect("the record parses")
            .unwrap_or_else(|| panic!("event {n} carries no <mgrwt>"));
        assert_eq!(record.n_qcd, 1, "event {n}: the QCD power");
        assert!(record.emission_scales.len() <= 1, "event {n}");
        assert!(
            record.emission_scales.iter().all(|&q| q > 2.0),
            "event {n}: an emission scale at or below 2 GeV"
        );
        for (b, incoming) in event.particles[..2].iter().enumerate() {
            let chain = &record.beams[b].entries;
            let (pdg, x, _) = chain[0];
            assert_eq!(pdg, i64::from(incoming.pdg), "event {n} beam {}", b + 1);
            let from_line = incoming.momentum[0] / ebeam;
            assert!(
                (x / from_line - 1.0).abs() < 6e-8,
                "event {n} beam {}: x {x} against E/ebeam {from_line}",
                b + 1
            );
            long_chains += usize::from(chain.len() > 1);
        }
        let alpha = alphas.eval(record.mu_r);
        assert!(
            ((alpha - event.alpha_qcd) / alpha).abs() < 1e-7,
            "event {n}: alpha_s(muR) {alpha} against AQCDUP {}",
            event.alpha_qcd
        );
        emitting += usize::from(!record.emission_scales.is_empty());
        flipped += usize::from(record.beam_order == [2, 1]);
    }
    eprintln!(
        "{} matched events: {emitting} with an emission scale, {long_chains} chains longer \
         than one, {flipped} written beam 2 first",
        file.events.len()
    );
    assert!(emitting > 0 && long_chains > 0 && flipped > 0);
}

/// What the population-share comparison of the `ttx` MLM row reads from one
/// event.
struct PopulationEvent {
    weight: f64,
    jet: Option<i32>,
    initial: &'static str,
    emitting: bool,
    long_chains: [bool; 2],
}

/// The events of a `pp_to_ttx_0j1j_mlm` sample as [`PopulationEvent`]s, each
/// checked on the way for a status-2 line, an `IDPRUP` that disagrees with its
/// multiplicity, a `qg` initial state at `@0`, and a missing `<mgrwt>`.
fn population_events(file: &LheFile, side: &str) -> Vec<PopulationEvent> {
    use vibegraph::systematics::record::LoRecord;
    file.events
        .iter()
        .enumerate()
        .map(|(n, event)| {
            assert!(
                event.particles.iter().all(|p| p.status != 2),
                "{side} event {n}: a status-2 line"
            );
            let jets: Vec<i32> = event
                .particles
                .iter()
                .filter(|p| p.status == STATUS_OUTGOING && p.pdg.abs() != 6)
                .map(|p| p.pdg)
                .collect();
            let jet = match jets.as_slice() {
                [] => None,
                [j] => Some(*j),
                _ => panic!("{side} event {n}: outgoing partons {jets:?}"),
            };
            assert_eq!(
                event.process_id,
                i32::from(jet.is_some()),
                "{side} event {n}: IDPRUP against the multiplicity"
            );
            let [a, b] = [event.particles[0].pdg, event.particles[1].pdg];
            let initial = match (a == 21, b == 21) {
                (true, true) => "gg",
                (true, false) | (false, true) => "qg",
                (false, false) if a == -b => "qq~",
                _ => panic!("{side} event {n}: initial state {a} {b}"),
            };
            assert!(
                jet.is_some() || initial != "qg",
                "{side} event {n}: a qg initial state at @0"
            );
            let record = LoRecord::parse(&event.trailer)
                .expect("the record parses")
                .unwrap_or_else(|| panic!("{side} event {n} carries no <mgrwt>"));
            PopulationEvent {
                weight: event.weight,
                jet,
                initial,
                emitting: !record.emission_scales.is_empty(),
                long_chains: [0, 1].map(|b| record.beams[b].entries.len() > 1),
            }
        })
        .collect()
}

/// A weighted share over the events `among` keeps, each counted once per entry
/// of `units`: the share, its variance, the number of terms and the number of
/// selected ones.
fn weighted_share(
    events: &[PopulationEvent],
    among: &dyn Fn(&PopulationEvent) -> bool,
    units: &dyn Fn(&PopulationEvent) -> Vec<bool>,
) -> (f64, f64, usize, usize) {
    let terms: Vec<(f64, bool)> = events
        .iter()
        .filter(|e| among(e))
        .flat_map(|e| units(e).into_iter().map(move |hit| (e.weight, hit)))
        .collect();
    let total: f64 = terms.iter().map(|(w, _)| w).sum();
    let p = terms
        .iter()
        .filter(|(_, h)| *h)
        .map(|(w, _)| w)
        .sum::<f64>()
        / total;
    let var = terms
        .iter()
        .map(|(w, h)| (w * (f64::from(u8::from(*h)) - p)).powi(2))
        .sum::<f64>()
        / (total * total);
    (
        p,
        var,
        terms.len(),
        terms.iter().filter(|(_, h)| *h).count(),
    )
}

/// The `ttx` MLM row's run card, committed beside its MadGraph script.
fn ttx_mlm_run_card() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/madgraph/pp_to_ttx_0j1j_mlm_run_card.dat")
}

/// `p p > t t~ j` with a quark-only `j`, matched under the `ttx` MLM row's
/// card: a QCD matrix element does not see quark flavour, so one flavour group
/// joins `g u > t t~ u` with `g d > t t~ d`, and generate names each member's own
/// flavour on the group's `s`-channel quark line before it draws an event. The
/// sample labels up- and down-type quarks alike and lists no status-2 line, since
/// none of the process's timelike lines has a width.
///
/// It cannot see how often each subprocess is drawn: the budget buys a sample,
/// not a split.
#[test]
fn a_quark_jet_top_pair_is_generated_across_a_mixed_flavour_group() {
    if !pdf_dir().join(PDF_SET).is_dir() {
        vibegraph::validation::require(
            "a_quark_jet_top_pair_is_generated_across_a_mixed_flavour_group",
            "the fetched PDF set",
            PDF_SET,
        );
    }
    let (_tmp, file, _) = integrate_and_generate(
        "import model sm\n\
         define p = g u c d s u~ c~ d~ s~\n\
         define j = u c d s u~ c~ d~ s~\n\
         generate p p > t t~ j\n",
        &ttx_mlm_run_card(),
        ("20000", "3"),
        1000,
    );
    assert_eq!(file.events.len(), 1000);
    let mut quarks = BTreeSet::new();
    for (i, event) in file.events.iter().enumerate() {
        assert!(
            event.particles.iter().all(|p| p.status != 2),
            "event {i}: a status-2 line"
        );
        let jets: Vec<i32> = event
            .particles
            .iter()
            .filter(|p| p.status == STATUS_OUTGOING && p.pdg.abs() <= 4)
            .map(|p| p.pdg)
            .collect();
        let [quark] = jets.as_slice() else {
            panic!("event {i}: outgoing light quarks {jets:?}");
        };
        quarks.insert(*quark);
    }
    eprintln!("outgoing quarks labelled: {quarks:?}");
    for q in [1, 2, -1, -2] {
        assert!(quarks.contains(&q), "no event labelled with quark {q}");
    }
}

/// A matched sample generated with MadGraph's default request and
/// `--alps=0.5,1,2` (the arguments MadGraph's own card writes for a merged
/// process): every weight re-evaluated from the written record and particles
/// is within one unit of the eighth digit of what was written, and the two
/// `--alps`-only weights equal `XWGTUP` on every event whose record gives
/// them nothing to vary (no emission scale, no chain longer than one entry),
/// and move on events that have one.
#[test]
fn matched_systematics_weights_round_trip_and_alps_moves_only_emitting_events() {
    use vibegraph::systematics::record::{LoRecord, RecordKinematics};
    use vibegraph::systematics::request::{DynScale, VariationRequest};
    if !pdf_dir().join(PDF_SET).is_dir() {
        vibegraph::validation::require(
            "matched_systematics_weights_round_trip_and_alps_moves_only_emitting_events",
            "the fetched PDF set",
            PDF_SET,
        );
    }
    let (tmp, _, _) = matched_sample();
    let arguments = "--mur=0.5,1,2 --muf=0.5,1,2 --pdf=errorset --alps=0.5,1,2";
    let lhe = tmp.path().join("systematics.lhe");
    let generate = common::vibegraph_ambient()
        .arg("generate")
        .arg(tmp.path().join("out/grid.bin.zst"))
        .pdf_data_path(pdf_dir())
        .args(["--seed", SEED, "--nevents", "400"])
        .args(["--systematics", arguments])
        .arg("-o")
        .arg(&lhe)
        .arg("--force")
        .output()
        .expect("spawn vibegraph");
    assert!(
        generate.status.success(),
        "generate failed:\n{}",
        common::stderr_of(&generate)
    );
    let file = LheFile::parse(&std::fs::read_to_string(&lhe).unwrap()).expect("parses");
    let request = VariationRequest::from_command_line(arguments).unwrap();
    let writer = systematics_writer(&request);
    assert_eq!(writer.ids().len(), 147);
    let variations = writer.variations();
    let nominal_pdf = variations[0].pdf as *const _ as *const ();
    // Weight `k` is variation `k + 1`.
    let alps_only: Vec<usize> = (0..writer.ids().len())
        .filter(|&k| {
            let v = &variations[k + 1];
            v.alps != 1.0
                && v.mur == 1.0
                && v.muf == 1.0
                && v.dyn_scale == DynScale::Nominal
                && std::ptr::eq(v.pdf as *const _ as *const (), nominal_pdf)
        })
        .collect();
    assert_eq!(alps_only.len(), 2, "--alps=0.5 and --alps=2 alone");
    let (mut weights, mut exact, mut moved, mut emitting) = (0usize, 0usize, 0usize, 0usize);
    for (n, event) in file.events.iter().enumerate() {
        let record = LoRecord::parse(&event.trailer)
            .expect("the record parses")
            .unwrap_or_else(|| panic!("event {n} carries no <mgrwt>"));
        let written: Vec<String> = written_weights(event)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        assert_eq!(written.len(), writer.ids().len(), "event {n}");
        let again = writer
            .weights(&record, &RecordKinematics::of(event), event.weight)
            .expect("the weights evaluate");
        for (w, text) in again.iter().zip(&written) {
            let ours = vibegraph::systematics::format::wgt_text(*w);
            assert!(
                units_apart(&ours, text) <= 1.0,
                "event {n}: {ours} written as {text}"
            );
            weights += 1;
            exact += usize::from(ours == *text);
        }
        let something =
            !record.emission_scales.is_empty() || record.beams.iter().any(|c| c.entries.len() > 1);
        emitting += usize::from(something);
        let nominal = vibegraph::systematics::format::wgt_text(event.weight);
        for &k in &alps_only {
            if something {
                moved += usize::from(written[k] != nominal);
            } else {
                assert_eq!(
                    written[k],
                    nominal,
                    "event {n}: --alps weight {} moved",
                    k + 1
                );
            }
        }
    }
    eprintln!(
        "matched round trip: {} events, {weights} weights, {exact} exact ({:.4}%); --alps moved \
         {moved} weights on the {emitting} events with an emission scale or a longer chain",
        file.events.len(),
        100.0 * exact as f64 / weights as f64
    );
    assert!(emitting > 0 && emitting < file.events.len());
    assert!(moved > 0, "--alps moved no weight");
}

/// The matched sample's record against MadEvent's banked `pp_to_llj_mlm` run,
/// as population fractions (the events are different events, so this is the
/// record read as a distribution): the share of events listing the Z, the
/// share whose jet sits at the collider energy (a jet no jet vertex reaches),
/// and from `<mgrwt>` the share of events with an emission scale and of beams
/// whose density chain is longer than one entry. Each is a two-sample binomial
/// comparison, required within five standard deviations of the pooled
/// estimate.
#[test]
#[ignore = "oracle layer: M0's matched MadEvent runs are outside the reference bundle; `pixi run validate-mlm-samples` runs this against them"]
fn matched_sample_record_fractions_against_madevent() {
    use std::cell::Cell;
    use vibegraph::systematics::record::LoRecord;
    let (_, ours, _) = matched_sample();
    let (emitting, long_chains) = (Cell::new(0usize), Cell::new(0usize));
    let path = output_dir().join("pp_to_llj_mlm/Events/run_01/unweighted_events.lhe.gz");
    let out = Command::new("gzip")
        .args(["-dc", path.to_str().unwrap()])
        .output()
        .expect("gzip -dc");
    assert!(out.status.success(), "gzip failed on {}", path.display());
    let theirs = LheFile::parse(&String::from_utf8(out.stdout).unwrap()).expect("parses");
    let fractions = |file: &LheFile| -> (usize, usize, usize) {
        let mut z = 0;
        let mut etot = 0;
        for event in &file.events {
            let record = LoRecord::parse(&event.trailer)
                .expect("the record parses")
                .expect("every event carries <mgrwt>");
            emitting.set(emitting.get() + usize::from(!record.emission_scales.is_empty()));
            long_chains.set(
                long_chains.get() + record.beams.iter().filter(|c| c.entries.len() > 1).count(),
            );
            if event.particles.iter().any(|p| p.status == 2) {
                z += 1;
            }
            let printed = pt_clust(event).expect("a <scales> line");
            let outgoing = event
                .particles
                .iter()
                .enumerate()
                .filter(|(_, p)| p.status == STATUS_OUTGOING);
            if printed
                .iter()
                .zip(outgoing)
                .any(|((_, v), (_, p))| p.pdg.abs() != 11 && v == ETOT_PRINTED)
            {
                etot += 1;
            }
        }
        (z, etot, file.events.len())
    };
    let (z1, e1, n1) = fractions(ours);
    let (m1, c1) = (emitting.replace(0), long_chains.replace(0));
    let (z2, e2, n2) = fractions(&theirs);
    let (m2, c2) = (emitting.replace(0), long_chains.replace(0));
    let pull = |a: usize, b: usize| {
        let (p1, p2) = (a as f64 / n1 as f64, b as f64 / n2 as f64);
        let pooled = (a + b) as f64 / (n1 + n2) as f64;
        let sd = (pooled * (1.0 - pooled) * (1.0 / n1 as f64 + 1.0 / n2 as f64)).sqrt();
        (p1, p2, (p1 - p2) / sd)
    };
    let (zo, zt, zp) = pull(z1, z2);
    let (eo, et, ep) = pull(e1, e2);
    eprintln!(
        "events listing the Z: vibegraph {zo:.4} ({z1}/{n1}), MadEvent {zt:.4} ({z2}/{n2}), \
         pull {zp:+.2}"
    );
    eprintln!(
        "events with the jet at the collider energy: vibegraph {eo:.4} ({e1}/{n1}), MadEvent \
         {et:.4} ({e2}/{n2}), pull {ep:+.2}"
    );
    let (mo, mt, mp) = pull(m1, m2);
    eprintln!(
        "events with an <asrwt> emission scale: vibegraph {mo:.4} ({m1}/{n1}), MadEvent {mt:.4} \
         ({m2}/{n2}), pull {mp:+.2}"
    );
    // Per beam: two chains per event.
    let (p1, p2) = (c1 as f64 / (2 * n1) as f64, c2 as f64 / (2 * n2) as f64);
    let pooled = (c1 + c2) as f64 / (2 * (n1 + n2)) as f64;
    let sd = (pooled * (1.0 - pooled) * (1.0 / (2 * n1) as f64 + 1.0 / (2 * n2) as f64)).sqrt();
    let cp = (p1 - p2) / sd;
    eprintln!(
        "<pdfrwt> chains longer than one entry, per beam: vibegraph {p1:.4} ({c1}/{}), MadEvent \
         {p2:.4} ({c2}/{}), pull {cp:+.2}",
        2 * n1,
        2 * n2
    );
    assert!(zp.abs() < 5.0 && ep.abs() < 5.0 && mp.abs() < 5.0 && cp.abs() < 5.0);
}

/// The `pp_to_ttx_0j1j_mlm` row's own process, `p p > t t~ @0` and
/// `p p > t t~ j @1` with the gluon in `j`, generated under the row's card and
/// read against MadEvent's banked `run_01` as population fractions: the share
/// of `@1` events; among them the gluon-jet share, each light flavour's share
/// and the antiquark share of the quark jets; the gg, qg and qq̄ initial-state
/// shares, overall and per `@N`; and from `<mgrwt>` the share of events with
/// an emission scale and of beams whose density chain is longer than one
/// entry. The two samples are different events, so each share is a
/// two-sample comparison, required within five standard deviations.
///
/// This side's fractions are weighted: generate keeps an event drawn above its
/// channel's maximum at a weight above one, and normalises each `@N` to its
/// own integration, so a count would read the accept/reject pass rather than
/// the distribution. A share's variance is then `Σ w²(1{sel} − p)² / (Σw)²`;
/// MadEvent's weights are equal and it reduces to the binomial `p(1 − p)/n`.
///
/// Neither side lists a status-2 line (the tops are external legs and nothing
/// timelike in the process has a width), and `@0` has no qg initial state;
/// both are asserted exactly on both files. `IDPRUP` names each event's
/// multiplicity on both.
///
/// At 10 000 events against 10 000, five standard deviations resolve a shift
/// of about 3.5 % absolute on a share near one half, 2.4 % on the qg share
/// and 1.2 % on the strange-jet share (about 75 % of it): this pins the
/// labelling and the multiplicity, flavour and record populations against
/// gross error, not percent-level shapes.
#[test]
fn ttx_matched_sample_record_fractions_against_madevent() {
    let banked = output_dir().join("pp_to_ttx_0j1j_mlm/Events/run_01/unweighted_events.lhe.gz");
    if !pdf_dir().join(PDF_SET).is_dir() || !banked.is_file() {
        vibegraph::validation::require(
            "ttx_matched_sample_record_fractions_against_madevent",
            "the fetched PDF set and the banked pp_to_ttx_0j1j_mlm run",
            banked.display(),
        );
    }
    let theirs = {
        use std::io::Read;
        let mut t = String::new();
        flate2::read::GzDecoder::new(std::fs::File::open(&banked).unwrap())
            .read_to_string(&mut t)
            .unwrap();
        LheFile::parse(&t).expect("MadEvent's file parses")
    };
    let (_tmp, ours, _) = integrate_and_generate(
        "import model sm\ngenerate p p > t t~ @0\nadd process p p > t t~ j @1\n",
        &ttx_mlm_run_card(),
        ("20000", "4"),
        10_000,
    );
    assert_eq!(ours.events.len(), 10_000);

    let (ours, theirs) = (
        population_events(&ours, "vibegraph"),
        population_events(&theirs, "MadEvent"),
    );

    let all = |_: &PopulationEvent| true;
    let one_jet = |e: &PopulationEvent| e.jet.is_some();
    let no_jet = |e: &PopulationEvent| e.jet.is_none();
    let quark_jet = |e: &PopulationEvent| e.jet.is_some_and(|j| j != 21);
    type Among<'a> = &'a dyn Fn(&PopulationEvent) -> bool;
    type Unit = Box<dyn Fn(&PopulationEvent) -> Vec<bool>>;
    let mut rows: Vec<(String, Among, Unit)> = vec![
        (
            "@1".into(),
            &all,
            Box::new(|e: &PopulationEvent| vec![e.jet.is_some()]),
        ),
        (
            "@1: a gluon jet".into(),
            &one_jet,
            Box::new(|e: &PopulationEvent| vec![e.jet == Some(21)]),
        ),
    ];
    for q in 1..=4 {
        rows.push((
            format!("@1: a jet of |pdg| {q}"),
            &one_jet,
            Box::new(move |e: &PopulationEvent| vec![e.jet.is_some_and(|j| j.abs() == q)]),
        ));
    }
    rows.push((
        "@1 quark jets: an antiquark".into(),
        &quark_jet,
        Box::new(|e: &PopulationEvent| vec![e.jet.is_some_and(|j| j < 0)]),
    ));
    for (label, among) in [("", &all as Among), ("@0: ", &no_jet), ("@1: ", &one_jet)] {
        for initial in ["gg", "qg", "qq~"] {
            if label == "@0: " && initial == "qg" {
                continue;
            }
            rows.push((
                format!("{label}initial {initial}"),
                among,
                Box::new(move |e: &PopulationEvent| vec![e.initial == initial]),
            ));
        }
    }
    rows.push((
        "an <asrwt> emission scale".into(),
        &all,
        Box::new(|e: &PopulationEvent| vec![e.emitting]),
    ));
    rows.push((
        "@1: an <asrwt> emission scale".into(),
        &one_jet,
        Box::new(|e: &PopulationEvent| vec![e.emitting]),
    ));
    rows.push((
        "a <pdfrwt> chain longer than one, per beam".into(),
        &all,
        Box::new(|e: &PopulationEvent| e.long_chains.to_vec()),
    ));
    let mut worst = 0.0f64;
    for (name, among, units) in &rows {
        let (p1, v1, n1, k1) = weighted_share(&ours, among, units);
        let (p2, v2, n2, k2) = weighted_share(&theirs, among, units);
        let pull = (p1 - p2) / (v1 + v2).sqrt();
        eprintln!(
            "{name}: vibegraph {p1:.4} ({k1}/{n1}), MadEvent {p2:.4} ({k2}/{n2}), pull {pull:+.2}"
        );
        assert!(pull.is_finite(), "{name}: no events to compare");
        worst = worst.max(pull.abs());
    }
    eprintln!("largest |pull| {worst:.2} over {} shares", rows.len());
    assert!(worst < 5.0, "a share is {worst:.2} standard deviations off");
}

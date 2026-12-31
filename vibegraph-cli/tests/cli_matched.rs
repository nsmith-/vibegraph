//! `integrate --matched pythia8` and `generate` on its artifact, through the binary with
//! synthetic parton densities, and the refusals.

mod common;

use std::path::Path;

use ::vibegraph::lhef::parse::LheFile;
use ::vibegraph::lhef::record::LheEvent;
use common::{stderr_of, stdout_of, synthetic_pdf_set, vibegraph, PdfDataPath};

const RUN_CARD: &str = "\
1 = lpp1
1 = lpp2
6500.0 = ebeam1
6500.0 = ebeam2
True = fixed_ren_scale
True = fixed_fac_scale
91.188 = scale
91.188 = dsqrt_q2fact1
91.188 = dsqrt_q2fact2
0 = ptl
-1 = etal
0 = drll
60 = mmll
120 = mmllmax
0 = ptj
-1 = etaj
0 = drjj
0 = draj
0 = drjl
False = use_syst
";

struct Work {
    dir: tempfile::TempDir,
}

impl Work {
    fn new(process: &str, extra: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("home")).unwrap();
        let pdf = dir.path().join("pdf");
        std::fs::create_dir(&pdf).unwrap();
        synthetic_pdf_set(&pdf);
        let write = |name: &str, text: String| {
            std::fs::write(dir.path().join(name), text).unwrap();
        };
        write("proc_card.dat", format!("import model sm\n{process}\n"));
        write("run_card.dat", format!("{RUN_CARD}{extra}"));
        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        vibegraph(self.path(), &self.path().join("home"))
            .pdf_data_path(self.path().join("pdf"))
            .arg("--no-network")
            .args(args)
            .output()
            .expect("spawn vibegraph")
    }

    fn integrate(&self, more: &[&str]) -> std::process::Output {
        let fixed = [
            "integrate",
            "proc_card.dat",
            "--run-card",
            "run_card.dat",
            "--out",
            "out",
            "--fixed-budget",
            "--neval",
            "20000",
            "--niter",
            "4",
        ];
        self.run(&[&fixed, more].concat())
    }
}

fn outgoing_legs(event: &LheEvent) -> usize {
    event.particles.iter().filter(|p| p.status == 1).count()
}

/// The artifact of a matched integration gives `generate` events of both kinds and both
/// signs, whose weights average to the cross sections it printed for the two kinds.
///
/// Catches an integrand that `generate` rebuilds differently from the one integrated
/// (the artifact's banked values), and settings of the run that never reach the events.
/// Blind to the cross section itself, whose densities are made up.
#[test]
fn a_matched_run_is_integrated_and_generated() {
    let work = Work::new("generate p p > e+ e- [QCD]", "");
    let output = work.integrate(&["--matched", "pythia8"]);
    assert!(output.status.success(), "{}", stderr_of(&output));
    let said = stdout_of(&output);
    println!("{said}");
    for part in [
        "σ = ",
        "  S  ",
        "  H  ",
        "negative events: ",
        "matched.bin.zst",
    ] {
        assert!(said.contains(part), "{part:?} is not in\n{said}");
    }
    assert!(!work.path().join("out/nlo.json").exists());

    let again = work.integrate(&["--matched", "pythia8"]);
    assert!(stderr_of(&again).contains("already exists"));

    let inspected = work.run(&["inspect", "out/matched.bin.zst"]);
    assert!(inspected.status.success(), "{}", stderr_of(&inspected));

    let generated = work.run(&[
        "generate",
        "out/matched.bin.zst",
        "--nevents",
        "2000",
        "--seed",
        "5",
        "--out",
        "events.lhe",
    ]);
    assert!(generated.status.success(), "{}", stderr_of(&generated));
    println!("{}", stdout_of(&generated));
    let text = std::fs::read_to_string(work.path().join("events.lhe")).unwrap();
    let file = LheFile::parse(&text).unwrap();
    assert!(file.events.len() >= 2000);
    let negative = file.events.iter().filter(|e| e.weight < 0.0).count();
    let outgoing = |n: usize| file.events.iter().filter(|e| outgoing_legs(e) == n).count();
    let (s, h) = (outgoing(2), outgoing(3));
    println!("{s} S, {h} H, {negative} negative");
    assert_eq!(s + h, file.events.len());
    assert!(s > h && h > 50 && negative > 10);
    // Each part's events carry its cross section. Between unit weights of either sign the
    // error is at most the binomial one of the whole sample.
    let sigma = |name: &str| -> f64 {
        let line = said.lines().find(|l| l.trim_start().starts_with(name));
        let value = line.unwrap().split(" = ").nth(1).unwrap();
        value.split(' ').next().unwrap().parse().unwrap()
    };
    let n = file.events.len() as f64;
    for (name, legs) in [("S ", 2), ("H ", 3)] {
        let own = file.events.iter().filter(|e| outgoing_legs(e) == legs);
        let mean = own.map(|e| e.weight).sum::<f64>() / n;
        let unit = file.events[0].weight.abs();
        println!("{name}: {mean} from the events, {} integrated", sigma(name));
        assert!((mean - sigma(name)).abs() < 5.0 * unit / n.sqrt());
    }
    assert!(file
        .events
        .iter()
        .all(|e| e.particles.iter().any(|p| p.pdg == 23 && p.status == 2)));
}

/// What the option cannot do is refused before anything is integrated, naming the input
/// to change.
#[test]
fn what_cannot_be_matched_is_refused() {
    let refusal = |process: &str, extra: &str, more: &[&str]| {
        let work = Work::new(process, extra);
        let output = work.integrate(&[&["--matched", "pythia8"], more].concat());
        assert!(!output.status.success());
        assert!(!work.path().join("out/matched.bin.zst").exists());
        stderr_of(&output)
    };
    let nlo = "generate p p > e+ e- [QCD]";
    for (process, extra, more, why) in [
        ("generate p p > e+ e-", "", &[][..], "[QCD]"),
        (nlo, "3 = ickkw\n", &[], "ickkw"),
        (nlo, "", &["--virtual", "loops"], "--virtual loops"),
        (nlo, "", &["--no-maxima-scan"], "--no-maxima-scan"),
        (nlo, "", &["--lanes", "8"], "--lanes"),
    ] {
        let said = refusal(process, extra, more);
        assert!(said.contains(why), "{why:?} is not in\n{said}");
    }
}

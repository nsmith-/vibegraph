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
        self.integrate_points("20000", more)
    }

    fn integrate_points(&self, neval: &str, more: &[&str]) -> std::process::Output {
        let fixed = [
            "integrate",
            "proc_card.dat",
            "--run-card",
            "run_card.dat",
            "--out",
            "out",
            "--fixed-budget",
            "--neval",
            neval,
            "--niter",
            "4",
        ];
        self.run(&[&fixed, more].concat())
    }

    /// The events of the artifact, whose integration said `said`, with their number of S,
    /// of H and of negative ones. The Born process has `legs` outgoing legs.
    ///
    /// The weights average to the cross sections of S and of H: between unit weights of
    /// either sign the error is at most the binomial one of the whole sample.
    fn generate(&self, said: &str, legs: usize, nevents: &str) -> (LheFile, [usize; 3]) {
        let generated = self.run(&[
            "generate",
            "out/matched.bin.zst",
            "--nevents",
            nevents,
            "--seed",
            "5",
            "--out",
            "events.lhe",
        ]);
        assert!(generated.status.success(), "{}", stderr_of(&generated));
        println!("{}", stdout_of(&generated));
        let text = std::fs::read_to_string(self.path().join("events.lhe")).unwrap();
        let file = LheFile::parse(&text).unwrap();
        // `  S         = 383.1 ± 2.0 pb`, in pb.
        let sigma = |name: &str| -> [f64; 2] {
            let line = said.lines().find(|l| l.trim_start().starts_with(name));
            let words: Vec<&str> = line.unwrap().split_whitespace().collect();
            let unit = match words[5] {
                "pb" => 1.0,
                "fb" => 1e-3,
                other => panic!("{other} in {words:?}"),
            };
            [words[2], words[4]].map(|value| unit * value.parse::<f64>().unwrap())
        };
        let n = file.events.len() as f64;
        let unit = file.events[0].weight.abs();
        let [s, h] = [("S ", legs), ("H ", legs + 1)].map(|(name, legs)| {
            let own = file.events.iter().filter(|e| outgoing_legs(e) == legs);
            let mean = own.clone().map(|e| e.weight).sum::<f64>() / n;
            let [value, error] = sigma(name);
            println!("{name}: {mean} from the events, {value} ± {error} integrated");
            assert!((mean - value).abs() < 5.0 * error.hypot(unit / n.sqrt()));
            own.count()
        });
        assert_eq!(s + h, file.events.len());
        let negative = file.events.iter().filter(|e| e.weight < 0.0).count();
        println!("{s} S, {h} H, {negative} negative");
        (file, [s, h, negative])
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

    let (file, [s, h, negative]) = work.generate(&said, 2, "2000");
    assert!(file.events.len() >= 2000);
    assert!(s > h && h > 50 && negative > 10);
    assert!(file
        .events
        .iter()
        .all(|e| e.particles.iter().any(|p| p.pdg == 23 && p.status == 2)));
}

/// The same with a jet in the Born process, whose one-loop amplitudes only the loop
/// diagrams give: `generate` builds them again from the counterterms in the artifact.
///
/// The banked values catch a loop model that `generate` puts together differently, and the
/// last lines that nothing but the artifact is read for it. Blind to the virtual's size:
/// that is compared with other programs where the amplitudes are tested.
#[test]
fn a_matched_run_with_a_jet_has_its_virtuals_from_the_loops() {
    let process = "define p = g u u~\ndefine j = g u u~\ngenerate p p > e+ e- j [QCD]";
    // The made-up densities do not fall with x as real ones do. At 13 TeV a per cent of the
    // points would be far above 1 TeV with a jet near the cut, where the loop integrals lose
    // their digits and the run is refused.
    let card = "20 = ptj\n0.7 = jetradius\n-1 = jetalgo\n1000 = ebeam1\n1000 = ebeam2\n";
    let work = Work::new(process, card);
    let analytic = work.integrate(&["--matched", "pythia8"]);
    assert!(!analytic.status.success(), "no closed form covers a jet");

    let loops = ["--matched", "pythia8", "--virtual", "loops"];
    let output = work.integrate_points("4000", &loops);
    assert!(output.status.success(), "{}", stderr_of(&output));
    let said = stdout_of(&output);
    println!("{said}");
    let inspected = stdout_of(&work.run(&["inspect", "out/matched.bin.zst"]));
    assert!(inspected.contains("virtual:  loops"), "{inspected}");
    assert!(inspected.contains("loop_sm"), "{inspected}");

    // Neither card is read again.
    for card in ["proc_card.dat", "run_card.dat"] {
        std::fs::remove_file(work.path().join(card)).unwrap();
    }
    let (_, [s, h, negative]) = work.generate(&said, 3, "300");
    assert!(s > 50 && h > 20 && negative > 5);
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
        (nlo, "", &["--no-maxima-scan"], "--no-maxima-scan"),
        (nlo, "", &["--lanes", "8"], "--lanes"),
    ] {
        let said = refusal(process, extra, more);
        assert!(said.contains(why), "{why:?} is not in\n{said}");
    }
}

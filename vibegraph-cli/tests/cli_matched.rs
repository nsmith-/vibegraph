//! `integrate --matched pythia8` and `generate` on its artifact, through the binary with
//! synthetic parton densities, and the refusals.

mod common;

use std::path::Path;

use ::vibegraph::lhef::parse::LheFile;
use ::vibegraph::lhef::record::LheEvent;
use common::{
    stderr_of, stdout_of, synthetic_pdf_set, synthetic_pdf_set_named, vibegraph, PdfDataPath,
};
use serde_json::Value;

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

/// `folding` in the run card lowers the fraction of negative S events, leaves that of H
/// events and the cross section of both, and `generate` draws the events of the folded
/// integrand.
///
/// Catches a `folding` that is not passed on, by `integrate` or by `generate` (the
/// artifact's banked values), and per-part signs that are another part's. Blind to what a
/// shower makes of the events.
#[test]
fn folding_leaves_fewer_negative_events() {
    let of = |extra: &str| {
        let work = Work::new("generate p p > e+ e- [QCD]", extra);
        let output = work.integrate(&["--matched", "pythia8", "--output-ldjson"]);
        assert!(output.status.success(), "{}", stderr_of(&output));
        let result = result_of(&output);
        println!("{result:#}");
        (work, result)
    };
    let number = |v: &Value| v.as_f64().unwrap();
    let (_, one) = of("");
    let (work, folded) = of("4, 4, 1 = folding\n");
    let part = |result: &Value, k: usize, key: &str| number(&result["parts"][k][key]);
    for (k, events) in ["S", "H"].into_iter().enumerate() {
        assert_eq!(one["parts"][k]["events"], events);
        let [(a, da), (b, db)] =
            [&one, &folded].map(|r| (part(r, k, "sigma"), part(r, k, "sigma_err")));
        assert!((a - b).abs() < 5.0 * da.hypot(db), "{events}: {a}, {b}");
        for result in [&one, &folded] {
            let fraction = 0.5 * (1.0 - part(result, k, "sigma") / part(result, k, "sigma_abs"));
            assert!((part(result, k, "negative_fraction") - fraction).abs() < 1e-12);
            let cost = (1.0 - 2.0 * fraction).powi(-2);
            assert!((part(result, k, "cost_factor") / cost - 1.0).abs() < 1e-12);
        }
    }
    let negative = |result, k| part(result, k, "negative_fraction");
    assert!(negative(&folded, 0) < 0.3 * negative(&one, 0));
    assert!((negative(&folded, 1) / negative(&one, 1) - 1.0).abs() < 0.2);

    let generated = work.run(&[
        "--output-ldjson",
        "generate",
        "out/matched.bin.zst",
        "--nevents",
        "4000",
        "--seed",
        "5",
        "--out",
        "events.lhe",
    ]);
    assert!(generated.status.success(), "{}", stderr_of(&generated));
    let result = result_of(&generated);
    for (k, part) in result["signs"]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let n = number(&part["events_written"]);
        let (want, got) = (negative(&folded, k), number(&part["negative_events"]) / n);
        assert!(
            (got - want).abs() < 5.0 * (want / n).sqrt() + 2.0 / n,
            "{part}"
        );
    }
}

/// `folding_over_legs` in the run card lowers the modulus of S events, and leaves that of H
/// events and the cross section of both. `generate` finds the artifact's banked values
/// again with it.
///
/// Catches a line that `integrate` or `generate` drops. Blind to the shares of the legs.
#[test]
fn an_average_over_the_legs_leaves_fewer_negative_events() {
    let [one, every] = ["", "True = folding_over_legs\n"].map(|extra| {
        let work = Work::new("generate p p > e+ e- [QCD]", extra);
        let output = work.integrate(&["--matched", "pythia8", "--output-ldjson"]);
        assert!(output.status.success(), "{}", stderr_of(&output));
        let generated = work.run(&[
            "generate",
            "out/matched.bin.zst",
            "--nevents",
            "100",
            "--seed",
            "5",
            "--out",
            "events.lhe",
        ]);
        assert!(generated.status.success(), "{}", stderr_of(&generated));
        result_of(&output)
    });
    let number = |result: &Value, k: usize, key: &str| result["parts"][k][key].as_f64().unwrap();
    for k in 0..2 {
        let [(a, da), (b, db)] =
            [&one, &every].map(|r| (number(r, k, "sigma"), number(r, k, "sigma_err")));
        assert!((a - b).abs() < 5.0 * da.hypot(db), "{k}: {a}, {b}");
    }
    let [s, h] = [0, 1].map(|k| number(&every, k, "sigma_abs") / number(&one, k, "sigma_abs"));
    println!("the modulus of S {s:.4} and of H {h:.4} of that with one leg");
    // Of the same seed, a line that is dropped would give one to the last bit.
    assert!(s < 0.99 && (h - 1.0).abs() < 0.01, "{s}, {h}");
}

/// `s_event_start = born` in the run card: with no jet in the Born process the cross
/// sections are those without it to the last bit, and the events of the two runs are the
/// same up to the starting scale of some of the S events, which is never above the upper
/// end of aMC@NLO's range for the Born and lower on average.
///
/// Catches a line that `integrate` or `generate` drops. Blind to the distribution of the
/// scale beyond its mean.
#[test]
fn a_born_level_start_moves_the_scale_of_s_events_alone() {
    let [default, level] = ["", "born = s_event_start\n"].map(|extra| {
        let work = Work::new("generate p p > e+ e- [QCD]", extra);
        let output = work.integrate(&["--matched", "pythia8", "--output-ldjson"]);
        assert!(output.status.success(), "{}", stderr_of(&output));
        let result = result_of(&output);
        let generated = work.run(&[
            "generate",
            "out/matched.bin.zst",
            "--nevents",
            "4000",
            "--seed",
            "5",
            "--out",
            "events.lhe",
        ]);
        assert!(generated.status.success(), "{}", stderr_of(&generated));
        let text = std::fs::read_to_string(work.path().join("events.lhe")).unwrap();
        (result, LheFile::parse(&text).unwrap())
    });
    for k in 0..2 {
        for key in ["sigma", "sigma_abs"] {
            assert_eq!(default.0["parts"][k][key], level.0["parts"][k][key]);
        }
    }
    assert_eq!(default.1.events.len(), level.1.events.len());
    let (mut moved, mut logs) = ([0, 0], 0.0);
    // Signed, of S events: the number, and for either run the sum of the scale and the
    // number above 30 GeV.
    let (mut number, mut sums) = (0.0, [[0.0; 2]; 2]);
    for (a, b) in default.1.events.iter().zip(&level.1.events) {
        let momenta = |e: &LheEvent| e.particles.iter().map(|p| p.momentum).collect::<Vec<_>>();
        assert_eq!(momenta(a), momenta(b));
        assert_eq!(a.weight, b.weight);
        let outgoing = a.particles.iter().filter(|p| p.status == 1).count();
        moved[outgoing - 2] += usize::from(a.scale != b.scale);
        let sign = a.weight.signum();
        logs += (b.scale / a.scale).ln() * sign;
        if outgoing == 2 {
            number += sign;
            for (sums, event) in sums.iter_mut().zip([a, b]) {
                sums[0] += sign * event.scale;
                sums[1] += if event.scale > 30.0 { sign } else { 0.0 };
            }
        }
    }
    println!(
        "{moved:?} of S and H events moved; mean scale of S and fraction above 30 GeV: {:.4?}",
        sums.map(|s| s.map(|sum| sum / number))
    );
    assert!(moved[0] > 100 && logs < 0.0, "{moved:?}, {logs}");
    assert_eq!(moved[1], 0);
}

fn result_of(output: &std::process::Output) -> Value {
    let lines = stdout_of(output);
    let mut lines = lines
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap());
    lines.find(|o| o["kind"] == "result").unwrap()
}

/// A card with `ickkw = 3` gives an artifact that `generate` draws merged events from: of
/// the multiplicity in the process number, with the merging in the header and a starting
/// scale that is no larger than the pair's mass for an S event.
///
/// Catches a merged run that `generate` rebuilds without its merging, by the artifact's
/// banked values, and a merging that the header does not tell the shower. Blind to the
/// weights, and to a second multiplicity, which the analytic virtual does not have.
#[test]
fn a_merged_run_is_integrated_and_generated() {
    let merged = "False = fixed_ren_scale\nFalse = fixed_fac_scale\n3 = ickkw\n12 = ptj\n\
                  1 = jetradius\n";
    let work = Work::new("generate p p > e+ e- [QCD]", merged);
    let output = work.integrate(&["--matched", "pythia8"]);
    assert!(output.status.success(), "{}", stderr_of(&output));
    let said = stdout_of(&output);
    assert!(said.contains("S 0j") && said.contains("H 0j"), "{said}");
    let generated = work.run(&[
        "generate",
        "out/matched.bin.zst",
        "--nevents",
        "1000",
        "--seed",
        "5",
        "--out",
        "events.lhe",
    ]);
    assert!(generated.status.success(), "{}", stderr_of(&generated));
    let text = std::fs::read_to_string(work.path().join("events.lhe")).unwrap();
    assert!(text.contains("3 = ickkw") && text.contains("12.0 = ptj"));
    let file = LheFile::parse(&text).unwrap();
    assert!(file.events.len() >= 1000);
    let mut of_s = 0;
    for event in &file.events {
        let outgoing: Vec<_> = event.particles.iter().filter(|p| p.status == 1).collect();
        if outgoing.len() > 2 {
            continue;
        }
        let sum: [f64; 4] =
            std::array::from_fn(|c| outgoing.iter().map(|p| p.momentum[c]).sum::<f64>());
        let square = |c: usize| sum[c] * sum[c];
        let energy = if sum[0] > sum[3].abs() { 0 } else { 3 };
        let mass = (2.0 * square(energy) - (0..4).map(square).sum::<f64>()).sqrt();
        assert!(
            event.scale <= mass * (1.0 + 1e-6),
            "{} above {mass}",
            event.scale
        );
        of_s += 1;
    }
    assert!(of_s > 500);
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
    let analytic = work.integrate(&["--matched", "pythia8", "--virtual", "analytic"]);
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

/// No jet and one jet merged in one file, with the loop diagrams' virtual: a process line
/// and a process number per multiplicity whose cross sections are those printed, `npNLO`
/// on every event, at most one parton beyond it, and a shower scale on every outgoing leg.
///
/// Catches a multiplicity missing from the file or mislabelled, weights that share the
/// events out wrongly between the two, and events without the marks the shower's matching
/// reads. Blind to whether a leg's mark is the right one.
#[test]
fn a_merged_run_of_two_multiplicities_is_one_file() {
    let process = "define p = g u u~\ndefine j = g u u~\ngenerate p p > e+ e- [QCD] @0\n\
                   add process p p > e+ e- j [QCD] @1";
    let card = "False = fixed_ren_scale\nFalse = fixed_fac_scale\n3 = ickkw\n20 = ptj\n\
                1 = jetradius\n1000 = ebeam1\n1000 = ebeam2\n";
    let work = Work::new(process, card);
    let output = work.integrate_points(
        "8000",
        &[
            "--matched",
            "pythia8",
            "--virtual",
            "loops",
            "--output-ldjson",
        ],
    );
    assert!(output.status.success(), "{}", stderr_of(&output));
    let said = stdout_of(&output);
    println!("{said}");
    let result: serde_json::Value = (said.lines())
        .filter_map(|line| serde_json::from_str(line).ok())
        .find(|v: &serde_json::Value| v.get("parts").is_some())
        .expect("a result");
    let lost = result["leading_order_without_virtual"].as_f64().unwrap();
    assert!(lost < 0.005, "{lost}");

    let generated = work.run(&[
        "generate",
        "out/matched.bin.zst",
        "--nevents",
        "600",
        "--seed",
        "5",
        "--out",
        "events.lhe",
    ]);
    assert!(generated.status.success(), "{}", stderr_of(&generated));
    let text = std::fs::read_to_string(work.path().join("events.lhe")).unwrap();
    let file = LheFile::parse(&text).unwrap();
    let n = file.events.len() as f64;
    let unit = file.events[0].weight.abs();
    assert_eq!(file.init.processes.len(), 2);
    for (jets, line) in file.init.processes.iter().enumerate() {
        assert_eq!(line.id, jets as i32);
        let parts = result["parts"].as_array().unwrap().iter();
        let own = parts.filter(|part| part["born_multiplicity"] == jets);
        let sigma: f64 = own.map(|part| part["sigma"].as_f64().unwrap()).sum();
        assert!(
            (line.xsec_pb / sigma - 1.0).abs() < 1e-5,
            "{line:?} {sigma}"
        );
        let events = file.events.iter().filter(|e| e.process_id == line.id);
        let mean = events.clone().map(|e| e.weight).sum::<f64>() / n;
        println!(
            "{jets}: {mean} from {} events, {sigma}",
            events.clone().count()
        );
        assert!((mean - sigma).abs() < 5.0 * line.xerr_pb.hypot(unit / n.sqrt()));
        for event in events {
            let of_born = event.attributes.iter().find(|(name, _)| name == "npNLO");
            assert_eq!(of_born.unwrap().1, jets.to_string());
            let outgoing = outgoing_legs(event);
            assert!(outgoing == 2 + jets || outgoing == 3 + jets, "{event:?}");
            let marks = event.trailer.iter().map(|l| l.matches("pt_clust_").count());
            assert_eq!(marks.sum::<usize>(), outgoing);
        }
    }
}

/// The four-flavour FxFx card set of aMC@NLO's reference sample, under the command line of a
/// survey over many processes: no option names the shower, the merging or the source of the
/// one-loop amplitudes. The run is the merged one, with the loops, and its result and its log
/// say why and which quarks the process card takes out of the loops.
///
/// The cards are the committed ones but for what needs a file this test does not have, the
/// densities and the upper edge of the mass window, and for the beams and the cut, at which
/// the made-up densities leave the loops their digits.
///
/// Blind to the numbers, which are those of other tests here.
#[test]
fn a_surveys_command_line_runs_a_merged_card_set() {
    let process = "define p = g u u~\ndefine j = g u u~\ngenerate p p > e+ e- / b t [QCD] @0\n\
                   add process p p > e+ e- j / b t [QCD] @1";
    let work = Work::new(process, "");
    let cards = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo");
    let mut card = std::fs::read_to_string(cards.join("fxfx/dy4f_fxfx_run_card.dat")).unwrap();
    for (from, to) in [
        ("260400 = lhaid", "247000 = lhaid"),
        ("Cards/custom_cuts.f= custom_fcts", "= custom_fcts"),
        ("6500.0   = ebeam1", "1000.0 = ebeam1"),
        ("6500.0   = ebeam2", "1000.0 = ebeam2"),
        ("10.0 = ptj", "20.0 = ptj"),
    ] {
        assert!(card.contains(from), "{from}");
        card = card.replace(from, to);
    }
    std::fs::write(work.path().join("run_card.dat"), card).unwrap();
    std::fs::copy(
        cards.join("amcatnlo/param_card.dat"),
        work.path().join("param_card.dat"),
    )
    .unwrap();
    let line = "integrate proc_card.dat --run-card run_card.dat --param-card param_card.dat \
                --neval 8000 --niter 4 --fixed-budget --seed 7 -j 4 --parallel-diagrams \
                --output-ldjson --out out --log-file run.log --no-network";
    let output = vibegraph(work.path(), &work.path().join("home"))
        .pdf_data_path(work.path().join("pdf"))
        .args(line.split_whitespace())
        .output()
        .expect("spawn vibegraph");
    assert!(output.status.success(), "{}", stderr_of(&output));
    let result = result_of(&output);
    println!("{result:#}");
    assert_eq!(result["matched"], "pythia8");
    let mode = &result["mode"];
    assert_eq!(mode["run"], "matched");
    assert_eq!(mode["shower"], "pythia8");
    assert_eq!(mode["merging"], "fxfx");
    assert_eq!(mode["because"], "the run card's parton_shower = PYTHIA8");
    let of_loops = &result["virtual"];
    assert_eq!(of_loops["provider"], "loops");
    let because = of_loops["because"].as_str().unwrap();
    assert!(because.contains("coloured external legs"), "{because}");
    assert_eq!(of_loops["quarks_left_out"], serde_json::json!(["b", "t"]));
    assert!(of_loops["points"].as_u64().unwrap() > 0);
    assert!(work.path().join("out/matched.bin.zst").exists());
    let log = std::fs::read_to_string(work.path().join("run.log")).unwrap();
    let notices: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("massive quarks"))
        .collect();
    assert_eq!(notices.len(), 1, "{log}");
    assert!(
        notices[0].contains("WARN") && notices[0].contains("b, t"),
        "{notices:?}"
    );
}

/// A five-flavour FxFx card set of the kind CMS's gridpacks have is taken as it is, with no
/// option beside the two cards: `loop_sm-no_b_mass`, the five flavours and the three leptons
/// as multiparticles, and aMC@NLO's run card; and under `loop_sm-ckm_no_b_mass`, CMS's other
/// restriction. Every quark is in the loops, which the result says with an empty list and the
/// log with no warning. What is integrated is the part with a `b` in the protons and one
/// lepton, as the whole has 312 channels.
///
/// The cards are written to the format, not taken from a gridpack, and the densities are made
/// up, under the name and the id of the set the run card names. Blind to the numbers.
#[test]
fn a_five_flavour_card_set_runs_as_it_is() {
    let work = Work::new("generate p p > e+ e-", "");
    synthetic_pdf_set_named(&work.path().join("pdf"), "PDF4LHC15_nnlo_mc", 91_500);
    let cards = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/nlo");
    let card = std::fs::read_to_string(cards.join("dy13_5f_fxfx01_proc_card.dat")).unwrap();
    std::fs::copy(
        cards.join("dy13_5f_fxfx01_run_card.dat"),
        work.path().join("run_card.dat"),
    )
    .unwrap();
    let run = |changes: &[(&str, &str)], more: &[&str]| {
        let mut card = card.clone();
        for (from, to) in changes {
            assert!(card.contains(from), "{from}");
            card = card.replace(from, to);
        }
        std::fs::write(work.path().join("proc_card.dat"), card).unwrap();
        let base = ["integrate", "proc_card.dat", "--run-card", "run_card.dat"];
        let output = work.run(&[&base, more].concat());
        let log = stderr_of(&output);
        assert!(output.status.success(), "{log}");
        assert!(!log.contains("massive quarks"), "{log}");
        output
    };
    run(&[], &["--check"]);
    run(&[("-no_b_mass", "-ckm_no_b_mass")], &["--check"]);

    let part = [
        (
            "define p = 21 2 4 1 3 5 -2 -4 -1 -3 -5",
            "define p = 21 5 -5",
        ),
        ("e+ mu+ ta+", "e+"),
        ("e- mu- ta-", "e-"),
    ];
    let small = ["--fixed-budget", "--neval", "1000", "--niter", "1"];
    let result = result_of(&run(&part, &[&small[..], &["--output-ldjson"]].concat()));
    println!("{result:#}");
    let mode = &result["mode"];
    assert_eq!(mode["run"], "matched");
    assert_eq!(mode["merging"], "fxfx");
    assert_eq!(result["virtual"]["provider"], "loops");
    assert_eq!(result["virtual"]["quarks_left_out"], serde_json::json!([]));
    assert!(result["virtual"]["points"].as_u64().unwrap() > 0);
}

/// A run card decides what the run is where no option does, and the option wins where there
/// is one: aMC@NLO's card for Pythia 8 makes matched events, for another shower none at all,
/// and `--matched none` the fixed-order record from either. What only events would show is
/// refused for the matched run alone.
#[test]
fn the_run_card_decides_where_no_option_does() {
    let work = Work::new("generate p p > e+ e- [QCD]", "");
    let amcatnlo = |lines: &str| {
        let card = format!(
            "6500 = ebeam1\n6500 = ebeam2\nlhapdf = pdlabel\n247000 = lhaid\n\
             True = fixed_ren_scale\nTrue = fixed_fac_scale\n91.188 = muR_ref_fixed\n\
             91.188 = muF_ref_fixed\n60 = mll_sf\n0 = ptj\n{lines}"
        );
        std::fs::write(work.path().join("run_card.dat"), card).unwrap();
    };
    let run = |more: &[&str]| {
        let output = work.integrate(&[&["--output-ldjson", "--force"], more].concat());
        assert!(output.status.success(), "{}", stderr_of(&output));
        result_of(&output)
    };
    amcatnlo("PYTHIA8 = parton_shower\n");
    let matched = run(&[]);
    assert_eq!(matched["mode"]["run"], "matched");
    assert_eq!(matched["mode"]["merging"], Value::Null);
    let source = &matched["virtual"];
    assert_eq!(source["provider"], "analytic");
    assert_eq!(source["because"], "the closed form covers every subprocess");
    assert_eq!(source["quarks_left_out"], serde_json::json!([]));
    let fixed = run(&["--matched", "none"]);
    assert_eq!(fixed["mode"]["run"], "fixed_order");
    assert_eq!(fixed["mode"]["because"], "--matched none");
    let record = std::fs::read_to_string(work.path().join("out/nlo.json")).unwrap();
    let record: Value = serde_json::from_str(&record).unwrap();
    assert_eq!(record["result"]["mode"], fixed["mode"]);
    assert_eq!(record["result"]["virtual"], fixed["virtual"]);
    // σ_NLO is one number whichever way it is split.
    let sigma = |v: &Value| ["sigma", "sigma_err"].map(|k| v[k].as_f64().unwrap());
    let ([a, da], [b, db]) = (sigma(&matched), sigma(&fixed));
    assert!((a - b).abs() < 4.0 * da.hypot(db), "{a} ± {da}, {b} ± {db}");

    let refusal = |more: &[&str]| {
        let output = work.integrate(&[&["--check", "--force"], more].concat());
        assert!(!output.status.success());
        stderr_of(&output)
    };
    amcatnlo("HERWIG6 = parton_shower\n");
    assert!(refusal(&[]).contains("parton_shower = HERWIG6"));
    amcatnlo("PYTHIA8 = parton_shower\n2 = shower_scale_factor\n");
    assert!(refusal(&[]).contains("shower_scale_factor = 2.0"));
    run(&["--matched", "none", "--check"]);
    amcatnlo("3 = ickkw\n");
    let said = refusal(&["--matched", "none"]);
    assert!(
        said.contains("ickkw = 3 merges samples of events"),
        "{said}"
    );
    amcatnlo("False = fixed_ren_scale\n");
    let said = refusal(&[]);
    assert!(
        said.contains("fixed_ren_scale = False") && said.contains("muR_ref_fixed"),
        "{said}"
    );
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
    let two = "generate u u~ > e+ e- [QCD]\nadd process u u~ > e+ e- g [QCD]";
    for (process, extra, more, why) in [
        ("generate p p > e+ e-", "", &[][..], "[QCD]"),
        (nlo, "1 = ickkw\n", &[], "ickkw"),
        (nlo, "3 = ickkw\n", &[], "fixed_ren_scale = False"),
        (two, "", &[], "[0, 1] outgoing partons"),
        (nlo, "", &["--no-maxima-scan"], "--no-maxima-scan"),
        (nlo, "", &["--lanes", "8"], "--lanes"),
    ] {
        let said = refusal(process, extra, more);
        assert!(said.contains(why), "{why:?} is not in\n{said}");
    }
}

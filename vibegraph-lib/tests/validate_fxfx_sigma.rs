//! Extended validation: the FxFx-merged S and H events of `p p > e+ e- + 0, 1 j` at
//! next-to-leading order against five aMC@NLO runs
//! (`validation/nlo/fxfx/bank/dy4f_fxfx01/combined.qcut20.json`), before any shower: at
//! 13 TeV in four flavours with `60 < m(ee) < 120` GeV and `ptj = 10` GeV.
//!
//! The cross section of the zero-jet process does not depend on the counterterm. That of
//! the one-jet process does, through the difference of the Sudakov factors of S and H;
//! and both depend on every scale, cut and factor of the merging. The virtual is the
//! one-loop engine's.
//!
//! The one-loop amplitudes take nine tenths of the time and add little to the variance,
//! so the cross sections are the sum of two integrals: S and H without the virtual at
//! many points, and the virtual with its factor, scales and cut at few. A run of whole
//! events, at few points too, gives the share of negative weights and is compared with
//! that sum.
//!
//! What it cannot see: how the starting scales written into events are drawn, colour
//! flows, and two errors that compensate in the sum over initial states.
//!
//! Needs the fetched PDF set (`pixi run fetch-pdf-4f`):
//!
//!     cargo test -p vibegraph-lib --profile release-debug --features extended-validation \
//!                --test validate_fxfx_sigma -- --nocapture

#[path = "common/loop_provider.rs"]
mod loop_provider;
#[path = "common/seeds.rs"]
mod seeds;

use std::path::{Path, PathBuf};
use std::time::Instant;

use loop_provider::loop_sm;
use seeds::combine;
use serde_json::Value;
use vibegraph::artifact::{EmbeddedModel, PdfInput, RunInputs};
use vibegraph::budget::{Budget, StopSignal};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
use vibegraph::helas::LorentzVector;
use vibegraph::nlo::events::artifact::{MatchedArtifact, MatchedSetup, Virtuals};
use vibegraph::nlo::events::integrate::integrate;
use vibegraph::nlo::events::{
    CandidateError, EventCandidate, EventIntegrand, EventPart, LABEL_DRAWS,
};
use vibegraph::nlo::fks::integrand::FksIntegrand;
use vibegraph::nlo::fks::point::Term;
use vibegraph::nlo::fxfx::sample::Multiplicities;
use vibegraph::nlo::insertion::LaurentCoefficients;
use vibegraph::nlo::integrand::process::VirtualPoints;
use vibegraph::nlo::mcatnlo::integrand::MatchedIntegrand;
use vibegraph::nlo::mcatnlo::run_card::{matched_processes, merged_sample};
use vibegraph::nlo::mcatnlo::scale::EventKind;
use vibegraph::nlo::virtuals::{VirtualAmplitude, VirtualProvider, VirtualRefusal};
use vibegraph::oneloop::amplitude::provider::OneLoopProvider;
use vibegraph::pdf::PdfSet;
use vibegraph::runcard::RunCard;
use vibegraph::sampler::CoordRole;
use vibegraph::ufo::loaded::LoadedModel;
use vibegraph::ufo::sm::SMRestrict;
use vibegraph::ufo::EvaluatedModel;
use vibegraph::unweight::ChannelIntegrand;

const SEEDS: std::ops::Range<u64> = 31..36;
const fn budget(neval: usize, niter: usize) -> Budget {
    Budget::Fixed { neval, niter }
}
/// Of S and H without the virtual, of the virtual, and of whole events.
const WITHOUT_VIRTUAL: Budget = budget(2_000_000, 8);
const VIRTUAL: Budget = budget(100_000, 5);
const WHOLE: Budget = budget(400_000, 5);
const SET: &str = "NNPDF30_nlo_as_0118_nf_4";
/// Largest pull, relative error per multiplicity and seed scatter.
const MAX_PULL: f64 = 3.5;
const MAX_ERROR: [f64; 2] = [0.002, 0.012];
const MAX_CHI2_PER_DOF: f64 = 5.0;
/// Of the events of the reference before the shower. The modulus depends on how points
/// are grouped into weights, which the sampling may do differently by a per cent.
const NEGATIVE: f64 = 0.200;
const NEGATIVE_WITHIN: f64 = 0.015;
/// Of the leading-order cross section, at points that count without a virtual.
const MAX_WITHOUT_VIRTUAL: f64 = 0.005;

/// No one-loop amplitude: zero.
struct Left;

#[derive(Debug)]
struct Zero;

impl VirtualProvider for Left {
    fn amplitude(
        &self,
        _: &DiagramSet,
        _: &EvaluatedModel,
    ) -> Result<Box<dyn VirtualAmplitude>, VirtualRefusal> {
        Ok(Box::new(Zero))
    }
}

impl VirtualAmplitude for Zero {
    fn interference(&self, _: &[LorentzVector<f64>], _: f64, _: f64) -> LaurentCoefficients {
        LaurentCoefficients::default()
    }
}

/// The virtual alone of a fixed-order integrand.
struct VirtualOf<'i, 'a>(&'i FksIntegrand<'a>);

impl ChannelIntegrand for VirtualOf<'_, '_> {
    fn channel_count(&self) -> usize {
        self.0.channel_count()
    }

    fn channel_grid_ndim(&self, channel: usize) -> usize {
        self.0.channel_grid_ndim(channel)
    }

    fn scale_draw_ndim(&self) -> usize {
        self.0.scale_draw_ndim()
    }

    fn keeps_negative_values(&self) -> bool {
        true
    }

    fn coordinate_roles(&self, channel: usize) -> Vec<CoordRole> {
        self.0.coordinate_roles(channel)
    }

    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let terms = self.0.weighted(channel, u);
        let of_virtual = terms
            .iter()
            .filter(|w| w.contribution.term == Term::Virtual);
        of_virtual.map(|w| w.weight).sum()
    }
}

impl EventIntegrand for VirtualOf<'_, '_> {
    fn parts(&self) -> Vec<EventPart> {
        vec![EventPart {
            kind: EventKind::S,
            born_multiplicity: 0,
            channels: self.channel_count(),
        }]
    }

    fn channel_weights(&self) -> Vec<f64> {
        vec![1.0 / self.channel_count() as f64; self.channel_count()]
    }

    fn candidate(
        &self,
        _: usize,
        _: &[f64],
        _: &[f64; LABEL_DRAWS],
    ) -> Result<EventCandidate, CandidateError> {
        unreachable!("only the integral of the virtual is wanted")
    }
}

/// The cross section of the parts with `jets` partons in the Born, pb.
fn of_multiplicity(artifact: &MatchedArtifact, jets: u32) -> (f64, f64) {
    let own = || (artifact.parts.iter()).filter(move |p| p.born_multiplicity == jets);
    (
        own().map(|p| p.sigma_pb).sum(),
        own().map(|p| p.sigma_err_pb).fold(0.0, f64::hypot),
    )
}

fn report(what: &str, artifact: &MatchedArtifact, start: Instant) {
    print!("{what}, {:.0} s:", start.elapsed().as_secs_f64());
    for part in &artifact.parts {
        print!(
            " {:?}{} {:.1} ± {:.1} (Σ|w| {:.1})",
            part.kind, part.born_multiplicity, part.sigma_pb, part.sigma_err_pb, part.sigma_abs_pb
        );
    }
    println!("; negative {:.2}%", 100.0 * artifact.negative_fraction());
}

fn validation() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation")
}

fn read(name: &str) -> String {
    let path = validation().join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn each_multiplicity_is_that_of_amcatnlo() {
    let bank: Value =
        serde_json::from_str(&read("nlo/fxfx/bank/dy4f_fxfx01/combined.qcut20.json")).unwrap();
    let (run_card, generate) = RunCard::parse(&read("nlo/dy13_4f_fxfx_run_card.dat"))
        .unwrap()
        .split()
        .unwrap();
    let set = PdfSet::load(&validation().join("pdf").join(SET), SET)
        .unwrap_or_else(|e| panic!("{e}\nrun `validation/pdf/fetch.sh {SET}`"));
    let member = set.member(0).unwrap();

    let loops = loop_sm();
    let model = loops.model().clone();
    let card = read("nlo/amcatnlo/param_card.dat").parse().unwrap();
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();
    let proc_card = read("nlo/dy13_fxfx01_proc_card.dat");
    let parsed = parse_proc_card(&proc_card, &ParsingOptions::default()).unwrap();
    let sets = generate_from_proc_card(&parsed, &model).unwrap();
    let provider = OneLoopProvider::new(loops);
    let providers: [&dyn VirtualProvider; 2] = [&provider, &Left];
    let processes = providers
        .map(|provider| matched_processes(&sets, &evaluated, provider, &run_card).unwrap());
    let info = Some(&set.info.alpha_s);
    let alpha_s =
        AlphaSSource::from_run_card(&run_card, evaluated.alpha_s().unwrap(), info).unwrap();
    let [whole, without] = processes.each_ref().map(|processes| {
        Multiplicities::from_run_card(processes, &member, alpha_s.clone(), &run_card).unwrap()
    });
    // Recorded in the artifact, which is not written.
    let loaded = LoadedModel::interned_sm(SMRestrict::Default);
    let setup = MatchedSetup {
        process: "p p > e+ e- + 0, 1 j [QCD]".to_string(),
        proc_card,
        beam_pdg: [2212, 2212],
        model: loaded.identity.clone(),
        embedded: EmbeddedModel::of(&loaded),
        virtuals: Virtuals::Analytic,
        param_card: None,
        inputs: RunInputs::with_pdf(PdfInput::None),
        merging: merged_sample(&processes[0], &run_card),
        run_card,
        generate,
    };

    let stop = StopSignal::default();
    let run = |integrand: &Multiplicities<MatchedIntegrand>, budget, seed| {
        integrate(integrand, setup.clone(), budget, seed, &stop).unwrap()
    };

    let start = Instant::now();
    let events = run(&whole, WHOLE, 77);
    report("whole events", &events, start);
    let mut readings: [Vec<(f64, f64)>; 2] = Default::default();
    for seed in SEEDS {
        let start = Instant::now();
        let artifact = run(&without, WITHOUT_VIRTUAL, seed);
        report(
            &format!("seed {seed} without the virtual"),
            &artifact,
            start,
        );
        for (jets, readings) in readings.iter_mut().enumerate() {
            let (rest, error) = of_multiplicity(&artifact, jets as u32);
            let fixed_order = whole.members()[jets].fixed_order();
            let of_virtual = VirtualOf(fixed_order);
            let of_virtual =
                integrate(&of_virtual, setup.clone(), VIRTUAL, 1000 + seed, &stop).unwrap();
            let (of_virtual, its_error) = of_multiplicity(&of_virtual, 0);
            println!("  the virtual with {jets} jets: {of_virtual:.2} ± {its_error:.2}");
            readings.push((rest + of_virtual, error.hypot(its_error)));
        }
    }
    let mut failed = Vec::new();
    for (jets, readings) in readings.iter().enumerate() {
        let ours = combine(readings);
        let theirs = &bank["scalars"][format!("integrated_{jets}")];
        let number = |key: &str| theirs[key].as_f64().unwrap();
        let (want, error) = (number("mean"), number("error").max(number("spread_error")));
        let pull = ours.pull(want, error);
        println!(
            "{jets} jets: {:.2} ± {:.2} against {want:.2} ± {error:.2}: {:+.2}%, pull {pull:+.2}, \
             χ²/dof {:.2}",
            ours.mean,
            ours.err,
            100.0 * (ours.mean / want - 1.0),
            ours.chi2_per_dof
        );
        if pull.abs() > MAX_PULL
            || ours.err > MAX_ERROR[jets] * want
            || ours.chi2_per_dof > MAX_CHI2_PER_DOF
        {
            failed.push(jets);
        }
        let direct = of_multiplicity(&events, jets as u32);
        let pull = ours.pull(direct.0, direct.1);
        println!(
            "  whole events: {:.1} ± {:.1}, pull {pull:+.2}",
            direct.0, direct.1
        );
        assert!(pull.abs() < 4.0, "the two ways to integrate differ");
    }
    let members = whole.members().iter();
    let points: VirtualPoints = members.map(|m| m.virtual_points()).sum();
    println!(
        "{} of {} points without a one-loop amplitude; {:.2e} of the leading order",
        points.without_value,
        points.evaluated,
        events.without_virtual()
    );
    assert!(events.without_virtual() < MAX_WITHOUT_VIRTUAL);
    let negative = events.negative_fraction();
    println!("negative {negative:.4} against {NEGATIVE}");
    assert!(failed.is_empty(), "multiplicities {failed:?}");
    assert!((negative - NEGATIVE).abs() < NEGATIVE_WITHIN);
}

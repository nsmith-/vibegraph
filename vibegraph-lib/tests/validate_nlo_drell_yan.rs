//! Extended validation: `p p > e+ e−` at next-to-leading order in QCD against the
//! closed-form `O(αs)` coefficient functions of inclusive Drell–Yan production.
//!
//! The reference (`validation/nlo/dy_closed_form.py`, a quadrature that shares no code
//! with this crate) has the cross section in a lepton-pair mass window split by initial
//! state and by the charge of the quark. The integrand has the same split, so each row
//! is read as six corrections and two leading-order rates rather than as one total.
//!
//! What it cannot see: anything that integrates to zero over the lepton angles or over
//! the pair's rapidity, `μR` exchanged with `μF` except through `αs` (every row has them
//! equal), and terms with an outgoing coloured Born leg, which the process lacks.
//!
//! One row is integrated again with the one-loop engine as the virtual, against the
//! analytic provider at the same points.
//!
//! Needs the fetched PDF set and, for the engine, `loop_sm` of the MadGraph submodule:
//!
//!     cargo test -p vibegraph-lib --features extended-validation \
//!                --test validate_nlo_drell_yan -- --nocapture

#[path = "common/loop_provider.rs"]
mod loop_provider;
#[path = "common/seeds.rs"]
mod seeds;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use loop_provider::{loop_sm, report, Comparison};
use seeds::{combine, SeedMean};
use serde::Deserialize;
use vibegraph::budget::{Budget, StopSignal};
use vibegraph::coupling::alphas::AlphaSSource;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::nlo::integrand::process::{NloProcess, Renormalisation};
use vibegraph::nlo::integrand::proton::ProtonNlo;
use vibegraph::nlo::integrand::{Estimate, NloCrossSection, Part};
use vibegraph::nlo::subtraction::Legs;
use vibegraph::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
use vibegraph::oneloop::amplitude::provider::OneLoopProvider;
use vibegraph::pdf::{PdfMember, PdfSet};
use vibegraph::proton::ProtonBeams;
use vibegraph::runcard::RunCard;
use vibegraph::ufo::sm::{sm_model, SMRestrict};
use vibegraph::ufo::{EvaluatedModel, UFOModel};

#[derive(Deserialize)]
struct Reference {
    pdf: PdfName,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct PdfName {
    set: String,
    member: u32,
}

#[derive(Deserialize)]
struct Row {
    name: String,
    run_card: String,
    alpha_s_mu_r: f64,
    sigma_lo: f64,
    sigma_nlo: f64,
    delta_qqbar: f64,
    delta_qg: f64,
    quadrature_error: QuadratureError,
    by_quark_class: ByQuarkClass,
}

#[derive(Deserialize)]
struct QuadratureError {
    sigma_nlo: f64,
}

#[derive(Deserialize)]
struct ByQuarkClass {
    up: Class,
    down: Class,
}

#[derive(Deserialize)]
struct Class {
    lo: f64,
    qq: f64,
    qg: f64,
}

fn validation() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation")
}

/// The process, the set and the reference every row shares.
struct Setup {
    reference: Reference,
    process: NloProcess,
    set: PdfSet,
    pdf: PdfMember,
}

impl Setup {
    fn load() -> Self {
        Self::over(sm_model(SMRestrict::Default), &QuarkLineProvider)
    }

    /// With the process expanded over `model` and its virtuals from `provider`.
    fn over(model: Arc<UFOModel>, provider: &dyn VirtualProvider) -> Self {
        let path = validation().join("nlo/dy_closed_form_reference.json");
        let reference: Reference =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let name = &reference.pdf.set;
        let dir = validation().join("pdf").join(name);
        let set = PdfSet::load(&dir, name).unwrap_or_else(|e| {
            panic!(
                "cannot load PDF set {name} from {}: {e}\nrun `validation/pdf/fetch.sh`",
                dir.display()
            )
        });
        let pdf = set.member(reference.pdf.member).unwrap();
        let card = std::fs::read_to_string(validation().join("nlo/dy13_proc_card.dat")).unwrap();
        let card = parse_proc_card(&card, &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&card, &model).unwrap();
        let evaluated = EvaluatedModel::from_model(model);
        let process = NloProcess::new(&sets, &evaluated, provider).unwrap();
        Self {
            reference,
            process,
            set,
            pdf,
        }
    }

    fn row(&self, name: &str) -> &Row {
        self.reference
            .rows
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("no row {name}"))
    }

    /// A row's own run card with the lines `extra` added to it, and its scale and coupling.
    fn card(&self, row: &Row, extra: &str) -> (RunCard, Renormalisation) {
        let text = std::fs::read_to_string(validation().join("nlo").join(&row.run_card)).unwrap();
        let card = RunCard::parse(&(text + extra)).unwrap();
        assert!(card.fixed_ren_scale && card.fixed_fac_scale);
        let source = AlphaSSource::from_run_card(
            &card,
            self.process.evaluated().alpha_s().unwrap(),
            Some(&self.set.info.alpha_s),
        )
        .unwrap();
        let renormalisation = Renormalisation::at(&source, card.scale);
        let coupling = renormalisation.alpha_s();
        assert!(
            (coupling / row.alpha_s_mu_r - 1.0).abs() < 1e-9,
            "{}: αs(μR) = {coupling} against {}",
            row.name,
            row.alpha_s_mu_r
        );
        (card, renormalisation)
    }

    /// The integrand of [`card`](Self::card).
    fn integrand(&self, row: &Row, extra: &str) -> ProtonNlo<'_> {
        let (card, renormalisation) = self.card(row, extra);
        ProtonNlo::new(
            &self.process,
            &self.pdf,
            ProtonBeams::from_run_card(&card),
            renormalisation,
            [card.dsqrt_q2fact1, card.dsqrt_q2fact2],
            &card,
        )
        .unwrap()
    }
}

fn has_gluon(legs: &Legs) -> bool {
    legs.pdg()[..2].contains(&21)
}

/// Whether the quark of the initial state is of up type.
fn up_type(legs: &Legs) -> bool {
    legs.pdg()[..2].iter().any(|p| p.abs() != 21 && p % 2 == 0)
}

fn leading_order(run: &NloCrossSection, select: impl Fn(&Legs) -> bool) -> Estimate {
    let terms = run.terms.iter();
    Estimate::sum(
        terms
            .filter(|t| t.part == Part::Born && select(&t.subprocess))
            .map(|t| t.sigma),
    )
}

/// One number of a row with its reference value.
struct Reading {
    name: &'static str,
    reference: f64,
    seeds: SeedMean,
}

fn readings(row: &Row, runs: &[NloCrossSection]) -> Vec<Reading> {
    let read = |name, reference, f: &dyn Fn(&NloCrossSection) -> Estimate| {
        let seeds: Vec<(f64, f64)> = runs.iter().map(f).map(|e| (e.value, e.error)).collect();
        Reading {
            name,
            reference,
            seeds: combine(&seeds),
        }
    };
    let ByQuarkClass { up, down } = &row.by_quark_class;
    vec![
        read("LO", row.sigma_lo, &|r| r.lo()),
        read("LO up", up.lo, &|r| leading_order(r, up_type)),
        read("LO down", down.lo, &|r| leading_order(r, |l| !up_type(l))),
        read("qq", row.delta_qqbar, &|r| {
            r.correction_of(|l| !has_gluon(l))
        }),
        read("qq up", up.qq, &|r| {
            r.correction_of(|l| !has_gluon(l) && up_type(l))
        }),
        read("qq down", down.qq, &|r| {
            r.correction_of(|l| !has_gluon(l) && !up_type(l))
        }),
        read("qg", row.delta_qg, &|r| r.correction_of(has_gluon)),
        read("qg up", up.qg, &|r| {
            r.correction_of(|l| has_gluon(l) && up_type(l))
        }),
        read("qg down", down.qg, &|r| {
            r.correction_of(|l| has_gluon(l) && !up_type(l))
        }),
        read("NLO", row.sigma_nlo, &|r| r.nlo()),
    ]
}

/// Integrate a row over `seeds` and print every seed's parts and every reading.
fn sweep(
    integrand: &ProtonNlo,
    row: &Row,
    (neval, niter): (usize, usize),
    seeds: std::ops::Range<u64>,
) -> (Vec<NloCrossSection>, Vec<Reading>) {
    println!("{}: budget {neval} x {niter}, seeds {seeds:?}", row.name);
    let runs: Vec<NloCrossSection> = seeds
        .map(|seed| {
            let start = Instant::now();
            let budget = Budget::Fixed { neval, niter };
            let run = integrand.integrate(budget, seed, &StopSignal::default());
            let seconds = start.elapsed().as_secs_f64();
            let show = |e: Estimate| format!("{:.5} ± {:.5}", e.value, e.error);
            print!(
                "  seed {seed} ({seconds:.1} s, {} points)",
                run.report.points
            );
            for part in &run.parts {
                print!(
                    "; {} {} (|w| {:.4}, chi2/dof {:.2})",
                    part.part,
                    show(part.sigma),
                    part.modulus,
                    part.chi2_per_dof.unwrap_or(f64::NAN)
                );
            }
            println!(
                "; qq {}; qg {}",
                show(run.correction_of(|l| !has_gluon(l))),
                show(run.correction_of(has_gluon))
            );
            run
        })
        .collect();
    let readings = readings(row, &runs);
    for r in &readings {
        let s = &r.seeds;
        println!(
            "  {:8} {:.6} ± {:.6} (quoted {:.6}, spread {:.6}), reference {:.6}, off by \
             {:+.2e} of LO, pull {:+.2}, chi2/dof {:.2}",
            r.name,
            s.mean,
            s.err,
            s.quoted,
            s.spread,
            r.reference,
            (s.mean - r.reference) / row.sigma_lo,
            s.pull(r.reference, row.quadrature_error.sigma_nlo),
            s.chi2_per_dof
        );
    }
    (runs, readings)
}

/// The largest error a reading may have, in units of the row's leading-order rate: two
/// to three times what the budget of [`gate`] gives.
fn error_cap(reading: &str) -> f64 {
    match reading {
        "qg" | "qg up" | "qg down" | "NLO" => 1.0e-3,
        _ => 6.0e-4,
    }
}

/// Five seeds of a row against its reference: every reading within four standard errors,
/// its error below [`error_cap`], and the seeds consistent with their own errors.
///
/// Errors are bounded as fractions of the leading-order rate and not of the reading,
/// because the `q g` correction nearly cancels at `μ = M_Z/2`.
fn gate(name: &str, neval: usize) {
    let setup = Setup::load();
    let row = setup.row(name);
    let (_, readings) = sweep(&setup.integrand(row, ""), row, (neval, 6), 1..6);
    for r in &readings {
        let error = r.seeds.err / row.sigma_lo;
        let pull = r.seeds.pull(r.reference, row.quadrature_error.sigma_nlo);
        assert!(
            error < error_cap(r.name),
            "{name}, {}: error {error:.1e} of LO",
            r.name
        );
        assert!(pull.abs() < 4.0, "{name}, {}: off by {pull:+.2} σ", r.name);
        assert!(
            (0.005..5.0).contains(&r.seeds.chi2_per_dof),
            "{name}, {}: seed χ²/dof {}",
            r.name,
            r.seeds.chi2_per_dof
        );
    }
}

/// The `Z` window at `μR = μF = M_Z`.
///
/// Catches a wrong flavour sum, luminosity, flux, coupling, colour average or finite
/// term in either initial state at the level of `10⁻³` of the leading order. Blind to
/// logarithms of `μF/M`, which are small in this window.
#[test]
fn the_z_window_agrees() {
    gate("m60_120_mu_mz", 400_000);
}

/// The same row at four times the points: a region the smaller budget misses with every
/// seed would move the mean between the two by more than the errors.
#[test]
fn the_z_window_agrees_at_a_larger_budget() {
    gate("m60_120_mu_mz", 1_600_000);
}

/// A window above the `Z`, where `ln(M²/μF²)` is of order one and both corrections are
/// positive.
///
/// Catches a wrong logarithm of the pair's mass, and densities or couplings right only
/// at the resonance.
#[test]
fn a_window_above_the_z_agrees() {
    gate("m200_400_mu_mz", 400_000);
}

/// Both scales doubled and halved: the `q g` correction runs over a third of the leading
/// order between the two.
///
/// Catches a wrong coefficient of `ln μF²` or densities at a fixed scale. Blind to the
/// two scales exchanged.
#[test]
fn the_scale_dependence_agrees() {
    gate("m60_120_mu_2mz", 400_000);
    gate("m60_120_mu_halfmz", 400_000);
}

const ENGINE_ROW: &str = "m60_120_mu_mz";

/// `V` of the one-loop engine at the points the `Z` window visits, every light flavour,
/// against the analytic provider's.
///
/// Catches a Born or a scale handed over differently from what the engine takes them for;
/// and by the engine's Born, the incoming legs in another order. Blind to an argument the
/// integrand gives both wrongly, and to what it does with the result.
#[test]
fn the_engine_gives_the_analytic_virtual_in_the_z_window() {
    let model = loop_sm();
    let comparison = Comparison::new(model.clone(), 5);
    let setup = Setup::over(model.model().clone(), &comparison);
    let row = setup.row(ENGINE_ROW);
    let budget = Budget::Fixed {
        neval: 100_000,
        niter: 3,
    };
    setup
        .integrand(row, "")
        .integrate(budget, 1, &StopSignal::default());
    let (_, renormalisation) = setup.card(row, "");
    let bound = setup.process.bind(renormalisation).unwrap();
    let visits = report("p p > e+ e-", &comparison, &bound, setup.process.n_f());
    assert!(visits.len() > 2_000, "{} points", visits.len());
    let flavours: BTreeSet<&str> = visits.iter().map(|v| v.subprocess.as_str()).collect();
    assert_eq!(flavours.len(), 4, "{flavours:?}");
    for visit in &visits {
        let off = visit.deviation();
        assert!(off < 1e-11, "off by {off:e} at {visit:?}");
        let off = visit.born_deviation();
        assert!(off < 1e-11, "the Born is off by {off:e} at {visit:?}");
    }
}

/// The `Z` window with the engine as the virtual and `loop_sm` as the model, against the
/// closed form, and against the analytic virtual over either model at the same seeds.
///
/// The budget is small, because the engine takes milliseconds a point; what holds the
/// result is the second comparison, in which nothing statistical is left.
#[test]
fn the_z_window_agrees_with_the_engine() {
    let model = loop_sm();
    let engine = OneLoopProvider::new(model.clone());
    let counted = Comparison::new(model.clone(), u64::MAX);
    let setups = [
        ("sm, form factor", Setup::load()),
        (
            "loop_sm, form factor",
            Setup::over(model.model().clone(), &counted),
        ),
        (
            "loop_sm, engine",
            Setup::over(model.model().clone(), &engine),
        ),
    ];
    let runs = setups.each_ref().map(|(name, setup)| {
        println!("{name}");
        let row = setup.row(ENGINE_ROW);
        sweep(&setup.integrand(row, ""), row, (40_000, 6), 1..6)
    });
    println!("{} virtual points in the five runs", counted.calls());
    let row = setups[0].1.row(ENGINE_ROW);
    for r in &runs[2].1 {
        let pull = r.seeds.pull(r.reference, row.quadrature_error.sigma_nlo);
        assert!(pull.abs() < 4.0, "{}: off by {pull:+.2} σ", r.name);
    }
    for (name, (other, _)) in setups.iter().map(|(n, _)| n).zip(&runs).skip(1) {
        let mut worst = [0.0_f64; 4];
        for (a, b) in other.iter().zip(&runs[0].0) {
            for (worst, part) in worst.iter_mut().zip(Part::ALL) {
                let (a, b) = (a.part(part).sigma, b.part(part).sigma);
                *worst = worst.max((a.value - b.value).abs() / b.error);
            }
        }
        println!("{name}: largest shift of B, V+I, R-D, K+P in errors {worst:?}");
        assert!(worst.iter().all(|&w| w < 1e-6), "{name}: {worst:?}");
    }
}

/// One row at any budget, from `NLO_DY_ROW`, `NLO_DY_NEVAL`, `NLO_DY_NITER`,
/// `NLO_DY_SEEDS` and `NLO_DY_FIRST_SEED`. `NLO_DY_CUT` replaces the technical cut of the
/// real part, and `NLO_DY_CARD` adds run card lines separated by `;`, with which the
/// reference no longer applies.
#[test]
#[ignore = "prints a budget study; minutes"]
fn budget_study() {
    let setup = Setup::load();
    let read = |name: &str, default: &str| std::env::var(name).unwrap_or(default.to_owned());
    let number = |name: &str, default: &str| read(name, default).parse::<usize>().unwrap();
    let first = number("NLO_DY_FIRST_SEED", "100") as u64;
    let seeds = first..first + number("NLO_DY_SEEDS", "5") as u64;
    let budget = (
        number("NLO_DY_NEVAL", "200000"),
        number("NLO_DY_NITER", "6"),
    );
    let row = setup.row(&read("NLO_DY_ROW", "m60_120_mu_mz"));
    let mut integrand = setup.integrand(row, &read("NLO_DY_CARD", "").replace(';', "\n"));
    if let Ok(cut) = std::env::var("NLO_DY_CUT") {
        integrand.set_technical_cut(cut.parse().unwrap());
    }
    sweep(&integrand, row, budget, seeds);
}

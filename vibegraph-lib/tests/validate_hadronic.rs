//! Extended validation: hadronic LO cross sections against banked MadGraph5
//! reference runs, assembled from the PDF luminosity, the compiled amplitude, the
//! run-card cuts, and VEGAS, and driven by the *same* run-card files, PDF set
//! (NNPDF23_lo_as_0130_qed / lhaid 247000) and fixed scale μF = m_Z MadGraph was
//! given.
//!
//! Every cross section here runs through the **general** hadronic path
//! ([`vibegraph::proton`]): the process's flavour-group decomposition convolved
//! over `(τ, y)` with a per-diagram multichannel inner map, one VEGAS grid per
//! `(group, diagram)` channel. There is no per-process integrand.
//!
//! Four reference runs are enforced: two σ(pp → e⁺e⁻) cards — default lepton
//! cuts, and the m_ll ∈ [60,120] window — σ(pp → ℓ⁺ℓ⁻ j) against the banked
//! `pp_to_llj_fixed` run, the one row with a coloured initial state, a three-body
//! final state, a jet cut and a strong coupling, and σ(pp → b b̄) against
//! `pp_to_bb_fixed`, the one whose hard process has no electroweak core at all
//! and whose `ŝ` floor therefore comes from a transverse cut rather than from a
//! lepton. Each row is measured over several seeds, because an under-sampled
//! region is reported confidently: a run that misses one returns a small
//! integral *and* a small error, which no single seed's pull can see.
//!
//! A fifth is measured and **not** enforced: σ(pp → ℓ⁺ℓ⁻ j) against
//! `pp_to_llj_dyn`, whose card is the enforced ℓℓj one with its three
//! `fixed_*_scale` switches turned off, so the kT-clustered per-event scale is
//! the only moving part in the chain. It carries a diagnosed disagreement; see
//! [`sigma_llj_dynamical_scale_vs_mg`].
//!
//! A pointwise integrand oracle pins the factors of the hadronic assembly — the
//! `(τ, y)` map and its Jacobian, the per-group parton luminosity, the group
//! amplitudes and the cut indicator — at fixed `(x₁, x₂, cosθ)` points against an
//! independent Python computation (`validation/madgraph/gen_dy_oracle.py`).
//!
//! Each gate writes its measurement to `target/validation-report/integrals/`
//! (see `common::report`), so the report table is assembled from what ran.
//!
//! Gated behind `extended-validation`; the σ tests need the fetched PDF set, the
//! banked reference JSON and the banked `pp_to_llj_fixed` run:
//!
//!     pixi run -e madgraph validate-hadronic
//!
//! Run it under `--profile release-debug` if invoking cargo directly: the ℓℓj
//! sweep is minutes optimised and hours unoptimised.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use common::report::{ChannelSummary, IntegralsRow, SeedResult, Stopwatch};
use common::seed_record::{SeedRecord, SeedRun};
use common::seeds::{combine, SeedMean};
use vibegraph::budget::{BlockAllocation, Budget, StopSignal};
use vibegraph::diagrams::EnumerationPool;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::hadronic::RunningCouplingReport;
use vibegraph::helas::eval::BoundAmplitude;
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::multiplicity::{
    multiplicity_groups, multiplicity_maps, MultiplicityGroups, MultiplicitySum,
};
use vibegraph::onshell::OnShellVeto;
use vibegraph::pdf::{PdfMember, PdfSet};
use vibegraph::phasespace::maps::{MapChoices, MapOptions, SplitAngle, TauMap};
use vibegraph::phasespace::GEV2_TO_PB;
use vibegraph::proton::{derive_flavor_groups, FlavorGroups, ProtonBeams, ProtonIntegrand};
use vibegraph::runcard::RunCard;
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::{EvaluatedModel, UFOModel};
use vibegraph::vegas::Chi2PerDof;

type V = LorentzVector<f64>;

const MU_F: f64 = 91.1880;
const SQRT_S_HAD: f64 = 13000.0;
const PDF_SET: &str = "NNPDF23_lo_as_0130_qed";

/// The Drell–Yan process both banked run cards were generated for.
const DY_PROCESS: &str = "p p > e+ e-";

/// The process of the banked `pp_to_llj_fixed` run, spelled as its `.mg5` script
/// spells it — the coupling orders included, since they set the diagram content.
const LLJ_PROCESS: &str = "p p > l+ l- j QCD=2 QED=2";

/// VEGAS budget of the Drell–Yan rows, per seed.
const DY_NEVAL: usize = 120_000;
const DY_NITER: usize = 12;
/// Points per survey iteration, and iterations, of the Drell–Yan channel-weight
/// adaptation.
const DY_ADAPT_SURVEY: usize = 20_000;
const DY_ADAPT_ITERS: usize = 6;
/// Independent seeds each Drell–Yan row is measured on, for the reason the ℓℓj
/// sweep gives below.
///
/// Five, so the χ²/dof the gate forms carries the four degrees of freedom
/// [`DY_MAX_CHI2_PER_DOF`] was calibrated on: `χ²/dof < 4` is a `0.30 %`
/// false-positive rate on four, against `1.8 %` on the two three seeds give.
const DY_SEEDS: &[u64] = &[20260719, 20260720, 20260721, 20260722, 20260723];

/// Independent seeds the ℓℓj cross section is measured on. Several runs rather
/// than one because an under-sampled region is reported as a confident number,
/// which one seed cannot distinguish from a converged one.
///
/// Five, and the same five the oracle-layer budget ladders sweep, so the scatter
/// this gate forms is the statistic [`LLJ_MAX_CHI2_PER_DOF`] is calibrated on
/// rather than a three-seed cousin of it. χ²/dof over three seeds carries two
/// degrees of freedom, which is wide enough that a converged row can post an
/// alarming value and a genuinely scattered one an unremarkable value.
const LLJ_SEEDS: &[u64] = &[20260730, 20260731, 20260732, 20260733, 20260734];
/// Points per survey iteration, and iterations, of the channel-weight adaptation.
const LLJ_ADAPT_SURVEY: usize = 8_000;
const LLJ_ADAPT_ITERS: usize = 5;
/// VEGAS budget per seed, chosen from a measured budget scan and not from cost
/// alone: the rung both ℓℓj rows have stopped moving on, over five seeds a rung.
///
/// `probe_llj_fixed_budget_ladder` reads `424.76` / `424.27` / `423.75` /
/// `424.01` pb at `75k` / `150k` / `300k` / `600k` (χ²/dof `1.15`, `0.55`,
/// `1.15`, `0.49`; the five seeds' standard deviation `0.20 %`, `0.097 %`,
/// `0.10 %`, `0.046 %` of σ against quoted errors of `0.19 %`, `0.13 %`,
/// `0.092 %`, `0.065 %`) against MadEvent's seed record `423.07 ± 0.90`, and
/// `probe_llj_dyn_budget_ladder` reads `416.18` / `415.65` / `415.29` /
/// `415.54` pb (χ²/dof `0.93`, `0.53`, `0.88`, `0.39`; standard deviation
/// `0.18 %`, `0.095 %`, `0.087 %`, `0.041 %` against quoted `0.19 %`, `0.13 %`,
/// `0.093 %`, `0.065 %`) against its `414.72 ± 0.90`. Five seeds are not
/// enough to read a rung-to-rung step against: at `150k` eighty seeds
/// (`probe_llj_fixed_scatter_guard_calibration`,
/// `probe_llj_dyn_scatter_guard_calibration`) put one seed's spread at
/// `0.123 %` and `0.125 %` of σ, `0.94` and `0.95` of its quoted error, where
/// the five gate seeds read `0.097 %` and `0.095 %`.
///
/// `150 000` rather than `75 000`: on both rows the lowest rung reads highest,
/// `+0.40 %` and `+0.35 %` from the reference against `+0.22 %` and `+0.20 %`
/// at `600k`, `1.9` and `1.7` standard errors of the two five-seed means apart;
/// from `150k` up no two rungs differ by more than `1.7`. Seed scatter is the
/// floor a precision argument does not get to cross.
///
/// The per-channel allocation floors at 512 points a channel, so the 24 pooled
/// `(group, diagram)` channels spend at least 12 288 evaluations an iteration
/// whatever this says.
const LLJ_NEVAL: usize = 150_000;
const LLJ_NITER: usize = 10;
/// Largest relative distance from the banked MadGraph σ the ℓℓj sweep may show.
///
/// Above MadEvent's own `0.21%` error on this row's seed record, which is the
/// floor: no agreement tighter than the reference's precision is meaningful.
/// Below the `1.0%` an under-converged budget produces, which is what it exists
/// to catch. The measured budget family reads `+0.40%`, `+0.28%`, `+0.16%`,
/// `+0.22%` over five seeds at 75 000 to 600 000, and eighty seeds at the gate
/// budget read `+0.23%` (`probe_llj_fixed_scatter_guard_calibration`). The
/// gate's own five seeds read `+0.28%`, which clears this bound by `1.8x`: an
/// offset of about `0.2%` that budget does not remove, plus seed scatter.
const LLJ_MAX_REL: f64 = 0.005;
/// The same bound for the *dynamical*-scale row, and now set at the same thing.
///
/// This row's residual used to be a systematic: the cluster scale was read in the
/// channel the sampler drew the point in, so σ depended on the channel partition
/// it was integrated with, and the row read `−0.68%`. Each point's integration
/// configuration is now drawn from its own squared amplitudes, and what is left
/// is `+0.23%` over the gate's five seeds at this budget (`χ²/dof 0.53`) and
/// `+0.21%` over eighty (`probe_llj_dyn_scatter_guard_calibration`), against a
/// seed record whose own error is `0.22%`.
///
/// `0.005` is that `0.22%` with headroom. The budget ladder is what says the
/// row is converged here rather than merely close: `416.18`, `415.65`,
/// `415.29`, `415.54` pb over five seeds at `75k`, `150k`, `300k` and `600k`
/// (`probe_llj_dyn_budget_ladder`) against the seed record's `414.72 ± 0.90`
/// — the lowest rung high, as on the fixed-scale row, and the three above it
/// inside a `0.09%` span, under half the reference's own error.
const LLJ_DYN_MAX_REL: f64 = 0.005;
/// Scatter the estimates are allowed about their own mean, in units of their
/// quoted errors. Measured over the same budget family, five seeds a rung,
/// worst rung first: `1.15`, `1.15`, `0.93`, `0.88`, `0.55`, `0.53`, `0.49`,
/// `0.39` across both ℓℓj ladders. Eighty seeds at the gate budget calibrate it
/// as the false-positive rate it is: over sixteen disjoint quintets each the
/// fixed-scale row reads `0.15`–`2.00` and the dynamical `0.14`–`2.02`, none
/// above `3.32`, the four-dof one-percent point
/// (`probe_llj_fixed_scatter_guard_calibration`,
/// `probe_llj_dyn_scatter_guard_calibration`).
///
/// Both gates that read this form it over [`LLJ_SEEDS`], which is the same
/// five-seed sweep those ladder rungs used, so the bound and the statistic it
/// bounds have the same number of degrees of freedom behind them.
const LLJ_MAX_CHI2_PER_DOF: f64 = 4.0;

/// Largest relative distance from the banked MadGraph σ a Drell–Yan row may show.
///
/// Asserted together with `|pull| < 3`, not instead of it. MadEvent's seed
/// records carry `0.020%` on the default card and `0.018%` on the m_ll window,
/// and this side's five-seed mean about `0.045%`, so the pull's denominator is
/// near `0.05%` and the pull is the binding bound, at about `0.15%`. This one
/// bounds what the pull cannot: a run whose quoted error is inflated — a seed
/// that caught a weight tail — shrinks the pull without moving σ any closer.
///
/// `0.005` is the measured reading with headroom: over the gate's five seeds
/// `+3.7e-4` and `+5.0e-4` (pull `+0.73` and `+1.06`), so the bound clears the
/// larger by `10x`, and it is the value every other σ row in this file is held
/// to.
const DY_MAX_REL: f64 = 0.005;
/// Scatter the seeds are allowed about their own mean, in units of their quoted
/// errors — the guard the scalar pull cannot be: a run that missed a region
/// reports a small integral *and* a small error. The gate's five seeds read
/// `0.80` and `0.16` on the two cards; like the
/// other rows' `χ²/dof < 4` it is a false-positive rate, `0.30%` on the four
/// degrees of freedom five seeds give.
const DY_MAX_CHI2_PER_DOF: f64 = 4.0;

fn validation_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph")
}

fn load_pdf_set() -> PdfSet {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/pdf")
        .join(PDF_SET);
    PdfSet::load(&dir, PDF_SET).unwrap_or_else(|e| {
        panic!(
            "cannot load PDF set {PDF_SET} from {}: {e}\n\
             run `pixi run -e madgraph fetch-pdf`",
            dir.display()
        )
    })
}

/// MadGraph's combined `(σ, Δσ)` in pb for a banked `madevent` run: fields 1 and
/// 2 of `SubProcesses/results.dat`, the same pair `gen_hadronic_sigma.sh` banks
/// into the Drell–Yan reference JSON. Read from the run rather than copied into
/// a committed file, so the number cannot drift from the run it came out of.
///
/// Where the bundle carries a seed record for the run's row
/// ([`common::seed_record`]), that record's seed-policy reading is MadGraph's
/// value instead, and the single run is not read.
fn banked_llj_sigma(run_dir: &Path) -> (f64, f64) {
    let row = run_dir
        .file_name()
        .expect("a run directory names its row")
        .to_string_lossy();
    if let Some(seeded) = common::seed_record::reference(&validation_dir().join("output"), &row) {
        return (seeded.mean(), seeded.err());
    }
    let path = run_dir.join("SubProcesses/results.dat");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {}: {e}\n\
             bank the run with `pixi run -e madgraph build-diagrams`",
            path.display()
        )
    });
    let mut fields = text.split_whitespace();
    let parse = |f: Option<&str>| -> f64 {
        f.and_then(|s| s.replace(['E', 'D'], "e").parse::<f64>().ok())
            .unwrap_or_else(|| panic!("cannot parse a cross section from {}", path.display()))
    };
    (parse(fields.next()), parse(fields.next()))
}

/// Banked MG σ ± Δσ for one run, or `None` when the reference JSON is absent.
///
/// The run's process directory is `output/dy13_<run>`; a seed record for that
/// row ([`common::seed_record`]) is read in place of the single run where the
/// bundle carries one.
fn banked(run: &str) -> Option<(f64, f64)> {
    if let Some(seeded) =
        common::seed_record::reference(&validation_dir().join("output"), &format!("dy13_{run}"))
    {
        return Some((seeded.mean(), seeded.err()));
    }
    let path = validation_dir().join("hadronic_sigma_reference.json");
    let text = std::fs::read_to_string(&path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let r = v.get(run)?;
    Some((
        r.get("sigma_pb")?.as_f64()?,
        r.get("sigma_err_pb")?.as_f64()?,
    ))
}

/// The flavour decomposition of one process under one run card.
fn groups_for(
    process: &str,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
) -> FlavorGroups {
    let opts = ParsingOptions::default();
    let proc_card = parse_proc_card(&format!("generate {process}"), &opts).expect("proc card");
    let sets = generate_from_proc_card(&proc_card, model).expect("enumeration");
    derive_flavor_groups(sets, model, evaluated, rc).expect("flavour groups")
}

/// What the rule-based channel composition chose, one entry per channel — the
/// summary the report reprints beside the cross section.
fn subsampler_summary(integ: &ProtonIntegrand<'_>) -> Vec<ChannelSummary> {
    integ
        .channel_ids()
        .iter()
        .zip(integ.channel_samplers())
        .map(|(id, s)| ChannelSummary {
            channel: format!("group {} channel {}", id.group, id.channel),
            sampler: s.clone(),
        })
        .collect()
}

/// One seed's `(σ, Δσ)` in pb through the general path, with the run card's own
/// scale prescription installed and the channel weights adapted on that seed's
/// own survey substream.
///
/// `expect_alpha_s` says whether the process's matrix element must carry the
/// strong coupling. It is asserted rather than observed: a QCD process whose
/// amplitude had lost its gluon vertex would integrate to a plausible number.
#[allow(clippy::too_many_arguments)]
fn run_seed(
    groups: &FlavorGroups,
    amps: &[BoundAmplitude<'_, f64>],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    set: &PdfSet,
    pdf: &PdfMember,
    rc: &RunCard,
    budget: (usize, usize, usize, usize),
    seed: u64,
    expect_alpha_s: bool,
    summary: &mut Vec<ChannelSummary>,
) -> (f64, f64) {
    run_seed_mapped(
        groups,
        amps,
        model,
        evaluated,
        set,
        pdf,
        rc,
        budget,
        seed,
        expect_alpha_s,
        summary,
        true,
    )
}

/// [`run_seed`] with the peripheral channels' fiducial transfer bound under the
/// caller's control, so what the bound is worth can be read off two runs that
/// differ in nothing else.
#[allow(clippy::too_many_arguments)]
fn run_seed_mapped(
    groups: &FlavorGroups,
    amps: &[BoundAmplitude<'_, f64>],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    set: &PdfSet,
    pdf: &PdfMember,
    rc: &RunCard,
    budget: (usize, usize, usize, usize),
    seed: u64,
    expect_alpha_s: bool,
    summary: &mut Vec<ChannelSummary>,
    bound_transfer: bool,
) -> (f64, f64) {
    run_seed_shaped(
        groups,
        amps,
        model,
        evaluated,
        set,
        pdf,
        rc,
        budget,
        seed,
        expect_alpha_s,
        summary,
        bound_transfer,
        ScaleShape::FixedAtMz,
    )
}

/// Where the integrand cuts a group's mirrored beam ordering.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MirroredCut {
    /// On the lab frame of the event the term is, as this crate integrates.
    Physical,
    /// On the configuration MadEvent 3.7.1 sampled the term from, which at
    /// unequal beams is not the event it writes: MadGraph's defect, emulated
    /// ([`ProtonIntegrand::emulate_madevent_mirrored_cut`]) so σ can be gated
    /// against its references.
    MadEvent,
}

/// What a run card's scale prescription must resolve to.
///
/// Asserted rather than observed. The fixed-scale and dynamical cards of the same
/// process differ in three booleans and in nothing else, so one read as the other
/// integrates a plausible cross section at the wrong scale. MadGraph's own two
/// numbers for `p p → ℓ⁺ℓ⁻ j` differ by `1.75%` — `415.42` against `422.84` —
/// which is three times the fixed-scale row's tolerance and well outside either
/// run's Monte-Carlo error, so the confusion would not be a small one.
#[derive(Clone, Copy)]
enum ScaleShape {
    /// Both scales pinned at [`MU_F`], applied once rather than per point.
    FixedAtMz,
    /// Recomputed on every event by the kT clustering, over channel forests
    /// derived from the process's own diagrams.
    PerEvent,
    /// Recomputed on every event from a closed form of the final-state
    /// momenta (`dynamical_scale_choice` 1 to 4), reading no merge graph.
    ClosedForm,
}

/// [`run_seed_mapped`] with the scale prescription's expected shape under the
/// caller's control.
#[allow(clippy::too_many_arguments)]
fn run_seed_shaped(
    groups: &FlavorGroups,
    amps: &[BoundAmplitude<'_, f64>],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    set: &PdfSet,
    pdf: &PdfMember,
    rc: &RunCard,
    budget: (usize, usize, usize, usize),
    seed: u64,
    expect_alpha_s: bool,
    summary: &mut Vec<ChannelSummary>,
    bound_transfer: bool,
    shape: ScaleShape,
) -> (f64, f64) {
    let (_, _, neval, niter) = budget;
    let integ = adapted_integrand(
        groups,
        amps,
        model,
        evaluated,
        set,
        pdf,
        rc,
        budget,
        seed,
        expect_alpha_s,
        summary,
        bound_transfer,
        shape,
        MapOptions::default(),
        MirroredCut::Physical,
    );
    let result = integ.integrate(neval, niter, seed);
    assert_no_scale_draw_fallbacks(&integ);
    result
}

/// The integrand [`run_seed_shaped`] integrates, under `maps`, with the run card's
/// scale prescription installed and checked against `shape` and the channel
/// weights adapted on `seed`'s survey substream: everything up to the VEGAS pass.
#[allow(clippy::too_many_arguments)]
fn adapted_integrand<'a>(
    groups: &'a FlavorGroups,
    amps: &'a [BoundAmplitude<'a, f64>],
    model: &UFOModel,
    evaluated: &'a EvaluatedModel,
    set: &PdfSet,
    pdf: &'a PdfMember,
    rc: &RunCard,
    budget: (usize, usize, usize, usize),
    seed: u64,
    expect_alpha_s: bool,
    summary: &mut Vec<ChannelSummary>,
    bound_transfer: bool,
    shape: ScaleShape,
    maps: MapOptions,
    mirrored_cut: MirroredCut,
) -> ProtonIntegrand<'a> {
    let (survey, adapt_iters, _, _) = budget;
    let mut integ = if bound_transfer {
        ProtonIntegrand::new_with_maps(
            groups,
            amps,
            evaluated,
            pdf,
            ProtonBeams::from_run_card(rc),
            MU_F,
            maps,
        )
    } else {
        assert_eq!(
            maps,
            MapOptions::default(),
            "the unbounded integrand is built under the default maps only"
        );
        ProtonIntegrand::new_unbounded(
            groups,
            amps,
            evaluated,
            pdf,
            ProtonBeams::from_run_card(rc),
            MU_F,
        )
    }
    .expect("hadronic integrand");
    if mirrored_cut == MirroredCut::MadEvent {
        integ.emulate_madevent_mirrored_cut();
    }
    let report = integ
        .use_run_card_scales(model, evaluated, rc, Some(&set.info.alpha_s))
        .expect("run card scale prescription compiles");
    assert_scale_report(&report, shape, expect_alpha_s);
    if summary.is_empty() {
        *summary = subsampler_summary(&integ);
    }
    integ.adapt_alphas(seed, survey, adapt_iters, 0.5);
    integ
}

/// The run card's scale prescription has the `shape` the reference run card
/// declares, and the matrix element depends on the strong coupling exactly when
/// `expect_alpha_s` says the process's diagram content does.
fn assert_scale_report(report: &RunningCouplingReport, shape: ScaleShape, expect_alpha_s: bool) {
    match shape {
        ScaleShape::FixedAtMz => {
            let constant = report.constant_scales.unwrap_or_else(|| {
                panic!("the reference run card no longer fixes both scales: {report:?}")
            });
            assert_eq!(
                (constant.mu_r, constant.mu_f),
                (MU_F, [MU_F, MU_F]),
                "the reference run card no longer fixes both scales at m_Z"
            );
        }
        ScaleShape::PerEvent => {
            assert!(
                report.constant_scales.is_none(),
                "the dynamical run card collapsed to a constant scale: {report:?}"
            );
            let channels = report
                .channels
                .expect("the clustering branch was given no channel forests");
            assert!(channels > 0, "the clustering branch has no channels");
        }
        ScaleShape::ClosedForm => {
            assert!(
                report.constant_scales.is_none(),
                "the dynamical run card collapsed to a constant scale: {report:?}"
            );
            assert!(
                report.channels.is_none(),
                "the closed-form scale was handed channel forests: {report:?}"
            );
        }
    }
    assert_eq!(
        report.depends_on_alpha_s, expect_alpha_s,
        "the matrix element's dependence on the strong coupling is not what this \
         process's diagram content implies"
    );
}

/// The per-point scale-configuration draw falls back to the sampling channel when
/// the squared amplitude it draws from is not finite, which is the only way a NaN
/// `AMP2` reaches production without saying anything. The counter exists to be
/// read; reading it after every pass is what makes the path loud.
fn assert_no_scale_draw_fallbacks(integ: &ProtonIntegrand<'_>) {
    assert_eq!(
        integ.scale_draw_fallbacks(),
        0,
        "the scale-configuration draw fell back to the sampling channel on {} points: \
         their squared amplitudes summed to something the draw could not normalise",
        integ.scale_draw_fallbacks(),
    );
}

/// σ(p p → e⁺e⁻) through the general hadronic path against a banked MadGraph run.
///
/// What it proves: the whole assembled chain — the `(τ, y)` map and its Jacobian,
/// the `x·f` luminosity, the flux and `2π` measure, the cut filter in the lab
/// frame, the flavour partition and both beam orderings — reproduces a measured
/// hadronic cross section, on real parton distributions and a real run card.
///
/// What it cannot see: anything specific to a coloured initial state or a
/// three-body final state. Drell–Yan has no gluon-initiated group, no peripheral
/// channel, no strong coupling and no jet cut, so the spacelike floor, the grid
/// `αs` and the three-body spine are all untouched by it — those are the ℓℓj
/// row's. Being a single scalar it is also blind to a mis-sampled region of small
/// measure, which the seed sweep and not the pull is what guards.
fn check_dy_run(run: &str, card: &str) {
    let clock = Stopwatch::start();
    let row = if run == DY_BEAMS_RUN {
        DY_BEAMS_ROW
    } else {
        "pp_to_ll"
    };
    let Some((mg, mg_err)) = banked(run) else {
        if common::manifest::unbundled_rows().contains(row) {
            eprintln!(
                "[{run}] AWAITING BUNDLE (the manifest marks row {row} bundled = false and this \
                 checkout has no reference for it, so no cell is written)"
            );
            return;
        }
        assert!(
            common::manifest::planned_rows().contains(row),
            "[{run}] no banked Drell-Yan reference, and the manifest does not declare row {row} \
             planned: bank it with `validation/madgraph/bank_seeded_sigma.sh`"
        );
        eprintln!(
            "[{run}] NOT YET BANKED (the manifest marks row {row} planned and neither a seed \
             record nor hadronic_sigma_reference.json carries a reference, so no cell is \
             written)"
        );
        return;
    };
    let card_path = validation_dir().join(card);
    let rc = RunCard::parse_file(&card_path).expect("parse run card");

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(DY_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    // The unequal-beam reference carries MadEvent's mirrored-ordering cut, a
    // registered deviation: σ is gated with that cut emulated, and this crate's
    // own σ is measured beside it and reported.
    let cut = if run == DY_BEAMS_RUN {
        MirroredCut::MadEvent
    } else {
        MirroredCut::Physical
    };
    let dy = DySetup {
        groups: &groups,
        amps: &amps,
        model: &model,
        evaluated: &evaluated,
        set: &set,
        pdf: &pdf,
        rc: &rc,
    };
    let mut summary = Vec::new();
    let runs = dy.seeds(run, mg, cut, &mut summary);

    let SeedMean {
        mean,
        err: mean_err,
        chi2_per_dof: chi2,
        ..
    } = combine(&runs);
    let combined = (mean_err * mean_err + mg_err * mg_err).sqrt();
    let pull = (mean - mg) / combined;
    let rel = mean / mg - 1.0;
    eprintln!(
        "[{run}] GATE vibegraph σ = {mean:.3} ± {mean_err:.3} pb ({} seeds, \
         χ²/dof = {chi2:.2}) | MG σ = {mg:.3} ± {mg_err:.3} pb | \
         pull = {pull:+.2} | rel = {rel:+.4}",
        runs.len()
    );

    let ok = pull.abs() < 3.0 && rel.abs() < DY_MAX_REL;
    let mut row = IntegralsRow::new(row, DY_PROCESS, "gate");
    if row.row == "pp_to_ll" {
        row = row.with_variant(run);
    }
    row.status = if ok && chi2 < DY_MAX_CHI2_PER_DOF {
        "pass"
    } else {
        "fail"
    };
    row.sigma_vg_pb = mean;
    row.sigma_vg_err_pb = mean_err;
    row.sigma_mg_pb = mg;
    row.sigma_mg_err_pb = mg_err;
    row.pull = pull;
    row.rel = rel;
    row.chi2_dof = chi2;
    row.seeds = runs.iter().map(|r| r.seed).collect();
    row.per_seed = runs.clone();
    row.neval = DY_NEVAL;
    row.niter = DY_NITER;
    row.subsampler = summary;
    if cut == MirroredCut::MadEvent {
        row.note = Some(dy.registered_deviation(run, (mg, mg_err), (mean, mean_err)));
    }
    row.duration_s = Some(clock.seconds());
    row.write();

    assert!(
        ok,
        "[{run}] σ disagreement: vibegraph {mean:.3}±{mean_err:.3} vs \
         MG {mg:.3}±{mg_err:.3} pb, pull = {pull:+.2}, rel = {rel:+.4}"
    );
    assert!(
        chi2 < DY_MAX_CHI2_PER_DOF,
        "[{run}] the seeds scatter by more than they claim: χ²/dof = {chi2:.2} over {runs:?}"
    );
}

/// What one Drell-Yan card's seeds are run on.
struct DySetup<'a> {
    groups: &'a FlavorGroups,
    amps: &'a [BoundAmplitude<'a, f64>],
    model: &'a UFOModel,
    evaluated: &'a EvaluatedModel,
    set: &'a PdfSet,
    pdf: &'a PdfMember,
    rc: &'a RunCard,
}

impl DySetup<'_> {
    /// [`DY_SEEDS`]' `(σ, Δσ)` at the Drell-Yan budget, each printed against the
    /// reference `mg`, with the mirrored ordering cut where `cut` says.
    fn seeds(
        &self,
        run: &str,
        mg: f64,
        cut: MirroredCut,
        summary: &mut Vec<ChannelSummary>,
    ) -> Vec<SeedResult> {
        let budget = (DY_ADAPT_SURVEY, DY_ADAPT_ITERS, DY_NEVAL, DY_NITER);
        DY_SEEDS
            .iter()
            .map(|&seed| {
                let integ = adapted_integrand(
                    self.groups,
                    self.amps,
                    self.model,
                    self.evaluated,
                    self.set,
                    self.pdf,
                    self.rc,
                    budget,
                    seed,
                    // Drell-Yan at this order carries no strong coupling; a matrix
                    // element that did would need one, and `pdlabel = lhapdf`
                    // refuses to supply it.
                    false,
                    summary,
                    true,
                    ScaleShape::FixedAtMz,
                    MapOptions::default(),
                    cut,
                );
                let (sigma, err) = integ.integrate(DY_NEVAL, DY_NITER, seed);
                assert_no_scale_draw_fallbacks(&integ);
                eprintln!(
                    "[{run} seed {seed} {cut:?} mirrored cut] vibegraph σ = {sigma:.3} ± \
                     {err:.3} pb | rel = {:+.4}",
                    sigma / mg - 1.0
                );
                SeedResult {
                    seed,
                    sigma_pb: sigma,
                    sigma_err_pb: err,
                }
            })
            .collect()
    }

    /// This crate's own σ, each ordering cut on its own lab frame, measured on the
    /// gate's seeds and reported against MadGraph `(mg, mg_err)` and against the
    /// MadEvent emulation `(emulated, emulated_err)`: the size of the registered
    /// deviation, as the line the gated row's note carries. Reported, never
    /// gated.
    fn registered_deviation(
        &self,
        run: &str,
        (mg, mg_err): (f64, f64),
        (emulated, emulated_err): (f64, f64),
    ) -> String {
        let own = combine(&self.seeds(run, mg, MirroredCut::Physical, &mut Vec::new()));
        let pull = |a: f64, ea: f64, b: f64, eb: f64| (a - b) / (ea * ea + eb * eb).sqrt();
        let line = format!(
            "registered deviation (MadGraph defect: MadEvent 3.7.1 cuts the mirrored beam \
             ordering on the configuration it sampled, dsample.f:181 before \
             super_auto_dsig_group_v4.inc:815-829; user, 2026-10-22): the gated sigma emulates \
             it; this crate's own sigma is {:.3} +- {:.3} pb (chi2/dof {:.2}), rel {:+.4} \
             (pull {:+.1}) against MadGraph's {mg:.3} +- {mg_err:.3} and rel {:+.4} (pull {:+.1}) \
             against the emulation's {emulated:.3} +- {emulated_err:.3}; info",
            own.mean,
            own.err,
            own.chi2_per_dof,
            own.mean / mg - 1.0,
            pull(own.mean, own.err, mg, mg_err),
            own.mean / emulated - 1.0,
            pull(own.mean, own.err, emulated, emulated_err),
        );
        eprintln!("[{run}] INFO {line}");
        line
    }
}

#[test]
fn sigma_default_cuts_vs_mg() {
    check_dy_run("default", "dy13_default_run_card.dat");
}

#[test]
fn sigma_mmll_window_vs_mg() {
    check_dy_run("mmll_60_120", "dy13_mmll_run_card.dat");
}

/// The manifest row, and the seed-record row, of Drell–Yan over `l = e, ta`.
const MIXED_MASS_ROW: &str = "pp_to_ll_etau";
const MIXED_MASS_RECORD: &str = "dy13_etau_default";

/// `p p > l+ l-` with the tau in the lepton multiparticle: one final-state
/// multiplicity holding two sets of outgoing masses.
const MIXED_MASS_PROC: &str = "define l+ = e+ ta+\ndefine l- = e- ta-\ngenerate p p > l+ l-\n";

/// Which of the two lepton masses a MadEvent `P` directory integrates.
///
/// MadEvent names a directory `P<N>_<initial>_<final>` after the first process of
/// its subprocess group, spelling each leg by the label the card wrote: a
/// multiparticle label (`ll`) stays a label, a particle prints its name. The seed
/// record carries no process line or PDG list per directory, so the final-state
/// token is the identification. MadGraph splits groups on every leg's mass, so a
/// directory's token names its mass: `ll` is the multiparticle label of the
/// massless-lepton group, whose first process was written with the label, and
/// `taptam` the tau group, whose process was written with the particle names. Any
/// other token is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LeptonPart {
    Light,
    Tau,
}

fn lepton_part_of(directory: &str) -> LeptonPart {
    match directory.rsplit('_').next() {
        Some("ll" | "epem" | "emep") => LeptonPart::Light,
        Some("taptam" | "tamtap") => LeptonPart::Tau,
        _ => panic!("cannot tell which lepton mass the directory {directory} integrates"),
    }
}

#[test]
fn lepton_part_follows_the_directory_names_madgraph_wrote() {
    assert_eq!(lepton_part_of("P1_qq_ll"), LeptonPart::Light);
    assert_eq!(lepton_part_of("P1_qq_taptam"), LeptonPart::Tau);
    assert_eq!(lepton_part_of("P1_qq_epem"), LeptonPart::Light);
    assert_eq!(lepton_part_of("P2_qq_taptam"), LeptonPart::Tau);
}

#[test]
#[should_panic(expected = "cannot tell which lepton mass the directory P1_qq_mupmum integrates")]
fn lepton_part_refuses_an_unknown_directory_name() {
    lepton_part_of("P1_qq_mupmum");
}

/// One seed's channel results summed per `P` directory: the directory's `(σ, Δσ)`
/// in pb, the errors in quadrature. `by_channel` keys are `P<dir>/G<tag>`
/// (`w<k>/P<dir>/G<tag>` in a window).
fn directory_sums(seed: &SeedRun) -> BTreeMap<String, (f64, f64)> {
    let mut sums: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for (key, channel) in &seed.by_channel {
        let directory = key
            .split('/')
            .find(|c| c.starts_with('P'))
            .unwrap_or_else(|| panic!("channel key {key} names no P directory"));
        let entry = sums.entry(directory.to_string()).or_default();
        entry.0 += channel.value_pb;
        entry.1 = entry.1.hypot(channel.err_pb);
    }
    sums
}

/// σ(p p → ℓ⁺ℓ⁻), ℓ = e, τ, through the sum over phase spaces, against MadEvent's
/// two `P` directories and its combined result.
///
/// The card's subprocesses differ in outgoing masses (the tau is massive, the
/// electron is not), so [`multiplicity_groups`] splits them into two parts and
/// [`MultiplicitySum`] integrates both. MadGraph keys its subprocess groups on
/// every leg's mass and so writes one `P` directory per mass. Compared: each
/// part's σ with the sum of the matching directory's channel results, and the
/// total with `SubProcesses/results.dat`. A total alone would hide two offsetting
/// errors; the per-directory comparison is what sees one part drifting.
///
/// Blind to: an error both sides share inside a part (the single-mass Drell–Yan
/// row covers the electron one), and to a mis-sampled region of small measure,
/// which five seeds and their χ²/dof, not a pull, guard.
///
/// The structure of the split (two parts, their masses, the two flavour sets) is
/// checked before the reference is looked for, so it holds without a banked run.
/// A checkout without the seed record passes over the measurement only while the
/// manifest marks the row `bundled = false`, as every banked gate does; on a
/// bundled row an absent record fails. The three cells gate on |pull| < 3,
/// |rel| < 0.005 and the seeds' χ²/dof < 4. Beside them a known-wrong control is
/// printed and asserted: the ta directory read against the e part (a massless
/// tau) must be outside those bounds, so the comparison provably sees the tau
/// mass.
#[test]
fn sigma_mixed_outgoing_masses_vs_mg() {
    let clock = Stopwatch::start();
    let rc = RunCard::parse_file(&validation_dir().join("dy13_default_run_card.dat"))
        .expect("parse run card");
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let mta = evaluated.mass(model.particle_id("ta-").expect("ta-"));
    assert!(
        mta > 1.0,
        "the default Standard Model's tau is massive: {mta}"
    );

    let parsed = parse_proc_card(MIXED_MASS_PROC, &ParsingOptions::default()).expect("proc card");
    let MultiplicityGroups { groups, vetoes } =
        multiplicity_groups(&parsed, &model, &evaluated, &rc, EnumerationPool::Serial)
            .expect("a card of mixed outgoing masses decomposes");
    assert_eq!(groups.len(), 2, "one part per set of outgoing masses");
    for (part, masses) in groups.iter().zip([[0.0, 0.0], [mta, mta]]) {
        assert!(part.groups().iter().all(|g| g.final_masses() == masses));
    }
    // A massless tau has the e part's matrix element and phase space, which is
    // what lets the e part's σ stand in for the ta part on massless channels: the
    // two parts carry the same groups, members and diagram content, and differ in
    // the outgoing mass alone.
    assert_eq!(groups[0].groups().len(), groups[1].groups().len());
    for (e_group, ta_group) in groups[0].groups().iter().zip(groups[1].groups()) {
        assert_eq!(e_group.members().len(), ta_group.members().len());
        assert_eq!(e_group.diagrams().len(), ta_group.diagrams().len());
        assert_eq!(e_group.evaluator().n_in(), ta_group.evaluator().n_in());
    }

    let Some(record) =
        common::seed_record::read(&validation_dir().join("output"), MIXED_MASS_RECORD)
    else {
        if common::manifest::unbundled_rows().contains(MIXED_MASS_ROW) {
            eprintln!(
                "[{MIXED_MASS_ROW}] AWAITING BUNDLE (the manifest marks this row bundled = false \
                 and this checkout has no seed record for {MIXED_MASS_RECORD}; the split into two \
                 parts is checked, no cell is written)"
            );
            return;
        }
        vibegraph::validation::require(
            "sigma_mixed_outgoing_masses_vs_mg",
            "a banked seed record",
            MIXED_MASS_RECORD,
        );
    };
    let [mg_light, mg_tau] = mixed_mass_directory_means(&record);
    let mg_total = record.reference();

    let ([light_runs, tau_runs], total_runs) =
        mixed_mass_runs(&groups, &vetoes, &model, &evaluated, &rc);

    let comparisons = [
        ("e_part", &light_runs, mg_light.mean, mg_light.err, true),
        ("ta_part", &tau_runs, mg_tau.mean, mg_tau.err, true),
        ("total", &total_runs, mg_total.mean(), mg_total.err(), true),
        // Known-wrong control, not a manifest cell: the ta directory read against
        // the e part, which is the ta part integrated on massless channels (the
        // structure assertion above pins that the two bind the same content).
        (
            "ta_part_on_massless_channels",
            &light_runs,
            mg_tau.mean,
            mg_tau.err,
            false,
        ),
    ];
    let mut failures = Vec::new();
    for (variant, runs, mg, mg_err, gated) in comparisons {
        let seeds = combine(runs);
        let SeedMean {
            mean,
            err,
            chi2_per_dof: chi2,
            ..
        } = seeds;
        let pull = seeds.pull(mg, mg_err);
        let rel = mean / mg - 1.0;
        let within = pull.abs() < 3.0 && rel.abs() < DY_MAX_REL && chi2 < DY_MAX_CHI2_PER_DOF;
        eprintln!(
            "[{MIXED_MASS_ROW} {variant}] vibegraph σ = {mean:.3} ± {err:.3} pb ({} seeds, χ²/dof \
             = {chi2:.2}) | MadEvent σ = {mg:.3} ± {mg_err:.3} pb | pull = {pull:+.2} | rel = \
             {rel:+.4} | {}: {}",
            runs.len(),
            if gated { "gate" } else { "control" },
            if within {
                "within the gate's tolerance"
            } else {
                "outside the gate's tolerance"
            }
        );
        if !gated {
            // The comparison must see the tau mass: the control has to miss the
            // ta directory by more than the gate's bounds.
            if pull.abs() < 3.0 || rel.abs() < DY_MAX_REL {
                failures.push(format!(
                    "{variant} is not seen as wrong (pull {pull:+.2}, rel {rel:+.4})"
                ));
            }
            continue;
        }
        if !within {
            failures.push(format!(
                "{variant}: pull {pull:+.2}, rel {rel:+.4}, χ²/dof {chi2:.2}"
            ));
        }
        let mut row =
            IntegralsRow::new(MIXED_MASS_ROW, "p p > l+ l-", "gate").with_variant(variant);
        row.status = if within { "pass" } else { "fail" };
        row.sigma_vg_pb = mean;
        row.sigma_vg_err_pb = err;
        row.sigma_mg_pb = mg;
        row.sigma_mg_err_pb = mg_err;
        row.pull = pull;
        row.rel = rel;
        row.chi2_dof = chi2;
        row.seeds = runs.iter().map(|r| r.seed).collect();
        row.per_seed = runs.clone();
        row.neval = DY_NEVAL;
        row.niter = DY_NITER;
        row.duration_s = Some(clock.seconds());
        row.write();
    }
    assert!(failures.is_empty(), "[{MIXED_MASS_ROW}] {failures:?}");
}

/// MadEvent's two `P` directories of the mixed-mass record, the massless one
/// first, each read under the seed policy over the seeds at the record's budget.
fn mixed_mass_directory_means(record: &SeedRecord) -> [SeedMean; 2] {
    assert!(
        !record.validated_ew,
        "[{MIXED_MASS_RECORD}] the per-directory values read are MadEvent's reported ones"
    );
    let mut directories: BTreeMap<LeptonPart, Vec<(f64, f64)>> = BTreeMap::new();
    for seed in record.at_budget() {
        let sums = directory_sums(seed);
        assert_eq!(
            sums.len(),
            2,
            "[{MIXED_MASS_RECORD}] seed {} holds P directories {:?}; one per lepton mass is expected",
            seed.iseed,
            sums.keys().collect::<Vec<_>>()
        );
        let dir_total: f64 = sums.values().map(|v| v.0).sum();
        eprintln!(
            "[{MIXED_MASS_RECORD} seed {}] directories {:?} sum {dir_total:.3} pb | results.dat \
             {:.3} pb",
            seed.iseed, sums, seed.reported_pb
        );
        let mut seen = BTreeMap::new();
        for (dir, v) in &sums {
            assert!(
                seen.insert(lepton_part_of(dir), *v).is_none(),
                "two directories integrate the same lepton mass: {:?}",
                sums.keys().collect::<Vec<_>>()
            );
        }
        for (kind, v) in seen {
            directories.entry(kind).or_default().push(v);
        }
    }
    [LeptonPart::Light, LeptonPart::Tau].map(|k| combine(&directories[&k]))
}

/// This crate's side of the mixed-mass row: the card's parts integrated as one
/// [`MultiplicitySum`] over [`DY_SEEDS`], built as the CLI builds it (the parts'
/// shared maps, their on-shell vetoes, the run card's scales), with each part's σ
/// per seed, the massless part first, and the total's.
fn mixed_mass_runs(
    groups: &[FlavorGroups],
    vetoes: &[Vec<Option<OnShellVeto>>],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    rc: &RunCard,
) -> ([Vec<SeedResult>; 2], Vec<SeedResult>) {
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<Vec<BoundAmplitude<f64>>> = groups
        .iter()
        .map(|part| {
            part.groups()
                .iter()
                .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), evaluated))
                .collect()
        })
        .collect();
    let beams = ProtonBeams::from_run_card(rc);
    let maps = multiplicity_maps(groups, evaluated, beams.sqrt_s(), MapOptions::default());

    let mut part_runs: [Vec<SeedResult>; 2] = Default::default();
    let mut total_runs = Vec::new();
    for &seed in DY_SEEDS {
        let mut parts = Vec::new();
        for ((part_groups, part_amps), part_vetoes) in groups.iter().zip(&amps).zip(vetoes) {
            let mut integ = ProtonIntegrand::new_with_maps(
                part_groups,
                part_amps,
                evaluated,
                &pdf,
                beams,
                rc.dsqrt_q2fact1,
                maps,
            )
            .expect("hadronic integrand");
            integ.use_onshell_veto(part_vetoes, evaluated);
            let report = integ
                .use_run_card_scales(model, evaluated, rc, Some(&set.info.alpha_s))
                .expect("run card scale prescription compiles");
            // The default Drell-Yan card, as `pp_to_ll` reads it: both scales fixed
            // at m_Z and no strong coupling in the matrix element.
            assert_scale_report(&report, ScaleShape::FixedAtMz, false);
            parts.push(integ);
        }
        let mut sum = MultiplicitySum::new(parts);
        sum.adapt_alphas(seed, DY_ADAPT_SURVEY, DY_ADAPT_ITERS, 0.5);
        let (per_channel, total, report) = sum.adapt_grids_budget(
            Budget::Fixed {
                neval: DY_NEVAL,
                niter: DY_NITER,
            },
            BlockAllocation::ByAlpha,
            seed,
            &StopSignal::default(),
        );
        for (runs, part) in part_runs
            .iter_mut()
            .zip(sum.part_results(&per_channel, report.iterations))
        {
            runs.push(SeedResult {
                seed,
                sigma_pb: part.integral * GEV2_TO_PB,
                sigma_err_pb: part.std_dev * GEV2_TO_PB,
            });
        }
        total_runs.push(SeedResult {
            seed,
            sigma_pb: total.integral * GEV2_TO_PB,
            sigma_err_pb: total.std_dev * GEV2_TO_PB,
        });
        eprintln!(
            "[{MIXED_MASS_ROW} seed {seed}] parts {:.3} / {:.3} pb, total {:.3} pb",
            part_runs[0].last().unwrap().sigma_pb,
            part_runs[1].last().unwrap().sigma_pb,
            total_runs.last().unwrap().sigma_pb
        );
    }
    (part_runs, total_runs)
}

/// The run name and manifest row of the unequal-beam Drell-Yan cross section.
const DY_BEAMS_RUN: &str = "beams_6500_4000";
const DY_BEAMS_ROW: &str = "pp_to_ll_beams_6500_4000";

/// σ(p p → e⁺e⁻) between proton beams of 6500 and 4000 GeV, against MadGraph's run
/// on the same card apart from `ebeam2`.
///
/// The integrand takes its beams from the card, so this is the one σ comparison
/// that sees `2√(E₁E₂)`, the parton energies `x_i E_i` and the lab boost.
///
/// **A registered deviation.** MadEvent 3.7.1 cuts a group's mirrored beam
/// ordering on the configuration it sampled rather than on the event it writes,
/// which at `E₁ ≠ E₂` is the lab frame displaced by `ln(E₁/E₂)` in rapidity
/// ([`ProtonIntegrand::emulate_madevent_mirrored_cut`]). This crate keeps the
/// correct cut. The gated σ is integrated with MadEvent's cut emulated; this
/// crate's own σ is measured on the same seeds and reported in the row's note,
/// against MadGraph and against the emulation — about `+5.3 %` above MadGraph on
/// this card. Exchanging the beams leaves this crate's σ unchanged and not
/// MadGraph's.
///
/// What the gate cannot see: the emulation replaces the mirrored ordering's
/// production cut, so a defect in that cut alone is invisible to it. The reported
/// σ sees one, at the deviation's own scale; pointwise it is pinned by
/// `exchanging_unequal_beam_energies_reflects_the_integrand` in `proton.rs`.
///
/// Reports `NOT YET BANKED` and writes no cell while the manifest marks the row
/// `planned` and no reference exists; a reference that exists is gated.
#[test]
fn sigma_unequal_beams_vs_mg() {
    check_dy_run(DY_BEAMS_RUN, "dy_beams_6500_4000_run_card.dat");
}

/// Partonic-CM external momenta `[q, q̄, e⁺, e⁻]` of a back-to-back dilepton
/// configuration at `(√ŝ, cosθ)`, beams along ±z and the azimuth fixed — the
/// configuration `gen_dy_oracle.py` evaluates MadGraph's standalone matrix
/// element at. Built here rather than taken from the library, so the two sides of
/// the comparison construct the point independently.
fn dilepton_cm(sqrt_shat: f64, cos_theta: f64) -> Vec<V> {
    let half = sqrt_shat / 2.0;
    let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
    vec![
        V::new(half, 0.0, 0.0, half),
        V::new(half, 0.0, 0.0, -half),
        V::new(half, half * sin_theta, 0.0, half * cos_theta),
        V::new(half, -half * sin_theta, 0.0, -half * cos_theta),
    ]
}

/// The same configuration in the lab frame, the frame the cut filter reads: the
/// beams at their momentum fractions and the leptons boosted along z by the
/// parton system's rapidity.
fn dilepton_lab(cm: &[V], x1: f64, x2: f64) -> Vec<V> {
    let beta = (x1 - x2) / (x1 + x2);
    let gamma = 1.0 / (1.0 - beta * beta).sqrt();
    let boost = |p: &V| {
        V::new(
            gamma * (p.e() + beta * p.pz()),
            p.px(),
            p.py(),
            gamma * (p.pz() + beta * p.e()),
        )
    };
    let e_beam = SQRT_S_HAD / 2.0;
    vec![
        V::new(x1 * e_beam, 0.0, 0.0, x1 * e_beam),
        V::new(x2 * e_beam, 0.0, 0.0, -x2 * e_beam),
        boost(&cm[2]),
        boost(&cm[3]),
    ]
}

/// Pointwise integrand oracle: at ~10 pinned `(x₁, x₂, cosθ)` points (including
/// two straddling the pT_ℓ = 10 GeV cut boundary), the factors of vibegraph's
/// hadronic assembly must match an independent Python oracle (LHAPDF `xfxQ2` ×
/// MadGraph standalone |M|²) to ≤ 1e-9 relative. Regenerate the oracle with
/// `pixi run -e madgraph generate-dy-oracle`.
///
/// The factors compared are the ones that belong to the *physics* of the point
/// and not to a phase-space map: the `(τ, y)` outer map's `x₁, x₂, √ŝ` and its
/// Jacobian, each flavour group's summed parton luminosity over both beam
/// orderings, each group's `|M(q)|²` at the point, and the cut indicator on the
/// lab-frame configuration.
///
/// What it deliberately does not compare is the assembled integrand value. The
/// oracle's `phat` and `value` columns carry the flat-`cosθ` two-body measure the
/// bespoke Drell–Yan map used; the general path draws the same physical point
/// through a per-diagram multichannel whose weight is a sampling density, so the
/// two assembled values differ by exactly that ratio and agreeing on it would
/// test the ratio rather than the integrand. The two paths' assembled values meet
/// after integration, which is what the σ gates above are.
///
/// It is also blind to anything the mirrored beam ordering does pointwise: the
/// oracle's luminosity is the unordered pair `q(x₁)q̄(x₂) + q̄(x₁)q(x₂)` against a
/// single `|M(q)|²`, which is right only once the polar angle is integrated over.
/// `lum` here is therefore this crate's direct luminosity at `(x₁, x₂)` plus at
/// `(x₂, x₁)`, which pins every density read, and the mirror term's luminosity
/// is asserted equal to the direct one at the point, as the exchanged event
/// reads each parton at its own fraction.
#[test]
fn pointwise_integrand_oracle() {
    let oracle_path = validation_dir().join("dy_integrand_oracle.json");
    let text = std::fs::read_to_string(&oracle_path).unwrap_or_else(|e| {
        panic!(
            "missing {}: {e}\n run `pixi run -e madgraph generate-dy-oracle`",
            oracle_path.display()
        )
    });
    let oracle: serde_json::Value = serde_json::from_str(&text).unwrap();
    let points = oracle["points"].as_array().expect("points array");

    // Bind vibegraph with MadGraph's exact param card (committed alongside the
    // oracle) so the |M|² comparison is at rounding level, not the ~1e-3 param
    // floor.
    let model = common::sm_model();
    let card_path = validation_dir().join(
        oracle["param_card"]
            .as_str()
            .unwrap_or("dy13_param_card.dat"),
    );
    let card = std::fs::read_to_string(&card_path)
        .ok()
        .and_then(|s| s.parse::<ParamCard>().ok())
        .expect("parse committed param card");
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();

    let rc = RunCard::parse_file(&validation_dir().join("dy13_default_run_card.dat")).unwrap();
    let groups = groups_for(DY_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();
    let integ = ProtonIntegrand::new(
        &groups,
        &amps,
        &evaluated,
        &pdf,
        ProtonBeams::from_run_card(&rc),
        MU_F,
    )
    .expect("hadronic integrand");

    // The oracle's two coupling classes, located by the flavour content of the
    // groups rather than by group order, so a reordering of the decomposition
    // cannot silently swap which |M|² is compared against which.
    let is_up = |g: &vibegraph::proton::FlavorGroup| {
        g.members()
            .iter()
            .all(|m| matches!(m.incoming[0].abs(), 2 | 4))
    };
    let up = groups
        .groups()
        .iter()
        .position(is_up)
        .expect("up-type group");
    let down = groups
        .groups()
        .iter()
        .position(|g| !is_up(g))
        .expect("down-type group");
    assert_eq!(
        groups.groups().len(),
        2,
        "Drell-Yan decomposes into two coupling classes"
    );

    let mut scratch: Vec<_> = amps.iter().map(|a| a.scratch_space()).collect();

    const TOL: f64 = 1e-9;
    let rel = |a: f64, b: f64| (a - b).abs() / b.abs().max(1e-30);
    let mut worst = 0.0f64;

    assert!(
        rel(integ.tau_min(), oracle["tau_min"].as_f64().unwrap()) <= TOL,
        "the tau map's lower support moved: {} vs oracle {}",
        integ.tau_min(),
        oracle["tau_min"]
    );

    for (i, p) in points.iter().enumerate() {
        let u: Vec<f64> = p["u"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let g = |k: &str| p[k].as_f64().unwrap();

        // The outer map takes the oracle's first two coordinates; its third is the
        // bespoke map's `cosθ = 2u₃ − 1`, which the oracle also banks directly.
        let outer = integ.outer_point(&u);
        let cos_theta = g("cos_theta");
        let cm = dilepton_cm(outer.sqrt_shat, cos_theta);
        let lab = dilepton_lab(&cm, outer.x1, outer.x2);

        let lum = |gi: usize| {
            let g = &groups.groups()[gi];
            let [direct, mirror] = g.luminosity(&pdf, outer.x1, outer.x2, [MU_F, MU_F]);
            assert_eq!(mirror, direct, "group {gi}: the mirror term's luminosity");
            direct + g.luminosity(&pdf, outer.x2, outer.x1, [MU_F, MU_F])[0]
        };
        let m2 = |gi: usize, scratch: &mut Vec<_>| amps[gi].eval_m2(&cm, &mut scratch[gi]);

        assert_eq!(
            groups.groups()[0].cuts().pass(&lab),
            p["pass"].as_bool().unwrap(),
            "cut indicator, point {i}"
        );
        for (name, got, want) in [
            ("x1", outer.x1, g("x1")),
            ("x2", outer.x2, g("x2")),
            ("sqrt_shat", outer.sqrt_shat, g("sqrt_shat")),
            ("jac", outer.jac, g("jac")),
            ("lum_up", lum(up), g("lum_up")),
            ("lum_down", lum(down), g("lum_down")),
            ("m2_up", m2(up, &mut scratch), g("m2_up")),
            ("m2_down", m2(down, &mut scratch), g("m2_down")),
        ] {
            let r = rel(got, want);
            worst = worst.max(r);
            assert!(
                r <= TOL,
                "point {i} factor '{name}': vibegraph {got:.12e} vs oracle {want:.12e}, \
                 rel = {r:.2e} > {TOL:.0e}"
            );
        }
    }
    eprintln!(
        "[pointwise oracle] {} points, worst rel = {worst:.2e}",
        points.len()
    );
}

/// σ(p p → ℓ⁺ℓ⁻ j) at a fixed scale, through the general hadronic path, against
/// the banked `pp_to_llj_fixed` MadGraph run.
///
/// This is the only cross section here for a process with a coloured initial
/// state, a three-body final state, a jet cut and a strong coupling — everything
/// the Drell–Yan rows above are blind to. The comparison is against MadGraph's
/// own number for the same cards: the same proc card content, the same run card
/// file, the same PDF set and the same fixed scales.
///
/// **Several seeds, not one.** A run that under-samples a region reports a
/// confidently wrong integral with a small error rather than a large one — the
/// missed region is missing from the variance as much as from the integral — so
/// a single seed agreeing is not evidence. The runs are compared individually
/// and through their mean under the seed policy ([`combine`]), and it is the
/// mean the gate is on.
///
/// What it cannot see: anything the cross section integrates over. A per-diagram
/// phase, a colour-flow relabelling and a helicity-by-helicity error all leave
/// `Σ|M|²` and hence σ alone — those are pinned at the amplitude level by
/// `amplitude_oracle`. It also cannot separate the
/// phase-space map from the matrix element: a map whose weight and density were
/// both wrong by one factor would integrate correctly.
/// What the fiducial transfer bound is worth on the one enforced row whose map it
/// narrows.
///
/// The peripheral channels of `p p → ℓ⁺ℓ⁻ j` draw their momentum transfer over the
/// window `t ≤ −pT_min²` rather than up to the collinear edge, which is where the
/// jet cut stops accepting anyway. Both maps are unbiased estimators of the same
/// `σ̂` — the bound narrows support the cuts already reject — so the comparison
/// reads two things: the quoted error per seed, which is what the bound buys, and
/// the agreement of the two means, which is what says the narrowing renounced
/// nothing the integrand lives on.
///
/// The same seeds and the same budget on both arms, so the difference is the map
/// and nothing else. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_fiducial_bound_on_llj_fixed() {
    let run_dir = validation_dir().join("output/pp_to_llj_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    eprintln!("── pp_to_llj_fixed: the fiducial transfer bound (MG {mg:.3} ± {mg_err:.3} pb) ──");
    for bound in [true, false] {
        let mut summary = Vec::new();
        let mut runs: Vec<SeedResult> = Vec::new();
        for &seed in LLJ_SEEDS {
            let (sigma, err) = run_seed_mapped(
                &groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                &rc,
                (LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, LLJ_NEVAL, LLJ_NITER),
                seed,
                true,
                &mut summary,
                bound,
            );
            runs.push(SeedResult {
                seed,
                sigma_pb: sigma,
                sigma_err_pb: err,
            });
        }
        let SeedMean {
            mean,
            err: mean_err,
            chi2_per_dof: chi2,
            ..
        } = combine(&runs);
        let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
        eprintln!(
            "  bound {:>3}: σ = {mean:.4} ± {mean_err:.4} pb (χ²/dof {chi2:.2}) | rel {:+.4} | \
             pull {pull:+.2} | per seed {}",
            if bound { "on" } else { "off" },
            mean / mg - 1.0,
            runs.iter()
                .map(|r| format!("{:.3}±{:.3}", r.sigma_pb, r.sigma_err_pb))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}

#[test]
fn sigma_llj_fixed_scale_vs_mg() {
    let clock = Stopwatch::start();
    let run_dir = validation_dir().join("output/pp_to_llj_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).unwrap_or_else(|e| {
        panic!(
            "cannot read the banked run card at {}: {e}\n\
             bank the run with `pixi run -e madgraph build-diagrams`",
            run_dir.display()
        )
    });
    let (mg, mg_err) = banked_llj_sigma(&run_dir);

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    let mut summary = Vec::new();
    let mut runs: Vec<SeedResult> = Vec::new();
    for &seed in LLJ_SEEDS {
        let (sigma, err) = run_seed(
            &groups,
            &amps,
            &model,
            &evaluated,
            &set,
            &pdf,
            &rc,
            (LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, LLJ_NEVAL, LLJ_NITER),
            seed,
            // A QCD ℓℓj matrix element must carry the strong coupling; one that
            // did not would be missing its gluon vertex.
            true,
            &mut summary,
        );
        eprintln!(
            "[llj_fixed seed {seed}] vibegraph σ = {sigma:.3} ± {err:.3} pb | \
             rel = {:+.4} | pull = {:+.2}",
            sigma / mg - 1.0,
            (sigma - mg) / (err * err + mg_err * mg_err).sqrt()
        );
        runs.push(SeedResult {
            seed,
            sigma_pb: sigma,
            sigma_err_pb: err,
        });
    }

    let SeedMean {
        mean,
        err: mean_err,
        chi2_per_dof: chi2,
        ..
    } = combine(&runs);
    let combined = (mean_err * mean_err + mg_err * mg_err).sqrt();
    let pull = (mean - mg) / combined;
    let rel = mean / mg - 1.0;
    eprintln!(
        "[llj_fixed] GATE vibegraph σ = {mean:.3} ± {mean_err:.3} pb ({} seeds, \
         χ²/dof = {chi2:.2}) | MG σ = {mg:.3} ± {mg_err:.3} pb | \
         pull = {pull:+.2} | rel = {rel:+.4}",
        runs.len()
    );

    let ok = pull.abs() < 3.0 && rel.abs() < LLJ_MAX_REL && chi2 < LLJ_MAX_CHI2_PER_DOF;
    let mut row = IntegralsRow::new("pp_to_llj_fixed", LLJ_PROCESS, "gate");
    row.status = if ok { "pass" } else { "fail" };
    row.sigma_vg_pb = mean;
    row.sigma_vg_err_pb = mean_err;
    row.sigma_mg_pb = mg;
    row.sigma_mg_err_pb = mg_err;
    row.pull = pull;
    row.rel = rel;
    row.chi2_dof = chi2;
    row.seeds = runs.iter().map(|r| r.seed).collect();
    row.per_seed = runs.clone();
    row.neval = LLJ_NEVAL;
    row.niter = LLJ_NITER;
    row.subsampler = summary;
    row.note = Some(
        "five seeds at 150k in this layer, the same five the oracle-layer budget \
         ladder sweeps, so the chi2/dof formed here is the statistic its bound was \
         calibrated on; the ladder itself is oracle-layer"
            .to_string(),
    );
    row.duration_s = Some(clock.seconds());
    row.write();

    assert!(
        pull.abs() < 3.0,
        "[llj_fixed] σ disagreement: vibegraph {mean:.3}±{mean_err:.3} vs \
         MG {mg:.3}±{mg_err:.3} pb, pull = {pull:+.2}"
    );
    assert!(
        rel.abs() < LLJ_MAX_REL,
        "[llj_fixed] σ disagreement: vibegraph {mean:.3}±{mean_err:.3} vs \
         MG {mg:.3}±{mg_err:.3} pb, rel = {rel:+.4} > {LLJ_MAX_REL}"
    );
    assert!(
        chi2 < LLJ_MAX_CHI2_PER_DOF,
        "[llj_fixed] the seeds scatter by more than they claim: \
         χ²/dof = {chi2:.2} over {runs:?}"
    );
}

/// Seed sweep and budget ladder for the fixed-scale ℓℓj row — what says its
/// gate budget is a rung the estimator has stopped moving on rather than the
/// cheapest one that happens to agree.
///
/// The dynamical row has the same ladder next door
/// ([`probe_llj_dyn_budget_ladder`]); this one is its control, with the
/// per-event scale prescription out of the integrand. Five seeds a rung, so a
/// rung's χ²/dof is a statement about the estimator rather than about one seed.
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_fixed_budget_ladder() {
    let run_dir = validation_dir().join("output/pp_to_llj_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    eprintln!("── pp_to_llj_fixed: MG {mg:.3} ± {mg_err:.3} pb ──");
    for neval in [75_000usize, 150_000, 300_000, 600_000] {
        let mut summary = Vec::new();
        let mut runs: Vec<SeedResult> = Vec::new();
        for &seed in &[20260730u64, 20260731, 20260732, 20260733, 20260734] {
            let (sigma, err) = run_seed(
                &groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                &rc,
                (LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, neval, LLJ_NITER),
                seed,
                true,
                &mut summary,
            );
            runs.push(SeedResult {
                seed,
                sigma_pb: sigma,
                sigma_err_pb: err,
            });
        }
        let SeedMean {
            mean,
            err: mean_err,
            chi2_per_dof: chi2,
            ..
        } = combine(&runs);
        let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
        eprintln!(
            "  neval {neval:>7}: σ = {mean:.4} ± {mean_err:.4} pb (χ²/dof {chi2:.2}) | \
             rel {:+.4} | pull {pull:+.2} | per seed {}",
            mean / mg - 1.0,
            runs.iter()
                .map(|r| format!("{:.2}±{:.2}", r.sigma_pb, r.sigma_err_pb))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}

/// The accepted-point channel floor on the hadronic sampler: what it costs, what
/// coverage it realises, and the cross section it drives.
///
/// `p p > l+ l- j` is the narrow-split control for the same measurement the σ
/// gate's `probe_accepted_point_floor` takes on the `2 -> 6` rows: 24 channels
/// rather than hundreds, and an acceptance the draw-performance work measured at
/// 23.8% untrained. The five gate seeds at the gate budget, so the σ printed is
/// the statistic the row is enforced on. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_accepted_point_floor_hadronic() {
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};
    use vibegraph::phasespace::GEV2_TO_PB;

    let run_dir = validation_dir().join("output/pp_to_llj_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    eprintln!("-- pp_to_llj_fixed: MG {mg:.3} +- {mg_err:.3} pb, {LLJ_NEVAL} x {LLJ_NITER} --");
    let mut runs: Vec<SeedResult> = Vec::new();
    for &seed in LLJ_SEEDS {
        let mut integ = ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::from_run_card(&rc),
            MU_F,
        )
        .expect("hadronic integrand");
        integ
            .use_run_card_scales(&model, &evaluated, &rc, Some(&set.info.alpha_s))
            .expect("run card scale prescription compiles");
        integ.adapt_alphas(seed, LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, 0.5);
        let (_, result, spend) = integ.adapt_grids_budget(
            Budget::Fixed {
                neval: LLJ_NEVAL,
                niter: LLJ_NITER,
            },
            BlockAllocation::ByAlpha,
            seed,
            &StopSignal::default(),
        );
        let sigma_pb = result.integral * GEV2_TO_PB;
        let sigma_err_pb = result.std_dev * GEV2_TO_PB;
        eprintln!(
            "  seed {seed:>10}: sigma {sigma_pb:.4} +- {sigma_err_pb:.4} pb | rel {:+.4} \
             | chi2/dof {:6.2}",
            sigma_pb / mg - 1.0,
            Chi2PerDof(result.chi2_per_dof),
        );
        eprintln!("    {}", common::floor_coverage_line(&spend));
        runs.push(SeedResult {
            seed,
            sigma_pb,
            sigma_err_pb,
        });
    }
    let SeedMean {
        mean,
        err: mean_err,
        spread,
        chi2_per_dof: chi2,
        ..
    } = combine(&runs);
    let sd = spread * (runs.len() as f64).sqrt();
    eprintln!(
        "  -> 5-seed sigma {mean:.4} +- {mean_err:.4} pb (chi2/dof {chi2:.2}) | rel {:+.4} \
         | seed sd/sigma {:.4}",
        mean / mg - 1.0,
        sd / mean,
    );
}

/// What the α-survey budget buys on the hadronic sampler: the converged
/// selection weights, and the cross section they drive, as a function of
/// `n_survey`.
///
/// The fixed-energy sibling of this measurement is `probe_alpha_survey_budget` in
/// the σ gate; both estimators are the same Kleiss–Pittau one over separate code,
/// and the pair is what says a verdict about the survey budget is about the
/// estimator rather than about one implementation.
///
/// α is surveyed once per rung at a single seed and then held while five
/// independent seeds integrate under it — deliberately unlike the gate, which
/// re-surveys per seed. Holding α is what makes the seed spread a measurement of
/// the *integration* noise the rungs must be compared against, instead of folding
/// the survey's own noise back into it.
///
/// The second row carries no banked σ, so it contributes α stability only: it is
/// the several-hundred-channel hadronic case, where the survey cap binds hardest.
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_alpha_survey_budget_hadronic() {
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};
    use vibegraph::phasespace::GEV2_TO_PB;

    const SURVEYS: [usize; 4] = [10_000, 40_000, 160_000, 640_000];
    const SURVEY_ITERS: usize = 6;
    const SURVEY_SEED: u64 = 20260730;

    let run_dir = validation_dir().join("output/pp_to_llj_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");

    for (label, process, banked) in [
        ("pp_to_llj_fixed", LLJ_PROCESS, Some((mg, mg_err))),
        ("pp_to_lljj", "p p > l+ l- j j", None),
    ] {
        let groups = groups_for(process, &model, &evaluated, &rc);
        let amps: Vec<BoundAmplitude<f64>> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();
        match banked {
            Some((mg, mg_err)) => eprintln!(
                "── {label} ({process}): MG {mg:.3} ± {mg_err:.3} pb, \
                 driven at {LLJ_NEVAL} × {LLJ_NITER} ──"
            ),
            None => eprintln!("── {label} ({process}): no banked σ, α stability only ──"),
        }
        let mut converged: Vec<(usize, Vec<f64>)> = Vec::new();
        for n_survey in SURVEYS {
            let clock = Stopwatch::start();
            let mut integ = ProtonIntegrand::new(
                &groups,
                &amps,
                &evaluated,
                &pdf,
                ProtonBeams::from_run_card(&rc),
                MU_F,
            )
            .expect("hadronic integrand");
            integ
                .use_run_card_scales(&model, &evaluated, &rc, Some(&set.info.alpha_s))
                .expect("run card scale prescription compiles");
            let adaptation = integ.adapt_alphas(SURVEY_SEED, n_survey, SURVEY_ITERS, 0.5);
            let steps: Vec<String> = adaptation
                .trajectory
                .windows(2)
                .map(|w| format!("{:.2e}", l1_distance(&w[0], &w[1])))
                .collect();
            eprintln!(
                "  n_survey {n_survey:>7} ({:>4.0} s, {} channels): α steps (L1) {}",
                clock.seconds(),
                integ.channel_count(),
                steps.join(" "),
            );
            if let Some((mg, _)) = banked {
                let mut runs: Vec<SeedResult> = Vec::new();
                for &seed in LLJ_SEEDS {
                    let (_, result, spend) = integ.adapt_grids_budget(
                        Budget::Fixed {
                            neval: LLJ_NEVAL,
                            niter: LLJ_NITER,
                        },
                        BlockAllocation::ByAlpha,
                        seed,
                        &StopSignal::default(),
                    );
                    let sigma_pb = result.integral * GEV2_TO_PB;
                    let sigma_err_pb = result.std_dev * GEV2_TO_PB;
                    eprintln!(
                        "      seed {seed:>10}: σ {sigma_pb:.4} ± {sigma_err_pb:.4} pb \
                         | rel {:+.4} | χ²/dof {:6.2} | achieved_rel {:.5} \
                         | scaled_rel {:.5} (×{:.1})",
                        sigma_pb / mg - 1.0,
                        Chi2PerDof(result.chi2_per_dof),
                        spend.achieved_rel,
                        spend.scaled_rel,
                        spend.scaled_rel / spend.achieved_rel,
                    );
                    runs.push(SeedResult {
                        seed,
                        sigma_pb,
                        sigma_err_pb,
                    });
                }
                let SeedMean {
                    mean,
                    err: mean_err,
                    spread,
                    chi2_per_dof: chi2,
                    ..
                } = combine(&runs);
                let sd = spread * (runs.len() as f64).sqrt();
                let lo = runs.iter().map(|r| r.sigma_pb).fold(f64::MAX, f64::min);
                let hi = runs.iter().map(|r| r.sigma_pb).fold(f64::MIN, f64::max);
                eprintln!(
                    "    → 5-seed σ {mean:.4} ± {mean_err:.4} pb (χ²/dof {chi2:.2}) \
                     | rel {:+.4} | seed sd/σ {:.4} | full spread {:.4}",
                    mean / mg - 1.0,
                    sd / mean,
                    (hi - lo) / mean,
                );
            }
            converged.push((n_survey, integ.channel_alphas()));
        }
        report_alpha_stability(&converged);
    }
}

/// `Σⱼ |aⱼ − bⱼ|` between two selection-weight vectors: both sum to one, so this
/// is twice the total variation between the mixtures they define.
fn l1_distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum()
}

/// Each survey budget's converged α against the highest budget's, which is the
/// closest thing to the fixed point the experiment measures.
///
/// Three readings, because a wide split hides movement three ways: the L1
/// distance is the whole mixture's, `worst αⱼ ratio` is the largest *relative*
/// move over the channels that carry weight — a channel at `10⁻³` moving by half
/// is invisible in L1 — and the leading-channel shares say whether the mixture's
/// concentration itself moved.
fn report_alpha_stability(converged: &[(usize, Vec<f64>)]) {
    let Some((top_n, top)) = converged.last() else {
        return;
    };
    for (n, a) in converged {
        let carrying = |x: &f64| *x > 1e-6;
        let worst = a
            .iter()
            .zip(top)
            .filter(|(x, y)| carrying(x) || carrying(y))
            .map(|(x, y)| (x / y).max(y / x))
            .fold(0.0_f64, f64::max);
        let mut sorted = a.clone();
        sorted.sort_by(|p, q| q.partial_cmp(p).expect("selection weights are numbers"));
        eprintln!(
            "  α({n:>7}) vs α({top_n}): L1 {:.4e} | worst αⱼ ratio {worst:8.2} \
             | top-1 {:.4} | top-10 {:.4}",
            l1_distance(a, top),
            sorted[0],
            sorted.iter().take(10).sum::<f64>(),
        );
    }
}

/// The run whose card is `pp_to_llj_fixed`'s with the three `fixed_*_scale`
/// switches turned off, and nothing else changed.
const LLJ_DYN_RUN: &str = "pp_to_llj_dyn";

/// The Drell–Yan run the draw-cost probe prices alongside the `ℓ⁺ℓ⁻ j` one.
const DY_DRAW_RUN: &str = "pp_to_ll";

/// Whether this checkout has the dynamical run, given that the manifest declares
/// it absent from the pinned bundle.
///
/// The two halves are each other's control: a row the bundle does not carry may
/// be missing, and one it does carry may not. Without the first, a fetching
/// checkout fails on a run nothing promised it; without the second, an incomplete
/// work area passes silently.
fn dyn_run_present(gate: &str, run: &str) -> bool {
    if validation_dir()
        .join("output")
        .join(run)
        .join("Cards/run_card.dat")
        .is_file()
    {
        return true;
    }
    if common::manifest::unbundled_rows().contains(run) {
        eprintln!(
            "[{run}] AWAITING BUNDLE (the manifest marks this row bundled = false and this \
             checkout does not have its run, so no cell is written for it)"
        );
        return false;
    }
    vibegraph::validation::require(gate, "a banked run directory", run);
}

/// σ(p p → ℓ⁺ℓ⁻ j) at MadGraph's *dynamical* scale choice, against the banked
/// `pp_to_llj_dyn` run.
///
/// The one row where the scale prescription is the only thing under test. The two
/// run cards differ in the three `fixed_*_scale` booleans and in nothing else —
/// same process, same beams, same cuts, same PDF set, same param card — and the
/// fixed-scale row above is enforced at `0.5%` against its own reference. So a
/// disagreement here is the kT clustering's `μR` and per-beam `μF`, the coupling
/// read at them and the densities read at them, and cannot be the amplitudes, the
/// flavour decomposition, the phase-space map or the cuts: those are held fixed
/// by a passing row.
///
/// Each point is clustered in the integration configuration drawn from its own
/// squared amplitudes, inside the flavour group that produced it — the groups of
/// this process do not share a merge graph, so which group is asked matters as
/// much as which configuration. The row has read three numbers under three rules:
/// `−3.05%` while every point was clustered in channel 1, `−0.68%` while the
/// scale was read in the channel the *sampler* drew the point in, and `+0.23%`
/// now, against a seed record `414.72 ± 0.90` pb whose own error is `0.22%`.
/// The budget ladder in [`probe_llj_dyn_budget_ladder`] gives `416.18`,
/// `415.65`, `415.29`, `415.54` pb over five seeds at `75k`, `150k`, `300k` and
/// `600k`, inside `0.09%` from `150k` up, and eighty seeds at `150k` read
/// `415.57` (`+0.21%`), so what is left is a residual of the reference's own
/// size and not a budget the row has yet to spend.
///
/// **The channel partition is what the middle number was, and it is gone.** Once
/// the scale reads the integration channel, σ is no longer independent of the
/// multichannel selection weights: `αⱼ` decides which scale a region of phase
/// space is evaluated at, not only how often it is visited. Drawing the
/// configuration per point removes `αⱼ` from that decision, and
/// `validate_sigma`'s `probe_channel_partition_moves_sigma` measures the
/// difference directly on the partonic rows: `1.5%` between this crate's
/// converged and uniform partitions before, `1.9e-3` and `1.5e-3` after, against
/// a `1.6e-3` Monte-Carlo error.
///
/// The **pull is asserted**. It was reported and not asserted while the residual
/// was a systematic of about `0.6%`, whose pull grows without bound as this
/// side's budget rises; the gate's five seeds now sit at `χ²/dof 0.53` with the
/// mean `1.01σ` from the reference, which is what the statistic is for.
///
/// What it cannot see: everything a scalar integrates over. The per-event scale
/// enters σ through an average, so a clustering that got individual events wrong
/// while preserving that average would pass — which is why `validate_scales`
/// replays every banked event's `SCALUP`, `<rscale>` and `<pdfrwt>` against
/// MadGraph's own printed values, and why this row is the end-to-end statement
/// rather than the fine one.
#[test]
fn sigma_llj_dynamical_scale_vs_mg() {
    if !dyn_run_present("sigma_llj_dynamical_scale_vs_mg", LLJ_DYN_RUN) {
        return;
    }
    let clock = Stopwatch::start();
    let run_dir = validation_dir().join("output").join(LLJ_DYN_RUN);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    let mut summary = Vec::new();
    let mut runs: Vec<SeedResult> = Vec::new();
    for &seed in LLJ_SEEDS {
        let (sigma, err) = run_seed_shaped(
            &groups,
            &amps,
            &model,
            &evaluated,
            &set,
            &pdf,
            &rc,
            (LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, LLJ_NEVAL, LLJ_NITER),
            seed,
            true,
            &mut summary,
            true,
            ScaleShape::PerEvent,
        );
        eprintln!(
            "[llj_dyn seed {seed}] vibegraph σ = {sigma:.3} ± {err:.3} pb | \
             rel = {:+.4} | pull = {:+.2}",
            sigma / mg - 1.0,
            (sigma - mg) / (err * err + mg_err * mg_err).sqrt()
        );
        runs.push(SeedResult {
            seed,
            sigma_pb: sigma,
            sigma_err_pb: err,
        });
    }

    let SeedMean {
        mean,
        err: mean_err,
        chi2_per_dof: chi2,
        ..
    } = combine(&runs);
    let combined = (mean_err * mean_err + mg_err * mg_err).sqrt();
    let pull = (mean - mg) / combined;
    let rel = mean / mg - 1.0;
    eprintln!(
        "[llj_dyn] GATE vibegraph σ = {mean:.3} ± {mean_err:.3} pb ({} seeds, \
         χ²/dof = {chi2:.2}) | MG σ = {mg:.3} ± {mg_err:.3} pb | \
         pull = {pull:+.2} | rel = {rel:+.4}",
        runs.len()
    );

    let ok = rel.abs() < LLJ_DYN_MAX_REL && chi2 < LLJ_MAX_CHI2_PER_DOF;
    let mut row = IntegralsRow::new(LLJ_DYN_RUN, LLJ_PROCESS, "gate");
    row.status = if ok { "pass" } else { "fail" };
    row.sigma_vg_pb = mean;
    row.sigma_vg_err_pb = mean_err;
    row.sigma_mg_pb = mg;
    row.sigma_mg_err_pb = mg_err;
    row.pull = pull;
    row.rel = rel;
    row.chi2_dof = chi2;
    row.seeds = runs.iter().map(|r| r.seed).collect();
    row.per_seed = runs.clone();
    row.neval = LLJ_NEVAL;
    row.niter = LLJ_NITER;
    row.subsampler = summary;
    row.note = Some(
        "each point clustered in the integration configuration drawn from its own \
         AMP2, inside the flavour group that produced it. Five seeds at 150k here; \
         eighty seeds at the same budget read +0.21% (chi2/dof 0.91, per-seed spread \
         0.95 of the quoted error), and the budget ladder is oracle-layer. \
         rel_tol 0.005 is the seed record's own 0.22% with headroom; the pull is \
         asserted, because MadEvent's error dominates the combination and no budget \
         spent here can drive it up"
            .to_string(),
    );
    row.duration_s = Some(clock.seconds());
    row.write();

    assert!(
        rel.abs() < LLJ_DYN_MAX_REL,
        "[llj_dyn] σ disagreement: vibegraph {mean:.3}±{mean_err:.3} vs \
         MG {mg:.3}±{mg_err:.3} pb, rel = {rel:+.4} > {LLJ_DYN_MAX_REL}"
    );
    assert!(
        pull.abs() < 3.0,
        "[llj_dyn] σ pull: vibegraph {mean:.3}±{mean_err:.3} vs \
         MG {mg:.3}±{mg_err:.3} pb, pull = {pull:+.2}"
    );
    assert!(
        chi2 < LLJ_MAX_CHI2_PER_DOF,
        "[llj_dyn] the seeds scatter by more than they claim: \
         χ²/dof = {chi2:.2} over {runs:?}"
    );
}

/// Seed sweep and budget ladder for the dynamical ℓℓj row, the evidence its
/// recorded disagreement rests on.
///
/// Budget convergence has to be established here rather than assumed, because
/// the dynamical row's integrand carries a per-event coupling the fixed-scale
/// one does not: a scale prescription wrong in a phase-space-dependent way would
/// produce a bias that does *not* shrink with budget, which is exactly what the
/// ladder separates from one that does.
///
/// Both axes, five seeds each: a seed sweep is the floor and budget convergence
/// is the second. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_dyn_budget_ladder() {
    if !dyn_run_present("probe_llj_dyn_budget_ladder", LLJ_DYN_RUN) {
        return;
    }
    let run_dir = validation_dir().join("output").join(LLJ_DYN_RUN);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    eprintln!("── {LLJ_DYN_RUN}: MG {mg:.3} ± {mg_err:.3} pb ──");
    for neval in [75_000usize, 150_000, 300_000, 600_000] {
        let mut summary = Vec::new();
        let mut runs: Vec<SeedResult> = Vec::new();
        for &seed in &[20260730u64, 20260731, 20260732, 20260733, 20260734] {
            let (sigma, err) = run_seed_shaped(
                &groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                &rc,
                (LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, neval, LLJ_NITER),
                seed,
                true,
                &mut summary,
                true,
                ScaleShape::PerEvent,
            );
            runs.push(SeedResult {
                seed,
                sigma_pb: sigma,
                sigma_err_pb: err,
            });
        }
        let SeedMean {
            mean,
            err: mean_err,
            chi2_per_dof: chi2,
            ..
        } = combine(&runs);
        let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
        eprintln!(
            "  neval {neval:>7}: σ = {mean:.4} ± {mean_err:.4} pb (χ²/dof {chi2:.2}) | \
             rel {:+.4} | pull {pull:+.2} | per seed {}",
            mean / mg - 1.0,
            runs.iter()
                .map(|r| format!("{:.2}±{:.2}", r.sigma_pb, r.sigma_err_pb))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}

/// The process of the banked `pp_to_bb_fixed` run, spelled as its `.mg5` script
/// spells it.
const BB_PROCESS: &str = "p p > b b~ QCD=2";

/// Independent seeds the `b b̄` cross section is measured on, for the reason the
/// ℓℓj sweep gives.
///
/// Five, the count [`BB_MAX_CHI2_PER_DOF`] was calibrated on by
/// [`probe_bb_budget_ladder`]: `χ²/dof < 4` is a `0.30 %` false-positive rate on
/// the four degrees of freedom five seeds give.
const BB_SEEDS: &[u64] = &[20260801, 20260802, 20260803, 20260804, 20260805];
/// Points per survey iteration, and iterations, of the channel-weight adaptation.
const BB_ADAPT_SURVEY: usize = 8_000;
const BB_ADAPT_ITERS: usize = 5;
/// VEGAS budget per seed, taken from a measured ladder rather than from cost, and
/// sized against the reference's own precision: no agreement finer than
/// MadGraph's Monte-Carlo error on this run is visible to the comparison, so
/// points spent past it buy the gate nothing.
///
/// Five seeds a rung (`probe_bb_budget_ladder`, against the seed record) read
/// `+0.17%`, `+0.06%`, `+0.02%`, `+0.06%` at 75 000, 150 000, 300 000 and
/// 600 000 points an iteration, at χ²/dof `1.00`, `2.33`, `0.31`, `0.45` — a
/// `0.15%` span whose only outlier is the gate rung itself, `1.7` standard
/// errors above the top one, with no direction above it and no rung whose
/// seeds scatter beyond `χ²/dof 4`. The ℓℓj rows, which spread the same budget
/// over 24 pooled channels and so reach a converged rung much later, are the
/// reason that is checked rather than assumed.
///
/// At `75 000` five seeds leave this side's error at `0.061%` against the seed
/// record's `0.060%`, so the two sides are compared at the same precision.
const BB_NEVAL: usize = 75_000;
const BB_NITER: usize = 10;
/// Largest relative distance from the banked MadGraph σ the `b b̄` sweep may show.
///
/// MadGraph's own Monte-Carlo error on the single banked run is `0.182%` and
/// on the seed record the gate reads `0.060%`, which is the floor — no
/// agreement tighter than the reference's precision is meaningful — and this
/// side's is `0.061%` at the gate budget. The whole measured budget family sits
/// inside `+0.17%`, and the gate reads `+0.17%`, `3.0x` inside the bound.
const BB_MAX_REL: f64 = 0.005;
/// Scatter the seeds are allowed about their own mean, in units of their own
/// quoted errors — the guard the scalar pull cannot be, since a run that missed a
/// region reports a small integral *and* a small error. Measured `1.00`, `2.33`,
/// `0.31`, `0.45` over five seeds a rung of the same budget ladder.
const BB_MAX_CHI2_PER_DOF: f64 = 4.0;

/// The `ŝ` floor the banked `pp_to_bb_fixed` card implies, against MadGraph's own
/// `setcuts.f` arithmetic for the same card.
///
/// The `(τ, y)` map draws `τ` logarithmically between `τ_min` and 1, so it needs
/// a positive lower bound on `ŝ`; a final state with no lepton in it is the case
/// that has to come from somewhere other than the lepton cuts.
///
/// `setcuts.f:574-600` walks the b-class legs accumulating
/// `smin_p = Σ max(eb, ptb, 0)` and takes `max(smin_p**2, −Σ mb**2, 0)`; line 707
/// then raises the result to `max(smin, (Σ pmass)**2, dsqrt_shat**2)`. At
/// `ptb = 20`, `mb = 4.7` and `mmbb = dsqrt_shat = 0` that is
/// `max(40², (2·4.7)², 0) = 1600`, and 1600 is the number this row must not
/// exceed: the banked run integrated `τ` from `1600/s` upwards, so a higher floor
/// would clip phase space its cross section covers.
///
/// The flavour census is printed alongside because it is what this row was banked
/// for: the first group whose mirrored members carry a large share of the cross
/// section.
#[test]
fn bb_fixed_shat_floor_matches_madgraphs_own() {
    let run_dir = validation_dir().join("output/pp_to_bb_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).unwrap_or_else(|e| {
        panic!(
            "cannot read the banked run card at {}: {e}\n\
             bank the run with `pixi run -e madgraph build-diagrams`",
            run_dir.display()
        )
    });
    let (mg, mg_err) = banked_llj_sigma(&run_dir);

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(BB_PROCESS, &model, &evaluated, &rc);
    let mirrored = groups.groups().iter().filter(|g| g.has_mirror()).count();
    eprintln!(
        "[bb_fixed] banked MG σ = {mg:.1} ± {mg_err:.1} pb | {} flavour groups, \
         {mirrored} mirrored, {} subprocesses",
        groups.groups().len(),
        groups.subprocess_count()
    );

    let masses = groups.groups()[0].final_masses();
    let ptb = rc.float("ptb");
    let mg_smin = (2.0 * ptb).powi(2).max(masses.iter().sum::<f64>().powi(2));
    let cuts = groups.groups()[0].cuts();
    let shat_min = cuts.shat_min();
    let tau_min = shat_min / (SQRT_S_HAD * SQRT_S_HAD);
    eprintln!(
        "[bb_fixed] ptb = {ptb}, m_b = {:?} => shat_min = {shat_min} GeV^2 \
         (setcuts.f: {mg_smin}), ln(1/tau_min) = {:.3}",
        masses,
        (1.0 / tau_min).ln()
    );

    assert_eq!(
        shat_min, mg_smin,
        "[bb_fixed] the floor this crate derives is not the one MadGraph's \
         setcuts.f computes for the same card"
    );
    assert!(
        (1.0 / tau_min).ln().is_finite(),
        "[bb_fixed] ln(1/tau_min) is not finite, so the (tau, y) map is unusable"
    );
}

/// σ(p p → b b̄) at a fixed scale through the general hadronic path, against the
/// banked `pp_to_bb_fixed` MadGraph run.
///
/// The only cross section here whose hard process carries no electroweak core at
/// all: three flavour groups, two of them mirrored, a gluon-initiated group and a
/// massive final state. It is what makes the `ŝ` floor above a live gate rather
/// than an arithmetic identity — a floor above the true threshold would clip
/// phase space and show up as a low cross section.
///
/// **Several seeds, not one**, for the reason the ℓℓj sweep gives: an
/// under-sampled region is reported as a confident number.
///
/// What it cannot see: everything σ integrates over — per-diagram phases,
/// colour-flow relabellings, helicity-by-helicity errors — and, being a single
/// scalar, a mis-sampled region of small measure, which the seed scatter and not
/// the pull is what guards.
#[test]
fn sigma_bb_fixed_scale_vs_mg() {
    let clock = Stopwatch::start();
    let run_dir = validation_dir().join("output/pp_to_bb_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).unwrap_or_else(|e| {
        panic!(
            "cannot read the banked run card at {}: {e}\n\
             bank the run with `pixi run -e madgraph build-diagrams`",
            run_dir.display()
        )
    });
    let (mg, mg_err) = banked_llj_sigma(&run_dir);

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(BB_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    let mut summary = Vec::new();
    let mut runs: Vec<SeedResult> = Vec::new();
    for &seed in BB_SEEDS {
        let (sigma, err) = run_seed(
            &groups,
            &amps,
            &model,
            &evaluated,
            &set,
            &pdf,
            &rc,
            (BB_ADAPT_SURVEY, BB_ADAPT_ITERS, BB_NEVAL, BB_NITER),
            seed,
            // A b b̄ matrix element at QCD=2 must carry the strong coupling.
            true,
            &mut summary,
        );
        eprintln!(
            "[bb_fixed seed {seed}] vibegraph σ = {sigma:.1} ± {err:.1} pb | \
             rel = {:+.4} | pull = {:+.2}",
            sigma / mg - 1.0,
            (sigma - mg) / (err * err + mg_err * mg_err).sqrt()
        );
        runs.push(SeedResult {
            seed,
            sigma_pb: sigma,
            sigma_err_pb: err,
        });
    }

    let SeedMean {
        mean,
        err: mean_err,
        chi2_per_dof: chi2,
        ..
    } = combine(&runs);
    let combined = (mean_err * mean_err + mg_err * mg_err).sqrt();
    let pull = (mean - mg) / combined;
    let rel = mean / mg - 1.0;
    eprintln!(
        "[bb_fixed] GATE vibegraph σ = {mean:.1} ± {mean_err:.1} pb ({} seeds, \
         χ²/dof = {chi2:.2}) | MG σ = {mg:.1} ± {mg_err:.1} pb | \
         pull = {pull:+.2} | rel = {rel:+.4}",
        runs.len()
    );

    let ok = pull.abs() < 3.0 && rel.abs() < BB_MAX_REL && chi2 < BB_MAX_CHI2_PER_DOF;
    let mut row = IntegralsRow::new("pp_to_bb_fixed", BB_PROCESS, "gate");
    row.status = if ok { "pass" } else { "fail" };
    row.sigma_vg_pb = mean;
    row.sigma_vg_err_pb = mean_err;
    row.sigma_mg_pb = mg;
    row.sigma_mg_err_pb = mg_err;
    row.pull = pull;
    row.rel = rel;
    row.chi2_dof = chi2;
    row.seeds = runs.iter().map(|r| r.seed).collect();
    row.per_seed = runs.clone();
    row.neval = BB_NEVAL;
    row.niter = BB_NITER;
    row.subsampler = summary;
    row.note = Some(
        "five seeds at 75k in this layer; the five-seed 75k to 600k ladder \
         (probe_bb_budget_ladder) reads +0.17% / +0.06% / +0.02% / +0.06% at \
         chi2/dof 1.00 / 2.33 / 0.31 / 0.45 against the seed record, the gate rung \
         highest and 1.7 standard errors above the top one"
            .to_string(),
    );
    row.duration_s = Some(clock.seconds());
    row.write();

    assert!(
        pull.abs() < 3.0 && rel.abs() < BB_MAX_REL,
        "[bb_fixed] σ disagreement: vibegraph {mean:.1}±{mean_err:.1} vs \
         MG {mg:.1}±{mg_err:.1} pb, pull = {pull:+.2}, rel = {rel:+.4}"
    );
    assert!(
        chi2 < BB_MAX_CHI2_PER_DOF,
        "[bb_fixed] the seeds scatter by more than they claim: \
         χ²/dof = {chi2:.2} over {runs:?}"
    );
}

/// The budget ladder behind [`BB_NEVAL`], five seeds a rung.
///
/// The gate reads five seeds at one budget, and that pair of numbers cannot
/// separate an agreement from an estimator still moving: a VEGAS run reports an
/// under-sampled region as a confident value, error bar included, because the
/// region's absence lowers the integral and its quoted error together. What tells the two apart is whether σ moves with the
/// budget, so the rungs are printed rather than summarised, and five seeds a rung
/// makes each rung's χ²/dof a statement about the estimator rather than about one
/// seed.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_bb_budget_ladder() {
    let run_dir = validation_dir().join("output/pp_to_bb_fixed");
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(BB_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    eprintln!("── pp_to_bb_fixed: MG {mg:.6e} ± {mg_err:.3e} pb ──");
    for neval in [75_000usize, 150_000, 300_000, 600_000] {
        let mut summary = Vec::new();
        let mut runs: Vec<SeedResult> = Vec::new();
        for &seed in &[20260801u64, 20260802, 20260803, 20260804, 20260805] {
            let (sigma, err) = run_seed(
                &groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                &rc,
                (BB_ADAPT_SURVEY, BB_ADAPT_ITERS, neval, BB_NITER),
                seed,
                true,
                &mut summary,
            );
            runs.push(SeedResult {
                seed,
                sigma_pb: sigma,
                sigma_err_pb: err,
            });
        }
        let SeedMean {
            mean,
            err: mean_err,
            chi2_per_dof: chi2,
            ..
        } = combine(&runs);
        let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
        eprintln!(
            "  neval {neval:>7}: σ = {mean:.6e} ± {mean_err:.3e} pb (χ²/dof {chi2:.2}) | \
             rel {:+.4} | pull {pull:+.2} | per seed {}",
            mean / mg - 1.0,
            runs.iter()
                .map(|r| format!("{:.5e}", r.sigma_pb))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}

// ──────────────────────────── p p > j j ─────────────────────────────────────

/// The process of the banked `pp_to_jj` run, spelled as its `.mg5` script spells it.
const JJ_PROCESS: &str = "p p > j j";

/// The banked run directory.
const JJ_RUN: &str = "pp_to_jj";

/// Independent seeds the `j j` cross section is measured on, for the reason the
/// ℓℓj sweep gives.
///
/// Five rather than three, and the same five [`probe_jj_budget_ladder`] walks its
/// rungs with, so the χ²/dof the gate forms carries the four degrees of freedom
/// [`JJ_MAX_CHI2_PER_DOF`] was calibrated on: `χ²/dof < 4` is a `0.30 %`
/// false-positive rate on four and `1.8 %` on the two three seeds give.
const JJ_SEEDS: &[u64] = &[20260810, 20260811, 20260812, 20260813, 20260814];
/// Points per survey iteration, and iterations, of the channel-weight adaptation.
const JJ_ADAPT_SURVEY: usize = 8_000;
const JJ_ADAPT_ITERS: usize = 5;
/// VEGAS budget per seed, taken from a measured ladder rather than from cost, and
/// sized against the reference's own precision rather than below it: the gate's
/// resolving power is `√(σ_ours² + σ_MG²)`, so once this side's error is
/// inside MadEvent's `0.074 %` on this row's seed record, further points buy
/// the comparison little it can see.
///
/// Over five seeds at 75 000, 150 000, 300 000 and 600 000 points an iteration
/// (`probe_jj_budget_ladder`, against the seed record) this row reads
/// `−0.05 %`, `−0.03 %`, `−0.00 %`, `−0.02 %` at χ²/dof `1.03`, `0.55`, `0.93`,
/// `1.27` — a `0.05 %` span with no direction to it and no rung whose seeds
/// scatter by more than they claim; the five seeds' standard deviation is
/// `0.12 %`, `0.061 %`, `0.056 %`, `0.046 %` of σ. A `2 → 2` final state gives
/// every channel far more points per iteration than the 24-channel ℓℓj rows
/// get, which is why this row is flat at budgets where those need more.
///
/// `75 000` is the ladder's lowest rung. Five seeds there leave this side's error
/// at `0.053 %` against the seed record's `0.074 %`, so the two sides are
/// compared at comparable precision.
const JJ_NEVAL: usize = 75_000;
const JJ_NITER: usize = 10;
/// Relative agreement this row is held to.
///
/// Set from the reference's own Monte-Carlo error — `0.22 %` on the single
/// MadEvent run, `0.074 %` on the seed record the gate reads — and not from the
/// channel-partition band the `ℓℓj` rows carry: a `2 → 2` final state gives the
/// clustering no merge to choose, so σ here is a function of the momenta alone and `probe_jj_channel_partition` measures the
/// partition gap at `1.0e-3` against its own `9.6e-4` Monte Carlo. What is left
/// is Monte Carlo, so the pull is asserted too.
///
/// Over [`JJ_SEEDS`] at the gate budget the row reads `−0.046 %` (pull `−0.51`)
/// against the seed record, so `0.005` clears it by `10.9x`.
const JJ_MAX_REL: f64 = 0.005;
/// Scatter the seeds are allowed about their own mean, in units of their quoted
/// errors — the guard the scalar pull cannot be. The ladder reads `1.03` at the
/// gate budget over five seeds, against `0.55`, `0.93` and `1.27` at the three
/// rungs above it. The gate forms
/// it over the same five, so the bound and the statistic it bounds carry the same
/// four degrees of freedom; three seeds would give two, wide enough for a
/// converged row to post an alarming value and a scattered one an unremarkable
/// one.
const JJ_MAX_CHI2_PER_DOF: f64 = 4.0;

/// MadGraph's own concrete subprocesses for a banked run, one entry per
/// `leshouche.inc` `IDUP` record, as `(incoming, outgoing)` PDG codes.
///
/// `leshouche.inc` is the file the colour-flow dictionary is already checked
/// against, and it is the only place a run states which concrete flavour
/// assignments its cross section is a sum over. Read from the banked run rather
/// than from a committed list, so the reference cannot drift from the run it
/// describes.
fn madgraph_subprocesses(run: &str, n_in: usize, n_out: usize) -> BTreeSet<(Vec<i32>, Vec<i32>)> {
    let dir = validation_dir()
        .join("output")
        .join(run)
        .join("SubProcesses");
    let mut found = BTreeSet::new();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with('P'))
        })
        .collect();
    dirs.sort();
    assert!(
        !dirs.is_empty(),
        "no P* subprocess directory under {}",
        dir.display()
    );
    for d in dirs {
        let path = d.join("leshouche.inc");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for line in text.lines() {
            let Some(rest) = line.split_once("DATA (IDUP(") else {
                continue;
            };
            let Some((_, payload)) = rest.1.split_once(")/") else {
                continue;
            };
            let codes: Vec<i32> = payload
                .trim_end()
                .trim_end_matches('/')
                .split(',')
                .map(|f| {
                    f.trim()
                        .parse::<i32>()
                        .expect("an IDUP field is an integer")
                })
                .collect();
            assert_eq!(
                codes.len(),
                n_in + n_out,
                "{} lists an IDUP record of {} legs",
                path.display(),
                codes.len()
            );
            let mut incoming = codes[..n_in].to_vec();
            incoming.sort_unstable();
            found.insert((incoming, codes[n_in..].to_vec()));
        }
    }
    found
}

/// The outgoing-leg orderings MadGraph's banked sample actually emits: how many
/// distinct flavour assignments it carries, how many of those have their outgoing
/// swap emitted too, and — over the assignments whose two outgoing flavours differ
/// — how often the first outgoing leg is the more forward one and how often it is
/// not.
fn banked_outgoing_orderings(run: &str) -> (usize, usize, (usize, usize)) {
    use flate2::read::MultiGzDecoder;
    use std::io::Read;
    use vibegraph::lhef::parse::LheFile;

    let path = validation_dir()
        .join("output")
        .join(run)
        .join("Events/run_01/unweighted_events.lhe.gz");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut text = String::new();
    MultiGzDecoder::new(&bytes[..])
        .read_to_string(&mut text)
        .unwrap_or_else(|e| panic!("decompress {}: {e}", path.display()));
    let events = LheFile::parse(&text)
        .expect("MadGraph's own file parses")
        .events;

    let mut patterns: BTreeSet<Vec<i32>> = BTreeSet::new();
    let mut ordered = (0usize, 0usize);
    for ev in &events {
        let codes: Vec<i32> = ev.particles.iter().map(|p| p.pdg).collect();
        assert_eq!(codes.len(), 4, "a 2 -> 2 record carries four legs");
        patterns.insert(codes.clone());
        if codes[2] == codes[3] {
            continue;
        }
        // `momentum` is `[E, px, py, pz]`.
        let eta = |p: &vibegraph::lhef::record::LheParticle| {
            let pt = p.momentum[1].hypot(p.momentum[2]);
            if pt > 0.0 {
                (p.momentum[3] / pt).asinh()
            } else {
                0.0
            }
        };
        if eta(&ev.particles[2]) > eta(&ev.particles[3]) {
            ordered.0 += 1;
        } else {
            ordered.1 += 1;
        }
    }
    let swapped = patterns
        .iter()
        .filter(|c| c[2] != c[3] && patterns.contains(&vec![c[0], c[1], c[3], c[2]]))
        .count();
    (patterns.len(), swapped, ordered)
}

/// This crate's concrete subprocesses for a flavour decomposition, in the same
/// `(incoming, outgoing)` shape, with the incoming pair sorted so the two sides
/// agree about a beam ordering neither of them enumerates twice.
fn our_subprocesses(groups: &FlavorGroups) -> Vec<(Vec<i32>, Vec<i32>)> {
    let mut out = Vec::new();
    for g in groups.groups() {
        for m in g.members() {
            let mut incoming = m.incoming.to_vec();
            incoming.sort_unstable();
            out.push((incoming, m.outgoing.clone()));
        }
    }
    out
}

/// The concrete subprocess set of `p p > j j`, against the one MadGraph's own
/// `leshouche.inc` declares: **set equality, at zero tolerance.**
///
/// `p p > j j` is the one banked row whose process card repeats a multiparticle
/// label in the final state, so it is the row that exercises the enumeration's
/// unordered-outgoing rule: a concrete subprocess is identified by the unordered
/// content of each side, and `g u > g u` and `g u > u g` are one subprocess, not
/// two. They have to be, because both would then be summed over the same
/// labelled `dΦ₂` — whose polar angle runs over the whole sphere — and the second
/// is the first relabelled, so enumerating both adds its term twice.
///
/// Three things are asserted, and none of them is implied by the other two:
///
/// - **MadGraph itself lists one representative per unordered assignment.** Of
///   its 65, the 52 whose two outgoing flavours differ each have an outgoing swap
///   that `leshouche.inc` could have listed and does not. Without this the set
///   equality below could hold for the trivial reason that there was never a
///   choice to make.
/// - **The two sets are equal**, so nothing is missing and nothing is surplus —
///   and, since each entry carries its outgoing legs in the order that side
///   enumerated them, the surviving representative is in **MadGraph's own
///   outgoing order** rather than merely being one of the two.
/// - **MadGraph's own 10 000 events say the premise from the other side**: no
///   emitted flavour assignment has its outgoing swap also emitted, and inside a
///   single assignment the two outgoing legs are found in both relative
///   orderings. A single representative covering the whole sphere is what that
///   looks like; two distinct subprocesses is not.
///
/// The negative control is a card whose final-state slots draw on *disjoint*
/// alias sets, where the rule can collapse nothing and must not.
///
/// What it cannot see: whether the *diagrams* of a listed subprocess agree, and
/// anything about the cross section — a set comparison is blind to both. The σ
/// consequence is [`sigma_jj_dynamical_scale_vs_mg`], and its convergence
/// [`probe_jj_budget_ladder`].
#[test]
fn jj_subprocesses_are_madgraphs_own() {
    if !dyn_run_present("jj_subprocesses_are_madgraphs_own", JJ_RUN) {
        return;
    }
    let run_dir = validation_dir().join("output").join(JJ_RUN);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(JJ_PROCESS, &model, &evaluated, &rc);

    let mg = madgraph_subprocesses(JJ_RUN, 2, 2);
    let ours = our_subprocesses(&groups);
    let ours_set: BTreeSet<(Vec<i32>, Vec<i32>)> = ours.iter().cloned().collect();
    assert_eq!(
        ours.len(),
        ours_set.len(),
        "the flavour decomposition lists a concrete subprocess twice"
    );

    // MadGraph's own side of the rule, so the equality below is not trivially
    // satisfiable: every assignment with unequal outgoing flavours is one whose
    // swap `leshouche.inc` could have carried, and none of them is there.
    let mg_unequal_outgoing = mg.iter().filter(|(_, out)| out[0] != out[1]).count();
    let mg_with_swap = mg
        .iter()
        .filter(|(inc, out)| out[0] != out[1] && mg.contains(&(inc.clone(), vec![out[1], out[0]])))
        .count();

    let missing: Vec<_> = mg.difference(&ours_set).cloned().collect();
    let surplus: Vec<_> = ours_set.difference(&mg).cloned().collect();
    eprintln!(
        "[{JJ_RUN}] concrete subprocesses: MadGraph {} ({} with unequal outgoing flavours, \
         {} of those with the swap also listed), this side {} — {} missing, {} surplus",
        mg.len(),
        mg_unequal_outgoing,
        mg_with_swap,
        ours_set.len(),
        missing.len(),
        surplus.len(),
    );

    assert!(
        mg_unequal_outgoing > 0,
        "no MadGraph assignment has unequal outgoing flavours, so this run cannot \
         exercise the unordered-outgoing rule at all"
    );
    assert_eq!(
        mg_with_swap, 0,
        "MadGraph's own leshouche.inc lists both outgoing orderings of an assignment, \
         so it does not keep one representative per unordered assignment after all"
    );
    assert!(
        missing.is_empty(),
        "MadGraph sums over {} concrete subprocess(es) this side does not enumerate: {missing:?}",
        missing.len()
    );
    assert!(
        surplus.is_empty(),
        "this side enumerates {} concrete subprocess(es) MadGraph does not sum over: {surplus:?}",
        surplus.len()
    );
    // Redundant with the two differences taken together, and kept because it is
    // the statement the row rests on: the representative this side keeps is the
    // one MadGraph writes, legs in the same order, so an event record built on
    // its legs needs no reordering.
    assert_eq!(
        ours_set, mg,
        "the concrete subprocess sets differ, so this side does not sum over MadGraph's \
         own assignments in MadGraph's own outgoing order"
    );

    // The premise, read off MadGraph's own events rather than off the reading of
    // `dΦ₂`: if the two orderings were distinct subprocesses there, both would
    // appear in the sample, and the region the second one would cover would be
    // missing from the first. Neither is so — no emitted assignment's outgoing
    // swap is also emitted, and inside a single assignment the two outgoing legs
    // are found in both relative orderings.
    let (patterns, swapped_pairs, both_orderings) = banked_outgoing_orderings(JJ_RUN);
    eprintln!(
        "[{JJ_RUN}] MadGraph's banked sample: {patterns} distinct emitted flavour \
         assignments, {swapped_pairs} of them with their outgoing swap also emitted; \
         inside the unequal-outgoing ones the legs are ordered {} / {} either way",
        both_orderings.0, both_orderings.1,
    );
    assert_eq!(
        swapped_pairs, 0,
        "MadGraph emits both outgoing orderings of a flavour assignment, so the two are \
         distinct subprocesses there after all"
    );
    assert!(
        both_orderings.0 > 0 && both_orderings.1 > 0,
        "MadGraph's events put the two outgoing legs in one relative order only, so its \
         single representative does not visibly cover the other"
    );

    // The negative control: a card whose final-state slots draw on *disjoint*
    // alias sets cannot produce two ordered assignments with the same multiset, so
    // the unordered-outgoing rule has nothing to collapse there and must leave the
    // count alone. Applying the same key on top of the enumerated sets is how that
    // is measured — it drops nothing. Without it, the rule could be silently
    // merging assignments across every process rather than only where a label
    // repeats.
    let control_dir = validation_dir().join("output/pp_to_llj_fixed");
    let control_rc =
        RunCard::parse_file(&control_dir.join("Cards/run_card.dat")).expect("banked run card");
    let opts = ParsingOptions::default();
    let card = parse_proc_card(&format!("generate {LLJ_PROCESS}"), &opts).expect("proc card");
    let control_sets = generate_from_proc_card(&card, &model).expect("enumeration");
    let enumerated = control_sets.len();
    let mut seen: BTreeSet<(Vec<String>, Vec<String>)> = BTreeSet::new();
    let collapsed = control_sets
        .iter()
        .filter(|s| {
            let mut key = (s.particles_in.clone(), s.particles_out.clone());
            key.0.sort();
            key.1.sort();
            seen.insert(key)
        })
        .count();
    let control_groups = derive_flavor_groups(control_sets, &model, &evaluated, &control_rc)
        .expect("flavour groups");
    let control_members: usize = control_groups
        .groups()
        .iter()
        .map(|g| g.members().len())
        .sum();
    eprintln!(
        "[pp_to_llj_fixed] control: {enumerated} enumerated sets, {collapsed} surviving the \
         same key, {control_members} of them carrying diagrams"
    );
    assert_eq!(
        collapsed, enumerated,
        "two enumerated sets of a process whose final-state slots draw on disjoint alias \
         sets share an unordered final state, so the rule is merging more than a repeated \
         label"
    );
}

/// Seed sweep and budget ladder for the `j j` row — the two axes the gate's
/// tolerance is set from.
///
/// Neither axis alone is evidence: a seed sweep cannot see a bias shared by every
/// seed (an under-sampled region is reported *confidently*), and a single budget
/// cannot tell a converged estimator from one still climbing.
///
/// What it cannot see: whether the estimator is asymptotic. The climb across an
/// eightfold budget is smaller than the reference's own Monte-Carlo error, so the
/// ladder resolves the row as converged *at the scale the comparison is made at*
/// and no finer — which is why the gate's `rel_tol` is set at that scale rather
/// than at the ladder's residual.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_jj_budget_ladder() {
    if !dyn_run_present("probe_jj_budget_ladder", JJ_RUN) {
        return;
    }
    let run_dir = validation_dir().join("output").join(JJ_RUN);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let seeds = JJ_SEEDS;

    eprintln!("── {JJ_RUN}: MG {mg:.6e} ± {mg_err:.3e} pb ──");
    let groups = groups_for(JJ_PROCESS, &model, &evaluated, &rc);
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();
    for &neval in &[75_000usize, 150_000, 300_000, 600_000] {
        let mut summary = Vec::new();
        let mut runs: Vec<SeedResult> = Vec::new();
        for &seed in seeds {
            let (sigma, err) = run_seed_shaped(
                &groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                &rc,
                (JJ_ADAPT_SURVEY, JJ_ADAPT_ITERS, neval, JJ_NITER),
                seed,
                true,
                &mut summary,
                true,
                ScaleShape::PerEvent,
            );
            runs.push(SeedResult {
                seed,
                sigma_pb: sigma,
                sigma_err_pb: err,
            });
        }
        let SeedMean {
            mean,
            err: mean_err,
            chi2_per_dof: chi2,
            ..
        } = combine(&runs);
        let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
        eprintln!(
            "  neval {neval:>7}: σ = {mean:.6e} ± {mean_err:.3e} pb \
             (χ²/dof {chi2:.2}) | rel {:+.4} | pull {pull:+.2} | per seed {}",
            mean / mg - 1.0,
            runs.iter()
                .map(|r| format!("{:.5e}", r.sigma_pb))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
}

/// The channel-partition ambiguity on `p p → j j`, measured rather than inherited.
///
/// Once the cluster scale is read in the channel a point was drawn in, σ stops
/// being independent of the multichannel selection weights `αⱼ`: they decide
/// *which* scale a region of phase space is evaluated at, not merely how often it
/// is visited. The size of that is a property of the process, so it is measured
/// here rather than inherited from the partonic rows — and it comes out at this
/// row's own Monte-Carlo error, which is why `JJ_MAX_REL` is set from the
/// reference's error and not from a partition band.
///
/// It is small here for a structural reason rather than by luck: the cluster
/// scale depends on the integration channel only through which merge sequence the
/// channel's forest admits, and a `2 → 2` final state offers no merge to choose —
/// the clustering's terminal core is the event itself, so `μR` and both `μF` are
/// functions of the momenta alone.
///
/// Both arms are measured, at the converged `αⱼ` and at uniform `αⱼ`
/// (`n_adapt_iter = 0`) with everything else held, one seed each.
///
/// **`pp_to_llj_fixed` is the negative control**, on the same hadronic path with
/// the same instrument: its card fixes all three scales, so its integrand is a
/// function of the momenta alone and its two partitions must agree to Monte-Carlo
/// error. Without it, a gap measured here could be the uniform-`α` arm's own
/// variance rather than the scale reading the channel.
///
/// What it cannot see: MadEvent's partition, which is neither of these — single-
/// diagram enhancement weights channel `c` by `AMP2_c(p)/Σ AMP2`, a function of
/// the point rather than a constant, so it is not reachable from any choice of
/// `αⱼ`. The gap below brackets the ambiguity; it does not locate MadGraph inside
/// it.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_jj_channel_partition() {
    if !dyn_run_present("probe_jj_channel_partition", JJ_RUN) {
        return;
    }
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");

    let jj_dir = validation_dir().join("output").join(JJ_RUN);
    let jj_rc = RunCard::parse_file(&jj_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (jj_mg, _) = banked_llj_sigma(&jj_dir);
    let control_dir = validation_dir().join("output/pp_to_llj_fixed");
    let control_rc =
        RunCard::parse_file(&control_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (control_mg, _) = banked_llj_sigma(&control_dir);

    struct Arm<'a> {
        label: &'a str,
        groups: FlavorGroups,
        rc: &'a RunCard,
        mg: f64,
        shape: ScaleShape,
    }
    let arms = vec![
        Arm {
            label: "j j",
            groups: groups_for(JJ_PROCESS, &model, &evaluated, &jj_rc),
            rc: &jj_rc,
            mg: jj_mg,
            shape: ScaleShape::PerEvent,
        },
        Arm {
            label: "llj_fixed (control)",
            groups: groups_for(LLJ_PROCESS, &model, &evaluated, &control_rc),
            rc: &control_rc,
            mg: control_mg,
            shape: ScaleShape::FixedAtMz,
        },
    ];

    for arm in &arms {
        let amps: Vec<BoundAmplitude<f64>> = arm
            .groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();
        let mut measured = Vec::new();
        for adapt_iters in [JJ_ADAPT_ITERS, 0] {
            let mut summary = Vec::new();
            measured.push(run_seed_shaped(
                &arm.groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                arm.rc,
                (JJ_ADAPT_SURVEY, adapt_iters, JJ_NEVAL, JJ_NITER),
                JJ_SEEDS[0],
                true,
                &mut summary,
                true,
                match arm.shape {
                    ScaleShape::PerEvent => ScaleShape::PerEvent,
                    ScaleShape::FixedAtMz => ScaleShape::FixedAtMz,
                    ScaleShape::ClosedForm => ScaleShape::ClosedForm,
                },
            ));
        }
        let (adapted, err_a) = measured[0];
        let (uniform, err_u) = measured[1];
        eprintln!(
            "  {:<28}: adapted α {adapted:.6e} ± {err_a:.2e} | uniform α {uniform:.6e} ± \
             {err_u:.2e} | partition gap {:+.3e} (Monte-Carlo {:.1e}) | MG rel adapted {:+.3e} \
             uniform {:+.3e}",
            arm.label,
            uniform / adapted - 1.0,
            (err_a * err_a + err_u * err_u).sqrt() / adapted,
            adapted / arm.mg - 1.0,
            uniform / arm.mg - 1.0,
        );
    }
}

/// σ(p p → j j) at MadGraph's default dynamical scale, against the banked
/// `pp_to_jj` run.
///
/// The canonical leading-order QCD process on MadGraph's shipped run-card
/// defaults, and the row that needs the whole chain at once: flavour groups whose
/// members carry *unequal* identical-particle symmetry factors, a per-event kT
/// cluster scale in the integration channel each point was drawn in, and a
/// multichannel over a mixed subprocess set.
///
/// The set it sums over is MadGraph's own, entry for entry, and
/// [`jj_subprocesses_are_madgraphs_own`] asserts that at zero tolerance against
/// the run's `leshouche.inc` — this is the row where the enumeration's
/// unordered-outgoing rule matters, and a scalar cross section is far too coarse
/// to see a subprocess counted twice as anything but a normalisation.
///
/// `JJ_MAX_REL` is the reference's own Monte-Carlo error with headroom, and the
/// **pull is asserted** rather than reported: the residual here is Monte Carlo
/// rather than a systematic of fixed size. Over the gate's five seeds the row
/// reads `−0.046 %`, pull `−0.51`, with this side's error `3.6e5 pb` against
/// the seed record's `5.0e5`, and the budget ladder is flat from `75k` to
/// `600k`, so a larger budget has no offset to drive the pull up with.
///
/// What the number can and cannot see: σ is a
/// scalar, so a clustering that got individual events wrong while preserving their
/// average would pass it. That is what `validate_scales` replays this run's 10 000
/// events for, field by field against MadGraph's own printed `SCALUP` and
/// `<rscale>`.
#[test]
fn sigma_jj_dynamical_scale_vs_mg() {
    if !dyn_run_present("sigma_jj_dynamical_scale_vs_mg", JJ_RUN) {
        return;
    }
    let clock = Stopwatch::start();
    let run_dir = validation_dir().join("output").join(JJ_RUN);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(JJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    let mut summary = Vec::new();
    let mut runs: Vec<SeedResult> = Vec::new();
    for &seed in JJ_SEEDS {
        let (sigma, err) = run_seed_shaped(
            &groups,
            &amps,
            &model,
            &evaluated,
            &set,
            &pdf,
            &rc,
            (JJ_ADAPT_SURVEY, JJ_ADAPT_ITERS, JJ_NEVAL, JJ_NITER),
            seed,
            // Every diagram of `p p > j j` is a strong vertex.
            true,
            &mut summary,
            true,
            ScaleShape::PerEvent,
        );
        eprintln!(
            "[jj seed {seed}] vibegraph σ = {sigma:.6e} ± {err:.3e} pb | rel = {:+.4}",
            sigma / mg - 1.0,
        );
        runs.push(SeedResult {
            seed,
            sigma_pb: sigma,
            sigma_err_pb: err,
        });
    }

    let SeedMean {
        mean,
        err: mean_err,
        chi2_per_dof: chi2,
        ..
    } = combine(&runs);
    let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
    let rel = mean / mg - 1.0;
    eprintln!(
        "[jj] GATE vibegraph σ = {mean:.6e} ± {mean_err:.3e} pb ({} seeds, χ²/dof = {chi2:.2}) | \
         MG σ = {mg:.6e} ± {mg_err:.3e} pb | pull = {pull:+.2} | rel = {rel:+.4}",
        runs.len()
    );

    let ok = pull.abs() < 3.0 && rel.abs() < JJ_MAX_REL && chi2 < JJ_MAX_CHI2_PER_DOF;
    let mut row = IntegralsRow::new(JJ_RUN, JJ_PROCESS, "gate");
    row.status = if ok { "pass" } else { "fail" };
    row.sigma_vg_pb = mean;
    row.sigma_vg_err_pb = mean_err;
    row.sigma_mg_pb = mg;
    row.sigma_mg_err_pb = mg_err;
    row.pull = pull;
    row.rel = rel;
    row.chi2_dof = chi2;
    row.seeds = runs.iter().map(|r| r.seed).collect();
    row.per_seed = runs.clone();
    row.neval = JJ_NEVAL;
    row.niter = JJ_NITER;
    row.subsampler = summary;
    row.note = Some(
        "the canonical leading-order QCD row: a per-event kT cluster scale read in the \
         integration configuration drawn from each point's own AMP2, over a flavour \
         decomposition whose members \
         carry unequal identical-particle symmetry factors. Its 65 concrete \
         subprocesses are MadGraph's own, asserted entry for entry against the run's \
         leshouche.inc by jj_subprocesses_are_madgraphs_own. rel_tol is the reference's \
         own Monte-Carlo error with headroom, and the pull is asserted: the \
         partition ambiguity that sets the llj tolerances is 1.0e-3 here, at its own \
         Monte Carlo, because a 2 -> 2 final state gives the clustering no merge to \
         choose. Five seeds at 75k, the lowest rung of the oracle-layer five-seed \
         ladder, which reads -0.05% / -0.03% / -0.00% / -0.02% from 75k to 600k; \
         this side's five-seed error there is 0.053% against the seed record's \
         0.074%, so the comparison is made at the reference's own precision"
            .to_string(),
    );
    row.duration_s = Some(clock.seconds());
    row.write();

    assert!(
        pull.abs() < 3.0 && rel.abs() < JJ_MAX_REL,
        "[jj] σ disagreement: vibegraph {mean:.6e}±{mean_err:.3e} vs \
         MG {mg:.6e}±{mg_err:.3e} pb, rel = {rel:+.4} (bound {JJ_MAX_REL}), \
         pull = {pull:+.2}"
    );
    assert!(
        chi2 < JJ_MAX_CHI2_PER_DOF,
        "[jj] the seeds scatter by more than they claim: χ²/dof = {chi2:.2} over {runs:?}"
    );
}

// ─────────────────── the configuration-dependence census ─────────────────────

/// How far a hadronic row's scales can move if the integration configuration
/// they are clustered in changes — and how much of that movement is the flavour
/// *group* rather than the configuration inside it.
///
/// A hadronic sampling channel is a `(group, diagram)` pair, and both halves
/// reach the scale: the group selects which merge graph a point is clustered
/// against, the diagram selects which configuration inside it. The two are
/// separately measurable at one point and this reports both:
///
/// * **within-group** — the worst spread over the configurations of a single
///   group, maximised over groups. This is what a rule for choosing the
///   configuration could move.
/// * **across-group** — the worst spread over every `(group, configuration)`
///   pair at the same momenta. It is bounded below by the within-group number,
///   and the gap between the two is the part no configuration rule can reach.
///
/// The clustering is rebuilt here from the run card and the groups' own diagrams,
/// at the point's partonic-CM momenta as the integrand clusters it, rather than
/// read off the integrand, which has no accessor for it. That
/// reconstruction is not assumed: on every point the value it gives in the
/// channel the point was drawn in is compared against the scales the integrand
/// itself recorded on that point, and a mismatch fails the probe. Without that
/// check the numbers below would be a measurement of a second implementation.
///
/// What this cannot see: configuration dependence confined to a region of phase
/// space the drawn points miss, and any effect of the *mirror* ordering, which
/// is evaluated at the same scale as the direct one.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_cluster_scale_spread_over_configurations() {
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;
    use vibegraph::coupling::cluster::configs::derive_channels;
    use vibegraph::coupling::cluster::graph::ColorTable;
    use vibegraph::coupling::scales::{ClusterInput, ScaleChoice, ScaleEvent};

    /// Cut-passing points per row.
    const POINTS: usize = 64;

    for (run, process) in [(LLJ_DYN_RUN, LLJ_PROCESS), (JJ_RUN, JJ_PROCESS)] {
        if !dyn_run_present("probe_cluster_scale_spread_over_configurations", run) {
            continue;
        }
        let run_dir = validation_dir().join("output").join(run);
        let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
        let model = common::sm_model();
        let evaluated = EvaluatedModel::from_model(model.clone());
        let groups = groups_for(process, &model, &evaluated, &rc);
        let set = load_pdf_set();
        let pdf = set.member(0).expect("PDF member 0");
        let amps: Vec<BoundAmplitude<f64>> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();
        let mut integ = ProtonIntegrand::new(
            &groups,
            &amps,
            &evaluated,
            &pdf,
            ProtonBeams::from_run_card(&rc),
            MU_F,
        )
        .expect("hadronic integrand");
        let report = integ
            .use_run_card_scales(&model, &evaluated, &rc, Some(&set.info.alpha_s))
            .expect("run card scale prescription compiles");
        assert!(
            report.constant_scales.is_none(),
            "[{run}] this row's card does not leave the scale to the clustering"
        );

        let choice = ScaleChoice::from_run_card(&rc).expect("the card's prescription compiles");
        let colors = ColorTable::new(
            model
                .particles
                .values()
                .map(|p| (p.pdg_code, p.color))
                .collect::<Vec<(i64, i32)>>(),
            rc.maxjetflavor,
        );
        let derived: Vec<_> = groups
            .groups()
            .iter()
            .map(|g| {
                derive_channels(
                    g.diagrams(),
                    g.evaluator().external_particles(),
                    g.evaluator().n_in(),
                    &model,
                    &evaluated,
                )
                .expect("the group's channel forests derive")
            })
            .collect();

        let ndim = integ.point_ndim();
        let mut rng = ChaCha8Rng::seed_from_u64(0x5CA1_E5_C4);
        let (mut within, mut across) = ([0.0f64; 3], [0.0f64; 3]);
        let mut per_group = vec![0.0f64; derived.len()];
        let (mut kept, mut tries) = (0usize, 0usize);
        let mut checked = 0usize;
        while kept < POINTS && tries < 400 * POINTS {
            tries += 1;
            let u: Vec<f64> = (0..ndim)
                .map(|_| rand::Rng::random::<f64>(&mut rng))
                .collect();
            let Some(ev) = integ.event_in_channel(0, &u) else {
                continue;
            };
            kept += 1;
            let incoming = [comps(&ev.cm[0]), comps(&ev.cm[1])];
            let outgoing: Vec<[f64; 4]> = ev.cm[2..].iter().map(comps).collect();
            let event = ScaleEvent {
                incoming,
                outgoing: &outgoing,
            };
            let (mut all_lo, mut all_hi) = ([f64::INFINITY; 3], [0.0f64; 3]);
            for (g, d) in derived.iter().enumerate() {
                let (mut lo, mut hi) = ([f64::INFINITY; 3], [0.0f64; 3]);
                for config in 1..=d.set.configs.len() {
                    let input = ClusterInput {
                        set: &d.set,
                        colors: &colors,
                        this_config: config,
                        iproc: 1,
                        tables: None,
                    };
                    let s = choice
                        .cluster_scales(&event, &input)
                        .expect("the prescription accepts a cut-passing point");
                    // The reconstruction is only worth reading if it reproduces
                    // what the integrand itself evaluated this point at.
                    let drawn = integ.channel_ids()[0];
                    if g == drawn.group && drawn.channel + 1 == config {
                        let own = ev.group_scales[g][0].expect("the drawn group carries weight");
                        assert_eq!(
                            (s.mu_r, s.mu_f),
                            (own.mu_r, own.mu_f),
                            "[{run}] the rebuilt clustering disagrees with the integrand's \
                             own scales in the channel the point was drawn in"
                        );
                        checked += 1;
                    }
                    for (k, v) in [s.mu_r, s.mu_f[0], s.mu_f[1]].into_iter().enumerate() {
                        lo[k] = lo[k].min(v);
                        hi[k] = hi[k].max(v);
                        all_lo[k] = all_lo[k].min(v);
                        all_hi[k] = all_hi[k].max(v);
                    }
                }
                per_group[g] = per_group[g].max(hi[0] / lo[0] - 1.0);
                for k in 0..3 {
                    within[k] = within[k].max(hi[k] / lo[k] - 1.0);
                }
            }
            for k in 0..3 {
                across[k] = across[k].max(all_hi[k] / all_lo[k] - 1.0);
            }
        }
        assert!(
            checked == kept,
            "[{run}] the drawn channel's configuration was not reached on every point"
        );
        let configs: Vec<usize> = derived.iter().map(|d| d.set.configs.len()).collect();
        println!(
            "{run}: {} groups, configs {configs:?} over {kept} points | \
             within-group worst spread mu_R {:.6e} mu_F1 {:.6e} mu_F2 {:.6e} | \
             across-group worst spread mu_R {:.6e} mu_F1 {:.6e} mu_F2 {:.6e}",
            derived.len(),
            within[0],
            within[1],
            within[2],
            across[0],
            across[1],
            across[2]
        );
        println!(
            "{run}: per-group worst mu_R spread {}",
            per_group
                .iter()
                .enumerate()
                .map(|(g, s)| format!("g{g} {s:.6e}"))
                .collect::<Vec<_>>()
                .join(" | ")
        );
    }
}

/// Which integration configuration MadEvent clusters a point's scale in, read off
/// its own banked events one at a time.
///
/// On `p p → ℓ⁺ℓ⁻ j` every `q g → ℓℓq` event has configurations that cluster to two
/// different scales, so its `SCALUP` says which of the two sets MadEvent drew.
/// Under the rule the integrand implements — a configuration drawn `∝ AMP2_c` of
/// the event's own flavour group, at the argument that group's matrix element is
/// evaluated at — the chance of the higher scale is the `AMP2` share of the
/// configurations that give it, a number this crate computes from the event's
/// momenta alone. Summed over MadEvent's events, the count at the higher scale
/// has to match the summed shares within their binomial spread.
///
/// The argument is the convention under test. An event whose beams carry the
/// group's partons exchanged (MadEvent's `IMIRROR = 2`) is read in the group's
/// own flavour order, rotated by π about the x axis with its beams swapped: that
/// is the orientation MadEvent clusters and evaluates it in. The same events read
/// unrotated — the draw from `AMP2` at the unmirrored argument, which the
/// integrand used to take for a group's mirrored term — are the control, and
/// that reading has to be rejected.
///
/// What it cannot see: the `q q̄ → ℓℓg` groups, whose configurations all cluster
/// to one scale; the absolute normalisation of the draw inside a set of
/// configurations that share a scale; and anything about the integrand's own use
/// of the rule, which the `samples` cell's `SCALUP` column and
/// `cli_decay_chain_events`' replay of this crate's own events see.
#[test]
fn madevents_scale_configuration_is_drawn_from_its_own_matrix_elements_amp2() {
    use flate2::read::MultiGzDecoder;
    use std::io::Read;
    use vibegraph::hadronic::SampledChannel;
    use vibegraph::lhef::parse::LheFile;

    if !dyn_run_present(
        "madevents_scale_configuration_is_drawn_from_its_own_matrix_elements_amp2",
        LLJ_DYN_RUN,
    ) {
        return;
    }
    let run_dir = validation_dir().join("output").join(LLJ_DYN_RUN);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();
    let mut integ = ProtonIntegrand::new(
        &groups,
        &amps,
        &evaluated,
        &pdf,
        ProtonBeams::from_run_card(&rc),
        MU_F,
    )
    .expect("hadronic integrand");
    integ
        .use_run_card_scales(&model, &evaluated, &rc, Some(&set.info.alpha_s))
        .expect("run card scale prescription compiles");
    assert!(
        integ.scale_source().weights_configurations_by_amp2(),
        "this card's enhancement weight is not the squared amplitude"
    );
    let source = integ.scale_source();

    let path = run_dir.join("Events/run_01/unweighted_events.lhe.gz");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut text = String::new();
    MultiGzDecoder::new(&bytes[..])
        .read_to_string(&mut text)
        .unwrap_or_else(|e| panic!("decompress {}: {e}", path.display()));
    let events = LheFile::parse(&text)
        .expect("MadGraph's own file parses")
        .events;

    /// Events at the higher scale, their expected count and its variance.
    #[derive(Default, Clone, Copy)]
    struct Tally {
        events: usize,
        observed: f64,
        expected: f64,
        variance: f64,
    }
    impl Tally {
        fn pull(&self) -> f64 {
            (self.observed - self.expected) / self.variance.sqrt()
        }
    }
    /// One reading of an event: which tally it feeds, its beams and its legs.
    type Reading = (usize, [[f64; 4]; 2], Vec<[f64; 4]>);
    let rotate = |p: [f64; 4]| [p[0], p[1], -p[2], -p[3]];
    let n_groups = groups.groups().len();
    // Per group: direct events, exchanged events read rotated, the same read unrotated.
    let mut tallies = vec![[Tally::default(); 3]; n_groups];
    let mut unmatched = 0usize;
    for ev in &events {
        let incoming: Vec<[f64; 4]> = ev
            .particles
            .iter()
            .filter(|p| p.status == -1)
            .map(|p| p.momentum)
            .collect();
        let pdg_in: Vec<i32> = ev
            .particles
            .iter()
            .filter(|p| p.status == -1)
            .map(|p| p.pdg)
            .collect();
        let outgoing: Vec<[f64; 4]> = ev
            .particles
            .iter()
            .filter(|p| p.status == 1)
            .map(|p| p.momentum)
            .collect();
        let pdg_out: Vec<i32> = ev
            .particles
            .iter()
            .filter(|p| p.status == 1)
            .map(|p| p.pdg)
            .collect();
        let (group, exchanged) = groups
            .groups()
            .iter()
            .enumerate()
            .find_map(|(gi, g)| {
                g.members().iter().find_map(|m| {
                    if m.outgoing != pdg_out {
                        None
                    } else if m.incoming[..] == pdg_in[..] {
                        Some((gi, false))
                    } else if m.incoming == [pdg_in[1], pdg_in[0]] {
                        Some((gi, true))
                    } else {
                        None
                    }
                })
            })
            .expect("MadGraph's subprocess is one of ours");
        let readings: Vec<Reading> = if exchanged {
            vec![
                (
                    1,
                    [rotate(incoming[1]), rotate(incoming[0])],
                    outgoing.iter().map(|p| rotate(*p)).collect(),
                ),
                (2, [incoming[0], incoming[1]], outgoing.clone()),
            ]
        } else {
            vec![(0, [incoming[0], incoming[1]], outgoing.clone())]
        };
        for (slot, beams, legs) in readings {
            let n = groups.groups()[group].evaluator().n_configs();
            let scalup: Vec<Option<f64>> = (0..n)
                .map(|c| {
                    source
                        .scales(beams, &legs, SampledChannel { group, channel: c })
                        .ok()
                        .map(|s| s.mu_f[0].max(s.mu_f[1]))
                })
                .collect();
            if !scalup
                .iter()
                .any(|s| s.is_some_and(|s| (s / ev.scale - 1.0).abs() < 1e-6))
            {
                unmatched += 1;
                continue;
            }
            let hi = scalup.iter().flatten().fold(0.0f64, |a, &b| a.max(b));
            let at_hi: Vec<bool> = scalup
                .iter()
                .map(|s| s.is_some_and(|s| (s / hi - 1.0).abs() < 1e-9))
                .collect();
            if at_hi.iter().all(|&h| h) {
                continue;
            }
            // `AMP2` in the partonic centre of mass of this reading, which is the
            // argument the group's matrix element takes for it.
            let beta = (beams[0][0] - beams[1][0]) / (beams[0][0] + beams[1][0]);
            let gamma = 1.0 / (1.0 - beta * beta).sqrt();
            let cm: Vec<V> = beams
                .iter()
                .chain(&legs)
                .map(|p| {
                    V::new(
                        gamma * (p[0] - beta * p[3]),
                        p[1],
                        p[2],
                        gamma * (p[3] - beta * p[0]),
                    )
                })
                .collect();
            let mut amp2 = vec![0.0; n];
            let mut scratch = amps[group].scratch_space();
            amps[group].eval_amp2(&cm, &mut scratch, &mut amp2);
            let total: f64 = amp2.iter().sum();
            let share = amp2
                .iter()
                .zip(&at_hi)
                .filter(|(_, &h)| h)
                .map(|(a, _)| a)
                .sum::<f64>()
                / total;
            let t = &mut tallies[group][slot];
            t.events += 1;
            t.observed += f64::from(u8::from((ev.scale / hi - 1.0).abs() < 1e-6));
            t.expected += share;
            t.variance += share * (1.0 - share);
        }
    }
    let sum = |slots: &[usize]| {
        tallies.iter().fold(Tally::default(), |mut acc, t| {
            for &s in slots {
                acc.events += t[s].events;
                acc.observed += t[s].observed;
                acc.expected += t[s].expected;
                acc.variance += t[s].variance;
            }
            acc
        })
    };
    let rule = sum(&[0, 1]);
    let control = sum(&[0, 2]);
    for (g, t) in tallies.iter().enumerate() {
        if t[0].events + t[1].events == 0 {
            continue;
        }
        println!(
            "group {g}: direct {} events, {} at the higher scale against {:.1} (pull {:+.2}) | \
             exchanged, rotated {} / {:.1} (pull {:+.2}) | exchanged, unrotated {} / {:.1} \
             (pull {:+.2})",
            t[0].events,
            t[0].observed,
            t[0].expected,
            t[0].pull(),
            t[1].observed,
            t[1].expected,
            t[1].pull(),
            t[2].observed,
            t[2].expected,
            t[2].pull(),
        );
    }
    println!(
        "{LLJ_DYN_RUN}: {} of {} events carry configurations at two scales; at the higher one \
         {} against {:.1} expected (pull {:+.2}); unrotated control {:.1} expected (pull {:+.2}); \
         {unmatched} readings no configuration reproduces",
        rule.events,
        events.len(),
        rule.observed,
        rule.expected,
        rule.pull(),
        control.expected,
        control.pull(),
    );
    assert_eq!(unmatched, 0, "MadEvent SCALUPs no configuration reproduces");
    assert!(
        rule.events > 1000,
        "too few events tell the configurations apart for the statement to mean anything"
    );
    assert!(
        rule.pull().abs() < 3.0,
        "MadEvent's draw is not AMP2 at its matrix element's argument: pull {:+.2}",
        rule.pull()
    );
    // The control has to fail, or the rotation is not what this measures.
    assert!(
        control.pull() < -5.0,
        "the unrotated reading of the exchanged events is not rejected: pull {:+.2}",
        control.pull()
    );
}

/// Components in the `[E, px, py, pz]` layout the scale prescription reads.
fn comps(p: &V) -> [f64; 4] {
    [p.e(), p.px(), p.py(), p.pz()]
}

// ───────────── the rows re-carded off MadGraph's internal parton densities ──────
//
// `pp_to_bb`, `pp_to_bb_qcd2`, `pp_to_llj` and `pp_to_ll_scalefact2` were banked
// on `pdlabel = nn23lo1`, MadGraph's own parameterisation rather than an LHAPDF6
// grid this crate can read, so a cross section against them measured the parton
// densities and not the process. Re-carded onto `lhaid = 247000` they became
// measurable, and these are the first measurements: both sides convolve the same
// set, and what is left is the integrand.
//
// Each of the four is the *uncut* member of a pair whose cut member already
// gates. `pp_to_bb` / `pp_to_bb_qcd2` carry `ptb = 0` where `pp_to_bb_fixed`
// carries 20, so their ŝ floor is the b masses alone — `(2 m_b)² = 88 GeV²`
// against 1600 — and their σ is four orders larger. `pp_to_llj` is
// `pp_to_llj_dyn`'s card with `mmll` back at 0, the low-mass region the gating
// twin was carded away from. `pp_to_ll_scalefact2` is Drell-Yan at `mmll = 0`
// with the event-by-event scales doubled. So these rows reach phase space no
// enforced row does, which is what makes them worth measuring and what the
// tolerance discussion on each has to answer for.

/// The four re-carded runs, each with the process its `.mg5` script generates.
///
/// The spelling matters: `pp_to_bb` and `pp_to_llj` are the default-order
/// halves of their order-constraint pairs, so they are generated without the
/// explicit `QCD=` / `QED=` their twins carry.
/// Each entry is `(run, process, neval, ladder_note)`. The budget is per row and
/// comes from [`probe_recarded_budget_ladder`] rather than from cost, floored by
/// the rung each row's ladder stops moving on and sized against the reference's
/// own error above that floor — the gate resolves at `√(σ_ours² + σ_MG²)`, so
/// points spent past the reference's precision are invisible to the comparison.
/// `ladder_note` is what [`measure_recarded_sigma`] writes into the row's report
/// cell, and it is per row rather than one shared sentence: three of the four
/// ladders are flat at the rung the gate runs at, but `pp_to_llj`'s is not, and a
/// shared "the rung this row's ladder is flat at" sentence would misdescribe it.
const RECARDED_ROWS: &[(&str, &str, usize, &str)] = &[
    // Flat across the whole ladder — `+0.06%`, `+0.06%`, `+0.07%`, `+0.04%` at
    // 75k, 150k, 300k and 600k against the seed record, with χ²/dof 1.71, 0.32,
    // 0.37, 0.32 — so the lowest rung is the converged one. Five seeds there
    // leave this side's error at `0.034%` against the seed record's `0.033%`.
    (
        "pp_to_bb",
        "p p > b b~",
        75_000,
        "the rung this row's budget ladder is flat at",
    ),
    // The explicit-order twin, on the same ladder: `+0.10%`, `+0.04%`, `+0.02%`,
    // `+0.06%` at χ²/dof 1.12, 0.25, 0.46, 0.46, an `0.08%` span.
    (
        "pp_to_bb_qcd2",
        "p p > b b~ QCD=2",
        75_000,
        "the rung this row's budget ladder is flat at",
    ),
    // `mmll = 0` opens the low lepton-pair-mass region, the hardest budget on
    // any row here. Its five-seed ladder reads `+0.28%`, `+0.20%`, `+0.22%`,
    // `+0.21%` at 75k, 150k, 300k and 600k against the seed record, at χ²/dof
    // 1.32, 0.49, 0.49, 1.43: flat from 150k up, the lowest rung highest.
    // Twenty seeds at 150k read one seed's spread at 1.01 of its quoted error,
    // where the gate's five read 0.70: five seeds understate this row's
    // per-seed spread.
    (
        "pp_to_llj",
        "p p > l+ l- j",
        150_000,
        "the lowest rung of a ladder flat from 150k up (+0.20% / +0.22% / +0.21% \
         at 150k / 300k / 600k over five seeds a rung; twenty seeds at 150k read \
         one seed's spread at 1.01 of its quoted error against 0.70 over the \
         gate's five); the 75k rung reads +0.28%",
    ),
    // Within `0.08%`: `−0.02%`, `+0.00%`, `+0.03%`, `+0.05%` at χ²/dof 0.65,
    // 1.43, 0.25, 0.49 against the seed record, with this side's five-seed
    // error `0.065%` against the seed record's `0.101%` at the lowest rung.
    (
        "pp_to_ll_scalefact2",
        "p p > l+ l-",
        75_000,
        "the rung this row's budget ladder is flat at",
    ),
];

/// Independent seeds these rows are measured on, for the reason the ℓℓj sweep
/// gives: a single seed's error bar is not a measurement of a VEGAS estimator.
///
/// Five, the count [`RECARDED_MAX_CHI2_PER_DOF`] was calibrated on by
/// [`probe_recarded_budget_ladder`]: `χ²/dof < 4` is a `0.30 %` false-positive
/// rate on the four degrees of freedom five seeds give.
const RECARDED_SEEDS: &[u64] = &[20260901, 20260902, 20260903, 20260904, 20260905];
/// Points per survey iteration, and iterations, of the channel-weight adaptation.
const RECARDED_ADAPT_SURVEY: usize = 8_000;
const RECARDED_ADAPT_ITERS: usize = 5;
const RECARDED_NITER: usize = 10;

/// Relative agreement these rows are held to.
///
/// Set from the references' own Monte-Carlo errors — `0.071%` on both `b b̄`
/// runs, `0.33%` on `ℓℓj`, `0.198%` on the `scalefact` Drell-Yan run, and
/// `0.033%`, `0.17%` and `0.10%` on the seed records the gates read — since no
/// agreement tighter than the reference's precision is meaningful. This is the
/// loosest of those with headroom; every rung of every row's budget ladder sits
/// inside it, the widest `ℓℓj`'s `+0.28%` at 75k, and its gate reads `+0.20%`
/// at 150k, `2.5x` inside.
const RECARDED_MAX_REL: f64 = 0.005;
/// Scatter the seeds are allowed about their own mean, in units of their own
/// quoted errors — the guard the scalar pull cannot be, since a run that missed
/// a region reports a small integral *and* a small error. Measured `0.25` to
/// `1.71` over five seeds a rung across the whole ladder, worst on `pp_to_bb`
/// at 75k.
const RECARDED_MAX_CHI2_PER_DOF: f64 = 4.0;

/// Gate one re-carded row's σ over [`RECARDED_SEEDS`] and write its cell.
///
/// The pull is asserted alongside the relative distance, and the arithmetic is
/// what makes that safe: MadGraph's own error on each of these runs is three to
/// nine times this side's at the gate budget, so the combined error is
/// essentially the reference's and no budget spent here drives the pull up.
///
/// What the cell cannot see is everything a scalar integrates over — the
/// per-event scale enters σ through an average, so a clustering that got
/// individual events wrong while preserving that average would pass. That is
/// what `validate_scales` replays all four runs' 10000 events for, field by
/// field, and what `validate_kt_cluster` reproduces the merge sequences behind
/// for two of them.
fn measure_recarded_sigma(
    run: &str,
    process: &str,
    neval: usize,
    ladder_note: &str,
    shape: ScaleShape,
) {
    if !dyn_run_present("recarded_rows_sigma_vs_mg", run) {
        return;
    }
    let clock = Stopwatch::start();
    let run_dir = validation_dir().join("output").join(run);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(process, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    // Drell-Yan at QED-only orders has no strong vertex to find; every other
    // row here carries one.
    let expect_alpha_s = process != "p p > l+ l-";

    let mut summary = Vec::new();
    let mut runs: Vec<SeedResult> = Vec::new();
    for &seed in RECARDED_SEEDS {
        let (sigma, err) = run_seed_shaped(
            &groups,
            &amps,
            &model,
            &evaluated,
            &set,
            &pdf,
            &rc,
            (
                RECARDED_ADAPT_SURVEY,
                RECARDED_ADAPT_ITERS,
                neval,
                RECARDED_NITER,
            ),
            seed,
            expect_alpha_s,
            &mut summary,
            true,
            shape,
        );
        eprintln!(
            "[{run} seed {seed}] vibegraph σ = {sigma:.6e} ± {err:.3e} pb | rel = {:+.4}",
            sigma / mg - 1.0
        );
        runs.push(SeedResult {
            seed,
            sigma_pb: sigma,
            sigma_err_pb: err,
        });
    }

    let SeedMean {
        mean,
        err: mean_err,
        chi2_per_dof: chi2,
        ..
    } = combine(&runs);
    let combined = (mean_err * mean_err + mg_err * mg_err).sqrt();
    let pull = (mean - mg) / combined;
    let rel = mean / mg - 1.0;
    eprintln!(
        "[{run}] GATE vibegraph σ = {mean:.6e} ± {mean_err:.3e} pb ({} seeds, χ²/dof = {chi2:.2}) \
         | MG σ = {mg:.6e} ± {mg_err:.3e} pb | pull = {pull:+.2} | rel = {rel:+.4}",
        runs.len()
    );

    let ok = pull.abs() < 3.0 && rel.abs() < RECARDED_MAX_REL && chi2 < RECARDED_MAX_CHI2_PER_DOF;
    let mut row = IntegralsRow::new(run, process, "gate");
    row.status = if ok { "pass" } else { "fail" };
    row.sigma_vg_pb = mean;
    row.sigma_vg_err_pb = mean_err;
    row.sigma_mg_pb = mg;
    row.sigma_mg_err_pb = mg_err;
    row.pull = pull;
    row.rel = rel;
    row.chi2_dof = chi2;
    row.seeds = runs.iter().map(|r| r.seed).collect();
    row.per_seed = runs.clone();
    row.neval = neval;
    row.niter = RECARDED_NITER;
    row.subsampler = summary;
    row.note = Some(format!(
        "five seeds at {neval} points an iteration, {ladder_note}"
    ));
    row.duration_s = Some(clock.seconds());
    row.write();

    assert!(
        pull.abs() < 3.0 && rel.abs() < RECARDED_MAX_REL,
        "[{run}] σ disagreement: vibegraph {mean:.6e}±{mean_err:.3e} vs \
         MG {mg:.6e}±{mg_err:.3e} pb, pull = {pull:+.2}, rel = {rel:+.4}"
    );
    assert!(
        chi2 < RECARDED_MAX_CHI2_PER_DOF,
        "[{run}] the seeds scatter by more than they claim: χ²/dof = {chi2:.2} over {runs:?}"
    );
}

/// σ(p p → b b̄) at MadGraph's default coupling orders, with `ptb = 0` so the
/// `ŝ` floor is `(2 m_b)² = 88 GeV²` against `pp_to_bb_fixed`'s 1600 — four
/// orders more cross section, drawn from phase space no enforced row reaches.
#[test]
fn sigma_bb_recarded_vs_mg() {
    let (run, process, neval, ladder_note) = RECARDED_ROWS[0];
    measure_recarded_sigma(run, process, neval, ladder_note, ScaleShape::PerEvent);
}

/// The explicit-`QCD=2` spelling of the row above, on its own banked run: the
/// pair is what pins order-constraint semantics at the cross-section level.
#[test]
fn sigma_bb_qcd2_recarded_vs_mg() {
    let (run, process, neval, ladder_note) = RECARDED_ROWS[1];
    measure_recarded_sigma(run, process, neval, ladder_note, ScaleShape::PerEvent);
}

/// `pp_to_llj_dyn`'s card with `mmll` back at 0 — the low lepton-pair-mass
/// region the enforced twin is carded away from, at the budget its own ladder
/// says the estimator has stopped climbing at.
#[test]
fn sigma_llj_recarded_vs_mg() {
    let (run, process, neval, ladder_note) = RECARDED_ROWS[2];
    measure_recarded_sigma(run, process, neval, ladder_note, ScaleShape::PerEvent);
}

/// The only banked row whose `scalefact` is not 1: Drell-Yan with every
/// event-by-event scale doubled, so the run card's scale factor reaches σ.
#[test]
fn sigma_ll_scalefact2_recarded_vs_mg() {
    let (run, process, neval, ladder_note) = RECARDED_ROWS[3];
    measure_recarded_sigma(run, process, neval, ladder_note, ScaleShape::PerEvent);
}

// ───────────── the HT-binned rows ──────────────────────────────────────────────

/// The two HT-cut rows, each with the process its `.mg5` script generates and
/// the points an iteration its gate integrates at.
///
/// `pp_to_jj_ht` is `pp_to_jj`'s card with `htjmin = 300` and `htjmax = 800`;
/// `pp_to_bb_iht` is `pp_to_bb`'s with `ihtmin = 200` and `ihtmax = 500` at
/// `maxjetflavor = 4`, where the b quarks count for the inclusive sum and not
/// for the jet sum. With two final-state partons either window is a pT window,
/// so the cross sections read the cuts' edges, the `ŝ` floor they imply and, for
/// the second row, which legs the inclusive sum takes; they cannot tell a scalar
/// from a vector sum or say which jets a sum of three or more takes.
const HT_ROWS: &[(&str, &str, usize)] = &[
    ("pp_to_jj_ht", "p p > j j", 75_000),
    ("pp_to_bb_iht", "p p > b b~", 75_000),
];

/// Whether this checkout carries both `row`'s banked run and the seed record
/// `gate` reads for it.
///
/// A row the manifest marks `bundled = false` whose run is absent reports
/// `AWAITING BUNDLE` and writes no cell, as [`dyn_run_present`] decides for every
/// such row. A run without its seed record fails, since the single run's own
/// `results.dat` is not the seed policy's reading.
fn seed_record_banked(gate: &str, row: &str) -> bool {
    if !dyn_run_present(gate, row) {
        return false;
    }
    if common::seed_record::read(&validation_dir().join("output"), row).is_some() {
        return true;
    }
    vibegraph::validation::require(gate, "a banked seed record", row);
}

fn measure_ht_sigma(gate: &str, index: usize) {
    let (run, process, neval) = HT_ROWS[index];
    if !seed_record_banked(gate, run) {
        return;
    }
    measure_recarded_sigma(
        run,
        process,
        neval,
        "the lowest rung of the seed policy's budget ladder",
        ScaleShape::PerEvent,
    );
}

/// σ(p p → j j) with `htjmin = 300`, `htjmax = 800` against the row's seed record.
#[test]
fn sigma_jj_ht_window_vs_mg() {
    measure_ht_sigma("sigma_jj_ht_window_vs_mg", 0);
}

/// σ(p p → b b̄) with `ihtmin = 200`, `ihtmax = 500` at `maxjetflavor = 4` against
/// the row's seed record: the only cut on the final state is on the inclusive
/// sum, which takes the b-class legs the jet sum leaves out.
#[test]
fn sigma_bb_iht_window_vs_mg() {
    measure_ht_sigma("sigma_bb_iht_window_vs_mg", 1);
}

// ───────────── the closed-form scale rows ──────────────────────────────────────

/// The two rows whose run card selects `dynamical_scale_choice = 3` at proton
/// beams, each with the process its `.mg5` script generates and the points an
/// iteration its gate integrates at.
///
/// Half the sum of the final-state transverse masses is the scale vibegraph's
/// own squared-order defaults select and the one MadGraph7's default maps onto.
/// `pp_to_ttx_dsc3` has equal final-state masses, so every event's scale is
/// either top's own transverse mass and a scale built from one leg reads the
/// same; `pp_to_zj_dsc3` (an on-shell Z beside a jet, `ptj = 20`) has unequal
/// ones, which is what pins the sum over legs. `validate_scales` replays the
/// scale of every banked event of both; these cells add the flux, the parton
/// densities and `αs` taken at that scale over the whole phase space.
const CLOSED_FORM_SCALE_ROWS: &[(&str, &str, usize)] = &[
    ("pp_to_ttx_dsc3", "p p > t t~", 75_000),
    ("pp_to_zj_dsc3", "p p > z j", 75_000),
];

fn measure_closed_form_sigma(gate: &str, index: usize) {
    let (run, process, neval) = CLOSED_FORM_SCALE_ROWS[index];
    if !seed_record_banked(gate, run) {
        return;
    }
    measure_recarded_sigma(
        run,
        process,
        neval,
        "the lowest rung of the seed policy's budget ladder",
        ScaleShape::ClosedForm,
    );
}

/// σ(p p → t t̄) at `dynamical_scale_choice = 3` against the row's seed record.
#[test]
fn sigma_ttx_half_sum_mt_vs_mg() {
    measure_closed_form_sigma("sigma_ttx_half_sum_mt_vs_mg", 0);
}

/// σ(p p → Z j) at `dynamical_scale_choice = 3`, `ptj = 20`, against the row's
/// seed record: unequal final-state masses, so the scale is a sum over legs.
#[test]
fn sigma_zj_half_sum_mt_vs_mg() {
    measure_closed_form_sigma("sigma_zj_half_sum_mt_vs_mg", 1);
}

/// The budget ladder behind the four re-carded rows' tolerances.
///
/// A seed sweep alone cannot separate agreement from this crate's convergence:
/// a region VEGAS under-samples lowers the integral and its quoted error together,
/// so it reads as a confidently wrong σ, and mutually consistent seeds have been collectively
/// low before. What tells the two apart is whether the estimator moves with the
/// budget. Five seeds a rung over an eightfold range, printed per rung so a
/// residual that shrinks and one that does not are distinguishable.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_recarded_budget_ladder() {
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");

    for (run, process, _, _) in RECARDED_ROWS {
        if !dyn_run_present("probe_recarded_budget_ladder", run) {
            continue;
        }
        let run_dir = validation_dir().join("output").join(run);
        let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
        let (mg, mg_err) = banked_llj_sigma(&run_dir);
        let groups = groups_for(process, &model, &evaluated, &rc);
        let amps: Vec<BoundAmplitude<f64>> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();
        let expect_alpha_s = *process != "p p > l+ l-";

        eprintln!("── {run}: MG {mg:.6e} ± {mg_err:.3e} pb ──");
        for neval in [75_000usize, 150_000, 300_000, 600_000] {
            let mut summary = Vec::new();
            let mut runs: Vec<SeedResult> = Vec::new();
            for &seed in &[20260901u64, 20260902, 20260903, 20260904, 20260905] {
                let (sigma, err) = run_seed_shaped(
                    &groups,
                    &amps,
                    &model,
                    &evaluated,
                    &set,
                    &pdf,
                    &rc,
                    (
                        RECARDED_ADAPT_SURVEY,
                        RECARDED_ADAPT_ITERS,
                        neval,
                        RECARDED_NITER,
                    ),
                    seed,
                    expect_alpha_s,
                    &mut summary,
                    true,
                    ScaleShape::PerEvent,
                );
                runs.push(SeedResult {
                    seed,
                    sigma_pb: sigma,
                    sigma_err_pb: err,
                });
            }
            let SeedMean {
                mean,
                err: mean_err,
                chi2_per_dof: chi2,
                ..
            } = combine(&runs);
            let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
            eprintln!(
                "  neval {neval:>7}: σ = {mean:.6e} ± {mean_err:.3e} pb (χ²/dof {chi2:.2}) | \
                 rel {:+.4} | pull {pull:+.2}",
                mean / mg - 1.0
            );
        }
    }
}

/// The Drell–Yan, `b b̄`, `j j` and re-carded σ gates of this file, each on its
/// gate's own seed list.
const HEADROOM_ARMS: &[(&str, &[u64], f64, f64)] = &[
    ("dy_default", DY_SEEDS, DY_MAX_REL, DY_MAX_CHI2_PER_DOF),
    ("dy_mmll_60_120", DY_SEEDS, DY_MAX_REL, DY_MAX_CHI2_PER_DOF),
    ("pp_to_bb_fixed", BB_SEEDS, BB_MAX_REL, BB_MAX_CHI2_PER_DOF),
    ("pp_to_jj", JJ_SEEDS, JJ_MAX_REL, JJ_MAX_CHI2_PER_DOF),
    (
        "pp_to_bb",
        RECARDED_SEEDS,
        RECARDED_MAX_REL,
        RECARDED_MAX_CHI2_PER_DOF,
    ),
    (
        "pp_to_bb_qcd2",
        RECARDED_SEEDS,
        RECARDED_MAX_REL,
        RECARDED_MAX_CHI2_PER_DOF,
    ),
    (
        "pp_to_llj",
        RECARDED_SEEDS,
        RECARDED_MAX_REL,
        RECARDED_MAX_CHI2_PER_DOF,
    ),
    (
        "pp_to_ll_scalefact2",
        RECARDED_SEEDS,
        RECARDED_MAX_REL,
        RECARDED_MAX_CHI2_PER_DOF,
    ),
];

/// Every [`HEADROOM_ARMS`] σ bound read on its gate's seeds at its own gate
/// budget, under the seed policy ([`combine`]) — the headroom census behind
/// each bound.
///
/// Each line prints the relative distance, the pull and the seeds' χ²/dof with
/// each bound's ratio to its reading, so a row's margin is a measurement rather
/// than an inference. Every arm reads five seeds, the count its χ²/dof bound
/// was calibrated on.
///
/// One rung, every arm; the budget ladders above are where the other axis lives.
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_hadronic_seed_headroom() {
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let mut census = Vec::new();

    for &(arm, seeds, max_rel, max_chi2) in HEADROOM_ARMS {
        // Each arm's run card, banked σ, process and budget, exactly as its gate
        // takes them.
        let (rc, mg, mg_err, process, budget, shape, expect_alpha_s) = match arm {
            "dy_default" | "dy_mmll_60_120" => {
                let (run, card) = if arm == "dy_default" {
                    ("default", "dy13_default_run_card.dat")
                } else {
                    ("mmll_60_120", "dy13_mmll_run_card.dat")
                };
                let (mg, mg_err) = banked(run).expect("banked Drell-Yan reference");
                let rc = RunCard::parse_file(&validation_dir().join(card)).expect("run card");
                (
                    rc,
                    mg,
                    mg_err,
                    DY_PROCESS,
                    (DY_ADAPT_SURVEY, DY_ADAPT_ITERS, DY_NEVAL, DY_NITER),
                    ScaleShape::FixedAtMz,
                    false,
                )
            }
            _ => {
                if !dyn_run_present("probe_hadronic_seed_headroom", arm) {
                    continue;
                }
                let run_dir = validation_dir().join("output").join(arm);
                let rc =
                    RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("run card");
                let (mg, mg_err) = banked_llj_sigma(&run_dir);
                let (process, budget, shape) = match arm {
                    "pp_to_bb_fixed" => (
                        BB_PROCESS,
                        (BB_ADAPT_SURVEY, BB_ADAPT_ITERS, BB_NEVAL, BB_NITER),
                        ScaleShape::FixedAtMz,
                    ),
                    "pp_to_jj" => (
                        JJ_PROCESS,
                        (JJ_ADAPT_SURVEY, JJ_ADAPT_ITERS, JJ_NEVAL, JJ_NITER),
                        ScaleShape::PerEvent,
                    ),
                    _ => {
                        let (_, process, neval, _) = RECARDED_ROWS
                            .iter()
                            .find(|(run, ..)| *run == arm)
                            .expect("a re-carded row");
                        (
                            *process,
                            (
                                RECARDED_ADAPT_SURVEY,
                                RECARDED_ADAPT_ITERS,
                                *neval,
                                RECARDED_NITER,
                            ),
                            ScaleShape::PerEvent,
                        )
                    }
                };
                let expect_alpha_s = process != "p p > l+ l-";
                (rc, mg, mg_err, process, budget, shape, expect_alpha_s)
            }
        };

        let groups = groups_for(process, &model, &evaluated, &rc);
        let amps: Vec<BoundAmplitude<f64>> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();
        eprintln!("── {arm} ({process}): MG {mg:.6e} ± {mg_err:.3e} pb ──");

        let mut summary = Vec::new();
        let mut runs: Vec<SeedResult> = Vec::new();
        for &seed in seeds {
            let t = std::time::Instant::now();
            let (sigma, err) = run_seed_shaped(
                &groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                &rc,
                budget,
                seed,
                expect_alpha_s,
                &mut summary,
                true,
                shape,
            );
            eprintln!(
                "  seed {seed}: σ = {sigma:.6e} ± {err:.3e} pb | rel {:+.4e} | {:.1} s",
                sigma / mg - 1.0,
                t.elapsed().as_secs_f64()
            );
            runs.push(SeedResult {
                seed,
                sigma_pb: sigma,
                sigma_err_pb: err,
            });
        }

        let read = combine(&runs);
        let pull = read.pull(mg, mg_err);
        let rel = read.mean / mg - 1.0;
        let chi2 = read.chi2_per_dof;
        eprintln!(
            "  {} seeds: σ = {:.6e} ± {:.3e} pb (quoted {:.3e}, spread {:.3e}) | \
             rel {rel:+.4e} | pull {pull:+.2} | χ²/dof {chi2:.2}",
            read.n, read.mean, read.err, read.quoted, read.spread,
        );
        let line = format!(
            "HEADROOM {arm:<22} | rel {rel:+.3e} vs {max_rel} -> {:5.1}x | \
             χ²/dof {chi2:.2} vs {max_chi2} -> {:5.1}x | pull {pull:+.2} vs 3.0 -> {:5.1}x",
            max_rel / rel.abs(),
            max_chi2 / chi2,
            3.0 / pull.abs(),
        );
        eprintln!("  {line}");
        census.push(line);
    }
    eprintln!("\n──────── census ({} arms) ────────", census.len());
    for line in &census {
        eprintln!("{line}");
    }
}

/// One arm of a budget ladder: the banked run it is read against, the process
/// string that reproduces it, and the `(points per iteration, iterations)` rungs
/// to walk.
type LadderArm = (&'static str, &'static str, &'static [(usize, usize)]);

/// Whether the re-carded `p p > l+ l- j` estimator is still moving above the
/// budget its gate runs at, and what it is moving with.
///
/// The four-rung ladder above reads that row rising monotonically over `75k`
/// to `600k` at a size the reference's own `0.33%` cannot resolve, so it
/// cannot say whether the estimator converges to something and where. This
/// extends the same measurement by two more doublings and adds two controls
/// that the σ ladder alone does not separate.
///
/// **Arms.** `pp_to_llj` is the `mmll = 0` card and `pp_to_llj_dyn` is the same
/// card with `mmll = 50`; nothing else differs. Running both over the same
/// rungs turns "the drift lives below the lepton-pair mass cut" into a
/// controlled comparison rather than a reading of one column.
///
/// **The equal-kept controls.** A rung moves `neval` and the kept sample size
/// together, so a drift in the combined estimate cannot be attributed between
/// them. `150k × 34`, `300k × 18` and `600k × 10` all keep `4.8M` points past
/// the two warm-up iterations while the per-iteration budget spans `4×`: an
/// estimator limited by its total sample agrees across the three, one limited
/// by the grid an iteration is drawn against does not.
///
/// The α survey is `8000 × 5` at every rung and is addressed by the seed
/// alone, so the channel weights are identical along a row and the survey is
/// not on the list of things a rung changes.
///
/// Both parts of each rung's error are printed beside the larger one the pull
/// and drift are read with: the quoted `√(Σσᵢ²)/n`, and the seeds' own RMS
/// about their mean over `√n`. Neither is the estimator's real spread at five
/// seeds — `probe_llj_seed_ensemble` measures that over forty — and the scatter
/// is the further off of the two, so both are printed rather than one.
///
/// Reads, on the `mmll = 0` card against MadGraph's `504.630 ± 1.674 pb`:
/// `504.506` / `505.184` / `505.977` / `505.849` / `505.828` at `150k` through
/// `2.4M`, so the rise the four-rung ladder shows stops by `600k` and the next
/// two doublings move nothing. The three equal-kept rungs read `505.977`
/// (`600k × 10`), `505.964` (`150k × 34`) and `505.931` (`300k × 18`) — `0.05
/// pb` apart across a `4×` span in per-iteration budget, so what the estimator
/// is limited by at the low rungs is its total sample and not the grid an
/// iteration draws against. The `mmll = 50` arm steps by the same relative
/// amount (`415.456` → `416.361` → `416.186`), so the step is not the low
/// lepton-pair-mass region that card cuts away.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_deep_budget_ladder() {
    const SEEDS: &[u64] = &[20260901u64, 20260902, 20260903, 20260904, 20260905];
    const RUNGS: &[(usize, usize)] = &[
        (150_000, 10),
        (300_000, 10),
        (600_000, 10),
        (1_200_000, 10),
        (2_400_000, 10),
        (150_000, 34),
        (300_000, 18),
    ];
    const ARMS: &[LadderArm] = &[
        ("pp_to_llj", "p p > l+ l- j", RUNGS),
        (
            LLJ_DYN_RUN,
            LLJ_PROCESS,
            &[(150_000, 10), (600_000, 10), (2_400_000, 10)],
        ),
    ];

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");

    for &(run, process, rungs) in ARMS {
        if !dyn_run_present("probe_llj_deep_budget_ladder", run) {
            continue;
        }
        let run_dir = validation_dir().join("output").join(run);
        let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
        let (mg, mg_err) = banked_llj_sigma(&run_dir);
        let groups = groups_for(process, &model, &evaluated, &rc);
        let amps: Vec<BoundAmplitude<f64>> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();

        eprintln!(
            "── {run}: MG {mg:.6e} ± {mg_err:.3e} pb, mmll = {} ──",
            rc.float("mmll")
        );
        let mut base: Option<(f64, f64)> = None;
        for &(neval, niter) in rungs {
            let clock = Stopwatch::start();
            let mut summary = Vec::new();
            let mut runs: Vec<SeedResult> = Vec::new();
            for &seed in SEEDS {
                let (sigma, err) = run_seed_shaped(
                    &groups,
                    &amps,
                    &model,
                    &evaluated,
                    &set,
                    &pdf,
                    &rc,
                    (RECARDED_ADAPT_SURVEY, RECARDED_ADAPT_ITERS, neval, niter),
                    seed,
                    true,
                    &mut summary,
                    true,
                    ScaleShape::PerEvent,
                );
                runs.push(SeedResult {
                    seed,
                    sigma_pb: sigma,
                    sigma_err_pb: err,
                });
            }
            let SeedMean {
                mean,
                err: mean_err,
                quoted,
                spread: scatter,
                chi2_per_dof: chi2,
                ..
            } = combine(&runs);
            let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
            let kept = (niter - 2) * neval;
            let drift = base.map(|(b, be)| {
                (
                    mean - b,
                    (mean - b) / (mean_err * mean_err + be * be).sqrt(),
                )
            });
            if base.is_none() {
                base = Some((mean, mean_err));
            }
            eprintln!(
                "  {neval:>7} x {niter:<2} (kept {:>5.1}M): σ = {mean:.4} ± {mean_err:.4} pb \
                 [quoted ±{quoted:.4}, scatter ±{scatter:.4}] (χ²/dof {chi2:.2}) | rel {:+.4} | pull {pull:+.2}{} | \
                 {:.0} s",
                kept as f64 / 1e6,
                mean / mg - 1.0,
                drift
                    .map(|(d, s)| format!(" | vs base {d:+.3} pb = {s:+.2} sd"))
                    .unwrap_or_default(),
                clock.seconds(),
            );
            eprintln!(
                "            per seed {}",
                runs.iter()
                    .map(|r| format!("{:.2}±{:.2}", r.sigma_pb, r.sigma_err_pb))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }
}

/// Whether the re-carded `p p > l+ l- j` estimator's low-budget deficit is a
/// bias in its expectation or a skew in its distribution.
///
/// Its ladder reads a rung `0.26%` below where the same estimator settles once
/// the sample is `10×` larger. Five seeds cannot say which of two things that
/// is. An estimator whose *expectation* moves with the budget is missing part
/// of the integrand at the small one; an estimator whose expectation is right
/// but whose distribution is right-skewed puts most seeds below its own mean,
/// and a five-seed average of it reads low without anything being missed. The
/// two want different answers — the first wants budget, the second wants
/// seeds — and they are told apart by the shape of the seed distribution, not
/// by its first five draws.
///
/// So: forty independent seeds at each of three rungs, reporting the mean
/// against the median and the skewness of each. Equal expectations with a
/// right skew is the second; means that differ by the ladder's own step is the
/// first.
///
/// The forty are also split into eight disjoint quintets and each quintet's
/// own three-rung ladder is read, because a five-seed ladder is what the gate
/// budgets are set from: how many of the eight climb says directly whether a
/// climb is a property of the estimator or of a seed set.
///
/// Both `ℓ⁺ℓ⁻ j` cards are measured. The `mmll = 50` one is the enforced row,
/// and its own five-seed ladder steps by the same relative amount, so what the
/// ensemble says about the estimator has to be said about it too.
///
/// Reads, on the `mmll = 0` card: `505.902 ± 0.218` / `505.853 ± 0.127` /
/// `505.709 ± 0.070 pb` at `150k` / `300k` / `600k`, flat to `0.84` standard
/// errors over the whole range and drifting *down* rather than up — the
/// estimator's expectation does not move with the budget, and the four-rung
/// ladder's step is not one. What does move is the spread: per-seed `sd`
/// `1.378` / `0.803` / `0.443 pb`, so a five-seed mean at `150k` has a real
/// error of `0.616 pb`, twice what five seeds' own scatter estimates it at.
/// One of the eight quintets reproduces the four-rung ladder's step almost
/// digit for digit (`504.307` → `505.120` → `505.790`, `+0.294%` against that
/// ladder's `+0.291%`); three step monotonically down. The `mmll = 50` card
/// reads `416.257 ± 0.114 pb` at `150k`, which is already where its own
/// `2.4M` rung sits.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_seed_ensemble() {
    const SEEDS: usize = 40;
    const ARMS: &[LadderArm] = &[
        (
            "pp_to_llj",
            "p p > l+ l- j",
            &[(150_000, 10), (300_000, 10), (600_000, 10)],
        ),
        (
            LLJ_DYN_RUN,
            LLJ_PROCESS,
            &[(150_000, 10), (300_000, 10), (600_000, 10)],
        ),
    ];

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    for &(run, process, rungs) in ARMS {
        if !dyn_run_present("probe_llj_seed_ensemble", run) {
            continue;
        }
        seed_ensemble_of(run, process, rungs, SEEDS, &model, &evaluated, &set, &pdf);
    }
}

/// One card's seed ensemble, printed. Split out so the two arms run under
/// identical code.
#[expect(clippy::too_many_arguments)]
fn seed_ensemble_of(
    run: &str,
    process: &str,
    rungs: &[(usize, usize)],
    seeds: usize,
    model: &UFOModel,
    evaluated: &EvaluatedModel,
    set: &PdfSet,
    pdf: &PdfMember,
) {
    let run_dir = validation_dir().join("output").join(run);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let (mg, mg_err) = banked_llj_sigma(&run_dir);
    let groups = groups_for(process, model, evaluated, &rc);
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), evaluated))
        .collect();

    eprintln!("── {run}: MG {mg:.6e} ± {mg_err:.3e} pb, {seeds} seeds a rung ──");
    let mut per_rung: Vec<Vec<(f64, f64)>> = Vec::new();
    for &(neval, niter) in rungs {
        let clock = Stopwatch::start();
        let mut summary = Vec::new();
        let mut pairs: Vec<(f64, f64)> = Vec::new();
        for k in 0..seeds {
            let (sigma, err) = run_seed_shaped(
                &groups,
                &amps,
                model,
                evaluated,
                set,
                pdf,
                &rc,
                (RECARDED_ADAPT_SURVEY, RECARDED_ADAPT_ITERS, neval, niter),
                20_261_000 + k as u64,
                true,
                &mut summary,
                true,
                ScaleShape::PerEvent,
            );
            pairs.push((sigma, err));
        }
        let read = combine(&pairs);
        let sigmas: Vec<f64> = pairs.iter().map(|&(s, _)| s).collect();
        let n = sigmas.len() as f64;
        let mean = read.mean;
        let sd = read.spread * n.sqrt();
        let skew = sigmas
            .iter()
            .map(|s| ((s - mean) / sd).powi(3))
            .sum::<f64>()
            * n
            / ((n - 1.0) * (n - 2.0));
        let mut sorted = sigmas.clone();
        sorted.sort_by(f64::total_cmp);
        let median = 0.5 * (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]);
        eprintln!(
            "  {neval:>7} x {niter:<2}: mean {mean:.4} ± {:.4} pb | median {median:.4} \
             (mean − median {:+.4}) | sd {sd:.4} | skew {skew:+.2} | \
             range [{:.2}, {:.2}] | rel {:+.4} | {:.0} s",
            read.err,
            mean - median,
            sorted[0],
            sorted[sorted.len() - 1],
            mean / mg - 1.0,
            clock.seconds(),
        );
        per_rung.push(pairs);
    }

    eprintln!("  disjoint five-seed ladders over the same rungs:");
    let mut monotone = 0usize;
    for q in 0..seeds / 5 {
        let means: Vec<f64> = per_rung
            .iter()
            .map(|s| combine(&s[5 * q..5 * q + 5]).mean)
            .collect();
        let up = means.windows(2).all(|w| w[1] > w[0]);
        let down = means.windows(2).all(|w| w[1] < w[0]);
        monotone += usize::from(up);
        eprintln!(
            "    seeds {}..{}: {} | span {:+.3} pb ({:+.3}%) | {}",
            20_261_000 + 5 * q,
            20_261_004 + 5 * q,
            means
                .iter()
                .map(|m| format!("{m:.3}"))
                .collect::<Vec<_>>()
                .join(" -> "),
            means[means.len() - 1] - means[0],
            100.0 * (means[means.len() - 1] / means[0] - 1.0),
            if up {
                "monotone up"
            } else if down {
                "monotone down"
            } else {
                "not monotone"
            },
        );
    }
    eprintln!("  {monotone} of {} quintets climb monotonically", seeds / 5);
}

/// What the per-point configuration draw costs on a live-draw row.
///
/// The dynamical-scale rows draw the integration configuration their scale is
/// clustered in from the point's own squared amplitudes, which is one `eval_amp2`
/// and one `set_alpha_s` per point on top of everything the fixed-scale path
/// already does. The card's `sde_strategy` is the switch that decides whether the
/// enhancement weight is the squared amplitude, and it is the *only* thing the
/// two integrands here differ in: same process, same cuts, same clustering, same
/// running coupling, same points. So the gap between them is the draw and nothing
/// else — unlike a dynamical-against-fixed comparison, which also carries the kT
/// clustering and the per-point coupling move.
///
/// Points the cuts reject return before the draw, so the cost is charged on the
/// surviving fraction; the ratio reported is against the same points' total, which
/// is the number an integration budget is spent on. Run with
/// `--ignored --nocapture`, and on an otherwise idle machine.
///
/// Two rows are priced, because the draw does not cost the same on them. On `ℓ⁺ℓ⁻ j`
/// the drawn configuration sets the event's renormalisation scale, so the coupling
/// moves between the draw's `AMP2` and the matrix element and the second evaluation
/// starts from nothing. Drell–Yan at this order carries no strong coupling, so nothing
/// between the two moves and the matrix element reads currents the draw already
/// computed.
#[test]
#[ignore]
fn probe_scale_draw_cost() {
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;
    use std::time::Instant;
    if !dyn_run_present("probe_scale_draw_cost", LLJ_DYN_RUN) {
        return;
    }
    for (run, process) in [(LLJ_DYN_RUN, LLJ_PROCESS), (DY_DRAW_RUN, DY_PROCESS)] {
        let run_dir = validation_dir().join("output").join(run);
        let text = std::fs::read_to_string(run_dir.join("Cards/run_card.dat")).expect("run card");
        let live = RunCard::parse(&text).expect("banked run card parses");
        let off = RunCard::parse(&without_amp2_weights(&text)).expect("patched run card parses");

        let model = common::sm_model();
        let evaluated = EvaluatedModel::from_model(model.clone());
        let groups = groups_for(process, &model, &evaluated, &live);
        let set = load_pdf_set();
        let pdf = set.member(0).expect("PDF member 0");
        let amps: Vec<BoundAmplitude<f64>> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();

        let build = |rc: &RunCard| {
            let mut integ = ProtonIntegrand::new(
                &groups,
                &amps,
                &evaluated,
                &pdf,
                ProtonBeams::from_run_card(rc),
                MU_F,
            )
            .expect("integrand");
            integ
                .use_run_card_scales(&model, &evaluated, rc, Some(&set.info.alpha_s))
                .expect("scale prescription compiles");
            integ.adapt_alphas(LLJ_SEEDS[0], LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, 0.5);
            integ
        };
        let with_draw = build(&live);
        let without_draw = build(&off);
        assert_eq!(
            (with_draw.scale_draw_ndim(), without_draw.scale_draw_ndim()),
            (1, 0),
            "[{run}] the two integrands must differ in the configuration draw and only there"
        );

        let ndim = with_draw.vegas_ndim();
        let mut rng = ChaCha8Rng::seed_from_u64(LLJ_SEEDS[0]);
        let points: Vec<Vec<f64>> = (0..PROBE_POINTS)
            .map(|_| {
                (0..ndim)
                    .map(|_| rand::Rng::random::<f64>(&mut rng))
                    .collect()
            })
            .collect();

        let time = |integ: &ProtonIntegrand<'_>| {
            let take = integ.vegas_ndim();
            let start = Instant::now();
            let mut acc = 0.0;
            for u in &points {
                acc += integ.value(&u[..take]);
            }
            std::hint::black_box(acc);
            start.elapsed().as_secs_f64() / points.len() as f64 * 1e9
        };
        time(&with_draw);
        time(&without_draw);
        let ns_on = time(&with_draw);
        let ns_off = time(&without_draw);
        eprintln!(
            "[{run}] {ns_off:8.1} ns/point without the configuration draw | \
             {ns_on:8.1} ns/point with it | draw {:+.1} ns ({:+.2}% of the per-point budget) \
             over {PROBE_POINTS} points",
            ns_on - ns_off,
            (1.0 - ns_off / ns_on) * 100.0,
        );
    }
}

/// How many points a per-point cost probe averages over.
const PROBE_POINTS: usize = 20_000;

/// The same run card with its enhancement weight taken off the squared amplitude,
/// which is what turns the per-point configuration draw off.
fn without_amp2_weights(text: &str) -> String {
    text.lines()
        .map(|l| {
            if l.contains("= sde_strategy") {
                "  2 = sde_strategy\n".to_string()
            } else {
                format!("{l}\n")
            }
        })
        .collect()
}

/// Seeds per map in the scatter-guard calibration, starting at the gate's first,
/// so the gate's own quintet is the first one read.
const LLJ_DYN_CALIBRATION_SEEDS: u64 = 80;

/// `χ²/dof` at a `1%` false-alarm rate for honest Gaussian errors: on four degrees
/// of freedom (five seeds) and on nineteen (twenty seeds). `χ²₄(0.99) = 13.277`,
/// `χ²₁₉(0.99) = 36.191`.
const CHI2_PER_DOF_P01_4: f64 = 13.277 / 4.0;
const CHI2_PER_DOF_P01_19: f64 = 36.191 / 19.0;

/// What `sigma_llj_dynamical_scale_vs_mg`'s scatter guard reads under the
/// production maps, at the gate's own configuration, over
/// [`LLJ_DYN_CALIBRATION_SEEDS`] seeds.
///
/// The guard forms `χ²/dof` of five seeds about their mean with their quoted
/// errors and fails above [`LLJ_MAX_CHI2_PER_DOF`]. Whether that threshold is
/// calibrated is a property of the estimator, not of any five seeds: this records
/// every seed's value, error and per-channel terms, and reads the all-seed
/// `χ²/dof`, the realised seed spread against the mean quoted error, how many
/// disjoint quintets cross the threshold and the `p = 1%` one on four degrees of
/// freedom, how many disjoint twenty-seed pools cross `p = 1%` on nineteen, and
/// how many seeds sit beyond `3σ` of the all-seed mean.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_dyn_scatter_guard_calibration() {
    llj_scatter_calibration(
        LLJ_DYN_RUN,
        ScaleShape::PerEvent,
        LLJ_DYN_CALIBRATION_SEEDS,
        "default",
        MapOptions::default(),
    );
}

/// [`probe_llj_dyn_scatter_guard_calibration`] with the soft-shaped angle on
/// every split whose parent moves and the log `τ` map.
#[test]
#[ignore]
fn probe_llj_dyn_scatter_guard_calibration_soft_all() {
    llj_scatter_calibration(
        LLJ_DYN_RUN,
        ScaleShape::PerEvent,
        LLJ_DYN_CALIBRATION_SEEDS,
        "soft-all",
        MapOptions {
            split_angle: Some(SplitAngle::SoftAll),
            tau: Some(TauMap::Log),
            ..MapOptions::default()
        },
    );
}

/// [`probe_llj_dyn_scatter_guard_calibration`] under [`MapChoices::LEGACY`]: the
/// isotropic angle and the log `τ` map.
#[test]
#[ignore]
fn probe_llj_dyn_scatter_guard_calibration_legacy() {
    llj_scatter_calibration(
        LLJ_DYN_RUN,
        ScaleShape::PerEvent,
        LLJ_DYN_CALIBRATION_SEEDS,
        "legacy",
        MapOptions::fixed(MapChoices::LEGACY),
    );
}

/// Seeds per map in the fixed-scale scatter calibration, the gate's five first.
const LLJ_FIXED_CALIBRATION_SEEDS: u64 = 80;

/// [`probe_llj_dyn_scatter_guard_calibration`] on `sigma_llj_fixed_scale_vs_mg`'s
/// card, under the production maps, over [`LLJ_FIXED_CALIBRATION_SEEDS`] seeds.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_fixed_scatter_guard_calibration() {
    llj_scatter_calibration(
        "pp_to_llj_fixed",
        ScaleShape::FixedAtMz,
        LLJ_FIXED_CALIBRATION_SEEDS,
        "default",
        MapOptions::default(),
    );
}

/// [`probe_llj_fixed_scatter_guard_calibration`] under [`MapChoices::LEGACY`].
#[test]
#[ignore]
fn probe_llj_fixed_scatter_guard_calibration_legacy() {
    llj_scatter_calibration(
        "pp_to_llj_fixed",
        ScaleShape::FixedAtMz,
        LLJ_FIXED_CALIBRATION_SEEDS,
        "legacy",
        MapOptions::fixed(MapChoices::LEGACY),
    );
}

/// The calibration run behind the scatter probes above: `seeds` seeds from the
/// gate's first, on the banked card of `run`, whose scales must have `shape`,
/// under `maps`.
///
/// Every seed prints one `SCATTER` line and one `CHANNEL` line per sampling
/// channel — the term's selection weight, integral and error in picobarns, and
/// its iteration `χ²/dof` — so a seed reading low can be located in the channels
/// that carry the deficit. The per-channel terms are those of the same VEGAS
/// pass the seed's σ is the sum of.
fn llj_scatter_calibration(
    run: &str,
    shape: ScaleShape,
    seeds: u64,
    label: &str,
    maps: MapOptions,
) {
    use vibegraph::phasespace::GEV2_TO_PB;

    if !dyn_run_present("llj_scatter_calibration", run) {
        return;
    }
    let run_dir = validation_dir().join("output").join(run);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(LLJ_PROCESS, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();
    let mut summary = Vec::new();
    let mut runs: Vec<SeedResult> = Vec::new();
    for k in 0..seeds {
        let clock = Stopwatch::start();
        let seed = LLJ_SEEDS[0] + k;
        let integ = adapted_integrand(
            &groups,
            &amps,
            &model,
            &evaluated,
            &set,
            &pdf,
            &rc,
            (LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, LLJ_NEVAL, LLJ_NITER),
            seed,
            true,
            &mut summary,
            true,
            shape,
            maps,
            MirroredCut::Physical,
        );
        let (channels, total) = integ.adapt_grids(LLJ_NEVAL, LLJ_NITER, seed);
        assert_no_scale_draw_fallbacks(&integ);
        let (sigma_pb, sigma_err_pb) = (total.integral * GEV2_TO_PB, total.std_dev * GEV2_TO_PB);
        eprintln!(
            "SCATTER map={label} seed={seed} sigma_pb={sigma_pb:.6} err_pb={sigma_err_pb:.6} \
             iter_chi2={:.3} seconds={:.1}",
            Chi2PerDof(total.chi2_per_dof),
            clock.seconds()
        );
        for (j, (id, term)) in integ.channel_ids().iter().zip(&channels).enumerate() {
            eprintln!(
                "CHANNEL map={label} seed={seed} index={j} group={} channel={} alpha={:.6e} \
                 sigma_pb={:.6} err_pb={:.6} iter_chi2={:.3}",
                id.group,
                id.channel,
                term.alpha,
                term.result.integral * GEV2_TO_PB,
                term.result.std_dev * GEV2_TO_PB,
                Chi2PerDof(term.result.chi2_per_dof)
            );
        }
        runs.push(SeedResult {
            seed,
            sigma_pb,
            sigma_err_pb,
        });
    }
    let all = combine(&runs);
    let (mean, chi2) = (all.mean, all.chi2_per_dof);
    let n = runs.len() as f64;
    let sd = all.spread * n.sqrt();
    let quoted = runs.iter().map(|r| r.sigma_err_pb).sum::<f64>() / n;
    let quintets: Vec<f64> = runs.chunks(5).map(|q| combine(q).chi2_per_dof).collect();
    let pools: Vec<f64> = runs
        .as_chunks::<20>()
        .0
        .iter()
        .map(|q| combine(q.as_slice()).chi2_per_dof)
        .collect();
    let above = |v: &[f64], limit: f64| v.iter().filter(|&&c| c > limit).count();
    let beyond_3sigma: Vec<u64> = runs
        .iter()
        .filter(|r| ((r.sigma_pb - mean) / r.sigma_err_pb).abs() > 3.0)
        .map(|r| r.seed)
        .collect();
    eprintln!(
        "── {run} [{label}] at {LLJ_NEVAL} x {LLJ_NITER}: {} seeds, mean {mean:.4} pb, \
         χ²/dof {chi2:.2}, sd {:.3}% against mean quoted {:.3}% (ratio {:.2})\n   \
         quintet χ²/dof {quintets:.2?}: {} of {} above {LLJ_MAX_CHI2_PER_DOF}, {} above \
         {CHI2_PER_DOF_P01_4:.2}\n   20-seed χ²/dof {pools:.2?}: {} of {} above \
         {CHI2_PER_DOF_P01_19:.2}\n   seeds beyond 3σ of the mean: {beyond_3sigma:?}",
        runs.len(),
        100.0 * sd / mean,
        100.0 * quoted / mean,
        sd / quoted,
        above(&quintets, LLJ_MAX_CHI2_PER_DOF),
        quintets.len(),
        above(&quintets, CHI2_PER_DOF_P01_4),
        above(&pools, CHI2_PER_DOF_P01_19),
        pools.len(),
    );
}

/// Where `p p > l+ l- j`'s sampling variance actually lives.
///
/// The row costs several times MadGraph's evaluations for the same accuracy, and
/// its per-seed spread is two to five times what five seeds' scatter suggests
/// (`probe_llj_seed_ensemble`); both are one statement: the weight distribution
/// has a tail heavy enough that the sample mean and the empirical variance both
/// converge slowly. Knowing the tail
/// index is not knowing where it comes from, and the fix — if there is one — is
/// a map, so this decomposes the variance by channel and by the kinematics of
/// the points that carry it.
///
/// Reads, per channel: the σ share, the variance share, the fraction of the
/// channel's own second moment carried by its heaviest 0.1% of draws, and a Hill
/// tail index over the top 1%. Then the same second moment binned in the
/// variables the maps are built out of — the lepton-pair mass the timelike pole
/// sits on, the jet `pT` the spacelike ones are cut at, and the partonic `√ŝ`
/// the shared outer map draws.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_weight_tail_regions() {
    const SEED: u64 = 20_260_719;
    const DRAWS_PER_CHANNEL: usize = 200_000;

    // The two cards differ in `mmll` and in nothing else — 0 against 50 GeV — so
    // running both turns "the tail lives at low lepton-pair mass" from a reading
    // of one table into a controlled comparison.
    for run in ["pp_to_llj", "pp_to_llj_dyn"] {
        weight_tail_of(run, SEED, DRAWS_PER_CHANNEL);
    }
}

/// One run card's weight-tail decomposition, printed. Split out of the probe so
/// the two cards run under identical code.
fn weight_tail_of(run: &str, seed: u64, draws_per_channel: usize) {
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;
    use vibegraph::phasespace::rng::{SubStream, SCALE_DRAW_STREAM_BASE};

    if !dyn_run_present("probe_llj_weight_tail_regions", run) {
        return;
    }
    let run_dir = validation_dir().join("output").join(run);
    let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for("p p > l+ l- j", &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();
    let mut integ = ProtonIntegrand::new(
        &groups,
        &amps,
        &evaluated,
        &pdf,
        ProtonBeams::from_run_card(&rc),
        MU_F,
    )
    .expect("hadronic integrand");
    integ
        .use_run_card_scales(&model, &evaluated, &rc, Some(&set.info.alpha_s))
        .expect("run card scale prescription compiles");
    integ.adapt_alphas(seed, LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, 0.5);
    let (channels, total) = integ.adapt_grids(LLJ_NEVAL, LLJ_NITER, seed);
    eprintln!(
        "── {run}: trained at {LLJ_NEVAL} x {LLJ_NITER}, σ̂ = {:.6e} ± {:.3e} (χ²/dof {:.2}), \
         τ_min = {:.3e}, {} channels ──",
        total.integral,
        total.std_dev,
        Chi2PerDof(total.chi2_per_dof),
        integ.tau_min(),
        channels.len(),
    );

    let ndim = integ.channel_grid_ndim();
    let scale_ndim = integ.scale_draw_ndim();

    // What a *fresh* grid accepts, against what the trained one does (the
    // `nonzero` column below). A rejected point short-circuits before the matrix
    // element, so the average point gets more expensive exactly as the sampler
    // gets better at finding the fiducial region — which is the shape of the
    // per-iteration ns/eval climb.
    {
        const ACCEPT_DRAWS: usize = 100_000;
        let mut u = vec![0.0f64; ndim + scale_ndim];
        let fresh = vibegraph::vegas::VegasGrid::new(ndim, 64, 1.5);
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xACCE);
        let mut trailing = SubStream::from_stream(seed ^ 0xACCE, SCALE_DRAW_STREAM_BASE);
        let mut passed = 0usize;
        for k in 0..ACCEPT_DRAWS {
            let j = k % channels.len();
            fresh.draw(&mut rng, &mut u[..ndim]);
            trailing.fill_uniforms(&mut u[ndim..]);
            if integ.event_in_channel(j, &u).is_some() {
                passed += 1;
            }
        }
        eprintln!(
            "  cut acceptance on an untrained grid: {:.1}% over {ACCEPT_DRAWS} draws",
            100.0 * passed as f64 / ACCEPT_DRAWS as f64
        );
    }

    // The bins the maps are built out of. `m_ll` is where the timelike poles are
    // — the Z's Breit-Wigner and the photon's zero-width log map — `pT(j)` is
    // where the spacelike ones are cut, and `√ŝ` is the one variable no channel
    // maps: the shared logarithmic `(τ, y)` draw sets it before a channel is
    // consulted.
    let mll_edges = [0.0, 5.0, 10.0, 20.0, 40.0, 70.0, 88.0, 94.0, 120.0, 200.0];
    let ptj_edges = [20.0, 25.0, 35.0, 50.0, 80.0, 150.0, 400.0];
    let shat_edges = [0.0, 150.0, 250.0, 400.0, 700.0, 1500.0, 4000.0];
    let bin = |edges: &[f64], v: f64| edges.iter().rposition(|&e| v >= e).unwrap_or(0);
    let mut mll_m2 = vec![0.0f64; mll_edges.len()];
    let mut ptj_m2 = vec![0.0f64; ptj_edges.len()];
    let mut shat_m2 = vec![0.0f64; shat_edges.len()];
    let mut mll_sum = vec![0.0f64; mll_edges.len()];
    let mut ptj_sum = vec![0.0f64; ptj_edges.len()];
    let mut shat_sum = vec![0.0f64; shat_edges.len()];

    struct Row {
        j: usize,
        sum: f64,
        m2: f64,
        nonzero: usize,
        top_share: f64,
        hill: f64,
        peak: (f64, f64, f64, f64),
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut u = vec![0.0f64; ndim + scale_ndim];

    for (j, ch) in channels.iter().enumerate() {
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x7A11);
        rng.set_stream(j as u64);
        let mut trailing = SubStream::from_stream(seed ^ 0x7A11, SCALE_DRAW_STREAM_BASE + j as u64);
        let mut weights: Vec<f64> = Vec::new();
        let mut sum = 0.0f64;
        let mut m2 = 0.0f64;
        let mut peak = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for _ in 0..draws_per_channel {
            let jac = ch.grid.draw(&mut rng, &mut u[..ndim]);
            trailing.fill_uniforms(&mut u[ndim..]);
            let Some(ev) = integ.event_in_channel(j, &u) else {
                continue;
            };
            let w = jac * ev.weight;
            if !(w > 0.0) {
                continue;
            }
            sum += w;
            m2 += w * w;
            weights.push(w);
            let ll = ev.lab[2] + ev.lab[3];
            let mll = ll.m2().max(0.0).sqrt();
            let jet = ev.lab[4];
            let ptj = (jet.px() * jet.px() + jet.py() * jet.py()).sqrt();
            let shat = (SQRT_S_HAD * SQRT_S_HAD * ev.x[0] * ev.x[1]).sqrt();
            mll_m2[bin(&mll_edges, mll)] += w * w;
            ptj_m2[bin(&ptj_edges, ptj)] += w * w;
            shat_m2[bin(&shat_edges, shat)] += w * w;
            mll_sum[bin(&mll_edges, mll)] += w;
            ptj_sum[bin(&ptj_edges, ptj)] += w;
            shat_sum[bin(&shat_edges, shat)] += w;
            if w * w > peak.0 {
                peak = (w * w, mll, ptj, shat);
            }
        }
        weights.sort_by(f64::total_cmp);
        let n = weights.len();
        let top = n / 1000;
        let top_share = if top > 0 {
            weights[n - top..].iter().map(|w| w * w).sum::<f64>() / m2
        } else {
            f64::NAN
        };
        // Hill's estimator on the top 1%: `α = (k / Σ ln(w_(n-i)/w_(n-k)))`, the
        // maximum-likelihood tail index of a Pareto upper tail. Below 2 the
        // variance does not exist and no error bar on this channel means
        // anything; near 2 it exists but converges arbitrarily slowly.
        let k = (n / 100).max(1);
        let hill = if n > 100 && weights[n - k] > 0.0 {
            let s: f64 = weights[n - k..]
                .iter()
                .map(|w| (w / weights[n - k]).ln())
                .sum();
            k as f64 / s
        } else {
            f64::NAN
        };
        rows.push(Row {
            j,
            sum,
            m2,
            nonzero: n,
            top_share,
            hill,
            peak,
        });
    }

    let sum_all: f64 = rows.iter().map(|r| r.sum).sum();
    let m2_all: f64 = rows.iter().map(|r| r.m2).sum();
    eprintln!(
        "\n  ch |  σ share | var share | nonzero |  top 0.1% of M2 | Hill α | peak at \
         (m_ll, pT_j, √ŝ)"
    );
    let mut order: Vec<&Row> = rows.iter().collect();
    order.sort_by(|a, b| b.m2.total_cmp(&a.m2));
    for r in order {
        eprintln!(
            "  {:>2} | {:>7.3}% | {:>8.3}% | {:>7} | {:>14.1}% | {:>6.2} | {:>7.1} {:>7.1} {:>8.1}",
            r.j,
            100.0 * r.sum / sum_all,
            100.0 * r.m2 / m2_all,
            r.nonzero,
            100.0 * r.top_share,
            r.hill,
            r.peak.1,
            r.peak.2,
            r.peak.3,
        );
    }

    let table = |name: &str, edges: &[f64], m2: &[f64], sums: &[f64]| {
        let m2_tot: f64 = m2.iter().sum();
        let s_tot: f64 = sums.iter().sum();
        eprintln!("\n  {name}: σ share and variance share by bin");
        for (i, &e) in edges.iter().enumerate() {
            let hi = edges.get(i + 1).copied().unwrap_or(f64::INFINITY);
            eprintln!(
                "    [{e:>7.1}, {hi:>7.1}) : σ {:>7.3}%  var {:>7.3}%  (var/σ ratio {:>6.2})",
                100.0 * sums[i] / s_tot,
                100.0 * m2[i] / m2_tot,
                (m2[i] / m2_tot) / (sums[i] / s_tot).max(1.0e-30),
            );
        }
    };
    table("m_ll [GeV]", &mll_edges, &mll_m2, &mll_sum);
    table("pT(j) [GeV]", &ptj_edges, &ptj_m2, &ptj_sum);
    table("√ŝ [GeV]", &shat_edges, &shat_m2, &shat_sum);
}

/// Every dynamical-scale proton row, at the budget its gate enforces, over a
/// caller-chosen seed range — the instrument that re-measures those rows when
/// something the per-event scale reads changes.
///
/// `VG_SWEEP_ROWS` names the rows (comma-separated manifest keys, default all
/// six), `VG_SWEEP_SEEDS` the seed count (default 5) and `VG_SWEEP_SEED0` the
/// first seed (default each row's own first gate seed, so the first five
/// reproduce the gate's). Each seed prints one `SWEEP` line — row, seed, σ and
/// its error in pb — for a script to pair against another build's, and each
/// row closes with the unweighted mean, its error, the seeds' χ²/dof about it
/// and the pull against MadGraph.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_dynamic_rows_seed_sweep() {
    /// A row, its process, `(survey, adapt iterations, neval, niter)` and its gate
    /// seeds.
    type SweepRow = (
        &'static str,
        &'static str,
        (usize, usize, usize, usize),
        &'static [u64],
    );
    let rows: &[SweepRow] = &[
        (
            LLJ_DYN_RUN,
            LLJ_PROCESS,
            (LLJ_ADAPT_SURVEY, LLJ_ADAPT_ITERS, LLJ_NEVAL, LLJ_NITER),
            LLJ_SEEDS,
        ),
        (
            JJ_RUN,
            JJ_PROCESS,
            (JJ_ADAPT_SURVEY, JJ_ADAPT_ITERS, JJ_NEVAL, JJ_NITER),
            JJ_SEEDS,
        ),
        (
            RECARDED_ROWS[0].0,
            RECARDED_ROWS[0].1,
            (
                RECARDED_ADAPT_SURVEY,
                RECARDED_ADAPT_ITERS,
                RECARDED_ROWS[0].2,
                RECARDED_NITER,
            ),
            RECARDED_SEEDS,
        ),
        (
            RECARDED_ROWS[1].0,
            RECARDED_ROWS[1].1,
            (
                RECARDED_ADAPT_SURVEY,
                RECARDED_ADAPT_ITERS,
                RECARDED_ROWS[1].2,
                RECARDED_NITER,
            ),
            RECARDED_SEEDS,
        ),
        (
            RECARDED_ROWS[2].0,
            RECARDED_ROWS[2].1,
            (
                RECARDED_ADAPT_SURVEY,
                RECARDED_ADAPT_ITERS,
                RECARDED_ROWS[2].2,
                RECARDED_NITER,
            ),
            RECARDED_SEEDS,
        ),
        (
            RECARDED_ROWS[3].0,
            RECARDED_ROWS[3].1,
            (
                RECARDED_ADAPT_SURVEY,
                RECARDED_ADAPT_ITERS,
                RECARDED_ROWS[3].2,
                RECARDED_NITER,
            ),
            RECARDED_SEEDS,
        ),
    ];
    let wanted: Option<Vec<String>> = std::env::var("VG_SWEEP_ROWS")
        .ok()
        .map(|s| s.split(',').map(str::to_string).collect());
    let n_seeds: u64 = std::env::var("VG_SWEEP_SEEDS")
        .ok()
        .map_or(5, |s| s.parse().expect("VG_SWEEP_SEEDS is a count"));
    let seed0: Option<u64> = std::env::var("VG_SWEEP_SEED0")
        .ok()
        .map(|s| s.parse().expect("VG_SWEEP_SEED0 is a seed"));

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    for &(run, process, budget, gate_seeds) in rows {
        if wanted.as_ref().is_some_and(|w| !w.iter().any(|r| r == run)) {
            continue;
        }
        if !dyn_run_present("probe_dynamic_rows_seed_sweep", run) {
            continue;
        }
        let run_dir = validation_dir().join("output").join(run);
        let rc = RunCard::parse_file(&run_dir.join("Cards/run_card.dat")).expect("banked run card");
        let (mg, mg_err) = banked_llj_sigma(&run_dir);
        let groups = groups_for(process, &model, &evaluated, &rc);
        let amps: Vec<BoundAmplitude<f64>> = groups
            .groups()
            .iter()
            .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
            .collect();
        let expect_alpha_s = process != "p p > l+ l-";
        let first = seed0.unwrap_or(gate_seeds[0]);
        let clock = Stopwatch::start();
        let mut runs = Vec::new();
        let mut summary = Vec::new();
        for seed in first..first + n_seeds {
            let (sigma, err) = run_seed_shaped(
                &groups,
                &amps,
                &model,
                &evaluated,
                &set,
                &pdf,
                &rc,
                budget,
                seed,
                expect_alpha_s,
                &mut summary,
                true,
                ScaleShape::PerEvent,
            );
            eprintln!("SWEEP {run} {seed} {sigma:.9e} {err:.6e}");
            runs.push(SeedResult {
                seed,
                sigma_pb: sigma,
                sigma_err_pb: err,
            });
        }
        let SeedMean {
            mean,
            err: mean_err,
            chi2_per_dof: chi2,
            ..
        } = combine(&runs);
        eprintln!(
            "SWEEP-ROW {run}: {} seeds from {first} at {} x {}: σ = {mean:.6e} ± {mean_err:.3e} pb \
             | χ²/dof {chi2:.2} | MG {mg:.6e} ± {mg_err:.3e} | pull {:+.2} | rel {:+.4} | {:.0} s",
            runs.len(),
            budget.2,
            budget.3,
            (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt(),
            mean / mg - 1.0,
            clock.seconds(),
        );
    }
}

/// Seeds the MLM pure-cut row is measured on.
const XQCUT_ONLY_SEEDS: &[u64] = &[20260941, 20260942, 20260943, 20260944, 20260945];
const XQCUT_ONLY_NEVAL: usize = 150_000;

/// A seeded MadEvent reference read under the manifest's seed policy
/// ([`combine`]): the seeds' unweighted mean, with `max(quoted, spread / √n)`.
///
/// `part` selects one process's share of each run (its `by_lprup` entry, the
/// `@N` of the proc card); `None` reads the run's total.
///
/// Where the bundle carries a seed record for the row ([`common::seed_record`]),
/// its fresh-directory seeds are read instead of `file`.
fn seeded_reference(file: &str, row: &str, part: Option<&str>) -> (f64, f64, usize) {
    let output = validation_dir().join("output");
    let seeded = match part {
        Some(id) => common::seed_record::part_reference(&output, row, id),
        None => common::seed_record::reference(&output, row),
    };
    if let Some(seeded) = seeded {
        return (seeded.mean(), seeded.err(), seeded.read.n);
    }
    let path = validation_dir().join(file);
    let v: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("seeded reference")).expect("parses");
    let runs = v["rows"][row]["runs"].as_array().expect("runs");
    let pairs: Vec<(f64, f64)> = runs
        .iter()
        .map(|r| {
            let entry = match part {
                Some(id) => &r["by_lprup"][id],
                None => r,
            };
            (
                entry["sigma_pb"]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{row} {part:?}: sigma_pb")),
                entry["err_pb"]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{row} {part:?}: err_pb")),
            )
        })
        .collect();
    let read = combine(&pairs);
    (read.mean, read.err, read.n)
}

/// The largest |pull| of the seed means, both sides read under the seed policy,
/// an MLM σ cell may show when it gates.
const MLM_MAX_PULL: f64 = 3.0;

/// The 0.1% and 99.9% points of χ²/dof over a sweep's seeds, by seed count:
/// the band this side's scatter must sit in for a gating MLM σ cell. A χ²/dof
/// far below one is as much a sign of correlated seeds as one far above is of
/// a missed region.
fn mlm_chi2_band(seeds: usize) -> (f64, f64) {
    match seeds {
        5 => (0.0227, 4.617),
        10 => (0.128, 3.097),
        n => panic!("no χ²/dof band is tabulated for {n} seeds"),
    }
}

/// Write one MLM σ cell and return whether it passed: `info` cells always pass,
/// `gate` cells need |pull| < [`MLM_MAX_PULL`] and χ²/dof inside
/// [`mlm_chi2_band`].
#[allow(clippy::too_many_arguments)]
fn write_mlm_sigma_cell(
    row: &str,
    variant: Option<&str>,
    process: &str,
    mode: &'static str,
    runs: &[SeedResult],
    mg: (f64, f64, usize),
    budget: (usize, usize),
    summary: &[ChannelSummary],
    duration_s: f64,
) -> bool {
    let (mg, mg_err, mg_seeds) = mg;
    let SeedMean {
        mean,
        err: mean_err,
        chi2_per_dof: chi2,
        ..
    } = combine(runs);
    let pull = (mean - mg) / (mean_err * mean_err + mg_err * mg_err).sqrt();
    let rel = mean / mg - 1.0;
    let band = mlm_chi2_band(runs.len());
    let pass = pull.abs() < MLM_MAX_PULL && chi2 > band.0 && chi2 < band.1;
    let label = variant.map_or(String::new(), |v| format!(" {v}"));
    eprintln!(
        "[{row}{label}] vibegraph σ = {mean:.6e} ± {mean_err:.3e} pb ({} seeds, χ²/dof = {chi2:.2}, \
         band {:.3}-{:.3}) | MadEvent σ = {mg:.6e} ± {mg_err:.3e} pb ({mg_seeds} seeds) \
         | pull = {pull:+.2} | rel = {rel:+.4} | {mode}: {}",
        runs.len(),
        band.0,
        band.1,
        match (mode, pass) {
            ("gate", true) => "pass",
            ("gate", false) => "FAIL",
            (_, true) => "within the gate's tolerance",
            (_, false) => "outside the gate's tolerance",
        }
    );

    let mut cell = IntegralsRow::new(row, process, mode);
    if let Some(v) = variant {
        cell = cell.with_variant(v);
    }
    cell.status = match (mode, pass) {
        ("gate", true) => "pass",
        ("gate", false) => "fail",
        _ => "info",
    };
    cell.sigma_vg_pb = mean;
    cell.sigma_vg_err_pb = mean_err;
    cell.sigma_mg_pb = mg;
    cell.sigma_mg_err_pb = mg_err;
    cell.pull = pull;
    cell.rel = rel;
    cell.chi2_dof = chi2;
    cell.seeds = runs.iter().map(|r| r.seed).collect();
    cell.per_seed = runs.to_vec();
    cell.neval = budget.0;
    cell.niter = budget.1;
    cell.subsampler = summary.to_vec();
    cell.note = Some(format!(
        "{} seeds at {} x {} against MadEvent's {mg_seeds} runs, both read under the seed policy \
         (mean +- max(quoted, spread/sqrt(n)))",
        runs.len(),
        budget.0,
        budget.1
    ));
    cell.duration_s = Some(duration_s);
    cell.write();
    mode != "gate" || pass
}

/// σ(p p → e⁺e⁻ j) with `xqcut = 20` as a pure cut (`ickkw = 0`) against
/// MadEvent's ten seeds.
///
/// No reweighting enters this row, so it isolates what `xqcut` changes on its
/// own: `setcuts.f`'s rewrite of the jet cuts (`ptj = mmjj = xqcut`,
/// `drjj = drjl = 0`) and the clustering's rejection of a jet vertex below
/// `xqcut`, on top of the clustering scale with `pdfwgt = F`. Its per-event
/// scales are gated against MadEvent's dump by `validate_mlm_dumps`.
#[test]
#[ignore = "long tier: minutes of integration; `pixi run validate-mlm-sigma` runs this"]
fn sigma_llj_xqcut_only_vs_madevent() {
    mlm_sigma_row("pp_to_llj_xqcut_only", XQCUT_ONLY_SEEDS, "gate");
}

/// σ(p p → e⁺e⁻ j) matched (`ickkw = 1`, `xqcut = 20`) against MadEvent's ten
/// seeds: the row `rewgt`'s `αs` and density ratios reach σ on, +26% over the
/// pure-cut row. Its factors are gated per event by `validate_mlm_dumps`.
#[test]
#[ignore = "long tier: minutes of integration; `pixi run validate-mlm-sigma` runs this"]
fn sigma_llj_mlm_vs_madevent() {
    mlm_sigma_row("pp_to_llj_mlm", MLM_SEEDS, "gate");
}

/// The same row at `alpsfact = 2` with systematics off: where `alpsfact`
/// enters (the `αs` numerator's scale only) moves σ by 10%.
#[test]
#[ignore = "long tier: minutes of integration; `pixi run validate-mlm-sigma` runs this"]
fn sigma_llj_mlm_alps2_vs_madevent() {
    mlm_sigma_row("pp_to_llj_mlm_alps2", MLM_ALPS2_SEEDS, "gate");
}

/// Ten seeds, twice the pure-cut row's. The row's recorded reading over them is
/// χ²/dof `0.86`, inside its `0.13`–`3.10` band; a five-seed read of this row has
/// measured `2.9`, more scatter than the quoted errors, and no five-seed reading
/// since says five would now suffice.
const MLM_SEEDS: &[u64] = &[
    20260951, 20260952, 20260953, 20260954, 20260955, 20260956, 20260957, 20260958, 20260959,
    20260960,
];
const MLM_ALPS2_SEEDS: &[u64] = &[20260961, 20260962, 20260963, 20260964, 20260965];

/// One MLM row's seeded σ against MadEvent's seeds, recorded under `mode` and
/// asserted when it gates.
fn mlm_sigma_row(row: &str, seeds: &[u64], mode: &'static str) {
    let process = "p p > e+ e- j";
    let clock = Stopwatch::start();
    let rc = RunCard::parse_file(&validation_dir().join(format!("{row}_run_card.dat")))
        .expect("run card");
    let mg = seeded_reference("mlm_sigma_reference.json", row, None);

    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let groups = groups_for(process, &model, &evaluated, &rc);
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let amps: Vec<BoundAmplitude<f64>> = groups
        .groups()
        .iter()
        .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
        .collect();

    let mut summary = Vec::new();
    let mut runs: Vec<SeedResult> = Vec::new();
    for &seed in seeds {
        let (sigma, err) = run_seed_shaped(
            &groups,
            &amps,
            &model,
            &evaluated,
            &set,
            &pdf,
            &rc,
            (
                RECARDED_ADAPT_SURVEY,
                RECARDED_ADAPT_ITERS,
                XQCUT_ONLY_NEVAL,
                RECARDED_NITER,
            ),
            seed,
            true,
            &mut summary,
            true,
            ScaleShape::PerEvent,
        );
        eprintln!(
            "[{row} seed {seed}] vibegraph σ = {sigma:.6e} ± {err:.3e} pb | rel = {:+.4}",
            sigma / mg.0 - 1.0
        );
        runs.push(SeedResult {
            seed,
            sigma_pb: sigma,
            sigma_err_pb: err,
        });
    }

    let pass = write_mlm_sigma_cell(
        row,
        None,
        process,
        mode,
        &runs,
        mg,
        (XQCUT_ONLY_NEVAL, RECARDED_NITER),
        &summary,
        clock.seconds(),
    );
    assert!(
        pass,
        "{row}: σ outside the gate's tolerance (see the line above)"
    );
}

/// The mixed-multiplicity rows' budget per seed: the composite's own
/// `--fixed-budget --allocate neyman --neval 200000 --niter 8`, with the
/// α-survey the CLI derives from it (`neval` clamped to 10 000–40 000 points,
/// six iterations, damping ½).
const MIXED_NEVAL: usize = 200_000;
const MIXED_NITER: usize = 8;
const MIXED_ADAPT_SURVEY: usize = 40_000;
const MIXED_ADAPT_ITERS: usize = 6;
const MIXED_ADAPT_DAMPING: f64 = 0.5;

/// Ten seeds a mixed row: the seeds the matched Pythia comparison's vibegraph
/// samples are integrated on.
const MIXED_SEEDS: &[u64] = &[
    20260928, 20260929, 20260930, 20260931, 20260932, 20260933, 20260934, 20260935, 20260936,
    20260937,
];

/// σ(p p → e⁺e⁻ + 0, 1, 2 jets), MLM-matched at `xqcut = 20`, per `@N` and in
/// total, against MadEvent's 21 independently generated directories.
///
/// The composite multiplicity integrand: one [`ProtonIntegrand`] per
/// multiplicity, each with its own channels and grids, integrated as one channel
/// list. It sees whether each multiplicity's matched cross section — the
/// `xqcut` cut, both clustering calls and `rewgt` on every point — and the
/// budget the composite shares out among them reproduce MadEvent's. The
/// per-event fields beneath it are gated by `validate_mlm_dumps`.
///
/// Two registered deviations push `@2` up by about 0.7% together: the permuted
/// `P1` of MadEvent's first clustering call (about +0.33 pb) and the generic
/// 2 → 4 offset (about +0.6 pb). The gate carries no allowance for them, so it
/// stays inside 3σ only while this side's `@2` error is near its measured size.
#[test]
#[ignore = "long tier: minutes of integration; `pixi run validate-mlm-sigma` runs this"]
fn sigma_ll_0j2j_mlm_vs_madevent() {
    mlm_mixed_sigma_row(
        "pp_to_ll_0j2j_mlm",
        &[false, true, true],
        MIXED_SEEDS,
        "gate",
    );
}

/// σ(p p → t t̄ + 0, 1 jets), MLM-matched at `xqcut = 30`, per `@N` and in
/// total, against the row's seed record (fresh-directory MadEvent seeds at
/// `hard_survey = 2`): the massive-core branches of the clustering under
/// matching.
#[test]
#[ignore = "long tier: minutes of integration; `pixi run validate-mlm-sigma` runs this"]
fn sigma_ttx_0j1j_mlm_vs_madevent() {
    mlm_mixed_sigma_row("pp_to_ttx_0j1j_mlm", &[true, true], MIXED_SEEDS, "gate");
}

/// One mixed-multiplicity MLM row's seeded σ, built and integrated the way
/// `vibegraph integrate` builds a proton-beam card of several multiplicities,
/// written as one cell per `@N` and one for the total.
///
/// `alpha_s` says, per multiplicity, whether its matrix element must carry the
/// strong coupling, asserted as [`run_seed`] asserts it.
fn mlm_mixed_sigma_row(row: &str, alpha_s: &[bool], seeds: &[u64], mode: &'static str) {
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};
    use vibegraph::diagrams::forbidden_onshell_ids;
    use vibegraph::hadronic::Observable;
    use vibegraph::multiplicity::{split_by_multiplicity, union_shape, MultiplicitySum};
    use vibegraph::onshell::group_vetoes;
    use vibegraph::proton::process_shape;

    let clock = Stopwatch::start();
    let rc = RunCard::parse_file(&validation_dir().join(format!("{row}_run_card.dat")))
        .expect("run card");
    // The process lines of the row's MadGraph script; its `output` and `launch`
    // dialogue are MadGraph's, and the run card carries what the dialogue set.
    let script = validation_dir().join(format!("scripts/{row}.mg5"));
    let lines: Vec<String> = std::fs::read_to_string(&script)
        .expect("the row's MadGraph script")
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("generate ") || l.starts_with("add process "))
        .map(String::from)
        .collect();
    let proc_card = parse_proc_card(&lines.join("\n"), &ParsingOptions::default())
        .expect("the row's process lines");
    let model = common::sm_model();
    let evaluated = EvaluatedModel::from_model(model.clone());
    let set = load_pdf_set();
    let pdf = set.member(0).expect("PDF member 0");
    let beams = ProtonBeams::from_run_card(&rc);
    let sqrt_s_had = beams.sqrt_s();

    let sets = generate_from_proc_card(&proc_card, &model).expect("enumeration");
    let forbidden = forbidden_onshell_ids(&proc_card, &model).expect("on-shell vetoes");
    let mut groups = Vec::new();
    let mut vetoes = Vec::new();
    for part in split_by_multiplicity(sets, &rc) {
        let g = derive_flavor_groups(part, &model, &evaluated, &rc).expect("flavour groups");
        vetoes.push(group_vetoes(&g, &forbidden, &evaluated, &rc).expect("vetoes"));
        groups.push(g);
    }
    assert_eq!(groups.len(), alpha_s.len(), "{row}: multiplicities");
    // Each multiplicity is one `@N` here, and that `N` keys MadEvent's
    // per-process cross sections (`by_lprup`).
    let ids: Vec<String> = groups
        .iter()
        .map(|g| {
            let ids: BTreeSet<u32> = g
                .groups()
                .iter()
                .flat_map(|grp| grp.members().iter().map(|m| m.process))
                .collect();
            assert_eq!(
                ids.len(),
                1,
                "{row}: a multiplicity spans processes {ids:?}"
            );
            ids.into_iter().next().unwrap().to_string()
        })
        .collect();
    let amps: Vec<Vec<BoundAmplitude<f64>>> = groups
        .iter()
        .map(|part| {
            part.groups()
                .iter()
                .map(|g| BoundAmplitude::<f64>::bind(g.evaluator(), &evaluated))
                .collect()
        })
        .collect();
    let maps = MapOptions::fixed(
        MapOptions::default().resolve(&union_shape(
            groups
                .iter()
                .map(|g| process_shape(g, &evaluated, sqrt_s_had)),
        )),
    );

    let unit = Observable::CrossSection.per_natural_unit();
    let mut per_part: Vec<Vec<SeedResult>> = vec![Vec::new(); groups.len()];
    let mut total: Vec<SeedResult> = Vec::new();
    let mut summary: Vec<ChannelSummary> = Vec::new();
    for &seed in seeds {
        let seed_clock = Stopwatch::start();
        let mut parts = Vec::with_capacity(groups.len());
        for (k, ((part_groups, part_amps), part_vetoes)) in
            groups.iter().zip(&amps).zip(&vetoes).enumerate()
        {
            let mut integ = ProtonIntegrand::new_with_maps(
                part_groups,
                part_amps,
                &evaluated,
                &pdf,
                beams,
                rc.dsqrt_q2fact1,
                maps,
            )
            .expect("hadronic integrand");
            integ.use_onshell_veto(part_vetoes, &evaluated);
            let report = integ
                .use_run_card_scales(&model, &evaluated, &rc, Some(&set.info.alpha_s))
                .expect("run card scale prescription compiles");
            assert!(
                report.constant_scales.is_none() && report.depends_on_alpha_s == alpha_s[k],
                "{row} @{}: the matched card resolved to {report:?}",
                ids[k]
            );
            parts.push(integ);
        }
        let mut integ = MultiplicitySum::new(parts);
        if summary.is_empty() {
            summary = integ
                .parts()
                .iter()
                .zip(&ids)
                .flat_map(|(part, id)| {
                    subsampler_summary(part).into_iter().map(move |mut s| {
                        s.channel = format!("@{id} {}", s.channel);
                        s
                    })
                })
                .collect();
        }
        integ.adapt_alphas(
            seed,
            MIXED_ADAPT_SURVEY,
            MIXED_ADAPT_ITERS,
            MIXED_ADAPT_DAMPING,
        );
        let (per_channel, result, convergence) = integ.adapt_grids_budget(
            Budget::Fixed {
                neval: MIXED_NEVAL,
                niter: MIXED_NITER,
            },
            BlockAllocation::Neyman,
            seed,
            &StopSignal::new(),
        );
        for (k, part) in integ.parts().iter().enumerate() {
            assert_eq!(
                part.scale_draw_fallbacks(),
                0,
                "{row} @{}: the scale-configuration draw fell back to the sampling channel",
                ids[k]
            );
        }
        let results = integ.part_results(&per_channel, convergence.iterations);
        let line: Vec<String> = results
            .iter()
            .zip(&ids)
            .map(|(r, id)| format!("@{id} {:.6} ± {:.6}", r.integral * unit, r.std_dev * unit))
            .collect();
        eprintln!(
            "[{row} seed {seed}] vibegraph {} | total {:.6} ± {:.6} pb | {:.0} s",
            line.join(" | "),
            result.integral * unit,
            result.std_dev * unit,
            seed_clock.seconds()
        );
        for (k, r) in results.iter().enumerate() {
            per_part[k].push(SeedResult {
                seed,
                sigma_pb: r.integral * unit,
                sigma_err_pb: r.std_dev * unit,
            });
        }
        total.push(SeedResult {
            seed,
            sigma_pb: result.integral * unit,
            sigma_err_pb: result.std_dev * unit,
        });
    }

    let duration = clock.seconds();
    let process = proc_card
        .processes
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let mut failed = Vec::new();
    for (k, runs) in per_part.iter().enumerate() {
        let variant = format!("at{}", ids[k]);
        let mg = seeded_reference("mlm_sigma_reference.json", row, Some(&ids[k]));
        if !write_mlm_sigma_cell(
            row,
            Some(&variant),
            &process,
            mode,
            runs,
            mg,
            (MIXED_NEVAL, MIXED_NITER),
            &summary,
            duration,
        ) {
            failed.push(format!("@{}", ids[k]));
        }
    }
    let mg = seeded_reference("mlm_sigma_reference.json", row, None);
    if !write_mlm_sigma_cell(
        row,
        Some("total"),
        &process,
        mode,
        &total,
        mg,
        (MIXED_NEVAL, MIXED_NITER),
        &summary,
        duration,
    ) {
        failed.push("total".to_string());
    }
    assert!(
        failed.is_empty(),
        "{row}: σ outside the gate's tolerance on {failed:?} (see the lines above)"
    );
}

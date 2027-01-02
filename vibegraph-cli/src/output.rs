//! The run's output mode, and the `--output-ldjson` stream.
//!
//! A run has three things to report: log events, progress events, and its
//! result or refusal. One mode, chosen once in `main` from the flags and the
//! terminal, formats all three:
//!
//! | mode | logs | progress | result or refusal |
//! |---|---|---|---|
//! | [`Mode::Plain`] | text lines on `stderr` | not shown | text lines (result on `stdout`) |
//! | [`Mode::Rich`] | the status pane's scrollback | the status pane | text lines, held until the pane comes down |
//! | [`Mode::Ldjson`] | `log` objects | `progress` objects | one `result` or `refusal` object |
//!
//! # The ldjson schema, version [`SCHEMA_VERSION`]
//!
//! Every line on `stdout` is one JSON object, and every object carries `kind`
//! and `schema_version`. A consumer refuses a `schema_version` it does not
//! know. Everything is on the one stream, so the objects arrive in the order
//! the run produced them; `stderr` carries nothing but what escapes the
//! subscriber (a panic's message).
//!
//! - **`log`**: one per log event at the visible level (`-v`, `-q`,
//!   `--log-level`, `RUST_LOG`), as `tracing-subscriber`'s JSON formatter writes
//!   it: `timestamp`, `level`, `target`, `fields` (the event's fields, with the
//!   text as `fields.message`) and, inside a stage's span, `span` (its `name`).
//! - **`progress`**: one per event on the progress target, whatever the visible
//!   level, in the same layout. `fields` carries the progress field contract of
//!   `vibegraph::progress` verbatim — `stage`, `done`, `total` when known, and
//!   the stage's own fields — so the VEGAS stage's `sigma` and `err` are in the
//!   integrand's natural units (GeV⁻² for a cross section, GeV for a width).
//! - **`result`**: the command's final object, once, after its output is
//!   written: [`IntegrateResult`] for `integrate` and `inspect`,
//!   [`GenerateResult`] for `generate`, and for `enumerate` the paths it wrote
//!   with the `diagrams.json` summary nested under `summary`.
//! - **`refusal`**: in place of a result, once: [`Refusal`]. A refused run
//!   writes no artifact, so this is the only record of why.
//! - **`phase`**: a start and an end record for each phase of `integrate` and
//!   `generate`, whatever the visible level, written and flushed as the phase
//!   is entered and left ([`crate::phase`]): `event` (`start` or `end`),
//!   `phase`, `elapsed_s` since the process started; an end adds `wall_s`,
//!   `outcome` (`ok`, or `failed` when the phase ended in a refusal) and
//!   `sizes`. A run killed from outside leaves the start of the phase it was
//!   in as its last `phase` record.
//!
//! Values are in base units at full precision: cross sections in pb, widths,
//! masses and scales in GeV. An undefined value (a χ²/dof over fewer than two
//! iterations) is `null`. Adding a field to an object, or a `kind` of object,
//! keeps the version, so a reader skips kinds it does not know; removing,
//! renaming or re-meaning a field, or adding an error kind, bumps it.

use std::io::Write;
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::{Map, Value};
use vibegraph::budget::StopReason;
use vibegraph::hadronic::Observable;

use crate::error::{ArtifactReason, CliError, ErrorKind};

/// The ldjson schema's version, on every line.
///
/// Adding a field to any object keeps it, so a reader ignores fields it does
/// not know; removing, renaming or re-meaning a field, or adding or removing an
/// [`ErrorKind`], bumps it.
///
/// Version 4 bounds the `integrate` and `inspect` result by the card's
/// process lines, phase spaces and iterations, whatever the number of
/// configurations and channels: `configurations` and `channels` give way to
/// `configuration_count` and `channel_count`, whose rows are in the artifact
/// and which `inspect --ranking` writes as JSON, and an iteration record loses
/// its `channel_points`, `channel_accepted` and `channel_floors`, which
/// `integrate` logs at the debug level, one event per iteration. It re-means
/// `chi2_per_dof`. That of a run or a part averages each iteration's squared
/// residual over that residual's variance: the iteration's own, plus the
/// mean's taken at the median iteration. It leaves out iterations that quote
/// no variance, as version 3 did. A channel's is its iterations' scatter over
/// their mean quoted variance, over all of them; version 3 left out those that
/// quote none.
///
/// Version 3 adds the stop reason `target_forecast` and narrows `target_met`:
/// a convergence target runs in two stages, and a run whose pilot met the
/// target but whose reported stage quotes an error above it, which version 2
/// called `target_met`, is `target_forecast`.
///
/// Version 2 re-means every χ²/dof the stream carries: the `integrate` and
/// `inspect` result's `chi2_per_dof`, each multiplicity's and each channel's,
/// and the VEGAS progress records'. A run's or a part's value is the χ²/dof
/// of each kept iteration's own total about the reported σ; a channel's is
/// its own iterations' about its term. Both leave out iterations that quote
/// no variance. In version 1 the run's value was the mean of the channels'
/// values, each formed over variances floored at the smallest positive
/// double, and it overflowed on wide channel splits.
pub(crate) const SCHEMA_VERSION: u32 = 4;

/// How one run formats its logs, progress and result.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Text lines, no progress: piped, in the background, or `--no-tui`.
    Plain,
    /// The live status pane on a terminal.
    Rich,
    /// One JSON object per line on `stdout`, under `--output-ldjson`.
    Ldjson,
}

static MODE: OnceLock<Mode> = OnceLock::new();

/// Fix the run's mode. Called once, by `main`, before any command runs; a
/// second call is ignored.
pub(crate) fn set_mode(mode: Mode) {
    let _ = MODE.set(mode);
}

/// The run's mode; [`Mode::Plain`] until `main` has chosen one.
pub(crate) fn mode() -> Mode {
    MODE.get().copied().unwrap_or(Mode::Plain)
}

/// Write `fields` as one line of `kind`, stamped with the schema version.
///
/// The line is written under the `stdout` lock in one call, so lines from the
/// subscriber's threads never interleave mid-object.
pub(crate) fn emit_object(kind: &str, mut fields: Map<String, Value>) {
    fields.insert("kind".to_string(), Value::from(kind));
    fields.insert("schema_version".to_string(), Value::from(SCHEMA_VERSION));
    let mut line =
        serde_json::to_vec(&Value::Object(fields)).expect("a JSON map always serializes");
    line.push(b'\n');
    let mut out = std::io::stdout().lock();
    // A reader that has gone away is not the run's failure.
    let _ = out.write_all(&line);
    let _ = out.flush();
}

/// `value`'s fields as a JSON map.
fn fields_of(value: &impl Serialize) -> Map<String, Value> {
    match serde_json::to_value(value).expect("a result object serializes") {
        Value::Object(map) => map,
        other => panic!("a result object serializes to an object, not {other}"),
    }
}

/// Emit the command's final object, in ldjson mode only: the text modes have
/// printed their result lines already.
pub(crate) fn result(value: &impl Serialize) {
    if mode() == Mode::Ldjson {
        emit_object("result", fields_of(value));
    }
}

/// [`result`] for an object as large as the run's own data, such as one that
/// nests a whole enumeration: the same line, serialized straight into `stdout`.
/// [`result`] holds the object as a JSON tree first, which takes several times
/// the memory of `value` itself. `value` has no `kind` or `schema_version` field
/// of its own, and the fields come in its order.
pub(crate) fn stream_result(value: &impl Serialize) {
    if mode() == Mode::Ldjson {
        // Held for the whole object, so no other thread's line lands inside it.
        let out = std::io::stdout().lock();
        // A reader that has gone away is not the run's failure.
        let _ = write_stamped("result", value, out);
    }
}

/// Write `fields` to `out` as one line of `kind`, stamped with the schema
/// version, as it is serialized, and flush it.
fn write_stamped(kind: &str, fields: &impl Serialize, out: impl Write) -> std::io::Result<()> {
    #[derive(Serialize)]
    struct Stamped<'a, T> {
        kind: &'a str,
        schema_version: u32,
        #[serde(flatten)]
        fields: &'a T,
    }
    let mut out = std::io::BufWriter::new(out);
    let stamped = Stamped {
        kind,
        schema_version: SCHEMA_VERSION,
        fields,
    };
    serde_json::to_writer(&mut out, &stamped)?;
    out.write_all(b"\n")?;
    out.flush()
}

/// A line of the command's text result: printed in the text modes, and
/// dropped in ldjson mode, where the `result` object carries it instead.
pub(crate) fn text_line(line: std::fmt::Arguments<'_>) {
    if mode() != Mode::Ldjson {
        crate::tui::result_line(line);
    }
}

/// The `refusal` object: why the command failed, as a stable kind and the
/// human message.
#[derive(Debug, Serialize, PartialEq)]
struct Refusal {
    error_kind: ErrorKind,
    message: String,
    /// Why an `artifact` refusal happened; absent for every other kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<ArtifactReason>,
}

/// Emit `err` as the run's `refusal` object.
pub(crate) fn refusal(err: &CliError) {
    emit_object(
        "refusal",
        fields_of(&Refusal {
            error_kind: err.kind(),
            message: err.message().to_string(),
            reason: err.reason().cloned(),
        }),
    );
}

/// What an integral measures, by name.
#[derive(Copy, Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ObservableName {
    /// A `2 → n` cross section, in pb.
    CrossSection,
    /// A `1 → n` partial width, in GeV.
    PartialWidth,
}

impl From<Observable> for ObservableName {
    fn from(o: Observable) -> Self {
        match o {
            Observable::CrossSection => ObservableName::CrossSection,
            Observable::PartialWidth => ObservableName::PartialWidth,
        }
    }
}

/// What a convergence target's relative error is relative to, by name.
#[derive(Copy, Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StopDenominator {
    /// `Σ|w|`, the result's `sigma_abs`.
    SigmaAbs,
}

/// Why an integration ended, by name.
#[derive(Copy, Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StopReasonName {
    /// A `--fixed-budget` run spent its iterations.
    FixedBudget,
    /// The consistency-scaled relative error reached `--target-rel`: the
    /// pilot's and the reported stage's both.
    TargetMet,
    /// The pilot's error reached `--target-rel` and sized the reported stage to
    /// reach it in expectation, but the reported stage's own error is above it.
    TargetForecast,
    /// `--max-iters` was reached with the target unmet.
    MaxIters,
    /// The next iteration would have breached `--max-points`, target unmet.
    MaxEvals,
    /// A stop was requested (`q`, `^C`, SIGTERM or SIGINT) and the run ended at
    /// the iteration boundary after it, whatever its budget still allowed.
    Stopped,
    /// The integrand is constant, and one iteration confirmed it.
    Constant,
}

impl From<StopReason> for StopReasonName {
    fn from(s: StopReason) -> Self {
        match s {
            StopReason::Budget => StopReasonName::FixedBudget,
            StopReason::TargetMet => StopReasonName::TargetMet,
            StopReason::TargetForecast => StopReasonName::TargetForecast,
            StopReason::MaxIters => StopReasonName::MaxIters,
            StopReason::MaxPoints => StopReasonName::MaxEvals,
            StopReason::Aborted => StopReasonName::Stopped,
            StopReason::Constant => StopReasonName::Constant,
        }
    }
}

/// The factorization scale the parton densities were read at.
#[derive(Copy, Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum MuF {
    /// No parton densities were read: fixed-energy beams, or a decay.
    NoDensities,
    /// One constant on both beams.
    Constant { gev: f64 },
    /// A constant on each beam, the two different.
    PerBeam { gev: [f64; 2] },
    /// Chosen per event, by the run card's `dynamical_scale_choice`.
    PerEvent { dynamical_scale_choice: i64 },
}

/// The model a run compiled its amplitudes from.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct ModelRef {
    pub(crate) label: String,
    /// The model's content digest, as the artifact records it.
    pub(crate) digest: String,
}

/// Which channel of which decomposition a result belongs to: the artifact's
/// channel key, tagged by `type`.
#[derive(Copy, Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ChannelKeyObject {
    Whole,
    Channel {
        channel: usize,
    },
    GroupChannel {
        group: usize,
        channel: usize,
    },
    MultiplicityChannel {
        final_state: usize,
        group: usize,
        channel: usize,
    },
    MergedChannel {
        final_state: usize,
        group: usize,
        channel: usize,
        pairs: usize,
    },
}

/// One final-state phase space's total, at proton beams.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct MultiplicityResult {
    /// Outgoing legs.
    pub(crate) final_state: usize,
    /// The process numbers (`@N`) the part integrates.
    pub(crate) process_ids: Vec<u32>,
    /// The outgoing masses (GeV) its phase space is built for.
    pub(crate) final_masses: Vec<f64>,
    /// How many of the run's channels belong to it.
    pub(crate) channels: usize,
    pub(crate) sigma: f64,
    pub(crate) sigma_err: f64,
    pub(crate) chi2_per_dof: Option<f64>,
}

/// One process line of the card: what it contributes to the run's `sigma`.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct ProcessLineResult {
    /// The line's place among the card's `generate` and `add process` lines,
    /// from 1.
    pub(crate) line: usize,
    /// The line as `process` spells it.
    pub(crate) process: String,
    /// The process number (`@N`) it carries.
    pub(crate) process_id: u32,
    /// The line's own cross section and its error; the lines' cross sections
    /// add up to the run's. `null` where `sigma_missing` says why.
    pub(crate) sigma: Option<f64>,
    pub(crate) sigma_err: Option<f64>,
    /// Why `sigma` is `null`; `null` where it is not.
    pub(crate) sigma_missing: Option<SigmaMissing>,
    /// Why `sigma` is zero; `null` where it is not.
    pub(crate) zeroed_by: Option<ZeroedBy>,
}

/// Why a process line's cross section is not known.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum SigmaMissing {
    /// The run started from a diagram artifact, which records the process
    /// number of each diagram set and not its line, and `lines` are neighbours
    /// that carry one number. `sigma` is theirs together.
    LinesShareProcessNumber {
        lines: Vec<usize>,
        sigma: f64,
        sigma_err: f64,
    },
}

/// Why a process line's cross section is zero.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ZeroedBy {
    /// The cuts rejected every point. `cut` is the run-card parameter that
    /// alone does so, `null` where none was found to.
    Cuts { cut: Option<String>, why: String },
    /// Every subprocess passes through a coupling that is zero at the card.
    VanishingMatrixElement,
    /// Points passed the cuts and none carried weight.
    NoWeight,
}

/// One iteration of a run ([`vibegraph::budget::IterationRecord`]), its
/// total in the result's unit.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct IterationResult {
    /// Whether the iteration entered the result: past the warm-up, and not a
    /// two-stage run's pilot.
    pub(crate) kept: bool,
    /// This iteration's own estimate from its points alone, not the running
    /// combination.
    pub(crate) sigma: f64,
    pub(crate) sigma_err: f64,
    /// Points drawn, and of those the ones the cuts passed, over all channels.
    pub(crate) points: u64,
    pub(crate) accepted: u64,
    /// Channels whose α share was at or under their floor, and channels whose
    /// floor was held at its cap.
    pub(crate) floor_bound_channels: usize,
    pub(crate) floor_capped_channels: usize,
    pub(crate) ns_per_eval: f64,
}

impl IterationResult {
    /// `record` with its total scaled by `unit` (the result's unit per natural
    /// unit).
    pub(crate) fn of(record: &vibegraph::budget::IterationRecord, unit: f64) -> Self {
        IterationResult {
            kept: record.kept,
            sigma: record.integral * unit,
            sigma_err: record.std_dev * unit,
            points: record.points,
            accepted: record.accepted,
            floor_bound_channels: record.floor_bound_channels,
            floor_capped_channels: record.floor_capped_channels,
            ns_per_eval: record.ns_per_eval,
        }
    }
}

/// One final-state phase space's α-survey estimate
/// ([`vibegraph::budget::SurveyEstimate`]).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct SurveyResult {
    /// Outgoing legs of the part, as in `multiplicities`.
    pub(crate) final_state: usize,
    /// The pooled estimate: the plain mean of the survey iterations'.
    pub(crate) sigma: f64,
    pub(crate) sigma_err: f64,
    /// Every survey iteration's own estimate, in order. The selection weights
    /// change between survey iterations, and each is unbiased under the
    /// mixture it drew from; the last is the one the budget split read.
    pub(crate) iterations: Vec<SurveyIterationResult>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct SurveyIterationResult {
    pub(crate) sigma: f64,
    pub(crate) sigma_err: f64,
    pub(crate) points: usize,
}

impl SurveyResult {
    pub(crate) fn of(
        survey: &vibegraph::budget::SurveyEstimate,
        final_state: usize,
        unit: f64,
    ) -> Self {
        SurveyResult {
            final_state,
            sigma: survey.integral * unit,
            sigma_err: survey.std_dev * unit,
            iterations: survey
                .iterations
                .iter()
                .map(|i| SurveyIterationResult {
                    sigma: i.integral * unit,
                    sigma_err: i.std_dev * unit,
                    points: i.points,
                })
                .collect(),
        }
    }
}

/// `integrate`'s final object, and `inspect`'s for the artifact it reads.
///
/// Every field but `observable` and `unit` is read from the artifact. Those two
/// are the run's integrand's for `integrate`, and for `inspect` the recorded
/// proc card's (`integrate::recorded_observable`), which name the same
/// observable; so `inspect` of a run's artifact emits the object the run
/// emitted.
/// A two-stage run's pilot: why it stopped, what it spent, and its own
/// estimate in the result's `unit`.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct PilotResult {
    pub(crate) stop_reason: StopReasonName,
    pub(crate) iterations: usize,
    pub(crate) kept_iterations: usize,
    pub(crate) points: u64,
    pub(crate) sigma: f64,
    pub(crate) sigma_err: f64,
    pub(crate) rel_err_scaled: f64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct IntegrateResult {
    /// The process string the run integrated.
    pub(crate) process: String,
    pub(crate) model: ModelRef,
    pub(crate) observable: ObservableName,
    /// `pb` for a cross section, `GeV` for a width: the unit of every `sigma`
    /// and `sigma_err` in the object.
    pub(crate) unit: &'static str,
    pub(crate) sigma: f64,
    pub(crate) sigma_err: f64,
    /// `Σ|w|`, the integral of the weight's modulus, in `unit`: `sigma` where
    /// no weight was negative, larger where an interference term cancels.
    /// `null` from `inspect` on an artifact of format 29 or older.
    pub(crate) sigma_abs: Option<f64>,
    /// The iteration χ²/dof; `null` where fewer than two iterations entered.
    pub(crate) chi2_per_dof: Option<f64>,
    pub(crate) mu_f: MuF,
    /// The integration seed.
    pub(crate) seed: u64,
    /// Why the run ended. `null` from `inspect`, which reads an artifact and
    /// not a run: the artifact does not record it.
    pub(crate) stop_reason: Option<StopReasonName>,
    /// The `--target-rel` the run was asked for; `null` for a fixed budget and
    /// from `inspect`.
    pub(crate) target_rel: Option<f64>,
    /// `Δσ/σ` of the result as quoted in `sigma_err`; `null` from `inspect`.
    pub(crate) rel_err_quoted: Option<f64>,
    /// How many points the run's integration evaluated at once (`--lanes`),
    /// as the artifact records it; `1` for an artifact of format 28 or older,
    /// every one of which was integrated a point at a time.
    pub(crate) lanes: Option<usize>,
    /// `Δσ` after each channel's variance is widened by its consistency
    /// factor, relative to `stop_denominator`: the number compared with
    /// `target_rel`. `null` from `inspect`.
    pub(crate) rel_err_scaled: Option<f64>,
    /// What a convergence target's relative error is measured against:
    /// `sigma_abs`. `null` for a fixed budget and from `inspect`.
    pub(crate) stop_denominator: Option<StopDenominator>,
    /// Every iteration the run drew, warm-up included, in order: each one's
    /// own total and where its points went. Empty from `inspect`: the
    /// artifact does not record it.
    pub(crate) iterations: Vec<IterationResult>,
    /// For a convergence target, the least wall time (s) the stop rule let the
    /// run finish in, as its first iteration measured it: a lower bound.
    /// `null` for a fixed budget and from `inspect`.
    pub(crate) min_wall_s_lower_bound: Option<f64>,
    /// For a convergence target, the first iteration whose widened error met
    /// the target; `null` where none did, for a fixed budget and from
    /// `inspect`.
    pub(crate) first_iteration_below_target: Option<usize>,
    /// For a convergence target, the wall time (s) still to run that the run
    /// first projected from its error's rate of shrinking, at the first
    /// iteration with two kept iterations behind it; `null` for a fixed budget,
    /// a run that stopped before then, and from `inspect`.
    pub(crate) projected_wall_s: Option<f64>,
    /// For a convergence target, whether any projection put the target beyond
    /// `--max-iters` or `--max-points`; `null` where `projected_wall_s` is.
    pub(crate) projected_cap_hit: Option<bool>,
    /// For a convergence target, the pilot stage that chose the iteration count
    /// of the reported estimate, whose own estimate is not the result; `null`
    /// for a fixed budget, a run whose pilot is the result, and from `inspect`.
    pub(crate) pilot: Option<PilotResult>,
    /// Each final-state phase space's α-survey estimate at proton beams, in
    /// part order, beside the trained `multiplicities`. Empty from `inspect`,
    /// for fixed-energy beams and for decays.
    pub(crate) surveys: Vec<SurveyResult>,
    /// Each final-state phase space's total at proton beams, in part order;
    /// empty for fixed-energy beams and decays.
    pub(crate) multiplicities: Vec<MultiplicityResult>,
    /// Each process line's own cross section, in card order, whatever process
    /// number the lines carry. `null` from `inspect`: the artifact does not
    /// record it.
    pub(crate) process_lines: Option<Vec<ProcessLineResult>>,
    /// How many phase-space channels the artifact banks. `inspect --ranking`
    /// writes each one's σ, error, points and selection weight.
    pub(crate) channel_count: usize,
    /// The artifact's path, as the command was given it.
    pub(crate) artifact: String,
    /// The artifact's format version.
    pub(crate) format_version: u32,
    /// The enumeration version of the build that enumerated the artifact's
    /// diagrams: the number a build reads an artifact's diagrams as valid by.
    pub(crate) enumeration_version: u32,
    /// The model-reader version of the build that read the artifact's embedded
    /// model from its UFO: the number a build reads that model as valid by.
    pub(crate) model_reader_version: u32,
    /// The vibegraph release (crate version) the artifact records as its
    /// writer; `null` for a format-24 artifact, which records none.
    pub(crate) writer_version: Option<String>,
    /// The full version string (release and git description) of the binary
    /// that ran `integrate`; `null` from `inspect`, which did not write the
    /// artifact.
    pub(crate) vibegraph_version: Option<&'static str>,
    /// The SHA-256 of the diagram sets the run integrated: the digest a
    /// `vibegraph enumerate` run of the same card records.
    pub(crate) diagram_set_digest: String,
    /// Whether the run read a param card, whose text the artifact banks.
    pub(crate) param_card: bool,
    /// How many configuration shares the artifact holds, one of each
    /// evaluator's being the weight no configuration carried. `inspect
    /// --ranking` writes the shares themselves.
    pub(crate) configuration_count: usize,
}

/// What `integrate --check` emits as its `result` in place of an
/// [`IntegrateResult`]: the run passed every refusal ahead of its first
/// sampling point.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct CheckResult {
    /// Always `"ok"`: a run that would be refused ends in a `refusal` instead.
    pub(crate) check: &'static str,
    /// The process string the run would integrate.
    pub(crate) process: String,
    pub(crate) model: ModelRef,
    /// The integration seed the run would use.
    pub(crate) seed: u64,
}

/// `generate`'s final object.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct GenerateResult {
    /// Event records written to the file.
    pub(crate) events_written: u64,
    /// Accepted events drawn from the grids; fewer than written when a strategy
    /// writes an overweight event more than once.
    pub(crate) events_drawn: usize,
    /// The Les Houches file written.
    pub(crate) output: String,
    /// The artifact the sample was drawn from.
    pub(crate) artifact: String,
    pub(crate) observable: ObservableName,
    /// `pb` or `GeV`, the unit of the four values below.
    pub(crate) unit: &'static str,
    /// The cross section the accept/reject sample itself estimates.
    pub(crate) sample_sigma: f64,
    pub(crate) sample_sigma_err: f64,
    /// The integration's, as the artifact records it.
    pub(crate) integration_sigma: f64,
    pub(crate) integration_sigma_err: f64,
    /// `(sample − integration) / √(err_sample² + err_integration²)`.
    pub(crate) pull: f64,
    /// Where the unweighting maxima came from: `stored` when read from the
    /// artifact, `scanned` when this run scanned the frozen grids.
    pub(crate) maxima: &'static str,
    /// The share of the sample's cross section carried by events above their
    /// channel's maximum.
    pub(crate) overweight_share: f64,
    /// The `--strategy` the file was written with.
    pub(crate) strategy: &'static str,
    /// The share of the written records that are copies of an event already
    /// written, the overweight tail of a strategy that writes it as copies;
    /// `0` under `buffer`.
    pub(crate) duplicate_share: f64,
    /// How many of the written records are such copies.
    pub(crate) duplicates: u64,
    /// Per final-state phase space (multiplicity, or set of outgoing masses),
    /// in the integration's part order, what was drawn and written there; empty
    /// for a strategy that writes no copies.
    pub(crate) parts: Vec<PartResult>,
}

/// One part of a generation that writes copies.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct PartResult {
    /// The part's integrated cross section.
    pub(crate) integration_sigma: f64,
    /// The events its quota asked for; absent where the part's count was left
    /// to the realised sample.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) quota: Option<u64>,
    pub(crate) events_drawn: u64,
    pub(crate) events_written: u64,
    /// Written records that are copies of an event already written.
    pub(crate) duplicates: u64,
    /// The cross section the part's own accept/reject pass estimated, and its
    /// error; absent where the parts were drawn in one pass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sample_sigma: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sample_sigma_err: Option<f64>,
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use vibegraph::budget::StopReason;

    use super::{ChannelKeyObject, MuF, Refusal, StopReasonName};
    use crate::error::{ArtifactReason, ErrorKind};

    fn v(x: &impl serde::Serialize) -> Value {
        serde_json::to_value(x).unwrap()
    }

    /// A streamed object is the line [`super::emit_object`] would print, as JSON,
    /// and reaches the writer while it is being serialized: each of its elements
    /// finds all but a buffer's worth of those before it already written. An
    /// object held whole first would leave the writer empty until its end.
    ///
    /// The first part cannot see the order of the fields, which JSON gives no
    /// meaning.
    #[test]
    fn a_streamed_object_is_never_held_whole() {
        use std::cell::RefCell;
        use std::rc::Rc;

        #[derive(Clone, Default)]
        struct Sink(Rc<RefCell<Vec<u8>>>);
        impl std::io::Write for Sink {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.borrow_mut().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        /// The number `index`, noting how much the sink held when it was asked for.
        struct Element {
            index: usize,
            sink: Sink,
            held: RefCell<usize>,
        }
        impl serde::Serialize for Element {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                *self.held.borrow_mut() = self.sink.0.borrow().len();
                s.serialize_u64(1_000_000 + self.index as u64)
            }
        }
        #[derive(serde::Serialize)]
        struct Record {
            path: &'static str,
            elements: Vec<Element>,
        }

        let sink = Sink::default();
        let record = Record {
            path: "p",
            elements: (0..10_000)
                .map(|index| Element {
                    index,
                    sink: sink.clone(),
                    held: RefCell::new(0),
                })
                .collect(),
        };
        super::write_stamped("result", &record, sink.clone()).unwrap();

        let bytes = sink.0.borrow();
        assert_eq!(bytes.iter().filter(|&&b| b == b'\n').count(), 1);
        assert_eq!(bytes.last(), Some(&b'\n'));
        let numbers: Vec<u64> = (1_000_000..1_010_000).collect();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            json!({"kind": "result", "schema_version": super::SCHEMA_VERSION,
                   "path": "p", "elements": numbers})
        );
        const ELEMENT: usize = "1000000,".len();
        const BUFFER: usize = 16 << 10;
        for e in &record.elements {
            let held = *e.held.borrow();
            assert!(held + BUFFER >= e.index * ELEMENT, "{}: {held}", e.index);
        }
    }

    /// The tagged enums' wire shapes, which a consumer reads by name.
    #[test]
    fn the_tagged_objects_serialize_as_documented() {
        assert_eq!(v(&MuF::NoDensities), json!({"type": "no_densities"}));
        assert_eq!(
            v(&MuF::Constant { gev: 91.188 }),
            json!({"type": "constant", "gev": 91.188})
        );
        assert_eq!(
            v(&MuF::PerBeam { gev: [50.0, 60.0] }),
            json!({"type": "per_beam", "gev": [50.0, 60.0]})
        );
        assert_eq!(
            v(&MuF::PerEvent {
                dynamical_scale_choice: 3
            }),
            json!({"type": "per_event", "dynamical_scale_choice": 3})
        );
        assert_eq!(
            v(&ChannelKeyObject::MergedChannel {
                final_state: 4,
                group: 1,
                channel: 2,
                pairs: 3
            }),
            json!({"type": "merged_channel", "final_state": 4, "group": 1, "channel": 2, "pairs": 3})
        );
        assert_eq!(v(&ChannelKeyObject::Whole), json!({"type": "whole"}));
        assert_eq!(
            v(&Refusal {
                error_kind: ErrorKind::Support,
                message: "m".to_string(),
                reason: None
            }),
            json!({"error_kind": "support", "message": "m"})
        );
        assert_eq!(
            v(&Refusal {
                error_kind: ErrorKind::Artifact,
                message: "m".to_string(),
                reason: Some(ArtifactReason::EnumerationVersion {
                    found: 2,
                    expected: 3
                })
            }),
            json!({"error_kind": "artifact", "message": "m",
                   "reason": {"kind": "enumeration_version", "found": 2, "expected": 3}})
        );
    }

    /// The stop reasons a batch wrapper branches on are wire names, so each is
    /// pinned, along with the library reason it names.
    #[test]
    fn the_stop_reasons_serialize_by_name() {
        for (reason, name) in [
            (StopReason::Budget, "fixed_budget"),
            (StopReason::TargetMet, "target_met"),
            (StopReason::TargetForecast, "target_forecast"),
            (StopReason::MaxIters, "max_iters"),
            (StopReason::MaxPoints, "max_evals"),
            (StopReason::Aborted, "stopped"),
            (StopReason::Constant, "constant"),
        ] {
            assert_eq!(v(&StopReasonName::from(reason)), json!(name));
        }
    }

    /// Full precision: the value a reader parses is the value written, bit for
    /// bit, where a text mode would have rounded it.
    #[test]
    fn values_round_trip_at_full_precision() {
        let x = 934.420_000_000_123_4_f64;
        let text = serde_json::to_string(&MuF::Constant { gev: x }).unwrap();
        let back: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back["gev"].as_f64().unwrap().to_bits(), x.to_bits());
    }
}

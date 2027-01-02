//! `vibegraph scan-maxima`: scan a saved grid's unweighting maxima once, under
//! a recipe of the caller's choice, and store them in the artifact.
//!
//! The scan is `generate`'s own, on the integrand the artifact describes. What
//! it writes is the artifact it read with its stored maxima replaced, and a
//! record that somebody chose them, which is what makes a `generate` that names
//! no recipe take this one.

use std::path::{Path, PathBuf};

use clap::Args;
use serde::Serialize;
use vibegraph::artifact::{MaximaScanRecord, ScanOrigin, FORMAT_VERSION};
use vibegraph::generate::{
    describe_rule, describe_scan_budget, scan_maxima, GenerateAssets, GenerateError, ScanSummary,
};
use vibegraph::lhef::write::InputsRead;
use vibegraph::unweight::ScanBudget;

use crate::error::{err, CliError, ErrorKind};
use crate::generate::{
    cli_error, parse_excess_share, parse_scan_budget, recorded_pdf, truncation, SavedRun,
};
use crate::integrate::{base_unit, maxima_scan_seed, observable_of};
use crate::network::NetworkPolicy;
use crate::output::{self, MaximaScan};
use crate::parallel::ThreadArgs;
use crate::phase::{self, PhaseName};
use crate::si::fmt_si;
use crate::{signals, tui};

#[derive(Args, Debug)]
pub(crate) struct ScanMaximaArgs {
    /// The artifact `vibegraph integrate` wrote.
    pub(crate) artifact: PathBuf,

    /// The artifact to write: ARTIFACT with its stored maxima replaced. May be
    /// ARTIFACT itself, with `--force`.
    #[arg(short, long, value_name = "FILE")]
    pub(crate) output: PathBuf,

    /// Share of each channel's scanned cross section its maximum may leave above
    /// itself. `0` takes the largest weight the scan saw.
    #[arg(long, value_name = "SHARE", default_value = "0", value_parser = parse_excess_share)]
    pub(crate) max_truncation: f64,

    /// Points the scan spends on each channel: `N` on every one, `share` for the
    /// integration's own per-channel budget, `share*K` for `K` times that.
    #[arg(
        long,
        value_name = "N|share|share*K",
        default_value = "share*16",
        value_parser = parse_scan_budget
    )]
    pub(crate) scan_points: ScanBudget,

    /// Seed of the scan; defaults to the one `integrate` scans on.
    #[arg(long)]
    pub(crate) seed: Option<u64>,

    /// Overwrite FILE if it exists.
    #[arg(long)]
    pub(crate) force: bool,

    #[command(flatten)]
    pub(crate) parallel: ThreadArgs,
}

/// The `--output-ldjson` result of `scan-maxima`.
#[derive(Debug, Serialize)]
struct ScanMaximaResult {
    /// The artifact's path, as the command was given it.
    artifact: String,
    /// The artifact written.
    output: String,
    /// The unit of both scans' `summed_maximum`.
    unit: &'static str,
    maxima_scan: MaximaScan,
    /// The scan whose maxima these replace, `null` where the artifact stored
    /// none.
    replaced: Option<MaximaScan>,
    /// How many channels were scanned.
    channels: usize,
    /// How many of them the scan found no point carrying weight in; `generate`
    /// draws no event there.
    empty_channels: usize,
    /// Points the scan drew, over all channels.
    draws: usize,
}

/// Refuse an output that exists, unless `force`, one that is a directory, and
/// one whose directory does not exist: all are known before a scan whose
/// artifact could not be written.
fn check_output(output: &Path, force: bool) -> Result<(), CliError> {
    if !force && output.exists() {
        return Err(err(
            ErrorKind::Io,
            format!(
                "{} already exists (pass --force to overwrite)",
                output.display()
            ),
        ));
    }
    if output.is_dir() {
        return Err(err(
            ErrorKind::Io,
            format!("cannot write {}: it is a directory", output.display()),
        ));
    }
    match output.parent() {
        Some(dir) if !dir.as_os_str().is_empty() && !dir.is_dir() => Err(err(
            ErrorKind::Io,
            format!(
                "cannot write {}: there is no directory {}",
                output.display(),
                dir.display()
            ),
        )),
        _ => Ok(()),
    }
}

/// `value` to three significant figures, in plain decimals.
fn three_figures(value: f64) -> String {
    let decimals = (2.0 - value.abs().log10().floor()).clamp(0.0, 12.0) as usize;
    format!("{value:.decimals$}")
}

pub(crate) fn run(args: &ScanMaximaArgs, network: NetworkPolicy) -> Result<(), CliError> {
    args.parallel
        .install()
        .map_err(|e| err(ErrorKind::Usage, e))?;
    check_output(&args.output, args.force)?;

    phase::plan(&phase::scan_maxima_phases());
    let input_phase = phase::start(PhaseName::Input);
    let SavedRun {
        mut artifact,
        sha256,
        card,
        model,
        evaluated,
    } = SavedRun::read(&args.artifact)?;
    let observable = observable_of(&card);
    let replaced = ScanSummary::stored(&artifact, observable);
    input_phase.end();

    let pdf_phase = phase::start(PhaseName::Pdf);
    let pdf = recorded_pdf(&artifact, &card, network)?;
    pdf_phase.end();

    let inputs = InputsRead {
        pdf: None,
        grid_sha256: String::new(),
        systematics: Vec::new(),
    };
    let assets = GenerateAssets {
        card: &card,
        model: &model,
        evaluated: &evaluated,
        pdf: pdf.as_ref().map(|p| (&p.set, &p.member)),
        inputs: &inputs,
        systematics: None,
    };
    let stop = tui::stop_signal();
    signals::sampling_started();
    let mut scan_phase = phase::start(PhaseName::MaximaScan);
    let draws = args
        .scan_points
        .total_draws(artifact.channels.iter().map(|c| c.neval));
    scan_phase.size("channels", artifact.channels.len());
    scan_phase.size("draws", draws);
    let maxima = scan_maxima(
        &artifact,
        &assets,
        &artifact.generate,
        args.scan_points,
        truncation(args.max_truncation),
        args.seed.unwrap_or_else(|| maxima_scan_seed(artifact.seed)),
        Some(&stop),
    )
    .map_err(|e| match e {
        GenerateError::ScanStopped => err(
            ErrorKind::Run,
            format!(
                "the maxima scan was stopped; {} was not written",
                args.output.display()
            ),
        ),
        other => cli_error(other),
    })?;
    scan_phase.end();

    let bank_phase = phase::start(PhaseName::Bank);
    let empty_channels = maxima.channels.iter().filter(|c| c.nonzero == 0).count();
    artifact.maxima_scan = Some(MaximaScanRecord::of(
        &artifact,
        &maxima,
        observable,
        ScanOrigin::Command {
            scanned_sha256: sha256,
        },
    ));
    artifact.stored_maxima = Some(maxima);
    artifact.format_version = FORMAT_VERSION;
    let scan = ScanSummary::stored(&artifact, observable).expect("the maxima were just stored");
    tui::state::note_unweighting_efficiency(scan.expected_acceptance);
    artifact
        .write_to_path(&args.output, args.force)
        .map_err(|e| {
            err(
                ErrorKind::Io,
                format!("cannot write {}: {e}", args.output.display()),
            )
        })?;
    bank_phase.end();
    if stop.requested() {
        tracing::warn!(
            "the maxima scan had finished before the stop: {} is written",
            args.output.display()
        );
    }

    output::text_line(format_args!(
        "maxima:   {}, {}, scan seed {}",
        describe_scan_budget(scan.budget),
        describe_rule(truncation(scan.excess_share)),
        scan.seed
    ));
    let (base, unit) = base_unit(observable);
    let against = replaced.as_ref().map_or_else(String::new, |old| {
        let trials = old.expected_acceptance / scan.expected_acceptance;
        format!(
            "; {} times the trials of the maxima it replaces",
            three_figures(trials)
        )
    });
    output::text_line(format_args!(
        "          summed maximum {}, expected acceptance {}% ({} trials per event{against})",
        fmt_si(scan.summed_maximum * base, None, unit, 4),
        three_figures(100.0 * scan.expected_acceptance),
        three_figures(1.0 / scan.expected_acceptance),
    ));
    output::text_line(format_args!("saved:    {}", args.output.display()));
    output::result(&ScanMaximaResult {
        artifact: args.artifact.display().to_string(),
        output: args.output.display().to_string(),
        unit: observable.unit(),
        maxima_scan: (&scan).into(),
        replaced: replaced.as_ref().map(Into::into),
        channels: artifact.channels.len(),
        empty_channels,
        draws,
    });
    Ok(())
}

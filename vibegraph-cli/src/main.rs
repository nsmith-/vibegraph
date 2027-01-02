//! `vibegraph` command-line entry point.

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use vibegraph::diagrams::{parse_proc_card, ParsingOptions, PerturbativeOrder, SupportedCard};

/// Only on musl, whose own allocator takes one process-wide lock per call: the
/// glibc and macOS system allocators keep per-thread caches and scale already.
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod assets;
mod check;
mod enumerate;
mod error;
mod fetch;
mod generate;
mod inspect;
mod integrate;
mod logging;
mod network;
mod output;
mod parallel;
mod parameters;
mod phase;
mod ranking;
mod run_card;
mod si;
mod signals;
mod tui;

use error::{err, CliError, ErrorKind};
use network::NetworkPolicy;
use output::Mode;

/// The proc-card argument as `integrate` reads it, with the card's text: the
/// card in the file at `path`, or, when `path` is `-`, the card on stdin — so a
/// one-process card can be piped straight in (`echo "generate p p > e+ e-" |
/// vibegraph integrate -`) rather than written to a file first. Each process
/// the card holds is logged at `info`; a failure names the card it could not
/// read or parse.
pub(crate) fn read_proc_card_text(
    path: &Path,
    opts: &ParsingOptions,
) -> Result<(SupportedCard, String), CliError> {
    let (card, origin) = if path == Path::new("-") {
        let mut card = String::new();
        let read = std::io::stdin().read_to_string(&mut card).map(|_| card);
        (read, "on stdin".to_string())
    } else {
        (std::fs::read_to_string(path), path.display().to_string())
    };
    let card = card.map_err(|e| {
        err(
            ErrorKind::Card,
            format!("cannot read the proc card {origin}: {e}"),
        )
    })?;
    let parsed = parse_proc_card(&card, opts).map_err(|e| {
        err(
            ErrorKind::Card,
            format!("cannot parse the proc card {origin}: {e}"),
        )
    })?;
    let _span = tracing::info_span!("proc_card").entered();
    for process in &parsed.processes {
        tracing::info!("generate {process} @{}", process.id);
    }
    Ok((parsed, card))
}

/// Say, where `card` asks for a next-to-leading-order process, that `report` covers its
/// Born diagrams alone: the loops and the real emission are not among those enumerated.
pub(crate) fn note_born_only(card: &SupportedCard, report: &str) {
    if card.perturbative_order() == PerturbativeOrder::NloQcd {
        tracing::warn!(
            "the process card asks for next-to-leading order, and {report} its Born diagrams only"
        );
    }
}

/// Refuse a card of loop-induced processes, which have no tree diagrams, for a command that
/// reads those.
pub(crate) fn refuse_loop_induced(card: &SupportedCard) -> Result<(), CliError> {
    if card.perturbative_order() != PerturbativeOrder::LoopInduced {
        return Ok(());
    }
    Err(err(
        ErrorKind::Process,
        "a [noborn=QCD] process has no tree diagrams to enumerate; only integrate computes it, \
         from the process card itself",
    ))
}

/// `--version` output: version line, then every license notice the binary is
/// required to carry. The binary is distributed bare (no accompanying files),
/// so it is the only vehicle for the notices its contents demand: vibegraph's
/// own MIT/Apache-2.0 texts, and THIRD-PARTY-NOTICES for the MadGraph5_aMC@NLO
/// SM model interned via `vibegraph-lib/src/ufo/sm_assets/` — its license
/// requires binary redistributions to reproduce the notice, conditions and
/// disclaimers — and for the statically linked LGPL-3.0 library polylog, whose
/// license asks for a prominent notice, both GNU license texts and the means to
/// relink. `-V` still prints just the version line.
const LONG_VERSION: &str = concat!(
    env!("VIBEGRAPH_VERSION"),
    "\n\nvibegraph is dual-licensed MIT OR Apache-2.0, and embeds material derived\n\
     from the MadGraph5_aMC@NLO Standard Model UFO model. It uses the library\n\
     polylog, covered by the GNU LGPL version 3. All notices follow.\n\n\
     ================================================================================\n\n",
    include_str!("../../THIRD-PARTY-NOTICES"),
    "\n================================================================================\n\
     The MIT License (vibegraph)\n\
     ---------------------------\n\n",
    include_str!("../../LICENSE-MIT"),
    "\n================================================================================\n\
     The Apache License 2.0 (vibegraph)\n\
     ----------------------------------\n\n",
    include_str!("../../LICENSE-APACHE"),
);

#[derive(Parser)]
#[command(
    name = "vibegraph",
    about = "Toy Monte-Carlo event generator: leading-order events, and fixed-order NLO QCD cross \
             sections",
    version = env!("VIBEGRAPH_VERSION"),
    long_version = LONG_VERSION
)]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Never download anything; a missing asset becomes a refusal stating the
    /// URL, size and checksum it would have fetched. `$VIBEGRAPH_NO_NETWORK`,
    /// set to any value, does the same for a whole environment, and either one
    /// outranks `--yes`.
    #[arg(long, global = true)]
    no_network: bool,

    /// Answer yes to any "may I download this?" question instead of asking.
    /// Needed to fetch an asset from a script, a CI job, or anything else with
    /// no terminal, where the default is to refuse.
    #[arg(long, short = 'y', global = true)]
    yes: bool,

    #[command(flatten)]
    log: logging::LogArgs,
}

#[derive(Subcommand)]
enum Command {
    /// Integrate the cross section of a process, saving the adapted VEGAS grids;
    /// with `[QCD]` on the process line, at next-to-leading order, which saves the
    /// numbers alone.
    Integrate(integrate::IntegrateArgs),
    /// Generate an unweighted event sample from a saved grid, as a Les Houches file.
    Generate(generate::GenerateArgs),
    /// Read a Les Houches file back and check that it is internally consistent.
    CheckEvents(check::CheckArgs),
    /// Print the results a saved integration artifact records, or write its
    /// configuration ranking as JSON.
    Inspect(inspect::InspectArgs),
    /// Enumerate a process's Feynman diagrams: the diagram artifact, a summary
    /// JSON and one SVG drawing per diagram.
    Enumerate(enumerate::EnumerateArgs),
    /// Resolve a run card and classify each of its parameters, or print the
    /// table of every known run-card parameter, without sampling.
    RunCard(run_card::RunCardArgs),
    /// Report a model's external parameters (class, default, reweight verdict)
    /// and, given a process, which of them reach its diagrams; writes the
    /// default param card.
    Parameters(parameters::ParametersArgs),
}

impl Command {
    /// Whether this command has a run to watch. `check-events` reads a file and
    /// prints a report; there is no progress to show and its report *is* the
    /// output, so it is left alone.
    fn is_watchable(&self) -> bool {
        match self {
            Command::Integrate(_) | Command::Generate(_) => true,
            Command::Enumerate(_)
            | Command::CheckEvents(_)
            | Command::Inspect(_)
            | Command::RunCard(_)
            | Command::Parameters(_) => false,
        }
    }
}

/// End the process on the first panic, on whichever thread it happens.
///
/// A panic on a rayon worker is caught by the pool and re-raised only where the
/// parallel region joins, and the region runs every one of its other tasks to
/// completion first: rayon has no cancellation. A panic early in a long VEGAS
/// iteration therefore printed its message and left the run computing the rest
/// of that iteration before it unwound. Nothing in the command recovers from a
/// panic, so there is nothing to wait for: the message is printed by the hook
/// that was installed before this one, and the process exits with the status an
/// unwound `main` would have (101).
fn exit_on_panic() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        std::process::exit(101);
    }));
}

fn main() -> ExitCode {
    // Before the display starts, so its own hook runs first and gives the
    // terminal back before the message is printed.
    exit_on_panic();
    phase::mark_origin();
    let cli = Cli::parse();
    // `check-events` prints a report a person reads; it has no result object
    // for the stream to carry.
    if cli.log.output_ldjson && matches!(cli.command, Command::CheckEvents(_)) {
        Cli::command()
            .error(
                clap::error::ErrorKind::ArgumentConflict,
                "`check-events` prints a text report and has no --output-ldjson form",
            )
            .exit();
    }
    // The display takes the terminal before the subscriber is built, because
    // where the lines go depends on whether it got it.
    let (display, unavailable) = if cli.log.wants_tui() && cli.command.is_watchable() {
        match tui::Tui::start() {
            Ok(display) => (Some(display), None),
            Err(why) => (None, Some(why)),
        }
    } else {
        (None, None)
    };
    if cli.command.is_watchable() {
        signals::install(
            matches!(cli.command, Command::Integrate(_)),
            display.is_some(),
        );
    }
    let mode = match &display {
        _ if cli.log.output_ldjson => Mode::Ldjson,
        Some(_) => Mode::Rich,
        None => Mode::Plain,
    };
    output::set_mode(mode);
    let sink = match &display {
        Some(display) => logging::Sink::Rich(display.feed()),
        None if mode == Mode::Ldjson => logging::Sink::Ldjson,
        None => logging::Sink::Plain,
    };
    // Nothing above this line may log: until the subscriber is installed there
    // is nowhere for an event to go.
    let logging = match logging::init(&cli.log, sink) {
        Ok(handle) => handle,
        Err(why) => {
            if let Some(display) = display {
                display.finish();
            }
            if mode == Mode::Ldjson {
                output::refusal(&err(ErrorKind::Io, why));
            } else {
                eprintln!("error: {why}");
            }
            return ExitCode::FAILURE;
        }
    };
    // The display's level and scope keys drive the filter through this handle;
    // with no display running nobody holds it and the level is the one the flags
    // asked for, for the whole run.
    match &display {
        Some(display) => display.attach(logging),
        None => drop(logging),
    }
    if let Some(why) = unavailable {
        tracing::debug!("reporting in plain lines: {why}");
    }
    let network = NetworkPolicy::from_env(cli.no_network, cli.yes);
    let result = match cli.command {
        Command::Enumerate(args) => enumerate::run(&args),
        Command::Integrate(args) => integrate::run(&args, network),
        Command::Generate(args) => generate::run(&args, network),
        Command::CheckEvents(args) => check::run(&args),
        Command::Inspect(args) => inspect::run(&args),
        Command::RunCard(args) => run_card::run(&args),
        Command::Parameters(args) => parameters::run(&args),
    };
    // Reported before the display comes down, so the message lands in the
    // scrollback with the rest of the run rather than after its closing line.
    if let Err(err) = &result {
        match mode {
            Mode::Ldjson => output::refusal(err),
            Mode::Plain | Mode::Rich => tracing::error!("{err}"),
        }
    }
    if let Some(display) = display {
        display.finish();
    }
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::{Cli, LONG_VERSION};
    use clap::Parser;

    /// `generate` enumerates nothing, so the enumeration's pool flag is not one
    /// of its arguments, while the commands that enumerate take it and every one
    /// takes `-j`.
    #[test]
    fn only_the_enumerating_commands_take_parallel_diagrams() {
        let parse = |args: &[&str]| Cli::try_parse_from([&["vibegraph"], args].concat());
        let refused = parse(&["generate", "grid.bin", "--parallel-diagrams"])
            .err()
            .expect("generate refuses --parallel-diagrams");
        assert_eq!(refused.kind(), clap::error::ErrorKind::UnknownArgument);
        assert!(parse(&["generate", "grid.bin", "-j", "2"]).is_ok());
        for command in [
            &["enumerate", "card.dat"][..],
            &["integrate", "card.dat"],
            &["parameters", "card.dat"],
        ] {
            let mut args = command.to_vec();
            args.extend(["-j", "2", "--parallel-diagrams"]);
            assert!(parse(&args).is_ok(), "{command:?}");
        }
    }

    /// The bare-binary distribution carries its license notices nowhere but
    /// here; each required element must survive in the `--version` text.
    #[test]
    fn long_version_carries_every_required_notice() {
        // MadGraph5_aMC@NLO notice: copyright line, the binary-redistribution
        // condition itself, and the disclaimer.
        assert!(LONG_VERSION.contains("Copyright (c) 2009, 2013, the MadTeam"));
        assert!(LONG_VERSION.contains("Redistributions in binary form must reproduce"));
        assert!(LONG_VERSION.contains("THE SOFTWARE IS PROVIDED \"AS IS\""));
        // Both interned UFO models under it.
        assert!(LONG_VERSION.contains("Standard Model UFO model (models/sm)"));
        assert!(LONG_VERSION.contains("Standard Model UFO model (models/loop_sm)"));
        // polylog (LGPL-3.0, section 4): that the library is used, the way to
        // relink, and the texts of both GNU licenses.
        assert!(LONG_VERSION.contains("uses the library polylog"));
        assert!(LONG_VERSION.contains("[patch.crates-io]"));
        assert!(LONG_VERSION.contains("GNU LESSER GENERAL PUBLIC LICENSE"));
        assert!(LONG_VERSION.contains("4. Combined Works."));
        assert!(LONG_VERSION.contains("GNU GENERAL PUBLIC LICENSE"));
        assert!(LONG_VERSION.contains("15. Disclaimer of Warranty."));
        // vibegraph's own dual license texts.
        assert!(LONG_VERSION.contains("Permission is hereby granted, free of charge"));
        assert!(LONG_VERSION.contains("Apache License"));
        assert!(LONG_VERSION.contains("Version 2.0, January 2004"));
    }
}

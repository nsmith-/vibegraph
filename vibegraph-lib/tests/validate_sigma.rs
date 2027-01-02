//! Cross-section-level (sigma) validation gate against banked MadGraph runs.
//!
//! For each fixed-energy (`lpp = 0`) MG-validated process, this drives the
//! library integration path (`FixedBeamIntegrand`, the engine behind
//! `vibegraph integrate`) with the *exact* `run_card.dat` MadGraph used, so beams
//! and cuts are pinned identically on both sides by construction, and compares
//! the integrated sigma against the banked MG value
//! (`validation/madgraph/sigma_reference.json`).
//!
//! # What this gate covers that the bit-exact net cannot
//!
//! The per-point `amplitude_oracle` net is blind to everything *outside* the
//! matrix element: the beam configuration and the flux it implies, the
//! initial-state spin/colour
//! average, identical-particle and phase-space symmetry factors, the cut filter,
//! and the phase-space measure. A wrong constant in any of those leaves the
//! per-point |M|^2 bit-exact yet moves the cross section. This gate is the coarse
//! instrument that sees those.
//!
//! # The error classes this gate provably cannot detect
//!
//! sigma-agreement is a **weak oracle**: the integral is a single scalar, blind
//! to *mis-sampled regions of small measure*. The narrow features flat RAMBO
//! cannot reach — a Breit-Wigner resonance, or a soft/collinear enhancement left
//! after cuts — are now importance-mapped by the per-diagram multichannel sampler
//! (`FixedBeamIntegrand::use_multichannel`, the production `vibegraph integrate`
//! path), so the resonant electroweak states converge and are gated too.
//!
//! The integral is taken channel by channel (`FixedBeamIntegrand::adapt_grids`):
//! each channel is integrated over its own coordinates with its own VEGAS grid, on
//! a share `alpha_j` of the sample budget, and the terms are summed with their
//! errors in quadrature. That is what the production `vibegraph integrate` does, so
//! it is what this gate measures.
//!
//! Being unbiased *in expectation* is not the same as being safe at finite N, and
//! this gate must not be read as if it were. An under-covered region does not
//! merely inflate the variance: iterations that miss it report a small integral
//! **and** a small variance, and VEGAS combines iterations by `1/sigma^2`, so the
//! misses dominate the weighted mean and shrink the quoted error with them. The
//! observed failure mode is a sigma 25x low quoted to 5% — a *confident* wrong
//! answer that a single-seed pull reads as a mild few-sigma miss. What defends
//! against it is the seed sweep below plus the distribution-level gates in the
//! phase-space unit tests, never this scalar on its own.
//!
//! The coupling *is* now part of what this gate compares. Each process is driven
//! at the strong coupling its run card's per-event renormalisation scale implies
//! (`FixedBeamIntegrand::use_running_coupling`), the way MadGraph does, rather
//! than at the param card's alpha_s, so a QCD cross section is compared on the
//! same footing as an electroweak one. That closes what used to be this gate's
//! largest blind spot and is what lets the QCD rows be asserted at all.
//!
//! # Which processes are asserted
//!
//! The electroweak final states are gated with an assertion, including the
//! sharply resonant `e+ e- > ta+ ta- h`, `e+ e- > mu+ mu- a` and
//! `e+ e- > mu+ mu- ta+ ta-`: the multichannel sampler resolves the Z/gamma* and
//! Higgs Breit-Wigner peaks flat RAMBO under-sampled, so they converge to the
//! banked sigma and hold across independent RNG seeds. The three QCD processes
//! are gated too, now that they run alpha_s to the same scale MadGraph does.
//!
//! The 2->6 states are the class that stays out of this suite: they are measured
//! and reported by the oracle layer's own driver ([`Plan::Long`]) and not
//! asserted, for the seed-sweep reason recorded on their plan.
//!
//! Nineteen rows here have a model that is not the Standard Model: the SMEFTsim
//! ladder's own cross sections under the vendored model and one restrict card per
//! Wilson-coefficient class, and the two toy models this repository authors. Each
//! row's model is the one its manifest entry names, so the comparison is against
//! the process MadGraph generated and not against a same-named Standard-Model one,
//! and the parameters are MadGraph's own `Cards/param_card.dat` for that run.
//!
//! One row of that set is not integrated at all, for a reason that lives in its
//! banked run card rather than in its physics: `wpwm_to_wpwmz_cw`'s `nhel = 1`.
//! Its `.mg5` script does not ask for it; MadGraph chose it for the process, and
//! the run card is part of the reference. `gg_to_gg_cg`, whose card MadGraph gave
//! `dynamical_scale_choice = 3`, is integrated at that closed form and gated.
//!
//! Every process is driven through the same run-card-pinned setup, so the cut
//! compiler and beam handling are exercised for all of them.
//!
//! # Seed stability is part of the gate's evidence
//!
//! A fixed-seed pull is only meaningful if neighbouring seeds agree. A sampler
//! that occasionally misses a narrow region produces a *confidently wrong* sigma —
//! iterations that miss the region report both a small integral and a small
//! variance, and VEGAS's `1/sigma^2` iteration combination then locks onto them.
//! The `probe_resonant_seed_stability` ignored test sweeps five seeds per resonant
//! row so that failure mode is visible before a row is trusted as a hard gate; the
//! companion probes (`probe_alpha_collapse`, `probe_photon_pole_is_the_instability`,
//! `probe_vegas_iteration_path`, `probe_grid_adaptation_is_the_residue`) separate
//! its possible causes.
//!
//! # Statistical gate
//!
//! Each asserted row is integrated on the five seeds of [`HEADROOM_SEEDS`] and
//! read as their unweighted mean under the seed policy ([`combine`]): `sigma_vg`
//! is the mean and `err_vg` is `max(quoted, spread/√n)`. With fixed RNG seeds and
//! fixed sampling order every seed's integral is deterministic, so the gate is
//! reproducible (not flaky). The primary check on an asserted process is the
//! standard pull of that mean against the row's MadEvent reference
//!
//! ```text
//! pull = (sigma_vg - sigma_MG) / sqrt(err_vg^2 + err_MG^2)
//! ```
//!
//! required to satisfy `|pull| <= PULL_LIMIT`, backed by a per-process
//! relative-tolerance bound on the same mean. The seeds' χ²/dof about their mean
//! is printed and written to the row's cell; nothing is asserted on it. The
//! informational and oracle-layer rows ([`Plan::Info`], [`Plan::Long`]) are
//! integrated on [`SEED`] alone. The rows in [`PULL_REPORTED_NOT_ASSERTED`] are the
//! exception, for a reason recorded there: a pull cannot bound a residual that is
//! a systematic rather than a fluctuation.
//!
//! A banked layer takes no runtime skip: a run the reference bundle carries and
//! this machine lacks fails the gate through `vibegraph::validation::require`,
//! naming it. Only a row the manifest declares outside the bundle is reported as
//! awaiting it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use vibegraph::artifact::ChannelSampler;
use vibegraph::cuts::Cuts;
use vibegraph::hadronic::{
    channel_diagrams, compile_subprocesses, initial_spin_color_average, process_external_legs,
    subprocess_diagrams, FixedBeamIntegrand, FixedBeams,
};
use vibegraph::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use vibegraph::helas::repr::lorentz::LorentzVector;
use vibegraph::phasespace::rng::{SubStream, SCALE_DRAW_STREAM_BASE};
use vibegraph::phasespace::{parse_alpha_floor, AlphaAdaptation, DEFAULT_ALPHA_FLOOR, GEV2_TO_PB};
use vibegraph::runcard::{BeamMode, RunCard};
use vibegraph::sampler::draw_from_rng;
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::EvaluatedModel;
use vibegraph::vegas::Chi2PerDof;

mod common;

use common::report::{ChannelSummary, IntegralsRow, SeedResult, Stopwatch};
use common::seeds::{combine, SeedMean};

/// A pull magnitude above this fails the gate. The banked runs and the vibegraph
/// integral are independent Monte-Carlo estimates, so a few-sigma spread is
/// expected; 3.5 leaves headroom over the nominal 3-sigma target without
/// admitting a genuine normalisation error (which shows up as a many-sigma pull
/// once the budget makes `err_vg` small).
///
/// This is a false-positive rate against a trial count, not a tolerance, and it
/// is read that way. The statistic it bounds is one draw per row: the pull of
/// the five [`HEADROOM_SEEDS`]' unweighted mean against the row's MadEvent seed
/// record, each side's error `max(quoted, spread/√5)`. When both sides' quoted
/// errors are right that pull is a little narrower than a standard normal (the
/// `max` only ever widens the denominator): a simulation of the rule puts its
/// standard deviation at `0.91` and `P(|pull| > 3.5)` at `2.4e-4`, so the 35
/// gated rows flag spuriously about once in 120 full runs. A side whose seeds
/// scatter at twice their quoted error, which the four-dof spread estimate only
/// partly catches, raises that to `4.6e-3` a row; the limit is set for the
/// estimator as measured, not for an ideal one. Measured on the gate's own
/// statistic over the 35 rows (`probe_gate_row_seed_headroom`, five seeds at
/// each row's plan budget): the mean pulls have mean `+0.38` and standard
/// deviation `0.84`, the largest `|pull|` is `2.29` (`ddx_to_epemg`), and the
/// median `0.50`. A row whose mean pull reads twice inside this limit is the
/// instrument working rather than a margin running out; a limit with more room
/// would have stopped rejecting.
///
/// A reference that is itself biased reads as a many-sigma pull here, which is
/// why every gated σ reference is a seeded MadEvent record: a single MadEvent
/// run at the default survey can sit a percent low (`ee_to_mumua`'s single
/// 10k-event run read `1.04%` below this side; its seeded reference reads
/// `−0.036%`, pull `−0.42`, over the gate's five seeds).
const PULL_LIMIT: f64 = 3.5;

/// The gated rows whose pull is reported rather than asserted, and why the pull
/// is the wrong statistic for them.
///
/// A pull is the right statistic when the residual is Monte Carlo: it shrinks as
/// either side's budget grows, so a bound on it is a bound on a disagreement. It
/// is the wrong one when the residual is a *systematic of measured size*, because
/// then it grows without bound as `err_vg` falls while the disagreement stays
/// exactly where it was. Asserting it would be asserting a precision the
/// comparison does not have, and tightening the budget would eventually fail a
/// row that had not moved.
///
/// No row needs it: every gated row's residual against its seeded reference is
/// Monte Carlo. A systematic in the reference is resolved by re-banking it, as
/// for `ee_to_mumua`, whose single default-survey MadEvent run sat `1.04%` low
/// while an adaptation-free estimate and the seeded `hard_survey = 2` reference
/// both land on this side.
///
/// `gu_to_epemu` and `gux_to_epemux` make the distinction concrete by no longer
/// needing it. They are the only fixed-energy rows whose cluster scale moves
/// with the integration configuration at all (`9.96e-1` on `μR` and both `μF`,
/// where every other clustered row measures exactly zero:
/// `probe_cluster_scale_spread_over_configurations`), and they carried a
/// systematic while their scale was read in the channel the *sampler* drew the
/// point in. Each point's configuration is drawn from its own squared amplitudes
/// now, and what is left on both rows is Monte Carlo
/// (`probe_llj_parton_seed_stability`, the gate's five seeds at its budget and
/// at four times it, against the rows' seed records): the five-seed means read
/// `+0.039%` and `+0.052%` on `gu_to_epemu` (pull `+0.41`, `+0.61`) and
/// `+0.115%` and `+0.090%` on `gux_to_epemux` (`+1.24`, `+1.08`), the seeds
/// scatter at `χ²/dof` `1.20`/`2.14` and `1.05`/`1.93`, and the worst single
/// seed is `|rel|` `1.73e-3` and `2.43e-3`, against references whose own error
/// is `0.076%` and `0.075%`. A row leaves this list by its residual shrinking,
/// not by its budget being cut.
const PULL_REPORTED_NOT_ASSERTED: [&str; 0] = [];

/// The rows whose subprocess re-evaluates the whole model on each scale change
/// rather than rescaling its constant pools — roughly two orders of magnitude
/// per event, so it is a cost worth naming rather than absorbing.
///
/// `gg_to_ttx_smlimit_qcd2` is here because SMEFTsim's effective `g g h` vertex,
/// which an explicit `QCD<=2` keeps and the default order bound drops, carries a
/// coupling that is not a monomial in `G`; the rescaling path needs one. The
/// cost lands almost entirely on the α survey, so the row runs in 17.3 s at its
/// gate budget (40 000 × 6) against 15.6 s at a thirtieth of it (4 000 × 2).
///
/// `gg_to_gg_cg` is here for the same reason on a different operator: `O_G`'s
/// higher-derivative four-gluon vertex carries `cG` alongside the strong
/// coupling, so its pool entry is not a monomial in `G` either.
///
/// Membership is asserted in both directions in [`with_integrand`]: a row that
/// stopped falling back would leave a stale entry here, and one that started
/// would be a silent hundredfold on the banked layer.
const SCALE_FALLBACK_ROWS: [&str; 2] = ["gg_to_gg_cg", "gg_to_ttx_smlimit_qcd2"];

/// The first of the gate's seeds, and the one seed of every probe that takes
/// one. Fixed, so each seed's integral (and hence the pull) is reproducible.
const SEED: u64 = 20_260_719;

/// The seeds a [`Plan::Gate`] row is integrated on, [`SEED`] first — AGENTS.md's
/// standard of five, and the same five the per-family sweeps use, so a gate
/// reading and a sweep's are the same statistic.
///
/// The gate reads their unweighted mean under the seed policy ([`combine`]):
/// the error is `max(quoted, spread/√n)` and the pull is taken against the row's
/// seed record. A single seed is one draw from a distribution it never sees, and
/// every gated row sharing that one seed shifts the whole population together:
/// over these five the 35 gated rows' mean pull against their seed records
/// averages `+0.38`, where the first seed's own pulls average `+0.55`
/// (`probe_gate_row_seed_headroom`).
const HEADROOM_SEEDS: [u64; 5] = [SEED, 11, 22, 33, 44];

/// The fewest seeds a [`Plan::Gate`] row may be read on; [`gate_dir`] asserts it,
/// so a gate that went back to one seed fails rather than passing on a draw.
const MIN_GATE_SEEDS: usize = 5;
const _: () = assert!(MIN_GATE_SEEDS >= 5 && HEADROOM_SEEDS.len() >= MIN_GATE_SEEDS);

/// Points per survey iteration and number of survey→refine iterations when
/// α-adapting the per-diagram multichannel combiner to each process's `Σ|M|²`.
const MULTICHANNEL_SURVEY: usize = 30_000;
const MULTICHANNEL_ITERS: usize = 6;

/// How a process is exercised by the gate.
enum Plan {
    /// Integrate and assert `|pull| <= PULL_LIMIT` and
    /// `|sigma_vg / sigma_MG - 1| <= rel_tol`.
    Gate {
        neval: usize,
        niter: usize,
        rel_tol: f64,
    },
    /// Integrate and print sigma/pull without asserting: the banked sigma
    /// legitimately differs (recorded reason), so it is a live informational
    /// comparison rather than a pass/fail check.
    ///
    /// The middle rung of the enforcement ladder — a row whose disagreement is
    /// measured and recorded rather than absorbed into a widened `rel_tol`, and
    /// the arm a demotion lands on.
    ///
    /// Kept while no row sits on it, so a demotion is a one-arm change.
    #[allow(dead_code)]
    Info {
        neval: usize,
        niter: usize,
        reason: &'static str,
    },
    /// Measured by the oracle layer's own task rather than by the banked suite,
    /// because the row's budget is one the banked layer will not spend.
    ///
    /// The tier says *where* the measurement is taken; `rel_tol` says whether it
    /// is enforced. `Some` asserts the relative bound exactly as [`Plan::Gate`]
    /// does, through the same [`gate_dir`]. `None` is [`Plan::Info`]'s rung one
    /// layer out: the row is integrated and reported against the bank on every
    /// run of its driver, and nothing is asserted, because its seed sweep does
    /// not license a bound. `reason` is what that sweep measured.
    Long {
        neval: usize,
        niter: usize,
        rel_tol: Option<f64>,
        reason: &'static str,
    },
    /// Not integrated, with a recorded reason (printed, never a failure).
    Skip(&'static str),
}

impl Plan {
    /// Whether the banked suite measures this row, or the oracle layer's driver
    /// does.
    fn is_long(&self) -> bool {
        matches!(self, Plan::Long { .. })
    }
}

/// The per-process evaluation plan, keyed by the MadGraph `output/` directory
/// name.
///
/// Gated (asserted) processes are the electroweak final states — the smooth ones
/// and, via the multichannel sampler, the resonant `ee_to_tatah` and `ee_to_mumua`,
/// whose Z/gamma* Breit-Wigner peaks flat RAMBO could not reach — together with the
/// three QCD processes, which are now driven at the run card's own per-event
/// renormalisation scale rather than at the param card's alpha_s, and the SMEFTsim
/// and toy-model rows below. Their budgets are sized to bring `err_vg` near the
/// banked MG error while keeping the default test suite fast. The 2->6 states are
/// [`Plan::Long`]: measured by the oracle layer's driver, for the budget floor
/// their channel count sets.
fn plan_for(dir: &str) -> Plan {
    match dir {
        // ── smooth electroweak, asserted ────────────────────────────────────
        // `rel_tol` on these six is the measured five-seed spread with headroom,
        // never the achieved central value. The worst |rel| quoted on every gated
        // row in this function is the worst single seed of [`HEADROOM_SEEDS`] at
        // the row's own budget against its MadEvent seed record
        // (`probe_gate_row_seed_headroom`); the gate itself asserts on the five
        // seeds' mean, which sits inside it.
        //
        // Colored initial state, purely electroweak (alpha_s-independent)
        // s-channel. Worst |rel| 1.20e-3, so 0.005 clears it by 4.2x.
        "uux_to_mumu" => Plan::Gate {
            neval: 30_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // Worst |rel| 7.96e-4: 6.3x.
        "ee_to_mumu" => Plan::Gate {
            neval: 30_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // Worst |rel| 9.03e-4: 5.5x.
        "ee_to_ttx" => Plan::Gate {
            neval: 30_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // Worst |rel| 1.07e-3: 4.7x.
        "ee_to_zh" => Plan::Gate {
            neval: 30_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // The twin of `ee_to_wpwm_cw`, at the same 0.008. Against the seed record
        // the five-seed mean reads +3.70e-4 (pull +0.50) and the worst seed
        // 7.18e-4, so the bound clears it by 11.1x; the -0.22% offset these two
        // rows once carried was the single MadEvent run's, not the process's.
        "ee_to_wpwm" => Plan::Gate {
            neval: 40_000,
            niter: 8,
            rel_tol: 0.008,
        },
        // The t-channel photon pole, the hardest integrand of the six. Worst
        // |rel| 3.56e-4, so 0.01 clears it by 28.1x; the five seeds sit at
        // χ²/dof 0.07 about their mean, a seed spread (1.5e-4) a quarter of their
        // quoted errors (6.0e-4), which is under-dispersion rather than margin.
        "ee_to_ee" => Plan::Gate {
            neval: 80_000,
            niter: 10,
            rel_tol: 0.01,
        },
        // ── QCD, asserted at the run card's own renormalisation scale ───────
        // These three read alpha_s at the scale MadGraph's clustering picks for
        // them, which for a fixed-beam 2 -> 2 is sqrt(s-hat)/2 on every event.
        //
        // Their tolerances are set by the t-channel-peaked integrand, not by the
        // coupling, and are the measured five-seed spread with headroom, read as
        // the six electroweak rows above are: `gg_to_ttx` worst |rel| 5.67e-4
        // (single-seed |pull| <= 0.79), `gg_to_gg` 2.59e-3 (<= 2.34), `uux_to_uux`
        // 1.55e-3 (<= 1.57). `gg_to_ttx` and `uux_to_uux` take 0.005 (8.8x and
        // 3.2x); `gg_to_gg` takes 0.008, which clears it by 3.1x where 0.005 would
        // leave 1.9x.
        //
        // The two coloured 2 -> 2 rows carry a jet cut, so their peripheral channels
        // draw the momentum transfer over the fiducial window rather than flat to the
        // collinear edge. That is what removed `uux_to_uux`'s standing negative mean
        // (-0.30% over five seeds when every transfer was drawn flat, and not
        // shrinking with budget) and cut the per-point variance with it: the
        // quoted error at the gate budget fell 2.4x on `uux_to_uux` and 2.6x on
        // `gg_to_gg`.
        "gg_to_ttx" => Plan::Gate {
            neval: 60_000,
            niter: 8,
            rel_tol: 0.005,
        },
        "gg_to_gg" => Plan::Gate {
            neval: 40_000,
            niter: 6,
            rel_tol: 0.008,
        },
        "uux_to_uux" => Plan::Gate {
            neval: 40_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // ── sharply resonant electroweak, asserted via the multichannel sampler ──
        // The per-diagram Breit–Wigner combiner resolves the Z/γ* peaks flat RAMBO
        // under-samples, so these converge and are gated against the banked σ.
        // Over the five gate seeds (`probe_resonant_seed_stability`) `ee_to_tatah`
        // holds single-seed |pull| <= 0.86 and |rel| <= 7.9e-4 at seed χ²/dof
        // 0.42, and `ee_to_mumua` |pull| <= 2.02 and |rel| <= 3.06e-3 at 1.60:
        // 25.4x and 9.8x inside their bounds.
        "ee_to_tatah" => Plan::Gate {
            neval: 60_000,
            niter: 8,
            rel_tol: 0.02,
        },
        "ee_to_mumua" => Plan::Gate {
            neval: 80_000,
            niter: 8,
            rel_tol: 0.03,
        },
        // The narrowest resonance under gate: a 6.4 MeV `h -> tau tau` peak inside
        // a 500 GeV range, carrying 5% of the cross section. It reaches the pole
        // through the resonant channel's own mapping, and the tolerance is set by
        // the seed spread of that channel rather than by the reference's error:
        // over five seeds (`probe_resonant_seed_stability`) the worst seed reads
        // +4.77e-3 (|pull| 2.51) and the seeds' standard deviation is 0.22%, so
        // 0.02 clears the worst by 4.2x.
        //
        // The row is the reason the references are banked with MadGraph 3.7.1.
        // MadGraph 3.5.7 computes the `sde_strategy = 2` channel weight from
        // `(t - Mass)*(t + Mass)` where `t` is already an invariant mass squared
        // (`get_channel_cut`, `genps.f`), so the expression never vanishes on a
        // pole: the resonant channel is given alpha 1.9e-3 instead of 1 - 1.2e-7
        // there, and the 24 non-resonant channels, whose maps cannot resolve
        // 6.4 MeV, are left to find the peak. A 3.5.7 run therefore reports
        // 1.3373e-3 pb, 2.2% low and 7.2 sigma from the sum of its *own* windowed
        // and complementary cross sections. 3.7.1 uses `t - Mass**2` and reports
        // 1.3725e-3 pb, which is where this side already was.
        "ee_to_mumu_tata_qcd0" => Plan::Gate {
            neval: 100_000,
            niter: 8,
            rel_tol: 0.02,
        },
        // ── the SMEFT capstone, asserted ────────────────────────────────────
        // The one cross section in the SMEFTsim ladder, and the only row here whose
        // model is not the Standard Model: `e+ e- > t t~ NP<=1` under the model's
        // own `restrict_massless` card, with every real Wilson coefficient on, at
        // the parameters of MadGraph's own `param_card.dat` for this run.
        //
        // 36 diagrams and 36 sampling channels, of which the contact four-fermion
        // ones span the whole final state and the dipole and current-shift ones sit
        // on the same γ/Z poles as the Standard-Model pair — so the budget is set by
        // how finely the reference is known rather than by a resonance. 160 000 × 8
        // puts one seed's `err_vg` at 2.9e-4 relative, and the five-seed mean's at
        // 1.3e-4, against the seed record's 0.9e-4.
        //
        // `rel_tol` is the measured seed spread with headroom, not the reference's
        // error and not the achieved central value. Over seven seeds at this budget
        // (`probe_smeft_capstone_seed_stability`) the row holds |pull| <= 0.98 and
        // |rel| <= 3.0e-4 with per-seed χ²/dof in 0.62–1.96; their seed-policy mean
        // is +3.8e-6 of the seed record at χ²/dof 0.40 over the seeds. The ladder,
        // one seed a rung, reads rel +6.5e-4 / +4.7e-4 / +1.9e-4 / +4.0e-4 /
        // -1.5e-4 at 40 000 / 80 000 / 160 000 / 320 000 / 640 000 points an
        // iteration, scattering inside a 0.08% band over a sixteenfold budget
        // rather than drifting, which is what says the residual is sampling — a
        // defect migrates between seeds at fixed size instead.
        "ee_to_ttx_smeft" => Plan::Gate {
            neval: 160_000,
            niter: 8,
            rel_tol: 0.002,
        },
        // ── the multi-rung spine reference, asserted ────────────────────────
        // The one banked row whose diagrams carry a ladder of spacelike lines:
        // 35 channels splitting 12 / 14 / 9 over one, two and three of them, so
        // every channel is a peripheral chain and this cross section is the
        // chain's own end-to-end number — no all-timelike member is there to
        // carry it. QCD = 0 at lpp = 0 with all three scales fixed at m_Z keeps
        // it clear of the strong coupling and the PDFs entirely.
        //
        // The tolerance is the seed spread, not the reference's error. Over five
        // seeds (`probe_resonant_seed_stability`) the row holds single-seed
        // |pull| <= 1.52 and |rel| <= 3.80e-3 (2.6x inside 0.01), with per-seed
        // chi2/dof in 1.03-2.23 and a seed-policy mean of +0.235% (pull +1.47)
        // against a seed record whose own error is 0.14%. Quadrupling the budget
        // does not move it: rel +1.22e-3 / +1.79e-3 / +1.48e-3 at one, two and four
        // times on the first seed. A defect would migrate between seeds at fixed
        // size instead.
        "ud_to_epemud_qcd0" => Plan::Gate {
            neval: 120_000,
            niter: 8,
            rel_tol: 0.01,
        },
        // ── llj partonic subprocesses, at the kT-clustered per-event scale ──
        // All four run cards leave both scales free at
        // `dynamical_scale_choice = -1`, so every point carries its own `αs`, and
        // these are the only rows here where the coupling moves under the
        // sampler. Their `σ` is linear in it.
        //
        // The scale each point runs at is the one its own sampling channel
        // implies, so the four split by how much the channel moves the scale at
        // all. On `uux_to_epemg` and `ddx_to_epemg` no banked event needs a
        // channel other than the first, and both are numerically identical to
        // what they were when every point was clustered in channel 1. Over the
        // gate's five seeds at this budget and at four times it
        // (`probe_llj_parton_seed_stability`, against the rows' seed records,
        // whose own errors are 0.081% and 0.074%) they hold worst |rel| 3.21e-3
        // and 2.80e-3 at one times, 2.99e-3 and 2.66e-3 at four, with five-seed
        // means +1.85e-3 / +2.09e-3 at one times and +2.28e-3 / +1.48e-3 at four.
        // `rel_tol` is set at 0.01 by that spread and offset together rather than
        // by the reference's error, which is the tighter of the two here.
        //
        // Both rows sit high by about 0.2% at every rung, and that offset, not
        // the seed scatter, is what their margins are made of. Their worst seeds
        // clear `rel_tol` by 3.1x and 3.6x. Their five-seed mean pulls are the
        // largest of the 35 gated rows, `+1.85` and `+2.29` at the gate budget,
        // and they do not shrink with budget the way scatter would: `+2.65` and
        // `+1.69` at four times it, where this side's error is a third of the
        // seed record's. A bigger budget buys no margin on `rel` here (worst
        // 2.99e-3 and 2.66e-3 at four times), and it costs about 2.5 times the
        // wall time (13 s to 32-35 s for the five seeds).
        "uux_to_epemg" | "ddx_to_epemg" => Plan::Gate {
            neval: 60_000,
            niter: 8,
            rel_tol: 0.01,
        },
        // A gluon beam, where 7204 and 7231 of 10 000 banked events land on a
        // channel other than the first, and the only two fixed-energy rows whose
        // cluster scale depends on which integration configuration is named —
        // `μR` and both `μF` spread by 9.96e-1 over their four configurations at
        // one point, where every other clustered row's spread is exactly zero.
        //
        // That made them the two rows a *partition* choice could move, and while
        // the scale was read in the channel the sampler drew the point in they
        // carried +1.07e-2 and +9.74e-3 with the converged α against −4.2e-3 and
        // −5.7e-3 at a uniform one: a 1.5% ambiguity, measured directly by
        // `probe_channel_partition_moves_sigma` against a 1.6e-3 Monte-Carlo
        // error. Drawing each point's configuration from its own `AMP2` instead
        // — MadEvent's own rule — collapses that gap to +1.87e-3 and +1.49e-3,
        // its own noise, and brings the rows to +3.98e-5 and −1.10e-3 of the
        // reference.
        //
        // `rel_tol` 0.005 is set from the measured five-seed spread (worst |rel|
        // 1.73e-3 and 2.43e-3 at this budget, 1.31e-3 and 2.27e-3 at four times it
        // — `probe_llj_parton_seed_stability`, against the seed records), which is
        // wider than either reference's own 0.076% and 0.075%. It is not fitted to
        // the achieved central value, which is smaller: the five-seed means are
        // +3.9e-4 and +1.15e-3 at this budget.
        //
        // `gux_to_epemux`'s worst seed clears `rel_tol` by `2.1x`, the second
        // narrowest margin in this file, and quadrupling the points leaves it at
        // `2.2x`: the worst seed there is a different one, at +2.27e-3, on a mean
        // of +0.90e-3 (pull +1.08). Scatter about a small positive mean, not a
        // spread that points shrink, so a larger budget does not buy this margin
        // back at these seeds.
        "gu_to_epemu" | "gux_to_epemux" => Plan::Gate {
            neval: 60_000,
            niter: 8,
            rel_tol: 0.005,
        },
        // ── the SMEFTsim ladder's own cross sections, asserted ──────────────
        // Every ladder row whose banked run has a cross section to compare, so a
        // SMEFT matrix element is integrated under its own model and restrict card
        // rather than inferred from the capstone. Each is driven through the same
        // run-card-pinned setup as a Standard-Model row, at the parameters of
        // MadGraph's own `Cards/param_card.dat` for that run.
        //
        // What a cross section adds over these rows' gated amplitudes is everything
        // outside the matrix element -- flux, the initial-state spin and colour
        // average, the identical-particle factor and the phase-space measure -- on a
        // model whose vertices are not the Standard Model's. What it cannot see is
        // anything the amplitude cells already own: `ee_to_wpwm_cw`'s single
        // |M|^2 point at 2.08e-12 and `ee_to_zh_smeft`'s tenth-digit derived-parameter
        // spread are both orders of magnitude below any budget's Monte-Carlo error,
        // so a green cell here says nothing about either and their `amplitudes` cells
        // remain the place those live.
        //
        // The four SM-limit rows are gated on their own numbers rather than deferred
        // to the interned-SM rows of the same processes: the matrix element is the
        // Standard Model's, but the path to it -- a UFO read from source, the
        // {mW, mZ, GF} input scheme, MadGraph's interaction splitting and the
        // restrict card's pruning -- is not, and a cross section is where that path's
        // couplings meet the flux and the measure.
        //
        // Budgets were set from the single MadEvent runs' errors: 40 000 x 6 puts
        // one seed's `err_vg` between 6.3e-4 and 7.0e-4 relative, and the three
        // rows whose run was finer than 3e-4 run at 160 000 x 8 (2.7e-4 to
        // 2.9e-4). The seed records the gate reads are finer still (3e-5 to
        // 5.3e-4), so on every row here this side's error is the larger part of
        // the pull's denominator. `rel_tol` is the measured five-seed spread with
        // headroom (`probe_non_sm_seed_stability`), never the achieved central
        // value: over five seeds at these budgets the worst |rel| is 5.8e-4
        // (`ee_to_mumu_smlimit`), 1.6e-3 (`gg_to_ttx_smlimit`), 1.5e-3
        // (`gg_to_ttx_smlimit_qcd2`), 1.0e-3 (`ee_to_ttx_smlimit`), 9.7e-4
        // (`ee_to_ttx_dipole`), 3.4e-4 (`ee_to_zh_smeft`), 8.4e-4 (`ee_to_mumu_4f`),
        // 6.5e-4 (`uux_to_ttx_4f`), 6.0e-4 (`tata_to_ttx_tensor4f`), 1.0e-3 and
        // 2.3e-3 (`ll_to_qqx_toy_dipole`, `_tensor`) and 3.1e-4
        // (`ll_to_qqx_toy_yukawa`), with per-row chi2/dof over the seeds in
        // 0.46-2.73. The ladders, one seed a rung, hold each row inside its own
        // seed band from the gate budget to four times it; at a quarter and a half
        // of it several rows read 0.15-0.27% high (pull up to 2.6), which is the
        // reason the budgets are not lower.
        "ee_to_mumu_smlimit"
        | "gg_to_ttx_smlimit"
        | "ee_to_ttx_smlimit"
        | "ee_to_ttx_dipole"
        | "ee_to_mumu_4f"
        | "tata_to_ttx_tensor4f" => Plan::Gate {
            neval: 40_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // The row whose single MadEvent run sat -0.22% from this side, as the
        // Standard-Model `ee_to_wpwm` run did. Against the seed record the ladder
        // reads -1.3e-4 / +3.0e-4 / -1.4e-4 / -1.2e-4 / -8.4e-5 from a quarter of
        // the budget to four times it, the five seeds' mean +2.9e-4 (pull +0.39,
        // chi2/dof 0.40) and their worst 5.9e-4, so 0.008, the twin's bound,
        // clears it by 13.5x.
        "ee_to_wpwm_cw" => Plan::Gate {
            neval: 40_000,
            niter: 6,
            rel_tol: 0.008,
        },
        // The row whose effective `g g h` coupling is not a monomial in `G`, so its
        // subprocess re-evaluates the whole model on each scale change instead of
        // rescaling its constant pools ([`SCALE_FALLBACK_ROWS`]). That is the
        // per-event cost, and it lands on the alpha survey rather than on the
        // integration: the row takes 15.6 s at 4 000 x 2 and 17.3 s at 40 000 x 6.
        "gg_to_ttx_smlimit_qcd2" => Plan::Gate {
            neval: 40_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // The three rows whose banked run is known more finely than 3e-4 relative,
        // where 40 000 x 6 would leave `err_vg` six to eleven times the reference's
        // own error rather than comparable to it.
        "ee_to_zh_smeft" | "uux_to_ttx_4f" | "ll_to_qqx_toy_yukawa" => Plan::Gate {
            neval: 160_000,
            niter: 8,
            rel_tol: 0.005,
        },
        // ── the toy models' cross sections ──────────────────────────────────
        // Colour-singlet incoming legs at 10 GeV, where the two conventions differ
        // by 2e-7 relative: an O(m^2/s-hat) flux deficit cancelled by an |M|^2
        // excess of the same size.
        "ll_to_qqx_toy_dipole" | "ll_to_qqx_toy_tensor" => Plan::Gate {
            neval: 40_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // The three rows with *massive* incoming particles: 60 and 70 GeV diquark
        // beams at 250 + 250, and 50 GeV `qt qt~` at the same. They are the suite's
        // only test of the initial state a fixed-energy run actually collides --
        // `s-hat = m_a^2 + m_b^2 + 2(E_a E_b + |p_a||p_b|)` rather than
        // `(E_1 + E_2)^2`, beams on their own mass shells in the partonic centre of
        // mass, and the Moller flux `2 lambda^(1/2)(s-hat, m_a^2, m_b^2)` rather
        // than `2 s-hat`. The flux alone is 3.46% smaller on the diquark rows.
        //
        // The kinematics themselves are fixed by a finer oracle than a cross
        // section, these rows' incoming-leg columns in `validate_samples`: the
        // beams this integrand evaluates at are MadGraph's banked record to its
        // printed precision (`E = 248.69635439 / 251.29639211`,
        // `pz = +-241.35011226` on `p3 r3`; `pz = +-244.94897428` on `qt qt~`).
        // What this cell adds is that the flux and the frame the amplitude is
        // evaluated in follow, neither of which is visible in a momentum.
        //
        // `rel_tol` is the toy-row convention, set from the measured five-seed
        // spread (`probe_non_sm_seed_stability`) and not from the achieved central
        // value: worst |rel| 1.06e-3, 1.20e-3 and 8.9e-4 over the seeds
        // (`qqx_to_o8o8_toy_dcolor`, `_epsilon`, `_sextet`) at chi2/dof 0.98, 0.99
        // and 0.61, seed-policy means -9.6e-5, +4.8e-4 and +3.7e-4. The two
        // `p3 r3` ladders converge from above rather than drift -- epsilon reads
        // +4.0e-3 / +1.7e-3 / +1.2e-3 / +1.0e-3 / +6.3e-4 and sextet +4.0e-3 /
        // +1.5e-3 / +8.9e-4 / +6.9e-4 / +5.0e-4 from a quarter of the budget to four
        // times it -- which is what says the residual is sampling.
        "qqx_to_o8o8_toy_dcolor" | "p3r3_to_p3r3_toy_epsilon" | "p3r3_to_p3r3_toy_sextet" => {
            Plan::Gate {
                neval: 40_000,
                niter: 6,
                rel_tol: 0.005,
            }
        }
        // The one banked row integrated at one of `setscales.f`'s closed forms
        // rather than at the clustering: MadGraph chose
        // `dynamical_scale_choice = 3` — half the sum of final-state transverse
        // masses — for this process itself, the row's own `.mg5` script asking
        // for no scale at all. The per-event replay reproduces both printed
        // scales on all 10 000 banked events.
        //
        // `rel_tol` is the SMEFTsim rows' 0.005, read against the row's seed
        // record. Its worst seed reads 2.55e-3 on a five-seed mean of +4.3e-4
        // (chi2/dof 0.97), so the bound clears it by 2.0x, the narrowest margin
        // in this file; the seeds scatter at 0.12% about their mean, as quoted,
        // and the ladder reads -9.0e-4 / +1.2e-3 / -2.0e-4 / -1.4e-3 / -3.0e-4
        // from a quarter of the budget to four times it
        // (`probe_non_sm_seed_stability`), so that margin is scatter, not offset.
        "gg_to_gg_cg" => Plan::Gate {
            neval: 40_000,
            niter: 6,
            rel_tol: 0.005,
        },
        // ── the row whose banked run card this crate refuses ────────────────
        // Its script does not ask for the setting; MadGraph chose it for the
        // process, and the run card is part of the reference.
        "wpwm_to_wpwmz_cw" => Plan::Skip(
            "MadGraph ran it at nhel = 1, Monte-Carlo over helicities, which the run card \
             parser refuses because it changes both the estimator and the per-event weight",
        ),
        // ── 2 -> 6, measured in the oracle layer and not enforced ───────────
        // These two are not here because the matrix element is slow. One
        // integration point costs 64 µs and 71 µs through this harness against the
        // flat map's 48 µs and 82 µs on the same rows (`probe_2to6_eval_cost`), so
        // the evaluator is not the obstacle the skip they replaced claimed. The
        // obstacle is the *floor*: 579 and 615 per-diagram channels at
        // `MIN_CHANNEL_NEVAL` apiece put 296 448 and 314 880 evaluations under
        // every iteration whatever budget is asked, so a run of either row is
        // millions of points before it is anything.
        //
        // The flat map is not the cheap way out. Over its 24-dimensional uniform
        // draw these cross sections come back eleven and fifteen orders of
        // magnitude low, with the five seeds of a rung spread over eighteen
        // orders, and four rungs of budget move them by orders rather than towards
        // the answer (`probe_2to6_budget_ladder`). It is not an acceptance
        // problem — the coverage sweep accepts 46 487 of 100 000 flat draws on
        // these rows — but a measure one: six outgoing legs put the Z poles and
        // the regulated photon edge on a set the flat draw reaches with vanishing
        // probability.
        //
        // Under the multichannel the physics agrees and the *estimator* does not
        // hold still. Five seeds a rung at 300 000, 600 000 and 1 200 000 points
        // an iteration put the five-seed mean within +1.08%/+0.36%/+0.62% of the
        // bank on `uux_to_ccx_emmm_qcd0` and -0.47%/-0.20%/+0.81% on
        // `bbx_to_ccx_emmm_qcd0` — agreement at the level of a reference whose own
        // error is 0.30%. Individual seeds do not: one lands +4.8% at 300 000 on
        // the first row, one -4.5% at 300 000 and one +3.5% at 1 200 000 on the
        // second. The excursions are of both signs, they appear at the top of the
        // ladder as well as the bottom, and they do not shrink with budget, which
        // is what says they are a heavy tail the per-channel grids do not resolve
        // rather than a residual convergence. χ²/dof over the seeds runs 0.76 to
        // 13.3 with no order in it, so `err_vg` does not see the tail either.
        //
        // Their driver spends one seed a run. Covering a 4.8% excursion would take
        // a tolerance of about 0.10, which is not a bound on anything, and no
        // budget this side can afford removes it — so these rows are reported and not asserted.
        // That is the middle rung of the enforcement ladder, taken deliberately:
        // the cross sections are measured against the bank on every run of their
        // driver, and the day the sampler resolves that tail the reason below is
        // the thing that has to change before the bound goes on.
        //
        // 600 000 is where they run: the lowest rung whose whole sweep stayed
        // inside 1.2%, and the one whose cost the report can carry.
        "uux_to_ccx_emmm_qcd0" | "bbx_to_ccx_emmm_qcd0" => Plan::Long {
            neval: 600_000,
            niter: 8,
            rel_tol: None,
            reason: "single-seed sigma swings by up to 4.8% at every budget on the ladder, \
                     of both signs and not shrinking with it, while the five-seed mean holds \
                     inside 1.1% of the bank",
        },
        // ── the process-line restrictions and polarized legs ────────────────
        // Their banked cross section here is one MadEvent run. The seeded
        // reference for the same card is what `the_grammar_rows_match_madevents_seeds`
        // gates, so a second cell from one run would only restate it with a
        // quoted error the seed policy does not read.
        "ee_to_mumu_zonly" | "ee_to_ee_nsz" | "ee_to_wp0wm" => Plan::Skip(
            "superseded by the five-seed MadEvent reference in grammar_sigma_reference.json, \
             gated by the_grammar_rows_match_madevents_seeds",
        ),
        // The polarized rows other than `ee_to_wp0wm`: the manifest covers their
        // cross sections by that row's seeded reference, and what each adds over
        // it -- its NHEL table, its averaging factor, its frame -- is gated per
        // amplitude and by `polarization_census`. `probe_polarized_single_runs`
        // reads each against its one banked run.
        "ee_to_wp0wmt" | "ee_to_z0h" | "uux_to_ztg" | "ee_to_mumu_eml" | "ee_to_tlt" => Plan::Skip(
            "covered by ee_to_wp0wm's seeded reference; this row's banked sigma is a \
                 single MadEvent run, which the seed policy does not read as a reference",
        ),
        _ => Plan::Skip("no evaluation plan for this directory"),
    }
}

#[derive(Clone, Deserialize)]
struct BankedSigma {
    process: String,
    sigma_pb: f64,
    sigma_err_pb: f64,
}

impl BankedSigma {
    /// The MadEvent value a gate compares against: the row's seed record read
    /// under the seed policy where the bundle carries one
    /// ([`common::seed_record`]), and this single-run entry where it does not.
    /// The second field names the record for the cell's note; `None` for the
    /// single run, whose provenance the cell has always implied.
    fn madevent_reference(&self, dir: &str) -> (BankedSigma, Option<String>) {
        match common::seed_record::reference(&output_dir(), dir) {
            Some(seeded) => (
                BankedSigma {
                    process: self.process.clone(),
                    sigma_pb: seeded.mean(),
                    sigma_err_pb: seeded.err(),
                },
                Some(format!(
                    "MadEvent side: {} {} seeds of {}/{dir}/{} under the seed policy",
                    seeded.read.n,
                    seeded.estimator.label(),
                    common::seed_record::RECORD_DIR,
                    common::seed_record::RECORD_FILE
                )),
            ),
            None => (self.clone(), None),
        }
    }
}

/// Whether a banked run directory is on this machine, and — when it is not —
/// whether the manifest says it is allowed to be.
///
/// A gate that cannot find a run it names is normally looking at an incomplete
/// environment, and [`vibegraph::validation::require`] is what says so. A row the
/// manifest marks `bundled = false` is the declared exception: its artifacts live
/// in a local work area and are deliberately not in the pinned bundle yet, so a
/// checkout that fetched the bundle and does not have the run has a complete
/// environment with respect to what the bundle promises. Such a row is passed
/// over — the report renders the cell as awaiting the bundle — while a missing
/// bundled row still fails.
enum RunPresence {
    /// The run directory and its cards are on this machine.
    Present,
    /// Absent, and the manifest declares the bundle does not carry it.
    AwaitingBundle,
    /// Absent, and the bundle is supposed to carry it.
    Missing,
}

fn run_presence(dir: &str, unbundled: &BTreeSet<String>) -> RunPresence {
    if output_dir().join(dir).join("Cards/run_card.dat").exists() {
        RunPresence::Present
    } else if unbundled.contains(dir) {
        RunPresence::AwaitingBundle
    } else {
        RunPresence::Missing
    }
}

fn output_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph/output")
}

fn reference_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph/sigma_reference.json")
}

/// Load MadGraph's exact param card for a run if present, else the model's own
/// post-restriction defaults — an empty card leaves every external parameter where
/// `import model <name>-<restrict>` put it, which is what MadGraph's generated card
/// carries for a run that did not edit one.
fn param_card(dir: &str) -> ParamCard {
    let path = output_dir().join(dir).join("Cards/param_card.dat");
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| s.parse::<ParamCard>().ok())
        .unwrap_or_else(|| "".parse::<ParamCard>().unwrap())
}

/// The UFO model a banked row's reference was generated against.
///
/// A row that names no model of its own is the interned Standard Model; the
/// SMEFTsim rows name a vendored directory and a restrict card, and a gate that
/// integrated one of those under the SM would be comparing a different process to
/// the bank. The restrict card is part of the model here rather than of the
/// parameter card, exactly as `import model <dir>-<restrict>` makes it.
fn row_model(dir: &str) -> std::sync::Arc<vibegraph::ufo::UFOModel> {
    common::model_for_row(dir).unwrap_or_else(|e| panic!("[{dir}] {e}"))
}

/// Integrate one process and return `(sigma_pb, err_pb, chi2_per_dof)`.
fn integrate(
    dir: &str,
    process: &str,
    neval: usize,
    niter: usize,
    seed: u64,
) -> (f64, f64, Chi2PerDof) {
    let (s, e, c, _) = integrate_with(
        dir,
        process,
        neval,
        niter,
        seed,
        MULTICHANNEL_SURVEY,
        MULTICHANNEL_ITERS,
    );
    (s, e, c)
}

/// [`integrate`] with the composition the multichannel map was built by, one
/// entry per sampling channel — the summary the report reprints beside the cross
/// section.
fn integrate_reported(
    dir: &str,
    process: &str,
    neval: usize,
    niter: usize,
    seed: u64,
) -> (f64, f64, Chi2PerDof, Vec<ChannelSummary>) {
    with_integrand(
        dir,
        process,
        seed,
        MULTICHANNEL_SURVEY,
        MULTICHANNEL_ITERS,
        None,
        |integ, _| {
            let result = integ.adapt_grids(neval, niter, seed).1;
            let summary = integ
                .channel_samplers()
                .iter()
                .enumerate()
                .map(|(j, s)| ChannelSummary {
                    channel: format!("diagram {j}"),
                    sampler: s.clone(),
                })
                .collect();
            (
                result.integral * GEV2_TO_PB,
                result.std_dev * GEV2_TO_PB,
                Chi2PerDof(result.chi2_per_dof),
                summary,
            )
        },
    )
}

/// `integrate` with the α-adaptation budget exposed, additionally returning the
/// converged α vector. `n_adapt_iter = 0` leaves the combiner at uniform α.
fn integrate_with(
    dir: &str,
    process: &str,
    neval: usize,
    niter: usize,
    seed: u64,
    n_survey: usize,
    n_adapt_iter: usize,
) -> (f64, f64, Chi2PerDof, Vec<f64>) {
    integrate_probe(
        dir,
        process,
        neval,
        niter,
        seed,
        n_survey,
        n_adapt_iter,
        None,
        None,
    )
}

/// `integrate_with`, optionally overriding the run card's `mmll` (minimum
/// same-flavour lepton-pair invariant mass) before the cuts are compiled. The
/// override is a *diagnostic* — it changes the physics, so the result no longer
/// compares to the banked MG value; it exists to test whether the low-mass
/// photon pole is what destabilises a process.
#[allow(clippy::too_many_arguments)]
fn integrate_probe(
    dir: &str,
    process: &str,
    neval: usize,
    niter: usize,
    seed: u64,
    n_survey: usize,
    n_adapt_iter: usize,
    mmll_override: Option<f64>,
    vegas_alpha: Option<f64>,
) -> (f64, f64, Chi2PerDof, Vec<f64>) {
    with_integrand(
        dir,
        process,
        seed,
        n_survey,
        n_adapt_iter,
        mmll_override,
        |integ, adaptation| {
            let result = match vegas_alpha {
                None => integ.adapt_grids(neval, niter, seed).1,
                // Same run, but with the grid-damping exponent under the probe's
                // control: `alpha = 0` freezes the grids, reducing VEGAS to an
                // iteration-averager over the multichannel sampler alone.
                Some(a) => integ.adapt_grids_with(neval, niter, seed, a).1,
            };
            (
                result.integral * GEV2_TO_PB,
                result.std_dev * GEV2_TO_PB,
                Chi2PerDof(result.chi2_per_dof),
                adaptation.trajectory.last().cloned().unwrap_or_default(),
            )
        },
    )
}

/// Build the fixed-energy integrand for a banked process — its run card, param
/// card, cuts, amplitudes, per-event renormalisation scale and the α-adapted
/// per-diagram multichannel sampler — and hand it to `f` along with the converged
/// α vector. Everything the integrand borrows lives for the duration of the call,
/// so a caller can drive the same fully-built integrand more than once.
///
/// `mmll_override` patches the run card's minimum same-flavour lepton-pair mass
/// before the cuts are compiled. It is a *diagnostic*: it changes the physics, so
/// a result taken under it no longer compares to the banked MadGraph value.
///
/// `n_survey = 0` leaves the flat RAMBO sampler in place instead of installing the
/// multichannel combiner at all — the sampler comparison a cost study needs, and
/// distinct from `n_adapt_iter = 0`, which installs the combiner at uniform α.
fn with_integrand<R>(
    dir: &str,
    process: &str,
    seed: u64,
    n_survey: usize,
    n_adapt_iter: usize,
    mmll_override: Option<f64>,
    f: impl FnOnce(&FixedBeamIntegrand, &AlphaAdaptation<f64>) -> R,
) -> R {
    with_integrand_parts(
        dir,
        process,
        seed,
        n_survey,
        n_adapt_iter,
        mmll_override,
        Some(DEFAULT_ALPHA_FLOOR),
        |parts| f(parts.integ, parts.adaptation),
    )
}

/// What [`with_integrand`] builds the integrand from, handed to a caller that
/// evaluates the same matrix element, cuts and scale outside the integrand's own
/// phase-space map.
struct IntegrandParts<'p, 'a> {
    integ: &'p FixedBeamIntegrand<'a>,
    adaptation: &'p AlphaAdaptation<f64>,
    /// One compiled evaluator per subprocess, in the integrand's order.
    evals: &'p [AmplitudeEvaluator],
    model: &'p vibegraph::ufo::UFOModel,
    evaluated: &'p EvaluatedModel,
    cuts: &'p Cuts,
    spin_color_avg: f64,
}

/// [`with_integrand`], handing `f` the integrand's inputs beside it, with every
/// surveyed selection weight raised to `alpha_floor`, or installed as surveyed
/// where it is `None` ([`FixedBeamIntegrand::set_alpha_floor`]).
#[allow(clippy::too_many_arguments)]
fn with_integrand_parts<R>(
    dir: &str,
    process: &str,
    seed: u64,
    n_survey: usize,
    n_adapt_iter: usize,
    mmll_override: Option<f64>,
    alpha_floor: Option<f64>,
    f: impl FnOnce(&IntegrandParts) -> R,
) -> R {
    let card_path = output_dir().join(dir).join("Cards/run_card.dat");
    let card_path = match mmll_override {
        None => card_path,
        Some(mmll) => {
            let text = std::fs::read_to_string(&card_path).expect("run card readable");
            let patched: String = text
                .lines()
                .map(|l| {
                    if l.contains("= mmll ") {
                        format!("  {mmll} = mmll ! patched by probe\n")
                    } else {
                        format!("{l}\n")
                    }
                })
                .collect();
            let out = std::env::temp_dir().join(format!("vg_probe_{dir}_{mmll}.dat"));
            std::fs::write(&out, patched).expect("probe run card writable");
            out
        }
    };
    let run_card = RunCard::parse_file(&card_path).expect("real run card parses");
    assert_eq!(
        run_card.beam_mode(),
        BeamMode::FixedEnergy,
        "[{dir}] banked as fixed-energy but run card is not lpp=0"
    );

    let model = row_model(dir);
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &param_card(dir)).unwrap();

    let sets = common::generate_with(process, model.as_ref());
    let evals =
        compile_subprocesses(&sets, &model, &evaluated).expect("compile fixed-energy subprocesses");
    let bounds: Vec<_> = evals
        .iter()
        .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
        .collect();

    let rep = &evals[0];
    let legs = process_external_legs(rep, &model, &evaluated);
    let beams = FixedBeams::from_run_card(&run_card, &legs);
    let cuts = Cuts::compile(&run_card, &legs)
        .unwrap_or_else(|e| panic!("[{dir}] run card activates a cut vibegraph cannot apply: {e}"));
    let final_masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
        .iter()
        .map(|&id| evaluated.mass(id))
        .collect();
    let spin_color_avg = initial_spin_color_average(rep, &model, &evaluated);

    let diagrams: Vec<_> = sets
        .iter()
        .flat_map(|s| s.diagrams.iter().cloned())
        .collect();

    let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
    let mut integ = FixedBeamIntegrand::new(amps, &cuts, beams, final_masses, spin_color_avg);
    // Evaluate alpha_s at the run card's own per-event renormalisation scale, the way
    // MadGraph does, rather than at the param card's value. Installed before the
    // multichannel adaptation so the alpha survey sees the integrand the integration
    // will see. The topology the clustering scale consults is derived from the
    // diagrams, so a process needing the general kT clustering stops here rather than
    // integrating at a plausible wrong scale.
    let scale_report = integ
        .use_running_coupling(&subprocess_diagrams(&sets), &model, &evaluated, &run_card)
        .unwrap_or_else(|e| panic!("[{dir}] cannot run alpha_s to the run card's scale: {e}"));
    let expects_fallback = SCALE_FALLBACK_ROWS.contains(&dir);
    assert_eq!(
        !scale_report.fallbacks.is_empty(),
        expects_fallback,
        "[{dir}] scale-change fallbacks {:?} against an expectation of {expects_fallback}",
        scale_report.fallbacks
    );
    // Promote flat RAMBO to the resonance-aware per-diagram multichannel — the same
    // production sampler `vibegraph integrate` drives — so the narrow electroweak
    // peaks that flat RAMBO under-samples converge. α is adapted to this process's
    // own |M|² on a survey substream disjoint from the integration seed.
    integ.set_alpha_floor(alpha_floor);
    let report = (n_survey > 0)
        .then(|| integ.use_multichannel(&diagrams, &evaluated, n_survey, n_adapt_iter, seed))
        .flatten()
        .unwrap_or_else(|| AlphaAdaptation {
            trajectory: Vec::new(),
            variance_shares: Vec::new(),
        });
    let out = f(&IntegrandParts {
        integ: &integ,
        adaptation: &report,
        evals: &evals,
        model: &model,
        evaluated: &evaluated,
        cuts: &cuts,
        spin_color_avg,
    });
    // The per-point scale-configuration draw falls back to the sampling channel
    // when the squared amplitude it draws from is not finite, which is the only
    // way a NaN `AMP2` reaches production without saying anything. The counter
    // exists to be read; reading it here is what makes the path loud.
    assert_eq!(
        integ.scale_draw_fallbacks(),
        0,
        "[{dir}] the scale-configuration draw fell back to the sampling channel on \
         {} points: their squared amplitudes summed to something the draw could not \
         normalise",
        integ.scale_draw_fallbacks(),
    );
    out
}

/// Seed-stability sweep for the resonant multichannel rows: integrate each across
/// several RNG seeds and report the per-seed pull, so a seed-unstable coverage
/// defect (a channel set that occasionally misses the dominant region, collapsing
/// σ̂) is visible before a row is trusted as a hard gate. A stable row keeps
/// `|pull| ≲ few` across seeds; an unstable one swings wildly (see
/// `ee_to_mumu_tata_qcd0`, whose worst observed seed lands ~25× low). Each seed
/// is read against the MadEvent reference the gate reads
/// ([`BankedSigma::madevent_reference`]). Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_resonant_seed_stability() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let seeds = [SEED, 11, 22, 33, 44];
    for (dir, neval, niter) in [
        ("ee_to_tatah", 60_000usize, 8usize),
        ("ee_to_mumua", 80_000, 8),
        ("ee_to_mumu_tata_qcd0", 100_000, 8),
        ("ud_to_epemud_qcd0", 120_000, 8),
    ] {
        let (e, source) = banked[dir].madevent_reference(dir);
        let e = &e;
        eprintln!(
            "── {dir} (MG {:.6e} ± {:.2e}; {}) ──",
            e.sigma_pb,
            e.sigma_err_pb,
            source
                .as_deref()
                .unwrap_or("MadEvent side: the single run of sigma_reference.json"),
        );
        let mut runs = Vec::new();
        for seed in seeds {
            let (s, err, chi2) = integrate(dir, &e.process, neval, niter, seed);
            let (pull, rel) = compare(s, err, e);
            eprintln!(
                "  seed {seed:>10}: vg {s:.6e} ± {err:.3e} | pull {pull:+8.2} | \
                 rel {rel:+.3e} | chi2/dof {chi2:.2}",
            );
            runs.push((s, err));
        }
        let read = combine(&runs);
        eprintln!(
            "  {} seeds: mean rel {:+.3e} | mean pull {:+.2} | chi2/dof {:.2}",
            read.n,
            read.mean / e.sigma_pb - 1.0,
            read.pull(e.sigma_pb, e.sigma_err_pb),
            read.chi2_per_dof,
        );
        // The second axis: a residual that is sampling shrinks with budget, where a
        // defect migrates between seeds at fixed size.
        for scale in [2usize, 4] {
            let (s, err, chi2) = integrate(dir, &e.process, neval * scale, niter, SEED);
            eprintln!(
                "  budget x{scale}: vg {s:.6e} ± {err:.3e} | rel {:+.2e} | chi2/dof {chi2:.2}",
                s / e.sigma_pb - 1.0,
            );
        }
    }
}

/// The capstone SMEFT row's seed sweep and budget ladder, the measurement its
/// `rel_tol` is set from.
///
/// A SMEFT cross section is the first here whose integrand carries contact
/// diagrams beside the s-channel poles, so how the multichannel combiner splits
/// the budget over them is not inherited from any Standard-Model row. The sweep
/// is the same instrument the resonant rows use — several seeds at the gate
/// budget, read as a spread and a chi2/dof about their own mean rather than as
/// one pull — with the ladder beside it, because a residual that is sampling
/// shrinks with budget where a defect migrates between seeds at fixed size.
///
/// Read against the MadEvent reference the gate reads
/// ([`BankedSigma::madevent_reference`]). Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_smeft_capstone_seed_stability() {
    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let dir = "ee_to_ttx_smeft";
    let (e, source) = banked[dir].madevent_reference(dir);
    let e = &e;
    let (neval, niter) = match plan_for(dir) {
        Plan::Gate { neval, niter, .. } => (neval, niter),
        _ => panic!("[{dir}] has no gate plan to sweep"),
    };
    eprintln!(
        "── {dir} (MG {:.6e} ± {:.2e}, {:.3}%; {}) ──",
        e.sigma_pb,
        e.sigma_err_pb,
        100.0 * e.sigma_err_pb / e.sigma_pb,
        source
            .as_deref()
            .unwrap_or("MadEvent side: the single run of sigma_reference.json"),
    );
    for (label, n, k) in [
        ("ladder x1/4", neval / 4, niter),
        ("ladder x1/2", neval / 2, niter),
        ("ladder x1", neval, niter),
        ("ladder x2", neval * 2, niter),
        ("ladder x4", neval * 4, niter),
    ] {
        let t = std::time::Instant::now();
        let (s, err, chi2) = integrate(dir, &e.process, n, k, SEED);
        let (pull, rel) = compare(s, err, e);
        eprintln!(
            "  {label:>12} ({n}x{k}): vg {s:.6e} ± {err:.3e} | pull {pull:+7.2} | \
             rel {rel:+.2e} | chi2/dof {chi2:.2} | {:.1} s",
            t.elapsed().as_secs_f64()
        );
    }
    let seeds = [SEED, 11, 22, 33, 44, 55, 66];
    let mut sigmas = Vec::new();
    for seed in seeds {
        let (s, err, chi2) = integrate(dir, &e.process, neval, niter, seed);
        let (pull, rel) = compare(s, err, e);
        eprintln!(
            "  seed {seed:>10}: vg {s:.6e} ± {err:.3e} | pull {pull:+7.2} | \
             rel {rel:+.2e} | chi2/dof {chi2:.2}"
        );
        sigmas.push((s, err));
    }
    let read = combine(&sigmas);
    eprintln!(
        "  {} seeds: mean {:.6e} ± {:.3e} (quoted {:.3e}, spread {:.3e}) | rel {:+.2e} | \
         pull {:+.2} | chi2/dof {:.2}",
        read.n,
        read.mean,
        read.err,
        read.quoted,
        read.spread,
        read.mean / e.sigma_pb - 1.0,
        read.pull(e.sigma_pb, e.sigma_err_pb),
        read.chi2_per_dof,
    );
}

/// Every gated row's `rel_tol` and [`PULL_LIMIT`] against each of its five
/// seeds at that row's own plan budget — the per-seed headroom census behind the
/// gate's bounds, read against the same MadEvent reference the gate reads
/// ([`BankedSigma::madevent_reference`]).
///
/// The gate asserts on the five seeds' mean; this asks how far inside each bound
/// the individual seeds sit, which the mean does not show. "Well inside" is a
/// measurement: this prints, per row, the worst `|rel|` and `|pull|` over the
/// five seeds, the seeds' mean, pull and χ²/dof under the seed policy
/// ([`combine`]), and the ratio of each bound to the worst value under it. A ratio near one is a row whose next sampling-stream change
/// fails the gate on the draw rather than on the physics.
///
/// It subsumes no per-family sweep: those carry a budget ladder beside the seeds,
/// which is the axis that separates a sampling residual from a defect, and this
/// one deliberately does not — one rung, every gated row, so the census is a
/// single command. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_gate_row_seed_headroom() {
    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let unbundled = common::manifest::unbundled_rows();
    let mut lines = Vec::new();
    for (dir, entry) in &banked {
        let Plan::Gate {
            neval,
            niter,
            rel_tol,
        } = plan_for(dir)
        else {
            continue;
        };
        if !matches!(run_presence(dir, &unbundled), RunPresence::Present) {
            eprintln!("── {dir}: run directory absent, skipped ──");
            continue;
        }
        let (e, source) = entry.madevent_reference(dir);
        let e = &e;
        eprintln!(
            "── {dir} (MG {:.6e} ± {:.2e}, {:.3}%; {}) at {neval}x{niter}, rel_tol {rel_tol} ──",
            e.sigma_pb,
            e.sigma_err_pb,
            100.0 * e.sigma_err_pb / e.sigma_pb,
            source
                .as_deref()
                .unwrap_or("MadEvent side: the single run of sigma_reference.json"),
        );
        let mut runs = Vec::new();
        for seed in HEADROOM_SEEDS {
            let t = std::time::Instant::now();
            let (s, err, chi2) = integrate(dir, &e.process, neval, niter, seed);
            let (pull, rel) = compare(s, err, e);
            eprintln!(
                "  seed {seed:>10}: vg {s:.6e} ± {err:.3e} | pull {pull:+7.2} | \
                 rel {rel:+.3e} | chi2/dof {chi2:.2} | {:.1} s",
                t.elapsed().as_secs_f64()
            );
            runs.push((s, err, pull, rel));
        }
        let read = combine(
            &runs
                .iter()
                .map(|&(s, err, _, _)| (s, err))
                .collect::<Vec<_>>(),
        );
        let (mean, chi2) = (read.mean, read.chi2_per_dof);
        let worst_rel = runs.iter().fold(0.0f64, |a, (_, _, _, r)| a.max(r.abs()));
        let worst_pull = runs.iter().fold(0.0f64, |a, (_, _, p, _)| a.max(p.abs()));
        let line = format!(
            "HEADROOM {dir:<26} {neval:>7}x{niter} | rel_tol {rel_tol:.4} vs worst |rel| \
             {worst_rel:.3e} -> {:5.1}x | PULL_LIMIT {PULL_LIMIT} vs worst |pull| \
             {worst_pull:5.2} -> {:5.1}x | mean rel {:+.3e} | mean pull {:+.2} | \
             chi2/dof {chi2:.2}",
            rel_tol / worst_rel,
            PULL_LIMIT / worst_pull,
            mean / e.sigma_pb - 1.0,
            read.pull(e.sigma_pb, e.sigma_err_pb),
        );
        eprintln!("  {line}");
        lines.push(line);
    }
    eprintln!(
        "\n──────── census ({} gated rows, {} seeds) ────────",
        lines.len(),
        HEADROOM_SEEDS.len()
    );
    for line in &lines {
        eprintln!("{line}");
    }
}

/// The rows the σ gate reaches beyond the Standard Model: the SMEFTsim ladder's
/// own cross sections and the toy models'. Every one of them has a banked
/// fixed-energy σ and is measured here, gated or not.
const NON_SM_SIGMA_ROWS: [&str; 17] = [
    "ee_to_mumu_smlimit",
    "gg_to_ttx_smlimit",
    "gg_to_ttx_smlimit_qcd2",
    "gg_to_gg_cg",
    "ee_to_ttx_smlimit",
    "ee_to_wpwm_cw",
    "ee_to_ttx_dipole",
    "ee_to_zh_smeft",
    "ee_to_mumu_4f",
    "uux_to_ttx_4f",
    "tata_to_ttx_tensor4f",
    "ll_to_qqx_toy_dipole",
    "ll_to_qqx_toy_tensor",
    "ll_to_qqx_toy_yukawa",
    "qqx_to_o8o8_toy_dcolor",
    "p3r3_to_p3r3_toy_epsilon",
    "p3r3_to_p3r3_toy_sextet",
];

/// The budget ladder and seed sweep behind every non-Standard-Model row's
/// `rel_tol`, run at the budget that row's plan carries.
///
/// A single-seed pull says nothing on its own: what separates a sampling residual
/// from a defect is that the ladder does not drift and the seeds scatter about a
/// mean inside the reference's own error. A defect migrates between seeds at
/// fixed size and survives a sixteenfold budget instead. Both halves are printed
/// per row so a tolerance can be read off the spread rather than off the achieved
/// central value, against the MadEvent reference the gate reads
/// ([`BankedSigma::madevent_reference`]). Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_non_sm_seed_stability() {
    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    for dir in NON_SM_SIGMA_ROWS {
        let (e, source) = banked[dir].madevent_reference(dir);
        let e = &e;
        let (neval, niter) = match plan_for(dir) {
            Plan::Gate { neval, niter, .. } => (neval, niter),
            Plan::Info { neval, niter, .. } => (neval, niter),
            _ => panic!("[{dir}] is not measured by this suite"),
        };
        eprintln!(
            "── {dir} (MG {:.6e} ± {:.2e}, {:.3}%; {}) at {neval}x{niter} ──",
            e.sigma_pb,
            e.sigma_err_pb,
            100.0 * e.sigma_err_pb / e.sigma_pb,
            source
                .as_deref()
                .unwrap_or("MadEvent side: the single run of sigma_reference.json"),
        );
        for (label, n, k) in [
            ("ladder x1/4", neval / 4, niter),
            ("ladder x1/2", neval / 2, niter),
            ("ladder x1", neval, niter),
            ("ladder x2", neval * 2, niter),
            ("ladder x4", neval * 4, niter),
        ] {
            let t = std::time::Instant::now();
            let (s, err, chi2) = integrate(dir, &e.process, n, k, SEED);
            let (pull, rel) = compare(s, err, e);
            eprintln!(
                "  {label:>12} ({n}x{k}): vg {s:.6e} ± {err:.3e} | pull {pull:+7.2} | \
                 rel {rel:+.3e} | chi2/dof {chi2:.2} | {:.1} s",
                t.elapsed().as_secs_f64()
            );
        }
        let mut sigmas = Vec::new();
        for seed in [SEED, 11, 22, 33, 44] {
            let (s, err, chi2) = integrate(dir, &e.process, neval, niter, seed);
            let (pull, rel) = compare(s, err, e);
            eprintln!(
                "  seed {seed:>10}: vg {s:.6e} ± {err:.3e} | pull {pull:+7.2} | \
                 rel {rel:+.3e} | chi2/dof {chi2:.2}"
            );
            sigmas.push((s, err));
        }
        let read = combine(&sigmas);
        let worst = sigmas
            .iter()
            .map(|(s, _)| (s / e.sigma_pb - 1.0).abs())
            .fold(0.0, f64::max);
        eprintln!(
            "  SWEEP {dir}: {} seeds, mean {:.6e} ± {:.3e} | rel {:+.3e} | \
             chi2/dof {:.2} | worst |rel| {worst:.3e}",
            read.n,
            read.mean,
            read.err,
            read.mean / e.sigma_pb - 1.0,
            read.chi2_per_dof,
        );
    }
}

/// The processes the per-channel-grid studies below sweep: a spread of channel
/// counts over resonant and non-resonant integrands, at their gate budgets.
const GRID_STUDY_ROWS: [(&str, usize, usize); 5] = [
    ("ee_to_mumua", 80_000, 8),
    ("ee_to_tatah", 60_000, 8),
    ("ee_to_mumu_tata_qcd0", 100_000, 8),
    ("gg_to_ttx", 60_000, 8),
    ("uux_to_uux", 40_000, 6),
];

/// The figure of merit for the per-channel grid split: **error squared times CPU**
/// at a fixed budget, not time per point.
///
/// One VEGAS grid over the channel mixture and one grid per channel estimate the
/// same integral at (nearly) the same per-point cost, so what separates them is how
/// much variance each buys per second. The two arrangements are run back to back on
/// the *same* fully-built integrand and the same alpha, across seeds, and the quoted
/// ratio is `(dsigma^2 * T)_shared / (dsigma^2 * T)_per-channel` — above 1 means
/// splitting wins.
///
/// The split also spends a little more than the nominal budget: each channel's
/// share `alpha_j * neval` is floored so no channel goes unsampled, so the
/// evaluation counts are reported rather than assumed equal. Run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_per_channel_grid_variance_cpu() {
    use std::time::Instant;

    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let seeds = [SEED, 11, 22, 33];

    for (dir, neval, niter) in GRID_STUDY_ROWS {
        let e = &banked[dir];
        eprintln!(
            "-- {dir} (MG {:.6e} +- {:.2e}, {neval}x{niter}) --",
            e.sigma_pb, e.sigma_err_pb
        );
        let mut fom_ratios = Vec::new();
        for seed in seeds {
            with_integrand(
                dir,
                &e.process,
                seed,
                MULTICHANNEL_SURVEY,
                MULTICHANNEL_ITERS,
                None,
                |integ, _alphas| {
                    let t0 = Instant::now();
                    let (_, shared) = integ.adapt_grid(neval, niter, seed);
                    let t_shared = t0.elapsed().as_secs_f64();

                    let t1 = Instant::now();
                    let (channels, split) = integ.adapt_grids(neval, niter, seed);
                    let t_split = t1.elapsed().as_secs_f64();

                    let evals_shared = neval * niter;
                    let evals_split: usize =
                        channels.iter().map(|c| c.neval).sum::<usize>() * niter;
                    let (s_shared, d_shared) =
                        (shared.integral * GEV2_TO_PB, shared.std_dev * GEV2_TO_PB);
                    let (s_split, d_split) =
                        (split.integral * GEV2_TO_PB, split.std_dev * GEV2_TO_PB);
                    let fom_shared = d_shared * d_shared * t_shared;
                    let fom_split = d_split * d_split * t_split;
                    fom_ratios.push(fom_shared / fom_split);
                    eprintln!(
                        "  seed {seed:>10} | shared   sigma {s_shared:.6e} +- {d_shared:.3e} \
                         ({t_shared:.2} s, {evals_shared} evals, chi2/dof {:.2})",
                        Chi2PerDof(shared.chi2_per_dof)
                    );
                    eprintln!(
                        "  {:>15} | {:>3} chan sigma {s_split:.6e} +- {d_split:.3e} \
                         ({t_split:.2} s, {evals_split} evals, chi2/dof {:.2})",
                        "",
                        channels.len(),
                        Chi2PerDof(split.chi2_per_dof)
                    );
                    eprintln!(
                        "  {:>15} | err ratio {:.3}x | err^2*CPU {fom_shared:.3e} vs \
                         {fom_split:.3e} -> {:.2}x better split",
                        "",
                        d_shared / d_split,
                        fom_shared / fom_split
                    );
                },
            );
        }
        let mean: f64 = fom_ratios.iter().sum::<f64>() / fom_ratios.len() as f64;
        eprintln!(
            "  [{dir}] mean err^2*CPU improvement over {} seeds: {mean:.2}x",
            fom_ratios.len()
        );
    }
}

/// The unweighting normalisation each arrangement hands to an accept/reject pass:
/// a single global `w_max` over the channel mixture versus one `w_max` per channel.
///
/// With events drawn from channel `j` in proportion to `sigma_j` and unweighted
/// against that channel's own maximum, the overall efficiency is
/// `sigma / sum_j w_max_j`, against `sigma / w_max` for the single grid — so the
/// ratio `w_max / sum_j w_max_j` *is* the efficiency change, and the spread of the
/// `w_max_j` says how much of the mixture's maximum was set by one channel. Both
/// maxima are estimated by frozen sampling against the adapted grids, with each
/// channel drawing its production share of the points. Run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_unweighting_weight_max() {
    // Frozen draws used to estimate a maximum weight.
    const WMAX_DRAWS: usize = 400_000;
    // Floor on one channel's share of them, so a low-alpha channel's maximum is
    // still estimated from a usable sample.
    const MIN_CHANNEL_DRAWS: usize = 2_000;
    // Seed for the frozen weight scan, distinct from the integration seed.
    const WMAX_SEED: u64 = 0x5CA7_0FF0;

    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();

    for (dir, neval, niter) in GRID_STUDY_ROWS {
        let e = &banked[dir];
        with_integrand(
            dir,
            &e.process,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            None,
            |integ, _alphas| {
                // One grid over the mixture: the maximum is taken over every
                // channel's points at once, so the worst channel sets it.
                let (grid, shared) = integ.adapt_grid(neval, niter, SEED);
                let mut rng = ChaCha8Rng::seed_from_u64(WMAX_SEED);
                let mut x = vec![0.0; grid.ndim()];
                let mut w_max_shared = 0.0f64;
                for _ in 0..WMAX_DRAWS {
                    let jac = draw_from_rng(&grid, &mut rng, &mut x);
                    w_max_shared = w_max_shared.max(jac * integ.value(&x) * GEV2_TO_PB);
                }

                // One grid per channel: each channel is unweighted against its own
                // maximum, and the efficiency is set by their sum.
                let (channels, split) = integ.adapt_grids(neval, niter, SEED);
                let total_neval: usize = channels.iter().map(|c| c.neval).sum();
                let mut w_max_each = Vec::with_capacity(channels.len());
                for (j, ch) in channels.iter().enumerate() {
                    let draws = (WMAX_DRAWS * ch.neval / total_neval).max(MIN_CHANNEL_DRAWS);
                    let mut rng = ChaCha8Rng::seed_from_u64(WMAX_SEED);
                    rng.set_stream(1 + j as u64);
                    let grid_ndim = ch.grid.ndim();
                    let mut x = vec![0.0; integ.point_ndim()];
                    let mut scale_draw =
                        SubStream::from_stream(WMAX_SEED, SCALE_DRAW_STREAM_BASE + j as u64);
                    let mut w_max = 0.0f64;
                    for _ in 0..draws {
                        let jac = draw_from_rng(&ch.grid, &mut rng, &mut x[..grid_ndim]);
                        scale_draw.fill_uniforms(&mut x[grid_ndim..]);
                        w_max = w_max.max(jac * integ.value_in_channel(j, &x) * GEV2_TO_PB);
                    }
                    w_max_each.push(w_max);
                }

                let sigma_shared = shared.integral * GEV2_TO_PB;
                let sigma_split = split.integral * GEV2_TO_PB;
                let w_max_sum: f64 = w_max_each.iter().sum();
                let w_hi = w_max_each.iter().cloned().fold(0.0f64, f64::max);
                let w_lo = w_max_each
                    .iter()
                    .cloned()
                    .filter(|w| *w > 0.0)
                    .fold(f64::INFINITY, f64::min);
                let eff_shared = sigma_shared / w_max_shared;
                let eff_split = sigma_split / w_max_sum;
                eprintln!(
                    "-- {dir} ({} channels) --\n  \
                     global   w_max     = {w_max_shared:.4e} pb -> unweighting eff {eff_shared:.2e}\n  \
                     per-chan sum w_max = {w_max_sum:.4e} pb -> unweighting eff {eff_split:.2e} \
                     ({:.2}x the global)\n  \
                     per-channel w_max spread: max {w_hi:.4e}, min {w_lo:.4e} (ratio {:.1e}), \
                     largest channel is {:.0}% of the sum",
                    channels.len(),
                    eff_split / eff_shared,
                    w_hi / w_lo.max(f64::MIN_POSITIVE),
                    100.0 * w_hi / w_max_sum,
                );
            },
        );
    }
}

/// The two `2 -> 6` rows, whose cost is what decides whether they are integrated
/// at all.
const TWO_TO_SIX: [&str; 2] = ["uux_to_ccx_emmm_qcd0", "bbx_to_ccx_emmm_qcd0"];

/// What the accepted-point channel floor costs and what it buys, on the widest
/// splits in the suite.
///
/// The floor promises coverage in *accepted* points and is paid for in drawn
/// ones, so both are printed. The acceptance distribution over channels is the
/// design input — it says how much of the correction the cap has to absorb — and
/// the realised minimum accepted count per channel per iteration is whether the
/// promise was kept. The zero-variance kept-iteration count rides along: an
/// allocation every point of which the cuts reject measures a variance of exactly
/// zero, and that is the quantity a floor denominated in accepted points is
/// expected to move.
///
/// Five seeds at the row's own plan budget, so the σ printed beside it is the
/// same statistic the gate reads and an arm of this probe is comparable to the
/// other arm of a floor change. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_accepted_point_floor() {
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};

    const SEEDS: [u64; 5] = [SEED, 11, 22, 33, 44];

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    for dir in TWO_TO_SIX {
        let entry = &banked[dir];
        let (neval, niter) = match plan_for(dir) {
            Plan::Long { neval, niter, .. } => (neval, niter),
            _ => panic!("[{dir}] is no longer a long-tier row"),
        };
        eprintln!(
            "-- {dir}: MG {:.6e} +- {:.3e} pb, {neval} x {niter} --",
            entry.sigma_pb, entry.sigma_err_pb,
        );
        let mut runs: Vec<SeedResult> = Vec::new();
        with_integrand(
            dir,
            &entry.process,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            None,
            |integ, _| {
                for seed in SEEDS {
                    let (_, result, spend) = integ.adapt_grids_budget(
                        Budget::Fixed { neval, niter },
                        BlockAllocation::ByAlpha,
                        seed,
                        &StopSignal::default(),
                    );
                    let sigma_pb = result.integral * GEV2_TO_PB;
                    let sigma_err_pb = result.std_dev * GEV2_TO_PB;
                    eprintln!(
                        "  seed {seed:>10}: sigma {sigma_pb:.6e} +- {sigma_err_pb:.3e} pb \
                         | rel {:+.4} | chi2/dof {:8.2}",
                        sigma_pb / entry.sigma_pb - 1.0,
                        Chi2PerDof(result.chi2_per_dof),
                    );
                    eprintln!("    {}", common::floor_coverage_line(&spend));
                    runs.push(SeedResult {
                        seed,
                        sigma_pb,
                        sigma_err_pb,
                    });
                }
            },
        );
        let SeedMean {
            mean,
            err: mean_err,
            spread,
            chi2_per_dof: chi2,
            ..
        } = combine(&runs);
        let sd = spread * (runs.len() as f64).sqrt();
        let points: u64 = neval as u64 * niter as u64;
        eprintln!(
            "  -> 5-seed sigma {mean:.6e} +- {mean_err:.3e} pb (chi2/dof {chi2:.2}) \
             | rel {:+.4} | seed sd/sigma {:.4} | nominal budget {points} points",
            mean / entry.sigma_pb - 1.0,
            sd / mean,
        );
    }
}

/// What one integration point of a `2 -> 6` row costs in this gate's own harness.
///
/// A matrix-element benchmark is not the number a budget is sized from: the gate
/// pays the phase-space map, the cut filter, the per-event scale and — under the
/// per-diagram multichannel — a density summed over every channel, on top of the
/// amplitude. Those rows carry hundreds of diagrams, so the channel sum is a term
/// no `2 -> 2` measurement extrapolates to.
///
/// The figure is per *integrand evaluation actually spent*, not per point of the
/// nominal budget: [`MIN_CHANNEL_NEVAL`] floors every channel's per-iteration
/// allocation, so a hundreds-of-channels row spends `n_channels x 512` points an
/// iteration however small the budget asked. Dividing by the asked-for budget
/// would charge that floor to the integrand and read the multichannel path as
/// nearly two orders more expensive per point than the flat one, which it is not.
/// What the floor does cost is a *minimum* budget, reported here beside the rate.
///
/// Reported per row and per sampler: the one-off build (diagram generation,
/// amplitude compilation, channel construction), the marginal cost of an
/// integration point, and — separately — what the α survey the gate runs before
/// integrating costs on top of the build. The marginal figure is the minimum over
/// rounds, so a co-scheduled process inflates a round rather than the number. Pin
/// `RAYON_NUM_THREADS=1` for a per-core figure. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_2to6_eval_cost() {
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};

    const ROUNDS: usize = 3;
    const COST_NEVAL: usize = 5_000;

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    for dir in TWO_TO_SIX {
        let entry = &banked[dir];
        for (label, n_survey) in [("flat RAMBO ", 0), ("multichannel", MULTICHANNEL_SURVEY)] {
            let clock = Stopwatch::start();
            with_integrand(dir, &entry.process, SEED, n_survey, 0, None, |integ, _| {
                let build_s = clock.seconds();
                let mut best = f64::INFINITY;
                let mut points = 0u64;
                for round in 0..ROUNDS {
                    let timer = Stopwatch::start();
                    let (_, _, spend) = integ.adapt_grids_budget(
                        Budget::Fixed {
                            neval: COST_NEVAL,
                            niter: 1,
                        },
                        BlockAllocation::ByAlpha,
                        SEED + round as u64,
                        &StopSignal::default(),
                    );
                    best = best.min(timer.seconds());
                    points = spend.points;
                }
                eprintln!(
                    "[{dir}] {label}: {:4} channel(s), {:2}-dim | build {build_s:7.1} s | \
                     {:7.1} us/eval | {points} evals for a {COST_NEVAL}-point iteration \
                     (min of {ROUNDS})",
                    integ.channel_count(),
                    integ.vegas_ndim(),
                    best * 1e6 / points as f64,
                );
            });
        }
        let clock = Stopwatch::start();
        with_integrand(
            dir,
            &entry.process,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            None,
            |_, _| {},
        );
        eprintln!(
            "[{dir}] build + α survey ({MULTICHANNEL_SURVEY} x {MULTICHANNEL_ITERS}): {:7.1} s",
            clock.seconds()
        );
    }
}

/// What the mixture density `Σⱼ αⱼgⱼ(p)` costs inside an *accepted* point, measured
/// rather than inferred.
///
/// [`probe_2to6_eval_cost`] reports one number per *drawn* point, and the density
/// is not in most of them: the samplers price the mixture only after the cut and
/// the matrix element, so a rejected point never enters the channel loop. Reading
/// the density's share off that number therefore means subtracting two totals and
/// dividing by an acceptance — three measurements' errors to place one term. This
/// probe times the term directly.
///
/// Per row it draws until `ACCEPTED` points survive the cut and the matrix
/// element, keeping each one's channel, coordinates and momenta, then times over
/// exactly that set:
///
/// - `accepted point` — the whole integrand at an accepted point
///   ([`FixedBeamIntegrand::value_in_channel`], which redraws the same point from
///   the same `u` and repeats the cut, the scale draw, the matrix element and the
///   density);
/// - the channel loop, four ways, over a channel set rebuilt by [`channel_set`]
///   (the same maps the integrand samples through: selection weights scale the sum
///   but not its cost, so the rebuilt mixture's uniform `α` measures the same loop
///   the adapted one runs).
///
/// The four ways are the decomposition. Every channel of the mixture reads the same
/// momenta, and different diagrams route them through the same subsystems, so the
/// loop's subtree momenta and invariants are shareable work and the rest —
/// invariant measures, LIPS factors, the peripheral chain — is not. Turning the
/// [`SubsystemMemo`] off and widening its scope prices exactly that split:
///
/// - `no memo` — [`SubsystemMemo::disabled`], every channel recomputing everything;
/// - `per channel` — the memo reset before each channel, so a channel shares only
///   with itself (the decay tree asks for a subtree's momentum several times over);
/// - `per point` — the memo reset once per configuration: the production sharing;
/// - `mixture` — [`MultiChannel::density`] itself, which adds the `αⱼ` multiply and
///   the per-thread memo lookup to `per point`, and is what production actually
///   runs.
///
/// All are minima over rounds, so a co-scheduled process inflates a round rather
/// than the figure; `RAYON_NUM_THREADS=1` pins it per core. Run with `--ignored
/// --nocapture`.
///
/// Two properties of the sample are worth stating, because neither figure is a
/// production average. The accepted set is collected round-robin over the channels
/// on flat uniforms, so the acceptance printed is the *untrained-grid* one and the
/// channel mix is uniform rather than `α`-weighted. And `value_in_channel` redraws
/// the point from its own `u`, so the accepted-point figure carries the draw.
///
/// Readings (Apple M3 Max, `--profile release-debug`, `--test-threads=1`,
/// `RAYON_NUM_THREADS=1`, macOS background indexing live — the ratio is what
/// survives that, not the absolute microseconds):
///
/// ```text
/// [uux_to_ccx_emmm_qcd0] 579 channels | acceptance 3.60% | accepted point 137.89 us
///     density: no memo 66.24 us (114.4 ns/channel), per channel 57.59, per point 35.95,
///     mixture 35.87 us -- sharing removes 45.8% of the density, 18.0% of the point
/// [bbx_to_ccx_emmm_qcd0] 615 channels | acceptance 4.30% | accepted point 206.62 us
///     density: no memo 70.25 us (114.2 ns/channel), per channel 61.47, per point 37.87,
///     mixture 38.03 us -- sharing removes 45.9% of the density, 13.5% of the point
/// ```
#[test]
#[ignore]
fn probe_2to6_density_decomposition() {
    use rand::Rng;
    use vibegraph::phasespace::{Channel, Combiner, MultiChannel, SubsystemMemo};

    const ROUNDS: usize = 5;
    const ACCEPTED: usize = 200;
    const MAX_DRAWS: usize = 400_000;

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    for dir in TWO_TO_SIX {
        let entry = &banked[dir];
        let (built, _floor) = channel_set(dir, &entry.process);
        let mixture = MultiChannel::uniform(
            built
                .into_iter()
                .map(|c| Box::new(c) as Box<dyn Channel<f64>>)
                .collect(),
        );

        with_integrand(
            dir,
            &entry.process,
            SEED,
            MULTICHANNEL_SURVEY,
            0,
            None,
            |integ, _| {
                let ndim = integ.point_ndim();
                let nch = integ.channel_count();
                let mut rng = ChaCha8Rng::seed_from_u64(SEED);
                let mut kept: Vec<(usize, Vec<f64>, Vec<LorentzVector<f64>>)> = Vec::new();
                let mut drawn = 0usize;
                while kept.len() < ACCEPTED && drawn < MAX_DRAWS {
                    let channel = drawn % nch;
                    let u: Vec<f64> = (0..ndim).map(|_| rng.random::<f64>()).collect();
                    let mut momenta = Vec::new();
                    let v = integ.event_in_channel(channel, &u, &mut momenta);
                    drawn += 1;
                    if v != 0.0 {
                        kept.push((channel, u, momenta));
                    }
                }
                assert!(
                !kept.is_empty(),
                "[{dir}] no point survived the cut in {drawn} draws, so there is nothing to time"
            );

                let channels = Combiner::channels(&mixture);
                let n_out = kept[0].2.len();
                let mut best_total = f64::INFINITY;
                let mut best_none = f64::INFINITY;
                let mut best_per_channel = f64::INFINITY;
                let mut best_per_point = f64::INFINITY;
                let mut best_mixture = f64::INFINITY;
                for _ in 0..ROUNDS {
                    let timer = Stopwatch::start();
                    let mut acc = 0.0;
                    for (channel, u, _) in &kept {
                        acc += integ.value_in_channel(*channel, u);
                    }
                    best_total = best_total.min(timer.seconds());
                    assert!(acc > 0.0, "[{dir}] the kept points carry weight");

                    let mut off = SubsystemMemo::disabled();
                    let timer = Stopwatch::start();
                    let mut acc = 0.0;
                    for (_, _, momenta) in &kept {
                        for ch in channels {
                            acc += ch.density_memo(momenta, &mut off);
                        }
                    }
                    best_none = best_none.min(timer.seconds());
                    assert!(acc > 0.0, "[{dir}] the kept points have a mixture density");

                    let mut memo = SubsystemMemo::new(n_out);
                    let timer = Stopwatch::start();
                    let mut acc = 0.0;
                    for (_, _, momenta) in &kept {
                        for ch in channels {
                            memo.next_point();
                            acc += ch.density_memo(momenta, &mut memo);
                        }
                    }
                    best_per_channel = best_per_channel.min(timer.seconds());
                    assert!(acc > 0.0, "[{dir}] the kept points have a mixture density");

                    let timer = Stopwatch::start();
                    let mut acc = 0.0;
                    for (_, _, momenta) in &kept {
                        memo.next_point();
                        for ch in channels {
                            acc += ch.density_memo(momenta, &mut memo);
                        }
                    }
                    best_per_point = best_per_point.min(timer.seconds());
                    assert!(acc > 0.0, "[{dir}] the kept points have a mixture density");

                    let timer = Stopwatch::start();
                    let mut acc = 0.0;
                    for (_, _, momenta) in &kept {
                        acc += mixture.density(momenta);
                    }
                    best_mixture = best_mixture.min(timer.seconds());
                    assert!(acc > 0.0, "[{dir}] the kept points have a mixture density");
                }

                let n = kept.len() as f64;
                let per_point = |best: f64| best * 1e6 / n;
                let (total_us, none_us) = (per_point(best_total), per_point(best_none));
                let (chan_us, point_us) = (per_point(best_per_channel), per_point(best_per_point));
                let mixture_us = per_point(best_mixture);
                // The accepted point as it stands already carries the memo, so the
                // cost the sharing removed has to be added back to name the
                // denominator it was removed from.
                let unshared_total_us = total_us + (none_us - mixture_us);
                eprintln!(
                    "[{dir}] {nch} channels, {n_out} legs | acceptance {:.3}% ({}/{drawn}) | \
                     min of {ROUNDS}",
                    100.0 * n / drawn as f64,
                    kept.len(),
                );
                eprintln!(
                    "    accepted point {total_us:8.2} us | density: no memo {none_us:8.2} us \
                     ({:6.1} ns/channel), per channel {chan_us:8.2} us, per point \
                     {point_us:8.2} us, mixture {mixture_us:8.2} us",
                    none_us * 1e3 / nch as f64,
                );
                eprintln!(
                    "    sharing removes {:8.2} us = {:5.1}% of the density and {:5.1}% of the \
                     accepted point (denominator {unshared_total_us:.2} us before, \
                     {total_us:.2} us after)",
                    none_us - mixture_us,
                    100.0 * (none_us - mixture_us) / none_us,
                    100.0 * (none_us - mixture_us) / unshared_total_us,
                );
            },
        );
    }
}

/// The budget ladder and seed sweep the `2 -> 6` rows' σ gate is sized from, on
/// both samplers.
///
/// A single seed at a single budget cannot separate an agreement from an
/// estimator still moving: a VEGAS run reports an under-sampled region as a
/// confident value, error bar included, because the region's absence lowers the
/// integral and its quoted error together. What tells
/// the two apart is whether σ moves with the budget and whether the seeds scatter
/// by more than they claim, so the rungs are printed rather than summarised and
/// each carries independent seeds.
///
/// Both samplers are laddered because the choice between them is what this
/// measurement decides. Flat RAMBO draws a 24-dimensional uniform and has no idea
/// where the Z poles or the regulated `γ*` edge are; the per-diagram multichannel
/// maps every one of the hundreds of diagrams but cannot spend less than
/// [`MIN_CHANNEL_NEVAL`] a channel an iteration, which sets its lowest rung. The
/// rungs differ per sampler for that reason: a multichannel budget under the floor
/// is not a rung, it is the floor again.
///
/// # Parameters
///
/// Every parameter is an environment variable; unset, the probe runs both rows,
/// both samplers, the default rungs, five seeds and 8 iterations.
///
/// * `VG_2TO6_ROWS`: comma list of rows, by full name or by `uux` / `bbx`.
/// * `VG_2TO6_SAMPLERS`: comma list from `flat`, `multi`.
/// * `VG_2TO6_RUNGS`: comma list of `neval` applied to every selected sampler,
///   or `flat=a,b;multi=c,d` for per-sampler lists (a sampler left out keeps its
///   default rungs).
/// * `VG_2TO6_SEEDS`: a single integer `N` is a count, giving `SEED` followed by
///   `11 k` for `k = 1..N` (`N = 5` is `SEED, 11, 22, 33, 44`, today's seeds); a
///   value with a comma is a list taken verbatim, so `11,` is the one seed 11.
///   A rung run on one seed records it and prints no summary.
/// * `VG_2TO6_NITER`: iterations per run.
/// * `VG_2TO6_ALLOC`: comma list from `alpha` (`BlockAllocation::ByAlpha`, the
///   default) and `neyman` (`BlockAllocation::Neyman`), the rules the
///   multichannel sampler splits each iteration by; every rung runs under each.
///   The flat sampler is one channel with nothing to split, runs once, and is
///   labelled `single`.
/// * `VG_2TO6_WATCH`: comma list of channel indices whose own term, drawn and
///   accepted points are recorded per seed in the TSV's `watch` column.
/// * `VG_2TO6_ALPHA_FLOOR`: a floor every surveyed selection weight is raised
///   to before the integration, the set renormalised
///   ([`FixedBeamIntegrand::set_alpha_floor`]), or `off` for the survey's
///   weights as they came out; unset, [`DEFAULT_ALPHA_FLOOR`].
/// * `VG_2TO6_OUT`: a TSV appended to, one line per finished seed and flushed,
///   so a killed run keeps what it measured. Columns: `row sampler alloc neval
///   niter seed sigma_pb err_pb wall_s points share_floor_bound watch chi2_per_dof
///   iterations`.
///   `points` is every channel's draws over the run. `share_floor_bound` counts
///   the channels whose α share of the last iteration was at or under their
///   accepted-point floor — under `alpha` the channels that drew the floor, under
///   `neyman` the channels the α split would have left there. `watch` is
///   `j:term_pb:err_pb:drawn:accepted` per watched channel, comma-separated.
///   `chi2_per_dof` is the run-level statistic of the kept iterations' own
///   totals (`-` where undefined). `iterations` is, per iteration in order and
///   `;`-separated, `kept:sigma_pb:err_pb:points:accepted:above_floors:floor_bound:capped`:
///   `kept` is `1` past the warm-up, `sigma_pb ± err_pb` that iteration's own
///   total, `above_floors` the points drawn beyond the channels' floors, and the
///   last two the floor-bound and floor-capped channel counts.
///   Rerunning with the same path appends, and a file whose header differs is
///   refused; remove the file to start over.
///
/// # Output
///
/// Per seed, a progress line. Per rung, a summary: the unweighted mean, the
/// error `max(quoted, spread/√n)`, χ²/dof, and the pull against both the row's
/// MadEvent seed record (read the way the gates read it) and the single-run
/// `sigma_reference.json` value. For each adjacent pair of rungs of one sampler
/// and allocation, the per-seed paired difference: its mean and its standard
/// deviation over the seeds, with the ratio of the two rungs' seed standard
/// deviations, printed as information. The rungs share their seeds, and a
/// channel whose allocation is the floor at both draws the same points at both,
/// so the two rungs of one seed are correlated and the difference of their
/// means is read against the spread of the paired differences, not against the
/// rungs' separate spreads.
///
/// # Running the 20-seed multichannel ladder
///
/// Both rows, the 600k and 1.2M rungs, 20 seeds each, detached (the whole run is
/// many hours; at roughly 900 s a 600k seed and 1800 s a 1.2M seed per row on a
/// loaded 4-core host it is about 30 h there, scale by the host's speed):
///
/// ```text
/// cargo test -p vibegraph-lib --profile release-debug --features extended-validation \
///     --test validate_sigma --no-run
/// VG_2TO6_SAMPLERS=multi VG_2TO6_RUNGS=600000,1200000 VG_2TO6_SEEDS=20 \
///     VG_2TO6_ALLOC=alpha,neyman VG_2TO6_OUT=$PWD/ladder-2to6.tsv \
///     nohup setsid cargo test -p vibegraph-lib --profile release-debug \
///     --features extended-validation --test validate_sigma -- --ignored \
///     --nocapture --exact probe_2to6_budget_ladder > ladder-2to6.log 2>&1 &
/// ```
///
/// `ladder-2to6.tsv` holds the per-seed values and `ladder-2to6.log` the
/// summaries. `pixi run ladder-2to6` runs the same probe and reads the same
/// variables.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_2to6_budget_ladder() {
    use std::io::{BufRead, Write};
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};

    const TSV_HEADER: &str = "row\tsampler\talloc\tneval\tniter\tseed\tsigma_pb\terr_pb\twall_s\t\
                              points\tshare_floor_bound\twatch\tchi2_per_dof\titerations";

    const DEFAULT_NITER: usize = 8;
    const FLAT_RUNGS: [usize; 4] = [100_000, 200_000, 400_000, 800_000];
    // A fourfold range starting at the floor. Both rows' channel sets put
    // `n_channels x MIN_CHANNEL_NEVAL` — 296 448 and 314 880 — under every
    // iteration, so 300 000 is the lowest rung that is a budget rather than the
    // floor restated, and the range runs up from there rather than down to it.
    const MULTI_RUNGS: [usize; 3] = [300_000, 600_000, 1_200_000];

    fn var_list(name: &str) -> Option<Vec<String>> {
        let v = std::env::var(name).ok()?;
        let items: Vec<String> = v
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        (!items.is_empty()).then_some(items)
    }
    fn parse_usize(s: &str, what: &str) -> usize {
        s.replace('_', "")
            .parse()
            .unwrap_or_else(|_| panic!("{what}: `{s}` is not an integer"))
    }

    let rows: Vec<&'static str> = match var_list("VG_2TO6_ROWS") {
        None => TWO_TO_SIX.to_vec(),
        Some(names) => names
            .iter()
            .map(|n| {
                *TWO_TO_SIX
                    .iter()
                    .find(|d| *d == n || d.starts_with(&format!("{n}_to_")))
                    .unwrap_or_else(|| panic!("VG_2TO6_ROWS: `{n}` is not one of {TWO_TO_SIX:?}"))
            })
            .collect(),
    };
    let samplers: Vec<&str> = match var_list("VG_2TO6_SAMPLERS") {
        None => vec!["flat", "multi"],
        Some(names) => names
            .iter()
            .map(|n| match n.as_str() {
                "flat" => "flat",
                "multi" => "multi",
                other => panic!("VG_2TO6_SAMPLERS: `{other}` is not `flat` or `multi`"),
            })
            .collect(),
    };
    let rungs_for = {
        let mut flat = FLAT_RUNGS.to_vec();
        let mut multi = MULTI_RUNGS.to_vec();
        if let Ok(spec) = std::env::var("VG_2TO6_RUNGS") {
            let parse = |s: &str| -> Vec<usize> {
                s.split(',')
                    .filter(|t| !t.trim().is_empty())
                    .map(|t| parse_usize(t.trim(), "VG_2TO6_RUNGS"))
                    .collect()
            };
            if spec.contains('=') {
                for part in spec.split(';').filter(|p| !p.trim().is_empty()) {
                    let (key, list) = part
                        .split_once('=')
                        .unwrap_or_else(|| panic!("VG_2TO6_RUNGS: `{part}` lacks `=`"));
                    match key.trim() {
                        "flat" => flat = parse(list),
                        "multi" => multi = parse(list),
                        other => panic!("VG_2TO6_RUNGS: unknown sampler `{other}`"),
                    }
                }
            } else {
                flat = parse(&spec);
                multi = flat.clone();
            }
        }
        move |sampler: &str| {
            if sampler == "flat" {
                flat.clone()
            } else {
                multi.clone()
            }
        }
    };
    let seeds: Vec<u64> = match var_list("VG_2TO6_SEEDS") {
        None => vec![SEED, 11, 22, 33, 44],
        Some(items)
            if items.len() == 1
                && !std::env::var("VG_2TO6_SEEDS")
                    .unwrap_or_default()
                    .contains(',') =>
        {
            let n = parse_usize(&items[0], "VG_2TO6_SEEDS");
            (0..n as u64)
                .map(|k| if k == 0 { SEED } else { 11 * k })
                .collect()
        }
        Some(items) => items
            .iter()
            .map(|s| {
                s.parse()
                    .unwrap_or_else(|_| panic!("VG_2TO6_SEEDS: `{s}` is not a seed"))
            })
            .collect(),
    };
    assert!(!seeds.is_empty(), "VG_2TO6_SEEDS names no seed");
    let niter = std::env::var("VG_2TO6_NITER")
        .map(|s| parse_usize(&s, "VG_2TO6_NITER"))
        .unwrap_or(DEFAULT_NITER);
    let allocations: Vec<(&str, BlockAllocation)> = match var_list("VG_2TO6_ALLOC") {
        None => vec![("alpha", BlockAllocation::ByAlpha)],
        Some(names) => names
            .iter()
            .map(|n| match n.as_str() {
                "alpha" => ("alpha", BlockAllocation::ByAlpha),
                "neyman" => ("neyman", BlockAllocation::Neyman),
                other => panic!("VG_2TO6_ALLOC: `{other}` is not `alpha` or `neyman`"),
            })
            .collect(),
    };
    let watch: Vec<usize> = var_list("VG_2TO6_WATCH")
        .unwrap_or_default()
        .iter()
        .map(|s| parse_usize(s, "VG_2TO6_WATCH"))
        .collect();
    let alpha_floor: Option<f64> = match std::env::var("VG_2TO6_ALPHA_FLOOR") {
        Ok(s) => parse_alpha_floor(&s).unwrap_or_else(|e| panic!("VG_2TO6_ALPHA_FLOOR: {e}")),
        Err(_) => Some(DEFAULT_ALPHA_FLOOR),
    };
    let mut out = std::env::var("VG_2TO6_OUT").ok().map(|path| {
        let fresh = std::fs::metadata(&path)
            .map(|m| m.len() == 0)
            .unwrap_or(true);
        if !fresh {
            let existing = std::fs::File::open(&path)
                .map(std::io::BufReader::new)
                .and_then(|mut r| {
                    let mut line = String::new();
                    r.read_line(&mut line).map(|_| line)
                })
                .unwrap_or_else(|e| panic!("VG_2TO6_OUT {path}: {e}"));
            assert_eq!(
                existing.trim_end(),
                TSV_HEADER,
                "VG_2TO6_OUT {path} has other columns; remove it or name another file"
            );
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .unwrap_or_else(|e| panic!("VG_2TO6_OUT {path}: {e}"));
        if fresh {
            writeln!(file, "{TSV_HEADER}")
                .and_then(|_| file.flush())
                .expect("TSV header writable");
        }
        file
    });

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    eprintln!(
        "ladder: rows {rows:?}, samplers {samplers:?}, allocations {:?}, {} seeds {seeds:?}, \
         niter {niter}, alpha floor {alpha_floor:?}",
        allocations.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        seeds.len(),
    );
    for dir in rows {
        let entry = &banked[dir];
        eprintln!(
            "── {dir}: single-run MG {:.6e} ± {:.3e} pb ({:+.2}%) ──",
            entry.sigma_pb,
            entry.sigma_err_pb,
            100.0 * entry.sigma_err_pb / entry.sigma_pb,
        );
        let seeded = common::seed_record::reference(&output_dir(), dir);
        for sampler in &samplers {
            let (label, n_survey, n_adapt) = match *sampler {
                "flat" => ("flat RAMBO  ", 0, 0),
                _ => ("multichannel", MULTICHANNEL_SURVEY, MULTICHANNEL_ITERS),
            };
            let rules: Vec<(&str, BlockAllocation)> = if *sampler == "flat" {
                vec![("single", BlockAllocation::ByAlpha)]
            } else {
                allocations.clone()
            };
            for &(alloc, allocation) in &rules {
                let mut previous: Option<(usize, SeedMean, Vec<f64>)> = None;
                for neval in rungs_for(sampler) {
                    let clock = Stopwatch::start();
                    let mut runs: Vec<SeedResult> = Vec::new();
                    for &seed in &seeds {
                        let seed_clock = Stopwatch::start();
                        let (
                            sigma_pb,
                            sigma_err_pb,
                            points,
                            share_floor_bound,
                            watched,
                            chi2,
                            iterations,
                        ) = with_integrand_parts(
                            dir,
                            &entry.process,
                            seed,
                            n_survey,
                            n_adapt,
                            None,
                            alpha_floor,
                            |parts| {
                                let integ = parts.integ;
                                let (per_channel, total, report) = integ.adapt_grids_budget(
                                    Budget::Fixed { neval, niter },
                                    allocation,
                                    seed,
                                    &StopSignal::default(),
                                );
                                let watched: Vec<String> = watch
                                    .iter()
                                    .map(|&j| {
                                        let c = per_channel.get(j).unwrap_or_else(|| {
                                            panic!(
                                                "VG_2TO6_WATCH: channel {j} of {}",
                                                per_channel.len()
                                            )
                                        });
                                        format!(
                                            "{j}:{:.6e}:{:.4e}:{}:{}",
                                            c.result.integral * GEV2_TO_PB,
                                            c.result.std_dev * GEV2_TO_PB,
                                            report.channel_points[j],
                                            report.channel_accepted[j],
                                        )
                                    })
                                    .collect();
                                let iterations: Vec<String> = report
                                    .per_iteration
                                    .iter()
                                    .map(|r| {
                                        let above: usize = if r.channel_floors.is_empty() {
                                            0
                                        } else {
                                            r.channel_points
                                                .iter()
                                                .zip(&r.channel_floors)
                                                .map(|(&n, &f)| n.saturating_sub(f))
                                                .sum()
                                        };
                                        format!(
                                            "{}:{:.6e}:{:.4e}:{}:{}:{above}:{}:{}",
                                            u8::from(r.kept),
                                            r.integral * GEV2_TO_PB,
                                            r.std_dev * GEV2_TO_PB,
                                            r.points,
                                            r.accepted,
                                            r.floor_bound_channels,
                                            r.floor_capped_channels,
                                        )
                                    })
                                    .collect();
                                (
                                    total.integral * GEV2_TO_PB,
                                    total.std_dev * GEV2_TO_PB,
                                    report.points,
                                    report.floor_bound_channels,
                                    watched,
                                    total
                                        .chi2_per_dof
                                        .map_or("-".to_string(), |c| format!("{c:.4}")),
                                    iterations,
                                )
                            },
                        );
                        let wall = seed_clock.seconds();
                        eprintln!(
                            "    {label} {alloc} {neval:>9} x {niter} seed {seed:>10}: \
                             σ {sigma_pb:.6e} ± {sigma_err_pb:.3e} pb | rel vs single run \
                             {:+.2e} | {points} points, {share_floor_bound} share-floor-bound \
                             | {wall:6.0} s",
                            sigma_pb / entry.sigma_pb - 1.0,
                        );
                        if let Some(file) = out.as_mut() {
                            writeln!(
                                file,
                                "{dir}\t{sampler}\t{alloc}\t{neval}\t{niter}\t{seed}\t\
                                 {sigma_pb:.9e}\t{sigma_err_pb:.6e}\t{wall:.1}\t{points}\t\
                                 {share_floor_bound}\t{}\t{chi2}\t{}",
                                watched.join(","),
                                iterations.join(";"),
                            )
                            .and_then(|_| file.flush())
                            .expect("TSV line writable");
                        }
                        runs.push(SeedResult {
                            seed,
                            sigma_pb,
                            sigma_err_pb,
                        });
                    }
                    if runs.len() < 2 {
                        continue;
                    }
                    let read = combine(&runs);
                    let pull_single = read.pull(entry.sigma_pb, entry.sigma_err_pb);
                    let pull_record = match &seeded {
                        Some(r) => format!("{:+.2}", read.pull(r.mean(), r.err())),
                        None => "n/a (no seed record)".to_string(),
                    };
                    let sd = read.spread * (read.n as f64).sqrt();
                    eprintln!(
                        "  {label} {alloc} {neval:>9} x {niter} ({} seeds, {:.0} s): σ = {:.6e} \
                         ± {:.3e} pb (quoted {:.3e}, spread/√n {:.3e}, seed sd {sd:.3e}) \
                         | χ²/dof {:.2} | pull vs seed record {pull_record} | pull vs single \
                         run {pull_single:+.2} | rel vs single run {:+.2e}",
                        read.n,
                        clock.seconds(),
                        read.mean,
                        read.err,
                        read.quoted,
                        read.spread,
                        read.chi2_per_dof,
                        read.mean / entry.sigma_pb - 1.0,
                    );
                    let values: Vec<f64> = runs.iter().map(|r| r.sigma_pb).collect();
                    if let Some((prev_neval, prev, prev_values)) = &previous {
                        let diffs: Vec<f64> =
                            values.iter().zip(prev_values).map(|(b, a)| b - a).collect();
                        let n = diffs.len() as f64;
                        let d_mean = diffs.iter().sum::<f64>() / n;
                        let d_sd = (diffs.iter().map(|d| (d - d_mean).powi(2)).sum::<f64>()
                            / (n - 1.0))
                            .sqrt();
                        let prev_sd = prev.spread * (prev.n as f64).sqrt();
                        eprintln!(
                            "    {label} {alloc} {prev_neval} -> {neval}: paired Δ over {} seeds \
                             {d_mean:+.3e} pb ({:+.2e} rel), sd of Δ {d_sd:.3e} pb, Δ/(sd/√n) \
                             {:+.2} | seed sd {prev_sd:.3e} -> {sd:.3e}, ratio {:.3} \
                             (information)",
                            diffs.len(),
                            d_mean / prev.mean,
                            d_mean / (d_sd / n.sqrt()),
                            sd / prev_sd,
                        );
                    }
                    previous = Some((neval, read, values));
                }
            }
        }
    }
}

/// What the α-survey budget buys on a wide split: the converged selection
/// weights, and the cross section they drive, as a function of `n_survey`.
///
/// The survey costs `n_survey × n_iter` points, each pricing a density in every
/// channel, so its budget is capped rather than tracking the integration's. A cap
/// is only sound if the α it produces has stopped moving by the time it binds:
/// α decides every iteration's channel split, and a split resolved on too few
/// points starves the channels whose `Wⱼ` would have raised them. The rungs
/// therefore run from below the cap to sixteen times above it, and each is read
/// two ways — the converged α vector against the highest rung's, and the five-seed
/// σ the αs of that rung drive, on the plan budget the row is measured at.
///
/// Five seeds because one cannot tell a shifted mean from a re-rolled draw. The
/// spread that matters is the seed-to-seed one at fixed `n_survey`: an α
/// difference between rungs is only a finding if it exceeds it.
///
/// `scaled_rel` is reported per seed beside the quoted error: the stopping test's
/// per-channel consistency inflation of `Δσ/σ`, whose ratio to the realized
/// seed spread is what says whether that inflation is calibrated. Run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_alpha_survey_budget() {
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};

    const SURVEYS: [usize; 4] = [10_000, 40_000, 160_000, 640_000];
    const SEEDS: [u64; 5] = [SEED, 11, 22, 33, 44];
    const SURVEY_ITERS: usize = 6;

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    for dir in TWO_TO_SIX {
        let entry = &banked[dir];
        let (neval, niter) = match plan_for(dir) {
            Plan::Long { neval, niter, .. } => (neval, niter),
            _ => panic!("[{dir}] is not a long-tier row"),
        };
        eprintln!(
            "── {dir}: MG {:.6e} ± {:.3e} pb, driven at {neval} × {niter} ──",
            entry.sigma_pb, entry.sigma_err_pb,
        );
        let mut converged: Vec<(usize, Vec<f64>)> = Vec::new();
        for n_survey in SURVEYS {
            let clock = Stopwatch::start();
            let alphas = with_integrand(
                dir,
                &entry.process,
                SEED,
                n_survey,
                SURVEY_ITERS,
                None,
                |integ, adaptation| {
                    let steps: Vec<String> = adaptation
                        .trajectory
                        .windows(2)
                        .map(|w| format!("{:.2e}", l1_distance(&w[0], &w[1])))
                        .collect();
                    eprintln!(
                        "  n_survey {n_survey:>7} ({:.0} s): α steps (L1) {}",
                        clock.seconds(),
                        steps.join(" "),
                    );
                    let mut runs: Vec<SeedResult> = Vec::new();
                    for seed in SEEDS {
                        let (_, result, spend) = integ.adapt_grids_budget(
                            Budget::Fixed { neval, niter },
                            BlockAllocation::ByAlpha,
                            seed,
                            &StopSignal::default(),
                        );
                        let sigma_pb = result.integral * GEV2_TO_PB;
                        let sigma_err_pb = result.std_dev * GEV2_TO_PB;
                        eprintln!(
                            "      seed {seed:>10}: σ {sigma_pb:.6e} ± {sigma_err_pb:.3e} \
                             | rel {:+.4} | χ²/dof {:7.2} | achieved_rel {:.5} \
                             | scaled_rel {:.5} (×{:.1})",
                            sigma_pb / entry.sigma_pb - 1.0,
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
                        chi2_per_dof: chi2,
                        ..
                    } = combine(&runs);
                    let lo = runs.iter().map(|r| r.sigma_pb).fold(f64::MAX, f64::min);
                    let hi = runs.iter().map(|r| r.sigma_pb).fold(f64::MIN, f64::max);
                    let sd = (runs
                        .iter()
                        .map(|r| (r.sigma_pb - mean).powi(2))
                        .sum::<f64>()
                        / (runs.len() - 1) as f64)
                        .sqrt();
                    eprintln!(
                        "    → 5-seed σ {mean:.6e} ± {mean_err:.3e} (χ²/dof {chi2:.2}) \
                         | rel {:+.4} | seed sd/σ {:.4} | full spread {:.4}",
                        mean / entry.sigma_pb - 1.0,
                        sd / mean,
                        (hi - lo) / mean,
                    );
                    adaptation.trajectory.last().cloned().unwrap_or_default()
                },
            );
            converged.push((n_survey, alphas));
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
/// distance is the whole mixture's, `max αⱼ ratio` is the worst *relative* move
/// over the channels that carry weight — a channel at `10⁻³` moving by half is
/// invisible in L1 — and the leading-channel share says whether the mixture's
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

/// Whether a difference between two survey budgets is a difference at all: the
/// same rung surveyed from independent survey seeds.
///
/// [`probe_alpha_survey_budget`] varies `n_survey` at one survey seed, which
/// cannot separate "this budget converges somewhere else" from "this budget's α
/// is one draw of a noisy quantity". The converged α *is* a random variable —
/// the survey estimates every `Wⱼ` from a finite sample — so the budget
/// comparison is only readable against the spread of α at fixed budget. Two
/// rungs, three survey seeds each, and five integration seeds under every one of
/// them: pairwise `L1` inside a rung is the noise floor the between-rung `L1`
/// has to clear, and the σ block says whether a rung's estimator quality
/// reproduces.
///
/// One row, because the question is about the estimator and this is the
/// expensive half of the measurement. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_alpha_survey_seed_sensitivity() {
    use vibegraph::budget::{BlockAllocation, Budget, StopSignal};

    const SURVEY_SEEDS: [u64; 3] = [SEED, 11, 22];
    const RUNGS: [usize; 2] = [40_000, 640_000];
    const SEEDS: [u64; 5] = [SEED, 11, 22, 33, 44];
    const SURVEY_ITERS: usize = 6;

    let dir = TWO_TO_SIX[0];
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");
    let entry = &banked[dir];
    let (neval, niter) = match plan_for(dir) {
        Plan::Long { neval, niter, .. } => (neval, niter),
        _ => panic!("[{dir}] is not a long-tier row"),
    };
    eprintln!(
        "── {dir}: MG {:.6e} ± {:.3e} pb, driven at {neval} × {niter} ──",
        entry.sigma_pb, entry.sigma_err_pb,
    );

    for n_survey in RUNGS {
        let mut per_seed: Vec<(u64, Vec<f64>)> = Vec::new();
        for survey_seed in SURVEY_SEEDS {
            let alphas = with_integrand(
                dir,
                &entry.process,
                survey_seed,
                n_survey,
                SURVEY_ITERS,
                None,
                |integ, adaptation| {
                    let mut runs: Vec<SeedResult> = Vec::new();
                    for seed in SEEDS {
                        let (_, result, spend) = integ.adapt_grids_budget(
                            Budget::Fixed { neval, niter },
                            BlockAllocation::ByAlpha,
                            seed,
                            &StopSignal::default(),
                        );
                        runs.push(SeedResult {
                            seed,
                            sigma_pb: result.integral * GEV2_TO_PB,
                            sigma_err_pb: result.std_dev * GEV2_TO_PB,
                        });
                        eprintln!(
                            "        [n_survey {n_survey}, survey seed {survey_seed}] \
                             seed {seed:>10}: rel {:+.4} | achieved_rel {:.5} \
                             | scaled_rel {:.5}",
                            runs.last().expect("just pushed").sigma_pb / entry.sigma_pb - 1.0,
                            spend.achieved_rel,
                            spend.scaled_rel,
                        );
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
                        "  n_survey {n_survey:>7}, survey seed {survey_seed:>10}: \
                         5-seed σ {mean:.6e} ± {mean_err:.3e} (χ²/dof {chi2:.2}) \
                         | rel {:+.4} | seed sd/σ {:.4}",
                        mean / entry.sigma_pb - 1.0,
                        sd / mean,
                    );
                    adaptation.trajectory.last().cloned().unwrap_or_default()
                },
            );
            per_seed.push((survey_seed, alphas));
        }
        for i in 0..per_seed.len() {
            for j in i + 1..per_seed.len() {
                eprintln!(
                    "  n_survey {n_survey:>7}: α(seed {}) vs α(seed {}): L1 {:.4e}",
                    per_seed[i].0,
                    per_seed[j].0,
                    l1_distance(&per_seed[i].1, &per_seed[j].1),
                );
            }
        }
    }
}

/// What an unweighted-event run of a `2 -> 6` row would cost, priced from its own
/// measured acceptance rather than from another row's.
///
/// The `samples` gate's cost is not its integration: it is the accept/reject
/// pass, which spends `1/efficiency` integrand evaluations per event kept. That
/// ratio is a property of how well the channel maxima bound the weight on *this*
/// integrand, so it is measured here — with the production `MaxRule`, whose
/// truncation is what sets the acceptance — and the full run's wall time
/// extrapolated from it rather than assumed from a `2 -> 2` row's efficiency.
/// The pass is the shipped one, blocks of trials on the worker pool with each
/// accepted point's momenta and labels built where it was accepted, so the
/// time is at this host's thread count.
///
/// Reported against the two thresholds a decision needs: the trials per event the
/// `samples` gate allows before it calls a seed short, and the wall time of its
/// three seeds at 20 000 events each. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_2to6_sample_cost() {
    use vibegraph::unweight::blocks::BlockedPass;
    use vibegraph::unweight::{AcceptedPoint, Unweighter};

    /// Events generated to measure the acceptance, well short of a real sample.
    const TRIAL_EVENTS: usize = 2_000;
    /// What the `samples` gate asks of each generation seed, and over how many.
    const GATE_EVENTS: usize = 20_000;
    const GATE_SEEDS: usize = 3;
    /// The trial budget per event that gate allows before calling a seed short.
    const GATE_MAX_TRIALS_PER_EVENT: usize = 400;
    const SCAN_SEED: u64 = 0x5CA7_0FF0;

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    for dir in TWO_TO_SIX {
        let entry = &banked[dir];
        let (neval, niter) = match plan_for(dir) {
            Plan::Gate { neval, niter, .. }
            | Plan::Long { neval, niter, .. }
            | Plan::Info { neval, niter, .. } => (neval, niter),
            Plan::Skip(_) => continue,
        };
        with_integrand(
            dir,
            &entry.process,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            None,
            |integ, _| {
                let grids = Stopwatch::start();
                let (channels, _) = integ.adapt_grids(neval, niter, SEED);
                let grids_s = grids.seconds();

                let scan = Stopwatch::start();
                let uw = Unweighter::scan(
                    integ,
                    channels.iter().map(|c| (&c.grid, c.neval)),
                    SCAN_SEED,
                );
                let scan_s = scan.seconds();

                let prepare = |point: &AcceptedPoint, u| {
                    let mut momenta = Vec::new();
                    integ.event_in_channel(point.channel, &point.u, &mut momenta);
                    integ
                        .select_event(&momenta, point.channel, &point.u, u)
                        .is_some()
                };
                let gen = Stopwatch::start();
                let mut pass = BlockedPass::new(
                    uw,
                    0x5A_4D_0001,
                    (GATE_MAX_TRIALS_PER_EVENT * TRIAL_EVENTS) as u64,
                );
                let mut kept = 0usize;
                while kept < TRIAL_EVENTS {
                    pass.next(integ, &prepare)
                        .expect("the pass accepts within the gate's budget");
                    kept += 1;
                }
                let gen_s = gen.seconds();
                let stats = pass.stats();
                let trials_per_event = stats.trials as f64 / kept as f64;
                let per_seed_s = gen_s / kept as f64 * GATE_EVENTS as f64;

                eprintln!(
                    "[{dir}] grids {neval}x{niter} {grids_s:6.1} s | w_max scan {scan_s:6.1} s \
                     | acceptance {:.3e} ({trials_per_event:.0} trials/event, \
                     {:.1}% of the {GATE_MAX_TRIALS_PER_EVENT}-trial budget) | \
                     {TRIAL_EVENTS} events in {gen_s:.1} s on {} threads, so \
                     {GATE_SEEDS} x {GATE_EVENTS} events would take {:.0} s of \
                     accept/reject on top of {:.0} s of grids and scan",
                    stats.efficiency(),
                    100.0 * trials_per_event / GATE_MAX_TRIALS_PER_EVENT as f64,
                    rayon::current_num_threads(),
                    per_seed_s * GATE_SEEDS as f64,
                    grids_s + scan_s,
                );
            },
        );
    }
}

/// What the per-event scale costs, against the matrix element it sits in front of.
///
/// The scale prescription runs on every phase-space point the cuts admit, inside
/// the VEGAS loop, so "negligible" is a measurement rather than a design claim. The
/// same integrand is timed with and without the wiring installed, over one fixed
/// set of uniforms, so the difference is the marshalling, the cluster scale, the
/// `alpha_s` solve and the constant-pool move together. Run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_scale_cost() {
    use std::time::Instant;
    for (dir, process) in [
        ("gg_to_gg", "g g > g g"),
        ("gg_to_ttx", "g g > t t~"),
        ("uux_to_uux", "u u~ > u u~"),
    ] {
        let card_path = output_dir().join(dir).join("Cards/run_card.dat");
        let run_card = RunCard::parse_file(&card_path).expect("run card parses");
        let model = common::sm_model();
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &param_card(dir)).unwrap();
        let sets = common::generate(process);
        let evals = compile_subprocesses(&sets, &model, &evaluated).expect("compile");
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let legs = process_external_legs(rep, &model, &evaluated);
        let beams = FixedBeams::from_run_card(&run_card, &legs);
        let cuts = Cuts::compile(&run_card, &legs).expect("compile cuts");
        let final_masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &model, &evaluated);

        let build = || {
            let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
            FixedBeamIntegrand::new(amps, &cuts, beams, final_masses.clone(), avg)
        };
        let plain = build();
        let mut scaled = build();
        scaled
            .use_running_coupling(&subprocess_diagrams(&sets), &model, &evaluated, &run_card)
            .expect("scale prescription compiles");

        // The scale-aware integrand consumes trailing uniforms the fixed-coupling
        // one does not, so the shared point set is drawn at the wider of the two
        // dimensions and each side reads the prefix it declares. Both then walk
        // the same phase-space coordinates, which is what makes the difference
        // the scale prescription and nothing else.
        let mut rng = ChaCha8Rng::seed_from_u64(SEED);
        let ndim = plain.vegas_ndim().max(scaled.vegas_ndim());
        let points: Vec<Vec<f64>> = (0..20_000)
            .map(|_| {
                (0..ndim)
                    .map(|_| rand::Rng::random::<f64>(&mut rng))
                    .collect()
            })
            .collect();

        let time = |integ: &FixedBeamIntegrand| {
            let n = integ.vegas_ndim();
            let start = Instant::now();
            let mut acc = 0.0;
            for u in &points {
                acc += integ.value(&u[..n]);
            }
            std::hint::black_box(acc);
            start.elapsed().as_secs_f64() / points.len() as f64 * 1e9
        };
        // One warm pass each so neither timing pays for a cold cache.
        time(&plain);
        time(&scaled);
        let ns_plain = time(&plain);
        let ns_scaled = time(&scaled);
        eprintln!(
            "[{dir}] {ns_plain:8.1} ns/point fixed coupling | {ns_scaled:8.1} ns/point at the \
             run card's scale | scale + rescale {:+.1} ns ({:+.2}%)",
            ns_scaled - ns_plain,
            (ns_scaled / ns_plain - 1.0) * 100.0,
        );
    }
}

/// What the per-point configuration draw costs on a live-draw partonic row.
///
/// The two integrands differ in the run card's `sde_strategy` and in nothing
/// else, so the same process, cuts, kT clustering and running coupling stand on
/// both sides and the gap between them is one `eval_amp2` and one `set_alpha_s`
/// per point — the draw itself. A dynamical-against-fixed comparison would carry
/// the clustering and the coupling move as well, which is a different question.
///
/// A point the cuts reject returns before the draw, so the cost is charged on
/// the surviving fraction and the percentage is against the same points' total —
/// what an integration budget is actually spent on. Run with
/// `--ignored --nocapture` on an otherwise idle machine.
#[test]
#[ignore]
fn probe_scale_draw_cost() {
    use std::time::Instant;
    const POINTS: usize = 20_000;
    for (dir, process) in [
        ("gu_to_epemu", "g u > e+ e- u"),
        ("gux_to_epemux", "g u~ > e+ e- u~"),
    ] {
        let text = std::fs::read_to_string(output_dir().join(dir).join("Cards/run_card.dat"))
            .expect("run card readable");
        let live = RunCard::parse(&text).expect("banked run card parses");
        // `sde_strategy = 2` discards the squared amplitude as the enhancement
        // weight, which is the one condition the draw needs.
        let patched: String = text
            .lines()
            .map(|l| {
                if l.contains("= sde_strategy") {
                    "  2 = sde_strategy\n".to_string()
                } else {
                    format!("{l}\n")
                }
            })
            .collect();
        let off = RunCard::parse(&patched).expect("patched run card parses");

        let model = common::sm_model();
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &param_card(dir)).unwrap();
        let sets = common::generate(process);
        let evals = compile_subprocesses(&sets, &model, &evaluated).expect("compile");
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let legs = process_external_legs(rep, &model, &evaluated);
        let beams = FixedBeams::from_run_card(&live, &legs);
        let cuts = Cuts::compile(&live, &legs).expect("compile cuts");
        let final_masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &model, &evaluated);
        let diagrams: Vec<_> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();

        let build = |rc: &RunCard| {
            let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
            let mut integ = FixedBeamIntegrand::new(amps, &cuts, beams, final_masses.clone(), avg);
            integ
                .use_running_coupling(&subprocess_diagrams(&sets), &model, &evaluated, rc)
                .expect("scale prescription compiles");
            integ.use_multichannel(
                &diagrams,
                &evaluated,
                MULTICHANNEL_SURVEY,
                MULTICHANNEL_ITERS,
                SEED,
            );
            integ
        };
        let with_draw = build(&live);
        let without_draw = build(&off);
        assert_eq!(
            (with_draw.scale_draw_ndim(), without_draw.scale_draw_ndim()),
            (1, 0),
            "[{dir}] the two integrands must differ in the configuration draw and only there"
        );

        let mut rng = ChaCha8Rng::seed_from_u64(SEED);
        let points: Vec<Vec<f64>> = (0..POINTS)
            .map(|_| {
                (0..with_draw.vegas_ndim())
                    .map(|_| rand::Rng::random::<f64>(&mut rng))
                    .collect()
            })
            .collect();

        let time = |integ: &FixedBeamIntegrand| {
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
            "[{dir}] {ns_off:8.1} ns/point without the configuration draw | {ns_on:8.1} ns/point \
             with it | draw {:+.1} ns ({:+.2}% of the per-point budget) over {POINTS} points",
            ns_on - ns_off,
            (1.0 - ns_off / ns_on) * 100.0,
        );
    }
}

/// What a point's repeated read-outs cost, once its currents are already in the
/// arenas.
///
/// A live-draw row reads one phase-space point several times over: `AMP2` for the
/// configuration draw, `|M|²` for the weight, and — on an accepted point — the three
/// event diagonals. Every read-out that runs at the same constant pools as the fill
/// before it is a read-out of arenas that already hold the answer, so what this probe
/// prices is the arena reuse, not the draw.
///
/// Both rows carry a strong coupling, so the per-event scale rewrites their pools
/// between the draw and the matrix element and the draw's own pass stands alone; what
/// is shared is the event labelling, whose three diagonals are read at the coupling the
/// matrix element was taken at. Run with `--ignored --nocapture` on an otherwise idle
/// machine.
#[test]
#[ignore]
fn probe_event_readout_cost() {
    use std::time::Instant;
    const POINTS: usize = 20_000;
    for (dir, process) in [
        ("gu_to_epemu", "g u > e+ e- u"),
        ("gux_to_epemux", "g u~ > e+ e- u~"),
    ] {
        let text = std::fs::read_to_string(output_dir().join(dir).join("Cards/run_card.dat"))
            .expect("run card readable");
        let live = RunCard::parse(&text).expect("banked run card parses");
        let model = common::sm_model();
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &param_card(dir)).unwrap();
        let sets = common::generate(process);
        let evals = compile_subprocesses(&sets, &model, &evaluated).expect("compile");
        let bounds: Vec<_> = evals
            .iter()
            .map(|e| BoundAmplitude::<f64>::bind(e, &evaluated))
            .collect();
        let rep = &evals[0];
        let legs = process_external_legs(rep, &model, &evaluated);
        let beams = FixedBeams::from_run_card(&live, &legs);
        let cuts = Cuts::compile(&live, &legs).expect("compile cuts");
        let final_masses: Vec<f64> = rep.external_particles()[rep.n_in()..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let avg = initial_spin_color_average(rep, &model, &evaluated);
        let diagrams: Vec<_> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let amps: Vec<&BoundAmplitude<f64>> = bounds.iter().collect();
        let mut integ = FixedBeamIntegrand::new(amps, &cuts, beams, final_masses.clone(), avg);
        integ
            .use_running_coupling(&subprocess_diagrams(&sets), &model, &evaluated, &live)
            .expect("scale prescription compiles");
        integ.use_multichannel(
            &diagrams,
            &evaluated,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            SEED,
        );
        assert_eq!(
            integ.scale_draw_ndim(),
            1,
            "[{dir}] the probe rows must draw their configuration"
        );

        // Points that carry weight, each with the channel it is read in — the only
        // ones an event loop ever reads a second time.
        let mut rng = ChaCha8Rng::seed_from_u64(SEED);
        let n_ch = integ.channel_count();
        let mut kept: Vec<(usize, Vec<f64>)> = Vec::with_capacity(POINTS);
        while kept.len() < POINTS {
            let ch = kept.len() % n_ch;
            let u: Vec<f64> = (0..integ.point_ndim())
                .map(|_| rand::Rng::random::<f64>(&mut rng))
                .collect();
            if integ.value_in_channel(ch, &u) != 0.0 {
                kept.push((ch, u));
            }
        }

        let mut momenta = Vec::new();
        let replay = |momenta: &mut Vec<_>| {
            let start = Instant::now();
            let mut acc = 0.0;
            for (ch, u) in &kept {
                acc += integ.event_in_channel(*ch, u, momenta);
            }
            std::hint::black_box(acc);
            start.elapsed().as_secs_f64() / kept.len() as f64 * 1e9
        };
        let labelled = |momenta: &mut Vec<_>| {
            let start = Instant::now();
            let mut acc = 0usize;
            for (ch, u) in &kept {
                acc += (integ.event_in_channel(*ch, u, momenta) != 0.0) as usize;
                acc += integ
                    .select_event(momenta, *ch, u, [0.1, 0.3, 0.5, 0.7])
                    .map_or(0, |s| s.subprocess + 1);
            }
            std::hint::black_box(acc);
            start.elapsed().as_secs_f64() / kept.len() as f64 * 1e9
        };
        replay(&mut momenta);
        labelled(&mut momenta);
        let ns_replay = replay(&mut momenta);
        let ns_labelled = labelled(&mut momenta);
        eprintln!(
            "[{dir}] {ns_replay:8.1} ns/event replay | {ns_labelled:8.1} ns/event replay + \
             labels | labels {:+.1} ns over {POINTS} accepted points",
            ns_labelled - ns_replay,
        );
    }
}

/// Seed-stability sweep and budget ladder for the four `ℓ⁺ℓ⁻ j` partonic rows —
/// the evidence two of them are enforced on and two are not.
///
/// These are the first gated rows whose renormalisation and factorisation scales
/// are recomputed per event by the kT clustering, so the integrand is no longer a
/// smooth function of a fixed coupling: `αs(μR(p))` varies over the phase space
/// the sampler adapts to. A seed sweep alone cannot say whether the residual is
/// sampling — a bias that survives the budget is a defect — so both axes are
/// reported here, the gate's five seeds at the gate budget and the same five at
/// four times it, each rung read under the seed policy against the MadEvent
/// reference the gate reads ([`BankedSigma::madevent_reference`]) and timed, so
/// the rung's cost is printed beside its margin. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_llj_parton_seed_stability() {
    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    for dir in LLJ_PARTON_ROWS {
        // The budget the gate itself integrates at, so the `1x` rung is the row's
        // own cell and the `4x` rung is what says whether it is converged.
        let (neval, niter) = match plan_for(dir) {
            Plan::Gate { neval, niter, .. }
            | Plan::Long { neval, niter, .. }
            | Plan::Info { neval, niter, .. } => (neval, niter),
            Plan::Skip(_) => continue,
        };
        let (e, source) = banked[dir].madevent_reference(dir);
        let e = &e;
        eprintln!(
            "── {dir} (MG {:.6e} ± {:.2e}, {:.3}%; {}) at {neval}x{niter} ──",
            e.sigma_pb,
            e.sigma_err_pb,
            100.0 * e.sigma_err_pb / e.sigma_pb,
            source
                .as_deref()
                .unwrap_or("MadEvent side: the single run of sigma_reference.json"),
        );
        for budget in [1usize, 4] {
            let clock = Stopwatch::start();
            let mut runs = Vec::new();
            for seed in HEADROOM_SEEDS {
                let (s, err, chi2) = integrate(dir, &e.process, neval * budget, niter, seed);
                let (pull, rel) = compare(s, err, e);
                eprintln!(
                    "  {:>7} seed {seed:>10}: vg {s:.6e} ± {err:.3e} | pull {pull:+8.2} | \
                     rel {rel:+.3e} | chi2/dof {chi2:.2}",
                    format!("{}x", budget),
                );
                runs.push((s, err));
            }
            let read = combine(&runs);
            let worst = runs
                .iter()
                .map(|(s, _)| (s / e.sigma_pb - 1.0).abs())
                .fold(0.0f64, f64::max);
            eprintln!(
                "  {budget}x: mean rel {:+.3e} | mean pull {:+.2} | chi2/dof {:.2} | \
                 worst |rel| {worst:.3e} | {:.1} s for {} seeds",
                read.mean / e.sigma_pb - 1.0,
                read.pull(e.sigma_pb, e.sigma_err_pb),
                read.chi2_per_dof,
                clock.seconds(),
                read.n,
            );
        }
    }
}

/// The four `ℓ⁺ℓ⁻ j` partonic rows, the ones whose scales the kT clustering
/// recomputes on every point.
const LLJ_PARTON_ROWS: [&str; 4] = [
    "uux_to_epemg",
    "ddx_to_epemg",
    "gu_to_epemu",
    "gux_to_epemux",
];

/// A fixed-density estimate of the two `q q̄ → e⁺e⁻ g` cross sections, against
/// MadEvent's two readings of the same seeds and against this crate's gate.
///
/// MadEvent combines its VEGAS iterations by `mean²/variance`, which reads low
/// where an iteration under-samples a peak; its seed records also carry the
/// equal-weight mean of the same iterations. Both MadEvent readings and this
/// crate's gate come from adaptive samplers. This estimate does not adapt: each
/// point is drawn from a density fixed before the first one, and the estimate is
/// the plain mean of `f/p`, whose error is the sample error and nothing else.
///
/// Two densities, so a defect of either map shows as a disagreement:
///
/// * **analytic**: the three-body phase space as `s → Q g`, `Q → e⁺e⁻`. `Q²` is
///   drawn from a mixture of a Z Breit–Wigner, `1/Q²` (the photon) and
///   `1/(s − Q²)` (the soft gluon); the gluon's polar angle from a mixture of a
///   flat density and `1/(1 + ε − cos²θ)` (the beam-collinear gluon); the lepton
///   pair isotropically in the `Q` rest frame. None of it is this crate's
///   phase-space code. The density covers every point the cuts admit: the gluon's
///   `pT > ptj` bounds `s − Q² ≥ 2√s·ptj`, and `ptl` with `drll` bound
///   `m(ℓℓ)² ≥ 2·ptl²·(ΔR²/2 − ΔR⁴/24) ≈ 15.8 GeV²`, above the density's `Q²`
///   floor; both bounds are also checked on flat-RAMBO points that pass the cuts.
/// * **frozen multichannel**: the production per-diagram mixture, its `α` adapted
///   once on the gate seed's survey and then held, evaluated at uniform points
///   with no VEGAS grid.
///
/// The integrand is this crate's: the matrix element at the strong coupling of
/// each point's own clustered scale (the configuration drawn as the integrand
/// draws it), the run card's cuts, flux and spin-colour average. Before any
/// estimate, the analytic density's integrand is checked against
/// [`FixedBeamIntegrand::event_in_channel`] on flat-RAMBO points: every value to
/// `1e-12` relative after the massless three-body volume `s/(256π³)`, and the
/// same cut verdict on every point.
///
/// What it cannot see: anything shared with the gate's integrand — the matrix
/// element, the cut filter, the scale prescription (each gated elsewhere). It
/// tests the integration on both sides and nothing else.
///
/// Configured by `VG_FIXED_DENSITY_SEEDS` (default 10), `VG_FIXED_DENSITY_POINTS`
/// per seed and density (default 4 000 000) and `VG_FIXED_DENSITY_ROWS`
/// (comma-separated, default both rows); the seeds run in parallel on rayon's
/// pool (`RAYON_NUM_THREADS`). Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_fixed_density_llj_annihilation() {
    use common::seed_record::Estimator;
    use rand::Rng;
    use rayon::prelude::*;
    use vibegraph::helas::eval::ScaleAwareAmplitude;

    let env_usize = |key: &str, default: usize| {
        std::env::var(key)
            .ok()
            .map(|v| v.replace('_', "").parse::<usize>().expect(key))
            .unwrap_or(default)
    };
    let n_seeds = env_usize("VG_FIXED_DENSITY_SEEDS", 10);
    let n_points = env_usize("VG_FIXED_DENSITY_POINTS", 4_000_000);
    let rows: Vec<String> = std::env::var("VG_FIXED_DENSITY_ROWS")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_else(|_| vec!["uux_to_epemg".into(), "ddx_to_epemg".into()]);
    let seeds: Vec<u64> = (1..=n_seeds as u64).map(|i| 0xF1DE_0000 + i).collect();

    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();

    for dir in &rows {
        let dir = dir.as_str();
        let process = banked[dir].process.clone();
        let card = RunCard::parse_file(&output_dir().join(dir).join("Cards/run_card.dat")).unwrap();
        let density = AnnihilationDensity::new(
            card.ebeam1 + card.ebeam2,
            card.float("ptj"),
            card.float("ptl"),
            card.float("drll"),
        );
        eprintln!(
            "── {dir}: {process}, √s {} GeV, Q² in [{:.3}, {:.1}] GeV², {n_seeds} seeds × \
             {n_points} points per density ──",
            density.sqrt_s, density.q2_lo, density.q2_hi
        );

        let (analytic, flat_check) =
            with_integrand_parts(dir, &process, SEED, 0, 0, None, None, |p| {
                assert_eq!(p.evals.len(), 1, "[{dir}] one subprocess");
                // The analytic density writes its legs as (e+, e-, g).
                let rep = &p.evals[0];
                let final_pdg: Vec<i64> = rep.external_particles()[rep.n_in()..]
                    .iter()
                    .map(|&id| p.model.particle(id).pdg_code)
                    .collect();
                assert_eq!(
                    final_pdg,
                    [-11, 11, 21],
                    "[{dir}] outgoing legs (e+, e-, g)"
                );
                let integ = p.integ;
                let n_final = integ.final_masses().len();
                assert_eq!(n_final, 3, "[{dir}] a 2 → 3 row");
                assert!(
                    integ.final_masses().iter().all(|&m| m == 0.0),
                    "[{dir}] massless final state"
                );
                let alpha_s = integ
                    .alpha_s_source()
                    .unwrap_or_else(|| panic!("[{dir}] a per-event coupling"));
                let s = density.s;
                let prefactor = p.spin_color_avg / (2.0 * s);
                let point_ndim = integ.point_ndim();
                let scale_draw = integ.scale_draw_ndim();

                // The analytic density's integrand without its phase-space weight, in
                // GeV⁻² per unit dΦ₃: zero outside the cuts.
                let value = |amp: &mut ScaleAwareAmplitude<f64>,
                             scratch: &mut _,
                             momenta: &[LorentzVector<f64>],
                             u: &[f64]|
                 -> f64 {
                    let mut ext = integ.incoming().to_vec();
                    ext.extend_from_slice(momenta);
                    if !p.cuts.pass(&ext) {
                        return 0.0;
                    }
                    let scales = integ
                        .event_scales_at(momenta, 0, u)
                        .expect("a per-event prescription")
                        .expect("a scale at a point that passes the cuts");
                    amp.set_alpha_s(alpha_s.eval(scales.mu_r));
                    prefactor * amp.eval_m2(&ext, scratch)
                };

                // The hand-assembled integrand against the crate's own, on flat RAMBO,
                // where the map's weight is the constant massless volume.
                let volume = s / (256.0 * std::f64::consts::PI.powi(3));
                let mut amp = ScaleAwareAmplitude::<f64>::new(&p.evals[0], p.evaluated);
                let mut scratch = amp.scratch_space();
                let mut rng = ChaCha8Rng::seed_from_u64(0xF1DE_C0DE);
                let mut momenta = Vec::new();
                let (mut checked, mut passed, mut worst) = (0usize, 0usize, 0.0f64);
                let (mut q2_min, mut q2_max) = (f64::INFINITY, 0.0f64);
                for _ in 0..200_000 {
                    let u: Vec<f64> = (0..point_ndim).map(|_| rng.random::<f64>()).collect();
                    let theirs = integ.event_in_channel(0, &u, &mut momenta);
                    let ours = value(&mut amp, &mut scratch, &momenta, &u) * volume;
                    checked += 1;
                    assert_eq!(
                        theirs == 0.0,
                        ours == 0.0,
                        "[{dir}] cut verdicts differ at {momenta:?}: {theirs} against {ours}"
                    );
                    if ours != 0.0 {
                        passed += 1;
                        worst = worst.max((ours / theirs - 1.0).abs());
                        let q2 = (momenta[0] + momenta[1]).m2();
                        q2_min = q2_min.min(q2);
                        q2_max = q2_max.max(q2);
                    }
                }
                assert!(
                    passed > 1000,
                    "[{dir}] {passed} flat points passed the cuts"
                );
                assert!(
                    worst < 1e-12,
                    "[{dir}] hand-assembled integrand differs from the crate's by {worst:.3e}"
                );
                assert!(
                    density.q2_lo < q2_min && q2_max < density.q2_hi,
                    "[{dir}] a point passing the cuts at m(ll)² in [{q2_min}, {q2_max}], outside \
                 the density's [{}, {}]",
                    density.q2_lo,
                    density.q2_hi
                );
                let flat_check = format!(
                    "{passed}/{checked} flat points pass the cuts; the hand-assembled integrand \
                 matches event_in_channel to {worst:.2e} worst relative; their m(ll)² spans \
                 [{q2_min:.2}, {q2_max:.1}] GeV²"
                );

                let analytic: Vec<DensityRead> = seeds
                    .par_iter()
                    .map(|&seed| {
                        let mut amp = ScaleAwareAmplitude::<f64>::new(&p.evals[0], p.evaluated);
                        let mut scratch = amp.scratch_space();
                        let mut rng = ChaCha8Rng::seed_from_u64(seed);
                        let mut u = vec![0.5; point_ndim];
                        let mut acc = DensityRead::new(seed);
                        for _ in 0..n_points {
                            let (momenta, ps_weight) = density.draw(&mut rng);
                            if scale_draw == 1 {
                                u[point_ndim - 1] = rng.random::<f64>();
                            }
                            let f = value(&mut amp, &mut scratch, &momenta, &u);
                            acc.push(f * ps_weight * GEV2_TO_PB);
                        }
                        acc
                    })
                    .collect();
                (analytic, flat_check)
            });
        eprintln!("  check: {flat_check}");

        let frozen: Vec<DensityRead> = with_integrand(
            dir,
            &process,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            None,
            |integ, _| {
                let ndim = integ.vegas_ndim();
                seeds
                    .par_iter()
                    .map(|&seed| {
                        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x00AA_0000_0000);
                        let mut u = vec![0.0; ndim];
                        let mut acc = DensityRead::new(seed);
                        for _ in 0..n_points {
                            u.iter_mut().for_each(|x| *x = rng.random::<f64>());
                            acc.push(integ.value(&u) * GEV2_TO_PB);
                        }
                        acc
                    })
                    .collect()
            },
        );

        let this_side: Vec<(f64, f64)> = HEADROOM_SEEDS
            .iter()
            .map(|&seed| {
                let (neval, niter) = match plan_for(dir) {
                    Plan::Gate { neval, niter, .. } => (neval, niter),
                    _ => panic!("[{dir}] a gated row"),
                };
                let (s, e, _, _) = integrate_reported(dir, &process, neval, niter, seed);
                (s, e)
            })
            .collect();
        let this_side = combine(&this_side);

        let record = common::seed_record::read(&output_dir(), dir)
            .unwrap_or_else(|| panic!("[{dir}] a seed record"));
        let read = |e: Estimator| {
            let values: Vec<(f64, f64)> = record.at_budget().iter().map(|s| s.value(e)).collect();
            combine(&values)
        };
        let references = [
            ("MadEvent reported", read(Estimator::Reported)),
            ("MadEvent equal-weight", read(Estimator::EqualWeight)),
            ("this side, gate seeds", this_side),
        ];
        for (label, reads) in [("analytic", &analytic), ("frozen multichannel", &frozen)] {
            eprintln!("  {label} density:");
            for r in reads {
                eprintln!("    {}", r.describe());
            }
            let est = combine(&reads.iter().map(DensityRead::value).collect::<Vec<_>>());
            eprintln!(
                "    {label} mean {:.6e} ± {:.3e} pb (rel {:.2e}; quoted {:.3e}, spread {:.3e}, \
                 seed chi2/dof {:.2} on {} dof)",
                est.mean,
                est.err,
                est.err / est.mean,
                est.quoted,
                est.spread,
                est.chi2_per_dof,
                est.n - 1
            );
            for (name, reference) in &references {
                eprintln!(
                    "      against {name:<22} {:.6e} ± {:.3e}: pull {:+.2}, rel {:+.3e}",
                    reference.mean,
                    reference.err,
                    est.pull(reference.mean, reference.err),
                    est.mean / reference.mean - 1.0
                );
            }
        }
        let a = combine(&analytic.iter().map(DensityRead::value).collect::<Vec<_>>());
        let b = combine(&frozen.iter().map(DensityRead::value).collect::<Vec<_>>());
        eprintln!(
            "  analytic − frozen multichannel: {:+.3e} ± {:.3e} pb ({:+.2}σ)",
            a.mean - b.mean,
            a.err.hypot(b.err),
            (a.mean - b.mean) / a.err.hypot(b.err)
        );
    }
}

/// One seed of a fixed-density estimate: the running sums of `f/p`.
struct DensityRead {
    seed: u64,
    n: u64,
    nonzero: u64,
    sum: f64,
    sum2: f64,
    max: f64,
}

impl DensityRead {
    fn new(seed: u64) -> Self {
        DensityRead {
            seed,
            n: 0,
            nonzero: 0,
            sum: 0.0,
            sum2: 0.0,
            max: 0.0,
        }
    }

    fn push(&mut self, w: f64) {
        assert!(w.is_finite() && w >= 0.0, "a weight {w}");
        self.n += 1;
        if w > 0.0 {
            self.nonzero += 1;
            self.sum += w;
            self.sum2 += w * w;
            self.max = self.max.max(w);
        }
    }

    /// The plain mean and its sample error.
    fn value(&self) -> (f64, f64) {
        let n = self.n as f64;
        let mean = self.sum / n;
        let var = (self.sum2 / n - mean * mean) * n / (n - 1.0);
        (mean, (var / n).sqrt())
    }

    fn describe(&self) -> String {
        let (mean, err) = self.value();
        format!(
            "seed {:#x}: {mean:.6e} ± {err:.3e} pb | {} of {} points nonzero | max weight / \
             mean {:.0}",
            self.seed,
            self.nonzero,
            self.n,
            self.max / mean
        )
    }
}

/// The analytic three-body density of [`probe_fixed_density_llj_annihilation`]:
/// `s → Q g` then `Q → e⁺e⁻`, with outgoing legs in the order `e⁺, e⁻, g`.
///
/// Its constants shape the variance only — any positive density covering the
/// support gives the same expectation — so the Z mass and width are the
/// density's own and not read from the model.
struct AnnihilationDensity {
    s: f64,
    sqrt_s: f64,
    q2_lo: f64,
    q2_hi: f64,
    /// `ε` of the gluon's collinear component `1/(1 + ε − cos²θ)`.
    a2: f64,
}

impl AnnihilationDensity {
    const MZ: f64 = 91.188;
    const WZ: f64 = 2.441404;
    /// Mixture shares of the `Q²` components: Breit–Wigner, `1/Q²`, `1/(s − Q²)`.
    const Q2_SHARES: [f64; 3] = [0.5, 0.25, 0.25];
    /// Share of the gluon angle's flat component.
    const FLAT_SHARE: f64 = 0.3;

    fn new(sqrt_s: f64, ptj: f64, ptl: f64, drll: f64) -> Self {
        let s = sqrt_s * sqrt_s;
        assert!(ptj > 0.0 && ptl > 0.0 && drll > 0.0 && drll < 1.0);
        // m(ℓℓ)² = 2 pT₁ pT₂ (cosh Δη − cos Δφ) ≥ 2 ptl² (ΔR²/2 − ΔR⁴/24); the
        // floor sits at half that.
        let q2_lo = ptl * ptl * (drll * drll / 2.0 - drll.powi(4) / 24.0);
        // E_g ≥ pT_g > ptj.
        let q2_hi = s - 2.0 * sqrt_s * ptj;
        let eps = (2.0 * ptj / sqrt_s).powi(2);
        AnnihilationDensity {
            s,
            sqrt_s,
            q2_lo,
            q2_hi,
            a2: 1.0 + eps,
        }
    }

    /// The Breit–Wigner's angle range on `[q2_lo, q2_hi]`.
    fn bw_range(&self) -> (f64, f64) {
        let mg = Self::MZ * Self::WZ;
        let m2 = Self::MZ * Self::MZ;
        (
            ((self.q2_lo - m2) / mg).atan(),
            ((self.q2_hi - m2) / mg).atan(),
        )
    }

    fn q2_density(&self, q2: f64) -> f64 {
        let mg = Self::MZ * Self::WZ;
        let m2 = Self::MZ * Self::MZ;
        let (lo, hi) = self.bw_range();
        let bw = mg / ((q2 - m2).powi(2) + mg * mg) / (hi - lo);
        let photon = 1.0 / (q2 * (self.q2_hi / self.q2_lo).ln());
        let soft = 1.0 / ((self.s - q2) * ((self.s - self.q2_lo) / (self.s - self.q2_hi)).ln());
        let [a, b, c] = Self::Q2_SHARES;
        a * bw + b * photon + c * soft
    }

    fn draw_q2(&self, rng: &mut impl rand::Rng) -> f64 {
        let pick: f64 = rng.random();
        let r: f64 = rng.random();
        let [a, b, _] = Self::Q2_SHARES;
        let q2 = if pick < a {
            let (lo, hi) = self.bw_range();
            Self::MZ * Self::MZ + Self::MZ * Self::WZ * (lo + r * (hi - lo)).tan()
        } else if pick < a + b {
            self.q2_lo * (self.q2_hi / self.q2_lo).powf(r)
        } else {
            self.s - (self.s - self.q2_hi) * ((self.s - self.q2_lo) / (self.s - self.q2_hi)).powf(r)
        };
        q2.clamp(self.q2_lo, self.q2_hi)
    }

    /// `T` with `c = a·tanh(a·t)`, `t ∈ [−T, T]` spanning `c ∈ [−1, 1]`.
    fn collinear_t(&self) -> f64 {
        let a = self.a2.sqrt();
        (1.0 / a).atanh() / a
    }

    fn cos_density(&self, c: f64) -> f64 {
        Self::FLAT_SHARE * 0.5
            + (1.0 - Self::FLAT_SHARE) / (2.0 * self.collinear_t() * (self.a2 - c * c))
    }

    fn draw_cos(&self, rng: &mut impl rand::Rng) -> f64 {
        let pick: f64 = rng.random();
        let r: f64 = rng.random();
        if pick < Self::FLAT_SHARE {
            2.0 * r - 1.0
        } else {
            let a = self.a2.sqrt();
            let t = self.collinear_t() * (2.0 * r - 1.0);
            (a * (a * t).tanh()).clamp(-1.0, 1.0)
        }
    }

    /// One point: the outgoing momenta `e⁺, e⁻, g` in the centre of mass, and
    /// `dΦ₃ / p` at it, in the `(2π)⁴δ⁴ Π d³p/((2π)³ 2E)` normalisation.
    fn draw(&self, rng: &mut impl rand::Rng) -> ([LorentzVector<f64>; 3], f64) {
        use std::f64::consts::PI;
        let q2 = self.draw_q2(rng);
        let c = self.draw_cos(rng);
        let phi = 2.0 * PI * rng.random::<f64>();
        let e_g = (self.s - q2) / (2.0 * self.sqrt_s);
        let sin = (1.0 - c * c).max(0.0).sqrt();
        let k = [e_g * sin * phi.cos(), e_g * sin * phi.sin(), e_g * c];
        let gluon = LorentzVector::new(e_g, k[0], k[1], k[2]);

        // e⁺ in the Q rest frame, then boosted by Q's velocity −k/E_Q.
        let m = q2.sqrt();
        let e_q = self.sqrt_s - e_g;
        let beta = [-k[0] / e_q, -k[1] / e_q, -k[2] / e_q];
        let gamma = e_q / m;
        let cs = 2.0 * rng.random::<f64>() - 1.0;
        let ps = 2.0 * PI * rng.random::<f64>();
        let ss = (1.0 - cs * cs).max(0.0).sqrt();
        let half = m / 2.0;
        let boost = |sign: f64| {
            let p = [
                sign * half * ss * ps.cos(),
                sign * half * ss * ps.sin(),
                sign * half * cs,
            ];
            let bp = beta[0] * p[0] + beta[1] * p[1] + beta[2] * p[2];
            let f = gamma * gamma / (gamma + 1.0) * bp + gamma * half;
            LorentzVector::new(
                gamma * (half + bp),
                p[0] + f * beta[0],
                p[1] + f * beta[1],
                p[2] + f * beta[2],
            )
        };
        let (positron, electron) = (boost(1.0), boost(-1.0));

        let production = (1.0 - q2 / self.s) / (8.0 * PI) / (2.0 * self.cos_density(c));
        let mass = 1.0 / (2.0 * PI * self.q2_density(q2));
        let decay = 1.0 / (8.0 * PI);
        ([positron, electron, gluon], production * mass * decay)
    }
}

/// The integration configuration drawn for a point reaches the scale prescription,
/// and changes it — asserted on the rows where it must and reported on the rows
/// where it need not.
///
/// Two readings per row, at a few dozen cut-passing points. The *configuration
/// spread* is how far `μR` moves over every integration configuration at fixed
/// momenta: the precondition, a property of the forests. The *draw spread* is how
/// far it moves when only the point's trailing uniform is swept, through
/// [`FixedBeamIntegrand::event_scales_at`], the call the integrand and the event
/// record make: it is what says the production draw selects among those
/// configurations at all. A draw pinned to one configuration, or one that
/// stopped reading the uniform, leaves the first reading where it is and the
/// second at zero.
///
/// Everything downstream of this — two enforced cross sections, four `samples`
/// rows, and the proton row's own — would look the same if every point were
/// clustered in one configuration: the numbers would move, but nothing would
/// *say* that the configuration was what moved them. This is the assertion that
/// would fail.
///
/// On the two gluon-beam rows `μR` genuinely depends on which configuration is
/// named, and 7204 / 7231 of their 10 000 banked events land somewhere other than
/// the first. What produces the spread is the *forests*: the four configurations
/// of `g u → ℓ⁺ℓ⁻ u` cluster the same momenta differently. It is not the merge
/// graph's coupling-order filter, which is inert here — that run's
/// `config_nqcd.inc` reads `NQCD = 1` on all four configurations, so the filter
/// admits the same channel set for every one of them.
///
/// The two annihilation rows are the control and are only reported: no banked
/// event of theirs needs another configuration.
///
/// What it does not check: that the draw's frequencies follow
/// `AMP2_c / Σ AMP2`, or that the sampling channel stays out of it —
/// [`probe_the_scale_draw_reads_the_point_and_not_the_sampler`] covers the second.
#[test]
fn the_configuration_draw_reaches_the_cluster_scale() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    // The rows whose scale must move with the configuration, and the rows where it
    // is measured but not required to.
    const MUST_SPREAD: [&str; 2] = ["gu_to_epemu", "gux_to_epemux"];
    /// Trailing-uniform values swept at each point.
    const DRAW_SWEEP: usize = 16;
    let mut asserted = 0usize;
    for dir in LLJ_PARTON_ROWS {
        let e = &banked[dir];
        let (config_spread, draw_spread, draw_ndim) = with_integrand(
            dir,
            &e.process,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            None,
            |integ, _| {
                let ndim = integ.channel_grid_ndim();
                let draw_ndim = integ.scale_draw_ndim();
                let mut momenta = Vec::new();
                let mut rng = ChaCha8Rng::seed_from_u64(0x5CA1_E5_C4);
                let spread = |mu: &[f64]| {
                    let lo = mu.iter().cloned().fold(f64::INFINITY, f64::min);
                    let hi = mu.iter().cloned().fold(0.0f64, f64::max);
                    hi / lo - 1.0
                };
                let (mut config_worst, mut draw_worst) = (0.0f64, 0.0f64);
                // A handful of cut-passing points is enough: the claim is that
                // the configuration is read at all, not how often it matters.
                for _ in 0..64 {
                    let mut u: Vec<f64> = (0..integ.point_ndim())
                        .map(|_| rand::Rng::random::<f64>(&mut rng))
                        .collect();
                    if integ.event_in_channel(0, &u, &mut momenta) == 0.0 {
                        continue;
                    }
                    let by_config: Vec<f64> = (0..integ.channel_count())
                        .map(|j| {
                            integ
                                .event_scales(&momenta, j)
                                .expect("a clustered row carries a prescription")
                                .expect("the prescription accepts a sampled point")
                                .mu_r
                        })
                        .collect();
                    config_worst = config_worst.max(spread(&by_config));
                    if draw_ndim == 0 {
                        continue;
                    }
                    let by_draw: Vec<f64> = (0..DRAW_SWEEP)
                        .map(|k| {
                            u[ndim] = (k as f64 + 0.5) / DRAW_SWEEP as f64;
                            integ
                                .event_scales_at(&momenta, 0, &u)
                                .expect("a clustered row carries a prescription")
                                .expect("the prescription accepts a sampled point")
                                .mu_r
                        })
                        .collect();
                    draw_worst = draw_worst.max(spread(&by_draw));
                }
                (config_worst, draw_worst, draw_ndim)
            },
        );
        println!(
            "{dir}: mu_R spreads by {config_spread:.3e} over its integration configurations \
             and by {draw_spread:.3e} over the configuration draw at one point \
             ({draw_ndim} draw uniform)"
        );
        if MUST_SPREAD.contains(&dir) {
            assert_eq!(
                draw_ndim, 1,
                "{dir}: no configuration draw is live, so every point is clustered in the \
                 configuration its sampling channel names"
            );
            assert!(
                config_spread > 1e-6,
                "{dir}: the cluster scale is the same in every integration configuration, \
                 so nothing below can say whether the draw reaches it"
            );
            assert!(
                draw_spread > 1e-6,
                "{dir}: sweeping the configuration draw never moves the cluster scale, so the \
                 drawn configuration is not reaching the prescription"
            );
            asserted += 1;
        }
    }
    assert_eq!(asserted, MUST_SPREAD.len());
}

/// The scale's integration configuration is a function of the point and of the
/// trailing uniform, and of nothing else — not of the sampling channel the point
/// was drawn in, and not of the evaluation that happened before it.
///
/// Three properties, on the row that can show them. `gu_to_epemu`'s four
/// configurations give `μR` a spread of `9.96e-1`, so a configuration change is
/// visible in the scale; on a row whose configurations agree, every assertion
/// below would hold vacuously.
///
/// 1. **The sampler does not reach the scale.** At fixed momenta and a fixed
///    trailing uniform, the scales are the same whichever sampling channel is
///    named. This is the one that fails if the drawn configuration is ever
///    conditioned back on the channel — the defect the draw exists to remove,
///    and the one no cross section would announce.
/// 2. **The sweep is not vacuous.** Sweeping the uniform reaches more than one
///    distinct scale, so property 1 is a statement about a draw that moves.
/// 3. **Evaluation history does not reach it either.** Re-asking after
///    intervening evaluations — which move the bound `αs`, since every point
///    sets the coupling its own scale implies — returns the same scales.
///    `AMP2` is formed at the coupling the amplitudes were bound at, so the
///    drawn configuration is a function of the momenta; this is that pinning in
///    its observable form, and it is also what makes an accepted point replay
///    identically after other trials have run between the two evaluations.
///
/// What it does not check: that the drawn configuration's *frequencies* follow
/// `AMP2_c / Σ AMP2`. No public API reports which configuration was drawn — only
/// the scale it implies — and two configurations may share a scale, so the
/// frequency law is not observable from here.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_the_scale_draw_reads_the_point_and_not_the_sampler() {
    const DIR: &str = "gu_to_epemu";
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let e = &banked[DIR];
    with_integrand(
        DIR,
        &e.process,
        SEED,
        MULTICHANNEL_SURVEY,
        0,
        None,
        |integ, _| {
            let ndim = integ.channel_grid_ndim();
            assert_eq!(
                integ.point_ndim(),
                ndim + 1,
                "this row's card must put the configuration draw live, or the \
                 assertions below hold for the wrong reason"
            );
            let mut rng = ChaCha8Rng::seed_from_u64(0x5CA1_E5_D2);
            let mut momenta = Vec::new();
            let mut u: Vec<f64> = (0..integ.point_ndim())
                .map(|_| rand::Rng::random::<f64>(&mut rng))
                .collect();
            while integ.event_in_channel(0, &u, &mut momenta) == 0.0 {
                u = (0..integ.point_ndim())
                    .map(|_| rand::Rng::random::<f64>(&mut rng))
                    .collect();
            }

            let mut distinct: Vec<f64> = Vec::new();
            let mut checked = 0usize;
            for step in 0..64 {
                u[ndim] = (step as f64 + 0.5) / 64.0;
                let want = integ
                    .event_scales_at(&momenta, 0, &u)
                    .expect("a clustered row carries a prescription")
                    .expect("the prescription accepts a cut-passing point");
                for j in 1..integ.channel_count() {
                    let got = integ
                        .event_scales_at(&momenta, j, &u)
                        .expect("a clustered row carries a prescription")
                        .expect("the prescription accepts a cut-passing point");
                    assert_eq!(
                        (got.mu_r, got.mu_f),
                        (want.mu_r, want.mu_f),
                        "[{DIR}] the scale at one point and one draw depends on the \
                         sampling channel it is asked about, so the sampler is still \
                         reaching the configuration"
                    );
                    checked += 1;
                }
                if !distinct.contains(&want.mu_r) {
                    distinct.push(want.mu_r);
                }
            }
            assert!(
                distinct.len() > 1,
                "[{DIR}] the whole uniform sweep gave one scale, so the \
                 channel-independence above says nothing"
            );

            // Move the bound coupling with unrelated evaluations, then ask again.
            let before = integ
                .event_scales_at(&momenta, 0, &u)
                .unwrap()
                .expect("scales");
            let mut scratch = Vec::new();
            for _ in 0..256 {
                let v: Vec<f64> = (0..integ.point_ndim())
                    .map(|_| rand::Rng::random::<f64>(&mut rng))
                    .collect();
                integ.event_in_channel(
                    rng_channel(&mut rng, integ.channel_count()),
                    &v,
                    &mut scratch,
                );
            }
            let after = integ
                .event_scales_at(&momenta, 0, &u)
                .unwrap()
                .expect("scales");
            assert_eq!(
                (before.mu_r, before.mu_f),
                (after.mu_r, after.mu_f),
                "[{DIR}] the scale moved because other points were evaluated in \
                 between, so the configuration draw is reading evaluation history"
            );
            println!(
                "{DIR}: {checked} channel comparisons over 64 draws, {} distinct mu_R \
                 reached, and the scale survives 256 intervening evaluations",
                distinct.len()
            );
        },
    );
}

/// A channel index drawn uniformly, for filling the integrand with unrelated work.
fn rng_channel(rng: &mut ChaCha8Rng, n: usize) -> usize {
    (rand::Rng::random::<f64>(rng) * n as f64) as usize % n
}

/// Every fixed-energy row whose run card leaves the scale to the kT clustering:
/// `dynamical_scale_choice = -1` with `fixed_ren_scale` and both
/// `fixed_fac_scale*` off.
const CLUSTERED_FIXED_BEAM_ROWS: [&str; 16] = [
    "ddx_to_epemg",
    "ee_to_ee",
    "ee_to_mumu",
    "ee_to_mumua",
    "ee_to_mumu_tata_qcd0",
    "ee_to_tatah",
    "ee_to_ttx",
    "ee_to_wpwm",
    "ee_to_zh",
    "gg_to_gg",
    "gg_to_ttx",
    "gu_to_epemu",
    "gux_to_epemux",
    "uux_to_epemg",
    "uux_to_mumu",
    "uux_to_uux",
];

/// How far a row's scales can move if the integration configuration they are
/// clustered in changes — the whole of what a different rule for choosing that
/// configuration could do to its cross section.
///
/// `the_configuration_draw_reaches_the_cluster_scale` measures this on the four
/// `ℓ⁺ℓ⁻ j` rows and asserts it on two. This is the same measurement over every
/// clustered row, reported per row as the worst relative spread of `μR` and of
/// each `μF` over *all* integration configurations at one cut-passing point,
/// worst over a few dozen points.
///
/// Two distinct reasons a row reads zero, and the report separates them because
/// they are different facts:
///
/// * **no prescription** — the matrix element moves with no strong coupling and
///   the beams carry no parton density, so `use_running_coupling` compiles no
///   per-event prescription at all (`hadronic.rs`, the `depends_on_alpha_s`
///   branch) and neither scale has a consumer. Nothing about the configuration
///   can reach such a row's σ, whatever the clustering would have said.
/// * **one scale in every configuration** — the prescription runs, and the
///   forests of every configuration return the same number on the same momenta.
///   A `2 → 2` final state is the structural case: there is no merge to choose.
///
/// The configuration sweep is a sweep over *sampling channels*, and they are the
/// same set: each surviving diagram yields exactly one configuration
/// (`configs.rs`), so the diagram sweep covers every configuration, and the
/// assertion below is what says the two counts still agree.
///
/// What this cannot see: a scale that depends on the configuration only in a
/// region of phase space the drawn points miss. The points are cut-passing draws
/// from channel 0's map, so a feature confined elsewhere reads zero here.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_cluster_scale_spread_over_configurations() {
    /// Cut-passing points per row.
    const POINTS: usize = 64;
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    for dir in CLUSTERED_FIXED_BEAM_ROWS {
        let e = &banked[dir];
        let report = with_integrand(
            dir,
            &e.process,
            SEED,
            MULTICHANNEL_SURVEY,
            0,
            None,
            |integ, _| {
                let sets = integ.scale_source().and_then(|s| s.channels())?;
                assert_eq!(sets.len(), 1, "a fixed-beam run has one channel set");
                let set = &sets[0];
                assert_eq!(
                    integ.channel_count(),
                    set.len(),
                    "[{dir}] the sampling channels and the channel forests were built \
                     from different diagram slices, so this sweep is not a sweep over \
                     configurations"
                );
                let ndim = integ.point_ndim();
                let mut momenta = Vec::new();
                let mut rng = ChaCha8Rng::seed_from_u64(0x5CA1_E5_C4);
                let mut worst = [0.0f64; 3];
                let mut kept = 0usize;
                let mut tries = 0usize;
                while kept < POINTS && tries < 200 * POINTS {
                    tries += 1;
                    let u: Vec<f64> = (0..ndim)
                        .map(|_| rand::Rng::random::<f64>(&mut rng))
                        .collect();
                    if integ.event_in_channel(0, &u, &mut momenta) == 0.0 {
                        continue;
                    }
                    kept += 1;
                    let mut lo = [f64::INFINITY; 3];
                    let mut hi = [0.0f64; 3];
                    for j in 0..integ.channel_count() {
                        let s = integ
                            .event_scales(&momenta, j)
                            .expect("a prescription was installed")
                            .expect("the prescription accepts a cut-passing point");
                        for (k, v) in [s.mu_r, s.mu_f[0], s.mu_f[1]].into_iter().enumerate() {
                            lo[k] = lo[k].min(v);
                            hi[k] = hi[k].max(v);
                        }
                    }
                    for k in 0..3 {
                        worst[k] = worst[k].max(hi[k] / lo[k] - 1.0);
                    }
                }
                Some((set.len(), kept, worst))
            },
        );
        match report {
            None => println!(
                "{dir}: no per-event prescription — nothing in this row's cross section \
                 reads a scale"
            ),
            Some((configs, kept, worst)) => println!(
                "{dir}: {configs} configs over {kept} points | \
                 worst spread mu_R {:.3e} | mu_F1 {:.3e} | mu_F2 {:.3e}",
                worst[0], worst[1], worst[2]
            ),
        }
    }
}

/// What the production integrand's own choice of integration channel costs in the
/// coupling, priced against MadGraph's per-event `AQCDUP`.
///
/// `probe_first_channel_cost_in_alpha_s` (`validate_scales.rs`) prices the
/// *default* — channel 1 on every point — by replaying MadGraph's own events
/// through the clustering. That number is a property of the bank and of one
/// channel, so it cannot move when an integrand changes. This is its
/// production-side counterpart: the integrand draws its own points in its own
/// channels and reports the cross-section-weighted coupling it evaluates at,
///
/// ```text
/// <as>_vg = Σ w·αs(μR) / Σ w
/// ```
///
/// against `<AQCDUP>_MG` over the run's banked unweighted events, which are
/// distributed as MadGraph's own cross section. Both sides are the multiplicative
/// factor a σ linear in `αs` carries, so their ratio is directly comparable to the
/// σ deviations this file reports.
///
/// Per-event agreement is neither claimed nor available: MadGraph's sampled
/// channel differs event by event and an LHE record does not carry one. What a
/// cross section reads is the mean.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_sampled_channel_cost_in_alpha_s() {
    use flate2::read::MultiGzDecoder;
    use std::io::Read;
    use vibegraph::lhef::parse::LheFile;

    // `unwgt.f:760` (`write_leshouche`) fills `AQCDUP` as `g*g/4d0/3.1415926d0`, with π truncated at
    // eight digits while `g` was built from the full one. Applying the same
    // truncation here keeps the two means comparable at the 1.7e-8 the field
    // carries; nothing at this probe's scale turns on it.
    #[allow(clippy::approx_constant)]
    const TRUNCATED_PI: f64 = 3.1415926;

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    // Enough draws that the weighted mean's own error is orders below the effect
    // being priced; the channel split follows the converged α, as the integration's
    // does.
    const DRAWS: usize = 600_000;

    for dir in LLJ_PARTON_ROWS {
        let e = &banked[dir];
        let path = output_dir()
            .join(dir)
            .join("Events/run_01/unweighted_events.lhe.gz");
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let mut lhe = String::new();
        MultiGzDecoder::new(&bytes[..])
            .read_to_string(&mut lhe)
            .unwrap_or_else(|e| panic!("decompress {}: {e}", path.display()));
        let events = LheFile::parse(&lhe)
            .expect("MadGraph's own file parses")
            .events;
        let mg: f64 = events.iter().map(|ev| ev.alpha_qcd).sum::<f64>() / events.len() as f64;

        let (vg, drawn, unweighted) = with_integrand(
            dir,
            &e.process,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
            None,
            |integ, adaptation| {
                let running = integ
                    .alpha_s_source()
                    .expect("a clustered row runs its own coupling");
                let ndim = integ.point_ndim();
                let mut momenta = Vec::new();
                let (mut sum_w, mut sum_wa, mut sum_a) = (0.0f64, 0.0f64, 0.0f64);
                let mut kept = 0usize;
                let alphas = adaptation
                    .trajectory
                    .last()
                    .expect("the survey installed selection weights");
                for (j, &alpha) in alphas.iter().enumerate() {
                    let n_j = ((alpha * DRAWS as f64) as usize).max(4_096);
                    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
                    rng.set_stream(0xC0571 + j as u64);
                    for _ in 0..n_j {
                        let u: Vec<f64> = (0..ndim)
                            .map(|_| rand::Rng::random::<f64>(&mut rng))
                            .collect();
                        let w = integ.event_in_channel(j, &u, &mut momenta);
                        if w == 0.0 {
                            continue;
                        }
                        let scales = integ
                            .event_scales(&momenta, j)
                            .expect("a clustered row carries a prescription")
                            .expect("the prescription accepts a sampled point");
                        let a = running.eval(scales.mu_r) * TRUNCATED_PI / std::f64::consts::PI;
                        sum_w += w;
                        sum_wa += w * a;
                        sum_a += a;
                        kept += 1;
                    }
                }
                (sum_wa / sum_w, kept, sum_a / kept as f64)
            },
        );
        println!(
            "{dir}: sigma-weighted <alpha_s> {vg:.7} over {drawn} drawn points \
             (unweighted mean {unweighted:.7}) against MadGraph's <AQCDUP> {mg:.7} over {} \
             banked events: {:+.3e}",
            events.len(),
            vg / mg - 1.0,
        );
    }
}

/// Whether the cross section depends on the *channel partition* it was integrated
/// with — the property a channel-dependent scale gives an integral and a
/// channel-independent one does not.
///
/// Once the scale is read in the channel the point was drawn in, the integrand is
/// no longer a function of the momenta alone, and the channel-split estimator
///
/// ```text
/// σ = Σⱼ ∫ dΦ f(p, j)·αⱼgⱼ(p)/g(p)
/// ```
///
/// stops being independent of `αⱼ`: the selection weights decide *which* scale a
/// region of phase space is evaluated at, not merely how often it is visited. So
/// two partitions of the same process integrate to two different numbers, and the
/// gap between them is the scale of the ambiguity a comparison against MadGraph
/// inherits — MadGraph partitions by single-diagram enhancement (`AMP2` per
/// configuration), this crate by the adapted `αⱼgⱼ/g`, and neither is a
/// refinement of the other.
///
/// The measurement is the same rows integrated twice at one seed: once at the
/// converged `αⱼ` and once at uniform `αⱼ` (`n_adapt_iter = 0`), everything else
/// held. Under a channel-*independent* scale the two agree to Monte-Carlo error
/// by construction, so the two annihilation rows — where no channel moves the
/// scale — are this probe's own negative control.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_channel_partition_moves_sigma() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    for dir in LLJ_PARTON_ROWS {
        let (neval, niter) = match plan_for(dir) {
            Plan::Gate { neval, niter, .. }
            | Plan::Long { neval, niter, .. }
            | Plan::Info { neval, niter, .. } => (neval, niter),
            Plan::Skip(_) => continue,
        };
        let e = &banked[dir];
        let (adapted, err_a, _, _) = integrate_with(
            dir,
            &e.process,
            neval,
            niter,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
        );
        let (uniform, err_u, _, _) =
            integrate_with(dir, &e.process, neval, niter, SEED, MULTICHANNEL_SURVEY, 0);
        let gap = uniform / adapted - 1.0;
        let stat = (err_a * err_a + err_u * err_u).sqrt() / adapted;
        println!(
            "{dir}: adapted alpha {adapted:.6e} ± {err_a:.2e} | uniform alpha \
             {uniform:.6e} ± {err_u:.2e} | partition gap {gap:+.3e} \
             (Monte-Carlo {stat:.1e}) | MG rel adapted {:+.3e} uniform {:+.3e}",
            adapted / e.sigma_pb - 1.0,
            uniform / e.sigma_pb - 1.0,
        );
    }
}

/// Seed-stability sweep for the three QCD rows, the evidence their hard gate rests
/// on.
///
/// A single-seed pull cannot distinguish a converged integral from a sampler that
/// occasionally misses a region: an iteration that misses reports a small integral
/// *and* a small variance, and VEGAS's `1/sigma^2` combination then lets those
/// iterations dominate — a confidently wrong sigma rather than a noisy one. The
/// diagnostic that separates the two is what happens when the budget grows: genuine
/// under-sampling shrinks with it, while a bug makes the failure migrate between
/// seeds. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_qcd_seed_stability() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let seeds = [SEED, 11, 22, 33, 44];
    for (dir, neval, niter) in [
        ("gg_to_ttx", 60_000usize, 8usize),
        ("gg_to_gg", 40_000, 6),
        ("uux_to_uux", 40_000, 6),
    ] {
        let e = &banked[dir];
        eprintln!(
            "── {dir} (MG {:.6e} ± {:.2e}) ──",
            e.sigma_pb, e.sigma_err_pb
        );
        for budget in [1usize, 4] {
            for seed in seeds {
                let (s, err, chi2) = integrate(dir, &e.process, neval * budget, niter, seed);
                let pull = (s - e.sigma_pb) / (err * err + e.sigma_err_pb * e.sigma_err_pb).sqrt();
                eprintln!(
                    "  {:>7} seed {seed:>10}: vg {s:.6e} ± {err:.3e} | pull {pull:+8.2} | \
                     rel {:+.2e} | chi2/dof {chi2:.2}",
                    format!("{}x", budget),
                    s / e.sigma_pb - 1.0,
                );
            }
        }
    }
}

/// Are the per-diagram channel maps of a massless-propagator process distinct, and
/// does the α-adaptation move off uniform?
///
/// The standing finding this re-measures: with the spacelike transfer drawn flat —
/// which is what an unregulated massless line gives — every `u u~ → u u~` channel
/// density was bit-identical at every probed point, all four of `g g → g g` were,
/// and the Kleiss–Pittau reallocation therefore had nothing to reallocate. Reported
/// as the worst *pairwise* relative density difference over drawn points (a set
/// whose members coincide reads zero) beside the converged α, with `g g → t t~` —
/// whose t/u maps carry a 173 GeV pole and were never degenerate — as the control
/// that says the instrument can tell the two apart.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_channel_map_degeneracy() {
    use vibegraph::phasespace::rng::SubStream;
    use vibegraph::phasespace::{Channel, DiagramChannel, PhaseSpaceMap};

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let model = common::sm_model();
    for (dir, neval, niter) in [
        ("uux_to_uux", 40_000usize, 6usize),
        ("gg_to_gg", 40_000, 6),
        ("gg_to_ttx", 60_000, 8),
    ] {
        let entry = &banked[dir];
        let run_card = RunCard::parse_file(&output_dir().join(dir).join("Cards/run_card.dat"))
            .expect("banked run card parses");
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &param_card(dir)).unwrap();
        let sets = common::generate(&entry.process);
        let evals = compile_subprocesses(&sets, &model, &evaluated).expect("compile subprocesses");
        let rep = &evals[0];
        let legs = process_external_legs(rep, &model, &evaluated);
        let beams = FixedBeams::from_run_card(&run_card, &legs);
        let sqrt_s = beams.sqrt_s();
        let cuts = Cuts::compile(&run_card, &legs).expect("cuts compile");
        let floor = cuts.spacelike_floor();
        let diagrams: Vec<_> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let channels: Vec<DiagramChannel<f64>> = channel_diagrams(&diagrams, &evaluated)
            .into_iter()
            .map(|d| DiagramChannel::from_diagram_regulated(d, &evaluated, sqrt_s, floor))
            .collect();

        let mut stream = SubStream::from_stream(SEED, 0xD1FF);
        let mut worst = 0.0f64;
        let mut coincident = 0usize;
        let mut pairs = 0usize;
        for _ in 0..2_000 {
            let u = stream.uniforms::<f64>(channels[0].ndim());
            let p = channels[0].sample(&u).momenta;
            let d: Vec<f64> = channels.iter().map(|c| c.density(&p)).collect();
            for i in 0..d.len() {
                for j in (i + 1)..d.len() {
                    pairs += 1;
                    let rel =
                        (d[i] - d[j]).abs() / d[i].abs().max(d[j].abs()).max(f64::MIN_POSITIVE);
                    if rel == 0.0 {
                        coincident += 1;
                    }
                    worst = worst.max(rel);
                }
            }
        }
        let (_, _, _, alphas) = integrate_with(
            dir,
            &entry.process,
            neval,
            niter,
            SEED,
            MULTICHANNEL_SURVEY,
            MULTICHANNEL_ITERS,
        );
        let spread = alphas.iter().cloned().fold(0.0f64, f64::max)
            - alphas.iter().cloned().fold(f64::INFINITY, f64::min);
        eprintln!(
            "  {dir:>12} floor {floor:>5.0} GeV², {} channels: worst pairwise density difference \
             {worst:.3e}, {coincident} of {pairs} pairs bit-identical; α {alphas:?} (spread \
             {spread:.3e} about uniform {:.4})",
            channels.len(),
            1.0 / channels.len() as f64,
        );
    }
}

/// Diagnose *why* `ee_to_mumu_tata_qcd0` is seed-unstable: is the estimator
/// merely under-sampled (more points would fix it), or is the α-adaptation
/// collapsing the channel mixture (more points would not)?
///
/// Each seed is run at a fixed integration budget under three α regimes —
/// un-adapted uniform α, the production survey budget, and a 10x survey — so the
/// two hypotheses separate: if σ tracks the survey budget the defect is
/// statistical, if uniform α is stable while adapted α collapses the defect is in
/// the reallocation. `n_dead` counts channels driven to the 1e-12 floor.
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_alpha_collapse() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let dir = "ee_to_mumu_tata_qcd0";
    let e = &banked[dir];
    eprintln!(
        "── {dir} (MG {:.6e} ± {:.2e}) ──",
        e.sigma_pb, e.sigma_err_pb
    );
    for (label, n_survey, n_iter) in [
        ("uniform-alpha ", 0usize, 0usize),
        ("survey  30k x6", 30_000, 6),
        ("survey 300k x6", 300_000, 6),
    ] {
        for seed in [SEED, 11, 22, 33, 44] {
            let (s, err, chi2, alphas) =
                integrate_with(dir, &e.process, 100_000, 8, seed, n_survey, n_iter);
            let n_dead = alphas.iter().filter(|&&a| a < 1e-9).count();
            let a_max = alphas.iter().cloned().fold(0.0_f64, f64::max);
            eprintln!(
                "  {label} seed {seed:>10}: vg {s:.6e} | rel {:+.2e} | chi2/dof {chi2:9.2} \
                 | nch {:3} dead {n_dead:3} amax {a_max:.3e} | err {err:.2e}",
                s / e.sigma_pb - 1.0,
                alphas.len(),
            );
        }
    }
}

/// Test whether the low-mass photon pole is what destabilises
/// `ee_to_mumu_tata_qcd0`. The run card leaves `mmll = 0`, so the s-channel
/// `gamma* -> l+ l-` invariant is unbounded below and the integrand rises as
/// `1/s_ll^2` toward the edge — while `draw_invariant` gives a zero-width pole a
/// *flat* draw. Raising `mmll` truncates that rise without touching anything
/// else. If the seed instability disappears as `mmll` grows, the flat draw over
/// the photon pole is the cause. The absolute sigma is not comparable to MG here
/// (the cut is different by construction) — only the seed spread is the signal.
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_photon_pole_is_the_instability() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let dir = "ee_to_mumu_tata_qcd0";
    let e = &banked[dir];
    eprintln!("── {dir}: seed spread vs. the mmll floor on the photon pole ──");
    for mmll in [0.0, 5.0, 20.0, 50.0] {
        let mut sigmas = Vec::new();
        let mut worst_chi2: f64 = 0.0;
        for seed in [SEED, 11, 22, 33, 44] {
            let (s, _, chi2, _) = integrate_probe(
                dir,
                &e.process,
                100_000,
                8,
                seed,
                MULTICHANNEL_SURVEY,
                MULTICHANNEL_ITERS,
                Some(mmll),
                None,
            );
            sigmas.push(s);
            worst_chi2 = worst_chi2.max(chi2.0.expect("eight iterations define a χ²/dof"));
        }
        let mean = sigmas.iter().sum::<f64>() / sigmas.len() as f64;
        let lo = sigmas.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = sigmas.iter().cloned().fold(0.0_f64, f64::max);
        eprintln!(
            "  mmll {mmll:5.1} GeV: mean {mean:.4e} | spread hi/lo {:8.2}x \
             | worst chi2/dof {worst_chi2:9.2}",
            hi / lo,
        );
    }
}

/// Walk the VEGAS iteration count for the seeds that collapse, to separate a
/// *sampling* failure from a *grid-adaptation* failure. Iterations are keyed by
/// substream, so running with `niter = 1..N` replays the same first `k`
/// iterations each time and the cumulative estimate exposes the path. A sampler
/// that simply misses a spike shows one bad iteration among good ones (large
/// chi2, estimate recovering); a grid collapsing into a corner shows the estimate
/// walking monotonically away as iterations accumulate. Run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_vegas_iteration_path() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let dir = "ee_to_mumu_tata_qcd0";
    let e = &banked[dir];
    eprintln!("── {dir} (MG {:.6e}) ──", e.sigma_pb);
    for seed in [SEED, 11] {
        eprintln!("  seed {seed}:");
        for niter in 1..=8 {
            let (s, err, chi2, _) = integrate_with(
                dir,
                &e.process,
                100_000,
                niter,
                seed,
                MULTICHANNEL_SURVEY,
                MULTICHANNEL_ITERS,
            );
            eprintln!(
                "    niter {niter}: vg {s:.6e} ± {err:.3e} | rel {:+.2e} | chi2/dof {chi2:9.2}",
                s / e.sigma_pb - 1.0,
            );
        }
    }
}

/// Is the residual collapse VEGAS's grid adaptation, or the multichannel sampler?
///
/// `vegas_alpha` is the grid-damping exponent: at `0` the grid never refines, so
/// the run is a pure multichannel Monte Carlo over the α-adapted combiner with
/// VEGAS reduced to an iteration-averager. If the collapse disappears at
/// `alpha = 0` and returns as `alpha` grows, the defect is grid adaptation
/// (a single grid shared across channels whose coordinates mean different
/// invariants in each), not channel coverage. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_grid_adaptation_is_the_residue() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let dir = "ee_to_mumu_tata_qcd0";
    let e = &banked[dir];
    eprintln!(
        "── {dir} (MG {:.6e}): sigma vs. the VEGAS damping exponent ──",
        e.sigma_pb
    );
    for vegas_alpha in [0.0, 0.5, 1.5] {
        for seed in [SEED, 11, 22, 33, 44] {
            let (s, err, chi2, _) = integrate_probe(
                dir,
                &e.process,
                100_000,
                8,
                seed,
                MULTICHANNEL_SURVEY,
                MULTICHANNEL_ITERS,
                None,
                Some(vegas_alpha),
            );
            eprintln!(
                "  vegas_alpha {vegas_alpha:3.1} seed {seed:>10}: vg {s:.6e} ± {err:.3e} \
                 | rel {:+.2e} | chi2/dof {chi2:9.2}",
                s / e.sigma_pb - 1.0,
            );
        }
    }
}

/// The seeds a row's plan is integrated on: [`HEADROOM_SEEDS`] for a gated row,
/// and [`SEED`] alone for an informational or oracle-layer one.
fn plan_seeds(plan: &Plan) -> &'static [u64] {
    match plan {
        Plan::Gate { .. } => &HEADROOM_SEEDS,
        _ => &[SEED],
    }
}

/// The signed `(pull, relative_deviation)` of a vibegraph integral against a
/// banked value. Signed, because a table of magnitudes hides whether a family of
/// rows leans the same way; the gate asserts on the magnitudes.
fn compare(sigma_vg: f64, err_vg: f64, banked: &BankedSigma) -> (f64, f64) {
    let denom = (err_vg * err_vg + banked.sigma_err_pb * banked.sigma_err_pb).sqrt();
    let pull = (sigma_vg - banked.sigma_pb) / denom;
    let rel = sigma_vg / banked.sigma_pb - 1.0;
    (pull, rel)
}

/// Drive the gate for one banked directory. `Ok(())` on pass, skip, or info;
/// `Err(reason)` only on a failed assertion.
///
/// Every non-skipped row writes its measurement to the report directory,
/// including a failing one: the report is what ran, not what passed.
fn gate_dir(dir: &str, (banked, mg_source): (BankedSigma, Option<String>)) -> Result<(), String> {
    let banked = &banked;
    let clock = Stopwatch::start();
    let plan = plan_for(dir);
    let is_gate_plan = matches!(plan, Plan::Gate { .. });
    let seeds = plan_seeds(&plan);
    let (neval, niter, mode, reason, rel_tol) = match plan {
        Plan::Skip(reason) => {
            eprintln!("[{dir}] SKIP ({reason})");
            return Ok(());
        }
        Plan::Info {
            neval,
            niter,
            reason,
        } => (neval, niter, "info", Some(reason), None),
        Plan::Gate {
            neval,
            niter,
            rel_tol,
        } => (neval, niter, "gate", None, Some(rel_tol)),
        // The oracle layer's rows carry the mode their own bound implies: a row
        // with a tolerance is a gate wherever it runs, and one without is an
        // informational comparison wherever it runs.
        Plan::Long {
            neval,
            niter,
            rel_tol,
            reason,
        } => (
            neval,
            niter,
            if rel_tol.is_some() { "gate" } else { "info" },
            rel_tol.is_none().then_some(reason),
            rel_tol,
        ),
    };

    let mut per_seed = Vec::with_capacity(seeds.len());
    let mut first = None;
    for &seed in seeds {
        let (s, e, c, summary) = integrate_reported(dir, &banked.process, neval, niter, seed);
        let (p, r) = compare(s, e, banked);
        eprintln!(
            "[{dir}]   seed {seed:>10}: vg = {s:.6e} +- {e:.3e} pb | pull = {p:+.2} | \
             rel = {r:+.2e} | integration chi2/dof = {c:.2}"
        );
        per_seed.push(SeedResult {
            seed,
            sigma_pb: s,
            sigma_err_pb: e,
        });
        first.get_or_insert((c, summary));
    }
    let (integration_chi2, subsampler) = first.expect("a plan integrates on one seed or more");
    if is_gate_plan {
        let read: Vec<u64> = per_seed.iter().map(|r| r.seed).collect();
        assert!(
            read.len() >= MIN_GATE_SEEDS && read[0] == SEED,
            "[{dir}] a gated row is read on {MIN_GATE_SEEDS} seeds or more, the gate's seed \
             first; it was read on {read:?}"
        );
    }
    // One seed has no spread, so the cell carries that integration's own χ²/dof;
    // several carry their scatter about the mean, as the report's schema reads it.
    let (sigma_vg, err_vg, chi2) = if per_seed.len() >= 2 {
        let read = combine(&per_seed);
        (read.mean, read.err, read.chi2_per_dof)
    } else {
        (
            per_seed[0].sigma_pb,
            per_seed[0].sigma_err_pb,
            integration_chi2
                .0
                .expect("a plan keeps two iterations or more past its warm-up"),
        )
    };
    let (pull, rel) = compare(sigma_vg, err_vg, banked);
    eprintln!(
        "[{dir}] {} vg = {sigma_vg:.6e} +- {err_vg:.3e} pb ({} seed{}) | MG = {:.6e} +- {:.3e} pb | \
         pull = {pull:+.2}{} | rel = {rel:+.2e} | {} = {chi2:.2} ({neval}x{niter}){}",
        mode.to_uppercase(),
        per_seed.len(),
        if per_seed.len() == 1 { "" } else { "s" },
        banked.sigma_pb,
        banked.sigma_err_pb,
        if PULL_REPORTED_NOT_ASSERTED.contains(&dir) {
            " (reported, not asserted)"
        } else {
            ""
        },
        if per_seed.len() == 1 {
            "chi2/dof"
        } else {
            "seed chi2/dof"
        },
        reason.map(|r| format!("  <{r}>")).unwrap_or_default()
    );

    let asserts_pull = !PULL_REPORTED_NOT_ASSERTED.contains(&dir);
    let failure = rel_tol.and_then(|tol| {
        if asserts_pull && pull.abs() > PULL_LIMIT {
            Some(format!(
                "[{dir}] |pull| = {:.2} exceeds {PULL_LIMIT} \
                 (vg {sigma_vg:.6e} +- {err_vg:.3e} vs MG {:.6e} +- {:.3e})",
                pull.abs(),
                banked.sigma_pb,
                banked.sigma_err_pb
            ))
        } else if rel.abs() > tol {
            Some(format!(
                "[{dir}] relative deviation {rel:+.2e} exceeds tol {tol:.2e} \
                 (vg {sigma_vg:.6e} vs MG {:.6e})",
                banked.sigma_pb
            ))
        } else {
            None
        }
    });

    let mut row = IntegralsRow::new(dir, &banked.process, mode);
    row.status = match (mode, &failure) {
        ("gate", None) => "pass",
        ("gate", Some(_)) => "fail",
        _ => "info",
    };
    row.sigma_vg_pb = sigma_vg;
    row.sigma_vg_err_pb = err_vg;
    row.sigma_mg_pb = banked.sigma_pb;
    row.sigma_mg_err_pb = banked.sigma_err_pb;
    row.pull = pull;
    row.rel = rel;
    row.chi2_dof = chi2;
    row.seeds = per_seed.iter().map(|r| r.seed).collect();
    row.per_seed = per_seed;
    row.neval = neval;
    row.niter = niter;
    row.subsampler = subsampler;
    row.note = match (reason, mg_source) {
        (Some(r), Some(m)) => Some(format!("{r}; {m}")),
        (r, m) => r.map(str::to_string).or(m),
    };
    row.duration_s = Some(clock.seconds());
    row.write();

    match failure {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Every gated row is integrated on the gate's five seeds, the gate's seed first,
/// and every other integrated row on that seed alone. A gate that went back to
/// one seed would read one draw of each row, and every row the same draw.
#[test]
fn every_gated_row_is_read_on_five_seeds() {
    let text = std::fs::read_to_string(reference_path()).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");
    let mut gated = 0usize;
    for dir in banked.keys() {
        let plan = plan_for(dir);
        let seeds = plan_seeds(&plan);
        if matches!(plan, Plan::Gate { .. }) {
            gated += 1;
            let distinct: BTreeSet<u64> = seeds.iter().copied().collect();
            assert!(
                seeds.len() >= MIN_GATE_SEEDS && distinct.len() == seeds.len() && seeds[0] == SEED,
                "[{dir}] gated on {seeds:?}"
            );
        } else {
            assert_eq!(seeds, [SEED], "[{dir}]");
        }
    }
    assert!(gated > 0, "no gated row in the reference");
}

/// A row the bundle does not carry may be absent; a row it carries may not.
///
/// The two halves are the whole of the declared-absent rule, and each is the
/// other's control: without the first, a checkout that fetched the pinned bundle
/// fails on a run the bundle never promised it, and without the second, a genuinely
/// incomplete environment passes silently. The gate's own iteration is what
/// consumes [`run_presence`], so it is exercised here directly rather than by
/// arranging a work area.
///
/// The declared-absent sets are built here rather than read from the manifest.
/// Reading them would tie the rule's coverage to whether some row happens to be
/// awaiting a bundle right now — which is a transient state, empty between a
/// re-cut and the next banked run, and the whole rule would then go untested
/// exactly when the manifest is tidiest. Every classification is reachable from
/// constructed inputs, so none of them is.
#[test]
fn a_row_the_bundle_does_not_carry_may_be_absent() {
    // Absent, and named by no row: not exempt from anything. The manifest's own
    // set is the input here, so a row that silently appeared in it would show up
    // as this arm failing.
    let unbundled = common::manifest::unbundled_rows();
    assert!(
        matches!(
            run_presence("no-such-run-directory", &unbundled),
            RunPresence::Missing
        ),
        "a directory no manifest row names is not exempt from anything"
    );

    // Absent and declared absent: passed over.
    let absent_and_declared: BTreeSet<String> =
        std::iter::once("no-such-run-directory".to_string()).collect();
    assert!(
        matches!(
            run_presence("no-such-run-directory", &absent_and_declared),
            RunPresence::AwaitingBundle
        ),
        "a row the manifest marks bundled = false may be absent"
    );

    // Present beats declared-absent: a machine that has the run measures it rather
    // than passing over it. `uux_to_mumu` is in the bundle, so this arm runs in
    // every environment the banked layer runs in — including a fetching checkout,
    // where a row-dependent version of this check would have had nothing to look at.
    let present_but_declared_absent: BTreeSet<String> =
        std::iter::once("uux_to_mumu".to_string()).collect();
    assert!(
        matches!(
            run_presence("uux_to_mumu", &present_but_declared_absent),
            RunPresence::Present
        ),
        "a run that is on this machine must be measured whatever the manifest says \
         about the bundle"
    );
}

/// The other half, as the failure it has to stay: a missing run the bundle *does*
/// carry is an incomplete environment and says so.
#[test]
#[should_panic(expected = "needs a banked run card")]
fn a_row_the_bundle_carries_may_not_be_absent() {
    let unbundled = common::manifest::unbundled_rows();
    match run_presence("uux_to_mumu_but_misspelt", &unbundled) {
        RunPresence::Missing => vibegraph::validation::require(
            "sigma_gate_matches_madgraph",
            "a banked run card",
            "uux_to_mumu_but_misspelt",
        ),
        other => panic!(
            "a bundled row's missing run classified as {}",
            match other {
                RunPresence::Present => "present",
                RunPresence::AwaitingBundle => "awaiting the bundle",
                RunPresence::Missing => unreachable!(),
            }
        ),
    }
}

/// Draws the coverage sweep is measured over. Flat, so every accepted point is an
/// independent chance for the bound to have renounced something the cuts keep.
const COVERAGE_DRAWS: usize = 100_000;

/// How far the control pushes each rung's transfer bound out beyond the scale the
/// cuts imply. Two orders: the bound ladder measured on this crate's ladder cuts
/// first loses fiducial phase space at a hundred times the cut scale, so a control
/// at that factor is the nearest one that has to fire.
const CONTROL_BOUND_FACTOR: f64 = 100.0;

/// Every gated process whose peripheral channels are bounded still reaches
/// everywhere its own cuts accept.
///
/// [`Cuts::spacelike_floor`] does two things to a peripheral channel. It floors the
/// propagator pole, which enters the draw and the density alike and so only
/// reshapes the sampling; and it bounds each rung's transfer at `t ≤ −floor`, which
/// narrows the channel's *support* — above the bound the density is an exact zero.
/// A set of narrowed channels integrates the right thing only if between them they
/// still cover everywhere the integrand lives, and the bound's `pT_min²` argument
/// is a proof only up to three outgoing legs. Past that it is a scale, so coverage
/// is measured here per process rather than inherited from the process it was first
/// measured on.
///
/// The measurement is on the sharpest available integrand, the cut indicator
/// itself, over flat RAMBO: every drawn point the cuts accept must be reachable by
/// some channel. A process whose set keeps an unbounded member — an s-channel or
/// contact diagram, whose tree spans the whole final state — passes that trivially,
/// so the count of points only a bounded channel reaches is reported beside it and
/// is what says whether the process constrains anything.
/// The integration channels are MadGraph's own, counted from the very run each row
/// is compared against.
///
/// `coloramps.inc` declares `ICOLAMP(maxflows, nconfigs, nsubproc)`. On a process
/// directory holding one subprocess those leading dimensions are the colour-flow
/// count and the number of integration configurations MadEvent runs — the channel
/// set the multichannel sampler here is built on, and the columns its colour draw
/// is masked with. They come from MadGraph's own exporter rather than from a dump
/// this repository asked it for, so a channel set that drifted from
/// `IdentifyConfigTag` fails here whether or not the per-process amplitude tables
/// were regenerated with it. The committed `validation/madgraph/configs.json`
/// carries them (`extract_configs.py`, the same route as `diagrams.json`), which
/// is what lets the check run on a checkout holding the reference bundle rather
/// than a MadGraph work area — the bundle carries no generated Fortran beyond
/// the two files the other gates parse.
///
/// Only single-subprocess directories take part: a grouped one writes one
/// `nconfigs` over the whole group, which no single subprocess's diagrams
/// determine, and the extractor leaves those rows out.
#[test]
fn the_channel_count_is_madgraphs_configuration_count() {
    #[derive(Deserialize)]
    struct Dims {
        flows: usize,
        configs: usize,
    }
    // The process string of every single-subprocess row: the amplitude rows carry
    // one in their `mg_amplitude` table, the rest in the sigma reference.
    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    let mut processes = common::manifest::mg_amplitude_processes();
    for (dir, e) in &banked {
        processes
            .entry(dir.clone())
            .or_insert_with(|| e.process.clone());
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/madgraph/configs.json");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    let counts: BTreeMap<String, Dims> = serde_json::from_str(&text).unwrap();
    let mut checked = 0usize;
    for (dir, dims) in &counts {
        let process = processes.get(dir).unwrap_or_else(|| {
            panic!("[{dir}] in configs.json but in no table that names its process")
        });
        let model = row_model(dir);
        let sets = common::generate_with(process, model.as_ref());
        let non_empty: Vec<_> = sets.iter().filter(|s| !s.diagrams.is_empty()).collect();
        assert_eq!(
            non_empty.len(),
            1,
            "[{dir}] the enumeration produced several subprocesses"
        );
        let evaluator = AmplitudeEvaluator::compile(non_empty[0], model.as_ref())
            .unwrap_or_else(|err| panic!("[{dir}] compile: {err}"));
        assert_eq!(
            (evaluator.n_flows(), evaluator.n_configs()),
            (dims.flows, dims.configs),
            "[{dir}] (NCOLOR, integration configurations) against MadGraph's own \
             ICOLAMP declaration"
        );
        println!(
            "{dir}: {} diagrams -> {} integration configurations over {} colour flows, \
             MadGraph's own count",
            non_empty[0].diagrams.len(),
            dims.configs,
            dims.flows,
        );
        checked += 1;
    }
    assert!(
        checked >= 30,
        "only {checked} banked runs carried a single-subprocess ICOLAMP declaration"
    );
}

///
/// The control is the second half. The same channels with every bound pushed out by
/// [`CONTROL_BOUND_FACTOR`] have to *lose* accepted points somewhere, or the pass
/// above is a property of the cuts rather than of where the bound sits.
#[test]
fn every_bounded_channel_set_covers_its_own_fiducial_region() {
    use vibegraph::phasespace::rng::SubStream;
    use vibegraph::phasespace::{Channel, DiagramChannel, PhaseSpaceMap, RamboChannel};

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    let unbundled = common::manifest::unbundled_rows();
    let mut bounded_processes = 0usize;
    let mut control_fired = 0usize;
    let mut constraining = 0usize;
    let mut awaiting = 0usize;
    for (dir, entry) in &banked {
        // Every row this suite integrates, gated or informational — an unenforced
        // cross section is drawn through the same channel set and would inherit the
        // same bias if the bound renounced something the cuts keep.
        if matches!(plan_for(dir), Plan::Skip(_)) {
            continue;
        }
        match run_presence(dir, &unbundled) {
            RunPresence::Present => {}
            RunPresence::AwaitingBundle => {
                eprintln!("[{dir}] awaiting the bundle: no run on this machine, nothing to cover");
                awaiting += 1;
                continue;
            }
            RunPresence::Missing => vibegraph::validation::require(
                "every_bounded_channel_set_covers_its_own_fiducial_region",
                "a banked run card",
                dir,
            ),
        }
        let run_card = RunCard::parse_file(&output_dir().join(dir).join("Cards/run_card.dat"))
            .expect("banked run card parses");
        let model = row_model(dir);
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &param_card(dir)).unwrap();
        let sets = common::generate_with(&entry.process, model.as_ref());
        let evals = compile_subprocesses(&sets, &model, &evaluated).expect("compile subprocesses");
        let rep = &evals[0];
        let legs = process_external_legs(rep, &model, &evaluated);
        let fixed_beams = FixedBeams::from_run_card(&run_card, &legs);
        let sqrt_s = fixed_beams.sqrt_s();
        let cuts = Cuts::compile(&run_card, &legs).expect("run card cuts compile");
        let floor = cuts.spacelike_floor();

        let particles = rep.external_particles();
        let n_in = rep.n_in();
        let masses: Vec<f64> = particles[n_in..]
            .iter()
            .map(|&id| evaluated.mass(id))
            .collect();
        let beams: Vec<LorentzVector<f64>> = fixed_beams.momenta().to_vec();

        let diagrams: Vec<_> = sets
            .iter()
            .flat_map(|s| s.diagrams.iter().cloned())
            .collect();
        let build = |cap: Option<f64>| -> Vec<DiagramChannel<f64>> {
            channel_diagrams(&diagrams, &evaluated)
                .into_iter()
                .map(|d| {
                    let ch = DiagramChannel::from_diagram_regulated(d, &evaluated, sqrt_s, floor);
                    match cap {
                        Some(t_max) => ch.with_fiducial_t_max(t_max),
                        None => ch,
                    }
                })
                .collect()
        };
        let channels = build(None);
        let peripheral = channels
            .iter()
            .filter(|c| !c.spine_poles().is_empty())
            .count();
        if floor == 0.0 || peripheral == 0 {
            eprintln!(
                "[{dir}] floor {floor} GeV², {peripheral} of {} channels peripheral: \
                 nothing bounded, nothing to cover",
                channels.len()
            );
            continue;
        }
        let widened = build(Some(-floor * CONTROL_BOUND_FACTOR));

        let flat = RamboChannel::new(sqrt_s, masses.clone());
        let mut stream = SubStream::from_stream(SEED, 0xC0FE);
        let mut ext = beams.clone();
        let (mut fiducial, mut reachable, mut only_bounded, mut reachable_wide) = (0, 0, 0, 0);
        for _ in 0..COVERAGE_DRAWS {
            let u = stream.uniforms::<f64>(flat.ndim());
            let p = flat.sample(&u).momenta;
            ext.truncate(n_in);
            ext.extend_from_slice(&p);
            if !cuts.pass(&ext) {
                continue;
            }
            fiducial += 1;
            let hit = |set: &[DiagramChannel<f64>]| set.iter().any(|c| c.density(&p) > 0.0);
            if hit(&channels) {
                reachable += 1;
            }
            if !channels
                .iter()
                .any(|c| c.spine_poles().is_empty() && c.density(&p) > 0.0)
            {
                only_bounded += 1;
            }
            if hit(&widened) {
                reachable_wide += 1;
            }
        }
        eprintln!(
            "[{dir}] floor {floor:.0} GeV², {peripheral}/{} channels peripheral: {fiducial} of \
             {COVERAGE_DRAWS} draws accepted, {reachable} reachable ({only_bounded} of them only \
             by a bounded channel); at {CONTROL_BOUND_FACTOR:.0}x the bound, {reachable_wide}",
            channels.len()
        );
        assert!(
            fiducial > 0 && fiducial < COVERAGE_DRAWS,
            "[{dir}] the cut indicator is not selecting a proper subregion, so coverage \
             here would be vacuous"
        );
        assert_eq!(
            fiducial,
            reachable,
            "[{dir}] the bounded channel set leaves {} accepted point(s) unreachable, so its \
             densities cannot normalise a combiner over the fiducial region",
            fiducial - reachable
        );
        bounded_processes += 1;
        if only_bounded > 0 {
            constraining += 1;
        }
        if reachable_wide < fiducial {
            control_fired += 1;
        }
    }

    eprintln!(
        "coverage: {bounded_processes} bounded process(es), {constraining} of them with points \
         no unbounded channel reaches, control fires on {control_fired}; {awaiting} row(s) \
         awaiting the bundle"
    );
    assert!(
        bounded_processes > 0,
        "no process builds a bounded peripheral channel, so this measures nothing"
    );
    // Coverage above is asserted per process regardless. What the two checks below
    // add is that the assertion is not vacuous — that some process has accepted
    // points only a *bounded* channel reaches, and that moving the bound would lose
    // them. Only a process whose whole channel set is peripheral shows that, and on
    // this reference set exactly one does. A checkout the bundle has not yet reached
    // that row on cannot demonstrate it, and is told so rather than passing quietly;
    // a checkout that has every row must.
    if constraining == 0 && awaiting > 0 {
        eprintln!(
            "coverage: no available process has points only a bounded channel reaches, so the \
             bound's non-vacuity rests on the {awaiting} row(s) this checkout does not have yet"
        );
        return;
    }
    assert!(
        constraining > 0,
        "every accepted point is reachable by an unbounded channel on every process, so the \
         coverage pass says nothing about the bound"
    );
    assert!(
        control_fired > 0,
        "pushing every bound out by {CONTROL_BOUND_FACTOR}x loses no accepted point anywhere, \
         so the coverage check cannot see where the bound sits"
    );
}

#[test]
fn sigma_gate_matches_madgraph() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path)
        .unwrap_or_else(|e| panic!("missing sigma reference {}: {e}", ref_path.display()));
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    if !output_dir().exists() {
        vibegraph::validation::require(
            "sigma_gate_matches_madgraph",
            "the banked MadGraph work area",
            output_dir().display(),
        );
    }

    let unbundled = common::manifest::unbundled_rows();
    let mut failures = Vec::new();
    let mut asserted = 0usize;
    let mut awaiting = Vec::new();
    let mut long = Vec::new();
    for (dir, entry) in &banked {
        match run_presence(dir, &unbundled) {
            RunPresence::Present => {}
            RunPresence::AwaitingBundle => {
                eprintln!(
                    "[{dir}] AWAITING BUNDLE (the manifest marks this row bundled = false and \
                     this checkout does not have its run, so no cell is written for it)"
                );
                awaiting.push(dir.as_str());
                continue;
            }
            RunPresence::Missing => vibegraph::validation::require(
                "sigma_gate_matches_madgraph",
                "a banked run card",
                dir,
            ),
        }
        if plan_for(dir).is_long() {
            eprintln!(
                "[{dir}] LONG TIER (measured by the oracle layer's own driver: \
                 pixi run validate-sigma-2to6)"
            );
            long.push(dir.as_str());
            continue;
        }
        if matches!(plan_for(dir), Plan::Gate { .. }) {
            asserted += 1;
        } else {
            // An exemption on a row that is not gated asserts nothing and hides
            // that it asserts nothing.
            assert!(
                !PULL_REPORTED_NOT_ASSERTED.contains(&dir.as_str()),
                "[{dir}] is exempt from the pull bound but is not a gated row"
            );
        }
        if let Err(e) = gate_dir(dir, entry.madevent_reference(dir)) {
            failures.push(e);
        }
    }

    eprintln!(
        "sigma gate: {asserted} process(es) asserted against banked MadGraph sigma, \
         {} awaiting the bundle ({}), {} in the oracle layer ({})",
        awaiting.len(),
        if awaiting.is_empty() {
            "none".to_string()
        } else {
            awaiting.join(", ")
        },
        long.len(),
        if long.is_empty() {
            "none".to_string()
        } else {
            long.join(", ")
        }
    );
    // A row passed over above writes no cell, so a reference whose runs had all gone
    // missing would leave this gate asserting nothing at all and still passing.
    assert!(
        asserted > 0,
        "no banked run on this machine is asserted, so the sigma gate measured nothing"
    );
    assert!(
        failures.is_empty(),
        "sigma gate failures:\n{}",
        failures.join("\n")
    );
}

/// The oracle layer's half of the same comparison: every [`Plan::Long`] row,
/// through the same [`gate_dir`] and on whatever bound its own plan carries.
///
/// Ignored in the banked suite and driven by `pixi run validate-sigma-2to6`,
/// which is the only difference between this and [`sigma_gate_matches_madgraph`].
/// It writes its rows' `integrals` cells the way every other cell is written, so
/// a report collated after this task ran carries them as measurements and one
/// collated without it carries them as awaiting the layer — a filled cell here is
/// a run somebody made, never a tier inferred from a manifest.
///
/// The banked half is what keeps the split honest: it passes these rows over by
/// name and says so, so a row that quietly stopped being measured anywhere would
/// show up as a missing cell rather than as silence.
#[test]
#[ignore]
fn the_long_tier_sigma_rows_match_madgraph() {
    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path)
        .unwrap_or_else(|e| panic!("missing sigma reference {}: {e}", ref_path.display()));
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    let unbundled = common::manifest::unbundled_rows();
    let mut failures = Vec::new();
    let mut asserted = 0usize;
    for (dir, entry) in &banked {
        if !plan_for(dir).is_long() {
            continue;
        }
        match run_presence(dir, &unbundled) {
            RunPresence::Present => {}
            RunPresence::AwaitingBundle => {
                eprintln!("[{dir}] AWAITING BUNDLE (no run on this machine, no cell written)");
                continue;
            }
            RunPresence::Missing => vibegraph::validation::require(
                "the_long_tier_sigma_rows_match_madgraph",
                "a banked run card",
                dir,
            ),
        }
        asserted += 1;
        if let Err(e) = gate_dir(dir, entry.madevent_reference(dir)) {
            failures.push(e);
        }
    }

    eprintln!("long-tier sigma: {asserted} process(es) measured against banked MadGraph sigma");
    assert!(
        asserted > 0 || banked.keys().all(|d| !plan_for(d).is_long()),
        "no long-tier row was measured, so this driver wrote nothing the report can read"
    );
    assert!(
        failures.is_empty(),
        "long-tier sigma failures:\n{}",
        failures.join("\n")
    );
}

/// The per-diagram channel set a row's multichannel mixture is built from, and the
/// spacelike floor it was regulated at.
///
/// Mirrors [`with_integrand`]'s channel construction exactly — same run card, same
/// param card, same generated diagrams, same [`Cuts::spacelike_floor`] regulator
/// and the same cut-implied timelike floors — while
/// skipping the amplitude compilation, which the map does not depend on. The
/// external-leg identities the cut compiler classifies are read off the generated
/// diagram rather than off an evaluator; `from_diagram_regulated` reads the
/// outgoing masses from the same `legs` slice, so the two sides cannot disagree
/// about which leg is which.
fn channel_set(dir: &str, process: &str) -> (Vec<vibegraph::phasespace::DiagramChannel<f64>>, f64) {
    use vibegraph::cuts::ExternalLeg;
    use vibegraph::phasespace::DiagramChannel;

    let card_path = output_dir().join(dir).join("Cards/run_card.dat");
    let run_card = RunCard::parse_file(&card_path).expect("real run card parses");
    let model = row_model(dir);
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &param_card(dir)).unwrap();

    let sets = common::generate_with(process, model.as_ref());
    let diagrams: Vec<_> = sets
        .iter()
        .flat_map(|s| s.diagrams.iter().cloned())
        .collect();
    assert!(!diagrams.is_empty(), "[{dir}] generated no diagrams");

    let reference: Vec<_> = diagrams[0].legs.iter().map(|l| l.particle).collect();
    for d in &diagrams {
        let seq: Vec<_> = d.legs.iter().map(|l| l.particle).collect();
        assert_eq!(
            seq, reference,
            "[{dir}] the row's diagrams do not share one external-leg sequence, \
             so one cut filter cannot serve them"
        );
    }
    let legs: Vec<ExternalLeg> = diagrams[0]
        .legs
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let pdg = model.particle(l.particle).pdg_code as i32;
            let mass = evaluated.mass(l.particle);
            if i < diagrams[0].n_in {
                ExternalLeg::incoming(pdg, mass)
            } else {
                ExternalLeg::outgoing(pdg, mass)
            }
        })
        .collect();
    let sqrt_s = FixedBeams::from_run_card(&run_card, &legs).sqrt_s();
    let cuts = Cuts::compile(&run_card, &legs)
        .unwrap_or_else(|e| panic!("[{dir}] run card activates a cut vibegraph cannot apply: {e}"));
    let floor = cuts.spacelike_floor();

    let built = channel_diagrams(&diagrams, &evaluated)
        .into_iter()
        .map(|d| {
            DiagramChannel::from_diagram_regulated(d, &evaluated, sqrt_s, floor)
                .with_timelike_floors(&|slots| cuts.timelike_floor(slots))
        })
        .collect();
    (built, floor)
}

/// How many *distinct maps* a row's per-diagram channel set actually contains, and
/// whether the structural key that counts them is the density's own determinant.
///
/// The multichannel mixture carries one channel per diagram — hundreds on a
/// `2 -> 6` row — but the map a channel draws through is a function of its
/// subsystem tree, its poles and its regulator, not of the diagram it was read
/// off. Diagrams differing only by an internal flavour at equal mass therefore
/// build the *same* density, and a mixture term `α_j g_j + α_k g_k` with
/// `g_j = g_k` is exactly `(α_j + α_k) g_j`: the duplicate costs a density
/// evaluation, a per-iteration sample floor and a share of the grid training, and
/// buys nothing. This counts what that costs before anything is built to fix it.
///
/// The key ([`DiagramChannel::map_key`]) is checked against the density in both
/// directions rather than assumed:
///
/// - *exhaustively within each class*, every member's density is compared bit for
///   bit against its class representative at every probe point. Same construction
///   on same inputs is deterministic, so anything but bitwise equality means the
///   key is missing a determinant of the map.
/// - *exhaustively across classes*, every pair of representatives is checked for a
///   point where the two densities differ. A pair agreeing everywhere would be a
///   split the key makes and the density does not — conservative for a merge, but
///   worth knowing.
///
/// Probe points are drawn from the channels themselves, so each lands inside at
/// least one channel's support; the count of points where a compared pair is
/// non-zero is reported, since a comparison over an all-zero column would be
/// vacuous.
///
/// Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_channel_dedup_census() {
    use rand::Rng;
    use std::collections::BTreeMap;
    use vibegraph::phasespace::{Channel, PhaseSpaceMap};

    const POINTS: usize = 64;

    let ref_path = reference_path();
    let text = std::fs::read_to_string(&ref_path).expect("sigma reference readable");
    let banked: BTreeMap<String, BankedSigma> =
        serde_json::from_str(&text).expect("sigma_reference.json parses");

    for (dir, entry) in &banked {
        let clock = Stopwatch::start();
        let (built, floor) = channel_set(dir, &entry.process);
        let build_s = clock.seconds();

        let mut classes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, ch) in built.iter().enumerate() {
            classes.entry(ch.map_key()).or_default().push(i);
        }
        // In channel order, so timing the sum over representatives against the sum
        // over everything compares two forward walks rather than charging the
        // shorter one for a scattered access pattern.
        let mut reps: Vec<usize> = classes.values().map(|m| m[0]).collect();
        reps.sort_unstable();

        let mut sizes: BTreeMap<usize, usize> = BTreeMap::new();
        for members in classes.values() {
            *sizes.entry(members.len()).or_default() += 1;
        }
        let histogram: Vec<String> = sizes
            .iter()
            .rev()
            .map(|(size, count)| format!("{count}x{size}"))
            .collect();

        // A run's record carries one `ChannelSampler` per channel, and it reads the
        // channel's spacelike line list — which the density does not. Classes whose
        // members disagree there have no single composition to record, so a merge
        // owes the artifact a rule rather than a copy.
        let split_records = classes
            .values()
            .filter(|members| {
                let first = ChannelSampler::of(&built[members[0]]);
                members[1..]
                    .iter()
                    .any(|&m| ChannelSampler::of(&built[m]) != first)
            })
            .count();

        // Probe points, one per channel taken round-robin so the set spans every
        // class's own support rather than one channel's.
        let mut rng = ChaCha8Rng::seed_from_u64(SEED);
        let points: Vec<Vec<LorentzVector<f64>>> = (0..POINTS)
            .map(|k| {
                let ch = &built[reps[k % reps.len()]];
                let u: Vec<f64> = (0..ch.ndim()).map(|_| rng.random::<f64>()).collect();
                ch.sample(&u).momenta
            })
            .collect();

        // Within a class: every member against its representative, bit for bit.
        let mut mismatches = 0usize;
        let mut compared = 0usize;
        let mut live = 0usize;
        for members in classes.values() {
            let rep = &built[members[0]];
            for &m in &members[1..] {
                compared += 1;
                let other = &built[m];
                for p in &points {
                    let a = rep.density(p);
                    let b = other.density(p);
                    if a.to_bits() != b.to_bits() {
                        mismatches += 1;
                        break;
                    }
                }
                if points.iter().any(|p| rep.density(p) != 0.0) {
                    live += 1;
                }
            }
        }

        // Across classes: every pair of representatives needs a point that
        // separates it, or the key split a map the density does not.
        let mut pairs = 0usize;
        let mut inseparable = 0usize;
        for (a, &i) in reps.iter().enumerate() {
            for &j in &reps[a + 1..] {
                pairs += 1;
                let (ci, cj) = (&built[i], &built[j]);
                if points
                    .iter()
                    .all(|p| ci.density(p).to_bits() == cj.density(p).to_bits())
                {
                    inseparable += 1;
                }
            }
        }

        // What the merge would actually save per point: the combiner's `Σⱼ gⱼ`
        // over every channel against the same sum over one member per class. Timed
        // as the minimum over rounds, so a co-scheduled process inflates a round
        // rather than the figure.
        const ROUNDS: usize = 5;
        let sum_over = |idx: &[usize]| -> f64 {
            let mut best = f64::INFINITY;
            for _ in 0..ROUNDS {
                let timer = Stopwatch::start();
                let mut acc = 0.0f64;
                for p in &points {
                    for &j in idx {
                        acc += built[j].density(p);
                    }
                }
                std::hint::black_box(acc);
                best = best.min(timer.seconds());
            }
            best * 1e6 / points.len() as f64
        };
        let all: Vec<usize> = (0..built.len()).collect();
        let (us_all, us_reps) = (sum_over(&all), sum_over(&reps));

        eprintln!(
            "[{dir}] {:5} channels -> {:4} classes ({:.2}x) | floor {floor:8.1} GeV^2 | \
             sizes {} | within-class {compared} pairs, {mismatches} density mismatch, \
             {live} with a non-zero column | across-class {pairs} pairs, \
             {inseparable} inseparable | {split_records} classes with a split sampler record | \
             density sum {us_all:7.2} -> {us_reps:7.2} us/point | \
             floor {} -> {} evals/iter | build {build_s:5.1} s",
            built.len(),
            classes.len(),
            built.len() as f64 / classes.len() as f64,
            histogram.join(" "),
            built.len() * vibegraph::budget::MIN_CHANNEL_NEVAL,
            classes.len() * vibegraph::budget::MIN_CHANNEL_NEVAL,
        );
    }
}

// ───────────── the process-line restrictions and polarized legs ─────────────

/// `validation/madgraph/grammar_sigma_reference.json`: MadEvent's cross sections
/// for `> A`, `$$ A` and polarized-leg process lines beside the unrestricted
/// processes they are subsets of, one run per `iseed`.
#[derive(Deserialize)]
struct SeededReference {
    mg_version: String,
    rows: BTreeMap<String, SeededRow>,
}

#[derive(Deserialize)]
struct SeededRow {
    process: String,
    run_card: String,
    overrides: String,
    runs: Vec<SeededRun>,
}

#[derive(Deserialize)]
struct SeededRun {
    iseed: u64,
    sigma_pb: f64,
    err_pb: f64,
}

fn grammar_reference() -> SeededReference {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/madgraph/grammar_sigma_reference.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("grammar_sigma_reference.json parses")
}

/// A seeded estimate as the manifest's seed policy reads it ([`combine`]): the
/// seeds' unweighted mean, with an error no smaller than their spread allows.
fn policy_mean(values: &[(f64, f64)]) -> (f64, f64) {
    let read = combine(values);
    (read.mean, read.err)
}

/// Integration seeds per grammar entry on this side.
const GRAMMAR_SEEDS: [u64; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/// Points per iteration and iterations for every grammar entry.
///
/// Set from a twenty-seed sweep per entry at a quarter, one, four and sixteen
/// times 40 000 × 6 (`probe_grammar_seed_sweep`), each rung read under the seed
/// policy. No entry's mean moves with budget. What does is
/// `e+ e- > e+ e- $$ z`'s scatter: 157.63 ± 0.23, 157.43 ± 0.12, 157.58 ± 0.05
/// and 157.55 ± 0.03 pb, with seed χ²/dof 3.84 and 2.01 on the two lower rungs
/// against 1.23 and 1.53 above. That is an under-sampled region at low budget —
/// a seed that misses it reads low *and* quotes a small error, which is what the
/// scatter sees and an unweighted mean does not reward — the same way MadEvent's
/// own seeds of this process miss it (one of its five reads 156.48 where the
/// other four read 157.26–157.53). Four times the base budget is the lowest rung
/// whose seeds scatter as they quote, and it costs a fraction of a second per
/// seed on these 2 → 2 rows.
const GRAMMAR_NEVAL: usize = 160_000;
const GRAMMAR_NITER: usize = 6;

/// One reference row of [`grammar_reference`] and the manifest row whose
/// `integrals` cell it is written under.
struct GrammarEntry {
    /// Key in `grammar_sigma_reference.json`.
    reference: &'static str,
    /// The manifest row. Its banked run is one of MadEvent's runs of the
    /// restricted process on the card MadGraph generates for it, so its `Cards/`
    /// are the run and parameter cards the seeded reference ran on; the
    /// unrestricted control of the same final state ran on the same generated
    /// card, which is checked against the reference's overrides before use.
    row: &'static str,
    /// `None` for the row's own process; the unrestricted control's label
    /// otherwise.
    variant: Option<&'static str>,
}

const GRAMMAR_ENTRIES: [GrammarEntry; 7] = [
    GrammarEntry {
        reference: "ee_z_only",
        row: "ee_to_mumu_zonly",
        variant: None,
    },
    GrammarEntry {
        reference: "ee_mumu",
        row: "ee_to_mumu_zonly",
        variant: Some("unrestricted"),
    },
    GrammarEntry {
        reference: "ee_no_sz",
        row: "ee_to_ee_nsz",
        variant: None,
    },
    GrammarEntry {
        reference: "ee_ee",
        row: "ee_to_ee_nsz",
        variant: Some("unrestricted"),
    },
    GrammarEntry {
        reference: "wp0_wm",
        row: "ee_to_wp0wm",
        variant: None,
    },
    GrammarEntry {
        reference: "wpt_wm",
        row: "ee_to_wp0wm",
        variant: Some("transverse"),
    },
    GrammarEntry {
        reference: "wp_wm",
        row: "ee_to_wp0wm",
        variant: Some("unpolarized"),
    },
];

/// The seed mean against MadEvent's, in combined standard errors.
const GRAMMAR_MEAN_PULL_LIMIT: f64 = 3.0;
/// Any one seed against MadEvent's mean.
const GRAMMAR_SEED_PULL_LIMIT: f64 = 4.0;
/// This side's seeds about their own unweighted mean. Nine degrees of freedom
/// put the 0.1% and 99.9% points of χ²/dof at 0.13 and 3.10.
const GRAMMAR_SEED_CHI2_RANGE: (f64, f64) = (0.13, 3.1);

/// Assert the bundled row's run card is the one the reference names: MadGraph's
/// generated card with the reference's own overrides.
fn check_grammar_card(entry: &GrammarEntry, row: &SeededRow) {
    assert_eq!(
        row.run_card, "generated default",
        "[{}] the reference ran on a card other than MadGraph's generated one",
        entry.reference
    );
    // Five distinct seeds, the policy's floor: a generator that formatted every
    // seed alike would bank one run five times and a spread of zero.
    let seeds: BTreeSet<u64> = row.runs.iter().map(|r| r.iseed).collect();
    assert!(
        seeds.len() == row.runs.len() && seeds.len() >= 5,
        "[{}] {} runs over {} distinct seeds",
        entry.reference,
        row.runs.len(),
        seeds.len()
    );
    let card = RunCard::parse_file(&output_dir().join(entry.row).join("Cards/run_card.dat"))
        .unwrap_or_else(|e| panic!("[{}] run card: {e}", entry.row));
    for pair in row.overrides.split(';').filter(|kv| !kv.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap();
        let value: f64 = value.parse().unwrap();
        let banked = match key {
            "ebeam1" => card.ebeam1,
            "ebeam2" => card.ebeam2,
            "nevents" => card.int("nevents") as f64,
            other => panic!("[{}] no check for the override {other}", entry.reference),
        };
        assert_eq!(
            banked, value,
            "[{}] {key} is {banked} on {}'s card and {value} in the reference",
            entry.reference, entry.row
        );
    }
}

/// This side's seeds of one grammar entry.
struct GrammarMeasurement {
    per_seed: Vec<(f64, f64)>,
    subsampler: Vec<ChannelSummary>,
}

impl GrammarMeasurement {
    fn take(entry: &GrammarEntry, process: &str) -> Self {
        let mut subsampler = Vec::new();
        let per_seed = GRAMMAR_SEEDS
            .iter()
            .map(|&seed| {
                let (s, e, _, summary) =
                    integrate_reported(entry.row, process, GRAMMAR_NEVAL, GRAMMAR_NITER, seed);
                if subsampler.is_empty() {
                    subsampler = summary;
                }
                (s, e)
            })
            .collect();
        GrammarMeasurement {
            per_seed,
            subsampler,
        }
    }

    fn mean(&self) -> (f64, f64) {
        policy_mean(&self.per_seed)
    }
}

/// MadEvent's seeds of a reference row, read by the manifest's seed policy.
fn madevent_seeds(row: &SeededRow) -> (f64, f64) {
    let runs: Vec<(f64, f64)> = row.runs.iter().map(|r| (r.sigma_pb, r.err_pb)).collect();
    policy_mean(&runs)
}

/// MadEvent's side of one grammar entry: `((mean, err), χ²/dof, seeds, source)`.
///
/// The restricted process is a manifest row, so the bundle may carry a seed
/// record for it ([`common::seed_record`]), which is then what is read. A control
/// (the unrestricted or other-polarization process beside it) is no manifest row
/// and is always read from `grammar_sigma_reference.json`.
fn grammar_madevent(entry: &GrammarEntry, row: &SeededRow) -> ((f64, f64), f64, usize, String) {
    if entry.variant.is_none() {
        if let Some(seeded) = common::seed_record::reference(&output_dir(), entry.row) {
            return (
                (seeded.mean(), seeded.err()),
                seeded.read.chi2_per_dof,
                seeded.read.n,
                format!(
                    "{} values of {}/{}/{}",
                    seeded.estimator.label(),
                    common::seed_record::RECORD_DIR,
                    entry.row,
                    common::seed_record::RECORD_FILE
                ),
            );
        }
    }
    let runs: Vec<(f64, f64)> = row.runs.iter().map(|r| (r.sigma_pb, r.err_pb)).collect();
    (
        madevent_seeds(row),
        combine(&runs).chi2_per_dof,
        runs.len(),
        "grammar_sigma_reference.json".to_string(),
    )
}

/// `(a - b)` over their combined error.
fn separation((a, ea): (f64, f64), (b, eb): (f64, f64)) -> f64 {
    (a - b) / (ea * ea + eb * eb).sqrt()
}

/// The `>`, `$$` and polarized-leg cross sections against MadEvent's own seeds,
/// each beside the unrestricted process it is a subset of.
///
/// Every entry is read the way the manifest's seed policy reads a MadEvent
/// reference — the seeds' unweighted mean with an error no smaller than their
/// spread allows ([`combine`]) — on both sides: MadEvent's five seeds from
/// `grammar_sigma_reference.json`, and [`GRAMMAR_SEEDS`] here. The gate asserts
/// the pull of the two means, each of this side's seeds against MadEvent's mean,
/// and that this side's seeds scatter the way their own errors say. The quoted
/// errors are not what MadEvent's references are read by: on Bhabha scattering
/// its seeds sit at χ²/dof 93 (`e+ e- > e+ e-`) and 15 (`$$ z`) about their
/// mean, one or two seeds per row landing 1% low.
///
/// # The controls
///
/// The unrestricted processes are measured alongside, on the same card and
/// written as variants of the restricted row's cell, for two reasons. They are
/// the known-wrong comparison: a restriction that removed nothing reads its
/// control, and the gate asserts that this side's control mean would fail the
/// restricted reference — a factor of eight on `> z`, 21 on `w+{0}`, and on
/// `$$ z` a 0.9% shift that this side's precision resolves at about seven
/// standard errors of the reference. And they locate a disagreement: a residual
/// that the restricted row and its control share belongs to the process or the
/// card, one the restricted row carries alone belongs to the restriction.
///
/// The polarized decomposition `w+{0} + w+{T} = w+ w-` is asserted on both
/// sides. On this side it is a pointwise identity of three independent
/// integrations; on MadEvent's it checks the reference against itself.
///
/// # What this cannot see
///
/// Which diagrams a restriction keeps (the diagram census and the `diagrams`
/// cells), and anything a cross section cannot: a restriction that reshapes the
/// distribution while conserving its integral is the `samples` cells' business.
#[test]
fn the_grammar_rows_match_madevents_seeds() {
    let reference = grammar_reference();
    let unbundled = common::manifest::unbundled_rows();
    let mut failures = Vec::new();
    let mut ours: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    let mut theirs: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for entry in &GRAMMAR_ENTRIES {
        match run_presence(entry.row, &unbundled) {
            RunPresence::Present => {}
            RunPresence::AwaitingBundle | RunPresence::Missing => vibegraph::validation::require(
                "the_grammar_rows_match_madevents_seeds",
                "a banked run card",
                entry.row,
            ),
        }
        let clock = Stopwatch::start();
        let row = &reference.rows[entry.reference];
        check_grammar_card(entry, row);
        let (mg, mg_chi2, mg_seeds, mg_source) = grammar_madevent(entry, row);
        let measured = GrammarMeasurement::take(entry, &row.process);
        let here = measured.mean();
        let chi2 = combine(&measured.per_seed).chi2_per_dof;
        let pull = separation(here, mg);
        let rel = here.0 / mg.0 - 1.0;
        let worst_seed = measured
            .per_seed
            .iter()
            .map(|&s| separation(s, mg))
            .fold(0.0f64, |a, p| if p.abs() > a.abs() { p } else { a });
        eprintln!(
            "[{} / {}] {} (MadGraph {}): here {:.6e} ± {:.1e} over {} seeds at {}x{}, \
             χ²/dof {chi2:.2}, worst seed pull {worst_seed:+.2} | MadEvent {:.6e} ± {:.1e} \
             over {} seeds, χ²/dof {mg_chi2:.2} | rel {rel:+.3e}, pull {pull:+.2}",
            entry.row,
            entry.variant.unwrap_or("default"),
            row.process,
            reference.mg_version,
            here.0,
            here.1,
            GRAMMAR_SEEDS.len(),
            GRAMMAR_NEVAL,
            GRAMMAR_NITER,
            mg.0,
            mg.1,
            mg_seeds,
        );
        let mut problems = Vec::new();
        if pull.abs() > GRAMMAR_MEAN_PULL_LIMIT {
            problems.push(format!("seed-mean pull {pull:+.2}"));
        }
        if worst_seed.abs() > GRAMMAR_SEED_PULL_LIMIT {
            problems.push(format!("a seed at pull {worst_seed:+.2}"));
        }
        if !(GRAMMAR_SEED_CHI2_RANGE.0..GRAMMAR_SEED_CHI2_RANGE.1).contains(&chi2) {
            problems.push(format!("this side's seeds at χ²/dof {chi2:.2}"));
        }
        let status = if problems.is_empty() { "pass" } else { "fail" };
        if !problems.is_empty() {
            failures.push(format!(
                "[{} / {}] {}: {}",
                entry.row,
                entry.variant.unwrap_or("default"),
                row.process,
                problems.join(", ")
            ));
        }

        let mut cell = IntegralsRow::new(entry.row, &row.process, "gate");
        if let Some(variant) = entry.variant {
            cell = cell.with_variant(variant);
        }
        cell.status = status;
        cell.sigma_vg_pb = here.0;
        cell.sigma_vg_err_pb = here.1;
        cell.sigma_mg_pb = mg.0;
        cell.sigma_mg_err_pb = mg.1;
        cell.pull = pull;
        cell.rel = rel;
        cell.chi2_dof = chi2;
        cell.seeds = GRAMMAR_SEEDS.to_vec();
        cell.per_seed = GRAMMAR_SEEDS
            .iter()
            .zip(&measured.per_seed)
            .map(|(&seed, &(sigma_pb, sigma_err_pb))| SeedResult {
                seed,
                sigma_pb,
                sigma_err_pb,
            })
            .collect();
        cell.neval = GRAMMAR_NEVAL;
        cell.niter = GRAMMAR_NITER;
        cell.subsampler = measured.subsampler;
        cell.note = Some(format!(
            "against MadEvent's {mg_seeds} seeds ({mg_source}), both sides read \
             under the seed policy (unweighted mean +- max(quoted, spread/sqrt(n)))"
        ));
        cell.duration_s = Some(clock.seconds());
        cell.write();
        ours.insert(entry.reference, here);
        theirs.insert(entry.reference, mg);
    }

    // A restriction that removed nothing would read its control: this side's
    // control has to fail the restricted reference.
    for (restricted, control) in [
        ("ee_z_only", "ee_mumu"),
        ("ee_no_sz", "ee_ee"),
        ("wp0_wm", "wp_wm"),
        ("wpt_wm", "wp_wm"),
    ] {
        let p = separation(ours[control], theirs[restricted]);
        eprintln!(
            "[{restricted}] this side's unrestricted {control} against its reference: \
             pull {p:+.1}"
        );
        if p.abs() <= 2.0 * GRAMMAR_MEAN_PULL_LIMIT {
            failures.push(format!(
                "[{restricted}] the unrestricted {control} reads {p:+.1} against the \
                 restricted reference, so a restriction that removed nothing would pass"
            ));
        }
    }

    // The two W+ polarizations add up to the unpolarized process, on each side.
    for (side, values) in [("here", &ours), ("MadEvent", &theirs)] {
        let (l, el) = values["wp0_wm"];
        let (t, et) = values["wpt_wm"];
        let (u, eu) = values["wp_wm"];
        let p = (l + t - u) / (el * el + et * et + eu * eu).sqrt();
        eprintln!(
            "[w+ polarizations] {side}: {l:.6e} + {t:.6e} = {:.6e} against {u:.6e}, \
             pull {p:+.2}",
            l + t
        );
        if p.abs() > GRAMMAR_MEAN_PULL_LIMIT {
            failures.push(format!(
                "[w+ polarizations] {side}: w+{{0}} + w+{{T}} - w+ w- at pull {p:+.2}"
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "grammar gate failures:\n{}",
        failures.join("\n")
    );
}

/// The sweep behind [`GRAMMAR_NEVAL`]: twenty seeds per grammar entry at a
/// quarter, one, four and sixteen times 40 000 × 6, each rung read as a mean,
/// a spread and a χ²/dof against MadEvent's seeds. A residual that is sampling
/// shrinks with budget; a defect migrates between seeds at fixed size. Run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_grammar_seed_sweep() {
    let reference = grammar_reference();
    for scale in [0.25, 1.0, 4.0, 16.0] {
        let neval = (40_000.0 * scale) as usize;
        for entry in &GRAMMAR_ENTRIES {
            let row = &reference.rows[entry.reference];
            let mg = madevent_seeds(row);
            let t = std::time::Instant::now();
            let ours: Vec<(f64, f64)> = (1..=20)
                .map(|seed| {
                    let (s, e, _) = integrate(entry.row, &row.process, neval, 6, seed);
                    (s, e)
                })
                .collect();
            let read = combine(&ours);
            let (mean, err) = (read.mean, read.err);
            let spread = read.spread * (read.n as f64).sqrt();
            let worst = ours
                .iter()
                .map(|&s| separation(s, mg).abs())
                .fold(0.0f64, f64::max);
            eprintln!(
                "GRAMMAR {:<9} {neval:>6}x6 x20 ({:.1} s): here {mean:.6e} ± {err:.2e} \
                 (seed spread {:.2e} rel, mean quoted {:.2e}), χ²/dof {:.2} | MadEvent \
                 {:.6e} ± {:.2e} | rel {:+.3e}, pull {:+.2}, worst seed |pull| {worst:.2}",
                entry.reference,
                t.elapsed().as_secs_f64(),
                spread / mean,
                ours.iter().map(|(_, e)| e).sum::<f64>() / ours.len() as f64,
                read.chi2_per_dof,
                mg.0,
                mg.1,
                mean / mg.0 - 1.0,
                separation((mean, err), mg),
            );
        }
    }
}

/// Polar-angle bin edges, `cos θ` of the outgoing `e+` against the incoming `e+`
/// in the partonic CM, for the Bhabha region split. The card's `|η| < 2.5` keeps
/// `|cos θ|` below `tanh 2.5 = 0.986614`, so the last bin holds only the sliver
/// `[0.9866, 0.986614)`; the bins narrow toward that edge, where the forward
/// t-channel photon pole puts `dσ/dcos θ ∝ 1/(1 − cos θ)²` at its largest.
const NSZ_COS_EDGES: [f64; 16] = [
    -1.0, -0.5, 0.0, 0.5, 0.8, 0.9, 0.95, 0.97, 0.98, 0.983, 0.985, 0.986, 0.9863, 0.9865, 0.9866,
    1.0,
];

/// A probe parameter read from the environment, or its default.
fn env_or<T: std::str::FromStr>(key: &str, default: T) -> T {
    std::env::var(key)
        .ok()
        .map(|v| {
            v.parse()
                .unwrap_or_else(|_| panic!("{key}={v} does not parse"))
        })
        .unwrap_or(default)
}

/// `e+ e- > e+ e- $$ z` over the grammar ladder's rungs, split by channel, and
/// on each seed's trained grids by polar angle.
///
/// Every seed prints its total and each channel's term as `adapt_grids` returns
/// them (`NSZ_SEED`); every rung prints the seeds read under the seed policy
/// (`NSZ_RUNG`). With `VG_NSZ_FROZEN = N`, each channel's final grid is then
/// sampled frozen on `N` fresh points (`NSZ_FROZEN`, `NSZ_BIN`): its integral,
/// the per-point variance it actually has, and the share of that variance each
/// `cos θ` bin carries ([`NSZ_COS_EDGES`]). A frozen pass is unbiased whatever
/// the grid, so it does not reproduce a seed's deficit; what it measures is the
/// weight distribution that seed's last iteration sampled from, and so whether a
/// small quoted error was a small variance or an unseen tail.
///
/// `VG_NSZ_SCALES` (comma-separated multiples of 40 000, default
/// `0.25,1,4,16`), `VG_NSZ_SEEDS` (seeds `1..=n`, default 20). `VG_NSZ_ROW`
/// replaces the row with another directory holding `Cards/run_card.dat` and
/// `Cards/param_card.dat` (an absolute path is taken as is): the same process
/// on an edited card, which is how a map bound is moved without touching the
/// sampler. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_ee_nsz_channel_split() {
    // Seed for the frozen passes, distinct from every integration seed.
    const FROZEN_SEED: u64 = 0x5EED_B4A8;
    let reference = grammar_reference();
    let process = reference.rows["ee_no_sz"].process.clone();
    let scales: Vec<f64> = std::env::var("VG_NSZ_SCALES")
        .map(|s| s.split(',').map(|x| x.trim().parse().unwrap()).collect())
        .unwrap_or_else(|_| vec![0.25, 1.0, 4.0, 16.0]);
    let row: String = env_or("VG_NSZ_ROW", "ee_to_ee_nsz".to_string());
    eprintln!("NSZ_ROW {row}");
    let n_seeds: u64 = env_or("VG_NSZ_SEEDS", 20);
    let frozen: usize = env_or("VG_NSZ_FROZEN", 0);
    let nbins = NSZ_COS_EDGES.len() - 1;
    for scale in scales {
        let neval = (40_000.0 * scale) as usize;
        let mut totals = Vec::new();
        let mut terms: Vec<Vec<(f64, f64)>> = Vec::new();
        for seed in 1..=n_seeds {
            let t = std::time::Instant::now();
            with_integrand(
                &row,
                &process,
                seed,
                MULTICHANNEL_SURVEY,
                MULTICHANNEL_ITERS,
                None,
                |integ, _| {
                    if seed == 1 {
                        for (j, s) in integ.channel_samplers().iter().enumerate() {
                            eprintln!("NSZ_CHANNEL ch{j} {s:?}");
                        }
                    }
                    let (channels, total) = integ.adapt_grids(neval, GRAMMAR_NITER, seed);
                    let s = total.integral * GEV2_TO_PB;
                    let e = total.std_dev * GEV2_TO_PB;
                    totals.push((s, e));
                    terms.resize(channels.len(), Vec::new());
                    let mut line = format!(
                        "NSZ_SEED neval {neval} seed {seed} sigma {s:.6} err {e:.6} chi2 {:.3}",
                        Chi2PerDof(total.chi2_per_dof)
                    );
                    for (j, ch) in channels.iter().enumerate() {
                        let (sj, ej) = (
                            ch.result.integral * GEV2_TO_PB,
                            ch.result.std_dev * GEV2_TO_PB,
                        );
                        terms[j].push((sj, ej));
                        line +=
                            &format!(
                            " | ch{j} alpha {:.4e} neval {} sigma {sj:.6} err {ej:.6} chi2 {:.3}",
                            ch.alpha, ch.neval, Chi2PerDof(ch.result.chi2_per_dof)
                        );
                    }
                    eprintln!("{line} | {:.2} s", t.elapsed().as_secs_f64());
                    if frozen == 0 {
                        return;
                    }
                    let beam = integ.incoming()[0];
                    let mut momenta = Vec::new();
                    for (j, ch) in channels.iter().enumerate() {
                        let mut rng = ChaCha8Rng::seed_from_u64(FROZEN_SEED ^ seed);
                        rng.set_stream(1 + j as u64);
                        let grid_ndim = ch.grid.ndim();
                        let mut x = vec![0.0; integ.point_ndim()];
                        let mut scale_draw =
                            SubStream::from_stream(FROZEN_SEED, SCALE_DRAW_STREAM_BASE + j as u64);
                        let mut sum = vec![0.0f64; nbins];
                        let mut sum2 = vec![0.0f64; nbins];
                        let mut wmax = vec![0.0f64; nbins];
                        let mut hits = vec![0usize; nbins];
                        for _ in 0..frozen {
                            let jac = draw_from_rng(&ch.grid, &mut rng, &mut x[..grid_ndim]);
                            scale_draw.fill_uniforms(&mut x[grid_ndim..]);
                            let w = jac * integ.event_in_channel(j, &x, &mut momenta) * GEV2_TO_PB;
                            if w == 0.0 {
                                continue;
                            }
                            let p = momenta[0];
                            let dot = p.px() * beam.px() + p.py() * beam.py() + p.pz() * beam.pz();
                            let norm = (p.px().powi(2) + p.py().powi(2) + p.pz().powi(2)).sqrt()
                                * (beam.px().powi(2) + beam.py().powi(2) + beam.pz().powi(2))
                                    .sqrt();
                            let c = dot / norm;
                            let b = NSZ_COS_EDGES[1..]
                                .iter()
                                .position(|&hi| c < hi)
                                .unwrap_or(nbins - 1);
                            sum[b] += w;
                            sum2[b] += w * w;
                            wmax[b] = wmax[b].max(w);
                            hits[b] += 1;
                        }
                        let n = frozen as f64;
                        let mean: f64 = sum.iter().sum::<f64>() / n;
                        let second: f64 = sum2.iter().sum::<f64>() / n;
                        let var = second - mean * mean;
                        // One iteration of this channel at its own budget, and the
                        // mean of the iterations past the warm-up at that error.
                        let per_iter = (var / ch.neval as f64).sqrt();
                        let kept = (GRAMMAR_NITER - 2) as f64;
                        eprintln!(
                            "NSZ_FROZEN neval {neval} seed {seed} ch{j} draws {frozen} sigma \
                             {mean:.6} err {:.6} point_rel_sd {:.4} implied_iter_err {per_iter:.6} \
                             implied_mean_err {:.6} quoted {:.6}",
                            (var / n).sqrt(),
                            var.sqrt() / mean,
                            per_iter / kept.sqrt(),
                            ch.result.std_dev * GEV2_TO_PB,
                        );
                        for b in 0..nbins {
                            let mb = sum[b] / n;
                            let vb = sum2[b] / n - mb * mb;
                            eprintln!(
                                "NSZ_BIN neval {neval} seed {seed} ch{j} cos [{:.4},{:.4}) hits {} \
                                 sigma {mb:.6} err {:.6} var_share {:.4} wmax {:.4e} wmax_over_mean \
                                 {:.3e}",
                                NSZ_COS_EDGES[b],
                                NSZ_COS_EDGES[b + 1],
                                hits[b],
                                (vb / n).sqrt(),
                                (sum2[b] / n) / second,
                                wmax[b],
                                wmax[b] / mean,
                            );
                        }
                    }
                },
            );
        }
        let read = combine(&totals);
        eprintln!(
            "NSZ_RUNG neval {neval} total n {} mean {:.4} err {:.4} quoted {:.4} spread {:.4} \
             chi2 {:.3}",
            read.n, read.mean, read.err, read.quoted, read.spread, read.chi2_per_dof
        );
        for (j, t) in terms.iter().enumerate() {
            let r = combine(t);
            eprintln!(
                "NSZ_RUNG neval {neval} ch{j} n {} mean {:.6} err {:.6} quoted {:.6} spread {:.6} \
                 chi2 {:.3}",
                r.n, r.mean, r.err, r.quoted, r.spread, r.chi2_per_dof
            );
        }
    }
}

/// The five polarized rows whose cross sections the manifest covers by
/// `ee_to_wp0wm`, each against its own banked MadEvent run: ten seeds here
/// against one run there, whose quoted error the seed policy does not read as a
/// reference — so this is a reading, not a gate. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn probe_polarized_single_runs() {
    let text = std::fs::read_to_string(reference_path()).unwrap();
    let banked: BTreeMap<String, BankedSigma> = serde_json::from_str(&text).unwrap();
    for dir in [
        "ee_to_wp0wmt",
        "ee_to_z0h",
        "uux_to_ztg",
        "ee_to_mumu_eml",
        "ee_to_tlt",
    ] {
        let e = &banked[dir];
        let ours: Vec<(f64, f64)> = GRAMMAR_SEEDS
            .iter()
            .map(|&seed| {
                let (s, err, _) = integrate(dir, &e.process, GRAMMAR_NEVAL, GRAMMAR_NITER, seed);
                (s, err)
            })
            .collect();
        let read = combine(&ours);
        let (pull, rel) = compare(read.mean, read.err, e);
        eprintln!(
            "POLARIZED {dir:<15} {}: here {:.6e} ± {:.1e} (χ²/dof {:.2}) | one MadEvent run \
             {:.6e} ± {:.1e} | rel {rel:+.3e}, pull {pull:+.2}",
            e.process, read.mean, read.err, read.chi2_per_dof, e.sigma_pb, e.sigma_err_pb,
        );
    }
}

//! Whether a completed integration's points carry the cross section it reports.
//!
//! A Monte Carlo estimate is an average over the points that were drawn, and only
//! the points of nonzero weight contribute to it. A run in which none has weight
//! reports `σ = 0 ± 0`, which is not a measurement: the cuts reject everything
//! the sampler reaches, or the matrix element vanishes at the parameters in force.
//! A run in which a handful have weight reports a number whose value and error
//! bar are both set by those few draws. Either is refused here with the counts
//! that tell the causes apart, before anything downstream can read it as a
//! result.
//!
//! An interference term has weights of both signs, and its cross section can be
//! far smaller than the integral `Σ|w|` of their modulus. A run whose points
//! carry `Σ|w|` but whose σ is lost in the cancellation has sampled what it
//! reached: its σ and error are an honest bound on a small number, and it is
//! accepted with a warning that says so ([`CancelledSigma`]). Not where one
//! iteration holds most of the variance: a few heavy draws then set the error, and
//! it bounds nothing.
//!
//! Neither reading sees a region no point reached: a run that misses one is
//! carried by the points it did draw.

use std::cell::Cell;

use itertools::Itertools;

use crate::budget::{ConvergenceReport, StopReason};
use crate::diagrams::DiagramSet;
use crate::phasespace::maps::{MapChoices, TauMap};
use crate::ufo::{EvaluatedModel, UFOModel};

/// Quoted errors on each side of σ in the interval [`CancelledSigma`] states.
const BOUND_ERRORS: f64 = 2.0;

/// Fewest effective points ([`ConvergenceReport::support_points`]) a cross
/// section is accepted on.
///
/// Counted on `|w|`. Counted on the signed weight
/// ([`ConvergenceReport::effective_points`]) the number is `(σ/Δσ)²` near
/// enough, which a cancellation takes below any floor however many points carry
/// the weight: `e+ e- > w+ w-` with a CP-odd operator's interference alone, whose
/// σ is zero, reads 0.4 on it and 7000 on `|w|`. The same floor on the signed
/// number, 22% on `Δσ/σ`, is where σ stops being measured and the warning of
/// [`CancelledSigma`] starts. With no negative weight the two are one number.
///
/// An effective sample size rather than a count of nonzero points, because the
/// failure it exists for comes in both shapes. A run that almost never reaches
/// the region carrying σ keeps one or two nonzero points; a run whose grid
/// found the region late keeps hundreds of nonzero points of which a handful
/// carry nearly all the weight. `(Σ|w|)²/Σw²` is at most the nonzero count, so it
/// refuses the first shape whenever a count would, and it sees the second,
/// which a count cannot.
///
/// Set from measurement, every integration a gate or a seed sweep ran. The
/// banked cross-section rows (`validate_sigma`, `validate_hadronic`, five seeds
/// each at their own budgets, 320 integrations) reach `1.1·10⁵` at the least.
/// The smallest-budget command-line run, `p p > l+ l- j` on six channels at
/// `--neval 2000 --niter 2` under dynamical scales, reaches a median of about
/// 480 over 21 seeds, with a heavy lower tail down to 90 on one seed. A
/// `2 → 2` through a 1 MeV-wide resonance whose decay window the sampler almost
/// never lands in reaches 0 to 2 over six seeds, and `e+ e- > mu+ mu-` with a
/// `ptl` the beams can barely reach 1 to 143 over eighteen runs (six seeds at
/// each of three `ptl`). The floor is ten times the resonance's worst and four
/// and a half times below the lowest legitimate run measured.
pub(crate) const MIN_EFFECTIVE_POINTS: f64 = 20.0;

/// How many times the mean variance of the other kept iterations the heaviest may
/// have in a run accepted as [`CancelledSigma`]; from four kept iterations on the
/// limit is instead half of the whole (see [`max_variance_share`]).
///
/// Cancellation leaves the iterations' errors alike. Where the sampler misses a
/// region, the rare point that lands in it makes one iteration, its value and its
/// error both, and the rest agree on a number without the region.
///
/// The ratio and the half are set to refuse under 5% of honest runs at any count.
/// Runs of six kept iterations, 20 seeds and two budgets each, were cut into groups
/// of two to six. On five cards whose interference cancels, the limit is passed by
/// 2.7%, 3.5%, 4.5%, 4.5% and 3.0% of the groups of 2, 3, 4, 5 and 6; on three signed
/// cards that spike, by 18%, 23%, 20%, 17% and 13%. A half at every count would
/// refuse 6.8% of the honest groups of three and every group of two, which is what a
/// convergence target can report. Four vector-boson scattering cards with anomalous
/// quartic couplings, 48 to 213 kept iterations each, hold 85% to 93% of the variance
/// in one.
const MAX_VARIANCE_RATIO: f64 = 3.0;

/// The share of `kept` iterations' summed variance
/// ([`ConvergenceReport::largest_variance_share`]) at which one iteration sets the
/// error: [`MAX_VARIANCE_RATIO`] times the others' mean, which is a share of
/// `r/(r + kept − 1)`, and a half at the least. It is the whole for a single
/// iteration, which nothing confirms.
fn max_variance_share(kept: usize) -> f64 {
    let others = kept.saturating_sub(1) as f64;
    (MAX_VARIANCE_RATIO / (MAX_VARIANCE_RATIO + others)).max(0.5)
}

/// What an integrand's evaluations came to, point by point: how many it
/// evaluated, how many of those passed the cuts, and how many of those carried
/// a nonzero weight.
///
/// `degenerate` counts, among the evaluated points, those zeroed because their
/// kinematics are degenerate: an outgoing momentum that is non-finite or
/// carries no energy, or a scale clustering whose measure came out non-finite.
/// Such points lie on the boundary of phase space, where the weight vanishes
/// in the limit, and a sampler reaches them only through rounding; the count
/// is there so that a systematic source of them shows instead of reading as
/// ordinary zero-weight points.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PointCensus {
    pub evaluated: u64,
    pub passed_cuts: u64,
    pub nonzero: u64,
    pub degenerate: u64,
}

/// The censuses' counts added: per-thread counts into an integrand's, or
/// per-part counts into a sum's.
impl std::iter::Sum for PointCensus {
    fn sum<I: Iterator<Item = PointCensus>>(censuses: I) -> PointCensus {
        censuses.fold(PointCensus::default(), |acc, c| PointCensus {
            evaluated: acc.evaluated + c.evaluated,
            passed_cuts: acc.passed_cuts + c.passed_cuts,
            nonzero: acc.nonzero + c.nonzero,
            degenerate: acc.degenerate + c.degenerate,
        })
    }
}

/// One thread's running [`PointCensus`], kept beside its evaluation scratch,
/// and whether the point being evaluated has been found degenerate.
#[derive(Debug, Default)]
pub(crate) struct CensusCell(Cell<PointCensus>, Cell<bool>);

impl CensusCell {
    /// A point the cuts rejected.
    pub(crate) fn rejected(&self) {
        let mut c = self.0.get();
        c.evaluated += 1;
        self.close(&mut c);
        self.0.set(c);
    }

    /// A point that passed the cuts and came to `weight`.
    pub(crate) fn passed(&self, weight: f64) {
        let mut c = self.0.get();
        c.evaluated += 1;
        c.passed_cuts += 1;
        c.nonzero += u64::from(weight != 0.0);
        self.close(&mut c);
        self.0.set(c);
    }

    /// Mark the point being evaluated as degenerate; it is counted once, by the
    /// [`rejected`](Self::rejected) or [`passed`](Self::passed) that closes it,
    /// however many of its terms found it so.
    pub(crate) fn degenerate(&self) {
        self.1.set(true);
    }

    fn close(&self, c: &mut PointCensus) {
        c.degenerate += u64::from(self.1.replace(false));
    }

    pub(crate) fn get(&self) -> PointCensus {
        self.0.get()
    }

    pub(crate) fn clear(&self) {
        self.0.set(PointCensus::default());
        self.1.set(false);
    }
}

/// Why a completed integration's cross section is refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SupportError {
    /// No point the integration evaluated passed the cuts.
    #[error(
        "every one of the {evaluated} points the integration evaluated has zero weight, and \
         none passed the cuts: the cuts reject every point the sampler reached, whether the \
         run card's or the bwcutoff window a decay chain holds each of its resonances in",
        evaluated = census.evaluated
    )]
    CutsRejectAll { census: PointCensus },
    /// Points passed the cuts, and every one of them had zero weight.
    #[error(
        "every one of the {evaluated} points the integration evaluated has zero weight, \
         though {passed} passed the cuts: |M|² (times the parton luminosity, on proton \
         beams) is zero on every point that passed, so a coupling or width is zero at the \
         parameters in force, or the restriction removes the process",
        evaluated = census.evaluated,
        passed = census.passed_cuts
    )]
    MatrixElementZero { census: PointCensus },
    /// Too few points carry the estimate for it to mean anything.
    #[error(
        "the cross section is carried by an effective {effective:.1} points, below the \
         {minimum} it is accepted on: {nonzero} of the {kept} points it is averaged over \
         have nonzero weight, and a few of them carry nearly all of it ({passed} of the \
         {evaluated} points the integration evaluated passed the cuts), so the estimate and \
         its error are set by those few draws{more}",
        passed = census.passed_cuts,
        evaluated = census.evaluated,
        more = more_points(*stop)
    )]
    TooFewEffective {
        effective: f64,
        nonzero: u64,
        kept: u64,
        minimum: f64,
        census: PointCensus,
        /// Why the run drew no more points.
        stop: StopReason,
    },
    /// Enough points carry `Σ|w|`, and one iteration's draws set σ and its error.
    #[error(
        "the cross section is carried by an effective {effective:.1} points, below the \
         {minimum} it is accepted on, and cancelling weights do not account for it: one of \
         the {iterations} iterations it averages holds {share:.0}% of the variance, so the \
         estimate and its error are set by a few heavy draws, as where the sampler reaches a \
         region only by chance ({support:.0} effective points carry Σ|w|)",
        share = 100.0 * share
    )]
    OneIteration {
        effective: f64,
        support: f64,
        share: f64,
        iterations: usize,
        minimum: f64,
    },
}

/// What gives a run that ended for `stop` more points, as the end of a refusal on
/// too few of them. Empty for a run stopped by hand, and for a constant integrand.
///
/// They may not be enough, where the map seldom draws the region. A run whose error
/// one iteration sets is not told this: a longer run does not cure that by itself.
fn more_points(stop: StopReason) -> &'static str {
    match stop {
        StopReason::Budget => "; more points (a larger `--neval` or `--niter`) may carry it",
        StopReason::MaxPoints => "; more points (a larger `--max-points`) may carry it",
        StopReason::MaxIters => "; more points (a larger `--max-iters`) may carry it",
        StopReason::TargetMet | StopReason::TargetForecast => {
            "; more points (a larger `--neval`, or a smaller `--target-rel`) may carry it"
        }
        StopReason::Aborted | StopReason::Constant => "",
    }
}

/// The subprocesses whose every diagram holds a vertex all of whose couplings evaluate to
/// exactly zero at the parameters in force: the cause of a matrix element that vanishes on
/// every point. One line per distinct set of such vertices, naming the vertices and their
/// couplings and the subprocesses they empty; empty when no subprocess is zero for that
/// reason.
pub fn zero_coupling_subprocesses(
    sets: &[DiagramSet],
    model: &UFOModel,
    evaluated: &EvaluatedModel,
) -> Vec<String> {
    let mut by_vertices: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for set in sets {
        let mut named = std::collections::BTreeSet::new();
        let every_diagram_dead = !set.diagrams.is_empty()
            && set.diagrams.iter().all(|diagram| {
                diagram.vertices.iter().any(|vertex| {
                    let def = model.vertex_def(vertex.interaction);
                    let dead = def
                        .couplings
                        .values()
                        .all(|&id| evaluated.coupling(id).norm() == 0.0);
                    if dead {
                        let couplings = def
                            .couplings
                            .values()
                            .filter_map(|&id| model.couplings.get_index(id.index()))
                            .map(|(name, _)| name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        named.insert(format!("{} ({couplings})", def.name));
                    }
                    dead
                })
            });
        if every_diagram_dead {
            let vertices = named.into_iter().take(6).collect::<Vec<_>>().join("; ");
            by_vertices.entry(vertices).or_default().push(format!(
                "{} > {}",
                set.particles_in.join(" "),
                set.particles_out.join(" ")
            ));
        }
    }
    by_vertices
        .into_iter()
        .map(|(vertices, subprocesses)| {
            let shown = subprocesses.iter().take(2).join(", ");
            let more = subprocesses.len().saturating_sub(2);
            let and_more = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            format!(
                "in {} subprocess(es), {shown}{and_more}, every diagram holds a vertex whose \
                 couplings all evaluate to zero: {vertices}",
                subprocesses.len()
            )
        })
        .collect()
}

/// A cross section its run bounds and does not measure: enough points carry
/// `Σ|w|`, no one iteration sets the error, and weights of the two signs cancel
/// until the error is a large part of what is left.
///
/// Every number is relative to `Σ|w|`, which the run does measure and its result
/// records.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CancelledSigma {
    /// `σ/Σ|w|`, with σ's sign.
    pub ratio: f64,
    /// `Δσ/Σ|w|`, `Δσ` the quoted error.
    pub error: f64,
    /// The points carrying `Σ|w|` ([`ConvergenceReport::support_points`]).
    pub support: f64,
    /// The `--target-rel` the run was given, if any: it too is on `Σ|w|`.
    pub target_rel: Option<f64>,
}

impl CancelledSigma {
    /// The reading of `report`, or `None` where σ is measured, and where too few
    /// points carry the weight or one iteration holds [`max_variance_share`]
    /// of the variance, for its error is then no bound either.
    pub fn of(report: &ConvergenceReport) -> Option<Self> {
        let carried = report.support_points >= MIN_EFFECTIVE_POINTS;
        let measured = report.effective_points >= MIN_EFFECTIVE_POINTS;
        let spread = report.largest_variance_share() < max_variance_share(report.kept_iterations);
        (carried && !measured && spread).then(|| CancelledSigma {
            ratio: report.integral / report.sigma_abs,
            error: report.std_dev / report.sigma_abs,
            support: report.support_points,
            target_rel: report.target_rel,
        })
    }

    /// The interval of [`BOUND_ERRORS`] quoted errors about σ, over `Σ|w|`.
    pub fn bounds(&self) -> (f64, f64) {
        let half = BOUND_ERRORS * self.error;
        (self.ratio - half, self.ratio + half)
    }
}

impl std::fmt::Display for CancelledSigma {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (low, high) = self.bounds();
        write!(
            f,
            "this run bounds the cross section and does not measure it: positive and negative \
             weights cancel, and σ lies between {:+.3}% and {:+.3}% of Σ|w|, the integral of the \
             weight's modulus ({BOUND_ERRORS} quoted errors on each side)",
            100.0 * low,
            100.0 * high,
        )?;
        if low <= 0.0 && high >= 0.0 {
            write!(f, ", so not even its sign is known")?;
        }
        write!(
            f,
            ". Quote that interval and not the central value, whose error is {:.0}% of it. An \
             effective {:.0} points carry Σ|w|; more points narrow the interval",
            100.0 * self.error / self.ratio.abs(),
            self.support,
        )?;
        if let Some(target) = self.target_rel {
            write!(
                f,
                ". The target of {:.4}% is relative to Σ|w|, not to σ",
                100.0 * target
            )?;
        }
        Ok(())
    }
}

/// Refuse a completed integration whose points do not carry its cross section:
/// no point of nonzero weight anywhere in it, told apart by whether any point
/// passed the cuts, or an effective sample size of `|w|` below
/// [`MIN_EFFECTIVE_POINTS`] among the points the reported estimate averages. One
/// whose points do and whose σ they do not measure is refused where a single
/// iteration sets its error, and otherwise returned as [`CancelledSigma`], which the
/// caller reports with the cross section.
///
/// `census` is the integrand's own count over the integration's points, warm-up
/// included; `report` is that integration's.
pub fn check_support(
    report: &ConvergenceReport,
    census: PointCensus,
) -> Result<Option<CancelledSigma>, SupportError> {
    if census.nonzero == 0 {
        return Err(if census.passed_cuts == 0 {
            SupportError::CutsRejectAll { census }
        } else {
            SupportError::MatrixElementZero { census }
        });
    }
    if !(report.support_points >= MIN_EFFECTIVE_POINTS) {
        return Err(SupportError::TooFewEffective {
            effective: report.support_points,
            nonzero: report.nonzero_points,
            kept: report.kept_points,
            minimum: MIN_EFFECTIVE_POINTS,
            census,
            stop: report.stop,
        });
    }
    if report.effective_points >= MIN_EFFECTIVE_POINTS {
        return Ok(None);
    }
    match CancelledSigma::of(report) {
        Some(cancelled) => Ok(Some(cancelled)),
        None => Err(SupportError::OneIteration {
            effective: report.effective_points,
            support: report.support_points,
            share: report.largest_variance_share(),
            iterations: report.kept_iterations,
            minimum: MIN_EFFECTIVE_POINTS,
        }),
    }
}

/// What to try on a proton-beam run whose points carry its cross section poorly,
/// or `None`: one that keeps interference terms and drew `τ = ŝ/s` on
/// [`TauMap::InverseSquare`].
///
/// An operator's interference with the Standard Model can grow with energy, and a
/// `1/τ²` draw seldom reaches the high `ŝ` it then lies at. A channel that lands
/// too few accepted points never trains its grid, so it keeps drawing that way,
/// and a point that does land there is a spike. On `u u > d d e+ mu+ ve vm` with one
/// quartic operator's interference, 0.1% of the first iteration's points pass the
/// cuts on this map and 22% on the log map, which shows no spike.
///
/// A suggestion and not a diagnosis: the run does not tell where the weight lies.
pub fn tau_map_suggestion(
    maps: MapChoices,
    sets: &[DiagramSet],
    model: &UFOModel,
) -> Option<&'static str> {
    let signed = || {
        sets.iter().any(|set| {
            set.squared_orders
                .as_ref()
                .is_some_and(|s| s.is_signed_on(&set.diagrams, model))
        })
    };
    (maps.tau == TauMap::InverseSquare && signed()).then_some(
        "this run drew τ = ŝ/s on the inverse-square map, which seldom reaches high ŝ, where an \
         interference term that grows with energy can lie: `--map-tau log` is worth a try",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{integrate_channels, BlockAllocation, Budget, StopSignal};
    use crate::unweight::ChannelIntegrand;
    use crate::vegas::IterationCombination;

    struct Flat;

    impl ChannelIntegrand for Flat {
        fn channel_count(&self) -> usize {
            1
        }
        fn channel_grid_ndim(&self, _channel: usize) -> usize {
            1
        }
        fn value_in_channel(&self, _channel: usize, _u: &[f64]) -> f64 {
            1.0
        }
    }

    fn report() -> ConvergenceReport {
        integrate_channels(
            &Flat,
            &[1.0],
            &crate::vegas::VegasConfig::new(0.0),
            IterationCombination::Unweighted,
            Budget::Fixed {
                neval: 1_000,
                niter: 4,
            },
            BlockAllocation::ByAlpha,
            7,
            &StopSignal::default(),
        )
        .2
    }

    const SOME: PointCensus = PointCensus {
        evaluated: 4_000,
        passed_cuts: 3_000,
        nonzero: 2_000,
        degenerate: 0,
    };

    /// The cause is read off the census: no point through the cuts is the
    /// cuts, points through them with no weight is the matrix element.
    #[test]
    fn a_run_without_weight_names_the_cuts_or_the_matrix_element() {
        let r = report();
        let none = PointCensus {
            evaluated: 4_000,
            ..PointCensus::default()
        };
        assert_eq!(
            check_support(&r, none),
            Err(SupportError::CutsRejectAll { census: none })
        );
        let passed = PointCensus {
            passed_cuts: 17,
            ..none
        };
        assert_eq!(
            check_support(&r, passed),
            Err(SupportError::MatrixElementZero { census: passed })
        );
    }

    /// The floor is on the effective sample size, strictly: at it a run
    /// passes, under it or undefined it is refused.
    #[test]
    fn the_floor_is_on_the_effective_sample_size() {
        let mut r = report();
        assert!(check_support(&r, SOME).is_ok());
        r.support_points = MIN_EFFECTIVE_POINTS;
        r.effective_points = MIN_EFFECTIVE_POINTS;
        assert!(check_support(&r, SOME).is_ok());
        for below in [MIN_EFFECTIVE_POINTS - 1e-9, 1.0, f64::NAN] {
            r.support_points = below;
            r.effective_points = below;
            assert!(
                matches!(
                    check_support(&r, SOME),
                    Err(SupportError::TooFewEffective { .. })
                ),
                "an effective {below} points passed"
            );
        }
    }

    /// A run on too few points is told the option that bounded it, and nothing
    /// where it was stopped by hand.
    #[test]
    fn too_few_points_names_what_bounded_the_run() {
        let mut r = report();
        r.support_points = 1.0;
        for (stop, options) in [
            (StopReason::Budget, &["--neval", "--niter"][..]),
            (StopReason::MaxPoints, &["--max-points"]),
            (StopReason::MaxIters, &["--max-iters"]),
            (StopReason::TargetMet, &["--neval", "--target-rel"]),
            (StopReason::TargetForecast, &["--neval", "--target-rel"]),
            (StopReason::Aborted, &[]),
        ] {
            r.stop = stop;
            let told = check_support(&r, SOME).unwrap_err().to_string();
            let named: Vec<&str> = told.split('`').skip(1).step_by(2).collect();
            assert_eq!(named, options, "{told}");
            assert_eq!(told.contains("may carry it"), !options.is_empty(), "{told}");
        }
    }

    /// Three times the others' mean variance up to four iterations, half of the
    /// whole beyond, and no single iteration under its limit.
    #[test]
    fn the_variance_share_limit_follows_the_iteration_count() {
        for (kept, limit) in [(1, 1.0), (2, 0.75), (3, 0.6), (4, 0.5), (6, 0.5), (48, 0.5)] {
            assert_eq!(max_variance_share(kept), limit, "{kept} iterations");
        }
    }
}

//! Turning an accept/reject sample into the events a Les Houches file carries.
//!
//! The unweighting pass produces events whose weight is `1` almost always and
//! `w/w_max > 1` for a point that exceeded its channel's estimated maximum, each with
//! a minus sign where the integrand is negative. A file has to represent that tail somehow, and there is more than one honest way to do
//! it. [`UnweightStrategy`] is the choice, and the two implemented here differ in
//! what they put in `IDWTUP`:
//!
//! * [`Buffer`] keeps the weights, declaring `IDWTUP = -4` under the card's
//!   default `event_norm = average` — `XWGTUP` is a cross section in picobarns
//!   and the total is the *mean* of the event weights; `sum` declares `-3` and
//!   weights summing to the cross section, `unity` `-3` and weights of one. The
//!   overweight tail stays visible in the file, event by event, and each part of
//!   the sample is normalised to its integrated cross section.
//! * [`StochasticRounding`] keeps unit weights, declaring `IDWTUP = +3`, and
//!   writes an event `floor(w) + Bernoulli(frac(w))` times. The tail is
//!   represented as multiplicity instead of weight. Each part's share of the file
//!   is then the realised sample's, so it refuses a plan of several parts.
//! * [`UnitWeight`] writes the same multiplicities with one `XWGTUP` for every
//!   event of the file, across every part and process, under the `IDWTUP` the
//!   card's `event_norm` names. Each part's share of the file is the realised
//!   sample's, which is unbiased: the pass draws every channel of every part
//!   against one summed maximum, so a weight means the same thing in every part.
//!
//! # Samples of both signs
//!
//! An integrand of either sign is unweighted on its modulus
//! ([`crate::unweight`]), so its events carry `±1` (or `±|w|/w_max` beyond) and
//! stand for the absolute cross section `σ_abs = ∫|f|`, while the file is worth
//! the signed `σ`. The plan states both ([`PartSigma`]), and they are equal where
//! no weight is negative; every rule below then reduces to its unsigned form.
//!
//! * The positive and the negative events of a part are two strata, with cross
//!   sections `σ± = (σ_abs ± σ)/2`. An event whose sign the plan gives no cross
//!   section to is refused ([`EmitError::UndeclaredSign`]): the plan was made
//!   without the integral of the modulus, and every weight in the file would be
//!   off by `σ_abs/σ`.
//! * [`Buffer`] normalises each stratum to its `σ±`, so the mean (`average`) or the
//!   sum (`sum`) of the written weights is `σ` exactly, as in an unsigned file.
//! * [`UnitWeight`] and [`Quota`] write every event at `±` one modulus, `σ_abs`
//!   (`average`), `σ_abs/N` (`sum`) or `1` (`unity`), aMC@NLO's rule
//!   (`driver_mintMC.f`, `event_weight`). The mean or the sum of the weights is
//!   then an unbiased estimate of `σ`, with the binomial error of the negative
//!   count: `2·σ_abs·√(s(1 − s)/N)` at a negative share `s`. A quota is a part's
//!   share of `σ_abs`, so a part of negative net cross section is an ordinary one.
//! * [`StochasticRounding`] refuses a signed plan: its `IDWTUP = +3` tells a reader
//!   that every weight is `+1`.
//!
//! In `<init>`, `XSECUP` is the signed cross section and `XMAXUP` the largest
//! modulus written, as aMC@NLO has them.
//!
//! # Why the `<init>` block decides the shape of this interface
//!
//! `<init>` precedes the first event in the file and carries `XSECUP`, `XERRUP`
//! and `XMAXUP`. A strategy whose `<init>` depends on the *realised* sample
//! therefore cannot stream: it must either hold the sample or produce it twice.
//! That is why a strategy owns the generation loop rather than filtering events
//! one at a time — the loop is where the difference lives.
//!
//! [`Buffer`] holds the sample. [`StochasticRounding`] needs nothing from it:
//! every `<init>` quantity is known before the first draw (`XSECUP` is the
//! integration's, `XMAXUP` is `1`, every weight is `1`), so it streams in a single
//! pass, needs no seekable sink and never allocates the sample.
//!
//! A third mode is possible and is not implemented here: streaming `IDWTUP = -4`
//! by *replaying* the source — measure the sample on one pass, restart, write on
//! the second. That is the only way to both stream and keep the overweight tail
//! visible in the file. [`EventSource::restart`] is the hook it needs, and the
//! same [`emit`](UnweightStrategy::emit) signature carries it.

use std::io::{self, Write};

use std::sync::Arc;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use crate::progress;

use crate::runcard::EventNorm;
use crate::systematics::plan::Writer as SystematicsWriter;
use crate::systematics::record::{LoRecord, RecordKinematics};

use super::record::{LheEvent, LheInit, LheProcess, WeightStrategy};
use super::write::{initrwgt_block, rwgt_block, LheWriter};

/// The RNG stream the stochastic-rounding draw runs on, so a strategy's coin
/// flips never share a stream with the event generation they are applied to.
const ROUNDING_STREAM: u64 = 0x0052_4E44;

/// The stream [`Quota`]'s one rounding uniform is drawn from, ahead of any
/// event.
const QUOTA_STREAM: u64 = 0x0051_5441;

/// The stream [`Quota`] draws which part's event comes next from.
const ORDER_STREAM: u64 = 0x004F_5244;

/// One accepted event together with the dimensionless weight the accept/reject
/// pass gave it: `1` for an ordinary event, `w/w_max > 1` for one that exceeded
/// its channel's estimated maximum, and the negative of either where the
/// integrand is negative.
///
/// The record's own `XWGTUP` is not yet meaningful. The file's weight convention
/// is the strategy's to impose, and under `IDWTUP = -4` it is not even known until
/// the whole sample has been seen.
///
/// `reweights` carries the event's weight under each of the plan's reweighting
/// hypotheses as a ratio to its own ([`EmitPlan::reweights`]); it is empty when
/// the plan declares none.
#[derive(Clone, Debug)]
pub struct WeightedEvent {
    pub record: LheEvent,
    pub weight: f64,
    /// The index into [`EmitPlan::parts`] of the integrated part this event was
    /// drawn from: its phase space (final-state multiplicity, or set of
    /// outgoing masses) in a sum over several, `0` otherwise.
    pub part: usize,
    pub reweights: Vec<f64>,
    /// The event's `<mgrwt>` record, written after its particles; `None` where
    /// the run writes none. Its systematics weights are computed from it when
    /// the event is written.
    pub lo_record: Option<LoRecord>,
}

/// A deterministic, replayable sequence of accepted events.
pub trait EventSource {
    /// The next accepted event, or `None` when the source will produce no more —
    /// a trial budget exhausted, say.
    fn next_event(&mut self) -> Option<WeightedEvent>;

    /// Return the source to its initial state, so that the identical sequence
    /// follows.
    ///
    /// Implementors must reseed every stream they own and reset every accumulator
    /// they expose: a source that does not reproduce its sequence breaks the
    /// determinism the rest of the pipeline is built on, and silently invalidates
    /// any two-pass strategy.
    fn restart(&mut self);

    /// The cross section the source's own weighted estimator has accumulated over
    /// every trial it has spent — accepted *and* rejected — in picobarns.
    ///
    /// This is a property of the generation, not of the events handed out, so a
    /// strategy that declares the sample's own cross section reads it here rather
    /// than trying to rebuild it from the weights it was given.
    fn sigma_pb(&self) -> f64;

    /// [`sigma_pb`](Self::sigma_pb) with every event's weight taken by its
    /// modulus: the absolute cross section the source has accumulated, the same
    /// number where no event is negative. The statistical error of either
    /// estimate is read against this one, which does not cancel.
    fn sigma_abs_pb(&self) -> f64;

    /// Whether the source draws each part on a pass of its own, so that
    /// [`next_event_in`](Self::next_event_in) can be asked for any part. A
    /// source that draws every part in one pass answers `false`.
    fn draws_by_part(&self) -> bool {
        false
    }

    /// The next accepted event of part `part` alone, from that part's own pass;
    /// `None` when the pass will produce no more, or when the source does not
    /// [`draw_by_part`](Self::draws_by_part).
    fn next_event_in(&mut self, part: usize) -> Option<WeightedEvent> {
        let _ = part;
        None
    }

    /// The cross section part `part`'s own pass has accumulated, in picobarns,
    /// as [`sigma_pb`](Self::sigma_pb) is for the whole; `None` when the source
    /// does not [`draw_by_part`](Self::draws_by_part).
    fn part_sigma_pb(&self, part: usize) -> Option<f64> {
        let _ = part;
        None
    }

    /// [`part_sigma_pb`](Self::part_sigma_pb) of the modulus, as
    /// [`sigma_abs_pb`](Self::sigma_abs_pb) is for the whole. A source that
    /// answers one answers the other.
    fn part_sigma_abs_pb(&self, part: usize) -> Option<f64> {
        let _ = part;
        None
    }
}

/// Everything about the emitted file that does not depend on which events come
/// out of the source.
#[derive(Clone, Debug)]
pub struct EmitPlan {
    /// Event records the file should carry. A strategy that writes an event more
    /// than once may overshoot this by less than one event's multiplicity, rather
    /// than truncate the last event's copies and bias it low.
    pub nevents: usize,
    /// The integration's cross section and its uncertainty, in picobarns.
    pub sigma_pb: f64,
    pub sigma_err_pb: f64,
    /// The integral of the weight's modulus, in picobarns: `sigma_pb` itself
    /// where the source gives no event of negative weight, and larger otherwise
    /// ([`PartSigma::sigma_abs_pb`]).
    pub sigma_abs_pb: f64,
    /// The integration's cross section per part of the sample, one entry per
    /// phase space of a sum over several, in the integrand's part
    /// order; every event names its entry by [`WeightedEvent::part`]. Empty
    /// means one part, the whole integration (`sigma_pb ± sigma_err_pb`).
    pub parts: Vec<PartSigma>,
    /// `IDBMUP`.
    pub beam_pdg: [i32; 2],
    /// `EBMUP`, in GeV.
    pub beam_energy: [f64; 2],
    /// `PDFGUP`, `0` for a beam with no parton densities.
    pub pdf_group: [i32; 2],
    /// `PDFSUP`.
    pub pdf_set: [i32; 2],
    /// `LPRUP` of every process entry, one per process number (`@N`) of the
    /// card, in the order the `<init>` block lists them. Every event's `IDPRUP`
    /// names one of them.
    pub process_ids: Vec<i32>,
    /// The integration's cross section of each of `process_ids`, where the
    /// integration measured them apart; empty where it did not, and the sample's
    /// own shares then split the total.
    pub process_sigmas: Vec<PartSigma>,
    /// Lines after the process entry, `<generator>` among them.
    pub trailer: Vec<String>,
    /// Free-form provenance for the `<header>` block.
    pub header: Option<String>,
    /// Complete XML elements for the `<header>` block after the provenance
    /// comment, such as the `<MGRunCard>` a matched sample carries.
    pub header_blocks: Vec<String>,
    /// The reweighting hypotheses every event carries a weight for, as
    /// `(id, description)`: declared in `<initrwgt>`, and written per event as a
    /// `<rwgt>` block in `XWGTUP`'s own units.
    pub reweights: Vec<(String, String)>,
    /// The run card's `event_norm`: what the written `XWGTUP` are normalised to
    /// and the `IDWTUP` that says so. Only [`Buffer`] writes anything but
    /// [`EventNorm::Average`].
    pub event_norm: EventNorm,
    /// The systematics variations every event carries a weight for, ahead of
    /// the reweighting hypotheses in `<initrwgt>` and in each `<rwgt>`, as
    /// MadGraph's launch runs its systematics module before its reweighting.
    pub systematics: Option<Arc<SystematicsWriter>>,
}

/// One integrated part's cross section and its uncertainty, in picobarns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartSigma {
    /// The signed cross section, which may be negative or zero.
    pub sigma_pb: f64,
    pub sigma_err_pb: f64,
    /// The integral of the weight's modulus. Equal to `sigma_pb`, bit for bit,
    /// where the part has no event of negative weight; never below `|σ|`.
    pub sigma_abs_pb: f64,
}

impl PartSigma {
    /// A part no event of which is negative.
    pub fn unsigned(sigma_pb: f64, sigma_err_pb: f64) -> Self {
        PartSigma {
            sigma_pb,
            sigma_err_pb,
            sigma_abs_pb: sigma_pb,
        }
    }

    /// The moduli of the cross sections its positive and its negative events
    /// carry, `[σ₊, σ₋] = (σ_abs ± σ)/2`: `[σ, 0]` exactly for an unsigned part.
    fn by_sign(&self) -> [f64; 2] {
        [
            0.5 * (self.sigma_abs_pb + self.sigma_pb),
            0.5 * (self.sigma_abs_pb - self.sigma_pb),
        ]
    }

    /// Whether the part's integration saw negative weights.
    fn is_signed(&self) -> bool {
        self.sigma_abs_pb != self.sigma_pb
    }
}

/// Which of a `[positive, negative]` pair an event of generator weight `weight`
/// belongs to.
fn sign_slot(weight: f64) -> usize {
    usize::from(weight < 0.0)
}

impl EmitPlan {
    /// Whether `<init>` needs the shares of a sample drawn ahead of writing.
    fn splits_by_sample(&self) -> bool {
        self.process_ids.len() > 1 && self.process_sigmas.is_empty()
    }

    /// The parts the sample is normalised over: [`EmitPlan::parts`], or the
    /// whole integration as the one part when that is empty.
    pub(crate) fn part_sigmas(&self) -> Vec<PartSigma> {
        if self.parts.is_empty() {
            vec![self.total()]
        } else {
            self.parts.clone()
        }
    }

    /// The whole integration as one part.
    fn total(&self) -> PartSigma {
        PartSigma {
            sigma_pb: self.sigma_pb,
            sigma_err_pb: self.sigma_err_pb,
            sigma_abs_pb: self.sigma_abs_pb,
        }
    }

    /// Refuse a plan whose absolute cross section, or a part's, is below the
    /// modulus of the signed one it belongs to.
    fn check_moduli(&self) -> Result<(), EmitError> {
        match std::iter::once(self.total())
            .chain(self.parts.iter().copied())
            .find(|p| p.sigma_abs_pb < p.sigma_pb.abs())
        {
            Some(p) => Err(EmitError::ModulusBelowSigma {
                sigma_pb: p.sigma_pb,
                sigma_abs_pb: p.sigma_abs_pb,
            }),
            None => Ok(()),
        }
    }

    /// Whether the integration, or a part of it, saw negative weights.
    fn is_signed(&self) -> bool {
        self.total().is_signed() || self.parts.iter().any(PartSigma::is_signed)
    }
}

/// Refuse `event` where its part is not one of `parts`, or where that part has no
/// cross section of the event's sign. A part of no cross section at all is not
/// held against a positive event.
fn admit(parts: &[PartSigma], event: &WeightedEvent) -> Result<(), EmitError> {
    let part = parts
        .get(event.part)
        .ok_or(EmitError::UndeclaredPart(event.part))?;
    let by_sign = part.by_sign();
    let slot = sign_slot(event.weight);
    if by_sign[slot] > 0.0 || (slot == 0 && !(by_sign[1] > 0.0)) {
        return Ok(());
    }
    Err(EmitError::UndeclaredSign {
        part: event.part,
        weight: event.weight,
        sigma_pb: part.sigma_pb,
        sigma_abs_pb: part.sigma_abs_pb,
    })
}

/// What an emission that writes copies drew and wrote in one part.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartSample {
    /// The part's integrated cross section, in picobarns.
    pub integration_sigma_pb: f64,
    /// The events the part's quota asked for; `None` where the strategy leaves
    /// each part's count to the realised sample.
    pub quota: Option<u64>,
    /// Accepted events drawn from the part.
    pub drawn: u64,
    /// The event records written for the part. Under a quota it is the quota,
    /// or a little more where the last event's copies overshot it.
    pub written: u64,
    /// The part's records that are a further copy of an event already written.
    pub duplicates: u64,
    /// The part's records of negative weight.
    pub negative: u64,
    /// The cross section the part's own accept/reject pass estimated, in
    /// picobarns, and that estimate's statistical error; `None` where the part
    /// was drawn in one pass with the others.
    pub sample_sigma_pb: Option<f64>,
    pub sample_sigma_err_pb: Option<f64>,
}

/// What an emission actually produced.
#[derive(Clone, Debug, Default)]
pub struct EmitSummary {
    /// Accepted events taken from the source.
    pub drawn: usize,
    /// Event records written. A strategy that duplicates overweight events writes
    /// more than it drew.
    pub written: u64,
    /// The `XSECUP` the file declares, summed over its processes, in picobarns.
    pub xsec_pb: f64,
    /// The cross section the accept/reject sample itself estimated
    /// ([`EventSource::sigma_pb`]) before any normalisation, and that estimate's
    /// statistical error (see [`sample_estimate_error`]).
    pub sample_sigma_pb: f64,
    pub sample_sigma_err_pb: f64,
    /// The absolute cross section the sample estimated
    /// ([`EventSource::sigma_abs_pb`]).
    pub sample_sigma_abs_pb: f64,
    /// Event records written with a negative weight.
    pub negative: u64,
    /// The `XMAXUP` the file declares: the largest modulus of a written weight.
    pub xmax: f64,
    /// Event records written as a further copy of an event already written:
    /// `Σ max(k − 1, 0)` over the multiplicities `k` a strategy that writes the
    /// overweight tail as copies drew. `0` for [`Buffer`].
    pub duplicates: u64,
    /// The mean modulus of the generator weight over the events drawn — `1` when nothing went
    /// overweight, and the mean multiplicity a stochastic-rounding pass has to
    /// reproduce.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) mean_source_weight: f64,
    /// Per part, in [`EmitPlan::parts`] order, what a strategy that writes
    /// copies drew and wrote in each; empty for [`Buffer`] and
    /// [`StochasticRounding`].
    pub parts: Vec<PartSample>,
}

#[derive(Debug)]
pub enum EmitError {
    Io(io::Error),
    /// The source ran out before the file was full.
    Exhausted {
        wanted: usize,
        drawn: usize,
    },
    /// An event names a process the plan does not declare.
    UndeclaredProcess(i32),
    /// An event names a part the plan does not declare.
    UndeclaredPart(usize),
    /// The plan normalises several integrated parts separately, which this
    /// strategy cannot do: it writes unit weights, so each part's share of the
    /// file would be the sample's own rather than its integration's.
    PartsUnsupported {
        strategy: &'static str,
        parts: usize,
    },
    /// The plan asks for an `event_norm` this strategy does not write: its
    /// `IDWTUP` is fixed by how it represents the overweight tail.
    EventNormUnsupported {
        strategy: &'static str,
        norm: EventNorm,
    },
    /// The plan's integration has negative weights, which this strategy's
    /// `IDWTUP` cannot declare.
    SignUnsupported {
        strategy: &'static str,
    },
    /// An event's sign carries no cross section in its part, as the plan states
    /// it: the plan's modulus integral does not belong to this sample.
    UndeclaredSign {
        part: usize,
        weight: f64,
        sigma_pb: f64,
        sigma_abs_pb: f64,
    },
    /// The plan states an absolute cross section below the signed one's modulus.
    ModulusBelowSigma {
        sigma_pb: f64,
        sigma_abs_pb: f64,
    },
    /// An event's systematics weights could not be computed.
    Systematics {
        event: usize,
        why: String,
    },
}

impl std::fmt::Display for EmitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EmitError::Io(e) => write!(f, "writing the event file: {e}"),
            EmitError::Exhausted { wanted, drawn } => write!(
                f,
                "the generator ran out of trials after {drawn} events, {wanted} were asked for"
            ),
            EmitError::UndeclaredProcess(id) => write!(
                f,
                "an event names process {id}, which the file's <init> block does not declare"
            ),
            EmitError::UndeclaredPart(k) => write!(
                f,
                "an event names integrated part {k}, which the emission plan does not declare"
            ),
            EmitError::EventNormUnsupported { strategy, norm } => write!(
                f,
                "{strategy} writes unit weights under IDWTUP = +3 and cannot honour \
                 event_norm = {}; use the buffered strategy",
                norm.as_str()
            ),
            EmitError::SignUnsupported { strategy } => write!(
                f,
                "{strategy} writes unit weights under IDWTUP = +3, which declares every weight to \
                 be +1, and cannot write a sample with negative weights; the unit or quota \
                 strategy under event_norm = unity writes weights of +1 and -1 under IDWTUP = -3"
            ),
            EmitError::UndeclaredSign {
                part,
                weight,
                sigma_pb,
                sigma_abs_pb,
            } => write!(
                f,
                "an event of integrated part {part} has weight {weight}, but the part's cross \
                 section {sigma_pb} pb and the integral of its modulus {sigma_abs_pb} pb leave no \
                 cross section of that sign"
            ),
            EmitError::ModulusBelowSigma {
                sigma_pb,
                sigma_abs_pb,
            } => write!(
                f,
                "the emission plan gives the weight's modulus the integral {sigma_abs_pb} pb, below \
                 the cross section {sigma_pb} pb"
            ),
            EmitError::Systematics { event, why } => write!(
                f,
                "event {event} (counting from 1 in the order drawn): the systematics weights \
                 cannot be computed: {why}"
            ),
            EmitError::PartsUnsupported { strategy, parts } => write!(
                f,
                "{strategy} cannot normalise a sample of {parts} integrated parts (a sum over \
                 final-state phase spaces: multiplicities or sets of outgoing masses) to each \
                 part's own cross section; use the buffered strategy"
            ),
        }
    }
}

impl std::error::Error for EmitError {}

impl From<io::Error> for EmitError {
    fn from(e: io::Error) -> Self {
        EmitError::Io(e)
    }
}

/// How a weighted accept/reject sample becomes the events of a file.
pub trait UnweightStrategy {
    /// The `IDWTUP` a file written by this strategy declares under `norm`.
    fn weight_strategy(&self, norm: EventNorm) -> WeightStrategy;

    /// A one-line description of the mode, for a run's provenance header.
    fn describe(&self) -> String;

    /// Draw from `source` and write the whole file to `sink`.
    fn emit(
        &self,
        source: &mut dyn EventSource,
        plan: &EmitPlan,
        sink: &mut dyn Write,
    ) -> Result<EmitSummary, EmitError>;
}

/// One process's share of a sample: the records written for it, by the sign of
/// their weight.
type ProcessShare = [f64; 2];

/// Assemble the `<init>` block from the plan and the per-process entries a
/// strategy has resolved.
fn init_block(plan: &EmitPlan, strategy: WeightStrategy, processes: Vec<LheProcess>) -> LheInit {
    LheInit {
        beam_pdg: plan.beam_pdg,
        beam_energy: plan.beam_energy,
        pdf_group: plan.pdf_group,
        pdf_set: plan.pdf_set,
        weight_strategy: strategy,
        processes,
        trailer: plan.trailer.clone(),
        source: None,
    }
}

/// The process entries of a file at one weight modulus `xmax`, split by each
/// process id's share of the sample.
///
/// A single process takes the whole cross section and the integration's error.
/// With several, process `p` takes `XSECUP_p = σ₊·f₊ − σ₋·f₋`, `f±` its share of the
/// written events of each sign and `σ±` the cross section of that sign
/// ([`PartSigma::by_sign`]), so the entries sum to the signed `σ`; without
/// negative weights that is `σ·f`. `XERRUP_p` is [`process_share`]'s: the process
/// split is measured by the sample, not by the integration, whose channels sum
/// every process at once.
///
/// Where the file holds no event of one sign, that sign's cross section is split
/// by the shares of the other, the only ones the sample measured.
///
/// Processes the integration measured apart declare its cross sections and errors
/// instead ([`EmitPlan::process_sigmas`]).
fn shared_processes(plan: &EmitPlan, shares: &[ProcessShare], xmax: f64) -> Vec<LheProcess> {
    if !plan.process_sigmas.is_empty() {
        assert_eq!(plan.process_sigmas.len(), plan.process_ids.len());
        return plan
            .process_ids
            .iter()
            .zip(&plan.process_sigmas)
            .map(|(&id, own)| LheProcess {
                xsec_pb: own.sigma_pb,
                xerr_pb: own.sigma_err_pb,
                xmax,
                id,
            })
            .collect();
    }
    let total = plan.total();
    if plan.process_ids.len() <= 1 {
        return vec![LheProcess {
            xsec_pb: total.sigma_pb,
            xerr_pb: total.sigma_err_pb,
            xmax,
            id: plan.process_ids.first().copied().unwrap_or(1),
        }];
    }
    let events = [0, 1].map(|sign| shares.iter().map(|s| s[sign]).sum::<f64>());
    let measured = [0, 1].map(|sign| if events[sign] > 0.0 { sign } else { 1 - sign });
    plan.process_ids
        .iter()
        .zip(shares)
        .map(|(&id, share)| {
            let (xsec_pb, variance) = process_share(
                &total,
                measured.map(|sign| ratio(share[sign], events[sign])),
                measured.map(|sign| events[sign]),
            );
            LheProcess {
                xsec_pb,
                xerr_pb: variance.sqrt(),
                xmax,
                id,
            }
        })
        .collect()
}

/// `num/den`, or `0` where `den` is not positive.
fn ratio(num: f64, den: f64) -> f64 {
    if den > 0.0 {
        num / den
    } else {
        0.0
    }
}

/// The cross section `σ₊·f₊ − σ₋·f₋` a process takes of `part`, `f±` its share of the
/// part's weight of each sign, and its variance.
///
/// The variance is the integration's, the part's error scaled by the process's
/// share `(σ₊f₊ + σ₋f₋)/σ_abs` of the modulus, and each share's own binomial
/// sampling error over the `events` of its sign, `σ±²·f±(1 − f±)/n±`. The modulus
/// sets the first because it is what the error of a signed integral scales with:
/// a share of `σ` itself has no bound where the signs cancel. A share of a sample
/// of no events carries the integration's error alone. Without negative weights
/// this is `(f·Δσ)² + σ²·f(1 − f)/n`.
fn process_share(part: &PartSigma, f: [f64; 2], events: [f64; 2]) -> (f64, f64) {
    let sigma = part.by_sign();
    let of_modulus = if part.sigma_abs_pb > 0.0 {
        f[0] * (sigma[0] / part.sigma_abs_pb) + f[1] * (sigma[1] / part.sigma_abs_pb)
    } else {
        f[0]
    };
    let sampling: f64 = [0, 1]
        .map(|s| ratio(sigma[s] * sigma[s] * f[s] * (1.0 - f[s]), events[s]))
        .iter()
        .sum();
    (
        sigma[0] * f[0] - sigma[1] * f[1],
        (of_modulus * part.sigma_err_pb).powi(2) + sampling,
    )
}

/// The words [`Buffer`]'s header line opens with, before the sample's own
/// estimate and its error: `sample estimate before normalisation <σ̂> +- <err>`.
pub(crate) const SAMPLE_ESTIMATE_LINE: &str = "sample estimate before normalisation";

/// The sample's own estimate and its error, read back from the first header
/// line [`Buffer`] wrote them on, or `None` in a file without one.
pub fn sample_estimate_in(text: &str) -> Option<(f64, f64)> {
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(SAMPLE_ESTIMATE_LINE))?;
    let (sigma, err) = line.trim().split_once("+-")?;
    Some((sigma.trim().parse().ok()?, err.trim().parse().ok()?))
}

/// The statistical error of an accept/reject sample's own cross-section
/// estimate, from the generator weights `weights` of the events it accepted and
/// its estimate `sigma_abs` of the absolute cross section.
///
/// The estimate is `σ̂ = W·Σwᵢ/T` over `T` trials against summed maxima `W`
/// frozen before the first trial: each trial contributes `W·wᵢ` if accepted and
/// `0` if not. Its variance is `(E[x²] − E[x]²)/T`, whose second term is the
/// unweighting efficiency times smaller than the first and is dropped. That
/// overstates the error by a factor of about `1 + ε/2` — 1–2 % at the
/// efficiencies these samples run at, and less where the signs cancel in `E[x]` —
/// and leaves `(W/T)·√(Σwᵢ²)`. `W/T` is `σ̂_abs/Σ|wᵢ|`, which unlike `σ̂/Σwᵢ`
/// stays defined where the weights cancel, so the error is
/// `σ̂_abs·√(Σwᵢ²)/Σ|wᵢ|`, whatever the signs. The same holds for any subset of
/// the events, a part's or a process's, with `σ̂_abs` that subset's share.
pub(crate) fn sample_estimate_error(sigma_abs: f64, weights: impl IntoIterator<Item = f64>) -> f64 {
    let mut sums = WeightSums::default();
    weights.into_iter().for_each(|w| sums.add(w));
    sums.estimate_error(sigma_abs)
}

/// Accumulated generator weights: what a sample's estimates and their errors are
/// made of.
#[derive(Clone, Copy, Debug, Default)]
struct WeightSums {
    /// `Σ|wᵢ|` of the positive and of the negative weights.
    modulus: [f64; 2],
    /// `Σwᵢ²`.
    squares: f64,
    /// How many of each sign.
    events: [u64; 2],
}

impl WeightSums {
    fn add(&mut self, weight: f64) {
        let sign = sign_slot(weight);
        self.modulus[sign] += weight.abs();
        self.squares += weight * weight;
        self.events[sign] += 1;
    }

    fn absorb(&mut self, other: &WeightSums) {
        for sign in 0..2 {
            self.modulus[sign] += other.modulus[sign];
            self.events[sign] += other.events[sign];
        }
        self.squares += other.squares;
    }

    /// `Σwᵢ`.
    fn net(&self) -> f64 {
        self.modulus[0] - self.modulus[1]
    }

    /// `Σ|wᵢ|`.
    fn total(&self) -> f64 {
        self.modulus[0] + self.modulus[1]
    }

    fn count(&self) -> u64 {
        self.events[0] + self.events[1]
    }

    /// `Σ|wᵢ|/n`, and `0` with no weight.
    fn mean_modulus(&self) -> f64 {
        ratio(self.total(), self.count() as f64)
    }

    /// See [`sample_estimate_error`]; `0` with no weight.
    fn estimate_error(&self, sigma_abs: f64) -> f64 {
        if self.total() > 0.0 {
            sigma_abs * self.squares.sqrt() / self.total()
        } else {
            0.0
        }
    }
}

/// The `<init>` entry an event of `process_id` belongs to: the only one when the
/// plan declares a single process, else the position of its id. An id the plan
/// does not list is refused: the file would name a process its `<init>` block
/// does not declare.
fn process_slot(plan: &EmitPlan, process_id: i32) -> Result<usize, EmitError> {
    if plan.process_ids.len() <= 1 {
        return Ok(0);
    }
    plan.process_ids
        .iter()
        .position(|&id| id == process_id)
        .ok_or(EmitError::UndeclaredProcess(process_id))
}

/// Open the file: `header`, the plan's header blocks followed by its
/// `<initrwgt>` block if it declares reweighting hypotheses, and `init`.
fn begin<'w>(
    sink: &'w mut dyn Write,
    init: &LheInit,
    header: Option<&str>,
    plan: &EmitPlan,
) -> io::Result<LheWriter<&'w mut dyn Write>> {
    let mut blocks = plan.header_blocks.clone();
    let systematics = plan
        .systematics
        .as_ref()
        .map(|w| w.header_lines())
        .unwrap_or_default();
    if !plan.reweights.is_empty() || !systematics.is_empty() {
        blocks.extend(initrwgt_block(systematics, &plan.reweights));
    }
    LheWriter::begin_with_blocks(sink, init, header, &blocks)
}

/// `record` with its `XWGTUP` set to `xwgtup`, then its `<mgrwt>` record
/// where it carries one, then, when the plan declares systematics variations
/// or reweighting hypotheses, the `<rwgt>` block carrying the event's weight
/// under each: the variations first. `index` is the event's position in the
/// draw, for a refusal to name.
fn finished_record(
    event: &WeightedEvent,
    xwgtup: f64,
    plan: &EmitPlan,
    index: usize,
) -> Result<LheEvent, EmitError> {
    let mut record = event.record.clone();
    record.weight = xwgtup;
    if let Some(lo) = &event.lo_record {
        record.trailer.extend(lo.lines());
    }
    let mut ids: Vec<String> = Vec::new();
    let mut weights: Vec<f64> = Vec::new();
    if let Some(writer) = &plan.systematics {
        let lo = event
            .lo_record
            .as_ref()
            .ok_or_else(|| EmitError::Systematics {
                event: index + 1,
                why: "the event carries no <mgrwt> record".to_string(),
            })?;
        let w = writer
            .weights(lo, &RecordKinematics::of(&record), xwgtup)
            .map_err(|why| EmitError::Systematics {
                event: index + 1,
                why,
            })?;
        ids.extend(writer.ids().iter().cloned());
        weights.extend(w);
    }
    if !plan.reweights.is_empty() {
        assert_eq!(
            event.reweights.len(),
            plan.reweights.len(),
            "an event carries one ratio per declared reweighting hypothesis"
        );
        ids.extend(plan.reweights.iter().map(|(id, _)| id.clone()));
        weights.extend(event.reweights.iter().map(|r| r * xwgtup));
    }
    record.trailer.extend(rwgt_block(&ids, &weights));
    Ok(record)
}

/// Events finished this many at a time, in parallel, before they are written
/// in order.
const FINISH_CHUNK: usize = 1024;

/// Take `n` accepted events from the source, or report how far it got.
fn draw_all(source: &mut dyn EventSource, n: usize) -> Result<Vec<WeightedEvent>, EmitError> {
    let _span = tracing::info_span!("unweight").entered();
    let mut events = Vec::with_capacity(n);
    progress::unweighting(0, n as u64);
    while events.len() < n {
        let Some(event) = source.next_event() else {
            return Err(EmitError::Exhausted {
                wanted: n,
                drawn: events.len(),
            });
        };
        events.push(event);
        progress::unweighting(events.len() as u64, n as u64);
    }
    Ok(events)
}

/// Generate the whole sample in memory, then write it with the weights it
/// carries (`IDWTUP = -4` under `event_norm = average`, the others as
/// [`EventNorm`] says), each part normalised to its integrated cross section.
///
/// The overweight events an accept/reject pass keeps above weight `1` stay in the
/// file as weights, so a consumer sees the tail rather than a smoothed version of
/// it, and `XMAXUP` is the largest weight actually written rather than a
/// prediction of it.
///
/// # Normalisation
///
/// Each part `k` of [`EmitPlan::part_sigmas`] — a final-state multiplicity of a
/// sum over several, or the whole run — has its events' weights scaled by one
/// common factor so that they contribute exactly its integrated `σₖ` to the
/// file's cross section: `Σ_{i∈k} XWGTUPᵢ / N = σₖ` over the file's `N` events,
/// which under `IDWTUP = -4` is the statement that the part's weights sum to its
/// cross section; under `sum` the `/ N` drops out. MadEvent pins each of its channels to its integral the same
/// way (`unwgt.f`, `xscale = xsecabs/xsum`); taking it at the multiplicity
/// level keeps every part normalised over at least the events of its share of
/// the sample rather than over a handful.
///
/// In a part of both signs the positive and the negative events are normalised
/// apart, each to the cross section of its sign (`σ₊` and `σ₋` of
/// [`PartSigma`]), so the part still contributes exactly its signed `σₖ`, whatever
/// the sample's own balance of signs and however nearly they cancel, and its
/// weights' moduli its `σ_abs`. The two factors differ by the statistical
/// fluctuation of that balance, so an ordinary positive and an ordinary negative
/// event do not have quite the same modulus.
///
/// The rescale changes no event's weight relative to the others of its part, so
/// overweight events keep their weight (rescaled) and the shape within a part is
/// the sample's own. Nothing is truncated: truncating the overweights at unit
/// weight would bias exactly the tail they carry. The one bias is the ratio
/// estimator's, `σₖ·(nₖ events)/(their summed weight)`: an `O(1/nₖ)` relative
/// bias, `nₖ` the part's event count.
///
/// What the normalisation buys is the file's σ: the sample's own estimate
/// scatters with its binomial error (≈ 1 % at 10⁴ events and a few percent
/// efficiency) while the integration's is typically ten times smaller, and the
/// file now declares the integration's σ and error per part, `XSECUP` and
/// `XERRUP` per `LPRUP`. The sample's own estimate before the normalisation is
/// still measured and written to the header as
/// `sample estimate before normalisation <σ̂> +- <error>` (`σ̂` signed), so a comparison of
/// the accept/reject pass against its integration keeps something to compare.
///
/// A part whose integration is nonzero but which drew no event, or none of one
/// sign, cannot carry that cross section, which is then missing from the file's
/// total; the emission warns.
///
/// # Process entries
///
/// Without negative weights, process `p` declares `XSECUP_p = Σₖ σₖ·f_{pk}`, `f_{pk}` its share of part
/// `k`'s generator weight, which is exactly the written weights of its events
/// over `N`; where a process number is one part, as `@N` is one multiplicity, it
/// is that part's integrated `σₖ`. `XERRUP_p = √(Σₖ (f_{pk}Δσₖ)² + σₖ²f_{pk}(1 −
/// f_{pk})/nₖ)`: the integration's error, and the share's sampling error where a
/// part holds several processes. A single process entry takes the file's whole
/// total. With them, both sums run over the two signs of each part
/// ([`process_share`]), the negative one's cross section subtracted.
///
/// # What buffering costs
///
/// One `LheParticle` is 80 bytes and one `LheEvent` 88 inline plus 80 per leg on
/// the heap, so a held sample runs at roughly 424 B/event for a `2 → 2`, 504 B for
/// a `2 → 3` and 850 B for a `2 → 7` — about 42 MB for 100 000 `2 → 2` events.
/// 100 000 is the traditional ceiling for a single MadGraph sampling run, which is
/// why holding the sample is an acceptable default; a run far past it wants a
/// streaming strategy instead.
#[derive(Clone, Copy, Debug, Default)]
pub struct Buffer;

/// A part's events and how they normalise.
#[derive(Clone, Copy, Debug, Default)]
struct PartTally {
    sums: WeightSums,
    /// The factor each of the part's positive and each of its negative generator
    /// weights is multiplied by to give its `XWGTUP`; neither is negative.
    scale: [f64; 2],
}

impl UnweightStrategy for Buffer {
    fn weight_strategy(&self, norm: EventNorm) -> WeightStrategy {
        norm_rule(norm).idwtup
    }

    fn describe(&self) -> String {
        "buffered (event_norm = average: IDWTUP = -4, XWGTUP in pb, sigma = mean weight; sum: \
         IDWTUP = -3, sigma = summed weight; unity: IDWTUP = -3, every XWGTUP = 1; each part's \
         weights normalised to its integration)"
            .to_string()
    }

    fn emit(
        &self,
        source: &mut dyn EventSource,
        plan: &EmitPlan,
        sink: &mut dyn Write,
    ) -> Result<EmitSummary, EmitError> {
        plan.check_moduli()?;
        let events = draw_all(source, plan.nevents)?;
        let n = events.len();
        let parts = plan.part_sigmas();
        let (tally, by_process) = tally_parts(plan, &events, &parts)?;
        let norm = plan.event_norm;

        let sample_sigma_pb = source.sigma_pb();
        let sample_sigma_abs_pb = source.sigma_abs_pb();
        let sample_sigma_err_pb =
            sample_estimate_error(sample_sigma_abs_pb, events.iter().map(|e| e.weight));
        let header = buffered_header(
            plan,
            &tally,
            &parts,
            (sample_sigma_pb, sample_sigma_err_pb),
            sample_sigma_abs_pb,
        );

        let processes = buffered_processes(plan, &events, &tally, &parts, &by_process)?;
        let xsec_pb: f64 = processes.iter().map(|p| p.xsec_pb).sum();
        let xmax = processes.iter().map(|p| p.xmax).fold(0.0f64, f64::max);

        let init = init_block(plan, self.weight_strategy(norm), processes);
        let mut writer = begin(sink, &init, Some(&header), plan)?;
        for (c, chunk) in events.chunks(FINISH_CHUNK).enumerate() {
            let finished: Vec<LheEvent> = chunk
                .par_iter()
                .enumerate()
                .map(|(i, event)| {
                    let xwgtup = written_weight(norm, &tally[event.part], event.weight);
                    finished_record(event, xwgtup, plan, c * FINISH_CHUNK + i)
                })
                .collect::<Result<_, _>>()?;
            for record in &finished {
                writer.write_event(record)?;
            }
        }
        let written = writer.events_written();
        writer.finish()?;

        let mut sums = WeightSums::default();
        tally.iter().for_each(|t| sums.absorb(&t.sums));
        Ok(EmitSummary {
            drawn: n,
            written,
            xsec_pb,
            sample_sigma_pb,
            sample_sigma_err_pb,
            sample_sigma_abs_pb,
            negative: sums.events[1],
            xmax,
            duplicates: 0,
            mean_source_weight: sums.mean_modulus(),
            parts: Vec::new(),
        })
    }
}

/// What an `event_norm` makes [`Buffer`] write: the one place the setting is
/// decided.
///
/// MadGraph's rule is `MultiEventFile.unweight` (`lhe_parser.py:1225-1239`) and
/// `EventFile.unweight` (`lhe_parser.py:519-527`, `lha_stra = -1*abs(strategy)`
/// with the sign of the strategy kept): `average` weights sum to `N` times the
/// cross section and are declared `IDWTUP = -4`; `sum` weights sum to the cross
/// section (`-3`); `unity` writes weight one (`-3`).
#[derive(Clone, Copy)]
struct NormRule {
    /// The `IDWTUP` the file declares.
    idwtup: WeightStrategy,
    /// Whether a part's weights sum to its `σₖ` (`sum`), and not to `N σₖ` over
    /// the file's `N` events (the mean is then `σₖ`).
    sums_to_sigma: bool,
    /// Whether every event is written at weight one, or minus one, an overweight
    /// event keeping no weight above the rest.
    flatten: bool,
}

fn norm_rule(norm: EventNorm) -> NormRule {
    match norm {
        EventNorm::Average => NormRule {
            idwtup: WeightStrategy::MeanCrossSectionPb,
            sums_to_sigma: false,
            flatten: false,
        },
        EventNorm::Sum => NormRule {
            idwtup: WeightStrategy::SumCrossSectionPb,
            sums_to_sigma: true,
            flatten: false,
        },
        EventNorm::Unity => NormRule {
            idwtup: WeightStrategy::SumCrossSectionPb,
            sums_to_sigma: false,
            flatten: true,
        },
    }
}

/// The `XWGTUP` of an event of generator weight `w` in the part of `tally`, under
/// `norm`; its sign is `w`'s.
fn written_weight(norm: EventNorm, tally: &PartTally, w: f64) -> f64 {
    if norm_rule(norm).flatten {
        1f64.copysign(w)
    } else {
        tally.scale[sign_slot(w)] * w
    }
}

/// The modulus of the generator weight by process slot, part and sign.
type ProcessModuli = Vec<Vec<[f64; 2]>>;

/// Each part's tally of `events`, its normalising scales set, and the modulus of
/// the generator weight per `(process slot, part)` and sign. An event naming a
/// part, a sign or a process the plan does not declare is refused.
fn tally_parts(
    plan: &EmitPlan,
    events: &[WeightedEvent],
    parts: &[PartSigma],
) -> Result<(Vec<PartTally>, ProcessModuli), EmitError> {
    let slots = plan.process_ids.len().max(1);
    let mut tally = vec![PartTally::default(); parts.len()];
    let mut by_process = vec![vec![[0.0f64; 2]; parts.len()]; slots];
    for event in events {
        admit(parts, event)?;
        tally[event.part].sums.add(event.weight);
        by_process[process_slot(plan, event.record.process_id)?][event.part]
            [sign_slot(event.weight)] += event.weight.abs();
    }
    let n = events.len();
    for (t, part) in tally.iter_mut().zip(parts) {
        // Averaged weights have the part contribute `σₖ` as their mean over the
        // file's `n` events, and summed weights as their sum, `n` times smaller
        // each.
        let events_per_weight = if norm_rule(plan.event_norm).sums_to_sigma {
            1.0
        } else {
            n as f64
        };
        let sigma = part.by_sign();
        t.scale = [0, 1].map(|sign| ratio(sigma[sign] * events_per_weight, t.sums.modulus[sign]));
    }
    Ok((tally, by_process))
}

/// [`Buffer`]'s `<header>` text: the plan's own header, the sample's estimate
/// before normalisation, and with several parts each part's estimate against
/// the integration it is normalised to. Each part's comparison is also logged,
/// with a warning for a part that drew no event, or none of one sign, and so
/// is missing from the file's total.
fn buffered_header(
    plan: &EmitPlan,
    tally: &[PartTally],
    parts: &[PartSigma],
    (sample_sigma_pb, sample_sigma_err_pb): (f64, f64),
    sample_sigma_abs_pb: f64,
) -> String {
    let total_weight: f64 = tally.iter().map(|t| t.sums.total()).sum();
    let mut header = plan.header.clone().map(|h| h + "\n").unwrap_or_default();
    header += &format!("{SAMPLE_ESTIMATE_LINE} {sample_sigma_pb:.6e} +- {sample_sigma_err_pb:.6e}");
    for (k, (t, part)) in tally.iter().zip(parts).enumerate() {
        // The sample's `W/T` times the part's own summed weights.
        let own = ratio(sample_sigma_abs_pb * t.sums.net(), total_weight);
        let own_err = t
            .sums
            .estimate_error(ratio(sample_sigma_abs_pb * t.sums.total(), total_weight));
        let events = t.sums.count();
        if parts.len() > 1 {
            header += &format!(
                "\npart {k}: {events} events, sample estimate before normalisation {own:.6e} +- \
                 {own_err:.6e}, normalised to {:.6e} +- {:.6e}",
                part.sigma_pb, part.sigma_err_pb
            );
        }
        tracing::info!(
            "part {k}: {events} events, sample estimate {own:.6e} ± {own_err:.6e} against the \
             integration's {:.6e} ± {:.6e} ({:+.3}%)",
            part.sigma_pb,
            part.sigma_err_pb,
            if part.sigma_pb != 0.0 {
                100.0 * (own / part.sigma_pb - 1.0)
            } else {
                0.0
            }
        );
        let missing = part.by_sign();
        for (sign, name) in ["positive", "negative"].into_iter().enumerate() {
            if t.sums.events[sign] == 0 && missing[sign] != 0.0 {
                tracing::warn!(
                    "part {k} drew no event of {name} weight, so the {:.6e} integrated there is \
                     missing from the file",
                    missing[sign]
                );
            }
        }
    }
    header
}

/// [`Buffer`]'s process entries (see its "Process entries" section): each
/// process's share of every part's integrated cross section and error, and as
/// its `XMAXUP` the largest modulus of a weight it writes.
fn buffered_processes(
    plan: &EmitPlan,
    events: &[WeightedEvent],
    tally: &[PartTally],
    parts: &[PartSigma],
    by_process: &[Vec<[f64; 2]>],
) -> Result<Vec<LheProcess>, EmitError> {
    let mut max_written = vec![0.0f64; by_process.len()];
    for event in events {
        let slot = process_slot(plan, event.record.process_id)?;
        let w = written_weight(plan.event_norm, &tally[event.part], event.weight);
        max_written[slot] = max_written[slot].max(w.abs());
    }
    Ok(by_process
        .iter()
        .zip(max_written)
        .enumerate()
        .map(|(p, (weights, xmax))| {
            let (mut xsec, mut var) = (0.0f64, 0.0f64);
            for ((t, part), w) in tally.iter().zip(parts).zip(weights) {
                let (own, variance) = process_share(
                    part,
                    [0, 1].map(|sign| ratio(w[sign], t.sums.modulus[sign])),
                    t.sums.events.map(|n| n as f64),
                );
                xsec += own;
                var += variance;
            }
            LheProcess {
                xsec_pb: xsec,
                xerr_pb: var.sqrt(),
                xmax,
                id: plan.process_ids.get(p).copied().unwrap_or(1),
            }
        })
        .collect())
}

/// How many copies of an event of weight modulus `w` a stochastic-rounding pass
/// writes: `floor(w)` certainly, plus one more with probability `frac(w)`.
///
/// The mean is exactly `w`, so the multiplicity carries the weight without
/// distorting the cross section, and the variance is `f(1−f) ≤ ¼` with
/// `f = frac(w)` — strictly below the `Var = w` of a Poisson draw with the same
/// mean, and exactly zero on the integer weights that make up almost the whole
/// sample. For `w ≤ 1` it degenerates to plain accept/reject, so it changes only
/// the overweight tail.
pub(crate) fn stochastic_multiplicity(weight: f64, rng: &mut impl Rng) -> u64 {
    if !(weight > 0.0) {
        return 0;
    }
    let whole = weight.floor();
    let frac = weight - whole;
    let mut copies = whole as u64;
    if frac > 0.0 && rng.random::<f64>() < frac {
        copies += 1;
    }
    copies
}

/// Write each event `floor(w) + Bernoulli(frac(w))` times at unit weight
/// (`IDWTUP = +3`).
///
/// Every `<init>` quantity is known before the first draw — `XSECUP` is the
/// integration's, `XMAXUP` is `1`, every `XWGTUP` is `1` — so this is a single
/// streaming pass over the source with no buffer, no second pass and no need for a
/// seekable sink.
///
/// The multiplicity is drawn from a stream of its own off `seed`, so the same
/// seed reproduces the same file and the coin flips never disturb the generator's
/// own stream.
///
/// A sample with negative weights is refused: `IDWTUP = +3` declares every weight
/// to be `+1`. The same file with signs is [`UnitWeight`]'s under
/// `event_norm = unity`, which declares `-3`.
#[derive(Clone, Copy, Debug)]
pub struct StochasticRounding {
    pub(crate) seed: u64,
}

impl StochasticRounding {
    pub fn new(seed: u64) -> Self {
        StochasticRounding { seed }
    }

    /// Whether the strategy can write a file under `norm`: its unit weights are
    /// declared `IDWTUP = +3`, which is no `event_norm` but its own, so only the
    /// card default `average` is honoured. The emitter and the command line both
    /// refuse on this.
    pub fn honours(norm: EventNorm) -> bool {
        norm == EventNorm::Average
    }
}

/// Run a rounding pass over `source` without writing, its multiplicities drawn
/// off `seed` as the writing pass will draw them, and return each process's
/// written-event count of each sign as its share and the total written.
fn count_written(
    seed: u64,
    source: &mut dyn EventSource,
    plan: &EmitPlan,
) -> Result<(Vec<ProcessShare>, usize), EmitError> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    rng.set_stream(ROUNDING_STREAM);
    let mut shares = vec![ProcessShare::default(); plan.process_ids.len().max(1)];
    let mut written = 0usize;
    let mut drawn = 0usize;
    while written < plan.nevents {
        let Some(event) = source.next_event() else {
            return Err(EmitError::Exhausted {
                wanted: plan.nevents,
                drawn,
            });
        };
        drawn += 1;
        let copies = stochastic_multiplicity(event.weight.abs(), &mut rng);
        written += copies as usize;
        if copies > 0 {
            let slot = process_slot(plan, event.record.process_id)?;
            shares[slot][sign_slot(event.weight)] += copies as f64;
        }
    }
    Ok((shares, written))
}

impl UnweightStrategy for StochasticRounding {
    fn weight_strategy(&self, _norm: EventNorm) -> WeightStrategy {
        WeightStrategy::UnitWeight
    }

    fn describe(&self) -> String {
        format!(
            "streaming stochastic rounding, IDWTUP = +3 (unit weights, seed {})",
            self.seed
        )
    }

    fn emit(
        &self,
        source: &mut dyn EventSource,
        plan: &EmitPlan,
        sink: &mut dyn Write,
    ) -> Result<EmitSummary, EmitError> {
        if !Self::honours(plan.event_norm) {
            return Err(EmitError::EventNormUnsupported {
                strategy: "stochastic rounding",
                norm: plan.event_norm,
            });
        }
        // Unit weights leave each part's share of the file to the realised sample,
        // so a sum over phase spaces would not carry each part's integration.
        if plan.parts.len() > 1 {
            return Err(EmitError::PartsUnsupported {
                strategy: "stochastic rounding",
                parts: plan.parts.len(),
            });
        }
        plan.check_moduli()?;
        if plan.is_signed() {
            return Err(EmitError::SignUnsupported {
                strategy: "stochastic rounding",
            });
        }
        // Several processes need their shares in `<init>` before the first event
        // is written, so the sample is drawn once to count them and then again, the
        // source restarted and the rounding stream reseeded, to write it: the two
        // passes are the same sequence, so the shares are the file's own.
        let shares = if plan.process_ids.len() > 1 {
            let (shares, _) = count_written(self.seed, source, plan)?;
            source.restart();
            shares
        } else {
            Vec::new()
        };
        let init = init_block(
            plan,
            self.weight_strategy(plan.event_norm),
            shared_processes(plan, &shares, 1.0),
        );
        let mut writer = begin(sink, &init, plan.header.as_deref(), plan)?;

        let mut rng = ChaCha8Rng::seed_from_u64(self.seed);
        rng.set_stream(ROUNDING_STREAM);

        let _span = tracing::info_span!("unweight").entered();
        let mut drawn = 0usize;
        let mut duplicates = 0u64;
        let mut sums = WeightSums::default();
        progress::unweighting(0, plan.nevents as u64);
        while writer.events_written() < plan.nevents as u64 {
            let Some(event) = source.next_event() else {
                return Err(EmitError::Exhausted {
                    wanted: plan.nevents,
                    drawn,
                });
            };
            drawn += 1;
            if event.weight < 0.0 {
                return Err(EmitError::SignUnsupported {
                    strategy: "stochastic rounding",
                });
            }
            sums.add(event.weight);
            // Every copy of an event is written before the loop re-checks the
            // budget: truncating an event's copies mid-way would bias exactly the
            // overweight tail this strategy exists to represent.
            let copies = stochastic_multiplicity(event.weight, &mut rng);
            duplicates += copies.saturating_sub(1);
            let record = finished_record(&event, 1.0, plan, drawn - 1)?;
            write_copies(&mut writer, &record, copies)?;
            progress::unweighting(writer.events_written(), plan.nevents as u64);
        }
        let written = writer.events_written();
        let sample_sigma_pb = source.sigma_pb();
        let sample_sigma_abs_pb = source.sigma_abs_pb();
        let summary = EmitSummary {
            drawn,
            written,
            xsec_pb: plan.sigma_pb,
            sample_sigma_pb,
            sample_sigma_err_pb: sums.estimate_error(sample_sigma_abs_pb),
            sample_sigma_abs_pb,
            negative: 0,
            xmax: 1.0,
            duplicates,
            mean_source_weight: sums.mean_modulus(),
            parts: Vec::new(),
        };
        writer.finish_with_record(Some(&sample_record("stochastic-rounding", plan, &summary)))?;
        Ok(summary)
    }
}

/// Write every event of the file at one `XWGTUP`, across every part and
/// process, each event `floor(w) + Bernoulli(frac(w))` times as
/// [`StochasticRounding`] does, so no weight is above the rest.
///
/// # The one weight
///
/// The accept/reject pass draws every channel of every part against one summed
/// maximum, so a generator weight is in the same units in every part and each
/// part's expected share of the written events is its share of the cross
/// section. The file therefore needs no per-part normalisation: its parts'
/// shares are the realised sample's, unbiased with a multinomial error, where
/// [`Buffer`] pins each part to its own integration. That is what lets this
/// strategy take a sum over several multiplicities or mass parts, which
/// [`StochasticRounding`] refuses.
///
/// The weight follows the card's `event_norm`, as [`Buffer`]'s does, so a
/// consumer reads the file the way it reads MadEvent's:
///
/// | `event_norm` | `IDWTUP` | every `XWGTUP` | σ of the file is |
/// |---|---|---|---|
/// | `average` | `-4` | σ | their mean |
/// | `sum` | `-3` | σ / N | their sum |
/// | `unity` | `-3` | `1` | — (`XSECUP`) |
///
/// with σ the integration's total cross section and N the file's written
/// events. A sample with negative weights has σ_abs, the integral of the weight's
/// modulus, in σ's place in the third column, and an event the sign of its
/// generator weight: the file's mean or sum is then an unbiased estimate of the
/// signed σ, off it by the fluctuation of the negative count,
/// `2·σ_abs·√(s(1 − s)/N)` at a negative share `s`. One modulus is kept in
/// preference to a mean of exactly σ, which would need the count before the
/// first event and would give every shard of a run its own weight, or none where
/// the counts cancel. `XSECUP` states the integration's signed σ, so a reader
/// loses nothing.
///
/// `XSECUP` per process is σ split by the process's share of the
/// written events (with the share's sampling error in `XERRUP`), and `XMAXUP`
/// is the one weight.
///
/// # Passes
///
/// `average` and `unity` with one process stream in a single pass. Several
/// processes need their shares in `<init>`, and `sum` needs N, before the first
/// event: the sample is then counted once and written on a second pass of the
/// restarted source, the rounding stream reseeded, so the count is the file's.
///
/// # What the copies cost
///
/// A copy carries no independent kinematics, so a sample of `N` records holds
/// fewer independent events than `N`; [`EmitSummary::duplicates`] counts the
/// records that are copies.
#[derive(Clone, Copy, Debug)]
pub struct UnitWeight {
    pub(crate) seed: u64,
}

impl UnitWeight {
    pub fn new(seed: u64) -> Self {
        UnitWeight { seed }
    }
}

impl UnweightStrategy for UnitWeight {
    fn weight_strategy(&self, norm: EventNorm) -> WeightStrategy {
        norm_rule(norm).idwtup
    }

    fn describe(&self) -> String {
        format!(
            "unit weight, one XWGTUP across every part and process (event_norm = average: \
             IDWTUP = -4, XWGTUP = sigma; sum: IDWTUP = -3, XWGTUP = sigma/N; unity: IDWTUP = -3, \
             XWGTUP = 1), overweights written floor(w) + Bernoulli(frac(w)) times (seed {})",
            self.seed
        )
    }

    fn emit(
        &self,
        source: &mut dyn EventSource,
        plan: &EmitPlan,
        sink: &mut dyn Write,
    ) -> Result<EmitSummary, EmitError> {
        plan.check_moduli()?;
        let norm = plan.event_norm;
        let parts = plan.part_sigmas();
        let (shares, counted) = if plan.splits_by_sample() || norm == EventNorm::Sum {
            let counted = count_written(self.seed, source, plan)?;
            source.restart();
            counted
        } else {
            (Vec::new(), 0)
        };
        let modulus = one_modulus(plan, counted);
        let init = init_block(
            plan,
            self.weight_strategy(norm),
            shared_processes(plan, &shares, modulus),
        );
        let mut writer = begin(sink, &init, plan.header.as_deref(), plan)?;

        let mut rng = ChaCha8Rng::seed_from_u64(self.seed);
        rng.set_stream(ROUNDING_STREAM);

        let _span = tracing::info_span!("unweight").entered();
        let mut drawn = 0usize;
        let mut duplicates = 0u64;
        let mut sums = WeightSums::default();
        let mut negative = 0u64;
        let mut part_written = vec![0u64; parts.len()];
        let mut part_drawn = vec![0u64; parts.len()];
        let mut part_duplicates = vec![0u64; parts.len()];
        let mut part_negative = vec![0u64; parts.len()];
        progress::unweighting(0, plan.nevents as u64);
        while writer.events_written() < plan.nevents as u64 {
            let Some(event) = source.next_event() else {
                return Err(EmitError::Exhausted {
                    wanted: plan.nevents,
                    drawn,
                });
            };
            drawn += 1;
            admit(&parts, &event)?;
            sums.add(event.weight);
            // Every copy is written before the budget is re-checked, as in
            // [`StochasticRounding`]: truncating an event's copies would bias
            // the overweight tail.
            let copies = stochastic_multiplicity(event.weight.abs(), &mut rng);
            part_written[event.part] += copies;
            if event.weight < 0.0 {
                negative += copies;
                part_negative[event.part] += copies;
            }
            part_drawn[event.part] += 1;
            part_duplicates[event.part] += copies.saturating_sub(1);
            duplicates += copies.saturating_sub(1);
            let record = finished_record(&event, modulus.copysign(event.weight), plan, drawn - 1)?;
            write_copies(&mut writer, &record, copies)?;
            progress::unweighting(writer.events_written(), plan.nevents as u64);
        }
        let written = writer.events_written();
        log_part_shares(&parts, &part_written, plan.sigma_abs_pb, written);

        let sample_sigma_pb = source.sigma_pb();
        let sample_sigma_abs_pb = source.sigma_abs_pb();
        let summary = EmitSummary {
            drawn,
            written,
            xsec_pb: plan.sigma_pb,
            sample_sigma_pb,
            sample_sigma_err_pb: sums.estimate_error(sample_sigma_abs_pb),
            sample_sigma_abs_pb,
            negative,
            xmax: modulus,
            duplicates,
            mean_source_weight: sums.mean_modulus(),
            parts: (0..parts.len())
                .map(|k| PartSample {
                    integration_sigma_pb: parts[k].sigma_pb,
                    quota: None,
                    drawn: part_drawn[k],
                    written: part_written[k],
                    duplicates: part_duplicates[k],
                    negative: part_negative[k],
                    sample_sigma_pb: None,
                    sample_sigma_err_pb: None,
                })
                .collect(),
        };
        writer.finish_with_record(Some(&sample_record("unit", plan, &summary)))?;
        Ok(summary)
    }
}

/// The modulus of every `XWGTUP` of a file at one weight, under the plan's
/// `event_norm`: `σ_abs`, `σ_abs/N` over the `written` events, or `1`.
fn one_modulus(plan: &EmitPlan, written: usize) -> f64 {
    match plan.event_norm {
        EventNorm::Average => plan.sigma_abs_pb,
        EventNorm::Sum => plan.sigma_abs_pb / written.max(1) as f64,
        EventNorm::Unity => 1.0,
    }
}

/// Each part's event count, `N·σₖ/σ` rounded systematically on the one
/// uniform `u ∈ [0, 1)`: part `k` takes `⌊Cₖ + u⌋ − ⌊Cₖ₋₁ + u⌋` events, with
/// `Cₖ = N·Σ_{i≤k} σᵢ/σ`.
///
/// Each count is `⌊N·σₖ/σ⌋` or one more, with mean exactly `N·σₖ/σ`, as an
/// independent `⌊·⌋ + Bernoulli(frac)` per part would give; drawing the
/// fractions jointly off one uniform is what makes the counts sum to `N`
/// exactly rather than on average. `None` when no part carries cross section.
pub(crate) fn part_quotas(n: usize, sigmas: &[f64], u: f64) -> Option<Vec<usize>> {
    let total: f64 = sigmas.iter().sum();
    if !(total > 0.0) || sigmas.iter().any(|s| !(*s >= 0.0)) {
        return None;
    }
    let mut quotas = Vec::with_capacity(sigmas.len());
    let mut cumulative = 0.0;
    let mut previous = 0usize;
    for (k, s) in sigmas.iter().enumerate() {
        cumulative += s;
        // The last boundary is `N` itself, so rounding in the running sum
        // cannot move the total.
        let boundary = if k + 1 == sigmas.len() {
            n
        } else {
            ((n as f64 * cumulative / total + u).floor() as usize).min(n)
        };
        let boundary = boundary.max(previous);
        quotas.push(boundary - previous);
        previous = boundary;
    }
    Some(quotas)
}

/// The part whose event is written next: part `k` with probability
/// `remaining[k] / Σ remaining`, read off the uniform `v`, so the parts are
/// interleaved as sampling without replacement interleaves them and every
/// prefix of the file is a fair sample of it.
fn next_part(remaining: &[u64], v: f64) -> usize {
    let total: u64 = remaining.iter().sum();
    let target = v * total as f64;
    let mut cumulative = 0.0;
    let mut last = 0;
    for (k, &r) in remaining.iter().enumerate() {
        if r == 0 {
            continue;
        }
        last = k;
        cumulative += r as f64;
        if target < cumulative {
            return k;
        }
    }
    last
}

/// Every event at one `XWGTUP` across every part and process, as
/// [`UnitWeight`] writes it, with each part's event count fixed to its share
/// of the integration rather than left to the realised sample.
///
/// # The counts
///
/// With negative weights every σ here is the integral of the weight's modulus,
/// `σ_abs`: it is what the events of a part are drawn from, whatever the sign of
/// the part's net cross section. The counts are pinned part by part, not sign by
/// sign, so the file's mean scatters about the signed σ by the negative count
/// alone, as [`UnitWeight`]'s does.
///
/// Part `k` gets `nₖ` events, `N·σₖ/σ` rounded systematically
/// ([`part_quotas`]) on one uniform from a stream of its own: `⌊N·σₖ/σ⌋` or
/// one more, with that mean, summing to `N` exactly. σₖ is the part's
/// integrated cross section, so each part's share of the file is pinned to the
/// integration up to the rounding. MadEvent's `@N` counts have the same mean
/// and the binomial scatter of one global accept/reject pass over channels
/// already scaled to their integrated σ; this removes that scatter.
///
/// Under MLM matching the parts are the `@N` multiplicities and σₖ their
/// pre-shower cross sections, as MadEvent's counts follow: the shower's veto
/// then removes events at each part's own efficiency, which is what makes the
/// merged cross section.
///
/// # The passes
///
/// Each part is drawn on a pass of its own over its own channels
/// ([`EventSource::next_event_in`]), so its events carry the weights of its
/// own maxima and one part's loose maxima cost only its own trials. In
/// expectation the total trials are those of one pass over every channel
/// (`N·Σⱼ w_maxⱼ/σ` either way); what changes is that the counts no longer
/// scatter. Which part's event comes next is drawn with probability
/// proportional to its remaining quota, on a stream of its own, so the parts
/// are interleaved and any prefix of the file is a fair sample. Overweights
/// are written `⌊w⌋ + Bernoulli(frac w)` times, every copy before the part's
/// count is re-checked, so a part can overshoot its quota by less than one
/// event's multiplicity rather than truncate the last event's copies.
///
/// A sample of one part is [`UnitWeight`]'s: the same pass, streams and
/// copies, so the same file after its header.
///
/// # The weight
///
/// As [`UnitWeight`]: under `event_norm` `average` every `XWGTUP` is σ
/// (`IDWTUP = -4`), under `sum` σ/N (`-3`), under `unity` `1` (`-3`), with σ
/// the integration's, or `±` those with σ_abs for σ in a sample with negative
/// weights. Shards of one grid under `average` or `unity` therefore
/// carry one weight whatever their size; under `sum` each shard is
/// normalised to its own N.
#[derive(Clone, Copy, Debug)]
pub struct Quota {
    pub(crate) seed: u64,
}

impl Quota {
    pub fn new(seed: u64) -> Self {
        Quota { seed }
    }

    /// Each part's quota for a file of `n` events.
    fn quotas(&self, plan: &EmitPlan, n: usize) -> Result<Vec<usize>, EmitError> {
        let mut rng = ChaCha8Rng::seed_from_u64(self.seed);
        rng.set_stream(QUOTA_STREAM);
        let sigmas: Vec<f64> = plan.parts.iter().map(|p| p.sigma_abs_pb).collect();
        part_quotas(n, &sigmas, rng.random()).ok_or(EmitError::PartsUnsupported {
            strategy: "quota (no part carries cross section)",
            parts: plan.parts.len(),
        })
    }

    /// One pass over the parts' sources, interleaved and rounded as the file
    /// is, handing `visit` each drawn event with its multiplicity and its
    /// index among the drawn events.
    fn pass(
        &self,
        source: &mut dyn EventSource,
        plan: &EmitPlan,
        quotas: &[usize],
        mut visit: impl FnMut(&WeightedEvent, u64, usize) -> Result<(), EmitError>,
    ) -> Result<QuotaPass, EmitError> {
        let mut order = ChaCha8Rng::seed_from_u64(self.seed);
        order.set_stream(ORDER_STREAM);
        let mut rounding = ChaCha8Rng::seed_from_u64(self.seed);
        rounding.set_stream(ROUNDING_STREAM);
        let mut out = QuotaPass {
            parts: quotas
                .iter()
                .zip(&plan.parts)
                .map(|(&q, part)| PartSample {
                    integration_sigma_pb: part.sigma_pb,
                    quota: Some(q as u64),
                    ..PartSample::default()
                })
                .collect(),
            sums: vec![WeightSums::default(); quotas.len()],
            ..QuotaPass::default()
        };
        let mut remaining: Vec<u64> = quotas.iter().map(|&q| q as u64).collect();
        let quota_of = |part: &PartSample| part.quota.unwrap_or(0);
        while remaining.iter().any(|&r| r > 0) {
            let k = next_part(&remaining, order.random());
            let Some(event) = source.next_event_in(k) else {
                return Err(EmitError::Exhausted {
                    wanted: plan.nevents,
                    drawn: out.drawn,
                });
            };
            if event.part != k {
                return Err(EmitError::UndeclaredPart(event.part));
            }
            admit(&plan.parts, &event)?;
            let copies = stochastic_multiplicity(event.weight.abs(), &mut rounding);
            visit(&event, copies, out.drawn)?;
            out.drawn += 1;
            out.duplicates += copies.saturating_sub(1);
            let part = &mut out.parts[k];
            part.drawn += 1;
            part.written += copies;
            part.duplicates += copies.saturating_sub(1);
            out.sums[k].add(event.weight);
            if event.weight < 0.0 {
                out.negative += copies;
                part.negative += copies;
            }
            remaining[k] = quota_of(part).saturating_sub(part.written);
        }
        Ok(out)
    }
}

/// What one [`Quota`] pass drew.
#[derive(Default)]
struct QuotaPass {
    drawn: usize,
    duplicates: u64,
    parts: Vec<PartSample>,
    /// Records written with a negative weight.
    negative: u64,
    /// Per part, the generator weights drawn.
    sums: Vec<WeightSums>,
}

impl UnweightStrategy for Quota {
    fn weight_strategy(&self, norm: EventNorm) -> WeightStrategy {
        norm_rule(norm).idwtup
    }

    fn describe(&self) -> String {
        format!(
            "quota: each part's events N*sigma_k/sigma, rounded systematically, at one XWGTUP \
             across every part and process (event_norm = average: IDWTUP = -4, XWGTUP = sigma; \
             sum: IDWTUP = -3, XWGTUP = sigma/N; unity: IDWTUP = -3, XWGTUP = 1), overweights \
             written floor(w) + Bernoulli(frac(w)) times (seed {})",
            self.seed
        )
    }

    fn emit(
        &self,
        source: &mut dyn EventSource,
        plan: &EmitPlan,
        sink: &mut dyn Write,
    ) -> Result<EmitSummary, EmitError> {
        if plan.parts.len() < 2 {
            return UnitWeight::new(self.seed).emit(source, plan, sink);
        }
        plan.check_moduli()?;
        if !source.draws_by_part() {
            return Err(EmitError::PartsUnsupported {
                strategy: "quota (the source draws its parts in one pass)",
                parts: plan.parts.len(),
            });
        }
        let norm = plan.event_norm;
        let quotas = self.quotas(plan, plan.nevents)?;

        // Several processes need their shares in `<init>`, and `sum` needs N,
        // before the first event: the sample is drawn once to count them and
        // again, every stream reseeded, to write it.
        let (shares, counted) = if plan.splits_by_sample() || norm == EventNorm::Sum {
            let mut shares = vec![ProcessShare::default(); plan.process_ids.len().max(1)];
            let counted = self.pass(source, plan, &quotas, |event, copies, _| {
                if copies > 0 {
                    let slot = process_slot(plan, event.record.process_id)?;
                    shares[slot][sign_slot(event.weight)] += copies as f64;
                }
                Ok(())
            })?;
            source.restart();
            let written = counted.parts.iter().map(|p| p.written).sum::<u64>() as usize;
            (shares, written)
        } else {
            (Vec::new(), 0)
        };
        let modulus = one_modulus(plan, counted);
        let init = init_block(
            plan,
            self.weight_strategy(norm),
            shared_processes(plan, &shares, modulus),
        );
        let mut writer = begin(sink, &init, plan.header.as_deref(), plan)?;

        let _span = tracing::info_span!("unweight").entered();
        progress::unweighting(0, plan.nevents as u64);
        let pass = self.pass(source, plan, &quotas, |event, copies, index| {
            let record = finished_record(event, modulus.copysign(event.weight), plan, index)?;
            write_copies(&mut writer, &record, copies)?;
            progress::unweighting(writer.events_written(), plan.nevents as u64);
            Ok(())
        })?;
        let written = writer.events_written();

        let parts: Vec<PartSample> = pass
            .parts
            .iter()
            .zip(&pass.sums)
            .enumerate()
            .map(|(k, (part, sums))| {
                let sigma = source.part_sigma_pb(k);
                PartSample {
                    sample_sigma_pb: sigma,
                    sample_sigma_err_pb: source
                        .part_sigma_abs_pb(k)
                        .map(|modulus| sums.estimate_error(modulus)),
                    ..*part
                }
            })
            .collect();
        log_part_quotas(&plan.parts, &parts);
        let mut sums = WeightSums::default();
        pass.sums.iter().for_each(|part| sums.absorb(part));
        let sample_sigma_pb = source.sigma_pb();
        let sample_sigma_abs_pb = source.sigma_abs_pb();
        let summary = EmitSummary {
            drawn: pass.drawn,
            written,
            xsec_pb: plan.sigma_pb,
            sample_sigma_pb,
            sample_sigma_err_pb: sums.estimate_error(sample_sigma_abs_pb),
            sample_sigma_abs_pb,
            negative: pass.negative,
            xmax: modulus,
            duplicates: pass.duplicates,
            mean_source_weight: sums.mean_modulus(),
            parts,
        };
        writer.finish_with_record(Some(&sample_record("quota", plan, &summary)))?;
        Ok(summary)
    }
}

/// Log each part's quota and its own pass's estimate against its
/// integration, as a pull over the two errors in quadrature: with the counts
/// pinned, this is what measures each part's accept/reject pass.
fn log_part_quotas(parts: &[PartSigma], samples: &[PartSample]) {
    for (k, (part, sample)) in parts.iter().zip(samples).enumerate() {
        let (Some(quota), Some(sigma), Some(sigma_err)) = (
            sample.quota,
            sample.sample_sigma_pb,
            sample.sample_sigma_err_pb,
        ) else {
            continue;
        };
        let err = part.sigma_err_pb.hypot(sigma_err);
        let pull = if err > 0.0 {
            (sigma - part.sigma_pb) / err
        } else {
            0.0
        };
        tracing::info!(
            "part {k}: {} events written for a quota of {quota}, {} of them copies; its pass \
             estimates {sigma:.6e} ± {sigma_err:.6e} against the integration's {:.6e} ± {:.6e} \
             (pull {pull:+.2})",
            sample.written,
            sample.duplicates,
            part.sigma_pb,
            part.sigma_err_pb
        );
    }
}

/// The line that opens every copy's `<event>` block after its particle lines,
/// `#vibegraph copy k of m`, where MadGraph writes its own `#` lines.
pub const COPY_MARKER: &str = "#vibegraph copy";

/// Write an event's `copies` records: the first as it is, every further one
/// with a `#vibegraph copy k of m` line ahead of its trailer, so a copy can
/// be told from an independent event.
fn write_copies<W: Write>(
    writer: &mut LheWriter<W>,
    record: &LheEvent,
    copies: u64,
) -> Result<(), EmitError> {
    for k in 1..=copies {
        if k == 1 {
            writer.write_event(record)?;
        } else {
            let mut copy = record.clone();
            copy.trailer
                .insert(0, format!("{COPY_MARKER} {k} of {copies}"));
            writer.write_event(&copy)?;
        }
    }
    Ok(())
}

/// The opening line of the record [`sample_record`] writes.
pub const SAMPLE_RECORD: &str = "vibegraph sample record";

/// The sample's closing record: the strategy, the events drawn and the
/// records written and copied, the sample's own estimate against the
/// integration, for a sample with negative weights the records of negative weight
/// and the same comparison of the absolute cross section, and per part the first
/// one again, as `key value` pairs, a line each.
/// Written after the last event, so it needs no extra pass, and read back by
/// [`sample_records_in`].
///
/// A file concatenated from several (each later file's header and `<init>`
/// stripped, its events appended) carries each file's record where that
/// file's events ended; each describes its own file, not the whole.
fn sample_record(strategy: &str, plan: &EmitPlan, summary: &EmitSummary) -> String {
    let mut lines = vec![
        SAMPLE_RECORD.to_string(),
        format!("strategy {strategy}"),
        format!(
            "drawn {} written {} duplicates {}",
            summary.drawn, summary.written, summary.duplicates
        ),
        format!(
            "sample {:.6e} +- {:.6e} integration {:.6e} +- {:.6e}",
            summary.sample_sigma_pb, summary.sample_sigma_err_pb, plan.sigma_pb, plan.sigma_err_pb
        ),
    ];
    if plan.is_signed() {
        lines.push(format!(
            "modulus negative {} sample {:.6e} integration {:.6e}",
            summary.negative, summary.sample_sigma_abs_pb, plan.sigma_abs_pb
        ));
    }
    for (k, (part, sample)) in plan.parts.iter().zip(&summary.parts).enumerate() {
        let quota = sample
            .quota
            .map_or_else(|| "-".to_string(), |q| q.to_string());
        let estimate = match (sample.sample_sigma_pb, sample.sample_sigma_err_pb) {
            (Some(s), Some(e)) => format!("{s:.6e} +- {e:.6e}"),
            _ => "- +- -".to_string(),
        };
        lines.push(format!(
            "part {k} quota {quota} drawn {} written {} duplicates {} sample {estimate} \
             integration {:.6e} +- {:.6e}",
            sample.drawn, sample.written, sample.duplicates, part.sigma_pb, part.sigma_err_pb
        ));
    }
    lines.join("\n")
}

/// A closing record read back out of a file's text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SampleRecord {
    pub strategy: String,
    pub drawn: u64,
    pub written: u64,
    pub duplicates: u64,
    pub sample: (f64, f64),
    pub integration: (f64, f64),
    /// The sample's negative weights; `None` where its integration had none.
    pub modulus: Option<ModulusRecord>,
    pub parts: Vec<PartRecord>,
}

/// The line of a [`SampleRecord`] a sample with negative weights has: its records
/// of negative weight, and the absolute cross section as the sample estimated it
/// and as it was integrated, in picobarns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModulusRecord {
    pub negative: u64,
    pub sample_pb: f64,
    pub integration_pb: f64,
}

/// One part's line of a [`SampleRecord`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartRecord {
    pub quota: Option<u64>,
    pub drawn: u64,
    pub written: u64,
    pub duplicates: u64,
    pub sample: Option<(f64, f64)>,
}

/// Every closing record in `text`, in file order: one for a file as written,
/// one per file of a concatenation.
pub fn sample_records_in(text: &str) -> Vec<SampleRecord> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.trim() != SAMPLE_RECORD {
            continue;
        }
        let mut record = SampleRecord::default();
        for line in lines.by_ref() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let value = |key: &str| -> Option<&str> {
                let i = words.iter().position(|w| *w == key)?;
                words.get(i + 1).copied()
            };
            let pair = |key: &str| -> Option<(f64, f64)> {
                let i = words.iter().position(|w| *w == key)?;
                Some((
                    words.get(i + 1)?.parse().ok()?,
                    words.get(i + 3)?.parse().ok()?,
                ))
            };
            let count = |key: &str| value(key).and_then(|v| v.parse().ok()).unwrap_or(0);
            match words.first().copied() {
                Some("strategy") => record.strategy = value("strategy").unwrap_or("").to_string(),
                Some("drawn") => {
                    record.drawn = count("drawn");
                    record.written = count("written");
                    record.duplicates = count("duplicates");
                }
                Some("sample") => {
                    record.sample = pair("sample").unwrap_or_default();
                    record.integration = pair("integration").unwrap_or_default();
                }
                Some("modulus") => {
                    let number = |key| value(key).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                    record.modulus = Some(ModulusRecord {
                        negative: count("negative"),
                        sample_pb: number("sample"),
                        integration_pb: number("integration"),
                    });
                }
                Some("part") => record.parts.push(PartRecord {
                    quota: value("quota").and_then(|v| v.parse().ok()),
                    drawn: count("drawn"),
                    written: count("written"),
                    duplicates: count("duplicates"),
                    sample: pair("sample"),
                }),
                _ => break,
            }
        }
        out.push(record);
    }
    out
}

/// Log each part's share of a unit-weight file against its integration: the
/// file's `σ·nₖ/N` beside `σₖ`, both of the weight's modulus, and the pull of the difference on the binomial
/// error of the share, `σ·√(fₖ(1 − fₖ)/N)` with `fₖ = σₖ/σ`, and the
/// integration's own errors.
fn log_part_shares(parts: &[PartSigma], written: &[u64], sigma_abs_pb: f64, total: u64) {
    if parts.len() < 2 || total == 0 || sigma_abs_pb == 0.0 {
        return;
    }
    let n = total as f64;
    for (k, (part, &nk)) in parts.iter().zip(written).enumerate() {
        let file = sigma_abs_pb * nk as f64 / n;
        let f = part.sigma_abs_pb / sigma_abs_pb;
        let err =
            (sigma_abs_pb * sigma_abs_pb * f * (1.0 - f) / n + part.sigma_err_pb.powi(2)).sqrt();
        let pull = if err > 0.0 {
            (file - part.sigma_abs_pb) / err
        } else {
            0.0
        };
        tracing::info!(
            "part {k}: {nk} of {total} events, the file's {file:.6e} against the integration's \
             {:.6e} ± {:.6e} (pull {pull:+.2})",
            part.sigma_abs_pb,
            part.sigma_err_pb
        );
    }
}

#[cfg(test)]
mod signed_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lhef::parse::LheFile;
    use crate::lhef::record::{LheParticle, STATUS_INCOMING, STATUS_OUTGOING};

    /// A source with a fixed weight sequence and a fixed pretend cross section, so
    /// a strategy can be checked against a sample whose every property is known in
    /// closed form.
    struct FixedWeights {
        weights: Vec<f64>,
        next: usize,
        sigma_pb: f64,
    }

    impl FixedWeights {
        fn new(weights: Vec<f64>, sigma_pb: f64) -> Self {
            FixedWeights {
                weights,
                next: 0,
                sigma_pb,
            }
        }
    }

    fn record(index: usize) -> LheEvent {
        let leg = |status, pz: f64| LheParticle {
            pdg: 13,
            status,
            mothers: if status == STATUS_INCOMING {
                [0, 0]
            } else {
                [1, 2]
            },
            color: [0, 0],
            momentum: [50.0, 0.0, index as f64, pz],
            mass: 0.0,
            lifetime: 0.0,
            spin: 1.0,
        };
        LheEvent {
            attributes: Vec::new(),
            process_id: 1,
            weight: f64::NAN,
            scale: 91.188,
            alpha_qed: 0.0075,
            alpha_qcd: 0.0,
            particles: vec![
                leg(STATUS_INCOMING, 50.0),
                leg(STATUS_INCOMING, -50.0),
                leg(STATUS_OUTGOING, 30.0),
                leg(STATUS_OUTGOING, -30.0),
            ],
            trailer: Vec::new(),
            source: None,
        }
    }

    impl EventSource for FixedWeights {
        fn next_event(&mut self) -> Option<WeightedEvent> {
            let weight = *self.weights.get(self.next % self.weights.len())?;
            let event = WeightedEvent {
                record: record(self.next),
                weight,
                part: 0,
                reweights: Vec::new(),
                lo_record: None,
            };
            self.next += 1;
            Some(event)
        }
        fn restart(&mut self) {
            self.next = 0;
        }
        fn sigma_abs_pb(&self) -> f64 {
            self.sigma_pb()
        }
        fn sigma_pb(&self) -> f64 {
            self.sigma_pb
        }
    }

    fn plan(nevents: usize, sigma_pb: f64) -> EmitPlan {
        EmitPlan {
            nevents,
            sigma_pb,
            sigma_err_pb: 0.01 * sigma_pb,
            sigma_abs_pb: sigma_pb,
            parts: Vec::new(),
            beam_pdg: [-11, 11],
            beam_energy: [45.6, 45.6],
            pdf_group: [0, 0],
            pdf_set: [0, 0],
            process_ids: vec![1],
            process_sigmas: Vec::new(),
            trailer: Vec::new(),
            header: None,
            header_blocks: Vec::new(),
            reweights: Vec::new(),
            event_norm: EventNorm::Average,
            systematics: None,
        }
    }

    fn emit_to_string(
        strategy: &dyn UnweightStrategy,
        source: &mut dyn EventSource,
        plan: &EmitPlan,
    ) -> (String, EmitSummary) {
        let mut out = Vec::new();
        let summary = strategy.emit(source, plan, &mut out).expect("emit");
        (String::from_utf8(out).expect("ASCII"), summary)
    }

    /// `IDWTUP = -4` promises a consumer that the cross section is the mean of the
    /// event weights. That has to hold of the bytes, not of the intent, so it is
    /// read back out of the parsed file.
    #[test]
    fn buffered_weights_have_the_cross_section_as_their_mean() {
        let weights = vec![1.0, 1.0, 1.0, 2.5, 1.0, 1.0, 8.4, 1.0];
        let sigma = 17.25;
        let mut source = FixedWeights::new(weights.clone(), sigma);
        let plan = plan(weights.len(), sigma);
        let (text, summary) = emit_to_string(&Buffer, &mut source, &plan);

        let file = LheFile::parse(&text).expect("our own file parses");
        assert_eq!(
            file.init.weight_strategy,
            WeightStrategy::MeanCrossSectionPb
        );
        assert_eq!(file.events.len(), weights.len());
        let mean: f64 =
            file.events.iter().map(|e| e.weight).sum::<f64>() / file.events.len() as f64;
        assert!(
            (mean / sigma - 1.0).abs() < 1e-7,
            "mean XWGTUP {mean} vs sigma {sigma}"
        );
        assert!((file.init.processes[0].xsec_pb / sigma - 1.0).abs() < 1e-6);

        // XMAXUP has to bound what was written, and the overweight event has to
        // still be recognisable as one: a strategy that clipped the tail would
        // leave XMAXUP at the ordinary weight.
        let largest = file.events.iter().map(|e| e.weight).fold(0.0f64, f64::max);
        assert!((summary.xmax / largest - 1.0).abs() < 1e-6);
        assert!(
            largest > 8.0 * mean / summary.mean_source_weight,
            "the 8.4x event did not survive into the file"
        );
    }

    /// The three `event_norm` values on one overweight-carrying sample: the
    /// `IDWTUP`, the weights and their relation to the integration's σ.
    ///
    /// `average` is the baseline (mean `XWGTUP` = σ); `sum` is the same weights
    /// divided by the event count (Σ `XWGTUP` = σ); `unity` writes one for every
    /// event. Under all three `XSECUP` is σ. A `sum` file that kept the `average`
    /// weights fails the sum and the ratio; one that flattened them fails the
    /// ratio; an `average` file that divided by the count fails the mean.
    #[test]
    fn event_norm_sets_the_idwtup_and_the_weights() {
        let weights = vec![1.0, 1.0, 1.0, 2.5, 1.0, 1.0, 8.4, 1.0];
        let sigma = 17.25;
        let written = |norm: EventNorm| {
            let mut source = FixedWeights::new(weights.clone(), sigma);
            let mut plan = plan(weights.len(), sigma);
            plan.event_norm = norm;
            let (text, summary) = emit_to_string(&Buffer, &mut source, &plan);
            (LheFile::parse(&text).expect("our own file parses"), summary)
        };
        let n = weights.len() as f64;
        let (average, _) = written(EventNorm::Average);
        let (sum, sum_summary) = written(EventNorm::Sum);
        let (unity, unity_summary) = written(EventNorm::Unity);

        assert_eq!(
            average.init.weight_strategy,
            WeightStrategy::MeanCrossSectionPb
        );
        assert_eq!(sum.init.weight_strategy, WeightStrategy::SumCrossSectionPb);
        assert_eq!(
            unity.init.weight_strategy,
            WeightStrategy::SumCrossSectionPb
        );

        let mean: f64 = average.events.iter().map(|e| e.weight).sum::<f64>() / n;
        assert!((mean / sigma - 1.0).abs() < 1e-6, "average mean {mean}");
        let total: f64 = sum.events.iter().map(|e| e.weight).sum();
        assert!((total / sigma - 1.0).abs() < 1e-6, "sum total {total}");
        for (a, s) in average.events.iter().zip(&sum.events) {
            assert!(
                (s.weight * n / a.weight - 1.0).abs() < 1e-6,
                "sum weight {} is not the average weight {} over {n}",
                s.weight,
                a.weight
            );
        }
        assert!(unity.events.iter().all(|e| e.weight == 1.0));

        for file in [&average, &sum, &unity] {
            assert!((file.init.processes[0].xsec_pb / sigma - 1.0).abs() < 1e-6);
        }
        let largest = |file: &LheFile| file.events.iter().map(|e| e.weight).fold(0.0f64, f64::max);
        assert!((sum.init.processes[0].xmax / largest(&sum) - 1.0).abs() < 1e-6);
        assert!((sum_summary.xmax / largest(&sum) - 1.0).abs() < 1e-6);
        assert_eq!(unity.init.processes[0].xmax, 1.0);
        assert_eq!(unity_summary.xmax, 1.0);
    }

    /// Stochastic rounding's `IDWTUP = +3` is no `event_norm`, so it refuses `sum`
    /// and `unity` instead of writing the unit-weight file under them.
    #[test]
    fn stochastic_rounding_refuses_an_event_norm_it_cannot_write() {
        for norm in [EventNorm::Sum, EventNorm::Unity] {
            let mut source = FixedWeights::new(vec![1.0], 1.0);
            let mut plan = plan(10, 1.0);
            plan.event_norm = norm;
            let err = StochasticRounding::new(1)
                .emit(&mut source, &plan, &mut Vec::new())
                .expect_err("unit weights cannot be normalised to the sum");
            assert!(
                matches!(err, EmitError::EventNormUnsupported { .. }),
                "{err}"
            );
        }
    }

    /// Stochastic rounding writes unit weights and pays for the tail in copies.
    /// The mean multiplicity is the mean weight, which is the property that keeps
    /// the sample unbiased.
    #[test]
    fn stochastic_rounding_writes_unit_weights_with_an_unbiased_multiplicity() {
        let weights = vec![1.0, 1.0, 1.0, 2.5, 1.0, 1.0, 8.4, 1.0];
        let mean_weight = weights.iter().sum::<f64>() / weights.len() as f64;
        let sigma = 17.25;
        let mut source = FixedWeights::new(weights, sigma);
        let plan = plan(40_000, sigma);
        let (text, summary) = emit_to_string(&StochasticRounding::new(4242), &mut source, &plan);

        let file = LheFile::parse(&text).expect("our own file parses");
        assert_eq!(file.init.weight_strategy, WeightStrategy::UnitWeight);
        assert_eq!(file.init.processes[0].xmax, 1.0);
        assert!(file.events.iter().all(|e| e.weight == 1.0));
        assert!((file.init.processes[0].xsec_pb / sigma - 1.0).abs() < 1e-6);
        assert_eq!(file.events.len() as u64, summary.written);

        // The only randomness is on the two fractional weights, so the observed
        // multiplicity converges on the mean weight; 40k events is far more than
        // enough for a 1% band.
        let observed = summary.written as f64 / summary.drawn as f64;
        assert!(
            (observed / mean_weight - 1.0).abs() < 0.01,
            "mean multiplicity {observed:.5} vs mean weight {mean_weight:.5}"
        );
        assert!(summary.written >= plan.nevents as u64);
    }

    /// A source cycling through fixed `(weight, part)` pairs, each event's
    /// process number its part's plus one, so a file's process entries show
    /// how its events split between the parts.
    struct PartedWeights {
        events: Vec<(f64, usize)>,
        next: usize,
        sigma_pb: f64,
    }

    impl EventSource for PartedWeights {
        fn next_event(&mut self) -> Option<WeightedEvent> {
            let (weight, part) = self.events[self.next % self.events.len()];
            let mut record = record(self.next);
            record.process_id = part as i32 + 1;
            self.next += 1;
            Some(WeightedEvent {
                record,
                weight,
                part,
                reweights: Vec::new(),
                lo_record: None,
            })
        }
        fn restart(&mut self) {
            self.next = 0;
        }
        fn sigma_abs_pb(&self) -> f64 {
            self.sigma_pb()
        }
        fn sigma_pb(&self) -> f64 {
            self.sigma_pb
        }
    }

    /// Unit weights under each `event_norm`: one `XWGTUP` for every event,
    /// declared as MadEvent declares it (`average`: `-4` and σ, so the mean is
    /// σ; `sum`: `-3` and σ/N, so the sum is σ; `unity`: `-3` and one), with
    /// `XSECUP` and `XMAXUP` matching. The overweight tail is copies, counted as
    /// duplicates, and the mean multiplicity is the mean generator weight.
    #[test]
    fn unit_weight_writes_one_weight_under_each_event_norm() {
        let weights = vec![1.0, 1.0, 1.0, 2.5, 1.0, 1.0, 8.4, 1.0];
        let mean_weight = weights.iter().sum::<f64>() / weights.len() as f64;
        let sigma = 17.25;
        for norm in [EventNorm::Average, EventNorm::Sum, EventNorm::Unity] {
            let mut source = FixedWeights::new(weights.clone(), sigma);
            let mut plan = plan(8000, sigma);
            plan.event_norm = norm;
            let (text, summary) = emit_to_string(&UnitWeight::new(4242), &mut source, &plan);
            let file = LheFile::parse(&text).expect("our own file parses");
            let n = file.events.len() as f64;
            assert_eq!(file.events.len() as u64, summary.written);
            let expected = match norm {
                EventNorm::Average => sigma,
                EventNorm::Sum => sigma / n,
                EventNorm::Unity => 1.0,
            };
            let idwtup = match norm {
                EventNorm::Average => WeightStrategy::MeanCrossSectionPb,
                _ => WeightStrategy::SumCrossSectionPb,
            };
            assert_eq!(file.init.weight_strategy, idwtup, "{norm:?}");
            for e in &file.events {
                assert!(
                    (e.weight / expected - 1.0).abs() < 1e-7,
                    "{norm:?}: XWGTUP {} against {expected}",
                    e.weight
                );
            }
            assert!((file.init.processes[0].xsec_pb / sigma - 1.0).abs() < 1e-6);
            assert!((file.init.processes[0].xmax / expected - 1.0).abs() < 1e-7);
            if norm == EventNorm::Sum {
                let total: f64 = file.events.iter().map(|e| e.weight).sum();
                assert!((total / sigma - 1.0).abs() < 1e-6, "sum {total}");
            }
            // Every weight here is at least one, so each drawn event is written
            // at least once and every further record is a copy.
            assert_eq!(summary.duplicates, summary.written - summary.drawn as u64);
            assert!(
                summary.duplicates > 0,
                "the 2.5 and 8.4 events were not copied"
            );
            let multiplicity = summary.written as f64 / summary.drawn as f64;
            assert!(
                (multiplicity / mean_weight - 1.0).abs() < 0.02,
                "{norm:?}: mean multiplicity {multiplicity} against mean weight {mean_weight}"
            );
        }
    }

    /// A sum over two parts whose cross sections differ tenfold: stochastic
    /// rounding refuses it, and the unit-weight file takes each part at the
    /// sample's own share. The source draws part 0 ten times for each part 1
    /// event, as a pass over one summed maximum does for parts of σ 10 and 1,
    /// so the process entries (one process per part) carry exactly 10 and 1 of
    /// the file's 11 pb, every event at the one weight. A writer that pinned
    /// each part to its integration would also give 10 and 1 here, so the
    /// parts' integrations are set off by 20% from the sample's shares: the
    /// file follows the sample, not them.
    #[test]
    fn unit_weight_takes_each_part_at_the_samples_own_share() {
        let mut events = vec![(1.0, 0); 10];
        events.push((1.0, 1));
        let sigma = 11.0;
        let mut plan = plan(11_000, sigma);
        plan.process_ids = vec![1, 2];
        plan.parts = vec![
            PartSigma::unsigned(8.8, 0.01),
            PartSigma::unsigned(2.2, 0.01),
        ];
        let source = || PartedWeights {
            events: events.clone(),
            next: 0,
            sigma_pb: sigma,
        };

        let err = StochasticRounding::new(1)
            .emit(&mut source(), &plan, &mut Vec::new())
            .expect_err("stochastic rounding refuses several parts");
        assert!(matches!(err, EmitError::PartsUnsupported { .. }), "{err}");

        let (text, summary) = emit_to_string(&UnitWeight::new(7), &mut source(), &plan);
        let file = LheFile::parse(&text).expect("our own file parses");
        assert_eq!(summary.written, 11_000);
        assert!(file
            .events
            .iter()
            .all(|e| (e.weight / sigma - 1.0).abs() < 1e-9));
        let xsec: Vec<f64> = file.init.processes.iter().map(|p| p.xsec_pb).collect();
        assert!(
            (xsec[0] - 10.0).abs() < 1e-9 && (xsec[1] - 1.0).abs() < 1e-9,
            "{xsec:?}"
        );
        assert_eq!(summary.duplicates, 0);
    }

    /// `sum` with several processes runs the count pass and the writing pass
    /// on the restarted source: the weights sum to σ only if the two passes
    /// drew the same multiplicities, so a writing pass that did not reseed the
    /// rounding stream fails it. The same seed writes the same bytes.
    #[test]
    fn unit_weight_counts_and_writes_the_same_sample() {
        let events = vec![(1.0, 0), (2.5, 1), (1.0, 0), (8.4, 0), (1.3, 1)];
        let sigma = 3.0;
        let mut plan = plan(5000, sigma);
        plan.process_ids = vec![1, 2];
        plan.parts = vec![
            PartSigma::unsigned(2.0, 0.01),
            PartSigma::unsigned(1.0, 0.01),
        ];
        plan.event_norm = EventNorm::Sum;
        let write = |seed| {
            let mut source = PartedWeights {
                events: events.clone(),
                next: 0,
                sigma_pb: sigma,
            };
            emit_to_string(&UnitWeight::new(seed), &mut source, &plan).0
        };
        let text = write(11);
        let file = LheFile::parse(&text).expect("our own file parses");
        let total: f64 = file.events.iter().map(|e| e.weight).sum();
        assert!((total / sigma - 1.0).abs() < 1e-9, "sum {total}");
        let declared: f64 = file.init.processes.iter().map(|p| p.xsec_pb).sum();
        assert!((declared / sigma - 1.0).abs() < 1e-9, "XSECUP {declared}");
        assert_eq!(text, write(11));
        assert_ne!(text, write(12));
    }

    /// The rounding rule is a claim about a distribution, not a formatting
    /// choice: each of the plausible alternatives has to move the mean, and the
    /// variance has to be the one that makes rounding preferable to a Poisson
    /// draw.
    #[test]
    fn the_rounding_rule_is_not_free() {
        let weight = 1.3_f64;
        let mut rng = ChaCha8Rng::seed_from_u64(99);
        let n = 200_000;
        let draws: Vec<u64> = (0..n)
            .map(|_| stochastic_multiplicity(weight, &mut rng))
            .collect();
        let mean = draws.iter().sum::<u64>() as f64 / n as f64;
        let variance = draws
            .iter()
            .map(|&k| (k as f64 - mean).powi(2))
            .sum::<f64>()
            / (n - 1) as f64;

        assert!((mean / weight - 1.0).abs() < 0.005, "mean {mean}");
        // Every alternative rule a reader might expect gives a different mean.
        assert!((mean - weight.floor()).abs() > 0.2, "floor would give 1");
        assert!((mean - weight.ceil()).abs() > 0.6, "ceil would give 2");
        assert!((mean - weight.round()).abs() > 0.2, "round would give 1");

        // Var = f(1-f) with f = 0.3, and strictly below the Poisson variance `w`
        // of the resampling this rule replaces.
        let f = weight - weight.floor();
        assert!(
            (variance - f * (1.0 - f)).abs() < 0.01,
            "variance {variance} vs f(1-f) = {}",
            f * (1.0 - f)
        );
        assert!(
            variance < 0.5 * weight,
            "stochastic rounding must beat Poisson's Var = w = {weight}"
        );
        // An integer weight costs no variance at all, which is why the rule is
        // free on the part of the sample that is not overweight.
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        assert!((0..1000).all(|_| stochastic_multiplicity(3.0, &mut rng) == 3));
        assert!((0..1000).all(|_| stochastic_multiplicity(1.0, &mut rng) == 1));
    }

    /// Same seed, same file — for both strategies, and through a restart of the
    /// source rather than a fresh one, since that is the path a two-pass strategy
    /// would take.
    #[test]
    fn a_seed_determines_the_file() {
        let weights = vec![1.0, 1.7, 1.0, 3.2, 1.0];
        let plan = plan(500, 4.0);
        for strategy in [
            Box::new(Buffer) as Box<dyn UnweightStrategy>,
            Box::new(StochasticRounding::new(7)),
        ] {
            let mut source = FixedWeights::new(weights.clone(), 4.0);
            let (first, _) = emit_to_string(strategy.as_ref(), &mut source, &plan);
            source.restart();
            let (second, _) = emit_to_string(strategy.as_ref(), &mut source, &plan);
            assert_eq!(first, second, "{} is not reproducible", strategy.describe());
        }
    }

    /// Each event's `<rwgt>` block carries its ratios times the `XWGTUP` the
    /// strategy wrote, so a reweighted cross section is read off a file exactly as
    /// the nominal one is. Checked on the parsed bytes, under both conventions.
    #[test]
    fn reweights_are_written_in_the_files_weight_units() {
        struct Reweighted(FixedWeights);
        impl EventSource for Reweighted {
            fn next_event(&mut self) -> Option<WeightedEvent> {
                let k = self.0.next;
                let mut event = self.0.next_event()?;
                event.reweights = vec![0.5, 2.0 + k as f64];
                Some(event)
            }
            fn restart(&mut self) {
                self.0.restart();
            }
            fn sigma_abs_pb(&self) -> f64 {
                self.sigma_pb()
            }
            fn sigma_pb(&self) -> f64 {
                self.0.sigma_pb()
            }
        }
        let weights = vec![1.0, 2.5, 1.0];
        let mut plan = plan(weights.len(), 6.0);
        plan.reweights = vec![
            ("half".to_string(), "set a 1".to_string()),
            ("rising".to_string(), "set a 2".to_string()),
        ];
        for strategy in [
            Box::new(Buffer) as Box<dyn UnweightStrategy>,
            Box::new(StochasticRounding::new(3)),
        ] {
            let mut source = Reweighted(FixedWeights::new(weights.clone(), 6.0));
            let (text, _) = emit_to_string(strategy.as_ref(), &mut source, &plan);
            assert!(
                text.contains("<weight id='rising'> set a 2 </weight>"),
                "{text}"
            );
            let file = LheFile::parse(&text).unwrap();
            assert!(!file.events.is_empty());
            for event in &file.events {
                let wgt: Vec<f64> = event
                    .trailer
                    .iter()
                    .filter_map(|l| l.strip_prefix("<wgt id='"))
                    .map(|l| {
                        let value = l.split("> ").nth(1).unwrap();
                        value.trim_end_matches(" </wgt>").parse().unwrap()
                    })
                    .collect();
                assert_eq!(wgt.len(), 2, "{:?}", event.trailer);
                let rel = |a: f64, b: f64| ((a - b) / b).abs() < 1e-7;
                assert!(
                    rel(wgt[0], 0.5 * event.weight),
                    "{wgt:?} vs {}",
                    event.weight
                );
                assert!(wgt[1] >= 2.0 * event.weight * (1.0 - 1e-7));
            }
        }
    }

    /// A source that cannot fill the file says so rather than writing a short one.
    #[test]
    fn a_short_source_is_an_error_not_a_short_file() {
        struct Finite(usize);
        impl EventSource for Finite {
            fn next_event(&mut self) -> Option<WeightedEvent> {
                if self.0 == 0 {
                    return None;
                }
                self.0 -= 1;
                Some(WeightedEvent {
                    record: record(0),
                    weight: 1.0,
                    part: 0,
                    reweights: Vec::new(),
                    lo_record: None,
                })
            }
            fn restart(&mut self) {}
            fn sigma_abs_pb(&self) -> f64 {
                self.sigma_pb()
            }
            fn sigma_pb(&self) -> f64 {
                1.0
            }
        }
        let plan = plan(10, 1.0);
        for strategy in [
            Box::new(Buffer) as Box<dyn UnweightStrategy>,
            Box::new(StochasticRounding::new(1)),
        ] {
            let mut out = Vec::new();
            let err = strategy
                .emit(&mut Finite(3), &plan, &mut out)
                .expect_err("a short source must be refused");
            assert!(matches!(err, EmitError::Exhausted { wanted: 10, .. }));
        }
    }

    /// A source whose `k`-th event belongs to process `ids[k % ids.len()]`.
    struct TwoProcesses {
        inner: FixedWeights,
        ids: Vec<i32>,
    }

    impl EventSource for TwoProcesses {
        fn next_event(&mut self) -> Option<WeightedEvent> {
            let k = self.inner.next;
            let mut event = self.inner.next_event()?;
            event.record.process_id = self.ids[k % self.ids.len()];
            Some(event)
        }
        fn restart(&mut self) {
            self.inner.restart();
        }
        fn sigma_abs_pb(&self) -> f64 {
            self.sigma_pb()
        }
        fn sigma_pb(&self) -> f64 {
            self.inner.sigma_pb()
        }
    }

    /// MadEvent's own `<init>` under `event_norm = sum`, banked in the
    /// decay-chain event references (their run cards never set `event_norm`, so
    /// MadGraph resolves it to its system default `sum`): `IDWTUP = -3`, every
    /// process line's `XMAXUP` the weight each event carries, and that weight the
    /// summed `XSECUP` over the sample's event count (`MultiEventFile.unweight`,
    /// `lhe_parser.py:1225-1228`, `new_wgt = sum(self.across)/event_target`).
    ///
    /// The same cross sections and event count through [`Buffer`] under
    /// [`EventNorm::Sum`] give the same `IDWTUP`, the same total `XSECUP`, and a
    /// mean `XWGTUP` that is MadEvent's `XMAXUP`. The mean and not each weight:
    /// MadGraph writes one weight to every event, flattening the overweight tail
    /// that this writer keeps, so a single event's weight is not comparable but
    /// the sum is. What this cannot see is a per-event `XWGTUP` of a MadEvent
    /// file: the reference keeps the `<init>` lines and the event summaries, not
    /// the event weights, so `XMAXUP` is the weight MadGraph's rule assigns and
    /// not a weight read off an `<event>`.
    #[test]
    fn a_sum_file_carries_madevents_idwtup_and_event_weight() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../validation/madgraph/decay_chain_events_reference.json"
        );
        let text = std::fs::read_to_string(path).expect("the committed decay-chain reference");
        let dump: serde_json::Value = serde_json::from_str(&text).unwrap();
        let rows = dump["rows"].as_object().expect("rows");
        assert!(rows.len() >= 5, "the reference lost rows");
        for (name, row) in rows {
            let lines: Vec<Vec<&str>> = row["init"]
                .as_array()
                .expect("init")
                .iter()
                .map(|l| l.as_str().unwrap().split_whitespace().collect())
                .collect();
            let banked_idwtup: i32 = lines[0][8].parse().unwrap();
            let nevents = row["runs"][0]["events"].as_u64().unwrap() as usize;
            let processes: Vec<(f64, f64, i32)> = lines[1..]
                .iter()
                .map(|l| {
                    (
                        l[0].parse().unwrap(),
                        l[2].parse().unwrap(),
                        l[3].parse().unwrap(),
                    )
                })
                .collect();
            let total: f64 = processes.iter().map(|p| p.0).sum();
            for (_, xmax, id) in &processes {
                assert!(
                    (xmax * nevents as f64 / total - 1.0).abs() < 1e-5,
                    "{name} process {id}: XMAXUP {xmax:e} is not the summed XSECUP {total:e} over \
                     {nevents} events"
                );
            }

            let ids: Vec<i32> = processes.iter().map(|p| p.2).collect();
            let mut plan = plan(nevents, total);
            plan.process_ids = ids.clone();
            plan.event_norm = EventNorm::Sum;
            let mut source = TwoProcesses {
                inner: FixedWeights::new(vec![1.0, 1.0, 2.5, 1.0, 1.0, 1.0, 8.4], total),
                ids,
            };
            let (text, _) = emit_to_string(&Buffer, &mut source, &plan);
            let file = LheFile::parse(&text).expect("our own file parses");
            assert_eq!(
                file.init.weight_strategy.as_i32(),
                banked_idwtup,
                "{name}: IDWTUP"
            );
            let xsec: f64 = file.init.processes.iter().map(|p| p.xsec_pb).sum();
            assert!((xsec / total - 1.0).abs() < 1e-6, "{name}: XSECUP {xsec}");
            let mean = file.events.iter().map(|e| e.weight).sum::<f64>() / nevents as f64;
            assert!(
                (mean / processes[0].1 - 1.0).abs() < 1e-5,
                "{name}: mean XWGTUP {mean:e} vs MadEvent's XMAXUP {:e}",
                processes[0].1
            );
        }
    }

    /// MadEvent's own `e+ e- > mu+ mu-` samples under `event_norm = sum` and
    /// `average` (`validation/madgraph/event_norm_reference.json`: one card, one
    /// seed, 1000 events, differing only in `event_norm`), read per event.
    ///
    /// MadGraph writes `IDWTUP -3` with `XMAXUP = XWGTUP = σ/N` on every event
    /// under `sum`, and `IDWTUP -4` with `XWGTUP = σ` on every event under
    /// `average`. The banked `σ` and `N` go through [`Buffer`] under the same
    /// norm, so the file's `IDWTUP`, its `XSECUP`/`XMAXUP` and each event's
    /// `XWGTUP` are this crate's weight rule against MadEvent's, not a
    /// re-integration.
    ///
    /// A source of equal generator weights has no overweight tail, and then
    /// every written `XWGTUP` equals MadEvent's. MadGraph flattens the tail to
    /// the constant weight; this writer keeps it proportional, so with a tail
    /// the bulk sits below MadEvent's constant by the tail's excess of the mean
    /// and a tail event above it. There the per-event comparison can assert
    /// only what the rule fixes: the bulk is constant and below MadEvent's
    /// weight, the tail is above it, and the sum (`sum`) or mean (`average`)
    /// of the weights is MadEvent's `σ`.
    ///
    /// What this cannot see: both samples come from one process, one card, one
    /// part and one process entry, so a rule that is wrong only when several
    /// parts or processes share the file is not exercised here (see
    /// `each_part_is_normalised_to_its_integration_under_every_event_norm`),
    /// and a rescaling that preserves the sum or mean but moves weight between
    /// events is visible only through the tail's ordering and ratio.
    #[test]
    fn event_norm_weights_match_madevents_per_event() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../validation/madgraph/event_norm_reference.json"
        );
        let text = std::fs::read_to_string(path).expect("the committed event_norm reference");
        let dump: serde_json::Value = serde_json::from_str(&text).unwrap();
        let nevents = dump["nevents"].as_u64().unwrap() as usize;
        let samples = dump["samples"].as_object().expect("samples");
        assert_eq!(samples.len(), 2, "the reference holds sum and average");

        for (norm_name, norm, banked_idwtup, per_event_of_sigma) in [
            ("sum", EventNorm::Sum, -3, 1.0 / nevents as f64),
            ("average", EventNorm::Average, -4, 1.0),
        ] {
            let sample = &samples[norm_name];
            let lines: Vec<Vec<&str>> = sample["init"]
                .as_array()
                .expect("init")
                .iter()
                .map(|l| l.as_str().unwrap().split_whitespace().collect())
                .collect();
            assert_eq!(lines.len(), 2, "{norm_name}: one process line");
            assert_eq!(lines[0][8].parse::<i32>().unwrap(), banked_idwtup);
            let sigma: f64 = lines[1][0].parse().unwrap();
            let banked_xmax: f64 = lines[1][2].parse().unwrap();
            let process_id: i32 = lines[1][3].parse().unwrap();
            assert!(
                (banked_xmax / (sigma * per_event_of_sigma) - 1.0).abs() < 1e-5,
                "{norm_name}: banked XMAXUP {banked_xmax:e} is not {per_event_of_sigma:e} sigma"
            );
            let banked: Vec<f64> = sample["xwgtup"]
                .as_array()
                .expect("xwgtup")
                .iter()
                .map(|w| w.as_str().unwrap().parse().unwrap())
                .collect();
            assert_eq!(banked.len(), nevents, "{norm_name}: one XWGTUP per event");
            let constant = banked[0];
            assert!(
                banked.iter().all(|w| (w / constant - 1.0).abs() < 1e-6),
                "{norm_name}: MadEvent's weights are not constant"
            );

            let mut plan = plan(nevents, sigma);
            plan.process_ids = vec![process_id];
            plan.event_norm = norm;

            // No tail: every event is MadEvent's.
            let mut source = FixedWeights::new(vec![1.0], sigma);
            let (text, _) = emit_to_string(&Buffer, &mut source, &plan);
            let file = LheFile::parse(&text).expect("our own file parses");
            assert_eq!(file.init.weight_strategy.as_i32(), banked_idwtup);
            assert!((file.init.processes[0].xsec_pb / sigma - 1.0).abs() < 1e-6);
            assert!((file.init.processes[0].xmax / banked_xmax - 1.0).abs() < 1e-5);
            assert_eq!(file.events.len(), nevents);
            for (k, (ours, theirs)) in file.events.iter().zip(&banked).enumerate() {
                assert!(
                    (ours.weight / theirs - 1.0).abs() < 1e-5,
                    "{norm_name} event {k}: XWGTUP {:e} vs MadEvent's {theirs:e}",
                    ours.weight
                );
            }

            // A tail: one event in ten carries four times the generator weight.
            let mut weights = vec![1.0; 10];
            weights[9] = 4.0;
            let mut source = FixedWeights::new(weights, sigma);
            let (text, _) = emit_to_string(&Buffer, &mut source, &plan);
            let file = LheFile::parse(&text).expect("our own file parses");
            let total: f64 = file.events.iter().map(|e| e.weight).sum();
            assert!(
                (total / (sigma * nevents as f64 * per_event_of_sigma) - 1.0).abs() < 1e-5,
                "{norm_name}: the tailed weights' sum {total:e}"
            );
            let bulk: Vec<f64> = file.events.iter().map(|e| e.weight).step_by(10).collect();
            let tail: Vec<f64> = file
                .events
                .iter()
                .skip(9)
                .step_by(10)
                .map(|e| e.weight)
                .collect();
            assert!(bulk.iter().all(|w| (w / bulk[0] - 1.0).abs() < 1e-6));
            assert!(tail.iter().all(|w| (w / tail[0] - 1.0).abs() < 1e-6));
            assert!(
                bulk[0] < constant && tail[0] > constant,
                "{norm_name}: tail ordering"
            );
            assert!(
                (tail[0] / bulk[0] - 4.0).abs() < 1e-5,
                "{norm_name}: the tail keeps its generator weight ratio"
            );
        }
    }

    /// A file of several process numbers declares one `<init>` entry per
    /// number, each carrying its process's share of the sample: under `-4` the
    /// share of the written weight, under `+3` the share of the written events —
    /// which a streaming pass can know before its first event only by drawing the
    /// sample once and replaying it.
    #[test]
    fn several_processes_each_declare_their_own_share() {
        // Process 2 takes the second and fourth of every five events.
        let weights = vec![1.0, 1.0, 2.5, 1.0, 1.0];
        let ids = vec![1, 2, 1, 2, 1];
        let sigma = 30.0;
        let mut several = plan(400, sigma);
        several.process_ids = vec![1, 2];
        for strategy in [
            Box::new(Buffer) as Box<dyn UnweightStrategy>,
            Box::new(StochasticRounding::new(11)),
        ] {
            let mut source = TwoProcesses {
                inner: FixedWeights::new(weights.clone(), sigma),
                ids: ids.clone(),
            };
            let (text, _) = emit_to_string(strategy.as_ref(), &mut source, &several);
            let file = LheFile::parse(&text).expect("our own file parses");
            let declared: Vec<(i32, f64)> = file
                .init
                .processes
                .iter()
                .map(|p| (p.id, p.xsec_pb))
                .collect();
            assert_eq!(declared.len(), 2, "{}", strategy.describe());
            let total: f64 = file.events.iter().map(|e| e.weight).sum();
            for (id, xsec) in &declared {
                let own: f64 = file
                    .events
                    .iter()
                    .filter(|e| e.process_id == *id)
                    .map(|e| e.weight)
                    .sum();
                assert!(
                    (xsec / (sigma * own / total) - 1.0).abs() < 1e-6,
                    "{}: process {id} declares {xsec} pb for a {own}/{total} share",
                    strategy.describe()
                );
            }
            let summed: f64 = declared.iter().map(|(_, x)| x).sum();
            assert!((summed / sigma - 1.0).abs() < 1e-6);
            // Every declared XMAXUP bounds its own process's written weights.
            for p in &file.init.processes {
                let largest = file
                    .events
                    .iter()
                    .filter(|e| e.process_id == p.id)
                    .map(|e| e.weight)
                    .fold(0.0f64, f64::max);
                assert!(
                    largest <= p.xmax * (1.0 + 1e-6),
                    "{largest} above {}",
                    p.xmax
                );
            }
        }
        // One process keeps the integration's error and the single entry.
        let mut source = FixedWeights::new(weights, sigma);
        let (text, _) = emit_to_string(&Buffer, &mut source, &plan(40, sigma));
        let file = LheFile::parse(&text).expect("parses");
        assert_eq!(file.init.processes.len(), 1);
        assert_eq!(file.init.processes[0].xerr_pb, 0.01 * sigma);
    }

    /// An event naming a process the plan does not declare is refused.
    #[test]
    fn an_undeclared_process_is_refused() {
        let mut plan = plan(10, 1.0);
        plan.process_ids = vec![1, 3];
        let mut source = TwoProcesses {
            inner: FixedWeights::new(vec![1.0], 1.0),
            ids: vec![1, 2],
        };
        let err = Buffer
            .emit(&mut source, &plan, &mut Vec::new())
            .expect_err("process 2 is not declared");
        assert!(matches!(err, EmitError::UndeclaredProcess(2)));
    }

    /// A source whose `k`-th event belongs to part `parts[k % parts.len()]` and
    /// process `ids[k % ids.len()]`, declaring a sample cross section of its own
    /// that is deliberately not the integration's.
    struct PartedSource {
        inner: FixedWeights,
        parts: Vec<usize>,
        ids: Vec<i32>,
    }

    impl EventSource for PartedSource {
        fn next_event(&mut self) -> Option<WeightedEvent> {
            let k = self.inner.next;
            let mut event = self.inner.next_event()?;
            event.part = self.parts[k % self.parts.len()];
            event.record.process_id = self.ids[k % self.ids.len()];
            Some(event)
        }
        fn restart(&mut self) {
            self.inner.restart();
        }
        fn sigma_abs_pb(&self) -> f64 {
            self.sigma_pb()
        }
        fn sigma_pb(&self) -> f64 {
            self.inner.sigma_pb()
        }
    }

    /// Stochastic rounding writes unit weights, so it cannot pin each part to its
    /// integration; a plan of several parts is refused before anything is
    /// written, and the same source with one part still emits.
    #[test]
    fn stochastic_rounding_refuses_several_parts() {
        let mut source = PartedSource {
            inner: FixedWeights::new(vec![1.0, 1.5, 1.0], 40.0),
            parts: vec![0, 1],
            ids: vec![10, 11],
        };
        let mut two = plan(20, 40.0);
        two.parts = vec![
            PartSigma::unsigned(31.0, 0.2),
            PartSigma::unsigned(9.0, 0.15),
        ];
        two.process_ids = vec![10, 11];
        let rounding = StochasticRounding::new(7);
        let mut sink = Vec::new();
        let err = rounding
            .emit(&mut source, &two, &mut sink)
            .expect_err("two parts are refused");
        assert!(matches!(err, EmitError::PartsUnsupported { parts: 2, .. }));
        assert!(sink.is_empty(), "nothing is written before the refusal");

        two.parts.clear();
        source.restart();
        rounding
            .emit(&mut source, &two, &mut Vec::new())
            .expect("one part emits");
    }

    fn written_weights(file: &LheFile, filter: impl Fn(&LheEvent) -> bool) -> f64 {
        file.events
            .iter()
            .filter(|e| filter(e))
            .map(|e| e.weight)
            .sum::<f64>()
    }

    /// With several parts each part's written weights are pinned to its own
    /// integration under every `event_norm`: they sum to `N σₖ` (mean `σₖ`) under
    /// `average` and to `σₖ` under `sum`, whatever share of the `N` events the
    /// part drew. A single part cannot tell the part's event count from `N`, so
    /// the parts here draw unequal shares (two thirds and one third).
    #[test]
    fn each_part_is_normalised_to_its_integration_under_every_event_norm() {
        let weights = vec![1.0, 1.0, 3.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0];
        let sigmas = [31.0, 9.0];
        for (norm, per_event) in [(EventNorm::Average, 600.0), (EventNorm::Sum, 1.0)] {
            let mut source = PartedSource {
                inner: FixedWeights::new(weights.clone(), 47.0),
                parts: vec![0, 0, 1],
                ids: vec![10, 10, 11],
            };
            let mut two = plan(600, 40.0);
            two.parts = sigmas
                .iter()
                .map(|&sigma_pb| PartSigma::unsigned(sigma_pb, 0.1))
                .collect();
            two.process_ids = vec![10, 11];
            two.event_norm = norm;
            let (text, _) = emit_to_string(&Buffer, &mut source, &two);
            let file = LheFile::parse(&text).expect("our own file parses");
            for (id, sigma) in [(10, sigmas[0]), (11, sigmas[1])] {
                let summed = written_weights(&file, |e| e.process_id == id);
                assert!(
                    (summed / (per_event * sigma) - 1.0).abs() < 1e-6,
                    "{norm:?}: process {id}'s weights sum to {summed}, want {}",
                    per_event * sigma
                );
            }
        }
    }

    /// The buffered file pins every part to its integration: the written weights
    /// of part `k` sum, over the file's event count, to its `σₖ`, whatever the
    /// sample's own estimate was. One process number per part declares exactly
    /// that part's integrated σ and error, the overweight events keep their
    /// weight relative to the rest of their part, and the sample's own estimate
    /// before normalisation is in the header.
    #[test]
    fn each_part_is_normalised_to_its_integration() {
        // Part 1 takes every third event; two overweights land in each part.
        let weights = vec![1.0, 1.0, 3.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0];
        let parts = vec![0, 0, 1];
        let ids = vec![10, 10, 11];
        let sample_sigma = 47.0;
        let mut source = PartedSource {
            inner: FixedWeights::new(weights.clone(), sample_sigma),
            parts: parts.clone(),
            ids,
        };
        let mut two = plan(600, 40.0);
        two.parts = vec![
            PartSigma::unsigned(31.0, 0.2),
            PartSigma::unsigned(9.0, 0.15),
        ];
        two.process_ids = vec![10, 11];
        two.header = Some("process test".to_string());
        let (text, summary) = emit_to_string(&Buffer, &mut source, &two);
        let file = LheFile::parse(&text).expect("our own file parses");
        let n = file.events.len() as f64;

        for (id, part) in [(10, two.parts[0]), (11, two.parts[1])] {
            let summed = written_weights(&file, |e| e.process_id == id) / n;
            assert!(
                (summed / part.sigma_pb - 1.0).abs() < 1e-6,
                "process {id}'s weights sum to {summed} over N, its part's σ is {}",
                part.sigma_pb
            );
            let entry = file.init.processes.iter().find(|p| p.id == id).unwrap();
            assert_eq!(entry.xsec_pb, part.sigma_pb, "XSECUP of {id}");
            assert_eq!(entry.xerr_pb, part.sigma_err_pb, "XERRUP of {id}");
        }
        let mean = written_weights(&file, |_| true) / n;
        assert!((mean / 40.0 - 1.0).abs() < 1e-6, "mean XWGTUP {mean}");
        assert!((summary.xsec_pb / 40.0 - 1.0).abs() < 1e-12);

        // Within a part every weight keeps its ratio to the others: the
        // overweights are rescaled, not capped.
        for (k, event) in file.events.iter().enumerate() {
            let part = parts[k % parts.len()];
            let base = file
                .events
                .iter()
                .enumerate()
                .find(|&(j, _)| parts[j % parts.len()] == part && weights[j % weights.len()] == 1.0)
                .map(|(_, e)| e.weight)
                .unwrap();
            let want = weights[k % weights.len()];
            assert!(
                (event.weight / base / want - 1.0).abs() < 1e-6,
                "event {k}: written ratio {} for a generator weight {want}",
                event.weight / base
            );
        }

        assert_eq!(summary.sample_sigma_pb, sample_sigma);
        let line = format!(
            "sample estimate before normalisation {sample_sigma:.6e} +- {:.6e}",
            summary.sample_sigma_err_pb
        );
        assert!(text.contains(&line), "the header lacks `{line}`");
        let (read, read_err) = sample_estimate_in(&text).expect("the estimate reads back");
        assert!((read / sample_sigma - 1.0).abs() < 1e-6);
        assert!((read_err / summary.sample_sigma_err_pb - 1.0).abs() < 1e-6);
        assert!(text.contains("process test\n"), "the plan's header is kept");
    }

    /// A process number spread over parts, and a part holding two processes,
    /// still sum to the integration: each process declares its share of each
    /// part's σ, and the share's sampling error joins the integration's where a
    /// part is split.
    #[test]
    fn processes_that_split_parts_declare_their_shares() {
        let weights = vec![1.0, 1.0, 1.0, 2.0];
        // Events cycle parts (0, 1) and processes (1, 1, 2): part 0 holds both.
        let mut source = PartedSource {
            inner: FixedWeights::new(weights, 5.0),
            parts: vec![0, 1],
            ids: vec![1, 1, 2],
        };
        let mut split = plan(1200, 20.0);
        split.parts = vec![
            PartSigma::unsigned(12.0, 0.1),
            PartSigma::unsigned(8.0, 0.1),
        ];
        split.process_ids = vec![1, 2];
        let (text, _) = emit_to_string(&Buffer, &mut source, &split);
        let file = LheFile::parse(&text).expect("parses");
        let n = file.events.len() as f64;
        let declared: f64 = file.init.processes.iter().map(|p| p.xsec_pb).sum();
        assert!((declared / 20.0 - 1.0).abs() < 1e-6, "{declared}");
        for p in &file.init.processes {
            let own = written_weights(&file, |e| e.process_id == p.id) / n;
            assert!(
                (p.xsec_pb / own - 1.0).abs() < 1e-6,
                "{}: {} vs {own}",
                p.id,
                p.xsec_pb
            );
            assert!(
                p.xerr_pb > 0.1 * p.xsec_pb / 20.0,
                "{}: XERRUP {}",
                p.id,
                p.xerr_pb
            );
        }
    }

    /// An event naming a part the plan does not list is refused rather than
    /// normalised against nothing.
    #[test]
    fn an_undeclared_part_is_refused() {
        let mut source = PartedSource {
            inner: FixedWeights::new(vec![1.0], 1.0),
            parts: vec![0, 2],
            ids: vec![1],
        };
        let err = Buffer
            .emit(&mut source, &plan(10, 1.0), &mut Vec::new())
            .expect_err("part 2 is not declared");
        assert!(matches!(err, EmitError::UndeclaredPart(2)));
    }

    /// The sample estimate's error, `σ̂·√(Σw²)/Σw`, against the spread of the
    /// estimate itself over independent accept/reject samples of a fixed event
    /// count. The toy is a flat bulk and a narrow peak forty times higher, with
    /// the maximum set at a quarter of the peak: a sixth of the accepted events
    /// carry weight 4. A rule that ignored the weights (`σ̂/√N`) reads ~15 % low
    /// here, and the dropped `1/T` term makes the quoted error high by
    /// `1/√(1 − ε)`, 6 % at this toy's efficiency of 12 %.
    #[test]
    fn the_sample_estimate_error_matches_its_own_spread() {
        let w_max = 10.0;
        let events = 500;
        let replicas = 400;
        let mut rng = ChaCha8Rng::seed_from_u64(0x5A3B1E);
        let (mut estimates, mut quoted, mut naive) = (Vec::new(), Vec::new(), Vec::new());
        let (mut accepted, mut trials_all) = (0u64, 0u64);
        for _ in 0..replicas {
            let mut weights = Vec::with_capacity(events);
            let mut trials = 0u64;
            while weights.len() < events {
                trials += 1;
                let x: f64 = rng.random();
                let r: f64 = if x < 0.98 { 1.0 } else { 40.0 } / w_max;
                if rng.random::<f64>() < r.min(1.0) {
                    weights.push(r.max(1.0));
                }
            }
            accepted += events as u64;
            trials_all += trials;
            let sigma = w_max * weights.iter().sum::<f64>() / trials as f64;
            estimates.push(sigma);
            quoted.push(sample_estimate_error(sigma, weights.iter().copied()));
            naive.push(sigma / (events as f64).sqrt());
        }
        let truth = 0.98 + 0.02 * 40.0;
        let m = estimates.iter().sum::<f64>() / replicas as f64;
        let sd =
            (estimates.iter().map(|e| (e - m).powi(2)).sum::<f64>() / (replicas - 1) as f64).sqrt();
        let q = quoted.iter().sum::<f64>() / replicas as f64;
        let nv = naive.iter().sum::<f64>() / replicas as f64;
        let efficiency = accepted as f64 / trials_all as f64;
        assert!(
            (m - truth).abs() < 4.0 * sd / (replicas as f64).sqrt(),
            "mean {m} against {truth}"
        );
        // 400 replicas measure a spread to ~3.5 %.
        let ratio = sd / (q * (1.0 - efficiency).sqrt());
        assert!(
            (ratio - 1.0).abs() < 0.08,
            "observed spread {sd:.4e} against the quoted {q:.4e} at efficiency {efficiency:.3} \
             ({ratio:.3})"
        );
        assert!(
            sd / nv > 1.1,
            "the toy cannot tell the weights apart: {}",
            sd / nv
        );
    }

    /// Parts drawn one pass each: part `k` cycles its own weight sequence, and
    /// its records carry `IDPRUP = k + 1` and the part's index in the first
    /// outgoing `pz`, so a written file can be read back per part.
    struct ByPart {
        weights: Vec<Vec<f64>>,
        next: Vec<usize>,
        sigma_pb: Vec<f64>,
    }

    impl ByPart {
        fn new(weights: Vec<Vec<f64>>, sigma_pb: Vec<f64>) -> Self {
            ByPart {
                next: vec![0; weights.len()],
                weights,
                sigma_pb,
            }
        }
    }

    impl EventSource for ByPart {
        fn next_event(&mut self) -> Option<WeightedEvent> {
            None
        }
        fn restart(&mut self) {
            self.next.iter_mut().for_each(|n| *n = 0);
        }
        fn sigma_abs_pb(&self) -> f64 {
            self.sigma_pb()
        }
        fn sigma_pb(&self) -> f64 {
            self.sigma_pb.iter().sum()
        }
        fn draws_by_part(&self) -> bool {
            true
        }
        fn next_event_in(&mut self, part: usize) -> Option<WeightedEvent> {
            let sequence = self.weights.get(part)?;
            let weight = sequence[self.next[part] % sequence.len()];
            let mut record = record(self.next[part]);
            record.process_id = part as i32 + 1;
            record.particles[2].momentum[3] = part as f64;
            self.next[part] += 1;
            Some(WeightedEvent {
                record,
                weight,
                part,
                reweights: Vec::new(),
                lo_record: None,
            })
        }
        fn part_sigma_abs_pb(&self, part: usize) -> Option<f64> {
            self.part_sigma_pb(part)
        }
        fn part_sigma_pb(&self, part: usize) -> Option<f64> {
            self.sigma_pb.get(part).copied()
        }
    }

    fn parts_plan(nevents: usize, sigmas: &[f64]) -> EmitPlan {
        EmitPlan {
            parts: sigmas
                .iter()
                .map(|&s| PartSigma::unsigned(s, 0.01 * s))
                .collect(),
            process_ids: (1..=sigmas.len() as i32).collect(),
            process_sigmas: Vec::new(),
            ..plan(nevents, sigmas.iter().sum())
        }
    }

    /// The counts sum to `N` whatever the uniform, each is the floor or the
    /// ceiling of `N·σₖ/σ`, and over the uniform each has mean `N·σₖ/σ`: the
    /// marginal of an independent `⌊·⌋ + Bernoulli(frac)` per part.
    #[test]
    fn quotas_sum_to_n_and_round_each_share_without_bias() {
        let sigmas = [3.7, 1.1, 0.45, 0.0, 2.05];
        let total: f64 = sigmas.iter().sum();
        let n = 1003;
        let steps = 10_000;
        let mut mean = vec![0.0; sigmas.len()];
        for i in 0..steps {
            let u = (i as f64 + 0.5) / steps as f64;
            let q = part_quotas(n, &sigmas, u).expect("a part carries cross section");
            assert_eq!(q.iter().sum::<usize>(), n, "u = {u}");
            for (k, (&qk, s)) in q.iter().zip(&sigmas).enumerate() {
                let exact = n as f64 * s / total;
                assert!(
                    qk as f64 == exact.floor() || qk as f64 == exact.ceil(),
                    "part {k}: {qk} for {exact} at u = {u}"
                );
                mean[k] += qk as f64 / steps as f64;
            }
        }
        for (k, s) in sigmas.iter().enumerate() {
            let exact = n as f64 * s / total;
            assert!(
                (mean[k] - exact).abs() < 1e-3,
                "part {k}: mean {} vs {exact}",
                mean[k]
            );
        }
        assert!(part_quotas(10, &[0.0, 0.0], 0.3).is_none());
        assert!(part_quotas(10, &[1.0, -0.5], 0.3).is_none());
    }

    /// The next part is drawn in proportion to its remaining quota, and an
    /// exhausted part is never drawn.
    #[test]
    fn the_next_part_is_drawn_by_its_remaining_quota() {
        let remaining = [3, 0, 1];
        let steps = 4000;
        let mut hits = [0usize; 3];
        for i in 0..steps {
            hits[next_part(&remaining, (i as f64 + 0.5) / steps as f64)] += 1;
        }
        assert_eq!(hits, [3000, 0, 1000]);
        assert_eq!(next_part(&[0, 0, 2], 0.999_999), 2);
    }

    /// A quota file holds each part's quota exactly when no event goes
    /// overweight, at one weight, with its parts interleaved; its per-process
    /// `XSECUP` splits the cross section by the written counts.
    #[test]
    fn a_quota_file_holds_each_part_at_its_quota_and_one_weight() {
        let sigmas = vec![6.0, 3.0, 1.0];
        let mut source = ByPart::new(vec![vec![1.0]; 3], sigmas.clone());
        let plan = parts_plan(1000, &sigmas);
        let (text, summary) = emit_to_string(&Quota::new(7), &mut source, &plan);
        let file = LheFile::parse(&text).expect("our own file parses");
        assert_eq!(file.events.len(), 1000);
        let counts: Vec<usize> = (1..=3)
            .map(|p| file.events.iter().filter(|e| e.process_id == p).count())
            .collect();
        assert_eq!(counts, [600, 300, 100]);
        assert!(file.events.iter().all(|e| e.weight == 10.0));
        let xsec: Vec<f64> = file.init.processes.iter().map(|p| p.xsec_pb).collect();
        for (x, s) in xsec.iter().zip(&sigmas) {
            assert!((x / s - 1.0).abs() < 1e-9, "XSECUP {x} vs {s}");
        }
        // The first tenth holds each part near its share: the parts are
        // interleaved, not written one after another.
        let head: Vec<usize> = (1..=3)
            .map(|p| {
                file.events[..100]
                    .iter()
                    .filter(|e| e.process_id == p)
                    .count()
            })
            .collect();
        assert!(head.iter().all(|&c| c > 0), "head {head:?}");
        assert_eq!(summary.duplicates, 0);
        assert_eq!(
            summary.parts.iter().map(|p| p.quota).collect::<Vec<_>>(),
            [Some(600), Some(300), Some(100)]
        );
    }

    /// Overweight events become copies that count toward their own part's
    /// quota, a part overshooting by less than one event's multiplicity, and the
    /// copies are counted overall and per part.
    #[test]
    fn copies_count_toward_their_own_parts_quota() {
        let sigmas = vec![1.0, 1.0];
        let mut source = ByPart::new(vec![vec![1.0], vec![1.0, 2.6]], sigmas.clone());
        let plan = parts_plan(400, &sigmas);
        let (text, summary) = emit_to_string(&Quota::new(3), &mut source, &plan);
        let file = LheFile::parse(&text).expect("our own file parses");
        let part0 = file.events.iter().filter(|e| e.process_id == 1).count();
        let part1 = file.events.iter().filter(|e| e.process_id == 2).count();
        assert_eq!(part0, 200);
        assert!((200..203).contains(&part1), "part 1 wrote {part1}");
        assert_eq!(summary.parts[0].duplicates, 0);
        assert!(summary.parts[1].duplicates > 0);
        assert_eq!(
            summary.duplicates,
            summary.parts.iter().map(|p| p.duplicates).sum::<u64>()
        );
        assert_eq!(summary.written as usize, file.events.len());
    }

    /// A one-part plan is written by [`UnitWeight`]'s own loop: the same bytes.
    #[test]
    fn one_part_under_quota_is_unit_weight() {
        let weights = vec![1.0, 1.0, 3.4, 1.0, 1.7];
        let write = |strategy: &dyn UnweightStrategy| {
            let mut source = FixedWeights::new(weights.clone(), 2.5);
            emit_to_string(strategy, &mut source, &plan(300, 2.5)).0
        };
        assert_eq!(write(&Quota::new(11)), write(&UnitWeight::new(11)));
    }

    /// A source that draws its parts in one pass cannot be split by quota, and
    /// says so rather than writing a file whose counts are not the quotas.
    #[test]
    fn quota_refuses_a_source_that_draws_its_parts_together() {
        let mut source = FixedWeights::new(vec![1.0], 2.0);
        let mut out = Vec::new();
        let refused = Quota::new(1)
            .emit(&mut source, &parts_plan(10, &[1.0, 1.0]), &mut out)
            .expect_err("one pass over two parts");
        assert!(
            matches!(refused, EmitError::PartsUnsupported { .. }),
            "{refused}"
        );
    }

    /// The closing record reads back what the emission summary says, overall
    /// and per part, and every copy after the first record of an event is
    /// marked `copy k of m`, the marker counting exactly the duplicates.
    #[test]
    fn the_file_records_its_copies_and_marks_each_one() {
        let sigmas = vec![2.0, 1.0];
        let mut source = ByPart::new(vec![vec![1.0, 2.6], vec![1.0, 3.2, 1.0]], sigmas.clone());
        let plan = parts_plan(600, &sigmas);
        let (text, summary) = emit_to_string(&Quota::new(5), &mut source, &plan);
        let records = sample_records_in(&text);
        assert_eq!(records.len(), 1, "one record");
        let record = &records[0];
        assert_eq!(record.strategy, "quota");
        assert_eq!(
            (record.drawn, record.written, record.duplicates),
            (summary.drawn as u64, summary.written, summary.duplicates)
        );
        assert!(summary.duplicates > 0);
        assert_eq!(record.parts.len(), 2);
        for (line, part) in record.parts.iter().zip(&summary.parts) {
            assert_eq!(line.quota, part.quota);
            assert_eq!(
                (line.drawn, line.written, line.duplicates),
                (part.drawn, part.written, part.duplicates)
            );
            assert!(line.sample.is_some());
        }
        // The record sits after the last event and before the closing tag.
        let at = text.find(SAMPLE_RECORD).unwrap();
        assert!(at > text.rfind("</event>").unwrap());
        assert!(text.trim_end().ends_with("</LesHouchesEvents>"));

        let file = LheFile::parse(&text).expect("our own file parses");
        let marked: Vec<&LheEvent> = file
            .events
            .iter()
            .filter(|e| {
                e.trailer
                    .first()
                    .is_some_and(|l| l.starts_with(COPY_MARKER))
            })
            .collect();
        assert_eq!(marked.len() as u64, summary.duplicates);
        // A marked record is its event's k-th of m, right after the original.
        for (i, event) in file.events.iter().enumerate() {
            let Some(line) = event.trailer.first().filter(|l| l.starts_with(COPY_MARKER)) else {
                continue;
            };
            let words: Vec<&str> = line.split_whitespace().collect();
            let k: usize = words[2].parse().unwrap();
            let m: usize = words[4].parse().unwrap();
            assert!(2 <= k && k <= m, "{line}");
            assert_eq!(
                event.particles,
                file.events[i - (k - 1)].particles,
                "{line}"
            );
        }
    }

    /// Two shards concatenated as a merge does it, the second file's header and
    /// `<init>` stripped and its events appended, parse as one file of both
    /// shards' events at one weight, and keep each shard's record, each
    /// describing its own shard.
    #[test]
    fn concatenated_shards_parse_and_keep_each_shards_record() {
        let sigmas = vec![2.0, 1.0];
        let shard = |seed: u64| {
            let mut source = ByPart::new(vec![vec![1.0, 2.6], vec![1.0, 3.2, 1.0]], sigmas.clone());
            emit_to_string(&Quota::new(seed), &mut source, &parts_plan(300, &sigmas))
        };
        let (first, a) = shard(1);
        let (second, b) = shard(2);
        let head = first
            .rfind("</LesHouchesEvents>")
            .expect("the first shard closes");
        let tail = &second[second.find("<event>").expect("the second shard has events")..];
        let joined = format!("{}{}", &first[..head], tail);
        let file = LheFile::parse(&joined).expect("a concatenation parses");
        assert_eq!(file.events.len() as u64, a.written + b.written);
        let weights: Vec<f64> = file.events.iter().map(|e| e.weight).collect();
        assert!(weights.iter().all(|&w| w == weights[0]), "one weight");
        let records = sample_records_in(&joined);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].written, a.written);
        assert_eq!(records[1].written, b.written);
    }
}

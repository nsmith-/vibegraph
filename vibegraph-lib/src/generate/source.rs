//! The accept/reject pass as a replayable source of Les Houches events, and the
//! record-layer tables an accepted point is labelled from.

use tracing::{info, warn};

use super::audit::ReweightAudit;
use super::MAX_TRIALS_PER_EVENT;
use crate::coupling::cluster::configs::qcd_order;
use crate::coupling::scales::MatchedRecord;
use crate::hadronic::{
    EventSelection, FixedBeamIntegrand, SELECT_EVENT_DRAWS as FIXED_BEAM_EVENT_DRAWS,
};
use crate::helas::repr::lorentz::LorentzVector;
use crate::lhef::build::{pt_clust_scales, scalup, EventHeader, Intermediate, SubprocessRecord};
use crate::lhef::emit::{EventSource, WeightedEvent};
use crate::lhef::record::LheEvent;
use crate::lhef::resonance::{LineCode, SubprocessResonances, Unwritten};
use crate::multiplicity::MultiplicitySum;
use crate::pdf::PdfMember;
use crate::phasespace::GEV2_TO_PB;
use crate::proton::{
    BeamOrdering, FlavorGroups, ProtonEvent, ProtonIntegrand, ProtonSelection,
    SELECT_EVENT_DRAWS as PROTON_EVENT_DRAWS,
};
use crate::reweight::engine::Reweighter;
use crate::runcard::RunCard;
use crate::systematics::record::{LoRecord, RecordInputs};
use crate::ufo::UFOModel;
use crate::unweight::blocks::BlockedPass;
use crate::unweight::{AcceptedPoint, UnweightStats, Unweighter};

type V = LorentzVector<f64>;

/// The accept/reject pass as a replayable source of events.
///
/// Each accepted point is turned straight into a record: the momenta come back
/// from the same channel map at the same `u` the trial was accepted on, and the
/// discrete labels are selected off the diagonals at that point.
pub(super) struct SampleSource<'s, 'a> {
    integrand: &'s FixedBeamIntegrand<'a>,
    records: &'s [SubprocessRecord],
    pass: BlockedPass<Option<FixedBeamPrepared>, FIXED_BEAM_EVENT_DRAWS>,
    /// The card the run was set up from, which supplies the record's scale where
    /// nothing in the matrix element moves with `αs` and so no per-event scale
    /// prescription was installed.
    card: &'s RunCard,
    alpha_qed: f64,
    /// The factor from the integrand's natural units to the file's.
    unit: f64,
    /// Per subprocess, its card line's process number (`IDPRUP`).
    process_of: &'s [i32],
    /// Per subprocess, the resonances its records list; empty on a card without
    /// decay chains.
    resonances: &'s [SubprocessResonances],
    pub(super) tally: ResonanceTally,
    /// The reweighting hypotheses, indexed by subprocess.
    reweighter: Option<Reweighter<'s>>,
    evaluation: Vec<V>,
    pub(super) audit: ReweightAudit,
}

impl<'s, 'a> SampleSource<'s, 'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        integrand: &'s FixedBeamIntegrand<'a>,
        records: &'s [SubprocessRecord],
        unweighter: Unweighter,
        seed: u64,
        card: &'s RunCard,
        alpha_qed: f64,
        process_of: &'s [i32],
        resonances: &'s [SubprocessResonances],
        reweighter: Option<Reweighter<'s>>,
    ) -> Self {
        SampleSource {
            integrand,
            records,
            pass: BlockedPass::new(unweighter, seed, MAX_TRIALS_PER_EVENT as u64),
            card,
            alpha_qed,
            unit: integrand.observable().per_natural_unit(),
            process_of,
            resonances,
            tally: ResonanceTally::default(),
            reweighter,
            evaluation: Vec::new(),
            audit: ReweightAudit::default(),
        }
    }

    pub(super) fn stats(&self) -> &UnweightStats {
        self.pass.stats()
    }
}

/// What the worker that accepted a fixed-beam point makes of it: the momenta
/// rebuilt at the point's coordinates, the labels drawn there, and the scales
/// its record reports.
struct FixedBeamPrepared {
    momenta: Vec<V>,
    selection: EventSelection,
    scale: f64,
    alpha_qcd: f64,
}

impl EventSource for SampleSource<'_, '_> {
    fn next_event(&mut self) -> Option<WeightedEvent> {
        let integrand = self.integrand;
        // The run is refused at a fault, so no event past it is drawn.
        if integrand.fault().is_some() {
            return None;
        }
        let card = self.card;
        let prepare = |point: &AcceptedPoint, u| {
            let mut momenta = Vec::new();
            integrand.event_in_channel(point.channel, &point.u, &mut momenta);
            let selection = integrand.select_event(&momenta, point.channel, &point.u, u)?;
            // A point the scale prescription rejects has no scale to report, so
            // the source stops rather than inventing one, and the strategy
            // reports a sample it could not fill.
            let (scale, alpha_qcd) = integrand
                .record_scales(&momenta, point.channel, &point.u, card)
                .ok()?;
            Some(FixedBeamPrepared {
                momenta,
                selection,
                scale,
                alpha_qcd,
            })
        };
        let (point, prepared) = self.pass.next(integrand, &prepare)?;
        let FixedBeamPrepared {
            momenta,
            selection,
            scale,
            alpha_qcd,
        } = prepared?;
        let externals: Vec<[f64; 4]> = integrand
            .incoming()
            .iter()
            .chain(momenta.iter())
            .map(|p| [p.e(), p.px(), p.py(), p.pz()])
            .collect();
        let header = EventHeader {
            process_id: self.process_of[selection.subprocess],
            // The strategy imposes the file's weight convention; this slot is
            // overwritten before the record is written.
            weight: 0.0,
            scale,
            alpha_qed: self.alpha_qed,
            alpha_qcd,
        };
        let record = event_record(
            &self.records[selection.subprocess],
            &externals,
            &selection.helicity,
            selection.flow,
            header,
            self.resonances
                .get(selection.subprocess)
                .map(|table| (table, None)),
            (selection.config, selection.leading),
            &mut self.tally,
        )?;
        let mut reweights = Vec::new();
        if let Some(rw) = self.reweighter.as_mut() {
            self.evaluation.clear();
            self.evaluation.extend_from_slice(self.integrand.incoming());
            self.evaluation.extend_from_slice(&momenta);
            // The selection's helicities are in the subprocess's own leg order, the
            // order of the momenta evaluated.
            let ratios = rw.ratios(
                selection.subprocess,
                &self.evaluation,
                Some(alpha_qcd),
                Some(&selection.helicity),
                selection.pairings,
                &mut reweights,
            );
            self.audit.check(
                (0, BeamOrdering::Direct),
                ratios,
                (
                    selection.m2,
                    selection.helicity_m2,
                    selection.pairing_weight,
                ),
                rw.pdgs(selection.subprocess),
                &record,
                (
                    &reweights,
                    rw.launches(),
                    rw.helicity(),
                    rw.single_pairing(selection.subprocess),
                ),
            );
        }
        Some(WeightedEvent {
            record,
            weight: point.weight,
            part: 0,
            reweights,
            lo_record: None,
        })
    }

    fn restart(&mut self) {
        self.pass.restart();
        self.tally = ResonanceTally::default();
        self.audit = ReweightAudit::default();
    }

    fn largest_ratio(&self) -> f64 {
        self.stats().ratio_max
    }

    fn sigma_pb(&self) -> f64 {
        self.pass.sigma_from_events() * self.unit
    }
}

/// Events written without an intermediate record their configuration names.

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ResonanceTally {
    /// Events whose colour flow their configuration does not reach at leading
    /// colour, for which MadEvent's `addmothers` writes no intermediate either.
    subleading: u64,
    /// Events with an intermediate that could not be given a colour its daughters
    /// fit, written without it rather than with a wrong one.
    refused: u64,
    /// Events with a diquark MadEvent lists and Pythia rejects
    /// ([`Unwritten::ShowerRejects`]), written without it.
    unshowerable: u64,
    /// Events whose subprocess holds no code for an intermediate it would
    /// write, written without it rather than with the representative's.
    unresolved: u64,
}

/// The code `codes[config][line]`, `None` where the table holds none or holds
/// [`LineCode::NONE`].
fn member_code(codes: &[Vec<LineCode>], config: usize, line: usize) -> Option<LineCode> {
    codes
        .get(config)?
        .get(line)
        .copied()
        .filter(|&code| code != LineCode::NONE)
}

/// One event's record, with the resonances of its configuration as status-2
/// records where `resonances` names a table: the lines MadEvent's `cut_bw` flags
/// at the event's momenta ([`SubprocessResonances::on_shell`]), each carrying the
/// code and colour `codes[config][line]` where the record's flavours differ from
/// the table's, its own otherwise. A line the record holds no code for
/// ([`LineCode::NONE`]) is left out and the event counted.
#[allow(clippy::too_many_arguments)]
pub(super) fn event_record(
    record: &SubprocessRecord,
    externals: &[[f64; 4]],
    helicity: &[i32],
    flow: usize,
    header: EventHeader,
    resonances: Option<(&SubprocessResonances, Option<&[Vec<LineCode>]>)>,
    (config, leading): (Option<usize>, bool),
    tally: &mut ResonanceTally,
) -> Option<LheEvent> {
    let Some((table, codes)) = resonances else {
        return record.event(externals, helicity, flow, header).ok();
    };
    let Some(config) = config.filter(|_| leading) else {
        tally.subleading += 1;
        return record.event(externals, helicity, flow, header).ok();
    };
    let flagged = table.on_shell(config, &externals[record.n_in()..]);
    let intermediates = intermediates(
        table,
        config,
        &flagged,
        codes,
        &record.leg_colors(flow),
        tally,
    );
    record
        .event_with_intermediates(externals, helicity, flow, header, &intermediates)
        .ok()
}

/// The status-2 records of `config`'s `flagged` lines in an event whose legs carry
/// `legs`' colours, each line under its code in `codes` where that is given. A
/// line with no code there, one whose daughters' lines do not fit it or whose own
/// line a shower rejects, and two on the same legs, neither of which is the other's
/// mother, are left out and the event counted; the others are written.
fn intermediates(
    table: &SubprocessResonances,
    config: usize,
    flagged: &[usize],
    codes: Option<&[Vec<LineCode>]>,
    legs: &[[i32; 2]],
    tally: &mut ResonanceTally,
) -> Vec<Intermediate> {
    if flagged.is_empty() {
        return Vec::new();
    }
    let lines = table.lines(config);
    let own = codes.and_then(|codes| codes.get(config)).map(Vec::as_slice);
    let colors = table.line_colors(config, own, flagged, legs);
    let (mut unresolved, mut refused, mut unshowerable) = (false, false, false);
    let mut out = Vec::with_capacity(flagged.len());
    for &i in flagged {
        let code = match codes {
            None => Some(lines[i].code()),
            Some(codes) => member_code(codes, config, i),
        };
        let slots = lines[i].slots;
        let alone = !flagged.iter().any(|&j| j != i && lines[j].slots == slots);
        let color = colors[i].and_then(|color| alone.then_some(color).ok_or(Unwritten::DoesNotFit));
        match (code, color) {
            (None, _) => unresolved = true,
            (Some(_), Err(Unwritten::DoesNotFit)) => refused = true,
            (Some(_), Err(Unwritten::ShowerRejects)) => unshowerable = true,
            (Some(code), Ok(color)) => out.push(Intermediate {
                pdg: code.pdg,
                color,
                slots,
            }),
        }
    }
    tally.unresolved += u64::from(unresolved);
    tally.refused += u64::from(refused);
    tally.unshowerable += u64::from(unshowerable);
    out
}

/// A matched (`ickkw > 0`) event's record: the resonances `addmothers` writes
/// under matching and the `<scales>` line after the particles.
///
/// The status-2 lines are the clustered configuration's timelike propagators
/// whose leg sets the clustering found on their Breit–Wigner
/// ([`SubprocessResonances::clustered_on_shell`]), none where the drawn flow is
/// below leading colour in that configuration (`addmothers.f:129-131`, 195).
/// `codes[config][line]` carries each line's code and colour in the record's
/// flavours; a line it holds no code for is left out and the event counted.
/// `ptclus` is indexed like the record's legs: the record reorders only the
/// incoming ones, which have none.
#[allow(clippy::too_many_arguments)]
pub(super) fn matched_event_record(
    record: &SubprocessRecord,
    externals: &[[f64; 4]],
    helicity: &[i32],
    flow: usize,
    header: EventHeader,
    resonances: Option<(&SubprocessResonances, &[Vec<LineCode>])>,
    (config, leading): (Option<usize>, bool),
    matched: &MatchedRecord,
    tally: &mut ResonanceTally,
) -> Option<LheEvent> {
    let n_in = record.n_in();
    let intermediates: Vec<Intermediate> = match (resonances, config) {
        (Some((table, codes)), Some(config)) if leading => {
            let flagged = table.clustered_on_shell(config, &matched.on_shell, n_in);
            let legs = record.leg_colors(flow);
            intermediates(table, config, &flagged, Some(codes), &legs, tally)
        }
        (Some(_), Some(_)) => {
            tally.subleading += 1;
            Vec::new()
        }
        _ => Vec::new(),
    };
    let mut event = record
        .event_with_intermediates(externals, helicity, flow, header, &intermediates)
        .ok()?;
    let line = pt_clust_scales(&event, matched.ptclus.get(n_in..)?);
    event.trailer.push(line);
    Some(event)
}

/// Say how many events went out without an intermediate their configuration
/// names.
pub(super) fn report_resonances(tally: ResonanceTally, written: usize) {
    if tally.subleading > 0 {
        info!(
            "resonances: {} of {written} events carry a colour flow their configuration reaches \
             only below leading colour and list no intermediate record, as MadEvent's do",
            tally.subleading
        );
    }
    for warning in resonance_warnings(tally, written) {
        warn!("{warning}");
    }
}

/// The warnings [`report_resonances`] gives for events written without
/// an intermediate their configuration names.
pub(super) fn resonance_warnings(tally: ResonanceTally, written: usize) -> Vec<String> {
    let mut out = Vec::new();
    if tally.refused > 0 {
        out.push(format!(
            "resonances: {} of {written} events leave out the intermediate record of a \
             resonance whose daughters leave colour lines that do not fit it",
            tally.refused
        ));
    }
    if tally.unshowerable > 0 {
        out.push(format!(
            "resonances: {} of {written} events leave out the intermediate record of a \
             diquark between two epsilon vertices, whose colour lines Pythia 8 rejects",
            tally.unshowerable
        ));
    }
    if tally.unresolved > 0 {
        out.push(format!(
            "resonances: {} of {written} events leave out the intermediate record of a \
             resonance their subprocess names no code for",
            tally.unresolved
        ));
    }
    out
}

/// Per part, per flavour group, the index of its first member in the run's
/// flattened list of concrete subprocesses: every member of every part, in order.
pub(super) fn member_offsets<'g>(
    parts: impl IntoIterator<Item = &'g FlavorGroups>,
) -> Vec<Vec<usize>> {
    let mut next = 0;
    parts
        .into_iter()
        .map(|groups| {
            groups
                .groups()
                .iter()
                .map(|g| {
                    let first = next;
                    next += g.members().len();
                    first
                })
                .collect()
        })
        .collect()
}

/// Every concrete flavour assignment of every group, under both beam orderings, as
/// the record layer sees it: `[group][member][ordering]`, with the exchanged slot
/// absent where the two beams carry the same parton and there is only one ordering.
pub(super) type FlavorRecords = Vec<Vec<[Option<SubprocessRecord>; 2]>>;

/// The record slot an ordering occupies.
pub(super) fn ordering_slot(ordering: BeamOrdering) -> usize {
    usize::from(ordering == BeamOrdering::Exchanged)
}

/// One multiplicity's record-layer tables: its flavour records, and where the card
/// has decay chains, each group's resonances and their per-member PDG codes.
pub(super) struct PartRecords {
    pub(super) records: FlavorRecords,
    pub(super) resonances: Vec<SubprocessResonances>,
    pub(super) member_codes: MemberCodes,
}

/// `[group][member][config][line]`: the PDG code and colour a resonance line of
/// the group's representative carries in a member.
pub(super) type MemberCodes = Vec<Vec<Vec<Vec<LineCode>>>>;

/// What a proton event's `<mgrwt>` record is filled from: the QCD power of
/// each integration configuration's diagram, and the central member the
/// densities were read from.
pub(super) struct RecordFill<'s> {
    /// `[part][group][config]`: the QCD coupling power of the configuration's
    /// diagram, MadEvent's `nqcd`.
    nqcd: Vec<Vec<Vec<u32>>>,
    central: &'s PdfMember,
}

impl<'s> RecordFill<'s> {
    pub(super) fn new(parts: &[FlavorGroups], model: &UFOModel, central: &'s PdfMember) -> Self {
        let nqcd = parts
            .iter()
            .map(|groups| {
                groups
                    .groups()
                    .iter()
                    .map(|group| {
                        let evaluator = group.evaluator();
                        (0..evaluator.n_configs())
                            .map(|c| {
                                evaluator
                                    .config_diagram(c)
                                    .and_then(|d| group.diagrams().get(d))
                                    .map_or(0, |diagram| {
                                        u32::try_from(qcd_order(diagram, model)).unwrap_or(0)
                                    })
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
        RecordFill { nqcd, central }
    }

    /// The `<mgrwt>` record of an event of part `k` (`reweight.f:1440-1482`,
    /// `:1803-1818`).
    ///
    /// The QCD power is `nqcd(igraphs(1))`: the configuration the event's
    /// clustering named first wherever its scale was clustered (matched or
    /// not), and otherwise the configuration the event is labelled in (the
    /// group's highest where none carried weight), standing in for MadEvent's
    /// integration channel. Without matching each beam's chain is its
    /// incoming parton at its `x` and `μF`, and the total factor is `f₁ f₂`.
    /// Under matching the chains, the emission scales and the total factor
    /// (`rewgt · f₁ f₂ · αs^n`, `αs` the coupling the matrix element ran at)
    /// come from the drawn member's reweighting and the second clustering.
    fn record(
        &self,
        k: usize,
        selection: &ProtonSelection,
        event: &ProtonEvent,
        record: &LheEvent,
        alpha_qcd: f64,
    ) -> Option<LoRecord> {
        let configs = &self.nqcd[k][selection.group];
        let n_qcd = match selection.scales.graph.or(selection.config) {
            Some(c) => *configs.get(c)?,
            None => configs.iter().copied().max().unwrap_or(0),
        };
        // Clustering beam `j` is physical beam `labels[j]`.
        let labels: [u8; 2] = match selection.ordering {
            BeamOrdering::Direct => [1, 2],
            BeamOrdering::Exchanged => [2, 1],
        };
        let physical = labels.map(|l| usize::from(l) - 1);
        let incoming = [
            i64::from(record.particles.get(physical[0])?.pdg),
            i64::from(record.particles.get(physical[1])?.pdg),
        ];
        // Clustering beam `j` is the representative's leg `j`, which sits at the
        // sampled `x_j` in either ordering.
        let x = event.x;
        let inputs = match (&selection.record, &selection.rewgt) {
            (Some(matched), Some(rewgt)) => RecordInputs {
                n_qcd,
                mu_r: matched.mu_r,
                incoming,
                x,
                mu_f: matched.q2fact.map(f64::sqrt),
                labels,
                asref: alpha_qcd,
                rewgt: Some(rewgt),
            },
            (None, None) => RecordInputs {
                n_qcd,
                mu_r: selection.scales.mu_r,
                incoming,
                x,
                mu_f: physical.map(|b| selection.scales.mu_f[b]),
                labels,
                asref: 0.0,
                rewgt: None,
            },
            _ => return None,
        };
        LoRecord::fill(&inputs, |pdg, x, q2| {
            self.central.try_xfx_q2(pdg as i32, x, q2)
        })
        .ok()
    }
}

/// The accept/reject pass over a hadronic integrand as a replayable source.
///
/// The difference from a fixed-beam run is entirely in what an accepted point
/// carries: its own beam momentum fractions, its own scales, and a concrete flavour
/// assignment drawn from the parton luminosities at those fractions. On a card of
/// several parts (final-state multiplicities, or sets of outgoing masses) a
/// channel of any of them may be drawn, and the event is labelled from its own
/// part's tables.
pub(super) struct ProtonSampleSource<'s, 'a> {
    integrand: &'s MultiplicitySum<'a>,
    /// Per part, in the integrand's part order.
    parts: &'s [PartRecords],
    /// One pass over every part's channels, or one pass per part, each on its
    /// own lane and restricted to that part's channels.
    passes: Vec<BlockedPass<Option<ProtonPrepared>, PROTON_EVENT_DRAWS>>,
    by_part: bool,
    alpha_qed: f64,
    pub(super) tally: ResonanceTally,
    /// The reweighting hypotheses, indexed by concrete subprocess across every
    /// part: `member_offset[part][group] + member`.
    reweighter: Option<Reweighter<'s>>,
    member_offset: Vec<Vec<usize>>,
    pub(super) audit: ReweightAudit,
    /// Where the run writes `<mgrwt>` records, what they are filled from.
    records: Option<RecordFill<'s>>,
}

impl<'s, 'a> ProtonSampleSource<'s, 'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        integrand: &'s MultiplicitySum<'a>,
        parts: &'s [PartRecords],
        unweighter: Unweighter,
        seed: u64,
        alpha_qed: f64,
        reweighter: Option<Reweighter<'s>>,
        records: Option<RecordFill<'s>>,
        by_part: bool,
    ) -> Self {
        let offsets = integrand.offsets();
        // One part is drawn by its one pass either way, on lane 0, so a by-part
        // source over one part is the single-pass source.
        let by_part = by_part && offsets.len() > 2;
        let passes = if by_part {
            (0..offsets.len() - 1)
                .map(|k| {
                    BlockedPass::in_lane(
                        unweighter.restricted_to(offsets[k]..offsets[k + 1]),
                        seed,
                        MAX_TRIALS_PER_EVENT as u64,
                        k as u64,
                    )
                })
                .collect()
        } else {
            vec![BlockedPass::new(
                unweighter,
                seed,
                MAX_TRIALS_PER_EVENT as u64,
            )]
        };
        ProtonSampleSource {
            integrand,
            parts,
            passes,
            by_part,
            alpha_qed,
            tally: ResonanceTally::default(),
            reweighter,
            member_offset: member_offsets(integrand.parts().iter().map(ProtonIntegrand::groups)),
            audit: ReweightAudit::default(),
            records,
        }
    }

    /// Every pass's statistics, merged in part order.
    pub(super) fn stats(&self) -> UnweightStats {
        let mut merged = UnweightStats::default();
        for pass in &self.passes {
            merged.absorb(pass.stats());
        }
        merged
    }

    /// The next event of pass `lane`.
    fn next_from(&mut self, lane: usize) -> Option<WeightedEvent> {
        let sum = self.integrand;
        // The run is refused at a fault, so no event past it is drawn.
        if sum.fault().is_some() {
            return None;
        }
        let prepare = |point: &AcceptedPoint, u| {
            let (k, event) = sum.event_in_channel(point.channel, &point.u)?;
            let integrand: &ProtonIntegrand<'_> = &sum.parts()[k];
            let selection = integrand.select_event(&event, u)?;
            let externals: Vec<[f64; 4]> = integrand
                .record_momenta(&event, selection.ordering)
                .iter()
                .map(|p| [p.e(), p.px(), p.py(), p.pz()])
                .collect();
            // The coupling the matrix element itself ran at, off the PDF set's
            // own tabulation — the one the densities were fitted with.
            let alpha_qcd = integrand
                .alpha_s_source()
                .map(|source| source.eval(selection.scales.mu_r))
                .unwrap_or(0.0);
            Some(ProtonPrepared {
                k,
                event,
                selection,
                externals,
                alpha_qcd,
            })
        };
        let pass = self.passes.get_mut(lane)?;
        // A part whose scan found no weight anywhere has nothing to draw.
        if !(pass.total_w_max() > 0.0) {
            return None;
        }
        let (point, prepared) = pass.next(sum, &prepare)?;
        self.label(point, prepared?)
    }
}

/// What the worker that accepted a proton point makes of it: the event rebuilt
/// at the point's coordinates and the part it belongs to, the labels drawn
/// there, the record's momenta and the coupling its matrix element ran at.
struct ProtonPrepared {
    k: usize,
    event: ProtonEvent,
    selection: ProtonSelection,
    externals: Vec<[f64; 4]>,
    alpha_qcd: f64,
}

impl EventSource for ProtonSampleSource<'_, '_> {
    fn next_event(&mut self) -> Option<WeightedEvent> {
        if self.by_part {
            return None;
        }
        self.next_from(0)
    }

    fn draws_by_part(&self) -> bool {
        self.by_part
    }

    fn next_event_in(&mut self, part: usize) -> Option<WeightedEvent> {
        if !self.by_part {
            return (part == 0).then(|| self.next_from(0)).flatten();
        }
        self.next_from(part)
    }

    fn part_sigma_pb(&self, part: usize) -> Option<f64> {
        self.by_part
            .then(|| {
                self.passes
                    .get(part)
                    .map(|p| p.sigma_from_events() * GEV2_TO_PB)
            })
            .flatten()
    }

    fn restart(&mut self) {
        for pass in &mut self.passes {
            pass.restart();
        }
        self.tally = ResonanceTally::default();
        self.audit = ReweightAudit::default();
    }

    fn largest_ratio(&self) -> f64 {
        self.passes
            .iter()
            .map(|p| p.stats().ratio_max)
            .fold(0.0, f64::max)
    }

    fn sigma_pb(&self) -> f64 {
        self.passes
            .iter()
            .map(|p| p.sigma_from_events())
            .sum::<f64>()
            * GEV2_TO_PB
    }
}

impl ProtonSampleSource<'_, '_> {
    /// The record of an accepted point, labelled from its own part's tables.
    fn label(&mut self, point: AcceptedPoint, prepared: ProtonPrepared) -> Option<WeightedEvent> {
        let sum = self.integrand;
        let ProtonPrepared {
            k,
            event,
            selection,
            externals,
            alpha_qcd,
        } = prepared;
        let integrand: &ProtonIntegrand<'_> = &sum.parts()[k];
        let part = &self.parts[k];
        let member = &integrand.groups().groups()[selection.group].members()[selection.member];
        let header = EventHeader {
            // `IDPRUP` is the member's process number, `@N`: MadEvent writes the
            // number of the event's `P<n>` directory, which is the `@N` of the
            // processes grouped into it.
            process_id: member.process as i32,
            // The strategy imposes the file's weight convention; this slot is
            // overwritten before the record is written.
            weight: 0.0,
            scale: scalup(&selection.scales),
            alpha_qed: self.alpha_qed,
            alpha_qcd,
        };
        let resonances = part.resonances.get(selection.group).map(|table| {
            (
                table,
                part.member_codes[selection.group][selection.member].as_slice(),
            )
        });
        let subprocess = part.records[selection.group][selection.member]
            [ordering_slot(selection.ordering)]
        .as_ref()?;
        let record = match &selection.record {
            Some(matched) => matched_event_record(
                subprocess,
                &externals,
                &selection.helicity,
                selection.flow,
                header,
                resonances,
                (selection.scales.clustered_config, selection.leading),
                matched,
                &mut self.tally,
            )?,
            None => event_record(
                subprocess,
                &externals,
                &selection.helicity,
                selection.flow,
                header,
                resonances.map(|(table, codes)| (table, Some(codes))),
                (selection.config, selection.leading),
                &mut self.tally,
            )?,
        };
        let mut reweights = Vec::new();
        if let Some(rw) = self.reweighter.as_mut() {
            // The member's own amplitude at the sampled point, in the
            // representative's leg order, where the group's was evaluated in
            // either ordering: the exchanged event is its rotation.
            let sub = self.member_offset[k][selection.group] + selection.member;
            let ratios = rw.ratios(
                sub,
                &event.cm,
                Some(alpha_qcd),
                Some(&selection.cm_helicity),
                selection.pairings,
                &mut reweights,
            );
            self.audit.check(
                (k, selection.ordering),
                ratios,
                (
                    selection.m2,
                    selection.helicity_m2,
                    selection.pairing_weight,
                ),
                rw.pdgs(sub),
                &record,
                (
                    &reweights,
                    rw.launches(),
                    rw.helicity(),
                    rw.single_pairing(sub),
                ),
            );
        }
        let lo_record = match &self.records {
            Some(fill) => Some(fill.record(k, &selection, &event, &record, alpha_qcd)?),
            None => None,
        };
        Some(WeightedEvent {
            record,
            weight: point.weight,
            part: k,
            reweights,
            lo_record,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coupling::scales::EventScales;
    use crate::lhef::record::{LheParticle, STATUS_INCOMING};
    use crate::pdf::grid::SubGrid;

    fn central() -> PdfMember {
        let flavors = vec![-2, -1, 1, 2, 21];
        let (x, q2) = (vec![1e-7, 1.0], vec![1.0, 1e8]);
        let xf = (0..x.len() * q2.len() * flavors.len())
            .map(|i| 0.1 + 0.01 * i as f64)
            .collect();
        PdfMember::from_subgrids(vec![SubGrid { x, q2, flavors, xf }])
    }

    /// A member's code is read where its table holds one, and nowhere it holds
    /// none: a configuration or line past the table (a group never drawn holds
    /// no codes) or MadGraph's no-line code.
    #[test]
    fn a_member_code_is_read_only_where_the_member_has_one() {
        let code = |pdg: i32, color: i32| LineCode { pdg, color };
        let codes = vec![
            vec![code(24, 1), code(-2, -3)],
            vec![code(24, 1), LineCode::NONE],
        ];
        assert_eq!(member_code(&codes, 0, 1), Some(code(-2, -3)));
        assert_eq!(member_code(&codes, 1, 0), Some(code(24, 1)));
        assert_eq!(member_code(&codes, 1, 1), None);
        assert_eq!(member_code(&codes, 1, 2), None);
        assert_eq!(member_code(&codes, 2, 0), None);
        assert_eq!(member_code(&[], 0, 0), None);
    }

    fn incoming(pdg: i32, pz: f64) -> LheParticle {
        LheParticle {
            pdg,
            status: STATUS_INCOMING,
            mothers: [0, 0],
            color: [0, 0],
            momentum: [pz.abs(), 0.0, 0.0, pz],
            mass: 0.0,
            lifetime: 0.0,
            spin: 9.0,
        }
    }

    /// An unmatched `u ū → b b̄` event whose scale was clustered in the QCD
    /// configuration (the clustering's first graph, `nqcd = 2`) while its
    /// colour flow was drawn in the electroweak one (`nqcd = 0`). Its record
    /// takes the clustered graph's power, as `reweight.f:1276` does, and the
    /// labelled configuration's only where nothing was clustered.
    #[test]
    fn the_qcd_power_is_the_clustered_graphs_wherever_the_scale_was_clustered() {
        let pdf = central();
        let fill = RecordFill {
            nqcd: vec![vec![vec![2, 0]]],
            central: &pdf,
        };
        let scales = EventScales {
            graph: Some(0),
            ..EventScales::unmatched(50.0, [50.0, 50.0])
        };
        let mut selection = ProtonSelection {
            group: 0,
            member: 0,
            ordering: BeamOrdering::Direct,
            helicity: Vec::new(),
            cm_helicity: Vec::new(),
            helicity_m2: 1.0,
            flow: 0,
            config: Some(1),
            leading: true,
            scales,
            record: None,
            rewgt: None,
            m2: 1.0,
            pairings: None,
            pairing_weight: 1.0,
        };
        let event = ProtonEvent {
            weight: 1.0,
            x: [0.1, 0.02],
            group_scales: Vec::new(),
            group_rewgt: Vec::new(),
            group_records: Vec::new(),
            group_histories: Vec::new(),
            group_pairing_weights: Vec::new(),
            group_pairing_masks: Vec::new(),
            lab: Vec::new(),
            cm: Vec::new(),
        };
        let record = LheEvent {
            process_id: 1,
            weight: 1.0,
            scale: 50.0,
            alpha_qed: 0.0078,
            alpha_qcd: 0.13,
            particles: vec![incoming(2, 650.0), incoming(-2, -130.0)],
            trailer: Vec::new(),
            source: None,
        };
        let lo = fill
            .record(0, &selection, &event, &record, 0.13)
            .expect("a record");
        assert_eq!(lo.n_qcd, 2);
        assert_eq!(lo.beams[0].entries, [(2, 0.1, 50.0)]);
        assert_eq!(lo.beams[1].entries, [(-2, 0.02, 50.0)]);

        selection.scales.graph = None;
        let lo = fill
            .record(0, &selection, &event, &record, 0.13)
            .expect("a record");
        assert_eq!(lo.n_qcd, 0);
    }
}

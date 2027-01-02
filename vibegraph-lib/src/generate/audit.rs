//! The check every reweighted event's denominator is put through before its
//! file is kept.

use tracing::info;

use super::{err, GenerateError};
use crate::lhef::record::{LheEvent, STATUS_INCOMING, STATUS_OUTGOING};
use crate::proton::BeamOrdering;
use crate::reweight::engine::{CardPoint, HelicityRatio, HelicityRefusal};
use crate::reweight::{Launch, SUMMED_REMEDY};

/// How far the reweighter's card-point `|M|²` may sit from the integrand's, relative.
///
/// The two are independent compilations of the same subprocess — the
/// reweighter's from the member's own diagrams, pruned at a generic parameter
/// point; the integrand's from the flavour group's representative, pruned at the
/// card — so they agree to rounding, not bit for bit. An indexing error (another
/// member, part or ordering) or a coupling taken at another scale moves `|M|²` at
/// order one.
const CARD_POINT_TOLERANCE: f64 = 1e-9;

/// Every reweighted event's denominator checked against the integrand that drew
/// it: the `|M|²` the reweighter evaluates at the card's own parameters against
/// the one the integrand evaluated for the drawn subprocess, ordering and coupling,
/// and the reweighter's subprocess flavours against the event record's. Under the
/// pairing-weighted `cut_decays = F` exemption the `|M|²` compared is each side's
/// times its pairing share at the card, so the masks and pairing amplitudes the
/// ratios' shares are taken from are held to the integrand's too.
///
/// The ratios themselves are not checked here: a wrong subprocess that still
/// reproduces the card-point `|M|²` (a member of the same flavour group, which
/// shares it) is what the flavour comparison is for. Both checks share with the
/// reweighter the event's momenta, its beam mirror and the model's parameters, and
/// are blind to an error in any of them.
///
/// An event reweighted in another subprocess than the record's is refused as
/// that; an `|M|²` that differs on events whose flavours all match the record's is
/// refused as an `|M|²` difference, which a coupling, leg order, beam ordering or
/// pairing share taken differently by the two sides makes, and the message does not
/// choose between them.
///
/// Under [`HelicityRatio::Event`] it also counts the events the reweighter
/// refused ([`HelicityRefusal`]), and the events whose record lists two
/// identical outgoing particles under different mothers: MadGraph 3 reads such
/// an event's legs in every order the mothers allow, turns its per-event-helicity
/// ratio off for the rest of the file and averages the orders (MadGraph 2.9 reads
/// only the recorded order, per helicity)
/// (`calculate_matrix_element`, `reweight_interface.py` L1586-L1592), which no
/// per-event weight here reproduces. Either refuses the file.
#[derive(Default)]
pub(super) struct ReweightAudit {
    /// Events checked per part and beam ordering.
    terms: Vec<((usize, BeamOrdering), usize)>,
    largest: f64,
    m2_mismatches: usize,
    flavour_mismatches: usize,
    first_flavour_mismatch: Option<String>,
    /// Events with a hypothesis ratio that is not finite.
    non_finite: usize,
    /// Events weighted in their own helicity, and of those the ones refused or
    /// ambiguous.
    in_helicity: usize,
    helicity_refused: usize,
    /// The largest relative deviation of the card point's `|M|²` in the event's
    /// helicity from the integrand's, and how many exceed the tolerance.
    largest_helicity: f64,
    helicity_mismatches: usize,
    ambiguous: usize,
    first: Option<String>,
}

impl ReweightAudit {
    pub(super) fn check(
        &mut self,
        term: (usize, BeamOrdering),
        m0: Result<CardPoint, HelicityRefusal>,
        (m2, helicity_m2, pairing_weight): (f64, f64, f64),
        pdgs: &[i32],
        record: &LheEvent,
        (ratios, launches, helicity, single_pairing): (&[f64], &[Launch], HelicityRatio, bool),
    ) {
        if helicity == HelicityRatio::Event {
            self.in_helicity += 1;
            // Under MadGraph's single pairing the amplitude is built on the one
            // assignment the record gives, so the ratio read in it is MadGraph 2.9's
            // (it reads only the recorded order, per helicity) and is the whole ratio.
            let ambiguous = if single_pairing {
                None
            } else {
                identical_under_different_mothers(record)
            };
            if let Some(pdg) = ambiguous {
                self.ambiguous += 1;
                self.first.get_or_insert_with(|| {
                    format!(
                        "part {} {:?}: two outgoing {pdg} under different mothers",
                        term.0, term.1
                    )
                });
            }
        }
        let m0 = match m0 {
            Ok(CardPoint {
                m2: m0,
                helicity_m2: in_helicity,
                pairing_share,
            }) => {
                if let Some(h) = in_helicity {
                    let deviation = relative_deviation(h, helicity_m2);
                    self.largest_helicity = self.largest_helicity.max(deviation);
                    if !(deviation <= CARD_POINT_TOLERANCE) {
                        self.helicity_mismatches += 1;
                        self.first.get_or_insert_with(|| {
                            format!(
                                "part {} {:?}: |M|^2 {h:e} in the event's helicity against the \
                                 integrand's {helicity_m2:e}",
                                term.0, term.1
                            )
                        });
                    }
                }
                // The whole weight's card point: `|M|²` times the pairing share
                // the integrand weighted the event's term by.
                (m0, pairing_share.unwrap_or(1.0))
            }
            Err(refusal) => {
                self.helicity_refused += 1;
                self.first
                    .get_or_insert_with(|| format!("part {} {:?}: {refusal}", term.0, term.1));
                return;
            }
        };
        if let Some(k) = ratios.iter().position(|r| !r.is_finite()) {
            self.non_finite += 1;
            self.first.get_or_insert_with(|| {
                format!(
                    "part {} {:?}: hypothesis `{}` weighs the event {}",
                    term.0, term.1, launches[k].id, ratios[k]
                )
            });
        }
        match self.terms.iter_mut().find(|(t, _)| *t == term) {
            Some((_, n)) => *n += 1,
            None => self.terms.push((term, 1)),
        }
        let (m0, share) = m0;
        let deviation = relative_deviation(m0 * share, m2 * pairing_weight);
        self.largest = self.largest.max(deviation);
        if !(deviation <= CARD_POINT_TOLERANCE) {
            self.m2_mismatches += 1;
            self.first.get_or_insert_with(|| {
                format!(
                    "part {} {:?}: |M|^2 {m0:e} with pairing share {share} at the record's \
                     alpha_s {:e}, against the integrand's {m2:e} with {pairing_weight}",
                    term.0, term.1, record.alpha_qcd
                )
            });
        }
        let incoming: Vec<i32> = record
            .particles
            .iter()
            .filter(|p| p.status == STATUS_INCOMING)
            .map(|p| p.pdg)
            .collect();
        let mut outgoing: Vec<i32> = record
            .particles
            .iter()
            .filter(|p| p.status == STATUS_OUTGOING)
            .map(|p| p.pdg)
            .collect();
        outgoing.sort_unstable();
        let n_in = incoming.len();
        let mut own_in = pdgs[..n_in.min(pdgs.len())].to_vec();
        if term.1 == BeamOrdering::Exchanged {
            own_in.reverse();
        }
        let mut own_out = pdgs[n_in.min(pdgs.len())..].to_vec();
        own_out.sort_unstable();
        if own_in != incoming || own_out != outgoing {
            self.flavour_mismatches += 1;
            self.first_flavour_mismatch.get_or_insert_with(|| {
                format!(
                    "part {} {:?}: reweighted {pdgs:?} for an event recorded as \
                     {incoming:?} > {outgoing:?}",
                    term.0, term.1
                )
            });
        }
    }

    /// Report what was checked, and refuse a file whose weights were taken against
    /// another subprocess than the one each event was drawn in, or against another
    /// `|M|²` than the integrand's, or are not finite;
    /// under [`HelicityRatio::Event`] also one with an event the reweighter
    /// refused, an event with identical outgoing particles under different
    /// mothers, or an event weighted in another helicity than it was drawn in.
    /// A refused file is removed rather than left beside the error.
    pub(super) fn finish(&self, out: &std::path::Path) -> Result<(), GenerateError> {
        let events: usize = self.terms.iter().map(|(_, n)| n).sum();
        let mut terms = self.terms.clone();
        terms.sort_by_key(|((part, ordering), _)| (*part, *ordering == BeamOrdering::Exchanged));
        let breakdown = terms
            .iter()
            .map(|((part, ordering), n)| {
                let ordering = match ordering {
                    BeamOrdering::Direct => "direct",
                    BeamOrdering::Exchanged => "exchanged",
                };
                format!("part {part} {ordering} {n}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        info!(
            "reweight: card-point |M|^2 checked against the integrand on {events} events \
             ({breakdown}); largest relative deviation {:.1e}; beyond \
             {CARD_POINT_TOLERANCE:.0e}: {}; flavour mismatches: {}; non-finite weights: {}",
            self.largest, self.m2_mismatches, self.flavour_mismatches, self.non_finite
        );
        if self.in_helicity > 0 {
            info!(
                "reweight: {} events weighted in their own helicity; card-point |M|^2 in it \
                 checked against the integrand's, largest relative deviation {:.1e}, beyond \
                 {CARD_POINT_TOLERANCE:.0e}: {}; refused: {}; identical outgoing particles \
                 under different mothers: {}",
                self.in_helicity,
                self.largest_helicity,
                self.helicity_mismatches,
                self.helicity_refused,
                self.ambiguous
            );
        }
        let mut first = self.first.as_ref();
        let why = if self.helicity_refused > 0 {
            format!(
                "{} of {} events cannot be weighted in their own helicity (MadGraph's default \
                 without a `change helicity` line); {SUMMED_REMEDY}",
                self.helicity_refused, self.in_helicity
            )
        } else if self.ambiguous > 0 {
            format!(
                "{} of {} events list two identical outgoing particles under different \
                 mothers, which the per-event-helicity ratio (MadGraph's default without \
                 a `change helicity` line) cannot weight here: MadGraph 3 turns it off for \
                 the rest of its file, and MadGraph 2.9 takes it in the recorded \
                 assignment of the particles alone; \
                 {SUMMED_REMEDY}",
                self.ambiguous, self.in_helicity
            )
        } else if self.flavour_mismatches > 0 {
            first = self.first_flavour_mismatch.as_ref();
            format!(
                "reweighting evaluated {} of {events} events in another subprocess than the \
                 integrand drew them in",
                self.flavour_mismatches
            )
        } else if self.m2_mismatches > 0 {
            format!(
                "the reweighter's card-point |M|^2 differs from the integrand's on {} of \
                 {events} events, by up to {:.1e} relative, in the flavours the events record \
                 (a coupling, leg order, beam ordering or pairing share the two take \
                 differently)",
                self.m2_mismatches, self.largest
            )
        } else if self.helicity_mismatches > 0 {
            format!(
                "reweighting evaluated {} of {} events in another helicity than the integrand \
                 drew them in; {SUMMED_REMEDY}",
                self.helicity_mismatches, self.in_helicity
            )
        } else if self.non_finite > 0 {
            format!(
                "{} of {events} events carry a non-finite reweighting weight",
                self.non_finite
            )
        } else {
            return Ok(());
        };
        let removed = match std::fs::remove_file(out) {
            Ok(()) => "removed it".to_string(),
            Err(e) => format!("could not remove it ({e})"),
        };
        Err(err(format!(
            "{why}, so the weights in {} are wrong and {removed}; first: {}",
            out.display(),
            first.map_or("", String::as_str)
        )))
    }
}

/// `|got - want| / |want|`, with a zero `want` read as the smallest positive
/// normal so that a nonzero `got` against it is a deviation, not a NaN.
fn relative_deviation(got: f64, want: f64) -> f64 {
    (got - want).abs() / want.abs().max(f64::MIN_POSITIVE)
}

/// The PDG code of two outgoing particles of `record` whose mothers differ:
/// MadGraph 3's `get_all_momenta` (`lhe_parser.py` L2710) permutes exactly those.
fn identical_under_different_mothers(record: &LheEvent) -> Option<i32> {
    let outgoing: Vec<_> = record
        .particles
        .iter()
        .filter(|p| p.status == STATUS_OUTGOING)
        .collect();
    outgoing.iter().enumerate().find_map(|(i, a)| {
        outgoing[i + 1..]
            .iter()
            .any(|b| b.pdg == a.pdg && b.mothers != a.mothers)
            .then_some(a.pdg)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, DiagramSet, ParsingOptions};
    use crate::helas::repr::lorentz::LorentzVector;
    use crate::lhef::record::LheParticle;
    use crate::reweight::engine::{ReweightOptions, ReweightPlan, Reweighter};
    use crate::ufo::EvaluatedModel;

    type V = LorentzVector<f64>;

    fn momenta() -> Vec<V> {
        let e = 250.0;
        vec![
            V::new(e, 0.0, 0.0, e),
            V::new(e, 0.0, 0.0, -e),
            V::new(e, e * 0.48, e * 0.36, e * 0.8),
            V::new(e, -e * 0.48, -e * 0.36, -e * 0.8),
        ]
    }

    /// The record of a `2 → n` event in `pdgs`, with no intermediates.
    fn record(pdgs: &[i32], alpha_qcd: f64) -> LheEvent {
        LheEvent {
            process_id: 1,
            weight: 1.0,
            scale: 91.188,
            alpha_qed: 0.0075,
            alpha_qcd,
            particles: pdgs
                .iter()
                .enumerate()
                .map(|(i, &pdg)| LheParticle {
                    pdg,
                    status: if i < 2 {
                        STATUS_INCOMING
                    } else {
                        STATUS_OUTGOING
                    },
                    mothers: if i < 2 { [0, 0] } else { [1, 2] },
                    color: [0, 0],
                    momentum: [1.0, 0.0, 0.0, 1.0],
                    mass: 0.0,
                    lifetime: 0.0,
                    spin: 1.0,
                })
                .collect(),
            trailer: Vec::new(),
            source: None,
        }
    }

    /// The reweighter of `card`'s subprocesses, under one no-op launch, handed to
    /// `f`.
    fn with_reweighter<T>(
        card: &str,
        ratio: HelicityRatio,
        f: impl FnOnce(&mut Reweighter<'_>) -> T,
    ) -> T {
        let model = crate::ufo::sm::sm_model(crate::ufo::sm::SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(card, &ParsingOptions::default()).unwrap();
        let sets = generate_from_proc_card(&parsed, &model).unwrap();
        let sets: Vec<&DiagramSet> = sets.iter().filter(|s| !s.diagrams.is_empty()).collect();
        let launches = vec![Launch {
            id: "nominal".to_string(),
            info: String::new(),
            values: Vec::new(),
        }];
        let options = ReweightOptions {
            helicity: ratio,
            ..ReweightOptions::default()
        };
        let plan = ReweightPlan::new(&sets, &[], &model, &evaluated, launches, options).unwrap();
        f(&mut plan.bind())
    }

    /// The audit's verdict on one event drawn in subprocess `drawn` with its
    /// `|M|²` at `drawn_alpha_s`, and reweighted in `reweighted` at the record's
    /// `alpha_s`.
    fn verdict(
        rw: &mut Reweighter<'_>,
        (drawn, drawn_alpha_s): (usize, f64),
        (reweighted, alpha_s): (usize, f64),
        helicity: &[i32],
    ) -> Result<(), String> {
        let (p, mut out) = (momenta(), Vec::new());
        let truth = rw
            .ratios(
                drawn,
                &p,
                Some(drawn_alpha_s),
                Some(helicity),
                None,
                &mut out,
            )
            .unwrap();
        let record = record(rw.pdgs(drawn), alpha_s);
        let m0 = rw.ratios(
            reweighted,
            &p,
            Some(alpha_s),
            Some(helicity),
            None,
            &mut out,
        );
        let mut audit = ReweightAudit::default();
        audit.check(
            (0, BeamOrdering::Direct),
            m0,
            (truth.m2, truth.helicity_m2.unwrap_or(truth.m2), 1.0),
            rw.pdgs(reweighted),
            &record,
            (&out, rw.launches(), rw.helicity(), false),
        );
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("events.lhe");
        std::fs::write(&file, "<LesHouchesEvents>").unwrap();
        let verdict = audit.finish(&file).map_err(|e| e.to_string());
        assert_eq!(file.exists(), verdict.is_ok(), "{verdict:?}");
        verdict
    }

    /// An event reweighted in another subprocess is refused as that, where the
    /// `|M|²` differs (`d d~` for `u u~`) and where it does not (`c c~`, which
    /// only the flavours tell apart).
    #[test]
    fn another_subprocess_is_refused_by_name() {
        let card = "generate u u~ > e+ e-\nadd process d d~ > e+ e-\nadd process c c~ > e+ e-";
        with_reweighter(card, HelicityRatio::Summed, |rw| {
            let sub = |rw: &Reweighter<'_>, q| (0..3).find(|&s| rw.pdgs(s)[0] == q).unwrap();
            let (u, d, c) = (sub(rw, 2), sub(rw, 1), sub(rw, 4));
            let hel = [1, -1, 1, -1];
            verdict(rw, (u, 0.118), (u, 0.118), &hel).unwrap();
            for wrong in [d, c] {
                let why = verdict(rw, (u, 0.118), (wrong, 0.118), &hel).unwrap_err();
                assert!(
                    why.contains("1 of 1 events in another subprocess")
                        && why.contains("for an event recorded as [2, -2]"),
                    "{why}"
                );
            }
        });
    }

    /// An `|M|²` the integrand took at another coupling than the record's is
    /// refused as an `|M|²` difference, and not as a wrong subprocess or a wrong
    /// helicity, neither of which happened.
    #[test]
    fn another_coupling_is_not_called_another_subprocess() {
        for ratio in [HelicityRatio::Summed, HelicityRatio::Event] {
            with_reweighter("generate g g > u u~", ratio, |rw| {
                let hel = [1, -1, 1, -1];
                verdict(rw, (0, 0.118), (0, 0.118), &hel).unwrap();
                let why = verdict(rw, (0, 0.108), (0, 0.118), &hel).unwrap_err();
                assert!(
                    why.contains("|M|^2 differs from the integrand's on 1 of 1 events")
                        && why.contains("coupling"),
                    "{why}"
                );
                assert!(
                    !why.contains("another subprocess") && !why.contains("another helicity"),
                    "{why}"
                );
            });
        }
    }
}

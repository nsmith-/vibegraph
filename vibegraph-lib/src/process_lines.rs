//! The cross section of each process line of a card.
//!
//! A card's lines (`generate`, `add process`) are integrated together: a phase
//! space holds every line of its multiplicity and outgoing masses, and a
//! flavour group joins subprocesses of several lines where they share a matrix
//! element. The integrands split each point's value over the lines
//! ([`ProtonIntegrand::use_process_lines`],
//! [`FixedBeamIntegrand::use_process_lines`](crate::hadronic::FixedBeamIntegrand::use_process_lines)),
//! so a line's cross section and its error are measured on the run's own points.
//! [`hadronic_totals`] and [`fixed_energy_totals`] read them off a finished
//! integration, and say of a line without one why it has none.

use std::collections::BTreeSet;

use crate::cuts::UnmetMinimum;
use crate::diagrams::{DiagramSet, SupportedCard};
use crate::hadronic::{ChannelIntegration, ShareResult};
use crate::multiplicity::MultiplicitySum;
use crate::proton::{vanishes_at_card, FlavorGroups, ProtonIntegrand};
use crate::ufo::{EvaluatedModel, UFOModel};

/// Which process line of its card each diagram set came from.
///
/// Lines are kept in *slots*: one line each, or the neighbouring lines a record
/// of the sets does not tell apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetLines {
    /// Per slot, its lines (counted from 0 in card order), in increasing order.
    slots: Vec<Vec<usize>>,
    /// Per diagram set, its slot.
    slot_of: Vec<usize>,
    /// Per slot, the process number (`@N`) its lines carry.
    process_ids: Vec<u32>,
}

impl SetLines {
    /// The lines of an enumeration that counted how many sets each produced
    /// ([`LineSets::per_line`](crate::diagrams::LineSets::per_line)).
    pub fn of_enumeration(card: &SupportedCard, per_line: &[usize]) -> Self {
        assert_eq!(card.processes.len(), per_line.len(), "one count per line");
        SetLines {
            slots: (0..per_line.len()).map(|line| vec![line]).collect(),
            slot_of: per_line
                .iter()
                .enumerate()
                .flat_map(|(line, &n)| std::iter::repeat_n(line, n))
                .collect(),
            process_ids: card.processes.iter().map(|p| p.id).collect(),
        }
    }

    /// The lines of recorded sets, which stand line by line in card order and
    /// carry their line's process number and nothing else of it: neighbouring
    /// lines that share a number share a slot.
    ///
    /// Sets whose numbers do not follow the card's all go to one slot of every
    /// line.
    pub fn of_recorded(card: &SupportedCard, sets: &[DiagramSet]) -> Self {
        let id_of = |set: &DiagramSet| set.diagrams.first().map(|d| d.provenance.process);
        let mut slots: Vec<Vec<usize>> = Vec::new();
        let mut process_ids: Vec<u32> = Vec::new();
        for (line, process) in card.processes.iter().enumerate() {
            match (slots.last_mut(), process_ids.last()) {
                (Some(slot), Some(&id)) if id == process.id => slot.push(line),
                _ => {
                    slots.push(vec![line]);
                    process_ids.push(process.id);
                }
            }
        }
        let mut slot = 0;
        let mut slot_of = Vec::with_capacity(sets.len());
        for set in sets {
            if id_of(set).is_some_and(|id| process_ids.get(slot) != Some(&id)) {
                slot += 1;
            }
            let follows = id_of(set).is_none_or(|id| process_ids.get(slot) == Some(&id));
            if !follows {
                return SetLines {
                    slots: vec![(0..card.processes.len()).collect()],
                    slot_of: vec![0; sets.len()],
                    process_ids: process_ids[..1].to_vec(),
                };
            }
            slot_of.push(slot);
        }
        SetLines {
            slots,
            slot_of,
            process_ids,
        }
    }

    /// Per slot, its lines, counted from 0 in card order.
    pub fn slots(&self) -> &[Vec<usize>] {
        &self.slots
    }

    /// Per diagram set, its slot.
    pub fn slot_of(&self) -> &[usize] {
        &self.slot_of
    }

    /// The slot of every member of every group of `part`, a decomposition of
    /// some of the run's `sets`.
    ///
    /// # Errors
    ///
    /// Where a member is not a reordering of any of `sets`.
    fn of_members(
        &self,
        part: &FlavorGroups,
        sets: &[DiagramSet],
        model: &UFOModel,
    ) -> Result<Vec<Vec<usize>>, String> {
        let mut ids = self.process_ids.clone();
        ids.sort_unstable();
        ids.dedup();
        // A member carries its line's process number, which names the slot
        // unless two slots share it; the search through the sets is the slower
        // route, taken only there.
        if ids.len() == self.process_ids.len() {
            let slot = |id: u32| {
                self.process_ids
                    .iter()
                    .position(|&p| p == id)
                    .ok_or_else(|| format!("no process line is numbered @{id}"))
            };
            return part
                .groups()
                .iter()
                .map(|g| g.members().iter().map(|m| slot(m.process)).collect())
                .collect();
        }
        part.groups()
            .iter()
            .map(|g| {
                Ok(g.member_origins(sets, model)?
                    .iter()
                    .map(|origin| self.slot_of[origin.set])
                    .collect())
            })
            .collect()
    }

    /// The slots `part` holds lines of, and have `integ`, built on it, split its
    /// values over them where there are several.
    ///
    /// # Errors
    ///
    /// Where a member of `part` is not a reordering of any of `sets`.
    pub fn split_part(
        &self,
        part: &FlavorGroups,
        integ: &mut ProtonIntegrand<'_>,
        sets: &[DiagramSet],
        model: &UFOModel,
    ) -> Result<PartLines, String> {
        if let [_] = self.slots.as_slice() {
            return Ok(PartLines {
                slots: vec![0],
                groups_of: vec![(0..part.groups().len()).collect()],
            });
        }
        let members = self.of_members(part, sets, model)?;
        let slots = distinct_slots(&members);
        let groups_of = slots
            .iter()
            .map(|s| {
                (0..members.len())
                    .filter(|&g| members[g].contains(s))
                    .collect()
            })
            .collect();
        if slots.len() > 1 {
            let local: Vec<Vec<usize>> = members
                .iter()
                .map(|group| {
                    group
                        .iter()
                        .map(|s| slots.binary_search(s).expect("a slot of the part"))
                        .collect()
                })
                .collect();
            integ.use_process_lines(&local, slots.len());
        }
        Ok(PartLines { slots, groups_of })
    }

    /// The slots `part`, a phase space left out of the sum, holds lines of.
    ///
    /// # Errors
    ///
    /// Where a member of `part` is not a reordering of any of `sets`.
    pub fn slots_of(
        &self,
        part: &FlavorGroups,
        sets: &[DiagramSet],
        model: &UFOModel,
    ) -> Result<Vec<usize>, String> {
        if self.slots.len() == 1 {
            return Ok(vec![0]);
        }
        Ok(distinct_slots(&self.of_members(part, sets, model)?))
    }

    /// Whether every set of `slot` has a matrix element that vanishes at the
    /// card.
    fn vanishes(
        &self,
        slot: usize,
        sets: &[DiagramSet],
        model: &UFOModel,
        evaluated: &EvaluatedModel,
    ) -> bool {
        self.slot_of
            .iter()
            .zip(sets)
            .filter(|(&s, _)| s == slot)
            .all(|(_, set)| vanishes_at_card(set, model, evaluated))
    }
}

/// The slots in `members`, one list per flavour group, increasing and once each.
fn distinct_slots(members: &[Vec<usize>]) -> Vec<usize> {
    let slots: BTreeSet<usize> = members.iter().flatten().copied().collect();
    slots.into_iter().collect()
}

/// The line slots one phase space holds ([`SetLines::split_part`]).
#[derive(Clone, Debug)]
pub struct PartLines {
    /// The run's slots, increasing.
    slots: Vec<usize>,
    /// Per entry of `slots`, the flavour groups with a member of it.
    groups_of: Vec<Vec<usize>>,
}

impl PartLines {
    /// The slots, counted in [`SetLines::slots`], the phase space holds lines of.
    pub fn slots(&self) -> &[usize] {
        &self.slots
    }
}

/// Why a process line has no cross section.
#[derive(Clone, Debug, PartialEq)]
pub enum ZeroCause {
    /// The cuts rejected every point.
    Cuts(CutCause),
    /// Every subprocess of the line passes through a coupling that is zero at
    /// the card.
    VanishingMatrixElement,
    /// Points passed the cuts and none carried weight.
    NoWeight,
}

/// What is known of the cuts that rejected every point of a line.
#[derive(Clone, Debug, PartialEq)]
pub enum CutCause {
    /// A transverse-momentum minimum the final state has too few legs for.
    Minimum(UnmetMinimum),
    /// A transverse-momentum minimum on a single outgoing particle, which has
    /// none.
    OneBody,
    /// No single cut that alone rejects every point was found.
    Unnamed,
}

impl std::fmt::Display for ZeroCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ZeroCause::Cuts(CutCause::Minimum(unmet)) => {
                write!(f, "the cuts reject every point: {unmet}")
            }
            ZeroCause::Cuts(CutCause::OneBody) => write!(
                f,
                "the cuts reject every point: a transverse-momentum minimum on a single \
                 outgoing particle, which has none"
            ),
            ZeroCause::Cuts(CutCause::Unnamed) => write!(f, "the cuts rejected every point"),
            ZeroCause::VanishingMatrixElement => write!(
                f,
                "every subprocess passes through a coupling that is zero at the parameter card"
            ),
            ZeroCause::NoWeight => write!(f, "no point that passed the cuts carried weight"),
        }
    }
}

/// One slot's cross section, in the integrand's natural units.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotTotal {
    /// The slot's lines, counted from 0 in card order.
    pub lines: Vec<usize>,
    pub integral: f64,
    pub std_dev: f64,
    /// Why the cross section is zero, where it is.
    pub zero: Option<ZeroCause>,
}

/// Every line slot's cross section from a completed proton-beam integration:
/// its shares of the phase spaces that hold it ([`PartLines`], one per part of
/// `integ`), summed, with their errors in quadrature.
///
/// `left_out` are the phase spaces the cuts took out of the sum before it was
/// built
/// ([`MultiplicityGroups::left_out`](crate::multiplicity::MultiplicityGroups::left_out)),
/// `per_channel` and `shares` are the integration's, and `passed` says per part
/// and flavour group whether the cuts accepted any point of it
/// ([`MultiplicitySum::groups_passed_cuts`]).
#[allow(clippy::too_many_arguments)]
pub fn hadronic_totals(
    lines: &SetLines,
    parts: &[PartLines],
    groups: &[FlavorGroups],
    left_out: &[FlavorGroups],
    integ: &MultiplicitySum<'_>,
    per_channel: &[ChannelIntegration],
    shares: &[ShareResult],
    passed: &[Vec<bool>],
    (sets, model, evaluated): (&[DiagramSet], &UFOModel, &EvaluatedModel),
) -> Vec<SlotTotal> {
    assert_eq!(parts.len(), integ.parts().len(), "one entry per part");
    let whole = integ.part_results(per_channel);
    (0..lines.slots.len())
        .map(|slot| {
            let (mut integral, mut variance) = (0.0, 0.0);
            // Per flavour group holding a member of the slot and not vanishing
            // at the card: its unmet minimum, and whether a point passed.
            let mut live: Vec<LiveGroup> = Vec::new();
            for (k, part) in parts.iter().enumerate() {
                let Ok(at) = part.slots.binary_search(&slot) else {
                    continue;
                };
                let (i, s) = if part.slots.len() == 1 {
                    (whole[k].integral, whole[k].std_dev)
                } else {
                    let first =
                        integ.share_offset(k) + integ.parts()[k].configuration_share_count();
                    shares
                        .get(first + at)
                        .map_or((0.0, 0.0), |r| (r.integral, r.std_dev))
                };
                integral += i;
                variance += s * s;
                live.extend(live_groups(&groups[k], &passed[k], &part.groups_of[at]));
            }
            let zero = (integral == 0.0).then(|| {
                if lines.vanishes(slot, sets, model, evaluated) {
                    ZeroCause::VanishingMatrixElement
                } else if live.is_empty() {
                    // Left out of the sum when the card was decomposed: with its
                    // decomposition kept for a minimum, without for a single
                    // outgoing particle.
                    left_out
                        .iter()
                        .filter(|part| {
                            lines
                                .slots_of(part, sets, model)
                                .is_ok_and(|held| held.contains(&slot))
                        })
                        .find_map(part_unmet_minimum)
                        .map_or(ZeroCause::Cuts(CutCause::OneBody), |unmet| {
                            ZeroCause::Cuts(CutCause::Minimum(unmet))
                        })
                } else {
                    cause_of(&live)
                }
            });
            SlotTotal {
                lines: lines.slots[slot].clone(),
                integral,
                std_dev: variance.sqrt(),
                zero,
            }
        })
        .collect()
}

/// A flavour group whose matrix element does not vanish at the card: the
/// minimum its final state cannot meet, if any, and whether the cuts accepted
/// any point of it.
type LiveGroup = (Option<UnmetMinimum>, bool);

/// The minimum that no point of `part` can pass, where every flavour group of it
/// that does not vanish at the card has one; the first group's is named.
pub fn part_unmet_minimum(part: &FlavorGroups) -> Option<UnmetMinimum> {
    let mut live = part.groups().iter().filter(|g| !g.vanishes());
    let first = live.next()?.cuts().unmet_minimum()?;
    live.all(|g| g.cuts().unmet_minimum().is_some())
        .then_some(first)
}

/// The [`LiveGroup`]s among the groups `of` numbers.
fn live_groups(groups: &FlavorGroups, passed: &[bool], of: &[usize]) -> Vec<LiveGroup> {
    of.iter()
        .map(|&g| (&groups.groups()[g], passed[g]))
        .filter(|(g, _)| !g.vanishes())
        .map(|(g, passed)| (g.cuts().unmet_minimum(), passed))
        .collect()
}

/// Why `live`, every group of a line or a phase space that does not vanish at
/// the card, gave no cross section.
fn cause_of(live: &[LiveGroup]) -> ZeroCause {
    let unmet: Option<Vec<&UnmetMinimum>> = live.iter().map(|(u, _)| u.as_ref()).collect();
    match unmet.as_deref() {
        Some([]) => ZeroCause::VanishingMatrixElement,
        Some([first, ..]) => ZeroCause::Cuts(CutCause::Minimum((*first).clone())),
        None if live.iter().all(|&(_, passed)| !passed) => ZeroCause::Cuts(CutCause::Unnamed),
        None => ZeroCause::NoWeight,
    }
}

/// Per part of a completed proton-beam integration, why it has no cross
/// section; `None` for a part with one. `passed` is as for
/// [`hadronic_totals`].
pub fn part_causes(
    groups: &[FlavorGroups],
    integ: &MultiplicitySum<'_>,
    per_channel: &[ChannelIntegration],
    passed: &[Vec<bool>],
) -> Vec<Option<ZeroCause>> {
    integ
        .part_results(per_channel)
        .iter()
        .zip(groups.iter().zip(passed))
        .map(|(whole, (groups, passed))| {
            let all: Vec<usize> = (0..groups.groups().len()).collect();
            (whole.integral == 0.0).then(|| cause_of(&live_groups(groups, passed, &all)))
        })
        .collect()
}

/// Every line slot's cross section from a completed fixed-energy integration or
/// decay: `line_shares` are the run's shares past its configurations', one per
/// slot, and `whole` the run's total, which a card of one slot takes.
pub fn fixed_energy_totals(
    lines: &SetLines,
    whole: ShareResult,
    line_shares: &[ShareResult],
    (sets, model, evaluated): (&[DiagramSet], &UFOModel, &EvaluatedModel),
) -> Vec<SlotTotal> {
    (0..lines.slots.len())
        .map(|slot| {
            let total = if lines.slots.len() == 1 {
                whole
            } else {
                line_shares.get(slot).copied().unwrap_or(ShareResult {
                    integral: 0.0,
                    std_dev: 0.0,
                })
            };
            SlotTotal {
                lines: lines.slots[slot].clone(),
                integral: total.integral,
                std_dev: total.std_dev,
                zero: (total.integral == 0.0).then(|| {
                    if lines.vanishes(slot, sets, model, evaluated) {
                        ZeroCause::VanishingMatrixElement
                    } else {
                        ZeroCause::NoWeight
                    }
                }),
            }
        })
        .collect()
}

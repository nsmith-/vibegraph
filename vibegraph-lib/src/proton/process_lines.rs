//! Splitting a proton integrand's value over the process lines of a card.
//!
//! A flavour group joins subprocesses by their matrix element, whichever line
//! each came from, so a group's term can belong to several lines. Its members
//! share `|M|²`, the cuts and the spin-colour average, and differ in their
//! parton luminosity alone, so the part of the term a line carries is its
//! members' share of the group's luminosity.

use super::{ordering_slot, BeamOrdering, FlavorGroup, FlavorRow, ProtonIntegrand, ProtonScratch};

/// Which process line slot every member of every flavour group counts in.
pub(super) struct ProcessLines {
    /// How many slots there are.
    pub(super) count: usize,
    groups: Vec<GroupLines>,
}

/// One flavour group's lines.
enum GroupLines {
    /// Every member is one line's, so the whole term is.
    One(usize),
    /// Each member's slot, in member order.
    Mixed(Vec<usize>),
}

impl ProcessLines {
    fn mixed(&self, gi: usize) -> Option<&[usize]> {
        match &self.groups[gi] {
            GroupLines::One(_) => None,
            GroupLines::Mixed(slots) => Some(slots),
        }
    }
}

/// How one ordering of a group's luminosity enters its term.
#[derive(Clone, Copy)]
pub(super) struct OrderingLuminosity<'f> {
    /// Whether the group's cuts accept the ordering's event.
    pub(super) open: bool,
    /// The pairing weight its event carries.
    pub(super) weight: f64,
    /// Each member's matched reweighting factor, `None` where every one is one.
    pub(super) rewgt: Option<&'f [f64]>,
}

impl<'f> OrderingLuminosity<'f> {
    /// The direct ordering and the exchanged one, `weights` the pairing weights of a
    /// pairing-weighted group.
    pub(super) fn pair(
        open: [bool; 2],
        weights: Option<[f64; 2]>,
        rewgt: [Option<&'f [f64]>; 2],
    ) -> [Self; 2] {
        let weights = weights.unwrap_or([1.0; 2]);
        [0, 1].map(|o| OrderingLuminosity {
            open: open[o],
            weight: weights[o],
            rewgt: rewgt[o],
        })
    }
}

impl<'a> ProtonIntegrand<'a> {
    /// Split every value over process lines as well as over configurations:
    /// `slot_of[g][m]` is the line slot, in `0..count`, of member `m` of
    /// flavour group `g`. [`share_count`](Self::share_count) then ends in
    /// `count` further parts, which sum to the value as the configurations' do.
    ///
    /// # Panics
    ///
    /// Unless `slot_of` holds a slot below `count` for every member of every
    /// group.
    pub fn use_process_lines(&mut self, slot_of: &[Vec<usize>], count: usize) {
        let groups = self.groups.groups();
        assert_eq!(slot_of.len(), groups.len(), "one entry per flavour group");
        let groups = slot_of
            .iter()
            .zip(groups)
            .map(|(slots, g)| {
                assert_eq!(slots.len(), g.members().len(), "one slot per member");
                assert!(slots.iter().all(|&s| s < count), "a slot below {count}");
                if slots.iter().all(|&s| s == slots[0]) {
                    GroupLines::One(slots[0])
                } else {
                    GroupLines::Mixed(slots.clone())
                }
            })
            .collect();
        self.lines = Some(ProcessLines { count, groups });
        self.reset_scratch();
    }

    /// How many process line slots a value is split over: zero unless
    /// [`use_process_lines`](Self::use_process_lines) was called.
    pub(crate) fn line_slot_count(&self) -> usize {
        self.lines.as_ref().map_or(0, |l| l.count)
    }

    /// Per flavour group, whether its cuts accepted any point evaluated since
    /// the integrand kept process lines, in either beam ordering. Every entry
    /// is `false` where it keeps none.
    pub fn groups_passed_cuts(&mut self) -> Vec<bool> {
        let mut filters = vec![false; self.filters.len()];
        for sc in self.scratch.iter_mut() {
            for (any, seen) in filters.iter_mut().zip(sc.filter_seen.get_mut()) {
                *any |= *seen;
            }
        }
        self.group_filter.iter().map(|&f| filters[f]).collect()
    }

    /// Note which cut filters accepted the points whose filter words `words`
    /// holds, one pair per filter, point after point.
    pub(super) fn note_filters(&self, sc: &ProtonScratch<'a>, words: &[[u64; 2]]) {
        if self.lines.is_none() {
            return;
        }
        let mut seen = sc.filter_seen.borrow_mut();
        for point in words.chunks_exact(self.filters.len()) {
            for (seen, w) in seen.iter_mut().zip(point) {
                *seen |= *w != [0, 0];
            }
        }
    }

    /// Whether group `gi`'s members come from several lines, so that its term
    /// needs [`record_line_luminosity`](Self::record_line_luminosity).
    pub(super) fn mixes_lines(&self, gi: usize) -> bool {
        self.lines.as_ref().is_some_and(|l| l.mixed(gi).is_some())
    }

    /// Keep in the scratch the luminosity each line's members bring to group
    /// `gi`'s term, read off the density rows `f` under `orderings` (direct,
    /// then exchanged), for [`count_in_lines`](Self::count_in_lines) to divide
    /// the term by. Nothing where the group is one line's.
    pub(super) fn record_line_luminosity(
        &self,
        sc: &ProtonScratch<'a>,
        gi: usize,
        g: &FlavorGroup,
        f: [&FlavorRow; 2],
        orderings: [OrderingLuminosity<'_>; 2],
    ) {
        let Some(slots) = self.lines.as_ref().and_then(|l| l.mixed(gi)) else {
            return;
        };
        let mut out = sc.line_luminosity.borrow_mut();
        out.fill(0.0);
        for (i, (member, &slot)) in g.members().iter().zip(slots).enumerate() {
            let lumi = g.member_luminosity_rows(i, f[0], f[1]);
            for (ordering, o) in [BeamOrdering::Direct, BeamOrdering::Exchanged]
                .into_iter()
                .zip(orderings)
            {
                if o.open {
                    out[slot] += member.symmetry_factor()
                        * lumi[ordering_slot(ordering)]
                        * o.weight
                        * o.rewgt.map_or(1.0, |r| r[i]);
                }
            }
        }
    }

    /// Count group `gi`'s `term`, already split over its configurations, in the
    /// lines its members come from: whole where they come from one, and in
    /// proportion to `luminosity`, one entry per slot
    /// ([`record_line_luminosity`](Self::record_line_luminosity)), where they
    /// come from several.
    pub(super) fn count_in_lines(
        &self,
        sc: &ProtonScratch<'a>,
        gi: usize,
        term: f64,
        luminosity: &[f64],
    ) {
        let Some(lines) = &self.lines else {
            return;
        };
        if term == 0.0 {
            return;
        }
        match &lines.groups[gi] {
            GroupLines::One(slot) => sc.shares.add_to_line(*slot, term),
            GroupLines::Mixed(_) => {
                let total: f64 = luminosity.iter().sum();
                debug_assert!(total != 0.0, "a term without luminosity");
                for (slot, l) in luminosity.iter().enumerate() {
                    sc.shares.add_to_line(slot, term * (l / total));
                }
            }
        }
    }
}

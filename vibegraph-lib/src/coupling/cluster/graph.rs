//! The merge graph: which sets of external legs a process's integration
//! channels allow the clustering to combine, and what flows through the line
//! they combine into.
//!
//! MadGraph's clustering is graph-guided. A pair of lines may merge only if some
//! surviving channel contains a propagator whose subtree is exactly that pair's
//! set of external legs, and the propagator's PDG code — not the pair's — is
//! what the scale walk then asks `isqcd`/`isjet` about. `cluster.f`'s `filmap`
//! builds that lookup once per process directory from the channel forests
//! (`configs.inc`), and this module is its counterpart: [`ChannelSet`] is the
//! forests, [`MergeTable`] is the lookup.
//!
//! Three properties of the lookup are load-bearing and easy to get wrong.
//!
//! * **Both a leg set and its complement are registered.** A propagator can be
//!   found from either side of the tree, so a t-channel line between beam 1 and
//!   leg 3 is reachable as `{1,3}` and as its complement. `cluster.f:262`.
//! * **The table is a function of the integration channel**, not of the process:
//!   `cluster.f:360` drops every channel whose QCD coupling order differs from
//!   the one being integrated, so a mixed QED/QCD process has one table per
//!   coupling order.
//! * **Only the last merge of a channel that reaches the beams** takes its PDG
//!   from beam 2's own line (`cluster.f:271-272`); every other line takes it from
//!   the channel's s-channel or t-channel propagator code.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::helas::repr::Real;

/// One internal line of a channel's forest, as `configs.inc` writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ForestLine {
    /// The line's own index, negative, as the daughters of other lines name it.
    pub index: i32,
    /// `iforest(1:2, k, config)`: positive is an external leg number, negative
    /// another line of the same forest.
    pub daughters: [i32; 2],
    /// `tprid`: the magnitude of the PDG code on a spacelike line, `0` on a
    /// timelike one.
    pub tprid: i64,
    /// `sprop(iproc, k, config)`: the signed PDG code on a timelike line, per
    /// subprocess of the group, `0` on a spacelike one.
    pub sprop: Vec<i64>,
    pub mass: f64,
    pub width: f64,
    /// `gForceBW = 1` (`decayBW.inc`): a decay chain forces the line on shell,
    /// which exempts it from `cut_bw`'s narrow-width condition and gives it
    /// priority over a same-flavour line nested in it.
    pub forced: bool,
}

/// One integration channel's forest, plus the coupling order that decides which
/// other channels share a merge table with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigForest {
    /// `nqcd(config)`: the channel's QCD coupling order.
    pub nqcd: i64,
    pub lines: Vec<ForestLine>,
}

impl ConfigForest {
    fn line(&self, index: i32) -> Option<&ForestLine> {
        self.lines.iter().find(|l| l.index == index)
    }

    /// The set of external legs below `index`, as a bit per leg.
    ///
    /// Returns `None` for a forest whose daughters do not resolve, which is a
    /// malformed table rather than a physical statement.
    pub fn mask(&self, index: i32) -> Option<u32> {
        let mut mask = 0u32;
        let line = self.line(index)?;
        for daughter in line.daughters {
            if daughter > 0 {
                mask |= 1 << (daughter - 1);
            } else {
                mask |= self.mask(daughter)?;
            }
        }
        Some(mask)
    }

    /// The line no other line has as a daughter — the one the bottom-up walk
    /// merges last.
    fn root(&self) -> Option<&ForestLine> {
        self.lines.iter().find(|line| {
            !self
                .lines
                .iter()
                .any(|other| other.daughters.contains(&line.index))
        })
    }
}

/// The merge lookup for one subprocess of one process directory.
///
/// The three maps are the table as `filmap` builds it. The clustering reads
/// dense views of them that [`reindex`](Self::reindex) derives: a PDG code per
/// `(channel, leg set)`, and per leg set a bitset of the channels that allow it
/// and of those on which it carries a width. A bitset holds channels in
/// ascending order, so reading one back gives the ascending list `findmt`'s
/// intersections require.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MergeTable {
    /// `id_cl`: leg set → the channels that contain a line with that leg set,
    /// ascending. `findmt` intersects these lists, which requires the order.
    pub id_cl: BTreeMap<u32, Vec<usize>>,
    /// `ipdgcl`: (leg set, channel) → the PDG code on the line.
    pub(crate) ipdgcl: BTreeMap<(u32, usize), i64>,
    /// `resmap`: (leg set, channel) pairs whose line carries a width, so an
    /// on-shell Breit-Wigner can constrain the clustering to them.
    pub(crate) resmap: BTreeSet<(u32, usize)>,
    dense: DenseTable,
}

/// The dense views of a [`MergeTable`]'s maps, indexed by leg set.
#[derive(Clone, Debug, Default, PartialEq)]
struct DenseTable {
    /// `2^nexternal`: one entry per leg set.
    n_masks: usize,
    /// 64-bit words per channel bitset.
    words: usize,
    /// `pdg[graph * n_masks + mask]`, `0` where `ipdgcl` has no entry.
    pdg: Vec<i64>,
    /// `allow[mask * words ..][..words]`: the channels `id_cl` lists for `mask`.
    allow: Vec<u64>,
    /// `res[mask * words ..][..words]`: the channels `resmap` pairs with `mask`.
    res: Vec<u64>,
}

/// A set of channels, one bit per channel number.
pub(crate) type GraphBits = [u64];

fn set_bit(bits: &mut GraphBits, graph: usize) {
    bits[graph / 64] |= 1 << (graph % 64);
}

fn has_bit(bits: &GraphBits, graph: usize) -> bool {
    bits.get(graph / 64)
        .is_some_and(|w| w >> (graph % 64) & 1 == 1)
}

fn count_bits(bits: &GraphBits) -> usize {
    bits.iter().map(|w| w.count_ones() as usize).sum()
}

/// The channels of `bits`, ascending.
pub(crate) fn graphs_of(bits: &GraphBits) -> Vec<usize> {
    let mut out = Vec::with_capacity(count_bits(bits));
    for (w, &word) in bits.iter().enumerate() {
        let mut word = word;
        while word != 0 {
            out.push(w * 64 + word.trailing_zeros() as usize);
            word &= word - 1;
        }
    }
    out
}

impl MergeTable {
    /// Derive the dense views from the maps, for leg sets of `n_external` legs.
    /// [`ChannelSet::merge_tables`] calls it; a table edited through its maps
    /// afterwards must call it again.
    pub(crate) fn reindex(&mut self, n_external: usize) {
        let n_masks = 1usize << n_external;
        let max_graph = self
            .id_cl
            .values()
            .flatten()
            .copied()
            .chain(self.ipdgcl.keys().map(|&(_, graph)| graph))
            .chain(self.resmap.iter().map(|&(_, graph)| graph))
            .max()
            .unwrap_or(0);
        let words = max_graph / 64 + 1;
        let mut dense = DenseTable {
            n_masks,
            words,
            pdg: vec![0; (max_graph + 1) * n_masks],
            allow: vec![0; n_masks * words],
            res: vec![0; n_masks * words],
        };
        for (&(mask, graph), &code) in &self.ipdgcl {
            dense.pdg[graph * n_masks + mask as usize] = code;
        }
        for (&mask, graphs) in &self.id_cl {
            let row = &mut dense.allow[mask as usize * words..][..words];
            for &graph in graphs {
                set_bit(row, graph);
            }
        }
        for &(mask, graph) in &self.resmap {
            set_bit(&mut dense.res[mask as usize * words..][..words], graph);
        }
        self.dense = dense;
    }

    /// Words in a channel bitset of this table.
    pub(crate) fn graph_words(&self) -> usize {
        self.dense.words
    }

    /// The PDG code on `graph`'s line with leg set `mask`, `0` where it has none.
    pub(crate) fn pdg(&self, mask: u32, graph: usize) -> i64 {
        let n_masks = self.dense.n_masks;
        if (mask as usize) < n_masks {
            if let Some(&code) = self.dense.pdg.get(graph * n_masks + mask as usize) {
                return code;
            }
        }
        0
    }

    /// Every leg set's PDG code on `graph`, indexed by leg set, when `graph`
    /// has a row.
    pub(crate) fn pdg_row(&self, graph: usize) -> Option<&[i64]> {
        let n_masks = self.dense.n_masks;
        self.dense.pdg.get(graph * n_masks..(graph + 1) * n_masks)
    }

    fn allow(&self, mask: u32) -> &GraphBits {
        let words = self.dense.words;
        &self.dense.allow[mask as usize * words..][..words]
    }

    /// The filter `findmt` applies on its first call of a clustering, as a
    /// bitset over channels: the integration channel alone when `chcluster` is
    /// set, every channel otherwise, and of those only the ones carrying every
    /// tagged resonance.
    pub(crate) fn seed_filter(
        &self,
        chcluster: bool,
        this_config: usize,
        tagged: &[u32],
        out: &mut Vec<u64>,
    ) {
        let words = self.dense.words;
        out.clear();
        if chcluster {
            out.resize(words, 0);
            if this_config / 64 < words {
                set_bit(out, this_config);
            }
        } else {
            out.resize(words, u64::MAX);
        }
        for &res in tagged {
            let row = &self.dense.res[res as usize * words..][..words];
            for (o, &r) in out.iter_mut().zip(row) {
                *o &= r;
            }
        }
    }

    /// How many channels allow `mask` within `within`: the seed count under a
    /// [`seed_filter`](Self::seed_filter), or the narrowed count under the
    /// running set. Without `exact` it is only `0` or `1`, whether any does.
    pub(crate) fn count_within(&self, mask: u32, within: &GraphBits, exact: bool) -> usize {
        let mut pairs = self.allow(mask).iter().zip(within);
        if exact {
            pairs.map(|(&a, &w)| (a & w).count_ones() as usize).sum()
        } else {
            usize::from(pairs.any(|(&a, &w)| a & w != 0))
        }
    }

    /// Restrict `running` to the channels that allow `mask`; returns whether any
    /// remain. `findmt`'s intersection, in place.
    pub(crate) fn narrow_in_place(&self, mask: u32, running: &mut GraphBits) -> bool {
        let mut any = 0;
        for (r, &a) in running.iter_mut().zip(self.allow(mask)) {
            *r &= a;
            any |= *r;
        }
        any != 0
    }

    /// Whether `graph` is in `bits`.
    pub(crate) fn holds(bits: &GraphBits, graph: usize) -> bool {
        has_bit(bits, graph)
    }
}

/// Every integration channel of one process directory, with the external
/// flavours of each subprocess in the group.
#[derive(Clone, Debug)]
pub struct ChannelSet {
    pub n_external: usize,
    pub n_incoming: usize,
    /// `configs[c - 1]` is channel `c`, numbered as `mapconfig` numbers them.
    pub configs: Vec<ConfigForest>,
    /// `external_pdg[iproc][leg - 1]`: `leshouche.inc`'s `idup`.
    pub external_pdg: Vec<Vec<i64>>,
    /// `confsub[iproc][config - 1]`: whether that subprocess contributes to that
    /// channel. A subprocess that does not gets no entries for it.
    pub contributes: Vec<Vec<bool>>,
}

impl ChannelSet {
    pub(crate) fn n_proc(&self) -> usize {
        self.external_pdg.len()
    }

    /// The full leg set, `2^nexternal - 1`.
    pub(crate) fn full_mask(&self) -> u32 {
        (1u32 << self.n_external) - 1
    }

    /// `get_channel_cut` (`genps.f:1817`): MadEvent's per-configuration
    /// enhancement weight where the run card's `SDE_strategy` makes it a product
    /// of inverse propagator denominators rather than the squared amplitude.
    ///
    /// `momenta` are the external four-momenta in process order, incoming first,
    /// each with positive energy — the array MadGraph's matrix element is called
    /// with. `s_tot` is the collider invariant (`common/to_stot/`), which enters
    /// only as the `s_tot·1e-10` offset keeping a spacelike denominator away from
    /// zero. `out` takes one weight per channel.
    ///
    /// The walk covers the forest's first `nexternal - 3` lines — its genuine
    /// propagators, the ones `props.inc` gives a mass and a width — and so skips
    /// the closing line a channel with a spacelike chain carries. Each line's
    /// momentum is the sum of its daughters', an incoming external entering with a
    /// minus sign, and the line contributes `1/(t - m²)²` where it is spacelike and
    /// `1/((t - m²)² + m²Γ²)` where it is timelike.
    ///
    /// # Panics
    ///
    /// If `out` is not one entry per channel.
    pub(crate) fn channel_cuts<F: Real>(&self, momenta: &[[F; 4]], s_tot: f64, out: &mut [F]) {
        assert_eq!(
            out.len(),
            self.configs.len(),
            "the channel-cut weights must cover the integration channels"
        );
        let n_lines = self.n_external.saturating_sub(3);
        let mut ptemp: Vec<[F; 4]> = Vec::with_capacity(n_lines);
        for (weight, forest) in out.iter_mut().zip(&self.configs) {
            ptemp.clear();
            *weight = F::one();
            for line in forest.lines.iter().take(n_lines) {
                let mut p = [F::zero(); 4];
                for daughter in line.daughters {
                    match usize::try_from(daughter) {
                        Ok(leg) if leg > 0 => {
                            let sign = F::splat(if leg <= self.n_incoming { -1.0 } else { 1.0 });
                            for (a, &b) in p.iter_mut().zip(&momenta[leg - 1]) {
                                *a = *a + sign * b;
                            }
                        }
                        _ => {
                            for (a, &b) in p.iter_mut().zip(&ptemp[(-daughter) as usize - 1]) {
                                *a = *a + b;
                            }
                        }
                    }
                }
                let t = p[0] * p[0] - p[1] * p[1] - p[2] * p[2] - p[3] * p[3];
                let mass2 = F::splat(line.mass * line.mass);
                // `tprid` is the forest's, so the choice of arm is the same for
                // every point.
                *weight = *weight
                    / if line.tprid != 0 {
                        let regulated = t - mass2 + F::splat(s_tot * 1e-10);
                        regulated * regulated
                    } else {
                        let gap = t - mass2;
                        gap * gap + F::splat((line.mass * line.width).powi(2))
                    };
                ptemp.push(p);
            }
        }
    }

    /// `filmap`: the merge table of each subprocess, for the channel being
    /// integrated.
    ///
    /// `this_config` enters only by naming the QCD coupling order that selects
    /// which channels contribute, so channels of one order share a table set —
    /// which is what [`MergeTablesByOrder`] hoists out of the per-event path.
    /// Every other channel-dependent step is a property of the forest being
    /// walked, including the last line taking beam 2's flavour where that
    /// forest names no propagator there.
    pub fn merge_tables(&self, this_config: usize) -> Vec<MergeTable> {
        let mut tables = vec![MergeTable::default(); self.n_proc()];
        let order = self.configs[this_config - 1].nqcd;
        for (index, forest) in self.configs.iter().enumerate() {
            let graph = index + 1;
            if forest.nqcd != order {
                continue;
            }
            // `iproc` names a subprocess, not a position in `tables` alone: the
            // body reads `self.external_pdg` at the same index, so replacing the
            // index with an iterator over `tables` would keep the index anyway.
            #[allow(clippy::needless_range_loop)]
            for iproc in 0..self.n_proc() {
                for leg in 1..=self.n_external {
                    tables[iproc]
                        .ipdgcl
                        .insert((1 << (leg - 1), graph), self.external_pdg[iproc][leg - 1]);
                }
            }
            let root = forest.root().map(|line| line.index);
            let last_level = forest.lines.len() == self.n_external - 2;
            for line in &forest.lines {
                let Some(mask) = forest.mask(line.index) else {
                    continue;
                };
                let complement = self.full_mask() - mask;
                // `iproc` names a subprocess: the body selects that subprocess's
                // row of `self.contributes` and its entry in `line.sprop` by the
                // same index, so an iterator over `tables` would not remove it.
                #[allow(clippy::needless_range_loop)]
                for iproc in 0..self.n_proc() {
                    if !self.contributes[iproc][index] {
                        continue;
                    }
                    let sprop = line.sprop.get(iproc).copied().unwrap_or(0);
                    let pdg = if sprop != 0 {
                        sprop
                    } else if line.tprid != 0 {
                        line.tprid
                    } else if last_level && root == Some(line.index) {
                        self.external_pdg[iproc][1]
                    } else {
                        0
                    };
                    for id in [mask, complement] {
                        // A single external leg keeps its own flavour. The
                        // complement of a line that reaches every leg but one is
                        // that one leg, and the reference's live table shows the
                        // leg's flavour there rather than the line's code.
                        if !id.is_power_of_two() {
                            tables[iproc].ipdgcl.insert((id, graph), pdg);
                        }
                        let entry = tables[iproc].id_cl.entry(id).or_default();
                        if !entry.contains(&graph) {
                            entry.push(graph);
                        }
                        if line.width > 0.0 {
                            tables[iproc].resmap.insert((id, graph));
                        }
                    }
                }
            }
        }
        for table in &mut tables {
            table.reindex(self.n_external);
        }
        tables
    }
}

/// The merge tables of every coupling order a channel set carries, built once.
///
/// [`ChannelSet::merge_tables`] reads the integration channel only to pick the
/// coupling order that decides which channels enter the lookup, so every channel
/// of one order shares one set of tables. The clustering asks for them on each
/// event, which is what makes building them there worth hoisting.
#[derive(Clone, Debug)]
pub(crate) struct MergeTablesByOrder {
    /// One table set per distinct coupling order, in first-appearance order.
    tables: Vec<Vec<MergeTable>>,
    /// `order_of[config - 1]`: the entry of `tables` that channel reads.
    order_of: Vec<usize>,
}

impl MergeTablesByOrder {
    pub(crate) fn build(set: &ChannelSet) -> Self {
        let mut orders: Vec<i64> = Vec::new();
        let mut first_config: Vec<usize> = Vec::new();
        let mut order_of = Vec::with_capacity(set.configs.len());
        for (index, forest) in set.configs.iter().enumerate() {
            let slot = match orders.iter().position(|&o| o == forest.nqcd) {
                Some(slot) => slot,
                None => {
                    orders.push(forest.nqcd);
                    first_config.push(index + 1);
                    orders.len() - 1
                }
            };
            order_of.push(slot);
        }
        let tables = first_config
            .iter()
            .map(|&config| set.merge_tables(config))
            .collect();
        MergeTablesByOrder { tables, order_of }
    }

    /// The tables `this_config` clusters against, numbered as `mapconfig`
    /// numbers channels.
    pub(crate) fn of(&self, this_config: usize) -> &[MergeTable] {
        &self.tables[self.order_of[this_config - 1]]
    }
}

/// PDG code → colour representation, the question `isqcd`, `isjet` and
/// `is_octet` are all asked through.
///
/// MadGraph generates this from the model as a flat table and reports colour `0`
/// for a code the model does not carry, which makes an unassigned line neither
/// coloured nor an octet; the same convention is kept here so an unassigned line
/// behaves the same way.
///
/// Codes up to [`DENSE_PDG`] in magnitude, every SM code among them, are read
/// from an array; larger ones from a map.
#[derive(Clone, Debug, Default)]
pub struct ColorTable {
    /// `dense[pdg + DENSE_PDG]` for `|pdg| <= DENSE_PDG`.
    dense: Vec<i32>,
    sparse: HashMap<i64, i32>,
    maxjetflavor: i64,
}

/// The largest PDG magnitude [`ColorTable`] keeps in its array.
const DENSE_PDG: i64 = 100;

impl ColorTable {
    pub fn new(colors: impl IntoIterator<Item = (i64, i32)>, maxjetflavor: i64) -> Self {
        let mut dense = vec![0; 2 * DENSE_PDG as usize + 1];
        let mut sparse = HashMap::new();
        for (pdg, color) in colors {
            if pdg.abs() <= DENSE_PDG {
                dense[(pdg + DENSE_PDG) as usize] = color;
            } else {
                sparse.insert(pdg, color);
            }
        }
        ColorTable {
            dense,
            sparse,
            maxjetflavor,
        }
    }

    pub(crate) fn color(&self, pdg: i64) -> i32 {
        if pdg.abs() <= DENSE_PDG {
            if let Some(&color) = self.dense.get((pdg + DENSE_PDG) as usize) {
                return color;
            }
            return 0;
        }
        self.sparse.get(&pdg).copied().unwrap_or(0)
    }

    /// `isqcd`: carries colour.
    pub fn is_qcd(&self, pdg: i64) -> bool {
        self.color(pdg).abs() > 1
    }

    /// `is_octet`: an adjoint line.
    pub(crate) fn is_octet(&self, pdg: i64) -> bool {
        self.color(pdg).abs() == 8
    }

    /// `isjet`: a gluon, or a quark light enough for the run card's
    /// `maxjetflavor`. Note that this asks nothing about colour, so a code the
    /// table does not carry is a jet if its magnitude is small enough.
    pub(crate) fn is_jet(&self, pdg: i64) -> bool {
        let magnitude = pdg.abs();
        magnitude <= self.maxjetflavor || magnitude == 21
    }

    pub(crate) fn maxjetflavor(&self) -> i64 {
        self.maxjetflavor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(index: i32, d1: i32, d2: i32, tprid: i64, sprop: i64, width: f64) -> ForestLine {
        ForestLine {
            index,
            daughters: [d1, d2],
            tprid,
            sprop: vec![sprop],
            mass: 0.0,
            width,
            forced: false,
        }
    }

    /// `u ū → u ū` at `QCD = 2`: one timelike gluon channel and one spacelike
    /// one, which is the smallest table with both kinds of line in it.
    fn uux_to_uux() -> ChannelSet {
        ChannelSet {
            n_external: 4,
            n_incoming: 2,
            configs: vec![
                ConfigForest {
                    nqcd: 2,
                    lines: vec![line(-1, 4, 3, 0, 21, 0.0)],
                },
                ConfigForest {
                    nqcd: 2,
                    lines: vec![line(-1, 1, 3, 21, 0, 0.0), line(-2, -1, 4, 2, 0, 0.0)],
                },
            ],
            external_pdg: vec![vec![2, -2, 2, -2]],
            contributes: vec![vec![true, true]],
        }
    }

    #[test]
    fn a_leg_set_and_its_complement_are_both_registered() {
        let tables = uux_to_uux().merge_tables(1);
        let id_cl = &tables[0].id_cl;
        // {3,4} from the timelike channel, and {1,2} reached from the other side.
        assert_eq!(id_cl[&0b1100], vec![1]);
        assert_eq!(id_cl[&0b0011], vec![1]);
        // {1,3} from the spacelike channel, and {2,4}.
        assert_eq!(id_cl[&0b0101], vec![2]);
        assert_eq!(id_cl[&0b1010], vec![2]);
        // The spacelike channel's last line closes on beam 2, so the whole event
        // minus beam 2 is a leg set and beam 2 alone is its complement.
        assert_eq!(id_cl[&0b1101], vec![2]);
        assert_eq!(id_cl[&0b0010], vec![2]);
        assert_eq!(id_cl.len(), 6);
    }

    /// The propagator's code, not the pair's: the leg set `{3,4}` is a quark and
    /// an antiquark, and the line joining them is a gluon.
    #[test]
    fn a_line_carries_its_propagator_code() {
        let tables = uux_to_uux().merge_tables(1);
        assert_eq!(tables[0].ipdgcl[&(0b1100, 1)], 21);
        assert_eq!(tables[0].ipdgcl[&(0b0011, 1)], 21);
        assert_eq!(tables[0].ipdgcl[&(0b0101, 2)], 21);
    }

    /// A single external leg keeps its own flavour, even where it is the
    /// complement of a channel's outermost spacelike line and so is registered
    /// again with that line's code. Beam 2 here is the `ū`, not the `u` the
    /// spacelike channel's last line carries.
    #[test]
    fn a_single_leg_keeps_its_flavour() {
        let tables = uux_to_uux().merge_tables(1);
        assert_eq!(tables[0].ipdgcl[&(0b0010, 2)], -2);
        assert_eq!(tables[0].ipdgcl[&(0b0001, 2)], 2);
        // The leg set is still registered; only the code on it is the leg's.
        assert_eq!(tables[0].id_cl[&0b0010], vec![2]);
    }

    /// A channel of a different coupling order is not in the table at all, which
    /// is what makes the merge graph a property of the channel being integrated.
    #[test]
    fn the_coupling_order_of_the_integrated_channel_selects_the_table() {
        let mut set = uux_to_uux();
        set.configs.push(ConfigForest {
            nqcd: 0,
            lines: vec![line(-1, 4, 3, 0, 23, 2.44)],
        });
        set.contributes[0].push(true);
        let qcd = set.merge_tables(1);
        assert_eq!(qcd[0].id_cl[&0b1100], vec![1]);
        let qed = set.merge_tables(3);
        assert_eq!(qed[0].id_cl[&0b1100], vec![3]);
        assert!(!qed[0].id_cl.contains_key(&0b0101));
        // A line with a width is what an on-shell resonance can be required to
        // pass through.
        assert!(qed[0].resmap.contains(&(0b1100, 3)));
        assert!(qcd[0].resmap.is_empty());
    }

    /// Hoisting the tables out of the per-event path keys them on the coupling
    /// order and nothing else, so a set carrying two orders must still hand each
    /// channel the table `merge_tables` would have built for it — and the two
    /// orders' tables must differ, or the keying would be untested.
    #[test]
    fn hoisted_tables_are_keyed_on_the_coupling_order() {
        let mut set = uux_to_uux();
        set.configs.push(ConfigForest {
            nqcd: 0,
            lines: vec![line(-1, 4, 3, 0, 23, 2.44)],
        });
        set.contributes[0].push(true);
        let hoisted = MergeTablesByOrder::build(&set);
        for config in 1..=set.configs.len() {
            assert_eq!(
                hoisted.of(config),
                set.merge_tables(config).as_slice(),
                "channel {config}"
            );
        }
        assert_ne!(hoisted.of(1), hoisted.of(3));
    }

    /// Every channel's weight on a four-lane pack whose lanes all differ, against
    /// each lane's `f64` weights, bit for bit. The channels of `u ū → e⁺ e⁻ g`
    /// cover a massive timelike line with a width, a massless spacelike chain,
    /// and a line built from an earlier one.
    #[test]
    fn channel_cuts_lanes_match_scalar() {
        use crate::helas::eval::LaneField;

        let massive = |mut l: ForestLine| {
            l.mass = 91.188;
            l
        };
        let set = ChannelSet {
            n_external: 5,
            n_incoming: 2,
            configs: vec![
                ConfigForest {
                    nqcd: 1,
                    lines: vec![
                        massive(line(-1, 3, 4, 0, 23, 2.4414)),
                        line(-2, -1, 5, 0, 2, 0.0),
                    ],
                },
                ConfigForest {
                    nqcd: 1,
                    lines: vec![
                        line(-1, 1, 5, 2, 0, 0.0),
                        massive(line(-2, -1, 3, 0, 23, 2.4414)),
                    ],
                },
                ConfigForest {
                    nqcd: 1,
                    lines: vec![line(-1, 2, 5, -2, 0, 0.0), line(-2, 3, 4, 0, 22, 0.0)],
                },
            ],
            external_pdg: vec![vec![2, -2, -11, 11, 21]],
            contributes: vec![vec![true, true, true]],
        };
        let points: [[[f64; 4]; 5]; 4] = [
            [
                [250.0, 0.0, 0.0, 250.0],
                [250.0, 0.0, 0.0, -250.0],
                [120.0, 30.0, -50.0, 100.0],
                [200.0, -10.0, 80.0, -160.0],
                [180.0, -20.0, -30.0, 60.0],
            ],
            [
                [60.0, 0.0, 0.0, 60.0],
                [60.0, 0.0, 0.0, -60.0],
                [45.6, 0.0, 0.0, 45.6],
                [45.6, 0.0, 0.0, -45.6],
                [28.8, 0.0, 28.8, 0.0],
            ],
            [
                [700.0, 0.0, 0.0, 700.0],
                [90.0, 0.0, 0.0, -90.0],
                [300.0, 120.0, 40.0, 250.0],
                [350.0, -100.0, -60.0, 320.0],
                [140.0, -20.0, 20.0, 40.0],
            ],
            [
                [1000.0, 0.0, 0.0, 1000.0],
                [1000.0, 0.0, 0.0, -1000.0],
                [990.0, 10.0, 0.0, 989.0],
                [995.0, -9.0, 1.0, -994.0],
                [15.0, -1.0, -1.0, 5.0],
            ],
        ];
        let s_tot = 1.69e8;
        let lanes: Vec<[LaneField<4>; 4]> = (0..5)
            .map(|leg| {
                std::array::from_fn(|c| {
                    LaneField::from_array(std::array::from_fn(|k| points[k][leg][c]))
                })
            })
            .collect();
        let mut got = vec![LaneField::<4>::splat(0.0); set.configs.len()];
        set.channel_cuts(&lanes, s_tot, &mut got);
        for (k, point) in points.iter().enumerate() {
            let mut want = vec![0.0; set.configs.len()];
            set.channel_cuts(point, s_tot, &mut want);
            for (channel, (g, w)) in got.iter().zip(&want).enumerate() {
                assert_eq!(
                    g.to_array()[k].to_bits(),
                    w.to_bits(),
                    "channel {channel}, lane {k}"
                );
            }
        }
    }

    /// The channel bitsets against the lists they stand for, on a table wide
    /// enough that channels fall in every half of a word and in three words:
    /// leg set `a` allows the channels divisible by 2, `b` those divisible by 3,
    /// and the channels divisible by 5 carry a width on `a`.
    #[test]
    fn channel_bitsets_read_as_the_lists_they_hold() {
        let (a, b) = (0b0011u32, 0b0101u32);
        let graphs = 1..=150usize;
        let mut table = MergeTable::default();
        table
            .id_cl
            .insert(a, graphs.clone().filter(|g| g % 2 == 0).collect());
        table
            .id_cl
            .insert(b, graphs.clone().filter(|g| g % 3 == 0).collect());
        for g in graphs.clone().filter(|g| g % 5 == 0) {
            table.resmap.insert((a, g));
        }
        table.reindex(4);
        assert_eq!(table.graph_words(), 3);
        let list = |bits: &GraphBits| graphs_of(bits);
        let expect = |f: &dyn Fn(usize) -> bool| -> Vec<usize> {
            graphs.clone().filter(|&g| f(g)).collect()
        };

        let mut seed = Vec::new();
        table.seed_filter(false, 0, &[], &mut seed);
        assert_eq!(table.count_within(a, &seed, true), 75);
        assert_eq!(table.count_within(b, &seed, true), 50);
        table.seed_filter(false, 0, &[a], &mut seed);
        assert_eq!(list(&seed), expect(&|g| g % 5 == 0));
        table.seed_filter(true, 90, &[a], &mut seed);
        assert_eq!(list(&seed), vec![90]);
        table.seed_filter(true, 91, &[a], &mut seed);
        assert!(list(&seed).is_empty());
        assert_eq!(table.count_within(a, &seed, false), 0);

        let mut running = vec![u64::MAX; table.graph_words()];
        assert!(table.narrow_in_place(a, &mut running));
        assert!(table.narrow_in_place(b, &mut running));
        assert_eq!(list(&running), expect(&|g| g % 6 == 0));
        assert_eq!(table.count_within(b, &running, true), 25);
        assert_eq!(table.count_within(b, &running, false), 1);
        for g in 0..200 {
            assert_eq!(
                MergeTable::holds(&running, g),
                g <= 150 && g > 0 && g % 6 == 0,
                "{g}"
            );
        }
        assert!(!table.narrow_in_place(0b1001, &mut running));
        assert!(list(&running).is_empty());
    }
}

#[cfg(test)]
mod single_leg_entries {
    use super::*;
    use crate::coupling::cluster::configs::derive_channels;
    use crate::coupling::cluster::kt::{Channel, ClusterSettings};
    use crate::coupling::cluster::setclscales::{setclscales, JetMemo, ScaleSettings};
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::ufo::particles::ParticleId;
    use crate::ufo::sm::{sm_model, SMRestrict};
    use crate::ufo::EvaluatedModel;

    struct Derived {
        set: ChannelSet,
        colors: ColorTable,
        beam2: i64,
    }

    fn derived(spec: &str) -> Derived {
        let model = sm_model(SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(model.clone());
        let parsed = parse_proc_card(&format!("generate {spec}"), &ParsingOptions::default())
            .expect("proc card parses");
        let sets = generate_from_proc_card(&parsed, model.as_ref()).expect("enumerate");
        let set = sets
            .iter()
            .find(|s| !s.diagrams.is_empty())
            .expect("a non-empty subprocess");
        let externals: Vec<ParticleId> = set
            .particles_in
            .iter()
            .chain(set.particles_out.iter())
            .map(|name| model.particle_id(name).expect("external in model"))
            .collect();
        Derived {
            beam2: model.particle(externals[1]).pdg_code,
            set: derive_channels(
                &set.diagrams,
                &externals,
                set.particles_in.len(),
                model.as_ref(),
                &evaluated,
            )
            .expect("channel forests")
            .set,
            colors: ColorTable::new(
                model
                    .particles
                    .values()
                    .map(|p| (p.pdg_code, p.color))
                    .collect::<Vec<(i64, i32)>>(),
                4,
            ),
        }
    }

    /// The clustering keeps its per-leg-set arrays between events and does not
    /// clear the ones it writes before reading. That claim is checked here: each
    /// event is clustered on fresh scratch and again on scratch poisoned with
    /// NaN and with every on-shell flag set, alternating a four-leg and a
    /// five-leg process so the arrays also change size, and the two clusterings,
    /// candidates and boosts included, must be the same. So must a third, run
    /// after a clustering that carried every leg set's on-shell flag in.
    ///
    /// The same events pin the core's claim: the list of surviving channels
    /// collapses to the integration channel exactly when that channel is in it.
    #[test]
    fn a_reused_scratch_clusters_as_a_fresh_one() {
        use crate::coupling::cluster::kt::{cluster, poison_scratch};
        use crate::phasespace::rambo::rambo_massless;
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        let settings = ClusterSettings::default();
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let processes: Vec<(Derived, Vec<MergeTable>)> =
            ["u u~ > g g g", "u g > u g", "u u~ > e+ e- g"]
                .into_iter()
                .map(|spec| {
                    let d = derived(spec);
                    let tables = d.set.merge_tables(1);
                    (d, tables)
                })
                .collect();
        let sqrt_s = 1000.0;
        let mut clustered = 0;
        let mut claimed_from_many = 0;
        for event in 0..200 {
            let (d, tables) = &processes[event % processes.len()];
            let n_out = d.set.n_external - 2;
            let every_leg_set: Vec<u32> = (1..1u32 << d.set.n_external).collect();
            let mut p = vec![
                [sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0],
                [sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0],
            ];
            p.extend(
                rambo_massless(sqrt_s, n_out, &mut rng)
                    .iter()
                    .map(|v| [v.e(), v.px(), v.py(), v.pz()]),
            );
            for this_config in 1..=d.set.configs.len() {
                let channel = Channel {
                    set: &d.set,
                    table: &tables[0],
                    colors: &d.colors,
                    this_config,
                    iproc: 1,
                };
                for chcluster in [false, true] {
                    let run = |carried: &[u32]| {
                        cluster(&channel, &settings, &p, chcluster, carried, true)
                    };
                    let result = run(&[]);
                    let fresh = format!("{result:?}");
                    poison_scratch();
                    let reused = format!("{:?}", run(&[]));
                    assert_eq!(fresh, reused, "event {event}, channel {this_config}");
                    // Flags a replay carries in are cleared for the next event
                    // like the ones the event set itself.
                    let _ = run(&every_leg_set);
                    let after_carried = format!("{:?}", run(&[]));
                    assert_eq!(fresh, after_carried, "event {event}, channel {this_config}");
                    let Ok(clustering) = result else { continue };
                    clustered += 1;
                    // The core claims the integration channel whenever it
                    // survived the merges, and otherwise keeps every survivor.
                    let before = &clustering.graphs_before_claim;
                    if before.contains(&this_config) {
                        assert_eq!(clustering.graphs, vec![this_config]);
                        claimed_from_many += usize::from(before.len() > 1);
                    } else {
                        assert_eq!(&clustering.graphs, before);
                    }
                }
            }
        }
        assert!(clustered > 100, "only {clustered} clusterings succeeded");
        assert!(
            claimed_from_many > 0,
            "no clustering claimed its channel from a list of several"
        );
    }

    /// A final-state pair's measure is reused from an earlier merge step only
    /// while its two lines have not moved, so clustering with the reuse on and
    /// off must agree in every candidate and every scale, on events whose
    /// initial-state merges boost the remaining lines as well as on those whose
    /// merges leave them in place. The reference clusters on a fresh thread,
    /// so its scratch and walk tables start empty; the reusing run starts from
    /// poisoned ones, so the scales also show that the walk reads only what it
    /// wrote.
    #[test]
    fn reused_measures_cluster_as_fresh_ones_across_boosts() {
        use crate::coupling::cluster::kt::{
            cluster, measures_reused, poison_scratch, set_measure_reuse,
        };
        use crate::coupling::cluster::setclscales::poison_walk_tables;
        use crate::phasespace::rambo::rambo_massless;
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        let settings = ClusterSettings::default();
        let mut rng = ChaCha8Rng::seed_from_u64(11);
        let processes: Vec<(Derived, Vec<MergeTable>)> =
            ["u u~ > g g g", "u u~ > u u~ g g", "u u~ > e+ e- g"]
                .into_iter()
                .map(|spec| {
                    let d = derived(spec);
                    let tables = d.set.merge_tables(1);
                    (d, tables)
                })
                .collect();
        let sqrt_s = 1000.0;
        let reused_before = measures_reused();
        let mut boosted = 0;
        for event in 0..150 {
            let (d, tables) = &processes[event % processes.len()];
            let mut p = vec![
                [sqrt_s / 2.0, 0.0, 0.0, sqrt_s / 2.0],
                [sqrt_s / 2.0, 0.0, 0.0, -sqrt_s / 2.0],
            ];
            p.extend(
                rambo_massless(sqrt_s, d.set.n_external - 2, &mut rng)
                    .iter()
                    .map(|v| [v.e(), v.px(), v.py(), v.pz()]),
            );
            for this_config in 1..=d.set.configs.len() {
                let channel = Channel {
                    set: &d.set,
                    table: &tables[0],
                    colors: &d.colors,
                    this_config,
                    iproc: 1,
                };
                for chcluster in [false, true] {
                    // The reference runs on a thread of its own, whose scratch
                    // and walk tables start empty, with the reuse off.
                    let run = |reuse: bool| {
                        set_measure_reuse(reuse);
                        if reuse {
                            poison_scratch();
                        }
                        let clustering = cluster(&channel, &settings, &p, chcluster, &[], true);
                        if reuse {
                            poison_walk_tables();
                        }
                        let scales = setclscales(
                            &channel,
                            &settings,
                            &ScaleSettings::default(),
                            &p,
                            &mut JetMemo::default(),
                            chcluster,
                            &[],
                            (0.0, [0.0; 2]),
                            true,
                        );
                        (clustering, format!("{scales:?}"))
                    };
                    let (fresh, fresh_scales) =
                        std::thread::scope(|s| s.spawn(|| run(false)).join().expect("reference"));
                    let (reused, reused_scales) = run(true);
                    assert_eq!(
                        format!("{fresh:?}"),
                        format!("{reused:?}"),
                        "event {event}, channel {this_config}"
                    );
                    assert_eq!(
                        fresh_scales, reused_scales,
                        "event {event}, channel {this_config}"
                    );
                    if let Ok(c) = &fresh {
                        boosted += usize::from(c.boosts.iter().any(|b| b.fired));
                    }
                }
            }
        }
        set_measure_reuse(true);
        assert!(boosted > 50, "only {boosted} clusterings boosted");
        assert!(
            measures_reused() - reused_before > 1000,
            "only {} measures reused",
            measures_reused() - reused_before
        );
    }

    /// Why keeping a single external leg's own flavour costs nothing.
    ///
    /// `filgrp` registers each line under its leg set *and* its complement
    /// (`cluster.f:262`), writing the same PDG to both, and MadGraph's live
    /// `ipdgcl` gives a single-leg mask the subprocess flavour instead. Reading
    /// the Fortran, those two look like different tables; they are not, and this
    /// is the reason.
    ///
    /// A line's complement is a single external leg exactly when the line has
    /// `nexternal - 1` legs below it, and only one line ever does: the vertex
    /// that closes a channel on the beams, whose complement is beam 2 alone. An
    /// s-channel-only channel does not even write that vertex, so it has no
    /// single-leg complement at all. And `configs.inc` gives the closing line
    /// `tprid = abs(leg 2's own id)` (`export_v4.py:2262`, where the vertex's
    /// last leg *is* beam 2) — so the code the complement rule would write is the
    /// leg's own code, up to sign.
    ///
    /// Everything the clustering asks a line's code — `isqcd`, `isjet`,
    /// `is_octet` — is a question about `abs(pdg)`, so the two readings are the
    /// same table wherever they are read. [`a_single_leg_keeps_its_flavour`]
    /// pins the signed form, which is what `ipartupdate`'s flavour propagation
    /// then mutates and what the instrumented dump's per-event `LINE` records
    /// compare against.
    #[test]
    fn only_the_closing_line_can_write_a_single_leg_entry() {
        for spec in [
            "u u~ > u u~",
            "g g > g g",
            "b b~ > b b~",
            "u d~ > u d~",
            "e+ e- > mu+ mu-",
        ] {
            let d = derived(spec);
            let n = d.set.n_external;
            for (index, forest) in d.set.configs.iter().enumerate() {
                for line in &forest.lines {
                    let mask = forest.mask(line.index).expect("a line that resolves");
                    let complement = d.set.full_mask() - mask;
                    if !complement.is_power_of_two() {
                        continue;
                    }
                    // The only single-leg complement is beam 2's, and it belongs
                    // to the line that closes the channel on the beams.
                    assert_eq!(complement, 1 << 1, "{spec}: channel {}", index + 1);
                    assert_eq!(mask.count_ones() as usize, n - 1);
                    assert_eq!(line.tprid, d.beam2.abs(), "{spec}: the closing line's code");
                    assert_eq!(line.sprop[0], 0);
                }
            }
        }
    }

    /// The consequence, measured rather than argued: overwriting beam 2's entry
    /// with the closing line's code moves no scale.
    ///
    /// `b b̄ → b b̄` at `maxjetflavor = 4` is where the two readings would be
    /// furthest apart if they could be — the exchanged gluon is a jet and the
    /// beams are not — and the scale is identical to the bit. If it were not,
    /// the choice this module makes would need an oracle it does not have.
    #[test]
    fn overwriting_a_single_leg_entry_moves_no_scale() {
        let d = derived("b b~ > b b~");
        assert!(!d.colors.is_jet(-5), "the comparison needs a non-jet beam");
        assert!(d.colors.is_jet(21));
        let spacelike = d
            .set
            .configs
            .iter()
            .position(|c| c.lines.iter().any(|l| l.tprid == 21))
            .expect("a t-channel gluon channel")
            + 1;
        let behaviour = d.set.merge_tables(spacelike);
        let mut reading = behaviour.clone();
        let beam2 = 1u32 << 1;
        for graph in reading[0].id_cl[&beam2].clone() {
            reading[0].ipdgcl.insert((beam2, graph), 21);
        }
        reading[0].reindex(d.set.n_external);
        assert_ne!(
            behaviour[0].ipdgcl[&(beam2, spacelike)],
            reading[0].ipdgcl[&(beam2, spacelike)]
        );

        let p = [
            [3000.0, 0.0, 0.0, 3000.0],
            [2000.0, 0.0, 0.0, -2000.0],
            [2400.0, 900.0, 0.0, 2225.398840_f64],
            [2600.0, -900.0, 0.0, -1225.398840_f64],
        ];
        let scale_of = |table: &MergeTable| {
            let channel = Channel {
                set: &d.set,
                table,
                colors: &d.colors,
                this_config: spacelike,
                iproc: 1,
            };
            setclscales(
                &channel,
                &ClusterSettings::default(),
                &ScaleSettings::default(),
                &p,
                &mut JetMemo::default(),
                false,
                &[],
                (0.0, [0.0; 2]),
                false,
            )
            .map(|s| (s.mu_r, s.q2fact, s.jcode, s.mur_branch, s.muf_branch))
        };
        assert_eq!(
            scale_of(&behaviour[0]).expect("a scale"),
            scale_of(&reading[0]).expect("a scale")
        );
    }
}

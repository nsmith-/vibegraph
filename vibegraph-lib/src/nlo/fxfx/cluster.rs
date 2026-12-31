//! The clustering of an event to a `2 → 1` core (`cluster.f`, `cluster` and the
//! routines it calls).
//!
//! A pair of lines may merge when some topology of the process has a propagator
//! above exactly the pair's external legs. The allowed pair with the smallest
//! scale merges, the topologies without that propagator drop out, and the walk
//! repeats until one final-state line is left. Three properties set it apart
//! from [the matrix-element clustering at leading
//! order](crate::coupling::cluster::kt):
//!
//! * it goes one merge further, to `2 → 1`;
//! * the scale of a final-state pair depends on which of the three lines at the
//!   vertex are massless, a colour singlet inside the event counting as massive;
//! * the scales are revised after the walk, once the lines have flavours: the
//!   merges stay in the order of the unrevised measures.
//!
//! Momenta are `[E, px, py, pz]`, the two beams first and with positive energy.
//! Measures are taken in the partonic centre-of-mass frame, to which the walk
//! boosts along the beam axis: the preference of an outgoing line for the beam
//! it follows reads the sign of `pz`, which another frame could change.
//!
//! Only hadron beams are covered; `dj_clus` and `DJB_clus` have a second form
//! for lepton beams.

use std::collections::HashMap;

use thiserror::Error;

use crate::coupling::cluster::graph::{
    graphs_of, ChannelSet, ColorTable, ConfigForest, MergeTable,
};
use crate::coupling::cluster::kt::{
    boost, constr, dj_hadronic, fortran_sign, rotate, Rotation, BOOST_FLOOR, TIE_BREAK,
};
use crate::ufo::EvaluatedModel;

/// Why an event or a process cannot be clustered.
#[derive(Clone, Debug, Error, PartialEq)]
pub enum FxfxError {
    #[error(
        "the clustering needs two beams and at least two outgoing legs, got {n_in} -> {n_out}"
    )]
    Legs { n_in: usize, n_out: usize },
    #[error("topology {index} is not a tree of three-point vertices over the external legs")]
    Topology { index: usize },
    #[error("the process has no topology")]
    NoTopology,
    #[error("particle {pdg} is not one the clustering can classify")]
    Species { pdg: i64 },
    #[error("got {got} momenta for {want} external legs")]
    Momenta { got: usize, want: usize },
    #[error("a momentum is not finite")]
    NonFinite,
    #[error("integration channel {channel} is not one of the {n} topologies")]
    Channel { channel: usize, n: usize },
    #[error("no topology carries every resonance the event puts on shell")]
    NoResonantTopology,
    #[error("no pair of lines has a finite measure and a topology that merges it")]
    NoAdmissiblePair,
    #[error("the line above legs {legs:#b} is of several kinds, so its measure is undefined")]
    AmbiguousLine { legs: u32 },
    #[error("a vertex takes away a line of particle {pdg}, which the event does not have")]
    LineBookkeeping { pdg: i64 },
}

/// What the clustering asks about a particle: colour, mass and spin.
#[derive(Clone, Debug)]
pub struct Species {
    colors: ColorTable,
    /// PDG code → (mass, UFO spin code `2s + 1`).
    properties: HashMap<i64, (f64, i32)>,
}

impl Species {
    /// The particles of `evaluated`, with `maxjetflavor` the largest quark
    /// flavour that counts as a light parton.
    pub fn new(evaluated: &EvaluatedModel, maxjetflavor: i64) -> Self {
        let model = evaluated.model();
        let mut colors = Vec::with_capacity(model.particles.len());
        let mut properties = HashMap::with_capacity(model.particles.len());
        for (name, particle) in &model.particles {
            let Some(id) = model.particle_id(name) else {
                continue;
            };
            colors.push((particle.pdg_code, particle.color));
            properties.insert(
                particle.pdg_code,
                (evaluated.mass(id).abs(), particle.spin.abs()),
            );
        }
        Species {
            colors: ColorTable::new(colors, maxjetflavor),
            properties,
        }
    }

    pub(super) fn color(&self, pdg: i64) -> i32 {
        self.colors.color(pdg).abs()
    }

    pub(super) fn is_coloured(&self, pdg: i64) -> bool {
        self.colors.is_qcd(pdg)
    }

    pub(super) fn mass(&self, pdg: i64) -> f64 {
        self.properties.get(&pdg).map_or(0.0, |p| p.0)
    }

    pub(super) fn spin(&self, pdg: i64) -> i32 {
        self.properties.get(&pdg).map_or(0, |p| p.1)
    }

    pub(super) fn maxjetflavor(&self) -> i64 {
        self.colors.maxjetflavor()
    }

    /// `set_particle_type`: the kind of a line, one bit each. A colour singlet
    /// is massive unless it is a massless external leg.
    fn kind(&self, pdg: i64, external: bool) -> Result<u8, FxfxError> {
        let massless = self.mass(pdg) == 0.0;
        match (self.color(pdg), massless) {
            (8, true) => Ok(MASSLESS_OCTET),
            (3, true) => Ok(MASSLESS_TRIPLET),
            (3, false) => Ok(MASSIVE_TRIPLET),
            (1, true) if external => Ok(MASSLESS_SINGLET),
            (1, _) => Ok(MASSIVE_SINGLET),
            _ => Err(FxfxError::Species { pdg }),
        }
    }
}

const MASSLESS_OCTET: u8 = 1;
const MASSLESS_TRIPLET: u8 = 1 << 1;
const MASSIVE_TRIPLET: u8 = 1 << 2;
const MASSLESS_SINGLET: u8 = 1 << 3;
const MASSIVE_SINGLET: u8 = 1 << 4;

/// The relative difference below which two scales are the same number. It lies
/// above the round-off of a transverse mass and far below [`TIE_BREAK`].
pub(super) const ROUND_OFF: f64 = 1e-9;

/// Bits of the two beams in a set of external legs.
pub(super) const BEAMS: u32 = 0b11;

/// One line of one topology: the external legs on its far side, and the PDG
/// codes `[mother, daughter 1, daughter 2]` of the vertex that makes it. For a
/// line that holds a beam, daughter 1 is the incoming side.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TopologyLine {
    legs: u32,
    pdg: [i64; 3],
}

/// The topologies of one process, in the form the clustering reads.
#[derive(Clone, Debug)]
pub struct Topologies {
    n_external: usize,
    external_pdg: Vec<i64>,
    species: Species,
    bwcutoff: f64,
    forests: Vec<ConfigForest>,
    /// Per topology the `2 (n − 3)` lines of `cluster_list` and `cluster_pdg`:
    /// the propagators as the forest writes them, then their complements.
    lines: Vec<Vec<TopologyLine>>,
    /// Which topologies have a line above a set of legs, numbered from 1.
    table: MergeTable,
    /// The kinds a line above a set of legs has over all topologies.
    kinds: Vec<u8>,
}

impl Topologies {
    /// Tabulate the topologies of a process (`iforest_to_list`), from the
    /// channel forests [`derive_channels`] makes of its diagrams.
    ///
    /// `bwcutoff` is the run card's: a resonance within that many widths of its
    /// pole has to be in the history. The flavours are those of the set's first
    /// subprocess.
    ///
    /// Every topology takes part, whatever its coupling orders, and the vertex
    /// that closes a chain of spacelike lines on beam 2 is not a line: the walk
    /// stops at `2 → 1`, one merge before it.
    ///
    /// [`derive_channels`]: crate::coupling::cluster::configs::derive_channels
    pub fn new(set: &ChannelSet, species: Species, bwcutoff: f64) -> Result<Self, FxfxError> {
        let n = set.n_external;
        if set.n_incoming != 2 || n < 4 {
            return Err(FxfxError::Legs {
                n_in: set.n_incoming,
                n_out: n.saturating_sub(set.n_incoming),
            });
        }
        if set.configs.is_empty() {
            return Err(FxfxError::NoTopology);
        }
        let external_pdg = set
            .external_pdg
            .first()
            .filter(|pdg| pdg.len() == n)
            .ok_or(FxfxError::NoTopology)?
            .clone();
        for &pdg in &external_pdg {
            species.kind(pdg, true)?;
        }
        let mut lines = Vec::with_capacity(set.configs.len());
        let mut table = MergeTable::default();
        let mut kinds = vec![0u8; 1 << n];
        for (index, forest) in set.configs.iter().enumerate() {
            let of_forest = topology_lines(forest, &external_pdg, n, index)?;
            for line in &of_forest {
                for pdg in line.pdg {
                    species.kind(pdg, false)?;
                }
                kinds[line.legs as usize] |= species.kind(line.pdg[0], false)?;
                let topologies = table.id_cl.entry(line.legs).or_default();
                if topologies.last() != Some(&(index + 1)) {
                    topologies.push(index + 1);
                }
            }
            lines.push(of_forest);
        }
        table.reindex(n);
        Ok(Topologies {
            n_external: n,
            external_pdg,
            species,
            bwcutoff,
            forests: set.configs.clone(),
            lines,
            table,
            kinds,
        })
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn external_pdg(&self) -> &[i64] {
        &self.external_pdg
    }

    pub(super) fn species(&self) -> &Species {
        &self.species
    }

    /// Cluster an event to `2 → 1` (`cluster`).
    ///
    /// `channel` is the integration channel that made the event, as an index
    /// into the topologies, and it has two effects in MadGraph: only the
    /// resonances of its own topology can be required in the history, and its
    /// topology labels the result where it is still allowed at the end. With
    /// `None` the clustering is a function of the event alone: the first
    /// topology that has a resonance on shell says which are required, and the
    /// first one still allowed labels the result. Where neither the channel nor
    /// a single topology is left MadGraph picks by a counter it keeps between
    /// calls; here it is the first.
    pub fn cluster(
        &self,
        momenta: &[[f64; 4]],
        channel: Option<usize>,
    ) -> Result<Clustering, FxfxError> {
        if momenta.len() != self.n_external {
            return Err(FxfxError::Momenta {
                got: momenta.len(),
                want: self.n_external,
            });
        }
        if momenta.iter().flatten().any(|x| !x.is_finite()) {
            return Err(FxfxError::NonFinite);
        }
        if let Some(channel) = channel.filter(|&c| c >= self.len()) {
            return Err(FxfxError::Channel {
                channel,
                n: self.len(),
            });
        }
        let p = to_partonic_frame(momenta);
        let resonances = match channel {
            Some(channel) => self.on_shell_resonances(channel, &p),
            None => (0..self.len())
                .map(|t| self.on_shell_resonances(t, &p))
                .find(|r| !r.is_empty())
                .unwrap_or_default(),
        };
        let mut valid = self.topologies_with(&resonances)?;

        let mut lines: Vec<Line> = p
            .iter()
            .zip(&self.external_pdg)
            .enumerate()
            .map(|(i, (&p, &pdg))| {
                Ok(Line {
                    p,
                    mass: self.species.mass(pdg),
                    legs: 1 << i,
                    kind: self.species.kind(pdg, true)?,
                })
            })
            .collect::<Result<_, FxfxError>>()?;
        let n_merges = self.n_external - 3;
        let mut steps = Vec::with_capacity(n_merges);
        let mut spectator_mt = 0.0;
        let mut tied = false;
        for _ in 0..n_merges {
            let pick = self.pick_pair(&lines, &valid, &resonances)?;
            tied |= pick.tied;
            self.table.narrow_in_place(pick.legs, &mut valid);
            if lines.len() == 4 && pick.legs & BEAMS != 0 {
                spectator_mt = transverse_mass(&lines[5 - pick.outer].p);
            }
            let momenta = merge(&mut lines, &pick, self.kinds[pick.legs as usize]);
            steps.push(Step {
                legs: pick.legs,
                measure: pick.scale,
                momenta,
            });
        }
        let last_is_final = steps.last().is_some_and(|s| s.legs & BEAMS == 0);
        let walk = Walk {
            steps,
            core_scale: if last_is_final {
                transverse_mass(&lines[2].p)
            } else {
                spectator_mt
            },
            core_momenta: [lines[2].p, lines[0].p, lines[1].p],
            tied,
        };
        let remaining: Vec<usize> = graphs_of(&valid).into_iter().map(|g| g - 1).collect();
        let topology = match channel {
            Some(channel) if remaining.contains(&channel) => channel,
            _ => remaining[0],
        };
        Ok(self.label(walk, topology, remaining, resonances))
    }

    /// The same merges read off another topology that allows them, for asking
    /// whether the choice among [`Clustering::remaining`] matters.
    pub fn relabel(&self, clustering: &Clustering, topology: usize) -> Option<Clustering> {
        clustering.remaining.contains(&topology).then(|| {
            self.label(
                clustering.walk.clone(),
                topology,
                clustering.remaining.clone(),
                clustering.resonances.clone(),
            )
        })
    }

    /// `IsBreitWigner`: the timelike propagators of a topology that the event
    /// puts within `bwcutoff` widths of the pole, as (legs, PDG code).
    ///
    /// Of a resonance and a daughter line of the same particle only one is
    /// kept: never the resonance if the daughter is an external leg, otherwise
    /// the one closer to the pole.
    fn on_shell_resonances(&self, topology: usize, p: &[[f64; 4]]) -> Vec<(u32, i64)> {
        struct Propagator {
            legs: u32,
            p: [f64; 4],
            pdg: i64,
            distance: f64,
            on_shell: bool,
        }
        let mut seen: Vec<Propagator> = Vec::new();
        for line in self.forests[topology]
            .lines
            .iter()
            .take(self.n_external - 3)
        {
            if line.daughters.iter().any(|&d| d == 1 || d == 2) {
                break;
            }
            let (mut legs, mut total) = (0u32, [0.0; 4]);
            let mut identical_leg = false;
            let mut identical_line = None;
            let pdg = line.sprop[0];
            for &d in &line.daughters {
                let q = if d > 0 {
                    let leg = d as usize - 1;
                    legs |= 1 << leg;
                    if self.external_pdg[leg] == pdg {
                        identical_leg = true;
                        identical_line = None;
                    }
                    p[leg]
                } else {
                    let inner = &seen[(-d) as usize - 1];
                    legs |= inner.legs;
                    if inner.pdg == pdg {
                        identical_leg = false;
                        identical_line = Some((-d) as usize - 1);
                    }
                    inner.p
                };
                total = add(&total, &q);
            }
            let distance = (dot(&total, &total).sqrt() - line.mass).abs();
            let mut on_shell = line.width > 0.0 && distance < self.bwcutoff * line.width;
            if on_shell {
                if identical_leg {
                    on_shell = false;
                } else if let Some(inner) = identical_line {
                    if distance > seen[inner].distance {
                        on_shell = false;
                    } else {
                        seen[inner].on_shell = false;
                    }
                }
            }
            seen.push(Propagator {
                legs,
                p: total,
                pdg,
                distance,
                on_shell,
            });
        }
        seen.iter()
            .filter(|s| s.on_shell)
            .map(|s| (s.legs, s.pdg))
            .collect()
    }

    /// `remove_confs_BW`: the topologies that have every required resonance.
    fn topologies_with(&self, resonances: &[(u32, i64)]) -> Result<Vec<u64>, FxfxError> {
        let mut valid = vec![0u64; self.table.graph_words()];
        for (index, lines) in self.lines.iter().enumerate() {
            let propagators = &lines[..self.n_external - 3];
            if resonances.iter().all(|&(legs, pdg)| {
                propagators
                    .iter()
                    .any(|l| l.legs == legs && l.pdg[0] == pdg)
            }) {
                let graph = index + 1;
                valid[graph / 64] |= 1 << (graph % 64);
            }
        }
        if valid.iter().all(|&w| w == 0) {
            return Err(FxfxError::NoResonantTopology);
        }
        Ok(valid)
    }

    /// `cluster_one_step`: the allowed pair with the smallest scale. Pairs are
    /// visited by outer line, then inner line.
    ///
    /// MadGraph takes the first smallest, with a strict comparison. That leaves
    /// one kind of tie to round-off: two massless lines left in a `2 → 2`
    /// process are back to back, so merging one with the beam it follows and the
    /// other with the other beam have equal scales, and name the same
    /// propagator from its two ends. Scales within [`ROUND_OFF`] of each other
    /// are therefore a tie here, and it goes to the pair of fewer external legs,
    /// which is the end where the splitting can be a start vertex, then to the
    /// first. The clustering says that there was one.
    fn pick_pair(
        &self,
        lines: &[Line],
        valid: &[u64],
        resonances: &[(u32, i64)],
    ) -> Result<Pick, FxfxError> {
        let mut best: Option<Pick> = None;
        let mut resonant = false;
        for outer in 2..lines.len() {
            for inner in 0..outer {
                let (a, b) = (&lines[outer], &lines[inner]);
                let legs = a.legs | b.legs;
                if self.table.count_within(legs, valid, false) == 0 {
                    continue;
                }
                let scale = if inner < 2 {
                    beam_scale(a, b)
                } else {
                    resonant = resonances.iter().any(|&(r, _)| r == legs);
                    if resonant {
                        pair_mass(a, b)
                    } else {
                        self.pair_scale(a, b, legs)?
                    }
                };
                if !scale.is_finite() {
                    continue;
                }
                let (smaller, tied) = match &best {
                    None => (true, false),
                    Some(best) => {
                        let tied = (scale - best.scale).abs() <= ROUND_OFF * best.scale;
                        let smaller = if tied {
                            legs.count_ones() < best.legs.count_ones()
                        } else {
                            scale < best.scale
                        };
                        (smaller, tied)
                    }
                };
                if smaller {
                    best = Some(Pick {
                        outer,
                        inner,
                        legs,
                        scale,
                        resonant: false,
                        tied,
                    });
                } else if let Some(best) = &mut best {
                    best.tied |= tied;
                }
            }
        }
        // The flag that gives the merged line its pair mass is the one of the
        // last final-state pair measured, not of the pair that won.
        best.map(|pick| Pick { resonant, ..pick })
            .ok_or(FxfxError::NoAdmissiblePair)
    }

    /// `cluster_scale` with `get_clustering_type`: the scale of a final-state
    /// pair that is no required resonance, by which lines at the vertex are
    /// massless.
    fn pair_scale(&self, a: &Line, b: &Line, legs: u32) -> Result<f64, FxfxError> {
        let massless = |kind: u8, legs: u32| {
            if kind.count_ones() != 1 {
                return Err(FxfxError::AmbiguousLine { legs });
            }
            Ok(kind & (MASSLESS_OCTET | MASSLESS_TRIPLET | MASSLESS_SINGLET) != 0)
        };
        let mother = massless(self.kinds[legs as usize], legs)?;
        let pair = [massless(a.kind, a.legs)?, massless(b.kind, b.legs)?];
        Ok(match (mother, pair) {
            (true, [false, true]) => half_projected_mass(b, a),
            (true, [true, false]) => half_projected_mass(a, b),
            (false, [true, true]) => pair_mass(a, b),
            _ => self.pair_kt2(a, b).sqrt(),
        })
    }

    /// `dj_clus`: the squared kT distance of two final-state lines, with
    /// `D = 1`. Of a light line and a heavy one it is the light one's squared
    /// transverse mass, inflated by [`TIE_BREAK`].
    fn pair_kt2(&self, a: &Line, b: &Line) -> f64 {
        let flavours = self.species.maxjetflavor();
        let heavy = |m: f64| (m >= 3.0 && flavours > 4) || (m >= 1.0 && flavours > 3);
        if a.mass < 1.0 && heavy(b.mass) {
            return transverse_mass2(&a.p) * TIE_BREAK;
        }
        if b.mass < 1.0 && heavy(a.mass) {
            return transverse_mass2(&b.p) * TIE_BREAK;
        }
        let row = |l: &Line| [l.p[0], l.p[1], l.p[2], l.p[3], l.mass * l.mass];
        if [a, b].iter().any(|l| l.p[1] == 0.0 && l.p[2] == 0.0) {
            return 0.0;
        }
        let kt2 = dj_hadronic(1.0, &row(a), &row(b));
        if kt2 < 0.0 || kt2.is_nan() {
            0.0
        } else {
            kt2
        }
    }

    /// Give a finished walk the flavours of one topology
    /// (`link_clustering_to_iforest`, `set_cluster_pdg_2_1_process`) and revise
    /// its scales.
    fn label(
        &self,
        walk: Walk,
        topology: usize,
        remaining: Vec<usize>,
        resonances: Vec<(u32, i64)>,
    ) -> Clustering {
        let lines = &self.lines[topology];
        let mut core_pdg = [0, self.external_pdg[0], self.external_pdg[1]];
        let mut merges: Vec<Vertex> = Vec::with_capacity(walk.steps.len());
        for step in &walk.steps {
            let k = lines
                .iter()
                .position(|l| l.legs == step.legs)
                .expect("a remaining topology has every merge of the walk");
            let pdg = lines[k].pdg;
            for beam in 0..2 {
                if step.legs & (1 << beam) != 0 {
                    core_pdg[beam + 1] = pdg[0];
                }
            }
            // What the last merge leaves over is the final-state line at the
            // other end of its propagator, or the merged line itself.
            core_pdg[0] = if step.legs & BEAMS != 0 {
                lines[(k + walk.steps.len()) % lines.len()].pdg[2]
            } else {
                pdg[0]
            };
            merges.push(Vertex {
                legs: step.legs,
                scale: step.measure,
                measure: step.measure,
                pdg,
            });
        }
        let core = Vertex {
            legs: (1 << self.n_external) - 1,
            scale: walk.core_scale,
            measure: walk.core_scale,
            pdg: core_pdg,
        };
        let mut clustering = Clustering {
            merges,
            core,
            topology,
            remaining,
            resonances,
            walk,
        };
        self.revise_scales(&mut clustering);
        clustering
    }

    /// `update_cluster_scales`: a vertex that a colour line passes through while
    /// emitting a colour singlet takes `√|2 p_a·p_b|`, and a `2 → 2` core that
    /// is `s`-channel QCD the geometric mean of its two transverse masses.
    ///
    /// The two momenta are picked by the position of the coloured lines in the
    /// vertex's flavours, `[mother, daughter 1, daughter 2]`. For a merge with a
    /// beam the flavours name the incoming line first and the momenta the
    /// outgoing one, so where a beam quark emits a colour singlet of momentum
    /// `V` the product is `p_mother·V`, not `p_mother·p_beam`: the scale is
    /// `√|t + V²|`, not `√(V² − t)`. MadGraph's routine does the same.
    fn revise_scales(&self, clustering: &mut Clustering) {
        let Clustering {
            merges, core, walk, ..
        } = clustering;
        let revise = |vertex: &mut Vertex, momenta: &[[f64; 4]; 3]| {
            if vertex.coloured_lines(&self.species) != 2 {
                return;
            }
            let mut product = [None, None];
            let mut slots = product.iter_mut();
            for (pdg, p) in vertex.pdg.iter().zip(momenta) {
                if self.species.is_coloured(*pdg) {
                    if let Some(slot) = slots.next() {
                        *slot = Some(p);
                    }
                }
            }
            if let [Some(a), Some(b)] = product {
                vertex.scale = (2.0 * dot(a, b).abs()).sqrt();
            }
        };
        revise(core, &walk.core_momenta);
        for (vertex, step) in merges.iter_mut().zip(&walk.steps) {
            revise(vertex, &step.momenta);
        }
        if let (Some(last), Some(step)) = (merges.last_mut(), walk.steps.last()) {
            if !last.takes_beam()
                && last.coloured_lines(&self.species) == 3
                && core.coloured_lines(&self.species) == 3
            {
                let mean = (transverse_mass2(&step.momenta[1])
                    * transverse_mass2(&step.momenta[2]))
                .powf(0.25);
                last.scale = mean;
                core.scale = mean;
            }
        }
    }
}

/// One vertex of the history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// The external legs merged so far on the mother's side, one bit per leg
    /// from beam 1; every leg for the `2 → 1` core.
    pub legs: u32,
    /// The nodal scale in GeV, after the revision of [`Topologies::cluster`].
    pub scale: f64,
    /// The scale the merge was chosen by.
    pub measure: f64,
    /// PDG codes `[mother, daughter 1, daughter 2]`. At a merge with a beam
    /// daughter 1 is the incoming line, daughter 2 the outgoing one and the
    /// mother the line that enters the rest of the event, whose code (like that
    /// of any spacelike line) has no sign. At the core the daughters are the
    /// two incoming lines.
    pub pdg: [i64; 3],
}

impl Vertex {
    /// Whether a beam is among the merged legs.
    pub fn takes_beam(&self) -> bool {
        self.legs & BEAMS != 0
    }

    /// `numberQCDcharged`.
    pub(super) fn coloured_lines(&self, species: &Species) -> usize {
        self.pdg.iter().filter(|&&p| species.is_coloured(p)).count()
    }
}

/// The history of one event.
#[derive(Clone, Debug, PartialEq)]
pub struct Clustering {
    /// The merges in the order they were made, `n_external − 3` of them.
    pub merges: Vec<Vertex>,
    /// The `2 → 1` process that is left.
    pub core: Vertex,
    /// The topology the flavours are read from.
    pub topology: usize,
    /// Every topology that allows these merges, ascending. More than one means
    /// that [`topology`](Self::topology) was a choice.
    pub remaining: Vec<usize>,
    /// The resonances the history was required to contain, as (legs, PDG code).
    pub resonances: Vec<(u32, i64)>,
    walk: Walk,
}

impl Clustering {
    /// Whether two merges had the same scale up to round-off at some step, so
    /// that MadGraph's own choice between them is not reproducible.
    pub fn tied(&self) -> bool {
        self.walk.tied
    }
}

/// What the walk leaves behind before any topology is chosen.
#[derive(Clone, Debug, PartialEq)]
struct Walk {
    steps: Vec<Step>,
    core_scale: f64,
    /// The outgoing line, then the two incoming ones.
    core_momenta: [[f64; 4]; 3],
    tied: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Step {
    legs: u32,
    measure: f64,
    /// The merged line, then the outer and the inner line of the pair, all in
    /// the frame the pair was measured in.
    momenta: [[f64; 4]; 3],
}

/// A line of the partly clustered event.
#[derive(Clone, Copy, Debug)]
struct Line {
    p: [f64; 4],
    mass: f64,
    legs: u32,
    kind: u8,
}

struct Pick {
    outer: usize,
    inner: usize,
    legs: u32,
    scale: f64,
    resonant: bool,
    tied: bool,
}

/// `iforest_to_list` for one topology.
fn topology_lines(
    forest: &ConfigForest,
    external_pdg: &[i64],
    n: usize,
    index: usize,
) -> Result<Vec<TopologyLine>, FxfxError> {
    let bad = || FxfxError::Topology { index };
    let n_merges = n - 3;
    if forest.lines.len() < n_merges
        || forest
            .lines
            .iter()
            .zip(1..)
            .any(|(line, k)| line.index != -k)
    {
        return Err(bad());
    }
    let full = (1u32 << n) - 1;
    let code = |d: i32, up_to: usize| -> Result<i64, FxfxError> {
        if d > 0 {
            return external_pdg.get(d as usize - 1).copied().ok_or_else(bad);
        }
        let line = forest.lines[..up_to]
            .get((-d) as usize - 1)
            .ok_or_else(bad)?;
        Ok(if line.tprid != 0 {
            line.tprid
        } else {
            line.sprop[0]
        })
    };
    let mut lines = Vec::with_capacity(2 * n_merges);
    for (k, line) in forest.lines[..n_merges].iter().enumerate() {
        lines.push(TopologyLine {
            legs: forest.mask(line.index).ok_or_else(bad)?,
            pdg: [
                code(line.index, k + 1)?,
                code(line.daughters[0], k)?,
                code(line.daughters[1], k)?,
            ],
        });
    }
    // A spacelike chain can be undone from either beam. Seen from beam 2, the
    // vertex that makes a line is the next one of the chain: its outgoing
    // daughter, and the chain's next line or beam 2 itself coming in.
    for k in 0..n_merges {
        let TopologyLine { legs, mut pdg } = lines[k];
        if legs & BEAMS != 0 {
            let next = forest.lines.get(k + 1).ok_or_else(bad)?;
            pdg[1] = if k + 1 == n_merges {
                external_pdg[1]
            } else {
                lines[k + 1].pdg[0]
            };
            pdg[2] = code(next.daughters[1], k + 1)?;
        }
        lines.push(TopologyLine {
            legs: full & !legs,
            pdg,
        });
    }
    Ok(lines)
}

/// `update_momenta`: replace the pair by its sum, or by the beam less the
/// outgoing line, and return `[mother, outer, inner]` as they are before any
/// change of frame.
///
/// After a merge with a beam the event is boosted to its new centre of mass and
/// turned so that the merged beam lies along `+z`, unless less than 10 GeV of
/// invariant mass is left.
fn merge(lines: &mut Vec<Line>, pick: &Pick, kind: u8) -> [[f64; 4]; 3] {
    let (outer, inner) = (lines[pick.outer], lines[pick.inner]);
    lines.remove(pick.outer);
    let heavier = outer.mass.max(inner.mass);
    if pick.inner >= 2 {
        let p = add(&outer.p, &inner.p);
        lines[pick.inner] = Line {
            p,
            mass: if pick.resonant {
                dot(&p, &p).sqrt()
            } else {
                heavier
            },
            legs: pick.legs,
            kind,
        };
        return [p, outer.p, inner.p];
    }
    let p = sub(&inner.p, &outer.p);
    lines[pick.inner] = Line {
        p,
        mass: if (outer.mass > 0.0) != (inner.mass > 0.0) {
            heavier
        } else {
            0.0
        },
        legs: pick.legs,
        kind,
    };
    let total = add(&lines[0].p, &lines[1].p);
    let to_rest = [total[0], -total[1], -total[2], -total[3]];
    let invariant = total[0].powi(2) - total[1].powi(2) - total[2].powi(2) - total[3].powi(2);
    if invariant > BOOST_FLOOR {
        let turn = turn_onto_z(&boost(&p, &to_rest));
        for line in lines.iter_mut() {
            line.p = rotate(&boost(&line.p, &to_rest), &turn, true);
        }
    }
    [p, outer.p, inner.p]
}

/// The rotation of `constr`, with its sine from the cross product. MadGraph takes
/// it from `1 − cos²`, which is all round-off for a merged beam within `1e-8` of
/// the axis, as an extremely soft or collinear emission leaves it, and it takes 1
/// where the cosine rounds to above 1.
fn turn_onto_z(p: &[f64; 4]) -> Rotation {
    let mut turn = constr(p, &[1.0, 0.0, 0.0, 1.0]);
    let length = (p[1] * p[1] + p[2] * p[2] + p[3] * p[3]).sqrt();
    turn.sin = turn.norm2.sqrt() / length;
    turn
}

/// `cluster_scale` for a beam: the outgoing line's transverse mass, inflated by
/// [`TIE_BREAK`] if it goes the other way than the beam.
fn beam_scale(outgoing: &Line, beam: &Line) -> f64 {
    let scale = transverse_mass(&outgoing.p);
    if fortran_sign(outgoing.p[3]) != fortran_sign(beam.p[3]) {
        scale * TIE_BREAK
    } else {
        scale
    }
}

/// `½ √|p·(p + q)|`, the scale of a massless line `p` that takes back a massive
/// one, `q`.
fn half_projected_mass(p: &Line, q: &Line) -> f64 {
    dot(&p.p, &add(&p.p, &q.p)).abs().sqrt() / 2.0
}

fn pair_mass(a: &Line, b: &Line) -> f64 {
    let p = add(&a.p, &b.p);
    dot(&p, &p).max(0.0).sqrt()
}

/// `DJB_clus`: `(E − pz)(E + pz)`.
fn transverse_mass2(p: &[f64; 4]) -> f64 {
    ((p[0] - p[3]) * (p[0] + p[3])).max(0.0)
}

fn transverse_mass(p: &[f64; 4]) -> f64 {
    transverse_mass2(p).sqrt()
}

/// `dot` of `Template/NLO/Source/kin_functions.f`, which drops a product below
/// `1e-6` GeV².
fn dot(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let product = a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3];
    if product.abs() < 1e-6 {
        0.0
    } else {
        product
    }
}

fn add(a: &[f64; 4], b: &[f64; 4]) -> [f64; 4] {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: &[f64; 4], b: &[f64; 4]) -> [f64; 4] {
    std::array::from_fn(|i| a[i] - b[i])
}

/// The momenta in the frame where the two beams' `pz` cancel.
fn to_partonic_frame(p: &[[f64; 4]]) -> Vec<[f64; 4]> {
    let (energy, pz) = (p[0][0] + p[1][0], p[0][3] + p[1][3]);
    if pz == 0.0 {
        return p.to_vec();
    }
    let mass = ((energy - pz) * (energy + pz)).sqrt();
    let (cosh, sinh) = (energy / mass, pz / mass);
    p.iter()
        .map(|q| {
            [
                cosh * q[0] - sinh * q[3],
                q[1],
                q[2],
                cosh * q[3] - sinh * q[0],
            ]
        })
        .collect()
}

//! What FxFx merging reads off a clustered event (`cluster.f`, `Reweighting`
//! and the routines it calls): which partons are to be matched to shower jets,
//! the nodal scales `μ_0 … μ_n`, the renormalisation and factorisation scales,
//! and the coloured lines and intervals that receive a Sudakov factor.
//!
//! Along the history the hardness is the running maximum of the nodal scales.
//! The *start vertex* is the first splitting that would be singular without
//! cuts; its scale is `μ_1`, the lowest scale of every Sudakov factor and the
//! factorisation scale. Each later vertex of three coloured lines adds a
//! `μ_n`, equal to the hardness it is reached at, for one power of `α_s`. A
//! vertex a colour line passes through (`q → q V`) adds none, and defines the
//! hard scale instead.

use super::cluster::{Clustering, FxfxError, Species, Topologies, Vertex, BEAMS, ROUND_OFF};

/// Whether an outgoing leg is matched to a shower jet (`need_matching`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matching {
    /// A colour singlet: neither matched nor a jet.
    Colourless,
    /// A light parton of QCD origin.
    Matched,
    /// A massive coloured particle, or a light quark that the history gives an
    /// electroweak origin: it takes no jet cut and may not be matched.
    Unmatched,
}

impl Matching {
    /// The value MadGraph stores.
    pub fn code(self) -> i32 {
        match self {
            Matching::Colourless => 0,
            Matching::Matched => 1,
            Matching::Unmatched => -1,
        }
    }
}

/// The kinematics a history belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kinematics {
    /// The Born configuration of an S event.
    S,
    /// The real configuration of an H event, whose softest singular splitting is
    /// not resolved: the start vertex is the next one.
    H,
}

/// The kinds of coloured line that differ in their Sudakov factor (`get_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    MasslessQuark,
    MassiveQuark,
    Gluon,
    /// A massive triplet that is not a spin-½ quark.
    MassiveTriplet,
    MassiveOctet,
}

impl LineKind {
    /// The number `get_type` gives this kind.
    pub fn code(self) -> i32 {
        match self {
            LineKind::MasslessQuark => 1,
            LineKind::MassiveQuark => 2,
            LineKind::Gluon => 3,
            LineKind::MassiveTriplet => 4,
            LineKind::MassiveOctet => 5,
        }
    }
}

/// A coloured line of the partly clustered event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColouredLine {
    pub kind: LineKind,
    pub mass: f64,
}

impl ColouredLine {
    /// `None` for a colour singlet.
    fn new(species: &Species, pdg: i64) -> Result<Option<Self>, FxfxError> {
        let mass = species.mass(pdg);
        let kind = match (species.color(pdg), species.spin(pdg), mass > 0.0) {
            (1, _, _) => return Ok(None),
            (3, 2, false) => LineKind::MasslessQuark,
            (3, 2, true) => LineKind::MassiveQuark,
            (8, 3, false) => LineKind::Gluon,
            (3, _, true) => LineKind::MassiveTriplet,
            (8, _, true) => LineKind::MassiveOctet,
            _ => return Err(FxfxError::Species { pdg }),
        };
        Ok(Some(ColouredLine { kind, mass }))
    }
}

/// One line over one interval of the evolution: its exponent is
/// `S(lowest, upper) − S(lowest, lower)`, with `S` the line's integral of `Γ`
/// from its first argument to its second (`QCDsudakov`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SudakovInterval {
    pub line: ColouredLine,
    /// `μ_1`, the lowest scale of the event.
    pub lowest: f64,
    /// The scale the line has already been evolved to, or its mass if that is
    /// larger.
    pub lower: f64,
    /// The scale it is evolved to here, always above `lower`.
    pub upper: f64,
}

/// The smallest renormalisation and factorisation scale, in GeV
/// (`setscales.f`, `minscaleR` and `minscaleF`).
pub const SCALE_FLOOR: f64 = 2.0;

/// The scales of one clustered event.
#[derive(Clone, Debug, PartialEq)]
pub struct FxfxScales {
    /// One entry per outgoing leg.
    pub matching: Vec<Matching>,
    /// `μ_0`, the scale of the process that is left when every resolved
    /// emission is undone.
    pub central: f64,
    /// `μ_1 … μ_n`, one per resolved emission.
    pub nodes: Vec<f64>,
    /// The factorisation scale before its floor: `μ_1`, or `μ_0` without a
    /// resolved emission.
    pub factorisation: f64,
    /// The factors, vertex by vertex in the order of the history. An interval
    /// that is only round-off long is left out: two massless lines of one
    /// `2 → 2` process put the last two vertices at the same scale.
    pub sudakov: Vec<SudakovInterval>,
    /// The merge that set `μ_1`, as an index into [`Clustering::merges`].
    pub start: Option<usize>,
    /// The merge H kinematics leave unresolved.
    pub skipped: Option<usize>,
}

impl FxfxScales {
    /// `Reweighting`, short of evaluating the Sudakov factors.
    pub fn new(
        topologies: &Topologies,
        clustering: &Clustering,
        kinematics: Kinematics,
    ) -> Result<Self, FxfxError> {
        let species = topologies.species();
        let matching = matched_partons(topologies, clustering);
        let mut lines = topologies
            .external_pdg()
            .iter()
            .filter_map(|&pdg| ColouredLine::new(species, pdg).transpose())
            .collect::<Result<Vec<_>, _>>()?;
        let mut central = CentralScale::default();
        let mut nodes: Vec<f64> = Vec::new();
        let mut sudakov = Vec::new();
        let (mut start, mut skipped) = (None::<usize>, None::<usize>);
        let mut hardness = 0.0f64;
        let mut evolved_to = 0.0f64;

        let evolve = |upper: f64, evolved_to: &mut f64, nodes: &[f64], lines: &[ColouredLine]| {
            let Some(&lowest) = nodes.first() else {
                return Vec::new();
            };
            if upper <= *evolved_to {
                return Vec::new();
            }
            let from = std::mem::replace(evolved_to, upper);
            lines
                .iter()
                .map(|&line| SudakovInterval {
                    line,
                    lowest,
                    lower: from.max(line.mass),
                    upper,
                })
                .filter(|i| i.upper > i.lower * (1.0 + ROUND_OFF))
                .collect::<Vec<_>>()
        };

        for (index, vertex) in clustering.merges.iter().enumerate() {
            let coloured = vertex.coloured_lines(species);
            let harder = coloured >= 2 && vertex.scale > hardness;
            if harder {
                hardness = vertex.scale;
            }
            match coloured {
                3 => {
                    if harder {
                        central = CentralScale::Emission(hardness);
                    }
                    if !nodes.is_empty() {
                        nodes.push(hardness);
                        sudakov.extend(evolve(hardness, &mut evolved_to, &nodes, &lines));
                    } else {
                        let unresolved = match (kinematics, skipped) {
                            (Kinematics::S, _) => Unresolved::Resolved,
                            (Kinematics::H, None) => Unresolved::Pending,
                            (Kinematics::H, Some(k)) => Unresolved::Legs(clustering.merges[k].legs),
                        };
                        if is_start_vertex(species, vertex, unresolved, &matching) {
                            if unresolved == Unresolved::Pending {
                                skipped = Some(index);
                            } else {
                                start = Some(index);
                                nodes.push(vertex.scale);
                                evolved_to = vertex.scale;
                            }
                        }
                    }
                }
                2 => {
                    if harder {
                        central.pass(hardness);
                    }
                    sudakov.extend(evolve(hardness, &mut evolved_to, &nodes, &lines));
                }
                _ => {}
            }
            replace_daughters(species, &mut lines, vertex)?;
        }

        let core = &clustering.core;
        let coloured = core.coloured_lines(species);
        if coloured >= 2 {
            if core.scale > hardness {
                hardness = core.scale;
                if coloured == 3 {
                    central = CentralScale::Emission(hardness);
                } else {
                    central.pass(hardness);
                }
            }
            sudakov.extend(evolve(hardness, &mut evolved_to, &nodes, &lines));
        }

        let central = match central {
            CentralScale::Unset => hardness.max(core.scale),
            CentralScale::Emission(scale) => scale,
            CentralScale::Lines { product, count } => product.powf(1.0 / f64::from(count)),
        };
        Ok(FxfxScales {
            matching,
            central,
            factorisation: nodes.first().copied().unwrap_or(central),
            nodes,
            sudakov,
            start,
            skipped,
        })
    }

    /// The renormalisation scale (`setscales.f`, `muR_ref_dynamic`) for a
    /// multiplicity whose Born carries `born_power` powers of `α_s`:
    /// `(μ_0^{b−n} ∏ μ_j)^{1/b}`, or `μ_0` for `b = 0`. H kinematics take the
    /// power of the Born too.
    pub fn renormalisation_scale(&self, born_power: u32) -> f64 {
        let emissions: f64 = self.nodes.iter().product();
        let resolved = self.nodes.len() as u32;
        let central = match born_power {
            0 => self.central,
            b if b > resolved => self.central.powi((b - resolved) as i32),
            _ => 1.0,
        };
        (central * emissions)
            .powf(1.0 / f64::from(born_power.max(1)))
            .max(SCALE_FLOOR)
    }

    /// The factorisation scale of both beams (`setscales.f`,
    /// `muF_ref_dynamic`).
    pub fn factorisation_scale(&self) -> f64 {
        self.factorisation.max(SCALE_FLOOR)
    }

    /// `min(μ_0 … μ_n)`: the scale the merging cut is put on, down to which the
    /// Sudakov factors reach and at which the shower starts (`fks_singular.f`,
    /// `set_FxFx_scale`; `cuts.f`, `passcuts_fxfx`).
    pub fn lowest(&self) -> f64 {
        self.nodes.iter().copied().fold(self.central, f64::min)
    }
}

/// S kinematics as the cuts see them: the FKS parton is put back in at zero
/// momentum and counts as matched (`fks_singular.f`, `set_FxFx_scale`, which
/// fills `need_matching_cuts`).
///
/// `momenta` are the clustered Born momenta, beams first, and `matching` the
/// Born's outgoing legs. `i_fks` is the FKS parton's position among the real
/// process's legs, from 0 with the beams counted. The clustering itself runs on
/// the Born legs alone.
///
/// # Panics
///
/// If `i_fks` is a beam or lies beyond the last leg.
pub fn with_soft_parton(
    momenta: &[[f64; 4]],
    matching: &[Matching],
    i_fks: usize,
) -> (Vec<[f64; 4]>, Vec<Matching>) {
    let (mut momenta, mut matching) = (momenta.to_vec(), matching.to_vec());
    momenta.insert(i_fks, [0.0; 4]);
    matching.insert(i_fks - 2, Matching::Matched);
    (momenta, matching)
}

/// `μ_0` while the history is read (`nqcdrenscalecentral`).
#[derive(Default)]
enum CentralScale {
    /// No coloured vertex yet.
    #[default]
    Unset,
    /// The hardest vertex so far is an emission.
    Emission(f64),
    /// Vertices a colour line passes through above the hardest emission; they
    /// enter by their geometric mean.
    Lines { product: f64, count: i32 },
}

impl CentralScale {
    fn pass(&mut self, scale: f64) {
        *self = match *self {
            CentralScale::Lines { product, count } => CentralScale::Lines {
                product: product * scale,
                count: count + 1,
            },
            _ => CentralScale::Lines {
                product: scale,
                count: 1,
            },
        };
    }
}

/// `update_type`: take the daughters of a vertex off the list of coloured lines
/// and put the mother on.
fn replace_daughters(
    species: &Species,
    lines: &mut Vec<ColouredLine>,
    vertex: &Vertex,
) -> Result<(), FxfxError> {
    for &pdg in &vertex.pdg[1..] {
        if let Some(daughter) = ColouredLine::new(species, pdg)? {
            let at = lines
                .iter()
                .position(|l| *l == daughter)
                .ok_or(FxfxError::LineBookkeeping { pdg })?;
            lines.remove(at);
        }
    }
    lines.extend(ColouredLine::new(species, vertex.pdg[0])?);
    Ok(())
}

/// The state of the splitting that H kinematics leave unresolved.
#[derive(Clone, Copy, PartialEq)]
enum Unresolved {
    /// S kinematics: there is none.
    Resolved,
    /// Not found yet; the vertex asked about may be it.
    Pending,
    /// Found, and made this set of legs.
    Legs(u32),
}

/// `startQCDvertex`: whether a vertex of three coloured lines is a singular
/// splitting of external legs, up to the unresolved one.
///
/// Of two merged legs one outgoing leg must be matched, of three legs two. So
/// of a final-state pair one member suffices. Three legs qualify if they
/// contain the unresolved splitting, and also while none has been found.
fn is_start_vertex(
    species: &Species,
    vertex: &Vertex,
    unresolved: Unresolved,
    matching: &[Matching],
) -> bool {
    let n_legs = vertex.legs.count_ones() as usize;
    let few_enough = match (n_legs, unresolved) {
        (2, _) | (3, Unresolved::Pending) => true,
        (3, Unresolved::Legs(inner)) => vertex.legs & inner == inner,
        _ => false,
    };
    let matched = matching
        .iter()
        .enumerate()
        .filter(|&(i, &m)| vertex.legs & (1 << (i + 2)) != 0 && m == Matching::Matched)
        .count();
    few_enough && matched + 1 >= n_legs && is_singular(species, vertex)
}

/// `IR_cluster`: `X → X g`; `g → q q̄`; and with a beam also `q → g* q`, the
/// quark being the outgoing line.
fn is_singular(species: &Species, vertex: &Vertex) -> bool {
    let [mother, first, second] = vertex.pdg;
    let light = |pdg: i64| pdg.abs() <= species.maxjetflavor();
    let massless_mother = species.mass(mother) == 0.0;
    if vertex.takes_beam() {
        (second == 21 && first.abs() == mother.abs())
            || (light(second)
                && ((first == 21 && mother.abs() == second.abs())
                    || (first.abs() == second.abs() && massless_mother)))
    } else {
        (first == 21 && second == mother)
            || (second == 21 && first == mother)
            || (light(first) && first + second == 0 && massless_mother)
    }
}

/// `matching_particles`: a colour singlet is never matched, a massive coloured
/// particle never either, a gluon always. A light quark is decided by the first
/// merge, core last, that says anything about it:
///
/// * if the merged legs include one that is not matched, it is not matched;
/// * otherwise, merged into a gluon by a singular splitting, or with a beam
///   through massless lines, it is matched;
/// * otherwise, merged with a beam, it is not matched, and merged with other
///   outgoing legs it stays undecided.
///
/// The routine says of itself that it is right only for maximally QCD-like
/// processes.
fn matched_partons(topologies: &Topologies, clustering: &Clustering) -> Vec<Matching> {
    let species = topologies.species();
    let mut decided: Vec<Option<Matching>> = topologies.external_pdg()[2..]
        .iter()
        .map(
            |&pdg| match (species.color(pdg), species.mass(pdg) == 0.0) {
                (1, _) => Some(Matching::Colourless),
                (_, false) => Some(Matching::Unmatched),
                (8, true) => Some(Matching::Matched),
                _ => None,
            },
        )
        .collect();
    for vertex in clustering.merges.iter().chain([&clustering.core]) {
        let inside = |i: usize| vertex.legs & (1 << (i + 2)) != 0;
        let with_unmatched = decided.iter().enumerate().any(|(i, m)| {
            inside(i) && matches!(m, Some(Matching::Colourless | Matching::Unmatched))
        });
        let verdict = if with_unmatched {
            Matching::Unmatched
        } else if vertex.legs & BEAMS == 0 {
            if vertex.pdg[0] != 21 || !is_singular(species, vertex) {
                continue;
            }
            Matching::Matched
        } else if species.mass(vertex.pdg[0]) == 0.0 && species.mass(vertex.pdg[1]) == 0.0 {
            Matching::Matched
        } else {
            Matching::Unmatched
        };
        for (i, m) in decided.iter_mut().enumerate() {
            if inside(i) {
                m.get_or_insert(verdict);
            }
        }
    }
    decided
        .into_iter()
        .map(|m| m.expect("the core contains every outgoing leg"))
        .collect()
}

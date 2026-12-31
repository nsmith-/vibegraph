//! A counterterm vertex contracted with a current in every slot.

use std::collections::{BTreeMap, HashMap};

use num_complex::Complex64;

use super::CountertermError;
use crate::helas::eval::vertex_layer::{
    momentum_parity_sign, structure_constant_vertex_sign, Adjoint, LegAdjoint, Tree, VertexInfo,
    WaveformSlot,
};
use crate::oneloop::laurent::Laurent;
use crate::oneloop::numerator::vertex::{is_supported, node_value};
use crate::ufo::couplings::{Coupling, CouplingId};
use crate::ufo::expr::Expr;
use crate::ufo::loop_model::{CtTerm, EvaluatedLoopModel, LoopModel};
use crate::ufo::lorentz::LorentzOp;
use crate::ufo::vertices::{Vertex, VertexId};
use crate::ufo::UFOModel;

/// One colour and Lorentz structure of a counterterm vertex at one set of coupling orders.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Structure {
    /// Position in [`LoopModel::vertices`].
    vertex: usize,
    color: usize,
    lorentz: usize,
    orders: BTreeMap<String, i64>,
}

/// The tree-level model with every structure of every counterterm vertex added as a vertex
/// of its own, so that the tree code's vertex layer reads them as it reads any other.
///
/// The model's own vertices and couplings keep their ids. An added vertex has one colour
/// and one Lorentz structure: the signs the tree code gives a vertex are then the
/// structure's, and two structures of one counterterm vertex may differ in theirs. An added
/// coupling has no value, only its orders, and is of a type no vertex of the tree-level
/// model has, which keeps the search for the Hermitian conjugate of a charged vertex among
/// the counterterms of the same type.
#[derive(Clone)]
pub(super) struct SiteModel {
    pub(super) ufo: UFOModel,
    /// By `CouplingId − first`.
    structures: Vec<Structure>,
    ids: HashMap<Structure, VertexId>,
    first: usize,
}

impl SiteModel {
    pub(super) fn new(loops: &LoopModel) -> SiteModel {
        let mut ufo = loops.model().as_ref().clone();
        let first = ufo.couplings.len();
        let mut structures = Vec::new();
        let mut ids = HashMap::new();
        for (v, (name, vertex)) in loops.vertices.iter().enumerate() {
            for (&(color, lorentz, _), couplings) in &vertex.couplings {
                for &coupling in couplings {
                    let structure = Structure {
                        vertex: v,
                        color,
                        lorentz,
                        orders: loops.coupling(coupling).1.orders.clone(),
                    };
                    if ids.contains_key(&structure) {
                        continue;
                    }
                    let label = format!("{name}[{}]", structures.len());
                    let mut orders = structure.orders.clone();
                    orders.insert(format!("{:?}", vertex.kind), 1);
                    let id = ufo.couplings.len();
                    ufo.couplings.insert(
                        label.clone(),
                        Coupling {
                            python_name: label.clone(),
                            name: label.clone(),
                            value: Expr::Num(1.0),
                            orders,
                            deps: Vec::new(),
                        },
                    );
                    ids.insert(structure.clone(), VertexId(ufo.vertices.len()));
                    ufo.vertices.insert(
                        label,
                        Vertex {
                            name: name.clone(),
                            particles: vertex.particles.clone(),
                            color: vec![vertex.color[color].clone()],
                            lorentz: vec![vertex.lorentz[lorentz]],
                            couplings: BTreeMap::from([((0, 0), CouplingId::from(id))]),
                        },
                    );
                    structures.push(structure);
                }
            }
        }
        SiteModel {
            ufo,
            structures,
            ids,
            first,
        }
    }

    /// The added vertex that `term` of the counterterm vertex `vertex` belongs to.
    pub(super) fn id(&self, loops: &LoopModel, vertex: usize, term: &CtTerm) -> VertexId {
        self.ids[&Structure {
            vertex,
            color: term.color,
            lorentz: term.lorentz,
            orders: loops.coupling(term.coupling).1.orders.clone(),
        }]
    }

    /// The couplings the vertex bound as `term` of `vertex` carries, and which structure's
    /// sign goes with them: those of the Hermitian-conjugate vertex if it is charged
    /// ([`UFOModel::bound_coupling`]), and else the term's own.
    fn bound_terms(
        &self,
        loops: &LoopModel,
        vertex: usize,
        term: &CtTerm,
        bound: CouplingId,
    ) -> Result<Vec<CtTerm>, CountertermError> {
        let partner = &self.structures[bound.index() - self.first];
        if partner.vertex == vertex && partner.lorentz == term.lorentz {
            return Ok(vec![*term]);
        }
        let (own, conjugate) = (&loops.vertices[vertex], &loops.vertices[partner.vertex]);
        let key = (partner.color, partner.lorentz, term.group);
        let couplings = conjugate.couplings.get(&key).filter(|couplings| {
            conjugate.loop_groups.get(term.group) == own.loop_groups.get(term.group)
                && couplings.len() == 1
                && own.couplings[&(term.color, term.lorentz, term.group)].len() == 1
        });
        let Some(couplings) = couplings else {
            return Err(CountertermError::ChargedVertex {
                vertex: vertex_name(loops, vertex),
            });
        };
        Ok(couplings
            .iter()
            .map(|&coupling| CtTerm {
                color: partner.color,
                lorentz: partner.lorentz,
                coupling,
                ..*term
            })
            .collect())
    }
}

pub(super) fn vertex_name(loops: &LoopModel, vertex: usize) -> String {
    let (name, _) = loops.vertices.get_index(vertex).expect("a vertex position");
    name.clone()
}

/// One structure of the site, rooted with every slot an input.
#[derive(Clone, Debug)]
struct SiteStructure {
    color: usize,
    info: VertexInfo,
    sign: f64,
    terms: Vec<CtTerm>,
}

/// A counterterm vertex as the amplitude its currents are contracted to.
///
/// Its value takes the signs the tree evaluator gives a vertex it closes a diagram at,
/// where the reversed-bilinear parity of the convention cancels the one the kernels apply,
/// and one more, which no tree vertex needs. A momentum of a fermion leg is the momentum
/// leaving the vertex by the leg; a fermion current stores the momentum along its line,
/// which is that for the row spinor of the pair and minus it for the column spinor. A
/// structure with a momentum of a leg that holds a column spinor therefore takes `−1`.
#[derive(Clone, Debug)]
pub(super) struct Site {
    structures: Vec<SiteStructure>,
}

impl Site {
    /// The `terms` of the counterterm vertex `vertex`, with `ends` the spinor binding of
    /// each slot: that of the external leg its fermion line ends at.
    pub(super) fn new(
        model: &SiteModel,
        loops: &LoopModel,
        vertex: usize,
        terms: &[CtTerm],
        ends: &[Option<LegAdjoint>],
    ) -> Result<Site, CountertermError> {
        let mut structures: Vec<SiteStructure> = Vec::new();
        let mut positions: HashMap<VertexId, usize> = HashMap::new();
        for term in terms {
            let id = model.id(loops, vertex, term);
            let position = match positions.get(&id) {
                Some(&position) => position,
                None => {
                    let structure = structure(model, id, term.color, ends)?;
                    structures.push(structure);
                    *positions.entry(id).or_insert(structures.len() - 1)
                }
            };
            let bound = structures[position].info.terms[0].coupling_id;
            let bound = model.bound_terms(loops, vertex, term, bound)?;
            structures[position].terms.extend(bound);
        }
        Ok(Site { structures })
    }

    /// The Laurent couplings, multiplicities included, that
    /// [`contract`](Self::contract) takes.
    pub(super) fn strengths(&self, model: &EvaluatedLoopModel) -> Vec<Laurent> {
        self.structures
            .iter()
            .map(|s| {
                let terms = s.terms.iter();
                terms.fold(Laurent::ZERO, |sum, term| sum + model.term(term))
            })
            .collect()
    }

    /// The couplings evaluated with their multiplicities, one that several Lorentz
    /// structures of one colour share once.
    #[cfg(all(test, feature = "extended-validation"))]
    pub(super) fn couplings(&self) -> Vec<(crate::ufo::loop_model::CtCouplingId, u32)> {
        let mut seen = std::collections::HashSet::new();
        let terms = self.structures.iter().flat_map(|s| {
            let colour = s.color;
            s.terms.iter().map(move |t| (colour, t))
        });
        terms
            .filter(|(colour, t)| seen.insert((*colour, t.group, t.coupling)))
            .map(|(_, t)| (t.coupling, t.multiplicity))
            .collect()
    }

    /// The vertex at colour structure `color` contracted with `currents`, in slot order.
    pub(super) fn contract(
        &self,
        strengths: &[Laurent],
        color: usize,
        currents: &[WaveformSlot<f64>],
    ) -> Laurent {
        self.structures
            .iter()
            .zip(strengths)
            .filter(|(s, _)| s.color == color)
            .fold(Laurent::ZERO, |sum, (s, &strength)| {
                let value: Complex64 = s.info.terms[0]
                    .terms
                    .iter()
                    .map(|t| number(node_value(&t.tree, t.tree.root(), currents)) * t.coeff)
                    .sum();
                sum + strength * (value * s.sign)
            })
    }
}

fn number(value: WaveformSlot<f64>) -> Complex64 {
    match value {
        WaveformSlot::Scalar(s) => s.value,
        WaveformSlot::Real(x) => x.into(),
        other => unreachable!("a contracted vertex is a number, not {other:?}"),
    }
}

fn structure(
    model: &SiteModel,
    id: VertexId,
    color: usize,
    ends: &[Option<LegAdjoint>],
) -> Result<SiteStructure, CountertermError> {
    let ufo = &model.ufo;
    let def = ufo.vertex_def(id);
    let lorentz = ufo.lorentz_struct(def.lorentz[0]);
    let unsupported = |why: String| CountertermError::UnsupportedStructure {
        vertex: def.name.clone(),
        structure: lorentz.structure.clone(),
        why,
    };
    let rooting = |source| CountertermError::Rooting {
        vertex: def.name.clone(),
        source,
    };
    let fermions = ends.iter().flatten().count();
    if fermions > 2 {
        return Err(unsupported(format!("it has {fermions} fermion legs")));
    }
    let info = VertexInfo::from_ufo(ufo, id, 0, 0, None, ends).map_err(rooting)?;
    if info.tensor() {
        return Err(unsupported("its spinor indices form a cycle".to_owned()));
    }
    for tree in info.terms.iter().flat_map(|t| &t.terms).map(|t| &t.tree) {
        for node in tree.iter() {
            if !is_supported(tree.value(node)) {
                return Err(unsupported(format!("no kernel for {:?}", tree.value(node))));
            }
        }
    }
    let conjugates = conjugate_momentum_sign(&lorentz.expr, ends).map_err(unsupported)?;
    let sign = conjugates
        * momentum_parity_sign(ufo, id).map_err(rooting)?
        * structure_constant_vertex_sign(ufo, id, 0).map_err(rooting)?;
    // A charged vertex of two fermions carries its conjugate's coupling, and one whose
    // conjugate is not among the counterterms would silently keep its own.
    let charged = fermions == 2 && !is_self_conjugate(ufo, id);
    if charged && ufo.conjugate_couplings(id).is_none() {
        return Err(CountertermError::ChargedVertex {
            vertex: def.name.clone(),
        });
    }
    Ok(SiteStructure {
        color,
        info,
        sign: f64::from(sign),
        terms: Vec::new(),
    })
}

fn is_self_conjugate(model: &UFOModel, id: VertexId) -> bool {
    let codes = |sign: i64| {
        let particles = model.vertex_def(id).particles.iter();
        let mut codes: Vec<i64> = particles
            .map(|&p| {
                let particle = model.particle(p);
                let conjugate = sign < 0 && !particle.is_self_conjugate;
                particle.pdg_code * if conjugate { -1 } else { 1 }
            })
            .collect();
        codes.sort_unstable();
        codes
    };
    codes(1) == codes(-1)
}

/// `−1` per momentum of a leg that holds a column spinor; see [`Site`]. Only a two-point
/// vertex has the reading pinned, so a fermion leg's momentum elsewhere is refused.
fn conjugate_momentum_sign(
    expr: &[crate::ufo::lorentz::LorentzTerm],
    ends: &[Option<LegAdjoint>],
) -> Result<i8, String> {
    let mut signs = expr.iter().map(|term| {
        let mut sign = 1;
        for op in &term.ops {
            let LorentzOp::P { leg, .. } = op else {
                continue;
            };
            let Some(end) = usize::try_from(*leg).ok().and_then(|leg| ends[leg]) else {
                continue;
            };
            if ends.len() != 2 {
                return Err("a momentum of a fermion leg of a vertex with bosons".to_owned());
            }
            if end.adjoint == Adjoint::Ket {
                sign = -sign;
            }
        }
        Ok(sign)
    });
    let first = signs.next().unwrap_or(Ok(1))?;
    for sign in signs {
        if sign? != first {
            return Err("its terms differ in the parity of their fermion momenta".to_owned());
        }
    }
    Ok(first)
}

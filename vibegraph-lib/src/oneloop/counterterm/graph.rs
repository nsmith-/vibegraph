//! The tree diagram a counterterm makes: its vertex, the *site*, joined to trees.

use super::site::{vertex_name, SiteModel};
use super::CountertermError;
use crate::diagrams::diagram::{
    Diagram, OnShell, Prop, PropIdx, Provenance, Ray, RaySlot, Vertex, VtxIdx,
};
use crate::oneloop::color::CountertermAttachment;
use crate::oneloop::diagrams::LoopDiagram;
use crate::ufo::loop_model::LoopModel;
use crate::ufo::particles::ParticleId;
use crate::ufo::vertices::VertexId;

/// The position of the site among the vertices of a diagram made here.
pub(super) const SITE: VtxIdx = VtxIdx(0);

/// The trees attached to the loop of `diagram`, joined at `site` in the place of the loop.
/// The tree vertices follow in the order [`LoopDiagram::vertices`] has them.
pub(super) fn in_place_of_the_loop(
    model: &SiteModel,
    diagram: &LoopDiagram,
    site: VertexId,
    attachment: &CountertermAttachment,
) -> Diagram {
    let n = diagram.n_loop();
    let renumbered = |ray: Ray| match ray {
        Ray::Leg(leg) => Ray::Leg(leg),
        Ray::Prop { prop, end } => Ray::Prop {
            prop: PropIdx(prop.0 - n),
            end,
        },
    };
    let mut vertices = vec![Vertex {
        interaction: site,
        flow_group: 0,
        rays: attachment.roots.iter().copied().map(renumbered).collect(),
    }];
    vertices.extend(diagram.vertices()[n..].iter().map(|v| Vertex {
        rays: v.rays.iter().copied().map(renumbered).collect(),
        ..v.clone()
    }));
    let slot_of = |p: usize| {
        let at = |ray: &Ray| matches!(ray, Ray::Prop { prop, .. } if prop.0 == p);
        attachment.roots.iter().position(at)
    };
    let props = (n..diagram.props().len())
        .map(|p| {
            let prop = diagram.prop(PropIdx(p));
            let endpoints = prop.endpoints.map(|(v, slot)| {
                if v.0 < n {
                    let slot = slot_of(p).expect("a line that ends on the loop fills a slot");
                    (SITE, RaySlot(slot))
                } else {
                    (VtxIdx(v.0 - n + 1), slot)
                }
            });
            Prop {
                endpoints,
                ..prop.clone()
            }
        })
        .collect();
    finished(
        model,
        Diagram {
            legs: diagram.legs().to_vec(),
            props,
            vertices,
            sign: 1,
            symmetry_factor: 1,
            n_in: diagram.n_in(),
            provenance: Provenance::default(),
        },
    )
}

/// `born` with its vertex `at` replaced by `site`, whose slots hold `rays`, and moved to the
/// front of the others, which keep their order.
fn with_site(
    model: &SiteModel,
    born: &Diagram,
    at: usize,
    site: VertexId,
    rays: &[Ray],
) -> Diagram {
    let moved = |v: usize| match v.cmp(&at) {
        std::cmp::Ordering::Less => v + 1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => v,
    };
    let mut vertices = vec![Vertex {
        interaction: site,
        flow_group: 0,
        rays: rays.to_vec(),
    }];
    let others = born.vertices.iter().enumerate().filter(|&(v, _)| v != at);
    vertices.extend(others.map(|(_, v)| v.clone()));
    let mut props = born.props.clone();
    for prop in &mut props {
        prop.endpoints = prop.endpoints.map(|(v, slot)| (VtxIdx(moved(v.0)), slot));
    }
    for (slot, ray) in rays.iter().enumerate() {
        if let Ray::Prop { prop, end } = *ray {
            props[prop.0].endpoints[end] = (SITE, RaySlot(slot));
        }
    }
    finished(
        model,
        Diagram {
            props,
            vertices,
            ..born.clone()
        },
    )
}

/// `diagram` with the momenta and the sign its graph gives it.
fn finished(model: &SiteModel, mut diagram: Diagram) -> Diagram {
    for p in 0..diagram.props.len() {
        diagram.props[p].momentum = diagram.tree_momentum(PropIdx(p));
        diagram.props[p].onshell = OnShell::Free;
    }
    diagram.sign = diagram.fermion_pairing_sign(&model.ufo) * diagram.fermion_line_sign(&model.ufo);
    diagram
}

/// The legs of a Born vertex of `slots` in the slots of a counterterm vertex of
/// `particles`: each takes the first one left that has its particle.
fn matched(particles: &[ParticleId], slots: &[ParticleId], rays: &[Ray]) -> Option<Vec<Ray>> {
    if particles.len() != slots.len() {
        return None;
    }
    let mut free: Vec<(ParticleId, Ray)> =
        slots.iter().copied().zip(rays.iter().copied()).collect();
    particles
        .iter()
        .map(|&p| {
            let at = free.iter().position(|&(q, _)| q == p)?;
            Some(free.remove(at).1)
        })
        .collect()
}

/// Every place in `born` where the counterterm vertex `vertex` takes that of a vertex of
/// the same particles, with the diagram it makes. `matching` is the added vertex that
/// stands for the terms with the orders the insertion has at a tree vertex, if there are
/// any.
pub(super) fn insertions(
    model: &SiteModel,
    loops: &LoopModel,
    born: &Diagram,
    vertex: usize,
    matching: impl Fn(VertexId) -> Option<VertexId>,
) -> Result<Vec<(usize, Diagram)>, CountertermError> {
    let particles = &loops.vertices[vertex].particles;
    let mut found = Vec::new();
    for (at, replaced) in born.vertices.iter().enumerate() {
        let slots = &model.ufo.vertex_def(replaced.interaction).particles;
        let Some(rays) = matched(particles, slots, &replaced.rays) else {
            continue;
        };
        let Some(site) = matching(replaced.interaction) else {
            continue;
        };
        if replaced.flow_group != 0 {
            return Err(CountertermError::UnplacedInsertion {
                vertex: vertex_name(loops, vertex),
            });
        }
        found.push((at, with_site(model, born, at, site, &rays)));
    }
    Ok(found)
}

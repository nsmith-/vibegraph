//! Whether the quarks of a loop content cancel the axial anomaly among themselves.
//!
//! A closed loop of massless quarks with a colourless vector boson attached is a sum over
//! flavours of their couplings to the boson. Its axial part, in the triangle with two gluons
//! and in what gauge invariance ties to it, violates the Ward identity of the boson's current
//! by the sum of the axial couplings. In the Standard Model that sum vanishes over a doublet,
//! so a content of whole doublets is consistent, and one with a `b` and no `t` is not.

use std::collections::{BTreeMap, BTreeSet};

use num_complex::Complex64;

use super::LoopAmplitudeRefusal;
use crate::diagrams::diagram::Ray;
use crate::diagrams::resolve::particle_by_pdg;
use crate::diagrams::DiagramSet;
use crate::oneloop::diagrams::{ClosedLine, LoopDiagram, LoopVertex};
use crate::ufo::particles::{Particle, ParticleId};
use crate::ufo::vertices::VertexId;
use crate::ufo::EvaluatedModel;

/// Axial couplings that sum to less than this fraction of the sum of their sizes cancel.
const CANCELLED: f64 = 1e-10;

/// The multiplicity `2s + 1` of a vector.
const VECTOR: i32 = 3;

/// The axial couplings to one boson, by the quark's code and the interaction; `None` where
/// the interaction is no current of the quark.
type AxialCouplings = BTreeMap<(i64, usize), Option<Complex64>>;

/// Refuse `diagrams` if the quarks that run in closed loops with some colourless vector
/// attached have axial couplings to it that do not cancel.
///
/// The quarks are those of the diagrams, so a process without such a loop passes under any
/// content. A coupling that is no combination of `γ^μ P_L` and `γ^μ P_R` has no axial part
/// to add up, and is refused.
pub(super) fn refuse_uncancelled(
    born: &DiagramSet,
    model: &EvaluatedModel,
    diagrams: &[LoopDiagram],
) -> Result<(), LoopAmplitudeRefusal> {
    let ufo = model.model().as_ref();
    let name = |code: i64| particle_by_pdg(ufo, code).map_or(code.to_string(), |p| p.name.clone());
    for (boson, couplings) in couplings_of_closed_loops(model, diagrams) {
        let axial: Option<Vec<Complex64>> = couplings.values().copied().collect();
        let cancelled = axial.is_some_and(|axial| {
            let size: f64 = axial.iter().map(|a| a.norm()).sum();
            axial.iter().sum::<Complex64>().norm() <= CANCELLED * size
        });
        if !cancelled {
            let quarks: BTreeSet<i64> = couplings.keys().map(|&(quark, _)| quark).collect();
            return Err(LoopAmplitudeRefusal::AxialAnomaly {
                subprocess: born.label(),
                boson: name(boson),
                quarks: quarks.into_iter().map(name).collect::<Vec<_>>().join(", "),
            });
        }
    }
    Ok(())
}

/// The axial couplings of the quarks in the closed loops of `diagrams` to each colourless
/// vector attached to one of them, by the boson's code.
///
/// Vertices that change the flavour are not looked at.
fn couplings_of_closed_loops(
    model: &EvaluatedModel,
    diagrams: &[LoopDiagram],
) -> BTreeMap<i64, AxialCouplings> {
    let ufo = model.model().as_ref();
    let flavour = |p: ParticleId| ufo.particle(p).pdg_code.abs();
    let mut couplings: BTreeMap<i64, AxialCouplings> = BTreeMap::new();
    let closed = |d: &&LoopDiagram| d.closed_line() == Some(ClosedLine::Fermion);
    for diagram in diagrams.iter().filter(closed) {
        let lines = diagram.loop_props();
        for (k, at) in diagram.cycle().iter().enumerate() {
            let quark = flavour(lines[k].particle);
            if quark != flavour(lines[(k + 1) % lines.len()].particle) {
                continue;
            }
            let interaction = diagram.vertices()[k].interaction;
            for tree in &at.trees {
                let boson = match tree.root {
                    Ray::Leg(leg) => diagram.legs()[leg.0].particle,
                    Ray::Prop { prop, .. } => diagram.prop(prop).particle,
                };
                let Particle { color, spin, .. } = ufo.particle(boson);
                if (*color, *spin) == (1, VECTOR) {
                    (couplings.entry(flavour(boson)).or_default())
                        .entry((quark, interaction.0))
                        .or_insert_with(|| axial_coupling(model, interaction, at));
                }
            }
        }
    }
    couplings
}

/// `(g_R − g_L)/2` of the interaction of the loop vertex `at` as a current
/// `γ^μ (g_L P_L + g_R P_R)` of the loop's quark, with `μ` its one tree; `None` if it is
/// something else.
fn axial_coupling(
    model: &EvaluatedModel,
    interaction: VertexId,
    at: &LoopVertex,
) -> Option<Complex64> {
    let [boson] = at.trees.as_slice() else {
        return None;
    };
    let ufo = model.model();
    let vertex = ufo.vertex_def(interaction);
    let mut axial = Complex64::ZERO;
    for (&(_, lorentz), &coupling) in &vertex.couplings {
        let structure = ufo.lorentz_struct(vertex.lorentz[lorentz]);
        let (l, r) = structure.chiral_current([at.slot_in.0, at.slot_out.0], boson.slot.0)?;
        axial += model.coupling(coupling) * (0.5 * (r - l));
    }
    Some(axial)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oneloop::diagrams::{enumerate_loops, LoopContent};
    use crate::oneloop::testing::trees;
    use crate::ufo::loop_sm::loop_sm;
    use crate::ufo::sm::SMRestrict;

    fn loops(process: &str, model: &EvaluatedModel) -> (DiagramSet, Vec<LoopDiagram>) {
        let born = trees(process, model.model());
        let content = LoopContent::massless_coloured(model);
        let set = enumerate_loops(&born, model, &content).unwrap();
        (born, set.diagrams)
    }

    /// The axial couplings read off the vertices are the Standard Model's: `−T₃ e/(2 s_w c_w)`
    /// to the `Z` with the sign of the weak isospin `T₃ = ±½`, and none to the photon.
    ///
    /// Catches a chirality read the wrong way round for one of the two spellings of a vertex,
    /// a missing quark and one counted twice. Blind to a common sign, which no sum sees.
    #[test]
    fn the_axial_couplings_are_those_of_the_weak_isospin() {
        let loops_of = loop_sm(SMRestrict::NoBMass).unwrap();
        let model = EvaluatedModel::from_model(loops_of.model().clone());
        let (_, diagrams) = loops("e+ e- > u u~ g", &model);
        let couplings = couplings_of_closed_loops(&model, &diagrams);
        assert_eq!(couplings.keys().copied().collect::<Vec<_>>(), [22, 23]);
        let value = |name: &str| model.param_values[name].re;
        let unit = value("ee") / (4.0 * value("sw") * value("cw"));
        for (boson, couplings) in couplings {
            let quarks: Vec<i64> = couplings.keys().map(|&(quark, _)| quark).collect();
            assert_eq!(quarks, [1, 2, 3, 4, 5]);
            let reference = couplings.iter().next().unwrap().1.unwrap() / unit;
            for ((quark, _), axial) in couplings {
                let isospin = if quark % 2 == 0 { -1.0 } else { 1.0 };
                let axial = axial.unwrap() / unit;
                if boson == 22 {
                    assert!(axial.norm() < 1e-14, "{quark}: {axial}");
                } else {
                    assert!((axial.norm() - 1.0).abs() < 1e-12, "{quark}: {axial}");
                    assert!((axial - reference * isospin).norm() < 1e-12, "{quark}");
                }
            }
        }
    }

    /// A content that breaks a doublet is refused where a closed loop couples to the `Z`, and
    /// only there.
    #[test]
    fn half_a_doublet_in_a_loop_on_the_z_is_refused() {
        let judge = |restrict, process: &str| {
            let model = EvaluatedModel::from_model(loop_sm(restrict).unwrap().model().clone());
            let (born, diagrams) = loops(process, &model);
            refuse_uncancelled(&born, &model, &diagrams)
        };
        for (restrict, quarks) in [
            (SMRestrict::NoBMass, "d, u, s, c, b"),
            (SMRestrict::CMass, "d, u, s"),
        ] {
            for process in ["u u~ > z g", "e+ e- > u u~ g"] {
                let error = judge(restrict, process).unwrap_err();
                let LoopAmplitudeRefusal::AxialAnomaly {
                    boson, quarks: q, ..
                } = &error
                else {
                    panic!("{error}");
                };
                assert_eq!((boson.as_str(), q.as_str()), ("Z", quarks), "{process}");
            }
            for process in ["e+ e- > u u~", "u u~ > e+ e-", "u u~ > a g", "u u~ > d d~"] {
                judge(restrict, process).unwrap();
            }
        }
        for process in ["u u~ > z g", "e+ e- > u u~ g"] {
            judge(SMRestrict::Default, process).unwrap();
        }
    }
}

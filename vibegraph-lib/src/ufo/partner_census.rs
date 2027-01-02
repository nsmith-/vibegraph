//! A listing of the vertices of any model whose value is not simply "the coupling written
//! beside the structure as written". It asserts nothing about them: it is for reading a
//! model's exposure to the vertex-binding rule off its files, for a given param card.

use std::collections::BTreeMap;
use std::path::Path;

use num_complex::Complex64;

use super::lorentz::LorentzOp as Op;
use super::slha::ParamCard;
use super::{EvaluatedModel, UFOModel, Vertex, VertexBinding, VertexId};

/// The form of vertex the binding rule reads apart, or `None` for a neutral vertex that
/// evaluates as written and for a charged vector current.
fn class_of(model: &UFOModel, v: &Vertex) -> Option<&'static str> {
    let fermion = |slot: usize| model.particle(v.particles[slot]).spin == 2;
    let fermions = (0..v.particles.len()).filter(|&s| fermion(s)).count();
    let neutral = model.antiparticle_slots(v, v).is_some();
    let terms: Vec<_> = (v.couplings.keys())
        .flat_map(|&(_, l)| &model.lorentz_struct(v.lorentz[l]).expr)
        .collect();
    let any = |f: &dyn Fn(&Op) -> bool| terms.iter().any(|t| t.ops.iter().any(f));
    let fermion_momentum =
        any(&|op| matches!(*op, Op::P { leg, .. } if usize::try_from(leg).is_ok_and(&fermion)));
    let slashed = terms.iter().any(|t| {
        let gammas = t.ops.iter().filter(|op| matches!(op, Op::Gamma { .. }));
        gammas.count() == 1 && t.ops.iter().any(|op| matches!(op, Op::P { .. }))
    });
    let scalar = v.particles.iter().any(|&p| model.particle(p).spin == 1);
    match (neutral, fermions) {
        (true, 2) if fermion_momentum => Some("neutral, fermion momentum"),
        (true, 2) if scalar && slashed => Some("neutral, p-slash beside a scalar"),
        (true, _) => None,
        (false, 0) => Some("charged, bosons only"),
        (false, 2) if fermion_momentum => Some("charged, fermion momentum"),
        (false, 2) if any(&|op| matches!(op, Op::Sigma { .. })) => Some("charged, Sigma"),
        (false, 2) if !terms.iter().all(|t| has_gamma(&t.ops)) => Some("charged, Yukawa"),
        (false, 2) => None,
        (false, _) => Some("charged, contact of four fermions"),
    }
}

fn has_gamma(ops: &[Op]) -> bool {
    ops.iter().any(|op| matches!(op, Op::Gamma { .. }))
}

/// Lists, for each model directory of `VG_MODEL_DIRS` (separated by `:`) at the values of
/// the param card `VG_PARAM_CARD` (the model's defaults without it) and under the restrict
/// card `VG_RESTRICT_CARD`, the vertices of each [`class_of`], with
///
/// - `zero`: every coupling the vertex reads is zero at the card;
/// - `same`: it reads another coupling, of the value of its own;
/// - `DIFFERS`: what it reads is not its own coupling's value, or, for the neutral classes,
///   it is non-zero, its structure being what the rule changes;
/// - `REFUSED`: it has no value, and a process that reaches it does not compile.
///
/// The closing line counts them per class. `VG_SUMMARY=1` prints that line alone.
#[test]
#[ignore = "a listing for the models VG_MODEL_DIRS names; it checks nothing"]
fn list_vertices_read_through_their_partners() {
    let var = |name: &str| std::env::var(name).ok();
    let dirs = var("VG_MODEL_DIRS").expect("VG_MODEL_DIRS names the model directories");
    let card = var("VG_PARAM_CARD").map_or_else(ParamCard::default, |path| {
        ParamCard::from_file(Path::new(&path)).expect("the param card parses")
    });
    let restrict = var("VG_RESTRICT_CARD");
    for dir in dirs.split(':') {
        let name = Path::new(dir).file_name().unwrap().to_string_lossy();
        let model = match UFOModel::load(Path::new(dir), restrict.as_deref().map(Path::new)) {
            Ok(model) => model,
            Err(e) => {
                println!("MODEL {name}: does not load: {e}");
                continue;
            }
        };
        let ev = EvaluatedModel::evaluate_at(model.clone(), &card);
        let mut count: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for (i, (vertex, v)) in model.vertices.iter().enumerate() {
            if !v.is_physical(&model.particles) {
                continue;
            }
            let Some(class) = class_of(&model, v) else {
                continue;
            };
            let zero = |z: Complex64| z.norm() == 0.0;
            let verdict = match model.vertex_binding(VertexId(i)) {
                Err(_) => "REFUSED",
                Ok(VertexBinding::Partners(terms)) => {
                    if terms.iter().all(|t| zero(ev.coupling(t.coupling))) {
                        "zero"
                    } else {
                        "DIFFERS"
                    }
                }
                Ok(VertexBinding::Own(bound)) => {
                    let pairs: Vec<_> = bound
                        .iter()
                        .map(|(key, b)| {
                            let read = ev.coupling(b.id) * f64::from(b.sign);
                            (ev.coupling(v.couplings[key]), read)
                        })
                        .collect();
                    if pairs.iter().all(|&(own, read)| zero(own) && zero(read)) {
                        "zero"
                    } else if class.starts_with("neutral")
                        || pairs.iter().any(|&(own, read)| {
                            (own - read).norm() > 1e-9 * own.norm().max(read.norm())
                        })
                    {
                        "DIFFERS"
                    } else {
                        "same"
                    }
                }
            };
            *count.entry((class, verdict)).or_default() += 1;
            if var("VG_SUMMARY").is_none() {
                let legs: Vec<_> = (v.particles.iter())
                    .map(|&p| model.particle(p).name.as_str())
                    .collect();
                println!("  {verdict:<8} {class}: {vertex} [{}]", legs.join(" "));
            }
        }
        println!("MODEL {name}: {count:?}");
    }
}

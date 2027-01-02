//! A listing of the vertices of any model whose value is not simply "the coupling written
//! beside the structure as written". It asserts nothing about them: it is for reading a
//! model's exposure to the vertex-binding rule off its files, for a given param card.

use std::collections::BTreeMap;
use std::path::Path;

use num_complex::Complex64;

use super::lorentz::{LorentzOp as Op, LorentzStructure};
use super::partner;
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

/// A charged contact's value: per colour structure and normal form, the coefficient.
type ContactValue = BTreeMap<(usize, String), Complex64>;

/// Adds `coupling` times `structure` to `value`, in the normal form.
fn add(value: &mut ContactValue, colour: usize, structure: &LorentzStructure, coupling: Complex64) {
    let slots: Vec<usize> = (0..structure.spins.len()).collect();
    let (form, sign) = partner::chain_form(structure, &slots, false).expect("a normal form");
    for (element, n) in form {
        let z = coupling * f64::from(sign) * n as f64 * 1e-9;
        *value.entry((colour, format!("{element:?}"))).or_default() += z;
    }
}

/// `structure` as a contact evaluated with its own coupling reads it: a chain of two gammas
/// or a `Sigma` keeps the chirality of the vertex matched, which is the other one of its
/// Hermitian partner's, and a `Gamma5` alone on a chain the sign.
fn with_its_own_chirality(structure: &LorentzStructure) -> LorentzStructure {
    let mut out = structure.clone();
    for term in &mut out.expr {
        let gammas = term.ops.iter().filter(|op| matches!(op, Op::Gamma { .. }));
        let tensor =
            gammas.count() == 4 || term.ops.iter().any(|op| matches!(op, Op::Sigma { .. }));
        let bare = !has_gamma(&term.ops) && !tensor;
        for op in &mut term.ops {
            *op = match *op {
                Op::ProjM { i, j } if tensor => Op::ProjP { i, j },
                Op::ProjP { i, j } if tensor => Op::ProjM { i, j },
                Op::Gamma5 { i, j } => {
                    if tensor || bare {
                        term.coeff = -term.coeff;
                    }
                    Op::Gamma5 { i, j }
                }
                ref other => other.clone(),
            };
        }
    }
    out
}

/// Lists, for each model directory of `VG_MODEL_DIRS`, the external parameters that move a
/// charged contact of four fermions, each alone at 1: in how many vertices the value with the
/// Hermitian partner's coupling is that of the vertex's own coupling, in how many it is its
/// negative, and in how many another one, with how the two differ in the first of those.
#[test]
#[ignore = "a listing for the models VG_MODEL_DIRS names; it checks nothing"]
fn list_contact_operators_the_partner_changes() {
    let dirs = std::env::var("VG_MODEL_DIRS").expect("VG_MODEL_DIRS names the model directories");
    for dir in dirs.split(':') {
        let model = UFOModel::load(Path::new(dir), None).expect("the model loads");
        let base = EvaluatedModel::from_model(model.clone());
        let contacts: Vec<(&String, &Vertex, VertexBinding)> = model
            .vertices
            .iter()
            .enumerate()
            .filter(|(_, (_, v))| {
                v.is_physical(&model.particles)
                    && class_of(&model, v) == Some("charged, contact of four fermions")
            })
            .filter_map(|(i, (name, v))| {
                let binding = model.vertex_binding(VertexId(i)).ok()?;
                Some((name, v, binding))
            })
            .collect();
        let mut classes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for p in model.params.free_externals() {
            let at = |x: f64| {
                let mut ev = base.clone();
                ev.recompute(&p.name, Complex64::new(x, 0.0)).unwrap();
                ev
            };
            let (one, none) = (at(1.0), at(0.0));
            let coupling = |id| one.coupling(id) - none.coupling(id);
            // A scale or an input of the electroweak scheme has no value at zero.
            if contacts
                .iter()
                .flat_map(|(_, v, _)| v.couplings.values())
                .any(|&g| !coupling(g).is_finite())
            {
                println!("  skipped {}: no finite value at zero", p.name);
                continue;
            }
            let [mut same, mut minus, mut other] = [0; 3];
            let mut example = String::new();
            let mut largest: f64 = 0.0;
            for (name, v, binding) in &contacts {
                let (mut own, mut new) = (ContactValue::new(), ContactValue::new());
                if v.couplings.values().all(|&g| coupling(g).norm() == 0.0) {
                    continue;
                }
                for (&(colour, l), &g) in &v.couplings {
                    let structure = with_its_own_chirality(model.lorentz_struct(v.lorentz[l]));
                    add(&mut own, colour, &structure, coupling(g));
                }
                match binding {
                    VertexBinding::Own(bound) => {
                        for (&(colour, l), b) in bound {
                            let g = coupling(b.id) * f64::from(b.sign);
                            add(&mut new, colour, model.lorentz_struct(v.lorentz[l]), g);
                        }
                    }
                    VertexBinding::Partners(terms) => {
                        for t in terms {
                            add(&mut new, t.color_idx, &t.structure, coupling(t.coupling));
                        }
                    }
                }
                let size = new.values().map(|z| z.norm()).fold(0.0, f64::max);
                let change = new.keys().chain(own.keys()).map(|k| {
                    let [a, b] = [&new, &own].map(|m| m.get(k).copied().unwrap_or_default());
                    (a - b).norm() / size
                });
                largest = change.fold(largest, f64::max);
                let equal = |sign: f64| {
                    new.keys().chain(own.keys()).all(|k| {
                        let [a, b] = [&new, &own].map(|m| m.get(k).copied().unwrap_or_default());
                        (a - b * sign).norm() <= 1e-9 * size
                    })
                };
                if equal(1.0) {
                    same += 1;
                } else if equal(-1.0) {
                    minus += 1;
                } else {
                    other += 1;
                    if example.is_empty() {
                        example = format!("{name}: {own:?} -> {new:?}");
                    }
                }
            }
            if same + minus + other > 0 {
                let class = match (minus, other) {
                    (0, 0) => "same",
                    (_, 0) => "minus",
                    _ => "other",
                };
                println!(
                    "  {class} {} same {same} minus {minus} other {other} change {largest:.2e} {example}",
                    p.name
                );
                classes.entry(class).or_default().push(p.name.clone());
            }
        }
        println!("MODEL {dir}");
        for (class, names) in classes {
            println!("  {class} {}: {}", names.len(), names.join(" "));
        }
    }
}

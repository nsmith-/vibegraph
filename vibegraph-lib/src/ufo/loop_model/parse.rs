//! Reading of the files a loop UFO adds to a tree-level one, up to names: no
//! reference is resolved here.

use std::collections::BTreeMap;

use rustpython_parser::ast;
use serde::{Deserialize, Serialize};

use super::LoopModelError;
use crate::ufo::ast_util::{
    call_func_name, constructor_calls, extract_attr, extract_int, extract_name, extract_str,
    extract_string, get_kwarg, named_assignments, parse_stmts, Fields, UniqueNames,
};
use crate::ufo::expr::{parse_loop_expr, Expr};
use crate::ufo::functions::FunctionLibrary;

/// A particle of a loop content: a `P.<variable>` reference, the bare variable
/// (inside `particles.py`) or a PDG code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) enum ParticleRef {
    Variable(String),
    Pdg(i64),
}

/// `loop_particles`: groups, each a list of alternatives, each a list of
/// particles.
pub(super) type RawGroups = Vec<Vec<Vec<ParticleRef>>>;

/// A `value` field: one string, or a string per power of `ε`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) enum RawValue {
    Single(Expr),
    /// `(double pole, single pole, finite)`.
    Series([Option<Expr>; 3]),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct RawCtParameter {
    pub(super) variable: String,
    pub(super) name: String,
    pub(super) value: RawValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct RawCtCoupling {
    pub(super) variable: String,
    pub(super) name: String,
    pub(super) value: RawValue,
    pub(super) orders: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct RawCtVertex {
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) particles: Vec<String>,
    pub(super) color: Vec<String>,
    pub(super) lorentz: Vec<String>,
    pub(super) groups: RawGroups,
    pub(super) couplings: Vec<((usize, usize, usize), Vec<String>)>,
}

/// What `particles.py` attaches to one particle variable after defining it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct RawParticleLoops {
    pub(super) groups: Option<RawGroups>,
    /// `(powers of the coupling orders, then the group index) → CTParam variable`.
    pub(super) counterterm: Vec<(Vec<usize>, String)>,
}

const LOOP_PARTICLES: &str =
    "a list of groups, each a list of loop contents, each a list of particles";

fn stmts(file: &'static str, src: &str) -> Result<Vec<ast::Stmt>, LoopModelError> {
    parse_stmts(src).map_err(|e| LoopModelError::Syntax {
        file,
        cause: e.to_string(),
    })
}

fn list(expr: &ast::Expr) -> Option<&[ast::Expr]> {
    match expr {
        ast::Expr::List(ast::ExprList { elts, .. }) => Some(elts),
        _ => None,
    }
}

fn index(expr: &ast::Expr) -> Option<usize> {
    usize::try_from(extract_int(expr)?).ok()
}

fn index_tuple(expr: &ast::Expr) -> Option<Vec<usize>> {
    let ast::Expr::Tuple(ast::ExprTuple { elts, .. }) = expr else {
        return None;
    };
    elts.iter().map(index).collect()
}

/// `module.<name>`, as `name`.
fn reference(expr: &ast::Expr, module: &str) -> Option<String> {
    extract_attr(expr)
        .filter(|(m, _)| *m == module)
        .map(|(_, name)| name.to_owned())
}

fn references(expr: &ast::Expr, module: &str) -> Option<Vec<String>> {
    list(expr)?.iter().map(|e| reference(e, module)).collect()
}

fn groups(expr: &ast::Expr) -> Option<RawGroups> {
    let particle = |e: &ast::Expr| match extract_int(e) {
        Some(pdg) => Some(ParticleRef::Pdg(pdg)),
        None => reference(e, "P")
            .or_else(|| extract_name(e).map(str::to_owned))
            .map(ParticleRef::Variable),
    };
    let content = |e: &ast::Expr| list(e)?.iter().map(particle).collect();
    let group = |e: &ast::Expr| list(e)?.iter().map(content).collect();
    list(expr)?.iter().map(group).collect()
}

/// The `value` of a counterterm coupling or parameter. The keys of a
/// dictionary are powers of `ε`; a power other than `0`, `-1` and `-2` has no
/// place in a one-loop series and is refused.
fn value(
    fields: &Fields<'_>,
    object: &str,
    library: &FunctionLibrary,
) -> Result<RawValue, LoopModelError> {
    const EXPECTED: &str =
        "a string, or a dictionary from the powers 0, -1 and -2 of epsilon to strings";
    let malformed = || fields.malformed("value", EXPECTED);
    let expression = |text: &str| {
        parse_loop_expr(text)
            .map(|e| library.resolve(e))
            .map_err(|e| LoopModelError::Expression {
                object: object.to_owned(),
                cause: e.to_string(),
            })
    };
    let given = fields.required("value")?;
    if let Some(text) = extract_string(given) {
        return Ok(RawValue::Single(expression(&text)?));
    }
    let ast::Expr::Dict(ast::ExprDict { keys, values, .. }) = given else {
        return Err(malformed().into());
    };
    let mut series = [None, None, None];
    for (key, text) in keys.iter().zip(values) {
        let slot = match key.as_ref().and_then(extract_int) {
            Some(-2) => 0,
            Some(-1) => 1,
            Some(0) => 2,
            _ => return Err(malformed().into()),
        };
        let text = extract_string(text).ok_or_else(malformed)?;
        if series[slot].replace(expression(&text)?).is_some() {
            return Err(malformed().into());
        }
    }
    Ok(RawValue::Series(series))
}

pub(super) fn ct_parameters(
    src: &str,
    library: &FunctionLibrary,
) -> Result<Vec<RawCtParameter>, LoopModelError> {
    let stmts = stmts("CT_parameters.py", src)?;
    let mut seen = UniqueNames::new("counterterm parameter");
    let mut out = Vec::new();
    for (variable, keywords) in constructor_calls(&stmts, "CTParameter") {
        let fields = Fields::new("counterterm parameter", variable, keywords);
        let name = fields.str("name")?;
        seen.insert(variable, &name)?;
        out.push(RawCtParameter {
            variable: variable.to_owned(),
            value: value(&fields, variable, library)?,
            name,
        });
    }
    Ok(out)
}

pub(super) fn ct_couplings(
    src: &str,
    library: &FunctionLibrary,
) -> Result<Vec<RawCtCoupling>, LoopModelError> {
    const ORDER: &str = "a dictionary from coupling order names to integers";
    let stmts = stmts("CT_couplings.py", src)?;
    let mut seen = UniqueNames::new("counterterm coupling");
    let mut out = Vec::new();
    for (variable, keywords) in constructor_calls(&stmts, "Coupling") {
        let fields = Fields::new("counterterm coupling", variable, keywords);
        let name = fields.str("name")?;
        seen.insert(variable, &name)?;
        let ast::Expr::Dict(ast::ExprDict { keys, values, .. }) = fields.required("order")? else {
            return Err(fields.malformed("order", ORDER).into());
        };
        let orders = keys
            .iter()
            .zip(values)
            .map(|(k, v)| Some((extract_str(k.as_ref()?)?.to_owned(), extract_int(v)?)))
            .collect::<Option<_>>()
            .ok_or_else(|| fields.malformed("order", ORDER))?;
        out.push(RawCtCoupling {
            variable: variable.to_owned(),
            value: value(&fields, variable, library)?,
            name,
            orders,
        });
    }
    Ok(out)
}

pub(super) fn ct_vertices(src: &str) -> Result<Vec<RawCtVertex>, LoopModelError> {
    const COUPLINGS: &str = "a dictionary from (colour, lorentz, loop group) index triples to \
                             `C.<name>` references";
    let stmts = stmts("CT_vertices.py", src)?;
    let mut seen = UniqueNames::new("counterterm vertex");
    let mut out = Vec::new();
    // `CTVertex.require_args` (`loop_sm/object_library.py`) lists all seven
    // fields.
    for (variable, keywords) in constructor_calls(&stmts, "CTVertex") {
        let fields = Fields::new("counterterm vertex", variable, keywords);
        let name = fields.str("name")?;
        seen.insert(variable, &name)?;
        let ast::Expr::Dict(ast::ExprDict { keys, values, .. }) = fields.required("couplings")?
        else {
            return Err(fields.malformed("couplings", COUPLINGS).into());
        };
        let couplings = keys
            .iter()
            .zip(values)
            .map(|(key, value)| {
                let key = index_tuple(key.as_ref()?)?;
                let &[color, lorentz, group] = key.as_slice() else {
                    return None;
                };
                let members =
                    references(value, "C").or_else(|| Some(vec![reference(value, "C")?]))?;
                Some(((color, lorentz, group), members))
            })
            .collect::<Option<_>>()
            .ok_or_else(|| fields.malformed("couplings", COUPLINGS))?;
        out.push(RawCtVertex {
            name,
            kind: fields.str("type")?,
            particles: references(fields.required("particles")?, "P")
                .ok_or_else(|| fields.malformed("particles", "a list of `P.<name>` references"))?,
            color: list(fields.required("color")?)
                .and_then(|l| l.iter().map(extract_string).collect())
                .ok_or_else(|| fields.malformed("color", "a list of strings"))?,
            lorentz: references(fields.required("lorentz")?, "L")
                .ok_or_else(|| fields.malformed("lorentz", "a list of `L.<name>` references"))?,
            groups: groups(fields.required("loop_particles")?)
                .ok_or_else(|| fields.malformed("loop_particles", LOOP_PARTICLES))?,
            couplings,
        });
    }
    Ok(out)
}

/// The `<variable>.loop_particles = ...` and `<variable>.counterterm = ...`
/// assignments of `particles.py`, by particle variable.
///
/// UFO's `Particle` also takes both as constructor arguments. MadGraph copies
/// neither onto the antiparticle and no model read here uses the form, so it is
/// refused.
pub(super) fn particle_loops(
    src: &str,
) -> Result<BTreeMap<String, RawParticleLoops>, LoopModelError> {
    const FILE: &str = "particles.py";
    const COUNTERTERM: &str = "a dictionary from tuples of integers to `CTParam.<name>.value`";
    let stmts = stmts(FILE, src)?;
    for (variable, value) in named_assignments(&stmts) {
        let ast::Expr::Call(ast::ExprCall { func, keywords, .. }) = value else {
            continue;
        };
        if call_func_name(func) != Some("Particle") {
            continue;
        }
        let fields = Fields::new("particle", variable, keywords);
        for field in ["loop_particles", "counterterm"] {
            if get_kwarg(keywords, field).is_some() {
                return Err(fields
                    .malformed(field, "assigned after the particle's definition")
                    .into());
            }
        }
    }

    let mut out: BTreeMap<String, RawParticleLoops> = BTreeMap::new();
    for stmt in &stmts {
        let ast::Stmt::Assign(ast::StmtAssign { targets, value, .. }) = stmt else {
            continue;
        };
        let [ast::Expr::Attribute(ast::ExprAttribute {
            value: object,
            attr,
            ..
        })] = targets.as_slice()
        else {
            continue;
        };
        let Some(variable) = extract_name(object) else {
            continue;
        };
        let fields = Fields::new("particle", variable, &[]);
        match attr.as_str() {
            "loop_particles" => {
                let groups = groups(value)
                    .ok_or_else(|| fields.malformed("loop_particles", LOOP_PARTICLES))?;
                out.entry(variable.to_owned()).or_default().groups = Some(groups);
            }
            "counterterm" => {
                let ast::Expr::Dict(ast::ExprDict { keys, values, .. }) = value.as_ref() else {
                    return Err(fields.malformed("counterterm", COUNTERTERM).into());
                };
                let entries = keys
                    .iter()
                    .zip(values)
                    .map(|(key, value)| {
                        let ast::Expr::Attribute(ast::ExprAttribute { value, attr, .. }) = value
                        else {
                            return None;
                        };
                        let parameter = reference(value, "CTParam")?;
                        (attr.as_str() == "value")
                            .then_some(())
                            .and_then(|()| Some((index_tuple(key.as_ref()?)?, parameter)))
                    })
                    .collect::<Option<_>>()
                    .ok_or_else(|| fields.malformed("counterterm", COUNTERTERM))?;
                out.entry(variable.to_owned()).or_default().counterterm = entries;
            }
            _ => {}
        }
    }
    Ok(out)
}

/// `(name, perturbative_expansion)` of each `CouplingOrder`, in file order; `0`
/// where the field is absent, its default in UFO's `object_library.py`.
pub(super) fn perturbative_expansions(src: &str) -> Result<Vec<(String, u32)>, LoopModelError> {
    let stmts = stmts("coupling_orders.py", src)?;
    constructor_calls(&stmts, "CouplingOrder")
        .map(|(variable, keywords)| {
            let fields = Fields::new("coupling order", variable, keywords);
            let loops = fields
                .optional("perturbative_expansion")
                .map_or(Ok(0), |e| {
                    index(e).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| {
                        fields.malformed("perturbative_expansion", "a non-negative integer")
                    })
                })?;
            Ok((fields.str("name")?, loops))
        })
        .collect()
}

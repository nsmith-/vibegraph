//! The counterterm content of a loop UFO, layered over its tree-level model.
//!
//! A UFO written for MadLoop adds `CT_vertices.py`, `CT_couplings.py` and
//! `CT_parameters.py` to the tree-level files, and attaches wavefunction
//! counterterms to the particles of `particles.py`. A [`UFOModel`] reads none
//! of them; a [`LoopModel`] is that model plus this content.
//!
//! # Normalisation
//!
//! A counterterm coupling is a [`Laurent`] series in `ε`, `D = 4 − 2ε`, that
//! enters an amplitude exactly as a tree coupling does. Its `g²/(16π²)` is
//! written out in the model's own expressions, so no loop factor is to be
//! applied to it. The series multiplies
//!
//! ```text
//! (4π)^ε r_Γ = (4π)^ε / Γ(1−ε) + O(ε³),   μ^{2ε} set to one at μ = MU_R,
//! ```
//!
//! where `r_Γ` is the one of [`crate::oneloop`]. So a counterterm
//! diagram adds, coefficient by coefficient, to a loop diagram written with the
//! same Feynman rules and that module's integrals at `μ² = MU_R²`, whose measure
//! `∫ d^D q/(2π)^D` is then `i/(16π²)` times the integral's.
//!
//! The files do not state this; it is what MadGraph does with them. Its
//! `CT_interface.inc` (`madgraph/iolibs/template_files/loop_optimized/`)
//! multiplies the reduction's finite part and `1/ε`, `1/ε²` coefficients by
//! `1/(16π²)`, evaluated at `MU_R**2`, and the counterterm amplitudes are added
//! to the same three numbers as they are. The scalar integrals behind the
//! reduction have `(4π)^ε r_Γ` divided out (OneLOop's normalisation), and the
//! resulting expansion is the one of `V` in arXiv:1103.0621, Appendix A. There
//! is one `ε` for ultraviolet and infrared poles: an on-shell massive quark's
//! wavefunction constant holds both.
//!
//! `G` is renormalised in the MS-bar scheme with the massive quarks decoupled
//! at zero momentum: a light flavour contributes a pure pole, a massive one a
//! finite `ln(m²/MU_R²)` besides.
//!
//! # Loop content
//!
//! Each coupling of a counterterm vertex belongs to a *group* of loop contents,
//! and stands for the counterterm of **one** content of the group. A group of
//! three light flavours with one coupling therefore counts three times, or
//! once per flavour that the process lets into its loops; see
//! [`CtVertex::terms`]. A content lists field species, not lines: gluon and
//! ghost loops are both under the gluon.
//!
//! How a term attaches to diagrams depends on [`CtKind`] and is not decided
//! here.

mod laurent_expr;
mod parse;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

use indexmap::IndexMap;
use num_complex::Complex64;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use self::laurent_expr::LaurentExpr;
use self::parse::{
    ParticleRef, RawCtCoupling, RawCtParameter, RawCtVertex, RawGroups, RawParticleLoops, RawValue,
};
use super::ast_util::FieldError;
use super::color::{self, ColorExpr};
use super::functions::{check_loop_functions, FunctionLibrary, FunctionLibraryError};
use super::lorentz::LorentzId;
use super::particles::ParticleId;
use super::{refuse_conditional_definitions, EvaluatedModel, UFOModel, UfoError};
use crate::oneloop::laurent::Laurent;

/// Name of the renormalisation scale among a loop UFO's parameters.
const MU_R: &str = "MU_R";
/// Name of the regularisation-scheme switch among a loop UFO's parameters.
const LHV: &str = "lhv";

/// Why a model's loop content cannot be read.
#[derive(Debug, Error)]
pub enum LoopModelError {
    #[error(
        "the model at {path} has no CT_vertices.py: it is a tree-level model, with no \
         counterterms to compute a loop amplitude with"
    )]
    NoLoopContent { path: String },
    #[error(transparent)]
    Ufo(#[from] UfoError),
    #[error("failed to parse {file}: {cause}")]
    Syntax { file: &'static str, cause: String },
    #[error(transparent)]
    Field(#[from] FieldError),
    #[error(transparent)]
    FunctionLibrary(#[from] FunctionLibraryError),
    #[error("the value of '{object}' does not parse: {cause}")]
    Expression { object: String, cause: String },
    #[error("'{object}' refers to {what} '{name}', which the model does not define")]
    UnknownReference {
        object: String,
        what: &'static str,
        name: String,
    },
    #[error("'{object}': {field} index {index} is out of range, {len} given")]
    IndexOutOfRange {
        object: String,
        field: &'static str,
        index: usize,
        len: usize,
    },
    #[error("counterterm vertex '{vertex}': colour structure '{structure}': {cause}")]
    Color {
        vertex: String,
        structure: String,
        cause: String,
    },
    #[error(
        "counterterm coupling '{coupling}' is not linear in the counterterm parameters, so it \
         has no value order by order in epsilon"
    )]
    NonLinear { coupling: String },
    #[error(
        "counterterm parameter '{0}' has a single string as its value, not a dictionary over \
         the powers of epsilon"
    )]
    NotASeries(String),
}

/// Why a [`LoopModel`] has no value at the given inputs.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum LoopEvaluationError {
    #[error("the renormalisation scale must be positive and finite, not {0}")]
    Scale(f64),
    #[error("the model has no parameter '{0}' to set")]
    MissingParameter(&'static str),
    #[error("the model's restriction locks '{0}' to zero")]
    LockedParameter(&'static str),
    #[error("the parameter values are of a different model than the counterterms")]
    DifferentModel,
}

/// The `type` of a counterterm vertex.
///
/// What MadGraph does with each (`set_LoopCT_vertices` and `set_Born_CT` in
/// `madgraph/loop/loop_diagram_generation.py`):
///
/// * `R2` and `UVmass` go with a loop whose attached legs are the vertex's
///   particles **and** whose species are the coupling's content, once however
///   many diagrams share the two;
/// * `UVloop` goes with any loop with those legs; its contents only say which
///   processes it is absent from;
/// * `UVtree` is an insertion in a tree diagram;
/// * `UV` is read as `UVmass` for a two-point vertex of one self-conjugate
///   particle and as `UVloop` otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CtKind {
    /// Rational terms of the `(D−4)`-dimensional numerator.
    R2,
    Uv,
    UvMass,
    UvLoop,
    UvTree,
    /// Any other string, as the file gives it.
    Other(String),
}

impl CtKind {
    fn new(kind: String) -> Self {
        match kind.as_str() {
            "R2" => CtKind::R2,
            "UV" => CtKind::Uv,
            "UVmass" => CtKind::UvMass,
            "UVloop" => CtKind::UvLoop,
            "UVtree" => CtKind::UvTree,
            _ => CtKind::Other(kind),
        }
    }
}

/// The field species running in a loop, as the absolute values of their PDG
/// codes. Empty where the model ties the counterterm to no species.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LoopSpecies(BTreeSet<i64>);

impl LoopSpecies {
    pub fn species(&self) -> &BTreeSet<i64> {
        &self.0
    }
}

/// The field species a calculation lets into its loops.
///
/// Ghosts need no entry: a counterterm that stands for a ghost loop is under
/// the gluon. Leaving species out is MadGraph's `/ t b` in a process string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopParticles(BTreeSet<i64>);

impl LoopParticles {
    /// The species with these PDG codes; a code and its negative are one.
    pub fn only(pdg_codes: impl IntoIterator<Item = i64>) -> Self {
        LoopParticles(pdg_codes.into_iter().map(i64::abs).collect())
    }

    /// Every species of `model` but those with these PDG codes.
    pub fn all_but(model: &UFOModel, pdg_codes: impl IntoIterator<Item = i64>) -> Self {
        let excluded = Self::only(pdg_codes).0;
        let all = Self::only(model.particles.values().map(|p| p.pdg_code)).0;
        LoopParticles(all.difference(&excluded).copied().collect())
    }

    /// Whether every species of `content` is allowed.
    pub fn admits(&self, content: &LoopSpecies) -> bool {
        content.0.is_subset(&self.0)
    }

    fn count(&self, contents: &[LoopSpecies]) -> u32 {
        contents.iter().filter(|c| self.admits(c)).count() as u32
    }
}

/// Index of a [`CtCoupling`] in [`LoopModel::couplings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CtCouplingId(usize);

/// A coupling of `CT_couplings.py`.
#[derive(Debug, Clone, PartialEq)]
pub struct CtCoupling {
    /// Coupling-order powers, those of the loop included (`G³` is `QCD: 3`).
    pub orders: BTreeMap<String, i64>,
    pub(crate) value: LaurentExpr,
}

impl CtCoupling {
    /// Whether the coupling's expressions have an order below `ε⁰`.
    pub fn has_pole(&self) -> bool {
        self.value.has_pole()
    }
}

/// A vertex of `CT_vertices.py`.
#[derive(Debug, Clone, PartialEq)]
pub struct CtVertex {
    pub kind: CtKind,
    pub particles: Vec<ParticleId>,
    pub(crate) color: Vec<ColorExpr>,
    /// Structures of the tree-level model's `lorentz.py`.
    pub lorentz: Vec<LorentzId>,
    /// The groups of loop contents the couplings' third index runs over.
    pub loop_groups: Vec<Vec<LoopSpecies>>,
    /// `(colour index, lorentz index, loop group)` → couplings, to be summed.
    pub couplings: BTreeMap<(usize, usize, usize), Vec<CtCouplingId>>,
}

/// One coupling of a counterterm vertex under a choice of loop particles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CtTerm {
    /// Index into the vertex's colour structures.
    pub color: usize,
    /// Index into [`CtVertex::lorentz`].
    pub lorentz: usize,
    /// Index into [`CtVertex::loop_groups`].
    pub group: usize,
    pub coupling: CtCouplingId,
    /// How many contents of the group are allowed, each contributing the
    /// coupling once.
    pub multiplicity: u32,
}

impl CtVertex {
    /// The couplings some content of whose group is allowed, each with the
    /// number of such contents.
    pub fn terms<'a>(&'a self, allowed: &'a LoopParticles) -> impl Iterator<Item = CtTerm> + 'a {
        self.couplings
            .iter()
            .flat_map(move |(&(color, lorentz, group), couplings)| {
                let multiplicity = allowed.count(&self.loop_groups[group]);
                couplings.iter().map(move |&coupling| CtTerm {
                    color,
                    lorentz,
                    group,
                    coupling,
                    multiplicity,
                })
            })
            .filter(|term| term.multiplicity > 0)
    }
}

/// A wavefunction counterterm of a particle: `½ δZ` for some loop contents,
/// i.e. the factor one external leg of the particle multiplies the tree
/// amplitude by.
#[derive(Debug, Clone, PartialEq)]
pub struct WavefunctionCt {
    /// The coupling orders whose loops it renormalises, with their number.
    pub loops: BTreeMap<String, u32>,
    /// The contents it is the counterterm of, one each.
    pub contents: Vec<LoopSpecies>,
    /// Index into [`LoopModel::parameters`].
    parameter: usize,
}

/// The loop content of a UFO directory as its files state it: every reference is still a
/// name, so it depends on no tree-level model and no restriction. [`LoopModel::over`]
/// resolves it.
///
/// It holds no map without an order, so its serialized form is the same in every process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedLoopContent {
    parameters: Vec<RawCtParameter>,
    couplings: Vec<RawCtCoupling>,
    vertices: Vec<RawCtVertex>,
    /// By particle variable.
    particles: BTreeMap<String, RawParticleLoops>,
    /// `perturbative_expansion` of every coupling order, in file order.
    orders: Vec<(String, u32)>,
}

impl ParsedLoopContent {
    /// Parse the counterterm files of the model at `path`.
    ///
    /// # Errors
    ///
    /// [`LoopModelError::NoLoopContent`] for a model without `CT_vertices.py`.
    pub fn parse(path: &Path) -> Result<Self, LoopModelError> {
        Self::from_sources(&Sources::read(path)?)
    }

    fn from_sources(src: &Sources) -> Result<Self, LoopModelError> {
        refuse_conditional_definitions("CT_vertices.py", &src.vertices, "CTVertex")?;
        refuse_conditional_definitions("CT_couplings.py", &src.couplings, "Coupling")?;
        refuse_conditional_definitions("CT_parameters.py", &src.parameters, "CTParameter")?;
        let library = match &src.function_library {
            Some(text) => {
                check_loop_functions(text)?;
                FunctionLibrary::parse(text)?
            }
            None => FunctionLibrary::default(),
        };
        Ok(ParsedLoopContent {
            parameters: parse::ct_parameters(&src.parameters, &library)?,
            couplings: parse::ct_couplings(&src.couplings, &library)?,
            vertices: parse::ct_vertices(&src.vertices)?,
            particles: parse::particle_loops(&src.particles)?,
            orders: parse::perturbative_expansions(&src.coupling_orders)?,
        })
    }
}

/// A UFO model with its counterterms.
#[derive(Clone)]
pub struct LoopModel {
    model: Arc<UFOModel>,
    content: Arc<ParsedLoopContent>,
    /// By UFO `name`.
    pub vertices: IndexMap<String, CtVertex>,
    /// By UFO `name`.
    pub couplings: IndexMap<String, CtCoupling>,
    /// The values of `CT_parameters.py`, by UFO `name`.
    pub(crate) parameters: IndexMap<String, LaurentExpr>,
    /// By the absolute value of the PDG code.
    wavefunction: BTreeMap<i64, Vec<WavefunctionCt>>,
    /// The coupling orders the model has loop corrections in, with
    /// `perturbative_expansion`, their highest number of loops.
    pub perturbative_expansion: BTreeMap<String, u32>,
}

impl LoopModel {
    /// Load the model at `path`, counterterms included, under a restriction
    /// card as [`UFOModel::load`] takes it.
    ///
    /// # Errors
    ///
    /// [`LoopModelError::NoLoopContent`] for a model without `CT_vertices.py`.
    pub fn load(path: &Path, restrict_card: Option<&Path>) -> Result<Self, LoopModelError> {
        let content = ParsedLoopContent::parse(path)?;
        Self::over(UFOModel::load(path, restrict_card)?, &content)
    }

    /// Resolve `content` over `model`, the tree-level model of the same directory under any
    /// restriction: the counterterm vertices name its particles, parameters and Lorentz
    /// structures.
    ///
    /// The amplitudes built on the result answer for evaluations of this very `model`.
    pub fn over(model: Arc<UFOModel>, content: &ParsedLoopContent) -> Result<Self, LoopModelError> {
        let parameter_index: HashMap<&str, usize> = (content.parameters.iter().enumerate())
            .map(|(i, p)| (p.variable.as_str(), i))
            .collect();
        let mut parameters = IndexMap::new();
        for raw in content.parameters.iter().cloned() {
            let RawValue::Series([double_pole, single_pole, finite]) = raw.value else {
                return Err(LoopModelError::NotASeries(raw.variable));
            };
            let value = LaurentExpr {
                double_pole,
                single_pole,
                finite,
            };
            check_names(&raw.variable, &value, &model)?;
            parameters.insert(raw.name, value);
        }

        let by_name: HashMap<&str, &LaurentExpr> =
            parameters.iter().map(|(n, v)| (n.as_str(), v)).collect();
        let mut coupling_ids = HashMap::new();
        let mut couplings = IndexMap::new();
        for raw in content.couplings.iter().cloned() {
            let value = match raw.value {
                RawValue::Single(expr) => {
                    LaurentExpr::expand(&expr, &by_name).map_err(|_| LoopModelError::NonLinear {
                        coupling: raw.variable.clone(),
                    })?
                }
                RawValue::Series([double_pole, single_pole, finite]) => LaurentExpr {
                    double_pole,
                    single_pole,
                    finite,
                },
            };
            check_names(&raw.variable, &value, &model)?;
            coupling_ids.insert(raw.variable, CtCouplingId(couplings.len()));
            let orders = raw.orders;
            couplings.insert(raw.name, CtCoupling { orders, value });
        }

        let resolver = Resolver::new(&model, coupling_ids);
        let mut vertices = IndexMap::new();
        for raw in content.vertices.iter().cloned() {
            let name = raw.name.clone();
            vertices.insert(name, resolver.vertex(raw)?);
        }

        let orders = &content.orders;
        let mut wavefunction = BTreeMap::new();
        for (variable, raw) in content.particles.clone() {
            let pdg = resolver.species(&variable, &ParticleRef::Variable(variable.clone()))?;
            let groups = resolver.groups(&variable, raw.groups.unwrap_or_default())?;
            let terms = raw
                .counterterm
                .into_iter()
                .map(|(key, parameter)| {
                    wavefunction_ct(&variable, &key, &groups, orders, || {
                        parameter_index
                            .get(parameter.as_str())
                            .copied()
                            .ok_or_else(|| LoopModelError::UnknownReference {
                                object: variable.clone(),
                                what: "counterterm parameter",
                                name: parameter.clone(),
                            })
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            wavefunction.insert(pdg, terms);
        }

        Ok(LoopModel {
            vertices,
            couplings,
            parameters,
            wavefunction,
            perturbative_expansion: orders.iter().filter(|(_, n)| *n > 0).cloned().collect(),
            content: Arc::new(content.clone()),
            model,
        })
    }

    /// The tree-level model the counterterms are read over.
    pub fn model(&self) -> &Arc<UFOModel> {
        &self.model
    }

    /// What the counterterms were read from: [`over`](Self::over) makes the model of it
    /// again.
    pub fn content(&self) -> &ParsedLoopContent {
        &self.content
    }

    /// The name and definition of a coupling.
    pub fn coupling(&self, id: CtCouplingId) -> (&str, &CtCoupling) {
        let (name, coupling) = self
            .couplings
            .get_index(id.0)
            .expect("a CtCouplingId indexes the model it came from");
        (name, coupling)
    }

    /// Every counterterm coupling of a calculation with `allowed` in its loops,
    /// with the name of its vertex and the vertex ([`CtVertex::terms`]).
    pub fn select<'a>(
        &'a self,
        allowed: &'a LoopParticles,
    ) -> impl Iterator<Item = (&'a str, &'a CtVertex, CtTerm)> + 'a {
        self.vertices.iter().flat_map(move |(name, vertex)| {
            vertex
                .terms(allowed)
                .map(move |term| (name.as_str(), vertex, term))
        })
    }

    /// The wavefunction counterterms of a particle, an antiparticle having its
    /// particle's. Empty for one the model gives none: its on-shell `δZ` is
    /// zero, or the model has no loops that renormalise it.
    pub fn wavefunction(&self, particle: ParticleId) -> &[WavefunctionCt] {
        self.wavefunction
            .get(&self.model.particle(particle).pdg_code.abs())
            .map_or(&[], Vec::as_slice)
    }

    /// Evaluate every counterterm at the parameter values of `tree` with the
    /// model's `MU_R` and `lhv` replaced by `inputs`.
    ///
    /// The strong coupling is `tree`'s: a running `αs` is set there
    /// ([`EvaluatedModel::set_alpha_s`]), at the scale of the caller's choice.
    ///
    /// # Errors
    ///
    /// [`LoopEvaluationError`] if `tree` is not an evaluation of
    /// [`model`](Self::model), if the scale is not a positive number, or if the
    /// model has no such parameter. A model without `lhv` cannot change scheme:
    /// it is taken to be written in the 't Hooft–Veltman one and refuses the
    /// other.
    pub fn evaluate(
        &self,
        tree: &EvaluatedModel,
        inputs: LoopInputs,
    ) -> Result<EvaluatedLoopModel<'_>, LoopEvaluationError> {
        if !Arc::ptr_eq(tree.model(), &self.model) {
            return Err(LoopEvaluationError::DifferentModel);
        }
        if !(inputs.mu_r.is_finite() && inputs.mu_r > 0.0) {
            return Err(LoopEvaluationError::Scale(inputs.mu_r));
        }
        let mut params = tree.param_values.clone();
        let mut set = |name: &'static str, value: f64| {
            if !params.contains_key(name) {
                return Err(LoopEvaluationError::MissingParameter(name));
            }
            if self.model.params.zeros.contains(name) {
                return Err(LoopEvaluationError::LockedParameter(name));
            }
            params.insert(name.to_owned(), Complex64::new(value, 0.0));
            self.model.params.recompute(name, &mut params);
            Ok(())
        };
        match set(LHV, inputs.scheme.lhv()) {
            Err(LoopEvaluationError::MissingParameter(_))
                if inputs.scheme == RegularisationScheme::THooftVeltman => {}
            other => other?,
        }
        set(MU_R, inputs.mu_r)?;
        Ok(EvaluatedLoopModel {
            model: self,
            couplings: self
                .couplings
                .values()
                .map(|c| c.value.eval(&params))
                .collect(),
            parameters: self.parameters.values().map(|p| p.eval(&params)).collect(),
        })
    }
}

/// The dimension of the numerator algebra, which the `R2` terms depend on
/// through the switch `λ_HV` (`lhv`) of arXiv:0903.0356.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegularisationScheme {
    /// `D`-dimensional loop numerators, `λ_HV = 1`.
    THooftVeltman,
    /// Four-dimensional helicity: four-dimensional numerators, `λ_HV = 0`.
    ///
    /// Only what a model writes in terms of `lhv` follows the choice. In
    /// `loop_sm` the four-gluon `R2` vertex `V_R2RGA` does not: its gluon-loop
    /// couplings are numbers, those of `λ_HV = 1`, so an amplitude containing
    /// it is right in the other scheme only. The `UV` counterterms are the same
    /// in both, and `αs` changes meaning between the schemes by a finite
    /// renormalisation that is not applied here.
    FourDimensionalHelicity,
}

impl RegularisationScheme {
    fn lhv(self) -> f64 {
        match self {
            RegularisationScheme::THooftVeltman => 1.0,
            RegularisationScheme::FourDimensionalHelicity => 0.0,
        }
    }
}

/// What a loop amplitude depends on besides the tree-level parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopInputs {
    /// Renormalisation scale in GeV.
    pub mu_r: f64,
    pub scheme: RegularisationScheme,
}

/// The counterterms of a [`LoopModel`] at one set of parameter values, in the
/// [module's normalisation](self#normalisation).
#[derive(Clone)]
pub struct EvaluatedLoopModel<'a> {
    model: &'a LoopModel,
    couplings: Vec<Laurent>,
    parameters: Vec<Laurent>,
}

impl EvaluatedLoopModel<'_> {
    /// A coupling, for one loop content.
    pub fn coupling(&self, id: CtCouplingId) -> Laurent {
        self.couplings[id.0]
    }

    /// A selected coupling, summed over the allowed contents of its group.
    pub fn term(&self, term: &CtTerm) -> Laurent {
        self.coupling(term.coupling) * f64::from(term.multiplicity)
    }

    /// A value of `CT_parameters.py`, by UFO `name`.
    pub fn parameter(&self, name: &str) -> Option<Laurent> {
        let index = self.model.parameters.get_index_of(name)?;
        Some(self.parameters[index])
    }

    /// `½ δZ` of an external `particle` from one loop in the coupling `order`
    /// (`"QCD"`), summed over the allowed contents.
    pub fn half_delta_z(
        &self,
        particle: ParticleId,
        order: &str,
        allowed: &LoopParticles,
    ) -> Laurent {
        self.model
            .wavefunction(particle)
            .iter()
            .filter(|ct| ct.loops.iter().eq([(&order.to_owned(), &1)]))
            .fold(Laurent::ZERO, |sum, ct| {
                sum + self.parameters[ct.parameter] * f64::from(allowed.count(&ct.contents))
            })
    }
}

/// The text of the files a loop model is read from.
struct Sources {
    vertices: String,
    couplings: String,
    parameters: String,
    particles: String,
    coupling_orders: String,
    function_library: Option<String>,
}

impl Sources {
    fn read(path: &Path) -> Result<Self, LoopModelError> {
        let optional = |name: &str| match std::fs::read_to_string(path.join(name)) {
            Ok(src) => Ok(Some(src)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(cause) => Err(UfoError::Io {
                file: path.join(name).display().to_string(),
                cause,
            }),
        };
        let required = |name: &str| {
            optional(name)?.ok_or_else(|| UfoError::Io {
                file: path.join(name).display().to_string(),
                cause: std::io::ErrorKind::NotFound.into(),
            })
        };
        let Some(vertices) = optional("CT_vertices.py")? else {
            return Err(LoopModelError::NoLoopContent {
                path: path.display().to_string(),
            });
        };
        Ok(Sources {
            vertices,
            couplings: required("CT_couplings.py")?,
            parameters: optional("CT_parameters.py")?.unwrap_or_default(),
            particles: required("particles.py")?,
            coupling_orders: optional("coupling_orders.py")?.unwrap_or_default(),
            function_library: optional("function_library.py")?,
        })
    }
}

/// Refuse a value that names a parameter the tree-level model does not define.
fn check_names(object: &str, value: &LaurentExpr, model: &UFOModel) -> Result<(), LoopModelError> {
    match value.deps().into_iter().find(|n| !model.params.defines(n)) {
        Some(name) => Err(LoopModelError::UnknownReference {
            object: object.to_owned(),
            what: "parameter",
            name,
        }),
        None => Ok(()),
    }
}

/// The entry of a particle's `counterterm` under `key`: one power per coupling
/// order in the order `coupling_orders.py` defines them, then the index of the
/// group (`add_particle` in `models/import_ufo.py`).
fn wavefunction_ct(
    particle: &str,
    key: &[usize],
    groups: &[Vec<LoopSpecies>],
    orders: &[(String, u32)],
    parameter: impl FnOnce() -> Result<usize, LoopModelError>,
) -> Result<WavefunctionCt, LoopModelError> {
    let (&group, powers) = key
        .split_last()
        .filter(|(_, powers)| powers.len() == orders.len())
        .ok_or_else(|| LoopModelError::IndexOutOfRange {
            object: particle.to_owned(),
            field: "counterterm key",
            index: key.len(),
            len: orders.len() + 1,
        })?;
    let contents = groups
        .get(group)
        .ok_or_else(|| LoopModelError::IndexOutOfRange {
            object: particle.to_owned(),
            field: "loop_particles",
            index: group,
            len: groups.len(),
        })?;
    Ok(WavefunctionCt {
        loops: orders
            .iter()
            .zip(powers)
            .filter(|(_, &power)| power > 0)
            .map(|((name, _), &power)| (name.clone(), power as u32))
            .collect(),
        contents: contents.clone(),
        parameter: parameter()?,
    })
}

/// The Python variables of the objects a counterterm vertex refers to.
struct Resolver<'a> {
    model: &'a UFOModel,
    particles: HashMap<&'a str, ParticleId>,
    lorentz: HashMap<&'a str, LorentzId>,
    couplings: HashMap<String, CtCouplingId>,
}

impl<'a> Resolver<'a> {
    fn new(model: &'a UFOModel, couplings: HashMap<String, CtCouplingId>) -> Self {
        Resolver {
            model,
            particles: model
                .particles
                .values()
                .enumerate()
                .map(|(i, p)| (p.python_name.as_str(), ParticleId::from(i)))
                .collect(),
            lorentz: model
                .lorentz
                .values()
                .enumerate()
                .map(|(i, l)| (l.python_name.as_str(), LorentzId::from(i)))
                .collect(),
            couplings,
        }
    }

    fn species(&self, object: &str, particle: &ParticleRef) -> Result<i64, LoopModelError> {
        let unknown = |name: String| LoopModelError::UnknownReference {
            object: object.to_owned(),
            what: "particle",
            name,
        };
        match particle {
            ParticleRef::Variable(name) => self
                .particles
                .get(name.as_str())
                .map(|&id| self.model.particle(id).pdg_code.abs())
                .ok_or_else(|| unknown(name.clone())),
            ParticleRef::Pdg(code) => self
                .model
                .particles
                .values()
                .any(|p| p.pdg_code == *code)
                .then_some(code.abs())
                .ok_or_else(|| unknown(code.to_string())),
        }
    }

    /// An empty list is one group with one content of no species, i.e. a
    /// counterterm that is always present (`add_CTinteraction`,
    /// `models/import_ufo.py`).
    fn groups(
        &self,
        object: &str,
        groups: RawGroups,
    ) -> Result<Vec<Vec<LoopSpecies>>, LoopModelError> {
        if groups.is_empty() {
            return Ok(vec![vec![LoopSpecies::default()]]);
        }
        let content = |particles: &Vec<ParticleRef>| {
            particles
                .iter()
                .map(|p| self.species(object, p))
                .collect::<Result<_, _>>()
                .map(LoopSpecies)
        };
        groups
            .iter()
            .map(|group| group.iter().map(content).collect())
            .collect()
    }

    fn vertex(&self, raw: RawCtVertex) -> Result<CtVertex, LoopModelError> {
        let unknown = |what: &'static str, name: &str| LoopModelError::UnknownReference {
            object: raw.name.clone(),
            what,
            name: name.to_owned(),
        };
        let particles = raw
            .particles
            .iter()
            .map(|n| {
                self.particles
                    .get(n.as_str())
                    .copied()
                    .ok_or_else(|| unknown("particle", n))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let lorentz = raw
            .lorentz
            .iter()
            .map(|n| {
                self.lorentz
                    .get(n.as_str())
                    .copied()
                    .ok_or_else(|| unknown("Lorentz structure", n))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let representations: Vec<i32> = particles
            .iter()
            .map(|&id| self.model.particle(id).color)
            .collect();
        let color = raw
            .color
            .iter()
            .map(|s| {
                color::parse_and_resolve(s, &representations).map_err(|e| LoopModelError::Color {
                    vertex: raw.name.clone(),
                    structure: s.clone(),
                    cause: e.to_string(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let loop_groups = self.groups(&raw.name, raw.groups)?;

        let mut couplings: BTreeMap<_, Vec<CtCouplingId>> = BTreeMap::new();
        for (key, names) in raw.couplings {
            for (field, index, len) in [
                ("color", key.0, color.len()),
                ("lorentz", key.1, lorentz.len()),
                ("loop_particles", key.2, loop_groups.len()),
            ] {
                if index >= len {
                    return Err(LoopModelError::IndexOutOfRange {
                        object: raw.name.clone(),
                        field,
                        index,
                        len,
                    });
                }
            }
            for name in &names {
                let id = self
                    .couplings
                    .get(name)
                    .copied()
                    .ok_or_else(|| unknown("counterterm coupling", name))?;
                couplings.entry(key).or_default().push(id);
            }
        }
        Ok(CtVertex {
            kind: CtKind::new(raw.kind),
            particles,
            color,
            lorentz,
            loop_groups,
            couplings,
        })
    }
}

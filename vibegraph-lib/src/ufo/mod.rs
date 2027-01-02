pub(crate) mod ast_util;
pub(crate) mod bilinear;
pub mod bind;
#[cfg(test)]
pub(crate) mod card_classes;
pub(crate) mod color;
pub(crate) mod config_eval;
pub(crate) mod conserved;
pub(crate) mod couplings;
pub(crate) mod expr;
pub(crate) mod functions;
pub mod identity;
pub mod loaded;
pub mod lorentz;
pub mod names;
pub mod parameters;
pub mod particles;
pub(crate) mod partner;
#[cfg(test)]
mod partner_census;
pub(crate) mod propagators;
pub mod reader_version;
pub mod report;
pub mod slha;
pub mod sm;
pub(crate) mod topo;
pub(crate) mod vertices;
pub(crate) mod weighted;

use config_eval::Configuration;
use couplings::{parse_configuration, parse_couplings_with, Coupling, CouplingError, CouplingId};
use feyngraph::model::Model as TopoModel;
use functions::{FunctionLibrary, FunctionLibraryError};
use indexmap::IndexMap;
use loaded::LoadedModel;
use lorentz::{parse_lorentz, LorentzError, LorentzId, LorentzStructure};
use num_complex::Complex64;
use parameters::{parse_parameters_with_variables, ParamNature, ParameterError, ParameterSet};
use particles::{parse_particles_with, Particle, ParticleError, ParticleId};
use propagators::{parse_propagators, Propagator, PropagatorError};
use serde::{Deserialize, Serialize};
use slha::ParamCard;
use std::path::Path;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};
use thiserror::Error;
use vertices::{parse_vertices, RawVertex, UnsplitVertex, Vertex, VertexError, VertexId};

use names::{DefaultNameConflict, ParticleNames, ParticleNaming};
use topo::build_feyngraph_model;

use crate::artifact::DecayTable;

/// Every particle and antiparticle as (UFO name, PDG code).
fn particle_codes(particles: &IndexMap<String, Particle>) -> impl Iterator<Item = (&str, i64)> {
    particles.values().map(|p| (p.name.as_str(), p.pdg_code))
}

/// UFO source files [`ParsedModel::parse`] requires, in read order.
pub(crate) const REQUIRED_SOURCE_FILES: [&str; 5] = [
    "particles.py",
    "lorentz.py",
    "couplings.py",
    "parameters.py",
    "vertices.py",
];

/// UFO source files [`ParsedModel::parse`] reads when present, falling back to a
/// built-in default when absent (an unreadable one is refused).
pub(crate) const OPTIONAL_SOURCE_FILES: [&str; 4] = [
    "coupling_orders.py",
    "propagators.py",
    "configuration.py",
    "function_library.py",
];

/// The UFO source file whose presence [`ParsedModel::parse`] refuses. Its
/// `Running(...)` elements evolve parameters to the renormalization scale event by
/// event, which MadGraph applies through its RunningCoupling library
/// (`import_ufo.py`, `all_running_elements`; `export_v4.py`, `running_elements`)
/// and nothing here does.
const RUNNING_SOURCE_FILE: &str = "running.py";

/// Refuse a `ctor(...)` object that `src` defines only inside an `if` branch,
/// naming it. The branch depends on Python the loader does not run, and the
/// readers of each file see top-level definitions only. A file that does not
/// parse is left for its own reader to report.
fn refuse_conditional_definitions(
    file: &'static str,
    src: &str,
    ctor: &str,
) -> Result<(), UfoError> {
    let Ok(stmts) = ast_util::parse_stmts(src) else {
        return Ok(());
    };
    match ast_util::conditional_definitions(&stmts, ctor) {
        Some(names) => Err(UfoError::ConditionalDefinition { file, names }),
        None => Ok(()),
    }
}

/// The hierarchy MadGraph assigns when the model declares none
/// (`Model.get_order_hierarchy`, `madgraph/core/base_objects.py`): every order
/// the interactions' couplings carry (`Model.get_coupling_orders`) at 1, except
/// that a model whose orders are exactly `QCD` and `QED` weights `QED` at 2.
fn default_hierarchy(
    vertices: &IndexMap<String, Vertex>,
    couplings: &IndexMap<String, Coupling>,
) -> BTreeMap<String, u32> {
    let orders: std::collections::BTreeSet<&String> = vertices
        .values()
        .flat_map(|v| v.couplings.values())
        .flat_map(|&id| couplings[id].orders.keys())
        .collect();
    let mut hierarchy: BTreeMap<String, u32> = orders.iter().map(|o| ((*o).clone(), 1)).collect();
    if orders.iter().map(|o| o.as_str()).eq(["QCD", "QED"]) {
        hierarchy.insert("QED".to_owned(), 2);
    }
    hierarchy
}

/// Why `coupling_orders.py` cannot be read.
#[derive(Debug, Error)]
pub enum CouplingOrderError {
    #[error("Failed to parse coupling_orders.py: {0}")]
    Parse(String),
    #[error(transparent)]
    Field(#[from] ast_util::FieldError),
}

/// A model's `name → hierarchy` and `name → expansion_order` maps.
type CouplingOrders = (BTreeMap<String, u32>, BTreeMap<String, i64>);

/// `coupling_orders.py` read as MadGraph reads it: a `name → hierarchy` map and a
/// `name → expansion_order` map.
///
/// Each line of the form `VAR = CouplingOrder(name='X', expansion_order=M, hierarchy=N)`
/// contributes one entry to each. UFO's `CouplingOrder(name, expansion_order,
/// hierarchy, perturbative_expansion = 0)` (`mg5amcnlo/models/sm/object_library.py`
/// L236) has no default for the first three, so a missing `name` or `hierarchy`
/// is refused, as is any of the three in a form not read here; the fourth is
/// not stored there and not read here. A missing `expansion_order` is the one
/// absence MadGraph's import tolerates (`models/import_ufo.py`, the
/// `try`/`except AttributeError` around the `for order in all_orders` loop): it
/// sets the model's `expansion_order` only when *every* order carries one, so
/// one order without it leaves the whole map empty here too.
fn parse_coupling_orders(src: &str) -> Result<CouplingOrders, CouplingOrderError> {
    use ast_util::{constructor_calls, extract_int, parse_stmts, Fields, UniqueNames};

    let stmts = parse_stmts(src).map_err(|e| CouplingOrderError::Parse(e.to_string()))?;

    let mut hierarchy = BTreeMap::new();
    let mut expansion = BTreeMap::new();
    let mut expansion_complete = true;
    let mut seen = UniqueNames::new("coupling order");
    for (python_name, keywords) in constructor_calls(&stmts, "CouplingOrder") {
        let fields = Fields::new("coupling order", python_name, keywords);
        let name = fields.str("name")?;
        seen.insert(python_name, &name)?;
        let rank = u32::try_from(fields.int("hierarchy")?)
            .map_err(|_| fields.malformed("hierarchy", "a non-negative integer"))?;
        hierarchy.insert(name.clone(), rank);
        match fields.optional("expansion_order") {
            Some(e) => {
                let cap = extract_int(e)
                    .ok_or_else(|| fields.malformed("expansion_order", "an integer"))?;
                expansion.insert(name, cap);
            }
            None => expansion_complete = false,
        }
    }
    if !expansion_complete {
        expansion.clear();
    }
    Ok((hierarchy, expansion))
}

/// The coupling-order caps a model imposes on any process, keyed by order name.
///
/// MadGraph's `Process.check_expansion_orders`
/// (`madgraph/core/base_objects.py`, `tmp = [(k,v) for (k,v) in
/// expansion_orders.items() if 0 < v < 99]`) uses only the orders whose
/// `expansion_order` is **strictly** between 0 and 99: an order declared 0, 99 or
/// negative caps nothing at all.
pub fn expansion_order_caps(expansion_order: &BTreeMap<String, i64>) -> BTreeMap<String, u32> {
    expansion_order
        .iter()
        .filter(|(_, &v)| 0 < v && v < 99)
        .map(|(k, &v)| (k.clone(), v as u32))
        .collect()
}

/// A parameter name the model does not define.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the model has no parameter '{0}'")]
pub struct UnknownParameter(pub String);

#[derive(Debug, Error)]
pub enum UfoError {
    #[error("IO error reading UFO file '{file}': {cause}")]
    Io { file: String, cause: std::io::Error },
    #[error(
        "{file}: {names} defined only inside an `if` branch; which branch runs depends on \
         Python evaluated at import time, which the loader does not run"
    )]
    ConditionalDefinition { file: &'static str, names: String },
    #[error(
        "the model ships {path}, which makes MadGraph evolve the parameters it lists to the \
         renormalization scale of each event; vibegraph does not run any coupling but alpha_s. \
         To generate with those parameters fixed at their param-card values, remove or rename \
         the file"
    )]
    RunningParameters { path: String },
    #[error(
        "particle '{particle}' has the antiname '{antiname}', and the model has no such \
         antiparticle: an earlier vibegraph wrote this model from a UFO that names the \
         antiparticle only there, which this build reads as a model with the antiparticle in it; \
         run `vibegraph enumerate` or `vibegraph integrate` again from the proc card"
    )]
    NoAntiparticle { particle: String, antiname: String },
    #[error("Parameter parse error: {0}")]
    Parameters(#[from] ParameterError),
    #[error(transparent)]
    FunctionLibrary(#[from] FunctionLibraryError),
    #[error("Coupling parse error: {0}")]
    Couplings(#[from] CouplingError),
    #[error("Particle parse error: {0}")]
    Particles(#[from] ParticleError),
    #[error("Lorentz parse error: {0}")]
    Lorentz(#[from] LorentzError),
    #[error("Vertex parse error: {0}")]
    Vertex(#[from] VertexError),
    #[error("FeynGraph model error: {0}")]
    FeynGraph(#[from] topo::TopoError),
    #[error("Coupling order parse error: {0}")]
    CouplingOrders(#[from] CouplingOrderError),
    #[error("Propagator parse error: {0}")]
    Propagators(#[from] PropagatorError),
    #[error("particle '{particle}' has `{field} = Param.{reference}`, which parameters.py does not define")]
    UnknownParticleParameter {
        particle: String,
        field: &'static str,
        reference: String,
    },
    #[error("particle '{particle}' names propagator '{propagator}', absent from propagators.py")]
    UnknownPropagator {
        particle: String,
        propagator: String,
    },
    #[error(
        "the restrict card sets the width of particle {pdg} to Auto, which MadGraph keeps free and \
         computes at launch; a restriction's default here is a number, so give the width as a \
         number in the restrict card and as Auto in the param card (DECAY {pdg} Auto), which \
         computes it"
    )]
    RestrictAutoWidth { pdg: i32 },
    #[error(
        "the restriction card gives no value for {name} (block {block}, code {code}); MadGraph \
         refuses a restriction card that leaves out an external parameter of the model, so give \
         it a value"
    )]
    RestrictMissing {
        name: String,
        block: String,
        code: String,
    },
    #[error("the restriction card sets {name} to {value}, which is not a finite number")]
    RestrictNonFinite { name: String, value: f64 },
    #[error(
        "{path} sits beside the restriction card, and MadGraph's restriction takes the model's \
         default values from it; the loader does not read it, so remove or rename it"
    )]
    RestrictParamSibling { path: String },
    /// More than one problem with a restriction card; each is listed.
    #[error("{}", several(.0))]
    Several(Vec<UfoError>),
    #[error("unknown SM restrict variant '{variant}' (the built-in SM has: {known})")]
    UnknownSmRestrict { variant: String, known: String },
    #[error("{0}")]
    DefaultName(#[from] DefaultNameConflict),
}

fn several(errors: &[UfoError]) -> String {
    errors
        .iter()
        .map(UfoError::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// A UFO model with all topology and field/parameter/coupling information loaded.
///
/// Each collection is an `IndexMap<String, T>` preserving insertion order and
/// providing O(1) name→index and name→value lookups without a separate index map.
/// The keys are the Python variable names, except for `particles`, which is keyed
/// by the particle's UFO `name`, an antiparticle having its own entry.
#[derive(Clone)]
pub struct UFOModel {
    pub particles: IndexMap<String, Particle>,
    pub lorentz: IndexMap<String, LorentzStructure>,
    pub couplings: IndexMap<String, Coupling>,
    pub vertices: IndexMap<String, Vertex>,
    pub params: ParameterSet,
    /// FeynGraph topology model — retained for diagram-level topology queries.
    pub(crate) topo: TopoModel,
    /// Coupling order hierarchy from `coupling_orders.py` (e.g. QCD→1, QED→2).
    /// Used to compute the WEIGHTED coupling order for automatic order selection.
    pub order_hierarchy: BTreeMap<String, u32>,
    /// `expansion_order` from `coupling_orders.py`, the model's own cap on how
    /// far a process may go in each order. Read through
    /// [`expansion_order_caps`], which applies MadGraph's `0 < v < 99` rule.
    pub expansion_order: BTreeMap<String, i64>,
    /// What the automatic WEIGHTED search reads from the restricted interaction
    /// set: the cap's largest interaction WEIGHTED and the start's particle
    /// classes.
    pub(crate) weighted_search: weighted::WeightedSearchModel,
    /// The negative coupling-order powers feyngraph's vertices cannot carry.
    pub(crate) negative_orders: topo::NegativeOrders,
    /// The names a card may write for the particles; see [`names`].
    pub(crate) names: ParticleNames,
    /// The additive quantum numbers every vertex enumeration builds diagrams
    /// from conserves, read off the restricted vertex table.
    pub(crate) conserved: conserved::ConservedNumbers,
}

/// The parsed, pre-restriction UFO model data.
///
/// Holds everything that is independent of a specific restrict card and is
/// serializable — i.e. everything in [`UFOModel`] except the feyngraph `topo`
/// model (which is rebuilt by [`ParsedModel::into_model`]). Vertices are the
/// full unpruned set; parameters have not yet had a restriction baked in.
#[derive(Clone, Serialize, Deserialize)]
pub struct ParsedModel {
    pub particles: IndexMap<String, Particle>,
    pub lorentz: IndexMap<String, LorentzStructure>,
    pub couplings: IndexMap<String, Coupling>,
    pub vertices: IndexMap<String, Vertex>,
    pub params: ParameterSet,
    pub order_hierarchy: BTreeMap<String, u32>,
    pub expansion_order: BTreeMap<String, i64>,
    pub propagators: IndexMap<String, Propagator>,
}

impl ParsedModel {
    /// Parse a UFO model directory into its pre-restriction form: no vertex
    /// pruning, no topology model.
    pub fn parse(path: &Path) -> Result<Self, UfoError> {
        let read = |name: &str| -> Result<String, UfoError> {
            std::fs::read_to_string(path.join(name)).map_err(|e| UfoError::Io {
                file: path.join(name).display().to_string(),
                cause: e,
            })
        };

        let [particles_src, lorentz_src, couplings_src, params_src, vertices_src] =
            REQUIRED_SOURCE_FILES.map(read);
        let particles_src = particles_src?;
        let lorentz_src = lorentz_src?;
        let couplings_src = couplings_src?;
        let params_src = params_src?;
        let vertices_src = vertices_src?;
        // An optional file that is absent takes its default; one that is present
        // but unreadable is refused like a required one, never read as absent.
        let read_optional = |name: &str| -> Result<Option<String>, UfoError> {
            match read(name) {
                Ok(src) => Ok(Some(src)),
                Err(UfoError::Io { cause, .. }) if cause.kind() == std::io::ErrorKind::NotFound => {
                    Ok(None)
                }
                Err(e) => Err(e),
            }
        };
        let [coupling_orders_file, propagators_file, configuration_file, library_file] =
            OPTIONAL_SOURCE_FILES;

        let running = path.join(RUNNING_SOURCE_FILE);
        if running.symlink_metadata().is_ok() {
            return Err(UfoError::RunningParameters {
                path: running.display().to_string(),
            });
        }

        refuse_conditional_definitions("particles.py", &particles_src, "Particle")?;
        refuse_conditional_definitions("lorentz.py", &lorentz_src, "Lorentz")?;
        refuse_conditional_definitions("couplings.py", &couplings_src, "Coupling")?;
        refuse_conditional_definitions("vertices.py", &vertices_src, "Vertex")?;

        let library = match read_optional(library_file)? {
            Some(src) => FunctionLibrary::parse(&src)?,
            None => FunctionLibrary::default(),
        };
        let configuration: Configuration = match read_optional(configuration_file)? {
            Some(src) => parse_configuration(&src)?,
            None => Default::default(),
        };
        let (params, variables) =
            parse_parameters_with_variables(&params_src, &library, &configuration)?;
        let mut particles: IndexMap<String, Particle> =
            parse_particles_with(&particles_src, &|variable| {
                params.default_of_variable(&variables, variable)
            })?
            .into_iter()
            .map(|p| (p.name.clone(), p))
            .collect();

        let lorentz: IndexMap<String, LorentzStructure> = parse_lorentz(&lorentz_src)?
            .into_iter()
            .map(|l| (l.name.clone(), l))
            .collect();

        let couplings: IndexMap<String, Coupling> =
            parse_couplings_with(&couplings_src, &configuration, &library)?
                .into_iter()
                .map(|c| (c.name.clone(), c))
                .collect();

        // A particle's `mass = Param.<variable>` is resolved to the parameter's
        // UFO name, which is what the parameter set is keyed by.
        for particle in particles.values_mut() {
            for (field, reference) in [
                ("mass", &mut particle.mass_param),
                ("width", &mut particle.width_param),
            ] {
                match variables.get(reference.as_str()) {
                    Some(name) => *reference = name.clone(),
                    None => {
                        return Err(UfoError::UnknownParticleParameter {
                            particle: particle.name.clone(),
                            field,
                            reference: reference.clone(),
                        })
                    }
                }
            }
        }
        for coupling in couplings.values() {
            if let Some(name) = coupling.deps.iter().find(|d| !params.defines(d)) {
                return Err(CouplingError::UnknownParameter {
                    name: name.clone(),
                    coupling: coupling.python_name.clone(),
                }
                .into());
            }
        }
        let raw_vertices = parse_vertices(&vertices_src)?;
        let vertices = resolve_vertices(raw_vertices, &particles, &lorentz, &couplings)?;
        let vertices = split_vertices_by_coupling_order(vertices, &couplings)?;

        // Parse coupling_orders.py for the WEIGHTED order hierarchy and the
        // model's own per-order expansion caps. A file that is absent or
        // declares no order leaves the hierarchy to `default_hierarchy`.
        let (order_hierarchy, expansion_order) = match read_optional(coupling_orders_file)? {
            Some(src) => {
                refuse_conditional_definitions(coupling_orders_file, &src, "CouplingOrder")?;
                let (hierarchy, expansion) = parse_coupling_orders(&src)?;
                if hierarchy.is_empty() {
                    (default_hierarchy(&vertices, &couplings), expansion)
                } else {
                    (hierarchy, expansion)
                }
            }
            None => (default_hierarchy(&vertices, &couplings), BTreeMap::new()),
        };

        let propagators: IndexMap<String, Propagator> = match read_optional(propagators_file)? {
            Some(src) => {
                refuse_conditional_definitions(propagators_file, &src, "Propagator")?;
                parse_propagators(&src)?
                    .into_iter()
                    .map(|p| (p.python_name.clone(), p))
                    .collect()
            }
            None => IndexMap::new(),
        };
        for particle in particles.values() {
            if let Some(name) = &particle.propagator {
                if !propagators.contains_key(name) {
                    return Err(UfoError::UnknownPropagator {
                        particle: particle.name.clone(),
                        propagator: name.clone(),
                    });
                }
            }
        }

        Ok(ParsedModel {
            particles,
            lorentz,
            couplings,
            vertices,
            params,
            order_hierarchy,
            expansion_order,
            propagators,
        })
    }

    /// Bake a restrict card into the parsed model: lock the parameters it zeroes
    /// and drop what vanishes under them.
    ///
    /// The zeroed parameters (light masses/Yukawas, CKM mixing) are locked rather
    /// than merely set — MadGraph does this on `import model` and prunes
    /// vertices/diagrams against it, so a later param card must not revive them.
    /// See `apply_restrict`.
    ///
    /// The pruning follows the order of MadGraph's
    /// `import_ufo.RestrictModel.remove_interactions`: the vanishing *couplings*
    /// go first, then the vertices left with none, then the Lorentz structures no
    /// surviving coupling references (with the remaining coupling keys reindexed
    /// onto the shortened list). Colour structures are left alone, as MadGraph
    /// leaves them: an unreferenced one is never read, since every consumer
    /// enumerates colour structures through the coupling keys. Which couplings
    /// vanish is MadGraph's rule ([`ZeroRule`]).
    ///
    /// The card is refused, every problem listed at once ([`UfoError::Several`]): a width
    /// given as `Auto` ([`UfoError::RestrictAutoWidth`]: MadGraph keeps such a
    /// width free and computes it at launch, `import_ufo.py` `modify_autowidth`;
    /// here a restriction's default is a number, and a param card's `Auto` is
    /// what computes one); an
    /// external parameter the card gives no value for
    /// ([`UfoError::RestrictMissing`], which MadGraph refuses too); and a value
    /// that is not finite ([`UfoError::RestrictNonFinite`]). MadGraph's spellings
    /// of a free one or zero are read as `apply_restrict` describes.
    pub(crate) fn apply_restriction(&mut self, restrict_card: &ParamCard) -> Result<(), UfoError> {
        let mut problems: Vec<UfoError> = restrict_card
            .auto_widths()
            .iter()
            .map(|&pdg| UfoError::RestrictAutoWidth { pdg })
            .collect();
        for p in &self.params.externals {
            let ParamNature::External {
                lha_block,
                lha_code,
                ..
            } = &p.nature
            else {
                continue;
            };
            let name = p.name.clone();
            match restrict_card.get(lha_block, lha_code) {
                None => {
                    let auto = lha_block.eq_ignore_ascii_case("decay")
                        && lha_code
                            .first()
                            .is_some_and(|c| restrict_card.auto_widths().contains(c));
                    if !auto {
                        problems.push(UfoError::RestrictMissing {
                            name,
                            block: lha_block.clone(),
                            code: slha::code_text(lha_code),
                        });
                    }
                }
                Some(value) if !value.is_finite() => {
                    problems.push(UfoError::RestrictNonFinite { name, value });
                }
                Some(_) => {}
            }
        }
        match problems.len() {
            0 => {}
            1 => return Err(problems.remove(0)),
            _ => return Err(UfoError::Several(problems)),
        }
        self.params.apply_restrict(restrict_card);

        let restrict_values =
            evaluate_couplings_for_restrict(&self.params, &self.couplings, restrict_card);
        let rule = ZeroRule::for_couplings(restrict_values.values());

        for vertex in self.vertices.values_mut() {
            vertex
                .couplings
                .retain(|_key, coup_id| !is_zero_coupling(*coup_id, &restrict_values, rule));
        }
        self.vertices
            .retain(|_name, vertex| !vertex.couplings.is_empty());
        for vertex in self.vertices.values_mut() {
            prune_unreferenced_lorentz(vertex);
        }
        Ok(())
    }

    /// Parse the UFO directory `path` and apply its restriction.
    ///
    /// If `restrict_card` is `None`, `restrict_default.dat` in the directory is
    /// used when present, and no restriction otherwise. A `param_<x>.dat` beside
    /// the card is refused: MadGraph would take the defaults from it.
    pub(crate) fn load_restricted(
        path: &Path,
        restrict_card: Option<&Path>,
    ) -> Result<Self, UfoError> {
        let mut parsed = ParsedModel::parse(path)?;

        // Resolve the restrict card path: explicit, else restrict_default.dat if present.
        let restrict_card_path = match restrict_card {
            Some(path) => Some(path.to_path_buf()),
            None => {
                let default = path.join("restrict_default.dat");
                default.exists().then_some(default)
            }
        };

        // MadGraph's restriction takes the defaults from `param_<x>.dat` when
        // it sits beside `restrict_<x>.dat` (`restrict_model`, `import_ufo.py`:
        // the card's path with every `restrict` replaced by `param`).
        if let Some(restrict_path) = &restrict_card_path {
            let text = restrict_path.to_string_lossy();
            let sibling = text.replace("restrict", "param");
            if sibling != text && Path::new(&sibling).exists() {
                return Err(UfoError::RestrictParamSibling { path: sibling });
            }
        }
        if let Some(restrict_path) = restrict_card_path {
            let card = ParamCard::from_file(&restrict_path).map_err(|e| UfoError::Io {
                file: restrict_path.display().to_string(),
                cause: std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("restrict card parse error: {}", e),
                ),
            })?;
            parsed.apply_restriction(&card)?;
        }
        Ok(parsed)
    }

    /// Apply a restrict card and build the feyngraph topology model.
    ///
    /// With `restrict = None`, no pruning happens — the full vertex set is kept.
    pub(crate) fn into_model(mut self, restrict: Option<&ParamCard>) -> Result<UFOModel, UfoError> {
        if let Some(restrict_card) = restrict {
            self.apply_restriction(restrict_card)?;
        }

        // Build the feyngraph model using vibegraph's parsed UFO data
        let (topo, negative_orders) = build_feyngraph_model(
            &self.particles,
            &self.lorentz,
            &self.couplings,
            &self.vertices,
        )?;

        let weighted_search = {
            let interactions: Vec<weighted::Interaction<'_>> = self
                .vertices
                .values()
                .filter_map(|vertex| {
                    let coupling = vertex.couplings.values().next()?;
                    Some(weighted::Interaction {
                        pdg_codes: vertex
                            .particles
                            .iter()
                            .map(|&p| self.particles[p].pdg_code)
                            .collect(),
                        orders: &self.couplings[*coupling].orders,
                    })
                })
                .collect();
            weighted::WeightedSearchModel::new(&interactions, &self.order_hierarchy)
        };

        let names = ParticleNames::of_model(particle_codes(&self.particles));
        let conserved = conserved::ConservedNumbers::of_vertices(&self.particles, &self.vertices);
        Ok(UFOModel {
            names,
            conserved,
            particles: self.particles,
            lorentz: self.lorentz,
            couplings: self.couplings,
            vertices: self.vertices,
            params: self.params,
            topo,
            order_hierarchy: self.order_hierarchy,
            expansion_order: self.expansion_order,
            weighted_search,
            negative_orders,
        })
    }
}

impl UFOModel {
    /// The additive quantum numbers the model's vertices conserve
    /// ([`conserved`]).
    pub(crate) fn conserved_numbers(&self) -> &conserved::ConservedNumbers {
        &self.conserved
    }

    /// The vertices that survive unitary gauge, the set MadGraph's default `sm`
    /// import holds and diagram enumeration is built from.
    pub fn unitary_gauge_vertices(&self) -> impl Iterator<Item = (&String, &Vertex)> {
        self.vertices
            .iter()
            .filter(|(_, v)| v.is_physical(&self.particles))
    }

    /// Load a UFO model from a directory path.
    ///
    /// If `restrict_card` is `None`, automatically looks for `restrict_default.dat`
    /// in the UFO directory. If found, it is used for vertex pruning (zero-coupling vertices are removed).
    pub fn load(path: &Path, restrict_card: Option<&Path>) -> Result<Arc<Self>, UfoError> {
        Self::load_with_digest(path, restrict_card, ParticleNaming::default())
            .map(|(model, _)| model)
    }

    /// [`load`](Self::load), also returning the [`model_digest`](identity::model_digest) of the restricted
    /// model it built, with the particle names `naming` gives (the model's name
    /// for MadGraph's renaming being the directory's base name).
    ///
    /// Loading and identifying share one path ([`LoadedModel::from_dir`]) so the
    /// digest can never describe a different model than the one returned. The
    /// digest does not depend on the naming: it identifies the physics, which a
    /// name cannot change.
    pub fn load_with_digest(
        path: &Path,
        restrict_card: Option<&Path>,
        naming: ParticleNaming,
    ) -> Result<(Arc<Self>, String), UfoError> {
        let loaded = LoadedModel::from_dir(path, restrict_card, naming, "", "")?;
        Ok((loaded.model, loaded.identity.digest))
    }

    /// The model with its particles answering to the names `naming` gives;
    /// `model_name` is the name MadGraph's renaming reads (its directory's base
    /// name).
    pub fn with_particle_naming(
        mut self,
        naming: ParticleNaming,
        model_name: &str,
    ) -> Result<Self, UfoError> {
        self.names =
            ParticleNames::with_naming(particle_codes(&self.particles), naming, model_name)?;
        Ok(self)
    }

    /// The names a card may write for this model's particles.
    ///
    /// The table is built from [`particles`](Self::particles) when the naming is
    /// applied; code that edits `particles` afterwards must call
    /// [`with_particle_naming`](Self::with_particle_naming) again. Debug builds
    /// panic here if the table no longer matches the particles.
    pub fn particle_names(&self) -> &ParticleNames {
        debug_assert!(
            self.names.is_built_from(particle_codes(&self.particles)),
            "UFOModel::particles changed after its names were built: call with_particle_naming"
        );
        &self.names
    }

    // ── Name → index lookup ───────────────────────────────────────────────────

    /// Get a ParticleId by its name
    pub fn particle_id(&self, name: &str) -> Option<ParticleId> {
        self.particles.get_index_of(name).map(ParticleId::from)
    }

    /// Get a LorentzId by its name
    #[cfg(test)]
    pub(crate) fn lorentz_id(&self, name: &str) -> Option<LorentzId> {
        self.lorentz.get_index_of(name).map(LorentzId::from)
    }

    /// Get a CouplingId by its name
    pub fn coupling_id(&self, name: &str) -> Option<CouplingId> {
        self.couplings.get_index_of(name).map(CouplingId::from)
    }

    /// Get a VertexId by its name
    pub(crate) fn vertex_id(&self, name: &str) -> Option<VertexId> {
        self.vertices.get_index_of(name).map(VertexId)
    }

    // ── Index → value accessors ───────────────────────────────────────────────

    pub fn particle(&self, id: ParticleId) -> &Particle {
        &self.particles[id]
    }

    pub(crate) fn lorentz_struct(&self, id: LorentzId) -> &LorentzStructure {
        &self.lorentz[id]
    }

    pub(crate) fn coupling_def(&self, id: CouplingId) -> &Coupling {
        &self.couplings[id]
    }

    pub(crate) fn vertex_def(&self, id: VertexId) -> &Vertex {
        &self.vertices[id.0]
    }

    /// What a diagram vertex bound to `vertex` evaluates: its terms, and the couplings they
    /// carry.
    ///
    /// Diagram enumeration binds a vertex by its particles read all-incoming; a UFO
    /// interaction lists them all-outgoing, which is how MadGraph binds it. The two
    /// readings name Hermitian-conjugate interactions, so a diagram vertex bound to
    /// `[b~, u, W-]` stands for the interaction the UFO writes as `[u~, b, W+]`, and
    /// its coupling is that one's (`∝ conj(CKM1x3)`, where the bound vertex carries
    /// `∝ CKM1x3`). The structure that goes with it is the evaluator's side of the
    /// exchange ([`bilinear`]).
    ///
    /// Where every term of the two sets of vertices pairs up, each of the vertex's own
    /// terms takes its partner's coupling ([`conjugate_couplings`](Self::conjugate_couplings)).
    /// Where one does not, because the model writes one side as `[γ^μ, p̸]` and the other
    /// as its two orders with a coupling each, the vertex evaluates the partners' terms
    /// themselves ([`partner_terms`](Self::partner_terms)).
    ///
    /// The error says why a vertex has no value here: the model writes no interaction on its
    /// antiparticles, or one that cannot be matched with it, or the vertex joins two
    /// particles or two antiparticles through a `γ` or `σ`. Such a chain read from its other
    /// end is another structure, the file does not say which end is meant, and MadGraph's
    /// own amplitude changes chirality with the order the process names the two in.
    pub(crate) fn vertex_binding(&self, vertex: VertexId) -> Result<VertexBinding, String> {
        let v = self.vertex_def(vertex);
        self.check_leg_indices(v)?;
        if self.joins_particles_by_a_gamma(v) {
            return Err(
                "it joins two particles, or two antiparticles, through a gamma matrix, and the \
                 model does not fix which of them the chain starts from"
                    .into(),
            );
        }
        #[cfg(test)]
        if PREFER_PARTNER_TERMS.get() {
            let charged = self.antiparticle_slots(v, v).is_none();
            if let Some(terms) = charged.then(|| self.partner_terms(vertex)).flatten() {
                return Ok(VertexBinding::Partners(terms));
            }
        }
        if let Some(couplings) = self.conjugate_couplings(vertex) {
            return Ok(VertexBinding::Own(couplings));
        }
        if let Some(terms) = self.partner_terms(vertex) {
            return Ok(VertexBinding::Partners(terms));
        }
        let anti = self.antiparticles(v);
        let names = anti.iter().map(|&p| self.particle(p).name.as_str());
        let names = names.collect::<Vec<_>>().join(" ");
        let partners = self.vertices_of(&anti);
        Err(if partners.is_empty() {
            format!("the model has no vertex for its Hermitian conjugate ({names})")
        } else {
            let partners: Vec<&str> = partners.iter().map(|(name, _)| name.as_str()).collect();
            format!(
                "its Hermitian conjugate ({names}: {}) has other colour structures or coupling \
                 orders, or a structure that cannot be compared with it",
                partners.join(", ")
            )
        })
    }

    /// Refuse `v` when one of its structures, or of its Hermitian partners' structures, has
    /// an index that names none of its legs: matching the two reads every index as a slot.
    fn check_leg_indices(&self, v: &Vertex) -> Result<(), String> {
        let partners = self.vertices_of(&self.antiparticles(v));
        for w in partners.into_iter().map(|(_, w)| w).chain([v]) {
            for &(_, l) in w.couplings.keys() {
                let structure = self.lorentz_struct(w.lorentz[l]);
                for term in &structure.expr {
                    term.reject_index_naming_no_leg(w.particles.len())
                        .map_err(|why| {
                            let (name, written) = (&structure.name, &structure.structure);
                            format!("Lorentz structure {name} ({written}): {why}")
                        })?;
                }
            }
        }
        Ok(())
    }

    /// Whether `v` joins two particles or two antiparticles (by the signs of their PDG
    /// codes, as its particles are written) through a structure with a `γ` or `σ`.
    fn joins_particles_by_a_gamma(&self, v: &Vertex) -> bool {
        let slots: Vec<usize> = (0..v.particles.len()).collect();
        let same_sign = |a: isize, b: isize| {
            let [a, b] = [a, b].map(|slot| self.particle(v.particles[slot as usize]));
            !a.is_self_conjugate && !b.is_self_conjugate && (a.pdg_code > 0) == (b.pdg_code > 0)
        };
        v.couplings.keys().any(|&(_, l)| {
            let structure = self.lorentz_struct(v.lorentz[l]);
            partner::chain_form(structure, &slots, false).is_some_and(|(form, _)| {
                form.iter()
                    .flat_map(|((chains, _), _)| chains)
                    .any(|((a, b), carriers, _)| !carriers.is_empty() && same_sign(*a, *b))
            })
        })
    }

    /// The vertices of physical particles whose Hermitian conjugate the model does not
    /// write. MadGraph has diagrams through such a vertex in the one direction it is
    /// written in; enumeration here reads a vertex's particles all-incoming and finds them
    /// in the other.
    pub(crate) fn vertices_without_conjugate(&self) -> Vec<(&String, &Vertex)> {
        let sorted = |ids: &[ParticleId]| {
            let mut ids: Vec<usize> = ids.iter().map(|p| p.index()).collect();
            ids.sort_unstable();
            ids
        };
        let written: std::collections::HashSet<_> = self
            .vertices
            .values()
            .map(|v| sorted(&v.particles))
            .collect();
        let physical = |p: &ParticleId| !self.particle(*p).is_unphysical();
        self.vertices
            .iter()
            .filter(|(_, v)| v.particles.iter().all(physical))
            .filter(|(_, v)| !written.contains(&sorted(&self.antiparticles(v))))
            .collect()
    }

    /// The antiparticle of each of `v`'s particles, in its order.
    fn antiparticles(&self, v: &Vertex) -> Vec<ParticleId> {
        v.particles
            .iter()
            .map(|&p| {
                self.particle_id(&self.particle(p).antiname)
                    .expect("a model particle's antiparticle is in the model")
            })
            .collect()
    }

    /// Every coupling a diagram vertex bound to `vertex` reads
    /// ([`vertex_binding`](Self::vertex_binding)); of one that has no binding, its own.
    pub(crate) fn bound_coupling_ids(&self, vertex: VertexId) -> Vec<CouplingId> {
        match self.vertex_binding(vertex) {
            Ok(VertexBinding::Own(couplings)) => couplings.values().map(|c| c.id).collect(),
            Ok(VertexBinding::Partners(terms)) => terms.iter().map(|t| t.coupling).collect(),
            Err(_) => self
                .vertex_def(vertex)
                .couplings
                .values()
                .copied()
                .collect(),
        }
    }

    /// The coupling the `key` term of a vertex that keeps its own terms binds.
    #[cfg(test)]
    pub(crate) fn bound_coupling(&self, vertex: VertexId, key: (usize, usize)) -> BoundCoupling {
        match self.vertex_binding(vertex) {
            Ok(VertexBinding::Own(couplings)) => couplings[&key],
            other => panic!("vertex {vertex:?} does not keep its own terms: {other:?}"),
        }
    }

    /// The coupling each of `vertex`'s terms binds and the sign it enters with, by term
    /// key.
    ///
    /// A vertex whose particles are their own conjugate set (`t~ t g`) is one interaction
    /// in both readings, so each term keeps its own coupling, with sign `+1`.
    ///
    /// For any other (charged) vertex the coupling is the one the Hermitian-conjugate
    /// interaction carries on the image of the term, `γ⁰L†γ⁰` on the partner's slots with
    /// every momentum reversed (the kernels read momenta incoming, against MadGraph's
    /// outgoing), and the sign is the one between that image and the partner's term. For a
    /// vector current the image is the structure itself; for `[γ^μ, p̸]P_R` it is
    /// `[γ^μ, p̸]P_L`, the commutator's `−1` against the momentum's; for `[γ^μ, γ^ν]P_R` it
    /// is `−[γ^μ, γ^ν]P_L`; for a Yukawa `P_R` it is `P_L`; for `σ^{μν}p_ν P_R`,
    /// `−σ^{μν}p_ν P_L`; for `p₁^μ P_R`, `p₁` a fermion's momentum, `−p₁^μ P_L` with `p₁`
    /// the same particle's. Of bosons alone only the momenta's signs are left: for
    /// `p₁^μ − p₂^μ` on a vector and two scalars it is `p₂^μ − p₁^μ`.
    ///
    /// All of these are measured against MadGraph's `AMP()` at complex coefficients, graph
    /// by graph, in both charge states, with the line entering, leaving and running
    /// through, and with each leg of the vertex off shell in turn: the charged
    /// `*_toy_bilinear`, `*_toy_charged`, `*_toy_chargedtensor`, `*_toy_chargedderiv` and
    /// `*_toy_cpodd` rows of `tests/standalone_jamps.rs`. No row measures a vertex whose
    /// fermions are both particles, or one with a Majorana fermion, that carries a gamma
    /// beside a momentum.
    ///
    /// Terms are compared in normal form ([`partner`]) within the whole set of vertices on
    /// these particles and the whole set on their antiparticles, since a model may spread
    /// one interaction's terms differently over the two. Where several terms of a set share
    /// a colour structure, Lorentz structure and coupling orders, the other set must hold
    /// as many, and they are paired in order, which the sum over the vertices cannot see.
    ///
    /// `None` where any term of either set is left without a partner: the pairing holds for
    /// the two sets whole or not at all, or the sum over the vertices would count a term
    /// twice or not at all.
    pub(crate) fn conjugate_couplings(
        &self,
        vertex: VertexId,
    ) -> Option<BTreeMap<(usize, usize), BoundCoupling>> {
        let v = self.vertex_def(vertex);
        let sorted = |mut ids: Vec<ParticleId>| {
            ids.sort_by_key(|p| p.index());
            ids
        };
        let own = sorted(v.particles.clone());
        let anti = sorted(self.antiparticles(v));
        if own == anti {
            return Some(
                v.couplings
                    .iter()
                    .map(|(&key, &id)| (key, BoundCoupling { id, sign: 1 }))
                    .collect(),
            );
        }
        let partners = self.vertices_of(&anti);
        let (_, reference) = partners.first()?;
        let mut theirs: BTreeMap<TermClass, Vec<(CouplingId, i8)>> = BTreeMap::new();
        for (_, w) in &partners {
            let slots = self.same_particle_slots(w, reference)?;
            for (&key, &g) in &w.couplings {
                let (class, sign) = self.term_class(w, key, g, &slots, false)?;
                theirs.entry(class).or_default().push((g, sign));
            }
        }
        let mut counts: BTreeMap<TermClass, usize> = BTreeMap::new();
        let mut bound = Vec::new();
        for (name, w) in &self.vertices_of(&own) {
            let slots = self.antiparticle_slots(w, reference)?;
            // Slots of one boson are interchangeable, so each order of them is tried.
            let is_fermion = |p: ParticleId| self.particle(p).spin == 2;
            let classes = identical_slot_orders(&w.particles, is_fermion).find_map(|order| {
                let slots: Vec<usize> = order.iter().map(|&s| slots[s]).collect();
                w.couplings
                    .iter()
                    .map(|(&key, &g)| {
                        let (class, sign) = self.term_class(w, key, g, &slots, true)?;
                        theirs.contains_key(&class).then_some((key, class, sign))
                    })
                    .collect::<Option<Vec<_>>>()
            })?;
            for (key, class, sign) in classes {
                let nth = counts.entry(class.clone()).or_default();
                let (id, other) = *theirs[&class].get(*nth)?;
                *nth += 1;
                if *name == &v.name {
                    let sign = sign * other;
                    bound.push((key, BoundCoupling { id, sign }));
                }
            }
        }
        let all_paired = theirs
            .iter()
            .all(|(class, terms)| counts.get(class) == Some(&terms.len()));
        all_paired.then(|| bound.into_iter().collect())
    }

    /// The vertices whose particles are `particles`, in any order.
    fn vertices_of(&self, particles: &[ParticleId]) -> Vec<(&String, &Vertex)> {
        let count = |ids: &[ParticleId], p: ParticleId| ids.iter().filter(|&&q| q == p).count();
        self.vertices
            .iter()
            .filter(|(_, w)| {
                w.particles.len() == particles.len()
                    && particles
                        .iter()
                        .all(|&p| count(&w.particles, p) == count(particles, p))
            })
            .collect()
    }

    /// The terms of the Hermitian partners of `vertex` as a diagram vertex bound to it
    /// evaluates them: on its colour structures and slots, each with its own coupling.
    ///
    /// A term of a partner goes to the vertices on `vertex`'s particles that carry its
    /// colour structure and coupling orders, `1/n` of it to each of the `n`. Diagrams that
    /// differ in which of those vertices they pass share every particle and coupling order,
    /// so a process, a filter or an order bound keeps all of them or none, and their sum is
    /// the partners' interaction. One of them alone is not a MadGraph graph when `n > 1`:
    /// what is read per diagram there (a channel's weight, the drawn configuration) is this
    /// crate's own split, while every colour flow and helicity amplitude is the sum. `n`
    /// counts the vertices of this model, after its restriction pruned the ones with no
    /// coupling left.
    ///
    /// `None` for a vertex without partners, or where one of the two sets carries a colour
    /// structure or coupling orders the other does not.
    fn partner_terms(&self, vertex: VertexId) -> Option<Vec<PartnerTerm>> {
        let v = self.vertex_def(vertex);
        let anti = self.antiparticles(v);
        let partners = self.vertices_of(&anti);
        let (_, reference) = partners.first()?;

        let groups = topo::flow_groups(v, &self.lorentz);

        // The colour structures of the vertices on these particles, by class: the fermion
        // pairs beside them, and the coupling orders.
        type Carrier<'a> = (&'a String, usize, i8);
        type Class = (String, Vec<(usize, usize)>, String);
        let mut carriers: BTreeMap<Class, Vec<Carrier>> = BTreeMap::new();
        for (name, w) in self.vertices_of(&v.particles) {
            let slots = self.antiparticle_slots(w, reference)?;
            for (&(colour, lorentz), &g) in &w.couplings {
                let (form, sign) = partner::colour_form(&w.color[colour], &slots, true);
                let pairs = self.fermion_pairs(w.lorentz[lorentz], &slots);
                let of_class = carriers
                    .entry((form, pairs, self.orders_form(g)))
                    .or_default();
                if !of_class.contains(&(name, colour, sign)) {
                    of_class.push((name, colour, sign));
                }
            }
        }
        let mut terms = Vec::new();
        let mut classes = BTreeSet::new();
        for (_, w) in &partners {
            let to_reference = self.same_particle_slots(w, reference)?;
            let to_vertex = self.antiparticle_slots(w, v)?;
            for (&(colour, lorentz), &coupling) in &w.couplings {
                let (form, sign) = partner::colour_form(&w.color[colour], &to_reference, false);
                let pairs = self.fermion_pairs(w.lorentz[lorentz], &to_reference);
                let class = (form, pairs, self.orders_form(coupling));
                let of_class = carriers.get(&class)?;
                classes.insert(class);
                let pairs = self.fermion_pairs(w.lorentz[lorentz], &to_vertex);
                // The ends this vertex's own structures of that pairing start from; it has
                // none where the term goes to another vertex on its particles.
                let rows: Vec<usize> = groups
                    .iter()
                    .filter(|group| group.pairs() == pairs)
                    .flat_map(|group| group.flow.iter().map(|&(_, row)| row))
                    .collect();
                for &(_, color_idx, own_sign) in of_class.iter().filter(|(n, ..)| *n == &v.name) {
                    let weight = f64::from(sign * own_sign) / of_class.len() as f64;
                    terms.push(PartnerTerm {
                        color_idx,
                        structure: partner::image(
                            self.lorentz_struct(w.lorentz[lorentz]),
                            &to_vertex,
                            &rows,
                            weight,
                        )?,
                        coupling,
                    });
                }
            }
        }
        (classes.len() == carriers.len()).then_some(terms)
    }

    /// The pairs of slots a structure's fermion lines join, on the slots `slots` gives them.
    fn fermion_pairs(&self, lorentz: LorentzId, slots: &[usize]) -> Vec<(usize, usize)> {
        topo::paired_legs(&self.lorentz_struct(lorentz).spin_map, |leg| slots[leg])
    }

    fn orders_form(&self, coupling: CouplingId) -> String {
        format!("{:?}", self.coupling_def(coupling).orders)
    }

    /// What identifies the term `key` of `v`, with its coupling `g`, among the terms of
    /// its Hermitian partners, or the partners' own where `image` is unset: its colour
    /// structure, its Lorentz structure up to a sign, returned beside it, and its
    /// coupling orders, on the slots `slots` names.
    fn term_class(
        &self,
        v: &Vertex,
        key: (usize, usize),
        g: CouplingId,
        slots: &[usize],
        image: bool,
    ) -> Option<(TermClass, i8)> {
        let (colour, colour_sign) = partner::colour_form(&v.color[key.0], slots, image);
        let structure = self.lorentz_struct(v.lorentz[key.1]);
        let (form, form_sign) = partner::chain_form(structure, slots, image)?;
        Some(((colour, form, self.orders_form(g)), colour_sign * form_sign))
    }

    /// For each slot of `v`, the slot of `w` that holds the same particle, the `n`-th slot
    /// of a particle against the `n`-th; `None` where their particles differ.
    fn same_particle_slots(&self, v: &Vertex, w: &Vertex) -> Option<Vec<usize>> {
        paired_slots(&v.particles, &w.particles, Some)
    }

    /// For each slot of `v`, the slot of `w` that holds its antiparticle, the `n`-th slot
    /// of a particle against the `n`-th of its antiparticle; `None` where `w`'s particles
    /// are not the antiparticles of `v`'s.
    pub(crate) fn antiparticle_slots(&self, v: &Vertex, w: &Vertex) -> Option<Vec<usize>> {
        paired_slots(&v.particles, &w.particles, |p| {
            self.particle_id(&self.particle(p).antiname)
        })
    }
}

/// A term's colour structure, Lorentz structure and coupling orders, in normal form.
type TermClass = (String, partner::ChainForm, String);

/// For each slot of `v`, the slot of `w` holding `partner` of its particle, the `n`-th slot
/// of a particle against the `n`-th of its partner.
fn paired_slots(
    v: &[ParticleId],
    w: &[ParticleId],
    partner: impl Fn(ParticleId) -> Option<ParticleId>,
) -> Option<Vec<usize>> {
    if v.len() != w.len() {
        return None;
    }
    (0..v.len())
        .map(|slot| {
            let n = v[..slot].iter().filter(|&&q| q == v[slot]).count();
            let wanted = partner(v[slot])?;
            (0..w.len()).filter(|&s| w[s] == wanted).nth(n)
        })
        .collect()
}

/// The orders of a vertex's slots that exchange only slots of one boson, the order as
/// written first.
fn identical_slot_orders(
    particles: &[ParticleId],
    is_fermion: impl Fn(ParticleId) -> bool,
) -> impl Iterator<Item = Vec<usize>> {
    use itertools::Itertools;
    let n = particles.len();
    let may_hold = |slot: usize, from: usize| {
        slot == from || (particles[slot] == particles[from] && !is_fermion(particles[slot]))
    };
    let allowed: Vec<Vec<usize>> = (0..n)
        .map(|slot| (0..n).filter(|&from| may_hold(slot, from)).collect())
        .collect();
    let repeats = allowed.iter().any(|from| from.len() > 1);
    (0..n)
        .permutations(n)
        .take(if repeats { usize::MAX } else { 1 })
        .filter(move |order| (0..n).all(|s| allowed[s].contains(&order[s])))
}

#[cfg(test)]
thread_local! {
    /// Makes every charged vertex that has partners evaluate their terms, in
    /// place of its own, on this thread.
    pub(crate) static PREFER_PARTNER_TERMS: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// What a diagram vertex evaluates (see [`UFOModel::vertex_binding`]).
#[derive(Clone, Debug)]
pub(crate) enum VertexBinding {
    /// The vertex's own terms, each with the coupling and sign it binds, by term key.
    Own(BTreeMap<(usize, usize), BoundCoupling>),
    /// Its Hermitian partners' terms.
    Partners(Vec<PartnerTerm>),
}

/// A term of a vertex's Hermitian partner, as the vertex evaluates it.
#[derive(Clone, Debug)]
pub(crate) struct PartnerTerm {
    /// The vertex's colour structure the term goes with.
    pub(crate) color_idx: usize,
    /// The Hermitian image of the term's structure, on the vertex's slots, weighted.
    pub(crate) structure: LorentzStructure,
    pub(crate) coupling: CouplingId,
}

/// A coupling as a diagram vertex binds it: the model coupling `id`, entering the
/// amplitude multiplied by `sign` (`±1`).
///
/// The sign is the one relating the structure this crate evaluates to the
/// structure the coupling belongs to (see [`UFOModel::vertex_binding`]); it is part
/// of the vertex's value, not of the coupling's, so the coupling's parameter
/// dependence and its zeros are those of `id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BoundCoupling {
    pub(crate) id: CouplingId,
    pub(crate) sign: i8,
}

/// Resolve raw vertex definitions into `Vertex`es
///
/// Returns values with proper IDs, validating that all referenced particles,
/// Lorentz structures, and couplings exist in the provided maps.
/// Errors if any referenced particle, Lorentz structure, or coupling is missing from the provided maps.
fn resolve_vertices(
    input: impl IntoIterator<Item = RawVertex>,
    particles: &IndexMap<String, Particle>,
    lorentz: &IndexMap<String, LorentzStructure>,
    couplings: &IndexMap<String, Coupling>,
) -> Result<IndexMap<String, UnsplitVertex>, VertexError> {
    // Vertices link to their particles, structures, and couplings by their Python variable names
    // The rest of the library uses the object names (e.g. "P.e__minus__" → "e-"), so we resolve here to get the correct names and IDs.
    let particle_id_map = particles
        .values()
        .enumerate()
        .map(|(i, p)| (p.python_name.clone(), ParticleId::from(i)))
        .collect::<HashMap<_, _>>();
    let lorentz_id_map = lorentz
        .values()
        .enumerate()
        .map(|(i, l)| (l.python_name.clone(), LorentzId::from(i)))
        .collect::<HashMap<_, _>>();
    let coupling_id_map = couplings
        .values()
        .enumerate()
        .map(|(i, c)| (c.python_name.clone(), CouplingId::from(i)))
        .collect::<HashMap<_, _>>();

    input
        .into_iter()
        .map(|rv| {
            let particle_ids: Vec<ParticleId> = rv
                .particles
                .iter()
                .map(|py_name| {
                    particle_id_map
                        .get(py_name.as_str())
                        .copied()
                        .ok_or(VertexError::Parse(format!(
                            "vertex references nonexistent particle '{py_name}'"
                        )))
                })
                .collect::<Result<_, _>>()?;

            let lorentz_ids = rv
                .lorentz
                .iter()
                .map(|py_name| {
                    lorentz_id_map
                        .get(py_name.as_str())
                        .copied()
                        .ok_or_else(|| {
                            VertexError::Parse(format!(
                                "vertex references nonexistent Lorentz structure '{py_name}'"
                            ))
                        })
                })
                .collect::<Result<_, _>>()?;

            let coupling_ids = rv
                .couplings
                .iter()
                .flat_map(|(key, names)| names.iter().map(move |n| (*key, n)))
                .map(|(key, py_name)| {
                    coupling_id_map
                        .get(py_name.as_str())
                        .map(|&i| (key, i))
                        .ok_or(VertexError::Parse(format!(
                            "vertex references nonexistent coupling '{py_name}'"
                        )))
                })
                .collect::<Result<_, _>>()?;

            let particle_colors: Vec<i32> =
                particle_ids.iter().map(|&id| particles[id].color).collect();
            let color: Vec<color::ColorExpr> = rv
                .color
                .iter()
                .map(|s| {
                    color::parse_and_resolve(s, &particle_colors)
                        .map_err(|e| VertexError::Parse(format!("vertex '{}': {e}", rv.name)))
                })
                .collect::<Result<_, _>>()?;

            let vertex = UnsplitVertex {
                name: rv.name,
                particles: particle_ids,
                color,
                lorentz: lorentz_ids,
                couplings: coupling_ids,
            };
            Ok((vertex.name.clone(), vertex))
        })
        .collect::<Result<_, _>>()
}

/// Evaluated parameter and coupling values for a specific parameter set (e.g. from a param_card).
///
/// A width is evaluated with the sign MadGraph's Fortran reads it with: an
/// external width in block `DECAY` at code `[pdg]` is negated while the mass at
/// `[pdg]` is negative (`write_inc_file`, `models/check_param_card.py`, which
/// writes the run's `param_card.inc`), so a propagator's `m·Γ` keeps the sign it
/// has at a positive mass. The rule reads the evaluated masses, so it holds for
/// a mass from the model's default, its restriction and a param card alike.
/// [`card_value`](Self::card_value) gives a width as the card gives it.
///
/// `Clone` is cheap in the model itself (an `Arc` bump) and copies the parameter and
/// coupling value tables, so a thread that moves parameters per event owns its own
/// copy rather than sharing one.
#[derive(Clone)]
pub struct EvaluatedModel {
    model: Arc<UFOModel>,
    /// All parameter values (external + internal), keyed by parameter name.
    ///
    /// TODO: intern parameter names into UFOModel and use ParameterId here instead of string keys
    /// (then, as for the other Ids, we allow to expect the parameter exists)
    pub param_values: HashMap<String, Complex64>,
    /// Coupling constant values indexed by [`CouplingId`], parallel to `model.couplings`.
    coupling_values: Vec<Complex64>,
    /// What the evaluation keeps of the card besides values, boxed so the
    /// evaluation stays small to move.
    card: Box<CardRecord>,
}

/// The parts of a param card an [`EvaluatedModel`] keeps besides its values.
#[derive(Clone, Default)]
struct CardRecord {
    /// The external widths [`EvaluatedModel::param_values`] holds negated,
    /// because the mass at their code is negative.
    negated_widths: HashSet<String>,
    /// The param card's decay tables, which nothing evaluates: they are carried
    /// to the event file's `<slha>` header.
    decay_tables: Vec<DecayTable>,
}

impl EvaluatedModel {
    /// Construct an `EvaluatedModel` from a `UFOModel` and a parameter card
    ///
    /// Evaluates all parameter values and coupling constants according to the given parameter card.
    ///
    /// # Errors
    ///
    /// [`CardError::AutoWidthUnbound`](bind::CardError::AutoWidthUnbound) if the
    /// card gives a width as `Auto`: [`bind::bind_card`] computes such a width,
    /// this evaluation does not, and the parameter's default is not what the
    /// card means.
    pub fn from_model_card(
        model: Arc<UFOModel>,
        param_card: &ParamCard,
    ) -> Result<Self, bind::CardError> {
        if let Some(&pdg) = param_card.auto_widths().first() {
            return Err(bind::CardError::AutoWidthUnbound { pdg });
        }
        Ok(Self::evaluate_at(model, param_card))
    }

    /// Construct an `EvaluatedModel` from a `UFOModel` with default parameters
    pub fn from_model(model: Arc<UFOModel>) -> Self {
        Self::evaluate_at(model, &ParamCard::default())
    }

    /// Every parameter and coupling at `param_card`'s values, the model's
    /// defaults where it sets none, with each width's sign following its mass;
    /// the card's decay tables are carried. An `Auto` width is read as unset, so
    /// the caller refuses one first.
    fn evaluate_at(model: Arc<UFOModel>, param_card: &ParamCard) -> Self {
        let mut evaluated = EvaluatedModel {
            param_values: model.params.evaluate(param_card),
            model,
            coupling_values: Vec::new(),
            card: Box::new(CardRecord {
                negated_widths: HashSet::new(),
                decay_tables: param_card.decay_tables().to_vec(),
            }),
        };
        evaluated.apply_width_signs();
        evaluated.coupling_values = evaluated
            .model
            .couplings
            .values()
            .map(|c| expr::eval(&c.value, &evaluated.param_values))
            .collect();
        evaluated
    }

    /// The real value of the mass a param card gives at code `[pdg]`: the
    /// external parameter at block `MASS` code `[pdg]`, or else the mass of the
    /// model's particle with that code, which a card MadGraph writes lists at
    /// its computed value. Zero for a code with neither.
    fn mass_at(&self, pdg: i32) -> f64 {
        let params = &self.model.params;
        let name = params
            .externals
            .iter()
            .find(|p| {
                matches!(&p.nature, ParamNature::External { lha_block, lha_code, .. }
                    if lha_block.eq_ignore_ascii_case("mass") && lha_code.as_slice() == [pdg])
            })
            .map(|p| p.name.as_str())
            .or_else(|| {
                self.model
                    .particles
                    .values()
                    .find(|p| p.pdg_code == i64::from(pdg))
                    .map(|p| p.mass_param.as_str())
            });
        name.and_then(|n| self.param_values.get(n))
            .map_or(0.0, |v| v.re)
    }

    /// Make every external width's sign follow its mass, as MadGraph's
    /// `write_inc_file` does: an external width at block `DECAY` code `[pdg]` is
    /// held negated while [`mass_at`](Self::mass_at)`(pdg)` is negative, and as
    /// the card gives it otherwise. A width the restriction fixed to zero or one
    /// is not a parameter of MadGraph's restricted model, and keeps its value.
    /// Re-evaluates the internal parameters a flipped width reaches, and returns
    /// every parameter it moved.
    fn apply_width_signs(&mut self) -> HashSet<String> {
        let model = Arc::clone(&self.model);
        let params = &model.params;
        let mut moved = HashSet::new();
        for p in &params.externals {
            let ParamNature::External {
                lha_block,
                lha_code,
                ..
            } = &p.nature
            else {
                continue;
            };
            let &[pdg] = lha_code.as_slice() else {
                continue;
            };
            if !lha_block.eq_ignore_ascii_case("decay")
                || params.zeros.contains(&p.name)
                || params.ones.contains(&p.name)
            {
                continue;
            }
            let negative = self.mass_at(pdg) < 0.0;
            if negative == self.card.negated_widths.contains(&p.name) {
                continue;
            }
            if let Some(v) = self.param_values.get_mut(&p.name) {
                *v = -*v;
            }
            if negative {
                self.card.negated_widths.insert(p.name.clone());
            } else {
                self.card.negated_widths.remove(&p.name);
            }
            moved.extend(params.recompute(&p.name, &mut self.param_values));
            moved.insert(p.name.clone());
        }
        moved
    }

    /// The real part of parameter `name` as the param card gives it: its value,
    /// with the sign of a width negated for a negative mass restored. Zero for
    /// a name the evaluation does not hold.
    pub fn card_value(&self, name: &str) -> f64 {
        let value = self.param_values.get(name).map_or(0.0, |v| v.re);
        if self.card.negated_widths.contains(name) {
            -value
        } else {
            value
        }
    }

    /// The param card's decay tables, in card order, which the event file's
    /// `<slha>` header carries.
    pub fn decay_tables(&self) -> &[DecayTable] {
        &self.card.decay_tables
    }

    /// The model these values were evaluated from.
    pub(crate) fn model(&self) -> &Arc<UFOModel> {
        &self.model
    }

    /// The strong coupling these values were evaluated at, or `None` for a model
    /// with no `aS` parameter.
    pub fn alpha_s(&self) -> Option<f64> {
        self.param_values.get("aS").map(|v| v.re)
    }

    /// Move the strong coupling to `alpha_s`, re-evaluating every parameter and
    /// coupling that depends on it.
    ///
    /// The model-level half of MadGraph's per-event `update_as_param`: `G` and the
    /// couplings built from it follow `aS` through the UFO expressions themselves, so
    /// the result is exact for any model, at the cost of walking the parameter graph.
    ///
    /// # Errors
    ///
    /// [`UnknownParameter`] for a model with no `aS` parameter.
    pub fn set_alpha_s(&mut self, alpha_s: f64) -> Result<(), UnknownParameter> {
        self.recompute("aS", Complex64::new(alpha_s, 0.0))
    }

    /// Get the mass of a particle
    pub fn mass(&self, id: ParticleId) -> f64 {
        self.param_values
            .get(&self.model.particle(id).mass_param)
            .map(|v| v.re)
            .unwrap_or(0.0)
    }

    /// Get the decay width of a particle
    pub fn width(&self, id: ParticleId) -> f64 {
        self.param_values
            .get(&self.model.particle(id).width_param)
            .map(|v| v.re)
            .unwrap_or(0.0)
    }

    /// Get a coupling constant
    pub fn coupling(&self, id: CouplingId) -> Complex64 {
        self.coupling_values[id]
    }

    /// The parameters and couplings whose value is not finite, by name, parameters
    /// first and each list sorted.
    pub(crate) fn non_finite(&self) -> Vec<&str> {
        let finite = |v: &Complex64| v.re.is_finite() && v.im.is_finite();
        let mut params: Vec<&str> = self
            .param_values
            .iter()
            .filter(|(_, v)| !finite(v))
            .map(|(k, _)| k.as_str())
            .collect();
        params.sort_unstable();
        let mut couplings: Vec<&str> = self
            .model
            .couplings
            .keys()
            .zip(&self.coupling_values)
            .filter(|(_, v)| !finite(v))
            .map(|(k, _)| k.as_str())
            .collect();
        couplings.sort_unstable();
        params.extend(couplings);
        params
    }

    /// Set `changed` to `new_value`, then re-evaluate the parameters
    /// transitively depending on it and every coupling that reads any of them.
    ///
    /// `new_value` is a card value: a width whose mass is negative, or a mass
    /// moved across zero, takes the sign MadGraph's Fortran reads the width
    /// with, as [`from_model_card`](Self::from_model_card) gives it.
    ///
    /// A parameter a restriction locked to zero keeps its value, and nothing
    /// moves: the restriction pruned the vertices it would revive.
    ///
    /// # Errors
    ///
    /// [`UnknownParameter`] for a name the model does not define; nothing changes.
    pub fn recompute(
        &mut self,
        changed: &str,
        new_value: Complex64,
    ) -> Result<(), UnknownParameter> {
        let slot = self
            .param_values
            .get_mut(changed)
            .ok_or_else(|| UnknownParameter(changed.to_owned()))?;
        if self.model.params.zeros.contains(changed) {
            return Ok(());
        }
        *slot = new_value;
        self.card.negated_widths.remove(changed);

        // Every parameter the change reaches, however many internal parameters
        // deep: a coupling written in `ee` moves with `aEWM1` through `aEW`.
        let mut changed_params = self.model.params.recompute(changed, &mut self.param_values);
        changed_params.insert(changed.to_owned());
        changed_params.extend(self.apply_width_signs());

        for (i, c) in self.model.couplings.values().enumerate() {
            if c.deps.iter().any(|d| changed_params.contains(d)) {
                let val = expr::eval(&c.value, &self.param_values);
                self.coupling_values[i] = val;
            }
        }
        Ok(())
    }
}

/// Evaluate coupling constants under the parameters specified by a restrict card,
/// for the purpose of pruning zero-coupling vertices.
fn evaluate_couplings_for_restrict(
    params: &ParameterSet,
    couplings: &IndexMap<String, Coupling>,
    restrict_card: &ParamCard,
) -> HashMap<CouplingId, Complex64> {
    let param_values = params.evaluate(restrict_card);

    couplings
        .iter()
        .enumerate()
        .map(|(i, (_, c))| {
            let val = expr::eval(&c.value, &param_values);
            (CouplingId::from(i), val)
        })
        .collect()
}

/// Below this magnitude a coupling at the restriction's values is zero, unless
/// [`STRICT_ZERO_BELOW`] puts the whole restriction under the strict rule.
const ZERO_COUPLING_BELOW: f64 = 1e-13;

/// A coupling in `[ZERO_COUPLING_BELOW, STRICT_ZERO_BELOW)` makes only exact zeros
/// vanish.
const STRICT_ZERO_BELOW: f64 = 1e-10;

/// Which coupling values a restriction treats as zero: MadGraph's rule in
/// `RestrictModel.detect_identical_couplings` (`import_ufo.py` L2549-L2558),
/// kept as a MadGraph-compatibility choice.
///
/// Over every coupling of the model, on a vertex or not: `|g| <
/// ZERO_COUPLING_BELOW` is zero ([`Threshold`](Self::Threshold)), unless some
/// coupling lies in `[ZERO_COUPLING_BELOW, STRICT_ZERO_BELOW)`, in which case
/// MadGraph reruns with `strict_zero` and only an exact zero is
/// ([`Strict`](Self::Strict)). The thresholds are absolute, so the rule is not
/// scale-invariant: one coupling at `1e-12` keeps another at `1e-14`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ZeroRule {
    Threshold,
    Strict,
}

impl ZeroRule {
    /// The rule MadGraph applies to a model whose couplings take `values`.
    fn for_couplings<'a>(values: impl IntoIterator<Item = &'a Complex64>) -> Self {
        let in_window = |v: &Complex64| {
            let magnitude = v.norm();
            (ZERO_COUPLING_BELOW..STRICT_ZERO_BELOW).contains(&magnitude)
        };
        if values.into_iter().any(in_window) {
            ZeroRule::Strict
        } else {
            ZeroRule::Threshold
        }
    }

    /// Whether `value` vanishes under the rule. A NaN never does, as in
    /// MadGraph, whose comparisons are false for it.
    fn is_zero(self, value: Complex64) -> bool {
        match self {
            ZeroRule::Threshold => value.norm() < ZERO_COUPLING_BELOW,
            ZeroRule::Strict => value.re == 0.0 && value.im == 0.0,
        }
    }
}

/// Whether one coupling vanishes under the restrict parameters.
fn is_zero_coupling(
    coup_id: CouplingId,
    restrict_values: &HashMap<CouplingId, Complex64>,
    rule: ZeroRule,
) -> bool {
    restrict_values
        .get(&coup_id)
        .is_none_or(|&v| rule.is_zero(v))
}

/// Drop the Lorentz structures no coupling of `vertex` refers to, renumbering the
/// surviving coupling keys onto the shortened list (MadGraph's tail of
/// `RestrictModel.remove_interactions`).
fn prune_unreferenced_lorentz(vertex: &mut Vertex) {
    let used: BTreeSet<usize> = vertex.couplings.keys().map(|&(_, l)| l).collect();
    if used.len() == vertex.lorentz.len() {
        return;
    }
    let renumber: HashMap<usize, usize> = used.iter().enumerate().map(|(i, &l)| (l, i)).collect();
    vertex.lorentz = used.iter().map(|&l| vertex.lorentz[l]).collect();
    vertex.couplings = std::mem::take(&mut vertex.couplings)
        .into_iter()
        .map(|((c, l), id)| ((c, renumber[&l]), id))
        .collect();
}

/// One coupling-order tuple and the vertex coupling entries carrying it.
type OrderGroup<'a> = (
    &'a BTreeMap<String, i64>,
    BTreeMap<(usize, usize), CouplingId>,
);

/// Split each UFO vertex into one [`Vertex`] per distinct coupling-order tuple,
/// each carrying only that tuple's `(color, lorentz)` couplings.
///
/// This is MadGraph's `import_ufo.UFOMG5Converter.add_interaction`, whose
/// `order_to_int` dictionary keys the interactions it emits on
/// `tuple(coupling.order.items())`. Without it a vertex bundling couplings of
/// different orders — every SMEFTsim `FFV`, which carries the SM current
/// alongside dipole and current-shift operators — would present the union of
/// their orders, and a coupling-order constraint would judge the SM current by
/// the dipole's `NP` power.
///
/// Splits are named `<vertex>#<n>`, 1-based in the order their tuples first
/// appear; a vertex with a single order tuple keeps its name and content
/// unchanged, which is every vertex of every model in `mg5amcnlo/models/`.
///
/// One deliberate difference from MadGraph: the key is the *sorted* order map,
/// where MadGraph keys on the UFO file's dict insertion order, so two couplings
/// writing the same orders in a different sequence would split apart there and
/// merge here. No model read by this loader contains such a pair.
fn split_vertices_by_coupling_order(
    vertices: IndexMap<String, UnsplitVertex>,
    couplings: &IndexMap<String, Coupling>,
) -> Result<IndexMap<String, Vertex>, VertexError> {
    let mut out: IndexMap<String, Vertex> = IndexMap::with_capacity(vertices.len());
    for (name, vertex) in vertices {
        // One entry per distinct order tuple, in first-appearance order, holding
        // that tuple's `(color, lorentz) -> coupling` entries.
        let mut groups: Vec<OrderGroup<'_>> = Vec::new();
        for &(key, coup_id) in &vertex.couplings {
            let orders = &couplings[coup_id].orders;
            let members = match groups.iter_mut().find(|(o, _)| *o == orders) {
                Some((_, members)) => members,
                None => {
                    groups.push((orders, BTreeMap::new()));
                    &mut groups.last_mut().expect("just pushed").1
                }
            };
            // MadGraph's `order_to_int[order].get('couplings')[key] = ...` replaces an
            // earlier coupling of the same order at this key, dropping it silently;
            // two such couplings in one list are refused instead.
            if let Some(&first) = members.get(&key) {
                return Err(VertexError::Parse(format!(
                    "vertex '{name}': couplings '{}' and '{}' share the entry {key:?} and the \
                     coupling order {:?}, and MadGraph keeps only the later of the two",
                    couplings[first].python_name, couplings[coup_id].python_name, orders
                )));
            }
            members.insert(key, coup_id);
        }

        let single = groups.len() <= 1;
        for (n, (_, members)) in groups.into_iter().enumerate() {
            let split_name = if single {
                name.clone()
            } else {
                format!("{name}#{}", n + 1)
            };
            let mut split = Vertex {
                name: split_name.clone(),
                particles: vertex.particles.clone(),
                color: vertex.color.clone(),
                lorentz: vertex.lorentz.clone(),
                couplings: members,
            };
            prune_unreferenced_lorentz(&mut split);
            let clash = out.insert(split_name, split);
            assert!(
                clash.is_none(),
                "split interaction name collides with an existing vertex in '{name}'"
            );
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_copy;
    use std::f64::consts::PI;

    /// The Hermitian partner of each W dipole vertex of SMEFTsim, term by term.
    ///
    /// With every third-generation quark dipole on in both CP parities, the W vertices
    /// come in conjugate pairs: `[t~, b, W+]` (`V_324` CP-even, `V_323` CP-odd) and
    /// `[b~, t, W-]` (`V_285`, `V_284`). A vector current conjugates into itself, so
    /// the gauge term `FFV3` keeps its key; a one-chirality momentum chain conjugates
    /// into the other (`FFV10 ↔ FFV4`). Each bound term must take the partner's
    /// coupling on the conjugate structure.
    ///
    /// The Lagrangian's hermiticity fixes those couplings: the partner's coupling on
    /// `γ⁰L†γ⁰` is `(−1)^{n_P+1}·conj(G)` (the `i` of the Feynman rule and the `−i`
    /// of each derivative), and `γ⁰[γ^μ, p̸]P_R†γ⁰ = −[γ^μ, p̸]P_L`. On the key map
    /// both cases read `bound = −conj(partner)`: `n_P = 0` with no structure sign
    /// (`FFV3`), and `n_P = 1` against the commutator's `−1` (`FFV10 ↔ FFV4`). The
    /// UFO satisfies it on every term of both pairs, the CP-odd couplings real and the
    /// CP-even ones imaginary, which is what makes the bound coupling, rather than the
    /// pair's, the one that differs from MadGraph's on the CP-odd terms.
    #[test]
    fn w_dipole_terms_bind_their_hermitian_partners() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let model = UFOModel::load(
            &root.join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO"),
            Some(&root.join("../validation/madgraph/cards/smeft/restrict_vg_tbdipole.dat")),
        )
        .unwrap();
        let ev = EvaluatedModel::from_model(model.clone());
        let lorentz = |v: &Vertex, key: (usize, usize)| {
            model.lorentz_struct(v.lorentz[key.1]).python_name.clone()
        };
        // Enumeration splits each UFO vertex by coupling orders (`V_284#2`, ...).
        let split = |base: &str| -> Vec<VertexId> {
            model
                .vertices
                .values()
                .enumerate()
                .filter(|(_, v)| v.name.split('#').next() == Some(base))
                .map(|(i, _)| VertexId(i))
                .collect()
        };
        for (bound, partner) in [
            ("V_284", "V_323"),
            ("V_323", "V_284"),
            ("V_285", "V_324"),
            ("V_324", "V_285"),
        ] {
            let partners = split(partner);
            let mut seen = Vec::new();
            for id in split(bound) {
                let v = model.vertex_def(id);
                let map = model
                    .conjugate_couplings(id)
                    .unwrap_or_else(|| panic!("{} has no term-by-term conjugate", v.name));
                for (&key, &g) in &v.couplings {
                    let own = lorentz(v, key);
                    let (w, pkey) = partners
                        .iter()
                        .map(|&p| model.vertex_def(p))
                        .find_map(|w| {
                            w.couplings
                                .iter()
                                .find(|&(_, &h)| h == map[&key].id)
                                .map(|(&k, _)| (w, k))
                        })
                        .unwrap_or_else(|| {
                            panic!("{} {own} binds a coupling {partner} lacks", v.name)
                        });
                    let want = match own.as_str() {
                        "FFV10" => "FFV4",
                        "FFV4" => "FFV10",
                        same => same,
                    };
                    assert_eq!(lorentz(w, pkey), want, "{} {own}", v.name);
                    assert_eq!(model.bound_coupling(id, key), map[&key]);
                    assert_eq!(map[&key].sign, 1, "{} {own}", v.name);
                    let (gb, gp) = (ev.coupling(g), ev.coupling(map[&key].id));
                    assert!(gb.norm() > 0.0, "{} {own} vanishes on this card", v.name);
                    assert!(
                        (gb + gp.conj()).norm() <= 1e-15 * gb.norm(),
                        "{} {own} carries {gb}, {} {want} carries {gp}: not −conj",
                        v.name,
                        w.name
                    );
                    seen.push(own);
                }
            }
            for chain in ["FFV10", "FFV4"] {
                assert!(
                    seen.iter().any(|l| l == chain),
                    "{bound} has no {chain} term"
                );
            }
        }
    }

    /// A charged Goldstone's Yukawa (`V_88`, `[t~, b, G+]`, `P_L` and `P_R`) binds its
    /// partner's couplings on the exchanged chirality, and the value it binds is minus the
    /// conjugate of its own, as Hermiticity has it; a CKM vector current binds its
    /// partner's coupling on the same key. SMEFTsim's `t b W H` contacts (`V_290`,
    /// `V_329`, `FFVS*`) bind their partners; with every coefficient real, as
    /// `restrict_massless` sets them, the value each binds is its own.
    #[test]
    fn charged_yukawas_and_currents_bind_their_partners() {
        let sm = sm::sm_model(sm::SMRestrict::Default);
        let evaluated = EvaluatedModel::from_model(sm.clone());
        let id = sm.vertex_id("V_88").unwrap();
        let map = sm.conjugate_couplings(id).expect("V_88 has a partner");
        for (key, &own) in &sm.vertex_def(id).couplings {
            let bound = map[key];
            assert_ne!(bound.id, own, "V_88 {key:?}");
            assert_eq!(sm.bound_coupling(id, *key), bound);
            let (own, value) = (
                evaluated.coupling(own),
                evaluated.coupling(bound.id) * f64::from(bound.sign),
            );
            assert!(
                (value + own.conj()).norm() <= 1e-15 * own.norm(),
                "V_88 {key:?}: binds {value}, its own is {own}"
            );
        }

        let ckm = sm::sm_model(sm::SMRestrict::CkmNoBMass);
        let mut charged_currents = 0;
        for (i, v) in ckm.vertices.values().enumerate() {
            let names: Vec<&str> = v
                .particles
                .iter()
                .map(|&q| ckm.particle(q).name.as_str())
                .collect();
            if names.len() != 3 || !(names[2] == "W+" || names[2] == "W-") {
                continue;
            }
            if names
                .iter()
                .take(2)
                .any(|n| ckm.particle_id(n).map(|p| ckm.particle(p).spin) != Some(2))
            {
                continue;
            }
            let map = ckm
                .conjugate_couplings(VertexId(i))
                .unwrap_or_else(|| panic!("{} {names:?} lost its partner", v.name));
            let mut anti: Vec<ParticleId> = v
                .particles
                .iter()
                .map(|&p| ckm.particle_id(&ckm.particle(p).antiname).unwrap())
                .collect();
            anti.sort_by_key(|p| p.index());
            let partner = ckm
                .vertices
                .values()
                .find(|w| {
                    let mut ps = w.particles.clone();
                    ps.sort_by_key(|p| p.index());
                    ps == anti
                })
                .unwrap();
            for (key, g) in map {
                assert_eq!(
                    BoundCoupling {
                        id: partner.couplings[&key],
                        sign: 1
                    },
                    g,
                    "{} keeps its key {key:?}",
                    v.name
                );
            }
            charged_currents += 1;
        }
        assert!(
            charged_currents >= 18,
            "W-fermion vertices: {charged_currents}"
        );

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let smeft = UFOModel::load(
            &root.join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO"),
            Some(
                &root.join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO/restrict_massless.dat"),
            ),
        )
        .unwrap();
        let ev = EvaluatedModel::from_model(smeft.clone());
        let mut checked = 0;
        for (i, v) in smeft.vertices.values().enumerate() {
            let base = v.name.split('#').next().unwrap();
            if base == "V_290" || base == "V_329" {
                let map = smeft
                    .conjugate_couplings(VertexId(i))
                    .unwrap_or_else(|| panic!("{} has no partner", v.name));
                for (key, &g) in &v.couplings {
                    let bound = map[key];
                    let (own, got) = (
                        ev.coupling(g),
                        ev.coupling(bound.id) * f64::from(bound.sign),
                    );
                    assert!(
                        (own - got).norm() <= 1e-15 * own.norm(),
                        "{} {key:?}: {got} against {own}",
                        v.name
                    );
                }
                checked += 1;
            }
        }
        assert!(checked >= 2, "the t b W H vertices");
    }

    /// A self-conjugate vertex binds its own couplings with sign `+1` where its chirality
    /// is written with `Gamma5` or is symmetric: SMEFTsim's photon and Z dipoles of the
    /// b, whose CP-odd term `[γ^μ, p̸]γ⁵` has a real coupling, and its `t~ t g g`
    /// contact, whose `[γ^μ, γ^ν]` has a real one. `bbx_to_ttx_tbdipole` and
    /// `ttx_to_gg_ctg` agree with MadGraph per graph under exactly this binding.
    #[test]
    fn a_gamma5_dipole_on_a_self_conjugate_vertex_keeps_its_sign() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let model = UFOModel::load(
            &root.join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO"),
            Some(&root.join("../validation/madgraph/cards/smeft/restrict_vg_tbdipole.dat")),
        )
        .unwrap();
        let mut checked = 0;
        for (i, v) in model.vertices.values().enumerate() {
            let base = v.name.split('#').next().unwrap();
            if ["V_188", "V_189", "V_233", "V_234", "V_564"].contains(&base) {
                let map = model
                    .conjugate_couplings(VertexId(i))
                    .unwrap_or_else(|| panic!("{} binds no term", v.name));
                for (key, &g) in &v.couplings {
                    assert_eq!(
                        map[key],
                        BoundCoupling { id: g, sign: 1 },
                        "{} {key:?}",
                        v.name
                    );
                }
                checked += 1;
            }
        }
        assert!(
            checked >= 5,
            "the b photon and Z vertices and the t~ t g g contact"
        );
    }

    fn toy_cpodd() -> Arc<UFOModel> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        UFOModel::load(
            &root.join("../validation/ufo/vibegraph_toy_cpodd_UFO"),
            None,
        )
        .unwrap()
    }

    /// The charged two-fermion contact binds its Hermitian partner's coupling with sign
    /// `−1`: `[γ^μ, γ^ν]P_R` on `[ut~ dt zt wt+]` conjugates into `−[γ^μ, γ^ν]P_L`, the
    /// structure `[dt~ ut zt wt-]` carries. With the couplings the Lagrangian's
    /// hermiticity ties together (`c^I ∓ i c`), the bound value is `−conj` of the
    /// vertex's own, which differs from it exactly where `c^I ≠ 0`. Dropping the sign
    /// fails this test, and `udx_to_wpz_toy_cpodd` and `dux_to_wmz_toy_cpodd` against
    /// MadGraph.
    #[test]
    fn a_charged_contact_binds_minus_its_partners_coupling() {
        let model = toy_cpodd();
        let ev = EvaluatedModel::from_model(model.clone());
        for (bound, partner) in [("V_utdtzwp", "GC_CL"), ("V_dtutzwm", "GC_CR")] {
            let id = model.vertex_id(bound).unwrap();
            let own = model.vertex_def(id).couplings[&(0, 0)];
            let got = model.bound_coupling(id, (0, 0));
            assert_eq!(
                got,
                BoundCoupling {
                    id: model.coupling_id(partner).unwrap(),
                    sign: -1
                },
                "{bound}"
            );
            let (gv, gb) = (ev.coupling(own), ev.coupling(got.id) * f64::from(got.sign));
            assert!(
                (gb + gv.conj()).norm() <= 1e-15 * gv.norm(),
                "{bound}: {gb} against {gv}"
            );
            assert!(
                (gb - gv).norm() > 0.1 * gv.norm(),
                "{bound}: the card is CP-even"
            );
        }
    }

    /// A contact split over two vertices by which fermions its chains join, at one colour
    /// structure and coupling order, against one vertex that holds both: each of the two
    /// takes the whole of the partner's term on its own pairs and nothing of the other, which
    /// its diagrams could not evaluate.
    #[test]
    fn a_contact_takes_its_partners_terms_on_its_own_fermion_pairs() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/vibegraph_toy_contact_UFO");
        let mut model = (*UFOModel::load(&dir, None).unwrap()).clone();
        let lorentz = |name: &str| LorentzId::from(model.lorentz.get_index_of(name).unwrap());
        // `FFFFC` joins each pair's own fermions, `FFFFG` one pair's to the other's.
        let [along, across] = ["FFFFC", "FFFFG"].map(lorentz);
        let [along_image, across_image] = ["FFFFCc", "FFFFGc"].map(lorentz);
        let [own, partner] = ["GC_C", "GC_Cc"].map(|name| model.coupling_id(name).unwrap());
        let template = |prefix: &str| {
            let mut vertices = model.vertices.iter();
            vertices
                .find(|(name, _)| name.starts_with(prefix))
                .unwrap()
                .1
                .clone()
        };
        let contact = |name: &str, mut v: Vertex, lorentz: Vec<LorentzId>, g| {
            v.name = name.into();
            v.couplings = (0..lorentz.len()).map(|l| ((0, l), g)).collect();
            v.lorentz = lorentz;
            v
        };
        let (v, c) = (template("V_quln#"), template("V_qulnc#"));
        let contacts = [
            contact("along", v.clone(), vec![along], own),
            contact("across", v, vec![across], own),
            contact("both", c, vec![along_image, across_image], partner),
        ];
        model.vertices.retain(|name, _| !name.starts_with("V_quln"));
        for v in contacts {
            model.vertices.insert(v.name.clone(), v);
        }

        for (name, lorentz) in [("along", along), ("across", across)] {
            let terms = model.partner_terms(model.vertex_id(name).unwrap()).unwrap();
            assert_eq!(terms.len(), 1, "{name}");
            let structure = &terms[0].structure;
            assert_eq!(
                structure.spin_map,
                model.lorentz_struct(lorentz).spin_map,
                "{name}"
            );
            assert_eq!(structure.expr[0].coeff.abs(), 1.0, "{name}");
        }
    }

    /// The charged contact with a scalar binds its Hermitian partner's coupling with
    /// sign `+1`: `[γ^μ, p̸]P_R` on `[ut~ dt wt+ ht]` conjugates into `[γ^μ, p̸]P_L`,
    /// the structure `[dt~ ut wt- ht]` carries, as the W dipoles do. The bound value
    /// is `−conj` of the vertex's own, which differs from it exactly where `c^I ≠ 0`.
    #[test]
    fn a_charged_contact_with_a_scalar_binds_its_partners_coupling() {
        let model = toy_cpodd();
        let ev = EvaluatedModel::from_model(model.clone());
        for (bound, partner) in [("V_utdtwph", "GC_WHL"), ("V_dtutwmh", "GC_WHR")] {
            let id = model.vertex_id(bound).unwrap();
            let own = model.vertex_def(id).couplings[&(0, 0)];
            let got = model.bound_coupling(id, (0, 0));
            assert_eq!(
                got,
                BoundCoupling {
                    id: model.coupling_id(partner).unwrap(),
                    sign: 1
                },
                "{bound}"
            );
            let (gv, gb) = (ev.coupling(own), ev.coupling(got.id));
            assert!(
                (gb + gv.conj()).norm() <= 1e-15 * gv.norm(),
                "{bound}: {gb} against {gv}"
            );
            assert!(
                (gb - gv).norm() > 0.1 * gv.norm(),
                "{bound}: the card is CP-even"
            );
        }
    }

    /// The two bindings of a charged two-fermion vertex are one interaction: wherever its
    /// own terms all pair with its partners', the partners' terms it would evaluate instead
    /// are the same structures, each with the same coupling and sign. Every charged vertex
    /// of four toy models and of SMEFTsim is compared, a structure by its normal form.
    #[test]
    fn a_vertexs_own_terms_and_its_partners_are_one_interaction() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo");
        let mut compared = 0;
        for dir in [
            "vibegraph_toy_bilinear_UFO",
            "vibegraph_toy_charged_UFO",
            "vibegraph_toy_cpodd_UFO",
            "vibegraph_toy_color_UFO",
            "SMEFTsim_topU3l_MwScheme_UFO",
        ] {
            let model = UFOModel::load(&root.join(dir), None).unwrap();
            for (i, v) in model.vertices.values().enumerate() {
                let id = VertexId(i);
                if model.antiparticle_slots(v, v).is_some() {
                    continue;
                }
                let Some(own) = model.conjugate_couplings(id) else {
                    continue;
                };
                let slots: Vec<usize> = (0..v.particles.len()).collect();
                let form = |structure: &LorentzStructure, sign: i8| {
                    let (form, own_sign) = partner::chain_form(structure, &slots, false).unwrap();
                    (format!("{form:?}"), sign * own_sign)
                };
                let mut ours: Vec<_> = own
                    .iter()
                    .map(|(&(colour, l), b)| {
                        let (form, sign) = form(model.lorentz_struct(v.lorentz[l]), b.sign);
                        (colour, b.id.index(), form, sign)
                    })
                    .collect();
                let mut theirs: Vec<_> = model
                    .partner_terms(id)
                    .unwrap_or_else(|| panic!("{dir} {} has no partner terms", v.name))
                    .iter()
                    .map(|t| {
                        let (form, sign) = form(&t.structure, 1);
                        (t.color_idx, t.coupling.index(), form, sign)
                    })
                    .collect();
                ours.sort();
                theirs.sort();
                // Several vertices on the same particles, colour and orders share the
                // partners' terms instead of taking one each.
                let sharing = model
                    .vertices_of(&v.particles)
                    .iter()
                    .filter(|(_, w)| {
                        let orders = |w: &Vertex| {
                            let g = *w.couplings.values().next().unwrap();
                            model.orders_form(g)
                        };
                        orders(w) == orders(v)
                    })
                    .count();
                if sharing == 1 {
                    assert_eq!(ours, theirs, "{dir} {}", v.name);
                    compared += 1;
                }
            }
        }
        assert!(compared > 100, "{compared} vertices compared");
    }

    /// Two vertices on `ut~ dt st+` against one on `dt~ ut st-`, of the split toy model:
    /// each of the two takes half of the one's coupling, all of it once a restriction has
    /// pruned the other, and the one takes both of theirs. The `1/n` share is right for a
    /// process because its diagrams pass all of the vertices or none: an order bound or a
    /// `/` filter leaves as many diagrams through the one as through the other.
    #[test]
    fn a_partners_term_is_shared_among_the_vertices_left() {
        use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo/vibegraph_toy_split_UFO");
        let shares = |model: &UFOModel, name: &str| -> Vec<(String, f64)> {
            let Ok(VertexBinding::Partners(terms)) =
                model.vertex_binding(model.vertex_id(name).unwrap())
            else {
                panic!("{name} keeps its own terms");
            };
            terms
                .iter()
                .map(|t| {
                    let name = model.coupling_def(t.coupling).name.clone();
                    (name, t.structure.expr[0].coeff)
                })
                .collect()
        };
        let whole = UFOModel::load(&dir, None).unwrap();
        for v in ["V_utdtspa", "V_utdtspb"] {
            assert_eq!(shares(&whole, v), [("GC_SC".to_string(), 0.5)]);
        }
        let both = [("GC_SA".to_string(), 1.0), ("GC_SB".to_string(), 1.0)];
        assert_eq!(shares(&whole, "V_dtutsm"), both);
        for (card, left, pruned) in [
            ("restrict_zeroya.dat", "V_utdtspb", "V_utdtspa"),
            ("restrict_zeroyb.dat", "V_utdtspa", "V_utdtspb"),
        ] {
            let model = UFOModel::load(&dir, Some(&dir.join(card))).unwrap();
            assert!(model.vertex_id(pruned).is_none(), "{card} keeps {pruned}");
            let binding = model.vertex_binding(model.vertex_id(left).unwrap());
            let Ok(VertexBinding::Own(couplings)) = binding else {
                panic!("{left} and its partner are written alike under {card}");
            };
            assert_eq!(
                model.coupling_def(couplings[&(0, 0)].id).name,
                "GC_SC",
                "{card}"
            );
        }

        let mut passed = Vec::new();
        for filter in ["NPS<=1", "NPS<=0", "NPS<=1 / dt", "NPS<=1 / ut"] {
            let card = format!("generate dt ut~ > st- zt QED<=2 {filter}");
            let card = parse_proc_card(&card, &ParsingOptions::default()).unwrap();
            let sets = generate_from_proc_card(&card, &whole).unwrap();
            let through = |name: &str| {
                let id = whole.vertex_id(name).unwrap();
                sets.iter()
                    .flat_map(|s| &s.diagrams)
                    .filter(|d| d.vertices.iter().any(|v| v.interaction == id))
                    .count()
            };
            assert_eq!(through("V_utdtspa"), through("V_utdtspb"), "{filter}");
            passed.push(through("V_utdtspa"));
        }
        assert_eq!(passed, [2, 0, 1, 1]);
    }

    /// Every term of a self-conjugate vertex, the CP-odd `[γ^μ, p̸](P_L − P_R)` among
    /// them, keeps its own coupling with sign `+1`: what the vertex's two readings differ
    /// by is in the structure the evaluator roots, not in the coupling.
    #[test]
    fn a_self_conjugate_vertex_keeps_its_couplings_and_signs() {
        let model = toy_cpodd();
        // Enumeration splits the vertex by coupling orders (`V_ututzt#1`, ...).
        let mut seen = Vec::new();
        for (i, v) in model.vertices.values().enumerate() {
            if v.name.split('#').next() != Some("V_ututzt") {
                continue;
            }
            for (key, &g) in &v.couplings {
                let name = model.lorentz_struct(v.lorentz[key.1]).python_name.clone();
                assert_eq!(
                    model.bound_coupling(VertexId(i), *key),
                    BoundCoupling { id: g, sign: 1 },
                    "{} {name}",
                    v.name
                );
                seen.push(name);
            }
        }
        seen.sort();
        assert_eq!(seen, ["FFV1", "FFV11", "FFV9"]);
        // The same chains beside a scalar, and the Yukawas, whose chains carry no gamma.
        for base in ["V_ututzht", "V_ututht"] {
            let mut terms = 0;
            for (i, v) in model.vertices.values().enumerate() {
                if v.name.split('#').next() != Some(base) {
                    continue;
                }
                for (key, &g) in &v.couplings {
                    let name = model.lorentz_struct(v.lorentz[key.1]).python_name.as_str();
                    assert_eq!(
                        model.bound_coupling(VertexId(i), *key),
                        BoundCoupling { id: g, sign: 1 },
                        "{} {name}",
                        v.name
                    );
                    terms += 1;
                }
            }
            assert_eq!(terms, 2, "{base}");
        }
        for name in ["V_dtdtzt", "V_utdtwp", "V_dtutwm"] {
            let id = model.vertex_id(name).unwrap();
            assert_eq!(model.bound_coupling(id, (0, 0)).sign, 1, "{name}");
        }
    }

    /// Every W–quark vertex of the CKM model carries, as bound by diagram
    /// enumeration (particles read all-incoming), the coupling the Lagrangian
    /// `(g/√2) ū_i γ^μ P_L V_ij d_j W⁺_μ + h.c.` gives it: an all-incoming
    /// `{u~_i, d_j, W+}` is the `ū_i d_j W⁺` operator, `∝ V_ij`, and an all-incoming
    /// `{d~_j, u_i, W-}` is its conjugate, `∝ conj(V_ij)`. `V` is the leading-order
    /// Wolfenstein matrix `parameters.py` declares, read from the card's
    /// `Wolfenstein` block. Only `V_ub` and `V_td` are complex there, and those are
    /// the vertices this test can tell apart from the conjugate convention.
    #[test]
    fn ckm_vertices_bind_the_lagrangian_orientation() {
        let model = sm::sm_model(sm::SMRestrict::CkmNoBMass);
        let ev = EvaluatedModel::from_model(model.clone());
        let p = |name: &str| ev.param_values[name].re;
        let (lam, a, rho, eta) = (p("lamWS"), p("AWS"), p("rhoWS"), p("etaWS"));
        assert!(eta != 0.0, "the card has no CKM phase");
        let c = |re: f64, im: f64| Complex64::new(re, im);
        let ckm = [
            [
                c(1.0 - lam * lam / 2.0, 0.0),
                c(lam, 0.0),
                c(rho, -eta) * a * lam.powi(3),
            ],
            [
                c(-lam, 0.0),
                c(1.0 - lam * lam / 2.0, 0.0),
                c(a * lam * lam, 0.0),
            ],
            [
                c(1.0 - rho, -eta) * a * lam.powi(3),
                c(-a * lam * lam, 0.0),
                c(1.0, 0.0),
            ],
        ];
        let g = Complex64::i() * p("ee") / (p("sw") * 2f64.sqrt());
        let generation = |name: &str, names: [&str; 3]| names.iter().position(|n| *n == name);
        let (ups, downs) = (["u", "c", "t"], ["d", "s", "b"]);

        let mut checked = 0;
        let mut complex = 0;
        for (i, v) in model.vertices.values().enumerate() {
            let names: Vec<&str> = v
                .particles
                .iter()
                .map(|&q| model.particle(q).name.as_str())
                .collect();
            let [f1, f2, w] = names.as_slice() else {
                continue;
            };
            let expected = match (*w, f1.strip_suffix('~')) {
                ("W+", Some(bar)) => match (generation(bar, ups), generation(f2, downs)) {
                    (Some(u), Some(d)) => g * ckm[u][d],
                    _ => continue,
                },
                ("W-", Some(bar)) => match (generation(bar, downs), generation(f2, ups)) {
                    (Some(d), Some(u)) => g * ckm[u][d].conj(),
                    _ => continue,
                },
                _ => continue,
            };
            assert_eq!(v.couplings.len(), 1, "{}", v.name);
            let got = ev.coupling(model.bound_coupling(VertexId(i), (0, 0)).id);
            let rel = (got - expected).norm() / expected.norm();
            assert!(
                rel < 1e-13,
                "{} {names:?} carries {got} where the Lagrangian gives {expected} \
                 (relative deviation {rel:.3e})",
                v.name
            );
            checked += 1;
            if expected.re.abs() > 1e-6 * expected.norm() {
                complex += 1;
            }
        }
        assert_eq!(checked, 18, "W–quark vertices checked");
        assert_eq!(
            complex, 4,
            "W–quark vertices whose coupling has a CKM phase"
        );
    }

    #[test]
    fn test_load_sm_ufo() {
        let model = sm::sm_model(sm::SMRestrict::Default);
        let ev = EvaluatedModel::from_model(model.clone());

        let as_val = ev.param_values["aS"].re;
        assert!((as_val - 0.118).abs() < 1e-10, "aS = {as_val}");

        let expected_g = 2.0 * (0.118f64).sqrt() * PI.sqrt();
        let g_val = ev.param_values["G"].re;
        assert!((g_val - expected_g).abs() < 1e-6, "G = {g_val}");

        let gc10 = ev.coupling(model.coupling_id("GC_10").expect("no GC_10 in model"));
        assert!((gc10.re + expected_g).abs() < 1e-6, "GC_10 = {gc10}");
        assert!(gc10.im.abs() < 1e-10);

        let mz = ev.mass(model.particle_id("Z").expect("missing param"));
        assert!((mz - 91.1876).abs() < 0.01, "MZ = {mz}");

        let ma = ev.mass(model.particle_id("a").expect("missing param"));
        assert!(ma.abs() < 1e-10, "m_photon = {ma}");

        // Verify the new index-based lookup
        let e_id = model.particle_id("e-");
        assert!(e_id.is_some(), "e- not found in particle index");
    }

    /// A model defining custom propagator forms loads; the refusal moved to the
    /// point where one of them would actually be used
    /// (`ConvertError::CustomPropagator`, pinned in `diagrams::diagram`). The
    /// forms are kept verbatim and the particle keeps its reference to one.
    #[test]
    fn propagators_py_present_loads_and_attaches() {
        let dir = std::env::temp_dir().join(format!(
            "vibegraph-ufo-propagators-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for name in REQUIRED_SOURCE_FILES.iter() {
            std::fs::write(dir.join(name), "\n").unwrap();
        }
        std::fs::write(
            dir.join("parameters.py"),
            "ZERO = Parameter(name = 'ZERO', nature = 'internal', type = 'real', value = '0.0', texname = '0')\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("particles.py"),
            "Z1 = Particle(pdg_code = 9000005, name = 'Z1', antiname = 'Z1', spin = 3,\n\
             color = 1, mass = Param.ZERO, width = Param.ZERO, propagator = Prop.Z1, texname = 'Z1', antitexname = 'Z1', charge = 0)\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("propagators.py"),
            "Z1 = Propagator(name = 'Z1', numerator = '- Metric(1, 2)', denominator = 'X')\n",
        )
        .unwrap();

        let result = ParsedModel::parse(&dir);
        std::fs::remove_dir_all(&dir).unwrap();

        let parsed = result.expect("a model with propagators.py must load");
        assert_eq!(
            parsed.particles["Z1"].propagator.as_deref(),
            Some("Z1"),
            "the particle must keep its propagator reference"
        );
        assert_eq!(parsed.propagators["Z1"].numerator, "- Metric(1, 2)");
        assert_eq!(parsed.propagators["Z1"].denominator.as_deref(), Some("X"));
    }

    /// A particle naming a propagator the model never defines is a broken model,
    /// caught while parsing rather than when a diagram happens to use it.
    #[test]
    fn dangling_propagator_reference_is_rejected() {
        let dir = std::env::temp_dir().join(format!(
            "vibegraph-ufo-dangling-propagator-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for name in REQUIRED_SOURCE_FILES.iter() {
            std::fs::write(dir.join(name), "\n").unwrap();
        }
        std::fs::write(
            dir.join("parameters.py"),
            "ZERO = Parameter(name = 'ZERO', nature = 'internal', type = 'real', value = '0.0', texname = '0')\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("particles.py"),
            "Z1 = Particle(pdg_code = 9000005, name = 'Z1', antiname = 'Z1', spin = 3,\n\
             color = 1, mass = Param.ZERO, width = Param.ZERO, propagator = Prop.Nope, texname = 'Z1', antitexname = 'Z1', charge = 0)\n",
        )
        .unwrap();

        let result = ParsedModel::parse(&dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            matches!(result, Err(UfoError::UnknownPropagator { .. })),
            "expected UnknownPropagator"
        );
    }

    #[test]
    fn propagators_py_absent_still_parses() {
        let dir = std::env::temp_dir().join(format!(
            "vibegraph-ufo-no-propagators-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for name in REQUIRED_SOURCE_FILES.iter() {
            std::fs::write(dir.join(name), "\n").unwrap();
        }

        let result = ParsedModel::parse(&dir);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(
            result.is_ok(),
            "a model without propagators.py must still load"
        );
        assert!(result.unwrap().propagators.is_empty());
    }

    #[test]
    fn test_recompute_propagates() {
        let model = sm::sm_model(sm::SMRestrict::Default);
        let mut ev = EvaluatedModel::from_model(model.clone());

        let new_as = 0.130f64;
        ev.recompute("aS", Complex64::new(new_as, 0.0)).unwrap();

        let expected_g = 2.0 * new_as.sqrt() * PI.sqrt();
        let g_val = ev.param_values["G"].re;
        assert!(
            (g_val - expected_g).abs() < 1e-6,
            "After recompute: G = {g_val}"
        );

        let gc10 = ev.coupling(model.coupling_id("GC_10").expect("missing coupling"));
        assert!(
            (gc10.re + expected_g).abs() < 1e-6,
            "After recompute: GC_10 = {gc10}"
        );
    }

    /// `recompute` against the oracle it shortcuts: the whole model evaluated
    /// afresh from a card carrying the new value. For every external parameter the
    /// restriction leaves free, every parameter and every coupling must agree —
    /// including couplings that reach the changed parameter only through a chain
    /// of internal ones (`aEWM1 → aEW → ee → GC_3`).
    #[test]
    fn recompute_matches_a_fresh_evaluation_for_every_external() {
        let model = sm::sm_model(sm::SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        let close = |a: Complex64, b: Complex64| (a - b).norm() <= 1e-12 * a.norm().max(b.norm());
        let mut checked = 0;
        for p in &model.params.externals {
            let parameters::ParamNature::External {
                lha_block,
                lha_code,
                ..
            } = &p.nature
            else {
                continue;
            };
            if model.params.zeros.contains(&p.name) {
                continue;
            }
            let value = base.param_values[&p.name].re * 1.07 + 0.01;
            let code: Vec<String> = lha_code.iter().map(i32::to_string).collect();
            let card: ParamCard = format!("BLOCK {lha_block}\n {} {value:.17e}\n", code.join(" "))
                .parse()
                .unwrap();
            let fresh = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();
            assert_eq!(fresh.param_values[&p.name].re, value, "{}", p.name);
            let mut moved = base.clone();
            moved.recompute(&p.name, value.into()).unwrap();
            for (name, v) in &fresh.param_values {
                assert!(
                    close(moved.param_values[name], *v),
                    "after moving {}: parameter {name} {} against {v}",
                    p.name,
                    moved.param_values[name]
                );
            }
            for (i, (name, _)) in model.couplings.iter().enumerate() {
                assert!(
                    close(moved.coupling_values[i], fresh.coupling_values[i]),
                    "after moving {}: coupling {name} {} against {}",
                    p.name,
                    moved.coupling_values[i],
                    fresh.coupling_values[i]
                );
            }
            checked += 1;
        }
        assert!(checked >= 10, "only {checked} externals checked");
    }

    /// `recompute` of a name the model lacks is an error naming it, and moves nothing.
    #[test]
    fn recompute_refuses_an_unknown_parameter_and_changes_nothing() {
        let mut ev = EvaluatedModel::from_model(sm::sm_model(sm::SMRestrict::Default));
        let before = ev.param_values.clone();
        let err = ev
            .recompute("not_a_parameter", Complex64::new(1.0, 0.0))
            .unwrap_err();
        assert_eq!(err, UnknownParameter("not_a_parameter".to_owned()));
        assert!(err.to_string().contains("'not_a_parameter'"));
        assert_eq!(ev.param_values, before);
    }

    /// Moving a parameter the restriction locked to zero changes nothing: not the
    /// parameter, not an internal reading it, not a coupling.
    #[test]
    fn recompute_leaves_a_restriction_locked_parameter_alone() {
        let model = sm::sm_model(sm::SMRestrict::Default);
        let base = EvaluatedModel::from_model(model.clone());
        assert!(!model.params.zeros.is_empty());
        for name in &model.params.zeros {
            let mut moved = base.clone();
            moved.recompute(name, Complex64::new(1.5, 0.0)).unwrap();
            assert_eq!(moved.param_values, base.param_values, "after moving {name}");
            assert_eq!(
                moved.coupling_values, base.coupling_values,
                "after moving {name}"
            );
        }
    }

    /// MadGraph's `0 < v < 99` window: an order declared `expansion_order = 0`
    /// (SMEFTsim's `NPprop`), 99, or negative caps nothing at all — only a value
    /// strictly inside the window becomes a process-order bound.
    #[test]
    fn expansion_order_caps_use_madgraphs_window() {
        let declared: BTreeMap<String, i64> = [
            ("NPprop".to_owned(), 0),
            ("QCD".to_owned(), 99),
            ("HIG".to_owned(), 1),
            ("HIW".to_owned(), 98),
            ("PERT".to_owned(), -1),
        ]
        .into_iter()
        .collect();
        let caps = expansion_order_caps(&declared);
        assert_eq!(
            caps,
            [("HIG".to_owned(), 1u32), ("HIW".to_owned(), 98)]
                .into_iter()
                .collect::<BTreeMap<_, _>>()
        );
    }

    /// Neither model this loader is gated on declares a cap, so folding
    /// `expansion_order` into diagram generation cannot move a single SM diagram.
    /// If a bumped submodule ever changes that, this is where it shows.
    #[test]
    fn the_interned_sm_declares_no_expansion_order_cap() {
        let model = sm::sm_model(sm::SMRestrict::Default);
        assert!(
            expansion_order_caps(&model.expansion_order).is_empty(),
            "SM expansion_order: {:?}",
            model.expansion_order
        );
    }

    /// The claim the interned SM blob rests on: every SM vertex carries exactly
    /// one coupling-order tuple, so interaction splitting is the identity on it —
    /// and every Lorentz structure it lists is referenced by a coupling, so the
    /// pruning is the identity too.
    #[test]
    fn splitting_is_the_identity_on_the_standard_model() {
        let parsed = sm::sm_parsed_model();
        for (name, vertex) in &parsed.vertices {
            assert!(
                !name.contains('#'),
                "vertex '{name}' was split, so it mixed coupling orders"
            );
            let mut tuples: Vec<&BTreeMap<String, i64>> = vertex
                .couplings
                .values()
                .map(|&id| &parsed.couplings[id].orders)
                .collect();
            tuples.dedup();
            assert_eq!(tuples.len(), 1, "vertex '{name}' mixes coupling orders");

            let used: BTreeSet<usize> = vertex.couplings.keys().map(|&(_, l)| l).collect();
            assert_eq!(
                used.len(),
                vertex.lorentz.len(),
                "vertex '{name}' lists a Lorentz structure no coupling references"
            );
        }
    }

    /// A vertex whose couplings carry different orders becomes one interaction per
    /// order tuple, each with that tuple's couplings and only the Lorentz
    /// structures they reference — MadGraph's `add_interaction`/`order_to_int`.
    /// This is what stops an SM photon current bundled with a dipole operator from
    /// reading as `NP = 1`.
    #[test]
    fn mixed_order_vertex_splits_per_order_tuple() {
        use couplings::Coupling;
        use expr::parse_expr;

        let coupling = |name: &str, orders: &[(&str, i64)]| Coupling {
            python_name: name.to_owned(),
            name: name.to_owned(),
            value: parse_expr("1").unwrap(),
            orders: orders.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
            deps: vec![],
        };
        let couplings: IndexMap<String, Coupling> = [
            coupling("GC_1", &[("QED", 1)]),
            coupling("GC_2", &[("NP", 1), ("QED", 1)]),
            coupling("GC_3", &[("QED", 1)]),
        ]
        .into_iter()
        .map(|c| (c.name.clone(), c))
        .collect();

        // Three Lorentz structures; the SM current on 0, the dipole on 1, a second
        // SM structure on 2.
        let vertex = UnsplitVertex {
            name: "V_1".to_owned(),
            particles: vec![],
            color: vec![color::ColorExpr {
                coeff: 1,
                atoms: vec![],
            }],
            lorentz: vec![
                LorentzId::from(10),
                LorentzId::from(11),
                LorentzId::from(12),
            ],
            couplings: vec![
                ((0, 0), CouplingId::from(0)),
                ((0, 1), CouplingId::from(1)),
                ((0, 2), CouplingId::from(2)),
            ],
        };
        let input: IndexMap<String, UnsplitVertex> =
            [("V_1".to_owned(), vertex)].into_iter().collect();

        let split = split_vertices_by_coupling_order(input, &couplings).unwrap();
        assert_eq!(split.keys().collect::<Vec<_>>(), ["V_1#1", "V_1#2"]);

        // The QED-only split keeps both of its structures, renumbered onto 0 and 1.
        let qed = &split["V_1#1"];
        assert_eq!(qed.lorentz, vec![LorentzId::from(10), LorentzId::from(12)]);
        assert_eq!(qed.couplings.keys().collect::<Vec<_>>(), [&(0, 0), &(0, 1)]);

        // The NP split keeps only the dipole structure, renumbered onto 0.
        let np = &split["V_1#2"];
        assert_eq!(np.lorentz, vec![LorentzId::from(11)]);
        assert_eq!(np.couplings.keys().collect::<Vec<_>>(), [&(0, 0)]);
        assert_eq!(np.couplings[&(0, 0)], CouplingId::from(1));
    }

    /// The vendored SMEFTsim under `restrict_vg_special_values.dat`, which sets
    /// every value MadGraph's restriction treats specially, restricts as
    /// MadGraph 3.7.1 restricted it (`tests/data/restrict_vg_special_values_madgraph.json`,
    /// dumped from `RestrictModel` after `import model`): the same free
    /// externals at the same defaults (cG and cW at 1, free; cHbox at 0, free),
    /// the same fixed one (cH), the same merge (cHW with cHDD, cHB opposite),
    /// and the same zero couplings, by name.
    ///
    /// Cannot detect a difference in MadGraph's merging of identical couplings,
    /// which is a renaming not reproduced here, nor in internal parameters it
    /// folds to constants.
    #[test]
    fn the_special_values_card_restricts_as_madgraph_does() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = root.join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO");
        let card_path =
            root.join("../validation/madgraph/cards/smeft/restrict_vg_special_values.dat");
        let fixture: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(
                root.join("tests/data/restrict_vg_special_values_madgraph.json"),
            )
            .unwrap(),
        )
        .unwrap();

        let mut parsed = ParsedModel::parse(&dir).unwrap();
        let card = ParamCard::from_file(&card_path).unwrap();
        parsed.apply_restriction(&card).unwrap();
        let params = &parsed.params;

        let free: BTreeMap<String, f64> = params
            .free_externals()
            .map(|p| match p.nature {
                ParamNature::External { default_value, .. } => (p.name.clone(), default_value),
                _ => unreachable!(),
            })
            .collect();
        let want: BTreeMap<String, f64> = fixture["free_externals"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (e[0].as_str().unwrap().to_owned(), e[1].as_f64().unwrap()))
            .collect();
        assert_eq!(
            free.keys().collect::<Vec<_>>(),
            want.keys().collect::<Vec<_>>()
        );
        for (name, value) in &want {
            assert!(
                (free[name] - value).abs() <= 1e-12 * value.abs().max(1.0),
                "{name}"
            );
        }
        assert_eq!(params.ones.iter().collect::<Vec<_>>(), ["cH"]);
        assert_eq!(
            params.merged,
            vec![vec![
                ("cHDD".to_string(), 1.0),
                ("cHW".to_string(), 1.0),
                ("cHB".to_string(), -1.0)
            ]]
        );

        let values = evaluate_couplings_for_restrict(&parsed.params, &parsed.couplings, &card);
        let rule = ZeroRule::for_couplings(values.values());
        let zero: BTreeSet<String> = (0..parsed.couplings.len())
            .filter(|&i| is_zero_coupling(CouplingId::from(i), &values, rule))
            .map(|i| parsed.couplings[i].name.clone())
            .collect();
        let want_zero: BTreeSet<String> = fixture["zero_couplings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(zero, want_zero);
    }

    /// `charge = Param.<external>.value` is that parameter's default in
    /// parameters.py, read through [`ParsedModel::parse`]; the antiparticle's
    /// is its negative.
    #[test]
    fn a_charge_naming_a_parameter_reads_its_default_through_parse() {
        let tmp = tempfile::tempdir().unwrap();
        model_copy::copy_model("vibegraph_toy_UFO", tmp.path());
        model_copy::replace_once(
            tmp.path(),
            "particles.py",
            "charge=-1,",
            "charge=Param.MLT.value,",
        );

        let parsed = ParsedModel::parse(tmp.path()).unwrap();
        let charge = |pdg: i64| {
            parsed
                .particles
                .values()
                .find(|p| p.pdg_code == pdg)
                .unwrap_or_else(|| panic!("no particle {pdg}"))
                .charge
        };
        // `MLT`'s default, 10.
        assert_eq!((charge(9000011), charge(-9000011)), (10.0, -10.0));
    }
}

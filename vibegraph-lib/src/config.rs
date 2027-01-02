//! Global configuration: resolves a proc-card `import model` directive to a
//! loaded [`UFOModel`].
//!
//! For the Standard Model this returns the interned [`sm_model`](crate::ufo::sm::sm_model)
//! (no filesystem access). Any other model is read from its UFO directory under
//! [`GlobalConfig::ufo_search_path`], except `loop_sm` where there is no such directory:
//! that one is interned too. Choosing that directory (`--ufo-dir`, the
//! environment, the `~/.vibegraph` cache) is the caller's job; a UFO model is
//! never downloaded.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use thiserror::Error;
use tracing::{debug, info, info_span, trace, warn};

use crate::diagrams::check::{PerturbativeOrder, SupportedProcess};
use crate::diagrams::resolve::ResolveError;
use crate::diagrams::squared::SquaredRequest;
use crate::diagrams::CouplingOp;
use crate::diagrams::{
    generate_from_proc_card_in, DiagramError, DiagramSet, EnumerationPool, LineSets, ModelImport,
    SupportedCard,
};
use crate::helas::color::colorize::colorize_process;
use crate::helas::color::tensor::ColorAlgebraError;
use crate::progress;
use crate::runcard::amcatnlo::NloRunCard;
use crate::runcard::process_defaults::ProcessFacts;
use crate::runcard::{RunCard, RunCardError};
use crate::ufo::identity::ModelIdentity;
use crate::ufo::loaded::{LoadedModel, FULL_RESTRICTION};
use crate::ufo::loop_model::{LoopModel, LoopModelError, ParsedLoopContent};
use crate::ufo::loop_sm;
use crate::ufo::names::ParticleNaming;
use crate::ufo::sm::SMRestrict;
use crate::ufo::{EvaluatedModel, UFOModel, UfoError};

/// Report a resolved model and hand it straight back.
///
/// The digest rides on the headline because it is the only part of the report a
/// second run can compare: two models with the same label and different contents
/// differ nowhere else in what is said about them.
fn describe(loaded: LoadedModel) -> LoadedModel {
    let (model, identity) = (&loaded.model, &loaded.identity);
    info!("model {} ({})", identity.label(), identity.digest);
    debug!(
        particles = model.particles.len(),
        vertices = model.vertices.len(),
        couplings = model.couplings.len(),
        parameters = model.params.externals.len() + model.params.internals.len(),
        lorentz = model.lorentz.len(),
        "model contents"
    );
    let orders: Vec<String> = model
        .order_hierarchy
        .iter()
        .map(|(name, hierarchy)| format!("{name}={hierarchy}"))
        .collect();
    debug!("coupling-order hierarchy: {}", orders.join(" "));
    if tracing::enabled!(tracing::Level::TRACE) {
        for vertex in model.vertices.values() {
            let structures: Vec<&str> = vertex
                .lorentz
                .iter()
                .map(|&id| model.lorentz_struct(id).structure.as_str())
                .collect();
            trace!("vertex {}: {}", vertex.name, structures.join(" | "));
        }
    }
    progress::step(progress::stage::UFO_LOAD, 1, Some(1));
    loaded
}

/// A model an `import model` directive names, and where its files are.
enum ModelSource {
    /// A built-in model under a restriction, or `None` for none (`-full`).
    InternedSm(Option<SMRestrict>),
    InternedLoopSm(Option<SMRestrict>, ParticleNaming),
    Directory {
        dir: PathBuf,
        restriction: DirectoryRestriction,
        naming: ParticleNaming,
        name: String,
        /// The restriction's name in the model's identity.
        label: String,
    },
}

enum DirectoryRestriction {
    /// No card is applied, not even the directory's `restrict_default.dat`.
    Full,
    /// This card, or the directory's default one.
    Card(Option<PathBuf>),
}

impl ModelSource {
    fn load(&self) -> Result<LoadedModel, UfoError> {
        match self {
            ModelSource::InternedSm(Some(restrict)) => Ok(LoadedModel::interned_sm(*restrict)),
            ModelSource::InternedSm(None) => LoadedModel::interned_sm_full(),
            ModelSource::InternedLoopSm(Some(restrict), naming) => {
                LoadedModel::interned_loop_sm(*restrict, *naming)
                    .ok_or_else(|| unknown_loop_sm(restrict.suffix().to_owned()))
            }
            ModelSource::InternedLoopSm(None, naming) => {
                Ok(LoadedModel::interned_loop_sm_full(*naming))
            }
            ModelSource::Directory {
                dir,
                restriction: DirectoryRestriction::Full,
                naming,
                name,
                ..
            } => LoadedModel::from_dir_full(dir, *naming, name),
            ModelSource::Directory {
                dir,
                restriction: DirectoryRestriction::Card(card),
                naming,
                name,
                label,
            } => LoadedModel::from_dir(dir, card.as_deref(), *naming, name, label),
        }
    }
}

/// The names of the Standard Model restrictions `has` selects, for a message.
fn suffixes(has: impl Fn(SMRestrict) -> bool) -> String {
    let names: Vec<&str> = (SMRestrict::ALL.iter())
        .filter(|&&v| has(v))
        .map(|v| v.suffix())
        .collect();
    names.join(", ")
}

fn unknown_loop_sm(variant: String) -> UfoError {
    UfoError::UnknownLoopSmRestrict {
        variant,
        known: suffixes(|v| loop_sm::restrict_card_text(v).is_some()),
    }
}

/// Warn where a parameter card entry both models have is at another value in `used`: their
/// restriction cards of one name need not agree (`no_widths` has another Higgs mass).
fn warn_of_other_defaults(asked: &LoadedModel, used: &LoadedModel) {
    let values = |m: &LoadedModel| EvaluatedModel::from_model(m.model.clone()).param_values;
    let (before, after) = (values(asked), values(used));
    let moved: Vec<String> = (asked.model.params.externals.iter())
        .filter_map(|p| {
            let (a, b) = (before.get(&p.name)?.re, after.get(&p.name)?.re);
            (a != b).then(|| format!("{} = {b} (was {a})", p.name))
        })
        .collect();
    if !moved.is_empty() {
        warn!(
            "{} has other default parameters than {}: {}",
            used.identity.label(),
            asked.identity.label(),
            moved.join(", ")
        );
    }
}

/// Coordinates model loading for the CLI: maps a parsed `import model` spec to a
/// concrete [`UFOModel`].
#[derive(Debug, Clone)]
pub struct GlobalConfig {
    /// Directory searched for non-SM UFO models (`<ufo_search_path>/<name>/`).
    pub ufo_search_path: PathBuf,
    /// Explicit restrict-card path, overriding a directive's `-<variant>` suffix
    /// and the default `restrict_default.dat` discovery (non-SM models only).
    pub restrict_path_override: Option<PathBuf>,
    /// Optional MadGraph `run_card.dat`; absent → MadGraph's default card for
    /// the process ([`load_run_card`](Self::load_run_card)).
    pub run_card_path: Option<PathBuf>,
}

impl GlobalConfig {
    /// Resolve an `import model` directive to a loaded model.
    ///
    /// - Absent directive → the interned SM default (`import model sm`).
    /// - `sm` (with optional `-<variant>` suffix) → the interned SM variant.
    /// - `loop_sm`, where `ufo_search_path` has no directory of that name → the interned
    ///   `loop_sm` variant.
    /// - Any other model name → loaded from `ufo_search_path/<name>/`.
    #[cfg(test)]
    pub(crate) fn load_ufo(&self, spec: &Option<ModelImport>) -> Result<Arc<UFOModel>, UfoError> {
        self.load_ufo_with_identity(spec).map(|(model, _)| model)
    }

    /// Resolve an `import model` directive to a loaded model together with the
    /// [`ModelIdentity`] of the assets it was built from.
    pub fn load_ufo_with_identity(
        &self,
        spec: &Option<ModelImport>,
    ) -> Result<(Arc<UFOModel>, ModelIdentity), UfoError> {
        self.load_model(spec)
            .map(|loaded| (loaded.model, loaded.identity))
    }

    /// Resolve an `import model` directive to a [`LoadedModel`]: the model, its
    /// identity, the restricted parsed model both come from, and its particle
    /// naming.
    ///
    /// Loading and identifying share this one resolution so the digest can never
    /// describe a different model than the one returned.
    pub fn load_model(&self, spec: &Option<ModelImport>) -> Result<LoadedModel, UfoError> {
        let _span = info_span!("ufo_load").entered();
        progress::step(progress::stage::UFO_LOAD, 0, Some(1));
        self.locate(spec.as_ref())?.load().map(describe)
    }

    /// Resolve an `import model` directive to a model with one-loop counterterms: its
    /// tree-level part as [`load_model`](Self::load_model) gives it, and the counterterms
    /// over that same load.
    ///
    /// `sm` has none, and stands for `loop_sm` under the restriction of the same name, as it
    /// does in MadGraph when a process asks for loops (`validate_model`,
    /// `madgraph/interface/loop_interface.py`).
    ///
    /// # Errors
    ///
    /// Those of `load_model`; [`LoopModelError::NoLoopContent`] for a model directory with a
    /// tree-level model.
    pub fn load_loop_model(
        &self,
        spec: &Option<ModelImport>,
    ) -> Result<(LoadedModel, LoopModel), LoopModelError> {
        let _span = info_span!("ufo_load").entered();
        progress::step(progress::stage::UFO_LOAD, 0, Some(1));
        let mut source = self.locate(spec.as_ref())?;
        let asked = match source {
            ModelSource::InternedSm(restriction) => {
                let asked = source.load()?;
                source = ModelSource::InternedLoopSm(restriction, ParticleNaming::default());
                Some(asked)
            }
            _ => None,
        };
        let loaded = source.load()?;
        if let Some(asked) = asked {
            info!(
                "{} has no one-loop counterterms; using {}, as MadGraph does",
                asked.identity.label(),
                loaded.identity.label()
            );
            warn_of_other_defaults(&asked, &loaded);
        }
        let loops = match &source {
            ModelSource::Directory { dir, .. } => {
                LoopModel::over(loaded.model.clone(), &ParsedLoopContent::parse(dir)?)?
            }
            ModelSource::InternedSm(_) | ModelSource::InternedLoopSm(..) => loop_sm::over(&loaded),
        };
        Ok((describe(loaded), loops))
    }

    /// Which model an `import model` directive names.
    fn locate(&self, spec: Option<&ModelImport>) -> Result<ModelSource, UfoError> {
        let Some(import) = spec else {
            return Ok(ModelSource::InternedSm(Some(SMRestrict::Default)));
        };
        // The restriction an interned model is asked for: `Some(None)` for the
        // unrestricted model, `None` for a name that is not a restriction.
        let restriction = || match import.restrict_variant.as_deref() {
            Some(FULL_RESTRICTION) => Some(None),
            suffix => SMRestrict::from_suffix(suffix).map(Some),
        };
        let unknown = || import.restrict_variant.clone().unwrap_or_default();

        // The SM's particle names are MadGraph's defaults, so `--modelname`
        // leaves the interned model as it is (`names::tests::the_sm_is_unchanged`).
        if import.name == "sm" {
            return restriction().map(ModelSource::InternedSm).ok_or_else(|| {
                UfoError::UnknownSmRestrict {
                    variant: unknown(),
                    known: suffixes(|_| true),
                }
            });
        }

        // Non-SM model: read from the UFO search path. As in MadGraph
        // (`get_path_restrict`, `import_ufo.py` L201-L231), the whole argument
        // names the model when a directory has that name, and otherwise the
        // part after the last `-` names its restriction.
        let (name, variant) = match &import.restrict_variant {
            Some(v) => {
                let whole = format!("{}-{v}", import.name);
                if self.ufo_search_path.join(&whole).is_dir() {
                    (whole, None)
                } else {
                    (import.name.clone(), Some(v.as_str()))
                }
            }
            None => (import.name.clone(), None),
        };
        let dir = self.ufo_search_path.join(&name);
        // A directory the user has comes before the built-in copy.
        if name == loop_sm::NAME && self.restrict_path_override.is_none() && !dir.is_dir() {
            return restriction()
                .map(|r| ModelSource::InternedLoopSm(r, import.particle_naming))
                .ok_or_else(|| unknown_loop_sm(unknown()));
        }
        let restriction = match (&self.restrict_path_override, variant) {
            (Some(path), _) => DirectoryRestriction::Card(Some(path.clone())),
            (None, Some(FULL_RESTRICTION)) => DirectoryRestriction::Full,
            (None, v) => {
                DirectoryRestriction::Card(v.map(|v| dir.join(format!("restrict_{v}.dat"))))
            }
        };
        Ok(ModelSource::Directory {
            dir,
            restriction,
            naming: import.particle_naming,
            name,
            label: variant.unwrap_or("default").to_owned(),
        })
    }

    /// Resolve the run card for the processes of `parsed`: parse
    /// [`run_card_path`](Self::run_card_path) if set, and otherwise build
    /// MadGraph's default card for them, as its `output` writes it.
    ///
    /// For a `1 → n` decay that is [`RunCard::decay_default`] (every cut
    /// removed). For a scattering process it is [`RunCard::scattering_default`]
    /// over what MadGraph reads off its matrix elements, which `facts` supplies
    /// ([`process_facts`]). `facts` is called only for that last card and for
    /// aMC@NLO's ([`load_any_run_card`](Self::load_any_run_card)), so any other run
    /// card or a decay costs nothing to supply facts for, and a card that is
    /// refused is refused before they are computed.
    pub fn load_run_card<E: From<LoadRunCardError>>(
        &self,
        parsed: &SupportedCard,
        model: &UFOModel,
        facts: impl FnOnce() -> Result<ProcessFacts, E>,
    ) -> Result<RunCard, E> {
        self.load_any_run_card(parsed, model, facts)
            .map(|read| read.card)
    }

    /// [`load_run_card`](Self::load_run_card), with what the card of a
    /// next-to-leading-order process says beside its settings. Of such a process a given
    /// card may be aMC@NLO's ([`NloRunCard::parse`]), and `facts` are then called for.
    pub fn load_any_run_card<E: From<LoadRunCardError>>(
        &self,
        parsed: &SupportedCard,
        model: &UFOModel,
        facts: impl FnOnce() -> Result<ProcessFacts, E>,
    ) -> Result<NloRunCard, E> {
        /// A failure of the card, or one of `facts`.
        enum Failure<E> {
            Card(RunCardError),
            Facts(E),
        }
        impl<E> From<RunCardError> for Failure<E> {
            fn from(e: RunCardError) -> Self {
                Failure::Card(e)
            }
        }
        let next_to_leading =
            parsed.perturbative_order() == PerturbativeOrder::NloQcd && !parsed.is_decay();
        if let (Some(path), true) = (&self.run_card_path, next_to_leading) {
            return NloRunCard::parse_file(path, || facts().map_err(Failure::Facts)).map_err(|e| {
                match e {
                    Failure::Card(e) => LoadRunCardError::from(e).into(),
                    Failure::Facts(e) => e,
                }
            });
        }
        self.load_leading_order_run_card(parsed, model, facts)
            .map(NloRunCard::of_leading_order)
    }

    fn load_leading_order_run_card<E: From<LoadRunCardError>>(
        &self,
        parsed: &SupportedCard,
        model: &UFOModel,
        facts: impl FnOnce() -> Result<ProcessFacts, E>,
    ) -> Result<RunCard, E> {
        if let Some(path) = &self.run_card_path {
            return Ok(RunCard::parse_file(path).map_err(LoadRunCardError::from)?);
        }
        if parsed.is_decay() {
            return Ok(RunCard::decay_default());
        }
        if let Some(particle) = massless_coloured_scalar(model) {
            return Err(LoadRunCardError::FixedScaleModel { particle }.into());
        }
        let facts = facts()?;
        Ok(RunCard::scattering_default(&facts).map_err(LoadRunCardError::from)?)
    }
}

/// Why [`GlobalConfig::load_run_card`] has no card.
#[derive(Debug, Error)]
pub enum LoadRunCardError {
    #[error(transparent)]
    Card(#[from] RunCardError),
    #[error(transparent)]
    Facts(#[from] ProcessFactsError),
    /// A model with a massless coloured scalar. MadGraph marks it `fix_scale`
    /// (`import_ufo.py:576-579`): its default card fixes both scales and turns
    /// matching off, and `launch` refuses any card that runs a scale
    /// (`common_run_interface.py:6563`). That card is not built here.
    #[error(
        "the model has the massless coloured scalar {particle}, for which MadGraph's default run \
         card fixes the renormalisation and factorisation scales and its launch refuses running \
         ones; that default is not built here, so pass a run card with fixed_ren_scale = T and \
         fixed_fac_scale = T"
    )]
    FixedScaleModel { particle: String },
}

/// Why [`process_facts`] could not read a card's processes.
#[derive(Debug, Error)]
pub enum ProcessFactsError {
    /// The default card reads the generated subprocesses, and they could not be
    /// generated.
    #[error("cannot enumerate the processes the default card is built for: {0}")]
    Process(#[from] DiagramError),
    /// The default card reads the colour basis of every subprocess, and one
    /// could not be built.
    #[error("cannot build the colour basis the default card reads: {0}")]
    Colour(#[from] ColorAlgebraError),
}

/// A massless coloured scalar of `model`, MadGraph's `colored_scalar`
/// (`import_ufo.py:1330-1333`): spin 0, not a colour singlet, zero mass.
fn massless_coloured_scalar(model: &UFOModel) -> Option<String> {
    model
        .particles
        .values()
        .find(|p| p.spin == 1 && p.color != 1 && p.mass_param.eq_ignore_ascii_case("ZERO"))
        .map(|p| p.name.clone())
}

/// What MadGraph's `create_default_for_process` reads off the processes of
/// `parsed` ([`ProcessFacts`]), given the card's enumeration `lines` under
/// `model` ([`enumerate_lines_in`](crate::diagrams::enumerate_lines_in)).
///
/// MadGraph's matrix elements are the card's subprocesses, each line's in
/// turn. A decay-chain line's first process is its core: its legs are read
/// from the core enumerated again without the decays, on `pool`, which is the
/// only enumeration done here. A card with no decay chain enumerates nothing.
pub fn process_facts(
    parsed: &SupportedCard,
    model: &UFOModel,
    lines: &LineSets,
    pool: EnumerationPool,
) -> Result<ProcessFacts, ProcessFactsError> {
    assert_eq!(
        lines.per_line.len(),
        parsed.processes.len(),
        "one enumerated line per process line"
    );
    let pdg = |name: &String| {
        let id = model
            .particle_id(name)
            .expect("an enumerated leg is a model particle");
        model.particle(id).pdg_code
    };

    let mut facts = ProcessFacts::default();
    for (process, line) in parsed.processes.iter().zip(lines.lines()) {
        let core = if process.decays.is_empty() {
            None
        } else {
            let card = SupportedCard {
                model: parsed.model.clone(),
                processes: vec![SupportedProcess {
                    decays: Vec::new(),
                    ..process.clone()
                }],
            };
            Some(generate_from_proc_card_in(&card, model, pool)?)
        };
        for set in core.as_deref().unwrap_or(line) {
            facts.core_legs.push(
                set.particles_in
                    .iter()
                    .chain(&set.particles_out)
                    .map(pdg)
                    .collect(),
            );
        }
    }
    let sets = &lines.sets;
    for set in sets {
        for (beam, name) in facts.beams.iter_mut().zip(&set.particles_in) {
            beam.insert(pdg(name));
        }
    }

    let mut coloured: Vec<i64> = model
        .particles
        .values()
        .filter(|p| p.color > 1 && p.spin > 0)
        .map(|p| p.pdg_code.abs())
        .collect();
    coloured.sort_unstable();
    coloured.dedup();
    facts.coloured_pdgs = coloured;

    facts.non_qcd_gluon_emission = uses_non_qcd_gluon_emission(sets, model);
    facts.onshell_veto = parsed
        .processes
        .iter()
        .any(|p| !p.forbidden_onshell_s_channels.is_empty());
    let qcd_free = parsed.processes.iter().all(bounds_qcd_at_zero);
    facts.qcd_free_single_color = qcd_free && single_color(sets, model)?;
    set_interference_facts(&mut facts, parsed, sets, model)?;
    Ok(facts)
}

/// Set the [`ProcessFacts::interference`] and
/// [`ProcessFacts::interference_single_color`] of `facts` from the card and its
/// sets. They are not serialized, so a diagram artifact's reader sets them here
/// again from the card it records.
pub(crate) fn set_interference_facts(
    facts: &mut ProcessFacts,
    parsed: &SupportedCard,
    sets: &[DiagramSet],
    model: &UFOModel,
) -> Result<(), ProcessFactsError> {
    let mut interference = false;
    for p in &parsed.processes {
        interference |= prints_squared_orders(p, model).map_err(DiagramError::from)?;
    }
    facts.interference = interference;
    facts.interference_single_color = facts.interference && single_color(sets, model)?;
    Ok(())
}

/// Whether a process line bounds `QCD` at 0 in MadGraph's `orders`, which
/// `banner.py:5001-5004` reads: an amplitude bound of 0 as written, or, on a line
/// with squared orders and no amplitude bound, the bound its `QCD^2` (or `aS`)
/// value implies (`madgraph_interface.py:4994-4999`).
fn bounds_qcd_at_zero(p: &SupportedProcess) -> bool {
    if p.orders.iter().any(|o| o.name == "QCD" && o.value == 0) {
        return true;
    }
    let bounded = p
        .orders
        .iter()
        .any(|o| matches!(o.op, CouplingOp::Le | CouplingOp::Eq | CouplingOp::ExactEq));
    !bounded
        && p.squared_orders.iter().any(|s| {
            let qcd = if s.alias {
                s.name == "aS"
            } else {
                s.name == "QCD"
            };
            qcd && s.value == 0 && s.op != CouplingOp::Gt
        })
}

/// Whether a process line's MadGraph process string prints a `^2`, which is what
/// sets the run card's interference defaults (`banner.py:4972-4977`, which
/// reads the `Process` objects of the generated matrix elements): a
/// squared-order constraint on an order but `WEIGHTED`, other than one an
/// amplitude `==` or `>` implies
/// ([`SquaredRequest::prints_in_process_string`]).
fn prints_squared_orders(p: &SupportedProcess, model: &UFOModel) -> Result<bool, ResolveError> {
    Ok(SquaredRequest::resolve(&p.squared_orders, model)?
        .is_some_and(|request| request.prints_in_process_string(&p.orders, model)))
}

/// Whether some subprocess uses a coupling of a vertex that emits a gluon among
/// coloured particles only, with no QCD coupling order: MadGraph's test for the
/// `MLM` limitation of a matrix element (`export_v4.py:4779-4791`), on the
/// vertices `import_ufo.py:1836-1842` counts.
fn uses_non_qcd_gluon_emission(sets: &[DiagramSet], model: &UFOModel) -> bool {
    let used: HashSet<_> = sets
        .iter()
        .flat_map(|set| &set.diagrams)
        .flat_map(|diagram| &diagram.vertices)
        .flat_map(|vertex| model.vertex_def(vertex.interaction).couplings.values())
        .copied()
        .collect();
    model.vertices.values().any(|vertex| {
        let particles: Vec<_> = vertex
            .particles
            .iter()
            .map(|&id| model.particle(id))
            .collect();
        particles.iter().any(|p| p.pdg_code == 21)
            && particles.iter().all(|p| p.color != 1)
            && vertex.couplings.values().any(|&coupling| {
                !model.coupling_def(coupling).orders.contains_key("QCD") && used.contains(&coupling)
            })
    })
}

/// Whether the colour basis of every subprocess is at a single power of `Nc`:
/// MadGraph's `single_color`, which `export_v4.py:1340` clears on any colour
/// flow below the basis's leading power.
fn single_color(sets: &[DiagramSet], model: &UFOModel) -> Result<bool, ColorAlgebraError> {
    for set in sets {
        let basis = colorize_process(model, &set.diagrams)?;
        let powers: BTreeSet<_> = basis
            .elements
            .iter()
            .flat_map(|e| &e.contributions)
            .map(|c| c.coeff.nc_power)
            .collect();
        if powers.len() > 1 {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use crate::diagrams::resolve::particle_by_pdg;
    use crate::runcard::ParamValue;
    use crate::ufo::sm::sm_model;

    fn config() -> GlobalConfig {
        GlobalConfig {
            ufo_search_path: PathBuf::from("/nonexistent"),
            restrict_path_override: None,
            run_card_path: None,
        }
    }

    #[test]
    fn none_and_sm_return_interned_default() {
        let cfg = config();
        let a = cfg.load_ufo(&None).unwrap();
        let b = cfg
            .load_ufo(&Some(ModelImport {
                name: "sm".into(),
                restrict_variant: None,
                particle_naming: Default::default(),
            }))
            .unwrap();
        // Same interned Arc for the default SM in both paths.
        assert!(Arc::ptr_eq(&a, &b));
        assert!(Arc::ptr_eq(&a, &sm_model(SMRestrict::Default)));
    }

    #[test]
    fn sm_variant_suffix_maps_to_interned() {
        let cfg = config();
        let m = cfg
            .load_ufo(&Some(ModelImport {
                name: "sm".into(),
                restrict_variant: Some("lepton_masses".into()),
                particle_naming: Default::default(),
            }))
            .unwrap();
        assert!(Arc::ptr_eq(&m, &sm_model(SMRestrict::LeptonMasses)));
    }

    /// `sm`, by name or by default, and `loop_sm` are one loop model under one restriction,
    /// the counterterms are over the very model handed back with them, and without loops
    /// `sm` is still `sm`. The massless quarks, which are the ones the loops have, are four
    /// without a restriction named and five under `no_b_mass`.
    ///
    /// Catches a restriction lost between the two models, and counterterms over another load
    /// of the model, which no amplitude would accept.
    #[test]
    fn sm_with_loops_is_loop_sm_under_the_same_restriction() {
        let cfg = config();
        for (spec, label, light) in [
            (None, "loop_sm-default", 4),
            (import("sm", None), "loop_sm-default", 4),
            (import("loop_sm", None), "loop_sm-default", 4),
            (import("sm", Some("no_b_mass")), "loop_sm-no_b_mass", 5),
            (import("loop_sm", Some("no_b_mass")), "loop_sm-no_b_mass", 5),
            (import("sm", Some("full")), "loop_sm-full", 3),
            (
                import("loop_sm", Some("ckm_no_b_mass")),
                "loop_sm-ckm_no_b_mass",
                5,
            ),
        ] {
            let (loaded, loops) = cfg.load_loop_model(&spec).unwrap();
            assert_eq!(loaded.identity.label(), label);
            assert!(Arc::ptr_eq(&loaded.model, loops.model()));
            assert_eq!(loops.vertices.len(), 103);
            let evaluated = EvaluatedModel::from_model(loaded.model.clone());
            let massless = |pdg: &i64| {
                let quark = particle_by_pdg(&loaded.model, *pdg).unwrap();
                evaluated.mass(loaded.model.particle_id(&quark.name).unwrap()) == 0.0
            };
            assert_eq!((1..=6).filter(massless).count(), light, "{label}");
            let tree = cfg.load_model(&spec).unwrap().identity;
            let name = spec.map_or("sm".to_owned(), |s| s.name);
            assert!(tree.label().starts_with(&format!("{name}-")));
        }
    }

    /// A restriction `loop_sm` has no card for is refused with those it has, and a directory
    /// with a tree-level model as one.
    #[test]
    fn models_without_loops_are_refused_by_name() {
        let refusal = |cfg: &GlobalConfig, spec| {
            let error = cfg.load_loop_model(&spec).err().unwrap();
            error.to_string()
        };
        let text = refusal(&config(), import("sm", Some("no_t_mass")));
        assert!(
            text.contains("no_t_mass") && text.contains("zeromass_ckm"),
            "{text}"
        );
        let toys = GlobalConfig {
            ufo_search_path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo"),
            ..config()
        };
        let text = refusal(&toys, import("vibegraph_toy_UFO", None));
        assert!(text.contains("it is a tree-level model"), "{text}");
    }

    /// The identity handed back describes the variant that was actually resolved,
    /// down to the restrict card's bytes — the property a later run's refusal
    /// rests on. It cannot detect a digest that is wrong in the *same* way on both
    /// sides of a comparison; `ufo::identity` pins the digest's inputs instead.
    #[test]
    fn identity_follows_the_resolved_variant() {
        let cfg = config();
        let (_, default) = cfg.load_ufo_with_identity(&None).unwrap();
        let (_, no_b) = cfg
            .load_ufo_with_identity(&Some(ModelImport {
                name: "sm".into(),
                restrict_variant: Some("no_b_mass".into()),
                particle_naming: Default::default(),
            }))
            .unwrap();
        assert_eq!(default.label(), "sm-default");
        assert_eq!(no_b.label(), "sm-no_b_mass");
        assert_ne!(default.digest, no_b.digest);
    }

    fn import(name: &str, variant: Option<&str>) -> Option<ModelImport> {
        Some(ModelImport {
            name: name.into(),
            restrict_variant: variant.map(Into::into),
            particle_naming: Default::default(),
        })
    }

    /// The external parameters a card may move: neither locked to zero, fixed
    /// at one, nor merged into another.
    fn free_parameters(model: &UFOModel) -> BTreeSet<String> {
        model
            .params
            .free_externals()
            .map(|p| p.name.clone())
            .collect()
    }

    /// `import model sm-full` is the interned SM with no restriction at all,
    /// while a bare `sm` applies `restrict_default.dat`: the default's locked
    /// zeros are free in the full model, and its pruned vertices are back.
    #[test]
    fn sm_full_applies_no_restriction() {
        let cfg = config();
        let (full, full_id) = cfg
            .load_ufo_with_identity(&import("sm", Some("full")))
            .unwrap();
        let (bare, bare_id) = cfg.load_ufo_with_identity(&import("sm", None)).unwrap();
        assert_eq!(full_id.label(), "sm-full");
        assert_ne!(full_id.digest, bare_id.digest);

        assert!(full.params.zeros.is_empty(), "{:?}", full.params.zeros);
        assert!(full.params.ones.is_empty() && full.params.merged.is_empty());
        assert!(!bare.params.zeros.is_empty());
        let (free_full, free_bare) = (free_parameters(&full), free_parameters(&bare));
        assert!(free_full.is_superset(&free_bare));
        for zeroed in &bare.params.zeros {
            assert!(free_full.contains(zeroed), "{zeroed}");
        }
        assert!(full.vertices.len() > bare.vertices.len());
        // The externals keep `parameters.py`'s values.
        let unrestricted = crate::ufo::sm::sm_parsed_model();
        assert_eq!(full.params.externals, unrestricted.params.externals);
    }

    /// A UFO directory that ships `restrict_default.dat`: a bare name applies
    /// it, `-full` applies nothing, and a directory whose own name holds a `-`
    /// is found by its whole name before the suffix is split off.
    #[test]
    fn full_on_a_ufo_directory_skips_its_default_restriction() {
        let tmp = tempfile::tempdir().unwrap();
        let toy =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo/vibegraph_toy_UFO");
        for dir in ["toy", "toy-x"] {
            let to = tmp.path().join(dir);
            std::fs::create_dir(&to).unwrap();
            for entry in std::fs::read_dir(&toy).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_file() {
                    std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
                }
            }
            std::fs::copy(
                toy.join("restrict_dipole.dat"),
                to.join("restrict_default.dat"),
            )
            .unwrap();
        }
        let cfg = GlobalConfig {
            ufo_search_path: tmp.path().to_path_buf(),
            ..config()
        };
        let load = |name: &str, variant: Option<&str>| {
            cfg.load_ufo_with_identity(&import(name, variant))
                .unwrap_or_else(|e| panic!("{name}-{variant:?}: {e}"))
        };

        let (bare, bare_id) = load("toy", None);
        let (_, dipole_id) = load("toy", Some("dipole"));
        let (full, full_id) = load("toy", Some("full"));
        assert_eq!(bare_id.digest, dipole_id.digest);
        assert_eq!(full_id.label(), "toy-full");
        assert_ne!(full_id.digest, bare_id.digest);
        assert!(
            bare.params.zeros.contains("gtens"),
            "{:?}",
            bare.params.zeros
        );
        assert!(full.params.zeros.is_empty(), "{:?}", full.params.zeros);
        assert!(free_parameters(&full).contains("gtens"));
        assert!(full.vertices.len() > bare.vertices.len());
        let unrestricted = crate::ufo::ParsedModel::parse(&tmp.path().join("toy")).unwrap();
        assert_eq!(full.params.externals, unrestricted.params.externals);

        // `toy-x` is a directory, so it is the model, under its default.
        let (_, whole_id) = load("toy", Some("x"));
        assert_eq!(whole_id.label(), "toy-x-default");
        assert_eq!(whole_id.digest, bare_id.digest);
        let (_, whole_full_id) = load("toy-x", Some("full"));
        assert_eq!(whole_full_id.label(), "toy-x-full");
        assert_eq!(whole_full_id.digest, full_id.digest);
    }

    /// [`process_facts`] of `parsed` over an enumeration made for them.
    fn enumerated_facts(
        parsed: &SupportedCard,
        model: &UFOModel,
    ) -> Result<ProcessFacts, LoadRunCardError> {
        let lines = crate::diagrams::enumerate_lines_in(parsed, model, EnumerationPool::Serial)
            .map_err(ProcessFactsError::from)?;
        Ok(process_facts(
            parsed,
            model,
            &lines,
            EnumerationPool::Serial,
        )?)
    }

    /// The run card `cfg` resolves for `proc_card` under its own model.
    fn run_card_for(cfg: &GlobalConfig, proc_card: &str) -> RunCard {
        let parsed = crate::diagrams::parse_proc_card(proc_card, &Default::default()).unwrap();
        let model = cfg.load_ufo(&parsed.model).unwrap();
        cfg.load_run_card(&parsed, &model, || enumerated_facts(&parsed, &model))
            .unwrap()
    }

    /// The facts as MadGraph reads them, computed independently of
    /// [`process_facts`]'s reuse of the card's enumeration: every process line
    /// enumerated on its own card, and a decay-chain line's core again without
    /// its decays.
    fn per_line_facts(parsed: &SupportedCard, model: &UFOModel) -> ProcessFacts {
        let pdg = |name: &String| model.particle(model.particle_id(name).unwrap()).pdg_code;
        let enumerate = |process: SupportedProcess| {
            let card = SupportedCard {
                model: parsed.model.clone(),
                processes: vec![process],
            };
            generate_from_proc_card_in(&card, model, EnumerationPool::Serial).unwrap()
        };
        let mut facts = ProcessFacts::default();
        let mut sets = Vec::new();
        for process in &parsed.processes {
            let line = enumerate(process.clone());
            let core = (!process.decays.is_empty()).then(|| {
                enumerate(SupportedProcess {
                    decays: Vec::new(),
                    ..process.clone()
                })
            });
            for set in core.as_ref().unwrap_or(&line) {
                let legs = set.particles_in.iter().chain(&set.particles_out);
                facts.core_legs.push(legs.map(pdg).collect());
            }
            sets.extend(line);
        }
        for set in &sets {
            for (beam, name) in facts.beams.iter_mut().zip(&set.particles_in) {
                beam.insert(pdg(name));
            }
        }
        let mut coloured: Vec<i64> = model
            .particles
            .values()
            .filter(|p| p.color > 1 && p.spin > 0)
            .map(|p| p.pdg_code.abs())
            .collect();
        coloured.sort_unstable();
        coloured.dedup();
        facts.coloured_pdgs = coloured;
        facts.non_qcd_gluon_emission = uses_non_qcd_gluon_emission(&sets, model);
        facts.onshell_veto = parsed
            .processes
            .iter()
            .any(|p| !p.forbidden_onshell_s_channels.is_empty());
        let qcd_free = parsed.processes.iter().all(bounds_qcd_at_zero);
        facts.qcd_free_single_color = qcd_free && single_color(&sets, model).unwrap();
        set_interference_facts(&mut facts, parsed, &sets, model).unwrap();
        facts
    }

    /// The default card is the same whether its facts are read off the card's
    /// own enumeration, banked in a diagram artifact that is written and read
    /// back, or computed line by line as MadGraph reads them: the facts compare
    /// equal (core legs in order included) and so do the three `RunCard`s,
    /// field by field. The cards cover a plain scattering line, lines sharing
    /// a process number, a decay chain beside a plain line (so the core and
    /// the line differ and the lines' slices must line up), a b-initiated
    /// subprocess raising `maxjetflavor`, matching from mixed multiplicities,
    /// a polarized line and a `QCD=0` line.
    ///
    /// Cannot detect an error the per-line reference shares (it reads the same
    /// rules off the same subprocesses), nor a fact the default card does not
    /// read.
    #[test]
    fn default_card_from_banked_facts_equals_the_enumerated_one() {
        use crate::diagrams::artifact::DiagramArtifact;
        use crate::ufo::loaded::LoadedModel;

        let dir = tempfile::tempdir().unwrap();
        let cases = [
            ("import model sm\ngenerate p p > e+ e-\n", None),
            (
                "import model sm\ngenerate p p > e+ e- @1\nadd process p p > e+ e- j @1\n\
                 add process p p > mu+ mu- @1\n",
                None,
            ),
            (
                "import model sm\ngenerate p p > e+ e-\nadd process p p > z j, z > e+ e-\n",
                None,
            ),
            (
                "import model sm-no_b_mass\ngenerate p p > w+, w+ > e+ ve\n\
                 add process b b~ > z, z > e+ e-\n",
                Some(SMRestrict::NoBMass),
            ),
            ("import model sm\ngenerate e+ e- > w+{0} w-\n", None),
            ("import model sm\ngenerate e+ e- > u u~ QCD=0\n", None),
        ];
        let mut saw = (false, false, false);
        for (index, (text, restrict)) in cases.into_iter().enumerate() {
            let parsed = crate::diagrams::parse_proc_card(text, &Default::default()).unwrap();
            let loaded = LoadedModel::interned_sm(restrict.unwrap_or(SMRestrict::Default));
            let model = &loaded.model;

            let reference = per_line_facts(&parsed, model);
            let enumerated = enumerated_facts(&parsed, model).unwrap();
            assert_eq!(enumerated, reference, "{text}");

            let path = dir.path().join(format!("{index}.bin.zst"));
            DiagramArtifact::enumerate(text, &parsed, &loaded, EnumerationPool::Serial)
                .unwrap()
                .write_to_path(&path, false)
                .unwrap();
            let (artifact, _) = DiagramArtifact::read_from_path(&path).unwrap();
            let banked = artifact.process_facts.expect("a scattering card");
            assert_eq!(banked, reference, "{text}");

            let cfg = config();
            let from = |facts: ProcessFacts| {
                cfg.load_run_card(&parsed, model, || Ok::<_, LoadRunCardError>(facts))
                    .unwrap()
            };
            let card = from(reference.clone());
            assert_eq!(from(enumerated), card, "{text}");
            assert_eq!(from(banked), card, "{text}");
            assert_eq!(
                run_card_for(&cfg, text),
                card,
                "{text}: the whole default-card path"
            );
            saw.0 |= card.maxjetflavor == 5;
            saw.1 |= card.int("ickkw") == 1;
            saw.2 |= card.int("SDE_strategy") == 2;
        }
        assert_eq!(saw, (true, true, true), "every rule the cases target fired");
    }

    /// `(maxjetflavor, asrwgtflavor)` of a card.
    fn flavours(rc: &RunCard) -> (i64, i64) {
        (rc.maxjetflavor, rc.int("asrwgtflavor"))
    }

    #[test]
    fn load_run_card_defaults_when_absent() {
        let rc = run_card_for(&config(), "generate p p > e+ e-\n");
        // An absent card yields the MadGraph LO defaults.
        assert_eq!(rc.ebeam1, 6500.0);
        assert_eq!(rc.float("ptl"), 10.0);
    }

    /// With no run card, `maxjetflavor` is the heaviest incoming quark of a
    /// generated subprocess, at least 4, as MadGraph's
    /// `create_default_for_process` writes it: 5 once a massless b is in the
    /// proton, 4 in the four-flavour model. `asrwgtflavor` stays at the
    /// template's 5 in both, as in the card MadGraph writes and reads back.
    #[test]
    fn absent_card_takes_the_jet_flavours_from_the_beams() {
        let cfg = config();
        let five = run_card_for(&cfg, "import model sm-no_b_mass\ngenerate p p > j j\n");
        assert_eq!(flavours(&five), (5, 5));
        let four = run_card_for(&cfg, "import model sm\ngenerate p p > j j\n");
        assert_eq!(flavours(&four), (4, 5));
    }

    /// Only the subprocesses that have a diagram count. Under a diagonal CKM no
    /// b-initiated subprocess makes a single W+, so `p p > w+` stays at 4 in the
    /// five-flavour model though `p` holds the b: MadGraph reads the flavours
    /// off its matrix elements, not off the multiparticle label.
    #[test]
    fn absent_card_counts_only_generated_subprocesses() {
        let cfg = config();
        let w = run_card_for(&cfg, "import model sm-no_b_mass\ngenerate p p > w+\n");
        assert_eq!(flavours(&w), (4, 5));
        let bb = run_card_for(&cfg, "import model sm-no_b_mass\ngenerate b b~ > z\n");
        assert_eq!(flavours(&bb), (5, 5));
    }

    /// Incoming leptons are no partons, so the template's `maxjetflavor` stays;
    /// a decay keeps it too. So does a subprocess whose only incoming quarks
    /// are tops: MadGraph takes the heaviest beam quark only when some incoming
    /// parton is a quark up to b, a gluon or a photon.
    #[test]
    fn absent_card_without_incoming_partons_keeps_the_template_flavours() {
        let cfg = config();
        let ee = run_card_for(&cfg, "import model sm-no_b_mass\ngenerate e+ e- > b b~\n");
        assert_eq!(flavours(&ee), (4, 5));
        let decay = run_card_for(&cfg, "import model sm-no_b_mass\ngenerate z > b b~\n");
        assert_eq!(flavours(&decay), (4, 5));
        let tt = run_card_for(&cfg, "import model sm\ngenerate t t~ > z\n");
        assert_eq!(flavours(&tt), (4, 5));
    }

    /// A run card that is given wins whatever the process, its own 4 included,
    /// and a card silent on the two keeps the template's values.
    #[test]
    fn an_explicit_card_keeps_its_jet_flavours() {
        let dir = tempfile::tempdir().unwrap();
        let card = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            GlobalConfig {
                run_card_path: Some(path),
                ..config()
            }
        };
        let five_flavour = "import model sm-no_b_mass\ngenerate p p > j j\n";
        let explicit = card("four.dat", "4 = maxjetflavor\n4 = asrwgtflavor\n");
        assert_eq!(flavours(&run_card_for(&explicit, five_flavour)), (4, 4));
        let silent = card("empty.dat", "");
        assert_eq!(flavours(&run_card_for(&silent, five_flavour)), (4, 5));
        let six = card("six.dat", "6 = maxjetflavor\n");
        let four_flavour = "import model sm\ngenerate p p > j j\n";
        assert_eq!(flavours(&run_card_for(&six, four_flavour)), (6, 5));
    }

    /// An unknown variant is refused as such, naming the variant asked for and
    /// every variant the built-in Standard Model has.
    #[test]
    fn unknown_sm_variant_names_the_known_ones() {
        let cfg = config();
        let err = cfg
            .load_ufo(&Some(ModelImport {
                name: "sm".into(),
                restrict_variant: Some("bogus".into()),
                particle_naming: Default::default(),
            }))
            .err()
            .expect("an unknown variant is refused");
        assert!(
            matches!(&err, UfoError::UnknownSmRestrict { variant, .. } if variant == "bogus"),
            "{err:?}"
        );
        let message = err.to_string();
        assert!(message.contains("'bogus'"), "{message}");
        for variant in SMRestrict::ALL {
            assert!(message.contains(variant.suffix()), "{message}");
        }
    }

    /// The card MadGraph 3.7.1's `output` wrote for a process, committed under
    /// `tests/data/mg_default_run_cards`.
    fn madgraph_card(name: &str) -> RunCard {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/mg_default_run_cards")
            .join(format!("{name}.dat"));
        RunCard::parse_file(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// Every parameter on which two cards differ, as `(name, ours, theirs)`,
    /// both as resolved and as an event file records them. The PDF fields are
    /// left out: the written card names MadGraph's built-in `nn23lo1` because
    /// that MadGraph has no LHAPDF, and this crate's template names the LHAPDF
    /// copy of the same set, 247000.
    fn differences(ours: &RunCard, theirs: &RunCard) -> Vec<(String, String, String)> {
        const PDF: [&str; 4] = ["pdlabel", "pdlabel1", "pdlabel2", "lhaid"];
        let table = |rc: &RunCard| -> BTreeMap<String, String> {
            rc.iter()
                .map(|(k, v)| (k.to_string(), format!("{v:?}")))
                .chain(
                    rc.banner_values()
                        .map(|(k, v)| (format!("banner:{k}"), format!("{v:?}"))),
                )
                .collect()
        };
        let (a, b) = (table(ours), table(theirs));
        a.keys()
            .chain(b.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|k| !PDF.contains(&k.trim_start_matches("banner:")))
            .filter(|k| a.get(*k) != b.get(*k))
            .map(|k| {
                let get = |t: &BTreeMap<String, String>| t.get(k).cloned().unwrap_or_default();
                (k.clone(), get(&a), get(&b))
            })
            .collect()
    }

    /// With no run card, `p p > e+ e-` plus `add process p p > e+ e- j` gets
    /// MadGraph's matched default: the second line differs from the first by a
    /// jet, so `create_default_for_process` turns MLM on. The whole card is
    /// compared with the one MadGraph wrote, so a rule that moved any other
    /// field would show here too; the matching fields are pinned by value as
    /// well, against the numbers that card holds. `ptj` resolves to `xqcut`
    /// under `auto_ptj_mjj`, and the event-file record keeps the card's 20.
    #[test]
    fn absent_card_on_mixed_jet_multiplicities_is_madgraphs_matched_card() {
        let rc = run_card_for(
            &config(),
            "import model sm\ngenerate p p > e+ e-\nadd process p p > e+ e- j\n",
        );
        let madgraph = madgraph_card("pp_ee_add_pp_ee_j");
        assert_eq!(differences(&rc, &madgraph), []);
        assert_eq!(rc.int("ickkw"), 1);
        assert_eq!(rc.float("xqcut"), 30.0);
        assert_eq!(rc.float("drjl"), 0.0);
        assert_eq!(rc.float("drjj"), 0.0);
        assert_eq!(rc.float("ptj"), 30.0);
        assert_eq!(rc.int("dynamical_scale_choice"), -1);
        assert_eq!(flavours(&rc), (4, 4));
        assert_eq!(
            rc.get("systematics_arguments").unwrap(),
            &ParamValue::Opaque(
                "['--mur=0.5,1,2', '--muf=0.5,1,2', '--pdf=errorset', '--alps=0.5,1,2']".into()
            )
        );
        assert_eq!(
            rc.get("sys_alpsfact").unwrap(),
            &ParamValue::Str("None".into()),
            "sys_alpsfact is hidden and not written, so MadEvent reads the template's"
        );
        let (_, settings) = rc.split().unwrap();
        let request = settings.systematics.request.expect("use_syst = T");
        assert_eq!(request.alps, [0.5, 1.0, 2.0]);
    }

    /// With no run card, `e+ e- > mu+ mu-` gets MadGraph's lepton beams:
    /// `lpp = 0`, 500 GeV each, systematics off. The whole card is compared with
    /// the one MadGraph wrote.
    #[test]
    fn absent_card_on_lepton_beams_is_madgraphs_lepton_card() {
        let rc = run_card_for(&config(), "import model sm\ngenerate e+ e- > mu+ mu-\n");
        assert_eq!(differences(&rc, &madgraph_card("ee_mumu")), []);
        assert_eq!((rc.lpp1, rc.lpp2), (0, 0));
        assert_eq!((rc.ebeam1, rc.ebeam2), (500.0, 500.0));
        assert_eq!(rc.get("use_syst"), Some(&ParamValue::Bool(false)));
        assert_eq!(rc.int("ickkw"), 0);
    }

    /// A model whose gluon vertices include ones without a QCD order (SMEFTsim's
    /// chromomagnetic operators) is MadGraph's `MLM` limitation once a
    /// subprocess uses one: the matching rule still fires, then `ickkw` goes
    /// back to 0 and the CKKW scale `-1` to 3, while `xqcut` and `--alps` stay.
    #[test]
    fn absent_card_under_the_mlm_limitation_is_madgraphs_card() {
        let cfg = GlobalConfig {
            ufo_search_path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo"),
            ..config()
        };
        let rc = run_card_for(
            &cfg,
            "import model SMEFTsim_topU3l_MwScheme_UFO-massless\n\
             generate g g > t t~ NP<=1\nadd process g g > t t~ g NP<=1\n",
        );
        assert_eq!(
            differences(&rc, &madgraph_card("smeft_gg_tt_add_gg_tt_g")),
            []
        );
        assert_eq!(rc.int("ickkw"), 0);
        assert_eq!(rc.float("xqcut"), 30.0);
        assert_eq!(rc.int("dynamical_scale_choice"), 3);
    }

    /// With no run card, a `p p > t t~` line with amplitude `==` or `>`
    /// constraints gets MadGraph's interference defaults (`dynamical_scale_choice
    /// = 3`, `use_syst = F`, `systematics_program = none`, `sde_strategy = 2`)
    /// exactly when its process string prints a `^2`: never for the squared
    /// order an amplitude `==` or `>` implies, nor for a written one equal to
    /// it in value and type; always for one that differs. Each whole card is
    /// compared with the one MadGraph 3.7.1 wrote for it, so the defaults are
    /// pinned by MadGraph's own output rather than by a reading of its source.
    ///
    /// Cannot detect a difference in which diagrams the implied squared order
    /// keeps: an amplitude `==`/`>` already bounds every diagram, so its implied
    /// squared order selects every term, and the cards say nothing about terms.
    #[test]
    fn absent_card_on_amplitude_order_constraints_is_madgraphs_card() {
        for (process, fixture, interference) in [
            ("p p > t t~ QED==0", "pp_ttx_qed_eq0", false),
            ("p p > t t~ QED>0", "pp_ttx_qed_gt0", false),
            ("p p > t t~ QED^2==0", "pp_ttx_qed2_eq0", true),
            (
                "p p > t t~ QED==0 QED^2==0",
                "pp_ttx_qed_eq0_qed2_eq0",
                false,
            ),
            ("p p > t t~ QED>0 QED^2>0", "pp_ttx_qed_gt0_qed2_gt0", false),
            (
                "p p > t t~ QED==0 QED^2<=0",
                "pp_ttx_qed_eq0_qed2_le0",
                true,
            ),
            (
                "p p > t t~ QCD==2 QCD^2==4",
                "pp_ttx_qcd_eq2_qcd2_eq4",
                false,
            ),
        ] {
            let rc = run_card_for(&config(), &format!("import model sm\ngenerate {process}\n"));
            assert_eq!(differences(&rc, &madgraph_card(fixture)), [], "{process}");
            let (scale, syst) = if interference { (3, false) } else { (-1, true) };
            assert_eq!(rc.int("dynamical_scale_choice"), scale, "{process}");
            assert_eq!(
                rc.get("use_syst"),
                Some(&ParamValue::Bool(syst)),
                "{process}"
            );
        }
    }

    /// The load error of an absent card for `proc_card`.
    fn default_card_error(proc_card: &str) -> String {
        let parsed = crate::diagrams::parse_proc_card(proc_card, &Default::default()).unwrap();
        let cfg = config();
        let model = cfg.load_ufo(&parsed.model).unwrap();
        cfg.load_run_card(&parsed, &model, || enumerated_facts(&parsed, &model))
            .expect_err(proc_card)
            .to_string()
    }

    /// Beams MadGraph writes and this crate does not run are refused by the
    /// rule a hand-written card meets, on the values MadGraph's card holds
    /// (`lpp1 = 0, lpp2 = 1` for `e- p` and `ve p`, `-3, 3` for W beams, a
    /// polarized neutrino beam, `pdlabel1 = eva` beside a proton).
    #[test]
    fn absent_card_on_unsupported_beams_is_refused_by_name() {
        for (proc_card, expected) in [
            ("generate e- p > e- j\n", "lpp1=0, lpp2=1"),
            ("generate ve p > e- j\n", "lpp1=0, lpp2=1"),
            ("generate w+ w- > h\n", "lpp1=-3, lpp2=3"),
            ("generate ve ve~ > e+ e-\n", "polbeam1"),
            ("generate w+ d > u g\n", "eva"),
        ] {
            let message = default_card_error(&format!("import model sm\n{proc_card}"));
            assert!(message.contains(expected), "{proc_card}: {message}");
        }
    }

    /// `sde_strategy` as MadGraph's `output` wrote it for each card (local
    /// MadGraph 3.7.1): 2 when every line bounds QCD at 0 over a single colour
    /// flow, unless the final state is all leptons from partonic beams or a
    /// line has `$`; a line with no QCD bound, or one on QED only, stays at 1.
    #[test]
    fn absent_card_sde_strategy_follows_madgraph() {
        for (process, sde) in [
            ("e+ e- > mu+ mu- QCD=0", 2),
            ("e+ e- > u u~ QCD=0", 2),
            ("e+ e- > u u~ u u~ QCD=0", 2),
            ("u u~ > z QCD=0", 2),
            ("p p > e+ e- QCD=0", 1),
            ("e+ e- > u u~ $ z QCD=0", 1),
            ("e+ e- > u u~ QED=2", 1),
            ("e+ e- > mu+ mu-", 1),
            ("p p > e+ e-", 1),
        ] {
            let rc = run_card_for(&config(), &format!("import model sm\ngenerate {process}\n"));
            assert_eq!(rc.int("SDE_strategy"), sde, "{process}");
        }
    }
}

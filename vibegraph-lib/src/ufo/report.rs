//! A restricted model's external parameters as data: what each one is, what a
//! parameter card may set it to, whether a reweight hypothesis may move it, and,
//! given a process, which of them reach its diagrams. Also the default
//! `param_card.dat` the restriction implies.
//!
//! Every decision here is read from the model's own state — the restriction's
//! zero, one and merged sets, the binder's value checks ([`super::bind`]) and the
//! reweight classification ([`crate::reweight`]) — so a reader of the report
//! holds no copy of those rules.
//!
//! The record is meant to grow by added fields: a later field on
//! [`ParameterRecord`] does not reshape the existing ones. A width a card sets
//! to `Auto` is one such field ([`ParameterRecord::computed_width`]).

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use serde::Serialize;

use super::parameters::{ParamNature, ParameterSet};
use super::particles::Particle;
use super::slha::code_text;
use super::{EvaluatedModel, UFOModel};
use crate::diagrams::DiagramSet;
use crate::reweight::{check_movable, poly::PolyAnalysis, resolve_couplings, ReweightError};
use crate::widths::ComputedWidth;

/// What the restriction made of a parameter.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParameterClass {
    /// A parameter a card and a hypothesis may set.
    Free,
    /// Fixed to zero by the restriction, which also removed the vertices it feeds.
    Zero,
    /// Left at exactly one by the restriction, which fixes it there.
    One,
    /// Tied by the restriction to another parameter: the value is `factor` times
    /// `into`'s.
    Merged { into: String, factor: f64 },
    /// Computed from the external parameters; it has no value of its own to set.
    /// Listed only where a `MASS` or `DECAY` entry of a card addresses it.
    Internal,
}

/// A particle whose mass or width a parameter is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParticleRole {
    /// The particle's positive PDG code.
    pub pdg: i64,
    pub name: String,
    /// `mass` or `width`.
    pub role: &'static str,
    /// Whether the particle is an external leg of some diagram of the process:
    /// `null` when no process was given.
    pub external_in_process: Option<bool>,
}

/// A condition the card binder holds a value to.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Constraint {
    /// The value is a finite number.
    Finite,
    /// The value is not below `value` (a mass is not negative unless it is a
    /// Majorana fermion's).
    Minimum { value: f64 },
    /// The value is `value`: a restriction's zero or one.
    Fixed { value: f64 },
    /// The value is `factor` times `to`'s.
    TiedTo { to: String, factor: f64 },
    /// Other parameters are tied to this one, each by its factor; they move only
    /// together with it.
    LeadsGroup { members: Vec<GroupMember> },
}

/// A member of a merged group and its factor against the group's first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GroupMember {
    pub name: String,
    pub factor: f64,
}

/// Whether a reweight hypothesis may move a parameter.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReweightVerdict {
    Movable,
    /// Fixed to zero by the restriction.
    Locked,
    /// Fixed to one by the restriction.
    FixedOne,
    /// Tied to others by the restriction; a hypothesis moves the whole group.
    Merged,
    /// Moves the strong coupling, which each event takes from the run's scale.
    StrongCoupling,
    /// Moves the mass of an external particle of the process. Needs a process.
    ExternalMass,
    /// Not an external parameter.
    NotApplicable,
}

/// Whether the process's amplitude is provably a polynomial in the parameter.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PolynomialStatus {
    /// No process was given.
    NoProcess,
    /// The parameter reaches no coupling, mass or width of the process.
    Independent,
    Polynomial,
    NotPolynomial,
    NotApplicable,
}

/// How the parameter enters the process's amplitude as a polynomial.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PolynomialEntry {
    pub status: PolynomialStatus,
    /// The highest power of the parameter in any subprocess's amplitude;
    /// `null` unless `status` is `polynomial`.
    pub max_degree: Option<u8>,
}

/// The reweight view of a parameter.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReweightEntry {
    pub verdict: ReweightVerdict,
    /// Whether the parameter may be named among a reweighting's couplings.
    pub usable_as_coupling: bool,
    pub polynomial: PolynomialEntry,
}

/// One parameter of a card: an external parameter, or the internal one a `MASS`
/// or `DECAY` entry addresses.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParameterRecord {
    pub name: String,
    /// The card block, as the model spells it.
    pub block: String,
    pub code: Vec<i32>,
    /// The value the restricted model takes with no card: the restriction's,
    /// or, for an internal parameter, the one computed from them.
    pub default: f64,
    pub class: ParameterClass,
    /// The particles this parameter is the mass or width of.
    pub particles: Vec<ParticleRole>,
    pub constraints: Vec<Constraint>,
    pub reweight: ReweightEntry,
    /// How the parameter reaches the process's diagrams, from `couplings` (some
    /// vertex coupling depends on it) and `masses_widths` (the mass or width of
    /// a leg or propagator does); `null` when no process was given.
    pub enters: Option<Vec<&'static str>>,
    /// For a width the card the report was made at sets to `Auto`: the width
    /// as computed, its channels and what it leaves out; `null` otherwise.
    pub computed_width: Option<ComputedWidth>,
}

/// The report: every parameter, and with a process the parameters entering its
/// couplings.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParameterReport {
    pub parameters: Vec<ParameterRecord>,
    /// The external parameters, in model order, that enter at least one
    /// diagram's couplings; `null` when no process was given. A parameter the
    /// restriction fixed to zero is not listed: the vertices it fed were
    /// removed, and where a coupling survives it sees the zero.
    pub entering: Option<Vec<String>>,
}

/// The model's physical particles (one per particle-antiparticle pair, by its
/// positive PDG code), in PDG order.
fn physical_particles(model: &UFOModel) -> Vec<&Particle> {
    let mut particles: Vec<_> = model
        .particles
        .values()
        .filter(|p| p.pdg_code > 0 && !p.is_unphysical())
        .collect();
    particles.sort_by_key(|p| p.pdg_code);
    particles
}

fn particles_of(
    model: &UFOModel,
    param: &str,
    externals: Option<&BTreeSet<i64>>,
) -> Vec<ParticleRole> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for p in physical_particles(model) {
        for (role, name) in [("mass", &p.mass_param), ("width", &p.width_param)] {
            if name == param && seen.insert((p.pdg_code, role)) {
                out.push(ParticleRole {
                    pdg: p.pdg_code,
                    name: p.name.clone(),
                    role,
                    external_in_process: externals.map(|e| e.contains(&p.pdg_code)),
                });
            }
        }
    }
    out
}

/// The parameter names a set of diagrams reads: the direct dependencies of
/// every vertex coupling, and the mass and width of every leg and propagator.
struct Reads {
    couplings: BTreeSet<String>,
    masses_widths: BTreeSet<String>,
    external_pdgs: BTreeSet<i64>,
}

fn reads(model: &UFOModel, sets: &[DiagramSet]) -> Reads {
    let mut r = Reads {
        couplings: BTreeSet::new(),
        masses_widths: BTreeSet::new(),
        external_pdgs: BTreeSet::new(),
    };
    // An enumeration meets the same few particles and interactions in millions of
    // places, so each is looked up once.
    let mut external = HashSet::new();
    let mut lines = HashSet::new();
    let mut interactions = HashSet::new();
    for d in sets.iter().flat_map(|set| &set.diagrams) {
        external.extend(d.legs.iter().map(|l| l.particle));
        lines.extend(d.props.iter().map(|p| p.particle));
        interactions.extend(d.vertices.iter().map(|v| v.interaction));
    }
    for &pid in external.union(&lines) {
        let p = model.particle(pid);
        r.masses_widths.insert(p.mass_param.clone());
        r.masses_widths.insert(p.width_param.clone());
    }
    r.external_pdgs = external
        .iter()
        .map(|&pid| model.particle(pid).pdg_code.abs())
        .collect();
    for interaction in interactions {
        for coupling in model.bound_coupling_ids(interaction) {
            r.couplings
                .extend(model.coupling_def(coupling).deps.iter().cloned());
        }
    }
    r
}

/// Whether the external parameter `name` is one of `read`, or one `read` is
/// computed from.
fn reaches(params: &ParameterSet, name: &str, read: &BTreeSet<String>) -> bool {
    if params.zeros.contains(name) {
        return false;
    }
    read.contains(name) || params.dependents(name).iter().any(|d| read.contains(d))
}

fn class_of(params: &ParameterSet, name: &str) -> ParameterClass {
    if params.zeros.contains(name) {
        return ParameterClass::Zero;
    }
    if params.ones.contains(name) {
        return ParameterClass::One;
    }
    for group in &params.merged {
        if group[0].0 != name {
            if let Some((_, factor)) = group.iter().find(|(n, _)| n == name) {
                return ParameterClass::Merged {
                    into: group[0].0.clone(),
                    factor: *factor,
                };
            }
        }
    }
    ParameterClass::Free
}

fn constraints_of(
    params: &ParameterSet,
    name: &str,
    class: &ParameterClass,
    particles: &[ParticleRole],
    model: &UFOModel,
) -> Vec<Constraint> {
    let mut out = vec![Constraint::Finite];
    let majorana = |pdg: i64| {
        model
            .particles
            .values()
            .any(|p| p.pdg_code == pdg && p.spin.abs() == 2 && p.is_self_conjugate)
    };
    if particles
        .iter()
        .any(|p| p.role == "mass" && !majorana(p.pdg))
    {
        out.push(Constraint::Minimum { value: 0.0 });
    }
    match class {
        ParameterClass::Zero => out.push(Constraint::Fixed { value: 0.0 }),
        ParameterClass::One => out.push(Constraint::Fixed { value: 1.0 }),
        ParameterClass::Merged { into, factor } => out.push(Constraint::TiedTo {
            to: into.clone(),
            factor: *factor,
        }),
        ParameterClass::Free | ParameterClass::Internal => {}
    }
    if let Some(group) = params.merged.iter().find(|g| g[0].0 == name) {
        out.push(Constraint::LeadsGroup {
            members: group[1..]
                .iter()
                .map(|(n, f)| GroupMember {
                    name: n.clone(),
                    factor: *f,
                })
                .collect(),
        });
    }
    out
}

fn verdict_of(
    model: &UFOModel,
    name: &str,
    class: &ParameterClass,
    externals: Option<&BTreeSet<i64>>,
) -> ReweightVerdict {
    match check_movable(model, name.to_string(), 0) {
        Err(ReweightError::Locked { .. }) => return ReweightVerdict::Locked,
        Err(ReweightError::StrongCoupling { .. }) => return ReweightVerdict::StrongCoupling,
        _ => {}
    }
    if matches!(class, ParameterClass::One) {
        return ReweightVerdict::FixedOne;
    }
    if let Some(externals) = externals {
        let mut moved = model.params.dependents(name);
        moved.insert(name.to_string());
        if model
            .particles
            .values()
            .any(|p| externals.contains(&p.pdg_code.abs()) && moved.contains(&p.mass_param))
        {
            return ReweightVerdict::ExternalMass;
        }
    }
    if matches!(class, ParameterClass::Merged { .. })
        || model.params.merged.iter().any(|g| g[0].0 == name)
    {
        return ReweightVerdict::Merged;
    }
    ReweightVerdict::Movable
}

fn polynomial_of(
    model: &UFOModel,
    name: &str,
    sets: Option<&[DiagramSet]>,
    enters: bool,
) -> PolynomialEntry {
    let (status, max_degree) = match sets {
        None => (PolynomialStatus::NoProcess, None),
        Some(_) if !enters => (PolynomialStatus::Independent, None),
        Some(sets) => {
            let mut analysis = PolyAnalysis::new(model, &[name]);
            let mut degree = 0u8;
            let mut ok = true;
            for set in sets {
                match analysis.amplitude_support(&set.diagrams) {
                    Some(support) => degree = degree.max(support.max_exponent(0)),
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                (PolynomialStatus::Polynomial, Some(degree))
            } else {
                (PolynomialStatus::NotPolynomial, None)
            }
        }
    };
    PolynomialEntry { status, max_degree }
}

/// [`describe_parameters_at`] with no computed widths.
fn describe_parameters(model: &Arc<UFOModel>, sets: Option<&[DiagramSet]>) -> ParameterReport {
    describe_parameters_at(model, sets, &[])
}

/// The report for `model`, and with `sets` (the process's enumerated
/// subprocesses) the parameters that reach its diagrams, with each width of
/// `computed` (those a card set to `Auto`, as binding it computed them) on its
/// parameter's record.
///
/// Records come in the model's external order, then the internal masses and
/// widths a `MASS` or `DECAY` entry addresses, in PDG order.
pub fn describe_parameters_at(
    model: &Arc<UFOModel>,
    sets: Option<&[DiagramSet]>,
    computed: &[ComputedWidth],
) -> ParameterReport {
    let params = &model.params;
    let read = sets.map(|s| reads(model, s));
    let externals = read.as_ref().map(|r| &r.external_pdgs);
    let mut records = Vec::new();
    let mut entering = Vec::new();

    for p in &params.externals {
        let ParamNature::External {
            default_value,
            lha_block,
            lha_code,
        } = &p.nature
        else {
            continue;
        };
        let class = class_of(params, &p.name);
        let particles = particles_of(model, &p.name, externals);
        let in_couplings = read
            .as_ref()
            .is_some_and(|r| reaches(params, &p.name, &r.couplings));
        let in_kinematics = read
            .as_ref()
            .is_some_and(|r| reaches(params, &p.name, &r.masses_widths));
        if in_couplings {
            entering.push(p.name.clone());
        }
        let enters = read.as_ref().map(|_| {
            let mut via = Vec::new();
            if in_couplings {
                via.push("couplings");
            }
            if in_kinematics {
                via.push("masses_widths");
            }
            via
        });
        let verdict = verdict_of(model, &p.name, &class, externals);
        records.push(ParameterRecord {
            name: p.name.clone(),
            block: lha_block.clone(),
            code: lha_code.clone(),
            default: *default_value,
            constraints: constraints_of(params, &p.name, &class, &particles, model),
            reweight: ReweightEntry {
                verdict,
                usable_as_coupling: resolve_couplings(model, std::slice::from_ref(&p.name)).is_ok(),
                polynomial: polynomial_of(model, &p.name, sets, in_couplings || in_kinematics),
            },
            computed_width: computed.iter().find(|w| w.param == p.name).cloned(),
            class,
            particles,
            enters,
        });
    }

    let evaluated = EvaluatedModel::from_model(model.clone());
    let mut internal_seen: BTreeSet<String> = BTreeSet::new();
    for p in physical_particles(model) {
        for (block, name) in [("MASS", &p.mass_param), ("DECAY", &p.width_param)] {
            if name == "ZERO"
                || params.externals.iter().any(|e| &e.name == name)
                || !internal_seen.insert(format!("{block}:{name}"))
            {
                continue;
            }
            let particles = particles_of(model, name, externals);
            records.push(ParameterRecord {
                name: name.clone(),
                block: block.to_string(),
                code: vec![p.pdg_code as i32],
                default: evaluated.param_values.get(name).map_or(0.0, |v| v.re),
                class: ParameterClass::Internal,
                particles,
                constraints: vec![],
                reweight: ReweightEntry {
                    verdict: ReweightVerdict::NotApplicable,
                    usable_as_coupling: false,
                    polynomial: PolynomialEntry {
                        status: PolynomialStatus::NotApplicable,
                        max_degree: None,
                    },
                },
                enters: None,
                computed_width: None,
            });
        }
    }

    ParameterReport {
        parameters: records,
        entering: read.map(|_| entering),
    }
}

/// The default `param_card.dat` of the restricted model: every external
/// parameter at its restricted default, in blocks in the model's order, then
/// `DECAY` lines for the widths, with the computed masses and widths a card
/// also carries. Binding it reproduces the model's own defaults.
pub fn default_param_card(model: &Arc<UFOModel>) -> String {
    let report = describe_parameters(model, None);
    let mut blocks: Vec<(&str, Vec<&ParameterRecord>)> = Vec::new();
    let mut decays: Vec<&ParameterRecord> = Vec::new();
    for r in &report.parameters {
        if r.block.eq_ignore_ascii_case("decay") {
            decays.push(r);
            continue;
        }
        match blocks
            .iter_mut()
            .find(|(b, _)| b.eq_ignore_ascii_case(&r.block))
        {
            Some((_, rows)) => rows.push(r),
            None => blocks.push((&r.block, vec![r])),
        }
    }
    let mut out = String::from("# param_card.dat of the restricted model, written by vibegraph\n");
    for (block, rows) in blocks {
        out.push_str(&format!("Block {block}\n"));
        for r in rows {
            out.push_str(&format!(
                "    {} {:e} # {}\n",
                code_text(&r.code),
                r.default,
                r.name
            ));
        }
    }
    for r in decays {
        out.push_str(&format!(
            "DECAY {} {:e} # {}\n",
            code_text(&r.code),
            r.default,
            r.name
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
    use crate::reweight::resolve;
    use crate::ufo::bind::bind_card;
    use crate::ufo::slha::ParamCard;

    fn smeft() -> (std::path::PathBuf, Arc<UFOModel>) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/SMEFTsim_topU3l_MwScheme_UFO");
        let model = UFOModel::load(&dir, Some(&dir.join("restrict_massless.dat"))).unwrap();
        (dir, model)
    }

    fn sets(process: &str, model: &UFOModel) -> Vec<DiagramSet> {
        let card =
            parse_proc_card(&format!("generate {process}\n"), &ParsingOptions::default()).unwrap();
        generate_from_proc_card(&card, model).unwrap()
    }

    fn record<'a>(report: &'a ParameterReport, name: &str) -> &'a ParameterRecord {
        report
            .parameters
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("no record for {name}"))
    }

    #[test]
    fn every_class_has_its_record() {
        let (_, model) = smeft();
        let report = describe_parameters(&model, None);
        let mc = record(&report, "MC");
        assert_eq!(mc.class, ParameterClass::Zero);
        assert_eq!(mc.default, 0.0);
        assert!(mc.constraints.contains(&Constraint::Fixed { value: 0.0 }));
        assert_eq!(mc.reweight.verdict, ReweightVerdict::Locked);
        assert_eq!(mc.particles[0].pdg, 4);
        assert_eq!(mc.particles[0].external_in_process, None);

        let mt = record(&report, "MT");
        assert_eq!(mt.class, ParameterClass::Free);
        assert_eq!(mt.default, 172.76);
        assert!(mt.constraints.contains(&Constraint::Minimum { value: 0.0 }));
        assert_eq!(mt.reweight.verdict, ReweightVerdict::Movable);

        let wt = record(&report, "WT");
        assert_eq!(wt.constraints, vec![Constraint::Finite]);
        assert_eq!(wt.block, "DECAY");
        assert_eq!(wt.computed_width, None);
    }

    /// A width a card sets to `Auto` carries its computation on its record, and
    /// no other record does; the report is otherwise the model-only one.
    #[test]
    fn an_auto_width_is_reported_on_its_record() {
        let model = crate::ufo::sm::sm_model(crate::ufo::sm::SMRestrict::Default);
        let card: ParamCard = "DECAY 24 Auto\n".parse().unwrap();
        let bound = bind_card(model.clone(), &card).unwrap();
        let plain = describe_parameters(&model, None);
        let report = describe_parameters_at(&model, None, &bound.auto_widths);
        let ww = record(&report, "WW").computed_width.as_ref().unwrap();
        assert_eq!(ww, &bound.auto_widths[0]);
        assert_eq!(ww.pdg, 24);
        assert_eq!(ww.channels.len(), 5);
        for (a, b) in plain.parameters.iter().zip(&report.parameters) {
            if a.name != "WW" {
                assert_eq!(a, b);
            }
        }
        let json = serde_json::to_value(record(&report, "WW")).unwrap();
        assert_eq!(json["computed_width"]["method"], "tree_level_two_body");
        assert_eq!(json["computed_width"]["bound"], ww.bound);
        assert!(serde_json::to_value(record(&report, "WT")).unwrap()["computed_width"].is_null());
    }

    /// A copy of the SMEFTsim model directory whose `tied` restriction sets `cW` to
    /// `cG`'s value (a merged pair) and `cH` to one, which no shipped
    /// restriction does.
    fn smeft_tied(dir: &std::path::Path, into: &std::path::Path) -> Arc<UFOModel> {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            std::os::unix::fs::symlink(&path, into.join(path.file_name().unwrap())).unwrap();
        }
        let card = std::fs::read_to_string(dir.join("restrict_massless.dat")).unwrap();
        let edited = card
            .replace("    2 0.300000e+00  # cW", "    2 0.200000e+00  # cW")
            .replace("    3 0.400000e+00  # cH", "    3 1.000000e+00  # cH");
        assert_ne!(card, edited);
        std::fs::write(into.join("restrict_tied.dat"), edited).unwrap();
        UFOModel::load(into, Some(&into.join("restrict_tied.dat"))).unwrap()
    }

    #[test]
    fn one_and_merged_classes_have_their_records() {
        let (dir, _) = smeft();
        let tmp = tempfile::tempdir().unwrap();
        let model = smeft_tied(&dir, tmp.path());
        let report = describe_parameters(&model, None);
        let ch = record(&report, "cH");
        assert_eq!(ch.class, ParameterClass::One);
        assert_eq!(ch.default, 1.0);
        assert!(ch.constraints.contains(&Constraint::Fixed { value: 1.0 }));
        assert_eq!(ch.reweight.verdict, ReweightVerdict::FixedOne);

        let cw = record(&report, "cW");
        assert_eq!(
            cw.class,
            ParameterClass::Merged {
                into: "cG".into(),
                factor: 1.0
            }
        );
        assert!(cw.constraints.contains(&Constraint::TiedTo {
            to: "cG".into(),
            factor: 1.0
        }));
        assert_eq!(cw.reweight.verdict, ReweightVerdict::Merged);
        let cg = record(&report, "cG");
        assert_eq!(cg.class, ParameterClass::Free);
        assert!(cg.constraints.contains(&Constraint::LeadsGroup {
            members: vec![GroupMember {
                name: "cW".into(),
                factor: 1.0
            }]
        }));
        assert_eq!(cg.reweight.verdict, ReweightVerdict::Merged);

        let default = std::fs::read_to_string(tmp.path().join("restrict_tied.dat")).unwrap();
        assert!(default.contains("1.000000e+00  # cH"));
        let card_text = default_param_card(&model);
        assert!(card_text.contains("3 1e0 # cH"), "{card_text}");
    }

    /// A Majorana fermion's mass may bind negative, so it carries no minimum; a
    /// Dirac fermion's does.
    #[test]
    fn a_majorana_mass_has_no_minimum() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/vibegraph_toy_majorana_UFO");
        let model = UFOModel::load(&dir, None).unwrap();
        let report = describe_parameters(&model, None);
        let minimum = Constraint::Minimum { value: 0.0 };
        assert!(!record(&report, "MNT").constraints.contains(&minimum));
        assert!(record(&report, "MLT").constraints.contains(&minimum));
    }

    #[test]
    fn internal_masses_are_listed_with_their_computed_value() {
        let model = crate::ufo::sm::sm_model(crate::ufo::sm::SMRestrict::Default);
        let report = describe_parameters(&model, None);
        let mw = record(&report, "MW");
        assert_eq!(mw.class, ParameterClass::Internal);
        assert_eq!((mw.block.as_str(), mw.code.as_slice()), ("MASS", &[24][..]));
        assert!((mw.default - 80.4).abs() < 1.0, "{}", mw.default);
        assert_eq!(mw.reweight.verdict, ReweightVerdict::NotApplicable);
    }

    /// The default card agrees with the restriction card's value for every
    /// external parameter the card gives, and binding it moves nothing.
    #[test]
    fn default_card_matches_the_restriction_card() {
        let (dir, model) = smeft();
        let restriction = ParamCard::from_file(&dir.join("restrict_massless.dat")).unwrap();
        let card_text = default_param_card(&model);
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("param_card.dat");
        std::fs::write(&path, &card_text).unwrap();
        let card = ParamCard::from_file(&path).unwrap();
        let report = describe_parameters(&model, None);
        let mut compared = 0;
        for r in report
            .parameters
            .iter()
            .filter(|r| r.class != ParameterClass::Internal)
        {
            assert_eq!(card.get(&r.block, &r.code), Some(r.default), "{}", r.name);
            if let Some(v) = restriction.get(&r.block, &r.code) {
                let stands_for = crate::ufo::parameters::MADGRAPH_FREE_VALUES
                    .iter()
                    .find(|(spelling, _)| *spelling == v)
                    .map_or(v, |&(_, s)| s);
                assert_eq!(r.default, stands_for, "{} against the restriction", r.name);
                compared += 1;
            }
        }
        assert!(compared > 100, "only {compared} compared");
        let bound = bind_card(model.clone(), &card).unwrap();
        assert!(bound.moved.is_empty(), "{:?}", bound.moved);
        assert!(bound.ignored.is_empty(), "{:?}", bound.ignored);
        let base = EvaluatedModel::from_model(model.clone());
        for (name, v) in &base.param_values {
            assert_eq!(bound.evaluated.param_values[name], *v, "{name}");
        }
    }

    /// The verdict is the one `resolve` reaches for a move of the parameter
    /// alone to a value that is neither its default nor one.
    #[test]
    fn verdicts_agree_with_the_reweight_resolver() {
        let (_, model) = smeft();
        let report = describe_parameters(&model, None);
        for r in report
            .parameters
            .iter()
            .filter(|r| r.class != ParameterClass::Internal)
        {
            let outcome = resolve(
                &format!("launch\n set {} 2.7\n", r.name).parse().unwrap(),
                &model,
            );
            let expected = match outcome {
                Ok(_) => ReweightVerdict::Movable,
                Err(ReweightError::Locked { .. }) => ReweightVerdict::Locked,
                Err(ReweightError::FixedOne { .. }) => ReweightVerdict::FixedOne,
                Err(ReweightError::SplitsMerged { .. }) => ReweightVerdict::Merged,
                Err(ReweightError::StrongCoupling { .. }) => ReweightVerdict::StrongCoupling,
                Err(e) => panic!("{}: {e}", r.name),
            };
            assert_eq!(r.reweight.verdict, expected, "{}", r.name);
        }
    }

    #[test]
    fn the_entering_list_follows_the_couplings() {
        let (_, model) = smeft();
        let process = sets("e+ e- > t t~ NP<=1", &model);
        let report = describe_parameters(&model, Some(&process));
        let entering = report.entering.as_ref().unwrap();
        let has = |n: &str| entering.iter().any(|e| e == n);
        assert!(has("cHW") || has("cHWB") || has("cHl3"), "{entering:?}");
        assert!(!entering.iter().any(|n| n == "MC"));
        assert!(entering.iter().all(|n| record(&report, n)
            .enters
            .as_ref()
            .unwrap()
            .contains(&"couplings")));
        // A leg's mass and an exchanged boson's width are read without a coupling
        // that holds them; the W is nowhere in the process.
        let kinematic = |n: &str| {
            let enters = record(&report, n).enters.as_ref().unwrap();
            enters.contains(&"masses_widths")
        };
        assert!(kinematic("MT") && kinematic("WZ") && !kinematic("WW"));
    }

    /// A charged vertex reads the couplings it binds, which are its partner's: in
    /// the split toy model `V_utdtspa` is written with `GC_SA`, of `ya` alone, and
    /// binds `GC_SC`, of `ya` and `yb`; its partner `V_dtutsm` is written with
    /// `GC_SC` and binds `GC_SA` and `GC_SB`. Each direction is reported from the
    /// diagrams through that one vertex, where no other vertex reads `ya` or `yb`.
    /// Both the entering list and the polynomial degree follow the binding. A
    /// vertex that read its own couplings would lose `yb` in the first direction;
    /// in the second both readings give the same parameters.
    #[test]
    fn a_charged_vertex_reads_the_couplings_it_binds() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../validation/ufo/vibegraph_toy_split_UFO");
        let model = UFOModel::load(&dir, None).unwrap();
        for (process, vertex) in [
            ("dt ut~ > st- zt QED<=2 NPS<=1", "V_utdtspa"),
            ("ut dt~ > st+ zt QED<=2 NPS<=1", "V_dtutsm"),
        ] {
            let mut process_sets = sets(process, &model);
            let through = |d: &crate::diagrams::Diagram| {
                let names = d.vertices.iter().map(|v| v.interaction_name(&model));
                names.filter(|n| *n == vertex).count()
            };
            for set in &mut process_sets {
                set.diagrams.retain(|d| through(d) == 1);
            }
            let report = describe_parameters(&model, Some(&process_sets));
            for name in ["ya", "yb", "yaI", "ybI"] {
                let r = record(&report, name);
                assert_eq!(r.enters.as_deref(), Some(&["couplings"][..]), "{name}");
                assert_eq!(r.reweight.polynomial.max_degree, Some(1), "{name}");
            }
            assert!(!process_sets.iter().all(|s| s.diagrams.is_empty()));
        }
    }

    /// The entering list against a direct evaluation: moving each non-zero
    /// external alone and re-evaluating every parameter from scratch moves some
    /// coupling of the process's vertices exactly for the listed parameters. The
    /// numeric check cannot see a parameter that enters with a coefficient that
    /// cancels at the default point, which the symbolic list keeps.
    #[test]
    fn the_entering_list_matches_a_numeric_perturbation() {
        use crate::ufo::expr::eval;
        let (_, model) = smeft();
        let process = sets("e+ e- > t t~ NP<=1", &model);
        let report = describe_parameters(&model, Some(&process));
        let entering: BTreeSet<&str> = report
            .entering
            .as_ref()
            .unwrap()
            .iter()
            .map(String::as_str)
            .collect();

        let mut used = BTreeSet::new();
        for set in &process {
            for d in &set.diagrams {
                for v in &d.vertices {
                    let bound = model.bound_coupling_ids(v.interaction);
                    used.extend(bound.iter().map(|c| c.index()));
                }
            }
        }
        let couplings: Vec<_> = model.couplings.values().collect();
        let at = |card: &ParamCard| {
            let values = model.params.evaluate(card);
            used.iter()
                .map(|&i| eval(&couplings[i].value, &values))
                .collect::<Vec<_>>()
        };
        let base = at(&ParamCard::default());
        let mut numeric = BTreeSet::new();
        for p in &model.params.externals {
            let ParamNature::External {
                default_value,
                lha_block,
                lha_code,
            } = &p.nature
            else {
                continue;
            };
            if model.params.zeros.contains(&p.name) {
                continue;
            }
            let mut card = ParamCard::default();
            card.insert(lha_block, lha_code.clone(), default_value * 1.37 + 0.31);
            if at(&card) != base {
                numeric.insert(p.name.as_str());
            }
        }
        assert_eq!(entering, numeric);
        assert!(entering.len() > 10, "{entering:?}");
    }
}

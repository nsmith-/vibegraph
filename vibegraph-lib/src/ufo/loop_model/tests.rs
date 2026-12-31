use super::*;
use crate::ufo::sm::{sm_model, SMRestrict};

mod loop_sm;

/// `sources` read and resolved over `tree`.
fn over(tree: Arc<UFOModel>, sources: &Sources) -> Result<LoopModel, LoopModelError> {
    LoopModel::over(tree, &ParsedLoopContent::from_sources(sources)?)
}

/// The error of a model that has no counterterm files, before any of them is
/// looked for by name.
#[test]
fn a_tree_level_model_is_refused_as_such() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../validation/ufo/vibegraph_toy_UFO");
    let error = LoopModel::load(&path, None).err().unwrap();
    assert!(
        matches!(error, LoopModelError::NoLoopContent { .. }),
        "{error}"
    );
}

/// Three-gluon counterterms with the couplings of a quark's and the gluon's loop, and one
/// of the strong coupling, with the wavefunction counterterm of the top quark, in the form a
/// loop UFO writes them.
fn three_gluon_sources() -> Sources {
    Sources {
        vertices: "
V_R23G = CTVertex(name = 'V_R23G',
              particles = [ P.g, P.g, P.g ],
              color = [ 'f(1,2,3)' ],
              lorentz = [ L.VVV1 ],
              loop_particles = [ [[P.u], [P.d], [P.t]], [[P.g]] ],
              couplings = {(0,0,0):C.R2_3Gq, (0,0,1):C.R2_3Gg},
              type = 'R2' )
V_UV1eps3G = CTVertex(name = 'V_UV1eps3G',
              particles = [ P.g, P.g, P.g ],
              color = [ 'f(1,2,3)' ],
              lorentz = [ L.VVV1 ],
              loop_particles = [ [[P.u], [P.d], [P.t]] ],
              couplings = {(0,0,0):C.UV_3Gq},
              type = 'UV' )
"
        .to_owned(),
        couplings: "
R2_3Gq = Coupling(name = 'R2_3Gq',
                value = '2.0*G**3/(48.0*cmath.pi**2)',
                order = {'QCD':3})
R2_3Gg = Coupling(name = 'R2_3Gg',
                value = '3.0*G**3/(48.0*cmath.pi**2)*(11.0/4.0)',
                order = {'QCD':3})
UV_3Gq = Coupling(name = 'UV_3Gq',
                value = '-G_UVq*G',
                order = {'QCD':3})
R2_GGH = Coupling(name = 'R2_GGH',
                value = {0:'4.0*G**2/(48.0*cmath.pi**2)'},
                order = {'QCD':2,'QED':1})
"
        .to_owned(),
        parameters: "
G_UVq = CTParameter(name = 'G_UVq',
                    type = 'real',
                    value = {-1:'G**2/(48.0*cmath.pi**2)', 0:'2.0*G**2'},
                    texname = 'G')
tWcft_UV = CTParameter(name = 'tWcft_UV',
                       type = 'real',
                       value = {-1:'-G**2/(8.0*cmath.pi**2)'},
                       texname = 'Z_t')
"
        .to_owned(),
        particles: "
t.loop_particles = [[[6,21]]]
t.counterterm = {(1,0,0):CTParam.tWcft_UV.value}
"
        .to_owned(),
        coupling_orders: "
QCD = CouplingOrder(name = 'QCD', expansion_order = -1, hierarchy = 1, perturbative_expansion = 1)
QED = CouplingOrder(name = 'QED', expansion_order = -1, hierarchy = 2)
"
        .to_owned(),
        function_library: None,
    }
}

/// The counterterm files are read over a tree-level model, a coupling is evaluated as the
/// series its parameters make of it, and a term counts once per content of its group that
/// the loops may have.
///
/// Blind to what `loop_sm` itself says, which its own tests have.
#[test]
fn counterterms_are_read_from_their_text() {
    let tree = sm_model(SMRestrict::Default);
    let model = over(tree.clone(), &three_gluon_sources()).unwrap();
    let values = EvaluatedModel::from_model(tree).param_values.clone();
    let g = values["G"].re;
    let unit = g.powi(3) / (48.0 * std::f64::consts::PI.powi(2));
    let selected = |allowed: &[i64]| -> Vec<(String, u32, [f64; 3])> {
        let allowed = LoopParticles::only(allowed.iter().copied());
        let terms = model.select(&allowed).map(|(name, _, term)| {
            let (_, coupling) = model.coupling(term.coupling);
            let v = coupling.value.eval(&values);
            let v = [v.double_pole, v.single_pole, v.finite].map(|c| c.re);
            (name.to_owned(), term.multiplicity, v)
        });
        terms.collect()
    };
    let quark = |n| ("V_R23G".to_owned(), n, [0.0, 0.0, 2.0 * unit]);
    let gluon = ("V_R23G".to_owned(), 1, [0.0, 0.0, 8.25 * unit]);
    let uv = |n| ("V_UV1eps3G".to_owned(), n, [0.0, -unit, -2.0 * g.powi(3)]);
    for (allowed, expected) in [
        (&[1, 2, 21][..], vec![quark(2), gluon.clone(), uv(2)]),
        (&[-1, 2, 6], vec![quark(3), uv(3)]),
        (&[21], vec![gluon]),
        (&[], vec![]),
    ] {
        let got = selected(allowed);
        assert_eq!(got.len(), expected.len(), "{allowed:?}: {got:?}");
        for (got, expected) in got.iter().zip(&expected) {
            assert_eq!((&got.0, got.1), (&expected.0, expected.1), "{allowed:?}");
            for (a, b) in got.2.iter().zip(expected.2) {
                assert!((a - b).abs() <= 1e-14 * b.abs(), "{}: {a} for {b}", got.0);
            }
        }
    }
}

/// A name with no definition is refused, not dropped.
#[test]
fn a_counterterm_of_an_unknown_name_is_refused() {
    let tree = sm_model(SMRestrict::Default);
    for (what, from, to) in [
        ("particle", "P.g, P.g, P.g", "P.g, P.g, P.gluino"),
        ("Lorentz structure", "L.VVV1", "L.VVV99"),
        ("counterterm coupling", "C.UV_3Gq", "C.UV_none"),
    ] {
        let mut sources = three_gluon_sources();
        assert!(sources.vertices.contains(from));
        sources.vertices = sources.vertices.replacen(from, to, 1);
        let error = over(tree.clone(), &sources).err().unwrap();
        assert!(
            matches!(&error, LoopModelError::UnknownReference { what: w, .. } if *w == what),
            "{what}: {error}"
        );
    }
}

/// [`three_gluon_sources`] with one piece of one file's text replaced, resolved.
fn reload(
    file: impl Fn(&mut Sources) -> &mut String,
    from: &str,
    to: &str,
) -> Result<LoopModel, LoopModelError> {
    let mut sources = three_gluon_sources();
    let text = file(&mut sources);
    assert!(text.contains(from), "{from}");
    *text = text.replacen(from, to, 1);
    over(sm_model(SMRestrict::Default), &sources)
}

/// Content that has no reading here is refused with the object named, never
/// dropped: each edit below would otherwise change or lose a counterterm.
#[test]
fn content_without_a_reading_is_refused() {
    let vertices = |from, to| reload(|s| &mut s.vertices, from, to).err().unwrap();
    let couplings = |from, to| reload(|s| &mut s.couplings, from, to).err().unwrap();
    let parameters = |from, to| reload(|s| &mut s.parameters, from, to).err().unwrap();
    let particles = |from, to| reload(|s| &mut s.particles, from, to).err().unwrap();

    use LoopModelError as E;
    assert!(matches!(
        vertices("(0,0,1):C.R2_3Gg", "(0,0,2):C.R2_3Gg"),
        E::IndexOutOfRange {
            field: "loop_particles",
            index: 2,
            len: 2,
            ..
        }
    ));
    assert!(matches!(
        vertices("(0,0,1):C.R2_3Gg", "(0,0,1):C.R2_3Gx"),
        E::UnknownReference {
            what: "counterterm coupling",
            ..
        }
    ));
    assert!(matches!(
        vertices("(0,0,1):C.R2_3Gg", "(0,0):C.R2_3Gg"),
        E::Field(FieldError::Malformed {
            field: "couplings",
            ..
        })
    ));
    assert!(matches!(
        couplings("'-G_UVq*G'", "'-G_UVq**2*G'"),
        E::NonLinear { .. }
    ));
    assert!(matches!(
        couplings("'-G_UVq*G'", "'-G_UVx*G'"),
        E::UnknownReference {
            what: "parameter",
            ..
        }
    ));
    assert!(matches!(
        couplings("value = {0:", "value = {1:"),
        E::Field(FieldError::Malformed { field: "value", .. })
    ));
    assert!(matches!(
        parameters("{-1:'-G**2/(8.0*cmath.pi**2)'}", "'G'"),
        E::NotASeries(_)
    ));
    assert!(matches!(
        particles("CTParam.tWcft_UV.value", "2.0"),
        E::Field(FieldError::Malformed {
            field: "counterterm",
            ..
        })
    ));
    assert!(matches!(
        particles("t.counterterm = {(1,0,0)", "t.counterterm = {(1,0,1)"),
        E::IndexOutOfRange {
            field: "loop_particles",
            ..
        }
    ));
}

/// The three ways a loop content names a particle are one.
#[test]
fn a_loop_content_names_particles_by_code_or_variable() {
    let model = reload(
        |s| &mut s.particles,
        "t.loop_particles = [[[6,21]]]",
        "t.loop_particles = [[[t,P.g]]]",
    )
    .unwrap();
    let by_code = over(sm_model(SMRestrict::Default), &three_gluon_sources()).unwrap();
    let top = model.model().particle_id("t").unwrap();
    assert_eq!(model.wavefunction(top), by_code.wavefunction(top));
    let [counterterm] = model.wavefunction(top) else {
        panic!("{:?}", model.wavefunction(top));
    };
    let content = LoopSpecies(BTreeSet::from([6, 21]));
    assert_eq!(counterterm.contents, [content]);
}

/// A type this module knows nothing of keeps its name.
#[test]
fn an_unknown_vertex_type_is_kept_by_name() {
    let model = reload(|s| &mut s.vertices, "type = 'R2'", "type = 'R1'").unwrap();
    assert_eq!(
        model.vertices["V_R23G"].kind,
        CtKind::Other("R1".to_owned())
    );
}

/// An empty `loop_particles` list is a counterterm that no choice of loop
/// particles removes, not one that no choice admits.
#[test]
fn a_counterterm_tied_to_no_species_is_always_present() {
    let model = reload(
        |s| &mut s.vertices,
        "loop_particles = [ [[P.u], [P.d], [P.t]] ]",
        "loop_particles = []",
    )
    .unwrap();
    let nothing = LoopParticles::only([]);
    let terms = |m: &LoopModel| m.select(&nothing).map(|(_, _, t)| t.multiplicity).collect();
    let unchanged = over(sm_model(SMRestrict::Default), &three_gluon_sources()).unwrap();
    let before: Vec<u32> = terms(&unchanged);
    let after: Vec<u32> = terms(&model);
    assert_eq!((before, after), (vec![], vec![1]));
}

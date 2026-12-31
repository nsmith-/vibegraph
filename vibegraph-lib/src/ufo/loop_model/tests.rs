use super::*;
use crate::ufo::sm::{sm_model, SMRestrict};

#[cfg(feature = "extended-validation")]
mod loop_sm;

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
/// of the strong coupling, in the form a loop UFO writes them.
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
"
        .to_owned(),
        parameters: "
G_UVq = CTParameter(name = 'G_UVq',
                    type = 'real',
                    value = {-1:'G**2/(48.0*cmath.pi**2)', 0:'2.0*G**2'},
                    texname = 'G')
"
        .to_owned(),
        particles: String::new(),
        coupling_orders: String::new(),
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
    let model = LoopModel::from_sources(tree.clone(), &three_gluon_sources()).unwrap();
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
        let error = LoopModel::from_sources(tree.clone(), &sources)
            .err()
            .unwrap();
        assert!(
            matches!(&error, LoopModelError::UnknownReference { what: w, .. } if *w == what),
            "{what}: {error}"
        );
    }
}

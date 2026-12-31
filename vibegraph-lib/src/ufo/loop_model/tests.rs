use std::path::PathBuf;
use std::sync::LazyLock;

use super::*;
use crate::ufo::lorentz::{LorentzExpr, LorentzOp};

const PI2: f64 = std::f64::consts::PI * std::f64::consts::PI;
const NC: f64 = 3.0;
const CF: f64 = 4.0 / 3.0;
const TF: f64 = 0.5;
const MU: f64 = 250.0;

/// Relative agreement asked of a value with its closed form. Both sides are a
/// dozen double-precision operations; the largest difference, 1.2e-14, is where
/// `4 − 3 ln(m²/μ²)` cancels to a twenty-fifth of its terms.
const TOLERANCE: f64 = 1e-13;

const SCHEMES: [(RegularisationScheme, f64); 2] = [
    (RegularisationScheme::THooftVeltman, 1.0),
    (RegularisationScheme::FourDimensionalHelicity, 0.0),
];

fn models_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models")
}

/// `loop_sm` under its default restriction: `c` massless, `b` and `t` massive.
static LOOP_SM: LazyLock<LoopModel> = LazyLock::new(|| {
    let path = models_dir().join("loop_sm");
    LoopModel::load(&path, Some(&path.join("restrict_default.dat")))
        .unwrap_or_else(|e| panic!("loop_sm: {e}"))
});

fn tree() -> EvaluatedModel {
    EvaluatedModel::from_model(LOOP_SM.model().clone())
}

fn at(mu_r: f64, scheme: RegularisationScheme) -> EvaluatedLoopModel<'static> {
    LOOP_SM
        .evaluate(&tree(), LoopInputs { mu_r, scheme })
        .unwrap()
}

fn hv() -> EvaluatedLoopModel<'static> {
    at(MU, RegularisationScheme::THooftVeltman)
}

/// `g²/(16π²)`.
fn a_s(tree: &EvaluatedModel) -> f64 {
    tree.alpha_s().unwrap() / (4.0 * std::f64::consts::PI)
}

fn real(x: f64) -> Complex64 {
    Complex64::new(x, 0.0)
}

const I: Complex64 = Complex64::I;

/// `pole/ε + finite`.
fn series(pole: f64, finite: f64) -> Laurent {
    Laurent {
        double_pole: Complex64::ZERO,
        single_pole: real(pole),
        finite: real(finite),
    }
}

#[track_caller]
fn assert_value(got: Laurent, expected: Laurent, what: &str) {
    for (order, a, b) in [
        ("double pole", got.double_pole, expected.double_pole),
        ("single pole", got.single_pole, expected.single_pole),
        ("finite part", got.finite, expected.finite),
    ] {
        assert!(
            (a - b).norm() <= TOLERANCE * b.norm(),
            "{what}, {order}: {a} instead of {b}"
        );
    }
}

fn particle(name: &str) -> ParticleId {
    LOOP_SM.model().particle_id(name).unwrap()
}

/// The terms of a counterterm vertex, as `(Lorentz structure, group, value
/// summed over the group's allowed contents)`.
fn values(
    evaluated: &EvaluatedLoopModel<'_>,
    vertex: &str,
    allowed: &LoopParticles,
) -> Vec<(String, usize, Laurent)> {
    let vertex = &LOOP_SM.vertices[vertex];
    vertex
        .terms(allowed)
        .map(|t| {
            let structure = LOOP_SM.model().lorentz_struct(vertex.lorentz[t.lorentz]);
            (structure.name.clone(), t.group, evaluated.term(&t))
        })
        .collect()
}

/// The one term of a vertex.
#[track_caller]
fn value(evaluated: &EvaluatedLoopModel<'_>, vertex: &str, allowed: &LoopParticles) -> Laurent {
    let values = values(evaluated, vertex, allowed);
    assert_eq!(values.len(), 1, "{vertex}: {values:?}");
    values[0].2
}

/// The coupling of the tree vertex with the legs, colour structure and Lorentz
/// structure of the counterterm vertex, so a ratio of the two is the relative
/// correction with its sign.
fn tree_coupling(tree: &EvaluatedModel, ct_vertex: &str) -> Complex64 {
    let ct = &LOOP_SM.vertices[ct_vertex];
    let vertex = LOOP_SM
        .model()
        .vertices
        .values()
        .find(|v| v.particles == ct.particles)
        .unwrap();
    assert_eq!(vertex.color, ct.color, "{ct_vertex}");
    assert_eq!(vertex.lorentz, ct.lorentz, "{ct_vertex}");
    tree.coupling(vertex.couplings[&(0, 0)])
}

/// The vertices by type and the couplings by form, against the counts of the
/// constructor calls and `type`/`value` fields in the text of the files.
///
/// Catches a vertex, coupling or parameter the parser drops or a type read as
/// another. Cannot see a wrong field inside an object.
#[test]
fn the_census_of_loop_sm_matches_its_text() {
    let path = models_dir().join("loop_sm");
    let lines = |file: &str, pattern: &str| {
        let pattern = regex::Regex::new(pattern).unwrap();
        std::fs::read_to_string(path.join(file))
            .unwrap()
            .lines()
            .filter(|l| !l.trim_start().starts_with('#') && pattern.is_match(l))
            .count()
    };
    let of_kind = |kind: CtKind| LOOP_SM.vertices.values().filter(|v| v.kind == kind).count();
    let typed = |kind: &str| lines("CT_vertices.py", &format!("type *= *'{kind}'"));

    assert_eq!(LOOP_SM.vertices.len(), 103);
    assert_eq!(lines("CT_vertices.py", r"= *CTVertex\("), 103);
    for (kind, name, count) in [
        (CtKind::R2, "R2", 74),
        (CtKind::Uv, "UV", 26),
        (CtKind::UvMass, "UVmass", 3),
    ] {
        assert_eq!((of_kind(kind), typed(name)), (count, count), "{name}");
    }

    assert_eq!(LOOP_SM.couplings.len(), 163);
    assert_eq!(lines("CT_couplings.py", r"= *Coupling\("), 163);
    assert_eq!(LOOP_SM.parameters.len(), 21);
    assert_eq!(lines("CT_parameters.py", r"= *CTParameter\("), 21);

    let src = std::fs::read_to_string(path.join("CT_couplings.py")).unwrap();
    let dictionaries: Vec<_> = parse::ct_couplings(&src, &FunctionLibrary::default())
        .unwrap()
        .into_iter()
        .filter(|c| matches!(c.value, RawValue::Series(_)))
        .collect();
    assert_eq!(dictionaries.len(), 26);
    assert_eq!(lines("CT_couplings.py", r"value *= *\{"), 26);
    // The poles are all in the counterterm parameters.
    for c in &dictionaries {
        assert!(!LOOP_SM.couplings[&c.name].has_pole(), "{}", c.name);
    }

    assert_eq!(
        LOOP_SM.perturbative_expansion,
        BTreeMap::from([("QCD".to_owned(), 1)])
    );
}

/// Quark–gluon and quark–photon `R2` relative to the tree vertex,
/// `−g²/(16π²) C_F (1 + λ_HV)` for every flavour (arXiv:0903.0356, Figs. 2 and
/// 3).
///
/// Catches a `λ_HV` that does not reach the counterterms, a wrong sign or
/// colour factor, and a photon vertex taken as the gluon one's.
#[test]
fn quark_vector_r2_is_that_of_the_paper() {
    let all = LoopParticles::all_but(LOOP_SM.model(), []);
    let tree = tree();
    for (scheme, lambda) in SCHEMES {
        let evaluated = at(MU, scheme);
        let expected = -a_s(&tree) * CF * (1.0 + lambda);
        for vertex in [
            "V_R2GDD", "V_R2GUU", "V_R2GSS", "V_R2GCC", "V_R2GBB", "V_R2GTT", "V_R2ddA", "V_R2uuA",
        ] {
            assert_value(
                value(&evaluated, vertex, &all),
                Laurent::constant(tree_coupling(&tree, vertex) * expected),
                vertex,
            );
        }
    }
}

/// Three-gluon `R2` relative to the tree vertex,
/// `−g² N/(48π²) (7/4 + λ_HV + 2 N_f/N)` (arXiv:0903.0356, Fig. 2), with the
/// gluon and the quark loops selected apart.
///
/// Fails if a coupling is attached to the wrong group of `loop_particles`
/// (the two parts change places), if a group's coupling is not counted once
/// per flavour, or if it is counted for flavours left out.
#[test]
fn three_gluon_r2_is_that_of_the_paper_by_loop_content() {
    let tree = tree();
    let born = tree_coupling(&tree, "V_R23G");
    for (scheme, lambda) in SCHEMES {
        let evaluated = at(MU, scheme);
        let part = |allowed: &LoopParticles, relative: f64| {
            assert_value(
                value(&evaluated, "V_R23G", allowed),
                Laurent::constant(born * (-a_s(&tree) / 3.0 * relative)),
                "V_R23G",
            );
        };
        part(&LoopParticles::only([21]), NC * (7.0 / 4.0 + lambda));
        part(&LoopParticles::only([1]), 2.0);
        part(&LoopParticles::only([6]), 2.0);
        part(&LoopParticles::only([1, -2, 3, 4, 5]), 2.0 * 5.0);
    }
}

/// A Lorentz structure of two vector legs with momenta `p` and `−p`, at
/// contravariant indices `(μ, ν)`.
fn two_vector(expr: &LorentzExpr, p: [f64; 4], mu: usize, nu: usize) -> f64 {
    const G: [f64; 4] = [1.0, -1.0, -1.0, -1.0];
    let momentum = |leg: isize, index: usize| if leg == 0 { p[index] } else { -p[index] };
    expr.iter()
        .map(|term| {
            let mut value = term.coeff;
            let mut dummy: Vec<isize> = Vec::new();
            let mut contracted = [1.0; 4];
            for op in &term.ops {
                match *op {
                    LorentzOp::Metric { mu: 0, nu: 1 } => {
                        value *= if mu == nu { G[mu] } else { 0.0 };
                    }
                    LorentzOp::P { mu: 0, leg } => value *= momentum(leg, mu),
                    LorentzOp::P { mu: 1, leg } => value *= momentum(leg, nu),
                    LorentzOp::P { mu: index, leg } => {
                        dummy.push(index);
                        for (i, c) in contracted.iter_mut().enumerate() {
                            *c *= momentum(leg, i);
                        }
                    }
                    ref other => panic!("{other:?} in a two-vector structure"),
                }
            }
            match dummy.as_slice() {
                [] => value,
                [a, b] if a == b => value * (0..4).map(|i| G[i] * contracted[i]).sum::<f64>(),
                other => panic!("dummy indices {other:?}"),
            }
        })
        .sum()
}

/// The gluon self-energy's `R2` as a tensor,
/// `i g² N/(48π²) δ_ab [½ p² g + λ_HV (p² g − p p) + N_f/N (p² − 6 m²) g]`
/// (arXiv:0903.0356, Fig. 2), contracted from the vertex's own Lorentz
/// structures: the gluon loop, a massless and a massive flavour.
///
/// Catches a structure parsed with the wrong momentum or index, the mass term
/// attached to another flavour, and the colour normalisation: the vertex is
/// written over `Tr(1,2) = δ_ab/2`.
#[test]
fn gluon_two_point_r2_is_that_of_the_paper() {
    let vertex = &LOOP_SM.vertices["V_R2GG"];
    assert_eq!(
        vertex.color,
        [color::parse_and_resolve("Tr(1,2)", &[8, 8]).unwrap()]
    );
    let tree = tree();
    let p = [31.0, 3.0, -7.0, 11.0];
    let p2: f64 = p[0] * p[0] - p[1] * p[1] - p[2] * p[2] - p[3] * p[3];
    let mt = tree.mass(particle("t"));
    assert_eq!(mt, 173.0);
    for (scheme, lambda) in SCHEMES {
        let evaluated = at(MU, scheme);
        for (species, metric, pp) in [
            (21, NC * (0.5 + lambda) * p2, -NC * lambda),
            (1, p2, 0.0),
            (4, p2, 0.0),
            (6, p2 - 6.0 * mt * mt, 0.0),
        ] {
            let terms: Vec<_> = vertex.terms(&LoopParticles::only([species])).collect();
            for mu in 0..4 {
                for nu in 0..4 {
                    let got = 0.5
                        * terms
                            .iter()
                            .map(|t| {
                                let structure =
                                    LOOP_SM.model().lorentz_struct(vertex.lorentz[t.lorentz]);
                                let value = evaluated.term(t);
                                assert_eq!(value, Laurent::constant(value.finite));
                                value.finite * two_vector(&structure.expr, p, mu, nu)
                            })
                            .sum::<Complex64>();
                    let g = [1.0, -1.0, -1.0, -1.0][mu] * f64::from(u8::from(mu == nu));
                    let expected = I * a_s(&tree) / 3.0 * (metric * g + pp * p[mu] * p[nu]);
                    // The terms of the diagonal cancel to a part in ten or so.
                    let scale = a_s(&tree) / 3.0 * (metric.abs() + pp.abs() * p[0] * p[0]);
                    assert!(
                        (got - expected).norm() <= TOLERANCE * scale,
                        "species {species}, ({mu}, {nu}): {got} instead of {expected}"
                    );
                }
            }
        }
    }
}

/// The quark self-energy's `R2`, `i g²/(16π²) C_F λ_HV (−p̸ + 2 m)`
/// (arXiv:0903.0356, Fig. 2) with `p` along the fermion flow, which is minus
/// the incoming momentum of the antiquark leg, slot 1.
///
/// Catches a mass term missing, on a massless flavour or with a mass of
/// another one, and a non-zero value in the scheme where the terms vanish.
#[test]
fn quark_two_point_r2_is_that_of_the_paper() {
    let slash = [
        LorentzOp::P { mu: -1, leg: 0 },
        LorentzOp::Gamma { mu: -1, i: 1, j: 0 },
    ];
    let identity = [LorentzOp::Identity { i: 0, j: 1 }];
    let tree = tree();
    let all = LoopParticles::all_but(LOOP_SM.model(), []);
    for (vertex, quark) in [
        ("V_R2DD", "d"),
        ("V_R2CC", "c"),
        ("V_R2BB", "b"),
        ("V_R2TT", "t"),
    ] {
        let ct = &LOOP_SM.vertices[vertex];
        let names: Vec<&str> = ct
            .particles
            .iter()
            .map(|&id| LOOP_SM.model().particle(id).name.as_str())
            .collect();
        assert_eq!(names, [format!("{quark}~").as_str(), quark]);
        for (scheme, lambda) in SCHEMES {
            let evaluated = at(MU, scheme);
            let factor = I * a_s(&tree) * CF * lambda;
            let mut mass_term = Laurent::ZERO;
            let mut kinetic_term = Laurent::ZERO;
            for term in ct.terms(&all) {
                let expr = &LOOP_SM
                    .model()
                    .lorentz_struct(ct.lorentz[term.lorentz])
                    .expr;
                assert_eq!((expr.len(), expr[0].coeff), (1, 1.0));
                if expr[0].ops == slash {
                    kinetic_term = kinetic_term + evaluated.term(&term);
                } else {
                    assert_eq!(expr[0].ops, identity);
                    mass_term = mass_term + evaluated.term(&term);
                }
            }
            assert_value(kinetic_term, Laurent::constant(factor), vertex);
            assert_value(
                mass_term,
                Laurent::constant(factor * 2.0 * tree.mass(particle(quark))),
                vertex,
            );
        }
    }
}

/// `δg/g` in the MS-bar scheme with heavy flavours decoupled, read off each
/// vertex that carries it: `−β₀/2 · g²/(16π²)/ε` with
/// `β₀ = 11 C_A/3 − 4 T_F n_f/3`, i.e. `−11 C_A/6` from the gluon loop and
/// `+2 T_F/3` per flavour, and for a massive flavour `−2 T_F/3 · ln(m²/μ_R²)`
/// besides.
///
/// Catches a loop factor missing or applied twice, a pole read as a finite part,
/// and a massive flavour's logarithm on the wrong group. The gluon's `½ δZ`
/// must undo the heavy flavours', which is what decoupling means.
#[test]
fn the_strong_coupling_counterterm_is_the_beta_function() {
    let tree = tree();
    let a = a_s(&tree);
    let evaluated = hv();
    let log = |name: &str| (tree.mass(particle(name)).powi(2) / (MU * MU)).ln();
    let gluon = LoopParticles::only([21]);
    let light = LoopParticles::only([1, 2, 3, 4]);
    let six_flavours = LoopParticles::only([1, 2, 3, 4, 5, 6, 21]);
    let per_flavour = 2.0 * TF / 3.0;

    let sum = |vertex: &str, allowed: &LoopParticles| {
        let born = tree_coupling(&tree, vertex);
        values(&evaluated, vertex, allowed)
            .into_iter()
            .fold(Laurent::ZERO, |sum, (_, _, v)| sum + v * born.inv())
    };
    for vertex in [
        "V_UV1eps3G",
        "V_UVGDD",
        "V_UVGUU",
        "V_UVGSS",
        "V_UVGCC",
        "V_UVGBB",
        "V_UVGTT",
    ] {
        assert_value(
            sum(vertex, &gluon),
            series(-11.0 * NC / 6.0 * a, 0.0),
            vertex,
        );
        assert_value(
            sum(vertex, &light),
            series(4.0 * per_flavour * a, 0.0),
            vertex,
        );
        for (name, pdg) in [("b", 5), ("t", 6)] {
            assert_value(
                sum(vertex, &LoopParticles::only([pdg])),
                series(per_flavour * a, -per_flavour * a * log(name)),
                vertex,
            );
        }
        let beta0 = 11.0 * NC / 3.0 - 4.0 * TF * 6.0 / 3.0;
        assert_value(
            sum(vertex, &six_flavours),
            series(-beta0 / 2.0 * a, -per_flavour * a * (log("b") + log("t"))),
            vertex,
        );
    }

    let heavy = LoopParticles::only([5, 6]);
    assert_value(
        evaluated.half_delta_z(particle("G"), "QCD", &six_flavours),
        -sum("V_UVGDD", &heavy),
        "gluon wavefunction",
    );
}

/// `V_UV4G` is quadratic in `g`: twice the relative correction, on each of the
/// tree vertex's three structures.
#[test]
fn the_four_gluon_counterterm_is_twice_the_couplings() {
    let evaluated = hv();
    let tree = tree();
    let born = LOOP_SM
        .model()
        .vertices
        .values()
        .find(|v| v.particles == [particle("G"); 4])
        .unwrap();
    let ct = &LOOP_SM.vertices["V_UV1eps4G"];
    assert_eq!((&born.color, &born.lorentz), (&ct.color, &ct.lorentz));
    let gluon = LoopParticles::only([21]);
    let terms: Vec<_> = ct.terms(&gluon).collect();
    assert_eq!(terms.len(), 3);
    for t in terms {
        let coupling = tree.coupling(born.couplings[&(t.color, t.lorentz)]);
        assert_value(
            evaluated.term(&t) * coupling.inv(),
            series(-2.0 * 11.0 * NC / 6.0 * a_s(&tree), 0.0),
            "V_UV1eps4G",
        );
    }
}

/// `loop_sm`'s four-gluon `R2` holds for `λ_HV = 1` only, which is why the
/// four-dimensional-helicity scheme is documented as incomplete: its values do
/// not move with the scheme, where the paper's gluon loop does (arXiv:0903.0356,
/// Fig. 2). It is the only `R2` vertex with a gluon loop that stays put.
///
/// Fails if a model with a complete scheme dependence replaces this one, i.e.
/// when the restriction can be lifted. Says nothing about the values.
#[test]
fn the_four_gluon_r2_ignores_the_scheme() {
    let all = LoopParticles::all_but(LOOP_SM.model(), []);
    let [hv, fdh] = SCHEMES.map(|(scheme, _)| at(MU, scheme));
    let fixed: Vec<&str> = LOOP_SM
        .vertices
        .iter()
        .filter(|(_, v)| v.kind == CtKind::R2)
        .filter(|(_, v)| {
            let gluonic = |t: &CtTerm| {
                let mut contents = v.loop_groups[t.group].iter();
                contents.any(|c| c.species().contains(&21))
            };
            let mut terms = v.terms(&all).filter(gluonic).peekable();
            terms.peek().is_some()
                && terms.all(|t| hv.term(&t) == fdh.term(&t) && hv.term(&t) != Laurent::ZERO)
        })
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(fixed, ["V_R2RGA"]);
}

/// The on-shell constants of a massive quark at two renormalisation scales:
/// `½ δZ = −g²/(16π²) C_F/2 · (3/ε + 4 − 3 ln(m²/μ_R²))` and the mass insertion
/// `−i δm = i g²/(16π²) C_F m (3/ε + 4 − 3 ln(m²/μ_R²))`; zero for a massless
/// quark, whose ultraviolet and infrared poles cancel.
///
/// Fails if `MU_R` does not reach the counterterm parameters, if the logarithm
/// is of `m/μ_R`, or if `cond` takes the wrong branch.
#[test]
fn massive_quark_constants_run_with_the_renormalisation_scale() {
    let tree = tree();
    let all = LoopParticles::all_but(LOOP_SM.model(), []);
    let a = a_s(&tree);
    for mu in [91.188, 700.0] {
        let evaluated = at(mu, RegularisationScheme::THooftVeltman);
        for (quark, vertex) in [("b", "V_UVbMass"), ("t", "V_UVtMass")] {
            let m = tree.mass(particle(quark));
            let on_shell = series(3.0, 4.0 - 3.0 * (m * m / (mu * mu)).ln());
            for name in [quark.to_owned(), format!("{quark}~")] {
                assert_value(
                    evaluated.half_delta_z(particle(&name), "QCD", &all),
                    on_shell * (-0.5 * a * CF),
                    &name,
                );
            }
            assert_value(
                value(&evaluated, vertex, &all),
                on_shell * (I * a * CF * m),
                vertex,
            );
        }
        for name in ["d", "u~", "c"] {
            assert_eq!(
                evaluated.half_delta_z(particle(name), "QCD", &all),
                Laurent::ZERO
            );
        }
        assert_eq!(value(&evaluated, "V_UVcMass", &all), Laurent::ZERO);
    }
}

/// A counterterm follows the strong coupling of the tree-level evaluation it is
/// taken over.
#[test]
fn counterterms_follow_the_running_coupling() {
    let mut tree = tree();
    tree.set_alpha_s(0.2).unwrap();
    let evaluated = LOOP_SM
        .evaluate(
            &tree,
            LoopInputs {
                mu_r: MU,
                scheme: RegularisationScheme::THooftVeltman,
            },
        )
        .unwrap();
    let g_uv_g = evaluated.parameter("G_UVg").unwrap();
    let a = 0.2 / (4.0 * std::f64::consts::PI);
    assert_value(g_uv_g, series(-11.0 * NC / 6.0 * a, 0.0), "G_UVg");
    let g2 = 0.8 * std::f64::consts::PI;
    assert_value(g_uv_g, series(-11.0 * NC * g2 / (96.0 * PI2), 0.0), "G_UVg");
}

/// With top and bottom kept out of the loops, exactly the couplings whose
/// content holds one of them are gone and the rest are as they were.
///
/// Fails if a group is dropped or kept whole when some of its contents are
/// excluded, and if a heavy-quark external leg keeps its counterterm.
#[test]
fn leaving_out_the_heavy_quarks_removes_their_terms_only() {
    let model = LOOP_SM.model();
    let all = LoopParticles::all_but(model, []);
    let light = LoopParticles::all_but(model, [5, 6]);
    let mut survivors = 0;
    for (name, vertex) in &LOOP_SM.vertices {
        let after: Vec<_> = vertex.terms(&light).collect();
        let expected: Vec<_> = vertex
            .terms(&all)
            .filter_map(|t| {
                let left = vertex.loop_groups[t.group]
                    .iter()
                    .filter(|c| !c.species().contains(&5) && !c.species().contains(&6))
                    .count() as u32;
                (left > 0).then_some(CtTerm {
                    multiplicity: left,
                    ..t
                })
            })
            .collect();
        assert_eq!(after, expected, "{name}");
        survivors += after.len();
    }
    assert_eq!(LOOP_SM.select(&light).count(), survivors);

    let groups = |vertex: &str, allowed: &LoopParticles| -> Vec<(usize, u32)> {
        LOOP_SM.vertices[vertex]
            .terms(allowed)
            .map(|t| (t.group, t.multiplicity))
            .collect()
    };
    let all_five = [(0, 3), (1, 1), (2, 1), (3, 1), (4, 1)];
    assert_eq!(groups("V_UVGDD", &all), all_five);
    assert_eq!(groups("V_UVGDD", &light), [(0, 3), (1, 1), (4, 1)]);
    assert_eq!(groups("V_R23G", &all), [(0, 6), (1, 1)]);
    assert_eq!(groups("V_R23G", &light), [(0, 4), (1, 1)]);
    for vertex in ["V_R2TT", "V_R2BB", "V_UVtMass", "V_R2GTT"] {
        assert!(groups(vertex, &light).is_empty(), "{vertex}");
        assert!(!groups(vertex, &all).is_empty(), "{vertex}");
    }
    let evaluated = hv();
    for name in ["t", "b", "G"] {
        assert_ne!(
            evaluated.half_delta_z(particle(name), "QCD", &all),
            Laurent::ZERO
        );
        assert_eq!(
            evaluated.half_delta_z(particle(name), "QCD", &light),
            Laurent::ZERO
        );
    }
}

/// Every counterterm vertex has Lorentz structures of its own legs' spins.
/// Catches a reference resolved to another structure.
#[test]
fn counterterm_structures_fit_their_legs() {
    for (name, vertex) in &LOOP_SM.vertices {
        let legs: Vec<i32> = vertex
            .particles
            .iter()
            .map(|&id| LOOP_SM.model().particle(id).spin)
            .collect();
        for &id in &vertex.lorentz {
            assert_eq!(LOOP_SM.model().lorentz_struct(id).spins, legs, "{name}");
        }
    }
}

/// The error of a model that has no counterterm files, before any of them is
/// looked for by name.
#[test]
fn a_tree_level_model_is_refused_as_such() {
    let path = models_dir().join("sm");
    let error = LoopModel::load(&path, None).err().unwrap();
    assert!(
        matches!(error, LoopModelError::NoLoopContent { .. }),
        "{error}"
    );
}

/// Inputs without a value: a scale that is no scale, and parameters of another
/// model, whose names would otherwise be looked up in the wrong table.
#[test]
fn evaluation_refuses_inputs_it_has_no_value_for() {
    let evaluate = |tree: &EvaluatedModel, mu_r: f64| {
        LOOP_SM
            .evaluate(
                tree,
                LoopInputs {
                    mu_r,
                    scheme: RegularisationScheme::THooftVeltman,
                },
            )
            .err()
    };
    for mu_r in [0.0, -91.0, f64::INFINITY] {
        assert_eq!(
            evaluate(&tree(), mu_r),
            Some(LoopEvaluationError::Scale(mu_r))
        );
    }
    assert!(matches!(
        evaluate(&tree(), f64::NAN),
        Some(LoopEvaluationError::Scale(_))
    ));
    let sm = UFOModel::load(&models_dir().join("sm"), None).unwrap();
    assert_eq!(
        evaluate(&EvaluatedModel::from_model(sm), MU),
        Some(LoopEvaluationError::DifferentModel)
    );
}

/// `loop_sm` with one piece of one file's text replaced, reloaded.
fn reload(
    file: impl Fn(&mut Sources) -> &mut String,
    from: &str,
    to: &str,
) -> Result<LoopModel, LoopModelError> {
    let mut sources = Sources::read(&models_dir().join("loop_sm")).unwrap();
    let text = file(&mut sources);
    assert!(text.contains(from), "{from}");
    *text = text.replacen(from, to, 1);
    LoopModel::from_sources(LOOP_SM.model().clone(), &sources)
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
        couplings("'-G_UVg*G'", "'-G_UVg**2*G'"),
        E::NonLinear { .. }
    ));
    assert!(matches!(
        couplings("'-G_UVg*G'", "'-G_UVx*G'"),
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
        parameters("{-1:'-((G**2)/(2.0*48.0*cmath.pi**2))*11.0*CA'}", "'G'"),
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
        "t.loop_particles = [[[t,P.G]]]",
    )
    .unwrap();
    let top = particle("t");
    assert_eq!(model.wavefunction(top), LOOP_SM.wavefunction(top));
    assert_eq!(model.wavefunction(top)[0].contents.len(), 1);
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
        "loop_particles = [[[P.d,P.G]]]",
        "loop_particles = []",
    )
    .unwrap();
    let nothing = LoopParticles::only([]);
    let terms = |m: &LoopModel| m.select(&nothing).map(|(_, _, t)| t.multiplicity).collect();
    let before: Vec<u32> = terms(&LOOP_SM);
    let after: Vec<u32> = terms(&model);
    assert_eq!((before, after), (vec![], vec![1]));
}

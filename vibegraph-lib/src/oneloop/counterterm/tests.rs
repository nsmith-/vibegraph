//! What the counterterm amplitudes are compared with: closed-form multiples of the tree
//! evaluator's Born amplitude, the loop amplitudes of the numerator walk whose missing
//! rational parts and ultraviolet poles they supply, and MadLoop's list of counterterms.

use std::collections::BTreeMap;

use num_complex::Complex64;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::helas::color::{colorize_process, ColorBasis};
use crate::helas::eval::vertex_layer::Adjoint;
use crate::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use crate::nlo::dipole::kernels::{C_A, C_F, T_R};
use crate::oneloop::color::tests::counterterms::{altered, light};
use crate::oneloop::numerator::tests::{
    complex, content, dot, gluon_current, integrated, loop_alone, loop_colour, loops, point,
    random_vector, strong_coupling_squared, MASSLESS_FLAVOURS,
};
use crate::oneloop::numerator::walk::{components, Line};
use crate::oneloop::numerator::{LoopWalk, LOOP_PREFACTOR};
use crate::oneloop::scalar::ClosedForm;
use crate::oneloop::testing::{
    trees, worst_of, ENFORCE_FIVE_POINT_PROCESSES, FIVE_POINT_PROCESSES, LOOP_SM, PROCESSES,
};
use crate::ufo::loop_sm::loop_sm;
use crate::ufo::sm::SMRestrict;

const MU_R: f64 = 90.0;

fn inputs() -> LoopInputs {
    LoopInputs {
        mu_r: MU_R,
        scheme: RegularisationScheme::THooftVeltman,
    }
}

fn values() -> EvaluatedModel {
    EvaluatedModel::from_model(LOOP_SM.model().clone())
}

/// `g²/(16π²)`.
fn unit(model: &EvaluatedModel) -> f64 {
    strong_coupling_squared(model) * LOOP_PREFACTOR
}

/// The one-loop MS-bar `δg/g` with the light flavours, `−β_0/(2ε)` in units of `g²/(16π²)`.
fn coupling_constant(model: &EvaluatedModel) -> Laurent {
    let pole = -(11.0 / 6.0 * C_A - 2.0 / 3.0 * T_R * MASSLESS_FLAVOURS) * unit(model);
    Laurent {
        single_pole: pole.into(),
        ..Laurent::ZERO
    }
}

struct Case {
    born: DiagramSet,
    basis: ColorBasis,
    loops: Vec<LoopDiagram>,
    counterterms: Counterterms,
}

fn case_with(process: &str, content: &LoopModel) -> Case {
    let model = values();
    let born = trees(process, model.model());
    let basis = colorize_process(model.model(), &born.diagrams).unwrap();
    let loops = loops(process, &model);
    let mut colour = BornColor::from(&basis);
    let counterterms =
        Counterterms::compile(&born, &loops, content, &light(), &mut colour).unwrap();
    Case {
        born,
        basis,
        loops,
        counterterms,
    }
}

fn case(process: &str) -> Case {
    case_with(process, &LOOP_SM)
}

/// Per helicity assignment, the counterterm amplitude of the `selected` diagrams and the
/// Born amplitude, both as their overlaps with every Born flow.
type Projected = Vec<(Vec<Laurent>, Vec<Complex64>)>;

fn projected(
    case: &Case,
    model: &EvaluatedModel,
    momenta: &[LorentzVector<f64>],
    selected: impl Fn(&CountertermDiagram) -> bool,
) -> Projected {
    let evaluator = AmplitudeEvaluator::compile(&case.born, model.model()).unwrap();
    let amplitude = BoundAmplitude::<f64>::bind(&evaluator, model);
    let mut jamps = Vec::new();
    amplitude.eval_hel_jamps(momenta, &mut amplitude.scratch_space(), &mut jamps);
    let bound = case.counterterms.bind(model, inputs()).unwrap();
    let n_flows = case.basis.elements.len();
    evaluator
        .helicities()
        .iter()
        .enumerate()
        .map(|(h, helicities)| {
            let mut sums = vec![Laurent::ZERO; n_flows];
            let amplitudes = bound.evaluate(momenta, helicities, &|_| {});
            for (diagram, chains) in case.counterterms.diagrams().iter().zip(&amplitudes) {
                if !selected(diagram) {
                    continue;
                }
                let colour = diagram.projection.bind::<f64>();
                for (c, &value) in chains.iter().enumerate() {
                    for (sum, &w) in sums.iter_mut().zip(colour.flows(c)) {
                        *sum = *sum + value * w;
                    }
                }
            }
            let jamps = &jamps[h * n_flows..(h + 1) * n_flows];
            let overlap = |f: usize| {
                (0..n_flows)
                    .map(|g| {
                        let cf = case.basis.cf(f, g);
                        jamps[g] * (*cf.numer() as f64 / *cf.denom() as f64)
                    })
                    .sum()
            };
            (sums, (0..n_flows).map(overlap).collect())
        })
        .collect()
}

/// Asserts that the counterterm amplitude is `ratio` times the Born, per helicity
/// assignment and Born flow and in each order of `ε`.
fn assert_multiple(what: &str, projected: &Projected, ratio: Laurent) {
    let largest = worst_of((projected.iter()).flat_map(|(_, born)| born.iter().map(|b| b.norm())));
    let ratios = [ratio.double_pole, ratio.single_pole, ratio.finite];
    let scale = worst_of(ratios.map(|r| r.norm())) * largest;
    assert!(scale > 0.0, "{what}");
    for (h, (sums, born)) in projected.iter().enumerate() {
        for (f, (sum, &b)) in sums.iter().zip(born).enumerate() {
            let error = *sum - ratio * b;
            for part in [error.double_pole, error.single_pole, error.finite] {
                assert!(
                    part.norm() < 1e-11 * scale,
                    "{what}: helicities {h}, flow {f}: {sum:?} is not {ratio:?} times {b}"
                );
            }
        }
    }
}

fn is_r2(diagram: &CountertermDiagram) -> bool {
    LOOP_SM.vertices[&diagram.vertex].kind == CtKind::R2
}

fn legs(diagram: &CountertermDiagram) -> usize {
    diagram.site_inputs.len()
}

fn finite(value: f64) -> Laurent {
    Laurent::constant(value.into())
}

// ── Multiples of the Born ───────────────────────────────────────────────────────

/// The rational terms of processes where they are a closed-form multiple of the Born, per
/// helicity assignment and flow as complex numbers. In units of `g²/(16π²)`, and with
/// `λ_HV = 1` (arXiv:0903.0356):
///
/// * a quark–boson vertex, colourless (the charged current too) or gluon, is `−2 C_F` times the tree one;
/// * the insertion on an internal quark line is `+C_F` times the line, whether the line
///   has an initial-state end or both ends in the final state;
/// * the insertion on a gluon line between conserved currents is
///   `(3/2 C_A + 2 T_R n_f)/3` times the line.
///
/// Catches the `i` of the couplings, a wrong overall sign of any of these vertices, the
/// momentum reading of the quark insertion, a flavour miscounted, and a loop factor applied
/// on top. Blind to the longitudinal part of the gluon insertion and to the purely gluonic
/// vertices.
#[test]
fn rational_terms_are_the_known_multiples_of_the_born() {
    let model = values();
    let u = unit(&model);
    let mut rng = ChaCha8Rng::seed_from_u64(0x0a11);
    let gluon_line = (1.5 * C_A + 2.0 * T_R * MASSLESS_FLAVOURS) / 3.0;
    for (process, vertices, lines) in [
        ("e+ e- > u u~", -2.0 * C_F, None),
        ("u u~ > e+ e-", -2.0 * C_F, None),
        ("u d~ > e+ ve", -2.0 * C_F, None),
        ("e+ e- > u u~ g", -4.0 * C_F, Some(C_F)),
        ("u u~ > z g", -4.0 * C_F, Some(C_F)),
        ("u u~ > d d~", -4.0 * C_F, Some(gluon_line)),
        ("u u~ > u u~", -4.0 * C_F, Some(gluon_line)),
    ] {
        let case = case(process);
        let momenta = point(&case.born.diagrams[0].legs, &model, &mut rng);
        let at =
            |n: fn(usize) -> bool| projected(&case, &model, &momenta, |d| is_r2(d) && n(legs(d)));
        assert_multiple(process, &at(|n| n > 2), finite(vertices * u));
        let insertions = case.counterterms.diagrams().iter();
        let insertions = insertions.filter(|d| is_r2(d) && legs(d) == 2).count();
        assert_eq!(insertions > 0, lines.is_some(), "{process}");
        if let Some(lines) = lines {
            assert_multiple(process, &at(|n| n == 2), finite(lines * u));
        }
    }
}

/// The loops of `e+ e- > u u~` and their counterterms together are the virtual correction
/// the analytic provider returns, `(αs/2π)` times the Born in every order of `ε`, for each
/// helicity assignment.
///
/// It is the sum as the module states it: `i/(16π²)` on the integrated numerators, 1 on the
/// counterterms. The numerators alone miss the provider's finite part by `2 C_F`. Blind to
/// everything but the one rational vertex, and to an imaginary part, which the interference
/// does not see.
#[test]
fn the_quark_form_factor_is_complete_with_its_rational_term() {
    use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
    let model = values();
    let mut rng = ChaCha8Rng::seed_from_u64(0xf0f0);
    let case = case("e+ e- > u u~");
    let momenta = point(&case.born.diagrams[0].legs, &model, &mut rng);
    let provided = QuarkLineProvider
        .amplitude(&case.born, &model)
        .unwrap()
        .interference(&momenta, 1.0, MU_R * MU_R);
    let provided = [provided.double_pole, provided.single_pole, provided.finite];
    let evaluator = AmplitudeEvaluator::compile(&case.born, model.model()).unwrap();
    let counterterms = projected(&case, &model, &momenta, |_| true);
    let mut colour = BornColor::from(&case.basis);
    let integrals = ClosedForm::new(MU_R * MU_R);
    let mut compared = 0;
    for (helicities, (rational, born)) in evaluator.helicities().iter().zip(&counterterms) {
        if born[0].norm() < 1e-10 {
            continue;
        }
        compared += 1;
        let mut sum = rational[0];
        for diagram in &case.loops {
            let projection = colour.loop_diagram(model.model(), diagram).unwrap();
            let weights = projection.bind::<f64>();
            let walk = LoopWalk::compile(diagram, &model).unwrap();
            let integrand = walk.evaluate(&model, &momenta, helicities);
            for (chain, numerator) in walk.chains().iter().zip(&integrand.numerators) {
                let value = integrated(
                    numerator,
                    &integrand.propagators,
                    &integrand.offsets,
                    &integrals,
                );
                let choice = projection.choice(chain).unwrap();
                sum = sum + measured(value) * weights.flows(choice)[0];
            }
        }
        let ratio = sum * (1.0 / born[0]);
        let ratio = [ratio.double_pole, ratio.single_pole, ratio.finite];
        for (ratio, provided) in ratio.into_iter().zip(provided) {
            // `2 Re` in units of `αs/2π = 2 g²/(16π²)`.
            let value = ratio.re / unit(&model);
            assert!((value - provided).abs() < 1e-11 * provided.abs().max(1.0));
        }
    }
    assert_eq!(compared, 4);
}

/// The ultraviolet counterterms are the Born with its strong coupling shifted: `n δg/g`
/// times it, `n` the Born's power of `g`, per helicity assignment and flow.
///
/// `δg/g` is the MS-bar constant with the light flavours alone, a pure pole. The
/// processes hold the renormalisation of the quark–gluon, three-gluon and four-gluon
/// vertices in every relative weight the flows give, so it catches one of the three with a
/// wrong sign or size, an insertion lost or counted twice, a flavour group counted once,
/// and an error in any sign of the attached trees. Blind to an error common to all
/// insertions that is also in the closed form.
#[test]
fn the_ultraviolet_counterterm_shifts_the_coupling() {
    let model = values();
    let mut rng = ChaCha8Rng::seed_from_u64(0x0b0b);
    for (process, power) in COUPLING_POWERS {
        let case = case(process);
        let momenta = point(&case.born.diagrams[0].legs, &model, &mut rng);
        let ultraviolet = projected(&case, &model, &momenta, |d| !is_r2(d));
        assert_multiple(process, &ultraviolet, coupling_constant(&model) * power);
        let bound = case.counterterms.bind(&model, inputs()).unwrap();
        assert_eq!(bound.wavefunction_constant(), Laurent::ZERO, "{process}");
    }
}

/// The power of `g` in the Born amplitude.
const COUPLING_POWERS: [(&str, f64); 7] = [
    ("u u~ > g g", 2.0),
    ("u g > u g", 2.0),
    ("g g > g g", 2.0),
    ("u u~ > d d~", 2.0),
    ("u u~ > u u~", 2.0),
    ("u u~ > z g", 1.0),
    ("e+ e- > u u~ g", 1.0),
];

/// `loop_sm` with its coupling renormalisation written as `UVtree` vertices.
fn inserted_in_trees() -> LoopModel {
    let mut loops = LOOP_SM.clone();
    for vertex in loops.vertices.values_mut() {
        if vertex.kind == CtKind::Uv && vertex.particles.len() > 2 {
            vertex.kind = CtKind::UvTree;
        }
    }
    loops
}

/// The same vertices of type `UVtree` are inserted in the Born diagrams, once at every
/// vertex with a power of `g`, and give the same amplitude as in the places of the loops.
///
/// `loop_sm` has no `UVtree` vertex, so the type is changed here. Catches an insertion
/// missing at one vertex, a Born diagram's sign or colour lost in the replacement, and a
/// content counted once for a group. Blind to a two-point `UVtree`, which is refused.
#[test]
fn a_coupling_counterterm_is_inserted_at_every_vertex_of_the_born() {
    let model = values();
    let loops = inserted_in_trees();
    let mut rng = ChaCha8Rng::seed_from_u64(0x7ee5);
    let in_born = |d: &CountertermDiagram| matches!(d.place, Place::Born { .. });
    for (process, power) in COUPLING_POWERS {
        let case = case_with(process, &loops);
        let momenta = point(&case.born.diagrams[0].legs, &model, &mut rng);
        let inserted = projected(&case, &model, &momenta, in_born);
        assert_multiple(process, &inserted, coupling_constant(&model) * power);
        // A four-gluon vertex is one insertion with two powers of `g`.
        let mut places = BTreeMap::new();
        for d in case.counterterms.diagrams() {
            if let Place::Born { diagram, vertex } = d.place {
                *places.entry((diagram, vertex)).or_insert(0) += 1;
            }
        }
        let ufo = model.model();
        let expected: BTreeMap<_, _> = case
            .born
            .diagrams
            .iter()
            .enumerate()
            .flat_map(|(d, diagram)| (0..diagram.vertices.len()).map(move |v| (d, v)))
            .filter(|&(d, v)| {
                let id = case.born.diagrams[d].vertices[v].interaction;
                let coupling = ufo.vertex_def(id).couplings.values().next().unwrap();
                ufo.coupling_def(*coupling).orders.contains_key(QCD)
            })
            .map(|place| (place, 1))
            .collect();
        assert_eq!(places, expected, "{process}");
    }
    // The other type has a rule only for a vertex that has a tree one to replace.
    let two_point = altered("V_R2GG", |v| v.kind = CtKind::UvTree);
    let born = trees("u u~ > d d~", model.model());
    let basis = colorize_process(model.model(), &born.diagrams).unwrap();
    let mut colour = BornColor::from(&basis);
    let refused = Counterterms::compile(&born, &[], &two_point, &light(), &mut colour);
    assert!(matches!(
        refused.err(),
        Some(CountertermError::UnplacedInsertion { vertex }) if vertex == "V_R2GG"
    ));
}

/// The rational and ultraviolet parts of the interference with the Born, per helicity
/// assignment, against MadLoop's: `2 Re⟨M_0|M_R2⟩` and the pole of `2 Re⟨M_0|M_UV⟩` over the
/// Born of the assignment, in units of `αs/2π`, at every banked point of every process,
/// with four massless flavours and with five. The processes with loops of five propagators
/// take part when [`ENFORCE_FIVE_POINT_PROCESSES`] is on.
///
/// The only comparison here that sees the values of the gluons' own rational vertices, of
/// three and of four gluons. A rational part by itself depends on the gluons' polarisation
/// vectors, so agreement needs the reference's vectors and momenta. Blind to an imaginary
/// part, to a phase shared with the Born, and to colour the Born does not have.
#[test]
fn rational_and_ultraviolet_parts_are_madloops() {
    #[derive(serde::Deserialize)]
    struct Row {
        h: Vec<i32>,
        born: f64,
        r2_finite: f64,
        uv_single_pole: f64,
    }
    #[derive(serde::Deserialize)]
    struct Point {
        momenta: Vec<[f64; 4]>,
        mu_r: f64,
        born_summed: f64,
        helicities: Vec<Row>,
    }
    #[derive(serde::Deserialize)]
    struct Process {
        process: String,
        variant: String,
        points: Vec<Point>,
    }
    #[derive(serde::Deserialize)]
    struct Reference {
        alpha_s: f64,
        processes: Vec<Process>,
    }
    let reference: Reference = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/oneloop/madloop_reference.json"
    )))
    .unwrap();
    let massless_b = loop_sm(SMRestrict::NoBMass).unwrap();
    let mut worst = [0.0f64; 3];
    let mut compared = BTreeMap::new();
    for reference_process in &reference.processes {
        let (loops, forbidden): (&LoopModel, &[i64]) = match &reference_process.variant[..] {
            "nf4" => (&LOOP_SM, &[5, 6]),
            "nf5" => (&massless_b, &[6]),
            other => panic!("variant {other}"),
        };
        let name = format!(
            "{} {}",
            reference_process.process, reference_process.variant
        );
        let five_point = FIVE_POINT_PROCESSES.contains(&&reference_process.process[..]);
        if five_point && !ENFORCE_FIVE_POINT_PROCESSES {
            println!("{name}: not compared, ENFORCE_FIVE_POINT_PROCESSES is off");
            continue;
        }
        let mut model = EvaluatedModel::from_model(loops.model().clone());
        model.set_alpha_s(reference.alpha_s).unwrap();
        let born = trees(&reference_process.process, model.model());
        let basis = colorize_process(model.model(), &born.diagrams).unwrap();
        let diagrams = self::loops(&reference_process.process, &model);
        let allowed = LoopParticles::all_but(model.model(), forbidden.iter().copied());
        let mut colour = BornColor::from(&basis);
        let counterterms =
            Counterterms::compile(&born, &diagrams, loops, &allowed, &mut colour).unwrap();
        let evaluator = AmplitudeEvaluator::compile(&born, model.model()).unwrap();
        let amplitude = BoundAmplitude::<f64>::bind(&evaluator, &model);
        let n_flows = basis.elements.len();
        for point in &reference_process.points {
            let momenta: Vec<LorentzVector<f64>> = point
                .momenta
                .iter()
                .map(|p| LorentzVector::new(p[0], p[1], p[2], p[3]))
                .collect();
            let inputs = LoopInputs {
                mu_r: point.mu_r,
                ..inputs()
            };
            let bound = counterterms.bind(&model, inputs).unwrap();
            let mut jamps = Vec::new();
            amplitude.eval_hel_jamps(&momenta, &mut amplitude.scratch_space(), &mut jamps);
            for row in &point.helicities {
                let h = evaluator.helicities().iter().position(|h| *h == row.h);
                let h = h.unwrap_or_else(|| panic!("{name}: no helicities {:?}", row.h));
                let jamps = &jamps[h * n_flows..(h + 1) * n_flows];
                let mut squared = Complex64::ZERO;
                for (f, jf) in jamps.iter().enumerate() {
                    for (g, jg) in jamps.iter().enumerate() {
                        let cf = basis.cf(f, g);
                        squared += jf.conj() * jg * (*cf.numer() as f64 / *cf.denom() as f64);
                    }
                }
                let (mut rational, mut ultraviolet) = (Laurent::ZERO, Laurent::ZERO);
                let amplitudes = bound.evaluate(&momenta, &row.h, &|_| {});
                for (diagram, chains) in counterterms.diagrams().iter().zip(amplitudes) {
                    let colour = diagram.projection.bind::<f64>();
                    let sum = if is_r2(diagram) {
                        &mut rational
                    } else {
                        &mut ultraviolet
                    };
                    for (c, k) in chains.into_iter().enumerate() {
                        *sum = *sum + k * colour.against_born(c, |f| jamps[f]);
                    }
                }
                // `2 Re` over the Born in units of `αs/2π = 2 g²/(16π²)`.
                let ratio = |value: Complex64| value.re / (squared.re * unit(&model));
                let errors = [
                    (squared.re - row.born) / point.born_summed,
                    ratio(rational.finite) - row.r2_finite,
                    ratio(ultraviolet.single_pole) - row.uv_single_pole,
                ];
                for (worst, error) in worst.iter_mut().zip(errors) {
                    *worst = worst_of([*worst, error.abs()]);
                }
                if errors[1..].iter().any(|e| e.abs() > 1e-9) {
                    println!("{name} {:?}: born, r2, uv off by {errors:?}", row.h);
                }
                *compared.entry(name.clone()).or_insert(0) += 1;
            }
        }
    }
    println!("{compared:?}\nworst {worst:?}");
    let enforced_five_point = if ENFORCE_FIVE_POINT_PROCESSES {
        FIVE_POINT_PROCESSES.len()
    } else {
        0
    };
    assert_eq!(compared.len(), 15 + enforced_five_point);
    assert!(
        worst[0] < 1e-12 && worst[1] < 1e-9 && worst[2] < 1e-9,
        "{worst:?}"
    );
}

// ── Arbitrary currents, with the loops ──────────────────────────────────────────

/// `i/(16π²)` times what [`loop_alone`] returns is the loop's contribution.
fn measured(loop_value: Laurent) -> Laurent {
    loop_value * Complex64::new(0.0, LOOP_PREFACTOR)
}

/// The two-point tensor `k² J₁·J₂ − k·J₁ k·J₂`.
fn transverse(k: LorentzVector<f64>, j1: [Complex64; 4], j2: [Complex64; 4]) -> Complex64 {
    dot(j1, j2) * k.m2() - dot(complex(k), j1) * dot(complex(k), j2)
}

/// `ln(μ²/(−s − i0))`.
fn logarithm(s: f64) -> Complex64 {
    let phase = if s > 0.0 { std::f64::consts::PI } else { 0.0 };
    Complex64::new((MU_R * MU_R / s.abs()).ln(), phase)
}

/// The gluon self-energy at momentum `k` between two currents of one colour: the loops and
/// the counterterms, each as `(gluon and ghost, quark)`.
fn gluon_self_energy(
    case: &Case,
    model: &EvaluatedModel,
    k: LorentzVector<f64>,
    [j1, j2]: [[Complex64; 4]; 2],
) -> [(Laurent, Laurent); 2] {
    let ufo = model.model().as_ref();
    let integrals = ClosedForm::new(MU_R * MU_R);
    let mut loops = (Laurent::ZERO, Laurent::ZERO);
    for diagram in &case.loops {
        if diagram.n_loop() != 2 || content(diagram, ufo).0 == "mixed" {
            continue;
        }
        let attached = [vec![gluon_current(j1, k)], vec![gluon_current(j2, -k)]];
        let colour = |chain: &[u8]| loop_colour(diagram, chain, &[vec![2], vec![2]], ufo);
        let value = measured(loop_alone(diagram, model, &attached, colour, &integrals));
        if content(diagram, ufo).0 == "quark" {
            loops.1 = loops.1 + value;
        } else {
            loops.0 = loops.0 + value;
        }
    }
    let bound = case.counterterms.bind(model, inputs()).unwrap();
    let mut counterterms = (Laurent::ZERO, Laurent::ZERO);
    for (diagram, strengths) in case.counterterms.diagrams().iter().zip(&bound.strengths) {
        if legs(diagram) != 2 {
            continue;
        }
        let currents = [gluon_current(j1, k), gluon_current(j2, -k)];
        // Its colour is `Tr(T^a T^a) = 1/2`.
        let value = diagram.site.contract(strengths, 0, &currents) * 0.5;
        let Place::Loop(attachment) = &diagram.place else {
            panic!("a rational term is in the place of a loop");
        };
        if attachment.species.as_ref().unwrap().contains(&21) {
            counterterms.0 = counterterms.0 + value;
        } else {
            counterterms.1 = counterterms.1 + value;
        }
    }
    [loops, counterterms]
}

/// The gluon self-energy with its rational terms, between arbitrary currents at a timelike
/// and a spacelike momentum: transverse, with the finite part of dimensional
/// regularisation, `−4/3 T_R n_f (1/ε + L + 5/3)` for the quarks and
/// `C_A (5/3 (1/ε + L) + 31/9)` for the gluon and ghost loops, `L = ln(μ²/−k²)`. Between
/// conserved currents it corrects the propagator, and contracted with `k` it vanishes.
///
/// The loops and the rational terms come from different code and only their sum has this
/// form, so it catches the sign, the size, the flavour count and either Lorentz structure
/// of the gluon two-point vertices, and a wrong relative factor `i/(16π²)`. The ultraviolet
/// pole is left: a self-energy has no counterterm vertex, and its pole is the field's
/// wavefunction constant.
#[test]
fn the_gluon_self_energy_is_transverse_with_its_rational_terms() {
    let model = values();
    let u = unit(&model);
    let case = case("u u~ > d d~");
    let mut rng = ChaCha8Rng::seed_from_u64(0x5e1f);
    for k in [
        LorentzVector::new(210.0, 30.0, -80.0, 45.0),
        LorentzVector::new(40.0, 130.0, -80.0, 45.0),
    ] {
        let l = logarithm(k.m2());
        for longitudinal in [false, true] {
            let mut currents = [random_vector(&mut rng), random_vector(&mut rng)];
            if longitudinal {
                currents[0] = complex(k);
            }
            let tensor = Complex64::i() * transverse(k, currents[0], currents[1]) * u;
            let size = u * k.m2().abs() * if longitudinal { k.e() } else { 1.0 };
            let [loops, rational] = gluon_self_energy(&case, &model, k, currents);
            for (value, pole, constant) in [
                (loops.0 + rational.0, 5.0 / 3.0 * C_A, 31.0 / 9.0 * C_A),
                (
                    loops.1 + rational.1,
                    -4.0 / 3.0 * T_R * MASSLESS_FLAVOURS,
                    -20.0 / 9.0 * T_R * MASSLESS_FLAVOURS,
                ),
            ] {
                let expected = tensor * (l * pole + constant);
                assert!((value.finite - expected).norm() < 1e-11 * size, "{value:?}");
                assert!((value.single_pole - tensor * pole).norm() < 1e-11 * size);
                assert!(value.double_pole.norm() < 1e-11 * size);
            }
            assert_eq!((rational.0 + rational.1).single_pole, Complex64::ZERO);
            if longitudinal {
                assert!((loops.0 + loops.1).finite.norm() > 1e-3 * size);
            }
        }
    }
}

/// The quark self-energy with its rational term, between arbitrary spinors, is
/// `C_F (1/ε + L + 1)` times the kinetic term, where `L + 1` is the finite part of
/// dimensional regularisation, for each way a quark line can meet the loop.
///
/// The kinetic term is read from the loop's own pole, whose value the numerator's tests
/// pin, so a wrong sign or momentum reading of the two-point quark vertex shows as a wrong
/// constant. The lines are of both classes, with an initial-state end and with both ends
/// in the final state, whose spinors sit in opposite slots. The pole is left over: as for
/// the gluon there is no counterterm vertex, and it is the quark's wavefunction constant.
#[test]
fn the_quark_self_energy_has_its_finite_part_with_its_rational_term() {
    let model = values();
    let mut rng = ChaCha8Rng::seed_from_u64(0x0f5e);
    let integrals = ClosedForm::new(MU_R * MU_R);
    let k = LorentzVector::new(210.0, 30.0, -80.0, 45.0);
    let l = logarithm(k.m2());
    let mut row_spinor_slots = BTreeMap::new();
    for process in ["e+ e- > u u~ g", "u u~ > g g", "u g > u g"] {
        let case = case(process);
        let bound = case.counterterms.bind(&model, inputs()).unwrap();
        let momenta = point(&case.born.diagrams[0].legs, &model, &mut rng);
        for (diagram, strengths) in case.counterterms.diagrams().iter().zip(&bound.strengths) {
            let Place::Loop(attachment) = &diagram.place else {
                panic!("a rational term is in the place of a loop");
            };
            let carrier = &case.loops[attachment.diagram];
            if legs(diagram) != 2 || content(carrier, model.model()).0 != "mixed" {
                continue;
            }
            // The kind of spinor in each slot, from the currents of the process.
            let there = diagram.site_currents(&model, &momenta, &[1; 5][..momenta.len()], &|_| {});
            let (_, there) = &there[0];
            let adjoint = |slot: usize| match there[slot] {
                WaveformSlot::FermionIn(_) => Adjoint::Ket,
                WaveformSlot::FermionOut(_) => Adjoint::Bra,
                ref other => panic!("{other:?} in a quark's slot"),
            };
            let row = (0..2).find(|&s| adjoint(s) == Adjoint::Bra).unwrap();
            *row_spinor_slots.entry(row).or_insert(0) += 1;
            let entering = [k, -k];
            let currents: Vec<WaveformSlot<f64>> = (0..2)
                .map(|s| {
                    Line::Quark {
                        adjoint: adjoint(s),
                        mass: 0.0,
                    }
                    .wavefunction(random_vector(&mut rng), entering[s])
                })
                .collect();
            let attached: Vec<Vec<WaveformSlot<f64>>> = carrier
                .cycle()
                .iter()
                .map(|v| {
                    let at = |root: Ray| attachment.roots.iter().position(|&r| r == root);
                    v.trees
                        .iter()
                        .map(|t| currents[at(t.root).unwrap()])
                        .collect()
                })
                .collect();
            let value = loop_alone(carrier, &model, &attached, |_| C_F.into(), &integrals);
            let value = measured(value);
            let rational = diagram.site.contract(strengths, 0, &currents);
            assert_eq!(rational.single_pole, Complex64::ZERO);
            let expected = value.single_pole * (l + 1.0);
            let error = value.finite + rational.finite - expected;
            assert!(error.norm() < 1e-11 * expected.norm(), "{process}: {error}");
            assert!((rational.finite + value.single_pole).norm() < 1e-11 * expected.norm());
        }
    }
    assert!(row_spinor_slots.len() == 2, "{row_spinor_slots:?}");
}

/// The three gluons that meet in `u u~ > g g` when none of the loop touches the quark
/// line, by the external legs each brings.
fn which_gluon(legs: &[LegIdx]) -> Option<usize> {
    match legs {
        [LegIdx(2)] => Some(0),
        [LegIdx(3)] => Some(1),
        [LegIdx(0), LegIdx(1)] => Some(2),
        _ => None,
    }
}

/// The three-gluon vertex of `u u~ > g g` between three arbitrary currents of colours
/// `1, 2, 3`: per quark content (`false`, `true`), the loops, the rational terms and the
/// ultraviolet counterterms, and the tree vertex.
struct ThreeGluons {
    loops: BTreeMap<bool, Laurent>,
    rational: BTreeMap<bool, Laurent>,
    ultraviolet: Laurent,
    tree: Complex64,
}

fn three_gluons(
    case: &Case,
    model: &EvaluatedModel,
    momenta: [LorentzVector<f64>; 3],
    eps: [[Complex64; 4]; 3],
) -> ThreeGluons {
    let ufo = model.model().as_ref();
    let integrals = ClosedForm::new(MU_R * MU_R);
    let current = |i: usize| gluon_current(eps[i], momenta[i]);
    let mut loops: BTreeMap<bool, Laurent> = BTreeMap::new();
    let mut tree = None;
    for diagram in &case.loops {
        let outer: Option<Vec<Vec<usize>>> = diagram
            .cycle()
            .iter()
            .map(|v| v.trees.iter().map(|t| which_gluon(&t.legs)).collect())
            .collect();
        let on_line = diagram
            .open_fermion_lines()
            .any(|(_, on)| on.iter().any(|v| v.0 < diagram.n_loop()));
        let Some(outer) = outer.filter(|o| !on_line && o.concat().len() == 3) else {
            continue;
        };
        let attached: Vec<Vec<_>> = outer
            .iter()
            .map(|v| v.iter().map(|&i| current(i)).collect())
            .collect();
        let colour = |chain: &[u8]| loop_colour(diagram, chain, &outer, ufo);
        let value = measured(loop_alone(diagram, model, &attached, colour, &integrals));
        let (kind, n) = content(diagram, ufo);
        let sum = loops.entry(kind == "quark").or_insert(Laurent::ZERO);
        *sum = *sum + value;
        if (kind, n) == ("gluon", 3) {
            let id = diagram.vertices()[0].interaction;
            let vertex = RootedVertex::new(ufo, id, 0, 0, 2, &[None; 3]).unwrap();
            let out = vertex.current(model, &[current(0), current(1)]);
            tree = Some(dot(components(&out), eps[2]) * f64::from(vertex.sign));
        }
    }
    let bound = case.counterterms.bind(model, inputs()).unwrap();
    let mut rational: BTreeMap<bool, Laurent> = BTreeMap::new();
    let mut ultraviolet = Laurent::ZERO;
    for (diagram, strengths) in case.counterterms.diagrams().iter().zip(&bound.strengths) {
        let Place::Loop(attachment) = &diagram.place else {
            panic!("loop_sm has no UVtree vertex");
        };
        let carrier = &case.loops[attachment.diagram];
        let trees: Vec<_> = carrier.cycle().iter().flat_map(|v| &v.trees).collect();
        let slots: Option<Vec<usize>> = attachment
            .roots
            .iter()
            .map(|&r| which_gluon(&trees.iter().find(|t| t.root == r).unwrap().legs))
            .collect();
        let Some(slots) = slots.filter(|s| s.len() == 3) else {
            continue;
        };
        let currents: Vec<_> = slots.iter().map(|&i| current(i)).collect();
        // `f` of the colours in the slots, with `f^{123} = 1`.
        let f = match slots[..] {
            [0, 1, 2] | [1, 2, 0] | [2, 0, 1] => 1.0,
            _ => -1.0,
        };
        let value = diagram.site.contract(strengths, 0, &currents) * f;
        if is_r2(diagram) {
            let quark = !attachment.species.as_ref().unwrap().contains(&21);
            let sum = rational.entry(quark).or_insert(Laurent::ZERO);
            *sum = *sum + value;
        } else {
            ultraviolet = ultraviolet + value;
        }
    }
    ThreeGluons {
        loops,
        rational,
        ultraviolet,
        tree: tree.unwrap(),
    }
}

/// The ultraviolet poles of the three-gluon vertex between arbitrary off-shell currents
/// cancel between the loops, the coupling's counterterm and half the wavefunction constant
/// of each gluon, `δZ` being minus the pole of the self-energy.
///
/// Every term is evaluated, none is a closed form: the self-energy with the same loops and
/// currents gives `δZ`. It fixes the size and sign of the counterterm vertex, and that it
/// enters with the factor 1 where the loop enters with `i/(16π²)`. Blind to finite parts.
#[test]
fn the_ultraviolet_poles_of_the_three_gluon_vertex_cancel() {
    let model = values();
    let mut rng = ChaCha8Rng::seed_from_u64(0x3961);
    let two = case("u u~ > d d~");
    let three = case("u u~ > g g");
    let k1 = LorentzVector::new(210.0, 30.0, -80.0, 45.0);
    let k2 = LorentzVector::new(-90.0, 60.0, 20.0, -115.0);
    let mut eps = || random_vector(&mut rng);
    let currents = [eps(), eps()];
    let [loops, _] = gluon_self_energy(&two, &model, k1, currents);
    // The kinetic term is `−i` times the transverse tensor.
    let kinetic = -Complex64::i() * transverse(k1, currents[0], currents[1]);
    let delta_z = -(loops.0 + loops.1).single_pole / kinetic;
    for _ in 0..3 {
        let sums = three_gluons(&three, &model, [k1, k2, -(k1 + k2)], [eps(), eps(), eps()]);
        let vertex = (sums.loops[&false] + sums.loops[&true]).single_pole;
        let counterterm = sums.ultraviolet.single_pole;
        let legs = sums.tree * delta_z * 1.5;
        let size = counterterm.norm();
        assert!(size > 0.1 * unit(&model) * sums.tree.norm());
        let left = vertex + counterterm + legs;
        assert!(left.norm() < 1e-10 * size, "{left} of {size}");
    }
}

/// The quark loops of the three-gluon vertex with their rational term obey the Ward
/// identity: contracted with one gluon's momentum, the vertex is the difference of the
/// quark loops' self-energies of the other two, as the tree vertex is the difference of
/// their kinetic terms.
///
/// Compares finite parts, so it fixes the size and sign of the quarks' three-gluon rational
/// term against the two-point one and the loops. Blind to the gluons' rational terms, whose
/// identity holds only with ghosts on the other legs.
#[test]
fn the_quark_loops_obey_the_ward_identity_with_their_rational_terms() {
    let model = values();
    let mut rng = ChaCha8Rng::seed_from_u64(0x3a2d);
    let two = case("u u~ > d d~");
    let three = case("u u~ > g g");
    let k1 = LorentzVector::new(210.0, 30.0, -80.0, 45.0);
    let k2 = LorentzVector::new(-90.0, 60.0, 20.0, -115.0);
    let k3 = -(k1 + k2);
    let (e2, e3) = (random_vector(&mut rng), random_vector(&mut rng));
    let sums = three_gluons(&three, &model, [k1, k2, k3], [complex(k1), e2, e3]);
    let kinetic = |k| -Complex64::i() * transverse(k, e2, e3);
    let factor = sums.tree / (kinetic(k3) - kinetic(k2));
    let g = strong_coupling_squared(&model).sqrt();
    assert!((factor.norm() - g).abs() < 1e-11 * g, "{factor}");
    let self_energy = |k| {
        let [loops, rational] = gluon_self_energy(&two, &model, k, [e2, e3]);
        loops.1 + rational.1
    };
    let expected = (self_energy(k3) - self_energy(k2)) * factor;
    let vertex = sums.loops[&true] + sums.rational[&true];
    let size = expected.finite.norm();
    assert!((vertex.finite - expected.finite).norm() < 1e-10 * size);
    assert!((vertex.single_pole - expected.single_pole).norm() < 1e-10 * size);
    assert!(sums.rational[&true].finite.norm() > 1e-3 * size);
}

// ── The attachments ─────────────────────────────────────────────────────────────

/// Two like gluons exchanged between the slots of the three-gluon rational vertex change
/// the sign of its colour and of its Lorentz structure, and the diagram not at all.
///
/// The amplitude is therefore the same only if both read one list of slots. Blind to a
/// permutation applied to both alike, which is a symmetry.
#[test]
fn exchanging_like_gluons_flips_colour_and_structure_together() {
    let model = values();
    let mut rng = ChaCha8Rng::seed_from_u64(0x1e90);
    let case = case("u u~ > g g");
    let sites = SiteModel::new(&LOOP_SM);
    let vertex = LOOP_SM.vertices.get_index_of("V_R23G").unwrap();
    let momenta = point(&case.born.diagrams[0].legs, &model, &mut rng);
    let values = LOOP_SM.evaluate(&model, inputs()).unwrap();
    let mut compared = 0;
    for diagram in case.counterterms.diagrams() {
        let Place::Loop(attachment) = &diagram.place else {
            panic!("loop_sm has no UVtree vertex");
        };
        if diagram.vertex != "V_R23G" {
            continue;
        }
        let mut swapped = attachment.clone();
        swapped.roots.swap(1, 2);
        let carrier = &case.loops[swapped.diagram];
        let id = sites.id(&LOOP_SM, vertex, &swapped.terms[0]);
        let tree = in_place_of_the_loop(&sites, carrier, id, &swapped);
        let mut colour = BornColor::from(&case.basis);
        let projection = colour.counterterm(&LOOP_SM, carrier, &swapped).unwrap();
        let terms = swapped.terms.clone();
        let place = Place::Loop(swapped);
        let other =
            CountertermDiagram::new(&sites, &LOOP_SM, vertex, &terms, tree, projection, place)
                .unwrap();
        for helicities in [[1, -1, 1, 1], [1, -1, -1, -1], [-1, 1, 1, 1]] {
            let k = |d: &CountertermDiagram| {
                let strengths = d.site.strengths(&values);
                d.evaluate(&model, &strengths, &momenta, &helicities, &|_| {})[0].finite
            };
            let (a, b) = (k(diagram), k(&other));
            assert!(
                a.norm() > 0.0 && (a + b).norm() < 1e-12 * a.norm(),
                "{a} {b}"
            );
            for (x, y) in diagram
                .projection
                .flows(0)
                .iter()
                .zip(other.projection.flows(0))
            {
                assert_eq!(*x, -y);
            }
            compared += 1;
        }
    }
    assert!(compared >= 6, "{compared}");
}

/// Every counterterm MadLoop attaches in the nine processes of its banked list is
/// evaluated: the same couplings the same number of times on the same external legs, each a
/// finite number that is not zero for every helicity assignment.
///
/// Catches a vertex dropped or refused between the attachment and the amplitude, and a
/// multiplicity lost there. Blind to the value, which the other tests have.
#[test]
fn every_banked_counterterm_is_evaluated() {
    #[derive(serde::Deserialize)]
    struct Row {
        trees: Vec<Vec<usize>>,
        r#type: String,
        couplings: BTreeMap<String, u32>,
    }
    #[derive(serde::Deserialize)]
    struct Banked {
        process: String,
        counterterms: Vec<Row>,
    }
    #[derive(serde::Deserialize)]
    struct Table {
        processes: Vec<Banked>,
    }
    let table: Table = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/madgraph/loop_counterterms.json"
    )))
    .unwrap();
    let names: Vec<&str> = table.processes.iter().map(|b| b.process.as_str()).collect();
    assert_eq!(names, PROCESSES);
    let model = values();
    let mut rng = ChaCha8Rng::seed_from_u64(0x0a77);
    for banked in &table.processes {
        let mut expected: BTreeMap<(Vec<Vec<usize>>, &str, &str), u32> = BTreeMap::new();
        for row in &banked.counterterms {
            for (coupling, n) in &row.couplings {
                *expected
                    .entry((row.trees.clone(), &row.r#type, coupling))
                    .or_default() += n;
            }
        }
        let case = case(&banked.process);
        let bound = case.counterterms.bind(&model, inputs()).unwrap();
        let mut found: BTreeMap<(Vec<Vec<usize>>, &str, &str), u32> = BTreeMap::new();
        for diagram in case.counterterms.diagrams() {
            let Place::Loop(attachment) = &diagram.place else {
                panic!("loop_sm has no UVtree vertex");
            };
            let carrier = &case.loops[attachment.diagram];
            let mut trees: Vec<Vec<usize>> = carrier
                .cycle()
                .iter()
                .flat_map(|v| &v.trees)
                .map(|t| t.legs.iter().map(|l| l.0 + 1).collect())
                .collect();
            trees.sort();
            let kind = if is_r2(diagram) { "R2" } else { "UVloop" };
            // MadGraph merges the Lorentz structures of one coupling.
            for (coupling, multiplicity) in diagram.site.couplings() {
                let name = LOOP_SM.coupling(coupling).0;
                *found.entry((trees.clone(), kind, name)).or_default() += multiplicity;
            }
        }
        assert_eq!(found, expected, "{}", banked.process);

        let legs = &case.born.diagrams[0].legs;
        let momenta = point(legs, &model, &mut rng);
        let mut largest = vec![0.0f64; case.counterterms.diagrams().len()];
        for bits in 0..1 << legs.len() {
            let helicities: Vec<i32> = (0..legs.len()).map(|i| 1 - 2 * (bits >> i & 1)).collect();
            let amplitudes = bound.evaluate(&momenta, &helicities, &|_| {});
            for (largest, chains) in largest.iter_mut().zip(amplitudes) {
                for k in chains {
                    for part in [k.double_pole, k.single_pole, k.finite] {
                        assert!(part.is_finite());
                        *largest = worst_of([*largest, part.norm()]);
                    }
                }
            }
        }
        for (diagram, largest) in case.counterterms.diagrams().iter().zip(largest) {
            assert!(largest > 1e-12, "{}: {}", banked.process, diagram.vertex);
        }
    }
}

/// A charged quark vertex is matched by its particles read incoming and carries the
/// coupling of its Hermitian conjugate, as a tree's does. In `u d~ > e+ ve` the matched one
/// is `d~ u W-` and the coupling is that of `u~ d W+`: with another value there the
/// amplitude moves in proportion, and with another value on the matched one it does not.
///
/// The two couplings are equal at the model's real CKM elements, so no comparison with the
/// Born tells them apart. Blind to a conjugate matched wrongly among several structures.
#[test]
fn a_charged_vertex_carries_its_conjugates_coupling() {
    let model = values();
    let process = "u d~ > e+ ve";
    let amplitude = |loops: &LoopModel| {
        let case = case_with(process, loops);
        let [diagram] = case.counterterms.diagrams() else {
            panic!("one rational vertex");
        };
        assert_eq!(diagram.vertex, "V_R2dxuW");
        let legs = &case.born.diagrams[0].legs;
        let mut rng = ChaCha8Rng::seed_from_u64(0xc4a6);
        let momenta = point(legs, &model, &mut rng);
        let bound = case.counterterms.bind(&model, inputs()).unwrap();
        bound.evaluate(&momenta, &[-1, 1, 1, -1], &|_| {})[0][0].finite
    };
    let own = LOOP_SM.vertices["V_R2uxdW"].couplings[&(0, 0, 0)][0];
    let other = LOOP_SM.vertices["V_R2uuA"].couplings[&(0, 0, 0)][0];
    let evaluated = LOOP_SM.evaluate(&model, inputs()).unwrap();
    let ratio = evaluated.coupling(other).finite / evaluated.coupling(own).finite;
    assert!((ratio - 1.0).norm() > 0.1);
    let with_other = |vertex: &str| {
        amplitude(&altered(vertex, |v| {
            v.couplings.insert((0, 0, 0), vec![other]);
        }))
    };
    let expected = amplitude(&LOOP_SM);
    assert!(expected.norm() > 0.0);
    let close = |a: Complex64, b: Complex64| (a - b).norm() < 1e-12 * b.norm();
    assert!(close(with_other("V_R2dxuW"), expected));
    assert!(close(with_other("V_R2uxdW"), expected * ratio));
}

// ── Refusals ────────────────────────────────────────────────────────────────────

/// The scheme the rational terms are not written for, and Lorentz structures without a
/// kernel or a pinned reading, are refused by name.
#[test]
fn other_schemes_and_structures_are_refused() {
    use crate::ufo::lorentz::{LorentzOp, LorentzTerm};
    let model = values();
    let case = case("e+ e- > u u~");
    let scheme = RegularisationScheme::FourDimensionalHelicity;
    let refused = case
        .counterterms
        .bind(&model, LoopInputs { mu_r: MU_R, scheme });
    assert!(matches!(
        refused.err(),
        Some(CountertermError::Scheme(s)) if s == scheme
    ));

    // The rational quark–photon vertex with another structure in the place of `γ^μ`.
    let with_structure = |ops: Vec<LorentzOp>| {
        let mut sites = SiteModel::new(&LOOP_SM);
        let (vertex, _, definition) = LOOP_SM.vertices.get_full("V_R2uuA").unwrap();
        let term = definition.terms(&light()).next().unwrap();
        let id = sites.id(&LOOP_SM, vertex, &term);
        let lorentz = sites.ufo.vertex_def(id).lorentz[0];
        let name = sites.ufo.lorentz_struct(lorentz).python_name.clone();
        sites.ufo.lorentz.get_mut(&name).unwrap().expr = vec![LorentzTerm { coeff: 1.0, ops }];
        let ends = [Adjoint::Bra, Adjoint::Ket].map(|adjoint| {
            Some(LegAdjoint {
                adjoint,
                crossed: false,
            })
        });
        let ends = [ends[0], ends[1], None];
        Site::new(&sites, &LOOP_SM, vertex, &[term], &ends).err()
    };
    let gamma = LorentzOp::Gamma { mu: 2, i: 1, j: 0 };
    assert!(with_structure(vec![gamma]).is_none());
    let momentum = LorentzOp::P { mu: 2, leg: 0 };
    let identity = LorentzOp::Identity { i: 1, j: 0 };
    let sigma = LorentzOp::Sigma {
        mu: 2,
        nu: -1,
        i: 1,
        j: 0,
    };
    let contracted = LorentzOp::P { mu: -1, leg: 2 };
    for ops in [vec![momentum, identity], vec![sigma, contracted]] {
        let error = with_structure(ops);
        assert!(
            matches!(&error, Some(CountertermError::UnsupportedStructure { vertex, .. })
                if vertex == "V_R2uuA"),
            "{error:?}"
        );
    }
}

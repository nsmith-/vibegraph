//! Four oracles, none of which is the walk itself: the tree evaluator's amplitude of the
//! diagram with the loop cut open, the direct evaluation of the walk at numerical loop
//! momenta, the ultraviolet poles gauge invariance fixes, and the closed form of the
//! quark form factor.

use std::collections::BTreeMap;

use num_complex::Complex64;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::walk::{components, entering, propagator_operator, scale_of};
use super::*;
use crate::diagrams::diagram::{Diagram, Leg, LegIdx, OnShell, PropIdx, Vertex};
use crate::helas::eval::vertex_layer::{compile_single_diagram, eval_single_diagram};
use crate::helas::repr::numbers::{Charge, SpinorHelicity};
use crate::helas::wavefn::{InDiracWf, OutDiracWf, VectorWf};
use crate::nlo::dipole::kernels::{C_A, C_F, T_R};
use crate::oneloop::diagrams::{enumerate_loops, LoopContent};
use crate::oneloop::laurent::Laurent;
use crate::oneloop::scalar::ClosedForm;
use crate::oneloop::tensor::contraction::{contract, Numerator};
use crate::oneloop::tensor::reduction::reduce;
use crate::oneloop::testing::{trees, worst_of, PROCESSES};
use crate::oneloop::ScalarIntegrals;
use crate::phasespace::rambo_massive;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::vertices::VertexId;

mod sum;

fn model() -> EvaluatedModel {
    EvaluatedModel::from_model(sm_model(SMRestrict::Default))
}

pub(in crate::oneloop) fn loops(process: &str, model: &EvaluatedModel) -> Vec<LoopDiagram> {
    let born = trees(process, model.model());
    enumerate_loops(&born, model, &LoopContent::massless_coloured(model))
        .unwrap()
        .diagrams
}

/// The Standard Model with a massive bottom and top, neither of which decays: the loop's
/// propagators have no width, and the trees compared with them must not.
fn stable_heavy_quarks() -> EvaluatedModel {
    let mut model = model();
    for width in ["WT", "WH", "WZ", "WW"] {
        assert!(model
            .param_values
            .insert(width.into(), Complex64::ZERO)
            .is_some());
    }
    model
}

/// The loops of `process` with a massive line, all of them closed.
fn massive_loops(process: &str, model: &EvaluatedModel) -> Vec<LoopDiagram> {
    let ufo = model.model();
    let born = trees(process, ufo);
    let all = enumerate_loops(&born, model, &LoopContent::every_coloured(ufo)).unwrap();
    let massive = |d: &LoopDiagram| d.loop_props().iter().any(|p| model.mass(p.particle) != 0.0);
    let massive: Vec<_> = all.diagrams.into_iter().filter(massive).collect();
    assert!(massive
        .iter()
        .all(|d| d.closed_line() == Some(ClosedLine::Fermion)));
    massive
}

/// Processes whose massive loops have every kind of current attached: gluons, a photon or a
/// `Z`, a Higgs boson, which flips the chirality, and a `W`, where the mass changes.
const WITH_MASSIVE_LOOPS: [&str; 6] = [
    "u u~ > d d~",
    "u u~ > z g",
    "u u~ > g g",
    "g g > g g",
    "u u~ > z h g",
    "u u~ > w+ w- g",
];

/// The loop's lines, the closed kind first, as the census names them.
pub(in crate::oneloop) fn content(
    diagram: &LoopDiagram,
    model: &UFOModel,
) -> (&'static str, usize) {
    let quarks = diagram
        .loop_props()
        .iter()
        .filter(|p| model.particle(p.particle).spin == 2)
        .count();
    let kind = match diagram.closed_line() {
        Some(ClosedLine::Fermion) => "quark",
        Some(ClosedLine::Ghost) => "ghost",
        None if quarks == 0 => "gluon",
        None => "mixed",
    };
    (kind, diagram.n_loop())
}

/// A phase-space point of `legs`, away from every collinear and soft limit.
pub(in crate::oneloop) fn point(
    legs: &[Leg],
    model: &EvaluatedModel,
    rng: &mut ChaCha8Rng,
) -> Vec<LorentzVector<f64>> {
    let masses: Vec<f64> = legs[2..].iter().map(|l| model.mass(l.particle)).collect();
    let e = f64::max(250.0, 0.75 * masses.iter().sum::<f64>());
    let (s, c) = (0.6, 0.8);
    let mut momenta = vec![
        LorentzVector::new(e, e * s, 0.0, e * c),
        LorentzVector::new(e, -e * s, 0.0, -e * c),
    ];
    momenta.extend(rambo_massive(2.0 * e, &masses, rng));
    momenta
}

/// Every helicity assignment of `legs`, in a random order.
fn shuffled_helicities(
    legs: &[Leg],
    model: &EvaluatedModel,
    rng: &mut ChaCha8Rng,
) -> Vec<Vec<i32>> {
    let mut all = vec![Vec::new()];
    for leg in legs {
        let values: &[i32] = if leg.spin == 3 && model.mass(leg.particle) != 0.0 {
            &[-1, 0, 1]
        } else {
            &[-1, 1]
        };
        all = all
            .iter()
            .flat_map(|h: &Vec<i32>| values.iter().map(|&v| [h.as_slice(), &[v]].concat()))
            .collect();
    }
    all.shuffle(rng);
    all
}

// ── The loop cut open, against the tree evaluator ───────────────────────────────

/// `diagram` with `D_cut` cut: the end entering `V_cut` becomes the final-state leg
/// `n_ext`, the end leaving the vertex before it the final-state leg `n_ext + 1`.
/// Vertices keep their numbers, so one chain of colour structures serves both.
fn opened(diagram: &LoopDiagram, cut: usize, model: &UFOModel) -> Diagram {
    let n = diagram.n_loop();
    let n_ext = diagram.legs().len();
    let before = (cut + n - 1) % n;
    let renumber = |p: usize| if p > cut { p - 1 } else { p };
    let vertices: Vec<Vertex> = diagram
        .vertices()
        .iter()
        .enumerate()
        .map(|(v, vertex)| {
            let mut vertex = vertex.clone();
            for (slot, ray) in vertex.rays.iter_mut().enumerate() {
                match *ray {
                    Ray::Prop { prop, .. } if prop.0 == cut => {
                        let entering = v == cut && slot == diagram.cycle()[v].slot_in.0;
                        assert!(entering || v == before);
                        *ray = Ray::Leg(LegIdx(n_ext + usize::from(!entering)));
                    }
                    Ray::Prop { prop, end } => {
                        *ray = Ray::Prop {
                            prop: PropIdx(renumber(prop.0)),
                            end,
                        }
                    }
                    Ray::Leg(_) => {}
                }
            }
            vertex
        })
        .collect();
    let new_leg = |v: usize, slot: usize, leg_idx: usize| {
        let interaction = model.vertex_def(diagram.vertices()[v].interaction);
        let particle = interaction.particles[slot];
        Leg {
            particle,
            charge: if model.particle(particle).pdg_code < 0 {
                Charge::Antiparticle
            } else {
                Charge::Particle
            },
            spin: model.particle(particle).spin,
            leg_idx: LegIdx(leg_idx),
            incoming: false,
        }
    };
    let mut legs = diagram.legs().to_vec();
    legs.push(new_leg(cut, diagram.cycle()[cut].slot_in.0, n_ext));
    legs.push(new_leg(
        before,
        diagram.cycle()[before].slot_out.0,
        n_ext + 1,
    ));
    let mut props = diagram.props().to_vec();
    props.remove(cut);
    let mut tree = Diagram {
        legs,
        props,
        vertices,
        sign: 1,
        symmetry_factor: 1,
        n_in: diagram.n_in(),
        provenance: Default::default(),
    };
    for p in 0..tree.props.len() {
        tree.props[p].momentum = tree.tree_momentum(PropIdx(p));
        tree.props[p].onshell = OnShell::Free;
    }
    tree.sign = tree.fermion_pairing_sign(model) * tree.fermion_line_sign(model);
    tree
}

/// A tree diagram up to its numbering and to the order of identical particles in the
/// slots of a vertex: its vertices' interactions, and per propagator the legs on the side
/// away from leg 0 with the particle flowing to them.
fn signature(tree: &Diagram, model: &UFOModel) -> (Vec<String>, Vec<(Vec<bool>, String)>) {
    let mut vertices: Vec<String> = tree
        .vertices
        .iter()
        .map(|v| v.interaction_name(model).to_owned())
        .collect();
    vertices.sort_unstable();
    let mut lines: Vec<(Vec<bool>, String)> = (0..tree.props.len())
        .map(|p| {
            let start = tree.legs_on_start_side(PropIdx(p));
            let particle = model.particle(tree.props[p].particle);
            if start[0] {
                (start.iter().map(|s| !s).collect(), particle.name.clone())
            } else {
                (start, particle.antiname.clone())
            }
        })
        .collect();
    lines.sort_unstable();
    (vertices, lines)
}

/// The process line of the tree diagrams a cut loop is one of.
fn process_of(tree: &Diagram, model: &UFOModel) -> String {
    let names = |incoming: bool| -> Vec<String> {
        let side = tree.legs.iter().filter(|l| l.incoming == incoming);
        side.map(|leg| {
            let particle = model.particle(leg.particle);
            if incoming {
                particle.name.clone()
            } else {
                particle.antiname.clone()
            }
        })
        .collect()
    };
    format!("{} > {}", names(true).join(" "), names(false).join(" "))
}

/// A wavefunction of the cut line: a final-state leg of momentum `k` and helicity `h`,
/// standing where the walk begins or, for the other end, contracted with where it ends.
fn cut_wavefunction(line: Line, at_start: bool, k: LorentzVector<f64>, h: i32) -> [Complex64; 4] {
    let mass = line.mass();
    let helicity = if h > 0 {
        SpinorHelicity::Up
    } else {
        SpinorHelicity::Down
    };
    components(&match line {
        Line::Gluon => WaveformSlot::Vector(VectorWf::vxxxxx(k, 0.0, h, 1)),
        Line::Quark { adjoint, .. } if (adjoint == Adjoint::Ket) == at_start => {
            WaveformSlot::FermionIn(InDiracWf::from_momentum(
                k,
                mass,
                helicity,
                Charge::Antiparticle,
            ))
        }
        Line::Quark { .. } => WaveformSlot::FermionOut(OutDiracWf::from_momentum(
            k,
            mass,
            helicity,
            Charge::Particle,
        )),
        Line::Ghost => unreachable!("a ghost has no external wavefunction"),
    })
}

/// The walk from one end of `D_cut` to the other between two external wavefunctions,
/// with the propagators between them, is the tree evaluator's amplitude of the cut
/// diagram: per diagram, cut, colour chain and helicity assignment, as a complex number
/// with its sign, for every gluon and quark line of every loop in the census. The cut
/// diagram is one the tree enumeration produces, with the sign it gives it.
///
/// The relative sign is derived, not fitted. With `k_1` leaving at the start of the walk
/// the line enters `V_cut` with `−k_1`. The numerator of `D_cut` is `−i g_{μν}` for a
/// gluon, which is `i Σ ε ε*` up to gauge terms, and `i (q̸ + m)` for a quark, with `q` the
/// momentum along the line: `−k_1` for a line walked as a ket and `+k_1` for one walked
/// as a bra, so `q̸ + m` is `−Σ v v̄` and `+Σ u ū`. The integrand's residue at the cut is `i` times the
/// sum over states of the tree amplitude, whatever runs in the loop, so the walk between
/// wavefunctions is `−1` times the tree for a ket and `+1` for a bra or a gluon. The
/// loop's own signs, `closed_line_sign`, the pairing parity and the sign of an open
/// line, are all inside the comparison: getting one wrong for one class of diagram
/// breaks the rule for that class.
///
/// Blind to: ghosts, which have no external wavefunction; the numerator of `D_cut`
/// itself, the trace and the symmetry factor, which the cut removes; a phase common to
/// every tree diagram of a process, which it shares with the evaluator by construction.
#[test]
fn the_opened_loop_is_the_tree_evaluators_amplitude() {
    let model = model();
    let covered = compare_opened_loops(&model, &PROCESSES, loops);
    for n in 2..=4 {
        for (kind, tag) in [
            ("gluon", "gluon"),
            ("quark", "ket"),
            ("mixed", "gluon"),
            ("mixed", "ket"),
            ("mixed", "bra"),
        ] {
            assert!(
                covered.contains_key(&(kind, n, tag)),
                "no {tag} cut of a {kind} loop of {n} propagators"
            );
        }
    }
}

/// The same for the closed loops of the bottom and the top, with a massive line cut: the
/// mass terms of the propagators, in a loop with a mass that changes at a `W` too.
///
/// Blind, as for massless lines, to the numerator of `D_cut`, whose mass term another cut of
/// the same loop has in it, and to the trace.
#[test]
fn the_opened_massive_loop_is_the_tree_evaluators_amplitude() {
    let model = stable_heavy_quarks();
    let covered = compare_opened_loops(&model, &WITH_MASSIVE_LOOPS, massive_loops);
    let counted: Vec<_> = covered.keys().copied().collect();
    assert_eq!(counted, [2, 3, 4].map(|n| ("quark", n, "ket")));
}

/// Compare every cut of the loops `of` gives for `processes`; how many were compared, by the
/// loop's kind, its propagators and the line cut.
fn compare_opened_loops(
    model: &EvaluatedModel,
    processes: &[&str],
    of: fn(&str, &EvaluatedModel) -> Vec<LoopDiagram>,
) -> BTreeMap<(&'static str, usize, &'static str), usize> {
    let ufo = model.model().as_ref();
    let mut rng = ChaCha8Rng::seed_from_u64(0x0be4);
    let mut covered: BTreeMap<(&str, usize, &str), usize> = BTreeMap::new();
    let mut worst = 0.0f64;
    for &process in processes {
        let mut enumerated: BTreeMap<String, BTreeMap<_, i8>> = BTreeMap::new();
        for (d, diagram) in of(process, model).iter().enumerate() {
            let walk = LoopWalk::compile(diagram, model).unwrap();
            let (kind, n) = content(diagram, ufo);
            for cut in 0..n {
                let line = walk.lines[cut];
                if line == Line::Ghost {
                    continue;
                }
                let tree = opened(diagram, cut, ufo);
                let name = process_of(&tree, ufo);
                let known = enumerated.entry(name.clone()).or_insert_with(|| {
                    let set = trees(&name, ufo);
                    let n = set.diagrams.len();
                    let known: BTreeMap<_, i8> = set
                        .diagrams
                        .iter()
                        .map(|d| (signature(d, ufo), d.sign))
                        .collect();
                    assert_eq!(known.len(), n, "{name}: signatures tell diagrams apart");
                    known
                });
                assert_eq!(
                    known.get(&signature(&tree, ufo)),
                    Some(&tree.sign),
                    "{process} diagram {d} cut at {cut} among the diagrams of {name}"
                );
                let (rule, tag) = match line {
                    Line::Quark {
                        adjoint: Adjoint::Ket,
                        ..
                    } => (-1.0, "ket"),
                    Line::Quark {
                        adjoint: Adjoint::Bra,
                        ..
                    } => (1.0, "bra"),
                    _ => (1.0, "gluon"),
                };
                // The sign of `D_cut`, which the tree does not have.
                let removed = if tag == "gluon" { 1.0 } else { -1.0 };
                let momenta = point(&tree.legs, model, &mut rng);
                let n_ext = diagram.legs().len();
                let compiled: Vec<_> = walk
                    .chains
                    .iter()
                    .map(|chain| compile_single_diagram(&tree, ufo, chain).unwrap())
                    .collect();
                let mut largest = 0.0f64;
                let mut difference = 0.0f64;
                let (mut compared, mut nonzero) = (0, 0);
                for helicities in shuffled_helicities(&tree.legs, model, &mut rng) {
                    if compared >= 12 && nonzero >= 3 {
                        break;
                    }
                    compared += 1;
                    let before = largest;
                    let external =
                        walk.external_wavefunctions(model, &momenta[..n_ext], &helicities[..n_ext]);
                    for (chain, tree) in walk.chains.iter().zip(&compiled) {
                        let attached = walk.attached_currents(model, &external, chain);
                        let mut offsets = vec![LorentzVector::new(0.0, 0.0, 0.0, 0.0); n];
                        offsets[cut] = -momenta[n_ext];
                        for j in 1..n {
                            let (from, to) = ((cut + j - 1) % n, (cut + j) % n);
                            offsets[to] = attached[from]
                                .iter()
                                .fold(offsets[from], |sum, a| sum + entering(a));
                        }
                        let operators = walk.operators(model, chain, &attached, &offsets);
                        let mut value =
                            cut_wavefunction(line, true, momenta[n_ext], helicities[n_ext]);
                        for j in 0..n {
                            let k = (cut + j) % n;
                            value = image(&operators[2 * k].constant, value);
                            if j + 1 < n {
                                let next = (k + 1) % n;
                                value = image(&operators[2 * k + 1].constant, value).map(|c| {
                                    let m2 = walk.lines[next].mass().powi(2);
                                    c / (offsets[next].m2() - m2)
                                });
                            }
                        }
                        let end = cut_wavefunction(
                            line,
                            false,
                            momenta[n_ext + 1],
                            helicities[n_ext + 1],
                        );
                        let metric = if line == Line::Gluon { -1.0 } else { 1.0 };
                        let closed = value[0] * end[0]
                            + (value[1] * end[1] + value[2] * end[2] + value[3] * end[3]) * metric;
                        let constant =
                            walk.constant(chain) * diagram.symmetry_factor() as f64 * removed;
                        let expected = eval_single_diagram(tree, &momenta, &helicities, model);
                        largest = worst_of([largest, expected.norm()]);
                        difference =
                            worst_of([difference, (closed * constant * rule - expected).norm()]);
                        nonzero += usize::from(expected.norm() > 1e-6 * before);
                    }
                }
                assert!(largest > 0.0, "{process} diagram {d} cut at {cut} vanishes");
                if difference > 1e-11 * largest {
                    println!("{process} {d} {kind}{n} cut {cut} {tag}: {difference:.2e} of {largest:.2e}");
                }
                worst = worst_of([worst, difference / largest]);
                *covered.entry((kind, n, tag)).or_default() += 1;
            }
        }
    }
    println!("{covered:?}\nworst {worst:.1e}");
    assert!(worst < 1e-11);
    covered
}

fn image(m: &affine::Matrix, value: [Complex64; 4]) -> [Complex64; 4] {
    std::array::from_fn(|out| (0..4).map(|i| m[out][i] * value[i]).sum())
}

// ── The polynomial, against the walk at numerical loop momenta ──────────────────

fn value_at(numerator: &Numerator, q: [Complex64; 4]) -> Complex64 {
    affine::monomials(numerator.rank())
        .iter()
        .map(|m| numerator.coefficient(m) * m.iter().map(|&mu| q[mu]).product::<Complex64>())
        .sum()
}

/// The trace of the product of `matrices`, by one basis value after another.
fn numerical_trace(line: Line, matrices: &[affine::Matrix]) -> Complex64 {
    (0..line.dimension())
        .map(|i| {
            let mut basis = [Complex64::ZERO; 4];
            basis[i] = Complex64::ONE;
            matrices.iter().fold(basis, |value, m| image(m, value))[i]
        })
        .sum()
}

/// `N(q)` as a polynomial is the walk done at `q` with numbers, at random real `q` of
/// the size of the external momenta, much smaller and much larger, and at random complex
/// `q`, for every loop content and propagator count of the census. At a real `q` the
/// kernels are evaluated with `q` in the momenta they read. At a complex `q` each step
/// is continued from three real evaluations, `f(Re q) + i (f(Im q) − f(0))`, before the
/// steps are multiplied.
///
/// Catches a step that is not affine, a sampled slope on the wrong component, a lost
/// monomial, and a rank that is too small. Blind to anything the two readings share: the
/// vertices themselves, which slot the loop enters by, and every constant factor.
#[test]
fn the_polynomial_is_the_walk_at_numerical_loop_momenta() {
    let model = model();
    let ufo = model.model().as_ref();
    let mut rng = ChaCha8Rng::seed_from_u64(0x9017);
    let mut covered: BTreeMap<(&str, usize, usize), usize> = BTreeMap::new();
    let mut worst = 0.0f64;
    let massive = massive_loops("u u~ > g g", &model);
    let cases = PROCESSES.iter().map(|&p| (p, loops(p, &model)));
    for (process, diagrams) in cases.chain([("u u~ > g g", massive)]) {
        for (d, diagram) in diagrams.iter().enumerate() {
            let walk = LoopWalk::compile(diagram, &model).unwrap();
            let momenta = point(diagram.legs(), &model, &mut rng);
            let offsets = walk.offsets(&momenta);
            // Most assignments vanish at a quark line's chirality; take one that does not.
            let external = shuffled_helicities(diagram.legs(), &model, &mut rng)
                .iter()
                .map(|h| walk.external_wavefunctions(&model, &momenta, h))
                .find(|external| {
                    walk.chains.iter().any(|chain| {
                        let attached = walk.attached_currents(&model, external, chain);
                        let numerator = walk.numerator(&model, chain, &attached, &offsets);
                        let monomials = affine::monomials(walk.rank());
                        monomials
                            .iter()
                            .any(|m| numerator.coefficient(m).norm() > 0.0)
                    })
                })
                .unwrap_or_else(|| panic!("{process} diagram {d} vanishes at every helicity"));
            let (kind, n) = content(diagram, ufo);
            assert!(walk.rank() <= n);
            *covered.entry((kind, n, walk.rank())).or_default() += 1;
            for chain in &walk.chains {
                let attached = walk.attached_currents(&model, &external, chain);
                let numerator = walk.numerator(&model, chain, &attached, &offsets);
                let steps_at = |q: [f64; 4]| -> Vec<affine::Matrix> {
                    let q = LorentzVector::new(q[0], q[1], q[2], q[3]);
                    let shifted: Vec<_> = offsets.iter().map(|&p| p + q).collect();
                    walk.operators(&model, chain, &attached, &shifted)
                        .iter()
                        .map(|o| o.constant)
                        .collect()
                };
                // A ghost's vertex is `ε·(q + p)`, and `ε·p` can vanish by a cancellation, which
                // leaves a small `q` no digits to compare at.
                let smallest = if kind == "ghost" { 10.0 } else { 1e-2 };
                for size in [smallest, 250.0, 1e5] {
                    let mut random = || -> [f64; 4] {
                        std::array::from_fn(|_| size * (2.0 * rng.random::<f64>() - 1.0))
                    };
                    let (re, im) = (random(), random());
                    let (at_re, at_im, at_0) = (steps_at(re), steps_at(im), steps_at([0.0; 4]));
                    let complex_steps: Vec<affine::Matrix> = (0..2 * n)
                        .map(|s| {
                            std::array::from_fn(|o| {
                                std::array::from_fn(|i| {
                                    at_re[s][o][i]
                                        + Complex64::i() * (at_im[s][o][i] - at_0[s][o][i])
                                })
                            })
                        })
                        .collect();
                    let constant = walk.constant(chain);
                    let largest = |steps: &[affine::Matrix]| -> f64 {
                        let norm = |m: &affine::Matrix| {
                            let entries = m.iter().flatten().map(|c| c.norm());
                            worst_of(entries)
                        };
                        steps.iter().map(norm).product::<f64>() * constant.abs()
                    };
                    for (q, steps) in [
                        (re.map(Complex64::from), &at_re),
                        (
                            std::array::from_fn(|mu| Complex64::new(re[mu], im[mu])),
                            &complex_steps,
                        ),
                    ] {
                        let direct = numerical_trace(walk.lines[0], steps) * constant;
                        let difference = (value_at(&numerator, q) - direct).norm();
                        let scale = largest(steps);
                        // One of a diagram's chains can vanish where another does not.
                        if scale == 0.0 {
                            assert_eq!(difference, 0.0);
                            continue;
                        }
                        let error = difference / scale;
                        assert!(
                            error < 1e-11,
                            "{process} diagram {d} chain {chain:?}: {error:.1e}"
                        );
                        worst = worst_of([worst, error]);
                    }
                }
            }
        }
    }
    println!("{covered:?}\nworst {worst:.1e}");
    let counts: BTreeMap<(&str, usize), usize> =
        covered
            .iter()
            .fold(BTreeMap::new(), |mut sum, (&(kind, n, _), &c)| {
                *sum.entry((kind, n)).or_default() += c;
                sum
            });
    for kind in ["ghost", "gluon", "mixed", "quark"] {
        for n in 2..=4 {
            assert!(
                counts.contains_key(&(kind, n)),
                "no {kind} loop of {n} propagators"
            );
        }
    }
}

// ── Ultraviolet poles with arbitrary off-shell currents attached ────────────────

pub(in crate::oneloop) const MASSLESS_FLAVOURS: f64 = 4.0;

type Generator = [[Complex64; 3]; 3];

/// `T^a = λ^a/2`, the Gell-Mann matrices.
fn generators() -> [Generator; 8] {
    let mut t = [[[Complex64::ZERO; 3]; 3]; 8];
    let half = Complex64::new(0.5, 0.0);
    let i_half = Complex64::new(0.0, 0.5);
    for (a, (i, j)) in [(0, (0, 1)), (3, (0, 2)), (5, (1, 2))] {
        t[a][i][j] = half;
        t[a][j][i] = half;
        t[a + 1][i][j] = -i_half;
        t[a + 1][j][i] = i_half;
    }
    t[2][0][0] = half;
    t[2][1][1] = -half;
    let e = half / 3f64.sqrt();
    (t[7][0][0], t[7][1][1], t[7][2][2]) = (e, e, e * -2.0);
    t
}

/// `f^{abc} = −2i Tr([T^a, T^b] T^c)`.
fn structure_constant(t: &[Generator; 8], [a, b, c]: [usize; 3]) -> f64 {
    let trace = |x: usize, y: usize, z: usize| -> Complex64 {
        let mut sum = Complex64::ZERO;
        for i in 0..3 {
            for j in 0..3 {
                for k in 0..3 {
                    sum += t[x][i][j] * t[y][j][k] * t[z][k][i];
                }
            }
        }
        sum
    };
    (Complex64::new(0.0, -2.0) * (trace(a, b, c) - trace(b, a, c))).re
}

/// The colour of a loop whose attached trees are gluons of colours `outer`, given per
/// loop vertex in slot order, with every vertex's structure read slot by slot. A `T` is
/// read with its two fundamental indices exchanged, as the tree code reads it: its slots
/// name what enters the vertex.
pub(in crate::oneloop) fn loop_colour(
    diagram: &LoopDiagram,
    chain: &[u8],
    outer: &[Vec<usize>],
    model: &UFOModel,
) -> Complex64 {
    use crate::ufo::color::ColorAtom;
    let t = generators();
    let f: Vec<f64> = (0..512)
        .map(|i| structure_constant(&t, [i / 64, i / 8 % 8, i % 8]))
        .collect();
    let dimension = |k: usize| {
        let particle = model.particle(diagram.loop_props()[k].particle);
        particle.color.unsigned_abs() as usize
    };
    let n = diagram.n_loop();
    let vertex = |k: usize, into: usize, out: usize| -> Complex64 {
        let v = &diagram.vertices()[k];
        let passage = &diagram.cycle()[k];
        let mut slots = vec![0; v.rays.len()];
        slots[passage.slot_in.0] = into;
        slots[passage.slot_out.0] = out;
        for (tree, &colour) in passage.trees.iter().zip(&outer[k]) {
            slots[tree.slot.0] = colour;
        }
        let expr = &model.vertex_def(v.interaction).color[chain[k] as usize];
        let summed = expr
            .atoms
            .iter()
            .any(|a| matches!(a, ColorAtom::F(a, b, c) if *a.min(b).min(c) < 0));
        (0..if summed { 8 } else { 1 })
            .map(|inner| {
                let at = |index: i32| {
                    if index > 0 {
                        slots[index as usize - 1]
                    } else {
                        assert_eq!(index, -1, "one summed index");
                        inner
                    }
                };
                expr.atoms
                    .iter()
                    .map(|atom| match atom {
                        ColorAtom::F(a, b, c) => {
                            Complex64::from(f[64 * at(*a) + 8 * at(*b) + at(*c)])
                        }
                        ColorAtom::T(a, i, j) if a.len() == 1 => t[at(a[0])][at(*j)][at(*i)],
                        other => panic!("{other} is not in a gluon, ghost or quark loop"),
                    })
                    .product::<Complex64>()
                    * expr.coeff as f64
            })
            .sum()
    };
    let mut total = Complex64::ZERO;
    for start in 0..dimension(0) {
        let mut row = vec![Complex64::ZERO; dimension(0)];
        row[start] = Complex64::ONE;
        for k in 0..n {
            row = (0..dimension((k + 1) % n))
                .map(|out| {
                    row.iter()
                        .enumerate()
                        .map(|(into, &c)| c * vertex(k, into, out))
                        .sum()
                })
                .collect();
        }
        total += row[start];
    }
    total
}

pub(in crate::oneloop) fn integrated(
    numerator: &Numerator,
    propagators: &Propagators,
    offsets: &[LorentzVector<f64>],
    integrals: &dyn ScalarIntegrals,
) -> Laurent {
    let coefficients = reduce(integrals, 1e-15, propagators, numerator.rank()).unwrap();
    contract(&coefficients, offsets, numerator).value
}

/// `Σ_chain colour · Σ_r N T` of the loop of `diagram` alone, with `attached` in place of
/// its trees' currents and gluon colours `outer`.
///
/// [`LoopWalk::constant`] holds the signs of the whole graph; those of the trees, of the
/// open lines' pairing and of their crossing belong to what has been replaced and are
/// divided out.
pub(in crate::oneloop) fn loop_alone(
    diagram: &LoopDiagram,
    model: &EvaluatedModel,
    attached: &[Vec<WaveformSlot<f64>>],
    colour: impl Fn(&[u8]) -> Complex64,
    integrals: &dyn ScalarIntegrals,
) -> Laurent {
    let ufo = model.model().as_ref();
    let walk = LoopWalk::compile(diagram, model).unwrap();
    let n = diagram.n_loop();
    let mut offsets = vec![LorentzVector::new(0.0, 0.0, 0.0, 0.0)];
    for currents in attached {
        let last = *offsets.last().unwrap();
        offsets.push(currents.iter().fold(last, |sum, a| sum + entering(a)));
    }
    let returned = offsets.pop().unwrap();
    assert!(
        complex(returned).iter().all(|c| c.norm() < 1e-9),
        "the currents' momenta sum to zero"
    );
    let p = |j: usize, k: usize| (offsets[j] - offsets[k]).m2();
    let propagators = match n {
        2 => Propagators::bubble(p(1, 0), [0.0; 2]),
        3 => Propagators::triangle([p(1, 0), p(2, 1), p(2, 0)], [0.0; 3]),
        n => panic!("no test attaches currents to a loop of {n}"),
    };
    let crossed = diagram
        .open_fermion_lines()
        .filter(|(ends, _)| ends.iter().all(|l| !diagram.legs()[l.0].incoming))
        .count();
    let flipped = diagram.props()[n..]
        .iter()
        .filter(|p| matches!(ufo.particle(p.particle).spin.abs(), 1 | 2))
        .count();
    let mut sum = Laurent::ZERO;
    for chain in &walk.chains {
        let trees: f64 = (n..diagram.vertices().len())
            .map(|v| f64::from(walk.vertices[v].at_colour(chain[v]).sign))
            .product::<f64>()
            * f64::from(diagram.fermion_pairing_sign())
            * if (crossed + flipped) % 2 == 0 {
                1.0
            } else {
                -1.0
            };
        let numerator = walk.numerator(model, chain, attached, &offsets);
        let value = integrated(&numerator, &propagators, &offsets[1..], integrals);
        sum = sum + value * (colour(chain) / trees);
    }
    sum
}

pub(in crate::oneloop) fn random_vector(rng: &mut ChaCha8Rng) -> [Complex64; 4] {
    std::array::from_fn(|_| Complex64::new(rng.random::<f64>() - 0.5, rng.random::<f64>() - 0.5))
}

/// A gluon current that brings `k` into the vertex it enters.
pub(in crate::oneloop) fn gluon_current(
    eps: [Complex64; 4],
    k: LorentzVector<f64>,
) -> WaveformSlot<f64> {
    Line::Gluon.wavefunction(eps, k)
}

pub(in crate::oneloop) fn dot(a: [Complex64; 4], b: [Complex64; 4]) -> Complex64 {
    a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3]
}

pub(in crate::oneloop) fn complex(p: LorentzVector<f64>) -> [Complex64; 4] {
    [p.e(), p.px(), p.py(), p.pz()].map(Complex64::from)
}

pub(in crate::oneloop) fn strong_coupling_squared(model: &EvaluatedModel) -> f64 {
    4.0 * std::f64::consts::PI * model.alpha_s().unwrap()
}

/// The gluon self-energy between two arbitrary off-shell currents, by loop content.
///
/// The ultraviolet pole is `i g²/(16π²ε) · c · (p² J₁·J₂ − p·J₁ p·J₂)` with `c = −4/3 T_R`
/// for each quark flavour and `5/3 C_A` for the gluon and the ghost loops together, each
/// of which is alone not transverse. This fixes the ghost loop's sign and size against
/// the gluon loop's, the factor `1/2` of the gluon loop, the `−1` of both closed lines and
/// the measure.
///
/// The finite part is not transverse with four-dimensional numerators. What is missing is
/// the self-energy's rational term, whose longitudinal part is
/// `i g²/(48π²) (C_A/2 + 2 T_R n_f) p² g_{μν}` (arXiv:0903.0356), so contracted with `p`
/// the finite part is minus that.
///
/// Blind to the sign of the ghost–gluon and three-gluon vertices, which enter twice, and
/// to anything only an open quark line has.
#[test]
fn the_gluon_self_energy_is_transverse_with_the_known_pole() {
    let model = model();
    let ufo = model.model().as_ref();
    let g2 = strong_coupling_squared(&model);
    let mut rng = ChaCha8Rng::seed_from_u64(0x5e1f);
    let bubbles: Vec<LoopDiagram> = loops("u u~ > d d~", &model)
        .into_iter()
        .filter(|d| d.n_loop() == 2 && content(d, ufo).0 != "mixed")
        .collect();
    assert_eq!(bubbles.len(), 6);
    let p = LorentzVector::new(210.0, 30.0, -80.0, 45.0);
    let s = p.m2();
    let integrals = ClosedForm::new(8100.0);
    let by_kind = |j1: [Complex64; 4], j2: [Complex64; 4]| {
        let mut sums: BTreeMap<&str, Laurent> = BTreeMap::new();
        for diagram in &bubbles {
            let attached = [vec![gluon_current(j1, p)], vec![gluon_current(j2, -p)]];
            let colour = |chain: &[u8]| loop_colour(diagram, chain, &[vec![2], vec![2]], ufo);
            let value = loop_alone(diagram, &model, &attached, colour, &integrals);
            let sum = sums.entry(content(diagram, ufo).0).or_insert(Laurent::ZERO);
            *sum = *sum + value;
        }
        (sums["gluon"], sums["ghost"], sums["quark"])
    };
    for _ in 0..5 {
        let (j1, j2) = (random_vector(&mut rng), random_vector(&mut rng));
        let (gluon, ghost, quark) = by_kind(j1, j2);
        let transverse = dot(j1, j2) * s - dot(complex(p), j1) * dot(complex(p), j2);
        let size = g2 * s;
        for (value, expected) in [
            (gluon + ghost, 5.0 / 3.0 * C_A),
            (quark, -4.0 / 3.0 * T_R * MASSLESS_FLAVOURS),
        ] {
            let error = (value.single_pole - transverse * g2 * expected).norm() / size;
            assert!(error < 1e-12, "{error:.1e}");
            assert!(value.double_pole.norm() < 1e-12 * size);
        }

        let (gluon, ghost, quark) = by_kind(complex(p), j2);
        let longitudinal = dot(complex(p), j2) * size;
        assert!(gluon.single_pole.norm() > 0.1 * longitudinal.norm());
        assert!(ghost.single_pole.norm() > 0.1 * longitudinal.norm());
        for (value, rational) in [
            (gluon + ghost, C_A / 2.0),
            (quark, 2.0 * T_R * MASSLESS_FLAVOURS),
        ] {
            assert!(value.single_pole.norm() < 1e-12 * longitudinal.norm());
            let sum = value.finite + longitudinal * rational / 3.0;
            assert!(sum.norm() < 1e-12 * longitudinal.norm(), "{sum}");
        }
    }
}

/// The ultraviolet pole of the three-gluon vertex with three arbitrary off-shell gluons,
/// summed over every one-loop diagram, is `−g²/(16π²ε) (2/3 C_A − 4/3 T_R n_f)` times the
/// tree vertex, and separately for the quark loops and the rest.
///
/// The ghost triangle has three ghost–gluon vertices, so this is what fixes their sign
/// against the three-gluon vertex's, which the self-energy cannot see, and with it that
/// the two directions of the ghost loop are both needed. It also fixes the sign the tree
/// code's colour reading gives a `T` against an `f`.
///
/// Blind to a factor common to every three-gluon, ghost and quark vertex.
#[test]
fn the_three_gluon_vertex_has_the_pole_of_its_renormalisation_constant() {
    let model = model();
    let ufo = model.model().as_ref();
    let g2 = strong_coupling_squared(&model);
    let mut rng = ChaCha8Rng::seed_from_u64(0x3961);
    // Three gluons enter the loop: the two external ones and the quark pair's.
    let vertices: Vec<LoopDiagram> = loops("u u~ > g g", &model)
        .into_iter()
        .filter(|d| {
            d.open_fermion_lines()
                .all(|(_, on)| on.len() == 1 && on[0].0 >= d.n_loop())
                && d.cycle().iter().map(|v| v.trees.len()).sum::<usize>() == 3
        })
        .collect();
    let mut kinds: BTreeMap<(&str, usize), usize> = BTreeMap::new();
    for d in &vertices {
        *kinds.entry(content(d, ufo)).or_default() += 1;
    }
    assert_eq!(
        kinds,
        BTreeMap::from([
            (("ghost", 3), 2),
            (("gluon", 2), 3),
            (("gluon", 3), 1),
            (("quark", 3), 8)
        ])
    );
    let k1 = LorentzVector::new(210.0, 30.0, -80.0, 45.0);
    let k2 = LorentzVector::new(-90.0, 60.0, 20.0, -115.0);
    let momenta = [k1, k2, -(k1 + k2)];
    let colours = [0, 1, 2];
    let integrals = ClosedForm::new(8100.0);
    for _ in 0..3 {
        let eps: [[Complex64; 4]; 3] = std::array::from_fn(|_| random_vector(&mut rng));
        // Which of the three a tree is, by the external legs it holds.
        let which = |legs: &[LegIdx]| match legs {
            [LegIdx(2)] => 0,
            [LegIdx(3)] => 1,
            [LegIdx(0), LegIdx(1)] => 2,
            other => panic!("tree of {other:?}"),
        };
        let mut sums: BTreeMap<bool, Laurent> = BTreeMap::new();
        for diagram in &vertices {
            let outer: Vec<Vec<usize>> = diagram
                .cycle()
                .iter()
                .map(|v| v.trees.iter().map(|t| which(&t.legs)).collect())
                .collect();
            let attached: Vec<Vec<_>> = outer
                .iter()
                .map(|v| {
                    v.iter()
                        .map(|&i| gluon_current(eps[i], momenta[i]))
                        .collect()
                })
                .collect();
            let colours: Vec<Vec<usize>> = outer
                .iter()
                .map(|v| v.iter().map(|&i| colours[i]).collect())
                .collect();
            let colour = |chain: &[u8]| loop_colour(diagram, chain, &colours, ufo);
            let loop_value = loop_alone(diagram, &model, &attached, colour, &integrals);
            let quark = content(diagram, ufo).0 == "quark";
            let sum = sums.entry(quark).or_insert(Laurent::ZERO);
            *sum = *sum + loop_value;
        }
        // The tree vertex of the same three gluons, `f^{123} = 1`.
        let triangle = vertices
            .iter()
            .find(|d| content(d, ufo) == ("gluon", 3))
            .unwrap();
        let vertex =
            RootedVertex::new(ufo, triangle.vertices()[0].interaction, 0, 0, 2, &[None; 3])
                .unwrap();
        let current = vertex.current(
            &model,
            &[
                gluon_current(eps[0], momenta[0]),
                gluon_current(eps[1], momenta[1]),
            ],
        );
        let tree = dot(components(&current), eps[2]) * f64::from(vertex.sign);
        for (quark, renormalisation) in [
            (false, 2.0 / 3.0 * C_A),
            (true, -4.0 / 3.0 * T_R * MASSLESS_FLAVOURS),
        ] {
            // `i/(16π²) Σ N T = −g²/(16π²) … tree`.
            let expected = Complex64::i() * tree * g2 * renormalisation;
            let pole = sums[&quark].single_pole;
            assert!((pole - expected).norm() < 1e-11 * expected.norm());
            assert!(sums[&quark].double_pole.norm() < 1e-11 * expected.norm());
        }
    }
}

/// The quark self-energy between two arbitrary off-shell spinors has the ultraviolet pole
/// `i g²/(16π²ε) C_F ψ̄ p̸ ψ`, with `p` along the fermion line, in each of the ways the
/// walk can meet the line.
///
/// Fixes the quark–gluon bubble's sign and size, and with them the sign of an open line
/// through a loop, against the propagator it corrects. Blind to a chirality mix-up, and
/// to the line's sign relative to a diagram in which it does not touch the loop.
#[test]
fn the_quark_self_energy_pole_is_a_multiple_of_the_kinetic_term() {
    let model = model();
    let g2 = strong_coupling_squared(&model);
    let mut rng = ChaCha8Rng::seed_from_u64(0x0f5e);
    let integrals = ClosedForm::new(8100.0);
    let k = LorentzVector::new(210.0, 30.0, -80.0, 45.0);
    let mut seen = 0;
    for process in ["e+ e- > u u~ g", "u u~ > g g", "u g > u g"] {
        for diagram in loops(process, &model) {
            if diagram.n_loop() != 2 || diagram.cycle().iter().any(|v| v.trees.len() != 1) {
                continue;
            }
            let walk = LoopWalk::compile(&diagram, &model).unwrap();
            let [Line::Gluon, Line::Quark { adjoint, mass }] = walk.lines[..] else {
                continue;
            };
            seen += 1;
            // The line enters the loop at `V_0` as `adjoint` and leaves it at `V_1`, whose
            // tree carries the other end.
            let other = match adjoint {
                Adjoint::Ket => Adjoint::Bra,
                Adjoint::Bra => Adjoint::Ket,
            };
            let (first, second) = (random_vector(&mut rng), random_vector(&mut rng));
            let attached = [
                vec![Line::Quark { adjoint, mass }.wavefunction(first, k)],
                vec![Line::Quark {
                    adjoint: other,
                    mass,
                }
                .wavefunction(second, -k)],
            ];
            let value = loop_alone(&diagram, &model, &attached, |_| C_F.into(), &integrals);
            // The kinetic term `ψ̄ p̸ ψ`; the operator's numerator carries a `−i`.
            let slashed = image(
                &propagator_operator(Line::Quark { adjoint, mass }, k, 1.0).constant,
                first,
            );
            let kinetic: Complex64 =
                (0..4).map(|i| slashed[i] * second[i]).sum::<Complex64>() * Complex64::i();
            let expected = kinetic * g2 * C_F;
            assert!((value.single_pole - expected).norm() < 1e-12 * expected.norm());
        }
    }
    assert!(seen >= 4, "{seen} quark self-energies");
}

// ── The quark form factor ───────────────────────────────────────────────────────

/// The vertex correction of `e+ e- > u u~`, integrated and divided by its own Born
/// diagram, has the double and single poles of the closed form the analytic provider
/// returns, per diagram and helicity as a complex number:
/// `αs/(4π) C_F (−2/ε² − (3 + 2 ln(μ²/−s))/ε)`.
///
/// This is the one check of the whole identity: the measure, the phase `i`, the
/// exactly vanishing invariants and the diagram's sign against its Born. The
/// self-energies on the massless legs, which the closed form contains, are scaleless.
/// The finite part lacks the rational term, which for this vertex is `−2 C_F` times the
/// Born (arXiv:0903.0356), and agrees once that is added.
///
/// Blind to closed loops and to the three-gluon vertex, which the process does not have.
#[test]
fn the_vertex_correction_has_the_form_factors_poles() {
    use crate::nlo::virtuals::{QuarkLineProvider, VirtualProvider};
    let model = model();
    let ufo = model.model().as_ref();
    let mut rng = ChaCha8Rng::seed_from_u64(0xf0f0);
    let born = trees("e+ e- > u u~", ufo);
    let corrections = loops("e+ e- > u u~", &model);
    assert_eq!((born.diagrams.len(), corrections.len()), (2, 2));
    let momenta = point(&born.diagrams[0].legs, &model, &mut rng);
    let mu2 = 8100.0;
    // The colour-summed Born does not change the ratio.
    let provided = QuarkLineProvider
        .amplitude(&born, &model)
        .unwrap()
        .interference(&momenta, 1.0, mu2);
    let alpha_s = model.alpha_s().unwrap();
    let boson = |props: &[crate::diagrams::diagram::Prop]| {
        let mut colourless = props.iter().map(|p| p.particle).filter(|&p| {
            let particle = ufo.particle(p);
            particle.spin == 3 && particle.color == 1
        });
        colourless.next().unwrap()
    };
    let mut compared = 0;
    for correction in &corrections {
        let walk = LoopWalk::compile(correction, &model).unwrap();
        let tree = born
            .diagrams
            .iter()
            .find(|d| boson(&d.props) == boson(correction.props()))
            .unwrap();
        let tree = compile_single_diagram(tree, ufo, &vec![0; tree.vertices.len()]).unwrap();
        for bits in 0..16 {
            let helicities: Vec<i32> = (0..4).map(|i| 1 - 2 * (bits >> i & 1)).collect();
            let b = eval_single_diagram(&tree, &momenta, &helicities, &model);
            if b.norm() < 1e-10 {
                continue;
            }
            compared += 1;
            let integrand = walk.evaluate(&model, &momenta, &helicities);
            let [only] = &integrand.numerators[..] else {
                panic!("one colour chain");
            };
            let integral = integrated(
                only,
                &integrand.propagators,
                &integrand.offsets,
                &ClosedForm::new(mu2),
            );
            let ratio = integral * (Complex64::new(0.0, LOOP_PREFACTOR) * C_F / b);
            let unit = alpha_s / (2.0 * std::f64::consts::PI);
            let close = |a: f64, b: f64| (a - b).abs() < 1e-11 * b.abs();
            assert!(close(
                2.0 * ratio.double_pole.re / unit,
                provided.double_pole
            ));
            assert!(close(
                2.0 * ratio.single_pole.re / unit,
                provided.single_pole
            ));
            assert!(close(
                2.0 * ratio.finite.re / unit - 2.0 * C_F,
                provided.finite
            ));
            assert!(ratio.double_pole.im.abs() < 1e-11 * unit);
            assert!(close(
                ratio.single_pole.im / unit,
                -C_F * std::f64::consts::PI
            ));
        }
    }
    assert_eq!(compared, 8, "two diagrams of four helicity configurations");
}

/// Every invariant is the square of the difference of the offsets, and one that belongs to
/// a single external leg is that leg's squared mass to the last bit: `0.0` for a massless
/// leg, which selects the infrared-divergent integrals.
#[test]
fn a_single_legs_invariant_is_its_mass_squared() {
    let model = model();
    let ufo = model.model().as_ref();
    let mz2 = model.mass(ufo.particle_id("Z").unwrap()).powi(2);
    let mut rng = ChaCha8Rng::seed_from_u64(0x1741);
    let (mut massless, mut massive, mut computed) = (0, 0, 0);
    for process in ["e+ e- > u u~", "u u~ > z g", "g g > g g"] {
        for diagram in loops(process, &model) {
            let walk = LoopWalk::compile(&diagram, &model).unwrap();
            let momenta = point(diagram.legs(), &model, &mut rng);
            let offsets = walk.offsets(&momenta);
            let energy2 = scale_of(momenta.iter().copied()).powi(2);
            for k in 1..offsets.len() {
                for j in 0..k {
                    let value = walk.invariant(j, k, &model, &momenta);
                    let square = (offsets[k] - offsets[j]).m2();
                    assert!((value - square).abs() < 1e-11 * energy2, "{value} {square}");
                    let entered: usize = diagram.cycle()[j..k]
                        .iter()
                        .flat_map(|v| &v.trees)
                        .map(|t| t.legs.len())
                        .sum();
                    if entered == 1 || entered + 1 == diagram.legs().len() {
                        assert!(value == 0.0 || value == mz2, "{value}");
                        massless += usize::from(value == 0.0);
                        massive += usize::from(value == mz2);
                    } else {
                        assert!(value.abs() > 1.0);
                        computed += 1;
                    }
                }
            }
        }
    }
    assert!(massless > 0 && massive > 0 && computed > 0);
}

// ── Refusals ────────────────────────────────────────────────────────────────────

/// A loop line the walk does not cover is refused by its name and with its reason: a top
/// quark on an open line, which is a quark of the right colour but massive, and a lepton or
/// an electroweak boson.
/// The enumeration never returns such a diagram, so the particle is put into one.
#[test]
fn other_loop_lines_are_refused() {
    let model = model();
    let ufo = model.model().as_ref();
    let diagram = loops("u u~ > d d~", &model)
        .into_iter()
        .find(|d| d.closed_line() == Some(ClosedLine::Fermion))
        .unwrap();
    assert!(LoopWalk::compile(&diagram, &model).is_ok());
    let open = loops("u u~ > e+ e-", &model)
        .into_iter()
        .find(|d| model.model().particle(d.loop_props()[0].particle).spin == 2)
        .unwrap();
    for (name, massive) in [("t", true), ("e-", false), ("a", false), ("W+", false)] {
        let particle = ufo.particle_id(name).unwrap();
        let of = if massive { &open } else { &diagram };
        let replaced = of.with_loop_particle(particle);
        let error = LoopWalk::compile(&replaced, &model).unwrap_err();
        match error {
            NumeratorError::MassiveLine { particle } => assert!(massive && particle == name),
            NumeratorError::UnsupportedLine { particle } => {
                assert!(!massive && particle == name)
            }
            other => panic!("{name}: {other}"),
        }
    }
}

/// A structure without a kernel here, a tensor bilinear, is refused with its vertex's
/// name, and a vertex with two momenta is counted as two powers of `q`, which the walk
/// refuses. Blind to whether the powers of a particular loop are added up correctly,
/// which the polynomial's own rank shows.
#[test]
fn other_structures_are_refused() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo/vibegraph_toy_UFO");
    let toy = UFOModel::load(&dir, None).unwrap();
    // The model reader splits a vertex by coupling order, as `name#k`.
    let parts = |name: &str| -> Vec<VertexId> {
        let named = |v: &crate::ufo::vertices::Vertex| v.name.split('#').next() == Some(name);
        (0..toy.vertices.len())
            .map(VertexId)
            .filter(|&id| named(toy.vertex_def(id)))
            .collect()
    };
    let bound = |adjoint| {
        Some(LegAdjoint {
            adjoint,
            crossed: false,
        })
    };
    let ends = [bound(Adjoint::Bra), bound(Adjoint::Ket), None];
    let refused = parts("V_qtqtvt").into_iter().filter(|&id| {
        match RootedVertex::new(&toy, id, 0, 0, 2, &ends) {
            Ok(_) => false,
            Err(NumeratorError::UnsupportedStructure { vertex, .. }) => {
                assert_eq!(vertex, toy.vertex_def(id).name);
                true
            }
            Err(other) => panic!("{other}"),
        }
    });
    assert_eq!(refused.count(), 1);
    let powers = parts("V_ststst").into_iter().map(|id| {
        let vertex = RootedVertex::new(&toy, id, 0, 0, 2, &[None; 3]).unwrap();
        vertex.momentum_power(&[0], true)
    });
    assert_eq!(powers.max(), Some(2));
}

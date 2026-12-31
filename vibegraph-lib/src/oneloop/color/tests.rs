//! The reference for every overlap is [`Tensor`], a numerical contraction with explicit
//! Gell-Mann matrices: it reads the same UFO colour strings, in the same crossed reading of
//! a generator's two ends, and shares nothing else with the symbolic algebra. Closed forms
//! of the simplest loops, with their signs, are the second reference, and the Born's own
//! colour matrix the third.

use std::sync::{Arc, LazyLock};

use num_complex::Complex64 as C64;

use super::*;
use crate::diagrams::diagram::{LegIdx, Vertex};
use crate::diagrams::DiagramSet;
use crate::helas::color::colorize_process;
use crate::helas::color::tensor::{ColorTensor, TensorKind};
use crate::oneloop::diagrams::{enumerate_loops, ClosedLine, LoopContent, LoopVertex};
use crate::oneloop::testing::{trees, worst_of, PROCESSES};
use crate::ufo::color::{parse_and_resolve, ColorAtom, ColorExpr};
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::EvaluatedModel;

#[cfg(feature = "extended-validation")]
pub(in crate::oneloop) mod counterterms;

type Q = Ratio<i64>;

fn sm() -> &'static Arc<UFOModel> {
    static SM: LazyLock<Arc<UFOModel>> = LazyLock::new(|| sm_model(SMRestrict::Default));
    &SM
}

struct Process {
    born: DiagramSet,
    basis: ColorBasis,
    loops: Vec<LoopDiagram>,
}

fn process(name: &str) -> Process {
    process_over(name, sm())
}

fn process_over(name: &str, ufo: &Arc<UFOModel>) -> Process {
    let born = trees(name, ufo);
    let model = EvaluatedModel::from_model(ufo.clone());
    let content = LoopContent::massless_coloured(&model);
    let loops = enumerate_loops(&born, &model, &content).unwrap().diagrams;
    let basis = colorize_process(ufo, &born.diagrams).unwrap();
    assert!(!loops.is_empty());
    Process { born, basis, loops }
}

fn r(n: i64, d: i64) -> Q {
    Ratio::new(n, d)
}

fn re(q: Q) -> Complex<Q> {
    Complex::new(q, Q::zero())
}

fn im(q: Q) -> Complex<Q> {
    Complex::new(Q::zero(), q)
}

fn approx(q: Q) -> f64 {
    *q.numer() as f64 / *q.denom() as f64
}

// ── The numerical contraction ───────────────────────────────────────────────────

type Matrix3 = [[C64; 3]; 3];

/// A colour tensor by its non-zero components. A negative label is summed over with its
/// other occurrence, a positive one is an external leg.
#[derive(Clone, Debug)]
struct Tensor {
    labels: Vec<i32>,
    entries: HashMap<Vec<u8>, C64>,
}

struct Su3 {
    t: Vec<Matrix3>,
}

impl Su3 {
    /// Half the Gell-Mann matrices.
    fn new() -> Self {
        let mut t = vec![[[C64::ZERO; 3]; 3]; 8];
        let half = C64::new(0.5, 0.0);
        for (a, i, j) in [(0, 0, 1), (3, 0, 2), (5, 1, 2)] {
            t[a][i][j] = half;
            t[a][j][i] = half;
            t[a + 1][i][j] = C64::new(0.0, -0.5);
            t[a + 1][j][i] = C64::new(0.0, 0.5);
        }
        t[2][0][0] = half;
        t[2][1][1] = -half;
        for (i, x) in [1.0, 1.0, -2.0].into_iter().enumerate() {
            t[7][i][i] = C64::new(x / 12f64.sqrt(), 0.0);
        }
        Su3 { t }
    }

    fn product(&self, adjoint: &[u8]) -> Matrix3 {
        let mut m: Matrix3 = Default::default();
        for (i, row) in m.iter_mut().enumerate() {
            row[i] = C64::ONE;
        }
        for &a in adjoint {
            let t = &self.t[usize::from(a)];
            m = std::array::from_fn(|i| {
                std::array::from_fn(|j| (0..3).map(|k| m[i][k] * t[k][j]).sum())
            });
        }
        m
    }

    fn trace(&self, adjoint: &[u8]) -> C64 {
        let m = self.product(adjoint);
        m[0][0] + m[1][1] + m[2][2]
    }

    fn tensor(labels: Vec<i32>, dims: &[u8], value: impl Fn(&[u8]) -> C64) -> Tensor {
        let mut at = vec![Vec::new()];
        for &dim in dims {
            at = at
                .iter()
                .flat_map(|head: &Vec<u8>| (0..dim).map(move |c| [head.as_slice(), &[c]].concat()))
                .collect();
        }
        let entries = at.into_iter().map(|c| (value(&c), c));
        let entries = entries.filter(|(v, _)| v.norm() > 1e-14);
        Tensor {
            labels,
            entries: entries.map(|(v, c)| (c, v)).collect(),
        }
    }

    /// `(t^{a1} … t^{an})_{ij}`, labelled `a1 … an, i, j`.
    fn chain(&self, adjoint: Vec<i32>, i: i32, j: i32) -> Tensor {
        let n = adjoint.len();
        let labels = [adjoint, vec![i, j]].concat();
        let dims = [vec![8; n], vec![3, 3]].concat();
        Su3::tensor(labels, &dims, |c| {
            self.product(&c[..n])[usize::from(c[n])][usize::from(c[n + 1])]
        })
    }

    /// One factor of a UFO colour string, its indices relabelled by `label`. The first end
    /// of a `T(a, i, j)` is the `3` slot, where a quark line enters the vertex, and the
    /// second the one it leaves by: `(t^a)_{ji}`.
    fn atom(&self, atom: &ColorAtom, label: impl Fn(i32) -> i32) -> Tensor {
        let abc = |a: &i32, b: &i32, c: &i32| vec![label(*a), label(*b), label(*c)];
        match atom {
            ColorAtom::T(adjoint, i, j) => {
                let adjoint = adjoint.iter().map(|&a| label(a)).collect();
                self.chain(adjoint, label(*j), label(*i))
            }
            ColorAtom::Tr(adjoint) => {
                let labels: Vec<i32> = adjoint.iter().map(|&a| label(a)).collect();
                Su3::tensor(labels, &vec![8; adjoint.len()], |c| self.trace(c))
            }
            // [t^a, t^b] = i f_abc t^c and {t^a, t^b} = δ_ab/3 + d_abc t^c
            ColorAtom::F(a, b, c) => Su3::tensor(abc(a, b, c), &[8; 3], |c| {
                let commutator = self.trace(&[c[0], c[1], c[2]]) - self.trace(&[c[1], c[0], c[2]]);
                commutator * C64::new(0.0, -2.0)
            }),
            ColorAtom::D(a, b, c) => Su3::tensor(abc(a, b, c), &[8; 3], |c| {
                let anticommutator =
                    self.trace(&[c[0], c[1], c[2]]) + self.trace(&[c[1], c[0], c[2]]);
                anticommutator * 2.0
            }),
            other => panic!("{other} is not in the Standard Model"),
        }
    }

    /// A Born flow: `T(A, i, j)` is `(t^A)_{ij}`.
    fn flow(&self, key: &ImmutableString) -> Tensor {
        let factors = key.iter().filter(|(kind, _)| *kind != TensorKind::One);
        join(factors.map(|(kind, labels)| match kind {
            TensorKind::T => {
                let (adjoint, ends) = labels.split_at(labels.len() - 2);
                self.chain(adjoint.to_vec(), ends[0], ends[1])
            }
            TensorKind::Tr => {
                Su3::tensor(labels.clone(), &vec![8; labels.len()], |c| self.trace(c))
            }
            other => panic!("{other:?} in a flow of the Standard Model"),
        }))
    }
}

/// `Σ a b` over the labels the two share.
fn contract(a: &Tensor, b: &Tensor) -> Tensor {
    let shared: Vec<(usize, usize)> = a
        .labels
        .iter()
        .enumerate()
        .filter_map(|(i, l)| Some((i, b.labels.iter().position(|m| m == l)?)))
        .collect();
    let rest = |n: usize, side: fn(&(usize, usize)) -> usize| -> Vec<usize> {
        (0..n)
            .filter(|i| shared.iter().all(|s| side(s) != *i))
            .collect()
    };
    let (rest_a, rest_b) = (rest(a.labels.len(), |s| s.0), rest(b.labels.len(), |s| s.1));
    let mut by_shared: HashMap<Vec<u8>, Vec<(Vec<u8>, C64)>> = HashMap::new();
    for (c, &v) in &b.entries {
        by_shared
            .entry(shared.iter().map(|s| c[s.1]).collect())
            .or_default()
            .push((rest_b.iter().map(|&i| c[i]).collect(), v));
    }
    let mut entries: HashMap<Vec<u8>, C64> = HashMap::new();
    for (c, &v) in &a.entries {
        let at: Vec<u8> = shared.iter().map(|s| c[s.0]).collect();
        let head: Vec<u8> = rest_a.iter().map(|&i| c[i]).collect();
        for (tail, w) in by_shared.get(&at).into_iter().flatten() {
            *entries.entry([head.as_slice(), tail].concat()).or_default() += v * w;
        }
    }
    let labels = rest_a.iter().map(|&i| a.labels[i]);
    Tensor {
        labels: labels.chain(rest_b.iter().map(|&i| b.labels[i])).collect(),
        entries,
    }
}

/// The product of tensors, every label that occurs twice summed over.
fn join(factors: impl Iterator<Item = Tensor>) -> Tensor {
    let mut left: Vec<Tensor> = factors.collect();
    let mut product = Tensor {
        labels: Vec::new(),
        entries: HashMap::from([(Vec::new(), C64::ONE)]),
    };
    while !left.is_empty() {
        let linked = |t: &Tensor| t.labels.iter().any(|l| product.labels.contains(l));
        let next = left.iter().position(linked).unwrap_or(0);
        product = contract(&product, &left.remove(next));
    }
    product
}

/// `Σ_colours a b*`.
fn overlap(a: &Tensor, b: &Tensor) -> C64 {
    let conjugate = b.entries.iter().map(|(c, v)| (c.clone(), v.conj()));
    let sum = contract(
        a,
        &Tensor {
            labels: b.labels.clone(),
            entries: conjugate.collect(),
        },
    );
    assert!(sum.labels.is_empty(), "left over: {:?}", sum.labels);
    sum.entries.values().sum()
}

/// A vertex of a numerical network: its colour strings and what stands in its slots.
type Corner<'a> = (&'a [ColorExpr], &'a [Ray]);

/// The colour of a graph with the structures of `chain` at its vertices.
fn numerical(su3: &Su3, corners: &[Corner], chain: &[u8]) -> Tensor {
    let mut factors = Vec::new();
    let mut coefficient = 1.0;
    for (v, (&(structures, rays), &choice)) in corners.iter().zip(chain).enumerate() {
        let expr = &structures[usize::from(choice)];
        coefficient *= expr.coeff as f64;
        let label = |index: i32| match usize::try_from(index) {
            Ok(slot) => match rays[slot - 1] {
                Ray::Leg(LegIdx(leg)) => leg as i32 + 1,
                Ray::Prop { prop, .. } => -(prop.0 as i32) - 1,
            },
            Err(_) => index - 100 * (v as i32 + 1),
        };
        factors.extend(expr.atoms.iter().map(|a| su3.atom(a, label)));
    }
    let mut product = join(factors.into_iter());
    product.entries.values_mut().for_each(|v| *v *= coefficient);
    product
}

fn corners_of(ufo: &'static UFOModel, vertices: &[Vertex]) -> Vec<Corner<'static>> {
    vertices
        .iter()
        .map(|v| {
            let rays: &'static [Ray] = Box::leak(v.rays.clone().into_boxed_slice());
            (ufo.vertex_def(v.interaction).color.as_slice(), rays)
        })
        .collect()
}

/// Every overlap of a projection against the contraction of the same graph.
fn assert_numerical(
    su3: &Su3,
    projection: &ColorProjection,
    corners: &[Corner],
    flows: &[Tensor],
    what: &str,
) {
    for (choice, chain) in projection.chains().iter().enumerate() {
        assert_eq!(projection.flows(choice).len(), flows.len());
        assert_eq!(chain.len(), corners.len(), "{what}");
        let colour = numerical(su3, corners, chain);
        for (f, (flow, got)) in flows.iter().zip(projection.flows(choice)).enumerate() {
            let want = overlap(&colour, flow);
            let got = C64::new(approx(got.re), approx(got.im));
            // The largest overlap is some 10² and a sum over 8⁴ colours: 1e-12 at most.
            assert!(
                (got - want).norm() < 1e-10,
                "{what}, chain {chain:?}, flow {f}: {got} against {want}"
            );
        }
    }
}

fn flows_of(su3: &Su3, basis: &ColorBasis) -> Vec<Tensor> {
    basis
        .elements
        .iter()
        .map(|e| su3.flow(&e.structure))
        .collect()
}

/// `⟨C_f|C_choice⟩` of every loop diagram of nine processes, for every choice, against
/// explicit matrices.
///
/// Catches any error of the algebra on a cyclic contraction, a summed index that joins the
/// wrong two slots, a chain that names other structures than it stands for, and the bra and
/// the ket exchanged (many overlaps are imaginary). Blind to a colour string both sides
/// misread and to the diagram being the wrong one.
#[test]
fn loop_overlaps_are_those_of_explicit_matrices() {
    let su3 = Su3::new();
    let (mut diagrams, mut imaginary, mut contacts) = (0, 0, 0);
    for name in PROCESSES {
        let p = process(name);
        let flows = flows_of(&su3, &p.basis);
        let mut born = BornColor::from(&p.basis);
        for (d, diagram) in p.loops.iter().enumerate() {
            let projection = born.loop_diagram(sm(), diagram).unwrap();
            let corners = corners_of(sm(), diagram.vertices());
            let choices: usize = corners.iter().map(|(s, _)| s.len()).product();
            assert_eq!(projection.chains().len(), choices);
            let distinct: HashSet<_> = projection.chains().iter().collect();
            assert_eq!(distinct.len(), choices);
            assert_numerical(&su3, &projection, &corners, &flows, &format!("{name} #{d}"));
            diagrams += 1;
            contacts += usize::from(choices > 1);
            imaginary += projection
                .weights
                .iter()
                .filter(|w| w.re.is_zero() && !w.im.is_zero())
                .count();
        }
    }
    assert_eq!(diagrams, 319);
    assert!(imaginary > 100 && contacts > 10, "{imaginary} {contacts}");
}

// ── Closed forms ────────────────────────────────────────────────────────────────

/// `+1` for an even permutation of `0..n`, `−1` for an odd one.
fn parity(order: &[usize]) -> i64 {
    let inversions = (0..order.len())
        .flat_map(|i| (i + 1..order.len()).map(move |j| (i, j)))
        .filter(|&(i, j)| order[i] > order[j])
        .count();
    if inversions % 2 == 0 {
        1
    } else {
        -1
    }
}

/// The sign of `f(in, out, tree)` relative to the vertex's own `f(1,2,3)`.
fn vertex_parity(vertex: &LoopVertex) -> i64 {
    parity(&[vertex.slot_in.0, vertex.slot_out.0, vertex.trees[0].slot.0])
}

/// The overlaps with the loop shrunk to the tree vertex of the same legs, or to a line if
/// there are two, and the roots in its slots.
fn shrunk(born: &mut BornColor, diagram: &LoopDiagram) -> (ColorProjection, Vec<Ray>) {
    let trees = external_trees(sm(), diagram);
    let particles: Vec<ParticleId> = trees.iter().map(|(p, _)| *p).collect();
    let (particles, colour) = if particles.len() == 2 {
        let colours: Vec<i32> = particles.iter().map(|&p| sm().particle(p).color).collect();
        (
            particles,
            parse_and_resolve("Identity(1,2)", &colours).unwrap(),
        )
    } else {
        let vertex = sm()
            .vertices
            .values()
            .find(|v| fill_slots(&v.particles, roots_of(&trees)).is_some())
            .expect("a tree vertex with the loop's legs");
        assert_eq!(vertex.color.len(), 1);
        (vertex.particles.clone(), vertex.color[0].clone())
    };
    let roots = fill_slots(&particles, roots_of(&trees)).unwrap();
    let vertex = NetworkVertex::new(sm(), vec![(0, &colour)], &particles, &roots);
    let projection = born.in_place_of_the_loop(sm(), diagram, vertex).unwrap();
    (projection, roots)
}

/// What the colour of a two- or three-propagator loop of cubic vertices is times that of
/// the vertex or line it corrects, by hand. Not for a quark triangle, whose colour has a
/// `d_abc` in it.
///
/// With `f(in, out, tree)` at each vertex and `a, b, c` the trees in cycle order,
///
/// ```text
/// f f       = −C_A δ_ab         f f f       = (C_A/2) f_abc
/// t^c t^c   =  C_F              Tr(t^a t^b) = T_R δ_ab
/// t^c t^a t^c = (C_F − C_A/2) t^a
/// f_{a y x} t^y t^x = (i/2) C_A t^a,  y the later vertex on the quark line
/// ```
fn closed_form(diagram: &LoopDiagram, roots: &[Ray]) -> (&'static str, Complex<Q>) {
    let (ca, cf, tr) = (r(3, 1), r(4, 3), r(1, 2));
    let code = |p: ParticleId| sm().particle(p).pdg_code;
    let codes: Vec<i64> = diagram
        .loop_props()
        .iter()
        .map(|p| code(p.particle))
        .collect();
    let quarks = codes.iter().filter(|c| c.abs() < 7).count();
    let signs: i64 = match quarks {
        0 => diagram.cycle().iter().map(vertex_parity).product(),
        _ => 1,
    };
    match (diagram.n_loop(), quarks) {
        (2, 0) => ("adjoint bubble", re(-ca * signs)),
        (2, 1) => ("quark-gluon bubble", re(cf)),
        (2, 2) => ("quark bubble", re(tr)),
        (3, 0) => {
            // `f_abc` in cycle order against the slots of the tree vertex.
            let slot = |k: usize| {
                let root = diagram.cycle()[k].trees[0].root;
                roots.iter().position(|&r| r == root).unwrap()
            };
            let order = parity(&[slot(0), slot(1), slot(2)]);
            ("adjoint triangle", re(ca * r(signs * order, 2)))
        }
        (3, 1) => {
            let k = (0..3)
                .find(|&k| codes[k].abs() > 7 && codes[(k + 1) % 3].abs() > 7)
                .unwrap();
            let along = codes.iter().find(|c| c.abs() < 7).unwrap().signum();
            let sign = vertex_parity(&diagram.cycle()[k]) * along;
            ("non-abelian triangle", im(ca * r(sign, 2)))
        }
        (3, 2) => {
            let trees = external_trees(sm(), diagram);
            let boson = trees.iter().find(|(p, _)| code(*p).abs() > 6).unwrap().0;
            if sm().particle(boson).color == 1 {
                ("colourless triangle", re(cf))
            } else {
                ("abelian triangle", re(cf - ca / 2))
            }
        }
        other => panic!("no closed form for {other:?}"),
    }
}

/// Every self-energy and vertex correction made of cubic vertices has the colour of the
/// line or vertex it corrects, times the textbook factor with the sign its slots give.
///
/// Catches an error the numerical contraction shares, such as a line that carries one
/// index too many, and pins the signs between `f` and `T` at the vertices of one loop.
/// Blind to boxes and to four-gluon vertices.
#[test]
fn self_energies_and_vertex_corrections_have_their_closed_forms() {
    let mut met: BTreeMap<&str, usize> = BTreeMap::new();
    for name in PROCESSES {
        let p = process(name);
        let mut born = BornColor::from(&p.basis);
        for diagram in &p.loops {
            let n = diagram.n_loop();
            if diagram.cycle().iter().any(|v| v.trees.len() != 1) {
                continue;
            }
            let quark_triangle = n == 3 && diagram.closed_line() == Some(ClosedLine::Fermion);
            if n == 4 || quark_triangle {
                continue;
            }
            let (tree, roots) = shrunk(&mut born, diagram);
            let (what, factor) = closed_form(diagram, &roots);
            let projection = born.loop_diagram(sm(), diagram).unwrap();
            let mut seen_one = false;
            for (choice, chain) in projection.chains().iter().enumerate() {
                let same_trees = [&[0], &chain[n..]].concat();
                let reference = tree.flows(tree.choice(&same_trees).unwrap());
                for (got, &c) in projection.flows(choice).iter().zip(reference) {
                    assert_eq!(*got, factor * c, "{name}: {what}");
                    seen_one |= !c.is_zero();
                }
            }
            assert!(seen_one, "{name}: {what} against nothing");
            *met.entry(what).or_default() += 1;
        }
    }
    assert_eq!(met.len(), 7, "{met:?}");
}

/// A ghost loop has the colour of the gluon loop with the same trees in the same order. The
/// ghost vertex is `f(1,2,3)`, and a ghost enters it by slot 1 and leaves by slot 2; the
/// gluon vertices are brought to that order by the parity of their slots, and a gluon loop
/// read against the ghost's direction has `(−1)^N`.
///
/// Catches a ghost vertex whose two lines are exchanged at one end of a line and not at the
/// other, and a ghost colour string of the other sign (in the triangles). Blind to the
/// Lorentz structure, which must go with the same assignment of the slots.
#[test]
fn a_ghost_loop_has_the_colour_of_the_gluon_loop() {
    assert_ghosts_have_the_colour_of_gluons(sm(), [0, 1]);
}

/// The same over `ufo`, whose ghosts enter and leave a vertex by the slots `through`.
fn assert_ghosts_have_the_colour_of_gluons(ufo: &Arc<UFOModel>, through: [usize; 2]) {
    let mut met = BTreeMap::new();
    for name in PROCESSES {
        let p = process_over(name, ufo);
        let mut born = BornColor::from(&p.basis);
        let roots = |d: &LoopDiagram| -> Option<Vec<(TreeShape, Vec<Ray>)>> {
            let one = |v: &LoopVertex| match &v.trees[..] {
                // The slots inside the trees count too: they are the sign of their `f`.
                [t] => Some((TreeShape::of(d, t.root), slots_within(d, t.root))),
                _ => None,
            };
            d.cycle().iter().map(one).collect()
        };
        let is_gluon = |d: &&LoopDiagram| {
            let mut props = d.loop_props().iter();
            props.all(|p| ufo.particle(p.particle).pdg_code == 21)
        };
        let gluons: Vec<_> = p
            .loops
            .iter()
            .filter(is_gluon)
            .filter_map(|d| Some((d, roots(d)?)))
            .collect();
        for ghost in &p.loops {
            if ghost.closed_line() != Some(ClosedLine::Ghost) {
                continue;
            }
            for vertex in ghost.cycle() {
                assert_eq!([vertex.slot_in.0, vertex.slot_out.0], through);
            }
            let n = ghost.n_loop();
            let same = roots(ghost).unwrap();
            let mut reversed = same.clone();
            reversed[1..].reverse();
            let (gluon, sign) = gluons
                .iter()
                .find_map(|(d, trees)| {
                    let backwards = if n % 2 == 0 { 1 } else { -1 };
                    match trees {
                        t if *t == same => Some((*d, 1)),
                        t if *t == reversed => Some((*d, backwards)),
                        _ => None,
                    }
                })
                .unwrap_or_else(|| panic!("{name}: a gluon loop on the ghost loop's trees"));
            let parities = |d: &LoopDiagram| d.cycle().iter().map(vertex_parity).product::<i64>();
            let sign = re(r(sign * parities(ghost) * parities(gluon), 1));
            let ghost = born.loop_diagram(ufo, ghost).unwrap();
            let gluon = born.loop_diagram(ufo, gluon).unwrap();
            assert_eq!(ghost.chains(), gluon.chains());
            assert!(ghost.weights.iter().any(|w| !w.is_zero()));
            for (a, b) in ghost.weights.iter().zip(&gluon.weights) {
                assert_eq!(*a, sign * b, "{name}");
            }
            *met.entry(n).or_insert(0) += 1;
        }
    }
    assert_eq!(met, BTreeMap::from([(2, 8), (3, 16), (4, 6)]));
}

/// The rays of every vertex of a tree, with its lines numbered from the root.
fn slots_within(diagram: &LoopDiagram, root: Ray) -> Vec<Ray> {
    let Ray::Prop { prop, .. } = root else {
        return Vec::new();
    };
    let (vertex, slot) = diagram.prop(prop).endpoints[0];
    let rays = &diagram.vertex(vertex).rays;
    let below = (0..rays.len()).filter(|&s| s != slot.0);
    below
        .clone()
        .map(|s| rays[s])
        .chain(below.flat_map(|s| slots_within(diagram, rays[s])))
        .collect()
}

/// The numbers themselves where there is one flow: `C_F N_c = 4` for the vertex correction
/// of `e+ e- > u u~`, over the Born's `N_c = 3`.
#[test]
fn the_drell_yan_vertex_correction_is_c_f_times_the_born() {
    let p = process("e+ e- > u u~");
    assert_eq!(p.basis.cf(0, 0), r(3, 1));
    let mut born = BornColor::from(&p.basis);
    // The photon and the Z boson.
    assert_eq!(p.loops.len(), 2);
    for diagram in &p.loops {
        let projection = born.loop_diagram(sm(), diagram).unwrap();
        assert_eq!(projection.weights, [re(r(4, 1))]);
        assert_eq!(projection.choice(&[0; 4]), Some(0));
    }
}

// ── The Born basis ──────────────────────────────────────────────────────────────

/// Projected on itself the Born basis is its colour matrix, and a Born diagram is the row
/// its contributions to the colour amplitudes give.
///
/// Catches flows in another order than the evaluator's, a coefficient dropped or conjugated
/// between the reduction and the overlap, and a normalisation other than the squared
/// Born's. Blind to an error of the algebra on cyclic strings.
#[test]
fn the_born_projects_to_its_own_colour_matrix() {
    for name in PROCESSES {
        let p = process(name);
        let mut born = BornColor::from(&p.basis);
        let n = born.n_flows();
        assert_eq!(n, p.basis.ncolor());
        for (g, element) in p.basis.elements.iter().enumerate() {
            let flow = ColorString::from_immutable(&element.structure);
            let row = born.project(vec![(vec![], flow)]).unwrap();
            for f in 0..n {
                assert_eq!(row.flows(0)[f], re(p.basis.cf(f, g)), "{name}");
            }
        }
        for (d, diagram) in p.born.diagrams.iter().enumerate() {
            let strings = colorize_graph(sm(), &diagram.vertices, &diagram.props).unwrap();
            let projection = born.project(strings).unwrap();
            for (choice, chain) in projection.chains().iter().enumerate() {
                assert_eq!(
                    projection.flows(choice),
                    born_row(&p.basis, d, chain),
                    "{name}"
                );
            }
        }
    }
}

/// `⟨C_f|C_diagram⟩` from what the diagram contributes to the colour amplitudes.
fn born_row(basis: &ColorBasis, diagram: usize, chain: &[u8]) -> Vec<Complex<Q>> {
    let mut row = vec![Complex::zero(); basis.ncolor()];
    for (g, element) in basis.elements.iter().enumerate() {
        let contributions = element.contributions.iter();
        for c in contributions.filter(|c| c.diagram == diagram && c.chain == chain) {
            let q = c.coeff.eval_nc(3);
            let q = if c.coeff.imag { im(q) } else { re(q) };
            for (f, sum) in row.iter_mut().enumerate() {
                *sum += q * basis.cf(f, g);
            }
        }
    }
    row
}

// ── Values and refusals ─────────────────────────────────────────────────────────

/// The bound overlaps are the exact ones, and the Born's colour amplitude is conjugated,
/// not the loop's.
#[test]
fn the_bound_projection_conjugates_the_born() {
    let p = process("u u~ > g g");
    let mut born = BornColor::from(&p.basis);
    let jamp = [C64::new(0.3, -1.1), C64::new(-0.7, 0.2)];
    let mut largest: f64 = 0.0;
    for diagram in &p.loops {
        let exact = born.loop_diagram(sm(), diagram).unwrap();
        let bound = exact.bind::<f64>();
        assert_eq!(bound.flows(0).len(), 2);
        for choice in 0..exact.chains().len() {
            let w: Vec<C64> = exact
                .flows(choice)
                .iter()
                .map(|w| C64::new(approx(w.re), approx(w.im)))
                .collect();
            assert_eq!(bound.flows(choice), w);
            let want = jamp[0].conj() * w[0] + jamp[1].conj() * w[1];
            let got = bound.against_born(choice, |f| jamp[f]);
            assert!((got - want).norm() < 1e-13);
            largest = worst_of([largest, got.im.abs()]);
        }
    }
    assert!(largest > 0.1);
}

/// Colour the algebra does not cover is refused by name.
#[test]
fn colour_outside_the_algebra_is_refused() {
    let mut born = BornColor::new(vec![vec![(TensorKind::T, vec![1, 2, 3])]]);
    let sextet = parse_and_resolve("T6(1,2,3)", &[8, 6, -6]).unwrap();
    let vertex = NetworkVertex {
        structures: vec![(0, &sextet)],
        reps: [8, 6, -6]
            .map(crate::helas::repr::color::ColorRep::from_ufo)
            .to_vec(),
        indices: vec![1, 2, 3],
    };
    let refused = colorize_network(&[vertex], 0).map_err(LoopColorError::from);
    assert!(
        matches!(&refused, Err(LoopColorError::Algebra(ColorAlgebraError::Unsupported(s))) if s.contains("sextet generator")),
        "{refused:?}"
    );

    let baryon = ColorString::new(vec![ColorTensor::Epsilon(1, 2, 3)]);
    let refused = born.project(vec![(vec![], baryon)]);
    assert!(
        matches!(refused, Err(LoopColorError::Uncontracted { flow: 0, .. })),
        "{refused:?}"
    );

    // A colour charge that is no representation here, on the loop itself.
    let p = process("u u~ > d d~");
    let mut model = UFOModel::clone(Arc::as_ref(sm()));
    model
        .particles
        .values_mut()
        .find(|p| p.pdg_code == 21)
        .unwrap()
        .color = 10;
    let refused = BornColor::from(&p.basis).loop_diagram(&model, &p.loops[0]);
    assert!(
        matches!(&refused, Err(LoopColorError::Algebra(ColorAlgebraError::Unsupported(s))) if s.contains("color rep 10")),
        "{refused:?}"
    );
}

/// A vertex takes the rays in the order of its slots, the first free one of each particle,
/// and all of them or none: a vertex of three gluons is not one for four trees that end in
/// gluons.
#[test]
fn a_vertex_takes_exactly_its_legs() {
    let [g, u] = ["g", "u"].map(|name| sm().particle_id(name).unwrap());
    let ray = |leg| Ray::Leg(LegIdx(leg));
    let rays = [(g, ray(0)), (u, ray(1)), (g, ray(2))];
    let filled = |particles: &[ParticleId]| fill_slots(particles, rays);
    assert_eq!(filled(&[u, g, g]), Some(vec![ray(1), ray(0), ray(2)]));
    assert_eq!(filled(&[g, g]), None);
    assert_eq!(filled(&[u, g, g, g]), None);
    assert_eq!(filled(&[u, u, g]), None);
}

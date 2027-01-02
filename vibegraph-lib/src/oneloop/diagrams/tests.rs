//! The reference for every census is [`words`], a second enumeration that shares nothing
//! with the first but the model: it joins off-shell trees into rings straight from the
//! vertex table, without topologies, and removes the double counting of a ring's two
//! directions by comparing what it built. Its diagrams are compared one by one, and its
//! symmetry factors are the orbit sizes it counts. MadLoop's own counts, banked by
//! `validation/madgraph/count_loop_diagrams.py`, are the third.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::oneloop::testing::{trees, PROCESSES, WITH_PENTAGONS};
use crate::ufo::loop_sm::loop_sm;
use crate::ufo::sm::{sm_model, SMRestrict};
use crate::ufo::vertices::VertexId;

fn evaluated(restrict: SMRestrict) -> EvaluatedModel {
    EvaluatedModel::from_model(sm_model(restrict))
}

fn massless_loops(process: &str, model: &EvaluatedModel) -> LoopDiagramSet {
    let born = trees(process, model.model());
    enumerate_loops(&born, model, &LoopContent::massless_coloured(model)).unwrap()
}

/// Every generated diagram of the process, before any is left out or refused.
fn generated(process: &str, model: &UFOModel) -> Vec<LoopDiagram> {
    let born = trees(process, model);
    let mut orders = born_orders(&born, model).unwrap();
    *orders.entry(QCD.to_owned()).or_default() += 2;
    generate(&born, &orders, model, &LoopContent::new(model, [])).unwrap()
}

// ── The second enumeration ──────────────────────────────────────────────────────

/// A tree with its root line cut: the particle flowing out of it, the external legs it
/// holds as a bit set, its `(QCD, QED)` powers and a description that names every vertex
/// and line.
#[derive(Clone, Debug)]
struct Tree {
    particle: ParticleId,
    legs: u32,
    orders: (i64, i64),
    text: String,
}

/// Trees joined at a vertex: the vertex, the particles of the slots left open, the trees
/// and the orders.
type Joint = (VertexId, Vec<ParticleId>, Vec<Tree>, (i64, i64));

/// A bead, the line that leaves it and its orders.
type LinkedBead = (Bead, ParticleId, (i64, i64));

/// A loop vertex with the line that enters it.
#[derive(Clone, Debug)]
struct Bead {
    entering: ParticleId,
    vertex: VertexId,
    trees: Vec<Tree>,
}

impl Bead {
    fn text(&self, model: &UFOModel) -> String {
        let mut trees: Vec<&str> = self.trees.iter().map(|t| t.text.as_str()).collect();
        trees.sort_unstable();
        format!(
            "-{}->{}[{}]",
            model.particle(self.entering).name,
            model.vertex_def(self.vertex).name,
            trees.join(" ")
        )
    }
}

type Ring = Vec<Bead>;

fn ring_text(ring: &Ring, model: &UFOModel) -> String {
    ring.iter().map(|b| b.text(model)).collect()
}

/// The ring read against its direction, starting at the same vertex.
fn read_backwards(ring: &Ring, model: &UFOModel) -> Ring {
    let n = ring.len();
    (0..n)
        .map(|j| {
            let k = (n - j) % n;
            Bead {
                entering: antiparticle(model, ring[(k + 1) % n].entering),
                ..ring[k].clone()
            }
        })
        .collect()
}

/// A description that is the same for both directions of a ring.
fn signature(ring: &Ring, model: &UFOModel) -> String {
    ring_text(ring, model).min(ring_text(&read_backwards(ring, model), model))
}

/// The partitions of `set` into `parts` non-empty blocks, each listed once.
fn partitions(set: u32, parts: usize) -> Vec<Vec<u32>> {
    if parts == 1 {
        return vec![vec![set]];
    }
    let lowest = set.isolate_lowest_one();
    let rest = set ^ lowest;
    let mut found = Vec::new();
    let mut other = rest;
    // `other` runs over the non-empty subsets of the rest; the first block, which holds
    // the lowest element, is what remains.
    while other != 0 {
        if other.count_ones() as usize >= parts - 1 {
            for mut tail in partitions(other, parts - 1) {
                tail.insert(0, set ^ other);
                found.push(tail);
            }
        }
        other = (other - 1) & rest;
    }
    found
}

struct Builder<'a> {
    model: &'a UFOModel,
    vertices: Vec<(VertexId, Vec<ParticleId>, (i64, i64))>,
    /// The trees that hold each set of legs.
    trees: Vec<Vec<Tree>>,
    target: (i64, i64),
}

fn add(a: (i64, i64), b: (i64, i64)) -> (i64, i64) {
    (a.0 + b.0, a.1 + b.1)
}

impl<'a> Builder<'a> {
    fn new(born: &DiagramSet, model: &'a UFOModel, target: (i64, i64)) -> Self {
        let vertices = model
            .vertices
            .values()
            .enumerate()
            .filter(|(_, v)| {
                v.particles.iter().all(|&p| {
                    let p = model.particle(p);
                    !p.is_goldstone() && (!p.is_ghost() || p.color == 8)
                })
            })
            .map(|(i, v)| {
                let orders = &model
                    .coupling_def(*v.couplings.values().next().unwrap())
                    .orders;
                let power = |o: &str| orders.get(o).copied().unwrap_or(0);
                (
                    VertexId(i),
                    v.particles.clone(),
                    (power("QCD"), power("QED")),
                )
            })
            .collect();
        let n_ext = born.particles_in.len() + born.particles_out.len();
        let mut builder = Builder {
            model,
            vertices,
            trees: vec![Vec::new(); 1 << n_ext],
            target,
        };
        for (i, name) in born
            .particles_in
            .iter()
            .chain(&born.particles_out)
            .enumerate()
        {
            let particle = model.particle_id(name).unwrap();
            let particle = if i < born.particles_in.len() {
                particle
            } else {
                antiparticle(model, particle)
            };
            builder.trees[1 << i].push(Tree {
                particle,
                legs: 1 << i,
                orders: (0, 0),
                text: i.to_string(),
            });
        }
        // A proper subset is a larger number than its own subsets.
        for legs in 1u32..(1 << n_ext) - 1 {
            for (vertex, left, trees, orders) in builder.joined(legs, 1) {
                let particle = antiparticle(model, left[0]);
                let mut inner: Vec<&str> = trees.iter().map(|t| t.text.as_str()).collect();
                inner.sort_unstable();
                let text = format!(
                    "({}:{}[{}])",
                    model.particle(particle).name,
                    model.vertex_def(vertex).name,
                    inner.join(" ")
                );
                builder.trees[legs as usize].push(Tree {
                    particle,
                    legs,
                    orders,
                    text,
                });
            }
        }
        builder
    }

    /// Every way to join trees that hold exactly `legs` at one vertex with `open` lines
    /// left over (at least two trees where only one line is): the vertex, the particles
    /// of the slots left open, the trees and the orders.
    fn joined(&self, legs: u32, open: usize) -> Vec<Joint> {
        let mut found = Vec::new();
        for n_trees in (3 - open)..=(4 - open) {
            if (legs.count_ones() as usize) < n_trees {
                continue;
            }
            for blocks in partitions(legs, n_trees) {
                let mut choices: Vec<Vec<&Tree>> = vec![Vec::new()];
                for block in blocks {
                    choices = choices
                        .iter()
                        .flat_map(|chosen| {
                            self.trees[block as usize].iter().map(move |t| {
                                let mut chosen = chosen.clone();
                                chosen.push(t);
                                chosen
                            })
                        })
                        .collect();
                }
                for trees in choices {
                    for (vertex, particles, power) in &self.vertices {
                        if particles.len() != n_trees + open {
                            continue;
                        }
                        let orders = trees.iter().fold(*power, |sum, t| add(sum, t.orders));
                        if orders.0 > self.target.0 || orders.1 > self.target.1 {
                            continue;
                        }
                        let mut left = particles.clone();
                        let fits = trees.iter().all(|t| {
                            let slot = left.iter().position(|&p| p == t.particle);
                            slot.map(|s| left.remove(s)).is_some()
                        });
                        if fits {
                            let trees = trees.iter().map(|&t| t.clone()).collect();
                            found.push((*vertex, left, trees, orders));
                        }
                    }
                }
            }
        }
        found
    }

    /// Every ring over all the legs with two or more vertices, the first of which holds
    /// leg 0, in both directions.
    fn rings(&self) -> Vec<Ring> {
        let all = self.trees.len() as u32 - 1;
        // The vertices a set of legs can sit on a ring with: the bead and the line that
        // leaves it.
        let beads: Vec<Vec<LinkedBead>> = (0..=all)
            .map(|legs| {
                self.joined(legs, 2)
                    .into_iter()
                    .flat_map(|(vertex, left, trees, orders)| {
                        let ways = if left[0] == left[1] { 1 } else { 2 };
                        (0..ways)
                            .map(|w| {
                                let bead = Bead {
                                    entering: left[w],
                                    vertex,
                                    trees: trees.clone(),
                                };
                                (bead, antiparticle(self.model, left[1 - w]), orders)
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect()
            })
            .collect();
        let mut rings = Vec::new();
        let mut open: Vec<(Ring, ParticleId, (i64, i64), u32)> = Vec::new();
        for legs in (1..=all).filter(|l| l & 1 == 1) {
            for (bead, leaving, orders) in &beads[legs as usize] {
                open.push((vec![bead.clone()], *leaving, *orders, all ^ legs));
            }
        }
        while let Some((ring, leaving, orders, rest)) = open.pop() {
            if rest == 0 {
                if ring.len() >= 2 && leaving == ring[0].entering && orders == self.target {
                    rings.push(ring);
                }
                continue;
            }
            let mut legs = rest;
            while legs != 0 {
                for (bead, next, more) in &beads[legs as usize] {
                    let orders = add(orders, *more);
                    if bead.entering == leaving
                        && orders.0 <= self.target.0
                        && orders.1 <= self.target.1
                    {
                        let mut ring = ring.clone();
                        ring.push(bead.clone());
                        open.push((ring, *next, orders, rest ^ legs));
                    }
                }
                legs = (legs - 1) & rest;
            }
        }
        rings
    }
}

/// Every one-loop diagram of the process with the Born's orders and `QCD + 2`: its
/// signature, one ring, and its symmetry factor.
///
/// A ring rooted at the vertex with leg 0 can be read in two directions. A diagram whose
/// directions differ was therefore built twice, and one that reads the same both ways
/// once, being mapped to itself by the reversal: its symmetry factor is 2.
fn words(process: &str, model: &UFOModel) -> BTreeMap<String, (Ring, usize)> {
    let born = trees(process, model);
    let orders = born_orders(&born, model).unwrap();
    let power = |o: &str| orders.get(o).copied().unwrap_or(0);
    let builder = Builder::new(&born, model, (power("QCD") + 2, power("QED")));
    let mut found: BTreeMap<String, (Ring, usize)> = BTreeMap::new();
    for ring in builder.rings() {
        found
            .entry(signature(&ring, model))
            .and_modify(|(_, built)| *built += 1)
            .or_insert((ring, 1));
    }
    for (_, built) in found.values_mut() {
        assert!(*built <= 2, "a ring has two directions");
        *built = 2 / *built;
    }
    found
}

/// The reason a ring is not a QCD correction to be kept, from its particles alone.
fn left_out(
    ring: &Ring,
    model: &UFOModel,
    allowed: &dyn Fn(&Particle) -> bool,
) -> Option<&'static str> {
    let trees: Vec<&Tree> = ring.iter().flat_map(|b| &b.trees).collect();
    let lines: Vec<&Particle> = ring.iter().map(|b| model.particle(b.entering)).collect();
    let coloured = trees
        .iter()
        .filter(|t| model.particle(t.particle).color != 1)
        .count();
    if ring.len() == 2 && trees.len() == 2 && trees.iter().any(|t| t.legs.count_ones() == 1) {
        Some("external self-energy")
    } else if coloured == 1 {
        Some("colour")
    } else if lines.iter().any(|p| p.color == 1)
        || ring.iter().all(|b| {
            model
                .vertex_def(b.vertex)
                .couplings
                .values()
                .all(|&c| !model.coupling_def(c).orders.contains_key("QCD"))
        })
    {
        Some("electroweak")
    } else if !lines.iter().all(|p| allowed(p)) {
        Some("not allowed")
    } else {
        None
    }
}

fn light(particle: &Particle) -> bool {
    !matches!(particle.pdg_code.abs(), 5 | 6)
}

// ── What the first enumeration gives, in the same terms ─────────────────────────

fn tree_text(diagram: &LoopDiagram, ray: Ray, model: &UFOModel) -> String {
    let (prop, end) = match ray {
        Ray::Leg(leg) => return leg.0.to_string(),
        Ray::Prop { prop, end } => (prop, end),
    };
    assert_eq!(end, 1, "a tree propagator is directed towards the loop");
    let line = diagram.prop(prop);
    let (VtxIdx(v), slot) = line.endpoints[0];
    let vertex = &diagram.vertices()[v];
    let mut inner: Vec<String> = (0..vertex.rays.len())
        .filter(|&s| RaySlot(s) != slot)
        .map(|s| tree_text(diagram, vertex.rays[s], model))
        .collect();
    inner.sort_unstable();
    format!(
        "({}:{}[{}])",
        model.particle(line.particle).name,
        vertex.interaction_name(model),
        inner.join(" ")
    )
}

fn ring_of(diagram: &LoopDiagram, model: &UFOModel) -> Ring {
    let bits = |legs: &[LegIdx]| legs.iter().map(|l| 1 << l.0).sum();
    diagram
        .cycle()
        .iter()
        .enumerate()
        .map(|(k, vertex)| Bead {
            entering: diagram.loop_props()[k].particle,
            vertex: diagram.vertices()[k].interaction,
            trees: vertex
                .trees
                .iter()
                .map(|t| Tree {
                    particle: match t.root {
                        Ray::Leg(leg) => diagram.legs()[leg.0].particle,
                        Ray::Prop { prop, .. } => diagram.prop(prop).particle,
                    },
                    legs: bits(&t.legs),
                    orders: (0, 0),
                    text: tree_text(diagram, t.root, model),
                })
                .collect(),
        })
        .collect()
}

/// `gluon`, `ghost`, `quark` or `mixed`, and the number of loop propagators.
fn content_key(diagram: &LoopDiagram, model: &UFOModel) -> String {
    let content = match diagram.closed_line() {
        Some(ClosedLine::Ghost) => "ghost",
        Some(ClosedLine::Fermion) => "quark",
        None => {
            let gluon = |p: &Prop| model.particle(p.particle).pdg_code == 21;
            if diagram.loop_props().iter().all(gluon) {
                "gluon"
            } else {
                "mixed"
            }
        }
    };
    format!("{content}:{}", diagram.n_loop())
}

/// Compare one process, diagram by diagram, with the second enumeration.
fn check_census(process: &str) {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model().as_ref();
    let set = massless_loops(process, &evaluated);
    let reference = words(process, model);

    let mut omitted = Omitted::default();
    let mut expected: BTreeMap<&str, usize> = BTreeMap::new();
    for (text, (ring, symmetry)) in &reference {
        match left_out(ring, model, &light) {
            None => {
                expected.insert(text, *symmetry);
            }
            Some("external self-energy") => omitted.external_self_energies += 1,
            Some("colour") => omitted.colour_forbidden += 1,
            Some("electroweak") => omitted.electroweak += 1,
            Some(_) => {
                omitted.not_allowed += 1;
                let quark = |p: &ParticleId| model.particle(*p).pdg_code > 0;
                let [one, other] = [ring[0].entering, antiparticle(model, ring[0].entering)];
                let named = [one, other].into_iter().find(quark);
                omitted.particles_not_allowed.insert(named.unwrap());
            }
        }
    }
    let found: Vec<(String, usize)> = set
        .diagrams
        .iter()
        .map(|d| (signature(&ring_of(d, model), model), d.symmetry_factor()))
        .collect();
    let by_text: BTreeMap<&str, usize> = found.iter().map(|(t, s)| (t.as_str(), *s)).collect();
    assert_eq!(
        by_text.len(),
        found.len(),
        "{process}: a diagram is listed twice"
    );
    assert_eq!(
        by_text, expected,
        "{process}: diagrams and symmetry factors"
    );
    assert_eq!(set.omitted, omitted, "{process}: diagrams left out");
}

/// The generator's diagrams, symmetry factors and reasons for leaving diagrams out are
/// those of a second enumeration.
///
/// Catches a diagram missing, doubled, misassembled or wrongly left out, and a wrong
/// symmetry factor. Blind to the direction and the cut, which the signature removes, to
/// the slot a line fills on a vertex with two like particles, and to a vertex both
/// enumerations misread from the model.
#[test]
fn the_census_of_colourless_borns_is_a_second_enumerations() {
    for process in PROCESSES.iter().filter(|p| p.contains('e')) {
        check_census(process);
    }
}

/// As for the colourless initial and final states.
#[test]
fn the_census_of_two_quark_borns_is_a_second_enumerations() {
    for process in ["u u~ > z g", "u u~ > g g", "u g > u g"] {
        check_census(process);
    }
}

/// As for the colourless initial and final states.
#[test]
fn the_census_of_four_gluon_and_four_quark_borns_is_a_second_enumerations() {
    for process in ["g g > g g", "u u~ > d d~", "u u~ > u u~"] {
        check_census(process);
    }
}

/// The process whose Born has electroweak loops at the same orders: a photon or `Z` and a
/// gluon exchanged in a box.
#[test]
fn electroweak_loops_are_left_out_and_counted() {
    check_census("u u~ > d d~ QED=2 QCD=0");
    let set = massless_loops("u u~ > d d~ QED=2 QCD=0", &evaluated(SMRestrict::Default));
    assert!(set.omitted.electroweak > 0);
}

/// A quark loop between two photons has only coloured lines and no `QCD` vertex on it. No
/// Standard-Model Born asks for its orders, so they are asked for by hand.
#[test]
fn a_quark_loop_without_a_qcd_vertex_is_electroweak() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model().as_ref();
    let content = LoopContent::massless_coloured(&evaluated);
    let born = trees("e+ e- > mu+ mu-", model);
    let orders = BTreeMap::from([("QED".to_owned(), 4)]);
    let quark_loops: Vec<LoopDiagram> = generate(&born, &orders, model, &content)
        .unwrap()
        .into_iter()
        .filter(|d| {
            let coloured = |p: &Prop| model.particle(p.particle).color != 1;
            d.loop_props().iter().all(coloured)
        })
        .collect();
    assert!(!quark_loops.is_empty());
    for d in &quark_loops {
        let verdict = classify(d, model, &content);
        assert!(matches!(verdict, Verdict::Electroweak));
    }
}

/// Loops of quarks whose attachments are only gluons and an odd number of photons, two
/// or none of them gluons: the sum over the two directions vanishes by charge
/// conjugation, and MadLoop drops each (`remove_Furry_loops`).
fn is_furry(diagram: &LoopDiagram, model: &UFOModel) -> bool {
    let attached: Vec<i64> = ring_of(diagram, model)
        .iter()
        .flat_map(|b| &b.trees)
        .map(|t| model.particle(t.particle).pdg_code)
        .collect();
    let count = |code| attached.iter().filter(|&&c| c == code).count();
    diagram.closed_line() == Some(ClosedLine::Fermion)
        && count(22) % 2 == 1
        && matches!(count(21), 0 | 2)
        && count(21) + count(22) == attached.len()
}

/// MadLoop's counts, by what runs in the loop and how many propagators it has.
///
/// Catches a rule read differently from MadLoop's: what is a self-energy on an external
/// leg, the two directions of a quark or ghost loop, the four-gluon vertex as one
/// diagram. Blind to which diagrams they are.
#[test]
fn the_counts_are_madloops() {
    assert_madloops_counts(&evaluated(SMRestrict::Default));
}

/// The same with MadGraph's `loop_sm`, the model MadLoop itself was run on: its ghosts and
/// vertices are those of the built-in `sm`.
#[test]
fn the_counts_over_loop_sm_are_madloops() {
    let loops = loop_sm(SMRestrict::Default).unwrap();
    assert_madloops_counts(&EvaluatedModel::from_model(loops.model().clone()));
}

fn assert_madloops_counts(evaluated: &EvaluatedModel) {
    #[derive(serde::Deserialize)]
    struct Row {
        process: String,
        by_loop: BTreeMap<String, usize>,
        after_furry: usize,
        after_identification: usize,
    }
    #[derive(serde::Deserialize)]
    struct Table {
        forbidden: Vec<i64>,
        processes: Vec<Row>,
    }
    let table: Table = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/madgraph/loop_diagram_counts.json"
    )))
    .unwrap();
    assert_eq!(table.forbidden, [5, 6]);
    let rows: BTreeSet<&str> = table.processes.iter().map(|r| r.process.as_str()).collect();
    assert_eq!(rows, PROCESSES.iter().copied().collect());

    for row in &table.processes {
        let model = evaluated.model().as_ref();
        let set = massless_loops(&row.process, evaluated);
        let mut by_loop: BTreeMap<String, usize> = BTreeMap::new();
        for diagram in &set.diagrams {
            *by_loop.entry(content_key(diagram, model)).or_default() += 1;
        }
        assert_eq!(by_loop, row.by_loop, "{}", row.process);

        let kept: Vec<&LoopDiagram> = set
            .diagrams
            .iter()
            .filter(|d| !is_furry(d, model))
            .collect();
        assert_eq!(kept.len(), row.after_furry, "{}: Furry", row.process);

        // Closed loops that differ by a quark of the same couplings are merged: of the
        // same charge where a colourless boson is attached, of any flavour elsewhere.
        let merged: BTreeSet<String> = kept
            .iter()
            .map(|d| {
                let mut ring = ring_of(d, model);
                if d.closed_line() != Some(ClosedLine::Fermion) {
                    return signature(&ring, model);
                }
                let vector = ring.iter().flat_map(|b| &b.trees);
                let electroweak = vector
                    .clone()
                    .any(|t| model.particle(t.particle).color == 1);
                for bead in &mut ring {
                    let up = model.particle(bead.entering).pdg_code.abs() % 2 == 0;
                    let name = if up || !electroweak { "u" } else { "d" };
                    bead.entering = model.particle_id(name).unwrap();
                    bead.vertex = VertexId(0);
                }
                // The direction of a quark loop is part of it, so it is not removed.
                ring_text(&ring, model)
            })
            .collect();
        assert_eq!(
            merged.len(),
            row.after_identification,
            "{}: merged",
            row.process
        );
    }
}

// ── Structure ───────────────────────────────────────────────────────────────────

/// The momentum a leg brings in, with the last one eliminated.
fn leg_momentum(i: usize, n: usize, n_in: usize) -> Vec<i32> {
    let sign = |i: usize| if i < n_in { 1 } else { -1 };
    // `Σ_in p − Σ_out p = 0` solved for the last leg.
    (0..n)
        .map(|j| match (i == n - 1, j == n - 1) {
            (_, true) => 0,
            (true, false) => -sign(j),
            (false, false) => sign(i) * i32::from(i == j),
        })
        .collect()
}

/// The powers of each coupling order of the vertices of `diagram`.
fn coupling_orders(diagram: &LoopDiagram, model: &UFOModel) -> BTreeMap<String, i64> {
    let mut orders = BTreeMap::new();
    for vertex in diagram.vertices() {
        let couplings = &model.vertex_def(vertex.interaction).couplings;
        let coupling = couplings.values().next().unwrap();
        for (order, n) in &model.coupling_def(*coupling).orders {
            *orders.entry(order.clone()).or_insert(0) += n;
        }
    }
    orders
}

/// Every diagram of every process is a ring with trees on it: momentum is conserved at
/// each vertex, lines and slots agree on their particle, the trees partition the legs,
/// the orders are the ones asked for, and the cut and direction are the documented ones.
///
/// Catches a wrong offset momentum, sign or endpoint. Blind to a consistent change of the
/// convention for `q` itself.
#[test]
fn every_diagram_closes() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model().as_ref();
    for process in PROCESSES.into_iter().chain(WITH_PENTAGONS) {
        let born = trees(process, model);
        let mut orders = born_orders(&born, model).unwrap();
        *orders.entry(QCD.to_owned()).or_default() += 2;
        let content = LoopContent::massless_coloured(&evaluated);
        let set = enumerate_loops(&born, &evaluated, &content).unwrap();
        for d in &set.diagrams {
            let (n, n_ext) = (d.n_loop(), d.legs().len());
            assert!((2..=MAX_LOOP_PROPAGATORS).contains(&n));
            assert_eq!(d.props().len(), d.vertices().len(), "one loop");
            assert_eq!(coupling_orders(d, model), orders, "{process}");
            assert!(d.loop_props()[0].momentum.iter().all(|&c| c == 0));

            let mut into: Vec<Vec<i32>> = vec![vec![0; n_ext]; n + d.vertices().len()];
            let mut loop_momentum = vec![0i32; d.vertices().len()];
            for (v, vertex) in d.vertices().iter().enumerate() {
                let slots = &model.vertex_def(vertex.interaction).particles;
                assert_eq!(slots.len(), vertex.rays.len());
                for (s, ray) in vertex.rays.iter().enumerate() {
                    let (particle, momentum, sign) = match *ray {
                        Ray::Leg(leg) => (
                            d.legs()[leg.0].particle,
                            leg_momentum(leg.0, n_ext, d.n_in()),
                            1,
                        ),
                        Ray::Prop { prop, end } => {
                            let line = d.prop(prop);
                            assert_eq!(line.endpoints[end], (VtxIdx(v), RaySlot(s)));
                            let sign = if end == 1 { 1 } else { -1 };
                            loop_momentum[v] += sign * i32::from(prop.0 < n);
                            let particle = if end == 1 {
                                line.particle
                            } else {
                                antiparticle(model, line.particle)
                            };
                            let momentum = line.momentum.iter().map(|&c| i32::from(c)).collect();
                            (particle, momentum, sign)
                        }
                    };
                    assert_eq!(particle, slots[s], "{process}: slot particle");
                    for (sum, c) in into[v].iter_mut().zip(momentum) {
                        *sum += sign * c;
                    }
                }
            }
            assert!(
                into.iter().flatten().all(|&c| c == 0),
                "{process}: momentum"
            );
            assert!(
                loop_momentum.iter().all(|&c| c == 0),
                "{process}: loop momentum"
            );

            for (k, vertex) in d.cycle().iter().enumerate() {
                assert_eq!(d.props()[k].endpoints[1], (VtxIdx(k), vertex.slot_in));
                assert_eq!(
                    d.props()[(k + 1) % n].endpoints[0],
                    (VtxIdx(k), vertex.slot_out)
                );
                assert_eq!(vertex.trees.len() + 2, d.vertices()[k].rays.len());
            }
            let mut legs: Vec<usize> = d
                .cycle()
                .iter()
                .flat_map(|v| &v.trees)
                .flat_map(|t| &t.legs)
                .map(|l| l.0)
                .collect();
            legs.sort_unstable();
            assert_eq!(legs, (0..n_ext).collect::<Vec<_>>(), "{process}: legs");

            let lowest = |k: usize| {
                let trees = d.cycle()[k].trees.iter();
                trees.flat_map(|t| &t.legs).map(|l| l.0).min().unwrap()
            };
            let codes = d
                .loop_props()
                .iter()
                .map(|p| model.particle(p.particle).pdg_code);
            let codes: Vec<i64> = codes.collect();
            assert_eq!(lowest(0), 0, "{process}: the cut");
            match d.closed_line() {
                Some(_) => assert!(codes.iter().all(|&c| c > 0), "{process}: {codes:?}"),
                None if n > 2 => assert!(lowest(1) < lowest(n - 1), "{process}"),
                None => assert!(codes[0].abs() >= codes[1].abs(), "{process}: {codes:?}"),
            }
        }
    }
}

// ── Factors with a known answer ─────────────────────────────────────────────────

/// The diagrams of the process that are a self-energy of a gluon line between two trees.
fn gluon_self_energies(process: &str, evaluated: &EvaluatedModel) -> Vec<LoopDiagram> {
    let model = evaluated.model();
    massless_loops(process, evaluated)
        .diagrams
        .into_iter()
        .filter(|d| {
            let trees: Vec<Tree> = ring_of(d, model)
                .into_iter()
                .flat_map(|b| b.trees)
                .collect();
            let gluon = |t: &Tree| model.particle(t.particle).pdg_code == 21;
            d.n_loop() == 2 && trees.len() == 2 && trees.iter().all(gluon)
        })
        .collect()
}

/// The self-energy of the exchanged gluon: `1/2` for its gluon loop, `−1` for its ghost
/// loop, `−1` for the loop of each of four flavours (Peskin and Schroeder, section 16.5).
///
/// Catches a dropped symmetry factor, a missed or doubled closed-line sign, and the two
/// directions of a bubble counted as two diagrams.
#[test]
fn the_gluon_self_energy_has_its_known_factors() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model();
    let mut factors: Vec<(String, i8, usize)> = gluon_self_energies("u u~ > d d~", &evaluated)
        .iter()
        .map(|d| {
            (
                model.particle(d.loop_props()[1].particle).name.clone(),
                d.closed_line_sign(),
                d.symmetry_factor(),
            )
        })
        .collect();
    factors.sort();
    let expected = [
        ("c", -1, 1),
        ("d", -1, 1),
        ("g", 1, 2),
        ("ghG", -1, 1),
        ("s", -1, 1),
        ("u", -1, 1),
    ];
    assert_eq!(
        factors,
        expected.map(|(p, sign, s)| (p.to_owned(), sign, s))
    );
}

/// The quark and ghost triangles of `g g > g g` come in pairs of opposite directions: the
/// same trees in the opposite order round the loop, each a diagram of its own, while a
/// gluon triangle comes once.
///
/// Catches a direction lost, or one counted twice.
#[test]
fn a_triangle_of_a_directed_line_comes_in_both_directions() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model();
    let mut orders: BTreeMap<(String, Vec<String>), Vec<Vec<String>>> = BTreeMap::new();
    for d in massless_loops("g g > g g", &evaluated).diagrams {
        if d.n_loop() != 3 {
            continue;
        }
        let order: Vec<String> = ring_of(&d, model)
            .iter()
            .map(|b| {
                let mut trees: Vec<&str> = b.trees.iter().map(|t| t.text.as_str()).collect();
                trees.sort_unstable();
                trees.join(" ")
            })
            .collect();
        let mut trees = order.clone();
        trees.sort();
        let line = model.particle(d.loop_props()[0].particle).name.clone();
        orders.entry((line, trees)).or_default().push(order);
    }
    let mut lines = BTreeSet::new();
    for ((line, trees), found) in &orders {
        lines.insert(line.as_str());
        if line == "g" {
            assert_eq!(found.len(), 1, "{line} {trees:?}");
            continue;
        }
        let [a, b] = found.as_slice() else {
            panic!("{line} {trees:?}: {} directions", found.len());
        };
        assert_eq!([&a[0], &a[1], &a[2]], [&b[0], &b[2], &b[1]]);
    }
    assert_eq!(lines, BTreeSet::from(["g", "ghG", "u", "d", "c", "s"]));
}

/// A loop correction that leaves the Born's fermion lines as they are has the Born
/// diagram's pairing sign: `u u~ > u u~`, whose two Born diagrams differ in theirs.
///
/// Catches a sign that depends on the loop's numbering. Blind to a factor common to every
/// diagram of the process.
#[test]
fn the_pairing_sign_is_that_of_the_born_with_the_same_lines() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model();
    let mut signs: BTreeMap<Vec<[usize; 2]>, i8> = BTreeMap::new();
    for d in &trees("u u~ > u u~", model).diagrams {
        let lines = d.fermion_lines(model);
        let mut lines: Vec<[usize; 2]> = lines.iter().map(|l| l.legs.map(|x| x.0)).collect();
        lines.sort_unstable();
        signs.insert(lines, d.fermion_pairing_sign(model));
    }
    assert_eq!(
        signs.values().copied().collect::<BTreeSet<_>>(),
        [-1, 1].into()
    );
    let loops = massless_loops("u u~ > u u~", &evaluated).diagrams;
    for d in &loops {
        let mut lines: Vec<[usize; 2]> = d
            .open_fermion_lines()
            .map(|(legs, _)| legs.map(|x| x.0))
            .collect();
        lines.sort_unstable();
        assert_eq!(d.fermion_pairing_sign(), signs[&lines]);
    }
    let through_loop = |d: &&LoopDiagram| {
        d.n_loop() == 4
            && d.open_fermion_lines()
                .all(|(_, v)| v.iter().all(|v| v.0 < 4))
    };
    assert_eq!(loops.iter().filter(through_loop).count(), 4, "boxes");
}

// ── The loop's content ──────────────────────────────────────────────────────────

/// Allowing two flavours fewer removes the closed loops with those flavours in them and
/// nothing else.
///
/// Catches an exclusion that takes open lines or trees with it, or misses one direction.
#[test]
fn excluding_two_quarks_removes_exactly_their_closed_loops() {
    let evaluated = evaluated(SMRestrict::NoBMass);
    let model = evaluated.model();
    let id = |name: &str| model.particle_id(name).unwrap();
    let coloured = ["g", "ghG", "u", "d", "c", "s", "b"].map(id);
    for process in ["g g > g g", "u u~ > z g", "u u~ > g g"] {
        let born = trees(process, model);
        let texts = |allowed: &[ParticleId]| {
            let content = LoopContent::new(model, allowed.iter().copied());
            let set = enumerate_loops(&born, &evaluated, &content).unwrap();
            let named = |d: &LoopDiagram| {
                let excluded =
                    |p: &Prop| ["b", "s"].contains(&model.particle(p.particle).name.as_str());
                let ring = ring_text(&ring_of(d, model), model);
                (ring, d.loop_props().iter().any(excluded))
            };
            let list: Vec<(String, bool)> = set.diagrams.iter().map(named).collect();
            (list, set.omitted.not_allowed)
        };
        let (all, _) = texts(&coloured);
        let without: Vec<ParticleId> = coloured
            .into_iter()
            .filter(|&p| p != id("b") && p != id("s"))
            .collect();
        let (some, _) = texts(&without);
        let expected: Vec<_> = all.iter().filter(|(_, has)| !has).cloned().collect();
        assert!(expected.len() < all.len(), "{process}");
        assert_eq!(some, expected, "{process}");
    }
}

/// The massive quarks of the default model: left out when not allowed, which removes
/// exactly the generated loops that contain them.
#[test]
fn the_top_and_bottom_loops_are_the_ones_not_allowed() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model();
    let content = LoopContent::massless_coloured(&evaluated);
    let heavy = |d: &LoopDiagram| {
        let code = |p: &Prop| model.particle(p.particle).pdg_code;
        d.loop_props().iter().any(|p| matches!(code(p), 5 | 6))
    };
    let kept = massless_loops("g g > g g", &evaluated);
    let everything = generated("g g > g g", model);
    let (with, without): (Vec<_>, Vec<_>) = everything
        .iter()
        .filter(|d| {
            matches!(
                classify(d, model, &content),
                Verdict::Kept | Verdict::NotAllowed(_)
            )
        })
        .partition(|d| heavy(d));
    assert_eq!(with.len(), kept.omitted.not_allowed);
    assert_eq!(without.len(), kept.diagrams.len());
    assert!(!with.is_empty() && !kept.diagrams.iter().any(heavy));
}

/// `forbidding` takes a particle out of the trees as `/ z` takes it out of the Born.
#[test]
fn a_forbidden_particle_is_on_no_line() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model();
    let z = model.particle_id("Z").unwrap();
    let born = trees("e+ e- > u u~ / z", model);
    let content = LoopContent::massless_coloured(&evaluated).forbidding(model, [z]);
    let set = enumerate_loops(&born, &evaluated, &content).unwrap();
    assert_eq!(set.diagrams.len(), born.diagrams.len());
    assert!(set
        .diagrams
        .iter()
        .all(|d| d.props().iter().all(|p| p.particle != z)));
}

// ── Refusals ────────────────────────────────────────────────────────────────────

fn refusal(process: &str, model: &EvaluatedModel, content: &LoopContent) -> LoopRefusal {
    enumerate_loops(&trees(process, model.model()), model, content).unwrap_err()
}

#[test]
fn what_the_integrals_do_not_cover_is_refused_by_name() {
    let evaluated = evaluated(SMRestrict::Default);
    let model = evaluated.model();
    let light = LoopContent::massless_coloured(&evaluated);
    let id = |name: &str| model.particle_id(name).unwrap();

    let refused = refusal("u u~ > z z z g", &evaluated, &light);
    assert!(
        matches!(&refused, LoopRefusal::TooManyPropagators { n: 6, .. }),
        "{refused}"
    );
    let refused = refusal("g g > t t~", &evaluated, &light);
    assert!(
        matches!(&refused, LoopRefusal::MassiveColouredLeg { particle, .. } if particle == "t~"),
        "{refused}"
    );
    let with_top = LoopContent::new(model, ["g", "ghG", "u", "d", "c", "s", "t"].map(id));
    let set = enumerate_loops(&trees("g g > g g", model), &evaluated, &with_top).unwrap();
    let top = |d: &&LoopDiagram| d.loop_props()[0].particle == id("t");
    let tops = set.diagrams.iter().filter(top);
    assert!(tops.clone().count() > 0);
    assert!(tops
        .into_iter()
        .all(|d| d.closed_line() == Some(ClosedLine::Fermion)));
    // The up quark is an external leg here, so its loops are not closed ones.
    let without_up = LoopContent::new(model, ["g", "ghG", "d", "c", "s"].map(id));
    let refused = refusal("u u~ > e+ e-", &evaluated, &without_up);
    assert!(
        matches!(&refused, LoopRefusal::OpenLineNotAllowed { particle, .. } if particle.starts_with('u')),
        "{refused}"
    );
    let refused = refusal("u u~ > d d~ QCD=2 QED=2", &evaluated, &light);
    assert!(
        matches!(&refused, LoopRefusal::MixedBornOrders { .. }),
        "{refused}"
    );
    let refused = refusal("e+ e- > z h, z > mu+ mu-", &evaluated, &light);
    assert!(
        matches!(&refused, LoopRefusal::DecayChain { .. }),
        "{refused}"
    );
}

/// A massless external `b` turns into a top between two `W`s: the top line runs through
/// the loop with an external quark, so it cannot be left out like a closed top loop, and
/// allowing the top in closed loops does not allow it here.
#[test]
fn a_massive_quark_on_an_open_line_through_the_loop_is_refused() {
    let evaluated = evaluated(SMRestrict::NoBMass);
    let light = LoopContent::massless_coloured(&evaluated);
    for content in [light, LoopContent::every_coloured(evaluated.model())] {
        let refused = refusal("b b~ > w+ w-", &evaluated, &content);
        assert!(
            matches!(&refused, LoopRefusal::MassiveLoopLine { particle, .. } if particle.starts_with('t')),
            "{refused}"
        );
    }
}

#[test]
fn a_subprocess_without_born_diagrams_is_refused() {
    let evaluated = evaluated(SMRestrict::Default);
    let mut empty = trees("u u~ > g g", evaluated.model());
    empty.diagrams.clear();
    let content = LoopContent::massless_coloured(&evaluated);
    assert!(matches!(
        enumerate_loops(&empty, &evaluated, &content),
        Err(LoopRefusal::NoBornDiagrams { .. })
    ));
}

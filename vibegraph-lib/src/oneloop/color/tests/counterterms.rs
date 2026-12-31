//! The counterterm vertices on the loops, over MadGraph's `loop_sm`. Their colour is compared
//! with the explicit matrices of the parent module, and what is attached with MadLoop's list
//! of counterterms, banked by `validation/madgraph/bank_loop_counterterms.py`.

use std::path::PathBuf;

use super::*;

/// `loop_sm` under its default restriction: the bottom and the top are massive, and so in
/// no loop.
pub(in crate::oneloop) static LOOP_SM: LazyLock<LoopModel> = LazyLock::new(|| {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/refs/mg5amcnlo/models/loop_sm");
    LoopModel::load(&path, None).unwrap_or_else(|e| panic!("loop_sm: {e}"))
});

fn sm() -> &'static Arc<UFOModel> {
    LOOP_SM.model()
}

pub(in crate::oneloop) fn light() -> LoopParticles {
    LoopParticles::all_but(sm(), [5, 6])
}

fn loops_of(name: &str) -> Process {
    process_over(name, sm())
}

/// `loop_sm` lists the two ghosts of its vertex the other way round than the built-in `sm`,
/// so a ghost enters by slot 2 and leaves by slot 1.
#[test]
fn a_ghost_loop_has_the_colour_of_the_gluon_loop_over_loop_sm() {
    assert_ghosts_have_the_colour_of_gluons(sm(), [1, 0]);
}

/// The overlaps of every counterterm attachment, `R2` and ultraviolet, against explicit
/// matrices, with the vertex's own colour strings and the slots as attached.
///
/// Catches the counterterm's structures numbered otherwise than its terms, a slot filled
/// with another tree than [`CountertermAttachment::roots`] says, and trees taken from
/// another diagram. Blind to the choice of attachments.
#[test]
fn counterterm_overlaps_are_those_of_explicit_matrices() {
    let su3 = Su3::new();
    let mut structures = BTreeSet::new();
    for name in PROCESSES {
        let p = loops_of(name);
        let flows = flows_of(&su3, &p.basis);
        let mut born = BornColor::from(&p.basis);
        for attachment in attach_counterterms(&p.loops, &LOOP_SM, &light()).unwrap() {
            let diagram = &p.loops[attachment.diagram];
            let (vertex_name, vertex) = attachment.vertex(&LOOP_SM);
            let projection = born.counterterm(&LOOP_SM, diagram, &attachment).unwrap();
            let mut corners: Vec<Corner> = vec![(&vertex.color, &attachment.roots)];
            corners.extend(corners_of(sm(), &diagram.vertices()[diagram.n_loop()..]));
            assert_numerical(&su3, &projection, &corners, &flows, vertex_name);
            for term in &attachment.terms {
                assert!(projection
                    .chains()
                    .iter()
                    .any(|c| c[0] as usize == term.color));
                structures.insert((vertex_name.to_owned(), term.color));
            }
        }
    }
    // The four-gluon R2 vertex has twelve structures.
    let four_gluon = structures.iter().filter(|(v, _)| v == "V_R2RGA").count();
    assert_eq!(four_gluon, 12);
}

/// The quark–gluon, quark–photon and three-gluon counterterms have the colour of a tree
/// vertex, so each is a Born diagram's row, up to the sign of the slots of like gluons.
///
/// Catches a counterterm joined to the wrong trees. Blind to that sign, which the numerical
/// contraction pins.
#[test]
fn cubic_counterterms_have_the_colour_of_a_born_diagram() {
    let mut met = BTreeSet::new();
    for name in PROCESSES {
        let p = loops_of(name);
        let mut born = BornColor::from(&p.basis);
        let rows: Vec<Vec<Complex<Q>>> = (0..p.born.diagrams.len())
            .map(|d| {
                let chain = vec![0; p.born.diagrams[d].vertices.len()];
                born_row(&p.basis, d, &chain)
            })
            .collect();
        for attachment in attach_counterterms(&p.loops, &LOOP_SM, &light()).unwrap() {
            let (vertex, definition) = attachment.vertex(&LOOP_SM);
            let particles = &definition.particles;
            // Two gluons and a Z have no tree vertex.
            if particles.len() != 3 || vertex == "V_GGZ" {
                continue;
            }
            let diagram = &p.loops[attachment.diagram];
            let projection = born.counterterm(&LOOP_SM, diagram, &attachment).unwrap();
            assert_eq!(projection.chains().len(), 1);
            let row = projection.flows(0);
            let minus: Vec<_> = row.iter().map(|w| -w).collect();
            assert!(
                rows.iter().any(|r| r == row || *r == minus),
                "{name}: {vertex}"
            );
            met.insert(vertex.to_owned());
        }
    }
    for vertex in [
        "V_R2GUU",
        "V_R2GDD",
        "V_R23G",
        "V_R2uuA",
        "V_R2uuZ",
        "V_UV1eps3G",
    ] {
        assert!(met.contains(vertex), "{vertex} not in {met:?}");
    }
}

// ── The attachments ─────────────────────────────────────────────────────────────

/// The counterterms attached to the loops of nine processes against MadLoop's own: the
/// external structures by the legs they hold, the type, and how often each coupling counts.
///
/// Catches a counterterm missing, attached twice, attached to loops of the wrong species or
/// counted once for a group of several flavours. Blind to which slot a tree stands in, to
/// Lorentz structures of one coupling (MadGraph merges them) and to exchanging two trees
/// that hold the same legs in another arrangement.
#[test]
fn the_counterterms_attached_are_madloops() {
    /// The legs of each tree, and the type.
    type Place = (Vec<Vec<usize>>, String);
    #[derive(serde::Deserialize, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
        forbidden: Vec<i64>,
        processes: Vec<Banked>,
    }
    let table: Table = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../validation/madgraph/loop_counterterms.json"
    )))
    .unwrap();
    // The restricted model has no coupling of the Higgs boson to massless fermions.
    assert_eq!(table.forbidden, [5, 6, 25]);
    let names: Vec<&str> = table.processes.iter().map(|r| r.process.as_str()).collect();
    assert_eq!(names, PROCESSES);

    for mut banked in table.processes {
        let p = loops_of(&banked.process);
        let mut found: BTreeMap<Place, BTreeMap<String, u32>> = BTreeMap::new();
        for attachment in attach_counterterms(&p.loops, &LOOP_SM, &light()).unwrap() {
            let trees = external_trees(sm(), &p.loops[attachment.diagram]);
            let legs = trees
                .iter()
                .map(|(_, t)| t.legs.iter().map(|l| l.0 + 1).collect());
            let kind = match attachment.vertex(&LOOP_SM).1.kind {
                CtKind::R2 => "R2",
                CtKind::Uv => "UVloop",
                ref other => panic!("{other:?} in loop_sm's massless QCD"),
            };
            let of = found.entry((legs.collect(), kind.to_owned())).or_default();
            let mut merged = BTreeSet::new();
            for term in &attachment.terms {
                if merged.insert((term.color, term.group, term.coupling)) {
                    let name = LOOP_SM.coupling(term.coupling).0;
                    *of.entry(name.to_owned()).or_default() += term.multiplicity;
                }
            }
        }
        let mut found: Vec<Row> = found
            .into_iter()
            .map(|((trees, r#type), couplings)| Row {
                trees,
                r#type,
                couplings,
            })
            .collect();
        found.sort();
        banked.counterterms.sort();
        assert_eq!(found, banked.counterterms, "{}", banked.process);
    }
}

/// The slots of a counterterm vertex are filled by ascending lowest leg among like
/// particles, whichever loop diagram carries the trees and in whatever order it meets them.
///
/// Catches the cycle order or the loop vertex's slots used instead, each of which would
/// give a term of `f(1,2,3)` the other sign for some of the loops of one structure. The
/// expected slots are written by hand from the vertices' particle lists.
#[test]
fn like_legs_fill_the_slots_in_ascending_order() {
    let lowest = |diagram: &LoopDiagram, root: Ray| {
        let trees = external_trees(sm(), diagram);
        trees.iter().find(|(_, t)| t.root == root).unwrap().1.legs[0].0
    };
    let slots = |name: &str, vertex: &str| -> BTreeSet<Vec<usize>> {
        let p = loops_of(name);
        // Every rotation of the list makes another diagram the first of its structure.
        (0..p.loops.len())
            .flat_map(|first| {
                let mut loops = p.loops.clone();
                loops.rotate_left(first);
                let attached = attach_counterterms(&loops, &LOOP_SM, &light()).unwrap();
                let of_vertex = attached
                    .into_iter()
                    .filter(|a| a.vertex(&LOOP_SM).0 == vertex);
                of_vertex
                    .map(|a| {
                        let diagram = &loops[a.diagram];
                        a.roots.iter().map(|&r| lowest(diagram, r)).collect()
                    })
                    .collect::<Vec<Vec<usize>>>()
            })
            .collect()
    };
    let is = |slots: &[&[usize]]| slots.iter().map(|s| s.to_vec()).collect::<BTreeSet<_>>();
    assert_eq!(slots("u u~ > g g", "V_R23G"), is(&[&[0, 2, 3]]));
    // `u~ u g`, all read incoming: leg 0, the incoming quark, comes in by the second slot
    // and leg 2, the outgoing one, by the first, each alone or inside a tree.
    let quark_gluon = slots("u g > u g", "V_R2GUU");
    assert_eq!(quark_gluon, is(&[&[2, 0, 1], &[2, 0, 3], &[1, 0, 3]]));
    assert_eq!(slots("g g > g g", "V_R2RGA"), is(&[&[0, 1, 2, 3]]));

    // The convention matters: the other assignment of the like gluons is the other sign.
    let p = loops_of("u u~ > g g");
    let mut born = BornColor::from(&p.basis);
    let mut attached = attach_counterterms(&p.loops, &LOOP_SM, &light()).unwrap();
    attached.retain(|a| a.vertex(&LOOP_SM).0 == "V_R23G");
    let mut swapped = attached[0].clone();
    swapped.roots.swap(1, 2);
    let diagram = &p.loops[attached[0].diagram];
    let one = born.counterterm(&LOOP_SM, diagram, &attached[0]).unwrap();
    let other = born.counterterm(&LOOP_SM, diagram, &swapped).unwrap();
    assert!(one.weights.iter().any(|w| !w.is_zero()));
    for (a, b) in one.weights.iter().zip(&other.weights) {
        assert_eq!(*a, -b);
    }
}

/// `loop_sm` with one counterterm vertex changed.
pub(in crate::oneloop) fn altered(vertex: &str, change: impl Fn(&mut CtVertex)) -> LoopModel {
    let mut loops = LOOP_SM.clone();
    change(loops.vertices.get_mut(vertex).unwrap());
    loops
}

/// The rules `loop_sm`'s massless QCD does not reach, on `loop_sm` with its gluon two-point
/// vertex changed: `(species, multiplicities)` per attachment in `u u~ > d d~`.
///
/// Catches a term without content attached per species or not at all, one of a group with
/// two equal contents counted once, a `UVloop` tied to the species, a bare `UV` on two like
/// legs read as `UVloop`, a `UVtree` attached to a loop, and an unknown type passed over.
#[test]
fn every_type_of_counterterm_follows_its_rule() {
    let loops = loops_of("u u~ > d d~").loops;
    let attached = |change: &dyn Fn(&mut CtVertex)| {
        let model = altered("V_R2GG", change);
        attach_counterterms(&loops, &model, &light()).map(|found| {
            let of_vertex = found.into_iter().filter(|a| a.vertex(&model).0 == "V_R2GG");
            of_vertex
                .map(|a| {
                    let counts: BTreeSet<_> =
                        a.terms.iter().map(|t| (t.group, t.multiplicity)).collect();
                    (a.species.map(|s| s.into_iter().collect::<Vec<_>>()), counts)
                })
                .collect::<BTreeSet<_>>()
        })
    };
    let by_species = |groups: &[(i64, usize)]| {
        let one = |&(s, g): &(i64, usize)| (Some(vec![s]), BTreeSet::from([(g, 1)]));
        groups.iter().map(one).collect::<BTreeSet<_>>()
    };
    let per_content = by_species(&[(1, 0), (2, 0), (3, 0), (4, 1), (21, 4)]);
    for kind in [CtKind::R2, CtKind::UvMass, CtKind::Uv] {
        let found = attached(&|v| v.kind = kind.clone()).unwrap();
        assert_eq!(found, per_content, "{kind:?}");
    }
    assert_eq!(
        attached(&|v| v.kind = CtKind::UvLoop).unwrap(),
        BTreeSet::from([(None, BTreeSet::from([(0, 3), (1, 1), (4, 1)]))])
    );
    assert_eq!(
        attached(&|v| v.kind = CtKind::UvTree).unwrap(),
        BTreeSet::new()
    );
    assert_eq!(
        attached(&|v| v.kind = CtKind::Other("UVfoo".into())),
        Err(LoopColorError::UnknownCounterterm {
            vertex: "V_R2GG".into(),
            kind: "UVfoo".into()
        })
    );
    // Without a content the gluon's terms go with any loop, once.
    let found = attached(&|v| v.loop_groups[4] = vec![Default::default()]).unwrap();
    let mut expected = by_species(&[(1, 0), (2, 0), (3, 0), (4, 1)]);
    expected.insert((None, BTreeSet::from([(4, 1)])));
    assert_eq!(found, expected);
    let twice = attached(&|v| v.loop_groups[4] = [&v.loop_groups[4][..]; 2].concat()).unwrap();
    assert!(twice.contains(&(Some(vec![21]), BTreeSet::from([(4, 2)]))));

    // A counterterm of another coupling order than the loop's is not its counterterm.
    let mut model = LOOP_SM.clone();
    let (gluon, _) = model.coupling(model.vertices["V_R2GG"].couplings[&(0, 0, 4)][0]);
    let gluon = gluon.to_owned();
    model.couplings[&gluon].orders = BTreeMap::from([("QED".to_owned(), 2)]);
    let count = |model: &LoopModel| -> usize {
        let found = attach_counterterms(&loops, model, &light()).unwrap();
        found.iter().map(|a| a.terms.len()).sum()
    };
    assert_eq!(count(&model) + 1, count(&LOOP_SM));
}

//! The signed arms of [`build_selector`] on the authored model
//! `validation/ufo/vibegraph_toy_negorder_UFO`, whose vev-insertion vertex carries
//! `{NP: 1, QED: -1}`, so a `QED` constraint takes the signed path.
//!
//! Every count is MadGraph's, from the pinned checkout (3.7.1):
//!
//! ```text
//! cp -r validation/ufo/vibegraph_toy_negorder_UFO $WORK/
//! printf 'import model %s\ngenerate %s\n' $WORK/vibegraph_toy_negorder_UFO \
//!     'fw~ fw > xw xw xw QED==3' > $WORK/count.mg5
//! pixi run -e madgraph bash validation/madgraph/mg5_pinned.sh $WORK/count.mg5
//! ```
//!
//! The selector bounds a diagram's *total* power. MadGraph also spends a bound
//! vertex by vertex while it builds a diagram, which drops some diagrams whose total
//! is within it; that is not the selector's job (`reduction`), so the rows here are
//! ones where it drops none. `tests/signed_order_constraints.rs` compares the whole
//! enumeration, including rows where it does.
//!
//! What this cannot see: which diagrams are kept, only how many.

use std::path::PathBuf;

use feyngraph::DiagramGenerator;

use super::check::AmplitudeOrder;
use super::generate_topologies;
use super::parse::CouplingOp;
use super::selector::{build_selector, ConcreteProcess};
use crate::ufo::UFOModel;

/// The number of diagrams of `initial > final_state` the selector alone keeps.
fn selected(model: &UFOModel, initial: &[&str], final_state: &[&str], op: &str, v: i64) -> usize {
    let op = match op {
        "<=" => CouplingOp::Le,
        "=" => CouplingOp::Eq,
        "==" => CouplingOp::ExactEq,
        ">" => CouplingOp::Gt,
        _ => unreachable!("{op}"),
    };
    let names = |side: &[&str]| side.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let process = ConcreteProcess {
        initial: names(initial),
        final_state: names(final_state),
        forbidden_particles: vec![],
        orders: vec![AmplitudeOrder {
            name: "QED".into(),
            op,
            value: v,
        }],
    };
    let selector = build_selector(&process, &model.negative_orders);
    let topologies = generate_topologies(initial.len() + final_state.len(), &model.topo);
    DiagramGenerator::new(initial, final_state, 0, model.topo.clone(), Some(selector))
        .expect("the toy's particles")
        .assign_topologies(&topologies)
        .expect("tree topologies of this process")
        .len()
}

/// `fw~ fw > xw xw xw` has 31 diagrams: 16 at `QED=3`, 12 at `QED=1` and 3 at
/// `QED=-1`. `fw~ fw > vw xw xw` has 18: 15 at `QED=3` and 3 at `QED=1`.
#[test]
fn each_signed_arm_keeps_madgraphs_count() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo/vibegraph_toy_negorder_UFO");
    let model = UFOModel::load(&dir, None).expect("the negative-order toy loads");
    assert!(model.negative_orders.carries("QED"));
    let beams = ["fw~", "fw"];
    let scalars = ["xw", "xw", "xw"];
    let vector = ["vw", "xw", "xw"];
    for (final_state, op, v, madgraph) in [
        (&scalars, "==", 3, 16),
        (&scalars, ">", 0, 28),
        (&scalars, ">", 1, 16),
        (&scalars, "<=", 2, 15),
        (&scalars, "=", 2, 15),
        (&scalars, "<=", 3, 31),
        (&vector, "==", 1, 3),
        (&vector, "==", 3, 15),
        (&vector, ">", 0, 18),
        (&vector, ">", 1, 15),
        (&vector, "<=", 1, 3),
        (&vector, "<=", 3, 18),
    ] {
        assert_eq!(
            selected(&model, &beams, final_state, op, v),
            madgraph,
            "fw~ fw > {} QED{op}{v}",
            final_state.join(" ")
        );
    }
}

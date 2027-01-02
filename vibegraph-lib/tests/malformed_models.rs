//! A UFO model whose vertex names a leg it does not have, or puts a colour tensor on a
//! particle of another representation, is refused by name when it is loaded or compiled.
//!
//! Each case edits one string of `vibegraph_toy_fnchiral_UFO`, whose vertices are charged:
//! their structures are read against their Hermitian partners' before they are evaluated.
//! Not seen here: an index that names a leg, but the wrong one.

mod common;

use common::model_copy;
use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, ParsingOptions};
use vibegraph::helas::eval::AmplitudeEvaluator;
use vibegraph::ufo::UFOModel;

/// What the toy model says of `at bt > dq vt` with `from` in `file` written `to`: why it is
/// not loaded or not compiled, or `None` where it compiles.
fn refusal(file: &str, from: &str, to: &str) -> Option<String> {
    let scratch = tempfile::tempdir().unwrap();
    model_copy::copy_model("vibegraph_toy_fnchiral_UFO", scratch.path());
    model_copy::replace_once(scratch.path(), file, from, to);
    let model = match UFOModel::load(scratch.path(), None) {
        Ok(model) => model,
        Err(e) => return Some(e.to_string()),
    };
    let card = parse_proc_card("generate at bt > dq vt", &ParsingOptions::default()).unwrap();
    let set = generate_from_proc_card(&card, &model).unwrap().remove(0);
    assert!(!set.diagrams.is_empty());
    AmplitudeEvaluator::compile(&set, &model)
        .err()
        .map(|e| e.to_string())
}

/// A momentum's leg and a Lorentz index past the vertex's legs, on the fermion-number
/// vertex and on the vector one beside it.
#[test]
fn a_lorentz_index_naming_no_leg_of_a_charged_vertex_is_refused() {
    for (from, to, name, index) in [
        ("'ProjM(2,1)'", "'P(-1,5)*P(-1,3)*ProjM(2,1)'", "FFS1", 5),
        ("Gamma(3,2,1)", "Gamma(4,2,1)", "FFV1", 4),
    ] {
        let why = refusal("lorentz.py", from, to).expect("the index names no leg");
        let wanted = format!("index {index} of");
        for part in [name, &*wanted, "names no leg of a 3-leg vertex"] {
            assert!(why.contains(part), "{to}: {why}");
        }
    }
}

#[test]
fn a_spinor_index_naming_no_leg_is_refused_at_load() {
    let why = refusal("lorentz.py", "'ProjM(2,1)'", "'ProjM(5,1)'").expect("no fifth leg");
    for part in ["ProjM(5,1)", "index 5 names no leg of a 3-leg vertex"] {
        assert!(why.contains(part), "{why}");
    }
}

/// An `f`, a `d` or a generator's adjoint index that stands on no octet, whether the slot
/// is a singlet or there is no such slot.
#[test]
fn an_adjoint_index_off_an_octet_is_refused() {
    let vertex = |colour: &str| {
        format!("particles=[P.at, P.bt, P.dq__tilde__],\n                  color=['{colour}']")
    };
    assert_eq!(refusal("vertices.py", &vertex("1"), &vertex("1")), None);
    for colour in ["f(1,2,3)", "f(0,1,2)", "d(1,2,3)"] {
        let why = refusal("vertices.py", &vertex("1"), &vertex(colour)).expect(colour);
        for part in [colour, "does not stand on", "Octet"] {
            assert!(why.contains(part), "{colour}: {why}");
        }
    }
}

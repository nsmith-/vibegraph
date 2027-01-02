//! `==`, `>` and `<=` on a coupling order some vertex carries a negative power of,
//! against MadGraph's diagram counts, on `validation/ufo/vibegraph_toy_negorder_UFO`
//! (its vertex `V_xw3np` has `{NP: 1, QED: -1}`).
//!
//! Every count is the pinned MadGraph checkout's (3.7.1), one script per process:
//!
//! ```text
//! cp -r validation/ufo/vibegraph_toy_negorder_UFO $WORK/
//! printf 'import model %s\ngenerate %s\n' $WORK/vibegraph_toy_negorder_UFO \
//!     'fw~ fw > xw xw xw QED==1' > $WORK/count.mg5
//! pixi run -e madgraph bash validation/madgraph/mg5_pinned.sh $WORK/count.mg5
//! ```
//!
//! A count cannot see which diagrams are kept. `ffx_to_xwxwxw_qed1_toy_negorder` of
//! `standalone_jamps.rs` compares the nine of `fw~ fw > xw xw xw QED==1` one by one.

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use vibegraph::diagrams::{generate_from_proc_card, parse_proc_card, DiagramError, ParsingOptions};
use vibegraph::ufo::UFOModel;

fn toy() -> Arc<UFOModel> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo/vibegraph_toy_negorder_UFO");
    UFOModel::load(&dir, None).expect("the negative-order toy loads")
}

/// The diagram count, or `None` where no diagram is left.
fn count(process: &str, model: &UFOModel) -> Option<usize> {
    let card = parse_proc_card(&format!("generate {process}"), &ParsingOptions::default())
        .expect("the process card parses");
    match generate_from_proc_card(&card, model) {
        Ok(sets) => Some(sets.iter().map(|s| s.diagrams.len()).sum()),
        Err(DiagramError::NoDiagrams { .. }) => None,
        Err(e) => panic!("{process}: {e}"),
    }
}

/// Each comparison keeps MadGraph's count, `None` standing for MadGraph's
/// `NoDiagramException`. On `fw~ fw > xw xw xw` the three differ: 16 under `QED==3`,
/// 28 under `QED>0`, 12 under `QED<=1`.
#[test]
fn signed_order_comparisons_keep_madgraphs_counts() {
    let model = toy();
    let cases: &[(&str, Option<usize>)] = &[
        ("fw~ fw > xw xw xw", Some(31)),
        // MadGraph spends the value of `==` vertex by vertex, as it does a `<=` bound.
        // A trailing note is how many diagrams have that total.
        ("fw~ fw > xw xw QED==0", None), // 1 by the total
        ("fw~ fw > xw xw QED==1", None),
        ("fw~ fw > xw xw QED==2", Some(3)),
        ("fw~ fw > xw xw QED==3", None),
        ("fw~ fw > xw xw QED==4", None),
        ("xw xw > xw xw QED==0", Some(3)), // 6 by the total
        ("xw xw > xw xw QED==1", None),
        ("xw xw > xw xw QED==2", Some(4)),
        ("xw xw > xw xw QED==3", None),
        ("xw xw > xw xw QED==4", None),
        ("fw~ fw > xw xw xw QED==0", None),
        ("fw~ fw > xw xw xw QED==1", Some(9)), // 12 by the total
        ("fw~ fw > xw xw xw QED==2", None),
        ("fw~ fw > xw xw xw QED==3", Some(16)),
        ("fw~ fw > xw xw xw QED==4", None),
        ("fw~ fw > vw xw xw QED==0", None),
        ("fw~ fw > vw xw xw QED==1", Some(3)),
        ("fw~ fw > vw xw xw QED==2", None),
        ("fw~ fw > vw xw xw QED==3", Some(15)),
        ("fw~ fw > vw xw xw QED==4", None),
        ("fw~ fw > vw vw xw xw QED==0", None), // 3 by the total
        ("fw~ fw > vw vw xw xw QED==1", None),
        ("fw~ fw > vw vw xw xw QED==2", Some(21)), // 28 by the total
        ("fw~ fw > vw vw xw xw QED==3", None),
        ("fw~ fw > vw vw xw xw QED==4", Some(106)),
        ("xw xw > xw xw xw QED==1", Some(34)), // 55 by the total
        ("vw vw > xw xw xw QED==1", Some(9)),  // 12 by the total
        ("vw vw > vw vw xw xw QED==4", Some(108)),
        ("fw~ fw > xw xw xw QED==1 NP==2", None),
        ("fw~ fw > xw xw WEIGHTED==1", None),
        ("fw~ fw > xw xw xw WEIGHTED==2", None),
        ("fw~ fw > xw xw xw WEIGHTED==3", Some(9)),
        // A squared `==` bounds each amplitude by `<=` only, and keeps more.
        ("fw~ fw > xw xw QED^2==0", None),
        ("fw~ fw > xw xw xw QED^2==2", Some(12)),
        ("fw~ fw > xw xw xw QED^2==4", Some(28)),
        ("fw~ fw > xw xw xw QED==1 QED^2==2", Some(9)),
        ("fw~ fw > xw xw xw QED>0", Some(28)),
        ("fw~ fw > xw xw xw QED>1", Some(16)),
        ("fw~ fw > xw xw xw QED<=1", Some(12)),
        ("fw~ fw > xw xw xw QED<=2", Some(15)),
        ("fw~ fw > vw xw xw QED>0", Some(18)),
        ("fw~ fw > vw xw xw QED>1", Some(15)),
        ("vw vw > vw vw xw xw QED>1", Some(162)),
        ("vw vw > vw vw xw xw QED<=2", Some(42)),
        // The order with no negative power, through feyngraph's own selector.
        ("fw~ fw > xw xw xw NP==1", Some(12)),
        ("fw~ fw > xw xw xw NP>0", Some(15)),
        ("fw~ fw > xw xw xw NP>1", Some(3)),
    ];
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|&(process, want)| {
            let got = count(process, &model);
            (got != want).then(|| format!("{process}: {got:?}, MadGraph {want:?}"))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A card whose `==` leaves no diagram is an error that names the process, not an
/// empty list, as it is in MadGraph. One diagram of the first has total 0 and is dropped
/// for what it spends on the way; none of the second has total 1.
#[test]
fn an_equality_that_leaves_no_diagram_is_refused() {
    let model = toy();
    for process in ["fw~ fw > xw xw QED==0", "fw~ fw > xw xw QED==1"] {
        let card =
            parse_proc_card(&format!("generate {process}"), &ParsingOptions::default()).unwrap();
        match generate_from_proc_card(&card, &model) {
            Err(DiagramError::NoDiagrams { process: named }) => assert_eq!(named, process),
            Err(e) => panic!("{process}: {e}"),
            Ok(sets) => panic!("{process}: {} subprocesses", sets.len()),
        }
    }
}

/// `==` and `>` with a negative value are refused by name. MadGraph refuses the first
/// too. It reads the second relative to the lowest order present: `fw~ fw > xw xw xw`
/// has 28 diagrams above `QED=-1`, and MadGraph keeps 16.
#[test]
fn a_negative_value_under_a_strict_comparison_is_refused() {
    for constraint in ["QED==-1", "QED>-1", "QED>-2"] {
        let error = parse_proc_card(
            &format!("generate fw~ fw > xw xw xw {constraint}"),
            &ParsingOptions::default(),
        )
        .map(|_| ())
        .expect_err(constraint)
        .to_string();
        assert!(
            error.contains(&format!("'{constraint}' has a negative value")),
            "{error}"
        );
    }
}

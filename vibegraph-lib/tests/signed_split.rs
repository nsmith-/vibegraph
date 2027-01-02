//! What the evaluator derives from *signed* per-helicity |M|²: the flow weights
//! `JAMP2` and the helicity filter, against MadGraph's.
//!
//! A squared-order selection such as `NP^2==1` keeps an interference term alone, so a
//! helicity combination's `T_c` can be negative. MadGraph takes moduli in both places:
//! `JAMP2(I)` accumulates `DABS(DBLE(JAMP(I,M)*DCONJG(JAMP(I,N))))` over the chosen
//! class pairs, and a combination is kept when `DABS(TS(I)) > ANS*LIMHEL/NCOMB` with
//! `ANS = Σ DABS(TS)`.
//!
//! The reference is `validation/madgraph/squared_orders/`, written by
//! `validation/madgraph/gen_squared_order_jamps.py`: `res` from MadGraph's standalone
//! split output and `jamp2` from the `MATRIX1` its MadEvent output generates.
//!
//! In `ee_to_ttx_np1` and `uux_to_uux_qcd2` every non-zero `T_c` is negative; in
//! `ee_to_mumu_np1` two combinations are negative at every angle and energy and two
//! positive.
//!
//! What it cannot see: `JAMP2` is compared summed over the helicities, as the evaluator
//! returns it, so two helicities' errors could compensate (every term is non-negative,
//! so they would have to be of opposite sign); and the filter's threshold, since no
//! combination of these processes lies near it.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{generate_with, sm_model};
use vibegraph::helas::eval::{AmplitudeEvaluator, BoundAmplitude};
use vibegraph::helas::LorentzVector;
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::{EvaluatedModel, UFOModel};

const REL_TOL: f64 = 1e-12;

/// MadGraph's `LIMHEL`.
const LIMHEL: f64 = 1e-8;

struct Table {
    json: serde_json::Value,
    evaluator: AmplitudeEvaluator,
    evaluated: EvaluatedModel,
}

impl Table {
    fn load(key: &str) -> Self {
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let path = repo.join(format!("validation/madgraph/squared_orders/{key}.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let model = match json["model"].as_str().unwrap() {
            "sm" => sm_model(),
            _ => UFOModel::load(
                &repo.join(json["ufo"]["dir"].as_str().unwrap()),
                Some(&repo.join(json["ufo"]["restrict_card"].as_str().unwrap())),
            )
            .unwrap_or_else(|e| panic!("{key}: {e}")),
        };
        let card: ParamCard = json["param_card"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
            .parse()
            .unwrap();
        let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();
        let set = generate_with(json["process"].as_str().unwrap(), model.as_ref()).remove(0);
        let evaluator = AmplitudeEvaluator::compile(&set, model.as_ref()).unwrap();
        Table {
            json,
            evaluator,
            evaluated,
        }
    }

    fn points(&self) -> &[serde_json::Value] {
        self.json["points"].as_array().unwrap()
    }

    /// Per helicity of the table, MadGraph's `TS` at `point`: its chosen `RES(I)`.
    fn signed_weights(&self, point: &serde_json::Value) -> Vec<f64> {
        let chosen = self.json["chosen"].as_array().unwrap();
        point["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                floats(&e["res"])
                    .iter()
                    .zip(chosen)
                    .filter(|(_, c)| c.as_bool().unwrap())
                    .map(|(r, _)| r)
                    .sum()
            })
            .collect()
    }

    /// The combinations MadGraph's filter keeps over the banked points.
    fn good_helicities(&self) -> BTreeSet<Vec<i32>> {
        let helicities = self.json["helicities"].as_array().unwrap();
        let mut good = BTreeSet::new();
        for point in self.points() {
            let ts = self.signed_weights(point);
            let ans: f64 = ts.iter().map(|t| t.abs()).sum();
            for (h, t) in helicities.iter().zip(&ts) {
                if t.abs() > ans * LIMHEL / ts.len() as f64 {
                    good.insert(floats(h).iter().map(|&x| x as i32).collect());
                }
            }
        }
        good
    }
}

fn floats(v: &serde_json::Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

fn momenta(point: &serde_json::Value) -> Vec<LorentzVector<f64>> {
    point["momenta"]
        .as_array()
        .unwrap()
        .iter()
        .map(floats)
        .map(|k| LorentzVector::new(k[0], k[1], k[2], k[3]))
        .collect()
}

#[test]
fn split_jamp2_is_madevents() {
    let mut failures = Vec::new();
    for key in [
        "ee_to_ttx_np1",
        "ee_to_ttx_np2",
        "uux_to_uux_qcd2",
        "ee_to_mumu_np1",
    ] {
        let t = Table::load(key);
        let bound = BoundAmplitude::<f64>::bind(&t.evaluator, &t.evaluated);
        let mut scratch = bound.scratch_space();
        let n_flows = t.evaluator.n_flows();
        for (pi, point) in t.points().iter().enumerate() {
            let mut madgraph = vec![0.0; n_flows];
            for entry in point["entries"].as_array().unwrap() {
                let jamp2 = floats(&entry["jamp2"]);
                assert_eq!(jamp2.len(), n_flows, "{key}: NCOLOR");
                for (sum, x) in madgraph.iter_mut().zip(jamp2) {
                    *sum += x;
                }
            }
            let mut ours = vec![0.0; n_flows];
            bound.eval_jamp2(&momenta(point), &mut scratch, &mut ours);
            for (f, (a, b)) in ours.iter().zip(&madgraph).enumerate() {
                assert!(*b > 0.0, "{key}: point {pi}, flow {f} has no JAMP2");
                if (a - b).abs() > REL_TOL * b {
                    failures.push(format!("{key}: point {pi}, flow {f}: {a:e} against {b:e}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_helicity_filter_keeps_negative_combinations() {
    for (key, kept, negative) in [("ee_to_ttx_np1", 8, 8), ("ee_to_mumu_np1", 4, 2)] {
        let mut t = Table::load(key);
        let good = t.good_helicities();
        assert_eq!(good.len(), kept, "{key}: the combinations MadGraph keeps");
        // The table has the property the test is about.
        let scale = t.signed_weights(&t.points()[0]);
        let scale = scale.iter().fold(0.0_f64, |m, t| m.max(t.abs()));
        let always_negative = (0..t.json["helicities"].as_array().unwrap().len())
            .filter(|&h| {
                t.points()
                    .iter()
                    .all(|p| t.signed_weights(p)[h] < -1e-6 * scale)
            })
            .count();
        assert_eq!(always_negative, negative, "{key}: negative at every point");

        let total = t.evaluator.helicities().len();
        let dropped = t.evaluator.prune_zero_helicities(&t.evaluated);
        let survivors: BTreeSet<Vec<i32>> = t.evaluator.helicities().iter().cloned().collect();
        assert_eq!(survivors, good, "{key}: the surviving combinations");
        assert_eq!(dropped, total - kept, "{key}: the dropped count");
    }
}

/// A known disagreement with MadGraph, recorded as it is. In `u u~ > u u~ QCD^2==2` the
/// interference of four combinations cancels to rounding, about `1e-17` of the helicity
/// sum, while each class's own amplitude does not vanish. MadGraph's filter drops them
/// (`LIMHEL = 1e-8`) and so leaves them out of the `JAMP2` it draws the colour flow
/// from; this filter's threshold is far lower, chosen for `T_c = |M_c|²`, whose
/// cancellation residues are the *square* of a rounding error, and keeps them. |M|² is
/// unaffected and the flow shares are not.
///
/// When the filter drops them this fails, and the row belongs in
/// [`the_helicity_filter_keeps_negative_combinations`].
#[test]
fn vanishing_interference_known_to_survive_the_filter() {
    let mut t = Table::load("uux_to_uux_qcd2");
    let good = t.good_helicities();
    assert_eq!(good.len(), 2);
    t.evaluator.prune_zero_helicities(&t.evaluated);
    let survivors: BTreeSet<Vec<i32>> = t.evaluator.helicities().iter().cloned().collect();
    assert!(survivors.is_superset(&good));
    assert!(survivors.len() > good.len(), "the filter now agrees");

    // The second flow's share of JAMP2 at the first point.
    let point = &t.points()[0];
    let mut madgraph = [0.0; 2];
    for (h, entry) in t.json["helicities"]
        .as_array()
        .unwrap()
        .iter()
        .zip(point["entries"].as_array().unwrap())
    {
        let h: Vec<i32> = floats(h).iter().map(|&x| x as i32).collect();
        if good.contains(&h) {
            let jamp2 = floats(&entry["jamp2"]);
            madgraph[0] += jamp2[0];
            madgraph[1] += jamp2[1];
        }
    }
    let bound = BoundAmplitude::<f64>::bind(&t.evaluator, &t.evaluated);
    let mut ours = [0.0; 2];
    bound.eval_jamp2(&momenta(point), &mut bound.scratch_space(), &mut ours);
    let share = |j: [f64; 2]| j[1] / (j[0] + j[1]);
    assert!((share(madgraph) - 0.637).abs() < 1e-3, "{madgraph:?}");
    assert!((share(ours) - 0.682).abs() < 1e-3, "{ours:?}");
}

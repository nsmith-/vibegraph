//! The helicity draw on a squared-order selection whose per-combination `T_c` has both
//! signs: MadGraph's `SELECT_HEL` draws `∝ DABS(TS(I))`.
//!
//! The weights drawn from are this evaluator's own; the probabilities they must give
//! are MadGraph's `RES(I)` of the same combination, from
//! `validation/madgraph/squared_orders/ee_to_mumu_np1.json`.
//!
//! What it cannot see: the order the combinations occupy on the unit interval, which
//! only relabels the variate.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use super::compile::AmplitudeEvaluator;
use super::renumbering::{generate, load};
use super::run::BoundAmplitude;
use crate::helas::LorentzVector;
use crate::ufo::slha::ParamCard;
use crate::ufo::EvaluatedModel;

fn floats(v: &serde_json::Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

#[test]
fn a_signed_helicity_is_drawn_by_modulus() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/madgraph/squared_orders/ee_to_mumu_np1.json");
    let t: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let model = load(
        &mut HashMap::new(),
        t["ufo"]["dir"].as_str().unwrap(),
        Some("vg_c4l"),
    );
    let card: ParamCard = t["param_card"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
        .parse()
        .unwrap();
    let evaluated = EvaluatedModel::from_model_card(model.clone(), &card).unwrap();
    let set = generate(t["process"].as_str().unwrap(), &model).remove(0);
    let evaluator = AmplitudeEvaluator::compile(&set, &model).unwrap();
    let bound = BoundAmplitude::<f64>::bind(&evaluator, &evaluated);
    let mut scratch = bound.scratch_space();

    let point = &t["points"][0];
    let momenta: Vec<LorentzVector<f64>> = point["momenta"]
        .as_array()
        .unwrap()
        .iter()
        .map(floats)
        .map(|k| LorentzVector::new(k[0], k[1], k[2], k[3]))
        .collect();
    // `NP^2==1` is the one chosen squared order, `RES(2)`.
    assert_eq!(t["chosen"], serde_json::json!([false, true, false]));
    let madgraph: BTreeMap<Vec<i32>, f64> = t["helicities"]
        .as_array()
        .unwrap()
        .iter()
        .zip(point["entries"].as_array().unwrap())
        .map(|(h, e)| {
            let h = floats(h).iter().map(|&x| x as i32).collect();
            (h, floats(&e["res"])[1])
        })
        .filter(|(_, t)| *t != 0.0)
        .collect();
    assert_eq!(madgraph.values().filter(|t| **t < 0.0).count(), 2);
    assert_eq!(madgraph.values().filter(|t| **t > 0.0).count(), 2);
    let total: f64 = madgraph.values().map(|t| t.abs()).sum();

    let mut weights = vec![0.0; evaluator.helicities().len()];
    bound.eval_hel_m2(&momenta, &mut scratch, &mut weights);

    // The midpoints of an even grid: each combination takes its share of the unit
    // interval to one grid step at each end.
    const N: usize = 10_000;
    let mut drawn: BTreeMap<Vec<i32>, usize> = BTreeMap::new();
    for i in 0..N {
        let u = (i as f64 + 0.5) / N as f64;
        let (helicity, weight) = evaluator
            .select_helicity(&weights, u)
            .expect("the moduli carry a probability");
        let reference = madgraph[helicity];
        assert!(
            (weight - reference).abs() < 1e-12 * total,
            "{helicity:?}: the weight returned is {weight}, MadGraph's T is {reference}"
        );
        *drawn.entry(helicity.to_vec()).or_default() += 1;
    }
    for (helicity, t) in &madgraph {
        let share = drawn.get(helicity).copied().unwrap_or(0) as f64 / N as f64;
        let expected = t.abs() / total;
        assert!(
            (share - expected).abs() < 2.0 / N as f64,
            "{helicity:?}: drawn with probability {share}, MadGraph's |T| share is {expected}"
        );
    }
}

//! The tables of `validation/madgraph/squared_orders`, with this crate's side of each:
//! its model at the table's parameter card, its diagrams and their evaluator.

use std::path::PathBuf;

use vibegraph::diagrams::DiagramSet;
use vibegraph::helas::eval::AmplitudeEvaluator;
use vibegraph::ufo::slha::ParamCard;
use vibegraph::ufo::{EvaluatedModel, UFOModel};

pub struct Table {
    pub json: serde_json::Value,
    pub set: DiagramSet,
    pub evaluator: AmplitudeEvaluator,
    pub evaluated: EvaluatedModel,
}

impl Table {
    pub fn load(key: &str) -> Table {
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let path = repo.join(format!("validation/madgraph/squared_orders/{key}.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let model = match json["model"].as_str().unwrap() {
            "sm" => super::sm_model(),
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
        let process = json["process"].as_str().unwrap();
        let set = super::generate_with(process, model.as_ref()).remove(0);
        let evaluator = AmplitudeEvaluator::compile(&set, model.as_ref()).unwrap();
        Table {
            json,
            set,
            evaluator,
            evaluated,
        }
    }
}

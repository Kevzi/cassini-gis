//! Instrument de la sonde `qgis-plugin/tests/probe_plan_scope.py` (ticket 14 du backlog).
//!
//! `portee_du_plan <inventaire.json> <plans.json>` lit l'inventaire brut que le vrai QGIS a rendu
//! (`project.inventory`) et une liste de cas `[{"request", "plan"}]`, et imprime pour chacun la
//! réponse que `plan.propose` rendrait : `{"plan_id", "plan", "scope"?}`, la portée calculée par le
//! noyau (`plan_scope::scope`). Ni QGIS, ni modèle, ni journal : la sonde fait lire l'inventaire
//! par QGIS, puis montre ces réponses au vrai panneau.

use std::process::ExitCode;

use cassini_core::plan::Plan;
use cassini_core::plan_scope::scope;
use cassini_core::registry::Registry;
use serde_json::{json, Value};

fn read(path: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path} : {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path} : {e}"))
}

fn run(args: &[String]) -> Result<Value, String> {
    let [inventory, cases] = args else {
        return Err("usage : portee_du_plan <inventaire.json> <plans.json>".to_string());
    };
    let inventory = read(inventory)?;
    let cases = read(cases)?;
    let registry = Registry::standard();
    let mut answers = Vec::new();
    for (index, case) in cases.as_array().into_iter().flatten().enumerate() {
        let request = case["request"].as_str().unwrap_or_default();
        let plan: Plan = serde_json::from_value(case["plan"].clone())
            .map_err(|e| format!("cas {} : plan illisible : {e}", index + 1))?;
        let mut answer = json!({"plan_id": format!("plan-{}", index + 1), "plan": case["plan"]});
        let items = scope(&registry, &plan, &inventory, request);
        if !items.is_empty() {
            answer["scope"] = Value::Array(items);
        }
        answers.push(answer);
    }
    Ok(Value::Array(answers))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(answers) => {
            println!("{}", serde_json::to_string_pretty(&answers).expect("JSON"));
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

//! Imprime la vue de l'inventaire que le modèle local verrait (bug 11), sans QGIS.
//!
//! Usage :
//!
//! ```text
//! cargo run -p cassini-core --example vue_du_modele -- <inventaire.json> <projet.qgz> "<demande>"
//! ```
//!
//! `inventaire.json` est la sortie brute de `project.inventory`, telle que l'écrit la sonde
//! `qgis-plugin/tests/probe_unloaded_files.py` sous le vrai QGIS ; `projet.qgz` est le fichier de
//! projet (ou son dossier). La vue est faite comme celle de `plan.propose` : forme apprise,
//! fichiers de données du dossier du projet dans `unloaded_files`, vue triée pour la demande. Les
//! fichiers du dossier de travail et le journal ne sont pas lus : sans journal, aucun
//! intermédiaire ni dernier plan, et une couche de résultat ouverte compte comme une couche de
//! l'utilisateur. Le JSON imprimé est celui que voit le modèle, mis en forme.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use cassini_core::agent_inventory::{
    agent_inventory, data_files, sorted_view_learned, with_unloaded_files, LastPlan, ViewLimits,
};
use serde_json::Value;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [inventory, project, request] = args.as_slice() else {
        eprintln!("Usage : vue_du_modele <inventaire.json> <projet.qgz> \"<demande>\"");
        return ExitCode::FAILURE;
    };
    match view(Path::new(inventory), Path::new(project), request) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn view(inventory: &Path, project: &Path, request: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(inventory)
        .map_err(|e| format!("Inventaire illisible ({}) : {e}", inventory.display()))?;
    let raw: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Inventaire qui n'est pas du JSON : {e}"))?;
    // Le dossier du fichier de projet, ou le dossier donné.
    let dir = if project.is_dir() {
        project
    } else {
        // `projet.qgz` seul a pour parent `""` : le dossier courant.
        project
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    };
    let learned = with_unloaded_files(agent_inventory(&raw), &data_files(dir), request);
    let (shown, _) = sorted_view_learned(
        learned,
        &[],
        &HashSet::new(),
        &LastPlan::default(),
        request,
        &[],
        &ViewLimits::default(),
    );
    serde_json::to_string_pretty(&shown.inventory).map_err(|e| e.to_string())
}

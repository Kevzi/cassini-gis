//! Garde-fou d'AD-23 sur les fichiers ouverts par le modèle (bug 11).
//!
//! Un plan ne peut nommer que des chemins déjà connus de la session (AD-23). Le modèle local
//! n'apprend à ouvrir (`layer.add`) qu'un fichier de `unloaded_files` ; s'il en invente un, la
//! couche ne s'ouvrirait pas, ou pire, une autre du même nom. Une fonction pure, appliquée par
//! `plan.propose` au plan composé, change alors le plan en une question à provenance `guard` qui
//! demande le fichier.
//!
//! Un fichier de `layer.add` (`path`, `table` ou `raster`) est connu s'il figure dans
//! `unloaded_files` de la vue montrée au modèle, s'il égale la `source` d'une couche montrée
//! (séparateurs `\` lus comme `/`, casse ignorée), ou si son nom de fichier (dernier segment,
//! casse ignorée) est écrit dans la demande. Une référence `step:` n'est pas contrôlée. Plusieurs
//! fautes : la question porte sur la première, dans l'ordre du plan. La question ne montre jamais
//! de chemin absolu (AD-9) : un chemin absolu écrit par le modèle y est réduit à son nom de
//! fichier. Elle n'est jamais écrite au journal (AD-11).

use serde_json::Value;

use crate::plan::{Plan, QuestionSource};

/// La commande contrôlée et ses paramètres de fichier.
const LAYER_ADD: &str = "layer.add";
const FILE_PARAMS: [&str; 3] = ["path", "table", "raster"];

/// Rend `plan` inchangé si chaque fichier ouvert par `layer.add` est connu de `inventory` (la vue
/// montrée au modèle) ou écrit dans `request` ; sinon la question du garde-fou sur le premier
/// fichier inconnu. Une question ou un refus passe inchangé.
pub fn guard_files(plan: Plan, inventory: &Value, request: &str) -> Plan {
    let Plan::Calls { calls } = &plan else {
        return plan;
    };
    let unknown = calls
        .iter()
        .filter(|call| call.command == LAYER_ADD)
        .flat_map(|call| FILE_PARAMS.iter().filter_map(|k| call.params.get(*k)))
        .filter_map(Value::as_str)
        .find(|file| !file.starts_with("step:") && !is_known(file, inventory, request));
    match unknown {
        Some(file) => Plan::Question {
            question: format!(
                "Je ne trouve pas le fichier « {} » à côté du projet. Quel fichier faut-il ouvrir ? Écrivez son chemin, relatif au dossier du projet.",
                shown_name(file)
            ),
            source: QuestionSource::Guard,
        },
        None => plan,
    }
}

/// Un chemin comparable : séparateurs `/`, minuscules, sans segment vide ni `.` (`./a//b` est
/// `a/b`).
fn normalized(path: &str) -> String {
    path.replace('\\', "/")
        .to_lowercase()
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect::<Vec<_>>()
        .join("/")
}

fn is_known(file: &str, inventory: &Value, request: &str) -> bool {
    let wanted = normalized(file);
    let listed = |key: &str, field: &str| -> bool {
        inventory
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| item.get(field).and_then(Value::as_str))
            .any(|path| normalized(path) == wanted)
    };
    if listed("unloaded_files", "path") || listed("layers", "source") {
        return true;
    }
    let name = wanted.rsplit('/').next().unwrap_or_default();
    !name.is_empty() && written_in(name, &normalized(request))
}

/// `name` est écrit dans `text` comme un nom entier : ni lettre, ni chiffre, ni `_`, `-` ou `.`
/// juste avant ; juste après, ni lettre ni chiffre, ni `_`, `-` ou `.` suivi d'une lettre ou d'un
/// chiffre (une ponctuation de fin de phrase, « x.gpkg. », ne colle pas).
fn written_in(name: &str, text: &str) -> bool {
    let joins = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let mut after = text[at + name.len()..].chars();
        let glued_after = match after.next() {
            Some(c) if c.is_alphanumeric() => true,
            Some('_' | '-' | '.') => after.next().is_some_and(char::is_alphanumeric),
            _ => false,
        };
        !before.is_some_and(joins) && !glued_after
    })
}

/// Le chemin tel que la question le montre : réduit à son nom de fichier s'il est absolu ou peut
/// mener hors du projet (`/…`, `\…`, `C:…`, `file://…` ou autre adresse, `~…`, segment `..`).
fn shown_name(file: &str) -> &str {
    let bytes = file.as_bytes();
    let absolute = file.starts_with(['/', '\\', '~'])
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || file.contains("://")
        || file.split(['/', '\\']).any(|segment| segment == "..");
    if absolute {
        file.rsplit(['/', '\\']).next().unwrap_or_default()
    } else {
        file
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::Registry;

    fn inventory() -> Value {
        json!({
            "project": {"name": "p", "epsg": 2154},
            "layers": [
                {"layer_id": "communes_1a2b", "name": "Communes", "kind": "vector",
                 "geometry": "MultiPolygon", "epsg": 2154, "source": "communes.gpkg", "fields": []},
                {"layer_id": "mnt_3c4d", "name": "MNT", "kind": "raster", "geometry": null,
                 "epsg": 2154, "source": "dem/mnt.tif", "fields": []}
            ],
            "unloaded_files": [
                {"path": "donnees/limites_cantons.gpkg", "kind": "vector"},
                {"path": "donnees/prix.csv", "kind": "vector"},
                {"path": "dem/nord.tif", "kind": "raster"}
            ]
        })
    }

    fn plan(calls: Vec<Value>) -> Plan {
        let plan: Plan = serde_json::from_value(json!({"kind": "calls", "calls": calls})).unwrap();
        assert_eq!(
            Registry::standard().check_plan(&plan),
            Ok(()),
            "plan de test valide"
        );
        plan
    }

    fn add(params: Value) -> Value {
        json!({"command": "layer.add", "params": params})
    }

    fn question(file: &str) -> Plan {
        Plan::Question {
            question: format!(
                "Je ne trouve pas le fichier « {file} » à côté du projet. Quel fichier faut-il ouvrir ? Écrivez son chemin, relatif au dossier du projet."
            ),
            source: QuestionSource::Guard,
        }
    }

    #[test]
    fn a_shown_file_passes() {
        let inv = inventory();
        for params in [
            json!({"path": "donnees/limites_cantons.gpkg"}),
            json!({"path": "Donnees\\Limites_Cantons.gpkg"}),
            json!({"table": "donnees/prix.csv"}),
            json!({"raster": "dem/nord.tif"}),
            // La source d'une couche montrée.
            json!({"path": "communes.gpkg"}),
            json!({"raster": "dem/mnt.tif"}),
            // `./` en tête et `/` doublés ne changent pas le chemin.
            json!({"path": "./donnees/limites_cantons.gpkg"}),
            json!({"path": "donnees//./limites_cantons.gpkg"}),
            json!({"raster": ".\\dem\\nord.tif"}),
        ] {
            let p = plan(vec![add(params)]);
            assert_eq!(guard_files(p.clone(), &inv, "ajoute la couche"), p);
        }
    }

    #[test]
    fn a_file_written_in_the_request_passes() {
        let inv = inventory();
        let p = plan(vec![add(json!({"path": "data/x.gpkg"}))]);
        assert_eq!(guard_files(p.clone(), &inv, "Ouvre data/x.gpkg"), p);
        // Une ponctuation de fin de phrase ne colle pas au nom.
        assert_eq!(guard_files(p.clone(), &inv, "Ouvre data/x.gpkg."), p);
        assert_eq!(guard_files(p.clone(), &inv, "Ouvre data/x.gpkg… merci"), p);
        assert_eq!(guard_files(p.clone(), &inv, "ouvre x.gpkg-, stp"), p);
        // Un `.` suivi d'une lettre prolonge le nom : ce n'est pas lui.
        assert_eq!(
            guard_files(p.clone(), &inv, "ouvre x.gpkg.bak"),
            question("data/x.gpkg")
        );
        // Le nom de fichier seul suffit, casse ignorée.
        let p = plan(vec![add(json!({"path": "data/Routes.shp"}))]);
        assert_eq!(guard_files(p.clone(), &inv, "ouvre routes.SHP stp"), p);
        // Un nom qui n'est qu'une partie d'un autre mot ne compte pas.
        let p = plan(vec![add(json!({"path": "x.gpkg"}))]);
        assert_eq!(guard_files(p, &inv, "ouvre max.gpkg"), question("x.gpkg"));
    }

    #[test]
    fn a_step_reference_is_not_checked() {
        let p = plan(vec![
            json!({"command": "geocode.ban", "params": {"addresses": "adresses.csv",
                "ban": "adresses-74.csv", "address_field": "adresse", "postcode_field": "cp"}}),
            add(json!({"path": "step:1.path", "crs": "step:1.crs",
                "x_field": "step:1.x_field", "y_field": "step:1.y_field"})),
        ]);
        assert_eq!(guard_files(p.clone(), &inventory(), "géocode"), p);
    }

    #[test]
    fn an_invented_file_becomes_the_guard_question() {
        let inv = inventory();
        let p = plan(vec![add(json!({"path": "cantons.gpkg"}))]);
        assert_eq!(
            guard_files(p, &inv, "ajoute les limites des cantons"),
            question("cantons.gpkg")
        );
        // La première faute, dans l'ordre du plan.
        let p = plan(vec![
            add(json!({"path": "donnees/limites_cantons.gpkg"})),
            add(json!({"raster": "dem/sud.tif"})),
            add(json!({"table": "autre.csv"})),
        ]);
        assert_eq!(guard_files(p, &inv, "ajoute"), question("dem/sud.tif"));
        // Sans inventaire montré, rien n'est connu.
        let p = plan(vec![add(json!({"path": "a.gpkg"}))]);
        assert_eq!(guard_files(p, &Value::Null, "x"), question("a.gpkg"));
    }

    #[test]
    fn an_absolute_path_is_never_shown() {
        for (file, name) in [
            ("/home/u/secret/cantons.gpkg", "cantons.gpkg"),
            ("C:\\Users\\u\\cantons.gpkg", "cantons.gpkg"),
            ("\\\\serveur\\partage\\cantons.gpkg", "cantons.gpkg"),
            ("file:///C:/Users/u/cantons.gpkg", "cantons.gpkg"),
            ("~/donnees/cantons.gpkg", "cantons.gpkg"),
            ("../../u/cantons.gpkg", "cantons.gpkg"),
            ("donnees/../../cantons.gpkg", "cantons.gpkg"),
        ] {
            let p = Plan::Calls {
                calls: vec![crate::plan::PlannedCall {
                    command: "layer.add".to_string(),
                    params: json!({ "path": file }),
                }],
            };
            assert_eq!(guard_files(p, &inventory(), "ajoute"), question(name));
        }
    }

    #[test]
    fn other_commands_questions_and_refusals_pass() {
        let inv = inventory();
        let p = plan(vec![json!({"command": "analysis.buffer",
            "params": {"layer_id": "communes_1a2b", "distance": {"value": 100, "unit": "m"}}})]);
        assert_eq!(guard_files(p.clone(), &inv, "zoome"), p);
        let q = Plan::Question {
            question: "Laquelle ?".to_string(),
            source: QuestionSource::Model,
        };
        assert_eq!(guard_files(q.clone(), &inv, "x"), q);
        let r = Plan::Refusal {
            reason: "non".to_string(),
        };
        assert_eq!(guard_files(r.clone(), &inv, "x"), r);
    }
}

//! Portée des étapes d'un plan proposé (ticket 14 du backlog, 2026-12-03).
//!
//! Un plan faux mais plausible — un tampon posé sur les 14 objets d'une couche alors que la
//! demande nomme un seul lieu — se lit comme un plan juste. `plan.propose` dit donc, pour chaque
//! étape, sur quoi porte sa couche d'entrée (`layer_id`) : le nom de la couche de l'utilisateur
//! à la racine, son nombre d'objets, le filtre par attribut traversé, et le nombre d'objets
//! retenus quand l'inventaire le prouve. Il repère aussi l'étape qui porte sur toute une couche
//! de plus d'un objet alors que la demande cite une de ses valeurs.
//!
//! Règles :
//! - fonction pure du plan final (identifiants QGIS, conversions de points comprises), de
//!   l'inventaire **brut** déjà lu pour composer (`project.inventory`, valeurs tronquées
//!   comprises) et de la demande : aucun ordre de plus à QGIS, rien au journal, rien au plan gardé
//!   (décision du 2026-12-03 : pas de compte par QGIS avant l'exécution, le catalogue étant figé) ;
//! - le nombre retenu (`kept`) n'est donné que s'il est prouvé : filtre `eq`, liste des valeurs du
//!   champ complète (au plus `MAX_VALUES`) et aussi longue que le nombre d'objets, donc une
//!   valeur distincte par objet ;
//! - `cited` ne vaut que pour une entrée directe, non filtrée, d'une couche de plus d'un objet, et
//!   jamais pour une étape de filtre par attribut (`CommandSpec::attribute_filter`) ; une valeur
//!   citée fait au moins `MIN_CITED_CHARS` caractères, porte une lettre et figure dans la demande
//!   comme mot entier, sans tenir compte de la casse ; la plus longue l'emporte ;
//! - une étape sans `layer_id` texte, ou dont la couche est inconnue de l'inventaire et sans
//!   référence `step:`, n'a pas d'élément ; jamais d'erreur.
//!
//! Le noyau rend des faits ; l'extension les met en phrase (AD-5).

use serde_json::{json, Map, Value};

use crate::agent_inventory::MAX_VALUES;
use crate::plan::{parse_reference, Plan, PlannedCall};
use crate::registry::Registry;

/// Longueur minimale, en caractères, d'une valeur citée par la demande (« U », « N » d'un
/// zonage ne comptent pas).
pub const MIN_CITED_CHARS: usize = 3;

/// Longueur maximale, en caractères, d'un nom de couche ou d'une valeur rendus.
pub const MAX_TEXT_CHARS: usize = 60;

/// La portée de chaque étape de `plan` qui a une couche d'entrée, dans l'ordre du plan. Vide
/// pour une question, un refus, ou un plan dont aucune étape ne se décrit.
pub fn scope(registry: &Registry, plan: &Plan, inventory: &Value, request: &str) -> Vec<Value> {
    let Plan::Calls { calls } = plan else {
        return Vec::new();
    };
    (1..=calls.len())
        .filter_map(|step| step_scope(registry, calls, step, inventory, request))
        .collect()
}

/// Un filtre par attribut tel que l'étape le porte.
struct Filter {
    field: String,
    operator: String,
    value: String,
}

impl Filter {
    fn to_json(&self) -> Value {
        json!({"field": bounded(&self.field), "operator": self.operator,
               "value": bounded(&self.value)})
    }
}

/// Le filtre par attribut que porte l'étape `call` sur son `layer_id`, si sa commande en
/// déclare un et que ses paramètres sont des textes.
fn filter_of(registry: &Registry, call: &PlannedCall) -> Option<Filter> {
    let declared = registry.spec(&call.command)?.attribute_filter.as_ref()?;
    if declared.layer != "layer_id" {
        return None;
    }
    let text = |name: &str| call.params.get(name).and_then(Value::as_str);
    Some(Filter {
        field: text(&declared.field)?.to_string(),
        operator: text(&declared.operator)?.to_string(),
        value: text(&declared.value)?.to_string(),
    })
}

/// Le `layer_id` texte d'une étape.
fn input_of(call: &PlannedCall) -> Option<&str> {
    call.params.get("layer_id").and_then(Value::as_str)
}

/// Le numéro `k` d'une référence `step:k` ou `step:k.champ` bien formée.
fn reference(raw: &str) -> Option<usize> {
    match parse_reference(&Value::from(raw))? {
        Ok((k, _)) => Some(k),
        Err(_) => None,
    }
}

/// La couche `layer_id` de l'inventaire brut.
fn layer<'a>(inventory: &'a Value, layer_id: &str) -> Option<&'a Value> {
    inventory
        .get("layers")?
        .as_array()?
        .iter()
        .find(|l| l.get("layer_id").and_then(Value::as_str) == Some(layer_id))
}

fn feature_count(layer: &Value) -> Option<u64> {
    layer.get("feature_count").and_then(Value::as_u64)
}

/// Texte borné à `MAX_TEXT_CHARS` caractères, « … » en plus s'il est coupé.
fn bounded(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= MAX_TEXT_CHARS {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(MAX_TEXT_CHARS).collect();
    cut.push('…');
    cut
}

/// Les valeurs texte d'un champ de la couche brute ; le champ se cherche par son nom exact, puis à
/// la casse près, comme QGIS.
fn field_values<'a>(layer: &'a Value, field: &str) -> Option<Vec<&'a str>> {
    let fields = layer.get("fields")?.as_array()?;
    let name = |f: &Value| f.get("name").and_then(Value::as_str).map(str::to_string);
    let found = fields
        .iter()
        .find(|f| name(f).as_deref() == Some(field))
        .or_else(|| {
            let wanted = field.to_lowercase();
            fields
                .iter()
                .find(|f| name(f).is_some_and(|n| n.to_lowercase() == wanted))
        })?;
    Some(
        found
            .get("values")?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .collect(),
    )
}

/// Le nombre d'objets que `filter` retient de `layer`, s'il est prouvé par l'inventaire : `eq`,
/// liste complète, une valeur distincte par objet.
fn proved_kept(layer: &Value, filter: &Filter) -> Option<u64> {
    if filter.operator != "eq" {
        return None;
    }
    let count = feature_count(layer)?;
    let values = field_values(layer, &filter.field)?;
    let distinct: std::collections::BTreeSet<&str> = values.iter().copied().collect();
    if values.is_empty()
        || values.len() > MAX_VALUES
        || distinct.len() != values.len()
        || values.len() as u64 != count
    {
        return None;
    }
    Some(u64::from(distinct.contains(filter.value.as_str())))
}

/// Vrai si `value` figure dans `request` comme mot entier, sans tenir compte de la casse.
fn cites(request: &str, value: &str) -> bool {
    let request: Vec<char> = request.to_lowercase().chars().collect();
    let value: Vec<char> = value.trim().to_lowercase().chars().collect();
    if value.is_empty() || value.len() > request.len() {
        return false;
    }
    (0..=request.len() - value.len()).any(|start| {
        let end = start + value.len();
        request[start..end] == value[..]
            && (start == 0 || !request[start - 1].is_alphanumeric())
            && (end == request.len() || !request[end].is_alphanumeric())
    })
}

/// La plus longue valeur texte de `layer` que la demande cite, s'il y en a une. Seul un champ à
/// plusieurs valeurs compte : une valeur que portent tous les objets ne désigne pas une partie
/// de la couche (une couche de gares toutes à « Annecy »).
fn cited_value(layer: &Value, request: &str) -> Option<String> {
    let fields = layer.get("fields")?.as_array()?;
    let mut best: Option<&str> = None;
    for value in fields
        .iter()
        .filter_map(|f| f.get("values").and_then(Value::as_array))
        .filter(|values| values.len() > 1)
        .flatten()
        .filter_map(Value::as_str)
    {
        let value = value.trim();
        let long_enough = value.chars().count() >= MIN_CITED_CHARS;
        let has_letter = value.chars().any(char::is_alphabetic);
        if !(long_enough && has_letter && cites(request, value)) {
            continue;
        }
        if best.is_none_or(|b| value.chars().count() > b.chars().count()) {
            best = Some(value);
        }
    }
    best.map(bounded)
}

/// La portée de l'étape `step` (à partir de 1), ou `None` si elle ne se décrit pas.
fn step_scope(
    registry: &Registry,
    calls: &[PlannedCall],
    step: usize,
    inventory: &Value,
    request: &str,
) -> Option<Value> {
    let call = calls.get(step - 1)?;
    let input = input_of(call)?;
    let mut out = Map::new();
    out.insert("step".into(), json!(step));
    let own_filter = filter_of(registry, call);
    // Une étape de filtre par attribut n'avertit jamais, même si ses paramètres ne se lisent pas.
    let is_filter = registry
        .spec(&call.command)
        .is_some_and(|spec| spec.attribute_filter.is_some());
    let describe_layer = |out: &mut Map<String, Value>, layer: &Value| {
        if let Some(name) = layer.get("name").and_then(Value::as_str) {
            if !name.trim().is_empty() {
                out.insert("layer".into(), json!(bounded(name)));
            }
        }
        if let Some(count) = feature_count(layer) {
            out.insert("features".into(), json!(count));
        }
    };
    match reference(input) {
        None => {
            // Entrée directe : une couche de l'utilisateur, ou rien si elle est inconnue.
            let layer = layer(inventory, input)?;
            describe_layer(&mut out, layer);
            match &own_filter {
                Some(filter) => {
                    out.insert("filter".into(), filter.to_json());
                    if let Some(kept) = proved_kept(layer, filter) {
                        out.insert("kept".into(), json!(kept));
                    }
                }
                None => {
                    if !is_filter && feature_count(layer).is_some_and(|n| n > 1) {
                        if let Some(value) = cited_value(layer, request) {
                            out.insert("cited".into(), json!(value));
                        }
                    }
                }
            }
        }
        Some(k) if k < step => {
            out.insert("from_step".into(), json!(k));
            // Remonte la chaîne des `step:` jusqu'à la couche de l'utilisateur, en gardant le
            // filtre le plus proche ; une étape ne cite que des étapes antérieures (`check_plan`),
            // la boucle est bornée quand même. Le filtre propre d'une étape de filtre posée sur un
            // résultat ne s'est pas encore appliqué à son entrée : seul compte celui de la chaîne.
            let mut filter: Option<(Filter, Option<()>)> = None;
            let mut at = k;
            let mut root = None;
            for _ in 0..calls.len() {
                let Some(earlier) = calls.get(at.wrapping_sub(1)) else {
                    break;
                };
                let next = input_of(earlier);
                if filter.is_none() {
                    if let Some(f) = filter_of(registry, earlier) {
                        // Le compte n'est prouvable que pour le filtre de l'étape citée elle-même,
                        // posé directement sur une couche de l'utilisateur.
                        let direct = at == k && next.is_some_and(|n| reference(n).is_none());
                        filter = Some((f, direct.then_some(())));
                    }
                }
                match next.map(|n| (n, reference(n))) {
                    Some((_, Some(j))) if j < at => at = j,
                    Some((n, None)) => {
                        root = layer(inventory, n);
                        break;
                    }
                    _ => break,
                }
            }
            if let Some(root) = root {
                describe_layer(&mut out, root);
            }
            if let Some((filter, direct)) = filter {
                out.insert("filter".into(), filter.to_json());
                if let (Some(()), Some(root)) = (direct, root) {
                    if let Some(kept) = proved_kept(root, &filter) {
                        out.insert("kept".into(), json!(kept));
                    }
                }
            }
        }
        Some(_) => return None,
    }
    Some(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: &str = "Zones à moins de 5 km d'Annecy";

    /// Quatorze communes, comme l'extension les rend : la liste des noms est tronquée à 11.
    fn communes(names: &[&str]) -> Value {
        json!({"layers": [
            {"layer_id": "communes_1", "name": "Communes", "kind": "vector",
             "geometry": "Point", "feature_count": names.len(),
             "fields": [{"name": "nom", "type": "String",
                         "values": names.iter().take(11).collect::<Vec<_>>()},
                        {"name": "code", "type": "String", "values": ["U", "N"]}]},
            {"layer_id": "zonage_2", "name": "Zonage PLU", "kind": "vector",
             "geometry": "MultiPolygon", "feature_count": 1,
             "fields": [{"name": "libelle", "type": "String", "values": ["Annecy"]}]},
            {"layer_id": "mnt_3", "name": "MNT", "kind": "raster"}
        ]})
    }

    const FOURTEEN: [&str; 14] = [
        "Annecy",
        "Annemasse",
        "Bonneville",
        "Chamonix-Mont-Blanc",
        "Cluses",
        "Cran-Gevrier",
        "La Roche-sur-Foron",
        "Passy",
        "Rumilly",
        "Saint-Julien-en-Genevois",
        "Sallanches",
        "Thonon-les-Bains",
        "Évian-les-Bains",
        "Seynod",
    ];

    fn plan(calls: Value) -> Plan {
        serde_json::from_value(json!({"kind": "calls", "calls": calls})).unwrap()
    }

    fn buffer(layer: &str) -> Value {
        json!({"command": "analysis.buffer",
               "params": {"layer_id": layer, "distance": {"value": 5, "unit": "km"}}})
    }

    fn select(layer: &str, value: &str) -> Value {
        json!({"command": "analysis.select_by_attribute",
               "params": {"layer_id": layer, "field": "nom", "operator": "eq", "value": value}})
    }

    fn scope_of(calls: Value, inventory: &Value, request: &str) -> Vec<Value> {
        scope(&Registry::standard(), &plan(calls), inventory, request)
    }

    #[test]
    fn a_buffer_on_a_whole_layer_whose_value_the_request_cites_is_flagged() {
        let s = scope_of(json!([buffer("communes_1")]), &communes(&FOURTEEN), REQUEST);
        assert_eq!(
            s,
            [json!({"step": 1, "layer": "Communes", "features": 14, "cited": "Annecy"})]
        );
    }

    #[test]
    fn the_right_plan_is_not_flagged_and_counts_only_what_is_proved() {
        // Quatorze noms : la liste est tronquée, le compte n'est pas prouvé.
        let calls = json!([select("communes_1", "Annecy"), buffer("step:1.layer_id")]);
        let filter = json!({"field": "nom", "operator": "eq", "value": "Annecy"});
        assert_eq!(
            scope_of(calls.clone(), &communes(&FOURTEEN), REQUEST),
            [
                json!({"step": 1, "layer": "Communes", "features": 14, "filter": filter}),
                json!({"step": 2, "from_step": 1, "layer": "Communes", "features": 14,
                       "filter": filter}),
            ]
        );
        // Cinq communes, une valeur par objet : un seul objet retenu, prouvé.
        let five = communes(&FOURTEEN[..5]);
        let s = scope_of(calls, &five, REQUEST);
        assert_eq!(s[0]["kept"], 1);
        assert_eq!(
            s[1],
            json!({"step": 2, "from_step": 1, "layer": "Communes", "features": 5,
                   "filter": filter, "kept": 1})
        );
        assert!(s.iter().all(|i| i.get("cited").is_none()));
    }

    #[test]
    fn a_count_is_not_proved_by_a_repeated_or_absent_value_or_another_operator() {
        // Deux objets portent le même nom : la liste a moins de valeurs que d'objets.
        let mut inv = communes(&FOURTEEN[..5]);
        inv["layers"][0]["feature_count"] = json!(6);
        let s = scope_of(json!([select("communes_1", "Annecy")]), &inv, REQUEST);
        assert!(s[0].get("kept").is_none());
        // Liste complète sans la valeur : aucun objet retenu, prouvé.
        let five = communes(&FOURTEEN[..5]);
        let s = scope_of(json!([select("communes_1", "Gex")]), &five, REQUEST);
        assert_eq!(s[0]["kept"], 0);
        // `begins_with` ne se compte pas.
        let mut call = select("communes_1", "Ann");
        call["params"]["operator"] = json!("begins_with");
        let s = scope_of(json!([call]), &five, REQUEST);
        assert!(s[0].get("kept").is_none());
        // Le filtre d'une étape plus haut dans la chaîne ne se compte pas.
        let calls = json!([select("communes_1", "Annecy"),
            {"command": "data.reproject",
             "params": {"layer_id": "step:1.layer_id", "target_epsg": 2154}},
            buffer("step:2.layer_id")]);
        let s = scope_of(calls, &five, REQUEST);
        assert_eq!(s[2]["from_step"], 2);
        assert_eq!(s[2]["filter"]["value"], "Annecy");
        assert!(s[2].get("kept").is_none());
    }

    #[test]
    fn short_values_single_objects_and_partial_words_are_not_flagged() {
        let inv = communes(&FOURTEEN);
        // « U » et « N » sont trop courts.
        let s = scope_of(json!([buffer("communes_1")]), &inv, "Zones U et N");
        assert!(s[0].get("cited").is_none());
        // Une couche d'un seul objet n'avertit pas.
        let s = scope_of(json!([buffer("zonage_2")]), &inv, REQUEST);
        assert_eq!(
            s,
            [json!({"step": 1, "layer": "Zonage PLU", "features": 1})]
        );
        // « Annecy » dans « Annecyville » n'est pas un mot entier.
        let s = scope_of(json!([buffer("communes_1")]), &inv, "près d'Annecyville");
        assert!(s[0].get("cited").is_none());
        // La casse ne compte pas ; la plus longue valeur l'emporte.
        let s = scope_of(
            json!([buffer("communes_1")]),
            &inv,
            "autour de CHAMONIX-MONT-BLANC",
        );
        assert_eq!(s[0]["cited"], "Chamonix-Mont-Blanc");
    }

    #[test]
    fn unknown_layers_questions_and_missing_inventories_give_nothing() {
        let inv = communes(&FOURTEEN);
        assert!(scope_of(json!([buffer("inconnue")]), &inv, REQUEST).is_empty());
        assert!(scope_of(json!([buffer("communes_1")]), &Value::Null, REQUEST).is_empty());
        // Un `step:` sans couche connue à la racine dit seulement l'étape citée.
        let s = scope_of(
            json!([buffer("inconnue"), buffer("step:1.layer_id")]),
            &inv,
            REQUEST,
        );
        assert_eq!(s, [json!({"step": 2, "from_step": 1})]);
        // Une étape sans `layer_id` texte n'a pas d'élément.
        let s = scope_of(
            json!([{"command": "terrain.slope",
                    "params": {"dem": "mnt.tif", "unit": "percent"}}]),
            &inv,
            REQUEST,
        );
        assert!(s.is_empty());
        let question = Plan::Question {
            question: "?".into(),
            source: crate::plan::QuestionSource::Model,
        };
        assert!(scope(&Registry::standard(), &question, &inv, REQUEST).is_empty());
    }

    #[test]
    fn a_value_shared_by_every_object_and_a_filter_on_a_result_are_read_right() {
        // Trois gares toutes à Annecy : la valeur ne désigne pas une partie de la couche.
        let inv = json!({"layers": [{"layer_id": "gares", "name": "Gares", "feature_count": 3,
            "fields": [{"name": "commune", "type": "String", "values": ["Annecy"]}]}]});
        let s = scope_of(json!([buffer("gares")]), &inv, REQUEST);
        assert!(s[0].get("cited").is_none(), "{s:?}");
        // Une sélection posée sur un résultat ne dit pas son propre filtre comme déjà appliqué ;
        // une sélection dont la valeur n'est pas un texte n'avertit pas non plus.
        let inv = communes(&FOURTEEN);
        let mut odd = select("communes_1", "x");
        odd["params"]["value"] = json!(3);
        let calls = json!([{"command": "data.reproject",
             "params": {"layer_id": "communes_1", "target_epsg": 2154}},
            select("step:1.layer_id", "Annecy"), odd]);
        let s = scope_of(calls, &inv, REQUEST);
        assert_eq!(s[0]["cited"], "Annecy");
        assert_eq!(
            s[1],
            json!({"step": 2, "from_step": 1, "layer": "Communes", "features": 14})
        );
        assert!(s[2].get("cited").is_none(), "{s:?}");
    }

    #[test]
    fn long_names_and_values_are_bounded() {
        let long = "x".repeat(MAX_TEXT_CHARS + 5);
        let inv = json!({"layers": [{"layer_id": "l", "name": long, "feature_count": 2,
            "fields": [{"name": "nom", "type": "String", "values": [long, "autre"]}]}]});
        let s = scope_of(json!([buffer("l")]), &inv, &format!("près de {long}"));
        let shown = s[0]["layer"].as_str().unwrap();
        assert_eq!(shown.chars().count(), MAX_TEXT_CHARS + 1);
        assert!(shown.ends_with('…'));
        assert_eq!(s[0]["cited"], s[0]["layer"]);
    }
}

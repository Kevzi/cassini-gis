//! Nom lisible d'une couche créée par une demande (bogue 12 du backlog, 2026-12-03).
//!
//! Le noyau compose, d'après la commande, ses paramètres journalisés et son numéro d'étape, le
//! nom que la couche porte dans l'arbre des couches et la légende (« Pente (%) (étape 15) »,
//! « Routes : largeur ≥ 5,5 (étape 4) »). Le geste de l'extension l'applique sans rien décider
//! (AD-5, AD-10) : il le reçoit dans le champ caché [`LAYER_NAME_FIELD`] de l'ordre, jamais
//! journalisé. Le fichier de sortie garde son nom technique, et le champ `name` des résultats
//! reste son radical : le rejeu compare comme avant (AD-11).
//!
//! Règles :
//! - une forme française par commande qui crée une couche ; les valeurs s'écrivent à la
//!   française (virgule décimale, ≥, ≤) ;
//! - une couche d'entrée de l'utilisateur est citée par son nom à l'inventaire, borné ; une
//!   sortie d'une étape précédente l'est par « résultat de l'étape k » ; un nom inconnu (inventaire
//!   illisible) donne une forme plus courte, sans nom de couche ;
//! - une commande sans forme, ou des paramètres d'une forme inattendue, donnent le titre court
//!   de la commande ; jamais d'erreur ;
//! - chaque nom finit par « (étape N) » : deux résultats de même forme restent distincts, et
//!   le nom renvoie à la ligne du journal.
//!
//! Fonction pure des paramètres et des noms donnés : testable sans QGIS.

use std::collections::HashMap;

use serde_json::Value;

use crate::focus::{bounded_to, short_title};
use crate::registry::Registry;

pub use crate::registry::LAYER_NAME_FIELD;

/// Longueur maximale, en caractères, du nom d'une couche d'entrée cité dans un nom.
pub const MAX_INPUT_NAME: usize = 40;

/// Longueur maximale, en caractères, d'un nom avant son suffixe « (étape N) ».
pub const MAX_NAME: usize = 80;

/// Ce que le noyau sait des couches d'entrée d'une étape, pour les citer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputNames {
    /// Nom affiché d'une couche de l'utilisateur, par son id (inventaire du projet).
    pub layers: HashMap<String, String>,
    /// Étape du journal qui a produit une couche, par son id (sa commande, ou la commande dont
    /// une ouverture dictée a posé la sortie).
    pub produced: HashMap<String, usize>,
}

/// D'où vient une couche d'entrée.
enum Input {
    /// Une sortie d'une étape précédente.
    Step(usize),
    /// Une couche de l'utilisateur, nommée.
    Named(String),
}

impl InputNames {
    /// La couche d'entrée désignée par `value` (id de couche, `out:k.n` ou `step:k`), si elle se
    /// nomme ; `None` sinon (inventaire illisible, valeur d'une forme inattendue).
    fn input(&self, value: Option<&Value>) -> Option<Input> {
        let raw = match value? {
            Value::String(s) => s.as_str(),
            // Une sortie entière d'un plan qui porte son `layer_id`.
            Value::Object(o) => o.get("layer_id")?.as_str()?,
            _ => return None,
        };
        if let Some(k) = reference_step(raw) {
            return Some(Input::Step(k));
        }
        if let Some(k) = self.produced.get(raw) {
            return Some(Input::Step(*k));
        }
        // Un nom vide, ou que la borne réduit à rien (ponctuation seule), ne se cite pas.
        let name = bounded_to(self.layers.get(raw)?.trim(), MAX_INPUT_NAME);
        if name.is_empty() {
            return None;
        }
        Some(Input::Named(name))
    }
}

/// Étape `k` d'un repère `out:<k>.<n>` ou `step:<k>` (forme d'un plan, `step:<k>.<champ>`
/// compris).
pub fn reference_step(raw: &str) -> Option<usize> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let k = if let Some(rest) = raw.strip_prefix("out:") {
        let (k, n) = rest.split_once('.')?;
        if !digits(n) {
            return None;
        }
        k
    } else {
        let rest = raw.strip_prefix("step:")?;
        rest.split_once('.').map_or(rest, |(k, _)| k)
    };
    if !digits(k) {
        return None;
    }
    k.parse::<usize>().ok().filter(|k| *k > 0)
}

/// Une couche citée dans le corps d'un nom : son nom, ou « résultat de l'étape k ».
fn cited(input: &Input) -> String {
    match input {
        Input::Step(k) => format!("résultat de l'étape {k}"),
        Input::Named(name) => name.clone(),
    }
}

/// « de X » : « de Gares », « d'Annecy », « du résultat de l'étape 3 ».
fn of(input: &Input) -> String {
    let name = cited(input);
    let elides = name
        .chars()
        .next()
        .is_some_and(|c| "AEIOUYÀÂÆÉÈÊÎÔŒaeiouyàâæéèêîôœ".contains(c))
        && !matches!(input, Input::Step(_));
    if matches!(input, Input::Step(_)) {
        format!("du {name}")
    } else if elides {
        format!("d'{name}")
    } else {
        format!("de {name}")
    }
}

/// Nombre à la française : virgule décimale, sans zéro inutile (`5.5` → `5,5`, `500.0` → `500`).
pub fn french_number(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let rounded = (value * 1_000_000.0).round() / 1_000_000.0;
    Some(format!("{rounded}").replace('.', ","))
}

/// Une mesure `{value, unit}` : « 5 km », « 10 min ». `None` si elle est d'une autre forme.
fn measure(value: Option<&Value>) -> Option<String> {
    let value = value?;
    let number = french_number(value.get("value")?.as_f64()?)?;
    let unit = value.get("unit")?.as_str()?;
    if unit.is_empty() {
        return None;
    }
    Some(format!("{number} {unit}"))
}

/// Une valeur de filtre écrite en texte : un nombre l'est à la française, le reste tel quel.
/// Une valeur vide, ou que la borne réduit à rien : `None`, et la forme se replie.
fn filter_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let numeric = !trimmed.is_empty()
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-');
    // Écrit par `french_number` : « 5. » donne « 5 », jamais une virgule pendante.
    let written = match trimmed.parse::<f64>().ok().filter(|_| numeric) {
        Some(number) => french_number(number)?,
        None => bounded_to(trimmed, MAX_INPUT_NAME),
    };
    Some(written).filter(|w| !w.is_empty())
}

/// Comparaison d'un filtre par attribut, en symboles et mots français.
fn operator(op: &str) -> Option<&'static str> {
    Some(match op {
        "eq" => "=",
        "ne" => "≠",
        "lt" => "<",
        "lte" => "≤",
        "gt" => ">",
        "gte" => "≥",
        "contains" => "contient",
        "begins_with" => "commence par",
        _ => return None,
    })
}

/// « résultat de l'étape 3 : … » en tête devient « Résultat de l'étape 3 : … » ; le nom d'une
/// couche de l'utilisateur en tête reste tel qu'il l'a écrit.
fn capitalized(text: &str) -> String {
    match text.strip_prefix("résultat ") {
        Some(rest) => format!("Résultat {rest}"),
        None => text.to_string(),
    }
}

/// Mode de déplacement d'un réseau.
fn mode(value: Option<&Value>) -> Option<&'static str> {
    match value?.as_str()? {
        "walk" => Some("à pied"),
        "car" => Some("en voiture"),
        _ => None,
    }
}

/// Nombre d'éléments d'un tableau de paramètres.
fn count(value: Option<&Value>) -> Option<usize> {
    value?.as_array().map(Vec::len)
}

/// Le corps du nom, propre à chaque commande qui crée une couche ; `None` sans forme lisible.
fn body(id: &str, p: &Value, names: &InputNames) -> Option<String> {
    let input = |key: &str| names.input(p.get(key));
    // « du résultat de l'étape 3 » pour une entrée raster sortie d'une étape précédente ; rien pour un
    // fichier de l'utilisateur (son nom de fichier n'apprend rien de plus).
    let raster_step = |key: &str| match p.get(key).and_then(Value::as_str).and_then(reference_step)
    {
        Some(k) => format!(" du résultat de l'étape {k}"),
        None => String::new(),
    };
    Some(match id {
        "terrain.slope" => match p.get("unit").and_then(Value::as_str) {
            Some("percent") => "Pente (%)".to_string(),
            Some("degrees") => "Pente (°)".to_string(),
            _ => "Pente".to_string(),
        },
        "terrain.aspect" => "Exposition des pentes".to_string(),
        "terrain.hillshade" => "Ombrage".to_string(),
        "terrain.viewshed" => match measure(p.get("radius")) {
            Some(radius) => format!("Champ de vision, rayon {radius}"),
            None => "Champ de vision".to_string(),
        },
        "terrain.viewshed_cumulative" => match count(p.get("observers")) {
            Some(n) if n > 1 => format!("Champ de vision cumulé de {n} observateurs"),
            _ => "Champ de vision cumulé".to_string(),
        },
        "terrain.cost_distance" => format!("Coût cumulé de déplacement{}", raster_step("cost")),
        "terrain.least_cost_path" => "Chemin de moindre coût".to_string(),
        "terrain.peaks" => "Points hauts".to_string(),
        "raster.reclassify" => match count(p.get("classes")) {
            Some(n) if n > 1 => format!("Reclassement{} en {n} classes", raster_step("raster")),
            _ => format!("Reclassement{}", raster_step("raster")),
        },
        "raster.weighted_overlay" => match count(p.get("criteria")) {
            Some(n) if n > 1 => format!("Superposition pondérée de {n} critères"),
            _ => "Superposition pondérée".to_string(),
        },
        "raster.contour" => match measure(p.get("interval")) {
            Some(interval) => format!("Courbes de niveau tous les {interval}"),
            None => "Courbes de niveau".to_string(),
        },
        "raster.polygonize" => format!("Polygones{}", raster_step("raster")),
        "raster.align" => format!("Raster aligné{}", raster_step("raster")),
        "raster.reproject_work" => match p.get("work_epsg").and_then(Value::as_u64) {
            Some(code) => format!("MNT reprojeté en EPSG:{code}"),
            None => "MNT reprojeté".to_string(),
        },
        "data.convert_raster" => format!("Raster converti{}", raster_step("raster")),
        "raster.zonal_statistics" => match input("layer_id") {
            Some(layer) => format!(
                "{} : statistiques du raster{}",
                cited(&layer),
                raster_step("raster")
            ),
            None => format!("Statistiques du raster{} par zone", raster_step("raster")),
        },
        "analysis.buffer" => {
            let distance = measure(p.get("distance"))?;
            match input("layer_id") {
                Some(layer) => format!("Zones à moins de {distance} {}", of(&layer)),
                None => format!("Zones à moins de {distance}"),
            }
        }
        "analysis.select_by_attribute" => {
            let field = p.get("field")?.as_str()?.trim();
            let op = operator(p.get("operator")?.as_str()?)?;
            let value = filter_value(p.get("value")?.as_str()?)?;
            if field.is_empty() {
                return None;
            }
            let filter = format!("{} {op} {value}", bounded_to(field, MAX_INPUT_NAME));
            match input("layer_id") {
                Some(layer) => format!("{} : {filter}", cited(&layer)),
                None => format!("Sélection : {filter}"),
            }
        }
        "analysis.area" => {
            let unit = match p.get("unit").and_then(Value::as_str) {
                Some("ha") => " (ha)",
                Some("m2") => " (m²)",
                _ => "",
            };
            match input("layer_id") {
                Some(layer) => format!("Surfaces {}{unit}", of(&layer)),
                None => format!("Surfaces{unit}"),
            }
        }
        "analysis.count_points_in_polygon" => match (input("points_layer_id"), input("layer_id")) {
            (Some(points), Some(zones)) => {
                format!("Nombre {} par {}", of(&points), cited(&zones))
            }
            (Some(points), None) => format!("Nombre {} par zone", of(&points)),
            (None, Some(zones)) => format!("Nombre de points par {}", cited(&zones)),
            (None, None) => "Nombre de points par zone".to_string(),
        },
        "analysis.sum_line_lengths" => match (input("lines_layer_id"), input("layer_id")) {
            (Some(lines), Some(zones)) => {
                format!("Longueur {} par {}", of(&lines), cited(&zones))
            }
            (Some(lines), None) => format!("Longueur {}", of(&lines)),
            (None, Some(zones)) => format!("Longueur des lignes par {}", cited(&zones)),
            (None, None) => "Longueur des lignes par zone".to_string(),
        },
        "analysis.difference" => match (input("layer_id"), input("overlay_layer_id")) {
            (Some(layer), Some(overlay)) => {
                format!("{} hors {}", cited(&layer), of(&overlay))
            }
            (Some(layer), None) => format!("{} : différence", cited(&layer)),
            _ => "Différence".to_string(),
        },
        "analysis.intersect" => match (input("layer_id"), input("overlay_layer_id")) {
            (Some(layer), Some(overlay)) => {
                format!(
                    "{} dans {}",
                    cited(&layer),
                    match &overlay {
                        Input::Step(k) => format!("le résultat de l'étape {k}"),
                        named => cited(named),
                    }
                )
            }
            (Some(layer), None) => format!("Intersection {}", of(&layer)),
            _ => "Intersection".to_string(),
        },
        "analysis.dissolve" => {
            let fields: Vec<&str> = p
                .get("fields")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let by = if fields.is_empty() {
                String::new()
            } else {
                format!(" par {}", bounded_to(&fields.join(", "), MAX_INPUT_NAME))
            };
            match input("layer_id") {
                Some(layer) => format!("Fusion {}{by}", of(&layer)),
                None => format!("Fusion{by}"),
            }
        }
        "analysis.join_table" => match (input("layer_id"), input("table_layer_id")) {
            (Some(layer), Some(table)) => {
                format!("Jointure {} avec {}", of(&layer), cited(&table))
            }
            (Some(layer), None) => format!("Jointure {}", of(&layer)),
            _ => "Jointure de table".to_string(),
        },
        "analysis.nearest" => match (input("layer_id"), input("target_layer_id")) {
            (Some(layer), Some(target)) => {
                format!("{} : voisin le plus proche {}", cited(&layer), of(&target))
            }
            (Some(layer), None) => format!("{} : plus proche voisin", cited(&layer)),
            _ => "Plus proche voisin".to_string(),
        },
        "analysis.isochrone" => {
            let duration = measure(p.get("duration"))?;
            match mode(p.get("mode")) {
                Some(mode) => format!("Accessible en {duration} {mode}"),
                None => format!("Accessible en {duration}"),
            }
        }
        "network.prepare" => match input("layer_id") {
            Some(layer) => format!("Réseau préparé {}", of(&layer)),
            None => "Réseau préparé".to_string(),
        },
        "network.shortest_path" => match mode(p.get("mode")) {
            Some(mode) => format!("Plus court chemin {mode}"),
            None => "Plus court chemin".to_string(),
        },
        "data.reproject" => {
            let code = p.get("target_epsg").and_then(Value::as_u64);
            match (input("layer_id"), code) {
                (Some(layer), Some(code)) => format!("{} en EPSG:{code}", cited(&layer)),
                (None, Some(code)) => format!("Couche reprojetée en EPSG:{code}"),
                (Some(layer), None) => format!("{} reprojetée", cited(&layer)),
                (None, None) => "Couche reprojetée".to_string(),
            }
        }
        _ => return None,
    })
}

/// Nom lisible de la couche que pose la commande `id` (paramètres journalisés `params`) à
/// l'étape `step` du journal. Repli : le titre court de la commande, ou son id. Toujours fini
/// par « (étape N) ».
pub fn compose(
    registry: &Registry,
    id: &str,
    params: &Value,
    step: usize,
    names: &InputNames,
) -> String {
    let head = body(id, params, names)
        .map(|b| capitalized(b.trim()))
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| {
            registry
                .spec(id)
                .map_or_else(|| id.to_string(), short_title)
        });
    let head = bounded_to(&head, MAX_NAME);
    let head = if head.is_empty() {
        id.to_string()
    } else {
        head
    };
    format!("{head} (étape {step})")
}

/// Ids des couches d'entrée de l'utilisateur que citent les paramètres : valeurs des clés
/// `layer_id` et `…_layer_id` qui ne sont ni un repère d'étape, ni une couche produite. Vide :
/// l'inventaire n'a pas à être lu.
pub fn user_layers(params: &Value, names: &InputNames) -> Vec<String> {
    let Some(map) = params.as_object() else {
        return Vec::new();
    };
    map.iter()
        .filter(|(k, _)| *k == "layer_id" || k.ends_with("_layer_id"))
        .filter_map(|(_, v)| match v {
            Value::String(s) => Some(s.as_str()),
            Value::Object(o) => o.get("layer_id").and_then(Value::as_str),
            _ => None,
        })
        .filter(|s| reference_step(s).is_none() && !names.produced.contains_key(*s))
        .map(str::to_string)
        .collect()
}

/// Noms des couches d'un inventaire (`project.inventory`), par id. Un inventaire d'une autre
/// forme donne une table vide.
pub fn inventory_names(inventory: &Value) -> HashMap<String, String> {
    inventory
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|l| {
            Some((
                l.get("layer_id")?.as_str()?.to_string(),
                l.get("name")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn named(pairs: &[(&str, &str)]) -> InputNames {
        InputNames {
            layers: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            produced: HashMap::new(),
        }
    }

    fn name(id: &str, params: Value, step: usize, names: &InputNames) -> String {
        compose(&Registry::standard(), id, &params, step, names)
    }

    #[test]
    fn the_examples_of_the_ticket() {
        let none = InputNames::default();
        assert_eq!(
            name(
                "terrain.slope",
                json!({"dem": "mnt.tif", "unit": "percent"}),
                15,
                &none
            ),
            "Pente (%) (étape 15)"
        );
        let routes = named(&[("routes_1", "Routes")]);
        assert_eq!(
            name(
                "analysis.select_by_attribute",
                json!({"layer_id": "routes_1", "field": "largeur", "operator": "gte", "value": "5.5"}),
                4,
                &routes
            ),
            "Routes : largeur ≥ 5,5 (étape 4)"
        );
        let gares = named(&[("gares_1", "Gares")]);
        assert_eq!(
            name(
                "analysis.buffer",
                json!({"layer_id": "gares_1", "distance": {"value": 5, "unit": "km"}}),
                7,
                &gares
            ),
            "Zones à moins de 5 km de Gares (étape 7)"
        );
        // Les noms que pose la sonde sous QGIS réel (`probe_layer_names.py`) sont ceux-ci.
        assert_eq!(
            name(
                "terrain.viewshed",
                json!({"dem": "mnt.tif", "observer": {"x": 652000, "y": 6850000, "epsg": 2154},
                       "radius": {"value": 6, "unit": "km"}}),
                9,
                &none
            ),
            "Champ de vision, rayon 6 km (étape 9)"
        );
        let both = named(&[("gares_1", "Gares"), ("secteurs_1", "Secteurs")]);
        assert_eq!(
            name(
                "analysis.count_points_in_polygon",
                json!({"layer_id": "secteurs_1", "points_layer_id": "gares_1"}),
                11,
                &both
            ),
            "Nombre de Gares par Secteurs (étape 11)"
        );
    }

    #[test]
    fn a_produced_input_cites_its_step() {
        // Repère d'un plan, repère du journal, couche posée par une étape.
        let mut names = InputNames::default();
        names.produced.insert("sel_9".into(), 3);
        for layer in ["step:3", "out:3.1", "sel_9"] {
            assert_eq!(
                name(
                    "analysis.buffer",
                    json!({"layer_id": layer, "distance": {"value": 500, "unit": "m"}}),
                    5,
                    &names
                ),
                "Zones à moins de 500 m du résultat de l'étape 3 (étape 5)",
                "{layer}"
            );
        }
        assert_eq!(
            name(
                "analysis.select_by_attribute",
                json!({"layer_id": "out:3.1", "field": "f", "operator": "eq", "value": "U"}),
                4,
                &names
            ),
            "Résultat de l'étape 3 : f = U (étape 4)"
        );
        assert_eq!(
            name(
                "raster.reclassify",
                json!({"raster": "out:3.1", "classes": [{}, {}]}),
                4,
                &names
            ),
            "Reclassement du résultat de l'étape 3 en 2 classes (étape 4)"
        );
    }

    #[test]
    fn an_unreadable_inventory_gives_a_shorter_name() {
        let none = InputNames::default();
        assert_eq!(
            name(
                "analysis.buffer",
                json!({"layer_id": "gares_1", "distance": {"value": 5, "unit": "km"}}),
                8,
                &none
            ),
            "Zones à moins de 5 km (étape 8)"
        );
        assert_eq!(
            name(
                "analysis.select_by_attribute",
                json!({"layer_id": "x", "field": "f", "operator": "lt", "value": "10"}),
                2,
                &none
            ),
            "Sélection : f < 10 (étape 2)"
        );
    }

    #[test]
    fn an_unexpected_shape_falls_back_on_the_short_title() {
        let registry = Registry::standard();
        let title = short_title(registry.spec("analysis.buffer").unwrap());
        assert_eq!(
            name(
                "analysis.buffer",
                json!({"distance": 5}),
                3,
                &InputNames::default()
            ),
            format!("{title} (étape 3)")
        );
        assert_eq!(
            name(
                "analysis.buffer",
                json!("pas un objet"),
                3,
                &InputNames::default()
            ),
            format!("{title} (étape 3)")
        );
        assert_eq!(
            name("no.such", json!({}), 2, &InputNames::default()),
            "no.such (étape 2)"
        );
    }

    #[test]
    fn every_command_that_creates_a_layer_has_a_form() {
        let registry = Registry::standard();
        let names = named(&[("a", "Communes"), ("b", "Écoles")]);
        let cases = [
            ("terrain.slope", json!({"unit": "degrees"}), "Pente (°)"),
            ("terrain.aspect", json!({}), "Exposition des pentes"),
            ("terrain.hillshade", json!({}), "Ombrage"),
            (
                "terrain.viewshed",
                json!({"radius": {"value": 1.5, "unit": "km"}}),
                "Champ de vision, rayon 1,5 km",
            ),
            ("terrain.viewshed", json!({}), "Champ de vision"),
            (
                "terrain.viewshed_cumulative",
                json!({"observers": [{}, {}, {}]}),
                "Champ de vision cumulé de 3 observateurs",
            ),
            (
                "terrain.cost_distance",
                json!({"cost": "c.tif"}),
                "Coût cumulé de déplacement",
            ),
            (
                "terrain.least_cost_path",
                json!({}),
                "Chemin de moindre coût",
            ),
            ("terrain.peaks", json!({}), "Points hauts"),
            (
                "raster.reclassify",
                json!({"raster": "r.tif", "classes": [{}]}),
                "Reclassement",
            ),
            (
                "raster.weighted_overlay",
                json!({"criteria": [{}, {}]}),
                "Superposition pondérée de 2 critères",
            ),
            (
                "raster.contour",
                json!({"interval": {"value": 10, "unit": "m"}}),
                "Courbes de niveau tous les 10 m",
            ),
            (
                "raster.polygonize",
                json!({"raster": "out:2.1"}),
                "Polygones du résultat de l'étape 2",
            ),
            ("raster.align", json!({"raster": "r.tif"}), "Raster aligné"),
            (
                "raster.reproject_work",
                json!({"work_epsg": 2154}),
                "MNT reprojeté en EPSG:2154",
            ),
            (
                "data.convert_raster",
                json!({"raster": "r.tif"}),
                "Raster converti",
            ),
            (
                "raster.zonal_statistics",
                json!({"layer_id": "a"}),
                "Communes : statistiques du raster",
            ),
            (
                "analysis.area",
                json!({"layer_id": "a", "unit": "ha"}),
                "Surfaces de Communes (ha)",
            ),
            (
                "analysis.count_points_in_polygon",
                json!({"layer_id": "a", "points_layer_id": "b"}),
                "Nombre d'Écoles par Communes",
            ),
            (
                "analysis.sum_line_lengths",
                json!({"layer_id": "a", "lines_layer_id": "b"}),
                "Longueur d'Écoles par Communes",
            ),
            (
                "analysis.difference",
                json!({"layer_id": "a", "overlay_layer_id": "b"}),
                "Communes hors d'Écoles",
            ),
            (
                "analysis.intersect",
                json!({"layer_id": "a", "overlay_layer_id": "b"}),
                "Communes dans Écoles",
            ),
            (
                "analysis.dissolve",
                json!({"layer_id": "a", "fields": ["dep"]}),
                "Fusion de Communes par dep",
            ),
            (
                "analysis.join_table",
                json!({"layer_id": "a", "table_layer_id": "b"}),
                "Jointure de Communes avec Écoles",
            ),
            (
                "analysis.nearest",
                json!({"layer_id": "a", "target_layer_id": "b"}),
                "Communes : voisin le plus proche d'Écoles",
            ),
            (
                "analysis.isochrone",
                json!({"duration": {"value": 10, "unit": "min"}, "mode": "walk"}),
                "Accessible en 10 min à pied",
            ),
            (
                "network.prepare",
                json!({"layer_id": "a"}),
                "Réseau préparé de Communes",
            ),
            (
                "network.shortest_path",
                json!({"mode": "car"}),
                "Plus court chemin en voiture",
            ),
            (
                "data.reproject",
                json!({"layer_id": "a", "target_epsg": 4326}),
                "Communes en EPSG:4326",
            ),
        ];
        for (id, params, expected) in cases {
            assert!(registry.spec(id).is_some(), "{id} n'est pas au registre");
            assert_eq!(
                compose(&registry, id, &params, 6, &names),
                format!("{expected} (étape 6)"),
                "{id}"
            );
        }
    }

    #[test]
    fn names_are_bounded_and_numbers_french() {
        let long = "Une couche dont le nom est vraiment beaucoup trop long pour la légende";
        let names = named(&[("a", long)]);
        let got = name(
            "analysis.buffer",
            json!({"layer_id": "a", "distance": {"value": 0.25, "unit": "km"}}),
            2,
            &names,
        );
        assert!(
            got.starts_with("Zones à moins de 0,25 km d'Une couche"),
            "{got}"
        );
        assert!(got.ends_with(" (étape 2)"), "{got}");
        let cited = got.trim_start_matches("Zones à moins de 0,25 km d'");
        assert!(cited.chars().count() <= MAX_INPUT_NAME + " (étape 2)".len());
        assert_eq!(french_number(500.0).unwrap(), "500");
        assert_eq!(french_number(5.5).unwrap(), "5,5");
        assert_eq!(french_number(f64::NAN), None);
        assert_eq!(filter_value("-3.25").unwrap(), "-3,25");
        assert_eq!(filter_value("U").unwrap(), "U");
        assert_eq!(filter_value("1.2.3").unwrap(), "1.2.3");
        // Ni virgule pendante, ni valeur vide.
        assert_eq!(filter_value("5.").unwrap(), "5");
        assert_eq!(filter_value("5,").unwrap(), "5");
        assert_eq!(filter_value("  "), None);
    }

    #[test]
    fn degraded_names_and_values_fall_back() {
        let registry = Registry::standard();
        let select = short_title(registry.spec("analysis.select_by_attribute").unwrap());
        // Une valeur vide : la sélection se replie sur le titre court.
        assert_eq!(
            name(
                "analysis.select_by_attribute",
                json!({"layer_id": "a", "field": "f", "operator": "eq", "value": " "}),
                2,
                &named(&[("a", "Routes")])
            ),
            format!("{select} (étape 2)")
        );
        // Un nom de couche que la borne réduit à rien ne se cite pas.
        assert_eq!(
            name(
                "analysis.buffer",
                json!({"layer_id": "a", "distance": {"value": 5, "unit": "km"}}),
                3,
                &named(&[("a", ",;:")])
            ),
            "Zones à moins de 5 km (étape 3)"
        );
        // Élision devant une voyelle accentuée ou liée.
        assert!(name(
            "analysis.buffer",
            json!({"layer_id": "a", "distance": {"value": 5, "unit": "km"}}),
            3,
            &named(&[("a", "Œuvres")])
        )
        .contains("d'Œuvres"));
        assert!(name(
            "analysis.buffer",
            json!({"layer_id": "a", "distance": {"value": 5, "unit": "km"}}),
            3,
            &named(&[("a", "Àbris")])
        )
        .contains("d'Àbris"));
    }

    #[test]
    fn user_layers_skip_references_and_produced_layers() {
        let mut names = InputNames::default();
        names.produced.insert("sel_9".into(), 3);
        let params = json!({
            "layer_id": "communes", "points_layer_id": "sel_9", "overlay_layer_id": "out:2.1",
            "field": "nom"
        });
        assert_eq!(user_layers(&params, &names), vec!["communes".to_string()]);
        assert!(user_layers(&json!({"dem": "mnt.tif"}), &names).is_empty());
        assert_eq!(
            inventory_names(&json!({"layers": [{"layer_id": "a", "name": "A"}, {"x": 1}]})),
            HashMap::from([("a".to_string(), "A".to_string())])
        );
        assert!(inventory_names(&json!(null)).is_empty());
    }
}

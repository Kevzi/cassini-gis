//! Vue triée de l'inventaire d'un gros projet (ticket 5.46, changement de cap du 2026-11-10).
//!
//! Sous un seuil, la vue est exactement celle de `model_inventory`. Au-dessus, elle a deux
//! parties : `index`, toutes les couches dans l'ordre stable en forme réduite `{layer_id, name,
//! geometry}`, identique d'une demande à l'autre pour un même état du projet (des résultats qui
//! arrivent ou sortent par paquets le changent) ; et `layers`, dans la forme apprise et dans
//! l'ordre stable, le détail des couches choisies par priorité : celles que la demande désigne
//! (par leur nom, puis un nom de champ, puis une valeur), les résultats du dernier plan exécuté,
//! les couches qu'il cite, puis les rasters, jusqu'au budget. Une couche détaillée garde au plus
//! `max_fields` champs et `max_layer_chars` caractères. La règle est générique : elle ne connaît
//! aucun jeu de données. La fonction est pure : ni disque, ni journal (le dernier plan lui est
//! donné), et sa sortie ne dépend d'aucun ordre de table de hachage. `index` précède `layers` dans
//! le texte parce que `serde_json`, sans sa fonction `preserve_order`, range les clés par ordre
//! alphabétique : activer cette fonction changerait cet ordre.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{json, Map, Value};

use super::{
    agent_inventory, json_chars, kept_by_batches, left_out_by_budget, model_inventory_learned,
    qgis_uuid_id, result_date, results_oldest_first, results_without_values, stable_order,
    without_intermediates, ModelInventory, ShortIds, WorkFile, INVENTORY_BUDGET_CHARS,
    INVENTORY_LOW_CHARS,
};

/// Seuil du tri : tant que la vue des couches de l'utilisateur tient en ce nombre de caractères,
/// la vue reste celle d'aujourd'hui. Décision du propriétaire du 2026-11-10 (≈ 9 000, à revoir en
/// 5.48), revue sur la mesure (tranchée en party le 2026-11-10, à confirmer par le propriétaire) :
/// le projet d'Annecy (démo filmée, 12 couches) fait 16 597 caractères dans QGIS ; 17 000 le laisse
/// inchangé à l'octet, et reste le plus haut seuil sûr pour le contexte de 8 192 jetons (≈ 6 200
/// jetons d'inventaire, consignes et réponse de 1 024 jetons comprises).
pub const SORT_THRESHOLD_CHARS: usize = 17_000;

/// Budget de toute la vue triée (ticket 5.48) : sous la borne des prompts de l'entraînement
/// (`MAX_PROMPT_CHARS` de `training/`, 12 900 caractères avec consignes et demande en 5.48, 19 000
/// depuis 5.49), pour que le modèle ne voie jamais une vue plus longue que celles qu'il a apprises.
pub const SORTED_BUDGET_CHARS: usize = 11_000;

/// Budget de l'index réduit, en caractères de sa liste JSON. Au dépassement, les résultats les
/// plus anciens en sortent par paquets jusqu'à `INDEX_LOW_CHARS`. Réglage, non une décision du
/// propriétaire : à revoir en 5.48 sur les mesures.
pub const INDEX_BUDGET_CHARS: usize = 7_000;

/// Seuil bas du retrait par paquets de l'index.
pub const INDEX_LOW_CHARS: usize = 3_500;

/// Plafond de champs d'une couche détaillée (décision du 2026-11-10, à revoir en 5.48).
pub const DETAIL_MAX_FIELDS: usize = 30;

/// Plafond de caractères d'une couche détaillée (décision du 2026-11-10, à revoir en 5.48).
pub const DETAIL_MAX_CHARS: usize = 3_000;

/// Le dernier plan exécuté, tel que le noyau le lit dans le journal (ticket 5.48).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastPlan {
    /// Noms des fichiers de résultat de ses étapes (dernier segment de `source`).
    pub results: HashSet<String>,
    /// Identifiants QGIS complets des couches qu'il cite.
    pub cited: HashSet<String>,
}

/// Les réglages de la vue triée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewLimits {
    /// Seuil du tri, en caractères de la vue des seules couches de l'utilisateur.
    pub threshold: usize,
    /// Budget de la vue sous le seuil (celui de `model_inventory`).
    pub budget: usize,
    /// Budget de toute la vue triée, au-dessus du seuil.
    pub sorted_budget: usize,
    /// Seuil bas du budget, passé à `model_inventory` sous le seuil du tri.
    pub low: usize,
    /// Budget de l'index et son seuil bas.
    pub index_budget: usize,
    pub index_low: usize,
    /// Plafonds d'une couche détaillée.
    pub max_fields: usize,
    pub max_layer_chars: usize,
}

impl Default for ViewLimits {
    fn default() -> Self {
        ViewLimits {
            threshold: SORT_THRESHOLD_CHARS,
            budget: INVENTORY_BUDGET_CHARS,
            sorted_budget: SORTED_BUDGET_CHARS,
            low: INVENTORY_LOW_CHARS,
            index_budget: INDEX_BUDGET_CHARS,
            index_low: INDEX_LOW_CHARS,
            max_fields: DETAIL_MAX_FIELDS,
            max_layer_chars: DETAIL_MAX_CHARS,
        }
    }
}

/// La vue du modèle pour `request`, et la table des identifiants courts (faite sur toutes les
/// couches, comme `model_inventory`), depuis `raw`, la sortie de `project.inventory`. Voir
/// `sorted_view_learned`, ici sans couche réclamée.
pub fn sorted_view(
    raw: &Value,
    work_files: &[WorkFile],
    intermediates: &HashSet<String>,
    last_plan: &LastPlan,
    request: &str,
    limits: &ViewLimits,
) -> (ModelInventory, ShortIds) {
    sorted_view_learned(
        agent_inventory(raw),
        work_files,
        intermediates,
        last_plan,
        request,
        &[],
        limits,
    )
}

/// La vue du modèle pour `request`, depuis un inventaire déjà dans la forme apprise (`learned`,
/// sortie d'`agent_inventory`, ou fichier d'essai écrit dans cette forme).
///
/// Sous `limits.threshold` (taille de l'inventaire réduit aux couches de l'utilisateur, forme
/// apprise, identifiants courts), c'est `model_inventory` tel quel. Au-dessus : `index` réduit de
/// toutes les couches (intermédiaires retirés), dont les résultats les plus anciens sortent par
/// paquets au-delà de `limits.index_budget` (rendus dans `left_out`) ; puis `layers`, les couches
/// détaillées par priorité tant que toute la vue tient sous `limits.sorted_budget` (une couche qui
/// ne tient pas est sautée, la suivante essayée), rangées dans l'ordre stable. `wanted` : les
/// identifiants QGIS des couches que la redemande élargie réclame (ticket 5.48), détaillées avant
/// toute autre. `user_layers` compte les couches de l'utilisateur en tête de l'**index**, c'est-à-dire
/// toutes (l'index n'en retire jamais) : c'est là que le moteur pose son ancrage. Pour un même état
/// du projet, l'index ne dépend pas de la demande ; il vient avant `layers` dans le texte par
/// l'ordre alphabétique des clés de `serde_json` (sans `preserve_order`).
pub fn sorted_view_learned(
    learned: Value,
    work_files: &[WorkFile],
    intermediates: &HashSet<String>,
    last_plan: &LastPlan,
    request: &str,
    wanted: &[String],
    limits: &ViewLimits,
) -> (ModelInventory, ShortIds) {
    let original = learned.clone();
    let (ordered, users) = stable_order(learned, work_files);
    let ids = ShortIds::of_inventory(&ordered);
    let lighter = results_without_values(
        without_intermediates(ordered, work_files, intermediates),
        work_files,
    );
    let shown = ids.shorten(lighter.clone());
    let empty: Vec<Value> = Vec::new();
    let real = lighter
        .get("layers")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let short = shown
        .get("layers")
        .and_then(Value::as_array)
        .unwrap_or(&empty);

    let mut users_only = shown.clone();
    users_only["layers"] = Value::Array(short[..users.min(short.len())].to_vec());
    if real.is_empty() || json_chars(&users_only) <= limits.threshold {
        return model_inventory_learned(
            original,
            work_files,
            intermediates,
            limits.budget,
            limits.low,
        );
    }

    // L'index : forme réduite de chaque couche, résultats les plus anciens sortis par paquets.
    let reduced: Vec<Value> = short.iter().map(reduce).collect();
    let sizes: Vec<usize> = reduced.iter().map(json_chars).collect();
    let in_index = kept_by_batches(
        2,
        &sizes,
        &results_oldest_first(real, work_files),
        limits.index_budget,
        limits.index_low,
    );
    let index: Vec<Value> = reduced
        .into_iter()
        .zip(&in_index)
        .filter(|(_, &k)| k)
        .map(|(l, _)| l)
        .collect();
    let left_out = left_out_by_budget(&lighter, &json!({ "layers": index }), &ids, work_files);

    // Les couches détaillées, par priorité, jusqu'au budget de toute la vue.
    let request = Request::new(request);
    let mut view = shown.clone();
    view["index"] = Value::Array(index);
    view["layers"] = json!([]);
    let mut size = json_chars(&view);
    let mut chosen: Vec<(usize, Value)> = Vec::new();
    let mut cut_layers: BTreeSet<String> = BTreeSet::new();
    for i in detail_order(real, &in_index, work_files, last_plan, wanted, &request) {
        let (layer, was_cut) = capped(&short[i], &request, limits);
        let more = json_chars(&layer) + usize::from(!chosen.is_empty());
        if size + more > limits.sorted_budget {
            continue;
        }
        size += more;
        if was_cut {
            if let Some(id) = layer.get("layer_id").and_then(Value::as_str) {
                cut_layers.insert(id.to_string());
            }
        }
        chosen.push((i, layer));
    }
    chosen.sort_by_key(|(i, _)| *i);
    let user_layers = in_index[..users.min(in_index.len())]
        .iter()
        .filter(|&&k| k)
        .count();
    view["layers"] = Value::Array(chosen.into_iter().map(|(_, l)| l).collect());
    (
        ModelInventory {
            inventory: view,
            user_layers,
            left_out,
            cut_layers,
        },
        ids,
    )
}

/// Forme réduite d'une couche : `layer_id`, `name` et `geometry`, quand elle les a.
fn reduce(layer: &Value) -> Value {
    let mut out = Map::new();
    for key in ["layer_id", "name", "geometry"] {
        if let Some(v) = layer.get(key) {
            out.insert(key.into(), v.clone());
        }
    }
    Value::Object(out)
}

/// Les rangs des couches à détailler, dans l'ordre de priorité, sans doublon : réclamées par la
/// redemande (`wanted`), désignées par la demande (`layer_score` décroissant ; à égalité, l'ordre
/// stable), résultats du dernier plan, couches qu'il cite, rasters. Seules les couches de l'index
/// sont candidates.
fn detail_order(
    layers: &[Value],
    in_index: &[bool],
    work_files: &[WorkFile],
    last_plan: &LastPlan,
    wanted: &[String],
    request: &Request,
) -> Vec<usize> {
    let candidates = || (0..layers.len()).filter(|&i| in_index[i]);
    let id_of = |i: usize| layers[i].get("layer_id").and_then(Value::as_str);
    let claimed =
        candidates().filter(|&i| id_of(i).is_some_and(|id| wanted.iter().any(|w| w == id)));
    let mut designated: Vec<(Reverse<Score>, usize)> = candidates()
        .filter_map(|i| layer_score(&layers[i], request).map(|score| (Reverse(score), i)))
        .collect();
    designated.sort_unstable();
    let of_plan = candidates().filter(|&i| {
        result_date(&layers[i], work_files)
            .is_some_and(|(_, name)| last_plan.results.contains(name))
    });
    let cited = candidates().filter(|&i| {
        layers[i]
            .get("layer_id")
            .and_then(Value::as_str)
            .is_some_and(|id| last_plan.cited.contains(id))
    });
    let rasters =
        candidates().filter(|&i| layers[i].get("kind").and_then(Value::as_str) == Some("raster"));
    let mut seen = vec![false; layers.len()];
    let mut order = Vec::new();
    for i in claimed
        .chain(designated.into_iter().map(|(_, i)| i))
        .chain(of_plan)
        .chain(cited)
        .chain(rasters)
    {
        if !seen[i] {
            seen[i] = true;
            order.push(i);
        }
    }
    order
}

/// Score de désignation d'une couche par la demande, comparé dans cet ordre : le nombre de mots
/// distincts de la demande qui la désignent par son nom (nom affiché, radical de l'identifiant,
/// radical du fichier), puis le nombre de mots distincts qui la désignent de quelque façon (nom,
/// nom de champ ou valeur), puis le nombre de ceux qui la désignent par un nom de champ au moins.
/// Chaque mot compte une fois, à sa meilleure place. `None` si aucun mot ne la désigne.
fn layer_score(layer: &Value, request: &Request) -> Option<Score> {
    let text = |key: &str| layer.get(key).and_then(Value::as_str).unwrap_or_default();
    let id = text("layer_id");
    let id_stem = qgis_uuid_id(id).map_or(id, |(name, _)| name);
    // Meilleure place de chaque mot : 0 nom, 1 champ, 2 valeur.
    let mut best: BTreeMap<String, u8> = BTreeMap::new();
    let mut note = |words: BTreeSet<String>, place: u8| {
        for w in words {
            let slot = best.entry(w).or_insert(place);
            *slot = (*slot).min(place);
        }
    };
    for t in [text("name"), id_stem, file_stem(text("source"))] {
        note(request.matched(t), 0);
    }
    for f in layer
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        note(request.matched(field_name(f)), 1);
        note(request.value_words(f), 2);
    }
    if best.is_empty() {
        return None;
    }
    let count = |max: u8| best.values().filter(|&&p| p <= max).count();
    Some(Score {
        by_name: count(0),
        all: best.len(),
        by_field: count(1),
    })
}

/// Score de désignation (`layer_score`) : l'ordre des champs est l'ordre de comparaison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Score {
    by_name: usize,
    all: usize,
    by_field: usize,
}

/// Radical du fichier d'une source : la table `layername=<t>` quand la source en nomme une (un
/// GeoPackage à plusieurs tables) ; sinon avant `|`, dernier segment, sans extension.
fn file_stem(source: &str) -> &str {
    let mut parts = source.split('|');
    let path = parts.next().unwrap_or_default();
    if let Some(table) = parts
        .filter_map(|p| p.strip_prefix("layername="))
        .find(|t| !t.is_empty())
    {
        return table;
    }
    let file = path.rsplit(['/', '\\']).next().unwrap_or_default();
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

fn field_name(field: &Value) -> &str {
    field
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// La couche détaillée, plafonnée à `max_fields` champs et `max_layer_chars` caractères.
///
/// Une couche sous les deux plafonds reste intacte. Sinon, les champs sont pris par rang :
/// désignés par la demande (nom ou valeur), texte à valeurs, numériques, autres ; dans l'ordre de
/// QGIS à chaque rang ; jusqu'au premier qui dépasse un plafond. Ils sont rendus dans l'ordre de
/// QGIS. Le booléen rendu dit si des champs ont été retirés.
fn capped(layer: &Value, request: &Request, limits: &ViewLimits) -> (Value, bool) {
    let Some(fields) = layer.get("fields").and_then(Value::as_array) else {
        return (layer.clone(), false);
    };
    if fields.len() <= limits.max_fields && json_chars(layer) <= limits.max_layer_chars {
        return (layer.clone(), false);
    }
    let rank = |f: &Value| -> u8 {
        if request.names(field_name(f)) || request.has_value(f) {
            0
        } else if f.get("values").is_some() {
            1
        } else if matches!(
            f.get("type").and_then(Value::as_str),
            Some("integer" | "number")
        ) {
            2
        } else {
            3
        }
    };
    let mut by_rank: Vec<(u8, usize)> = fields
        .iter()
        .enumerate()
        .map(|(i, f)| (rank(f), i))
        .collect();
    by_rank.sort_unstable();
    let mut out = layer.clone();
    out["fields"] = json!([]);
    let mut size = json_chars(&out);
    let mut kept: Vec<usize> = Vec::new();
    for (_, i) in by_rank {
        let more = json_chars(&fields[i]) + usize::from(!kept.is_empty());
        if kept.len() + 1 > limits.max_fields || size + more > limits.max_layer_chars {
            break;
        }
        size += more;
        kept.push(i);
    }
    kept.sort_unstable();
    let was_cut = kept.len() < fields.len();
    out["fields"] = Value::Array(kept.into_iter().map(|i| fields[i].clone()).collect());
    (out, was_cut)
}

/// La demande, prête à la correspondance : ses mots normalisés d'au moins 3 lettres, ses mots
/// bruts (pour les valeurs de 1 ou 2 signes, égales casse comprise), et ses sigles (mots écrits
/// en capitales, d'au moins 3 signes dont 2 lettres), qui désignent aussi un mot qu'ils
/// commencent, plus long d'au plus `SIGLE_SLACK` signe (« PLU » trouve « PLUi »).
struct Request {
    words: BTreeSet<String>,
    raw: BTreeSet<String>,
    sigles: BTreeSet<String>,
}

/// Signes de plus admis derrière un sigle de la demande (« PLU » → « PLUi », « PPR » → « PPRI ») ;
/// deux laisseraient passer des mots courants (« plu » → « pluie », « plume »).
const SIGLE_SLACK: usize = 1;

impl Request {
    fn new(text: &str) -> Request {
        let words: BTreeSet<String> = words(text)
            .into_iter()
            .filter(|w| w.chars().count() >= 3 && w.chars().any(char::is_alphabetic))
            .collect();
        let sigles = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| {
                w.chars().count() >= 3
                    && w.chars().filter(|c| c.is_alphabetic()).count() >= 2
                    && w.chars().all(|c| !c.is_alphabetic() || c.is_uppercase())
            })
            .map(fold)
            .filter(|w| words.contains(w))
            .collect();
        Request {
            words,
            raw: text
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty() && !STOP_WORDS.contains(w))
                .map(str::to_string)
                .collect(),
            sigles,
        }
    }

    /// Les mots de la demande qui désignent un mot de `text` : égaux, ou sigle qui le commence.
    fn matched(&self, text: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for w in words(text) {
            if self.words.contains(&w) {
                out.insert(w);
                continue;
            }
            for s in &self.sigles {
                if w.starts_with(s.as_str()) && w.len() <= s.len() + SIGLE_SLACK {
                    out.insert(s.clone());
                }
            }
        }
        out
    }

    /// Un mot de la demande égale ou commence (sigle) un mot de `text`.
    fn names(&self, text: &str) -> bool {
        !self.matched(text).is_empty()
    }

    /// Les mots de la demande qui désignent une valeur du champ : une valeur de 1 ou 2 signes
    /// égale à un mot brut de la demande (ce mot compte) ; plus longue, ses mots désignés.
    fn value_words(&self, field: &Value) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let values = field.get("values").and_then(Value::as_array);
        for v in values.into_iter().flatten().filter_map(Value::as_str) {
            if v.chars().count() <= 2 {
                if self.raw.contains(v) {
                    out.insert(v.to_string());
                }
            } else {
                out.extend(self.matched(v));
            }
        }
        out
    }

    /// Une valeur du champ est désignée.
    fn has_value(&self, field: &Value) -> bool {
        !self.value_words(field).is_empty()
    }
}

/// Petite liste de mots vides, au singulier comme au pluriel (comparés avant le pluriel ôté).
const STOP_WORDS: &[&str] = &[
    "le", "la", "les", "l", "de", "des", "du", "d", "un", "une", "et", "ou", "a", "au", "aux",
    "en", "dans", "sur", "sous", "pour", "par", "avec", "sans", "moins", "plus", "que", "qui",
    "quoi", "dont", "est", "sont", "ce", "ces", "cet", "cette", "son", "sa", "ses", "mon", "ma",
    "mes", "ton", "ta", "tes", "nos", "vos", "leur", "leurs", "tout", "tous", "toute", "toutes",
    "moi", "toi", "nous", "vous", "il", "elle", "ils", "elles", "on", "the", "of", "and",
];

/// Les mots normalisés de `text` : minuscules, accents ôtés, découpe sur tout ce qui n'est ni
/// lettre ni chiffre, mots vides retirés, `s` ou `x` final ôté au-delà de 3 lettres.
pub(super) fn words(text: &str) -> Vec<String> {
    let folded = fold(text);
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !STOP_WORDS.contains(w))
        .map(|w| {
            if w.chars().count() > 3 && (w.ends_with('s') || w.ends_with('x')) {
                w[..w.len() - 1].to_string()
            } else {
                w.to_string()
            }
        })
        .collect()
}

/// `text` en minuscules, accents ôtés par une table écrite à la main (pas de dépendance).
fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => out.push('a'),
            'ç' => out.push('c'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'î' | 'ï' | 'í' | 'ì' => out.push('i'),
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => out.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => out.push('u'),
            'ÿ' | 'ý' => out.push('y'),
            'ñ' => out.push('n'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests;
